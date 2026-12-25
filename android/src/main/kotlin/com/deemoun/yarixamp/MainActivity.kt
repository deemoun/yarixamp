package com.deemoun.yarixamp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.provider.OpenableColumns
import android.util.AttributeSet
import android.view.View
import android.widget.*
import java.io.IOException
import java.util.Locale

internal object Native {
    init { System.loadLibrary("yarixamp_android") }
    external fun open(context: Context, fd: Int, extension: String)
    external fun pause(paused: Boolean)
    external fun stop()
    external fun seek(millis: Int)
    external fun poll(snapshot: FloatArray): Boolean
}

class Spectrum(context: Context, attrs: AttributeSet) : View(context, attrs) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    var levels = FloatArray(19)
        set(value) { field = value; invalidate() }

    override fun onDraw(canvas: Canvas) {
        val step = width / 19f
        levels.forEachIndexed { index, power ->
            paint.color = if (index < 12) 0xff55e7f1.toInt() else 0xffff4796.toInt()
            val top = height * (1f - power.coerceIn(0f, 1f))
            canvas.drawRect((index + .12f) * step, minOf(top, height - 5f),
                (index + .88f) * step, height.toFloat(), paint)
        }
    }
}

class MainActivity : Activity() {
    // Native sessions live on this worker thread. The UI only receives snapshots.
    private val thread = HandlerThread("YarixAmp")
    private lateinit var worker: Handler
    private val status by lazy { findViewById<TextView>(R.id.status) }
    private val time by lazy { findViewById<TextView>(R.id.time) }
    private val play by lazy { findViewById<Button>(R.id.play) }
    private val stop by lazy { findViewById<Button>(R.id.stop) }
    private val seek by lazy { findViewById<SeekBar>(R.id.seek) }
    private val spectrum by lazy { findViewById<Spectrum>(R.id.spectrum) }
    private val audio by lazy { getSystemService(AudioManager::class.java) }
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
        .setOnAudioFocusChangeListener { if (it < 0) finishTrack("Audio interrupted") }
        .build()
    private var current: Uri? = null
    private var generation = 0
    private var active = false
    private var paused = false
    private var dragging = false

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        setContentView(R.layout.player)
        thread.start()
        worker = Handler(thread.looper)
        finishTrack("Local playback")
        findViewById<Button>(R.id.open).setOnClickListener {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "audio/*"
                putExtra(Intent.EXTRA_LOCAL_ONLY, true)
            }, 1)
        }
        play.setOnClickListener {
            if (!active) current?.let { open(it) }
            else {
                paused = !paused
                val pause = paused
                worker.post { Native.pause(pause) }
                status.text = if (pause) "Paused" else "Playing"
                play.text = if (pause) "Resume" else "Pause"
            }
        }
        stop.setOnClickListener { finishTrack("Stopped") }
        seek.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onStartTrackingTouch(bar: SeekBar) { dragging = true }
            override fun onProgressChanged(bar: SeekBar, value: Int, fromUser: Boolean) {
                if (fromUser) showTime(value, bar.max)
                if (fromUser && !dragging) seekTo(value)
            }
            override fun onStopTrackingTouch(bar: SeekBar) {
                dragging = false
                seekTo(bar.progress)
            }
        })
    }

    @Deprecated("Platform document picker callback")
    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        super.onActivityResult(request, result, data)
        if (request == 1 && result == RESULT_OK) data?.data?.let { open(it) }
    }

    private fun open(uri: Uri) {
        if (uri.scheme != "content") return finishTrack("Select a local audio document")
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED)
            return finishTrack("Audio output is busy")
        findViewById<TextView>(R.id.track).text = "Local audio"
        current = uri
        val id = ++generation
        status.text = "Opening…"
        play.isEnabled = false
        stop.isEnabled = true
        worker.post {
            try {
                val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME),
                    null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "Audio"
                val descriptor = contentResolver.openFileDescriptor(uri, "r") ?: throw IOException()
                descriptor.use { Native.open(applicationContext, it.fd, name.substringAfterLast('.', "")) }
                runOnUiThread {
                    if (id != generation) return@runOnUiThread
                    findViewById<TextView>(R.id.track).text = name
                    active = true
                    paused = false
                    play.isEnabled = true
                    play.text = "Pause"
                    status.text = "Playing"
                    poll(id)
                }
            } catch (e: Exception) {
                runOnUiThread { if (id == generation) finishTrack("Cannot play this file. Check the format and access.") }
            }
        }
    }

    private fun poll(id: Int) {
        if (id != generation) return
        worker.postDelayed({
            val data = FloatArray(21)
            val running = Native.poll(data)
            runOnUiThread {
                if (id != generation) return@runOnUiThread
                if (!running) return@runOnUiThread finishTrack("Finished")
                if (!dragging) {
                    seek.max = (data[1] * 1000).toInt()
                    seek.isEnabled = seek.max > 0
                    seek.progress = (data[0] * 1000).toInt()
                    showTime(seek.progress, seek.max)
                }
                if (!paused) spectrum.levels = data.copyOfRange(2, 21)
                poll(id)
            }
        }, if (paused) 300L else 80L)
    }

    private fun showTime(position: Int, duration: Int) {
        fun clock(ms: Int) = String.format(Locale.ROOT, "%02d:%02d", ms / 60000, ms / 1000 % 60)
        time.text = clock(position) + "  /  " + clock(duration)
    }

    private fun seekTo(value: Int) {
        val id = generation
        worker.post {
            try { Native.seek(value) }
            catch (e: IOException) { runOnUiThread { if (id == generation) status.text = "Seek unavailable" } }
        }
    }

    private fun finishTrack(message: String) {
        generation++
        active = false
        dragging = false
        status.text = message
        play.text = "Play"
        play.isEnabled = current != null
        stop.isEnabled = false
        seek.isEnabled = false
        seek.progress = 0
        showTime(0, 0)
        spectrum.levels = FloatArray(19)
        worker.removeCallbacksAndMessages(null)
        worker.post { Native.stop() }
        audio.abandonAudioFocusRequest(focus)
    }

    override fun onStop() {
        finishTrack("Stopped")
        super.onStop()
    }

    override fun onDestroy() {
        thread.quitSafely()
        super.onDestroy()
    }
}
