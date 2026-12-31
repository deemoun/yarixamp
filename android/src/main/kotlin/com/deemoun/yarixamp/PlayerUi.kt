package com.deemoun.yarixamp

import android.content.Context
import android.graphics.Bitmap
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.Drawable
import android.net.Uri
import android.os.Build
import android.text.TextUtils
import android.util.LruCache
import android.view.Gravity
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.util.concurrent.Executors
import java.util.concurrent.Future
import kotlin.math.roundToInt

internal fun Context.dp(value: Int) = (value * resources.displayMetrics.density).roundToInt()

internal fun LinearLayout.fitButtons(bar: Int, available: Int, compact: Boolean) {
    if (layoutParams.height != bar) layoutParams = layoutParams.apply { height = bar }
    for (i in 0 until childCount) {
        val button = getChildAt(i) as? Button ?: continue
        val label = button.contentDescription.toString()
        val icon = button.compoundDrawables[1]?.bounds?.height() ?: 0
        val height = icon + button.compoundDrawablePadding + button.lineHeight
        val fits = !compact && button.id != R.id.settings && height + context.dp(4) <= bar &&
            button.paint.measureText(label) + context.dp(8) <= available / 3
        val text = if (fits) label else ""
        if (button.text != text) button.text = text
        val inset = ((bar - if (fits) height else icon) / 2).coerceAtLeast(0)
        if (button.paddingTop != inset) button.setPadding(0, inset, 0, inset)
    }
}

// Keep queued cover reads away from playback, checkpoints and library scans.
internal class QueueCovers {
    private val worker = Executors.newSingleThreadExecutor()
    private val cache = object : LruCache<Uri, Artwork>(4 * 1024 * 1024) {
        override fun sizeOf(key: Uri, value: Artwork) = 4096 + (value.bitmap?.allocationByteCount ?: 0)
    }

    fun load(row: TrackLabel, uri: Uri): Future<*>? {
        val cached = cache.get(uri)
        row.cover(cached?.bitmap)
        if (cached != null || worker.isShutdown) return null
        val resolver = row.context.applicationContext.contentResolver
        return worker.submit {
            val art = cache.get(uri) ?: runCatching { resolver.artwork(uri) }.getOrNull()
                ?: Artwork(null, null, null, null)
            cache.put(uri, art)
            row.post { if (!worker.isShutdown && row.uri == uri) row.cover(art.bitmap) }
        }
    }

    fun close() {
        worker.shutdownNow()
        cache.evictAll()
    }
}

// QueueEditor also uses this TextView as its draggable row label.
internal class TrackLabel(context: Context) : TextView(context) {
    var uri: Uri? = null
        private set
    private var job: Future<*>? = null

    init {
        setSingleLine()
        ellipsize = TextUtils.TruncateAt.MIDDLE
        gravity = Gravity.CENTER_VERTICAL
        compoundDrawablePadding = context.dp(12)
    }

    private fun Drawable.sized(dp: Int) = apply {
        val size = context.dp(dp)
        setBounds(0, 0, size, size)
    }

    fun cover(bitmap: Bitmap?) {
        val icon = if (bitmap != null) BitmapDrawable(resources, bitmap).sized(36)
            else context.getDrawable(R.drawable.ic_track)?.mutate()?.sized(36)?.apply {
                setTint(currentTextColor)
                alpha = 175
            }
        setCompoundDrawablesRelative(icon, null, compoundDrawablesRelative[2], null)
    }

    fun bind(covers: QueueCovers, source: Uri?, state: String?, active: Boolean, paused: Boolean) {
        val status = when {
            state == null -> null
            active && !paused -> R.drawable.ic_output
            paused -> R.drawable.ic_pause
            else -> R.drawable.ic_play
        }
        val icon = status?.let { context.getDrawable(it)?.mutate()?.sized(20)?.apply { setTint(currentTextColor) } }
        setCompoundDrawablesRelative(compoundDrawablesRelative[0], null, icon, null)
        if (Build.VERSION.SDK_INT >= 30) stateDescription = state
        else contentDescription = state?.let { "$text, $it" }
        if (source == uri) {
            val left = compoundDrawablesRelative[0]
            if (left !is BitmapDrawable) left?.setTint(currentTextColor)
            return
        }
        job?.cancel(false)
        uri = source
        if (source == null) setCompoundDrawablesRelative(null, null, icon, null)
        else job = covers.load(this, source)
    }
}
