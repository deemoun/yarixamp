import Foundation
import YarixAmpCore
import CoreGraphics
import AppKit
import AVFoundation
import AudioToolbox

// MARK: - Audio Metadata Service
public class AudioMetadataService {
    public static let shared = AudioMetadataService()
    
    private init() {}
    
    // MARK: - Public Read API
    
    /// Fully reads audio stream specifications, ID3v1, ID3v2, and embedded cover art for a track URL.
    public func readMetadata(from url: URL) async -> AudioFileMetadata {
        await read(url, artwork: true)
    }

    public func readTagsAndLength(from url: URL) async -> AudioFileMetadata {
        await read(url, artwork: false)
    }

    private func read(_ url: URL, artwork: Bool) async -> AudioFileMetadata {
        var metadata = AudioFileMetadata(url: url)
        guard url.isFileURL else { return metadata }
        
        let isSecurityScoped = url.startAccessingSecurityScopedResource()
        defer {
            if isSecurityScoped {
                url.stopAccessingSecurityScopedResource()
            }
        }
        
        let parsed = portable(url, artwork: artwork)
        if let parsed, !artwork { return parsed }
        if let parsed { metadata = parsed }
        // File permissions belong to the platform host.
        if let attrs = try? FileManager.default.attributesOfItem(atPath: url.path) {
            metadata.techInfo.fileSize = (attrs[.size] as? Int64) ?? 0
            if let posix = attrs[.posixPermissions] as? NSNumber {
                let perms = posix.intValue
                if (perms & 0o200) == 0 { // no write permission
                    metadata.isReadOnly = true
                }
            }
        }
        
        if parsed != nil { return metadata }
        // Platform fallback for unsupported containers and incomplete files.
        await readTechnicalAudioInfo(from: url, into: &metadata.techInfo)
        
        readID3v1(from: url, into: &metadata.id3v1)
        
        // Rust supplies MP3 text first. AVFoundation fills missing fields and artwork.
        var items = Self.id3v2Frames(from: url)
        items += await MetadataValues.load(from: AVURLAsset(url: url))
        readAVAndID3v2Metadata(items, into: &metadata.id3v2, artwork: &metadata.artwork)
        reconcileTags(&metadata)
        return metadata
    }

    private struct Container: Decodable {
        struct MPEG: Decodable {
            let offset: Int64
            let samples: Int
            let mode, emphasis: String
            let crc, copyrighted, original: Bool
        }
        let duration, sampleRate: Double
        let channels, bitrate: Int
        let format: String
        let frames: [[String]]
        let legacy: LegacyFields?
        let mpeg: MPEG?
        let mime: String?
    }

    /// Borrow one fresh descriptor. Library and playlist reads omit picture payloads.
    func portable(_ url: URL, artwork: Bool = false) -> AudioFileMetadata? {
        guard url.isFileURL, let file = try? FileHandle(forReadingFrom: url) else { return nil }
        defer { try? file.close() }
        var cover = YarixAmpBuffer()
        let result = artwork ? yarixamp_metadata(file.fileDescriptor, &cover) : yarixamp_metadata(file.fileDescriptor, nil)
        let picture = cover.copiedData()
        guard let bytes = result.copiedData(),
              let info = try? JSONDecoder().decode(Container.self, from: bytes),
              info.duration > 0, info.duration < AppConstants.Audio.maxTrackSeconds else { return nil }
        var metadata = AudioFileMetadata(url: url)
        if info.format == "MIDI" {
            metadata.techInfo.duration = info.duration + MIDIRenderer.tail
            metadata.techInfo.formatDescription = info.format
            metadata.techInfo.sampleRate = MIDIRenderer.sampleRate
            metadata.techInfo.channelMode = "Stereo"
            reconcileTags(&metadata)
            return metadata
        }
        guard info.sampleRate > 0, info.channels > 0 else { return nil }
        var tech = AudioTechnicalInfo()
        tech.duration = info.duration
        tech.sampleRate = info.sampleRate
        tech.channels = info.channels
        tech.bitrate = info.bitrate
        tech.formatDescription = info.format
        tech.channelMode = info.channels == 1 ? "Mono" : (info.channels == 2 ? "Stereo" : "\(info.channels) Channels")
        if let mpeg = info.mpeg {
            tech.isMPEG = true
            tech.headerOffset = mpeg.offset
            tech.samplesPerFrame = mpeg.samples
            tech.channelMode = mpeg.mode
            tech.hasCRC = mpeg.crc
            tech.isCopyrighted = mpeg.copyrighted
            tech.isOriginal = mpeg.original
            tech.emphasis = mpeg.emphasis
        }
        metadata.techInfo = tech
        if let legacy = info.legacy { metadata.id3v1 = legacy.tag }
        let fields = info.frames.compactMap { pair -> MetadataValues? in
            guard pair.count == 2 else { return nil }
            return MetadataValues(key: pair[0], commonKey: nil, string: pair[1], number: nil, data: nil)
        }
        readAVAndID3v2Metadata(fields, into: &metadata.id3v2, artwork: &metadata.artwork)
        if let picture {
            metadata.artwork = ArtworkInfo(cover: picture)
            if let mime = info.mime { metadata.artwork?.mimeType = mime }
            metadata.id3v2.hasTag = true
        }
        reconcileTags(&metadata)
        return metadata
    }

    /// Fills each tag from the other where one is empty or only "?" placeholders, and the title from the file name
    private func reconcileTags(_ metadata: inout AudioFileMetadata) {
        let url = metadata.url
        // 5. If ID3v1 is empty but ID3v2 exists, populate ID3v1 draft values so user can easily toggle on
        if !metadata.id3v1.hasTag && metadata.id3v2.hasTag {
            metadata.id3v1.title = String(metadata.id3v2.title.prefix(30))
            metadata.id3v1.artist = String(metadata.id3v2.artist.prefix(30))
            metadata.id3v1.album = String(metadata.id3v2.album.prefix(30))
            metadata.id3v1.year = String(metadata.id3v2.year.prefix(4))
            metadata.id3v1.comment = String(metadata.id3v2.comment.prefix(28))
            let tStr = metadata.id3v2.trackNumber.components(separatedBy: "/").first ?? ""
            if let t = UInt8(tStr) { metadata.id3v1.trackNumber = t }
            metadata.id3v1.genreIndex = ID3Genre.index(for: metadata.id3v2.genre)
        }
        
        // 5b. ID3v1 fields that are only "?" placeholders: offer the ID3v2 text, so Update writes it back in CP1251
        if metadata.id3v1.hasTag && metadata.id3v2.hasTag {
            func repaired(_ v1: String, _ v2: String) -> String {
                ID3v1Tag.isPlaceholder(v1) && !v2.isEmpty ? String(v2.prefix(30)) : v1
            }
            metadata.id3v1.title = repaired(metadata.id3v1.title, metadata.id3v2.title)
            metadata.id3v1.artist = repaired(metadata.id3v1.artist, metadata.id3v2.artist)
            metadata.id3v1.album = repaired(metadata.id3v1.album, metadata.id3v2.album)
            metadata.id3v1.comment = ID3v1Tag.isPlaceholder(metadata.id3v1.comment) && !metadata.id3v2.comment.isEmpty
                ? String(metadata.id3v2.comment.prefix(28)) : metadata.id3v1.comment
        }
        
        // 6. If ID3v2 is empty but ID3v1 exists, populate ID3v2
        if !metadata.id3v2.hasTag && metadata.id3v1.hasTag {
            metadata.id3v2.title = metadata.id3v1.title
            metadata.id3v2.artist = metadata.id3v1.artist
            metadata.id3v2.album = metadata.id3v1.album
            metadata.id3v2.year = metadata.id3v1.year
            metadata.id3v2.comment = metadata.id3v1.comment
            if metadata.id3v1.trackNumber > 0 { metadata.id3v2.trackNumber = "\(metadata.id3v1.trackNumber)" }
            if metadata.id3v1.genreIndex < ID3Genre.allGenres.count {
                metadata.id3v2.genre = ID3Genre.name(for: metadata.id3v1.genreIndex)
            }
        }
        
        // 7. Fallback title if both tags are absent
        if metadata.id3v2.title.isEmpty && metadata.id3v1.title.isEmpty {
            metadata.id3v2.title = url.deletingPathExtension().lastPathComponent
        }
    }
    
    // MARK: - Public Write API
    
    /// Writes updated metadata (ID3v1 and ID3v2.3) in-place to the target audio file.
    public func writeMetadata(_ metadata: AudioFileMetadata, to url: URL) throws {
        let isSecurityScoped = url.startAccessingSecurityScopedResource()
        defer {
            if isSecurityScoped {
                url.stopAccessingSecurityScopedResource()
            }
        }
        
        guard FileManager.default.isWritableFile(atPath: url.path) else {
            throw NSError(domain: "YarixAmp.AudioMetadataService", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "File is read-only or permission denied: \(url.lastPathComponent)"
            ])
        }
        
        let ext = url.pathExtension.lowercased()
        if ext == "mp3" {
            try writeMP3Tags(metadata, to: url)
        } else {
            // For non-MP3 files (M4A/AAC, FLAC), we update ID3v1/ID3v2 tags via temporary copy or standard tags
            try writeNonMP3Metadata(metadata, to: url)
        }
    }
    
    // MARK: - Internal Technical Stream Extraction
    
    private func readTechnicalAudioInfo(from url: URL, into tech: inout AudioTechnicalInfo) async {
        var fileID: AudioFileID?
        let openStatus = AudioFileOpenURL(url as CFURL, .readPermission, 0, &fileID)
        if openStatus == noErr, let fileID = fileID {
            defer { AudioFileClose(fileID) }
            
            // Format & Stream description
            var asbd = AudioStreamBasicDescription()
            var asbdSize = UInt32(MemoryLayout<AudioStreamBasicDescription>.size)
            if AudioFileGetProperty(fileID, kAudioFilePropertyDataFormat, &asbdSize, &asbd) == noErr {
                tech.sampleRate = asbd.mSampleRate
                tech.channels = Int(asbd.mChannelsPerFrame)
                tech.channelMode = (tech.channels == 1) ? "Mono" : ((tech.channels == 2) ? "Stereo" : "\(tech.channels) Channels") // MPEG header scan refines it
                
                switch asbd.mFormatID {
                case kAudioFormatMPEGLayer3:
                    tech.formatDescription = "MPEG 1.0 layer 3"
                case kAudioFormatMPEG4AAC:
                    tech.formatDescription = "MPEG-4 AAC"
                case kAudioFormatAppleLossless:
                    tech.formatDescription = "Apple Lossless (ALAC)"
                case kAudioFormatFLAC:
                    tech.formatDescription = "FLAC Lossless"
                case kAudioFormatLinearPCM:
                    tech.formatDescription = "Linear PCM"
                default:
                    tech.formatDescription = "Audio Stream (\(asbd.mFormatID))"
                }
            }
            
            // Bitrate
            var bitRate: UInt32 = 0
            var bitRateSize = UInt32(MemoryLayout<UInt32>.size)
            if AudioFileGetProperty(fileID, kAudioFilePropertyBitRate, &bitRateSize, &bitRate) == noErr && bitRate > 0 {
                tech.bitrate = Int(bitRate / 1000)
            }
            
            // Estimated duration
            var estDur: Float64 = 0
            var estDurSize = UInt32(MemoryLayout<Float64>.size)
            if AudioFileGetProperty(fileID, kAudioFilePropertyEstimatedDuration, &estDurSize, &estDur) == noErr {
                tech.duration = TimeInterval(estDur)
            }
            
            // Data offset (audio stream header found at)
            var dataOffset: Int64 = 0
            var dataOffsetSize = UInt32(MemoryLayout<Int64>.size)
            if AudioFileGetProperty(fileID, kAudioFilePropertyDataOffset, &dataOffsetSize, &dataOffset) == noErr {
                tech.headerOffset = dataOffset
            }
        }
        
        // Fallback duration and bitrate via AVURLAsset if AudioToolbox yielded 0
        if tech.duration <= 0 || tech.bitrate <= 0 {
            let asset = AVURLAsset(url: url)
            let dur = (try? await asset.load(.duration)).map(CMTimeGetSeconds) ?? 0
            if dur.isFinite && dur > 0 {
                tech.duration = dur
                if tech.bitrate <= 0 && tech.fileSize > 0 {
                    tech.bitrate = Int(Double(tech.fileSize * 8) / (dur * 1000.0))
                }
            }
        }
        
    }

    // MARK: - Non-MP3 Metadata Fallback
    
    private func writeNonMP3Metadata(_ metadata: AudioFileMetadata, to url: URL) throws {
        // Non-MP3 files (e.g. M4A/FLAC) can be edited via AVAssetExportSession or local caches
        // For now, if the file cannot be modified in-place, throw informative error
        throw NSError(domain: "YarixAmp.AudioMetadataService", code: 3, userInfo: [
            NSLocalizedDescriptionKey: "In-place tag editing for .\(url.pathExtension) is not yet supported. Only MP3 ID3 tags are currently writable."
        ])
    }
}
