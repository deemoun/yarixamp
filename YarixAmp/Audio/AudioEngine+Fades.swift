import YarixAmpCore
import Foundation
import AVFoundation
import YarixAmpObjC

extension AudioEngine {
    // MARK: - Fades

    /// Output ▸ Configure ▸ Fading / Other
    var output: OutputSettings { PersistenceManager.shared.state.output }

    /// Fade on pause/stop (0 = off)
    var fadeOutDuration: TimeInterval { output.fadeLength(.pauseStop) }

    /// Seconds of the current track that play (a CUE range, or up to the silence the remover cuts at the end)
    var playEnd: TimeInterval { sampleRate > 0 ? Double(rangeEndFrame - rangeStartFrame) / sampleRate : fileDuration }

    /// Ramps the source gain (independent of the user's volume). A newer fade supersedes an older one,
    /// whose completion is then called with `false`.
    func fade(to target: Float, duration: TimeInterval, completion: ((Bool) -> Void)? = nil) {
        fadeTimer?.invalidate()
        fadeTimer = nil
        let superseded = fadeCompletion
        fadeCompletion = nil
        fadeToken += 1
        superseded?(false)

        guard duration > AppConstants.Audio.fadeInstantThreshold else {
            fadeGain = target
            completion?(true)
            return
        }

        let token = fadeToken
        yarixamp_transition(mix, false, target, duration)
        fadeCompletion = completion
        let timer = Timer(timeInterval: yarixamp_remaining(mix, false), repeats: false) { [weak self] _ in
            guard let self, self.fadeToken == token else { return }
            self.fadeTimer = nil
            let done = self.fadeCompletion
            self.fadeCompletion = nil
            done?(true)
        }
        RunLoop.main.add(timer, forMode: .common)
        fadeTimer = timer
    }

    /// Short anti-click fade-in from silence when starting a source.
    func fadeInFromSilence() {
        fadeGain = 0
        fade(to: 1.0, duration: AudioEngine.fadeInDuration)
    }

    func fadeOutAsync(duration: TimeInterval) async {
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            fade(to: 0, duration: duration) { _ in continuation.resume() }
        }
    }

    /// ⌘Q: with "Don't abort fadeout when YarixAmp is shutting down", the sound fades out (or a fade already running ends)
    /// before YarixAmp quits. Returns how long to wait; the status stays as it is, so the session saves it as playing.
    public func fadeOutForQuit() -> TimeInterval {
        guard output.finishFadeOnQuit else { return 0 }
        if fadeTimer != nil { return yarixamp_remaining(mix, false) }
        guard status == .playing, fadeOutDuration > 0 else { return 0 }
        fade(to: 0, duration: fadeOutDuration)
        return fadeOutDuration
    }

    // MARK: - Silence remover

    /// Silent frames (every channel at or under `cutoffDb`) at the start and at the end of a file, each side looked
    /// for within `maxSeconds`; (0, 0) when the file is silent all through or can't be read
    nonisolated static func silentEdges(of url: URL, cutoffDb: Double, maxSeconds: TimeInterval) -> (lead: AVAudioFramePosition, trail: AVAudioFramePosition) {
        guard let file = try? AVAudioFile(forReading: url), file.length > 0 else { return (0, 0) }
        let format = file.processingFormat
        let window = min(file.length / 2, AVAudioFramePosition(maxSeconds * format.sampleRate))
        let threshold = Float(pow(10, cutoffDb / 20))
        /// Silent frames at the start of the window from `start`, or at its end
        func silentFrames(from start: AVAudioFramePosition, atEnd: Bool) -> AVAudioFramePosition? {
            file.framePosition = start
            guard window > 0, let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(window)),
                  (try? file.read(into: buffer, frameCount: AVAudioFrameCount(window))) != nil, let data = buffer.floatChannelData else { return nil }
            let channels = Int(format.channelCount), frames = Int(buffer.frameLength)
            var count = 0
            while count < frames, !(0..<channels).contains(where: { abs(data[$0][atEnd ? frames - 1 - count : count]) > threshold }) { count += 1 }
            return AVAudioFramePosition(count)
        }
        guard let lead = silentFrames(from: 0, atEnd: false), let trail = silentFrames(from: file.length - window, atEnd: true) else { return (0, 0) }
        return lead + trail < file.length ? (lead, trail) : (0, 0)
    }

    // MARK: - Crossfade

    /// Equal-power ramp: new track in on `playerNode`, the old one out on `spareNode`, then the old one stops.
    func startCrossfadeRamp(over duration: TimeInterval) {
        crossfadeTimer?.invalidate()
        yarixamp_transition(mix, true, incomingDeck, max(AppConstants.Audio.crossfadeMinDuration, duration))
        playerNode.volume = trackGain
        let timer = Timer(timeInterval: yarixamp_remaining(mix, true), repeats: false) { [weak self] _ in
            self?.cutCrossfade()
        }
        RunLoop.main.add(timer, forMode: .common)
        crossfadeTimer = timer
    }

    /// Ends a crossfade now: the old track stops, the new one plays at its own level.
    func cutCrossfade() {
        crossfadeTimer?.invalidate()
        crossfadeTimer = nil
        if isCrossfading {
            stopFileNode(spareNode)
            yarixamp_transition(mix, true, incomingDeck, 0)
            isCrossfading = false
        }
        spareNode.volume = 1
        playerNode.volume = trackGain
    }
}
