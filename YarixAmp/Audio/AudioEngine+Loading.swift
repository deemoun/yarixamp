import YarixAmpCore
import Foundation
import AVFoundation
import YarixAmpObjC

extension AudioEngine {
    // MARK: - Track Loading
    /// A track still loading (a slow network file) won't start: the user pressed Stop meanwhile
    func cancelPendingLoad() { _ = yarixamp_begin_load(corePlayer) }

    @MainActor
    public func load(url: URL) async throws -> TrackMetadata {
        stalledRecoveryAttempts = 0
        pausedByStalledOutput = false
        activeLoads += 1
        updatePlaybackActivity()
        defer {
            activeLoads -= 1
            updatePlaybackActivity()
        }
        let loadToken = yarixamp_begin_load(corePlayer)
        // Gapless: the node already plays this track (adopted at the boundary); only its tags and level are new
        if let adopted = gaplessAdoptedURL {
            gaplessAdoptedURL = nil
            if adopted == url, status == .playing, let file = audioFile as? AVAudioFile {
                holdSecurityScope(for: url)
                let meta = try await useLocalFile(file, url: url, audioURL: url.withoutPlaybackRange, loadToken: loadToken, adopted: true)
                playerNode.volume = trackGain
                gaplessContinues = true
                return meta
            }
        }
        // A Subsonic / media server track is read over the network as it plays; a type only a plug-in decodes, or a server
        // without Range requests, plays from a downloaded copy. The old track keeps playing while it opens.
        var url = url
        var remote: RemoteAudioFile?
        var stream = url // what plays as radio when there is no file to read
        if url.isPluginEntry, let resolveEntry {
            guard !YarixAmpNetwork.isOffline else { throw YarixAmpNetwork.offlineError }
            stream = try await resolveEntry(url)
            guard loadToken == loadGeneration else { throw CancellationError() }
            remote = try await RemoteTrack.open(web: stream)
            guard loadToken == loadGeneration else { throw CancellationError() }
        } else if RemoteTrack.isTrack(url) {
            remote = try await RemoteTrack.open(url)
            guard loadToken == loadGeneration else { throw CancellationError() }
            if remote == nil {
                url = try await RemoteTrack.localFile(for: url)
                guard loadToken == loadGeneration else { throw CancellationError() }
            }
        }

        // A new track while one plays starts as a track change (no "first start" fade)
        if status == .playing { trackChangeStart = true }
        // Track change: quick fade so the old track doesn't end with a click
        if status == .playing && fadeOutDuration > 0 && !crossfadeArmed {
            await fadeOutAsync(duration: min(AppConstants.Audio.trackChangeFadeMax, fadeOutDuration))
            guard loadToken == loadGeneration else { throw CancellationError() }
        }

        // Loading a new track always ends the previous one; otherwise a paused segment of the
        // old file would be resumed by play() instead of the new track.
        teardownCurrentSource()
        if status != .stopped {
            status = .stopped
        }

        holdSecurityScope(for: url)

        if let remote {
            guard !YarixAmpNetwork.isOffline else { throw YarixAmpNetwork.offlineError }
            return try useRemoteFile(remote, url: url, token: loadToken)
        }

        // Remote Audio / SHOUTcast / Icecast stream handling
        if !url.isFileURL {
            guard !YarixAmpNetwork.isOffline else { throw YarixAmpNetwork.offlineError }
            // Resolve direct stream endpoint if URL is a .pls or .m3u
            let resolvedURL = await ICYStreamSession.resolveStreamURL(from: stream)
            guard loadToken == loadGeneration else { throw CancellationError() }

            guard !YarixAmpNetwork.isOffline else { throw YarixAmpNetwork.offlineError }
            guard yarixamp_commit_load(corePlayer, loadToken, 0, true, false) else { throw CancellationError() }
            self.streamURL = resolvedURL
            self.streamElapsed = 0
            self.reconnectAttempts = 0
            startStreamSession()

            let fallbackTitle = resolvedURL.lastPathComponent.isEmpty ? (resolvedURL.host ?? AppConstants.Audio.radioTitlePlaceholder) : resolvedURL.lastPathComponent
            let meta = TrackMetadata(
                url: url,
                title: fallbackTitle,
                artist: AppConstants.Audio.radioArtistPlaceholder,
                duration: 0,
                bitrate: AppConstants.Audio.defaultStreamBitrate,
                sampleRate: AppConstants.Audio.defaultStreamSampleRate,
                audioMode: .stereo
            )
            self.currentMetadata = meta
            return meta
        }

        // Local audio file (a CUE track plays a range of it)
        let localURL = url.withoutPlaybackRange
        let range = url.playbackRange
        // MIDI plays from its rendered audio (rendered once, then cached)
        // MIDI plays from its rendering, a video from the audio track picked in the Video window,
        // MKV / WMA / APE... from what the converter plug-in made of them
        let audioURL: URL
        if let chosen = VideoTracks.audioOverride(for: localURL) {
            audioURL = chosen
        } else if MIDIRenderer.isMIDI(localURL) {
            audioURL = try await MIDIRenderer.renderedFile(for: localURL)
        } else if PluginConversion.needsConversion(localURL) {
            audioURL = try await PluginConversion.convert(localURL)
        } else {
            audioURL = localURL
        }
        guard loadToken == loadGeneration else { throw CancellationError() }
        let file = try AVAudioFile(forReading: audioURL)
        CacheStore.touch(audioURL)

        return try await useLocalFile(file, url: url, audioURL: audioURL, loadToken: loadToken)
    }

    private func holdSecurityScope(for url: URL) {
        if let old = currentSecurityScopedURL {
            old.stopAccessingSecurityScopedResource()
            currentSecurityScopedURL = nil
        }
        if url.isFileURL && url.startAccessingSecurityScopedResource() {
            currentSecurityScopedURL = url
        }
    }

    /// A local file (or a CUE track's range of it) becomes the current track: its tags, length and level
    func useLocalFile(_ file: AVAudioFile, url: URL, audioURL: URL, loadToken: Int, adopted: Bool = false) async throws -> TrackMetadata {
        let localURL = url.withoutPlaybackRange
        let range = url.playbackRange
        var duration: TimeInterval = 0
        if file.processingFormat.sampleRate > 0 && file.length > 0 {
            duration = Double(file.length) / file.processingFormat.sampleRate
        }

        // Tags of a CUE track's file describe the album; the playlist entry has the track's own
        var (artist, title) = ("", "")
        if range == nil {
            let (resolvedDur, resolvedArtist, resolvedTitle) = await TrackItem.resolveMetadataAsync(from: localURL)
            guard loadToken == loadGeneration else { throw CancellationError() }
            // A converted file's own length is what plays (a module renders with a short fade the plug-in doesn't count)
            if resolvedDur > 0, audioURL == localURL || MIDIRenderer.isMIDI(localURL) {
                duration = resolvedDur
            }
            (artist, title) = (resolvedArtist, resolvedTitle)
        }

        let gain = await trackGainFor?(localURL) ?? 0
        guard loadToken == loadGeneration else { throw CancellationError() }
        let sampleRate = file.processingFormat.sampleRate

        // Untagged file: empty artist, title = file name (same as the playlist shows it)
        let finalTitle = title
        let finalArtist = artist

        let channels = file.processingFormat.channelCount
        let channelMode: AudioChannelMode = channels > 1 ? .stereo : .mono
        let bitrate = AudioEngine.fileBitrate(audioURL, duration: duration)

        let totalFrames = file.length > 0 ? file.length : AVAudioFramePosition(duration * sampleRate)
        var (rangeStartFrame, rangeEndFrame) = Self.frames(of: range, total: totalFrames, rate: sampleRate)
        if range != nil { duration = Double(rangeEndFrame - rangeStartFrame) / sampleRate }

        // Silence remover: play starts at the first sound and ends after the last (a CUE album's tracks stay whole).
        // The track keeps its length and timeline; only what plays is shorter
        var silenceLead = 0.0
        let settings = output
        if settings.removeSilence, range == nil {
            let edges = await Task.detached {
                Self.silentEdges(of: audioURL, cutoffDb: settings.silenceCutoffDb, maxSeconds: AppConstants.Audio.silenceScanSeconds)
            }.value
            guard loadToken == loadGeneration else { throw CancellationError() }
            silenceLead = Double(edges.lead) / sampleRate
            rangeEndFrame = max(rangeStartFrame, rangeEndFrame - edges.trail)
        }

        if !adopted && !yarixamp_commit_load(corePlayer, loadToken, duration, false, false) {
            throw CancellationError()
        }

        self.gainPath = localURL.path
        self.trackGain = Self.gainFactor(gain)
        self.audioFile = file
        self.sampleRate = sampleRate
        self.rangeStartFrame = rangeStartFrame
        self.rangeEndFrame = rangeEndFrame
        self.silenceLead = silenceLead
        let meta = TrackMetadata(
            url: url,
            title: finalTitle,
            artist: finalArtist,
            duration: duration,
            bitrate: bitrate,
            sampleRate: Int(sampleRate / 1000),
            audioMode: channelMode
        )
        self.currentMetadata = meta
        return meta
    }

    /// A file queued behind the current one for gapless playback, and the frames of it that play
    struct GaplessNext {
        let url: URL
        let file: AVAudioFile
        let start, end: AVAudioFramePosition
    }

    /// A CUE track's first and end frame in its file (the whole file without a range)
    nonisolated static func frames(of range: (start: TimeInterval, end: TimeInterval?)?, total: AVAudioFramePosition, rate: Double) -> (AVAudioFramePosition, AVAudioFramePosition) {
        guard let range else { return (0, total) }
        let start = min(total, AVAudioFramePosition(range.start * rate))
        return (start, max(start, range.end.map { min(total, AVAudioFramePosition($0 * rate)) } ?? total))
    }

    /// A network file becomes the current track: the whole file, its tags if it has them (else the playlist's)
    private func useRemoteFile(_ file: RemoteAudioFile, url: URL, token: Int) throws -> TrackMetadata {
        let rate = file.processingFormat.sampleRate
        let length = rate > 0 ? Double(file.length) / rate : 0
        guard yarixamp_commit_load(corePlayer, token, length, false, false) else { throw CancellationError() }
        audioFile = file
        sampleRate = rate
        trackGain = 1
        gainPath = nil
        silenceLead = 0
        rangeStartFrame = 0
        rangeEndFrame = file.length
        let meta = TrackMetadata(url: url, title: file.title.isEmpty ? url.deletingPathExtension().lastPathComponent : file.title,
                                 artist: file.artist, duration: fileDuration, bitrate: file.bitrate, sampleRate: Int(sampleRate / 1000),
                                 audioMode: file.processingFormat.channelCount > 1 ? .stereo : .mono)
        currentMetadata = meta
        return meta
    }

    /// Stops a file player node, and the network feed filling it
    func stopFileNode(_ node: AVAudioPlayerNode) {
        localFeeds.removeValue(forKey: ObjectIdentifier(node))?.cancelled = true
        remoteFeeds.removeValue(forKey: ObjectIdentifier(node))?.cancel()
        if node === playerNode {
            if !isCrossfading { builtinUnit?.flush() }
            remoteWaiting = false
            // A stopped node starts its clock again and drops what was queued behind the track
            gaplessNext = nil
            gaplessAdoptedURL = nil
            gaplessContinues = false
            nodeTimeBase = 0
        }
        YarixAmpObjC.stop(node)
    }

    @MainActor func stopNetworkPlayback() {
        guard isStreaming || audioFile is RemoteAudioFile else { return }
        stopInternal(fade: false)
        teardownCurrentSource()
    }

    /// Stops and forgets the current file or stream source (no status change, no fade).
    private func teardownCurrentSource() {
        _ = yarixamp_reschedule(corePlayer)
        finishedWhilePaused = false
        if crossfadeArmed && audioFile != nil {
            // Keep the old track playing on the other node; play() fades it out under the new one
            cutCrossfade()
            swap(&playerNode, &spareNode)
            incomingDeck = 1 - incomingDeck
            isCrossfading = true
        } else {
            crossfadeArmed = false
            cutCrossfade()
            stopFileNode(playerNode)
        }
        remoteWaiting = false
        audioFile = nil
        playbackTimer?.invalidate()
        playbackTimer = nil
        startFrameOffset = 0
        currentTrackTime = 0
        teardownStream()
    }

    public func updateCurrentMetadata(title: String, artist: String, bitrate: Int? = nil, sampleRate: Int? = nil) {
        guard let old = currentMetadata else { return }
        currentMetadata = TrackMetadata(
            url: old.url,
            title: title,
            artist: artist,
            duration: old.duration,
            bitrate: bitrate ?? old.bitrate,
            sampleRate: sampleRate ?? old.sampleRate,
            audioMode: old.audioMode
        )
    }
}
