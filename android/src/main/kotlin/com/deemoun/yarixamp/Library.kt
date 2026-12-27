package com.deemoun.yarixamp

import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.res.AssetFileDescriptor
import android.os.ParcelFileDescriptor
import android.system.Os
import android.system.OsConstants
import android.system.StructPollfd
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import android.net.Uri
import android.provider.DocumentsContract as Docs
import android.provider.MediaStore
import android.provider.OpenableColumns
import java.io.IOException
import java.io.File
import java.io.RandomAccessFile

internal data class Song(val uri: Uri, val name: String, val details: String = "",
    val source: String = name, val start: Double = 0.0, val end: Double = -1.0,
    val folderId: Long? = null) {
    val extension get() = source.substringAfterLast('.', "").lowercase()
    val segment get() = start > 0 || end >= 0

    override fun toString() = if (details.isBlank()) name else "$name\n$details"
}

internal data class Playlist(val songs: List<Song>, val selected: Int, val resumeMs: Int = 0)

// The empty list name is reserved for the last working queue.
internal class Library(private val app: Context, database: String = "music.db") :
    SQLiteOpenHelper(app, database, null, 3) {
    companion object { const val PAGE = 200 }
    private val resolver = app.contentResolver

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL("CREATE TABLE music(uri TEXT PRIMARY KEY, name TEXT, details TEXT, search TEXT)")
        db.execSQL("CREATE TABLE lists(name TEXT PRIMARY KEY, selected INTEGER, resume_ms INTEGER NOT NULL DEFAULT 0)")
        db.execSQL("""CREATE TABLE entries(list TEXT, position INTEGER, uri TEXT, name TEXT,
            PRIMARY KEY(list, position))""")
        onUpgrade(db, 2, 3)
    }

    override fun onUpgrade(db: SQLiteDatabase, old: Int, new: Int) {
        if (old < 2) db.execSQL("ALTER TABLE lists ADD COLUMN resume_ms INTEGER NOT NULL DEFAULT 0")
        if (old < 3) {
            db.execSQL("ALTER TABLE entries ADD COLUMN source TEXT")
            db.execSQL("ALTER TABLE entries ADD COLUMN begin REAL NOT NULL DEFAULT 0")
            db.execSQL("ALTER TABLE entries ADD COLUMN finish REAL NOT NULL DEFAULT -1")
            db.execSQL("ALTER TABLE entries ADD COLUMN details TEXT NOT NULL DEFAULT ''")
            db.execSQL("""CREATE TABLE folder_music(id INTEGER PRIMARY KEY AUTOINCREMENT, tree TEXT,
                uri TEXT,name TEXT,details TEXT,source TEXT,begin REAL,finish REAL,search TEXT)""")
        }
    }

    private fun <T> transaction(block: SQLiteDatabase.() -> T): T {
        val db = writableDatabase
        db.beginTransaction()
        try {
            val result = db.block()
            db.setTransactionSuccessful()
            return result
        } finally {
            db.endTransaction()
        }
    }

    fun scan(): Int {
        val audio = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
        val columns = arrayOf("_id", "_display_name", "title", "artist", "album")
        val cursor = resolver.query(audio, columns, "is_music != 0", null, null)
            ?: throw IOException("MediaStore unavailable")
        return cursor.use { rows ->
            transaction {
                delete("music", null, null)
                compileStatement("INSERT INTO music VALUES(?,?,?,?)").use { insert ->
                    while (rows.moveToNext()) {
                        val uri = ContentUris.withAppendedId(audio, rows.getLong(0))
                        val name = rows.getString(1) ?: rows.getString(2) ?: "Audio"
                        val details = (2..4).mapNotNull { rows.getString(it) }
                            .filter { it.isNotBlank() && it != MediaStore.UNKNOWN_STRING && it != name.substringBeforeLast('.') }
                            .joinToString(" · ")
                        insert.bindString(1, uri.toString())
                        insert.bindString(2, name)
                        insert.bindString(3, details)
                        insert.bindString(4, "$name $details".lowercase())
                        insert.executeInsert()
                    }
                }
                rows.count
            }
        }
    }

    fun indexFolder(tree: Uri, songs: List<Song>) = transaction {
        delete("folder_music", "tree=?", arrayOf(tree.toString()))
        compileStatement("INSERT INTO folder_music VALUES(NULL,?,?,?,?,?,?,?,?)").use { insert ->
            insert.bindString(1, tree.toString())
            for (song in songs) {
                insert.bindString(2, song.uri.toString())
                insert.bindString(3, song.name)
                insert.bindString(4, song.details)
                insert.bindString(5, song.source)
                insert.bindDouble(6, song.start)
                insert.bindDouble(7, song.end)
                insert.bindString(8, "${song.name} ${song.details} ${song.source}".lowercase())
                insert.executeInsert()
            }
        }
    }.also {
        if (songs.isEmpty()) releaseUnused(setOf(tree.toString()))
    }

    private fun android.database.Cursor.song() = Song(Uri.parse(getString(0)), getString(1),
        getString(2), getString(3), getDouble(4), getDouble(5), if (isNull(6)) null else getLong(6))

    fun search(query: String, offset: Int): List<Song> = readableDatabase.rawQuery(
        """SELECT * FROM (
           SELECT uri,name,details,name AS source,0 AS begin,-1 AS finish,NULL AS folder_id,search,search AS sort_key FROM music
           UNION ALL SELECT uri,name,details,source,begin,finish,-id,search,
               CASE WHEN begin>0 OR finish>=0 THEN lower(source) ELSE search END FROM folder_music
           ) WHERE instr(search,?) > 0 ORDER BY sort_key,uri,begin LIMIT ${PAGE + 1} OFFSET ?""", arrayOf(query.trim().lowercase(), offset.toString())
    ).use { rows ->
        buildList {
            while (rows.moveToNext()) add(rows.song())
        }
    }

    fun indexed(id: Long): Song? {
        if (id < 0) return readableDatabase.rawQuery(
            "SELECT uri,name,details,source,begin,finish,-id FROM folder_music WHERE id=?",
            arrayOf((-id).toString())).use { if (it.moveToFirst()) it.song() else null }
        val uri = ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, id)
        return readableDatabase.rawQuery("SELECT name,details FROM music WHERE uri=?", arrayOf(uri.toString())).use {
            if (it.moveToFirst()) Song(uri, it.getString(0), it.getString(1)) else null
        }
    }

    fun names(): List<String> = readableDatabase.rawQuery(
        "SELECT name FROM lists WHERE name != '' ORDER BY name COLLATE NOCASE", null
    ).use { rows -> buildList { while (rows.moveToNext()) add(rows.getString(0)) } }

    fun load(name: String): Playlist {
        val db = readableDatabase
        val (selected, resume) = db.rawQuery("SELECT selected,resume_ms FROM lists WHERE name=?", arrayOf(name)).use {
            if (it.moveToFirst()) it.getInt(0) to it.getInt(1) else 0 to 0
        }
        val songs = db.rawQuery("SELECT uri,name,details,coalesce(source,name),begin,finish,NULL FROM entries WHERE list=? ORDER BY position", arrayOf(name)).use {
            buildList {
                while (it.moveToNext()) add(it.song())
            }
        }
        return Playlist(songs, selected.coerceIn(0, songs.lastIndex.coerceAtLeast(0)),
            if (name.isEmpty() && selected in songs.indices) resume.coerceAtLeast(0) else 0)
    }

    private fun SQLiteDatabase.documents(name: String): Set<String> =
        rawQuery("SELECT DISTINCT uri FROM entries WHERE list=?", arrayOf(name)).use {
            buildSet { while (it.moveToNext()) add(it.getString(0)) }
        }

    fun save(name: String, playlist: Playlist) {
        val previous = transaction {
            val old = documents(name)
            execSQL("INSERT OR REPLACE INTO lists VALUES(?,?,?)", arrayOf<Any>(
                name, playlist.selected, if (name.isEmpty()) playlist.resumeMs else 0))
            delete("entries", "list=?", arrayOf(name))
            compileStatement("INSERT INTO entries VALUES(?,?,?,?,?,?,?,?)").use { insert ->
                insert.bindString(1, name)
                playlist.songs.forEachIndexed { index, song ->
                    require(song.uri.scheme == "content")
                    insert.bindLong(2, index.toLong())
                    insert.bindString(3, song.uri.toString())
                    insert.bindString(4, song.name)
                    insert.bindString(5, song.source)
                    insert.bindDouble(6, song.start)
                    insert.bindDouble(7, song.end)
                    insert.bindString(8, song.details)
                    insert.executeInsert()
                }
            }
            old
        }
        releaseUnused(previous)
    }

    fun select(index: Int, resumeMs: Int = 0) {
        writableDatabase.execSQL("UPDATE lists SET selected=?,resume_ms=? WHERE name=''", arrayOf(index, resumeMs))
    }

    fun remove(name: String) {
        require(name.isNotBlank())
        val previous = transaction {
            val old = documents(name)
            delete("entries", "list=?", arrayOf(name))
            delete("lists", "name=?", arrayOf(name))
            old
        }
        releaseUnused(previous)
    }

    private fun grantKey(document: String): String {
        val uri = Uri.parse(document)
        return if (Docs.isTreeUri(uri)) Docs.buildTreeDocumentUri(uri.authority!!, Docs.getTreeDocumentId(uri)).toString()
        else document
    }

    private fun releaseUnused(previous: Set<String>) {
        if (previous.isEmpty()) return
        val grants = resolver.persistedUriPermissions
        if (grants.isEmpty()) return
        val old = previous.mapTo(mutableSetOf(), ::grantKey)
        val used = readableDatabase.rawQuery("SELECT uri FROM entries UNION SELECT tree FROM folder_music", null).use {
            buildSet { while (it.moveToNext()) add(grantKey(it.getString(0))) }
        }
        for (grant in grants) {
            if (grant.uri.toString() in old && grant.uri.toString() !in used) {
                try {
                    resolver.releasePersistableUriPermission(grant.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                } catch (_: SecurityException) { /* Already revoked. */ }
            }
        }
    }

    fun document(uri: Uri): Song {
        require(uri.scheme == "content")
        val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "Audio"
        return Song(uri, name)
    }
}

// dup shares the seek cursor with the playing deck. Reopen the private copy for each track.
internal class AlbumCopy : AutoCloseable {
    private var uri: Uri? = null
    private var copy: ParcelFileDescriptor? = null

    @Synchronized fun open(key: Uri, length: Long): ParcelFileDescriptor? {
        val fd = copy ?: return null
        if (uri != key || (length >= 0 && length != fd.statSize)) return null
        return try {
            ParcelFileDescriptor.open(File("/proc/self/fd/${fd.fd}"), ParcelFileDescriptor.MODE_READ_ONLY)
        } catch (_: IOException) { null }
    }

    @Synchronized fun remember(key: Uri, fd: ParcelFileDescriptor) {
        close()
        copy = ParcelFileDescriptor.dup(fd.fileDescriptor)
        uri = key
    }

    @Synchronized override fun close() {
        copy?.close()
        copy = null
        uri = null
    }
}

// A provider may return a pipe or a slice of a larger file. Never hand its backing file to Rust.
internal inline fun AssetFileDescriptor.withAudioFile(
    cacheDir: File, cancelled: () -> Boolean = { false },
    album: AlbumCopy? = null, song: Song? = null, useFile: (ParcelFileDescriptor) -> Unit
) {
    use {
        val fd = it.parcelFileDescriptor
        if (it.startOffset == 0L && fd.statSize > 0 &&
            (it.declaredLength < 0 || it.declaredLength == fd.statSize)) {
            useFile(fd)
            return
        }
        val key = song?.takeIf { track -> track.segment }?.uri
        val length = it.declaredLength
        if (key != null) album?.open(key, length)?.use { cached ->
            useFile(cached)
            return
        }
        // Only use free space. Allocating reclaimable bytes can evict other apps' caches.
        @Suppress("UsableSpace")
        val available = cacheDir.usableSpace - (64L shl 20)
        val limit = minOf(if (key != null) 2L shl 30 else 256L shl 20, available)
        if (limit <= 0 || length > limit) throw IOException("Audio stream too large")
        val temp = File.createTempFile("audio-", ".tmp", cacheDir)
        try {
            RandomAccessFile(temp, "rw").use { copy ->
                check(temp.delete())
                val poll = arrayOf(StructPollfd().apply {
                    this.fd = fd.fileDescriptor
                    events = OsConstants.POLLIN.toShort()
                })
                val input = it.createInputStream()
                val buffer = ByteArray(65536)
                var idle = 0
                while (true) {
                    if (cancelled()) throw IOException("Cancelled")
                    if (Os.poll(poll, 250) == 0) {
                        if (++idle >= 40) throw IOException("Audio stream timed out")
                        continue
                    }
                    idle = 0
                    val size = input.read(buffer)
                    if (size < 0) break
                    if (copy.filePointer + size > limit) throw IOException("Audio stream too large")
                    copy.write(buffer, 0, size)
                }
                fd.checkError()
                if (length >= 0 && copy.length() != length) throw IOException("Incomplete audio stream")
                if (cancelled()) throw IOException("Cancelled")
                copy.seek(0)
                ParcelFileDescriptor.dup(copy.fd).use { ready ->
                    if (key != null) album?.remember(key, ready)
                    useFile(ready)
                }
            }
        } finally {
            temp.delete()
        }
    }
}
