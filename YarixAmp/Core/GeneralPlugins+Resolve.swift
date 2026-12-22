import Foundation

/// Why a plug-in's `plugin://` entry can't play
enum PluginResolveError: LocalizedError, Equatable {
    case notRunning(String)
    case timedOut(String)
    /// The plug-in's own words
    case refused(String)

    var errorDescription: String? {
        switch self {
        case .notRunning(let id): "\(id) isn't running"
        case .timedOut(let id): "\(id) didn't answer"
        case .refused(let text): text
        }
    }
}

extension URL {
    /// A plug-in's own entry, `plugin://<plug-in id>/<item>`: its web address comes from the plug-in each time it plays
    var isPluginEntry: Bool { scheme?.lowercased() == "plugin" }
}

/// `track.resolve`: a plug-in adds its own `plugin://` entries with `enqueue`. Right before one plays YarixAmp asks the
/// plug-in for its stream, so links that expire keep working and no address with a key is saved in the playlist.
extension GeneralPluginHost {
    /// The entry about to play; only the last one asked about matters
    final class Resolving {
        let id: String
        let url: String
        var answer: Result<URL, PluginResolveError>?

        init(id: String, url: String) {
            self.id = id
            self.url = url
        }
    }

    /// `enqueue` of a `plugin://` entry: only the plug-in's own
    func receiveEntry(_ url: URL, _ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard plugins[id]?.requires.contains(Constants.resolveCapability) == true else {
            return (.invalid, "plugin:// entries need \(Constants.resolveCapability) in MacAmpPluginRequires")
        }
        guard isOwnEntry(url, of: id) else { return (.invalid, "a plugin:// url names this plug-in's id and an item") }
        guard let title = (command["title"] ?? "") as? String, let artist = (command["artist"] ?? "") as? String else {
            return (.invalid, "title and artist must be strings")
        }
        guard let duration = number(command["duration"] ?? 0), (0..<AppConstants.Audio.maxTrackSeconds).contains(duration) else {
            return (.invalid, "invalid duration")
        }
        actions.addEntry(TrackItem(url: url, title: String((title.isEmpty ? url.lastPathComponent : title).prefix(Constants.statusLimit)),
                                   artist: String(artist.prefix(Constants.statusLimit)), duration: duration))
        return nil
    }

    /// `plugin://<id>/<item>` of this plug-in, with an item
    func isOwnEntry(_ url: URL, of id: String) -> Bool {
        url.isPluginEntry && url.host?.caseInsensitiveCompare(id) == .orderedSame && url.path.count > 1
    }

    /// The running plug-in an entry belongs to
    func owner(of entry: URL) -> (id: String, process: GeneralPluginProcess)? {
        let owner = entry.host ?? ""
        return processes.first {
            $0.key.caseInsensitiveCompare(owner) == .orderedSame && plugins[$0.key]?.requires.contains(Constants.resolveCapability) == true
        }.map { ($0.key, $0.value) }
    }

    /// Asks the entry's plug-in for its stream and waits up to `timeout` for the answer
    func resolve(_ entry: URL, timeout: TimeInterval = Constants.resolveTimeout) async throws -> URL {
        guard let (id, process) = owner(of: entry) else { throw PluginResolveError.notRunning(entry.host ?? "") }
        guard hasNetworkAccess(id) else { throw YarixAmpNetwork.offlineError }
        let request = Resolving(id: id, url: entry.absoluteString)
        resolving = request
        process.send(["event": "resolve", "url": request.url])
        let deadline = Date().addingTimeInterval(timeout)
        // A crashed plug-in comes back as a new process, which was never asked
        while request.answer == nil, resolving === request, processes[id] === process, Date() < deadline {
            try await Task.sleep(for: .milliseconds(20))
        }
        guard resolving === request else { throw CancellationError() } // another entry plays now
        resolving = nil
        if let answer = request.answer {
            guard hasNetworkAccess(id), processes[id] === process else { throw YarixAmpNetwork.offlineError }
            return try answer.get()
        }
        guard processes[id] === process else { throw PluginResolveError.notRunning(id) }
        log.append("no resolved answer within \(timeout) s for \(request.url)", for: id)
        throw PluginResolveError.timedOut(id)
    }

    /// The `resolved` command; returns the refusal, if any
    func receiveResolved(_ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard let entry = command["url"] as? String, !entry.isEmpty else { return (.invalid, "resolved url must be non-empty") }
        guard let resolving, resolving.id == id, resolving.url == entry else { return (.notFound, "no resolve is waiting for \(entry)") }
        var art: URL?
        if let raw = command["art"] {
            guard let text = raw as? String, let url = URL(string: text), YarixAmpNetwork.isWeb(url), url.host?.isEmpty == false else {
                return (.invalid, "art must be an http(s) URL")
            }
            art = url
        }
        switch (command["stream"], command["error"]) {
        case (let raw as String, nil):
            // Only the web: a plug-in's answer never opens a file on this Mac
            guard let stream = URL(string: raw), YarixAmpNetwork.isWeb(stream), stream.host?.isEmpty == false else {
                return (.invalid, "stream must be an http(s) URL")
            }
            resolving.answer = .success(stream)
            // Loaded now, not when Album Art or File info asks: a plug-in's cover address may live only while its track plays
            if let art {
                covers = Array((covers.filter { $0.entry != entry } + [(entry, Task { [weak self] in await self?.image(art, from: id) })]).suffix(Constants.gainFiles))
            }
        case (nil, let text as String) where !text.isEmpty:
            resolving.answer = .failure(.refused(String(text.prefix(Constants.statusLimit))))
        default:
            return (.invalid, "resolved needs a stream or an error")
        }
        return nil
    }
}

/// `track.info`: the File info box asks the entry's plug-in, which can tell what a file on this Mac would. A plug-in that
/// doesn't know the event ignores it, and the box keeps what the playlist knows.
extension GeneralPluginHost {
    final class InfoRequest {
        let id: String
        var answer: AudioFileMetadata
        var art: URL?
        var isAnswered = false

        init(id: String, known: AudioFileMetadata) {
            self.id = id
            answer = known
        }
    }

    /// `known` with what the plug-in adds to it, and the entry's cover
    func info(_ entry: URL, known: AudioFileMetadata, timeout: TimeInterval = Constants.infoTimeout) async -> AudioFileMetadata {
        guard let (id, process) = owner(of: entry) else { return known }
        nextInfoRequest += 1
        let number = nextInfoRequest
        let request = InfoRequest(id: id, known: known)
        infoRequests[number] = request
        process.send(["event": "track_info", "request": number, "url": entry.absoluteString])
        let deadline = Date().addingTimeInterval(timeout)
        while !request.isAnswered, processes[id] === process, Date() < deadline, !Task.isCancelled {
            try? await Task.sleep(for: .milliseconds(20))
        }
        infoRequests[number] = nil
        var metadata = request.answer
        let cover = if let art = request.art { await image(art, from: id) } else { await cover(for: entry) }
        metadata.artwork = cover.map(ArtworkInfo.init(cover:))
        return metadata
    }

    /// The plug-in's `track_info`; returns the refusal, if any
    func receiveInfo(_ command: [String: Any], from id: String) -> (code: PluginErrorCode, message: String)? {
        guard let key = number(command["request"]).flatMap({ Int(exactly: $0) }),
              let request = infoRequests[key], request.id == id, !request.isAnswered else {
            return (.notFound, "no track_info is waiting for this request")
        }
        if let text = command["error"] as? String {
            log.append("File info: \(text.prefix(Constants.statusLimit))", for: id)
            request.isAnswered = true
            return nil
        }
        var metadata = request.answer
        for (field, path) in [("title", \ID3v2Tag.title), ("artist", \.artist), ("album", \.album), ("genre", \.genre)] {
            guard let raw = command[field] else { continue }
            guard let text = raw as? String else { return (.invalid, "\(field) must be a string") }
            metadata.id3v2[keyPath: path] = String(text.prefix(Constants.statusLimit))
        }
        for (field, path) in [("year", \ID3v2Tag.year), ("track", \.trackNumber), ("disc", \.discNumber)] {
            guard let raw = command[field] else { continue }
            guard let value = Self.count(number(raw)) else { return (.invalid, "\(field) must be a whole number") }
            metadata.id3v2[keyPath: path] = String(value)
        }
        var counts: [String: Int] = [:]
        for field in ["bitrate", "sampleRate", "channels", "size"] {
            guard let raw = command[field] else { continue }
            guard let value = Self.count(number(raw)) else { return (.invalid, "\(field) must be a whole number") }
            counts[field] = value
        }
        if let raw = command["duration"] {
            guard let seconds = number(raw), (0..<AppConstants.Audio.maxTrackSeconds).contains(seconds) else { return (.invalid, "invalid duration") }
            metadata.techInfo.duration = seconds
        }
        if let raw = command["format"] {
            guard let text = raw as? String else { return (.invalid, "format must be a string") }
            metadata.techInfo.formatDescription = String(text.prefix(Constants.statusLimit))
        }
        if let raw = command["path"] {
            guard let text = raw as? String else { return (.invalid, "path must be a string") }
            if !text.isEmpty { metadata.location = String(text.prefix(Constants.pathLimit)) }
        }
        if let raw = command["art"] {
            guard let text = raw as? String, let url = URL(string: text), YarixAmpNetwork.isWeb(url), url.host?.isEmpty == false else {
                return (.invalid, "art must be an http(s) URL")
            }
            request.art = url
        }
        metadata.techInfo.bitrate = counts["bitrate"] ?? 0
        metadata.techInfo.sampleRate = Double(counts["sampleRate"] ?? 0)
        metadata.techInfo.fileSize = Int64(counts["size"] ?? 0)
        metadata.techInfo.channelMode = switch counts["channels"] ?? 0 {
        case 0: ""
        case 1: "Mono"
        case 2: "Stereo"
        case let channels: "\(channels) channels"
        }
        request.answer = metadata
        request.isAnswered = true
        return nil
    }

    /// A whole number from a plug-in: not negative, and small enough for any field
    private static func count(_ value: Double?) -> Int? {
        value.flatMap { Int(exactly: $0) }.flatMap { (0...(1 << 50)).contains($0) ? $0 : nil }
    }
}
