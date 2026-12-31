package com.deemoun.yarixamp

import android.app.*
import android.content.*
import android.media.*
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.*
import android.net.Uri
import android.view.KeyEvent
import android.view.ViewConfiguration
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
    var catalogChanged: ((Boolean) -> Unit)? = null
    internal var artwork: Artwork? = null
        private set
    @Volatile private var artworkId: Long? = null
    private var radioKbps = 0
    val kbps get() = if (!active) 0 else if (radioTitle != null) radioKbps else artwork?.kbps ?: 0
    val cover get() = artwork?.bitmap
    data class Track(val id: Long, val song: Song)
    val library by lazy { Library(applicationContext) }
    private companion object {
        const val DISCONNECTED = "Storage disconnected. Reconnect it and press Play."
        val storage = Executors.newSingleThreadExecutor()
        val preload = Executors.newSingleThreadExecutor()
    }
    var ready = false
        private set
    private var canSave = false
    val tracks = mutableListOf<Track>()
    private var nextId = 0L
    private var retriedFlac: Long? = null
    private val failedRows = mutableSetOf<Long>()
    private var syncedIds = LongArray(0)
    @Volatile private var queueRevision = 0
    private val albumCopy = AlbumCopy()
    private var preloaded = false
    private var fade = 0
    private var fadingIn = false
    private var gapless = true
    private var trackOutputMode = 0
    private var reopenOnResume = false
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
        set(value) {
            field = value
            repeatOne = false
        }
    var repeatOne = false
        private set

    val repeatMode get() = if (repeatOne) 2 else if (repeat) 1 else 0

    fun cycleRepeat() = selectRepeat((repeatMode + 1) % 3)

    fun selectRepeat(mode: Int) {
        repeat = mode != 0
        repeatOne = mode == 2
        sync(false)
    }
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
    private var stationAddress: String? = null
    var audioIssue: String? = null
        private set
    internal var route: AudioRoute? = null
        private set
    val outputLabel get() = route?.label ?: "System default"
    val outputMode get() = if (session.isActive) trackOutputMode else preferences.getInt("outputMode", 0)
    val audioStatus get() = when {
        paused && reopenOnResume && audioIssue != null -> "Press Play"
        audioIssue != null -> "Needs attention"
        !session.isActive -> "Stopped"
        !active -> "Connecting"
        resumeOnGain -> "Audio interrupted"
        paused -> "Paused"
        else -> "Playing"
    }
    // Volume, balance, EQ, preamp, ten bands, speed, pitch, reverb, room and LFE.
    val mix = FloatArray(19).apply { this[0] = .8f; this[14] = 1f; this[18] = 50f }
    val problems = mutableMapOf<Uri, FileIssue>()

    fun repair(changes: Map<Uri, Song>, grant: Uri?) {
        val revision = queueRevision
        onStorage({
            if (changes.values.any { contentResolver.probe(it.uri) != null })
                throw PlaylistError("Replacement unavailable. Check the selected files again.")
            library.repair(changes, grant)
        }) {
            if (radioTitle == null && tracks.getOrNull(current)?.song?.uri in changes)
                stop(clearPosition = false)
            fun replace(track: Track): Track {
                val file = changes[track.song.uri] ?: return track
                failedRows.remove(track.id)
                return track.copy(song = track.song.copy(uri = file.uri, source = file.source))
            }
            for (i in tracks.indices) tracks[i] = replace(tracks[i])
            removed = removed.map { IndexedValue(it.index, replace(it.value)) }
            if (removed.isNotEmpty()) {
                val held = removed.mapTo(mutableSetOf()) { it.value.song.uri.toString() }
                onStorage({ library.holdForUndo(held) }) {}
            }
            problems.keys.removeAll(changes.keys)
            problems.keys.removeAll(changes.values.map { it.uri }.toSet())
            sync(save = queueRevision != revision)
            catalogChanged?.invoke(true)
            message("Repaired ${changes.size} files")
        }
    }

    private var indexedVolumes = emptyMap<Uri, String>()
    private val volumes = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // vold may terminate a process holding the volume within a few hundred milliseconds.
            if (intent.action == Intent.ACTION_MEDIA_EJECT) {
                val volume = intent.data?.lastPathSegment
                val uri = tracks.getOrNull(current)?.song?.uri
                if (uri != null && volume != null && volume.equals(uri.volumeId() ?: indexedVolumes[uri], true)) {
                    problems[uri] = FileIssue.OFFLINE
                    if (session.isActive && radioTitle == null) stop(DISCONNECTED)
                } else if (preloaded && volume != null) {
                    sync(save = false)
                }
            }
            ui.removeCallbacks(refreshFiles)
            ui.postDelayed(refreshFiles, 500)
        }
    }

    private val refreshFiles = Runnable {
        val songs = tracks.map { it.song }
        val revision = queueRevision
        val previous = problems.filterValues { it == FileIssue.OFFLINE || it == FileIssue.MISSING || it == FileIssue.ACCESS }
        onStorage({
            val index = library.indexedVolumes()
            val offline = offlineFiles(songs, index)
            Triple(index, offline, previous.keys.filter { it !in offline && contentResolver.probe(it) == null })
        }) { (index, offline, restored) ->
            indexedVolumes = index
            if (revision != queueRevision) return@onStorage
            for (uri in restored) if (problems[uri] == previous[uri]) problems.remove(uri)
            if (audioIssue == DISCONNECTED && tracks.getOrNull(current)?.song?.uri in restored) audioIssue = null
            for (uri in offline) problems[uri] = FileIssue.OFFLINE
            if (session.isActive && radioTitle == null && tracks.getOrNull(current)?.song?.uri in offline)
                stop(DISCONNECTED)
            if (offline.isNotEmpty() || restored.isNotEmpty()) changed?.invoke(true)
        }
    }

    private val monitors = mutableMapOf<String, SharedPreferences.OnSharedPreferenceChangeListener>()

    override fun onCreate() {
        super.onCreate()
        thread.start()
        worker = Handler(thread.looper)
        for (name in listOf("player", "effects")) monitors[name] = applicationContext.protectSettings(name)
        val settings = getSharedPreferences("effects", MODE_PRIVATE)
        for (i in 14..18) mix[i] = settings.getFloat(i.toString(), mix[i])
        audioOptions()
        setupMedia()
        val filter = IntentFilter().apply {
            addDataScheme("file")
            for (event in listOf(Intent.ACTION_MEDIA_EJECT, Intent.ACTION_MEDIA_REMOVED,
                Intent.ACTION_MEDIA_UNMOUNTED, Intent.ACTION_MEDIA_MOUNTED, Intent.ACTION_MEDIA_BAD_REMOVAL))
                addAction(event)
        }
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(volumes, filter, RECEIVER_NOT_EXPORTED)
        else registerReceiver(volumes, filter)
        updateMix()
        onStorage({ library.restoreQueue() }, { ready = true }) {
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

    fun sync(save: Boolean = true, priority: Int = 0) {
        queueRevision++
        catalogChanged?.invoke(false)
        publishedRow = null
        preloaded = false
        if (session.isActive && tracks.isNotEmpty()) publish()
        changed?.invoke(true)
        if (save && canSave) {
            val queue = snapshot()
            onStorage({
                library.save("", queue)
                library.indexedVolumes()
            }) { indexedVolumes = it }
        }
        val ids = LongArray(tracks.size) { tracks[it].id }
        syncedIds = ids
        val index = current
        val random = shuffle
        val one = repeatOne
        val loop = repeat && !one
        worker.post { Native.sync(ids, index, random, loop, System.nanoTime(), one, priority) }
    }

    fun message(text: String) = Toast.makeText(this, text, Toast.LENGTH_LONG).show()

    fun <T> onStorage(task: () -> T, complete: () -> Unit = {}, done: (T) -> Unit) {
        storage.execute {
            val result = runCatching(task).onFailure {
                if (it !is OperationCanceledException) record(if (it.lowSpace()) Incident.FULL else Incident.STORAGE)
            }
            ui.post {
                if (destroyed) return@post
                complete()
                result.fold(done) {
                    message(if (it.lowSpace()) "Storage full. Free space and try again." else if (it is PlaylistError) it.message!! else if (it is SecurityException) "Access denied. Try Scan or + Files."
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
        finishRemoval()
        if (save) stop()
        tracks.clear()
        tracks.addAll(saved.songs.map { Track(++nextId, it) })
        current = saved.selected
        resumeMs = if (preferences.getBoolean("resume", true)) saved.resumeMs else 0
        sync(save)
        if (tracks.isNotEmpty()) refreshFiles.run()
    }

    fun append(songs: List<Song>, start: Boolean) {
        if (songs.isEmpty()) return
        val first = tracks.size
        tracks.addAll(songs.map { Track(++nextId, it) })
        sync()
        if (start) play(first)
    }

    fun playNext(songs: List<Song>) {
        if (songs.isEmpty()) return
        val at = minOf(current + 1, tracks.size)
        tracks.addAll(at, songs.map { Track(++nextId, it) })
        sync(priority = songs.size)
    }

    fun move(id: Long, destination: Int) {
        val from = tracks.indexOfFirst { it.id == id }
        if (from < 0 || destination !in tracks.indices) return
        val selected = tracks[current]
        tracks.add(destination, tracks.removeAt(from))
        current = tracks.indexOf(selected)
        sync()
    }

    fun moveNext(ids: Set<Long>) {
        val selected = tracks.getOrNull(current) ?: return
        val rows = tracks.filter { it.id in ids && it !== selected }
        if (rows.isEmpty()) return
        tracks.removeAll { it.id in ids && it !== selected }
        current = tracks.indexOf(selected)
        tracks.addAll(current + 1, rows)
        sync(priority = rows.size)
    }

    private var removed = emptyList<IndexedValue<Track>>()
    val removedCount get() = removed.size
    private val expireUndo = Runnable {
        finishRemoval()
        changed?.invoke(true)
    }

    private fun finishRemoval() {
        if (removed.isEmpty()) return
        ui.removeCallbacks(expireUndo)
        removed = emptyList()
        onStorage({ library.holdForUndo(emptySet()) }) {}
    }

    fun removeRows(ids: Set<Long>) {
        val rows = tracks.withIndex().filter { it.value.id in ids }
        if (rows.isEmpty()) return
        finishRemoval()
        removed = rows
        onStorage({ library.holdForUndo(rows.mapTo(mutableSetOf()) { it.value.song.uri.toString() }) }) {}
        ui.postDelayed(expireUndo, 8000)
        val selected = tracks[current]
        val removingCurrent = selected.id in ids
        val advance = removingCurrent && active && !paused && radioTitle == null
        if (removingCurrent && radioTitle == null) stop()
        val position = current - rows.count { it.index < current }
        tracks.removeAll { it.id in ids }
        current = position.coerceAtMost(tracks.lastIndex.coerceAtLeast(0))
        sync()
        if (advance && position in tracks.indices) play(current)
    }

    fun undoRemoval() {
        if (removed.isEmpty()) return
        val selected = tracks.getOrNull(current)
        for ((index, row) in removed) tracks.add(index.coerceAtMost(tracks.size), row)
        current = tracks.indexOf(selected).coerceAtLeast(0)
        sync()
        finishRemoval()
        changed?.invoke(true)
    }

    fun step(back: Boolean, automatic: Boolean = false) {
        if (tracks.isEmpty() || radioTitle != null) return
        if (automatic && repeatOne) return play(current)
        val id = generation
        val index = current
        val revision = queueRevision
        worker.post {
            val next = Native.step(index, back, System.nanoTime())
            ui.post main@{
                if (id != generation) return@main
                if (revision != queueRevision) return@main step(back, automatic)
                if (automatic && tracks.getOrNull(next)?.id in failedRows) {
                    stop("No playable track found.")
                } else if (next in tracks.indices) play(next, automatic = automatic)
                else if (automatic) stop()
            }
        }
    }

    fun play(index: Int, startMs: Int = 0, automatic: Boolean = false, reopening: Boolean = false) {
        if (destroyed) return
        cancelClicks()
        val track = tracks.getOrNull(index) ?: return
        if (!reopening) retriedFlac = null
        if (!automatic) failedRows.clear()
        stationAddress = null
        radioTitle = null
        current = index
        preloaded = false
        fadingIn = false
        val outputMode = preferences.getInt("outputMode", 0)
        val keepUsb = !reopening && trackOutputMode == 2 && outputMode == 2
        trackOutputMode = outputMode
        val replayGain = gain
        if (!reopening) {
            val savedPosition = if (preferences.getBoolean("resume", true)) startMs else 0
            resumeMs = savedPosition
            if (canSave) onStorage({ library.select(index, savedPosition) }) {}
        }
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
                if (!keepUsb) Native.stop()
                Native.mix(settings)
                if (track.song.uri.scheme != "content") throw java.io.FileNotFoundException()
                val asset = contentResolver.openAssetFileDescriptor(track.song.uri, "r")
                    ?: throw java.io.FileNotFoundException()
                asset.withAudioFile(cacheDir, { id != generation }, albumCopy, track.song) {
                    if (id != generation) return@post
                    Native.open(applicationContext, it.fd, track.song.extension, startMs, replayGain, track.song.start, track.song.end, outputMode)
                }
                ui.post main@{
                    if (id != generation) return@main
                    val repaired = problems.remove(track.song.uri) != null
                    active = true
                    refreshRoute()
                    if (!reopening && retriedFlac != track.id) onStorage({ library.mark(track.song) }) {}
                    updateState()
                    changed?.invoke(repaired)
                    poll(id)
                }
            } catch (e: Exception) {
                val reason = when (e) {
                    is IOException if outputMode == 2 && e.message?.startsWith("Output:") == true ->
                        "${e.message} Or select System in Settings → Player → Audio output."
                    is IOException if e.message?.startsWith("Output:") == true -> e.message
                    is SecurityException -> "Access lost. Scan the library or pick the file again."
                    is java.io.FileNotFoundException -> "File unavailable. Rescan or pick it again."
                    is IOException if e.lowSpace() ->
                        "Not enough temporary space. Open a local copy of the album."
                    is IOException if e.message == "Incomplete audio stream" ->
                        "The file provider returned incomplete audio. Try a local copy."
                    is IOException if e.message == "Invalid track boundaries" ->
                        "The CUE track starts beyond the audio file. Check the matching album."
                    is IOException if track.song.extension == "ape" ->
                        "Cannot decode APE. Check the file and use Monkey’s Audio 3.93 or later with integer PCM."
                    is IOException if e.message?.startsWith("Android AAC") == true -> "Android could not decode this AAC file. Check system codec support."
                    is IOException if track.song.segment && track.song.extension == "flac" ->
                        "Cannot read this FLAC track. Check the album file and its CUE indexes."
                    else -> "Cannot play this file. Check the format and access."
                }
                ui.post main@{
                    if (id != generation) return@main
                    val issue = e.fileIssue()
                    if (issue != null && problems[track.song.uri] != FileIssue.OFFLINE) {
                        problems[track.song.uri] = issue
                        changed?.invoke(true)
                    }
                    val skip = automatic && !e.lowSpace() && !repeatOne && outputMode == 0 &&
                        (e is SecurityException || e is IOException && e.message?.startsWith("Output:") != true) &&
                        preferences.getBoolean("skipUnreadable", false)
                    if (skip && failedRows.add(track.id) && failedRows.size < tracks.size) {
                        if (failedRows.size == 1) message("Skipping unreadable track. $reason")
                        step(false, automatic = true)
                    } else stop(reason)
                }
            }
        }
    }

    fun tune(address: String, name: String) {
        if (destroyed) return
        val mode = preferences.getInt("outputMode", 0)
        if (mode == 2) {
            message("Select System or Match track rate for radio.")
            return
        }
        trackOutputMode = mode
        checkpoint(0)
        cancelClicks()
        station = name.take(80)
        stationAddress = address
        radioKbps = 0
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
                if (!Native.ready(trackOutputMode)) return@postDelayed waitForStation(id)
                ui.post {
                    if (id != generation) return@post
                    radioTitle = station
                    active = true
                    refreshRoute()
                    publish()
                    changed?.invoke(true)
                    poll(id)
                }
            } catch (e: IOException) {
                val error = if (e.message?.startsWith("AAC radio") == true || e.message?.startsWith("Output:") == true) e.message
                    else "Cannot open station. Try a direct MP3 or Vorbis stream."
                ui.post { if (id == generation) stop(error) }
            }
        }, 80L)
    }

    private fun prepareNext(id: Int) {
        val usb = trackOutputMode == 2
        if (preloaded || frame[1] <= 0f || trackOutputMode == 1 || (!usb && !gapless && fade == 0)) return
        if (frame[1] - frame[0] > (if (usb) 1f else fade + 4f)) return
        preloaded = true
        val revision = queueRevision
        val index = current
        worker.post {
            if (id != generation || revision != queueRevision) return@post
            val next = Native.peek(index)
            ui.post main@{
                if (id != generation || revision != queueRevision || !preloaded) return@main
                val song = tracks.getOrNull(next)?.song ?: return@main
                if (problems[song.uri] == FileIssue.OFFLINE) return@main
                val seconds = if (usb) 0 else fade
                val mode = if (usb) 0 else gain
                preload.execute prepare@{
                    fun stale() = id != generation || revision != queueRevision
                    if (stale() || song.uri.scheme != "content") return@prepare
                    try {
                        val asset = contentResolver.openAssetFileDescriptor(song.uri, "r") ?: return@prepare
                        asset.withAudioFile(cacheDir, ::stale, albumCopy, song) {
                            if (stale()) return@withAudioFile
                            val copy = ParcelFileDescriptor.dup(it.fileDescriptor)
                            if (!worker.post {
                                copy.use { fd ->
                                    if (!stale()) Native.preload(next, fd.fd, song.extension, mode, seconds, song.start, song.end)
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

    fun visualization(samples: FloatArray, done: (Boolean) -> Unit) {
        val id = generation
        worker.post {
            val ok = id == generation && Native.visualization(samples)
            ui.post { done(ok && id == generation && active && !paused) }
        }
    }

    private fun poll(id: Int, progressAt: Long = SystemClock.elapsedRealtime(), handoff: AudioRoute? = null) {
        if (id != generation || paused) return
        val live = radioTitle != null
        val ids = syncedIds
        val revision = queueRevision
        val visible = changed != null
        val left = frame[1] - frame[0]
        val delay = when {
            !live && trackOutputMode == 2 && left in 0f..0.12f && frame[1] > 0f -> 10L
            !live && trackOutputMode == 0 && (fadingIn || (fade > 0 && preloaded && left <= fade + .5f)) -> 20L
            !visible && (live || left > fade + 4f + mix[14]) -> 750L
            !visible && left > mix[14] -> 350L
            else -> 80L
        }
        worker.postDelayed({
            if (id != generation) return@postDelayed
            val data = FloatArray(21)
            if (revision != queueRevision) {
                ui.post { poll(id) }
                return@postDelayed
            }
            val row = Native.tick(data, visible)
            val bitrate = if (live) IntArray(1) else null
            val title = if (bitrate != null) Native.nowPlaying(bitrate)?.take(128)?.takeUnless { "://" in it || it.isBlank() } else null
            ui.post main@{
                if (id != generation) return@main
                val now = SystemClock.elapsedRealtime()
                val moved = row >= 0 || data[0] != frame[0]
                // A gapless deck can stay at zero while AAudio still consumes buffers. Retry once.
                if (handoff != null && row == -1 && !moved && now - progressAt >= 1500 &&
                    revision == queueRevision && handoff == route && handoff == mediaRoute() &&
                    preferences.getInt("outputMode", 0) == 0) {
                    return@main play(current, reopening = true)
                }
                // A disconnected stream can stop consuming PCM without reporting an error.
                if (trackOutputMode != 2 && (row == -3 || (!live && row == -1 && !moved && now - progressAt >= 5000))) {
                    pauseForRoute("Audio interrupted. Press Play to reopen the output.")
                    return@main
                }
                if (row == -3) return@main stop("Audio output lost or bit-perfect volume changed.")
                if (row == -2 && !live && trackOutputMode == 0 && data[1] - data[0] > 1f) {
                    val track = tracks.getOrNull(current)
                    if (track != null && track.song.extension == "flac" && !track.song.segment) {
                        val position = (data[0] * 1000).toInt()
                        if (position > 0 && retriedFlac != track.id && !paused) {
                            play(current, position)
                            retriedFlac = track.id
                        } else {
                            if (position > 0) frame = data
                            problems[track.song.uri] = FileIssue.INVALID
                            changed?.invoke(true)
                            stop("FLAC ended early. Check the file or try a local copy.")
                        }
                        return@main
                    }
                }
                if (row == -2) return@main when {
                    live -> stop("Station ended.")
                    repeatOne && frame[0] <= 0f -> stop("Could not repeat this track.")
                    else -> step(false, true)
                }
                if (row >= 0) {
                    // A committed handoff can reach the UI after a reorder. Follow its stable ID.
                    val index = if (ids === syncedIds) row else tracks.indexOfFirst { it.id == ids.getOrNull(row) }
                    if (index !in tracks.indices) return@main step(false, true)
                    fadingIn = trackOutputMode == 0 && fade > 0 && frame[1] > 2 * fade
                    current = index
                    retriedFlac = null
                    preloaded = false
                    resumeMs = 0
                    val song = tracks[index].song
                    problems.remove(song.uri)
                    onStorage({ library.mark(song) }) {}
                    if (canSave) onStorage({ library.select(index) }) {}
                }
                if (data[0] > frame[0]) {
                    failedRows.clear()
                    keepAwake()
                }
                val metadataChanged = data[1] != frame[1] || (title != null && title != radioTitle)
                if (bitrate != null) radioKbps = bitrate[0]
                if (title != null) radioTitle = title
                frame = data
                if (frame[0] >= fade) fadingIn = false
                if (!live && kotlin.math.abs(positionMs() - resumeMs) >= 5_000) checkpoint()
                if (!live) prepareNext(id)
                if (metadataChanged || row >= 0) publish()
                changed?.invoke(row >= 0)
                val pending = when {
                    data[0] != 0f || revision != queueRevision || trackOutputMode != 0 -> null
                    row >= 0 -> route
                    else -> handoff
                }
                poll(id, if (moved) now else progressAt, pending)
            }
        }, delay)
    }

    fun seekTo(value: Int) {
        if (radioTitle != null) return
        fadingIn = false
        queueRevision++
        preloaded = false
        if (paused && reopenOnResume) {
            showSeek(value)
            return
        }
        val id = generation
        worker.post {
            try {
                Native.seek(value)
                ui.post {
                    if (id == generation) showSeek(value)
                }
            } catch (e: IOException) {
                ui.post { if (id == generation) message("Seek unavailable") }
            }
        }
    }

    private fun showSeek(value: Int) {
        frame[0] = value / 1000f
        checkpoint()
        updateState()
        changed?.invoke(false)
    }

    lateinit var session: MediaSession
        private set
    private fun playSelection() {
        if (paused) resume()
        else if (!session.isActive && current in tracks.indices) play(current, resumeMs)
    }

    private fun playMatch(query: () -> Song?) {
        val id = generation
        onStorage(query) { song ->
            if (id != generation || song == null) return@onStorage
            val index = tracks.indexOfFirst { it.song.uri == song.uri && it.song.start == song.start && it.song.end == song.end }
            if (index >= 0) play(index) else append(listOf(song), true)
        }
    }

    private var clicks = 0
    private val headset = Runnable {
        val count = clicks
        clicks = 0
        when (count) {
            1 -> if (active && !paused) pause() else playSelection()
            2 -> step(false)
            3 -> step(true)
        }
    }
    private fun cancelClicks() {
        ui.removeCallbacks(headset)
        clicks = 0
    }

    private val media = object : MediaSession.Callback() {
        override fun onPlay() = playSelection()
        override fun onPlayFromMediaId(mediaId: String, extras: Bundle?) {
            val id = mediaId.substringAfter(':').toLongOrNull() ?: return
            when (mediaId.substringBefore(':')) {
                "q" -> tracks.indexOfFirst { it.id == id }.takeIf { it >= 0 }?.let { play(it) }
                "m" -> playMatch { library.indexed(id) }
            }
        }
        override fun onSkipToQueueItem(id: Long) {
            if (radioTitle == null) onPlayFromMediaId("q:$id", null)
        }
        override fun onPlayFromSearch(query: String, extras: Bundle?) {
            if (query.isBlank()) playSelection()
            else playMatch { library.search(query.take(200), 0).firstOrNull() }
        }
        override fun onFastForward() = onSeekTo((frame[0] * 1000).toLong() + 10000)
        override fun onRewind() = onSeekTo((frame[0] * 1000).toLong() - 10000)
        @Suppress("DEPRECATION")
        override fun onMediaButtonEvent(mediaButtonIntent: Intent): Boolean {
            val key = mediaButtonIntent.getParcelableExtra<KeyEvent>(Intent.EXTRA_KEY_EVENT) ?: return false
            if (key.keyCode != KeyEvent.KEYCODE_HEADSETHOOK && key.keyCode != KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE)
                return super.onMediaButtonEvent(mediaButtonIntent)
            if (key.action == KeyEvent.ACTION_DOWN && key.repeatCount == 0 && session.isActive) {
                ui.removeCallbacks(headset)
                if (++clicks == 3) headset.run()
                else ui.postDelayed(headset, ViewConfiguration.getDoubleTapTimeout().toLong())
            }
            return true
        }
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
    private val mediaAttributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()
    private var reconnectUntil = 0L
    private var disconnected: AudioRoute? = null
    private val router by lazy { getSystemService(MediaRouter::class.java) }

    private fun mediaRoute(): AudioRoute? {
        if (Build.VERSION.SDK_INT < 33) return null
        return runCatching { audio.getAudioDevicesForAttributes(mediaAttributes).singleOrNull()?.let(::AudioRoute) }.getOrNull()
    }

    private val refresh = Runnable {
        val id = generation
        worker.post {
            val output = mediaRoute() ?: run {
                val deviceId = Native.outputDevice()
                if (deviceId <= 0) null else runCatching {
                    audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).firstOrNull { it.id == deviceId }?.let(::AudioRoute)
                }.getOrNull()
            }
            ui.post { if (id == generation && !destroyed) routeChanged(output) }
        }
    }

    fun refreshRoute() {
        ui.removeCallbacks(refresh)
        if (!destroyed) ui.postDelayed(refresh, 150)
    }

    internal fun routeChanged(next: AudioRoute?) {
        val previous = route
        if (previous == next) return
        route = next
        if (active && previous != null &&
            (paused || previous.type != AudioDeviceInfo.TYPE_BUILTIN_SPEAKER)) {
            routeLost(previous)
        }
        changed?.invoke(false)
    }

    private val routeEvents = object : MediaRouter.SimpleCallback() {
        override fun onRouteSelected(router: MediaRouter, type: Int, info: MediaRouter.RouteInfo) = refreshRoute()
        override fun onRouteChanged(router: MediaRouter, info: MediaRouter.RouteInfo) = refreshRoute()
    }

    private val reconnect = Runnable {
        val previous = disconnected ?: return@Runnable
        if (paused && SystemClock.elapsedRealtime() < reconnectUntil &&
            preferences.getBoolean("bluetoothResume", false) && previous.sameBluetooth(mediaRoute())) resume()
    }

    private val devices = object : AudioDeviceCallback() {
        override fun onAudioDevicesRemoved(removed: Array<AudioDeviceInfo>) {
            if (removed.any { it.isSink && it.id == route?.id }) routeLost()
            refreshRoute()
        }
        override fun onAudioDevicesAdded(added: Array<AudioDeviceInfo>) {
            val previous = disconnected
            if (previous != null && added.any { it.isSink && previous.sameBluetooth(AudioRoute(it)) }) {
                ui.postDelayed(reconnect, 1000)
            }
            refreshRoute()
        }
    }

    private fun cancelReconnect() {
        reconnectUntil = 0
        disconnected = null
        ui.removeCallbacks(reconnect)
    }

    internal val noisy: BroadcastReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action != AudioManager.ACTION_AUDIO_BECOMING_NOISY) return
            routeLost()
            refreshRoute()
        }
    }

    private fun routeLost(previous: AudioRoute? = route) {
        if (!session.isActive || (reopenOnResume && !resumeOnGain && trackOutputMode != 2)) return
        if (trackOutputMode == 2) {
            stop("USB audio disconnected. Reconnect the DAC or select System in Settings.")
            return
        }
        val reconnect = previous?.bluetooth == true && active && !paused && radioTitle == null && trackOutputMode == 0 &&
            Build.VERSION.SDK_INT >= 33 && preferences.getBoolean("bluetoothResume", false)
        pauseForRoute("Audio output changed. Check the selected device and press Play to resume.")
        if (reconnect) {
            reconnectUntil = SystemClock.elapsedRealtime() + 60_000
            disconnected = previous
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
            AudioManager.AUDIOFOCUS_GAIN -> if (resumeOnGain) {
                mediaRoute()?.let { routeChanged(it) }
                if (resumeOnGain) resume()
            }
            AudioManager.AUDIOFOCUS_LOSS -> pause()
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> if (!paused) pause(true) else cancelReconnect()
        }
    }

    private val focus: AudioFocusRequest = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(mediaAttributes)
        .setWillPauseWhenDucked(true)
        .setOnAudioFocusChangeListener(::focusChanged, ui).build()

    private fun setupMedia() {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel("playback", "Playback", NotificationManager.IMPORTANCE_LOW))
        session = MediaSession(this, "YarixAmp").apply {
            setCallback(media, ui)
            setSessionActivity(reopen)
        }
        updateState()
        audio.registerAudioDeviceCallback(devices, ui)
        router.addCallback(MediaRouter.ROUTE_TYPE_LIVE_AUDIO, routeEvents)
        refreshRoute()
        val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(noisy, filter, RECEIVER_NOT_EXPORTED)
        else registerReceiver(noisy, filter)
    }

    private var notificationId = 1
    private val removeNotification = Runnable {
        // System UI may still be dismissing the previous notification after playback restarts.
        notificationId++
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun beginPlayback(): Boolean {
        ui.removeCallbacks(removeNotification)
        audioIssue = null
        reopenOnResume = false
        cancelReconnect()
        ui.removeCallbacks(expire)
        ui.removeCallbacks(releaseOutput)
        resumeOnGain = false
        try {
            if (!session.isActive) {
                startForegroundService(Intent(this, PlaybackService::class.java))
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
            !session.isActive -> PlaybackState.STATE_STOPPED
            !active -> PlaybackState.STATE_BUFFERING
            paused -> PlaybackState.STATE_PAUSED
            else -> PlaybackState.STATE_PLAYING
        }
        val actions = PlaybackState.ACTION_PLAY_FROM_MEDIA_ID or PlaybackState.ACTION_PLAY_FROM_SEARCH or
            PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_STOP or
            (if (radioTitle == null) PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or
                PlaybackState.ACTION_SKIP_TO_QUEUE_ITEM else 0L)
        session.setPlaybackState(PlaybackState.Builder()
            .setActiveQueueItemId(publishedRow ?: MediaSession.QueueItem.UNKNOWN_ID.toLong())
            .setActions(if (radioTitle == null && frame[1] > 0) actions or PlaybackState.ACTION_SEEK_TO or
                PlaybackState.ACTION_FAST_FORWARD or PlaybackState.ACTION_REWIND else actions)
            .setState(state, (frame[0] * 1000).toLong(), if (paused || !active) 0f else if (radioTitle == null) mix[14] else 1f).build())
    }

    private var publishedRow: Long? = null
    private var nextNotification = 0L
    private val notificationToken = Any()

    private fun publish() {
        val row = tracks.getOrNull(current)?.takeIf { radioTitle == null }
        // Keep the system queue bounded. The car browser pages through the entire library.
        if (publishedRow != row?.id || row == null) {
            publishedRow = row?.id
            session.setQueue(if (row == null) null else
                (maxOf(0, current - 20) until minOf(tracks.size, current + 21)).map { i ->
                    val item = tracks[i]
                    MediaSession.QueueItem(MediaDescription.Builder().setMediaId("q:${item.id}")
                        .setTitle(item.song.name.take(160)).build(), item.id)
                })
        }
        if (row?.id != artworkId) {
            artworkId = row?.id
            artwork = null
            changed?.invoke(false)
            if (row != null) onStorage({
                if (artworkId == row.id) runCatching { contentResolver.artwork(row.song.uri, playing = true) }.getOrNull() else null
            }) { result ->
                if (result != null && artworkId == row.id && session.isActive) {
                    artwork = result
                    publish()
                    changed?.invoke(false)
                }
            }
        }
        val explicit = row?.song?.takeIf { it.segment || it.name != it.source.substringAfterLast('/') }
        val title = radioTitle ?: explicit?.name ?: artwork?.title ?: row?.song?.name ?: "YarixAmp"
        val subtitle = if (radioTitle != null) "YarixAmp · Live radio" else explicit?.details?.takeIf { it.isNotBlank() } ?: artwork?.artist ?: "YarixAmp · ${current + 1} / ${tracks.size}"
        session.setMetadata(MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, subtitle)
            .apply {
                row?.let { putString(MediaMetadata.METADATA_KEY_MEDIA_ID, "q:${it.id}") }
                artwork?.album?.let { putString(MediaMetadata.METADATA_KEY_ALBUM, it) }
                cover?.let { putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) }
            }
            .putLong(MediaMetadata.METADATA_KEY_DURATION, (frame[1] * 1000).toLong()).build())
        updateState()
        // System UI can send Stop when Android drops a burst of notification updates.
        ui.removeCallbacksAndMessages(notificationToken)
        if (SystemClock.uptimeMillis() >= nextNotification) {
            showNotification(title, subtitle)
        } else {
            ui.postAtTime({
                try {
                    showNotification(title, subtitle)
                } catch (_: IllegalStateException) {
                    stop("Open YarixAmp to start playback.")
                }
            }, notificationToken, nextNotification)
        }
    }

    private fun showNotification(title: String, subtitle: String) {
        nextNotification = SystemClock.uptimeMillis() + 400
        fun action(key: String, icon: Int): Notification.Action {
            val intent = Intent(this, PlaybackService::class.java).setAction(key)
            val button = PendingIntent.getService(this, 0, intent, PendingIntent.FLAG_IMMUTABLE)
            return Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, icon),
                key, button).build()
        }
        val notification = Notification.Builder(this, "playback")
            .setSmallIcon(R.drawable.ic_playback)
            .apply { cover?.let { setLargeIcon(it) } }
            .setContentTitle(title).setContentText(subtitle).setContentIntent(reopen)
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setOngoing(!paused).setOnlyAlertOnce(true)
            .apply { if (radioTitle == null) addAction(action("Previous", android.R.drawable.ic_media_previous)) }
            .addAction(if (paused) action("Play", android.R.drawable.ic_media_play)
                else action("Pause", android.R.drawable.ic_media_pause))
            .apply { if (radioTitle == null) addAction(action("Next", android.R.drawable.ic_media_next)) }
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken)
                .setShowActionsInCompactView(*(if (radioTitle == null) intArrayOf(0, 1, 2) else intArrayOf(0)))).build()
        startForeground(notificationId, notification)
        PlayerWidget.update(this, title, cover, !paused, radioTitle != null, subtitle)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == "WidgetPlay" && !session.isActive) {
            ui.removeCallbacks(removeNotification)
            val id = generation
            startForeground(notificationId, Notification.Builder(this, "playback").setSmallIcon(R.drawable.ic_playback)
                .setContentTitle("YarixAmp").setContentIntent(reopen).build())
            onStorage({ Unit }) {
                if (id != generation || session.isActive) return@onStorage
                if (tracks.isEmpty()) {
                    message("Open YarixAmp and add music first.")
                    notificationId++
                    stopForeground(STOP_FOREGROUND_REMOVE)
                    stopSelf(startId)
                } else playSelection()
            }
        } else if (!session.isActive) stopSelf(startId)
        else when (intent?.action) {
            "Previous" -> media.onSkipToPrevious()
            "Next" -> media.onSkipToNext()
            "Play", "WidgetPlay" -> media.onPlay()
            "Pause" -> media.onPause()
        }
        return START_NOT_STICKY
    }

    fun togglePause() {
        if (paused) resume() else pause()
    }

    private val releaseOutput = Runnable {
        if (paused && !reopenOnResume) {
            reopenOnResume = true
            worker.post { Native.stop(); albumCopy.close() }
        }
    }

    private fun pauseForRoute(reason: String) {
        pause()
        if (!paused) return
        releaseOutput.run()
        audioIssue = reason
        changed?.invoke(false)
    }

    fun restartAudio() {
        if (!active) return
        if (paused) {
            pauseForRoute("Audio engine reset. Press Play to resume.")
        } else {
            checkpoint()
            reopen()
        }
    }

    private fun reopen() {
        stationAddress?.let { return tune(it, station) }
        val position = if (frame[1] > 0f) (frame[0] * 1000).toInt() else resumeMs
        play(current, position, reopening = true)
    }

    private fun pause(transient: Boolean = false) {
        cancelReconnect()
        cancelClicks()
        if (!session.isActive) return
        if (!active) return stop(clearPosition = false)
        resumeOnGain = transient
        if (!transient) audio.abandonAudioFocusRequest(focus)
        if (paused) return
        checkpoint()
        paused = true
        preloaded = false
        generation++
        worker.post { Native.pause(true) }
        // Keep quick resumes cheap, but don't render silence throughout a local pause.
        if (radioTitle == null) ui.postDelayed(releaseOutput, 5000)
        if (wake.isHeld) wake.release()
        scheduleExpiry()
        publish()
        changed?.invoke(false)
    }

    fun resume() {
        if (!paused || !active) return
        if (reopenOnResume) return reopen()
        paused = false
        if (!beginPlayback()) return
        worker.post { Native.pause(false) }
        changed?.invoke(false)
        poll(generation)
    }

    fun stop(error: String? = null, clearPosition: Boolean = error == null) {
        cancelReconnect()
        cancelClicks()
        artworkId = null
        artwork = null
        if (clearPosition) checkpoint(0) else checkpoint()
        val wasRadio = radioTitle != null
        radioTitle = null
        station = ""
        stationAddress = null
        audioIssue = error
        generation++
        active = false
        paused = false
        resumeOnGain = false
        frame = FloatArray(21)
        worker.post { Native.stop(); albumCopy.close() }
        ui.removeCallbacks(expire)
        ui.removeCallbacks(releaseOutput)
        if (wake.isHeld) wake.release()
        audio.abandonAudioFocusRequest(focus)
        ui.removeCallbacksAndMessages(notificationToken)
        nextNotification = 0
        session.isActive = false
        publishedRow = null
        session.setQueue(null)
        updateState()
        PlayerWidget.update(this)
        session.setMetadata(null)
        // Android 14 SystemUI may send Stop to a new track when the old notification disappears.
        ui.removeCallbacks(removeNotification)
        if (changed != null && !destroyed) ui.postDelayed(removeNotification, 300)
        else removeNotification.run()
        refreshRoute()
        changed?.invoke(wasRadio)
        if (error != null) {
            record(Incident.AUDIO)
            message(error)
        }
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        stop(clearPosition = false)
    }

    override fun onDestroy() {
        checkpoint()
        finishRemoval()
        destroyed = true
        changed = null
        stop(clearPosition = false)
        audio.unregisterAudioDeviceCallback(devices)
        router.removeCallback(routeEvents)
        ui.removeCallbacks(refresh)
        unregisterReceiver(volumes)
        ui.removeCallbacks(refreshFiles)
        unregisterReceiver(noisy)
        session.release()
        thread.quitSafely()
        for ((name, listener) in monitors)
            getSharedPreferences(name, MODE_PRIVATE).unregisterOnSharedPreferenceChangeListener(listener)
        storage.execute { library.close() }
        super.onDestroy()
    }
}
