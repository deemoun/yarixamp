package com.deemoun.yarixamp

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract as Docs
import android.util.Xml
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.StringWriter

internal class PlaylistError(message: String) : Exception(message)
internal val playlistFormats = listOf("m3u8", "m3u", "pls", "xspf", "cue")
internal val audioTypes = setOf("ape", "mp3", "mp2", "flac", "wav", "ogg", "oga", "opus", "aac", "m4a",
    "m4b", "alac", "aif", "aiff", "au", "snd", "mid", "midi", "kar", "rmi", "adts", "3gp")
private const val LIMIT = 2 * 1024 * 1024

// Only resolve entries against documents the user chose. Never open a URI supplied by a playlist.
internal fun ContentResolver.folderFiles(tree: Uri): List<Song> {
    val found = mutableListOf<Song>()
    val seen = mutableSetOf<String>()
    val pending = ArrayDeque<Pair<String,String>>()
    pending.add(Docs.getTreeDocumentId(tree) to "")
    var left = 20000
    while (pending.isNotEmpty()) {
        val (parent, prefix) = pending.removeFirst()
        if (!seen.add(parent)) continue
        val children = Docs.buildChildDocumentsUriUsingTree(tree, parent)
        val fields = arrayOf(Docs.Document.COLUMN_DOCUMENT_ID, Docs.Document.COLUMN_DISPLAY_NAME,
            Docs.Document.COLUMN_MIME_TYPE, Docs.Document.COLUMN_FLAGS)
        val rows = query(children, fields, null, null, null) ?: throw PlaylistError("Cannot read folder.")
        rows.use {
            while (it.moveToNext()) {
                if (--left < 0) throw PlaylistError("Choose a smaller folder (up to 20,000 items).")
                val id = it.getString(0) ?: continue
                val name = it.getString(1) ?: continue
                if (name.isBlank() || name == "." || name == ".." || '/' in name || '\\' in name ||
                    prefix.length + name.length > 1024 || it.getInt(3) and Docs.Document.FLAG_VIRTUAL_DOCUMENT != 0) continue
                if (it.getString(2) == Docs.Document.MIME_TYPE_DIR) pending.add(id to "$prefix$name/")
                else found.add(Song(Docs.buildDocumentUriUsingTree(tree, id), name, source = prefix + name))
            }
        }
    }
    return found.sortedBy { it.source }
}

internal class Imported {
    val songs = mutableListOf<Song>()
    var missing = 0
    var invalid = 0
    fun report(): String = buildString {
        append("${songs.size} tracks")
        if (missing > 0) append(" · $missing missing or inaccessible")
        if (invalid > 0) append(" · $invalid invalid or non-local")
    }
    fun add(song: Song) {
        if (songs.size >= 10000) throw PlaylistError("Choose a smaller list (up to 10,000 tracks).")
        songs.add(song)
    }
}

internal class PlaylistFiles(files: List<Song>) {
    private val byPath = files.groupBy { it.source.lowercase() }
    private val flat = files.all { '/' !in it.source }

    private fun relative(base: String, path: String): String? {
        val parts = base.split('/').filter { it.isNotEmpty() }.toMutableList()
        for (piece in path.split('/')) when (piece) {
            "", "." -> Unit
            ".." -> if (parts.isEmpty()) return null else parts.removeAt(parts.lastIndex)
            else -> parts.add(piece)
        }
        return parts.joinToString("/")
    }

    private fun resolve(relative: String): Song? {
        val key = relative.lowercase()
        return byPath[key]?.singleOrNull() ?: if (flat) byPath[key.substringAfterLast('/')]?.singleOrNull() else null
    }

    fun read(data: ByteArray, list: Song, result: Imported, keepMissing: Boolean = false) {
        val ext = list.extension
        val text = Native.parseList(data, ext) ?: run { result.invalid++; return }
        val entries = JSONArray(text)
        val base = list.source.substringBeforeLast('/', "")
        for (i in 0 until entries.length()) {
            val entry = entries.getJSONObject(i)
            var path = entry.getString("location")
            if (ext == "xspf") path = Uri.decode(path)
            path = path.replace('\\', '/')
            if (path.startsWith("//") || path.contains(':') || path.any { it.isISOControl() }) {
                result.invalid++
                continue
            }
            val relative = relative(base, path)
            var file = relative?.let(::resolve)
            if (file == null) {
                result.missing++
                if (!keepMissing || relative == null || path.startsWith('/') || relative.length > 1024 ||
                    relative.substringAfterLast('.', "").lowercase() !in audioTypes) continue
                // An opaque local identity, never a provider URI from the playlist.
                val id = Uri.Builder().scheme("missing").appendPath(list.uri.toString()).appendPath(relative).build()
                file = Song(id, relative.substringAfterLast('/'), source = relative)
            }
            if (file.extension !in audioTypes) { result.invalid++; continue }
            val title = entry.optString("title").ifBlank { file.name }
            result.add(file.copy(name = title, details = entry.optString("artist"),
                start = entry.optDouble("start", 0.0), end = entry.optDouble("end", -1.0)))
        }
    }
}

internal fun ContentResolver.importLists(lists: List<Song>, files: List<Song>, scan: Boolean): Imported {
    val index = PlaylistFiles(files)
    val result = Imported()
    var budget = 8 * LIMIT
    val sheets = if (scan) files.filter { it.extension == "cue" } else lists
    val documents = if (scan) emptyMap() else files.filter { it.extension in playlistFormats }
        .associateBy { it.uri.authority to runCatching { Docs.getDocumentId(it.uri) }.getOrNull() }
    for (picked in sheets) {
        val list = if (scan) picked else runCatching { Docs.getDocumentId(picked.uri) }.getOrNull()
            ?.let { documents[picked.uri.authority to it] } ?: picked
        val bytes = ByteArrayOutputStream()
        val input = openInputStream(list.uri) ?: throw PlaylistError("Cannot open playlist.")
        input.use {
            val buffer = ByteArray(8192)
            while (true) {
                val n = it.read(buffer)
                if (n < 0) break
                budget -= n
                if (budget < 0 || bytes.size() + n > LIMIT) throw PlaylistError("Playlist too large (2 MiB per file).")
                bytes.write(buffer, 0, n)
            }
        }
        index.read(bytes.toByteArray(), list, result, keepMissing = !scan)
    }
    if (scan) {
        val covered = result.songs.mapTo(mutableSetOf()) { it.uri }
        for (file in files) {
            if (file.extension in audioTypes && file.uri !in covered) result.add(file)
        }
    }
    return result
}

internal fun exportQueue(songs: List<Song>, format: String): ByteArray {
    if (songs.isEmpty() || songs.size > 10000) throw PlaylistError("Export requires 1–10,000 tracks.")
    val paths = mutableMapOf<String,Uri>()
    val entries = JSONArray()
    val cue = StringBuilder()
    val xml = StringWriter()
    val writer = if (format == "xspf") Xml.newSerializer().apply {
        setOutput(xml)
        startDocument("UTF-8", true)
        startTag(null, "playlist").attribute(null, "version", "1")
            .attribute(null, "xmlns", "http://xspf.org/ns/0/").startTag(null, "trackList")
    } else null
    val controls = Regex("[\\p{Cc}\\u2028\\u2029]")
    fun String.safe() = replace(controls, " ")
    for ((i, song) in songs.withIndex()) {
        val path = song.source
        if (path != path.safe() || path.trim() != path || path.isBlank() || ':' in path ||
            "#t=" in path || '\\' in path || path.split('/').any { it == ".." || it.isEmpty() } ||
            paths.put(path.lowercase(), song.uri)?.let { it != song.uri } == true)
            throw PlaylistError("Ambiguous or unsafe file names. Choose tracks from one folder.")
        val suffix = if (!song.segment) "" else "#t=${song.start}" + if (song.end < 0) "" else ",${song.end}"
        val title = song.name.safe()
        when (format) {
            "cue" -> {
                val next = songs.getOrNull(i + 1)
                val same = next?.uri == song.uri
                if (i >= 99 || '"' in path || (same && (song.end < 0 || song.end != next?.start)) ||
                    (!same && song.end >= 0)) throw PlaylistError("CUE needs complete tracks in album order (up to 99).")
                if (songs.getOrNull(i - 1)?.uri != song.uri) cue.appendLine("FILE \"$path\" WAVE")
                cue.appendLine("  TRACK ${(i+1).toString().padStart(2, '0')} AUDIO")
                cue.appendLine("    TITLE \"${title.replace('"', '\'')}\"")
                if (song.details.isNotBlank()) cue.appendLine("    PERFORMER \"${song.details.safe().replace('"', '\'')}\"")
                val frames = Math.round(song.start * 75)
                cue.appendLine(String.format(java.util.Locale.ROOT, "    INDEX 01 %02d:%02d:%02d",
                    frames / 4500, frames / 75 % 60, frames % 75))
            }
            "xspf" -> writer!!.apply {
                startTag(null, "track")
                startTag(null, "location").text(Uri.encode(path, "/") + suffix).endTag(null, "location")
                startTag(null, "title").text(title).endTag(null, "title")
                endTag(null, "track")
            }
            else -> entries.put(JSONObject().put("location", (if (path.startsWith('#')) "./" else "") + path + suffix)
                .put("title", title).put("duration", (song.end - song.start).coerceAtLeast(0.0)))
        }
    }
    val text = when (format) {
        "cue" -> cue.toString()
        "xspf" -> {
            writer!!.endTag(null, "trackList").endTag(null, "playlist").endDocument()
            xml.toString()
        }
        else -> Native.exportList(entries.toString(), format) ?: throw PlaylistError("Cannot export playlist.")
    }
    return text.toByteArray().also { if (it.size > LIMIT) throw PlaylistError("Export exceeds 2 MiB.") }
}
