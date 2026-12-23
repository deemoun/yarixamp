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

    func writeMP3Tags(_ metadata: AudioFileMetadata, to url: URL) throws {
        let tag = metadata.id3v2
        var request: [String: Any] = ["enabled": tag.hasTag, "values": tag.fields]
        let old = metadata.id3v1
        if old.hasTag {
            request["legacy"] = ["title": old.title, "artist": old.artist, "album": old.album,
                                 "year": old.year, "comment": old.comment,
                                 "trackNumber": old.trackNumber, "genreIndex": old.genreIndex] as [String: Any]
        }
        let json = try JSONSerialization.data(withJSONObject: request)
        let image = metadata.artwork?.imageData ?? Data()
        let response = url.path.withCString { path in
            json.withUnsafeBytes { data in
                image.withUnsafeBytes { art in
                    yarixamp_save_mp3(path, data.bindMemory(to: UInt8.self).baseAddress, data.count,
                                      art.bindMemory(to: UInt8.self).baseAddress, art.count).copiedData()
                }
            }
        }
        let message = response.flatMap { String(data: $0, encoding: .utf8) } ?? "Could not verify the tags."
        guard message == "OK" else {
            throw NSError(domain: "YarixAmp.AudioMetadataService", code: 2, userInfo: [NSLocalizedDescriptionKey: message])
        }
    }
}

extension ID3v2Tag {
    var fields: [String] {
        func number(_ text: String) -> [String] {
            let parts = text.components(separatedBy: "/")
            return [parts[0], parts.count > 1 ? parts[1] : ""]
        }
        var fields = [self.title, self.artist, self.album, "", self.year]
        fields += number(self.trackNumber) + number(self.discNumber)
        fields += [self.genre, self.composer, self.comment, self.copyright, self.encodedBy, self.originalArtist, self.url]
        return fields
    }
}
