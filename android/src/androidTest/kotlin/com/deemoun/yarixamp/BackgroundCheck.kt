package com.deemoun.yarixamp

import android.app.Instrumentation
import android.content.ContentValues
import android.content.Intent
import android.media.AudioManager
import android.net.Uri
import android.os.Debug
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import android.provider.MediaStore
import android.util.Log
import java.io.File

internal fun Instrumentation.backgroundCheck(
    activity: MainActivity, switches: Int, await: (String, () -> Boolean) -> Unit
) {
    require(switches in 4..1000)
    val player = activity.player
    val saved = player.snapshot()
    check(saved.songs.map { it.source.substringAfterLast('/') } == listOf("Yarix.flac", "Yarix.mp3")) {
        "Use only the disposable FLAC/MP3 queue"
    }
    val resolver = targetContext.contentResolver
    val fixtures = mutableListOf<Uri>()
    val wake = PlaybackService::class.java.getDeclaredField("wake\$delegate").apply { isAccessible = true }
        .get(player) as Lazy<*>
    fun held() = (wake.value as PowerManager.WakeLock).isHeld
    fun checkReleased() {
        val worker = PlaybackService::class.java.getDeclaredField("worker").apply { isAccessible = true }
            .get(player) as android.os.Handler
        val released = java.util.concurrent.FutureTask { !Native.visualization(FloatArray(19)) }
        check(worker.post(released) && released.get(2, java.util.concurrent.TimeUnit.SECONDS))
    }
    fun sample(visible: Boolean) {
        val start = SystemClock.elapsedRealtime()
        val cpu = Process.getElapsedCpuTime()
        val initial = player.frame[0]
        var last = start
        var position = initial
        var updates = 0
        var gap = 0L
        while (SystemClock.elapsedRealtime() - start < 6500) {
            SystemClock.sleep(40)
            runOnMainSync {
                check(held() && player.active && !player.paused)
                val frame = player.frame
                if (frame[0] > position) {
                    if (!visible) check(frame.drop(2).all { it == 0f })
                    val now = SystemClock.elapsedRealtime()
                    gap = maxOf(gap, now - last)
                    last = now
                    position = frame[0]
                    updates++
                }
            }
        }
        Log.i("YarixBackground", "visible=$visible updates=$updates maxGapMs=$gap source=${position - initial} cpuMs=${Process.getElapsedCpuTime() - cpu}")
        check(position - initial > 5 && gap < 2500 && updates in (if (visible) 20..100 else 5..12))
    }
    try {
        val songs = listOf("tone.ape", "tone.aac").map { name ->
            val uri = checkNotNull(resolver.insert(MediaStore.Files.getContentUri("external"), ContentValues().apply {
                put("_display_name", "Yarix-${System.nanoTime()}-$name")
                put("is_pending", 1)
            }))
            fixtures.add(uri)
            checkNotNull(resolver.openOutputStream(uri)).use { output -> context.assets.open(name).use { it.copyTo(output) } }
            Song(uri, name)
        }
        runOnMainSync { player.append(songs, false) }
        var files = 0
        var threads = 0
        repeat(switches) { i ->
            val row = i % 4
            runOnMainSync { player.play(row) }
            await("switch $i") { player.active && player.current == row && player.frame[0] > 0f }
            if ((i + 1) % 50 == 0 || i + 1 == switches) {
                runOnMainSync { player.stop() }
                SystemClock.sleep(700)
                System.gc()
                SystemClock.sleep(300)
                val fd = checkNotNull(File("/proc/self/fd").list()).size
                val tasks = checkNotNull(File("/proc/self/task").list()).size
                Log.i("YarixBackground", "switches=${i+1} fd=$fd threads=$tasks pssKB=${Debug.getPss()} native=${Debug.getNativeHeapAllocatedSize()}")
                if (files == 0) {
                    files = fd
                    threads = tasks
                }
                check(fd <= files + 12 && tasks <= threads + 12 && !held())
            }
        }
        runOnMainSync { player.play(0) }
        await("foreground playback") { player.frame[0] > .3f && player.frame.drop(2).any { it > .01f } }
        sample(true)
        runOnMainSync { activity.moveTaskToBack(true) }
        await("hidden playback") { player.changed == null && player.frame.drop(2).all { it == 0f } }
        sample(false)
        runOnMainSync { player.togglePause() }
        check(!held())
        SystemClock.sleep(5500)
        checkReleased()
        runOnMainSync {
            check(player.paused && player.session.isActive)
            player.seekTo(18000)
        }
        await("paused seek") { player.paused && player.resumeMs == 18000 }
        runOnMainSync { player.resume() }
        await("resume") { held() && player.frame[0] in 18.01f..21f }
        runOnMainSync { player.focusChanged(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) }
        SystemClock.sleep(5500)
        checkReleased()
        runOnMainSync {
            player.noisy.onReceive(player, Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
            player.focusChanged(AudioManager.AUDIOFOCUS_GAIN)
            check(player.paused && !held())
            player.stop()
        }
        check(!held() && !player.session.isActive)
        checkReleased()
    } finally {
        runOnMainSync {
            player.restore(saved, true)
            activity.finish()
        }
        fixtures.forEach { resolver.delete(it, null, null) }
    }
}
