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

internal fun Canvas.toggle(key: String, enabled: Boolean, x: Int, y: Int) =
    sprite(key + if (enabled) "_ON" else "_OFF", x, y)

// Draw in skin pixels. Give each control a separate, larger Android touch and accessibility node.
internal class Panel(context: Context, attrs: android.util.AttributeSet?) : FrameLayout(context, attrs) {
    private var rows = 116
    private var drawSkin: Canvas.() -> Unit = {}

    fun bind(height: Int = 116, draw: Canvas.() -> Unit) {
        rows = height
        drawSkin = draw
    }

    init { setWillNotDraw(false) }

    override fun onMeasure(w: Int, h: Int) {
        val width = MeasureSpec.getSize(w)
        val scale = width / 275f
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
        canvas.scale(width / 275f, height.toFloat() / rows)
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

    fun slider(title: String, box: Rect, range: Int, travel: Int,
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
                val fraction = if (travel < 0) (58.5f - event.y * box.height() / height) / -travel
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

private val titleBounds = Rect()
private val titlePaint = android.text.TextPaint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xff56fafa.toInt() }

internal fun Canvas.trackTitle(title: String, position: Int, font: Int, size: Int, marquee: Boolean) {
    save()
    clipRect(109, 21, 266, 36)
    drawColor(0xff080b19.toInt())
    titlePaint.typeface = musicFont(font)
    titlePaint.textSize = 10f + size.coerceIn(0, 3)
    titlePaint.getTextBounds("Йg", 0, 2, titleBounds)
    val baseline = 28.5f - titleBounds.exactCenterY()
    val text = if (marquee) title else android.text.TextUtils.ellipsize(
        title, titlePaint, 154f, android.text.TextUtils.TruncateAt.END
    ).toString()
    val width = titlePaint.measureText(text)
    val offset = if (marquee && width > 154f) (position.coerceAtLeast(0) / 50f) % (width + 24f) else 0f
    drawText(text, 110.5f + (154f - width).coerceAtLeast(0f) / 2 - offset, baseline, titlePaint)
    if (offset + 156f > width + 24f && offset > 0f) {
        drawText(text, 110.5f - offset + width + 24f, baseline, titlePaint)
    }
    restore()
}

internal fun Canvas.player(title: String, state: String, position: Int, duration: Int,
                           frame: FloatArray, mix: FloatArray, shuffle: Boolean, repeat: Boolean,
                           eq: Boolean, playlist: Boolean, live: Boolean,
                           titleFont: Int, titleSize: Int, marquee: Boolean) {
    sprite("MAIN_BG", 0, 0)
    sprite("TITLEBAR_SEL", 0, 0)
    buttons.forEachIndexed { i, key ->
        sprite(key, if (i == 5) 136 else 16 + 23 * i, if (i == 5) 89 else 88)
    }
    toggle("SHUF", shuffle, 164, 89)
    toggle("REP", repeat, 210, 89)
    toggle("EQ", eq, 219, 58)
    toggle("PL", playlist, 242, 58)
    sprite("VOL_BG_" + (mix[0] * 27).roundToInt(), 107, 57)
    sprite("VOL_THUMB", 107 + (mix[0] * 54).roundToInt(), 58)
    sprite("BAL_BG_" + (abs(mix[1]) * 27).roundToInt(), 177, 57)
    sprite("BAL_THUMB", 177 + ((mix[1] + 1) * 12).roundToInt(), 58)
    sprite("POS_BG", 16, 72)
    if (duration > 0) sprite("POS_THUMB", 16 + (position * 219f / duration).roundToInt(), 72)
    sprite("IND_$state", 26, 28)
    val seconds = position / 1000
    var digits = seconds / 60 * 100 + seconds % 60
    for (x in intArrayOf(90, 78, 60, 48)) {
        sprite("DIGIT_" + (digits % 10), x, 26)
        digits /= 10
    }
    trackTitle(title, position, titleFont, titleSize, marquee)
    ink.color = 0xff080b19.toInt()
    drawRect(109f, 39f, 200f, 51f, ink)
    label(if (live) "LIVE" else if (duration == 0) "LOCAL" else "%d:%02d".format(duration / 60000, duration / 1000 % 60), 110, 49, 8)
    label("VOL " + (100 * mix[0]).roundToInt() + "%", 148, 49, 8)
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
internal fun Panel.transportGestures(service: PlaybackService) {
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
    setOnTouchListener { _, event ->
        if (event.actionMasked == MotionEvent.ACTION_DOWN &&
            (event.y > height * 43f / 116 || !service.preferences.getBoolean("gestures", true))) false
        else detector.onTouchEvent(event)
    }
}
