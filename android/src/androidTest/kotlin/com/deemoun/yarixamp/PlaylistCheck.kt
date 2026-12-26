package com.deemoun.yarixamp

import android.content.Context
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import java.io.File

internal fun playlistCheck(app: Context, file: File) {
    val album = Song(Uri.parse("content://fixture/42"), "Кино & тест.flac")
    val files = PlaylistFiles(listOf(album))
    val sheet = """
        PERFORMER "Кино"
        FILE "Кино & тест.flac" WAVE
          TRACK 01 AUDIO
            TITLE "Первая"
            INDEX 01 00:00:00
          TRACK 02 AUDIO
            TITLE "Вторая"
            INDEX 01 00:00:30
    """.trimIndent()
    val list = album.copy(name = "album.cue", source = "album.cue")
    val result = Imported()
    files.read(sheet.toByteArray(charset("windows-1251")), list, result)
    val songs = result.songs
    check(songs.size == 2 && songs[0].name == "Первая" && songs[1].details == "Кино") { songs.toString() }
    check(songs[0].end == .4 && songs[1].start == .4 && songs[1].extension == "flac")
    for (format in playlistFormats) {
        val imported = Imported()
        files.read(exportQueue(songs, format), list.copy(source = "list.$format"), imported)
        check(imported.songs == songs.map { if (format == "cue") it else it.copy(details = "") }) { "$format: ${imported.songs}" }
    }
    val bad = Imported()
    files.read("https://example.invalid/track.flac\n../Кино & тест.flac\ncontent://fixture/42\ntrack.ape".toByteArray(),
        list.copy(source = "bad.m3u"), bad)
    check(bad.songs.isEmpty() && bad.invalid == 2 && bad.missing == 2)
    val multi = Imported()
    val second = album.copy(uri = Uri.parse("content://fixture/43"), source = "cd2/song.wav", name = "song.wav")
    PlaylistFiles(listOf(album, second)).read("""
        FILE "../Кино & тест.flac" WAVE
        TRACK 01 AUDIO
        INDEX 01 00:00:00
        FILE "..\cd2\song.wav" WAVE
        TRACK 02 AUDIO
        INDEX 01 00:00:00
    """.trimIndent().toByteArray(), list.copy(source = "sheets/test.cue"), multi)
    check(multi.songs.map { it.uri } == listOf(album.uri, second.uri))
    check(multi.songs.all { it.end < 0 })
    check(runCatching { exportQueue(songs.take(1), "cue") }.exceptionOrNull() is PlaylistError)
    val dbName = "cue-${file.name}.db"
    try {
        app.openOrCreateDatabase(dbName, Context.MODE_PRIVATE, null).use {
            it.execSQL("CREATE TABLE lists(name TEXT PRIMARY KEY,selected INTEGER,resume_ms INTEGER)")
            it.execSQL("CREATE TABLE music(uri TEXT PRIMARY KEY,name TEXT,details TEXT,search TEXT)")
            it.execSQL("CREATE TABLE entries(list TEXT,position INTEGER,uri TEXT,name TEXT,PRIMARY KEY(list,position))")
            it.execSQL("INSERT INTO lists VALUES('',0,123)")
            it.execSQL("INSERT INTO entries VALUES('',0,?,?)", arrayOf(album.uri.toString(), album.name))
            it.version = 2
        }
        Library(app, dbName).use {
            check(it.load("") == Playlist(listOf(album), 0, 123))
            it.save("", Playlist(songs, 1, 100))
            it.indexFolder(album.uri, songs)
        }
        Library(app, dbName).use {
            check(it.load("") == Playlist(songs, 1, 100))
            val match = it.search("втор", 0).single()
            check(it.indexed(match.folderId!!) == match && match.start == .4)
        }
    } finally { app.deleteDatabase(dbName) }

    checkSegments(app, file, songs)
}

internal fun checkApe(app: Context, file: File, length: Float) {
    val album = Song(Uri.parse("content://fixture/ape"), "Album.APE")
    // On sh3 the first segment crosses a compressed frame boundary at 6.687 s.
    val cue = """
        FILE "album.ape" WAVE
        TRACK 01 AUDIO
        INDEX 01 ${if (length > 7f) "00:06:45" else "00:00:00"}
        TRACK 02 AUDIO
        INDEX 01 ${if (length > 7f) "00:07:00" else "00:00:30"}
    """.trimIndent()
    val imported = Imported()
    PlaylistFiles(listOf(album)).read(cue.toByteArray(), Song(album.uri, "album.cue"), imported)
    check(imported.songs.map { it.extension } == listOf("ape", "ape"))
    checkSegments(app, file, imported.songs, length)
}

private fun checkSegments(app: Context, file: File, songs: List<Song>, length: Float = 1f) {
    val first = songs.first()
    val second = songs.last()
    val samples = FloatArray(21)
    fun descriptor() = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    Native.sync(longArrayOf(101,102), 0, false, false, 1)
    descriptor().use { Native.open(app, it.fd, first.extension, 0, 0, first.start, first.end) }
    check(Native.peek(0) == 1)
    descriptor().use { check(Native.preload(1, it.fd, second.extension, 0, 0, second.start, second.end)) }
    val deadline = SystemClock.elapsedRealtime() + 3000
    while (true) {
        val row = Native.tick(samples)
        if (row == 1) break
        check(row == -1 && samples[1] == .4f && SystemClock.elapsedRealtime() < deadline)
        SystemClock.sleep(10)
    }
    check(kotlin.math.abs(samples[1] - (length - second.start.toFloat())) < .001f && samples[0] < .2f)
    Native.stop()
    descriptor().use { Native.open(app, it.fd, first.extension, 120, 0, second.start, second.end) }
    Native.tick(samples)
    check(samples[0] >= .12f)
    Native.seek(300)
    SystemClock.sleep(45)
    check(Native.tick(samples) == -1 && samples[0] >= .3f)
    Native.stop()
}

// External samples are staged in a disposable debug profile, never packaged.
internal fun checkExternalApe(app: Context) {
    val old = File(app.cacheDir, "legacy.ape")
    val error = runCatching {
        ParcelFileDescriptor.open(old, ParcelFileDescriptor.MODE_READ_ONLY).use {
            Native.open(app, it.fd, "ape")
        }
    }.exceptionOrNull()
    check(error is java.io.IOException && error.message?.contains("3.93") == true) { "Expected legacy APE rejection, got $error" }
    val album = File(app.cacheDir, "sh3.ape")
    checkApe(app, album, 15.665374f)
    for (name in listOf("sh3.ape", "sine-24bit-mono-mac1326-c5000.ape", "sine-24bit-mac1326-c5000.ape")) {
        val file = File(app.cacheDir, name)
        ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
            Native.open(app, it.fd, "ape")
        }
        val frame = FloatArray(21)
        val deadline = SystemClock.elapsedRealtime() + 24000
        var peak = 0f
        var position = 0f
        var duration = 0f
        while (Native.tick(frame) != -2) {
            check(SystemClock.elapsedRealtime() < deadline) { "APE timeout: $name" }
            position = maxOf(position, frame[0])
            duration = frame[1]
            peak = maxOf(peak, frame.drop(2).max())
            SystemClock.sleep(10)
        }
        android.util.Log.i("YarixAudio", "$name position=$position duration=$duration peak=$peak")
        check(duration > 0 && position > duration - .15f && peak > .001f) { "APE failed: $name" }
        Native.stop()
    }
}
