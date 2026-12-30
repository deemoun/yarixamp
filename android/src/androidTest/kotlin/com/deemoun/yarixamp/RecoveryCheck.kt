package com.deemoun.yarixamp

import android.app.Instrumentation
import android.media.AudioManager
import android.os.Build

internal fun Instrumentation.recoveryCheck(activity: MainActivity, await: (String, () -> Boolean) -> Unit) {
    val player = activity.player
    val prefs = player.preferences
    val controls = activity.mediaController!!.transportControls
    val skip = prefs.getBoolean("skipUnreadable", false)
    val resume = prefs.getBoolean("resume", true)
    val saved = player.snapshot()
    try {
        runOnMainSync {
            prefs.edit().putBoolean("resume", true).apply()
            player.play(0)
        }
        await("recovery source") { player.frame[0] > .25f }
        runOnMainSync {
            val position = (player.frame[0] * 1000).toInt()
            player.onTaskRemoved(activity.intent)
            check(!player.active && !player.session.isActive && player.resumeMs == position)
            player.focusChanged(AudioManager.AUDIOFOCUS_GAIN)
            check(!player.session.isActive)
            player.play(0, player.resumeMs)
        }
        await("resume after task removal") { player.frame[0] > .5f }
        runOnMainSync { player.focusChanged(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) }
        await("duck pauses") { player.paused }
        controls.pause()
        // A quiet UI queue does not mean the media session has received Pause over Binder.
        controls.seekTo(900)
        await("manual pause and seek delivered") { player.paused && player.frame[0] == .9f }
        runOnMainSync { player.focusChanged(AudioManager.AUDIOFOCUS_GAIN) }
        check(player.paused) { "Manual pause must cancel focus resume" }
        controls.play()
        await("resume after duck") { !player.paused && player.frame[0] > .5f }
        runOnMainSync {
            player.focusChanged(AudioManager.AUDIOFOCUS_LOSS)
            player.focusChanged(AudioManager.AUDIOFOCUS_GAIN)
            check(player.paused)
        }
        controls.play()
        await("output failure checkpoint") { !player.paused && player.frame[0] > 1f }
        // Freeze only the native clock, as with a disconnected stream that sends no error.
        val worker = PlaybackService::class.java.getDeclaredField("worker").apply { isAccessible = true }
            .get(player) as android.os.Handler
        worker.post { Native.pause(true) }
        await("stalled output releases the stream") { player.paused && player.resumeMs >= 1000 }
        val stalled = player.resumeMs
        controls.play()
        await("fresh output resumes the same track") {
            player.current == 0 && player.active && !player.paused && player.frame[0] * 1000 > stalled + 200
        }
        runOnMainSync {
            val position = (player.frame[0] * 1000).toInt()
            player.stop("Simulated output loss")
            check(player.resumeMs == position)
            prefs.edit().putBoolean("resume", false).apply()
            player.checkpoint(0)
            player.play(0)
        }
        await("resume disabled") { player.frame[0] > .25f }
        runOnMainSync {
            player.noisy.onReceive(player, android.content.Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
            check(player.paused && player.resumeMs == 0)
            player.resume()
            check(player.resumeMs == 0)
        }
        await("route restart without persistence") { player.active && player.frame[0] > .5f }
        runOnMainSync {
            player.checkpoint()
            check(player.resumeMs == 0)
            player.stop()
        }

        if (Build.VERSION.SDK_INT < 29) return
        val resolver = targetContext.contentResolver
        val missing = coverFixture()
        check(resolver.delete(missing, null, null) == 1)
        val corrupt = coverFixture()
        try {
            // A one-second FLAC advertises a longer stream, as with a short provider read.
            val short = context.assets.open("tone.flac").use { it.readBytes() }
            java.nio.ByteBuffer.wrap(short).putInt(22, 80000)
            checkNotNull(resolver.openOutputStream(corrupt, "wt")).use { it.write(short) }
            runOnMainSync {
                prefs.edit().putBoolean("resume", true).apply()
                player.restore(Playlist(listOf(Song(corrupt, "Short.flac")) + saved.songs, 0))
                player.play(0)
            }
            await("short FLAC starts") { player.frame[0] > .1f }
            await("short FLAC keeps its position without advancing or looping") {
                !player.session.isActive && player.current == 0 && player.resumeMs in 900..1100
            }
            // The decoder already buffered the short stream. Restore data at the same URI.
            runOnMainSync { player.play(0) }
            await("short FLAC buffered") { player.frame[0] > .1f }
            checkNotNull(resolver.openInputStream(saved.songs.first().uri)).use { input ->
                checkNotNull(resolver.openOutputStream(corrupt, "wt")).use { input.copyTo(it) }
            }
            await("same FLAC resumes past the short read") {
                player.current == 0 && player.frame[0] > 1.2f && player.frame[1] > 10f
            }
            runOnMainSync { player.stop() }
            checkNotNull(resolver.openOutputStream(corrupt, "wt")).use { it.write("invalid audio".toByteArray()) }
            val first = Song(missing, "Missing.flac")
            val second = Song(corrupt, "Broken.flac")
            runOnMainSync {
                prefs.edit().putBoolean("resume", true).putBoolean("skipUnreadable", true).apply()
                player.restore(Playlist(listOf(first, second) + saved.songs, 0))
                player.play(0, 3200)
            }
            await("missing file preserves position") { !player.session.isActive && player.resumeMs == 3200 }
            runOnMainSync {
                check(player.current == 0)
                player.play(0, automatic = true)
            }
            await("skip two unreadable rows") { player.current == 2 && player.frame[0] > .15f }
            runOnMainSync {
                check(player.tracks.size == saved.songs.size + 2)
                player.stop()
                player.restore(Playlist(listOf(first, second), 0))
                player.repeat = true
                player.sync(false)
                player.play(0, automatic = true)
            }
            await("unreadable queue stops under repeat") { !player.session.isActive }
            runOnMainSync {
                player.cycleRepeat()
                check(player.repeatOne)
                player.play(1, automatic = true)
            }
            await("bad Repeat One stops") { !player.session.isActive && player.current == 1 }
            runOnMainSync {
                player.repeat = false
                prefs.edit().putBoolean("skipUnreadable", false).apply()
                player.restore(Playlist(listOf(first) + saved.songs, 0))
                player.play(0, automatic = true)
            }
            await("skip disabled") { !player.session.isActive && player.current == 0 }
        } finally {
            resolver.delete(corrupt, null, null)
        }
    } finally {
        runOnMainSync {
            player.stop()
            player.repeat = false
            prefs.edit().putBoolean("skipUnreadable", skip).putBoolean("resume", resume).apply()
            player.restore(saved, true)
        }
    }
}
