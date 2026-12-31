package com.deemoun.yarixamp

import android.app.AlertDialog
import android.content.ContentResolver
import android.content.Intent
import android.net.Uri
import android.os.storage.StorageManager
import android.provider.DocumentsContract
import java.io.FileNotFoundException
import java.io.IOException

internal enum class FileIssue(val label: String) {
    MISSING("File missing"), ACCESS("Access lost"), OFFLINE("Storage disconnected"),
    INVALID("Damaged or unsupported audio"), READ("Read failed")
}

internal fun Throwable.lowSpace() = generateSequence(this) { it.cause }.any {
    it is android.database.sqlite.SQLiteFullException ||
        it is android.system.ErrnoException && it.errno == android.system.OsConstants.ENOSPC ||
        it.message?.contains("ENOSPC") == true || it.message == "Audio stream too large"
}

internal fun Throwable.fileIssue() = when {
    lowSpace() || message?.startsWith("Output:") == true || message == "Cancelled" -> null
    this is SecurityException -> FileIssue.ACCESS
    this is FileNotFoundException -> FileIssue.MISSING
    this is IOException -> FileIssue.INVALID
    else -> FileIssue.READ
}

internal fun Uri.volumeId(): String? {
    if (authority != "com.android.externalstorage.documents") return null
    val id = runCatching { DocumentsContract.getDocumentId(this) }.getOrNull() ?: return null
    return id.substringBefore(':').lowercase().takeUnless { it == "primary" || it == "home" }
}

internal fun PlaybackService.offlineFiles(songs: List<Song>, index: Map<Uri, String> = library.indexedVolumes()): Set<Uri> {
    val mounted = getSystemService(StorageManager::class.java).storageVolumes
        .filter { it.state == "mounted" || it.state == "mounted_ro" }
        .mapNotNull { it.uuid?.lowercase() }.toSet()
    val offline = index.filterValues { it != "external_primary" && it.lowercase() !in mounted }.keys
    return songs.map { it.uri }.filterTo(mutableSetOf()) { uri ->
        uri in offline || uri.volumeId()?.let { it !in mounted } == true
    }
}

internal fun ContentResolver.probe(uri: Uri): FileIssue? {
    if (uri.scheme != "content") return FileIssue.MISSING
    return try {
        openAssetFileDescriptor(uri, "r")?.use {
            if (it.length == 0L) return FileIssue.INVALID
        } ?: return FileIssue.READ
        null
    } catch (e: Exception) {
        if (e is IOException && e !is FileNotFoundException) FileIssue.READ else e.fileIssue()
    }
}

internal fun folderMatches(songs: List<Song>, files: List<Song>): Map<Uri, Song> {
    val candidates = files.filter { it.extension in audioTypes }
    val paths = candidates.groupBy { it.source.lowercase() }
    val names = candidates.groupBy { it.name.lowercase() }
    val unique = songs.distinctBy { it.uri }
    val matches = unique.mapNotNull { song ->
        val source = song.source.lowercase()
        val options = if ('/' in source && source in paths) paths[source] else names[source.substringAfterLast('/')]
        options?.singleOrNull()?.let { song.uri to it }
    }
    val counts = matches.groupingBy { it.second.uri }.eachCount()
    return matches.filter { counts[it.second.uri] == 1 }.toMap()
}

internal class Repair(private val activity: MainActivity) {
    private val player get() = activity.player
    private var pending = emptyList<Song>()
    private var dialog: AlertDialog? = null

    fun dismiss() {
        dialog?.cancel()
        dialog = null
        pending = emptyList()
    }

    fun check(name: String? = "", report: String? = null, one: Song? = null) {
        val queue = if (one != null) listOf(one) else if (name == "") player.snapshot().songs else null
        dismiss()
        val cancel = android.os.CancellationSignal()
        val progress = AlertDialog.Builder(activity).setMessage("Checking playlist files…")
            .setNegativeButton("Cancel") { _, _ -> cancel.cancel() }.show()
        dialog = progress
        progress.setOnCancelListener { cancel.cancel() }
        val service = player
        activity.onStorage({
            val songs = queue ?: if (name == null) service.library.playlistDocuments() else service.library.load(name).songs
            val offline = service.offlineFiles(songs)
            songs.distinctBy { it.uri }.associateWith {
                if (cancel.isCanceled) return@onStorage emptyMap<Song, FileIssue?>()
                if (it.uri in offline) FileIssue.OFFLINE else service.contentResolver.probe(it.uri)
            }
        }, { if (!cancel.isCanceled) progress.dismiss() }) { results ->
            if (cancel.isCanceled || activity.isFinishing) return@onStorage
            for ((song, issue) in results) {
                if (issue != null) service.problems[song.uri] = issue
                else if (service.problems[song.uri] != FileIssue.INVALID) service.problems.remove(song.uri)
            }
            service.changed?.invoke(true)
            val failed = results.keys.filter { it.uri in service.problems }
            if (failed.isEmpty() && one == null) {
                service.message(listOfNotNull(report, "${results.size} playlist files accessible").joinToString(" · "))
                return@onStorage
            }
            val rows = if (one != null) listOf(one) else failed
            val labels = rows.map { song ->
                "${service.problems[song.uri]?.label ?: "Accessible"} · ${song.source}"
            }
            val title = if (one != null) "Repair file" else "Repair playlist · ${failed.size}"
            dialog = AlertDialog.Builder(activity).setTitle(listOfNotNull(report, title).joinToString("\n"))
                .setItems(labels.toTypedArray()) { _, i -> pick(listOf(rows[i]), false) }
                .setNegativeButton("Close", null)
                .setNeutralButton("Recheck") { _, _ -> check(name, report, one) }
                .setPositiveButton("Find in folder") { _, _ -> pick(rows, true) }.show()
        }
    }

    private fun pick(rows: List<Song>, folder: Boolean) {
        pending = rows
        val intent = if (folder) Intent(Intent.ACTION_OPEN_DOCUMENT_TREE) else
            Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
        activity.startActivityForResult(intent, if (folder) 9 else 8)
    }

    fun preview(uri: Uri, folder: Boolean, songs: List<Song> = pending) {
        pending = emptyList()
        if (songs.isEmpty()) return player.message("Select Repair playlist again.")
        val service = player
        activity.onStorage({
            val resolver = service.contentResolver
            val matches = if (folder) folderMatches(songs, resolver.folderFiles(uri))
                else mapOf(songs.single().uri to service.library.document(uri))
            val root = if (folder) service.library.folderName(uri) else null
            root to matches.filterValues { it.extension in audioTypes && resolver.probe(it.uri) == null }
        }) { (root, matches) ->
            if (matches.isEmpty()) return@onStorage service.message("No unique readable match. Tap a track to choose an audio file.")
            val rows = songs.filter { it.uri in matches }
            val prefix = root?.let { "$it/" }.orEmpty()
            val labels = rows.map { "${it.source}\n→ $prefix${matches.getValue(it.uri).source}" }
            val selected = BooleanArray(rows.size) { !folder }
            val title = "Replace in queue and saved lists?\n${rows.size} found · ${songs.size - rows.size} unmatched"
            dialog = AlertDialog.Builder(activity).setTitle(title)
                .setMultiChoiceItems(labels.toTypedArray(), selected) { dialog, _, _ ->
                    (dialog as AlertDialog).getButton(AlertDialog.BUTTON_POSITIVE).isEnabled = selected.any { it }
                }
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Apply") { _, _ ->
                    val chosen = rows.filterIndexed { i, _ -> selected[i] }.associate { it.uri to matches.getValue(it.uri) }
                    if (chosen.isNotEmpty()) service.repair(chosen, uri)
                }.show()
            dialog?.getButton(AlertDialog.BUTTON_POSITIVE)?.isEnabled = !folder
        }
    }
}
