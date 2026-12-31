package com.deemoun.yarixamp

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.content.SharedPreferences
import android.database.DatabaseErrorHandler
import android.net.Uri
import android.os.Build
import android.util.AtomicFile
import org.json.JSONArray
import java.io.File
import java.util.UUID

// The default Android corruption handler deletes the database, including named playlists.
internal fun Context.preserveDatabase() = DatabaseErrorHandler { database ->
    record(Incident.DATABASE)
    val path = checkNotNull(database.path)
    if (database.isOpen) database.close()
    val target = "$path.damaged-${System.currentTimeMillis()}"
    for (suffix in listOf("-wal", "-shm", "-journal", "")) {
        val file = File(path + suffix)
        if (file.exists()) check(file.renameTo(File(target + suffix)))
    }
}

private val Context.recovery get() = getSharedPreferences("recovery", Context.MODE_PRIVATE)

// Only fixed categories enter this log. Never record filenames, URLs or exception messages.
internal enum class Incident(val text: String) {
    DATABASE("Music database damaged. Original kept separately."),
    QUEUE("Working queue restored from backup"),
    BACKUP("Queue backup unavailable"),
    SETTINGS("Invalid settings recovered"),
    SKIN("Skin failed to load. Restored Afterglow."),
    STORAGE("Local storage operation failed"),
    FULL("Not enough free space"),
    AUDIO("Playback stopped with an error"),
    CRASH("Android reported an app crash"),
    ANR("Android reported an unresponsive app"),
    MEMORY("Android reclaimed memory")
}

internal fun Context.incidents() = recovery.getString("events", "").orEmpty()

@Synchronized
internal fun Context.record(event: Incident) {
    val stamp = java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.SHORT,
        java.text.DateFormat.SHORT).format(java.util.Date())
    val previous = incidents().lineSequence().take(19).toList()
    recovery.edit().putString("events", (listOf("$stamp  ·  ${event.text}") + previous).joinToString("\n").trim()).apply()
}

internal fun Context.clearIncidents() = recovery.edit().remove("events").apply()

internal fun Context.checkLastExit() {
    if (Build.VERSION.SDK_INT < 30) return
    val last = runCatching {
        getSystemService(ActivityManager::class.java).getHistoricalProcessExitReasons(packageName, 0, 1).firstOrNull()
    }.getOrNull() ?: return
    if (last.timestamp <= recovery.getLong("lastExit", 0)) return
    recovery.edit().putLong("lastExit", last.timestamp).apply()
    when (last.reason) {
        ApplicationExitInfo.REASON_CRASH, ApplicationExitInfo.REASON_CRASH_NATIVE -> record(Incident.CRASH)
        ApplicationExitInfo.REASON_ANR -> record(Incident.ANR)
        ApplicationExitInfo.REASON_LOW_MEMORY -> record(Incident.MEMORY)
    }
}

// SharedPreferences already journals writes. Keep a separate last valid copy for bad XML or types.
internal fun Context.protectSettings(name: String): SharedPreferences.OnSharedPreferenceChangeListener {
    val prefs = getSharedPreferences(name, Context.MODE_PRIVATE)
    val copy = getSharedPreferences("$name-copy", Context.MODE_PRIVATE)
    val ranges = mapOf("crossfade" to 0..12, "gain" to 0..2, "outputMode" to 0..2,
        "visualMode" to 0..2, "visualPalette" to 0..2, "visualFps" to 15..30)
    val effects = listOf(.5f..2f, -24f..24f, 0f..100f, 0f..6f, 0f..100f)
    fun valid(key: String, value: Any?): Boolean = when {
        name == "effects" -> value is Float && effects.getOrNull((key.toIntOrNull() ?: 0) - 14)?.contains(value) == true
        key in ranges -> value is Int && value in ranges.getValue(key)
        key.endsWith("Font") || key.endsWith("Size") -> value is Int && value in 0..3
        else -> value is Boolean
    }
    fun SharedPreferences.put(key: String, value: Any?) {
        edit().apply {
            when (value) {
                is Boolean -> putBoolean(key, value)
                is Int -> putInt(key, value)
                is Float -> putFloat(key, value)
                else -> remove(key)
            }
        }.apply()
    }
    val saved = copy.all
    val actual = prefs.all
    var repaired = false
    for (key in actual.keys + saved.keys) {
        val value = actual[key]
        if (valid(key, value)) {
            if (saved[key] != value) copy.put(key, value)
        } else {
            prefs.put(key, saved[key]?.takeIf { valid(key, it) })
            repaired = true
        }
    }
    if (repaired) record(Incident.SETTINGS)
    return SharedPreferences.OnSharedPreferenceChangeListener { source, key ->
        if (key == null) copy.edit().clear().apply()
        else copy.put(key, source.all[key]?.takeIf { valid(key, it) })
    }.also { prefs.registerOnSharedPreferenceChangeListener(it) }
}

// Private, storage-executor only. Keep large queues out of Android's saved-state transaction.
internal class SessionFile(private val app: Context, private val name: String) {
    private val file = AtomicFile(File(app.noBackupFilesDir, name))

    private var version = ""
    fun clear() = file.delete()

    fun checkpoint(index: Int, position: Int) {
        if (version.isNotEmpty()) app.recovery.edit().putString("version", version)
            .putInt("selected", index).putInt("resume", position).apply()
    }

    fun write(list: Playlist, token: String = UUID.randomUUID().toString()) {
        val stream = file.startWrite()
        try {
            val out = stream.bufferedWriter()
            out.appendLine(token)
            out.appendLine("${list.songs.size} ${list.selected} ${list.resumeMs}")
            for (song in list.songs) {
                out.appendLine(JSONArray().put(song.uri.toString()).put(song.name).put(song.details)
                    .put(song.source).put(song.start).put(song.end).toString())
            }
            out.flush()
            file.finishWrite(stream)
            version = token
        } catch (e: Exception) {
            file.failWrite(stream)
            throw e
        }
    }

    fun read(expected: String? = null): Playlist? {
        if (!file.baseFile.exists()) return null
        return file.openRead().bufferedReader().use { input ->
            val token = checkNotNull(input.readLine())
            if (expected != null && token != expected) return null
            val (count, selected, resume) = input.readLine().split(' ').map(String::toInt)
            require(count >= 0 && selected in 0..(count - 1).coerceAtLeast(0) && resume >= 0)
            val songs = buildList {
                repeat(count) {
                    val row = JSONArray(input.readLine())
                    val uri = Uri.parse(row.getString(0))
                    require(uri.scheme == "missing" || uri.scheme == "content" && !uri.authority.isNullOrEmpty())
                    add(Song(uri, row.getString(1), row.getString(2), row.getString(3), row.getDouble(4), row.getDouble(5)))
                }
            }
            require(input.readLine() == null)
            if (expected == null && app.recovery.getString("version", null) == token) {
                val i = app.recovery.getInt("selected", -1)
                if (i in songs.indices) return Playlist(songs, i, app.recovery.getInt("resume", 0).coerceAtLeast(0))
            }
            Playlist(songs, selected, resume)
        }
    }
}
