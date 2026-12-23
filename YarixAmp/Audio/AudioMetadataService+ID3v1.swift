import YarixAmpCore
import Foundation

extension AudioMetadataService {
    // MARK: - ID3v1 Parser
    
    func readID3v1(from url: URL, into tag: inout ID3v1Tag) {
        guard let file = try? FileHandle(forReadingFrom: url) else { return }
        defer { try? file.close() }
        
        let fileSize = (try? file.seekToEnd()) ?? 0
        guard fileSize >= 128 else { return }
        
        try? file.seek(toOffset: fileSize - 128)
        guard let data = try? file.read(upToCount: 128), data.count == 128 else { return }
        
        let result = data.withUnsafeBytes { yarixamp_id3v1($0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
        guard let json = result.copiedData(), let fields = try? JSONDecoder().decode(LegacyFields.self, from: json) else { return }
        tag = fields.tag
    }

    struct LegacyFields: Decodable {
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
