import Foundation
import AppKit

// MARK: - Standard ID3 Genres
public struct ID3Genre {
    public static let allGenres: [String] = [
        "Blues", "Classic Rock", "Country", "Dance", "Disco", "Funk", "Grunge", "Hip-Hop",
        "Jazz", "Metal", "New Age", "Oldies", "Other", "Pop", "R&B", "Rap",
        "Reggae", "Rock", "Techno", "Industrial", "Alternative", "Ska", "Death Metal", "Pranks",
        "Soundtrack", "Euro-Techno", "Ambient", "Trip-Hop", "Vocal", "Jazz+Funk", "Fusion", "Trance",
        "Classical", "Instrumental", "Acid", "House", "Game", "Sound Clip", "Gospel", "Noise",
        "AlternRock", "Bass", "Soul", "Punk", "Space", "Meditative", "Instrumental Pop", "Instrumental Rock",
        "Ethnic", "Gothic", "Darkwave", "Techno-Industrial", "Electronic", "Pop-Folk", "Eurodance", "Dream",
        "Southern Rock", "Comedy", "Cult", "Gangsta", "Top 40", "Christian Rap", "Pop/Funk", "Jungle",
        "Native American", "Cabaret", "New Wave", "Psychadelic", "Rave", "Showtunes", "Trailer", "Lo-Fi",
        "Tribal", "Acid Punk", "Acid Jazz", "Polka", "Retro", "Musical", "Rock & Roll", "Hard Rock",
        "Folk", "Folk-Rock", "National Folk", "Swing", "Fast Fusion", "Bebob", "Latin", "Revival",
        "Celtic", "Bluegrass", "Avantgarde", "Gothic Rock", "Progressive Rock", "Psychedelic Rock", "Symphonic Rock", "Slow Rock",
        "Big Band", "Chorus", "Easy Listening", "Acoustic", "Humour", "Speech", "Chanson", "Opera",
        "Chamber Music", "Sonata", "Symphony", "Booty Bass", "Primus", "Porn Groove", "Satire", "Slow Jam",
        "Club", "Tango", "Samba", "Folklore", "Ballad", "Power Ballad", "Rhythm Blues", "Soft Rock",
        "Indie", "Club-House", "Hardcore", "Terror", "Indie Rock", "BritPop", "Afro-Punk", "Polsk Punk",
        "Beat", "Christian Gangsta Rap", "Heavy Metal", "Black Metal", "Crossover", "Contemporary Christian", "Christian Rock", "Merengue",
        "Salsa", "Thrash Metal", "Anime", "JPop", "Synthpop", "Abstract", "Art Rock", "Baroque",
        "Bhangra", "Big Beat", "Breakbeat", "Chillout", "Downtempo", "Dub", "EBM", "Eclectic",
        "Electro", "Electroclash", "Emo", "Experimental", "Garage", "Global", "IDM", "Illbient",
        "Industro-Goth", "Jam Band", "Krautrock", "Leftfield", "Lounge", "Math Rock", "New Romantic", "Nu-Breakz",
        "Post-Punk", "Post-Rock", "Psytrance", "Shoegaze", "Space Rock", "Trop Rock", "World Music", "Neoclassical"
    ]
    
    public static func name(for index: UInt8) -> String {
        let idx = Int(index)
        if idx >= 0 && idx < allGenres.count {
            return allGenres[idx]
        }
        return "Unknown"
    }
    
    public static func index(for name: String) -> UInt8 {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        for (i, genre) in allGenres.enumerated() {
            if genre.lowercased() == trimmed {
                return UInt8(i)
            }
        }
        return 255 // 255 = None / Unknown in ID3v1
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
    
    /// Copies relevant fields from ID3v2 to ID3v1 (truncating to ID3v1 character limits)
    public mutating func copyToID3v1() {
        id3v1.hasTag = true
        id3v1.title = String(id3v2.title.prefix(30))
        id3v1.artist = String(id3v2.artist.prefix(30))
        id3v1.album = String(id3v2.album.prefix(30))
        id3v1.year = String(id3v2.year.prefix(4))
        id3v1.comment = String(id3v2.comment.prefix(28))
        
        let trackStr = id3v2.trackNumber.components(separatedBy: "/").first ?? id3v2.trackNumber
        if let t = UInt8(trackStr.trimmingCharacters(in: .whitespaces)) {
            id3v1.trackNumber = t
        }
        
        id3v1.genreIndex = ID3Genre.index(for: id3v2.genre)
    }
    
    /// Copies fields from ID3v1 into ID3v2
    public mutating func copyFromID3v1() {
        id3v2.hasTag = true
        // Never copy "?" placeholders (see ID3v1Tag.isPlaceholder) over real text
        func usable(_ value: String) -> Bool { !value.isEmpty && !ID3v1Tag.isPlaceholder(value) }
        if usable(id3v1.title) { id3v2.title = id3v1.title }
        if usable(id3v1.artist) { id3v2.artist = id3v1.artist }
        if usable(id3v1.album) { id3v2.album = id3v1.album }
        if !id3v1.year.isEmpty { id3v2.year = id3v1.year }
        if id3v1.trackNumber > 0 { id3v2.trackNumber = "\(id3v1.trackNumber)" }
        if usable(id3v1.comment) { id3v2.comment = id3v1.comment }
        if id3v1.genreIndex < ID3Genre.allGenres.count {
            id3v2.genre = ID3Genre.name(for: id3v1.genreIndex)
        }
    }
}
