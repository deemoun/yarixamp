import YarixAmpCore
import Foundation
import AVFoundation

extension AudioMetadataService {
    static func id3v2Frames(from url: URL) -> [MetadataValues] {
        guard url.isFileURL, url.pathExtension.lowercased() == "mp3",
              let handle = try? FileHandle(forReadingFrom: url) else { return [] }
        defer { try? handle.close() }
        return yarixamp_id3v2_file(handle.fileDescriptor).metadataPairs().map {
            MetadataValues(key: $0, commonKey: nil, string: $1, number: nil, data: nil)
        }
    }

    // MARK: - AVFoundation & ID3v2 Reader
    
    func readAVAndID3v2Metadata(_ items: [MetadataValues], into id3v2: inout ID3v2Tag, artwork: inout ArtworkInfo?) {
        for item in items {
            let keyStr = item.key
            guard !keyStr.isEmpty else { continue }
            
            // Title (TIT2, ©nam)
            if keyStr == "TIT2" || keyStr.contains("TIT2") || keyStr.hasSuffix("©nam") || item.commonKey == .commonKeyTitle {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.title.isEmpty {
                    id3v2.title = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Artist (TPE1, ©ART)
            else if keyStr == "TPE1" || keyStr.contains("TPE1") || keyStr.hasSuffix("©ART") || item.commonKey == .commonKeyArtist {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.artist.isEmpty {
                    id3v2.artist = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Album (TALB, ©alb)
            else if keyStr == "TALB" || keyStr.contains("TALB") || keyStr.hasSuffix("©alb") || item.commonKey == .commonKeyAlbumName {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.album.isEmpty {
                    id3v2.album = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Year (TYER, TDRC, ©day, Vorbis DATE)
            else if keyStr == "DATE" || keyStr == "TYER" || keyStr == "TDRC" || keyStr.contains("TYER") || keyStr.contains("TDRC") || keyStr.hasSuffix("©day") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.year.isEmpty {
                    id3v2.year = String(val.trimmingCharacters(in: .whitespacesAndNewlines).prefix(4))
                    id3v2.hasTag = true
                }
            }
            // Track Number (TRCK, trkn, Vorbis TRACKNUMBER)
            else if keyStr == "TRACKNUMBER" || keyStr == "TRCK" || keyStr.contains("TRCK") || keyStr.hasSuffix("trkn") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.trackNumber.isEmpty {
                    id3v2.trackNumber = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                } else if let num = item.number, id3v2.trackNumber.isEmpty {
                    id3v2.trackNumber = "\(num)"
                    id3v2.hasTag = true
                }
            }
            // Disc Number (TPOS, disk, Vorbis DISCNUMBER)
            else if keyStr == "DISCNUMBER" || keyStr == "TPOS" || keyStr.contains("TPOS") || keyStr.hasSuffix("disk") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.discNumber.isEmpty {
                    id3v2.discNumber = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Genre (TCON, ©gen, gnre, Vorbis GENRE)
            else if keyStr == "GENRE" || keyStr == "TCON" || keyStr.contains("TCON") || keyStr.hasSuffix("©gen") || keyStr.hasSuffix("gnre") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.genre.isEmpty {
                    // Normalize standard ID3 genre (e.g. "(17)" -> "Rock")
                    var g = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    if g.hasPrefix("(") && g.hasSuffix(")") {
                        let inner = String(g.dropFirst().dropLast())
                        if let idx = UInt8(inner) {
                            g = ID3Genre.name(for: idx)
                        }
                    }
                    id3v2.genre = g
                    id3v2.hasTag = true
                }
            }
            // Composer (TCOM, ©wrt)
            else if keyStr == "TCOM" || keyStr.contains("TCOM") || keyStr.hasSuffix("©wrt") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.composer.isEmpty {
                    id3v2.composer = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Original Artist (TOPE)
            else if keyStr == "TOPE" || keyStr.contains("TOPE") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.originalArtist.isEmpty {
                    id3v2.originalArtist = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Copyright (TCOP, cprt)
            else if keyStr == "TCOP" || keyStr.contains("TCOP") || keyStr.hasSuffix("cprt") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.copyright.isEmpty {
                    id3v2.copyright = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // URL (WXXX, WOAR, WCOP)
            else if keyStr.hasPrefix("W") || keyStr.contains("WXXX") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.url.isEmpty {
                    id3v2.url = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Encoded By (TENC, ©too)
            else if keyStr == "TENC" || keyStr.contains("TENC") || keyStr.hasSuffix("©too") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.encodedBy.isEmpty {
                    id3v2.encodedBy = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Comment (COMM, ©cmt)
            else if keyStr == "COMM" || keyStr.contains("COMM") || keyStr.hasSuffix("©cmt") {
                if let val = item.string.map(TextEncoding.repairCyrillic), !val.isEmpty, id3v2.comment.isEmpty {
                    id3v2.comment = val.trimmingCharacters(in: .whitespacesAndNewlines)
                    id3v2.hasTag = true
                }
            }
            // Artwork / Cover Art (APIC, covr, artwork)
            else if keyStr == "APIC" || keyStr.contains("APIC") || keyStr.hasSuffix("covr") || item.commonKey == .commonKeyArtwork {
                if artwork == nil, let data = item.data {
                    let mime = (data.prefix(3) == Data([0xFF, 0xD8, 0xFF])) ? "image/jpeg" : "image/png"
                    artwork = ArtworkInfo(imageData: data, mimeType: mime)
                    id3v2.hasTag = true
                }
            }
        }
    }
    
    // MARK: - MP3 In-Place Tag Writing
    
    func writeMP3Tags(_ metadata: AudioFileMetadata, to url: URL) throws {
        let fileData = try Data(contentsOf: url, options: .alwaysMapped)
        guard fileData.count >= 128 else {
            throw NSError(domain: "YarixAmp.AudioMetadataService", code: 2, userInfo: [
                NSLocalizedDescriptionKey: "File is too small to contain audio frames."
            ])
        }
        
        // 1. Identify and strip existing ID3v2 tag at the start of file
        var audioStartOffset = 0
        if fileData.count >= 10 && fileData[0] == 0x49 && fileData[1] == 0x44 && fileData[2] == 0x33 { // "ID3"
            let size = decodeSynchsafe(fileData[6..<10])
            audioStartOffset = 10 + Int(size)
        }
        
        // 2. Identify and strip existing ID3v1 tag at the end of file (128 bytes)
        var audioEndOffset = fileData.count
        if fileData.count >= 128 {
            let last128 = fileData[(fileData.count - 128)...]
            if last128[last128.startIndex] == 0x54 && last128[last128.startIndex + 1] == 0x41 && last128[last128.startIndex + 2] == 0x47 { // "TAG"
                audioEndOffset = fileData.count - 128
            }
        }
        
        if audioStartOffset > audioEndOffset {
            audioStartOffset = 0
            audioEndOffset = fileData.count
        }
        
        let audioPayload = fileData[audioStartOffset..<audioEndOffset]
        
        // 3. Build new ID3v2.3 tag
        var newID3v2Data = Data()
        if metadata.id3v2.hasTag {
            newID3v2Data = buildID3v2Tag(metadata.id3v2, artwork: metadata.artwork)
        }
        
        // 4. Build new ID3v1 tag
        var newID3v1Data = Data()
        if metadata.id3v1.hasTag {
            newID3v1Data = buildID3v1Tag(metadata.id3v1)
        }
        
        // 5. Combine: [ID3v2] + [Audio Frames] + [ID3v1]
        var combined = Data()
        combined.reserveCapacity(newID3v2Data.count + audioPayload.count + newID3v1Data.count)
        combined.append(newID3v2Data)
        combined.append(audioPayload)
        combined.append(newID3v1Data)
        
        // 6. Write atomically to disk
        try combined.write(to: url, options: .atomic)
    }

    // MARK: - ID3v2.3 Tag Generator
    
    private func buildID3v2Tag(_ tag: ID3v2Tag, artwork: ArtworkInfo?) -> Data {
        var framesData = Data()
        
        // Text Frames (Encoding: 0x03 for UTF-8)
        func appendTextFrame(id: String, value: String) {
            guard !value.isEmpty else { return }
            var frame = Data()
            frame.append(0x03) // UTF-8 encoding flag
            if let valData = value.data(using: .utf8) {
                frame.append(valData)
            }
            appendFrame(id: id, payload: frame, to: &framesData)
        }
        
        appendTextFrame(id: "TIT2", value: tag.title)
        appendTextFrame(id: "TPE1", value: tag.artist)
        appendTextFrame(id: "TALB", value: tag.album)
        appendTextFrame(id: "TYER", value: tag.year)
        appendTextFrame(id: "TRCK", value: tag.trackNumber)
        appendTextFrame(id: "TPOS", value: tag.discNumber)
        appendTextFrame(id: "TCON", value: tag.genre)
        appendTextFrame(id: "TCOM", value: tag.composer)
        appendTextFrame(id: "TOPE", value: tag.originalArtist)
        appendTextFrame(id: "TCOP", value: tag.copyright)
        appendTextFrame(id: "TENC", value: tag.encodedBy)
        
        // URL frame (WXXX)
        if !tag.url.isEmpty {
            var wxxx = Data()
            wxxx.append(0x00) // ISO Latin 1 description
            wxxx.append(0x00) // empty description null terminator
            if let urlBytes = tag.url.data(using: .isoLatin1) {
                wxxx.append(urlBytes)
            }
            appendFrame(id: "WXXX", payload: wxxx, to: &framesData)
        }
        
        // Comment frame (COMM)
        if !tag.comment.isEmpty {
            var comm = Data()
            comm.append(0x03) // UTF-8
            comm.append(contentsOf: [0x65, 0x6E, 0x67]) // Language: "eng"
            comm.append(0x00) // Short description null terminator
            if let cBytes = tag.comment.data(using: .utf8) {
                comm.append(cBytes)
            }
            appendFrame(id: "COMM", payload: comm, to: &framesData)
        }
        
        // Artwork frame (APIC)
        if let art = artwork, !art.imageData.isEmpty {
            var apic = Data()
            apic.append(0x03) // UTF-8 description
            // MIME type (null terminated ASCII)
            if let mimeBytes = art.mimeType.data(using: .ascii) {
                apic.append(mimeBytes)
            }
            apic.append(0x00) // MIME null terminator
            apic.append(0x03) // Picture Type: 0x03 = Front Cover
            apic.append(0x00) // Description null terminator
            apic.append(art.imageData)
            appendFrame(id: "APIC", payload: apic, to: &framesData)
        }
        
        // Build 10-byte ID3v2.3 Header
        var header = Data()
        header.append(contentsOf: [0x49, 0x44, 0x33]) // "ID3"
        header.append(contentsOf: [0x03, 0x00])       // Version 2.3.0
        header.append(0x00)                         // Flags: 0
        header.append(encodeSynchsafe(UInt32(framesData.count)))
        
        header.append(framesData)
        return header
    }
    
    private func appendFrame(id: String, payload: Data, to output: inout Data) {
        guard let idBytes = id.data(using: .ascii), idBytes.count == 4 else { return }
        output.append(idBytes)
        
        // 32-bit big-endian frame size (normal uint in ID3v2.3)
        var sizeBE = UInt32(payload.count).bigEndian
        output.append(Data(bytes: &sizeBE, count: 4))
        
        // 2-byte flags (0x0000)
        output.append(contentsOf: [0x00, 0x00])
        
        // Payload
        output.append(payload)
    }
    
    // MARK: - Synchsafe Integer Helpers
    
    private func decodeSynchsafe(_ slice: Data) -> UInt32 {
        var result: UInt32 = 0
        for byte in slice {
            result = (result << 7) | UInt32(byte & 0x7F)
        }
        return result
    }
    
    private func encodeSynchsafe(_ value: UInt32) -> Data {
        var val = value
        let b3 = UInt8(val & 0x7F)
        val >>= 7
        let b2 = UInt8(val & 0x7F)
        val >>= 7
        let b1 = UInt8(val & 0x7F)
        val >>= 7
        let b0 = UInt8(val & 0x7F)
        return Data([b0, b1, b2, b3])
    }
}
