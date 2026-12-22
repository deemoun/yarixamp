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

    // MARK: - ID3v1 Tag Generator
    
    func buildID3v1Tag(_ tag: ID3v1Tag) -> Data {
        var data = Data(count: 128)
        data[0] = 0x54 // 'T'
        data[1] = 0x41 // 'A'
        data[2] = 0x47 // 'G'
        
        encodeString(tag.title, into: &data, offset: 3, length: 30)
        encodeString(tag.artist, into: &data, offset: 33, length: 30)
        encodeString(tag.album, into: &data, offset: 63, length: 30)
        encodeString(tag.year, into: &data, offset: 93, length: 4)
        encodeString(tag.comment, into: &data, offset: 97, length: 28)
        
        data[125] = 0x00 // ID3v1.1 indicator
        data[126] = tag.trackNumber
        data[127] = tag.genreIndex
        
        return data
    }
    
    private func encodeString(_ string: String, into data: inout Data, offset: Int, length: Int) {
        // Encode using Windows-1251 (or ISO Latin 1 fallback) so Russian titles display authentically
        let cfEnc = CFStringEncoding(CFStringEncodings.windowsCyrillic.rawValue)
        let nsEnc = CFStringConvertEncodingToNSStringEncoding(cfEnc)
        let bytes = string.data(using: String.Encoding(rawValue: nsEnc)) ?? string.data(using: .isoLatin1) ?? string.data(using: .utf8) ?? Data()
        
        let writeCount = min(bytes.count, length)
        for i in 0..<writeCount {
            data[offset + i] = bytes[i]
        }
    }
}
