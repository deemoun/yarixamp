import AVFoundation

// ReplayGain decides each track's level; YarixAmp only applies it. Before a file plays YarixAmp sends `prepare` and waits
// 0.3 s for the `gain` answer, so the track starts at its level, crossfades included. The level comes from the file's
// ReplayGain tags or, for a file without them, from a loudness measurement (EBU R128 / ITU-R BS.1770) kept in
// `hello.cache`. Files are never written. The playlist (`playlist.read`) gives the order to measure ahead in and, in
// Album mode, the albums of files without tags: the tracks of one folder with the same album name.

private enum Constants {
    static let modeKey = "mode"
    static let albumMode = "Album"
    static let untaggedKey = "untagged"
    static let measureChoice = "Measure loudness"
    static let cacheFile = "loudness.json"
    /// ReplayGain 2.0 reference: measured files play level with tagged ones
    static let referenceLUFS = -18.0
    /// A full measurement that differs less from the quick estimate is not worth a step in volume
    static let correctionDB = 0.5
    /// The quick estimate YarixAmp gets in time: this many pieces of this length spread over the file
    static let estimatePieces = 10
    static let estimatePieceSeconds = 3.0
    /// Files after the asked one that are measured ahead: in the playlist, or in its folder in Finder order
    static let lookahead = 20
    /// Block loudness is kept per file in steps of 1/10 LU, enough to gate an album's blocks together
    static let binsPerLU = 10.0
    /// Files the last answers are kept for, as YarixAmp keeps them: re-answered when a setting changes
    static let recentFiles = 8
    static let audioExtensions: Set<String> = ["mp3", "m4a", "m4b", "aac", "flac", "wav", "aif", "aiff", "aifc", "caf"]
}

// MARK: - Loudness (ITU-R BS.1770-4)

/// K-weighting: a high shelf and a high pass, coefficients for any sample rate (as libebur128 derives them)
private struct Biquad {
    let b0, b1, b2, a1, a2: Double
    var z1 = 0.0, z2 = 0.0

    static func kWeighting(sampleRate fs: Double) -> [Biquad] {
        var k = tan(.pi * 1681.974450955533 / fs)
        var q = 0.7071752369554196
        let vh = pow(10, 3.999843853973347 / 20), vb = pow(vh, 0.4996667741545416)
        var a0 = 1 + k / q + k * k
        let shelf = Biquad(b0: (vh + vb * k / q + k * k) / a0, b1: 2 * (k * k - vh) / a0, b2: (vh - vb * k / q + k * k) / a0,
                           a1: 2 * (k * k - 1) / a0, a2: (1 - k / q + k * k) / a0)
        k = tan(.pi * 38.13547087602444 / fs)
        q = 0.5003270373238773
        a0 = 1 + k / q + k * k
        let highPass = Biquad(b0: 1, b1: -2, b2: 1, a1: 2 * (k * k - 1) / a0, a2: (1 - k / q + k * k) / a0)
        return [shelf, highPass]
    }

    mutating func process(_ x: Double) -> Double {
        let y = b0 * x + z1
        z1 = b1 * x - a1 * y + z2
        z2 = b2 * x - a2 * y
        return y
    }
}

/// BS.1770 channel weights: surrounds 1.41, LFE left out, the rest 1. A mono file plays on both speakers: dual mono,
/// as rsgain counts it. A layout YarixAmp can't read weighs every channel 1.
private func channelWeights(_ format: AVAudioFormat) -> [Double] {
    let count = Int(format.channelCount)
    if count == 1 { return [2] }
    let even = Array(repeating: 1.0, count: count)
    guard let layout = format.channelLayout?.layout else { return even }
    /// The channel descriptions follow the struct's head; there are `mNumberChannelDescriptions` of them
    func labels(_ full: UnsafePointer<AudioChannelLayout>) -> [AudioChannelLabel] {
        guard let offset = MemoryLayout<AudioChannelLayout>.offset(of: \AudioChannelLayout.mChannelDescriptions) else { return [] }
        let first = (UnsafeRawPointer(full) + offset).assumingMemoryBound(to: AudioChannelDescription.self)
        return (0..<Int(full.pointee.mNumberChannelDescriptions)).map { first[$0].mChannelLabel }
    }
    var found: [AudioChannelLabel] = []
    if layout.pointee.mChannelLayoutTag == kAudioChannelLayoutTag_UseChannelDescriptions {
        found = labels(layout)
    } else {
        var tag = layout.pointee.mChannelLayoutTag
        var size: UInt32 = 0
        let tagSize = UInt32(MemoryLayout<AudioChannelLayoutTag>.size)
        guard AudioFormatGetPropertyInfo(kAudioFormatProperty_ChannelLayoutForTag, tagSize, &tag, &size) == noErr else { return even }
        let full = UnsafeMutableRawPointer.allocate(byteCount: Int(size), alignment: MemoryLayout<AudioChannelLayout>.alignment)
        defer { full.deallocate() }
        guard AudioFormatGetProperty(kAudioFormatProperty_ChannelLayoutForTag, tagSize, &tag, &size, full) == noErr else { return even }
        found = labels(full.assumingMemoryBound(to: AudioChannelLayout.self))
    }
    guard found.count == count else { return even }
    return found.map { label in
        switch label {
        case kAudioChannelLabel_LFEScreen, kAudioChannelLabel_LFE2: 0
        case kAudioChannelLabel_LeftSurround, kAudioChannelLabel_RightSurround, kAudioChannelLabel_RearSurroundLeft,
             kAudioChannelLabel_RearSurroundRight, kAudioChannelLabel_LeftSurroundDirect, kAudioChannelLabel_RightSurroundDirect: 1.41
        default: 1
        }
    }
}

/// How far a track can be raised before its peak (linear, 1 = full scale) clips; an unknown peak: not at all
private func headroom(peak: Double?) -> Double {
    guard let peak, peak > 0 else { return 0 }
    return -20 * log10(peak)
}

private typealias Loudness = (lufs: Double, peak: Double, blocks: [Int: Int])

private func lufs(_ power: Double) -> Double { -0.691 + 10 * log10(power) }

/// Gating: absolute at -70 LUFS, then relative at 10 LU below the loudness of what passed; blocks as power and count
private func gatedLoudness(_ blocks: [(power: Double, count: Int)]) -> Double? {
    func mean(_ blocks: [(power: Double, count: Int)]) -> Double {
        blocks.reduce(0) { $0 + $1.power * Double($1.count) } / Double(blocks.reduce(0) { $0 + $1.count })
    }
    let audible = blocks.filter { $0.power > 0 && lufs($0.power) > -70 }
    guard !audible.isEmpty else { return nil }
    let threshold = lufs(mean(audible)) - 10
    return lufs(mean(audible.filter { lufs($0.power) > threshold }))
}

/// An album's loudness: the audible blocks of all its files gated together (not the mean of their LUFS), as rsgain
/// and foobar2000 do, from each file's block counts by loudness
private func albumLoudness(_ files: [[Int: Int]]) -> Double? {
    var counts: [Int: Int] = [:]
    for blocks in files { counts.merge(blocks, uniquingKeysWith: +) }
    return gatedLoudness(counts.map { bin, count in
        (pow(10, (-70 + (Double(bin) + 0.5) / Constants.binsPerLU + 0.691) / 10), count)
    })
}

/// Integrated loudness in LUFS, the sample peak and the audible blocks counted by loudness of the given pieces of the
/// file (start and length in seconds; nil = the whole file), or nil when the file can't be decoded or is silent
private func loudness(of path: String, pieces: [(start: Double, length: Double)]? = nil) -> Loudness? {
    guard let file = try? AVAudioFile(forReading: URL(fileURLWithPath: path)) else { return nil }
    let format = file.processingFormat
    let rate = format.sampleRate, channels = Int(format.channelCount)
    guard rate > 0, channels > 0, file.length > 0,
          let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 1 << 15) else { return nil }
    let weights = channelWeights(format)
    var peak = 0.0
    let step = AVAudioFramePosition(rate / 10) // 100 ms: blocks of 400 ms overlap by 75 %
    var blocks: [Double] = []
    let ranges: [(AVAudioFramePosition, AVAudioFramePosition)] = pieces?.map {
        (AVAudioFramePosition($0.start * rate), AVAudioFramePosition($0.length * rate))
    } ?? [(AVAudioFramePosition(0), file.length)]
    for (start, length) in ranges {
        guard start < file.length else { continue }
        file.framePosition = start
        var remaining = min(length, file.length - start)
        var filters = Array(repeating: Biquad.kWeighting(sampleRate: rate), count: channels)
        var sum = 0.0, counted: AVAudioFramePosition = 0
        var quarters: [Double] = []
        while remaining > 0 {
            buffer.frameLength = 0
            guard (try? file.read(into: buffer, frameCount: AVAudioFrameCount(min(remaining, 1 << 15)))) != nil,
                  buffer.frameLength > 0, let data = buffer.floatChannelData else { break }
            let frames = Int(buffer.frameLength)
            remaining -= AVAudioFramePosition(frames)
            for frame in 0..<frames {
                for channel in 0..<channels {
                    let x = Double(data[channel][frame])
                    peak = max(peak, abs(x))
                    let y = filters[channel][1].process(filters[channel][0].process(x))
                    sum += weights[channel] * y * y
                }
                counted += 1
                if counted == step {
                    quarters.append(sum / Double(step))
                    if quarters.count >= 4 { blocks.append(quarters.suffix(4).reduce(0, +) / 4) }
                    sum = 0
                    counted = 0
                }
            }
        }
    }
    guard let integrated = gatedLoudness(blocks.map { ($0, 1) }) else { return nil }
    var counts: [Int: Int] = [:]
    for block in blocks where block > 0 && lufs(block) > -70 { counts[Int((lufs(block) + 70) * Constants.binsPerLU), default: 0] += 1 }
    return (integrated, peak, counts)
}

/// A quick estimate from pieces spread over the file, made within YarixAmp's 0.3 s wait
private func estimatedLoudness(of path: String) -> Loudness? {
    guard let file = try? AVAudioFile(forReading: URL(fileURLWithPath: path)), file.processingFormat.sampleRate > 0 else { return nil }
    let duration = Double(file.length) / file.processingFormat.sampleRate
    let piece = Constants.estimatePieceSeconds, count = Double(Constants.estimatePieces)
    guard duration > piece * count * 2 else { return loudness(of: path) } // short: measure it all
    let spacing = duration / count
    return loudness(of: path, pieces: (0..<Constants.estimatePieces).map { (spacing * (Double($0) + 0.5) - piece / 2, piece) })
}

// MARK: - Tags

/// ReplayGain tags by lowercased name: ID3 `TXXX` (name in its description), Vorbis comments, iTunes freeform atoms
private func tags(of path: String) -> [String: String] {
    if path.lowercased().hasSuffix(".flac") { return flacTags(of: path) }
    var tags: [String: String] = [:]
    let done = DispatchSemaphore(value: 0)
    Task {
        for item in (try? await AVURLAsset(url: URL(fileURLWithPath: path)).load(.metadata)) ?? [] {
            let description = (try? await item.load(.extraAttributes))?[.info] as? String
            guard let name = (description ?? item.identifier?.rawValue)?.lowercased(), name.contains("replaygain"),
                  let value = try? await item.load(.stringValue) else { continue }
            tags[name] = value
        }
        done.signal()
    }
    done.wait()
    return tags
}

/// FLAC's Vorbis comments, read here: AVFoundation on macOS 14 reads none
private func flacTags(of path: String) -> [String: String] {
    guard let handle = FileHandle(forReadingAtPath: path) else { return [:] }
    defer { try? handle.close() }
    func read(_ count: Int) -> [UInt8]? {
        guard let data = try? handle.read(upToCount: count), data.count == count else { return nil }
        return [UInt8](data)
    }
    guard read(4)?.elementsEqual("fLaC".utf8) == true else { return [:] }
    while let header = read(4) {
        let length = Int(header[1]) << 16 | Int(header[2]) << 8 | Int(header[3])
        guard header[0] & 0x7F == 4 else {
            guard header[0] & 0x80 == 0, let offset = try? handle.offset(),
                  (try? handle.seek(toOffset: offset + UInt64(length))) != nil else { return [:] }
            continue
        }
        guard length > 0, let block = read(length) else { return [:] }
        var at = 0, tags: [String: String] = [:]
        func le32() -> Int? {
            guard at + 4 <= block.count else { return nil }
            defer { at += 4 }
            return Int(block[at]) | Int(block[at + 1]) << 8 | Int(block[at + 2]) << 16 | Int(block[at + 3]) << 24
        }
        guard let vendor = le32(), vendor <= block.count - at else { return [:] }
        at += vendor
        for _ in 0 ..< (le32() ?? 0) {
            guard let size = le32(), size <= block.count - at else { break }
            let entry = String(decoding: block[at ..< at + size], as: UTF8.self)
            at += size
            if let equals = entry.firstIndex(of: "="), entry[..<equals].lowercased().contains("replaygain") {
                tags[entry[..<equals].lowercased()] = String(entry[entry.index(after: equals)...])
            }
        }
        return tags
    }
    return [:]
}

/// "-7.25 dB", "+1.30 dB" or a bare number
private func decibels(_ text: String) -> Double? {
    let number = text.replacingOccurrences(of: "db", with: "", options: .caseInsensitive).trimmingCharacters(in: .whitespaces)
    return Double(number).flatMap { $0.isFinite ? $0 : nil }
}

/// Album mode falls back to the track gain and track mode to the album gain, as foobar2000 and Winamp 5 do; a gain
/// above 0 dB stops where the matching peak would clip (no peak tag: no boost). nil: the file has no ReplayGain tags
private func tagGain(_ tags: [String: String], album: Bool) -> Double? {
    func value(_ name: String) -> Double? {
        tags.first { $0.key.hasSuffix("replaygain_\(name)") }.flatMap { decibels($0.value) }
    }
    let order = album ? ["album", "track"] : ["track", "album"]
    guard let kind = order.first(where: { value("\($0)_gain") != nil }), let gain = value("\(kind)_gain") else { return nil }
    return min(gain, headroom(peak: value("\(kind)_peak")))
}

// MARK: - Measurement cache

/// A measured file, valid while its size and modification date stay the same; `lufs` nil: can't be measured
private struct Measurement: Codable {
    let size: Int
    let modified: Double
    let lufs: Double?
    /// Sample peak, 1 = full scale
    let peak: Double?
    /// Audible blocks counted by loudness (bin = (LUFS + 70) × 10), for album gain; missing in measurements made
    /// before album gain, which are measured again
    let blocks: [Int: Int]?

    var level: Double { lufs.map { min(Constants.referenceLUFS - $0, headroom(peak: peak)) } ?? 0 }
}

private func fileStamp(_ path: String) -> (size: Int, modified: Double)? {
    guard let attributes = try? FileManager.default.attributesOfItem(atPath: path),
          let size = attributes[.size] as? Int, let date = attributes[.modificationDate] as? Date else { return nil }
    return (size, date.timeIntervalSince1970)
}

// MARK: - Plug-in

/// All state lives on `state`; tags and quick estimates run side by side on `answering`, full measurements one
/// file at a time on `scanner`
final class ReplayGain {
    private let state = DispatchQueue(label: "replaygain.state")
    private let scanner = DispatchQueue(label: "replaygain.scanner", qos: .utility)
    /// Tags and quick estimates run side by side: a burst of skipped tracks is answered within YarixAmp's wait
    private let answering = DispatchQueue(label: "replaygain.answering", qos: .userInitiated, attributes: .concurrent)
    private var album = false
    private var measure = false
    private var cacheURL: URL?
    private var measured: [String: Measurement] = [:]
    /// Files YarixAmp asked about, newest last, with their tags and the last answer sent
    private var recent: [(path: String, tags: [String: String], answer: Double)] = []
    private var queue: [String] = []
    private var busy = false
    /// The playlist's local files in order, and each file's album (folder and album name) with the album's files
    private var playlist: [String] = []
    private var albumOf: [String: String] = [:]
    private var albums: [String: [String]] = [:]
    /// Files found to have ReplayGain tags: not measured, not part of a measured album
    private var tagged: Set<String> = []

    func handle(_ event: [String: Any]) {
        state.sync {
            switch event["event"] as? String {
            case "hello":
                if let cache = event["cache"] as? String {
                    cacheURL = URL(fileURLWithPath: cache).appendingPathComponent(Constants.cacheFile)
                    measured = cacheURL.flatMap { try? Data(contentsOf: $0) }
                        .flatMap { try? JSONDecoder().decode([String: Measurement].self, from: $0) } ?? [:]
                }
                apply(event["settings"])
            case "settings":
                apply(event["settings"])
            case "prepare":
                guard let path = event["url"] as? String else { break }
                prepare(path)
            case "playlist":
                read(event["tracks"] as? [[String: Any]] ?? [])
            default:
                break
            }
        }
    }

    private func apply(_ settings: Any?) {
        let settings = settings as? [String: Any]
        let (wasAlbum, wasMeasuring) = (album, measure)
        album = settings?[Constants.modeKey] as? String == Constants.albumMode
        measure = (settings?[Constants.untaggedKey] as? String ?? Constants.measureChoice) == Constants.measureChoice
        guard album != wasAlbum || measure != wasMeasuring else { return }
        if !measure { queue.removeAll() }
        // The playing file and the next one follow at once; a file still to measure answers when it's measured
        for item in recent {
            if let level = level(item.path, tags: item.tags) { send(item.path, level) } else { enqueue(item.path, first: true) }
            if measure, tagGain(item.tags, album: album) == nil { measureAhead(item.path) }
        }
    }

    private func read(_ tracks: [[String: Any]]) {
        var seen: Set<String> = []
        playlist = tracks.compactMap { $0["file"] as? String }.filter { seen.insert($0).inserted } // a CUE sheet: one file
        albumOf = [:]
        albums = [:]
        for track in tracks {
            guard let file = track["file"] as? String, let name = track["album"] as? String, !name.isEmpty, albumOf[file] == nil else { continue }
            let key = (file as NSString).deletingLastPathComponent + "\n" + name
            albumOf[file] = key
            albums[key, default: []].append(file)
        }
    }

    private func prepare(_ path: String) {
        answering.async { [self] in
            let found = tags(of: path)
            state.async { [self] in
                recent.removeAll { $0.path == path }
                recent.append((path, found, 0))
                if recent.count > Constants.recentFiles { recent.removeFirst() }
                if tagGain(found, album: false) == nil { tagged.remove(path) } else { tagged.insert(path) }
                if let level = level(path, tags: found) {
                    send(path, level)
                } else {
                    enqueue(path, first: true)
                    answering.async { [self] in
                        // Pieces don't see every peak: an estimate never raises a track, the full measurement may
                        let estimate = estimatedLoudness(of: path).map { min(0, gain($0.lufs)) } ?? 0
                        // A full measurement that finished meanwhile wins over the estimate
                        state.async { [self] in send(path, level(path, tags: found) ?? estimate) }
                    }
                }
                if measure, tagGain(found, album: album) == nil { measureAhead(path) }
            }
        }
    }

    /// The level from tags, from a measurement (in Album mode the album's once all of it is measured), or 0 when
    /// measuring is off; nil: still to measure
    private func level(_ path: String, tags: [String: String]) -> Double? {
        if let tagged = tagGain(tags, album: album) { return tagged }
        guard measure, let own = cached(path) else { return measure ? nil : 0 }
        return (album ? albumLevel(path) : nil) ?? own.level
    }

    /// Its album's level, capped by the album's highest peak; nil: no album or not all of it measured yet
    private func albumLevel(_ path: String) -> Double? {
        guard let key = albumOf[path], let files = albums[key]?.filter({ !tagged.contains($0) }), files.count > 1 else { return nil }
        let entries = files.compactMap(cached)
        guard entries.count == files.count, let lufs = albumLoudness(entries.compactMap(\.blocks)) else { return nil }
        return min(gain(lufs), headroom(peak: entries.compactMap(\.peak).max()))
    }

    private func gain(_ lufs: Double) -> Double { Constants.referenceLUFS - lufs }

    private func cached(_ path: String) -> Measurement? {
        guard let entry = measured[path], entry.lufs == nil || entry.blocks != nil, let stamp = fileStamp(path),
              entry.size == stamp.size, entry.modified == stamp.modified else { return nil }
        return entry
    }

    /// Answers a file YarixAmp still keeps; one it dropped would only get `not_found`
    private func send(_ path: String, _ level: Double) {
        guard let index = recent.firstIndex(where: { $0.path == path }) else { return }
        recent[index].answer = level
        let line = ["cmd": "gain", "url": path, "db": level] as [String: Any]
        guard var data = try? JSONSerialization.data(withJSONObject: line, options: [.sortedKeys]) else { return }
        data.append(0x0a)
        FileHandle.standardOutput.write(data)
    }

    // MARK: Measuring ahead

    private func enqueue(_ path: String, first: Bool) {
        guard measure, !tagged.contains(path), cached(path) == nil else { return }
        if first {
            queue.removeAll { $0 == path }
            queue.insert(path, at: 0)
        } else if !queue.contains(path) {
            queue.append(path)
        }
        next()
    }

    /// In Album mode the rest of its album first, then the files played after it: the next ones in the playlist, or
    /// in its folder when it isn't in the playlist
    private func measureAhead(_ path: String) {
        if album, let key = albumOf[path] { albums[key]?.forEach { enqueue($0, first: false) } }
        if let index = playlist.firstIndex(of: path) {
            playlist.dropFirst(index + 1).prefix(Constants.lookahead).forEach { enqueue($0, first: false) }
            return
        }
        let url = URL(fileURLWithPath: path)
        let folder = url.deletingLastPathComponent()
        guard let names = try? FileManager.default.contentsOfDirectory(atPath: folder.path) else { return }
        let audio = names.filter { Constants.audioExtensions.contains(($0 as NSString).pathExtension.lowercased()) }
            .sorted { $0.localizedStandardCompare($1) == .orderedAscending }
        guard let index = audio.firstIndex(of: url.lastPathComponent) else { return }
        audio.dropFirst(index + 1).prefix(Constants.lookahead).forEach {
            enqueue(folder.appendingPathComponent($0).path, first: false)
        }
    }

    private func next() {
        guard !busy, !queue.isEmpty else { return }
        busy = true
        let path = queue.removeFirst()
        let stamp = fileStamp(path)
        scanner.async { [self] in
            // A tagged file needs no measurement; it's checked again next time it's asked about
            let hasTags = tagGain(tags(of: path), album: false) != nil
            let result = hasTags ? nil : loudness(of: path)
            state.async { [self] in
                busy = false
                if hasTags { tagged.insert(path) }
                if let stamp, !hasTags {
                    measured[path] = Measurement(size: stamp.size, modified: stamp.modified, lufs: result?.lufs, peak: result?.peak,
                                                 blocks: result?.blocks)
                    save()
                }
                // This file, or the last one of an album, changes what recent files should play at
                for item in recent where measure && tagGain(item.tags, album: album) == nil {
                    if let level = level(item.path, tags: item.tags), abs(level - item.answer) >= Constants.correctionDB { send(item.path, level) }
                }
                next()
            }
        }
    }

    private func save() {
        guard let cacheURL, let data = try? JSONEncoder().encode(measured) else { return }
        try? FileManager.default.createDirectory(at: cacheURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? data.write(to: cacheURL, options: .atomic)
    }
}

// MARK: - Self-checks

/// A 1 kHz sine (-23 dBFS unless given) on the given channels, silence on the rest
private func writeSine(_ url: URL, rate: Double, layout: AVAudioChannelLayout, channels on: [Int], seconds: Double,
                       dBFS: Double = -23) -> Bool {
    let format = AVAudioFormat(standardFormatWithSampleRate: rate, channelLayout: layout)
    var settings: [String: Any] = [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: rate,
                                   AVNumberOfChannelsKey: format.channelCount, AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true]
    if format.channelCount > 2 { settings[AVChannelLayoutKey] = Data(bytes: layout.layout, count: MemoryLayout<AudioChannelLayout>.size) }
    guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(rate * seconds)),
          let file = try? AVAudioFile(forWriting: url, settings: settings) else { return false }
    buffer.frameLength = buffer.frameCapacity
    let amplitude = Float(pow(10, dBFS / 20))
    for channel in 0..<Int(format.channelCount) {
        for frame in 0..<Int(buffer.frameLength) {
            buffer.floatChannelData![channel][frame] = on.contains(channel)
                ? amplitude * Float(sin(2 * Double.pi * 1000 * Double(frame) / rate)) : 0
        }
    }
    return (try? file.write(from: buffer)) != nil
}

/// EBU Tech 3341 case 1: a 1 kHz stereo sine at -23 dBFS reads -23.0 ± 0.1 LUFS, at 44.1 and 48 kHz (70 s long, so
/// the estimate takes its pieces), with its peak; in 5.1 a surround weighs 1.41 (-24.5 LUFS) and LFE is left out; an
/// album of that sine and one 10 dB quieter, as long, gates their blocks together: -23 + 10·log10(0.55) = -25.6 LUFS
private func selfTest() -> Bool {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("gen_replaygain-\(getpid())")
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let stereo = AVAudioChannelLayout(layoutTag: kAudioChannelLayoutTag_Stereo)!
    let surround = AVAudioChannelLayout(layoutTag: kAudioChannelLayoutTag_MPEG_5_1_A)! // L R C LFE Ls Rs
    var passed = true
    for rate in [44_100.0, 48_000.0] {
        let url = folder.appendingPathComponent("sine-\(Int(rate)).caf")
        guard writeSine(url, rate: rate, layout: stereo, channels: [0, 1], seconds: 70),
              let full = loudness(of: url.path), let estimate = estimatedLoudness(of: url.path) else { return false }
        print("\(Int(rate)) Hz: \(full.lufs) LUFS, peak \(full.peak), estimate \(estimate.lufs)")
        passed = passed && abs(full.lufs + 23) <= 0.1 && abs(estimate.lufs + 23) <= 0.1 && abs(full.peak - pow(10, -23.0 / 20)) < 0.001
    }
    let back = folder.appendingPathComponent("surround.caf"), lfe = folder.appendingPathComponent("lfe.caf")
    guard writeSine(back, rate: 48_000, layout: surround, channels: [4], seconds: 10),
          writeSine(lfe, rate: 48_000, layout: surround, channels: [3], seconds: 10) else { return false }
    let surroundLUFS = loudness(of: back.path)?.lufs
    let quiet = folder.appendingPathComponent("quiet.caf"), loud = folder.appendingPathComponent("sine-48000.caf")
    guard writeSine(quiet, rate: 48_000, layout: stereo, channels: [0, 1], seconds: 70, dBFS: -33),
          let quietBlocks = loudness(of: quiet.path)?.blocks, let loudBlocks = loudness(of: loud.path)?.blocks,
          let albumLUFS = albumLoudness([loudBlocks, quietBlocks]) else { return false }
    print("album: \(albumLUFS) LUFS")
    print("5.1: left surround \(surroundLUFS.map { "\($0)" } ?? "none") LUFS, LFE only \(loudness(of: lfe.path) == nil ? "silent" : "heard")")
    // Tags: a boost stops where the peak would clip; without a peak tag there is none
    let tagged = [tagGain(["replaygain_track_gain": "+6 dB", "replaygain_track_peak": "0.8"], album: false),
                  tagGain(["replaygain_track_gain": "+6 dB"], album: false),
                  tagGain(["replaygain_track_gain": "-4 dB", "replaygain_track_peak": "1.2"], album: false)]
    print("tags: \(tagged.map { $0.map { String(format: "%.2f", $0) } ?? "none" })")
    let capped = abs((tagged[0] ?? 0) - 1.94) < 0.01 && tagged[1] == 0 && tagged[2] == -4
    return passed && capped && abs((surroundLUFS ?? 0) + 24.52) <= 0.1 && loudness(of: lfe.path) == nil
        && abs(albumLUFS + 25.6) <= 0.1
}

let arguments = CommandLine.arguments
if arguments.count == 3, arguments[1] == "--gain" { // gen_replaygain --gain <file>: track and album gain from tags
    let found = tags(of: arguments[2])
    print(tagGain(found, album: false) ?? 0, tagGain(found, album: true) ?? 0)
    exit(0)
}
if arguments.count == 3, arguments[1] == "--measure" { // gen_replaygain --measure <file>: LUFS, estimate, seconds for each, peak
    let started = Date()
    let full = loudness(of: arguments[2])
    let took = Date().timeIntervalSince(started)
    let estimateStarted = Date()
    let estimate = estimatedLoudness(of: arguments[2])
    print(full.map { String(format: "%.2f", $0.lufs) } ?? "none", estimate.map { String(format: "%.2f", $0.lufs) } ?? "none",
          String(format: "%.2f %.3f", took, Date().timeIntervalSince(estimateStarted)), full.map { String(format: "peak %.4f", $0.peak) } ?? "")
    exit(0)
}
if arguments.count == 2, arguments[1] == "--selftest" {
    exit(selfTest() ? 0 : 1)
}

let plugin = ReplayGain()
while let line = readLine() {
    guard let data = line.data(using: .utf8),
          let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { continue }
    if event["event"] as? String == "quit" { exit(0) }
    plugin.handle(event)
}
