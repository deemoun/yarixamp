package com.deemoun.yarixamp

import android.net.Uri
import java.io.IOException

internal fun PlaybackCheck.repairCheck(activity: MainActivity, await: (String, () -> Boolean) -> Unit) {
    val service = activity.player
    val resolver = targetContext.contentResolver
    val lost = coverFixture()
    val replacement = coverFixture()
    val list = "Repair-${System.nanoTime()}"
    val original = service.snapshot()
    val first = Song(lost, "Part 1", source = "Album.flac", end = .4)
    val second = first.copy(name = "Part 2", start = .4, end = -1.0)
    val saved = Playlist(listOf(first, second, first), 1, 120)
    val file = service.library.document(replacement)
    val imports = Imported()
    val input = "lost.flac\n../escape.flac\ncontent://bad/file.mp3\nlost.flac"
    PlaylistFiles(emptyList()).read(input.toByteArray(), Song(lost, "list.m3u"), imports, true)
    check(imports.songs.size == 2 && imports.songs.distinct().single().uri.scheme == "missing")
    check(imports.invalid == 1 && imports.missing == 3)
    val candidate = file.copy(name = "Album.flac", source = "disc/Album.flac")
    val other = candidate.copy(uri = lost, source = "backup/Album.flac")
    check(folderMatches(saved.songs, listOf(candidate, other)).isEmpty())
    check(folderMatches(saved.songs, listOf(candidate)) == mapOf(lost to candidate))
    check(folderMatches(listOf(first.copy(source = candidate.source)), listOf(candidate, other))[lost] == candidate)
    check(folderMatches(listOf(first, first.copy(uri = replacement)), listOf(candidate)).isEmpty())
    val noSpace = object : java.io.File(targetContext.cacheDir.path) {
        override fun getUsableSpace() = 64L shl 20
    }
    val pipe = android.os.ParcelFileDescriptor.createPipe()
    pipe[1].close()
    val failure = runCatching {
        android.content.res.AssetFileDescriptor(pipe[0], 0, -1).withAudioFile(noSpace) {
            error("A stream copy would consume the free space reserve")
        }
    }.exceptionOrNull()
    check(failure is IOException && failure.lowSpace() && failure.fileIssue() == null)
    val denied = android.provider.DocumentsContract.buildDocumentUri(
        "com.android.externalstorage.documents", "primary:Download/YarixDenied-${System.nanoTime()}.flac")
    check(resolver.probe(denied) == FileIssue.ACCESS)
    check(IOException("write failed: ENOSPC").fileIssue() == null)
    check(android.database.sqlite.SQLiteFullException().lowSpace())
    check(SecurityException().fileIssue() == FileIssue.ACCESS)
    check(IOException("Output: lost").fileIssue() == null)
    check(resolver.delete(lost, null, null) == 1)
    try {
        val db = service.library
        db.save(list, saved)
        db.indexFolder(lost, listOf(first, second))
        db.mark(second, true)
        db.mark(second)
        val stale = Uri.parse("missing:/stale")
        check(runCatching { db.repair(linkedMapOf(lost to file, stale to file), null) }.exceptionOrNull() is PlaylistError)
        check(db.load(list).songs == saved.songs)
        check(db.playlistDocuments().single { it.uri == lost }.source == first.source)
        runOnMainSync {
            service.restore(saved, true)
            activity.repair.check()
        }
        await("missing document") { service.problems[lost] == FileIssue.MISSING }
        click("Close")
        runOnMainSync { activity.repair.check(null, "Scan complete") }
        click("Close", whenVisible = "Scan complete")
        val ids = service.tracks.map { it.id }
        runOnMainSync { activity.repair.preview(replacement, false, listOf(first)) }
        click("Cancel", whenVisible = "Apply")
        check(service.snapshot() == saved && db.load(list).songs == saved.songs)
        runOnMainSync { service.repair(mapOf(lost to file), null) }
        await("repaired queue") { service.tracks.all { it.song.uri == replacement } }
        val expected = saved.copy(songs = saved.songs.map { it.copy(uri = replacement, source = file.source) })
        check(db.load("") == expected && db.load(list) == expected.copy(resumeMs = 0))
        check(service.snapshot() == expected && service.tracks.map { it.id } == ids)
        for (shelf in listOf(Shelf.FAVORITES, Shelf.RECENT))
            check(db.matches(LibraryQuery(shelf)).any { it.uri == replacement && it.start == .4 })
        runOnMainSync { service.play(0) }
        await("repaired CUE plays") { service.active && service.frame[0] > 0f }
        runOnMainSync { service.stop() }
        checkNotNull(resolver.openOutputStream(replacement, "wt")).use { it.write("invalid audio".toByteArray()) }
        runOnMainSync { service.play(0) }
        await("damaged document") { !service.session.isActive && service.problems[replacement] == FileIssue.INVALID }
    } finally {
        runOnMainSync { service.restore(original, true) }
        service.library.remove(list)
        service.library.indexFolder(lost, emptyList())
        service.library.indexFolder(replacement, emptyList())
        service.library.writableDatabase.delete("marks", "uri IN (?,?)", arrayOf(lost.toString(), replacement.toString()))
        resolver.delete(replacement, null, null)
    }
}
