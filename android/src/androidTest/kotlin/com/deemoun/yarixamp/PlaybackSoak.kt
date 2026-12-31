package com.deemoun.yarixamp

import android.app.Instrumentation
import android.content.Intent
import android.net.TrafficStats
import android.os.Debug
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import android.util.Log
import android.view.WindowManager

/** Disposable queue only. Sample source progress independently of Android's extrapolated media clock. */
internal fun Instrumentation.playbackSoak(seconds: Int): String {
    require(seconds in 60..86400)
    val activity = startActivitySync(Intent(targetContext, MainActivity::class.java)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
    val power = activity.getSystemService(PowerManager::class.java)
    val deadline = SystemClock.elapsedRealtime() + 10000
    while (true) {
        var ready = false
        runOnMainSync { ready = activity.mediaController != null && activity.player.ready }
        if (ready) break
        check(SystemClock.elapsedRealtime() < deadline) { "Service startup timed out" }
        SystemClock.sleep(50)
    }
    val player = activity.player
    val files = setOf("Yarix.flac", "Yarix.mp3", "Yarix.wav")
    check(player.tracks.map { it.song.source.substringAfterLast('/') }.toSet() == files) { "Use the disposable Yarix queue" }
    val uid = Process.myUid()
    val tx = TrafficStats.getUidTxBytes(uid)
    val start = SystemClock.elapsedRealtime()
    val cpu = Process.getElapsedCpuTime()
    var last = start
    var longest = 0L
    var transitions = 0
    var previous = -1
    var position = 0f
    var source = 0f
    var report = 0L
    var signal = start
    var samplePending = false
    val bands = FloatArray(19)
    try {
        runOnMainSync {
            activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            player.repeat = true
            player.sync(false)
            player.play(0)
        }
        while (true) {
            SystemClock.sleep(250)
            var row = 0
            var frame = FloatArray(0)
            var visible = false
            var lastSignal = 0L
            runOnMainSync {
                row = player.current
                frame = player.frame
                visible = player.changed != null
                if (visible && frame.drop(2).any { it > .01f }) signal = SystemClock.elapsedRealtime()
                if (!visible && !samplePending && SystemClock.elapsedRealtime() - signal >= 1000) {
                    samplePending = true
                    player.visualization(bands) { ok ->
                        samplePending = false
                        if (ok && bands.any { it > .01f }) signal = SystemClock.elapsedRealtime()
                    }
                }
                lastSignal = signal
            }
            val now = SystemClock.elapsedRealtime()
            val elapsed = now - start
            if (row != previous) {
                if (previous >= 0) {
                    check(row == (previous + 1) % player.tracks.size) { "Unexpected queue order" }
                    transitions++
                }
                previous = row
                position = 0f
            }
            longest = maxOf(longest, now - last)
            check(now - last < 3000) { "Source clock stalled at ${elapsed}ms" }
            if (frame[0] > position) {
                source += frame[0] - position
                last = now
                position = frame[0]
            }
            check(now - lastSignal < 4000) { "No PCM signal at ${elapsed}ms" }
            if (elapsed >= report || elapsed >= seconds * 1000L) {
                val used = Process.getElapsedCpuTime() - cpu
                Log.i("YarixSoak", "ms=$elapsed cpuMs=$used pssKB=${Debug.getPss()} " +
                    "native=${Debug.getNativeHeapAllocatedSize()} screen=${power.isInteractive} " +
                    "visible=$visible row=$row changes=$transitions source=$source maxGapMs=$longest")
                report += 15000
            }
            if (elapsed >= seconds * 1000L) break
        }
        check(source >= seconds * .95f) { "Only $source seconds of source progress" }
        check(tx >= 0 && TrafficStats.getUidTxBytes(uid) == tx) { "Unexpected network traffic" }
        return "PASS seconds=$seconds source=$source transitions=$transitions maxGapMs=$longest"
    } finally {
        runOnMainSync {
            player.stop()
            activity.finish()
        }
    }
}
