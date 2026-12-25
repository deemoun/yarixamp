package com.deemoun.yarixamp

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import java.io.File

/** Exercise the real Android sink, JNI descriptor handoff and Rust mixer on one thread. */
class PlaybackCheck : Instrumentation() {
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        val result = runCatching {
            val app = targetContext.applicationContext
            val file = File.createTempFile("test-", ".flac", app.cacheDir)
            try {
                context.assets.open("tone.flac").use { input ->
                    file.outputStream().use { input.copyTo(it) }
                }
                val bg = Native.sprite("MAIN_BG")
                check(bg[0] == 275 && bg[1] == 116 && bg.size == 275 * 116 + 2)
                val gains = FloatArray(11)
                check(Native.preset(12, gains) == "Rock" && gains.any { it != 0f })
                val ids = longArrayOf(10, 20, 30)
                Native.sync(ids, 0, false, false, 1)
                check(Native.step(0, false, 1) == 1 && Native.step(2, false, 1) == -1)
                Native.sync(ids, 2, false, true, 2)
                check(Native.step(2, false, 2) == 0)
                Native.sync(ids, 0, true, false, 3)
                val next = Native.step(0, false, 3)
                check(next in 1..2 && Native.step(next, true, 3) == 0)

                fun peak(eq: Boolean): Float {
                    Native.mix(FloatArray(14).apply {
                        this[0] = 1f
                        this[2] = if (eq) 1f else 0f
                        this[3] = -12f
                    })
                    ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                        Native.open(app, it.fd, "flac")
                    }
                    if (eq) check(file.delete())
                    val frame = FloatArray(21)
                    val deadline = SystemClock.elapsedRealtime() + 5000
                    var peak = 0f
                    var position = 0f
                    while (Native.poll(frame)) {
                        check(SystemClock.elapsedRealtime() < deadline) { "Playback stalled" }
                        if (frame[0] > .15f) peak = maxOf(peak, frame.drop(2).max())
                        position = maxOf(position, frame[0])
                        SystemClock.sleep(25)
                    }
                    check(position > 0.3f && peak > 0.01f) { "No PCM signal or clock progress" }
                    return peak
                }
                val flat = peak(false)
                val reduced = peak(true)
                check(reduced < flat) { "EQ preamp had no effect: $flat -> $reduced" }
                "PASS bypass=$flat preamp=$reduced"
            } finally {
                Native.stop()
                file.delete()
            }
        }
        finish(if (result.isSuccess) Activity.RESULT_OK else Activity.RESULT_CANCELED,
            Bundle().apply { putString("playback", result.getOrElse { it.stackTraceToString() }) })
    }
}
