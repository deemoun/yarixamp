package com.deemoun.yarixamp

import android.content.Context
import android.net.Uri
import android.widget.ListView
import java.io.File

internal fun PlaybackCheck.sessionCheck(activity: MainActivity, await: (String, () -> Boolean) -> Unit) {
    val app = targetContext.applicationContext
    val name = "session-test-${System.nanoTime()}"
    val copy = SessionFile(app, name)
    val song = Song(Uri.parse("content://fixture/1"), "Тест\n01", source = "Album.flac", start = 1.5, end = 3.5)
    val songs = List(501) { if (it == 1) Song(Uri.parse("missing:/track"), "Missing.ape") else song }
    val list = Playlist(songs, 202, 700)
    try {
        copy.write(list, "request")
        check(copy.read("wrong") == null && copy.read("request") == list)
        val interrupted = android.util.AtomicFile(File(app.noBackupFilesDir, name))
        interrupted.failWrite(interrupted.startWrite().also { it.write(0) })
        check(copy.read("request") == list)
        File(app.noBackupFilesDir, name).writeText("request\n2 0 0\n")
        check(runCatching { copy.read("request") }.isFailure)
        copy.clear()
        check(copy.read() == null)
    } finally {
        copy.clear()
    }
    repeat(22) { app.record(Incident.AUDIO) }
    check(app.incidents().lines().size == 20)
    app.clearIncidents()
    check(app.incidents().isEmpty())

    fun recreate(old: MainActivity): MainActivity {
        val monitor = addMonitor(MainActivity::class.java.name, null, false)
        try {
            runOnMainSync { old.recreate() }
            val fresh = waitForMonitorWithTimeout(monitor, 10000) as MainActivity
            await("recreated player") { fresh !== old && fresh.mediaController != null && fresh.player.ready }
            return fresh
        } finally {
            removeMonitor(monitor)
        }
    }
    val player = activity.player
    val original = player.snapshot()
    val screen = app.getSharedPreferences("screen", Context.MODE_PRIVATE)
    runOnMainSync {
        player.restore(list, true)
        activity.findViewById<ListView>(R.id.tracks).setSelection(80)
        activity.openPlayer(true)
    }
    waitForIdleSync()
    val fresh = recreate(activity)
    await("queue restored") {
        screen.getBoolean("queue", false) && !fresh.player.active &&
            fresh.findViewById<ListView>(R.id.tracks).firstVisiblePosition == 80
    }
    runOnMainSync {
        fresh.player.restore(original, true)
        fresh.finish()
    }
    await("session finished") { fresh.isDestroyed }
}
