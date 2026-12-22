import YarixAmpCore
import Foundation
import AVFoundation

/// Vorbis comments (FLAC, Ogg Vorbis, Ogg Opus) read by YarixAmp itself, for when AVFoundation gives none: macOS 14 reads
/// no FLAC tags and no Ogg at all. Keys and common keys as AVFoundation gives them on macOS 15.
enum VorbisComments {
    static let commonKeys: [String: AVMetadataKey] = ["TITLE": .commonKeyTitle, "ARTIST": .commonKeyArtist, "ALBUM": .commonKeyAlbumName,
                                                      "DATE": .commonKeyCreationDate, "DESCRIPTION": .commonKeyDescription,
                                                      "ENCODER": .commonKeySoftware]

    static func metadata(of url: URL) -> [MetadataValues] {
        let ext = url.pathExtension.lowercased()
        guard ext == "flac" || PluginManager.oggFormats.contains(ext), url.isFileURL,
              let handle = try? FileHandle(forReadingFrom: url) else { return [] }
        defer { try? handle.close() }
        return yarixamp_vorbis_file(handle.fileDescriptor).metadataPairs().map {
            MetadataValues(key: $0, commonKey: commonKeys[$0], string: $1, number: nil, data: nil)
        }
    }

    static func entries(_ bytes: [UInt8]) -> [(String, String)] {
        yarixamp_vorbis_entries(bytes, bytes.count).metadataPairs()
    }
}

extension YarixAmpBuffer {
    func metadataPairs() -> [(String, String)] {
        guard let data = copiedData(),
              let rows = try? JSONDecoder().decode([[String]].self, from: data) else { return [] }
        return rows.compactMap { $0.count == 2 ? ($0[0], $0[1]) : nil }
    }
}
