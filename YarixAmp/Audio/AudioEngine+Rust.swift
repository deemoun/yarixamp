import CryptoKit
import AVFoundation
import YarixAmpCore
import YarixAmpObjC

extension AudioEngine {
    /// One range per decoder. Only the producer accesses its handle, and the main thread owns scheduling.
    final class LocalFeed: @unchecked Sendable {
        private let file: AVAudioFile
        private let start: AVAudioFramePosition
        private let frames: AVAudioFrameCount
        private let node: AVAudioPlayerNode
        private let ready: () -> Void
        private let done: () -> Void
        private let converter: PCMRateConverter
        private var decoder: OpaquePointer?
        private var remaining: AVAudioFrameCount
        var decodedFrames: AVAudioFrameCount { frames - remaining }
        private var pending = 0
        private var reading = false
        private(set) var queuedEnd = false
        var cancelled = false

        init(file: AVAudioFile, from: AVAudioFramePosition, frames: AVAudioFrameCount,
             node: AVAudioPlayerNode, converter: PCMRateConverter, ready: @escaping () -> Void, done: @escaping () -> Void) {
            self.file = file
            self.start = from
            self.frames = frames
            self.remaining = frames
            self.node = node
            self.converter = converter
            self.ready = ready
            self.done = done
        }

        deinit { yarixamp_deck_close(decoder) }

        private func read(_ count: AVAudioFrameCount) -> AVAudioPCMBuffer? {
            let format = file.processingFormat
            if decoder == nil {
                guard let handle = try? FileHandle(forReadingFrom: file.url) else { return nil }
                defer { try? handle.close() }
                decoder = yarixamp_deck_open(handle.fileDescriptor, UInt64(start), UInt64(frames),
                                             UInt32(format.sampleRate), format.channelCount)
            }
            guard let decoder, let stereo = AVAudioFormat(standardFormatWithSampleRate: format.sampleRate, channels: 2),
                  let buffer = AVAudioPCMBuffer(pcmFormat: stereo, frameCapacity: count),
                  let planes = buffer.floatChannelData else { return nil }
            buffer.frameLength = yarixamp_deck_read(decoder, planes[0], format.channelCount == 2 ? planes[1] : nil, count)
            // Preserve unity gain instead of the mixer’s mono pan law.
            if format.channelCount == 1 { planes[1].update(from: planes[0], count: Int(buffer.frameLength)) }
            return buffer.frameLength > 0 ? buffer : nil
        }

        func fill() {
            guard !cancelled, !queuedEnd, !reading, pending < 8 else { return }
            reading = true
            let count = min(remaining, 16_384)
            DispatchQueue.global(qos: .userInitiated).async { [self] in
                let source = read(count)
                let consumed = source?.frameLength ?? 0
                let buffer = source.flatMap { converter.convert($0, last: consumed == remaining) }
                DispatchQueue.main.async { [self] in
                    reading = false
                    guard !cancelled else { return }
                    guard let buffer else { fallback(); return }
                    guard YarixAmpObjC.scheduleBuffer(on: node, buffer: buffer, onComplete: { [self] in
                        DispatchQueue.main.async { [self] in
                            guard !cancelled else { return }
                            pending -= 1
                            if queuedEnd && pending == 0 { done() }
                            else { fill() }
                        }
                    }) else { fallback(); return }
                    pending += 1
                    let first = remaining == frames
                    remaining -= consumed
                    queuedEnd = remaining == 0
                    if first { ready() }
                    fill()
                }
            }
        }

        /// The native reader can finish unsupported files and truncated ranges.
        private func fallback() {
            let offset = start + Int64(frames - remaining)
            pending += 1
            queuedEnd = true
            if !YarixAmpObjC.scheduleSegment(on: node, file: file, startingFrame: offset, frameCount: remaining, onComplete: done) {
                pending -= 1
                if pending == 0 { done() }
            }
            if remaining == frames { ready() }
        }
    }

    func queueLocal(_ file: AVAudioFile, from start: AVAudioFramePosition, frames: AVAudioFrameCount,
                    converter: PCMRateConverter, generation: Int, done: @escaping () -> Void) {
        let node = playerNode
        let queuedNext = audioFile !== file
        if !queuedNext { remoteWaiting = true }
        let feed = LocalFeed(file: file, from: start, frames: frames, node: node, converter: converter, ready: { [weak self, weak node] in
            guard !queuedNext, let self, let node, self.playbackGeneration == generation, self.playerNode === node else { return }
            self.remoteWaiting = false
            if self.status == .playing && !YarixAmpObjC.play(node), self.forceRestartEngine() {
                self.seek(to: self.currentTrackTime, fading: false)
            }
        }, done: done)
        localFeeds[ObjectIdentifier(node)] = feed
        feed.fill()
    }
}

/// Owned by one file or station producer. No conversion work runs on the HAL thread.
final class PCMRateConverter {
    let format: AVAudioFormat
    private var state: OpaquePointer?
    private let sourceRate: Double

    init(_ source: AVAudioFormat, rate: Double) {
        sourceRate = source.sampleRate
        if source.isStandard, source.channelCount <= 2, (1000...768000).contains(sourceRate),
           (8000...384000).contains(rate), rate != sourceRate,
           let target = AVAudioFormat(standardFormatWithSampleRate: rate, channels: source.channelCount) {
            format = target
        } else {
            format = source
        }
    }

    deinit { yarixamp_src_free(state) }

    func convert(_ input: AVAudioPCMBuffer, last: Bool = false) -> AVAudioPCMBuffer? {
        guard sourceRate != format.sampleRate else { return input }
        if state == nil {
            state = yarixamp_src_new(UInt32(sourceRate), UInt32(format.sampleRate), format.channelCount)
        }
        guard let state, let src = input.floatChannelData else { return nil }
        let count = yarixamp_src_count(state, input.frameLength, last)
        let stereo = format.channelCount == 2
        guard count <= 4_194_304,
              let output = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: max(1, count)),
              let dst = output.floatChannelData,
              yarixamp_src_process(state, src[0], stereo ? src[1] : nil, input.frameLength,
                                   dst[0], stereo ? dst[1] : nil, count, last) else { return nil }
        output.frameLength = count
        return output
    }
}

// The host owns cache paths and file access. Rust renders the sequence.
public enum MIDIRenderer {
    public static let extensions: Set<String> = ["mid", "midi", "rmi", "kar"]

    public static func isMIDI(_ url: URL) -> Bool {
        url.isFileURL && extensions.contains(url.pathExtension.lowercased())
    }

    /// The rendered audio for `url`, rendering it on first use (or after the MIDI file changed).
    public static func renderedFile(for url: URL) async throws -> URL {
        let cached = try cacheURL(for: url)
        if FileManager.default.fileExists(atPath: cached.path) { return cached }
        try await Task.detached(priority: .userInitiated) { try render(url, to: cached) }.value
        return cached
    }

    static func cacheURL(for url: URL) throws -> URL {
        let attributes = try FileManager.default.attributesOfItem(atPath: url.path)
        let stamp = "\(url.standardizedFileURL.path)|\((attributes[.modificationDate] as? Date)?.timeIntervalSince1970 ?? 0)|\((attributes[.size] as? Int) ?? 0)"
        let name = Insecure.MD5.hash(data: Data(stamp.utf8)).map { String(format: "%02x", $0) }.joined()
        let dir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("YarixAmp/MIDI", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent(name + ".wav")
    }

    private static func render(_ url: URL, to output: URL) throws {
        let partial = output.deletingLastPathComponent().appendingPathComponent(UUID().uuidString)
        try Data().write(to: partial, options: .withoutOverwriting)
        defer { try? FileManager.default.removeItem(at: partial) }
        let input = try FileHandle(forReadingFrom: url)
        defer { try? input.close() }
        let file = try FileHandle(forWritingTo: partial)
        let rendered = yarixamp_render_midi(input.fileDescriptor, file.fileDescriptor)
        try file.close()
        guard rendered else { throw CocoaError(.fileReadCorruptFile) }
        do { try FileManager.default.moveItem(at: partial, to: output) }
        catch CocoaError.fileWriteFileExists { return }
    }
}
