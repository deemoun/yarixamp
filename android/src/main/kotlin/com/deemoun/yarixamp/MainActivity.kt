package com.deemoun.yarixamp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Rect
import android.app.AlertDialog
import android.view.ViewGroup
import android.text.TextUtils
import kotlin.math.roundToInt
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.provider.OpenableColumns
import android.view.View
import android.widget.*
import java.io.IOException


internal object Native {
    init { System.loadLibrary("yarixamp_android") }
    external fun sprite(key: String): IntArray
    external fun mix(values: FloatArray)
    external fun preset(index: Int, gains: FloatArray): String?
    external fun sync(ids: LongArray, current: Int, shuffle: Boolean, repeat: Boolean, seed: Long)
    external fun step(current: Int, back: Boolean, seed: Long): Int
    external fun open(context: Context, fd: Int, extension: String)
    external fun pause(paused: Boolean)
    external fun stop()
    external fun seek(millis: Int)
    external fun poll(snapshot: FloatArray): Boolean
}

class MainActivity : Activity() {
    private data class Track(val id: Long, val uri: Uri, val name: String)
    private val tracks = mutableListOf<Track>()
    private var nextId = 0L
    private var queueRevision = 0
    private var current = 0
    private var shuffle = false
    private var repeat = false
    private val thread = HandlerThread("YarixAmp")
    private lateinit var worker: Handler
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
        .setOnAudioFocusChangeListener { if (it < 0) stop() }
        .build()
    private var adjusting: Int? = null
    @Volatile private var generation = 0
    private var active = false
    private var paused = false
    private var dragging = false
    private var frame = FloatArray(21)
    // Volume, balance, EQ switch, preamp and ten bands.
    private val mix = FloatArray(14).apply { this[0] = .8f }
    private lateinit var main: Panel
    private lateinit var eq: Panel
    private lateinit var seek: SeekBar
    private lateinit var sliders: List<SeekBar>
    private val playlist by lazy { findViewById<LinearLayout>(R.id.playlist) }
    private val list by lazy { findViewById<ListView>(R.id.tracks) }
    private val rows = object : BaseAdapter() {
        override fun getCount() = tracks.size
        override fun getItem(position: Int) = tracks[position]
        override fun getItemId(position: Int) = tracks[position].id
        override fun getView(position: Int, reuse: View?, parent: ViewGroup): View {
            val row = reuse as? TextView ?: TextView(parent.context).apply {
                textSize = 16f
                setSingleLine()
                ellipsize = TextUtils.TruncateAt.MIDDLE
                gravity = android.view.Gravity.CENTER_VERTICAL
                minimumHeight = (52 * resources.displayMetrics.density).toInt()
                setPaddingRelative(minimumHeight / 4, 0, minimumHeight / 4, 0)
            }
            row.text = "${position + 1}.  ${tracks[position].name}"
            row.isSelected = position == current
            row.setBackgroundColor(if (row.isSelected) 0xff54305e.toInt() else 0)
            row.setTextColor(if (row.isSelected) 0xff55fafa.toInt() else 0xffbcc2ed.toInt())
            return row
        }
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.player)
        thread.start()
        worker = Handler(thread.looper)
        list.adapter = rows
        list.setOnItemClickListener { _, _, i, _ -> play(i) }
        list.setOnItemLongClickListener { _, _, i, _ -> edit(i); true }
        findViewById<Button>(R.id.open).setOnClickListener { pick() }
        findViewById<Button>(R.id.clear).setOnClickListener {
            AlertDialog.Builder(this).setMessage("Clear the playlist? Your files will stay on the device.")
                .setNegativeButton("Cancel", null).setPositiveButton("Clear") { _, _ ->
                    stop()
                    tracks.clear()
                    current = 0
                    sync()
                }.show()
        }
        val deck = findViewById<LinearLayout>(R.id.deck)
        main = Panel(this, 116) {
            player(tracks.getOrNull(current)?.name ?: "Tap + Add files",
                if (!active) "STOP" else if (paused) "PAUSE" else "PLAY",
                seek.progress, seek.max, frame, mix, shuffle, repeat, eq.visibility == View.VISIBLE,
                playlist.visibility == View.VISIBLE)
        }
        eq = Panel(this, 116) { equalizer(mix, adjusting) }
        deck.addView(main)
        deck.addView(eq)
        val header = Panel(this, 20) {
            for (x in 25..225 step 25) sprite("PL_TOP_TILE_S", x, 0)
            sprite("PL_TOP_LEFT_S", 0, 0)
            sprite("PL_TOP_TITLE_S", 87, 0)
            sprite("PL_TOP_RIGHT_S", 250, 0)
        }
        playlist.addView(header, 0)
        header.button("Hide playlist", Rect(245,0,275,20)) { toggle(playlist) }
        setupPlayer()
        setupEq()
        sync()
        updateMix()
        val root = deck.parent as LinearLayout
        root.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            val w = root.width - root.paddingLeft - root.paddingRight
            val h = root.height - root.paddingTop - root.paddingBottom
            val wide = w > h
            val direction = if (wide) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
            val size = if (wide) minOf(w / 2, h * 275 / 233) else minOf(w, h * 275 / 400)
            if (root.orientation != direction || deck.layoutParams.width != size) {
                root.orientation = direction
                deck.layoutParams = LinearLayout.LayoutParams(size, -2)
                playlist.layoutParams = if (wide) LinearLayout.LayoutParams(0, -1, 1f)
                    else LinearLayout.LayoutParams(size, 0, 1f)
            }
        }
    }

    private fun toggle(panel: View) {
        panel.visibility = if (panel.visibility == View.VISIBLE) View.GONE else View.VISIBLE
        main.invalidate()
    }

    private fun setupPlayer() {
        val actions = listOf<() -> Unit>({ step(true) }, {
            if (!active) play(current) else if (paused) pause() else seekTo(0)
        }, { if (active) pause() }, { stop() }, { step(false) }, { pick() })
        val edges = intArrayOf(0,39,62,85,108,133,162)
        buttons.forEachIndexed { i, text ->
            main.button(if (i == 5) "Add files" else text, Rect(edges[i],85,edges[i+1],116), actions[i])
        }
        main.button("Shuffle", Rect(162,85,210,116)) { shuffle = !shuffle; sync() }
        main.button("Repeat playlist", Rect(210,85,248,116)) { repeat = !repeat; sync() }
        main.button("Equalizer", Rect(216,43,242,71)) { toggle(eq) }
        main.button("Playlist", Rect(242,43,275,71)) { toggle(playlist) }
        main.slider("Volume", Rect(102,43,174,71), 100, 54) { value, _ ->
            mix[0] = value / 100f
            updateMix()
        }.progress = 80
        main.slider("Balance", Rect(174,43,216,71), 200, 24) { value, _ ->
            mix[1] = (value - 100) / 100f
            updateMix()
        }.progress = 100
        seek = main.slider("Seek", Rect(5,71,274,85), 0, 219) { value, end ->
            dragging = !end
            main.invalidate()
            if (end) seekTo(value)
        }
        seek.isEnabled = false
    }

    private fun setupEq() {
        eq.button("Enable or bypass EQ", Rect(0,10,43,37)) {
            mix[2] = 1f - mix[2]
            updateMix()
        }
        eq.button("Reset EQ", Rect(43,10,86,37)) { setGains(FloatArray(11)) }
        eq.button("Hide equalizer", Rect(249,0,275,14)) { toggle(eq) }
        eq.button("Presets", Rect(201,14,275,37)) {
            val presets = mutableListOf<Pair<String, FloatArray>>()
            while (true) {
                val values = FloatArray(11)
                val name = Native.preset(presets.size, values) ?: break
                presets.add(name to values)
            }
            AlertDialog.Builder(this).setTitle("Equalizer presets")
                .setItems(presets.map { it.first }.toTypedArray()) { _, i -> setGains(presets[i].second) }
                .show()
        }
        sliders = lanes.mapIndexed { i, x ->
            val box = if (i == 0) Rect(0,37,60,116) else Rect(x-2,37,x+16,116)
            eq.slider(bands[i], box, 48, -52) { value, end ->
                adjusting = if (end) null else i
                mix[2] = 1f
                mix[3+i] = value / 2f - 12
                updateMix()
            }.apply { progress = 24 }
        }
    }

    private fun setGains(values: FloatArray) {
        mix[2] = 1f
        values.copyInto(mix, 3)
        sliders.forEachIndexed { i, bar -> bar.progress = ((values[i]+12)*2).roundToInt() }
        updateMix()
    }

    private fun updateMix() {
        val values = mix.clone()
        worker.post { Native.mix(values) }
        eq.invalidate()
        main.invalidate()
    }

    private fun sync() {
        queueRevision++
        rows.notifyDataSetChanged()
        main.invalidate()
        main.contentDescription = tracks.getOrNull(current)?.name ?: "Local player"
        findViewById<TextView>(R.id.count).text = if (tracks.size == 1) "1 track" else "${tracks.size} tracks"
        findViewById<Button>(R.id.clear).isEnabled = tracks.isNotEmpty()
        val ids = LongArray(tracks.size) { tracks[it].id }
        val index = current
        val random = shuffle
        val loop = repeat
        worker.post { Native.sync(ids, index, random, loop, System.nanoTime()) }
    }

    private fun edit(index: Int) {
        val track = tracks[index]
        val options = mutableListOf("Remove from playlist")
        if (index > 0) options.add("Move up")
        if (index < tracks.lastIndex) options.add("Move down")
        AlertDialog.Builder(this).setTitle(track.name).setItems(options.toTypedArray()) { _, i ->
            val selected = tracks[current]
            tracks.removeAt(index)
            when (options[i]) {
                "Move up" -> tracks.add(index-1, track)
                "Move down" -> tracks.add(index+1, track)
                else -> if (selected == track) stop()
            }
            current = tracks.indexOf(selected).takeIf { it >= 0 } ?: minOf(index, tracks.lastIndex.coerceAtLeast(0))
            sync()
        }.show()
    }

    private fun pick() {
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "audio/*"
            putExtra(Intent.EXTRA_LOCAL_ONLY, true)
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }, 1)
    }

    @Deprecated("Platform document picker callback")
    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        super.onActivityResult(request, result, data)
        if (request != 1 || result != RESULT_OK || data == null) return
        val uris = data.clipData?.let { clip -> List(clip.itemCount) { clip.getItemAt(it).uri } }
            ?: listOfNotNull(data.data)
        worker.post {
            val added = uris.filterNotNull().filter { it.scheme == "content" }.map { uri ->
                val name = runCatching {
                    contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                        ?.use { if (it.moveToFirst()) it.getString(0) else null }
                }.getOrNull() ?: "Audio"
                Track(++nextId, uri, name)
            }
            runOnUiThread {
                if (isDestroyed || added.isEmpty()) return@runOnUiThread
                val first = tracks.size
                tracks.addAll(added)
                sync()
                if (!isStopped) play(first)
            }
        }
    }

    private var isStopped = false

    override fun onStart() {
        super.onStart()
        isStopped = false
    }

    private fun step(back: Boolean, automatic: Boolean = false) {
        val id = generation
        val index = current
        val revision = queueRevision
        worker.post {
            val next = Native.step(index, back, System.nanoTime())
            runOnUiThread {
                if (id != generation) return@runOnUiThread
                if (revision != queueRevision) return@runOnUiThread step(back, automatic)
                if (next in tracks.indices) play(next) else if (automatic) stop()
            }
        }
    }

    private fun play(index: Int) {
        val track = tracks.getOrNull(index) ?: return pick()
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED)
            return stop("Audio output is busy")
        current = index
        list.smoothScrollToPosition(index)
        main.contentDescription = track.name
        rows.notifyDataSetChanged()
        active = false
        paused = false
        resetFrame()
        val id = ++generation
        worker.post {
            try {
                if (id != generation) return@post
                val descriptor = contentResolver.openFileDescriptor(track.uri, "r") ?: throw IOException()
                descriptor.use {
                    if (id != generation) return@post
                    Native.open(applicationContext, it.fd, track.name.substringAfterLast('.', ""))
                }
                runOnUiThread {
                    if (id != generation) return@runOnUiThread
                    active = true
                    poll(id)
                }
            } catch (e: Exception) {
                runOnUiThread { if (id == generation) stop("Cannot play this file. Check the format and access.") }
            }
        }
    }

    private fun pause() {
        paused = !paused
        val value = paused
        worker.post { Native.pause(value) }
        main.invalidate()
    }

    private fun poll(id: Int) {
        if (id != generation) return
        worker.postDelayed({
            val data = FloatArray(21)
            val running = Native.poll(data)
            runOnUiThread {
                if (id != generation) return@runOnUiThread
                if (!running) return@runOnUiThread step(false, true)
                if (!dragging) {
                    seek.max = (data[1] * 1000).toInt()
                    seek.isEnabled = seek.max > 0
                    seek.progress = (data[0] * 1000).toInt()
                }
                if (!paused) frame = data
                main.invalidate()
                poll(id)
            }
        }, if (paused) 300L else 80L)
    }

    private fun seekTo(value: Int) {
        val id = generation
        worker.post {
            try { Native.seek(value) }
            catch (e: IOException) {
                runOnUiThread { if (id == generation) Toast.makeText(this, "Seek unavailable", Toast.LENGTH_SHORT).show() }
            }
        }
    }

    private fun resetFrame() {
        dragging = false
        seek.isEnabled = false
        seek.max = 0
        frame = FloatArray(21)
        main.invalidate()
    }

    private fun stop(error: String? = null) {
        generation++
        active = false
        paused = false
        resetFrame()
        worker.post { Native.stop() }
        audio.abandonAudioFocusRequest(focus)
        if (error != null) Toast.makeText(this, error, Toast.LENGTH_LONG).show()
    }

    override fun onStop() {
        isStopped = true
        stop()
        super.onStop()
    }

    override fun onDestroy() {
        thread.quitSafely()
        super.onDestroy()
    }
}
