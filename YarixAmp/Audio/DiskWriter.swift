import Foundation
import YarixAmpCore

/// Winamp's Disk Writer output (out_disk): instead of the speakers, playback goes into audio files.
/// YarixAmp writes them with the encoders macOS has: WAV, AIFF, FLAC, Apple Lossless, AAC; with the FFmpeg plug-in also
/// Ogg Vorbis (what 2.95 ripped to) and MP3.
public enum DiskWriterFormat: String, CaseIterable, Codable {
    case wav, aiff, flac, alac, aac, ogg, mp3

    public var title: String {
        switch self {
        case .wav: return "WAV (PCM)"
        case .aiff: return "AIFF (PCM)"
        case .flac: return "FLAC (lossless)"
        case .alac: return "Apple Lossless (.m4a)"
        case .aac: return "AAC (.m4a)"
        case .ogg: return "Ogg Vorbis"
        case .mp3: return "MP3"
        }
    }

    /// Encoded by the FFmpeg plug-in's ffmpeg (macOS has no encoder for them)
    var needsEncoderPlugin: Bool { self == .ogg || self == .mp3 }

    /// What Preferences offers: macOS's own formats, plus Ogg Vorbis and MP3 while a plug-in that encodes them is installed
    public static var available: [DiskWriterFormat] {
        allCases.filter { !$0.needsEncoderPlugin || PluginManager.encoder(for: $0.fileExtension) != nil }
    }

    /// Lossy formats take a bitrate (CD Ripping ▸ Encoder ▸ Bitrate)
    public var hasBitrate: Bool { self == .aac || needsEncoderPlugin }

    var fileExtension: String {
        switch self {
        case .wav: return "wav"
        case .aiff: return "aiff"
        case .flac: return "flac"
        case .alac, .aac: return "m4a"
        case .ogg: return "ogg"
        case .mp3: return "mp3"
        }
    }

    /// Bitrate choices (kbps) for AAC, Ogg Vorbis and MP3 in CD Ripping ▸ Encoder; Disk Writer uses 256
    public static let aacBitrates = [128, 160, 192, 256, 320]

}

public enum DiskWriter {
    public static var defaultFolder: URL {
        FileManager.default.urls(for: .musicDirectory, in: .userDomainMask)[0].appendingPathComponent("YarixAmp Disk Writer")
    }

    /// Writes one playlist entry (a file, a CUE track or a MIDI file) into `folder` as `name.ext` and returns it.
    /// Cancelling the calling task stops the write between chunks and leaves no partial file.
    /// `name` (CD ripping) may hold subfolders: "Artist - Album/01 - Title".
    public static func write(_ track: TrackItem, to folder: URL, name: String? = nil, format: DiskWriterFormat, aacKbps: Int = 256) async throws -> URL {
        let source = track.url.withoutPlaybackRange
        let audioURL = MIDIRenderer.isMIDI(source) ? try await MIDIRenderer.renderedFile(for: source) : source
        let baseName = name ?? fileName(for: track)
        let output = folder.appendingPathComponent(baseName).appendingPathExtension(format.fileExtension)
        let fm = FileManager.default
        try fm.createDirectory(at: output.deletingLastPathComponent(), withIntermediateDirectories: true)
        let staged = try StagedFile(for: output)
        defer { staged.discard() }
        let encoder = format.needsEncoderPlugin ? PluginManager.encoder(for: format.fileExtension) : nil
        if format.needsEncoderPlugin && encoder == nil {
            throw PluginConversion.PluginError(message: "\(format.title) needs the FFmpeg plug-in (Preferences ▸ Plug-ins ▸ Input)")
        }
        let range = track.url.playbackRange
        let pcmOutput = encoder == nil ? staged.url : staged.url.deletingPathExtension().appendingPathExtension("wav")
        let job = Task.detached(priority: .userInitiated) {
            let codec = format.needsEncoderPlugin ? "wav" : format.rawValue
            guard audioURL.isFileURL, let rate = UInt32(exactly: aacKbps) else { throw CocoaError(.fileReadUnsupportedScheme) }
            let ok = audioURL.path.withCString { input in
                pcmOutput.path.withCString { output in
                    codec.withCString { name in
                        yarixamp_convert_audio(input, output, name, rate, range?.start ?? 0, range?.end ?? -1, { Task.isCancelled })
                    }
                }
            }
            try Task.checkCancellation()
            guard ok else { throw CocoaError(.fileWriteUnknown) }
        }
        try await withTaskCancellationHandler { try await job.value } onCancel: { job.cancel() }
        if let encoder {
            try await PluginConversion.encode(pcmOutput, to: staged.url, codec: format == .ogg ? "libvorbis" : "libmp3lame",
                                              kbps: aacKbps, with: encoder)
        }
        try Task.checkCancellation()
        if name != nil { // Re-ripping a named CD track replaces its previous copy.
            try staged.install(at: output)
            return output
        }
        var number = 1
        while true {
            let title = number == 1 ? baseName : "\(baseName) (\(number))"
            let destination = folder.appendingPathComponent(title).appendingPathExtension(format.fileExtension)
            if try staged.moveIfAvailable(to: destination) { return destination }
            number += 1
        }
    }

    /// "Artist - Title" (or the file name), without characters Finder can't show.
    static func fileName(for track: TrackItem) -> String {
        let name = track.displayName.isEmpty ? track.url.deletingPathExtension().lastPathComponent : track.displayName
        let cleaned = name.replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        return cleaned.isEmpty ? "Track" : cleaned
    }
}
