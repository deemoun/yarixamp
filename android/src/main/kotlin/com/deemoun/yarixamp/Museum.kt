package com.deemoun.yarixamp

import android.app.AlertDialog
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.text.InputFilter
import android.util.AtomicFile
import android.widget.*
import org.json.JSONObject
import java.io.File

private const val CLASSIC = "2f245e741b6bd4e1a122a28489f0c7b7.wsz"
private const val CLASSIC_SHA256 = "cb2e5361a5208878855ae2c6c4a842df6cb71590b2c4405fe8776258c82e59bb"
private const val PAGE = 12
private const val LIMIT = 8 shl 20
private val keyPattern = Regex("[a-f0-9]{32}\\.(wsz|wal)")
internal data class MuseumRow(val key: String, val name: String)

internal fun museumRows(json: String, modern: Boolean): Pair<List<MuseumRow>, Boolean> {
    val data = JSONObject(json).getJSONObject("data")
    val rows = if (modern) data.getJSONObject("modern_skins").getJSONArray("nodes")
        else data.getJSONArray("search_classic_skins")
    val results = buildList {
        for (i in 0 until minOf(PAGE, rows.length())) {
            val item = rows.optJSONObject(i) ?: continue
            val key = item.optString("md5").lowercase() + if (modern) ".wal" else ".wsz"
            if (!keyPattern.matches(key) || item.opt("nsfw") != false) continue
            val name = item.optString("filename").substringBeforeLast('.').take(52)
                .filter { it.isLetterOrDigit() || it in " -_." }.trim()
            add(MuseumRow(key, name.ifBlank { "Skin" }))
        }
    }
    return results to (rows.length() > PAGE)
}

private val Context.skins get() = getSharedPreferences("skins", Context.MODE_PRIVATE)
private fun Context.archive(key: String): File {
    require(keyPattern.matches(key))
    return File(filesDir, key)
}

private fun MainActivity.applySkin(key: String, bytes: ByteArray? = null, name: String? = null) {
    val app = applicationContext
    downloads.execute {
        val result = runCatching {
            val data = when {
                key.isEmpty() -> byteArrayOf()
                bytes != null -> bytes
                else -> app.archive(key).also { require(it.length() in 1L..LIMIT.toLong()) }.readBytes()
            }
            require(key.isEmpty() || data.isNotEmpty())
            if (key == CLASSIC) {
                val digest = java.security.MessageDigest.getInstance("SHA-256").digest(data)
                require(digest.joinToString("") { "%02x".format(it) } == CLASSIC_SHA256)
            }
            if (bytes != null) {
                check(!app.archive(key).exists())
                val file = AtomicFile(app.archive(key))
                val output = file.startWrite()
                try {
                    output.write(data)
                    file.finishWrite(output)
                } catch (error: Exception) {
                    file.failWrite(output)
                    throw error
                }
            }
            if (!Native.skin(data, key.endsWith(".wal"))) {
                if (bytes != null) app.archive(key).delete()
                error("Invalid skin")
            }
            val prefs = app.skins.edit().putString("active", key)
            if (name != null) prefs.putString(key, name)
            prefs.apply()
        }
        runOnUiThread {
            sprites.clear()
            if (isDestroyed || isFinishing) return@runOnUiThread
            if (result.isFailure) player.message("Cannot apply this skin. Choose another.")
            findViewById<LinearLayout>(R.id.deck).let { deck ->
                for (i in 0 until deck.childCount) deck.getChildAt(i).invalidate()
            }
            findViewById<LinearLayout>(R.id.playlist).getChildAt(0).invalidate()
        }
    }
}

internal fun MainActivity.restoreSkin() {
    val key = skins.getString("active", null) ?: return
    if (key.isNotEmpty()) applySkin(key)
}

internal fun MainActivity.museum(load: (String, Int) -> ByteArray = ::download) {
    val input = EditText(this).apply {
        hint = "Classic skin search"
        setSingleLine()
        filters = arrayOf(InputFilter.LengthFilter(80))
    }
    val installed = skins.all.keys.filter { keyPattern.matches(it) }.map {
        MuseumRow(it, skins.getString(it, null) ?: "Skin")
    }.sortedBy { it.name }
    val list = listOf(MuseumRow("", "Afterglow")) + installed
    val active = skins.getString("active", "")
    val panel = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        addView(input)
        addView(ListView(context).apply {
            adapter = ArrayAdapter(context, android.R.layout.simple_list_item_1,
                list.map { (if (it.key == active) "✓  " else "") + it.name })
        }, LinearLayout.LayoutParams(-1, resources.displayMetrics.heightPixels / 3))
    }
    val dialog = AlertDialog.Builder(this).setTitle("Winamp Skin Museum")
        .setMessage("Installed skins · Hold to remove. Search and WAL browse online.")
        .setView(panel).setNegativeButton("Close", null)
        .setPositiveButton("Search") { _, _ -> museumPage(input.text.toString().trim(), false, 0, load) }
        .setNeutralButton("WAL") { _, _ -> museumPage("", true, 0, load) }.show()
    val rows = panel.getChildAt(1) as ListView
    rows.setOnItemClickListener { _, _, index, _ ->
        dialog.dismiss()
        applySkin(list[index].key)
    }
    rows.setOnItemLongClickListener { _, _, index, _ ->
        val row = list[index]
        if (index > 0) AlertDialog.Builder(this).setMessage("Remove ${row.name}?")
            .setNegativeButton("Cancel", null).setPositiveButton("Remove") { _, _ ->
                dialog.dismiss()
                if (archive(row.key).delete()) {
                    skins.edit().remove(row.key).apply()
                    if (row.key == active) applySkin("")
                } else player.message("Could not remove this skin.")
            }.show()
        true
    }
}

private fun MainActivity.museumPage(query: String, modern: Boolean, offset: Int, load: (String, Int) -> ByteArray) {
    val fields = "md5 filename nsfw"
    val args = "first:${PAGE+1},offset:$offset"
    val gql = if (modern) "{modern_skins($args){nodes{$fields}}}"
        else "{search_classic_skins($args,nsfw:false,query:${JSONObject.quote(query)}){$fields}}"
    fetch({
        val data = load("https://skins.webamp.org/graphql?query=" + Uri.encode(gql), 256 shl 10)
        museumRows(data.decodeToString(), modern)
    }) { (rows, next) ->
        val dialog = AlertDialog.Builder(this).setTitle("Skin Museum · ${offset / PAGE + 1}")
            .setNegativeButton("Close", null)
        if (rows.isEmpty()) dialog.setMessage("No matching skins.")
        else dialog.setItems(rows.map { it.name }.toTypedArray()) { _, i -> preview(rows[i], load) }
        if (next) dialog.setPositiveButton("Next") { _, _ -> museumPage(query, modern, offset + PAGE, load) }
        if (offset > 0) dialog.setNeutralButton("Previous") { _, _ -> museumPage(query, modern, offset - PAGE, load) }
        dialog.show()
    }
}

private fun MainActivity.preview(row: MuseumRow, load: (String, Int) -> ByteArray) {
    val id = row.key.substringBefore('.')
    val installed = skins.contains(row.key)
    val address = "https://r2.webampskins.org/skins/${row.key}"
    fun show(bitmap: Bitmap, archive: ByteArray? = null) {
        AlertDialog.Builder(this).setTitle(row.name).setNegativeButton("Cancel", null)
            .setPositiveButton(if (installed) "Apply" else "Install & apply") { _, _ ->
                when {
                    installed -> applySkin(row.key)
                    archive != null -> applySkin(row.key, archive, row.name)
                    else -> fetch({ load(address, if (row.key == CLASSIC) 128 shl 10 else LIMIT) }) {
                        applySkin(row.key, it, row.name)
                    }
                }
            }.setView(ImageView(this).apply {
                adjustViewBounds = true
                maxHeight = resources.displayMetrics.heightPixels / 2
                setImageBitmap(bitmap)
            }).show()
    }
    if (row.key.endsWith(".wal")) {
        fetch({
            val data = if (installed) archive(row.key).also {
                require(it.length() in 1L..LIMIT.toLong())
            }.readBytes() else load(address, LIMIT)
            spriteBitmap(requireNotNull(Native.walPreview(data))) to data
        }) { (bitmap, data) -> show(bitmap, data) }
        return
    }
    fetch({
        val bytes = load("https://r2.webampskins.org/screenshots/$id.png", 1 shl 20)
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        require(bounds.outWidth in 1..550 && bounds.outHeight in 1..696)
        requireNotNull(BitmapFactory.decodeByteArray(bytes, 0, bytes.size))
    }) { show(it) }
}
