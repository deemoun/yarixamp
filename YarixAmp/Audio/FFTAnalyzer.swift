import Foundation
import AVFoundation
import YarixAmpCore
import os

/// The mixer publishes a bounded stereo snapshot. Only the visualizer's render thread calls its engine.
enum VisualizerPCMFeed {
    private static let capacity = Int(AppConstants.Audio.bufferSize)
    /// Frames per envelope point: ~6 ms at 44.1 kHz, the scrolling waveform's column
    static let envelopeBlock = 256
    /// Envelope points kept for the reader, about 1.5 s at 44.1 kHz
    private static let envelopeCapacity = 256

    private struct Buffer: Sendable {
        var isActive = false
        var frameCount = 0
        var sampleRate = 44_100.0
        var samples = [Float](repeating: 0, count: capacity * 2)
        /// Every buffer's mono min, max pairs, one pair a block, until the reader takes them
        var envelope: [Float] = []
        var blockLow: Float = 0
        var blockHigh: Float = 0
        var blockFrames = 0
    }

    private static let buffer = OSAllocatedUnfairLock(initialState: Buffer())

    static func setActive(_ active: Bool) {
        buffer.withLock {
            $0.isActive = active
            if !active {
                $0.frameCount = 0
                $0.envelope.removeAll(keepingCapacity: true)
                $0.blockFrames = 0
            }
        }
    }

    /// `gain` undoes the volume control, as for the spectrum and the oscilloscope
    static func add(_ audio: AVAudioPCMBuffer, gain: Float = 1) {
        guard let channels = audio.floatChannelData else { return }
        buffer.withLockIfAvailableUnchecked { buffer in
            guard buffer.isActive else { return }
            let count = min(Int(audio.frameLength), capacity)
            let stride = audio.stride
            let start = (Int(audio.frameLength) - count) * stride
            let left = channels[0]
            let right = channels[audio.format.channelCount > 1 ? 1 : 0]
            for frame in 0..<count {
                buffer.samples[frame * 2] = left[start + frame * stride] * gain
                buffer.samples[frame * 2 + 1] = right[start + frame * stride] * gain
            }
            buffer.frameCount = count
            buffer.sampleRate = audio.format.sampleRate
            // The envelope covers all of the audio, not only the snapshot's last frames
            for frame in 0..<Int(audio.frameLength) {
                let sample = (left[frame * stride] + right[frame * stride]) * 0.5 * gain
                if buffer.blockFrames == 0 {
                    buffer.blockLow = sample
                    buffer.blockHigh = sample
                } else {
                    buffer.blockLow = min(buffer.blockLow, sample)
                    buffer.blockHigh = max(buffer.blockHigh, sample)
                }
                buffer.blockFrames += 1
                guard buffer.blockFrames == envelopeBlock else { continue }
                buffer.blockFrames = 0
                if buffer.envelope.count < envelopeCapacity * 2 {
                    buffer.envelope.append(buffer.blockLow)
                    buffer.envelope.append(buffer.blockHigh)
                }
            }
        }
    }

    /// Takes the envelope gathered since the last call: min, max pairs, oldest first
    static func consumeEnvelope(_ read: ([Float]) -> Void) {
        buffer.withLockUnchecked { buffer in
            guard !buffer.envelope.isEmpty else { return }
            read(buffer.envelope)
            buffer.envelope.removeAll(keepingCapacity: true)
        }
    }

    /// Rate of the last buffer (the mixer's output), for visualizers that map FFT bins to frequencies
    static var sampleRate: Double { buffer.withLock { $0.sampleRate } }

    static func consume(_ read: (UnsafePointer<Float>, Int) -> Void) {
        buffer.withLockUnchecked { buffer in
            guard buffer.frameCount > 0 else { return }
            buffer.samples.withUnsafeBufferPointer {
                read($0.baseAddress!, buffer.frameCount)
            }
            buffer.frameCount = 0
        }
    }
}

/// Spectrum (19 bars) and oscilloscope (76 points) analysis for the Winamp visualizer.
///
/// All scratch buffers, the Hann window and the bar-to-bin mapping are allocated once, so analysing an
/// audio buffer causes no heap allocations. Not thread-safe: use from a single thread (the mixer tap).
public final class FFTAnalyzer {
    public let windowSize: Int
    private let analyzer: OpaquePointer

    public init(fftSize: Int = 1024) {
        windowSize = fftSize
        analyzer = yarixamp_fft_new(fftSize)!
    }

    deinit { yarixamp_fft_free(analyzer) }

    /// Analyses `buffer` in place into `spectrum` (19 values, 0...1) and `waveform` (76 values, -1...1).
    /// Returns false (and zeroes both outputs) when the buffer is silent, so callers can skip redraws.
    @discardableResult
    public func analyze(buffer: AVAudioPCMBuffer, gain: Float = 1, spectrum: inout [Float], waveform: inout [Float]) -> Bool {
        guard let channels = buffer.floatChannelData, buffer.frameLength > 0 else {
            zero(&spectrum); zero(&waveform)
            return false
        }
        return analyze(channels: channels, channelCount: Int(buffer.format.channelCount),
                       startFrame: 0, frameCount: Int(buffer.frameLength), gain: gain,
                       spectrum: &spectrum, waveform: &waveform)
    }

    /// Analyses the window `startFrame ..< startFrame + frameCount` of non-interleaved float channels.
    /// `gain` multiplies the samples first (the tap sits after the volume control, the display must not follow it).
    @discardableResult
    public func analyze(channels: UnsafePointer<UnsafeMutablePointer<Float>>, channelCount: Int,
                        startFrame: Int, frameCount: Int, gain: Float = 1,
                        spectrum: inout [Float], waveform: inout [Float]) -> Bool {
        guard startFrame >= 0, frameCount > 0, channelCount > 0, gain.isFinite else {
            zero(&spectrum); zero(&waveform)
            return false
        }

        let bars = spectrum.count, points = waveform.count
        return yarixamp_fft(analyzer, channels, channelCount, startFrame, frameCount, gain,
                            &spectrum, bars, &waveform, points, AppConstants.Visualizer.Scope.sampleStep)
    }

    private func zero(_ values: inout [Float]) {
        for i in values.indices { values[i] = 0 }
    }

    // MARK: - Convenience (allocating) API

    /// Returns 19 spectral bins (0.0 ... 1.0) scaled for the Winamp spectrum display.
    public func analyzeSpectrum(buffer: AVAudioPCMBuffer) -> [Float] {
        var spectrum = [Float](repeating: 0, count: AppConstants.Visualizer.numSpectrumBars)
        var waveform = [Float](repeating: 0, count: AppConstants.Visualizer.numWaveformPoints)
        analyze(buffer: buffer, spectrum: &spectrum, waveform: &waveform)
        return spectrum
    }

    /// Returns 76 waveform points (-1.0 ... 1.0) for the oscilloscope display.
    public func analyzeWaveform(buffer: AVAudioPCMBuffer) -> [Float] {
        var spectrum = [Float](repeating: 0, count: AppConstants.Visualizer.numSpectrumBars)
        var waveform = [Float](repeating: 0, count: AppConstants.Visualizer.numWaveformPoints)
        analyze(buffer: buffer, spectrum: &spectrum, waveform: &waveform)
        return waveform
    }
}

/// Visualizer frames shared between the audio tap thread and the main thread.
///
/// AVAudioEngine delivers tap buffers of ~100 ms regardless of the requested size, i.e. only ~10 per second.
/// The tap therefore analyses each buffer in 1024-frame windows into consecutive slots of this ring and
/// schedules one main-thread delivery per window, spaced by the window duration (~43 fps at 44.1 kHz).
/// All slots are allocated once and updated in place.
public final class VisualizerFrameBuffer {
    public static let slotCount = 16

    private let lock = NSLock()
    private var spectrumSlots: [[Float]]
    private var waveformSlots: [[Float]]
    private var nextSlot = 0
    private var publishedSlot = 0

    public init() {
        // Thin-band resolution (76); thick bars are derived from it by the view
        spectrumSlots = Array(repeating: [Float](repeating: 0, count: AppConstants.Visualizer.numThinBands), count: VisualizerFrameBuffer.slotCount)
        waveformSlots = Array(repeating: [Float](repeating: 0, count: AppConstants.Visualizer.numWaveformPoints), count: VisualizerFrameBuffer.slotCount)
    }

    /// Tap thread: fill the next slot in place and return its index for a later `publish(slot:)`.
    func write(_ body: (inout [Float], inout [Float]) -> Void) -> Int {
        lock.lock()
        defer { lock.unlock() }
        let slot = nextSlot
        nextSlot = (nextSlot + 1) % VisualizerFrameBuffer.slotCount
        body(&spectrumSlots[slot], &waveformSlots[slot])
        return slot
    }

    /// Main thread: make `slot` the frame returned by `read`.
    func publish(slot: Int) {
        lock.lock()
        publishedSlot = slot
        lock.unlock()
    }

    /// Main thread: copy the published frame into the caller's arrays (no allocation when sizes match).
    /// Returns true if anything changed.
    @discardableResult
    public func read(spectrum outSpectrum: inout [Float], waveform outWaveform: inout [Float]) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        var changed = false
        changed = VisualizerFrameBuffer.copy(spectrumSlots[publishedSlot], into: &outSpectrum) || changed
        changed = VisualizerFrameBuffer.copy(waveformSlots[publishedSlot], into: &outWaveform) || changed
        return changed
    }

    /// Zeroes the published frame (used on pause/stop).
    public func clear() {
        lock.lock()
        defer { lock.unlock() }
        for i in spectrumSlots[publishedSlot].indices { spectrumSlots[publishedSlot][i] = 0 }
        for i in waveformSlots[publishedSlot].indices { waveformSlots[publishedSlot][i] = 0 }
    }

    private static func copy(_ source: [Float], into target: inout [Float]) -> Bool {
        if target.count != source.count {
            target = source
            return true
        }
        var changed = false
        for i in source.indices where target[i] != source[i] {
            target[i] = source[i]
            changed = true
        }
        return changed
    }
}
