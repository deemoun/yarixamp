import YarixAmpCore
import Foundation

/// A track inside a bigger file (CUE sheet), as a media fragment on the file URL: `album.flac#t=123.4,301.2`
/// (seconds; no end = to the end of the file). Every CUE track keeps its own URL, so everything that
/// tells tracks apart by URL (current track, saved session, bookmarks) works unchanged.
public extension URL {
    var playbackRange: (start: TimeInterval, end: TimeInterval?)? {
        guard isFileURL, let fragment, fragment.hasPrefix("t=") else { return nil }
        let parts = fragment.dropFirst(2).split(separator: ",", omittingEmptySubsequences: false)
        // Times become frame positions (Int64): one no file can have is no range, an unusable end is the file's end
        let max = AppConstants.Audio.maxTrackSeconds
        guard let start = parts.first.flatMap({ TimeInterval($0) }), start >= 0, start < max else { return nil }
        let end = parts.count > 1 ? TimeInterval(parts[1]).flatMap { $0.isFinite && $0 < max ? $0 : nil } : nil
        return (start, end)
    }

    /// The audio file itself (without a CUE track range).
    var withoutPlaybackRange: URL {
        guard playbackRange != nil, var components = URLComponents(url: self, resolvingAgainstBaseURL: false) else { return self }
        components.fragment = nil
        return components.url ?? self
    }

    func withPlaybackRange(start: TimeInterval, end: TimeInterval?) -> URL {
        var components = URLComponents(url: withoutPlaybackRange, resolvingAgainstBaseURL: false)
        components?.fragment = "t=" + CueSheet.format(start) + (end.map { "," + CueSheet.format($0) } ?? "")
        return components?.url ?? self
    }
}

/// CUE sheet reader: one entry per TRACK, playing from its INDEX 01 to the next track's INDEX 01
/// in the same FILE (pregaps stay with the previous track, so an album plays without holes).
public enum CueSheet {
    static func format(_ seconds: TimeInterval) -> String {
        String(format: "%.3f", seconds)
    }

    /// "mm:ss:ff" with 75 frames per second (CD frames).
    static func seconds(_ time: String) -> TimeInterval? {
        var text = time
        let value = text.withUTF8 { yarixamp_cue_seconds($0.baseAddress, $0.count) }
        return value >= 0 ? value : nil
    }

    public static func parse(content: String, baseURL: URL) -> [TrackItem] {
        PlaylistIO.parse(data: Data(content.utf8), ext: "cue", baseURL: baseURL)
    }

    public static func referencedFiles(content: String, baseURL: URL) -> [URL] {
        guard baseURL.isFileURL else { return [] }
        return PlaylistIO.document(Data(content.utf8), kind: YARIXAMP_CUE)?.files.map {
            locate($0, baseURL: baseURL).standardizedFileURL
        } ?? []
    }

    /// The FILE line's file, or the same name with another audio extension: sheets made for a .wav rip
    /// often sit next to the .flac it was converted to.
    static func locate(_ name: String, baseURL: URL) -> URL {
        let url = PlaylistIO.resolveEntry(name, baseURL: baseURL)
        guard !FileManager.default.fileExists(atPath: url.path) else { return url }
        let stem = url.deletingPathExtension()
        for ext in AppConstants.Audio.supportedExtensions.sorted() {
            let candidate = stem.appendingPathExtension(ext)
            if FileManager.default.fileExists(atPath: candidate.path) { return candidate }
        }
        return url
    }
}
