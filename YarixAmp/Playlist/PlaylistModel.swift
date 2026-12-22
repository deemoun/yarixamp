import YarixAmpCore
import Foundation
import AVFoundation
import AudioToolbox

/// A tag with its values already loaded (AVFoundation loads them asynchronously).
public struct MetadataValues: Sendable {
    public let key: String
    public let commonKey: AVMetadataKey?
    public let string: String?
    public let number: NSNumber?
    public let data: Data?
    
    /// The asset's metadata items with their values; with `common`, the common-key items come first.
    public static func load(from asset: AVAsset, common: Bool = false) async -> [MetadataValues] {
        var items = (try? await asset.load(.metadata)) ?? []
        // macOS 14 reads no FLAC tags and no Ogg: YarixAmp reads their Vorbis comments itself
        if items.isEmpty, let url = (asset as? AVURLAsset)?.url { return VorbisComments.metadata(of: url) }
        if common { items = ((try? await asset.load(.commonMetadata)) ?? []) + items }
        var result: [MetadataValues] = []
        for item in items {
            let key = (item.key as? String) ?? item.commonKey?.rawValue ?? item.identifier?.rawValue ?? ""
            let (string, number, data) = (try? await item.load(.stringValue, .numberValue, .dataValue)) ?? (nil, nil, nil)
            result.append(MetadataValues(key: key, commonKey: item.commonKey, string: string, number: number, data: data))
        }
        return result
    }
}

public struct TrackItem: Codable, Identifiable, Equatable {
    public let id: UUID
    public let url: URL
    public let title: String
    public let artist: String
    public let duration: TimeInterval
    
    public init(id: UUID = UUID(), url: URL, title: String, artist: String = "", duration: TimeInterval = 0) {
        self.id = id
        self.url = url
        self.title = title
        self.artist = artist
        // Lengths come from playlists and servers: one no clock can show counts as unknown
        self.duration = duration.isFinite && abs(duration) < AppConstants.Audio.maxTrackSeconds ? duration : 0
    }

    /// The saved playlist goes through `init` too, so a length saved before the check is dropped
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.init(id: try c.decode(UUID.self, forKey: .id), url: try c.decode(URL.self, forKey: .url),
                  title: try c.decode(String.self, forKey: .title), artist: try c.decode(String.self, forKey: .artist),
                  duration: try c.decode(TimeInterval.self, forKey: .duration))
    }
    
    /// Radio or another live stream, not a track on a media server; a plug-in's entry is one while it has no length
    var isRadioStream: Bool { !url.isFileURL && !RemoteTrack.isTrack(url) && !(url.isPluginEntry && duration > 0) }

    /// Entry for a playlist line before its file is read: the title / duration the playlist file gave.
    public static func entry(url: URL, title: String? = nil, duration: TimeInterval = 0) -> TrackItem {
        guard url.isFileURL else {
            let name = url.lastPathComponent.isEmpty ? (url.host ?? url.absoluteString) : url.lastPathComponent
            let artist = RemoteTrack.isTrack(url) || url.isPluginEntry ? "" : AppConstants.Audio.radioArtistPlaceholder
            return TrackItem(url: url, title: title ?? name, artist: artist, duration: duration)
        }
        return TrackItem(url: url, title: title ?? url.deletingPathExtension().lastPathComponent, duration: duration)
    }
    
    /// Creates a TrackItem with duration and tags read from the file. Tags win over the playlist's
    /// title; its duration is used only when the file has none.
    public static func create(from url: URL, titleFallback: String? = nil, durationFallback: TimeInterval = 0) async -> TrackItem {
        guard url.isFileURL else { return entry(url: url, title: titleFallback, duration: durationFallback) }
        let resolved = await resolveMetadataAsync(from: url)
        var title = resolved.title
        if let fallback = titleFallback, !fallback.isEmpty, title == url.deletingPathExtension().lastPathComponent {
            title = fallback
        }
        let duration = resolved.duration > 0 ? resolved.duration : durationFallback
        return TrackItem(url: url, title: title, artist: resolved.artist, duration: duration)
    }
    
    /// Reads the files of playlist entries in parallel (mostly waiting on disk), keeping their order and IDs.
    public static func resolveAll(_ entries: [TrackItem]) async -> [TrackItem] {
        await withTaskGroup(of: (Int, TrackItem).self) { group in
            var items = entries
            for (i, entry) in entries.enumerated() {
                if i >= AppConstants.Audio.metadataReaderLimit, let (index, item) = await group.next() {
                    items[index] = item
                }
                group.addTask {
                    // CUE track: the sheet already gave title and artist; only an open-ended last track needs the file's length
                    if let range = entry.url.playbackRange {
                        let duration = entry.duration > 0 ? entry.duration
                            : max(0, await resolveDuration(from: entry.url.withoutPlaybackRange) - range.start)
                        return (i, TrackItem(id: entry.id, url: entry.url, title: entry.title, artist: entry.artist, duration: duration))
                    }
                    let item = await create(from: entry.url, titleFallback: entry.title, durationFallback: entry.duration)
                    return (i, TrackItem(id: entry.id, url: item.url, title: item.title, artist: item.artist, duration: item.duration))
                }
            }
            for await (i, item) in group { items[i] = item }
            return items
        }
    }
    
    public static func createAll(from urls: [URL]) async -> [TrackItem] {
        await resolveAll(urls.map { TrackItem(url: $0, title: "") })
    }
    
    /// Rust reads local streams first. Platform readers cover unrecognized containers.
    public static func resolveDuration(from url: URL) async -> TimeInterval {
        guard url.isFileURL else { return 0 }
        if MIDIRenderer.isMIDI(url) { return MIDIRenderer.duration(of: url) }
        // Modules, WMA, APE...: the plug-in knows the length without converting
        if PluginConversion.needsConversion(url), let info = await PluginConversion.info(for: url), info.duration > 0 { return info.duration }
        if let metadata = AudioMetadataService.shared.portable(url) { return metadata.techInfo.duration }
        return await fallbackDuration(url)
    }

    private static func fallbackDuration(_ url: URL) async -> TimeInterval {
        let estimated = estimatedDuration(of: url)
        if estimated > 0 { return estimated }
        let asset = AVURLAsset(url: url, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
        if let time = try? await asset.load(.duration), time.seconds.isFinite, time.seconds > 0 {
            return time.seconds
        }
        if let file = try? AVAudioFile(forReading: url), file.processingFormat.sampleRate > 0, file.length > 0 {
            let d = Double(file.length) / file.processingFormat.sampleRate
            if d.isFinite && d > 0 { return d }
        }
        return 0
    }
    
    /// AudioToolbox estimated duration; 0 if unknown.
    static func estimatedDuration(of url: URL) -> TimeInterval {
        var fileID: AudioFileID?
        guard AudioFileOpenURL(url as CFURL, .readPermission, 0, &fileID) == noErr, let fileID else { return 0 }
        defer { AudioFileClose(fileID) }
        var estimatedDuration: Float64 = 0
        var propSize = UInt32(MemoryLayout<Float64>.size)
        guard AudioFileGetProperty(fileID, kAudioFilePropertyEstimatedDuration, &propSize, &estimatedDuration) == noErr,
              estimatedDuration.isFinite, estimatedDuration > 0 else { return 0 }
        return TimeInterval(estimatedDuration)
    }
    
    /// "Artist - Title", or just the title when the artist is unknown (Winamp shows untagged files by file name).
    public static func displayName(artist: String, title: String) -> String {
        (artist.isEmpty || artist == legacyUnknownArtist) ? fileNameTitle(title) : "\(artist) - \(title)"
    }
    
    /// Winamp Options ▸ "Convert %20 / underscore to space in titles", for titles that are file names (untagged).
    static func fileNameTitle(_ title: String) -> String {
        let state = PersistenceManager.shared.state
        var result = title
        if state.convertPercent20 { result = result.replacingOccurrences(of: "%20", with: " ") }
        if state.convertUnderscore { result = result.replacingOccurrences(of: "_", with: " ") }
        return result
    }
    
    public var displayName: String { TrackItem.displayName(artist: artist, title: title) }
    
    /// Placeholder older versions stored for untagged files; treated as "no artist".
    public static let legacyUnknownArtist = "Unknown Artist"
    
    /// Reads title/artist tags. Without tags the artist stays empty and the title is the file name,
    /// like Winamp: no guessing from separators, because file names don't follow one order
    /// ("Song - Artist - Cover [id]", "Song ｜ Artist ｜ Cover [id]", "Artist - Song", ...).
    public static func resolveArtistAndTitle(from url: URL) async -> (artist: String, title: String) {
        let fileBaseName = url.deletingPathExtension().lastPathComponent
        guard url.isFileURL else { return ("", fileBaseName) }
        if PluginConversion.needsConversion(url), let info = await PluginConversion.info(for: url), !info.title.isEmpty {
            return (TextEncoding.repairCyrillic(info.artist), TextEncoding.repairCyrillic(info.title))
        }
        // A file a plug-in converted (module, WMA, APE...): its tags are in the converted copy, once played
        let tagged = PluginConversion.needsConversion(url) ? (PluginConversion.cachedOutput(for: url) ?? url) : url
        let meta = await AudioMetadataService.shared.readTagsAndLength(from: tagged)
        return await names(from: meta, original: url)
    }

    private static func names(from meta: AudioFileMetadata, original url: URL) async -> (artist: String, title: String) {
        let fileBaseName = url.deletingPathExtension().lastPathComponent
        let artist = meta.id3v2.artist.isEmpty ? meta.id3v1.artist : meta.id3v2.artist
        var title = meta.id3v2.title.isEmpty ? meta.id3v1.title : meta.id3v2.title
        if title.isEmpty || title == meta.url.deletingPathExtension().lastPathComponent { title = fileBaseName }
        if title == fileBaseName, artist.isEmpty, let named = await AudioCD.name(for: url) {
            return named // audio CD track: MusicBrainz name
        }
        if title == fileBaseName {
            // Names extracted from old ZIP/CD rips may themselves be CP1251 mojibake
            title = TextEncoding.repairCyrillic(fileBaseName)
        }
        return (artist, title)
    }
    
    public static func resolveMetadataAsync(from url: URL) async -> (duration: TimeInterval, artist: String, title: String) {
        let isSecurityScoped = url.startAccessingSecurityScopedResource()
        defer {
            if isSecurityScoped {
                url.stopAccessingSecurityScopedResource()
            }
        }
        if url.isFileURL, !MIDIRenderer.isMIDI(url), !PluginConversion.needsConversion(url) {
            let metadata = await AudioMetadataService.shared.readTagsAndLength(from: url)
            let (artist, title) = await names(from: metadata, original: url)
            let seconds = metadata.techInfo.duration
            return (seconds > 0 ? seconds : await fallbackDuration(url), artist, title)
        }
        async let duration = resolveDuration(from: url)
        let (artist, title) = await resolveArtistAndTitle(from: url)
        return (await duration, artist, title)
    }
    
    public var formattedDuration: String {
        guard duration > 0 else { return "0:00" }
        return PlaylistModel.formatTime(duration)
    }
    
    public func formattedTitle(with index: Int) -> String {
        PersistenceManager.shared.state.showNumbersInPlaylist ? "\(index). \(displayName)" : displayName
    }
}

public class PlaylistModel: ObservableObject {
    /// Not @Published: its setter copies the whole array on every change, 3 ms per tag read in a 19 000-track list.
    /// A didSet that doesn't read oldValue lets `tracks[i] = ...` and `append` work in place.
    public private(set) var tracks: [TrackItem] = [] {
        didSet {
            objectWillChange.send()
            cachedTotalDuration = nil
            cachedRunningTimeMessage = nil
            scheduleAutosave()
            onTracksChanged?()
        }
    }
    /// Called on every change to `tracks` (also each tag read in the background): keep it cheap
    public var onTracksChanged: (() -> Void)?
    /// Plug-ins that follow the selection (`playlist.selection`)
    public var onSelectionChanged: (() -> Void)?
    /// Set on the player's playlist: changes reach playlist.json shortly after, so a crash or a kill doesn't lose them
    public var autosaves = false
    private var autosaveScheduled = false

    private func scheduleAutosave() {
        guard autosaves, !autosaveScheduled else { return }
        autosaveScheduled = true
        DispatchQueue.main.asyncAfter(deadline: .now() + AppConstants.Playlist.autosaveDelay) { [weak self] in
            self?.flushAutosave()
        }
    }

    func flushAutosave() {
        // An untouched playlist might be empty because reading the saved file failed.
        guard autosaveScheduled else { return }
        autosaveScheduled = false
        PersistenceManager.shared.savePlaylist(tracks)
    }
    @Published public var currentIndex: Int? = nil {
        didSet {
            if selectedIndices.isEmpty { cachedRunningTimeMessage = nil }
            if !isUpdatingShuffle { alignShuffleToCurrent() }
        }
    }
    @Published public var selectedIndices: Set<Int> = [] {
        didSet {
            cachedRunningTimeMessage = nil
            if selectedIndices != oldValue { onSelectionChanged?() }
        }
    }

    private var cachedTotalDuration: TimeInterval?
    private var cachedRunningTimeMessage: String?
    
    @Published public var isShuffle: Bool = false {
        didSet { if isShuffle != oldValue { rebuildShuffleOrder() } }
    }
    @Published public var isRepeat: Bool = false
    
    private let playQueue = yarixamp_queue_new()!
    deinit { yarixamp_queue_free(playQueue) }
    private var isUpdatingShuffle = false
    
    public init() {}
    
    public var currentTrack: TrackItem? {
        guard let idx = currentIndex, idx >= 0, idx < tracks.count else { return nil }
        return tracks[idx]
    }
    
    public var totalDuration: TimeInterval {
        if let cachedTotalDuration { return cachedTotalDuration }
        let duration = tracks.reduce(0) { $0 + $1.duration }
        cachedTotalDuration = duration
        return duration
    }
    
    public var selectedDuration: TimeInterval {
        if selectedIndices.isEmpty {
            if let cur = currentTrack {
                return cur.duration
            }
            return 0
        }
        return selectedIndices.reduce(0) { sum, idx in
            if idx >= 0 && idx < tracks.count {
                return sum + tracks[idx].duration
            }
            return sum
        }
    }
    
    public static func formatTime(_ seconds: TimeInterval) -> String {
        let total = Int(seconds)
        let hours = total / 3600
        let mins = (total % 3600) / 60
        let secs = total % 60
        if hours > 0 {
            return String(format: "%d:%02d:%02d", hours, mins, secs)
        } else {
            return String(format: "%d:%02d", mins, secs)
        }
    }
    
    public var formattedTotalDuration: String {
        PlaylistModel.formatTime(totalDuration)
    }
    
    public var runningTimeMessage: String {
        if let cachedRunningTimeMessage { return cachedRunningTimeMessage }
        let selStr = PlaylistModel.formatTime(selectedDuration)
        let message = "\(selStr)/\(formattedTotalDuration)"
        cachedRunningTimeMessage = message
        return message
    }
    
    // MARK: - Mutating Methods
    public func add(track: TrackItem) {
        tracks.append(track)
        if currentIndex == nil {
            currentIndex = 0
        }
        syncShuffleOrder()
        prefetchMetadata(for: [track.id])
    }
    
    public func add(tracks newTracks: [TrackItem]) {
        tracks.append(contentsOf: newTracks)
        if currentIndex == nil && !tracks.isEmpty {
            currentIndex = 0
        }
        syncShuffleOrder()
        prefetchMetadata(for: newTracks.map { $0.id })
    }
    
    /// Inserts tracks before `index` (clamped; `tracks.count` = append), keeping the current track,
    /// selection and shuffle order pointing at the same songs. Used for drops into the playlist.
    public func insert(tracks newTracks: [TrackItem], at index: Int) {
        guard !newTracks.isEmpty else { return }
        let plan = yarixamp_insertion(tracks.count, currentIndex ?? -1, max(0, index), newTracks.count)
        guard (0...tracks.count).contains(plan.position) else { return }
        tracks.insert(contentsOf: newTracks, at: plan.position)
        currentIndex = plan.current
        selectedIndices = Set(plan.position..<(plan.position + newTracks.count))
        syncShuffleOrder()
        prefetchMetadata(for: newTracks.map { $0.id })
    }
    
    public func updateTrack(id: UUID, duration: TimeInterval? = nil, artist: String? = nil, title: String? = nil) {
        guard let idx = tracks.firstIndex(where: { $0.id == id }) else { return }
        updateTrack(at: idx, duration: duration, artist: artist, title: title)
    }
    
    public func updateTrack(url: URL, duration: TimeInterval? = nil, artist: String? = nil, title: String? = nil) {
        guard let idx = tracks.firstIndex(where: { $0.url == url }) else { return }
        updateTrack(at: idx, duration: duration, artist: artist, title: title)
    }
    
    public func updateTrack(at index: Int, duration: TimeInterval? = nil, artist: String? = nil, title: String? = nil) {
        guard index >= 0, index < tracks.count else { return }
        let old = tracks[index]
        let newDuration = (duration != nil && duration! > 0) ? duration! : old.duration
        let newArtist = (artist != nil && !artist!.isEmpty && artist != TrackItem.legacyUnknownArtist) ? artist! : old.artist
        let newTitle = (title != nil && !title!.isEmpty) ? title! : old.title
        
        guard newDuration != old.duration || newArtist != old.artist || newTitle != old.title else { return }
        
        tracks[index] = TrackItem(
            id: old.id,
            url: old.url,
            title: newTitle,
            artist: newArtist,
            duration: newDuration
        )
    }
    
    /// Re-reads tags of playlists saved by older versions, which stored "Unknown Artist" for untagged files
    /// and split file names on " - " (often putting the song name into the artist field).
    /// Runs off the main thread; returns immediately.
    public func migrateLegacyFileNameMetadata(completion: (() -> Void)? = nil) {
        let suspects = tracks.filter { track in
            guard track.url.isFileURL else { return false }
            let base = track.url.deletingPathExtension().lastPathComponent
            return track.artist == TrackItem.legacyUnknownArtist || "\(track.artist) - \(track.title)" == base
        }
        guard !suspects.isEmpty else {
            completion?()
            return
        }
        Task.detached(priority: .utility) { [weak self] in
            var resolved: [(UUID, (artist: String, title: String))] = []
            for track in suspects {
                resolved.append((track.id, await TrackItem.resolveArtistAndTitle(from: track.url)))
            }
            guard let model = self else { return }
            let finalResolved = resolved
            await MainActor.run {
                model.applyMigratedMetadata(finalResolved)
                completion?()
            }
        }
    }
    
    private func applyMigratedMetadata(_ resolved: [(UUID, (artist: String, title: String))]) {
        for (id, meta) in resolved {
            guard let idx = tracks.firstIndex(where: { $0.id == id }) else { continue }
            let old = tracks[idx]
            tracks[idx] = TrackItem(id: old.id, url: old.url, title: meta.title, artist: meta.artist, duration: old.duration)
        }
        flushAutosave()
    }
    
    public func setTrack(at index: Int, _ track: TrackItem) {
        guard index >= 0, index < tracks.count else { return }
        tracks[index] = track
    }
    
    /// Tracks waiting for their tags and length, read a few at a time in playlist order. (A task per added batch
    /// opened every folder of a dropped music share at once.)
    private var prefetchQueue: ArraySlice<TrackItem> = []
    private var prefetchReaders = 0

    public func prefetchMetadata(for ids: [UUID]) {
        let ids = Set(ids)
        // A plug-in's entry has no file to read: its title would become a part of its address
        prefetchQueue += tracks.filter { $0.duration <= 0 && !$0.url.isPluginEntry && ids.contains($0.id) }
        while prefetchReaders < AppConstants.Audio.metadataReaderLimit, prefetchReaders < prefetchQueue.count {
            prefetchReaders += 1
            Task { @MainActor [weak self] in
                while let target = self?.prefetchQueue.popFirst() {
                    let resolved = await TrackItem.resolveMetadataAsync(from: target.url)
                    self?.updateTrack(id: target.id, duration: resolved.duration, artist: resolved.artist, title: resolved.title)
                }
                self?.prefetchReaders -= 1
            }
        }
    }
    
    /// Moves the waiting tracks of these rows to the front of the queue: what is on screen gets its length first,
    /// wherever the list is scrolled to, as in Winamp.
    public func prefetchFirst(_ rows: Range<Int>) {
        guard !prefetchQueue.isEmpty else { return }
        let ids = Set(tracks[rows.clamped(to: 0..<tracks.count)].lazy.filter { $0.duration <= 0 }.map(\.id))
        let shown = prefetchQueue.filter { ids.contains($0.id) }
        guard !shown.isEmpty else { return }
        prefetchQueue = ArraySlice(shown + prefetchQueue.filter { !ids.contains($0.id) })
    }
    
    private func edit(_ action: UInt32, rows: Set<Int>, destination: Int = 0) {
        guard !rows.isEmpty, rows.allSatisfy(tracks.indices.contains),
              (0...tracks.count).contains(destination) else { return }
        let marked: [UInt8] = tracks.indices.map { rows.contains($0) ? 1 : 0 }
        var order = Array(repeating: 0, count: tracks.count)
        let count = yarixamp_edit(marked, marked.count, action, destination, &order)
        guard count >= 0, count <= order.count else { return }
        let kept = order.prefix(count)
        let current = currentIndex
        let selection = action == YARIXAMP_REMOVE ? selectedIndices.subtracting(rows) : rows
        tracks = kept.map { tracks[$0] }
        selectedIndices = action == YARIXAMP_CROP ? [] : Set(kept.indices.filter { selection.contains(kept[$0]) })
        if action == YARIXAMP_CROP {
            currentIndex = tracks.isEmpty ? nil : 0
        } else if let current {
            // When the playing row disappears, choose its successor or the final survivor.
            currentIndex = kept.firstIndex(of: current) ?? kept.firstIndex { $0 > current } ?? kept.indices.last
        }
        syncShuffleOrder()
        if action == YARIXAMP_MOVE { flushAutosave() }
    }

    public func remove(at index: Int) { remove(rows: [index]) }

    func remove(rows: Set<Int>) { edit(YARIXAMP_REMOVE, rows: rows) }

    public func removeSelected() {
        remove(rows: selectedIndices.intersection(tracks.indices))
        selectedIndices.removeAll()
    }

    static func canTrashFile(_ url: URL) -> Bool {
        // A CUE or chiptune entry names only one track in a shared file.
        guard url.isFileURL, url.fragment == nil else { return false }
        return (try? url.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile) == true
    }
    
    public func crop() { edit(YARIXAMP_CROP, rows: selectedIndices) }

    /// How many times the list was cleared: a folder still being added checks it to stop
    public private(set) var clearCount = 0

    public func clear() {
        clearCount += 1
        prefetchQueue = []
        tracks.removeAll()
        selectedIndices.removeAll()
        currentIndex = nil
        syncShuffleOrder()
    }
    
    /// Reorders the specified tracks and inserts them at destinationIndex
    public func moveTracks(from sourceIndices: Set<Int>, to destinationIndex: Int) {
        edit(YARIXAMP_MOVE, rows: sourceIndices, destination: destinationIndex)
    }

    // MARK: - Selection
    public func selectAll() {
        selectedIndices = Set(0..<tracks.count)
    }
    
    public func selectNone() {
        selectedIndices.removeAll()
    }
    
    public func invertSelection() {
        let all = Set(0..<tracks.count)
        selectedIndices = all.subtracting(selectedIndices)
    }
    
    @discardableResult
    public func removeDeadFiles() -> Int {
        let beforeCount = tracks.count
        tracks.removeAll { track in
            track.url.isFileURL && !FileManager.default.fileExists(atPath: track.url.path)
        }
        if let cur = currentIndex, cur >= tracks.count {
            currentIndex = tracks.isEmpty ? nil : tracks.count - 1
        }
        selectedIndices.removeAll()
        syncShuffleOrder()
        return beforeCount - tracks.count
    }
    
    @discardableResult
    public func removeDuplicates() -> Int {
        guard let data = try? JSONEncoder().encode(tracks.map { $0.url.absoluteString }) else { return 0 }
        let result = data.withUnsafeBytes { yarixamp_unique($0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
        guard let json = result.copiedData(), let order = try? JSONDecoder().decode([Int].self, from: json),
              order.allSatisfy(tracks.indices.contains) else { return 0 }
        let removed = tracks.count - order.count
        let playing = currentTrack?.url.absoluteString
        tracks = order.map { tracks[$0] }
        currentIndex = playing.flatMap { url in tracks.firstIndex { $0.url.absoluteString == url } }
        selectedIndices.removeAll()
        syncShuffleOrder()
        return removed
    }

    // MARK: - Sorting
    private struct SortKeys {
        let values: [String]
        let natural: Bool
    }

    private func sort(by key: KeyPath<TrackItem, String>, natural: Bool = false) {
        guard tracks.count > 1 else { return }
        let keys = SortKeys(values: tracks.map { $0[keyPath: key] }, natural: natural)
        var order = Array(repeating: 0, count: tracks.count)
        let count = tracks.count
        // Keep the system locale and Finder's numeric ordering for paths.
        let sorted = withUnsafePointer(to: keys) { context in
            yarixamp_sort(&order, count, context) { pointer, a, b in
                let keys = pointer!.assumingMemoryBound(to: SortKeys.self).pointee
                let lhs = keys.values[a], rhs = keys.values[b]
                let comparison = keys.natural ? lhs.localizedStandardCompare(rhs) : lhs.localizedCaseInsensitiveCompare(rhs)
                return Int32(comparison.rawValue)
            }
        }
        guard sorted else { return }
        let current = currentIndex
        let selected = selectedIndices
        tracks = order.map { tracks[$0] }
        selectedIndices = Set(order.indices.filter { selected.contains(order[$0]) })
        currentIndex = current.flatMap { order.firstIndex(of: $0) }
        syncShuffleOrder()
    }

    public func sortByTitle() { sort(by: \.title) }
    public func sortByFilename() { sort(by: \.url.lastPathComponent) }
    public func sortByPath() { sort(by: \.url.path, natural: true) }

    /// Winamp "Read extended info on selection": re-reads tags and durations of the given tracks in the background.
    public func refreshMetadata(at indices: [Int], completion: (() -> Void)? = nil) {
        let targets = indices.filter { $0 >= 0 && $0 < tracks.count }.map { tracks[$0] }.filter { $0.url.isFileURL }
        guard !targets.isEmpty else {
            completion?()
            return
        }
        Task.detached(priority: .utility) { [weak self] in
            var resolved: [(UUID, (artist: String, title: String))] = []
            var durations: [UUID: TimeInterval] = [:]
            for track in targets {
                resolved.append((track.id, await TrackItem.resolveArtistAndTitle(from: track.url)))
                durations[track.id] = await TrackItem.resolveDuration(from: track.url)
            }
            guard let model = self else { return }
            let finalResolved = resolved
            let finalDurations = durations
            await MainActor.run {
                model.applyMigratedMetadata(finalResolved)
                for (id, duration) in finalDurations where duration > 0 {
                    model.updateTrack(id: id, duration: duration)
                }
                completion?()
            }
        }
    }
    
    public func reverse() {
        tracks.reverse()
        if let current = currentIndex {
            currentIndex = (tracks.count - 1) - current
        }
        syncShuffleOrder()
    }
    
    /// Winamp ⌥↑ / ⌥↓: move the selected tracks one place up (-1) or down (+1); selection and the
    /// current track move with them. Nothing happens when the block is already at that end.
    public func moveSelected(by offset: Int) {
        guard offset == -1 || offset == 1 else { return }
        edit(offset < 0 ? YARIXAMP_UP : YARIXAMP_DOWN, rows: selectedIndices)
    }

    public func randomize() {
        tracks.shuffle()
        currentIndex = tracks.isEmpty ? nil : 0
        rebuildShuffleOrder()
    }
    
    // MARK: - Navigation
    public var hasNext: Bool { yarixamp_queue_peek(playQueue, isRepeat, true) != 0 }

    public var peekNext: TrackItem? {
        let row = yarixamp_queue_peek(playQueue, isRepeat, false)
        return tracks.indices.contains(row) ? tracks[row] : nil
    }

    public func next() -> TrackItem? { navigate(back: false) }
    public func previous() -> TrackItem? { navigate(back: true) }

    private func navigate(back: Bool) -> TrackItem? {
        let rate = isShuffle ? PersistenceManager.shared.state.shuffleMorphRate : 1
        let row = yarixamp_queue_advance(playQueue, back, isRepeat, rate, UInt64.random(in: .min ... .max))
        guard tracks.indices.contains(row) else { return nil }
        isUpdatingShuffle = true
        currentIndex = row
        isUpdatingShuffle = false
        return tracks[row]
    }

    /// Winamp's shuffle morph rate: the next pass's order. 1 (fast) = a completely new order; lower rates keep
    /// more of the previous pass (each pass "a slight variation of the same playlist" at the slow end).
    static func morphedOrder(_ previous: [UUID], rate: Double) -> [UUID] {
        var order = Array(previous.indices)
        order.withUnsafeMutableBufferPointer {
            yarixamp_shuffle($0.baseAddress, $0.count, rate, UInt64.random(in: .min ... .max))
        }
        return order.map { previous[$0] }
    }

    private func rebuildShuffleOrder() { syncShuffleOrder(reset: true) }

    private func syncShuffleOrder(reset: Bool = false) {
        let ids = isShuffle ? tracks.map { $0.id.uuid } : []
        ids.withUnsafeBytes {
            yarixamp_queue_sync(playQueue, $0.baseAddress, tracks.count, currentIndex ?? -1,
                                isShuffle, reset, UInt64.random(in: .min ... .max))
        }
    }

    private func alignShuffleToCurrent() {
        if var id = currentTrack?.id.uuid {
            yarixamp_queue_select(playQueue, currentIndex ?? -1, &id)
        } else {
            yarixamp_queue_select(playQueue, -1, nil)
        }
    }
}
