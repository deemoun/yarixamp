package com.deemoun.yarixamp

import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.res.AssetFileDescriptor
import android.os.Build
import android.os.CancellationSignal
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

internal enum class Shelf(val label: String, val group: String? = null) {
    TRACKS("Tracks"), ALBUMS("Albums", "album_key"), ARTISTS("Artists", "artist"),
    GENRES("Genres", "genre"), FOLDERS("Folders", "folder_key"),
    FAVORITES("Favorites"), RECENT("Recently played")
}

internal data class LibraryQuery(val shelf: Shelf = Shelf.TRACKS, val key: String? = null,
    val text: String = "", val reverse: Boolean = false)

internal data class LibraryRow(val song: Song, val title: String, val subtitle: String,
    val key: String? = null, val favorite: Boolean = false, val number: Int = 0)

// The empty list name is reserved for the last working queue.
internal class Library(private val app: Context, database: String = "music.db") :
    SQLiteOpenHelper(app, database, null, 5, app.preserveDatabase()) {
    private val backup = if (database == "music.db") SessionFile(app, "queue.backup") else null

    private fun mirror(queue: Playlist) {
        try {
            if (queue.songs.isEmpty()) backup?.clear() else backup?.write(queue)
        } catch (_: Exception) {
            app.record(Incident.BACKUP)
        }
    }

    fun restoreQueue(): Playlist {
        app.checkLastExit()
        val current = try {
            val present = readableDatabase.rawQuery("SELECT 1 FROM lists WHERE name=''", null).use { it.moveToFirst() }
            if (present) load("") else null
        } catch (_: android.database.sqlite.SQLiteDatabaseCorruptException) {
            // A provider can still fail the first open after the corruption handler moved the files.
            close()
            null
        }
        if (current != null) return current.also(::mirror)
        val saved = try {
            backup?.read()
        } catch (_: Exception) {
            app.record(Incident.BACKUP)
            null
        } ?: return Playlist(emptyList(), 0)
        save("", saved)
        app.record(Incident.QUEUE)
        return saved
    }

    companion object {
        const val PAGE = 200
        val permission = if (Build.VERSION.SDK_INT >= 33)
            android.Manifest.permission.READ_MEDIA_AUDIO else android.Manifest.permission.READ_EXTERNAL_STORAGE
    }
    private val resolver = app.contentResolver

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL("CREATE TABLE music(uri TEXT PRIMARY KEY, name TEXT, details TEXT, search TEXT)")
        db.execSQL("CREATE TABLE lists(name TEXT PRIMARY KEY, selected INTEGER, resume_ms INTEGER NOT NULL DEFAULT 0)")
        db.execSQL("""CREATE TABLE entries(list TEXT, position INTEGER, uri TEXT, name TEXT,
            PRIMARY KEY(list, position))""")
        onUpgrade(db, 2, 5)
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
        if (old < 4) {
            for (column in listOf("title", "artist", "album", "genre", "folder", "album_key"))
                db.execSQL("ALTER TABLE music ADD COLUMN $column TEXT NOT NULL DEFAULT ''")
            db.execSQL("ALTER TABLE music ADD COLUMN number INTEGER NOT NULL DEFAULT 0")
            db.execSQL("ALTER TABLE folder_music ADD COLUMN folder TEXT NOT NULL DEFAULT ''")
            db.execSQL("""CREATE TABLE marks(uri TEXT, begin REAL, segment INTEGER,
                favorite INTEGER DEFAULT 0, played INTEGER DEFAULT 0, PRIMARY KEY(uri,begin,segment))""")
            db.execSQL("CREATE INDEX folder_uri ON folder_music(uri)")
            db.execSQL("CREATE INDEX recent ON marks(played)")
            db.execSQL("""CREATE VIEW catalog AS
                SELECT uri,name,details,name AS source,0 AS begin,-1 AS finish,NULL AS folder_id,
                    search,coalesce(nullif(title,''),name) AS label,artist,album,genre,folder,
                    album_key,folder AS folder_key,number,0 AS segment FROM music
                UNION ALL SELECT uri,name,details,source,begin,finish,-id,search,name,details,
                    CASE WHEN begin>0 OR finish>=0 THEN source ELSE folder END,'',folder,
                    CASE WHEN begin>0 OR finish>=0 THEN uri ELSE tree||'/'||folder END,
                    tree||'/'||folder,0,begin>0 OR finish>=0 FROM folder_music""")
        }
        if (old < 5) {
            db.execSQL("ALTER TABLE music ADD COLUMN volume TEXT NOT NULL DEFAULT ''")
            db.execSQL("ALTER TABLE music ADD COLUMN stamp TEXT NOT NULL DEFAULT ''")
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

    @Suppress("DEPRECATION")
    private fun legacyGenres(cancel: CancellationSignal): Map<Long, String> = buildMap {
        val genres = MediaStore.Audio.Genres.EXTERNAL_CONTENT_URI
        resolver.query(genres, arrayOf("_id", "name"), null, null, null, cancel)?.use { rows ->
            while (rows.moveToNext()) {
                cancel.throwIfCanceled()
                val name = rows.getString(1)?.trim()?.takeIf { it.isNotEmpty() } ?: continue
                val members = MediaStore.Audio.Genres.Members.getContentUri("external", rows.getLong(0))
                resolver.query(members, arrayOf("audio_id"), null, null, null, cancel)?.use {
                    while (it.moveToNext()) put(it.getLong(0), name)
                }
            }
        }
    }

    private fun volumes() = if (Build.VERSION.SDK_INT >= 29) MediaStore.getExternalVolumeNames(app) else emptySet()

    fun scan(cancel: CancellationSignal, progress: (Int, Int) -> Unit): Int {
        val mounted = volumes()
        val versions = if (Build.VERSION.SDK_INT >= 30)
            mounted.associateWith { MediaStore.getVersion(app, it) } else emptyMap()
        val genres = if (Build.VERSION.SDK_INT < 30)
            try { legacyGenres(cancel) } catch (_: IllegalArgumentException) { emptyMap() } else emptyMap()
        val columns = buildList {
            addAll(listOf("_id", "_display_name", "title", "artist", "album", "album_id", "track"))
            if (Build.VERSION.SDK_INT >= 29) addAll(listOf("relative_path", "volume_name"))
            if (Build.VERSION.SDK_INT >= 30) addAll(listOf("genre", "generation_modified"))
        }
        val cursor = resolver.query(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, columns.toTypedArray(),
            "is_music != 0", null, null, cancel) ?: throw IOException("MediaStore unavailable")
        return cursor.use {
            mergeMusic(it, mounted, versions, genres, cancel, progress) {
                if (app.checkSelfPermission(permission) != android.content.pm.PackageManager.PERMISSION_GRANTED)
                    throw SecurityException("Music access revoked")
                if (mounted != volumes()) throw IOException("Storage changed")
            }
        }
    }

    internal fun mergeMusic(rows: android.database.Cursor, mounted: Set<String>, versions: Map<String, String?>,
        genres: Map<Long, String>, cancel: CancellationSignal, progress: (Int, Int) -> Unit, verify: () -> Unit): Int {
        val total = rows.count
        progress(0, total)
        return transaction {
            val remaining = HashMap<Long, String>()
            rawQuery("SELECT uri,volume,stamp FROM music", null).use {
                while (it.moveToNext()) {
                    cancel.throwIfCanceled()
                    val volume = it.getString(1)
                    if (volume.isEmpty() || volume in mounted)
                        remaining[it.getString(0).substringAfterLast('/').toLong()] = it.getString(2)
                }
            }
            val audio = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI
            // Older providers have no generation. Compare their metadata before replacing a row.
            val compare = if (versions.isEmpty()) " EXCEPT SELECT * FROM music WHERE uri=?" else ""
            compileStatement("INSERT OR REPLACE INTO music SELECT ?,?,?,?,?,?,?,?,?,?,?,?,?$compare").use { insert ->
                while (rows.moveToNext()) {
                    cancel.throwIfCanceled()
                    if (rows.position > 0 && rows.position % 256 == 0) progress(rows.position, total)
                    val id = rows.getLong(0)
                    fun tag(index: Int) = if (index >= rows.columnCount) "" else
                        rows.getString(index)?.trim()?.takeUnless { it == MediaStore.UNKNOWN_STRING }.orEmpty()
                    val volume = tag(8)
                    val stamp = versions[volume]?.let { "$volume:$it:${rows.getLong(10)}" }.orEmpty()
                    val old = remaining.remove(id)
                    if (stamp.isNotEmpty() && stamp == old) continue
                    val uri = ContentUris.withAppendedId(audio, id).toString()
                    val name = rows.getString(1) ?: rows.getString(2) ?: "Audio"
                    val title = tag(2)
                    val artist = tag(3)
                    val album = tag(4)
                    val folder = tag(7).trimEnd('/')
                    val genre = genres[id] ?: tag(9)
                    val details = listOf(title, artist, album)
                        .filter { it.isNotBlank() && it != name.substringBeforeLast('.') }.joinToString(" · ")
                    val search = "$name $title $artist $album $folder $genre".lowercase()
                    val albumKey = if (album.isBlank()) "" else tag(5).ifBlank { "$album/$artist" }
                    listOf(uri, name, details, search, title, artist, album, genre, folder, albumKey)
                        .forEachIndexed { i, value -> insert.bindString(i + 1, value) }
                    insert.bindLong(11, rows.getLong(6))
                    insert.bindString(12, volume)
                    insert.bindString(13, stamp)
                    if (compare.isNotEmpty()) insert.bindString(14, uri)
                    insert.executeInsert()
                }
            }
            if (rows.position != total) throw IOException("Incomplete scan")
            compileStatement("DELETE FROM music WHERE uri=?").use { delete ->
                for (id in remaining.keys) {
                    cancel.throwIfCanceled()
                    delete.bindString(1, ContentUris.withAppendedId(audio, id).toString())
                    delete.executeUpdateDelete()
                }
            }
            verify()
            cancel.throwIfCanceled()
            total
        }
    }

    fun folderName(tree: Uri) = if (Docs.isTreeUri(tree)) runCatching {
        document(Docs.buildDocumentUriUsingTree(tree, Docs.getTreeDocumentId(tree))).name
    }.getOrNull() else null

    fun indexFolder(tree: Uri, songs: List<Song>) {
        val root = folderName(tree)
        transaction {
            delete("folder_music", "tree=?", arrayOf(tree.toString()))
            compileStatement("INSERT INTO folder_music VALUES(NULL,?,?,?,?,?,?,?,?,?)").use { insert ->
                insert.bindString(1, tree.toString())
                for (song in songs) {
                    insert.bindString(2, song.uri.toString())
                    insert.bindString(3, song.name)
                    insert.bindString(4, song.details)
                    insert.bindString(5, song.source)
                    insert.bindDouble(6, song.start)
                    insert.bindDouble(7, song.end)
                    val relative = song.source.substringBeforeLast('/', "")
                    val folder = "${root ?: "Selected folder"}/$relative".trimEnd('/')
                    insert.bindString(8, "${song.name} ${song.details} ${song.source} $folder".lowercase())
                    insert.bindString(9, folder)
                    insert.executeInsert()
                }
            }
        }
        if (songs.isEmpty()) releaseUnused(setOf(tree.toString()))
    }

    private fun android.database.Cursor.song() = Song(Uri.parse(getString(0)), getString(1),
        getString(2).orEmpty(), getString(3), getDouble(4), getDouble(5), if (isNull(6)) null else getLong(6))

    fun search(query: String, offset: Int) = browse(LibraryQuery(text = query), offset).map { it.song }

    fun selection(shelf: Shelf, rows: List<LibraryRow>): List<Song> = buildList {
        for (row in rows) {
            if (row.key == null) add(row.song) else addAll(matches(LibraryQuery(shelf, row.key)))
        }
    }

    fun matches(query: LibraryQuery): List<Song> = catalog(query, null).use { rows ->
        buildList { while (rows.moveToNext()) add(rows.track()) }
    }

    private fun android.database.Cursor.track(): Song {
        val song = song()
        val title = getString(8)
        return if (!isNull(7) || song.folderId != null || title == song.name) song
            else song.copy(name = title, details = getString(11))
    }

    private fun catalog(query: LibraryQuery, offset: Int?): android.database.Cursor {
        val (shelf, key, text, reverse) = query
        val group = shelf.group
        val grouped = group != null && key == null
        val args = mutableListOf<String>()
        val match = text.lowercase().split(' ').filter(String::isNotBlank).take(16).joinToString(" AND ") {
            args.add(it)
            "instr(search,?)>0"
        }
        val filters = mutableListOf<String>()
        if (!grouped && match.isNotEmpty()) filters.add(match)
        if (group != null) {
            if (key == null) filters.add("$group != ''") else {
                filters.add("$group = ?")
                args.add(key)
            }
        }
        if (shelf == Shelf.FAVORITES) filters.add("favorite=1")
        if (shelf == Shelf.RECENT) filters.add("played>0")
        val where = if (filters.isEmpty()) "" else "WHERE " + filters.joinToString(" AND ")
        val direction = if (reverse) "DESC" else "ASC"
        val label = when (shelf) {
            Shelf.ALBUMS -> "album"
            Shelf.FOLDERS -> "folder"
            else -> group
        }
        val grouping = if (!grouped) "" else "GROUP BY $group" +
            if (match.isEmpty()) "" else " HAVING max($match)"
        val columns = if (grouped) "$group, $label, count(*), min(c.uri)" else "NULL,label,1,c.uri"
        val artist = if (grouped) "CASE WHEN count(DISTINCT artist)>1 THEN 'Various artists' ELSE artist END" else "artist"
        val order = when {
            grouped -> "$label COLLATE NOCASE $direction, $group"
            shelf == Shelf.RECENT -> if (reverse) "played" else "played DESC"
            shelf == Shelf.ALBUMS -> "number $direction,source COLLATE NOCASE $direction,begin $direction"
            else -> "CASE WHEN c.segment THEN lower(source) ELSE label END COLLATE NOCASE $direction, c.uri, c.begin $direction"
        }
        val limit = if (offset == null) "" else "LIMIT ${PAGE + 1} OFFSET ?"
        if (offset != null) args.add(offset.toString())
        return readableDatabase.rawQuery("""SELECT c.uri,name,details,source,c.begin,finish,folder_id,
            $columns,$artist,album,favorite,number FROM catalog c LEFT JOIN marks USING(uri,begin,segment)
            $where $grouping ORDER BY $order,c.uri,c.begin,folder_id
            $limit""", args.toTypedArray())
    }

    fun browse(query: LibraryQuery, offset: Int): List<LibraryRow> {
        val shelf = query.shelf
        val grouped = shelf.group != null && query.key == null
        return catalog(query, offset).use { rows ->
            buildList {
                while (rows.moveToNext()) {
                    val song = rows.track()
                    val artist = rows.getString(11)
                    val subtitle = if (grouped) {
                        val n = rows.getInt(9)
                        val by = if (shelf == Shelf.ALBUMS && artist.isNotBlank()) "$artist · " else ""
                        "$by$n " + if (n == 1) "track" else "tracks"
                    } else if (song.folderId != null) song.details.ifBlank { song.source }
                    else listOf(artist, rows.getString(12)).filter(String::isNotBlank)
                        .joinToString(" · ").ifBlank { song.details.ifBlank { song.extension.uppercase() } }
                    val title = rows.getString(8)
                    add(LibraryRow(song, title, subtitle, rows.getString(7), rows.getInt(13) != 0, rows.getInt(14)))
                }
            }
        }
    }

    // A rescan assigns new folder row IDs. Keep marks on the document and CUE position.
    fun mark(song: Song, favorite: Boolean? = null) = transaction {
        val args = arrayOf<Any>(song.uri.toString(), song.start, if (song.segment) 1 else 0)
        val match = "uri=? AND begin=? AND segment=?"
        execSQL("INSERT OR IGNORE INTO marks(uri,begin,segment) SELECT uri,begin,segment FROM catalog WHERE $match", args)
        val change = when (favorite) {
            null -> "played=(SELECT coalesce(max(played),0)+1 FROM marks)"
            true -> "favorite=1"
            false -> "favorite=0"
        }
        execSQL("UPDATE marks SET $change WHERE $match", args)
    }

    fun indexed(id: Long): Song? {
        if (id < 0) return readableDatabase.rawQuery(
            "SELECT uri,name,details,source,begin,finish,-id FROM folder_music WHERE id=?",
            arrayOf((-id).toString())).use { if (it.moveToFirst()) it.song() else null }
        val uri = ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, id)
        return readableDatabase.rawQuery("SELECT name,details,title,artist FROM music WHERE uri=?", arrayOf(uri.toString())).use {
            if (!it.moveToFirst()) return@use null
            val name = it.getString(0)
            val title = it.getString(2)
            if (title.isBlank() || title == name) Song(uri, name, it.getString(1))
            else Song(uri, title, it.getString(3), name)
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

    fun addToPlaylist(name: String, songs: List<Song>) {
        require(name.isNotBlank() && name in names())
        val saved = load(name)
        save(name, saved.copy(songs = saved.songs + songs))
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
                    require(song.uri.scheme == "content" || song.uri.scheme == "missing")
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
        if (name.isEmpty()) mirror(playlist)
        releaseUnused(previous)
    }

    fun select(index: Int, resumeMs: Int = 0) {
        writableDatabase.execSQL("UPDATE lists SET selected=?,resume_ms=? WHERE name=''", arrayOf(index, resumeMs))
        backup?.checkpoint(index, resumeMs)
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

    // Storage executor only. A removed document can lose its last persisted grant before Undo.
    private var held = emptySet<String>()
    fun holdForUndo(documents: Set<String>) {
        val previous = held
        held = documents
        releaseUnused(previous)
    }

    private fun releaseUnused(previous: Set<String>) {
        if (previous.isEmpty()) return
        val grants = resolver.persistedUriPermissions
        if (grants.isEmpty()) return
        val old = previous.mapTo(mutableSetOf(), ::grantKey)
        val used = readableDatabase.rawQuery("SELECT uri FROM entries UNION SELECT tree FROM folder_music", null).use {
            buildSet { while (it.moveToNext()) add(grantKey(it.getString(0))) }
        }
        val retained = held.mapTo(mutableSetOf(), ::grantKey)
        for (grant in grants) {
            if (grant.uri.toString() in old && grant.uri.toString() !in used && grant.uri.toString() !in retained) {
                try {
                    resolver.releasePersistableUriPermission(grant.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                } catch (_: SecurityException) { /* Already revoked. */ }
            }
        }
    }

    fun playlistDocuments(): List<Song> = readableDatabase.rawQuery(
        "SELECT uri,name,details,coalesce(source,name),begin,finish,NULL FROM entries GROUP BY uri", null
    ).use { rows -> buildList { while (rows.moveToNext()) add(rows.song()) } }

    fun indexedVolumes(): Map<Uri, String> = readableDatabase.rawQuery(
        "SELECT uri,volume FROM music WHERE volume != '' AND uri IN (SELECT uri FROM entries)", null
    ).use { rows -> buildMap { while (rows.moveToNext()) put(Uri.parse(rows.getString(0)), rows.getString(1)) } }

    fun repair(changes: Map<Uri, Song>, grant: Uri?) {
        require(changes.isNotEmpty() && changes.values.all { it.uri.scheme == "content" })
        val previous = changes.keys.mapTo(mutableSetOf()) { it.toString() }
        if (grant != null) resolver.takePersistableUriPermission(grant, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try {
            transaction {
                for ((old, file) in changes) {
                    val from = old.toString()
                    val to = file.uri.toString()
                    val count = update("entries", android.content.ContentValues().apply {
                        put("uri", to)
                        put("source", file.source)
                    }, "uri=?", arrayOf(from))
                    if (count == 0) throw PlaylistError("Playlist changed. Check files again.")
                    if (from == to) continue
                    execSQL("""INSERT OR REPLACE INTO marks
                        SELECT ?,begin,segment,max(favorite),max(played) FROM marks
                        WHERE uri IN (?,?) GROUP BY begin,segment""", arrayOf(to, from, to))
                    delete("marks", "uri=?", arrayOf(from))
                    val key = grantKey(to)
                    execSQL("UPDATE folder_music SET tree=?,uri=?,source=? WHERE uri=?",
                        arrayOf(key, to, file.source, from))
                    // Keep marked tracks visible even if their old MediaStore row disappeared.
                    execSQL("""INSERT INTO folder_music
                        SELECT NULL,?,uri,name,details,source,begin,finish,?, 'Recovered'
                        FROM entries e WHERE uri=? AND EXISTS
                        (SELECT 1 FROM marks WHERE uri=e.uri AND begin=e.begin AND segment=(e.begin>0 OR e.finish>=0))
                        AND NOT EXISTS (SELECT 1 FROM catalog WHERE uri=e.uri AND begin=e.begin AND segment=(e.begin>0 OR e.finish>=0))
                        GROUP BY begin,(begin>0 OR finish>=0)""", arrayOf(key, file.source.lowercase(), to))
                }
            }
        } catch (e: Exception) {
            if (grant != null) releaseUnused(setOf(grant.toString()))
            throw e
        }
        if (backup != null) mirror(load(""))
        releaseUnused(previous)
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
