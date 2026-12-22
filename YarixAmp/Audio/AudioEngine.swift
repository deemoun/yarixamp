import YarixAmpCore
import Foundation
import AppKit
import AVFoundation
import YarixAmpObjC

enum AudioNodeBus {
    static let main: AVAudioNodeBus = 0
}

/// Rust processes both decks and radio in one block, including the plug-in and pre-master monitor.
/// AVFoundation schedules sources and adapts playback speed at the output.
/// Internet radio is decoded by `StreamDecoder` and played through the same graph, so EQ, DSP and the
/// visualizer work for streams too. Formats the decoder cannot handle (fMP4 or encrypted HLS) fall back to `AVPlayer`.
///
/// Main-thread confined, except for the mixer tap and the stream decoding queue.
public class AudioEngine {
    public static let shared = AudioEngine()

    // AVFoundation Engine
    let engine = AVAudioEngine()
    /// File player for the current track. Crossfading swaps it with `spareNode`, which then plays the
    /// end of the previous track while it fades out.
    var playerNode = AVAudioPlayerNode()
    var spareNode = AVAudioPlayerNode()
    /// Level of the track on `playerNode` (1 = as recorded); master gain follows the visualizer
    var trackGain: Float = 1
    /// The file `trackGain` belongs to
    var gainPath: String?
    /// Asked for a file's level in dB before it plays (plug-ins answer it); nil or 0 = as recorded
    public var trackGainFor: ((URL) async -> Double)?
    /// Asks a plug-in for the stream of its `plugin://` entry; throws when it has none
    var resolveEntry: ((URL) async throws -> URL)?
    let radio = YarixAmpRadio()
    public internal(set) var fadeGain: Float {
        get { yarixamp_fade_level(mix) }
        set { yarixamp_transition(mix, false, newValue, 0) }
    }
    public internal(set) var balance: Double = 0 {
        didSet { yarixamp_player_balance(corePlayer, Float(balance)) }
    }
    // Single-input adapters convert each source to a common format before the Rust sum.
    let adapters = [AVAudioMixerNode(), AVAudioMixerNode(), AVAudioMixerNode()]
    let sourceMixer: AVAudioUnitEffect
    var graphRate: Double { sourceMixer.outputFormat(forBus: 0).sampleRate }
    var mix: OpaquePointer { OpaquePointer((sourceMixer.auAudioUnit as! YarixAmpDSPUnit).mixHandle) }
    var incomingDeck: Float = 0
    var corePlayer: OpaquePointer { yarixamp_player(mix)! }
    public var volume: Double { Double(yarixamp_player_volume(corePlayer)) }
    let rateNode = AVAudioUnitVarispeed()
    var eqGains = [Float](repeating: 0, count: 10)
    var preamp: Float = 0
    var eqEnabled = true
    public internal(set) var currentPitchSemitones = 0.0
    public internal(set) var currentPlaybackRate = 1.0
    public internal(set) var currentReverbMix = 0.0
    var roomPreset = AppConstants.Audio.defaultReverbPresetIndex
    var localFeeds: [ObjectIdentifier: LocalFeed] = [:]

    // Analysis
    let fftAnalyzer = FFTAnalyzer(fftSize: Int(AppConstants.Audio.bufferSize))
    public let visualizerFrame = VisualizerFrameBuffer()

    // Playback state (local files, and network files read as they play)
    var audioFile: PlaybackSource?
    /// Network file feeds by player node: stopping a node ends its feed
    var remoteFeeds: [ObjectIdentifier: RemoteAudioFile.Feed] = [:]
    /// A network file's node waits for its feed to queue enough audio (start, seek, network running behind)
    var remoteWaiting = false
    var currentSecurityScopedURL: URL?
    var fileDuration: TimeInterval { yarixamp_duration(corePlayer) }
    var sampleRate: Double = AppConstants.Audio.defaultSampleRate
    var startFrameOffset: AVAudioFramePosition = 0
    /// CUE track inside the file: frames played are [rangeStartFrame, rangeEndFrame); the whole file otherwise.
    /// `fileDuration` and all times below are relative to the range start.
    var rangeStartFrame: AVAudioFramePosition = 0
    var rangeEndFrame: AVAudioFramePosition = 0
    var currentTrackTime: TimeInterval {
        get { yarixamp_position(corePlayer) }
        set { _ = yarixamp_progress(corePlayer, playbackGeneration, newValue) }
    }
    /// Invalidates completion handlers of segments scheduled before a stop/seek/new track.
    var playbackGeneration: Int { yarixamp_generation(corePlayer) }
    /// Incremented on every load(); lets a superseded concurrent load bail out after its await.
    var loadGeneration: Int { yarixamp_load_token(corePlayer) }
    /// The scheduled segment finished while a pause fade-out was in progress; resume must advance instead.
    var finishedWhilePaused = false
    private var playbackActivity: NSObjectProtocol?
    var activeLoads: Int = 0
    private var transitionCount: Int = 0
    var stalledRecoveryAttempts = 0
    /// Paused by recoverStalledOutput(); the next wake or output change plays on (exposed for tests).
    public internal(set) var pausedByStalledOutput = false

    /// True while a ProcessInfo user-initiated playback assertion is held (exposed for tests).
    public var isHoldingPlaybackActivity: Bool { playbackActivity != nil }

    public func beginTrackTransition() {
        transitionCount += 1
        updatePlaybackActivity()
    }

    public func endTrackTransition() {
        transitionCount = max(0, transitionCount - 1)
        updatePlaybackActivity()
        idleEngineIfQuiet()
    }

    func updatePlaybackActivity() {
        let shouldHold = status == .playing || activeLoads > 0 || transitionCount > 0
        if shouldHold {
            if playbackActivity == nil {
                playbackActivity = ProcessInfo.processInfo.beginActivity(
                    options: .userInitiated,
                    reason: AppConstants.Audio.playbackActivityReason
                )
            }
        } else if let playbackActivity {
            ProcessInfo.processInfo.endActivity(playbackActivity)
            self.playbackActivity = nil
        }
    }

    public internal(set) var status: PlayerStatus {
        get {
            switch yarixamp_player_status(corePlayer) {
            case 1: return .playing
            case 2: return .paused
            default: return .stopped
            }
        }
        set {
            let changed: Bool
            switch newValue {
            case .playing: changed = yarixamp_player_play(corePlayer)
            case .paused: changed = yarixamp_player_pause(corePlayer)
            case .stopped: changed = yarixamp_player_stop(corePlayer)
            }
            guard changed else { return }
            updatePlaybackActivity()
            updateAnalysisTap()
            onStatusUpdate?(newValue)
        }
    }
    public internal(set) var currentMetadata: TrackMetadata?

    // Callbacks
    public var onStatusUpdate: ((PlayerStatus) -> Void)?
    public var onTimeUpdate: ((TimeInterval) -> Void)?
    public var onSeek: ((TimeInterval) -> Void)?
    public var onVolumeUpdate: ((Double) -> Void)?
    public var onPlaybackFinished: (() -> Void)?
    
    /// Crossfade length in seconds (0 = off). The next track starts this long before the current one ends.
    public var crossfadeDuration: TimeInterval = 0
    /// Asked near a track's end: true when another file will follow (so ending early is safe).
    public var canCrossfadeIntoNext: (() -> Bool)?
    /// Early end reported; the next load overlaps instead of cutting the track.
    var crossfadeArmed = false
    var scheduledOverlap: TimeInterval = 0
    var crossfadeTimer: Timer?
    /// True while the previous track is still audible under the new one (exposed for tests).
    public internal(set) var isCrossfading = false
    /// Asked near a track's end with crossfade off: the URL that plays next, or nil (gapless)
    public var gaplessNextURL: (() -> URL?)?
    /// The next file, queued on playerNode right behind the current one
    var gaplessNext: GaplessNext?
    /// The track the node moved on to at a gapless boundary; load(url:) of it keeps it playing
    var gaplessAdoptedURL: URL?
    /// load(url:) kept the adopted track playing; the play() after it has nothing to start
    var gaplessContinues = false
    /// Seconds the node played before the current track began (one node runs across gapless tracks)
    var nodeTimeBase: TimeInterval = 0
    /// Main thread, one per 1024-frame analysis window (~43 fps at 44.1 kHz); nothing while silent.
    /// Read the frame with `frame.read(spectrum:waveform:)`.
    public var onVisualizerFrame: ((VisualizerFrameBuffer) -> Void)?
    public var onMetadataUpdate: ((_ artist: String, _ title: String, _ bitrate: Int?, _ sampleRate: Int?, _ isSong: Bool) -> Void)?
    /// Short user-facing messages for buffering, reconnects and audio output errors.
    public var onStreamEvent: ((String) -> Void)?

    /// When false (visualizer off, windows hidden/minimized) the spectrum tap is removed entirely.
    public var isAnalysisEnabled: Bool = true {
        didSet { if oldValue != isAnalysisEnabled { updateAnalysisTap() } }
    }

    // Streaming state
    public internal(set) var icySession: RadioStreamSession?
    var streamURL: URL?
    /// AVPlayer fallback for formats StreamDecoder can't decode (no EQ/DSP/visualizer there).
    var streamPlayer: AVPlayer?
    public var isStreaming: Bool { streamURL != nil }
    /// True when the current stream is decoded in-engine (EQ/DSP/visualizer apply); false for the AVPlayer fallback.
    public var isStreamDecodedInEngine: Bool { isStreaming && streamPlayer == nil }
    var streamElapsed: TimeInterval = 0
    /// Bumped whenever the network session is replaced; drops deliveries from an old session.
    var streamSessionToken: Int = 0
    /// Prevent a delayed stop from clearing a new station.
    var streamNodeToken: Int = 0
    var streamFormat: AVAudioFormat?
    public var streamBufferedSeconds: Double { radio.buffered }
    var isStreamNodeStarted = false
    /// Paused/interrupted stream: the next play() opens a fresh connection (live radio can't resume).
    var streamNeedsRestart = false
    var reconnectAttempts = 0
    var reconnectWorkItem: DispatchWorkItem?
    public static let maxReconnectAttempts = 3
    public static var reconnectDelay: TimeInterval = 2.0

    // Fades
    var fadeTimer: Timer?
    var fadeToken: Int = 0
    var fadeCompletion: ((Bool) -> Void)?
    static let fadeInDuration: TimeInterval = 0.03
    /// The next play() follows a track change (the last one ended, or a new one was loaded while playing): no "first start" fade
    var trackChangeStart = false
    /// A seek waiting for its fade-out: where it lands, in the playback generation it belongs to
    var pendingSeek: (time: TimeInterval, generation: Int, id: Int)?
    var seekCount = 0
    /// Leading silence the silence remover skips in the current track
    var silenceLead: TimeInterval = 0
    /// Output ▸ Configure ▸ Status: seconds heard since launch
    public internal(set) var totalTimePlayed: TimeInterval = 0

    // Progress tracking timer
    var playbackTimer: Timer?
    var monitorTimer: Timer?
    public internal(set) var currentOutputDeviceID: AudioDeviceID? = nil
    /// The HAL output unit (exposed for tests).
    public var engineOutputUnit: AudioUnit? { hardware?.unit ?? engine.outputNode.audioUnit }
    var hardware: YarixAmpOutput?

    private init() {
        YarixAmpDSPUnit.register()
        sourceMixer = AVAudioUnitEffect(audioComponentDescription: YarixAmpDSPUnit.sumDescription)
        let devices = AudioDeviceManager.shared
        if let device = devices.activeDevice,
           let format = AVAudioFormat(standardFormatWithSampleRate: device.sampleRate, channels: 2),
           (try? engine.enableManualRenderingMode(.realtime, format: format, maximumFrameCount: 4096)) != nil {
            hardware = YarixAmpOutput(engine: engine, device: device.id, muted: Self.isTestRun)
            if hardware == nil { engine.disableManualRenderingMode() }
        }
        setupGraph()
        setupDSP()
        setupNotifications()

        // Restore custom output device if saved in persistence
        if let savedUID = PersistenceManager.shared.state.selectedAudioOutputDeviceUID,
           let found = AudioDeviceManager.shared.availableDevices.first(where: { $0.uid == savedUID }) {
            setOutputDevice(deviceID: found.id)
        }
    }

    deinit {
        monitorTimer?.invalidate()
        hardware?.stop()
        NotificationCenter.default.removeObserver(self)
        NSWorkspace.shared.notificationCenter.removeObserver(self)
        currentSecurityScopedURL?.stopAccessingSecurityScopedResource()
    }

    private func setupNotifications() {
        NotificationCenter.default.addObserver(
            self,
            selector: #selector(handleEngineConfigurationChange(_:)),
            name: .AVAudioEngineConfigurationChange,
            object: engine
        )
        let workspaceCenter = NSWorkspace.shared.notificationCenter
        workspaceCenter.addObserver(
            self,
            selector: #selector(handleSystemOrDisplayWake(_:)),
            name: NSWorkspace.didWakeNotification,
            object: nil
        )
        workspaceCenter.addObserver(
            self,
            selector: #selector(handleSystemOrDisplayWake(_:)),
            name: NSWorkspace.screensDidWakeNotification,
            object: nil
        )
    }

    @objc private func handleEngineConfigurationChange(_ notification: Notification) {
        // AVFoundation stops the engine and posts this from its own internal queue.
        DispatchQueue.main.async { [weak self] in
            guard let self, !self.engine.isRunning else { return }
            self.stalledRecoveryAttempts = 0
            let savedTime = self.currentTrackTime
            let devices = AudioDeviceManager.shared
            devices.refreshDevices()
            _ = self.applyOutputDevice(devices.activeOutputDeviceID())
            if self.pausedByStalledOutput {
                self.resumeAfterStalledOutput()
                return
            }
            if self.status == .playing {
                guard self.ensureEngineRunning() else { return }
            }
            self.restoreAfterOutputChange(at: savedTime)
            print("AudioEngine: Audio configuration changed, playback is \(self.status)")
        }
    }

    @objc private func handleSystemOrDisplayWake(_ notification: Notification) {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            if self.pausedByStalledOutput {
                self.resumeAfterStalledOutput()
                return
            }
            guard self.status == .playing else { return }
            self.stalledRecoveryAttempts = 0
            let nodeStopped = (!self.isStreaming && !self.remoteWaiting && !self.playerNode.isPlaying)
            guard !self.engine.isRunning || nodeStopped else { return }
            let savedTime = self.currentTrackTime
            guard self.forceRestartEngine() else { return }
            self.restoreAfterOutputChange(at: savedTime)
        }
    }

    /// Plays on after recoverStalledOutput() paused; stays armed while the output is still unavailable.
    private func resumeAfterStalledOutput() {
        play()
        if status != .playing { pausedByStalledOutput = true }
    }

    func restoreAfterOutputChange(at savedTime: TimeInterval) {
        reinstallMixerTap()
        if status == .playing {
            resumeAfterRouteChange(at: savedTime)
        } else if status == .paused, audioFile != nil {
            preparePaused(at: savedTime)
        }
    }

    /// The engine drops scheduled buffers on a route change; restart whatever was playing.
    private func resumeAfterRouteChange(at savedTime: TimeInterval) {
        if isStreaming {
            if let sp = streamPlayer {
                sp.play()
            } else {
                resetStreamNode()
                startStreamSession()
            }
            startStreamTimer()
        } else if audioFile != nil {
            // seek() reschedules from savedTime and restarts the node because status is .playing
            seek(to: savedTime, fading: false)
        }
    }


    private func setupGraph() {
        engine.attach(playerNode)
        engine.attach(spareNode)
        engine.attach(sourceMixer)
        engine.attach(rateNode)
        let outputRate = engine.mainMixerNode.outputFormat(forBus: 0).sampleRate
        let format = AVAudioFormat(standardFormatWithSampleRate: (8000...384000).contains(outputRate) ? outputRate : 44100, channels: 2)!
        for (bus, adapter) in adapters.enumerated() {
            engine.attach(adapter)
            engine.connect(adapter, to: sourceMixer, fromBus: 0, toBus: bus, format: format)
        }
        engine.connect(playerNode, to: adapters[0], format: nil)
        engine.connect(spareNode, to: adapters[1], format: nil)
        // CoreAudio leaves a multi-input unit pending until every input has a source.
        let streamNode = radio.source(format: format)
        engine.attach(streamNode)
        engine.connect(streamNode, to: adapters[2], format: format)
        engine.connect(sourceMixer, to: rateNode, format: format)
        engine.connect(rateNode, to: engine.mainMixerNode, format: format)

        // Started on first play, paused again when idle: a running engine renders silence through
        // EQ/TimePitch/Reverb non-stop (~5% CPU on Apple Silicon) even with nothing playing.
        engine.prepare()
    }
    
    /// The file's real bitrate in kbps (MP3 320, FLAC ~900, CD / WAV 1411), as Core Audio reports it; else size / length
    nonisolated static func fileBitrate(_ url: URL, duration: TimeInterval) -> Int {
        var fileID: AudioFileID?
        if AudioFileOpenURL(url as CFURL, .readPermission, 0, &fileID) == noErr, let fileID {
            defer { AudioFileClose(fileID) }
            var rate: UInt32 = 0
            var size = UInt32(MemoryLayout<UInt32>.size)
            if AudioFileGetProperty(fileID, kAudioFilePropertyBitRate, &size, &rate) == noErr, rate > 0 { return Int(rate / 1000) }
        }
        let bytes = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        return duration > 0 && bytes > 0 ? Int(Double(bytes) * 8 / duration / 1000) : 0
    }

    /// Test runs (./build.sh test sets YARIXAMP_TEST_HOME) play into a muted output unit: volume, fades and the
    /// visualizer tap work as usual before it, but nothing reaches the speakers.
    static let isTestRun = ProcessInfo.processInfo.environment["YARIXAMP_TEST_HOME"] != nil

    /// Mutes the output unit in test runs; again after every start and device change, which can reset it
    func silenceIfTestRun() {
        guard AudioEngine.isTestRun, let unit = engineOutputUnit else { return }
        AudioUnitSetParameter(unit, kHALOutputParam_Volume, kAudioUnitScope_Global, 0, 0, 0)
    }

    private func startEngineOnce() -> Bool {
        guard YarixAmpObjC.start(engine) else { return false }
        if let hardware, !hardware.start() {
            YarixAmpObjC.stop(engine)
            return false
        }
        return true
    }

    @discardableResult
    func forceRestartEngine() -> Bool {
        stopMonitor()
        hardware?.stop()
        YarixAmpObjC.stop(engine)
        let devices = AudioDeviceManager.shared
        devices.refreshDevices()
        _ = applyOutputDevice(devices.activeOutputDeviceID(), force: true)
        YarixAmpObjC.prepare(engine)
        if startEngineOnce() {
            silenceIfTestRun()
            updateAnalysisTap()
            print("AudioEngine: Engine restarted after refreshing the output device")
            return true
        }
        // Sample rate or channel layout may have changed while sleeping; reset the graph state and retry once.
        YarixAmpObjC.reset(engine)
        _ = applyOutputDevice(devices.activeOutputDeviceID(), force: true)
        YarixAmpObjC.prepare(engine)
        if startEngineOnce() {
            silenceIfTestRun()
            updateAnalysisTap()
            print("AudioEngine: Engine restarted after reset")
            return true
        }
        print("AudioEngine: Could not restart AVAudioEngine")
        return false
    }

    @discardableResult
    func ensureEngineRunning() -> Bool {
        silenceIfTestRun()
        if engine.isRunning { return true }
        if startEngineOnce() {
            silenceIfTestRun()
            return true
        }
        return forceRestartEngine()
    }
    
    /// Pauses the audio I/O while nothing is audible, so a paused/stopped player uses 0% CPU.
    func idleEngineIfQuiet() {
        guard status != .playing, activeLoads == 0, transitionCount == 0, engine.isRunning else { return }
        hardware?.stop()
        YarixAmpObjC.pause(engine)
    }
    
    public var isEngineRunning: Bool { engine.isRunning }


    /// DSP "Enable" switch from Preferences
    var isDspEnabled = false
    
}
