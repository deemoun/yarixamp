package com.deemoun.yarixamp

import android.content.Context
import android.graphics.*
import android.os.SystemClock
import android.view.View
import kotlin.math.log10

// Constructed by Now Playing with its bound playback service.
@android.annotation.SuppressLint("ViewConstructor")
internal class Visualizer(context: Context, private val player: PlaybackService, private val accent: Int) : View(context) {
    private val prefs = player.preferences
    private val density = resources.displayMetrics.density
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.MONOSPACE
        textAlign = Paint.Align.CENTER
        textSize = 13 * density
    }
    private val trace = Path()
    private val segments = FloatArray(19 * 36 * 4)
    private val levels = FloatArray(76)
    private val peaks = FloatArray(19)
    private lateinit var samples: FloatArray
    private var visible = false
    private var pending = false
    private var scheduled = false
    private var last = 0L
    var mode = prefs.getInt("visualMode", 0).coerceIn(0, 2)
        private set
    var palette = prefs.getInt("visualPalette", 0).coerceIn(0, 2)
        private set
    var fps = if (prefs.getInt("visualFps", 30) == 15) 15 else 30
        private set
    private var gradient: Shader? = null
    private var gradientHeight = 0f

    init { configure(mode, palette, fps) }

    fun configure(style: Int, colors: Int, rate: Int) {
        mode = style
        palette = colors
        fps = rate
        samples = FloatArray(when (mode) { 0 -> 19; 1 -> 76; else -> 2 })
        levels.fill(0f)
        peaks.fill(0f)
        gradient = null
        invalidate()
    }

    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        visible = isVisible
        update()
    }

    private fun running() = visible && player.active && !player.paused && player.changed != null

    fun update() {
        if (!running()) {
            if (scheduled) {
                removeCallbacks(request)
                scheduled = false
            }
            if (visible) invalidate()
        } else if (!pending && !scheduled) {
            request.run()
        }
    }

    // At most one read on the playback worker. Never enqueue catch-up frames.
    private val request = Runnable {
        scheduled = false
        if (!running()) return@Runnable
        val buffer = samples
        val start = SystemClock.uptimeMillis()
        pending = true
        player.visualization(buffer) { valid ->
            pending = false
            if (running()) {
                if (valid && samples === buffer) {
                    val dt = (start - last).coerceIn(1, 200) / 1000f
                    last = start
                    for (i in buffer.indices) {
                        val value = buffer[i].takeIf { it.isFinite() } ?: 0f
                        if (mode == 1) {
                            levels[i] = value.coerceIn(-1f, 1f)
                        } else {
                            val level = if (mode == 2) 1 + log10(value.coerceAtLeast(.001f)) / 3 else value
                            levels[i] = maxOf(level.coerceIn(0f, 1f), levels[i] - dt * 1.8f)
                            peaks[i] = maxOf(levels[i], peaks[i] - dt * .48f)
                        }
                    }
                    invalidate()
                }
                schedule(start)
            }
        }
    }

    private fun schedule(start: Long) {
        scheduled = postDelayed(request, (start + 1000 / fps - SystemClock.uptimeMillis()).coerceAtLeast(1))
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) { gradient = null }

    override fun onDraw(canvas: Canvas) {
        val backdrop = alpha < 1f
        val w = width * (if (backdrop) 1f else .88f)
        val h = if (backdrop) height * .52f else minOf(height * .8f, w * 1.4f)
        if (w <= 0 || h <= 0) return
        canvas.translate((width - w) / 2, if (backdrop && height > width) height - h else (height - h) / 2)
        if (gradient == null || gradientHeight != h) {
            gradientHeight = h
            val colors = when (palette) {
                1 -> intArrayOf(0xff48ed77.toInt(), 0xffffde45.toInt(), 0xffff5144.toInt())
                2 -> intArrayOf(0xff8456ff.toInt(), 0xffff61b6.toInt(), 0xffffb457.toInt())
                else -> intArrayOf(0xff4563ef.toInt(), accent, Color.WHITE)
            }
            gradient = LinearGradient(0f, h, if (mode == 0) 0f else w, if (mode == 0) 0f else h,
                colors, null, Shader.TileMode.CLAMP)
        }
        paint.shader = null
        paint.color = 0x253e6999
        paint.strokeWidth = density
        for (i in 0..8) canvas.drawLine(0f, h*i/8, w, h*i/8, paint)
        if (!player.active || player.paused) {
            if (!backdrop) {
                paint.color = Color.WHITE
                canvas.drawText(if (player.paused) "Paused" else "Play a track to start", w/2, h/2, paint)
            }
            return
        }
        paint.color = Color.WHITE
        paint.shader = gradient
        when (mode) {
            0 -> {
                val step = w / 19
                val cell = h / 36
                var n = 0
                for (i in 0..18) {
                    val x = step * (i + .09f)
                    val count = (levels[i] * 35).toInt()
                    for (j in 0..count) {
                        val row = if (j == count) peaks[i] * 35 else j.toFloat()
                        val y = h - cell * (row + .5f)
                        segments[n++] = x
                        segments[n++] = y
                        segments[n++] = x + step * .82f
                        segments[n++] = y
                    }
                }
                paint.strokeWidth = cell * .8f
                canvas.drawLines(segments, 0, n, paint)
            }
            1 -> {
                trace.rewind()
                for (i in levels.indices) {
                    val x = w * i / levels.lastIndex
                    val y = h * (.5f - .49f * levels[i])
                    if (i == 0) trace.moveTo(x, y) else trace.lineTo(x, y)
                }
                paint.style = Paint.Style.STROKE
                paint.strokeJoin = Paint.Join.ROUND
                paint.strokeWidth = 8 * density
                paint.alpha = 40
                canvas.drawPath(trace, paint)
                paint.alpha = 255
                paint.strokeWidth = 2 * density
                canvas.drawPath(trace, paint)
                paint.style = Paint.Style.FILL
            }
            else -> {
                for (i in 0..1) {
                    val y = h * (.37f + .26f * i)
                    paint.shader = null
                    paint.color = Color.WHITE
                    if (!backdrop) canvas.drawText(if (i == 0) "L" else "R", 7*density, y + 5*density, paint)
                    val step = (w - 22*density) / 40
                    for (j in 0..39) {
                        val x = 22*density + step*j
                        paint.shader = gradient
                        paint.alpha = if (j < levels[i]*40 || j == (peaks[i]*39).toInt()) 255 else 32
                        canvas.drawRect(x, y - h*.09f, x + step*.8f, y + h*.09f, paint)
                    }
                }
                paint.shader = null
                paint.color = 0xffb5bfdf.toInt()
                if (!backdrop) for (i in 0..4) canvas.drawText((i*15 - 60).toString(), 22*density + (w - 22*density)*i/4, h*.85f, paint)
            }
        }
    }
}
