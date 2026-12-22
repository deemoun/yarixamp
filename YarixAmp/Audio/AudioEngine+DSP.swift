import YarixAmpCore
import Foundation
import AVFoundation
import YarixAmpObjC

extension AudioEngine {
    var builtinUnit: YarixAmpDSPUnit? { sourceMixer.auAudioUnit as? YarixAmpDSPUnit }

    func setupDSP() { updateEffects() }
    private func updateEffects() {
        let player = corePlayer
        for (band, gain) in eqGains.enumerated() { yarixamp_player_eq(player, band, gain) }
        yarixamp_player_preamp(player, preamp)
        yarixamp_player_eq_enabled(player, eqEnabled)
        let rate = yarixamp_player_speed(player, isDspEnabled ? Float(currentPlaybackRate) : 1,
                                         isDspEnabled ? Float(currentPitchSemitones) : 0)
        yarixamp_player_reverb(player, isDspEnabled ? Float(currentReverbMix) : 0, UInt32(roomPreset))
        rateNode.rate = rate
        rateNode.bypass = rate == 1
    }
    /// Applies persisted DSP settings (called once at startup).
    public func applyDSP(enabled: Bool, pitchSemitones: Double, rate: Double, reverbMix: Double, reverbPreset: Int) {
        if (0...6).contains(reverbPreset) { roomPreset = reverbPreset }
        currentPitchSemitones = pitchSemitones.isFinite ? max(-24, min(24, pitchSemitones)) : 0
        currentPlaybackRate = rate.isFinite ? max(0.5, min(2, rate)) : 1
        currentReverbMix = reverbMix.isFinite ? max(0, min(100, reverbMix)) : 0
        isDspEnabled = enabled
        updateEffects()
    }

    // MARK: - DSP/Effect plug-in (audio.process)

    var pluginDSPUnit: YarixAmpDSPUnit? { builtinUnit?.ringFolder == nil ? nil : builtinUnit }

    private func configurePlugin(_ configure: (YarixAmpDSPUnit) -> Void) {
        guard let dsp = builtinUnit else { return }
        let running = engine.isRunning
        if running {
            hardware?.stop()
            YarixAmpObjC.pause(engine)
        }
        configure(dsp)
        dsp.refreshRing()
        if running { ensureEngineRunning() }
    }

    func attachPluginDSP(folder: URL, ready: @escaping ([String: Any]) -> Void) {
        configurePlugin { dsp in
            dsp.ringFolder = folder
            dsp.ringReady = { path, rate, channels, frames, latency in
                let ring: [String: Any] = ["path": path, "rate": rate, "channels": Int(channels), "format": "f32",
                                           "frames": Int(frames), "latency": Int(latency)]
                DispatchQueue.main.async { ready(ring) }
            }
        }
    }

    func detachPluginDSP() {
        guard pluginDSPUnit != nil else { return }
        configurePlugin { dsp in
            dsp.ringFolder = nil
            dsp.ringReady = nil
        }
    }

    func flushPluginDSP() { pluginDSPUnit?.flush() }
    // MARK: - Volume / Balance
    public func setVolume(_ volume: Double) {
        let v = Float(volume.isFinite ? max(0, min(1, volume)) : 0)
        yarixamp_player_set_volume(corePlayer, v)
        streamPlayer?.volume = v
        onVolumeUpdate?(Double(v))
    }

    /// Sets the level of the loaded file in dB; the Rust ramp multiplies this level during a crossfade.
    public func setTrackGain(_ decibels: Double, forPath path: String) {
        guard path == gainPath else { return }
        trackGain = Self.gainFactor(decibels)
        playerNode.volume = trackGain
    }

    /// A player node's volume above 1 boosts: quiet recordings come up. Keeping clear of clipping is the plug-in's
    /// call (it knows the peaks); YarixAmp only caps the boost so a faulty answer can't blast the speakers.
    static func gainFactor(_ decibels: Double) -> Float {
        yarixamp_track_gain(decibels, AppConstants.Audio.trackGainBoostLimit)
    }

    public func setBalance(_ balance: Double) {
        self.balance = balance.isFinite ? max(-1, min(1, balance)) : 0
    }

    // MARK: - Equalizer
    public func setEqEnabled(_ enabled: Bool) {
        eqEnabled = enabled
        updateEffects()
    }

    public func setPreamp(gainDb: Float) {
        preamp = gainDb.isFinite ? gainDb : 0
        updateEffects()
    }

    public func setEQBand(index: Int, gainDb: Float) {
        guard eqGains.indices.contains(index) else { return }
        eqGains[index] = gainDb.isFinite ? gainDb : 0
        updateEffects()
    }

    public func setDspEnabled(_ enabled: Bool) {
        isDspEnabled = enabled
        updateEffects()
    }

    public func setPitchSemitones(_ semitones: Double) {
        applyDSP(enabled: isDspEnabled, pitchSemitones: semitones, rate: currentPlaybackRate, reverbMix: currentReverbMix, reverbPreset: roomPreset)
    }

    public func setPlaybackRate(_ rate: Double) {
        applyDSP(enabled: isDspEnabled, pitchSemitones: currentPitchSemitones, rate: rate, reverbMix: currentReverbMix, reverbPreset: roomPreset)
    }

    public func setReverbMix(_ percent: Double) {
        applyDSP(enabled: isDspEnabled, pitchSemitones: currentPitchSemitones, rate: currentPlaybackRate, reverbMix: percent, reverbPreset: roomPreset)
    }

    public func setReverbPreset(index: Int) {
        guard (0...6).contains(index) else { return }
        roomPreset = index
        updateEffects()
    }

    public var isDspTimePitchActive: Bool { isDspEnabled && (currentPlaybackRate != 1 || currentPitchSemitones != 0) }
    public var isDspReverbActive: Bool { isDspEnabled && currentReverbMix > 0 }
    public var isDspTimePitchBypassed: Bool { !isDspTimePitchActive }

    public func resetDSP() {
        applyDSP(enabled: false, pitchSemitones: 0, rate: 1, reverbMix: 0, reverbPreset: AppConstants.Audio.defaultReverbPresetIndex)
    }
}
