package com.deemoun.yarixamp

import android.content.Context
import android.graphics.*
import android.view.*
import android.widget.*
import kotlin.math.*

internal val sprites = mutableMapOf<String, Bitmap>()
private val ink = Paint().apply { isFilterBitmap = false }
private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
}

internal fun spriteBitmap(p: IntArray) =
    Bitmap.createBitmap(p, 2, p[0], p[0], p[1], Bitmap.Config.ARGB_8888).apply {
        density = Bitmap.DENSITY_NONE
    }

internal fun Canvas.sprite(key: String, x: Int, y: Int) {
    val bitmap = sprites.getOrPut(key) { spriteBitmap(Native.sprite(key)) }
    drawBitmap(bitmap, x.toFloat(), y.toFloat(), ink)
}

internal fun Canvas.label(value: String, x: Int, y: Int, size: Int) {
    textPaint.textSize = size.toFloat()
    textPaint.color = 0xff56fafa.toInt()
    drawText(value, x.toFloat(), y.toFloat(), textPaint)
}

internal fun Canvas.repeatBadge(x: Int, y: Int) {
    textPaint.color = 0xff163a82.toInt()
    drawRect(x.toFloat(), y.toFloat(), x + 10f, y + 10f, textPaint)
    textPaint.color = Color.WHITE
    textPaint.textSize = 10f
    drawText("1", x + 2f, y + 8.5f, textPaint)
}

internal fun Canvas.toggle(key: String, enabled: Boolean, x: Int, y: Int) =
    sprite(key + if (enabled) "_ON" else "_OFF", x, y)

// Draw in skin pixels. Give each control a separate, larger Android touch and accessibility node.
internal class Panel(context: Context, attrs: android.util.AttributeSet?) : FrameLayout(context, attrs) {
    private var columns = 275
    private var rows = 116
    private var drawSkin: Canvas.() -> Unit = {}

    fun bind(height: Int = 116, width: Int = 275, draw: Canvas.() -> Unit) {
        columns = width
        rows = height
        drawSkin = draw
        requestLayout()
        invalidate()
    }

    init { setWillNotDraw(false) }

    override fun onMeasure(w: Int, h: Int) {
        val width = MeasureSpec.getSize(w)
        val scale = width.toFloat() / columns
        for (i in 0 until childCount) {
            val child = getChildAt(i)
            val box = child.tag as Rect
            val params = child.layoutParams as LayoutParams
            params.leftMargin = (box.left * scale).roundToInt()
            params.topMargin = (box.top * scale).roundToInt()
            params.width = (box.right * scale).roundToInt() - params.leftMargin
            params.height = (box.bottom * scale).roundToInt() - params.topMargin
        }
        super.onMeasure(w, MeasureSpec.makeMeasureSpec((rows * scale).roundToInt(), MeasureSpec.EXACTLY))
    }

    override fun onDraw(canvas: Canvas) {
        canvas.save()
        canvas.scale(width.toFloat() / columns, height.toFloat() / rows)
        canvas.drawSkin()
        canvas.restore()
    }

    fun button(title: String, box: Rect, action: () -> Unit) = Button(context).apply {
        contentDescription = title
        tag = box
        background = android.graphics.drawable.RippleDrawable(
            android.content.res.ColorStateList.valueOf(0x665afaff), null,
            android.graphics.drawable.ColorDrawable(Color.WHITE))
        setOnClickListener { action() }
        this@Panel.addView(this)
    }

    fun slider(title: String, box: Rect, range: Int, travel: Int, bottom: Float = 58.5f,
               change: (Int, Boolean) -> Unit): SeekBar {
        val bar = object : SeekBar(context) {
            private val slop = ViewConfiguration.get(context).scaledTouchSlop
            private var downX = 0f
            private var downY = 0f
            private var tap = false

            override fun performClick(): Boolean {
                super.performClick()
                change(progress, true)
                return true
            }

            override fun onTouchEvent(event: MotionEvent): Boolean {
                if (!isEnabled) return false
                if (event.actionMasked == MotionEvent.ACTION_DOWN) {
                    downX = event.x
                    downY = event.y
                    tap = true
                } else if (abs(event.x - downX) > slop || abs(event.y - downY) > slop) {
                    tap = false
                }
                val end = event.actionMasked == MotionEvent.ACTION_UP ||
                    event.actionMasked == MotionEvent.ACTION_CANCEL
                parent.requestDisallowInterceptTouchEvent(!end)
                isPressed = !end
                val fraction = if (travel < 0) (bottom - event.y * box.height() / height) / -travel
                    else (event.x * box.width() / width - (box.width() - travel) / 2f) / travel
                if (event.actionMasked != MotionEvent.ACTION_CANCEL)
                    progress = (max * fraction.coerceIn(0f, 1f)).roundToInt()
                if (tap && event.actionMasked == MotionEvent.ACTION_UP) performClick()
                else change(progress, end)
                return true
            }
        }
        bar.contentDescription = title
        bar.tag = box
        bar.max = range
        bar.thumb = null
        bar.progressDrawable = null
        bar.background = null
        bar.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(b: SeekBar, value: Int, user: Boolean) {
                if (user) change(value, true)
            }
            override fun onStartTrackingTouch(b: SeekBar) {}
            override fun onStopTrackingTouch(b: SeekBar) {}
        })
        addView(bar)
        return bar
    }

}

internal val lanes = intArrayOf(21, 78, 96, 114, 132, 150, 168, 186, 204, 222, 240)
internal val bands = listOf("Preamp", "60 Hz", "170 Hz", "310 Hz", "600 Hz", "1 kHz",
    "3 kHz", "6 kHz", "12 kHz", "14 kHz", "16 kHz")
internal val buttons = listOf("PREV", "PLAY", "PAUSE", "STOP", "NEXT", "EJECT")

private val titleTools = ThreadLocal.withInitial { android.text.TextPaint(Paint.ANTI_ALIAS_FLAG) to Rect() }

internal fun Canvas.trackTitle(title: String, position: Int, font: Int, size: Int, marquee: Boolean, modern: Boolean = false,
                               box: Rect? = null, color: Int = Color.WHITE) {
    save()
    val (titlePaint, titleBounds) = titleTools.get()!!
    val span = box?.width()?.toFloat() ?: if (modern) 275f else 154f
    if (box != null) translate(box.left.toFloat(), box.exactCenterY()-7.5f)
    else if (modern) translate(16f, 83f) else translate(110.5f, 21f)
    clipRect(-1.5f, 0f, span + 1.5f, 15f)
    if (!modern && box == null) drawColor(0xff080b19.toInt())
    titlePaint.color = if (modern || box != null) color else 0xff56fafa.toInt()
    titlePaint.typeface = musicFont(font)
    titlePaint.textSize = 10f + size.coerceIn(0, 3)
    titlePaint.getTextBounds("Йg", 0, 2, titleBounds)
    val baseline = 7.5f - titleBounds.exactCenterY()
    val text = if (marquee) title else android.text.TextUtils.ellipsize(
        title, titlePaint, span, android.text.TextUtils.TruncateAt.END
    ).toString()
    val width = titlePaint.measureText(text)
    val offset = if (marquee && width > span) (position.coerceAtLeast(0) / 50f) % (width + 24f) else 0f
    drawText(text, (span - width).coerceAtLeast(0f) / 2 - offset, baseline, titlePaint)
    if (offset + span + 2f > width + 24f && offset > 0f) {
        drawText(text, width - offset + 24f, baseline, titlePaint)
    }
    restore()
}

private inline fun playerLayers(state: String, position: Int, duration: Int, mix: FloatArray,
                                shuffle: Boolean, repeat: Boolean, eq: Boolean, playlist: Boolean,
                                draw: (String, Int, Int) -> Unit) {
    draw("MAIN_BG", 0, 0)
    draw("TITLEBAR_SEL", 0, 0)
    draw("CLOSE", 264, 3)
    buttons.forEachIndexed { i, key ->
        draw(key, if (i == 5) 136 else 16 + 23 * i, if (i == 5) 89 else 88)
    }
    draw("SHUF" + if (shuffle) "_ON" else "_OFF", 164, 89)
    draw("REP" + if (repeat) "_ON" else "_OFF", 210, 89)
    draw("EQ" + if (eq) "_ON" else "_OFF", 219, 58)
    draw("PL" + if (playlist) "_ON" else "_OFF", 242, 58)
    draw("VOL_BG_" + (mix[0] * 27).roundToInt(), 107, 57)
    draw("VOL_THUMB", 107 + (mix[0] * 54).roundToInt(), 58)
    draw("BAL_BG_" + (abs(mix[1]) * 27).roundToInt(), 177, 57)
    draw("BAL_THUMB", 177 + ((mix[1] + 1) * 12).roundToInt(), 58)
    draw("POS_BG", 16, 72)
    if (duration > 0) draw("POS_THUMB", 16 + (position * 219f / duration).roundToInt(), 72)
    draw("IND_$state", 26, 28)
    val seconds = position / 1000
    var digits = seconds / 60 * 100 + seconds % 60
    for (x in intArrayOf(90, 78, 60, 48)) {
        draw("DIGIT_" + (digits % 10), x, 26)
        digits /= 10
    }
}

// Compose the candidate on the download worker without touching the active sprite cache.
internal fun skinPreview(data: ByteArray, modern: Boolean, name: String = ""): Bitmap {
    val layers = mutableListOf<Triple<String, Int, Int>>()
    playerLayers("PLAY", 83000, 240000, floatArrayOf(.8f, 0f), true, false, true, true) { key, x, y ->
        layers.add(Triple(key, x, y))
    }
    val atlas = hashMapOf<String, IntArray>()
    val parts = requireNotNull(Native.skinPreview(data, modern, layers.map { it.first }.toTypedArray(), atlas))
    if ("base" in atlas || "mainframe" in atlas) {
        val fixed = if ("base" in atlas) FixedPlayer(atlas) else requireNotNull(Wal(atlas).fixed)
        val bitmap = Bitmap.createBitmap(fixed.width, fixed.height, Bitmap.Config.ARGB_8888)
        fixed.draw(Canvas(bitmap), name, false, 83000, 240000, FloatArray(21),
            floatArrayOf(.8f), true, false, true, true, 0, 1, false)
        return bitmap
    }
    if (atlas.isNotEmpty()) {
        val bitmap = Bitmap.createBitmap(Modern.WIDTH, Modern.HEIGHT, Bitmap.Config.ARGB_8888)
        Modern(atlas).player(Canvas(bitmap), "play", 83000, 240000, FloatArray(21),
            floatArrayOf(.8f, 0f, 1f), true, false, true, true)
        if (name.isNotEmpty()) Canvas(bitmap).trackTitle(name, 0, 0, 1, false, true)
        return bitmap
    }
    val bitmap = Bitmap.createBitmap(275, 116, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    layers.forEachIndexed { i, (_, x, y) ->
        canvas.drawBitmap(spriteBitmap(parts[i]), x.toFloat(), y.toFloat(), null)
    }
    if (name.isNotEmpty()) canvas.trackTitle(name, 0, 0, 1, false)
    return bitmap
}

internal fun Canvas.player(title: String, state: String, position: Int, duration: Int,
                           frame: FloatArray, mix: FloatArray, shuffle: Boolean, repeat: Boolean,
                           eq: Boolean, playlist: Boolean, live: Boolean,
                           titleFont: Int, titleSize: Int, marquee: Boolean, kbps: Int) {
    playerLayers(state, position, duration, mix, shuffle, repeat, eq, playlist) { key, x, y -> sprite(key, x, y) }
    trackTitle(title, position, titleFont, titleSize, marquee)
    ink.color = 0xff080b19.toInt()
    drawRect(109f, 39f, 200f, 51f, ink)
    label(if (live) "LIVE" else if (duration == 0) "LOCAL" else "%d:%02d".format(duration / 60000, duration / 1000 % 60), 110, 49, 8)
    label(if (kbps > 0) "$kbps kbps" else "VOL " + (100 * mix[0]).roundToInt() + "%", 148, 49, 8)
    for (i in 0..18) {
        ink.color = if (i < 12) 0xff55e7f1.toInt() else 0xffff4796.toInt()
        drawRect(24f + i * 4, 58f - 14 * frame[i + 2].coerceIn(0f, 1f), 27f + i * 4, 59f, ink)
    }
}

internal fun Canvas.equalizer(mix: FloatArray, adjusting: Int?) {
    sprite("EQ_BG", 0, 0)
    sprite("EQ_TITLE_SEL", 0, 0)
    toggle("EQ_ON", mix[2] != 0f, 14, 18)
    label("RESET", 47, 28, 9)
    sprite("EQ_CLOSE", 264, 3)
    sprite("EQ_GRAPH_BG", 86, 17)
    sprite("EQ_PRESETS", 217, 18)
    if (adjusting != null) {
        label("${bands[adjusting]}   ${mix[3+adjusting]} dB", 89, 30, 10)
    }
    ink.color = 0xff55e7f1.toInt()
    lanes.forEachIndexed { i, x ->
        val t = (12 - mix[3+i]) / 24
        sprite("EQ_SLIDER_BG_" + (27 * t).roundToInt(), x, 38)
        sprite("EQ_SLID_THUMB", x+1, 38 + (52 * t).roundToInt())
        if (i > 1 && adjusting == null) drawLine(86f + (i-2)*12.4f, 26 - mix[i+2]*.7f,
            86f + (i-1)*12.4f, 26 - mix[i+3]*.7f, ink)
    }
}

// No single-tap action. The accessible Previous, Next and Seek controls handle these gestures separately.
@android.annotation.SuppressLint("ClickableViewAccessibility")
internal fun Panel.transportGestures(service: PlaybackService, modern: Boolean, fixed: WalPlayer?) {
    val detector = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onDown(e: MotionEvent) = true
        override fun onDoubleTap(e: MotionEvent): Boolean {
            if (!service.active || service.radioTitle != null) return false
            val delta = if (e.x < width / 2) -10f else 10f
            val seconds = (service.frame[0] + delta).coerceIn(0f, service.frame[1])
            service.seekTo((seconds * 1000).toInt())
            return true
        }
        override fun onFling(start: MotionEvent?, end: MotionEvent, vx: Float, vy: Float): Boolean {
            if (start == null || service.radioTitle != null || abs(vx) < 2 * abs(vy)) return false
            val dx = end.x - start.x
            if (abs(dx) < width / 5f) return false
            service.step(dx > 0)
            return true
        }
    })
    val limit = fixed?.let { it.boxes.getValue("title").bottom.toFloat() / it.height }
        ?: if (modern) 103f / Modern.HEIGHT else 43f / 116
    setOnTouchListener { _, event ->
        if (event.actionMasked == MotionEvent.ACTION_DOWN &&
            (event.y > height * limit || !service.preferences.getBoolean("gestures", true))) false
        else detector.onTouchEvent(event)
    }
}
