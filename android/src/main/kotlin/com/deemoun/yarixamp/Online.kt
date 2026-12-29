package com.deemoun.yarixamp

import android.app.AlertDialog
import android.net.Uri
import android.text.InputFilter
import android.widget.EditText
import org.json.JSONArray
import java.io.ByteArrayOutputStream
import java.net.URI
import java.util.concurrent.Executors
import javax.net.ssl.HttpsURLConnection

internal val downloads = Executors.newSingleThreadExecutor()

internal fun download(address: String, limit: Int): ByteArray {
    val url = URI(address)
    require(url.scheme == "https" && url.userInfo == null && url.port == -1 &&
        url.host in setOf("skins.webamp.org", "r2.webampskins.org", "de2.api.radio-browser.info"))
    val connection = url.toURL().openConnection() as HttpsURLConnection
    try {
        connection.instanceFollowRedirects = false
        connection.connectTimeout = 10000
        connection.readTimeout = 12000
        connection.setRequestProperty("User-Agent", "YarixAmp/Android")
        check(connection.responseCode == 200 && connection.contentLengthLong <= limit)
        return connection.inputStream.use { it.readLimited(limit) }
    } finally {
        connection.disconnect()
    }
}

internal fun java.io.InputStream.readLimited(limit: Int): ByteArray {
    val bytes = ByteArrayOutputStream()
    val buffer = ByteArray(16384)
    while (true) {
        check(!Thread.currentThread().isInterrupted)
        val count = read(buffer)
        if (count < 0) break
        check(bytes.size() + count <= limit)
        bytes.write(buffer, 0, count)
    }
    return bytes.toByteArray()
}

internal fun <T> MainActivity.fetch(task: () -> T,
    failure: String = "Could not load this item. Check your connection or try another.",
    retry: (() -> Unit)? = null, done: (T) -> Unit) {
    val progress = AlertDialog.Builder(this).setMessage("Loading…").setNegativeButton("Cancel", null).show()
    val job = downloads.submit {
        val result = runCatching(task)
        runOnUiThread {
            if (!progress.isShowing || isFinishing || isDestroyed) return@runOnUiThread
            progress.dismiss()
            result.fold(done) {
                if (retry == null) player.message(failure)
                else AlertDialog.Builder(this).setMessage(failure)
                    .setNegativeButton("Cancel", null)
                    .setPositiveButton(R.string.retry) { _, _ -> retry() }.show()
            }
        }
    }
    progress.setOnDismissListener { job.cancel(true) }
}

internal fun MainActivity.radioDialog(load: (String, Int) -> ByteArray = ::download) {
    val input = EditText(this).apply {
        hint = "Station name or stream URL"
        setSingleLine()
        filters = arrayOf(InputFilter.LengthFilter(2048))
    }
    fun play(url: String, name: String?) {
        val uri = runCatching { URI(url) }.getOrNull()
        if (uri == null || uri.scheme !in listOf("http", "https") || uri.host.isNullOrEmpty() || uri.userInfo != null)
            return player.message("Use an HTTP or HTTPS stream without credentials.")
        player.tune(url, name ?: uri.host)
    }
    AlertDialog.Builder(this).setTitle("Internet radio")
        .setMessage("Play a stream URL or search Radio Browser online. Stop to disconnect.")
        .setView(input).setNegativeButton("Close", null)
        .setPositiveButton("Play URL") { _, _ -> play(input.text.toString().trim(), null) }
        .setNeutralButton("Search") { _, _ ->
            val query = input.text.toString().trim()
            if (query.contains("://") || query.length > 100) return@setNeutralButton player.message("Enter a station name.")
            fetch({
                val url = "https://de2.api.radio-browser.info/json/stations/search?hidebroken=true&limit=50&order=clickcount&reverse=true&name=" + Uri.encode(query)
                val rows = JSONArray(load(url, 1 shl 20).decodeToString())
                buildList {
                    for (i in 0 until minOf(rows.length(), 50)) {
                        val row = rows.getJSONObject(i)
                        val name = row.optString("name").trim().take(80)
                        val codec = row.optString("codec").take(12)
                        if (name.isNotBlank() && !name.contains("://")) {
                            val title = if (codec.isBlank()) name else "$name · $codec"
                            add(title to row.optString("url_resolved"))
                        }
                    }
                }
            }) { stations ->
                if (stations.isEmpty()) return@fetch player.message("No stations found.")
                AlertDialog.Builder(this).setTitle("Play station")
                    .setItems(stations.map { it.first }.toTypedArray()) { _, index ->
                        val (name, url) = stations[index]
                        play(url, name)
                    }.show()
            }
        }.show()
}
