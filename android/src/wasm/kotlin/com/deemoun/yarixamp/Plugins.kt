package com.deemoun.yarixamp

import android.app.AlertDialog
import android.content.Intent
import android.widget.Button
import android.widget.LinearLayout

internal object Wasm {
    init { System.loadLibrary("yarixamp_android") }
    external fun preview(module: ByteArray?, gains: FloatArray): String?
}

internal fun MainActivity.pluginControls(content: LinearLayout) {
    content.addView(Button(this).apply {
        text = getString(R.string.plugins)
        setOnClickListener { pluginMenu() }
    })
}

internal fun MainActivity.importPlugin(uri: android.net.Uri) = previewWasm(uri)

private val MainActivity.wasmFile get() = android.util.AtomicFile(java.io.File(noBackupFilesDir, "eq.wasm"))

private fun MainActivity.pluginMenu() {
    val items = mutableListOf("Warmth · built in", "Import .wasm…")
    if (wasmFile.baseFile.isFile) items.addAll(listOf("Run installed module", "Remove installed module"))
    AlertDialog.Builder(this).setTitle(R.string.experimental_eq).setItems(items.toTypedArray()) { _, index ->
        when (index) {
            0 -> previewWasm()
            1 -> startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                type = "*/*"
                putExtra(Intent.EXTRA_LOCAL_ONLY, true)
            }, 6)
            2 -> previewWasm(installed = true)
            3 -> confirm("Remove the installed WebAssembly module?", "Remove") {
                onStorage({
                    wasmFile.delete()
                    if (wasmFile.baseFile.exists()) throw PlaylistError("Cannot remove the installed module.")
                }) { player.message("Module removed") }
            }
        }
    }.show()
}

private fun MainActivity.previewWasm(uri: android.net.Uri? = null, installed: Boolean = false) {
    val gains = player.mix.copyOfRange(3, 14)
    onStorage({
        val stream = when {
            uri != null -> contentResolver.openInputStream(uri) ?: throw PlaylistError("Cannot open module.")
            installed -> wasmFile.openRead()
            else -> null
        }
        val bytes = stream?.use { input ->
            val buffer = ByteArray(65537)
            var size = 0
            while (size < buffer.size) {
                val count = input.read(buffer, size, buffer.size - size)
                if (count < 0) break
                if (count == 0) throw PlaylistError("Cannot read module.")
                size += count
            }
            buffer.copyOf(size)
        }
        Wasm.preview(bytes, gains)?.let { throw PlaylistError(it) }
        bytes
    }) { bytes ->
        val action = if (uri == null) "Apply" else "Install and apply"
        val question = if (uri == null) "Enable this EQ curve?" else "Install this module, replacing any previous import, and enable EQ?"
        confirm(question + "\n" + gains.mapIndexed { i, db -> "${bands[i]}   ${"%.2f".format(db)} dB" }.joinToString("\n"), action) {
            if (uri == null) setGains(gains) else onStorage({
                val file = wasmFile
                val out = file.startWrite()
                try {
                    out.write(checkNotNull(bytes))
                    file.finishWrite(out)
                } catch (e: Exception) {
                    file.failWrite(out)
                    throw e
                }
                if (file.baseFile.length() != bytes.size.toLong() || !file.readFully().contentEquals(bytes)) {
                    throw PlaylistError("Cannot verify the installed module. EQ is unchanged.")
                }
            }) { setGains(gains) }
        }
    }
}
