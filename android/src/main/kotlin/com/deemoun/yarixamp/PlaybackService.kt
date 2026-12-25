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
    private var queueRevision = 0
    var current = 0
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
    // Volume, balance, EQ switch, preamp and ten bands.
    val mix = FloatArray(14).apply { this[0] = .8f }
    override fun onCreate() {
        super.onCreate()
        thread.start()
        worker = Handler(thread.looper)
        setupMedia()
        updateMix()
        onStorage({ library.load("") }, { ready = true }) {
            canSave = true
            restore(it)
        }
    }

    fun updateMix() {
        val values = mix.clone()
        worker.post { Native.mix(values) }
    }

    fun sync(save: Boolean = true) {
        queueRevision++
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

    fun snapshot() = Playlist(tracks.map { it.song }, current)

    fun restore(saved: Playlist, save: Boolean = false) {
        if (save) stop()
        tracks.clear()
        tracks.addAll(saved.songs.map { Track(++nextId, it) })
        current = saved.selected
        sync(save)
    }

    fun append(songs: List<Song>, start: Boolean) {
        val first = tracks.size
        tracks.addAll(songs.map { Track(++nextId, it) })
        sync()
        if (start) play(first)
    }

    fun step(back: Boolean, automatic: Boolean = false) {
        if (tracks.isEmpty()) return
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

    fun play(index: Int) {
        if (destroyed) return
        val track = tracks.getOrNull(index) ?: return
        current = index
        if (canSave) onStorage({ library.select(index) }) {}
        active = false
        paused = false
        frame = FloatArray(21)
        val id = ++generation
        changed?.invoke(true)
        if (!beginPlayback()) return
        worker.post {
            try {
                if (id != generation) return@post
                Native.stop()
                require(track.song.uri.scheme == "content")
                val asset = contentResolver.openAssetFileDescriptor(track.song.uri, "r")
                    ?: throw java.io.FileNotFoundException()
                asset.withAudioFile(cacheDir, { id != generation }) {
                    if (id != generation) return@post
                    Native.open(applicationContext, it.fd, track.song.name.substringAfterLast('.', ""))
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
                    else -> "Cannot play this file. Check the format and access."
                }
                ui.post main@{ if (id == generation) stop(reason) }
            }
        }
    }

    private fun poll(id: Int) {
        if (id != generation || paused) return
        worker.postDelayed({
            if (id != generation) return@postDelayed
            val data = FloatArray(21)
            val running = Native.poll(data)
            ui.post main@{
                if (id != generation) return@main
                if (!running) return@main step(false, true)
                if (data[0] > frame[0]) keepAwake()
                val metadataChanged = data[1] != frame[1]
                frame = data
                if (metadataChanged) publish()
                changed?.invoke(false)
                poll(id)
            }
        }, if (changed == null && frame[1] - frame[0] > 1f) 350L else 80L)
    }

    fun seekTo(value: Int) {
        val id = generation
        worker.post {
            try {
                Native.seek(value)
                ui.post {
                    if (id == generation) {
                        frame[0] = value / 1000f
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

    private val expire = Runnable { if (paused && changed == null) stop() }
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
            PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS
        session.setPlaybackState(PlaybackState.Builder()
            .setActions(if (frame[1] > 0) actions or PlaybackState.ACTION_SEEK_TO else actions)
            .setState(state, (frame[0] * 1000).toLong(), if (paused) 0f else 1f).build())
    }

    private fun publish() {
        val title = tracks[current].song.name
        val subtitle = "YarixAmp · ${current + 1} / ${tracks.size}"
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
            .addAction(action("Previous", android.R.drawable.ic_media_previous))
            .addAction(if (paused) action("Play", android.R.drawable.ic_media_play)
                else action("Pause", android.R.drawable.ic_media_pause))
            .addAction(action("Next", android.R.drawable.ic_media_next))
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken)
                .setShowActionsInCompactView(0, 1, 2)).build()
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
        paused = true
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

    fun stop(error: String? = null) {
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
        changed?.invoke(false)
        if (error != null) message(error)
    }

    override fun onDestroy() {
        destroyed = true
        changed = null
        stop()
        unregisterReceiver(noisy)
        session.release()
        thread.quitSafely()
        storage.execute { library.close() }
        super.onDestroy()
    }
}
