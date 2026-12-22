import Foundation
import YarixAmpCore

public enum PlaylistIO {
    
    /// Loads an M3U / PLS / XSPF playlist (local file or URL) and reads its tracks' tags.
    public static func loadPlaylist(from url: URL) async -> [TrackItem] {
        await TrackItem.resolveAll(loadEntries(from: url))
    }
    
    /// The playlist's entries as the file lists them, without reading the audio files.
    public static func loadEntries(from url: URL) async -> [TrackItem] {
        let data: Data
        if url.isFileURL {
            guard let local = try? Data(contentsOf: url) else { return [] }
            data = local
        } else {
            var request = URLRequest(url: url)
            request.timeoutInterval = 10
            request.setValue(AppConstants.App.streamUserAgent, forHTTPHeaderField: "User-Agent")
            guard let (remote, _) = try? await YarixAmpNetwork.data(for: request, limit: YarixAmpNetwork.maxPlaylistBytes) else { return [] }
            data = remote
        }
        return parse(data: data, ext: url.pathExtension.lowercased(), baseURL: url.deletingLastPathComponent())
    }
    
    /// Playlist entries with the titles / durations the file gives (no audio files read).
    struct Document: Decodable {
        struct Entry: Decodable {
            let location, title, artist: String
            let duration: Double
            let start, end: Double?
        }
        let entries: [Entry]
        let files: [String]
    }

    static func document(_ data: Data, kind: UInt32) -> Document? {
        let result = data.withUnsafeBytes { yarixamp_playlist($0.bindMemory(to: UInt8.self).baseAddress, $0.count, kind) }
        guard let json = result.copiedData() else { return nil }
        return try? JSONDecoder().decode(Document.self, from: json)
    }

    static func parse(data: Data, ext: String, baseURL: URL) -> [TrackItem] {
        let content = String(decoding: data, as: UTF8.self)
        let kind: UInt32
        if ext == "cue" {
            guard baseURL.isFileURL else { return [] }
            kind = YARIXAMP_CUE
        } else if ext == "xspf" || content.contains("<playlist") && content.contains("xspf.org") {
            kind = YARIXAMP_XSPF
        } else if ext == "pls" || content.lowercased().contains("[playlist]") {
            kind = YARIXAMP_PLS
        } else {
            kind = YARIXAMP_M3U
        }
        guard let document = document(data, kind: kind) else { return [] }
        return document.entries.compactMap { entry in
            if let start = entry.start {
                let file = CueSheet.locate(entry.location, baseURL: baseURL)
                return TrackItem(url: file.withPlaybackRange(start: start, end: entry.end),
                                 title: entry.title, artist: entry.artist, duration: entry.duration)
            }
            let url: URL
            if baseURL.isFileURL {
                url = resolveEntry(entry.location, baseURL: baseURL)
            } else {
                guard let remote = URL(string: entry.location),
                      YarixAmpNetwork.isWeb(remote), remote.host?.isEmpty == false else { return nil }
                url = remote
            }
            let title = entry.title.isEmpty ? url.deletingPathExtension().lastPathComponent : entry.title
            return TrackItem.entry(url: url, title: kind == YARIXAMP_M3U ? displayTitle(title, for: url) : title,
                                   duration: entry.duration)
        }
    }

    static func parseM3U(content: String, baseURL: URL) -> [TrackItem] {
        parse(data: Data(content.utf8), ext: "m3u", baseURL: baseURL)
    }

    static func parsePLS(content: String, baseURL: URL) -> [TrackItem] {
        parse(data: Data(content.utf8), ext: "pls", baseURL: baseURL)
    }

    /// VLC writes the file name, extension included, as the #EXTINF title ("Song [id].mp3");
    /// show it like Winamp does, without the extension.
    static func displayTitle(_ title: String, for url: URL) -> String {
        let ext = url.pathExtension
        guard !ext.isEmpty, title.lowercased().hasSuffix("." + ext.lowercased()) else { return title }
        return String(title.dropLast(ext.count + 1))
    }
    
    /// Turns a playlist entry into a URL. Handles what other players write:
    /// absolute and relative paths, `file://` URLs, Windows backslashes, and percent-encoded paths
    /// (e.g. `mp3/%D0%9A%D0%B8%D0%BD%D0%BE.mp3` from yt-dlp / foobar2000 / VLC exports).
    /// `fragment`: look for YarixAmp's own fragment (once: the file part before it is resolved without, so many "#" don't recurse)
    static func resolveEntry(_ rawEntry: String, baseURL: URL, fragment: Bool = true) -> URL {
        let entry = rawEntry.trimmingCharacters(in: .whitespaces)
        if entry.lowercased().hasPrefix("file://"), let url = URL(string: entry) {
            return url
        }
        if entry.contains("://") {
            return URL(string: entry) ?? URL(fileURLWithPath: entry)
        }
        // YarixAmp's own "#t=start,end" (a CUE track) or "#track=N" (a song of an NSF) after the path; a "#" that is
        // part of a file name ("Song #1.mp3") stays in it: it isn't one of those
        if fragment, let hash = entry.lastIndex(of: "#") {
            let file = resolveEntry(String(entry[..<hash]), baseURL: baseURL, fragment: false)
            var components = URLComponents(url: file, resolvingAgainstBaseURL: false)
            components?.fragment = String(entry[entry.index(after: hash)...])
            if let part = components?.url, part.playbackRange != nil || part.song != nil { return part }
        }
        let path = entry.replacingOccurrences(of: "\\", with: "/")
        /// Absolute ("/Users/..."), home-relative ("~/Music/...") or relative to the playlist's folder
        /// ("song.mp3", "mp3/song.mp3", "../Other/song.mp3"); "." and ".." are resolved.
        func fileURL(_ p: String) -> URL {
            let url: URL
            if p.hasPrefix("/") {
                url = URL(fileURLWithPath: p)
            } else if p.hasPrefix("~") {
                url = URL(fileURLWithPath: (p as NSString).expandingTildeInPath)
            } else {
                url = baseURL.appendingPathComponent(p)
            }
            return url.standardizedFileURL
        }
        let literal = fileURL(path)
        if !FileManager.default.fileExists(atPath: literal.path),
           path.contains("%"), let decoded = path.removingPercentEncoding {
            let candidate = fileURL(decoded)
            if FileManager.default.fileExists(atPath: candidate.path) {
                return candidate
            }
        }
        return literal
    }
    
    /// Playlist entry location: file path for local files, full URL for streams
    /// With `relativeTo`, files inside the playlist's folder are written relative to it; others stay absolute.
    /// A CUE track or a song of an NSF keeps its "#t=…" / "#track=N" (other players see a file that doesn't exist).
    private static func location(of track: TrackItem, relativeTo folder: URL?) -> String {
        guard track.url.isFileURL else { return track.url.absoluteString }
        var path = track.url.standardizedFileURL.path
        if let folder {
            let prefix = folder.standardizedFileURL.path + "/"
            if path.hasPrefix(prefix) { path = String(path.dropFirst(prefix.count)) }
        }
        let part = track.url.playbackRange != nil || track.url.song != nil
        return path + (part ? track.url.fragment.map { "#" + $0 } ?? "" : "")
    }
    
    public static func saveM3U(tracks: [TrackItem], to url: URL, relativePaths: Bool = false, extended: Bool = true) throws {
        try write(tracks, to: url, relative: relativePaths, kind: YARIXAMP_M3U, extended: extended)
    }

    public static func savePLS(tracks: [TrackItem], to url: URL, relativePaths: Bool = false) throws {
        try write(tracks, to: url, relative: relativePaths, kind: YARIXAMP_PLS, extended: true)
    }

    private static func write(_ tracks: [TrackItem], to url: URL, relative: Bool, kind: UInt32, extended: Bool) throws {
        struct Row: Encodable {
            let location, title: String
            let duration: Double
        }
        let folder = relative ? url.deletingLastPathComponent() : nil
        let data = try JSONEncoder().encode(tracks.map {
            Row(location: location(of: $0, relativeTo: folder), title: $0.displayName, duration: $0.duration)
        })
        let result = data.withUnsafeBytes { yarixamp_export($0.bindMemory(to: UInt8.self).baseAddress, $0.count, kind, extended) }
        guard let output = result.copiedData() else { throw CocoaError(.fileWriteInvalidFileName) }
        try output.write(to: url, options: .atomic)
    }

    /// Saves as PLS or M3U depending on the file extension.
    public static func save(tracks: [TrackItem], to url: URL, relativePaths: Bool = false) throws {
        if url.pathExtension.lowercased() == "pls" {
            try savePLS(tracks: tracks, to: url, relativePaths: relativePaths)
        } else {
            try saveM3U(tracks: tracks, to: url, relativePaths: relativePaths)
        }
    }
    
    // MARK: - HTML Playlist (Winamp MISC ▸ Misc options ▸ Generate HTML playlist)
    public static func generateHTML(tracks: [TrackItem]) -> String {
        func escape(_ s: String) -> String {
            s.replacingOccurrences(of: "&", with: "&amp;")
                .replacingOccurrences(of: "<", with: "&lt;")
                .replacingOccurrences(of: ">", with: "&gt;")
                .replacingOccurrences(of: "\"", with: "&quot;")
        }
        let known = tracks.filter { $0.duration > 0 }
        let total = known.reduce(0) { $0 + $1.duration }
        let average = known.isEmpty ? 0 : total / Double(known.count)
        var rows = ""
        for (i, track) in tracks.enumerated() {
            let time = track.duration > 0 ? " (\(PlaylistModel.formatTime(track.duration)))" : ""
            rows += "<li><span class=\"n\">\(i + 1).</span> \(escape(track.displayName))\(time)</li>\n"
        }
        return """
        <!DOCTYPE html>
        <html><head><meta charset="utf-8"><title>YarixAmp Generated PlayList</title>
        <style>
        body { background: #000040; color: #ffffff; font: 13px Arial, Helvetica, sans-serif; margin: 24px; }
        h1 { color: #ffbf32; font-size: 22px; margin: 0 0 4px; }
        .info { color: #409fff; margin-bottom: 16px; }
        .info b { color: #ffbf32; }
        ol { list-style: none; padding: 0; color: #409fff; }
        li { padding: 1px 0; }
        .n { color: #ffbf32; display: inline-block; min-width: 3em; }
        </style></head><body>
        <h1>YarixAmp Generated PlayList</h1>
        <div class="info"><b>\(tracks.count)</b> track\(tracks.count == 1 ? "" : "s") in playlist, average track length: <b>\(PlaylistModel.formatTime(average))</b><br>
        Playlist length: <b>\(PlaylistModel.formatTime(total))</b>\(known.count < tracks.count ? " (\(tracks.count - known.count) track(s) of unknown length)" : "")</div>
        <ol>
        \(rows)</ol>
        </body></html>
        """
    }
}

extension YarixAmpBuffer {
    func copiedData() -> Data? {
        defer { yarixamp_free(self) }
        guard let data else { return nil }
        return Data(bytes: data, count: len)
    }
}
