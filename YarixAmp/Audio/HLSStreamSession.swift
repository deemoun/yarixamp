import YarixAmpCore
import Foundation

/// What the engine needs from a radio connection: SHOUTcast / Icecast (ICY) or HTTP Live Streaming
public protocol RadioStreamSession: AnyObject {
    /// Content-Type of the audio handed to `onAudioData`, known before its first bytes
    var contentType: String? { get }
    var genre: String? { get }
    var onMetadataUpdate: ((_ artist: String, _ title: String, _ bitrate: Int?, _ sampleRate: Int?, _ isSong: Bool) -> Void)? { get set }
    /// Compressed audio, in order, one call at a time
    var onAudioData: ((Data) -> Void)? { get set }
    /// The connection ended (not after `stop()`)
    var onFinished: ((Error?) -> Void)? { get set }
    func start()
    func stop()
}

extension ICYStreamSession: RadioStreamSession {}

/// HTTP Live Streaming radio (BBC, FIP, RTL, NHK...): reads the playlist, fetches each new segment and hands its audio
/// to the same decoder as SHOUTcast streams, so EQ, DSP and the visualizer work. Segments measured on stations:
/// MPEG-TS with AAC inside, and packed AAC with an ID3 tag in front. fMP4 segments, encryption and LATM audio are
/// left to AVPlayer (the engine's fallback).
/// shortcut: in-segment ID3 titles aren't read: of ~40 stations measured none sent TIT2 / TPE1 (only timestamps, RTL 102.5
/// its own JSON with the show); read them if a station that does shows up
public final class HLSStreamSession: RadioStreamSession {
    public let playlistURL: URL
    public private(set) var contentType: String?
    public let genre: String? = nil
    public var onMetadataUpdate: ((_ artist: String, _ title: String, _ bitrate: Int?, _ sampleRate: Int?, _ isSong: Bool) -> Void)?
    public var onAudioData: ((Data) -> Void)?
    public var onFinished: ((Error?) -> Void)?
    private var task: Task<Void, Never>?

    /// Content-Type that makes the engine hand the stream to AVPlayer
    static let fallbackContentType = "application/vnd.apple.mpegurl"

    public init(url: URL) { playlistURL = url }
    deinit { task?.cancel() }

    public func start() {
        stop()
        task = Task { [weak self] in await self?.run() }
    }

    public func stop() {
        task?.cancel()
        task = nil
    }

    private func run() async {
        do {
            // A master playlist points to the media playlist; a media playlist read here is used as is
            var media = playlistURL
            var playlist = HLSPlaylist.parse(try await text(media), base: media)
            if let variant = playlist.preferredVariant {
                media = variant
                playlist = HLSPlaylist.parse(try await text(media), base: media)
            }
            var next: Int?
            while !Task.isCancelled {
                guard !playlist.isEncrypted, !playlist.hasInitSection else { return handOver() }
                let first = playlist.mediaSequence
                for (offset, segment) in playlist.segments.enumerated().dropFirst(playlist.startIndex) {
                    guard let audio = HLSSegment.audio(from: try await data(segment)) else { return handOver() }
                    try Task.checkCancellation()
                    if contentType == nil { contentType = audio.contentType }
                    onAudioData?(audio.bytes)
                    next = first + offset + 1
                }
                if playlist.isEnded { break }
                // RFC 8216 §6.3.4: reload a live playlist after half its target duration
                try await Task.sleep(for: .seconds(max(1, playlist.targetDuration / 2)))
                playlist = HLSPlaylist.parse(try await text(media), base: media, next: next)
            }
            if !Task.isCancelled { onFinished?(nil) }
        } catch {
            if !Task.isCancelled && !(error is CancellationError) { onFinished?(error) }
        }
    }

    /// Segments this client can't read: the engine's decoder refuses this Content-Type and AVPlayer takes the stream
    private func handOver() {
        guard !Task.isCancelled else { return }
        contentType = Self.fallbackContentType
        onAudioData?(Data())
    }

    /// `limit`: playlists only; segments are finite and come every few seconds, so they skip the byte-by-byte reader
    private func data(_ url: URL, limit: Int = YarixAmpNetwork.maxSegmentBytes) async throws -> Data {
        var request = URLRequest(url: url)
        request.timeoutInterval = 20
        request.cachePolicy = .reloadIgnoringLocalAndRemoteCacheData
        request.setValue(AppConstants.App.streamUserAgent, forHTTPHeaderField: "User-Agent")
        let (data, response) = try await YarixAmpNetwork.data(for: request, limit: limit)
        if let http = response as? HTTPURLResponse, !(200..<300).contains(http.statusCode) {
            throw URLError(.badServerResponse, userInfo: [NSLocalizedDescriptionKey: "HTTP \(http.statusCode)"])
        }
        return data
    }

    private func text(_ url: URL) async throws -> String { TextEncoding.decode(try await data(url, limit: YarixAmpNetwork.maxPlaylistBytes)) }
}

struct HLSPlaylist: Decodable {
    let variants, audioRenditions, segments: [URL]
    let preferredVariant: URL?
    let mediaSequence, startIndex: Int
    let targetDuration: Double
    let isEnded, isEncrypted, hasInitSection: Bool

    static let defaultTargetDuration: Double = 6
    static let maxTargetDuration: Double = 3600

    static func isHLS(_ text: String) -> Bool { text.contains("#EXT-X-TARGETDURATION") || text.contains("#EXT-X-STREAM-INF") }

    static func parse(_ text: String, base: URL, next: Int? = nil) -> HLSPlaylist {
        let result = Data(text.utf8).withUnsafeBytes {
            yarixamp_hls(base.absoluteString, $0.bindMemory(to: UInt8.self).baseAddress, $0.count, Int64(next ?? -1))
        }
        return result.copiedData().flatMap { try? JSONDecoder().decode(Self.self, from: $0) }
            ?? Self(variants: [], audioRenditions: [], segments: [], preferredVariant: nil, mediaSequence: 0,
                    startIndex: 0, targetDuration: defaultTargetDuration, isEnded: true, isEncrypted: false, hasInitSection: true)
    }
}

enum HLSSegment {
    static func audio(from data: Data) -> (bytes: Data, contentType: String)? {
        var aac = false
        let result = data.withUnsafeBytes {
            yarixamp_hls_audio($0.bindMemory(to: UInt8.self).baseAddress, $0.count, &aac)
        }
        return result.copiedData().map { ($0, aac ? "audio/aac" : "audio/mpeg") }
    }
}
