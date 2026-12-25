package com.deemoun.yarixamp

import android.app.*
import android.content.*
import android.media.*
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.*
import android.widget.Toast
import java.io.IOException
import java.util.concurrent.Executors

internal class PlaybackService : Service() {
    inner class LocalBinder : Binder() {
        val player get() = this@PlaybackService
    }

    override fun onBind(intent: Intent) = LocalBinder()
    var changed: ((Boolean) -> Unit)? = null
        set(value) {
            field = value
            scheduleExpiry()
        }
    private val ui = Handler(Looper.getMainLooper())
    private var destroyed = false
    data class Track(val id: Long, val song: Song)
    val library by lazy { Library(applicationContext) }
    private companion object {
        val storage = Executors.newSingleThreadExecutor()
    }
    var ready = false
        private set
    private var canSave = false
    val tracks = mutableListOf<Track>()
    private var nextId = 0L
    @Volatile private var queueRevision = 0
    private var preloaded = false
    private var fade = 0
    private var fadingIn = false
    private var gapless = true
    private var gain = 0
    fun audioOptions() {
        fade = preferences.getInt("crossfade", 0).coerceIn(0, 12)
        gapless = preferences.getBoolean("gapless", true)
        gain = preferences.getInt("gain", 0).coerceIn(0, 2)
        if (ready) sync(false)
    }
    var current = 0
    val preferences by lazy { getSharedPreferences("player", MODE_PRIVATE) }
    var resumeMs = 0
        private set
    var shuffle = false
    var repeat = false
    private val thread = HandlerThread("YarixAmp")
    private lateinit var worker: Handler
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    @Volatile private var generation = 0
    var active = false
        private set
    var paused = false
        private set
    var frame = FloatArray(21)
        private set
    var radioTitle: String? = null
        private set
    private var station = ""
    // Volume, balance, EQ, preamp, ten bands, speed, pitch, reverb, room and LFE.
    val mix = FloatArray(19).apply { this[0] = .8f; this[14] = 1f; this[18] = 50f }
    override fun onCreate() {
        super.onCreate()
        thread.start()
        worker = Handler(thread.looper)
        val settings = getSharedPreferences("effects", MODE_PRIVATE)
        for (i in 14..18) mix[i] = settings.getFloat(i.toString(), mix[i])
        audioOptions()
        setupMedia()
        updateMix()
        onStorage({ library.load("") }, { ready = true }) {
            canSave = true
            restore(it)
        }
    }

    fun updateMix() {
        val values = mix.clone()
        if (radioTitle != null) values[14] = 1f
        worker.post { Native.mix(values) }
        if (active) updateState()
    }

    fun sync(save: Boolean = true) {
        queueRevision++
        preloaded = false
        if (session.isActive && tracks.isNotEmpty()) publish()
        changed?.invoke(true)
        if (save && canSave) {
            val queue = snapshot()
            onStorage({ library.save("", queue) }) {}
        }
        val ids = LongArray(tracks.size) { tracks[it].id }
        val index = current
        val random = shuffle
        val loop = repeat
        worker.post { Native.sync(ids, index, random, loop, System.nanoTime()) }
    }

    fun message(text: String) = Toast.makeText(this, text, Toast.LENGTH_LONG).show()

    fun <T> onStorage(task: () -> T, complete: () -> Unit = {}, done: (T) -> Unit) {
        storage.execute {
            val result = runCatching(task)
            ui.post {
                if (destroyed) return@post
                complete()
                result.fold(done) {
                    message(if (it is SecurityException) "Access denied. Try Scan or + Files."
                        else "Could not read or update local music. Check access and free space.")
                }
            }
        }
    }

    private fun positionMs(): Int {
        if (!preferences.getBoolean("resume", true) || radioTitle != null) return 0
        if (!active || frame[1] == 0f) return resumeMs
        return (frame[0] * 1000).toInt().coerceAtLeast(0)
    }

    fun checkpoint(position: Int = positionMs()) {
        if (!canSave || current !in tracks.indices || resumeMs == position) return
        resumeMs = position
        val index = current
        onStorage({ library.select(index, position) }) {}
        if (!active) changed?.invoke(false)
    }

    fun snapshot() = Playlist(tracks.map { it.song }, current, positionMs())

    fun restore(saved: Playlist, save: Boolean = false) {
        if (save) stop()
        tracks.clear()
        tracks.addAll(saved.songs.map { Track(++nextId, it) })
        current = saved.selected
        resumeMs = if (preferences.getBoolean("resume", true)) saved.resumeMs else 0
        sync(save)
    }

    fun append(songs: List<Song>, start: Boolean) {
        val first = tracks.size
        tracks.addAll(songs.map { Track(++nextId, it) })
        sync()
        if (start) play(first)
    }

    fun step(back: Boolean, automatic: Boolean = false) {
        if (tracks.isEmpty() || radioTitle != null) return
        val id = generation
        val index = current
        val revision = queueRevision
        worker.post {
            val next = Native.step(index, back, System.nanoTime())
            ui.post main@{
                if (id != generation) return@main
                if (revision != queueRevision) return@main step(back, automatic)
                if (next in tracks.indices) play(next) else if (automatic) stop()
            }
        }
    }

    fun play(index: Int, startMs: Int = 0) {
        if (destroyed) return
        val track = tracks.getOrNull(index) ?: return
        radioTitle = null
        current = index
        preloaded = false
        fadingIn = false
        val replayGain = gain
        resumeMs = startMs
        if (canSave) onStorage({ library.select(index, startMs) }) {}
        active = false
        paused = false
        frame = FloatArray(21)
        val id = ++generation
        changed?.invoke(true)
        if (!beginPlayback()) return
        val settings = mix.clone()
        worker.post {
            try {
                if (id != generation) return@post
                Native.stop()
                Native.mix(settings)
                require(track.song.uri.scheme == "content")
                val asset = contentResolver.openAssetFileDescriptor(track.song.uri, "r")
                    ?: throw java.io.FileNotFoundException()
                asset.withAudioFile(cacheDir, { id != generation }) {
                    if (id != generation) return@post
                    Native.open(applicationContext, it.fd, track.song.name.substringAfterLast('.', ""), startMs, replayGain)
                }
                ui.post main@{
                    if (id != generation) return@main
                    active = true
                    updateState()
                    changed?.invoke(false)
                    poll(id)
                }
            } catch (e: Exception) {
                val reason = when (e) {
                    is SecurityException -> "Access lost. Scan the library or pick the file again."
                    is java.io.FileNotFoundException -> "File unavailable. Rescan or pick it again."
                    is IOException if e.message?.startsWith("Android AAC") == true -> "Android could not decode this AAC file. Check system codec support."
                    else -> "Cannot play this file. Check the format and access."
                }
                ui.post main@{
                    if (id == generation) stop(reason, clearPosition = startMs > 0)
                }
            }
        }
    }

    fun tune(address: String, name: String) {
        if (destroyed) return
        checkpoint(0)
        station = name.take(80)
        radioTitle = "Connecting…"
        active = false
        paused = false
        frame = FloatArray(21)
        val id = ++generation
        changed?.invoke(true)
        if (!beginPlayback()) return
        updateMix()
        worker.post {
            if (id != generation) return@post
            Native.stop()
            try {
                Native.tune(applicationContext, address)
                waitForStation(id)
            } catch (_: IOException) {
                ui.post { if (id == generation) stop("Invalid radio address.") }
            }
        }
    }

    private fun waitForStation(id: Int) {
        worker.postDelayed({
            if (id != generation) return@postDelayed
            try {
                if (!Native.ready()) return@postDelayed waitForStation(id)
                ui.post {
                    if (id != generation) return@post
                    radioTitle = station
                    active = true
                    publish()
                    changed?.invoke(true)
                    poll(id)
                }
            } catch (e: IOException) {
                val error = if (e.message?.startsWith("AAC radio") == true) e.message
                    else "Cannot open station. Try a direct MP3 or Vorbis stream."
                ui.post { if (id == generation) stop(error) }
            }
        }, 80L)
    }

    private fun prepareNext(id: Int) {
        if (preloaded || (!gapless && fade == 0) || frame[1] <= 0f ||
            frame[1] - frame[0] > fade + 4f) return
        preloaded = true
        val revision = queueRevision
        val index = current
        worker.post {
            if (id != generation || revision != queueRevision) return@post
            val next = Native.peek(index)
            ui.post main@{
                if (id != generation || revision != queueRevision || !preloaded) return@main
                val song = tracks.getOrNull(next)?.song ?: return@main
                val seconds = fade
                val mode = gain
                storage.execute prepare@{
                    fun stale() = id != generation || revision != queueRevision
                    if (stale() || song.uri.scheme != "content") return@prepare
                    try {
                        val asset = contentResolver.openAssetFileDescriptor(song.uri, "r") ?: return@prepare
                        asset.withAudioFile(cacheDir, ::stale) {
                            if (stale()) return@withAudioFile
                            val copy = ParcelFileDescriptor.dup(it.fileDescriptor)
                            if (!worker.post {
                                copy.use { fd ->
                                    if (!stale()) Native.preload(next, fd.fd, song.name.substringAfterLast('.', ""), mode, seconds)
                                }
                            }) copy.close()
                        }
                    } catch (_: IOException) {
                        // Ordinary queue advance will report a missing track at the boundary.
                    } catch (_: RuntimeException) {
                        // Providers can reject speculative opens. Never prompt during preloading.
                    }
                }
            }
        }
    }

    private fun poll(id: Int) {
        if (id != generation || paused) return
        val live = radioTitle != null
        val revision = queueRevision
        val left = frame[1] - frame[0]
        val delay = when {
            !live && (fadingIn || (fade > 0 && preloaded && left <= fade + .5f)) -> 20L
            changed == null && (live || left > 1f) -> 350L
            else -> 80L
        }
        worker.postDelayed({
            if (id != generation) return@postDelayed
            val data = FloatArray(21)
            if (revision != queueRevision) {
                ui.post { poll(id) }
                return@postDelayed
            }
            val row = Native.tick(data)
            val title = if (live) Native.nowPlaying()?.take(128)?.takeUnless { "://" in it || it.isBlank() } else null
            ui.post main@{
                if (id != generation) return@main
                if (row == -2) return@main if (live) stop("Station ended.") else step(false, true)
                if (row >= 0) {
                    if (revision != queueRevision || row !in tracks.indices) return@main step(false, true)
                    fadingIn = fade > 0 && frame[1] > 2 * fade
                    current = row
                    preloaded = false
                    resumeMs = 0
                    if (canSave) onStorage({ library.select(row) }) {}
                }
                if (data[0] > frame[0]) keepAwake()
                val metadataChanged = data[1] != frame[1] || (title != null && title != radioTitle)
                if (title != null) radioTitle = title
                frame = data
                if (frame[0] >= fade) fadingIn = false
                if (!live && kotlin.math.abs(positionMs() - resumeMs) >= 10_000) checkpoint()
                if (!live) prepareNext(id)
                if (metadataChanged || row >= 0) publish()
                changed?.invoke(row >= 0)
                poll(id)
            }
        }, delay)
    }

    fun seekTo(value: Int) {
        if (radioTitle != null) return
        fadingIn = false
        queueRevision++
        preloaded = false
        val id = generation
        worker.post {
            try {
                Native.seek(value)
                ui.post {
                    if (id == generation) {
                        frame[0] = value / 1000f
                        checkpoint()
                        updateState()
                        changed?.invoke(false)
                    }
                }
            } catch (e: IOException) {
                ui.post { if (id == generation) message("Seek unavailable") }
            }
        }
    }

    lateinit var session: MediaSession
        private set
    private val media = object : MediaSession.Callback() {
        override fun onPlay() = resume()
        override fun onPause() = pause()
        override fun onSkipToNext() { if (session.isActive) step(false) }
        override fun onSkipToPrevious() { if (session.isActive) step(true) }
        override fun onStop() = stop()
        override fun onSeekTo(pos: Long) {
            if (active) seekTo(pos.coerceIn(0, (frame[1] * 1000).toLong()).toInt())
        }
    }
    private val reopen by lazy {
        PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE)
    }
    internal val noisy: BroadcastReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) pause()
        }
    }
    private val wake by lazy {
        getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "YarixAmp:Playback")
            .apply { setReferenceCounted(false) }
    }
    private var renewAt = 0L

    private fun keepAwake() {
        val now = SystemClock.elapsedRealtime()
        if (now >= renewAt || !wake.isHeld) {
            wake.acquire(600_000L)
            renewAt = now + 300_000L
        }
    }

    private val expire = Runnable { if (paused && changed == null) stop(clearPosition = false) }
    private fun scheduleExpiry() {
        ui.removeCallbacks(expire)
        if (paused && changed == null) ui.postDelayed(expire, 600_000)
    }

    private var resumeOnGain = false
    internal fun focusChanged(change: Int) {
        when (change) {
            AudioManager.AUDIOFOCUS_GAIN -> if (resumeOnGain) resume()
            AudioManager.AUDIOFOCUS_LOSS -> pause()
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> if (!paused) pause(true)
        }
    }

    private val focus: AudioFocusRequest = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
        .setWillPauseWhenDucked(true)
        .setOnAudioFocusChangeListener(::focusChanged, ui).build()

    private fun setupMedia() {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel("playback", "Playback", NotificationManager.IMPORTANCE_LOW))
        session = MediaSession(this, "YarixAmp").apply {
            setCallback(media, ui)
            setSessionActivity(reopen)
        }
        val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(noisy, filter, RECEIVER_NOT_EXPORTED)
        else registerReceiver(noisy, filter)
    }

    private fun beginPlayback(): Boolean {
        ui.removeCallbacks(expire)
        resumeOnGain = false
        try {
            if (!session.isActive) {
                startService(Intent(this, PlaybackService::class.java))
                session.isActive = true
            }
            publish()
        } catch (_: IllegalStateException) {
            stop("Open YarixAmp to start playback.")
            return false
        }
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            stop("Audio output is busy")
            return false
        }
        keepAwake()
        return true
    }

    private fun updateState() {
        val state = when {
            !active -> PlaybackState.STATE_BUFFERING
            paused -> PlaybackState.STATE_PAUSED
            else -> PlaybackState.STATE_PLAYING
        }
        val actions = PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_STOP or
            (if (radioTitle == null) PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS else 0L)
        session.setPlaybackState(PlaybackState.Builder()
            .setActions(if (frame[1] > 0) actions or PlaybackState.ACTION_SEEK_TO else actions)
            .setState(state, (frame[0] * 1000).toLong(), if (paused) 0f else if (radioTitle == null) mix[14] else 1f).build())
    }

    private fun publish() {
        val title = radioTitle ?: tracks[current].song.name
        val subtitle = if (radioTitle != null) "YarixAmp · Live radio" else "YarixAmp · ${current + 1} / ${tracks.size}"
        session.setMetadata(MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, subtitle)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, (frame[1] * 1000).toLong()).build())
        updateState()
        fun action(key: String, icon: Int): Notification.Action {
            val intent = Intent(this, PlaybackService::class.java).setAction(key)
            val button = PendingIntent.getService(this, 0, intent, PendingIntent.FLAG_IMMUTABLE)
            return Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, icon),
                key, button).build()
        }
        val notification = Notification.Builder(this, "playback")
            .setSmallIcon(R.drawable.ic_playback)
            .setContentTitle(title).setContentText(subtitle).setContentIntent(reopen)
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setOngoing(!paused).setOnlyAlertOnce(true)
            .apply { if (radioTitle == null) addAction(action("Previous", android.R.drawable.ic_media_previous)) }
            .addAction(if (paused) action("Play", android.R.drawable.ic_media_play)
                else action("Pause", android.R.drawable.ic_media_pause))
            .apply { if (radioTitle == null) addAction(action("Next", android.R.drawable.ic_media_next)) }
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken)
                .setShowActionsInCompactView(*(if (radioTitle == null) intArrayOf(0, 1, 2) else intArrayOf(0)))).build()
        startForeground(1, notification)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (!session.isActive) stopSelf(startId)
        else when (intent?.action) {
            "Previous" -> media.onSkipToPrevious()
            "Next" -> media.onSkipToNext()
            "Play" -> media.onPlay()
            "Pause" -> media.onPause()
        }
        return START_NOT_STICKY
    }

    fun togglePause() {
        if (paused) resume() else pause()
    }

    private fun pause(transient: Boolean = false) {
        if (!session.isActive) return
        if (!active) return stop()
        resumeOnGain = transient
        if (!transient) audio.abandonAudioFocusRequest(focus)
        if (paused) return
        checkpoint()
        paused = true
        preloaded = false
        generation++
        worker.post { Native.pause(true) }
        if (wake.isHeld) wake.release()
        scheduleExpiry()
        publish()
        changed?.invoke(false)
    }

    fun resume() {
        if (!paused || !active) return
        paused = false
        if (!beginPlayback()) return
        worker.post { Native.pause(false) }
        changed?.invoke(false)
        poll(generation)
    }

    fun stop(error: String? = null, clearPosition: Boolean = error == null) {
        if (clearPosition) checkpoint(0)
        val wasRadio = radioTitle != null
        radioTitle = null
        station = ""
        generation++
        active = false
        paused = false
        resumeOnGain = false
        frame = FloatArray(21)
        worker.post { Native.stop() }
        ui.removeCallbacks(expire)
        if (wake.isHeld) wake.release()
        audio.abandonAudioFocusRequest(focus)
        session.setPlaybackState(PlaybackState.Builder()
            .setState(PlaybackState.STATE_STOPPED, 0, 0f).build())
        session.isActive = false
        session.setMetadata(null)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
        changed?.invoke(wasRadio)
        if (error != null) message(error)
    }

    override fun onDestroy() {
        checkpoint()
        destroyed = true
        changed = null
        stop(clearPosition = false)
        unregisterReceiver(noisy)
        session.release()
        thread.quitSafely()
        storage.execute { library.close() }
        super.onDestroy()
    }
}
