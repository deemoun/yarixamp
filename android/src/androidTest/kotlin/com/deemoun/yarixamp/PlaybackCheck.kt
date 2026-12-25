package com.deemoun.yarixamp

import android.app.Activity
import android.content.Context
import android.content.res.AssetFileDescriptor
import android.net.Uri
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

    private fun persistence(app: Context, file: File) {
        val database = "test-${file.name}.db"
        val a = Song(Uri.parse("content://fixture/1"), "Кино.flac")
        val b = Song(Uri.parse("content://fixture/2"), "Song.mp3")
        val saved = Playlist(listOf(a, b, a), 2)
        try {
            Library(app, database).use { db ->
                db.save("", saved)
                db.save("Mix", saved)
                db.select(1)
                check(runCatching {
                    db.save("Mix", Playlist(listOf(b, Song(Uri.EMPTY, "bad")), 0))
                }.isFailure)
            }
            Library(app, database).use { db ->
                check(db.names() == listOf("Mix") && db.load("Mix") == saved)
                check(db.load("") == saved.copy(selected = 1))
                db.save("", Playlist(emptyList(), 0))
                check(db.load("").songs.isEmpty() && db.load("Mix") == saved)
                db.remove("Mix")
                check(db.names().isEmpty())
            }
        } finally {
            app.deleteDatabase(database)
        }

        val fd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
        AssetFileDescriptor(fd, 1, 3).withAudioFile(app.cacheDir) {
            check(it.statSize == 3L)
            check(ParcelFileDescriptor.AutoCloseInputStream(it).readBytes().decodeToString() == "LaC")
        }
        val pipe = ParcelFileDescriptor.createPipe()
        ParcelFileDescriptor.AutoCloseOutputStream(pipe[1]).use { it.write(byteArrayOf(1,2,3)) }
        AssetFileDescriptor(pipe[0], 0, -1).withAudioFile(app.cacheDir) {
            check(it.statSize == 3L)
        }
    }

    override fun onStart() {
        val result = runCatching {
            val app = targetContext.applicationContext
            val file = File.createTempFile("test-", ".flac", app.cacheDir)
            try {
                context.assets.open("tone.flac").use { input ->
                    file.outputStream().use { input.copyTo(it) }
                }
                persistence(app, file)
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
