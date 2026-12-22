import Foundation
import YarixAmpCore

/// One entry of the Media Library, with Winamp's columns: Artist, Title, Album, Length, Track #, Genre, Year, Filename.
public struct MediaLibraryItem: Codable, Identifiable, Hashable {
    public var url: URL
    public var title: String
    public var artist: String = ""
    public var album: String = ""
    /// From files, the database and servers: a length no clock can show counts as unknown
    public var length: TimeInterval = 0 {
        didSet { if !(length.isFinite && abs(length) < AppConstants.Audio.maxTrackSeconds) { length = 0 } }
    }
    public var trackNumber: Int = 0
    public var genre: String = ""
    public var year: String = ""
    public var comment: String = ""
    public var isVideo: Bool = false
    /// The file's modification time (reference-date seconds) when its tags were read: Rescan skips it while unchanged
    public var modified: TimeInterval?
    public var id: String { url.isFileURL ? url.standardizedFileURL.path : url.absoluteString }

    public var track: TrackItem { TrackItem(url: url, title: title, artist: artist, duration: length) }
}

/// A user view (Library ▸ Add new view): a query shown as a simple list or as an artist / album browser.
public struct LibraryView: Codable, Identifiable, Hashable {
    public var id = UUID()
    public var name: String
    public var query: String
    public var artistAlbumBrowser: Bool = false
}

/// A playlist kept in the library (Library ▸ Playlists).
public struct LibraryPlaylist: Codable, Identifiable, Equatable {
    public var id = UUID()
    public var name: String
    public var tracks: [TrackItem]
}

/// Winamp's Media Library database: the files of the folders you added, saved views and playlists.
/// Stored in SQLite (Application Support/YarixAmp/library.sqlite) with one-time import from legacy library.json.
@MainActor
public final class MediaLibrary: ObservableObject {
    public static let shared = MediaLibrary(database: .shared)

    @Published public private(set) var items: [MediaLibraryItem] = []
    @Published public private(set) var folders: [URL] = []
    @Published public var views: [LibraryView] = []
    @Published public var playlists: [LibraryPlaylist] = []
    @Published public private(set) var scanningFolder: URL?
    @Published public private(set) var scannedCount = 0

    private let database: LibraryDatabase

    public init(database: LibraryDatabase) {
        self.database = database
        let snap = database.loadLibrary()
        items = snap.items
        folders = snap.folders
        views = snap.views
        playlists = snap.playlists
        if views.isEmpty { views = MediaLibrary.defaultViews }
    }

    /// Local Media ▸ Audio / Video, as Winamp ships them.
    static let defaultViews = [
        LibraryView(name: "Audio", query: "type = 0", artistAlbumBrowser: true),
        LibraryView(name: "Video", query: "type = 1"),
    ]

    public func save() {
        database.saveLibrary(items: items, folders: folders, views: views, playlists: playlists)
    }

    // MARK: Folders and scanning

    /// Library ▸ Add directory to library: remembers the folder and adds its audio files.
    public func addDirectory(_ folder: URL) async {
        let folder = folder.standardizedFileURL
        let isNew = !folders.contains(folder)
        if isNew { folders.append(folder) }
        await scan(folder, remember: isNew)
    }

    /// Re-reads every library folder: new files are added, tags of changed files refreshed (unchanged ones are skipped).
    public func rescan() async {
        for folder in folders {
            if Task.isCancelled { break }
            await scan(folder)
        }
    }

    /// A NAS share of 19,000 tracks takes two minutes to walk and ten to read (issue #20): tracks show up a batch at a time
    /// and are saved along the way, so the Library isn't blank for minutes and quitting midway keeps what was read
    nonisolated static let scanBatch = yarixamp_scan_batch()
    /// A save rewrites the whole library, so a scan saves at most this often
    static let scanSaveInterval: TimeInterval = 30

    private func scan(_ folder: URL, remember: Bool = false) async {
        scanningFolder = folder
        scannedCount = 0
        var saved = Date()
        var dirty = remember
        for await files in Self.audioFileBatches(in: folder, index: currentIndex()) {
            let changed = files.filter(\.changed)
            if !changed.isEmpty {
                merge(await Self.readItems(changed))
                dirty = true
            }
            scannedCount += files.count
            if dirty && Date().timeIntervalSince(saved) > Self.scanSaveInterval { save(); saved = Date() }
        }
        scanningFolder = nil
        if dirty { sortAndSave() }
    }

    // Rust synchronizes the scanner's timestamp lookups with main-thread row updates.
    final class Index: @unchecked Sendable {
        let handle = yarixamp_index_new()!
        deinit { yarixamp_index_free(handle) }

        func upsert(_ item: MediaLibraryItem, append: Int) -> Int {
            yarixamp_index_upsert(handle, item.id, item.modified ?? .nan, append)
        }
    }

    private var index: Index?

    private func currentIndex() -> Index {
        if let index { return index }
        let fresh = Index()
        for (position, item) in items.enumerated() { _ = fresh.upsert(item, append: position) }
        index = fresh
        return fresh
    }

    private func merge(_ read: [MediaLibraryItem]) {
        let index = currentIndex()
        func apply(to updated: inout [MediaLibraryItem]) {
            for item in read {
                let position = index.upsert(item, append: updated.count)
                if position == updated.count { updated.append(item) }
                else if updated.indices.contains(position) { updated[position] = item }
            }
        }
        apply(to: &items)
    }

    struct ScannedFile: Decodable, Sendable {
        let path: String
        let modified: Double?
        let changed: Bool
    }

    nonisolated static func audioFileBatches(in folder: URL, index: Index = Index()) -> AsyncStream<[ScannedFile]> {
        AsyncStream { continuation in
            let walk = Task.detached(priority: .utility) {
                defer { continuation.finish(); withExtendedLifetime(index) {} }
                guard folder.isFileURL, let extensions = try? JSONEncoder().encode(AppConstants.Audio.supportedExtensions) else { return }
                let formats = String(decoding: extensions, as: UTF8.self)
                withUnsafePointer(to: continuation) { pointer in
                    _ = yarixamp_scan(index.handle, folder.path, formats, pointer, { Task.isCancelled }) { context, buffer in
                        guard let bytes = buffer.copiedData(), let context, !Task.isCancelled,
                              let files = try? JSONDecoder().decode([ScannedFile].self, from: bytes) else { return false }
                        let sink = context.assumingMemoryBound(to: AsyncStream<[ScannedFile]>.Continuation.self).pointee
                        if case .terminated = sink.yield(files) { return false }
                        return true
                    }
                }
            }
            continuation.onTermination = { _ in walk.cancel() }
        }
    }

    /// A file's modification time as `MediaLibraryItem.modified` keeps it
    nonisolated static func modified(_ url: URL) -> TimeInterval? {
        (try? url.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate?.timeIntervalSinceReferenceDate
    }

    /// Tags and length of each file, a few files at a time.
    nonisolated static func readItems(_ files: [URL]) async -> [MediaLibraryItem] {
        await readItems(files.map { ScannedFile(path: $0.path, modified: modified($0), changed: true) })
    }

    nonisolated private static func readItems(_ files: [ScannedFile]) async -> [MediaLibraryItem] {
        await withTaskGroup(of: MediaLibraryItem?.self) { group in
            var results: [MediaLibraryItem] = []
            var next = 0
            func add(_ file: ScannedFile) { group.addTask { await item(for: file) } }
            while next < min(AppConstants.Audio.metadataReaderLimit, files.count) { add(files[next]); next += 1 }
            while let result = await group.next() {
                if let result { results.append(result) }
                if next < files.count { add(files[next]); next += 1 }
            }
            return results
        }
    }

    nonisolated private static func item(for file: ScannedFile) async -> MediaLibraryItem? {
        let url = URL(fileURLWithPath: file.path, isDirectory: false)
        let meta = await AudioMetadataService.shared.readTagsAndLength(from: url)
        let v2 = meta.id3v2, v1 = meta.id3v1
        let fileName = url.deletingPathExtension().lastPathComponent
        func pick(_ a: String, _ b: String) -> String { !a.isEmpty ? a : (ID3v1Tag.isPlaceholder(b) ? "" : b) }
        var item = MediaLibraryItem(url: url, title: pick(v2.title, v1.title))
        if item.title.isEmpty || item.title == fileName { item.title = fileName }
        item.artist = pick(v2.artist, v1.artist)
        item.album = pick(v2.album, v1.album)
        item.genre = v2.genre.isEmpty && v1.genreIndex < ID3Genre.allGenres.count ? ID3Genre.name(for: v1.genreIndex) : v2.genre
        item.year = pick(v2.year, v1.year)
        item.comment = pick(v2.comment, v1.comment)
        item.trackNumber = Int(v2.trackNumber.split(separator: "/").first ?? "") ?? Int(v1.trackNumber)
        item.length = MIDIRenderer.isMIDI(url) && meta.techInfo.formatDescription != "MIDI"
            ? MIDIRenderer.duration(of: url) : meta.techInfo.duration
        item.isVideo = VideoController.isVideo(url)
        item.modified = file.modified
        return item
    }

    /// Library ▸ Compact library: forget files that no longer exist. Returns how many were removed.
    @discardableResult
    public func compact() -> Int {
        let before = items.count
        index = nil
        items.removeAll { $0.url.isFileURL && yarixamp_missing_file($0.url.path) }
        save()
        return before - items.count
    }

    /// Adds tracks directly (dropped files, extracted CD tracks).
    public func add(_ newItems: [MediaLibraryItem]) {
        merge(newItems)
        sortAndSave()
    }

    private func sortAndSave() {
        index = nil
        items.sort { $0.id.localizedStandardCompare($1.id) == .orderedAscending }
        save()
    }

    // MARK: Search and views

    /// The search box: every word must appear in artist, title, album, genre or file name.
    public static func filter(_ items: [MediaLibraryItem], search: String) -> [MediaLibraryItem] {
        LibraryQuery.filter(items, search: search)
    }

    public func items(for view: LibraryView?) -> [MediaLibraryItem] {
        guard let view, let query = try? LibraryQuery.parse(view.query) else { return items }
        return items.filter(query.matches)
    }

    // MARK: Playlists

    /// Library ▸ Remove from library: forgets the items; the files stay on disk.
    public func remove(_ ids: Set<String>) {
        index = nil
        items.removeAll { ids.contains($0.id) }
        save()
    }

    public func createPlaylist(named name: String, tracks: [TrackItem] = []) {
        playlists.append(LibraryPlaylist(name: name, tracks: tracks))
        save()
    }

    public func removePlaylist(_ id: UUID) {
        playlists.removeAll { $0.id == id }
        save()
    }
}
