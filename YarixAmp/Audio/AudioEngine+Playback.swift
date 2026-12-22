import YarixAmpCore
import Foundation
import AVFoundation
import YarixAmpObjC

extension AudioEngine {
    // MARK: - Playback Control
    public func play() {
        stalledRecoveryAttempts = 0
        pausedByStalledOutput = false
        if isStreaming {
            if status == .playing { return }
            status = .playing
            if crossfadeArmed && isCrossfading {
                // File -> stream: the file fades out while the stream connects
                crossfadeArmed = false
                startCrossfadeRamp(over: scheduledOverlap)
            }
            startStreamTimer()
            if let sp = streamPlayer {
                sp.play()
            } else if streamNeedsRestart || icySession == nil {
                resetStreamNode()
                startStreamSession()
            } else {
                startStreamNodeIfReady()
            }
            return
        }

        guard let file = audioFile else { return }

        // load(url:) kept a gapless track playing on the node: nothing to start
        if gaplessContinues {
            gaplessContinues = false
            if status == .playing { return }
        }

        // Resuming from pause: unpause the node (or, if the pause fade is still running, just cancel it)
        if status == .paused {
            guard ensureEngineRunning() else {
                onStreamEvent?(AppConstants.Audio.outputUnavailableMessage)
                return
            }
            status = .playing
            if finishedWhilePaused {
                finishedWhilePaused = false
                handlePlaybackCompletion()
                return
            }
            // A network file still filling its queue starts when its feed says so
            if !remoteWaiting, !YarixAmpObjC.play(playerNode) {
                seek(to: currentTrackTime, fading: false)
                return
            }
            fade(to: 1.0, duration: yarixamp_start_fade(fadeOutDuration, 0, AudioEngine.fadeInDuration))
            startTimer()
            return
        }

        _ = yarixamp_reschedule(corePlayer)
        let gen = playbackGeneration
        finishedWhilePaused = false

        stopFileNode(playerNode)

        // Fade on first start (Play from Stop) or on every start; a track change is never a first start
        let firstStartFade = trackChangeStart ? 0 : output.fadeLength(.firstStart)
        let startFade = yarixamp_start_fade(output.fadeLength(.start), firstStartFade, AudioEngine.fadeInDuration)
        trackChangeStart = false
        let from = max(currentTrackTime, silenceLead)
        currentTrackTime = from
        let startFrame = rangeStartFrame + AVAudioFramePosition(max(0, min(from, fileDuration)) * sampleRate)
        let frameCount = AVAudioFrameCount(max(0, rangeEndFrame - startFrame))
        guard frameCount > 0 else {
            handlePlaybackCompletion()
            return
        }
        startFrameOffset = startFrame
        guard ensureEngineRunning() else {
            crossfadeArmed = false
            cutCrossfade()
            onStreamEvent?(AppConstants.Audio.outputUnavailableMessage)
            status = .playing
            startTimer()
            return
        }

        if crossfadeArmed && isCrossfading {
            crossfadeArmed = false
            playerNode.volume = 0
            startFileNode(file: file, from: startFrame, frames: frameCount, generation: gen)
            status = .playing
            startCrossfadeRamp(over: scheduledOverlap)
        } else {
            crossfadeArmed = false
            cutCrossfade()
            fadeGain = 0
            startFileNode(file: file, from: startFrame, frames: frameCount, generation: gen)
            status = .playing
            fade(to: 1.0, duration: startFade)
        }
        startTimer()
    }

    private func startFileNode(file: PlaybackSource, from startFrame: AVAudioFramePosition, frames: AVAudioFrameCount, generation gen: Int) {
        scheduleFileSegment(file, from: startFrame, frames: frames, generation: gen)
        // A network file's node starts once its feed has queued enough (scheduleRemote)
        if remoteWaiting || YarixAmpObjC.play(playerNode) {
            return
        }
        // Engine reported isRunning == true while its HAL IO unit was wedged/asleep ("player did not see an IO cycle.")
        guard forceRestartEngine() else { return }
        // Invalidate any completion callback flushed when forceRestartEngine() stopped the engine.
        _ = yarixamp_reschedule(corePlayer)
        let retryGen = playbackGeneration
        scheduleFileSegment(file, from: startFrame, frames: frames, generation: retryGen)
        _ = YarixAmpObjC.play(playerNode)
    }

    private func scheduleFileSegment(_ file: PlaybackSource, from startFrame: AVAudioFramePosition, frames: AVAudioFrameCount, generation gen: Int) {
        if let remote = file as? RemoteAudioFile {
            scheduleRemote(remote, from: startFrame, frames: frames, generation: gen)
            return
        }
        guard let file = file as? AVAudioFile else { return }
        // The manual HAL path completes on render. Native output reports playback completion
        // (otherwise short files "finish" immediately and long ones lose their tail).
        let done = { [weak self] in
            DispatchQueue.main.async {
                // An output change can stop the engine and deliver this callback for unplayed audio;
                // a track the node already left at a gapless boundary is not the current one any more
                guard let self, self.playbackGeneration == gen, self.engine.isRunning, self.audioFile === file else { return }
                self.handlePlaybackCompletion()
            }
        }
        let format = file.processingFormat
        if ["mp3", "flac", "wav", "ogg", "oga"].contains(file.url.pathExtension.lowercased()),
           format.isStandard, format.channelCount <= 2, format.sampleRate > 0, format.sampleRate <= 768000,
           let stereo = AVAudioFormat(standardFormatWithSampleRate: format.sampleRate, channels: 2) {
            let converter = PCMRateConverter(stereo, rate: graphRate)
            if audioFile === file || playerNode.outputFormat(forBus: 0) == converter.format {
                matchConnectionFormat(of: playerNode, to: converter.format)
                queueLocal(file, from: startFrame, frames: frames, converter: converter, generation: gen, done: done)
                return
            }
        }
        _ = YarixAmpObjC.scheduleSegment(on: playerNode, file: file, startingFrame: startFrame, frameCount: frames, onComplete: done)
    }

    /// A network file is decoded into buffers as it arrives: the node waits until a few are queued, pauses when the
    /// network falls behind (Buffering...) and plays on when it catches up, so the time shown stays the time heard
    private func scheduleRemote(_ file: RemoteAudioFile, from startFrame: AVAudioFramePosition, frames: AVAudioFrameCount, generation gen: Int) {
        let node = playerNode
        let converter = PCMRateConverter(file.processingFormat, rate: graphRate)
        matchConnectionFormat(of: node, to: converter.format)
        remoteWaiting = true
        let current = { [weak self] () -> AudioEngine? in
            guard let self, self.playbackGeneration == gen, self.playerNode === node else { return nil }
            return self
        }
        let feed = file.schedule(on: node, from: startFrame, frames: frames, converter: converter, ready: {
            DispatchQueue.main.async {
                guard let self = current(), self.remoteWaiting else { return }
                self.remoteWaiting = false
                guard self.status == .playing else { return }
                if !YarixAmpObjC.play(node), self.forceRestartEngine() { self.seek(to: self.currentTrackTime, fading: false) }
            }
        }, starved: {
            DispatchQueue.main.async {
                guard let self = current(), self.status == .playing else { return }
                self.currentTrackTime = self.nodePlaybackTime() ?? self.currentTrackTime
                self.remoteWaiting = true
                YarixAmpObjC.pause(node)
                self.onStreamEvent?(AppConstants.Audio.bufferingMessage)
            }
        }, done: {
            DispatchQueue.main.async {
                guard let self = current(), self.engine.isRunning else { return }
                self.handlePlaybackCompletion()
            }
        }, failed: { error in
            DispatchQueue.main.async { current()?.onStreamEvent?(error.localizedDescription) }
        })
        remoteFeeds[ObjectIdentifier(node)] = feed
    }

    /// Buffers must come in the format the node is connected with; a file player is reconnected when a network file differs
    private func matchConnectionFormat(of node: AVAudioPlayerNode, to format: AVAudioFormat) {
        let current = node.outputFormat(forBus: AudioNodeBus.main)
        guard current.sampleRate != format.sampleRate || current.channelCount != format.channelCount,
              let point = engine.outputConnectionPoints(for: node, outputBus: AudioNodeBus.main).first, let mixer = point.node else { return }
        engine.disconnectNodeOutput(node)
        engine.connect(node, to: mixer, fromBus: AudioNodeBus.main, toBus: point.bus, format: format)
    }

    public func pause() {
        guard status == .playing else { return }
        let duration = fadeOutDuration

        if isStreaming {
            status = .paused
            playbackTimer?.invalidate()
            playbackTimer = nil
            onTimeUpdate?(streamElapsed)
            let sessionToken = streamSessionToken
            fade(to: 0, duration: duration) { [weak self] finished in
                guard let self, finished, self.status == .paused, self.streamSessionToken == sessionToken else { return }
                // Live radio can't be resumed from where it stopped: drop the connection and reconnect on play()
                if let sp = self.streamPlayer {
                    sp.pause()
                } else {
                    self.streamSessionToken += 1
                    self.icySession?.stop()
                    self.resetStreamNode()
                    self.streamNeedsRestart = true
                }
                self.idleEngineIfQuiet()
            }
            return
        }

        // Keep playbackGeneration unchanged: the scheduled segment stays valid across pause/resume,
        // and its completion handler must still advance to the next track.
        cutCrossfade()
        landPendingSeek()
        let gen = playbackGeneration
        currentTrackTime = currentTime
        status = .paused
        playbackTimer?.invalidate()
        playbackTimer = nil
        onTimeUpdate?(currentTrackTime)

        fade(to: 0, duration: duration) { [weak self] finished in
            guard let self, finished, self.status == .paused, self.playbackGeneration == gen else { return }
            if self.output.oldStylePauseFade || duration <= AppConstants.Audio.fadeInstantThreshold {
                // The node kept playing during the fade; remember where it really stopped
                self.currentTrackTime = self.nodePlaybackTime() ?? self.currentTrackTime
                YarixAmpObjC.pause(self.playerNode)
            } else {
                // Resume from where Pause was pressed: the fade doesn't cost the music under it
                self.reposition(to: self.currentTrackTime, fadeIn: nil)
            }
            self.onTimeUpdate?(self.currentTrackTime)
            self.idleEngineIfQuiet()
        }
    }

    public func togglePause() {
        if status == .playing {
            pause()
        } else if status == .paused {
            play()
        }
    }

    public var currentTime: TimeInterval {
        if isStreaming {
            return streamElapsed
        }
        if let pendingSeek, pendingSeek.generation == playbackGeneration {
            return pendingSeek.time
        }
        if status == .paused {
            return currentTrackTime
        }
        guard status == .playing else { return 0 }
        return nodePlaybackTime() ?? currentTrackTime
    }

    /// Position of the file player node, in seconds of the file's timeline (unclamped).
    private func rawNodePlaybackTime() -> TimeInterval? {
        var sampleTime: Double = 0
        var rate: Double = 0
        guard YarixAmpObjC.playbackTime(for: playerNode, sampleTime: &sampleTime, sampleRate: &rate), rate > 0 else {
            return nil
        }
        // playerTime counts in the node's output rate, which can differ from the file's rate (44.1k file on a 48k device)
        let played = sampleTime / rate
        return Double(startFrameOffset - rangeStartFrame) / sampleRate + played - nodeTimeBase
    }

    /// Position of the file player node, in seconds of the file's timeline.
    private func nodePlaybackTime() -> TimeInterval? {
        guard let calculated = rawNodePlaybackTime() else { return nil }
        return max(0, min(calculated, fileDuration))
    }

    public func stop() {
        stopInternal(fade: true)
    }

    /// Winamp "Stop w/ fadeout" (Shift+V): stops with a long fade instead of the short anti-click one.
    public func stop(fadeOutDuration: TimeInterval) {
        stopInternal(fade: true, duration: fadeOutDuration)
    }

    /// - Parameter fade: fade out before silencing the node (user Stop), or cut immediately (track ended, errors).
    /// - Parameter duration: fade length; defaults to the "Fade out on Pause/Stop" preference.
    func stopInternal(fade shouldFade: Bool, duration: TimeInterval? = nil) {
        let wasPlaying = (status == .playing)
        trackChangeStart = false
        stalledRecoveryAttempts = 0
        pausedByStalledOutput = false
        crossfadeArmed = false
        cutCrossfade()
        _ = yarixamp_reschedule(corePlayer)
        let gen = playbackGeneration
        finishedWhilePaused = false
        playbackTimer?.invalidate()
        playbackTimer = nil

        let fadeDuration = (shouldFade && wasPlaying) ? (duration ?? fadeOutDuration) : 0

        if isStreaming {
            let nodeToken = streamNodeToken
            // Network and state go away now; the already-queued audio fades out on its own
            reconnectWorkItem?.cancel()
            reconnectWorkItem = nil
            streamSessionToken += 1
            icySession?.stop()
            icySession = nil
            let player = streamPlayer
            streamPlayer = nil
            streamURL = nil
            streamElapsed = 0
            currentTrackTime = 0
            streamNeedsRestart = false
            status = .stopped
            onTimeUpdate?(0)
            fade(to: 0, duration: fadeDuration) { [weak self] _ in
                player?.pause()
                guard let self, self.streamNodeToken == nodeToken else { return }
                self.resetStreamNode()
                self.idleEngineIfQuiet()
            }
            return
        }

        status = .stopped
        startFrameOffset = 0
        currentTrackTime = 0
        onTimeUpdate?(0)

        fade(to: 0, duration: fadeDuration) { [weak self] _ in
            // Skip if play()/seek()/load() already took over the node
            guard let self, self.playbackGeneration == gen else { return }
            self.stopFileNode(self.playerNode)
            self.idleEngineIfQuiet()
        }
    }

    /// - Parameter fading: the user's seek fades (Fade on seek); YarixAmp's own repositioning (output recovery, DSP rewiring) doesn't
    public func seek(to time: TimeInterval, fading: Bool = true) {
        guard audioFile != nil, fileDuration > 0 else { return }
        let clampedTime = yarixamp_seek_target(time, fileDuration, isStreaming)
        guard clampedTime >= 0 else { return }
        crossfadeArmed = false
        cutCrossfade()
        let length = status == .playing && fading ? output.fadeLength(.seek) : 0
        // With the next file already queued behind this one (gapless), the seek can't wait: the node may move on to it
        if length > AppConstants.Audio.fadeInstantThreshold, gaplessNext == nil {
            // Fade on seek: the sound goes, the position moves, the sound comes back. A newer seek (an arrow key held)
            // takes over the fade-out from where it is, so a run of seeks doesn't add up
            seekCount += 1
            let id = seekCount, gen = playbackGeneration
            pendingSeek = (clampedTime, gen, id)
            currentTrackTime = clampedTime
            playbackTimer?.invalidate()
            playbackTimer = nil
            fade(to: 0, duration: length) { [weak self] finished in
                guard let self, self.pendingSeek?.id == id, self.playbackGeneration == gen else { return }
                self.pendingSeek = nil
                self.reposition(to: clampedTime, fadeIn: finished ? length : nil)
            }
        } else {
            pendingSeek = nil
            reposition(to: clampedTime, fadeIn: AudioEngine.fadeInDuration)
        }
        onTimeUpdate?(clampedTime)
        onSeek?(clampedTime)
    }

    /// A seek still fading out moves now: Pause takes its fade over, or the track ended under the fade (then it fades back in)
    private func landPendingSeek(fadeIn: TimeInterval? = nil) {
        guard let pending = pendingSeek else { return }
        pendingSeek = nil
        if pending.generation == playbackGeneration { reposition(to: pending.time, fadeIn: fadeIn) }
    }

    /// Moves the current file to `time`: playing, it plays on from there (fading in over `fadeIn`); otherwise it waits there
    func reposition(to time: TimeInterval, fadeIn: TimeInterval?) {
        guard let file = audioFile else { return }
        currentTrackTime = time
        _ = yarixamp_reschedule(corePlayer)
        let gen = playbackGeneration
        finishedWhilePaused = false
        stopFileNode(playerNode)

        let targetFrame = rangeStartFrame + AVAudioFramePosition(time * sampleRate)
        let frameCount = AVAudioFrameCount(max(0, rangeEndFrame - targetFrame))
        startFrameOffset = targetFrame

        if status == .playing, frameCount > 0, !ensureEngineRunning() {
            onStreamEvent?(AppConstants.Audio.outputUnavailableMessage)
            startTimer()
            return
        }

        if status == .playing {
            if frameCount > 0 {
                startFileNode(file: file, from: targetFrame, frames: frameCount, generation: gen)
                if let fadeIn { fade(to: 1.0, duration: fadeIn) }
                startTimer()
            } else {
                handlePlaybackCompletion()
            }
        } else if frameCount > 0 {
            scheduleFileSegment(file, from: targetFrame, frames: frameCount, generation: gen)
        } else {
            finishedWhilePaused = status == .paused
        }
    }

    /// Primes the audio engine in a paused state at a specific timestamp without audible playback.
    /// Used for restoring playback session state across application restarts.
    public func preparePaused(at time: TimeInterval) {
        guard !isStreaming else { return }
        let clampedTime = max(0, min(time, fileDuration > 0 ? fileDuration : time))
        currentTrackTime = clampedTime

        _ = yarixamp_reschedule(corePlayer)
        let gen = playbackGeneration
        finishedWhilePaused = false
        crossfadeArmed = false
        cutCrossfade()
        stopFileNode(playerNode)

        if let file = audioFile {
            let targetFrame = rangeStartFrame + AVAudioFramePosition(clampedTime * sampleRate)
            let frameCount = AVAudioFrameCount(max(0, rangeEndFrame - targetFrame))
            startFrameOffset = targetFrame

            if frameCount > 0 {
                scheduleFileSegment(file, from: targetFrame, frames: frameCount, generation: gen)
            }
        }

        fadeGain = 0
        status = .paused
        playbackTimer?.invalidate()
        playbackTimer = nil
        onTimeUpdate?(clampedTime)
        idleEngineIfQuiet()
    }

    private func handlePlaybackCompletion() {
        if status == .playing, let pending = pendingSeek, pending.generation == playbackGeneration {
            landPendingSeek(fadeIn: output.fadeLength(.seek))
            return
        }
        if followGaplessNext() { return }
        if crossfadeArmed {
            // The early end was already reported and nothing took over: just end quietly
            stopInternal(fade: false)
            return
        }
        if status == .playing {
            guard yarixamp_finished(corePlayer, playbackGeneration, 0) else { return }
            beginTrackTransition()
            stopInternal(fade: false)
            trackChangeStart = true
            onPlaybackFinished?()
            DispatchQueue.main.async { [weak self] in
                self?.endTrackTransition()
            }
        } else if status == .paused {
            // Track reached its end during the pause fade-out; advance when the user resumes
            finishedWhilePaused = true
        }
    }

    private func startTimer() {
        playbackTimer?.invalidate()
        var lastSampleTime: AVAudioFramePosition?
        var stalledTicks = 0
        var lastTick = Date()
        let timer = Timer(timeInterval: AppConstants.Audio.playbackTimerInterval, repeats: true) { [weak self] _ in
            guard let self = self else { return }
            let now = Date()
            defer { lastTick = now }
            // A network file filling its queue isn't stalled, and hasn't moved
            guard self.status == .playing, !self.remoteWaiting else { return }
            self.totalTimePlayed += now.timeIntervalSince(lastTick)
            let scheduledEnd = self.sampleRate > 0 ? Double(self.rangeEndFrame - self.rangeStartFrame) / self.sampleRate : self.fileDuration
            let endThreshold = max(self.fileDuration, scheduledEnd) + AppConstants.Audio.trackEndGraceSeconds
            if let raw = self.rawNodePlaybackTime(), max(self.fileDuration, scheduledEnd) > 0, raw >= endThreshold {
                self.handlePlaybackCompletion()
                return
            }
            let renderTime = self.playerNode.lastRenderTime
            let sampleTime: AVAudioFramePosition? = (renderTime?.isSampleTimeValid == true) ? renderTime?.sampleTime : nil
            if sampleTime == nil || sampleTime == lastSampleTime {
                stalledTicks += 1
                if stalledTicks >= AppConstants.Audio.stalledTickLimit {
                    stalledTicks = 0
                    self.recoverStalledOutput()
                    return
                }
            } else {
                lastSampleTime = sampleTime
                stalledTicks = 0
                self.stalledRecoveryAttempts = 0
            }
            let cur = self.currentTime
            self.currentTrackTime = cur
            let generation = self.playbackGeneration
            self.onTimeUpdate?(cur)
            self.scheduleTransition(generation: generation, at: cur)
        }
        timer.tolerance = AppConstants.Audio.playbackTimerTolerance // lets macOS coalesce wakeups
        RunLoop.main.add(timer, forMode: .common)
        playbackTimer = timer
    }

    // MARK: - Track transitions

    private func scheduleTransition(generation: Int, at time: TimeInterval) {
        guard generation == playbackGeneration, !isCrossfading, !crossfadeArmed,
              pendingSeek == nil, gaplessNext == nil, audioFile != nil else { return }
        let settings = output
        let fade = settings.fadeLength(.endOfSong)
        let end = playEnd
        let lead = AppConstants.Audio.gaplessLeadSeconds
        // Avoid querying the playlist or opening files on every timer tick.
        guard end - time <= max(lead, fade, crossfadeDuration) else { return }
        let overlap = crossfadeDuration > 0 && canCrossfadeIntoNext?() == true ? crossfadeDuration : 0
        let ready = crossfadeDuration == 0 && !settings.blocksGapless &&
            audioFile is AVAudioFile && localFeeds[ObjectIdentifier(playerNode)]?.queuedEnd != false
        let transition = yarixamp_schedule(corePlayer, generation, end, fade, overlap, ready ? lead : 0)
        switch Int(transition.action) {
        case Int(YARIXAMP_FADE_OUT):
            self.fade(to: 0, duration: transition.seconds)
        case Int(YARIXAMP_CROSSFADE):
            scheduledOverlap = transition.seconds
            crossfadeArmed = true
            onPlaybackFinished?()
        case Int(YARIXAMP_GAPLESS):
            queueGaplessNext()
        default: break
        }
    }

    private func queueGaplessNext() {
        guard let current = audioFile as? AVAudioFile else { return }
        guard let url = gaplessNextURL?(), url.isFileURL else { return }
        let localURL = url.withoutPlaybackRange
        guard VideoTracks.audioOverride(for: localURL) == nil, !MIDIRenderer.isMIDI(localURL), !PluginConversion.needsConversion(localURL),
              let file = try? AVAudioFile(forReading: localURL), file.processingFormat == current.processingFormat else { return }
        let (start, end) = Self.frames(of: url.playbackRange, total: file.length, rate: sampleRate)
        guard end > start else { return }
        gaplessNext = GaplessNext(url: url, file: file, start: start, end: end)
        scheduleFileSegment(file, from: start, frames: AVAudioFrameCount(end - start), generation: playbackGeneration)
    }

    /// The current track ended and the node already plays the queued one: it becomes current without a stop, and the
    /// player moves on as usual (its load(url:) of that track keeps it playing). False: end the usual way.
    // shortcut: the next track is checked again only here, so a playlist edit in the last second plays a moment of the
    // queued track before the usual stop; check it on every timer tick if that is ever heard.
    private func followGaplessNext() -> Bool {
        guard let next = gaplessNext else { return false }
        gaplessNext = nil
        guard status == .playing, playerNode.isPlaying, gaplessNextURL?() == next.url else { return false }
        let duration = Double(next.end - next.start) / sampleRate
        guard yarixamp_finished(corePlayer, playbackGeneration, 0),
              yarixamp_commit_load(corePlayer, yarixamp_begin_load(corePlayer), duration, false, true) else { return false }
        nodeTimeBase += Double(rangeEndFrame - startFrameOffset) / sampleRate
        audioFile = next.file
        rangeStartFrame = next.start
        rangeEndFrame = next.end
        startFrameOffset = next.start
        currentTrackTime = 0
        gaplessAdoptedURL = next.url
        beginTrackTransition()
        onPlaybackFinished?()
        DispatchQueue.main.async { [weak self] in self?.endTrackTransition() }
        return true
    }

    private func recoverStalledOutput() {
        let savedTime = currentTrackTime
        stalledRecoveryAttempts += 1
        // A dead output can hang every attempt in AVAudioPlayerNode.play() and keeps the Mac awake: pause until a wake or output change
        guard stalledRecoveryAttempts <= AppConstants.Audio.fastRecoveryAttemptLimit else {
            stalledRecoveryAttempts = 0
            preparePaused(at: savedTime)
            pausedByStalledOutput = true
            onStreamEvent?(AppConstants.Audio.outputUnavailableMessage)
            return
        }
        guard forceRestartEngine() else { return }
        restoreAfterOutputChange(at: savedTime)
    }
}
