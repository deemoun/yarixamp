package com.deemoun.yarixamp

import android.app.AlertDialog
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import java.util.concurrent.Executors
import android.text.InputFilter
import android.util.AtomicFile
import android.widget.*
import org.json.JSONObject
import java.io.File

private const val CLASSIC = "2f245e741b6bd4e1a122a28489f0c7b7.wsz"
private const val CLASSIC_SHA256 = "cb2e5361a5208878855ae2c6c4a842df6cb71590b2c4405fe8776258c82e59bb"
private const val PAGE = 12
private const val LIMIT = 8 shl 20
private val localKey = Regex("[a-f0-9]{64}\\.(wsz|wal)")
private val keyPattern = Regex("[a-f0-9]{32}\\.(wsz|wal)")
internal data class MuseumRow(val key: String, val name: String)

internal fun museumRows(rows: org.json.JSONArray, modern: Boolean): List<MuseumRow> = buildList {
    for (i in 0 until rows.length()) {
        val item = rows.optJSONObject(i) ?: continue
        val key = item.optString("md5").lowercase() + if (modern) ".wal" else ".wsz"
        // The Museum explicitly returns null for unrated WALs. Never accept missing or flagged rows.
        if (!keyPattern.matches(key) || !(item.opt("nsfw") == false ||
                modern && item.has("nsfw") && item.isNull("nsfw"))) continue
        val name = item.optString("filename").substringBeforeLast('.').take(256)
            .filter { it.isLetterOrDigit() || it in " -_." }.trim()
        add(MuseumRow(key, name.ifBlank { "Skin" }))
    }
}

private fun catalog(query: String, load: (String, Int) -> ByteArray): JSONObject {
    val bytes = load("https://skins.webamp.org/graphql?query=" + Uri.encode(query), 256 shl 10)
    val response = JSONObject(bytes.decodeToString())
    require(!response.has("errors"))
    return response.getJSONObject("data")
}

// As on desktop, search the bounded WAL filename index because modern_skins has no query argument.
private fun modernIndex(load: (String, Int) -> ByteArray): List<MuseumRow> {
    val rows = mutableListOf<MuseumRow>()
    for (offset in 0 until 16000 step 1000) {
        check(!Thread.currentThread().isInterrupted)
        val batch = catalog("{modern_skins(first:1000,offset:$offset){count nodes{md5 filename nsfw}}}", load)
            .getJSONObject("modern_skins")
        val count = batch.getInt("count")
        require(count in 0..16000)
        val nodes = batch.getJSONArray("nodes")
        require(nodes.length() <= 1000)
        rows.addAll(museumRows(nodes, true))
        if (offset + 1000 >= count) break
    }
    return rows.distinctBy { it.key }
}

private val Context.skins get() = getSharedPreferences("skins", Context.MODE_PRIVATE)
private fun isSkin(key: String) = keyPattern.matches(key) || localKey.matches(key)

private fun Context.archive(key: String): File {
    require(isSkin(key))
    return File(filesDir, key)
}

private val skinProcess = java.util.UUID.randomUUID().toString()

private fun MainActivity.applySkin(requested: String, bytes: ByteArray? = null, name: String? = null,
    restoring: Boolean = false) {
    val app = applicationContext
    downloads.execute {
        var layout: Wal? = null
        var changed = false
        val attempt = java.util.UUID.randomUUID().toString()
        val result = runCatching {
            if (restoring && app.skins.contains("attempt") && app.skins.all["process"] != skinProcess)
                error("Previous skin load was interrupted")
            // Recover if the process stopped between deleting a skin and saving the selection.
            val missing = bytes == null && requested.isNotEmpty() && !app.archive(requested).exists()
            val key = if (missing) "" else requested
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
            if (key.isNotEmpty()) check(app.skins.edit().putString("attempt", attempt)
                .putString("process", skinProcess).commit())
            val atlas = hashMapOf<String, IntArray>()
            if (!Native.skin(data, key.endsWith(".wal"), atlas)) {
                if (bytes != null) app.archive(key).delete()
                error("Invalid skin")
            }
            if (atlas.isNotEmpty()) layout = Wal(atlas, key.endsWith(".wsz"))
            changed = true
            val prefs = app.skins.edit().putString("active", key)
            if (name != null) prefs.putString(key, name)
            if (missing) prefs.remove(requested)
            check(prefs.commit())
        }
        val fallback = restoring && result.isFailure
        if (fallback) {
            app.record(Incident.SKIN)
            app.skins.edit().putString("active", "").remove("attempt").remove("process").commit()
            changed = Native.skin(byteArrayOf(), false)
            layout = null
        }
        refreshSkin(changed, layout, when {
            fallback -> "Skin could not start. Restored Afterglow."
            result.isFailure -> "Cannot apply this skin. Choose another."
            else -> null
        })
        // Leave the marker in place through binding and the first frame.
        runOnUiThread {
            val root = window.decorView
            root.postOnAnimation {
                root.post {
                    if (app.skins.all["attempt"] == attempt)
                        app.skins.edit().remove("attempt").remove("process").apply()
                }
            }
        }
    }
}

private fun MainActivity.refreshSkin(changed: Boolean, layout: Wal?, error: String?) {
    runOnUiThread {
        sprites.clear()
        if (isDestroyed || isFinishing) return@runOnUiThread
        if (error != null) player.message(error)
        if (changed) bindSkin(layout)
    }
}

internal fun MainActivity.restoreSkin() {
    val key = skins.all["active"] ?: return
    if (key !is String) {
        skins.edit().remove("active").apply()
        record(Incident.SKIN)
    } else if (key.isNotEmpty()) applySkin(key, restoring = true)
}

internal fun MainActivity.museum(load: (String, Int) -> ByteArray = ::download) {
    val installed = skins.all.keys.filter(::isSkin).map {
        MuseumRow(it, skins.all[it] as? String ?: "Skin")
    }.sortedBy { it.name }
    val list = listOf(MuseumRow("", "Afterglow")) + installed
    val active = skins.getString("active", "")
    val dialog = AlertDialog.Builder(this, R.style.OptionsDialog).setTitle("Skins · Hold to remove")
        .setItems(list.map { (if (it.key == active) "✓  " else "") + it.name }.toTypedArray()) { _, index ->
            applySkin(list[index].key)
        }
        .setNegativeButton("Close", null)
        .setPositiveButton("Import") { _, _ ->
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
                putExtra(Intent.EXTRA_LOCAL_ONLY, true)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }, 7)
        }
        .setNeutralButton("Online") { _, _ -> onlineSkins(load) }.show()
    dialog.listView.setOnItemLongClickListener { _, _, index, _ ->
        val row = list[index]
        if (index > 0) AlertDialog.Builder(this).setMessage("Remove ${row.name}?")
            .setNegativeButton("Cancel", null).setPositiveButton("Remove") { _, _ ->
                dialog.dismiss()
                downloads.execute {
                    val file = archive(row.key)
                    var reset = false
                    val removed = runCatching {
                        check(!file.exists() || file.delete())
                        val prefs = skins.edit().remove(row.key)
                        if (skins.getString("active", "") == row.key) {
                            check(Native.skin(byteArrayOf(), false))
                            reset = true
                            prefs.putString("active", "")
                        }
                        check(prefs.commit())
                    }
                    refreshSkin(reset, null, if (removed.isFailure) "Could not remove this skin." else null)
                }
            }.show()
        true
    }
}

internal fun MainActivity.importSkin(uri: Uri) {
    fetch({
        val file = player.library.document(uri)
        val ext = file.extension
        require(ext == "wsz" || ext == "wal")
        val data = requireNotNull(contentResolver.openInputStream(uri)).use { it.readLimited(LIMIT) }
        val hash = java.security.MessageDigest.getInstance("SHA-256").digest(data)
        val key = hash.joinToString("") { "%02x".format(it) } + ".$ext"
        val name = file.name.substringBeforeLast('.').filterNot { it.isISOControl() }.trim().take(52)
        Triple(MuseumRow(key, name.ifBlank { "Skin" }), skinPreview(data, ext == "wal", name), data)
    }, "Choose a valid WSZ or WAL skin up to 8 MiB.") { (row, bitmap, data) ->
        showPreview(row, bitmap, data)
    }
}

private fun MuseumRow.downloadArchive(load: (String, Int) -> ByteArray): ByteArray {
    require(keyPattern.matches(key))
    return load("https://r2.webampskins.org/skins/$key", if (key == CLASSIC) 128 shl 10 else LIMIT)
}

private fun MainActivity.showPreview(row: MuseumRow, bitmap: Bitmap, data: ByteArray?,
                                     load: (String, Int) -> ByteArray = ::download,
                                     onApply: () -> Unit = {}) {
    val installed = skins.contains(row.key)
    AlertDialog.Builder(this).setTitle(row.name.take(52)).setNegativeButton("Cancel", null)
        .setPositiveButton(if (installed) "Apply" else "Install & apply") { _, _ ->
            fun install(bytes: ByteArray?) {
                onApply()
                if (installed) applySkin(row.key) else applySkin(row.key, bytes, row.name)
            }
            if (installed || data != null) install(data)
            else fetch({ row.downloadArchive(load) }) { install(it) }
        }.setView(ImageView(this).apply {
            adjustViewBounds = true
            contentDescription = row.name
            scaleType = ImageView.ScaleType.FIT_CENTER
            setImageBitmap(bitmap)
            drawable.isFilterBitmap = false
        }).show()
}

private fun screenshot(row: MuseumRow, load: (String, Int) -> ByteArray): Bitmap {
    val id = row.key.substringBefore('.')
    val bytes = load("https://r2.webampskins.org/screenshots/$id.png", 1 shl 20)
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    require(bounds.outWidth in 1..550 && bounds.outHeight in 1..696)
    return requireNotNull(BitmapFactory.decodeByteArray(bytes, 0, bytes.size))
}

private fun MainActivity.onlineSkins(load: (String, Int) -> ByteArray) {
    fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()
    val panel = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(10), dp(6), dp(10), dp(6))
    }
    val formats = LinearLayout(this)
    val search = LinearLayout(this)
    val pages = LinearLayout(this)
    fun button(parent: LinearLayout, label: Int) = Button(this).apply {
        setText(label)
        minHeight = dp(48)
        parent.addView(this, LinearLayout.LayoutParams(0, -2, 1f))
    }
    val classic = button(formats, R.string.skin_classic)
    val modern = button(formats, R.string.skin_modern)
    val input = EditText(this).apply {
        setHint(R.string.skin_search)
        contentDescription = hint
        setSingleLine()
        filters = arrayOf(InputFilter.LengthFilter(80))
        imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        search.addView(this, LinearLayout.LayoutParams(0, -2, 2f))
    }
    val submit = button(search, R.string.search)
    val status = TextView(this).apply {
        setText(R.string.skin_prompt)
        setPadding(dp(6), 0, dp(6), dp(6))
        accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
    }
    val grid = GridView(this).apply {
        columnWidth = dp(144)
        numColumns = GridView.AUTO_FIT
        horizontalSpacing = dp(6)
        verticalSpacing = dp(6)
        stretchMode = GridView.STRETCH_COLUMN_WIDTH
    }
    val previous = button(pages, R.string.previous)
    val next = button(pages, R.string.next)
    val close = button(pages, R.string.close)
    panel.addView(adaptiveColumns(this).apply {
        addView(formats)
        addView(search)
    })
    panel.addView(status)
    panel.addView(grid, LinearLayout.LayoutParams(-1, 0, 1f))
    panel.addView(pages)
    val dialog = android.app.Dialog(this, R.style.OptionsDialog)
    dialog.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE)
    dialog.setContentView(panel)
    dialog.window?.setLayout(-1, -1)
    val workers = Executors.newFixedThreadPool(2)
    val pending = mutableListOf<java.util.concurrent.Future<*>>()
    dialog.setOnDismissListener { workers.shutdownNow() }
    close.setOnClickListener { dialog.dismiss() }
    var index: List<MuseumRow>? = null
    var wal = false
    var term = ""
    var offset = 0
    previous.isEnabled = false
    next.isEnabled = false

    fun page(isWal: Boolean, query: String, start: Int) {
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(input.windowToken, 0)
        val cached = index
        fetch({
            if (isWal) {
                val all = cached ?: modernIndex(load)
                val words = query.split(Regex("[_\\s]+"))
                val matches = all.asSequence().filter { row -> words.all { row.name.contains(it, true) } }
                    .drop(start).take(PAGE + 1).toList()
                Triple(matches.take(PAGE), matches.size > PAGE, all)
            } else {
                val args = "first:${PAGE + 1},offset:$start,nsfw:false,query:${JSONObject.quote(query)}"
                val rows = catalog("{search_classic_skins($args){md5 filename nsfw}}", load)
                    .getJSONArray("search_classic_skins")
                require(rows.length() <= PAGE + 1)
                val more = rows.length() > PAGE
                if (more) rows.remove(PAGE)
                Triple(museumRows(rows, false), more, cached)
            }
        }, getString(R.string.skin_page_error),
            retry = { page(isWal, query, start) }) { (rows, more, all) ->
            if (!dialog.isShowing) return@fetch
            pending.forEach { it.cancel(true) }
            pending.clear()
            index = all
            wal = isWal
            term = query
            offset = start
            classic.isSelected = !wal
            modern.isSelected = wal
            classic.setTextColor(if (wal) 0xffc4cbed.toInt() else 0xff55fafa.toInt())
            modern.setTextColor(if (wal) 0xff55fafa.toInt() else 0xffc4cbed.toInt())
            previous.isEnabled = start > 0
            next.isEnabled = more
            status.text = if (rows.isEmpty()) getString(R.string.skin_empty)
                else getString(if (wal) R.string.skin_modern_page else R.string.skin_classic_page, start / PAGE + 1)
            val images = mutableMapOf<String, Bitmap>()
            val cards = object : ArrayAdapter<MuseumRow>(this, 0, rows) {
                override fun getView(position: Int, convert: View?, parent: ViewGroup): View {
                    val row = rows[position]
                    val card = convert as? LinearLayout ?: LinearLayout(context).apply {
                        orientation = LinearLayout.VERTICAL
                        setBackgroundColor(0xff10152c.toInt())
                        addView(ImageView(context), -1, dp(68))
                        addView(TextView(context).apply {
                            setPadding(dp(8), dp(6), dp(8), dp(6))
                            maxLines = 2
                            ellipsize = android.text.TextUtils.TruncateAt.END
                            minHeight = dp(48)
                            gravity = android.view.Gravity.CENTER_VERTICAL
                        })
                    }
                    val image = card.getChildAt(0) as ImageView
                    val bitmap = images[row.key]
                    image.visibility = if (isWal) View.GONE else View.VISIBLE
                    image.setImageBitmap(bitmap)
                    (card.getChildAt(1) as TextView).text = row.name.replace('_', ' ')
                    return card
                }
            }
            grid.adapter = cards
            grid.setOnItemClickListener { _, _, i, _ ->
                val row = rows[i]
                val bitmap = images[row.key]
                if (!isWal && bitmap != null) {
                    showPreview(row, bitmap, null, load, dialog::dismiss)
                } else {
                    val installed = skins.contains(row.key)
                    fetch({
                        val data = if (installed) archive(row.key).inputStream().use { it.readLimited(LIMIT) }
                            else row.downloadArchive(load)
                        skinPreview(data, isWal, row.name) to data
                    }, getString(R.string.skin_preview_error)) { (preview, data) ->
                        showPreview(row, preview, data, load, dialog::dismiss)
                    }
                }
            }
            if (!isWal) for (row in rows) pending += workers.submit {
                val bitmap = runCatching { screenshot(row, load) }.getOrNull() ?: return@submit
                runOnUiThread {
                    if (dialog.isShowing && grid.adapter === cards) {
                        images[row.key] = bitmap
                        cards.notifyDataSetChanged()
                    }
                }
            }
        }
    }
    classic.setOnClickListener { page(false, input.text.toString().trim(), 0) }
    modern.setOnClickListener { page(true, input.text.toString().trim(), 0) }
    submit.setOnClickListener { page(wal, input.text.toString().trim(), 0) }
    input.setOnEditorActionListener { _, action, event ->
        when {
            action == EditorInfo.IME_ACTION_SEARCH -> submit.performClick()
            event?.keyCode == android.view.KeyEvent.KEYCODE_ENTER ->
                event.action != android.view.KeyEvent.ACTION_UP || submit.performClick()
            else -> false
        }
    }
    previous.setOnClickListener { page(wal, term, offset - PAGE) }
    next.setOnClickListener { page(wal, term, offset + PAGE) }
    dialog.show()
    page(false, "", 0)
}
