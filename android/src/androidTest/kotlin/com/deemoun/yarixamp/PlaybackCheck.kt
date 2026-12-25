package com.deemoun.yarixamp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.media.session.PlaybackState
import android.content.res.AssetFileDescriptor
import android.net.Uri
import android.app.Instrumentation
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import java.io.File

/** Exercise the real Android sink, JNI descriptor handoff and Rust mixer on one thread. */
class PlaybackCheck : Instrumentation() {
    private var checkMedia = false

    override fun onCreate(arguments: Bundle?) {
        checkMedia = arguments?.getString("media") == "true"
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

    // Opt in only on a disposable emulator with the local Yarix fixtures already queued.
    private fun mediaCheck() {
        val activity = startActivitySync(Intent(targetContext, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
        fun await(label: String, condition: () -> Boolean) {
            val until = SystemClock.elapsedRealtime() + 6000
            while (true) {
                var ok = false
                runOnMainSync { ok = condition() }
                if (ok) return
                check(SystemClock.elapsedRealtime() < until) { "Timed out: $label" }
                SystemClock.sleep(50)
            }
        }
        await("service binding") { activity.mediaController != null && activity.player.ready }
        val player = activity.player
        val controller = activity.mediaController!!
        val controls = controller.transportControls
        check(player.tracks.take(2).map { it.song.name } == listOf("Yarix.flac", "Yarix.mp3"))
        try {
            runOnMainSync { player.play(0) }
            await("playing") { player.frame[0] > .25f && player.frame[1] > 10f }
            controls.pause()
            await("media pause") { player.paused && controller.playbackState?.state == PlaybackState.STATE_PAUSED }
            controls.seekTo(3000)
            await("paused seek") { player.frame[0] == 3f }
            controls.play()
            await("resume") { player.frame[0] > 3.2f }
            runOnMainSync { player.focusChanged(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) }
            await("interruption") { player.paused }
            runOnMainSync { player.focusChanged(AudioManager.AUDIOFOCUS_GAIN) }
            await("focus restored") { !player.paused }
            runOnMainSync {
                player.focusChanged(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
                player.noisy.onReceive(player, Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
                player.focusChanged(AudioManager.AUDIOFOCUS_GAIN)
            }
            await("no auto-resume on speaker") { player.paused }
            controls.play()
            await("headset resume") { !player.paused }
            runOnMainSync { player.noisy.onReceive(player, Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY)) }
            await("headset disconnect") { player.paused }
            controls.play()
            await("resume before leaving") { !player.paused }
            runOnMainSync { activity.finish() }
            await("activity destroyed") { activity.isDestroyed }
            controls.seekTo((player.frame[1] * 1000).toLong() - 1200)
            await("background advance") { player.current == 1 && player.frame[0] > .2f }
            controls.skipToPrevious()
            await("previous") { player.current == 0 && player.frame[0] > .2f }
            controls.stop()
            await("service stopped") { !player.active && !player.session.isActive }
        } finally {
            runOnMainSync {
                if (player.session.isActive) player.stop()
                if (!activity.isFinishing) activity.finish()
            }
        }
    }

    override fun onStart() {
        val result = runCatching {
            if (checkMedia) mediaCheck()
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
