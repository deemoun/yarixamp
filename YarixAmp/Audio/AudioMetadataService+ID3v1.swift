import YarixAmpCore
import Foundation

extension AudioMetadataService {
    // MARK: - ID3v1 Parser
    
    func readID3v1(from url: URL, into tag: inout ID3v1Tag) {
        guard let file = try? FileHandle(forReadingFrom: url) else { return }
        defer { try? file.close() }
        let result = yarixamp_id3v1_file(file.fileDescriptor)
        guard let json = result.copiedData(), let fields = try? JSONDecoder().decode(LegacyFields.self, from: json) else { return }
        tag = fields.tag
    }

    struct LegacyFields: Codable {
        let title, artist, album, year, comment: String
        let trackNumber, genreIndex: UInt8

        var tag: ID3v1Tag {
            var tag = ID3v1Tag()
            tag.hasTag = true
            tag.title = title
            tag.artist = artist
            tag.album = album
            tag.year = year
            tag.comment = comment
            tag.trackNumber = trackNumber
            tag.genreIndex = genreIndex
            return tag
        }
    }
}
