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
                ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                    Native.open(app, it.fd, "flac")
                }
                check(file.delete())
                val frame = FloatArray(21)
                val deadline = SystemClock.elapsedRealtime() + 5000
                var peak = 0f
                var position = 0f
                while (Native.poll(frame)) {
                    check(SystemClock.elapsedRealtime() < deadline) { "Playback stalled" }
                    peak = maxOf(peak, frame.drop(2).max())
                    position = maxOf(position, frame[0])
                    SystemClock.sleep(25)
                }
                check(position > 0.3f && peak > 0.01f) { "No PCM signal or clock progress" }
                "PASS position=$position peak=$peak"
            } finally {
                Native.stop()
                file.delete()
            }
        }
        finish(if (result.isSuccess) Activity.RESULT_OK else Activity.RESULT_CANCELED,
            Bundle().apply { putString("playback", result.getOrElse { it.stackTraceToString() }) })
    }
}
