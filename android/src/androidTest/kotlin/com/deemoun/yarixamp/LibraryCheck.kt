package com.deemoun.yarixamp

import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.os.CancellationSignal
import android.os.OperationCanceledException
import android.os.SystemClock

// Use a windowed cursor and the production merge path without touching the device catalog.
internal fun libraryCheck(app: Context): String {
    val name = "library-check-${System.nanoTime()}.db"
    val total = 50_000
    val volume = "external_primary"
    var versions = mapOf(volume to "v1", "card" to "v1")
    try {
        SQLiteDatabase.create(null).use { source ->
            source.execSQL("""CREATE TABLE tracks AS WITH RECURSIVE n(i) AS
                (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<$total)
                SELECT i,printf('file%05d.flac',i) file, printf('Song %05d',i) title,
                'Artist' artist,'Album '||((i-1)/500) album,(i-1)/500 album_id,1+(i-1)%500 track,
                'Music/' folder,CASE WHEN i=$total THEN 'card' ELSE '$volume' END volume,
                'Rock' genre,1 generation FROM n""")
            Library(app, name).use { db ->
                fun merge(cancel: Boolean = false, verify: () -> Unit = {}): Long {
                    val signal = CancellationSignal()
                    val start = SystemClock.elapsedRealtime()
                    source.rawQuery("SELECT * FROM tracks", null).use {
                        db.mergeMusic(it, versions.keys, versions,
                            emptyMap(), signal, { done, _ -> if (cancel && done >= 256) signal.cancel() }, verify)
                    }
                    return SystemClock.elapsedRealtime() - start
                }
                val first = merge()
                val saved = db.browse(LibraryQuery(), 0)
                check(saved.size == Library.PAGE + 1 && saved.last() == db.browse(LibraryQuery(), Library.PAGE).first())
                check(db.browse(LibraryQuery(), total - 1).single().title == "Song 50000")
                val album = db.browse(LibraryQuery(Shelf.ALBUMS), 0).first()
                val songs = db.selection(Shelf.ALBUMS, listOf(album))
                check(songs.size == 500 && songs.first().name == "Song 00001")
                check(db.matches(LibraryQuery(Shelf.ALBUMS, album.key, reverse = true)) == songs.reversed())
                check(db.matches(LibraryQuery(text = "Song 50000")).single().name == "Song 50000")
                check(db.matches(LibraryQuery()).size == total)
                db.mark(songs.first(), true)
                db.save("Mix", Playlist(songs.take(2), 0))
                db.writableDatabase.execSQL("CREATE TABLE writes(uri TEXT)")
                db.writableDatabase.execSQL("CREATE TRIGGER count_writes AFTER INSERT ON music BEGIN INSERT INTO writes VALUES(new.uri); END")
                fun writes() = db.readableDatabase.compileStatement("SELECT count(*) FROM writes").use { it.simpleQueryForLong() }
                val second = merge()
                check(writes() == 0L)
                source.execSQL("UPDATE tracks SET title='Changed',generation=2 WHERE i=1")
                versions = mapOf(volume to "v1")
                source.execSQL("DELETE FROM tracks WHERE i IN (2,$total)")
                check(runCatching { merge(true) }.exceptionOrNull() is OperationCanceledException)
                check(db.indexed(1)?.name == songs.first().name && writes() == 0L)
                check(runCatching { merge { throw SecurityException() } }.exceptionOrNull() is SecurityException)
                check(db.indexed(2) != null && writes() == 0L)
                merge()
                check(writes() == 1L && db.indexed(2) == null && db.indexed(total.toLong()) != null)
                check(db.browse(LibraryQuery(Shelf.FAVORITES), 0).single().title == "Changed")
                check(db.load("Mix").songs == songs.take(2))
                // Android 9 providers have neither a volume column nor generation numbers.
                repeat(2) {
                    source.rawQuery("SELECT 60000,'legacy.flac','Old','Artist','Album',1,1", null).use {
                        db.mergeMusic(it, emptySet(), emptyMap(), emptyMap(), CancellationSignal(), { _, _ -> }) {}
                    }
                }
                check(writes() == 2L && db.indexed(60000)?.name == "Old")
                return "PASS $total tracks, first ${first}ms, unchanged ${second}ms, one incremental write"
            }
        }
    } finally {
        app.deleteDatabase(name)
    }
}
