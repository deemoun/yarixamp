import YarixAmpCore
import Foundation
import AppKit

// MARK: - Standard ID3 Genres
public struct ID3Genre {
    public static let allGenres: [String] = {
        guard let data = yarixamp_id3_draft(3, nil, 0).copiedData() else { return [] }
        return (try? JSONDecoder().decode([String].self, from: data)) ?? []
    }()

    public static func name(for index: UInt8) -> String {
        let idx = Int(index)
        if idx >= 0 && idx < allGenres.count {
            return allGenres[idx]
        }
        return "Unknown"
    }
}

// MARK: - Audio Technical Stream Info
public struct AudioTechnicalInfo: Equatable {
    public var fileSize: Int64 = 0
    public var headerOffset: Int64 = 0
    public var duration: TimeInterval = 0
    public var formatDescription: String = "MPEG 1.0 layer 3"
    public var bitrate: Int = 0 // in kbps (e.g. 320)
    public var isVBR: Bool = false
    public var sampleRate: Double = 44100.0
    public var channels: Int = 2
    public var channelMode: String = "Joint Stereo"
    public var hasCRC: Bool = false
    public var isCopyrighted: Bool = false
    public var isOriginal: Bool = true
    public var emphasis: String = "None"
    /// Set when an MPEG audio frame header was found (MP3 / MP2 / MP1): the "MPEG info" box applies
    public var isMPEG: Bool = false
    /// Samples per MPEG frame (1152 / 576 / 384), for the frame count Winamp shows
    public var samplesPerFrame: Int = 0
    
    public init() {}
    
    public var frameCount: Int {
        guard samplesPerFrame > 0, duration > 0 else { return 0 }
        return Int((duration * sampleRate / Double(samplesPerFrame)).rounded())
    }
    
    public var formattedDuration: String {
        let m = Int(duration) / 60
        let s = Int(duration) % 60
        return String(format: "%d:%02d", m, s)
    }
    
    public var formattedFileSize: String {
        let formatter = NumberFormatter()
        formatter.numberStyle = .decimal
        let numStr = formatter.string(from: NSNumber(value: fileSize)) ?? "\(fileSize)"
        let mb = Double(fileSize) / (1024.0 * 1024.0)
        return String(format: "%@ bytes (%.2f MB)", numStr, mb)
    }
}

// MARK: - ID3v1 Tag
public struct ID3v1Tag: Equatable {
    public var hasTag: Bool = false
    public var title: String = ""
    public var artist: String = ""
    public var album: String = ""
    public var year: String = ""
    public var comment: String = ""
    public var trackNumber: UInt8 = 0
    public var genreIndex: UInt8 = 255
    
    public init() {}
    
    /// Taggers that can't store Cyrillic in ID3v1 write "?" for every letter ("?????", "?? ? ??????")
    public static func isPlaceholder(_ value: String) -> Bool {
        value.contains("?") && value.allSatisfy { $0 == "?" || $0.isWhitespace || $0.isPunctuation }
    }
}

// MARK: - ID3v2 Tag
public struct ID3v2Tag: Equatable {
    public var hasTag: Bool = false
    public var title: String = ""
    public var artist: String = ""
    public var album: String = ""
    public var year: String = ""
    public var trackNumber: String = "" // "5" or "5/12"
    public var discNumber: String = ""  // "1" or "1/1"
    public var genre: String = ""
    public var composer: String = ""
    public var originalArtist: String = ""
    public var copyright: String = ""
    public var url: String = ""
    public var encodedBy: String = ""
    public var comment: String = ""
    
    public init() {}
}

// MARK: - Embedded Artwork
public struct ArtworkInfo: Equatable {
    public var imageData: Data
    public var mimeType: String
    public var description: String
    
    public init(imageData: Data, mimeType: String = "image/jpeg", description: String = "Cover (front)") {
        self.imageData = imageData
        self.mimeType = mimeType
        self.description = description
    }
    
    /// A picture that came without its type
    init(cover data: Data) {
        self.init(imageData: data, mimeType: data.starts(with: [0x89, 0x50]) ? "image/png" : "image/jpeg")
    }
    
    public var image: NSImage? {
        return NSImage(data: imageData)
    }
}

// MARK: - Complete Track Metadata
public struct AudioFileMetadata: Equatable {
    public var url: URL
    public var techInfo: AudioTechnicalInfo
    public var id3v1: ID3v1Tag
    public var id3v2: ID3v2Tag
    public var artwork: ArtworkInfo?
    public var isReadOnly: Bool = false
    /// Where a network track's file is, as its server or plug-in names it
    public var location: String?
    
    public init(url: URL) {
        self.url = url
        self.techInfo = AudioTechnicalInfo()
        self.id3v1 = ID3v1Tag()
        self.id3v2 = ID3v2Tag()
    }
    
    public mutating func copyToID3v1() { updateDraft(1) }
    public mutating func copyFromID3v1() { updateDraft(2) }

    mutating func updateDraft(_ action: UInt8) {
        struct Draft: Codable {
            var v1, v2: Bool
            var tag: AudioMetadataService.LegacyFields
            var values: [String]
        }
        let t = id3v1
        let old = AudioMetadataService.LegacyFields(title: t.title, artist: t.artist, album: t.album,
            year: t.year, comment: t.comment, trackNumber: t.trackNumber, genreIndex: t.genreIndex)
        let draft = Draft(v1: t.hasTag, v2: id3v2.hasTag, tag: old, values: id3v2.fields)
        guard let data = try? JSONEncoder().encode(draft),
              let result = data.withUnsafeBytes({ yarixamp_id3_draft(action, $0.bindMemory(to: UInt8.self).baseAddress, $0.count).copiedData() }),
              let output = try? JSONDecoder().decode(Draft.self, from: result), output.values.count == 16 else { return }
        id3v1 = output.tag.tag
        id3v1.hasTag = output.v1
        id3v2.hasTag = output.v2
        let f = output.values
        id3v2.title = f[0]
        id3v2.artist = f[1]
        id3v2.album = f[2]
        id3v2.year = f[4]
        if f[5] != draft.values[5] { id3v2.trackNumber = f[5] }
        id3v2.genre = f[9]
        id3v2.comment = f[11]
    }
}
