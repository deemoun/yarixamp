package com.deemoun.yarixamp

import android.graphics.*
import kotlin.math.roundToInt

internal fun readable(background: Int, preferred: Int): Int {
    val bg = Color.luminance(background) + .05f
    val fg = Color.luminance(preferred) + .05f
    return when {
        maxOf(bg, fg) >= 4.5f * minOf(bg, fg) -> preferred
        bg > .23f -> Color.BLACK
        else -> Color.WHITE
    }
}

// Use the archive's list colors for the Android-only controls as well.
internal class Wal(atlas: HashMap<String, IntArray>, val classic: Boolean = false) {
    private val colors = atlas.remove("@colors")!!
    val modern = if ("player.main.left" in atlas) Modern(atlas) else null
    val classicPro = if ("mainframe" in atlas) ClassicPro(atlas, colors[1]) else null
    val fixed = classicPro ?: if ("base" in atlas) FixedPlayer(atlas) else null
    val background = colors[0]
    val text = readable(background, colors[1])
    val selection = if (colors[3] == background) text else colors[3]
    val current = readable(selection, colors[2])
    val surface = classicPro?.surface ?: if (modern != null) 0xffd5dbe8.toInt() else Color.argb(255,
        (Color.red(background)*3 + Color.red(colors[2]))/4,
        (Color.green(background)*3 + Color.green(colors[2]))/4,
        (Color.blue(background)*3 + Color.blue(colors[2]))/4)
    val ink = readable(surface, 0xff172642.toInt())
    private val scaleLabels = bands.map { it.replace(" Hz", "").replace(" kHz", "k") }
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }

    fun header(canvas: Canvas) = with(canvas) {
        drawColor(surface)
        paint.color = ink
        paint.alpha = 90
        drawRect(12f, 10f, 100f, 11f, paint)
        drawRect(174f, 10f, 245f, 11f, paint)
        paint.color = ink
        paint.textSize = 10f
        drawText("PLAYLIST", 137f, 14f, paint)
        paint.textSize = 15f
        drawText("×", 261f, 15f, paint)
    }

    fun equalizer(canvas: Canvas, mix: FloatArray, adjusting: Int?) = with(canvas) {
        drawColor(surface)
        paint.color = ink
        paint.textSize = 10f
        drawText(if (adjusting == null) "EQUALIZER" else "${bands[adjusting]}   ${mix[3+adjusting]} dB", 137f, 11f, paint)
        paint.textSize = 15f
        drawText("×", 261f, 12f, paint)
        paint.textSize = 9f
        drawText(if (mix[2] != 0f) "ON" else "OFF", 22f, 29f, paint)
        drawText("RESET", 64f, 29f, paint)
        drawText("PRESETS", 238f, 29f, paint)
        if (fixed != null) {
            drawText("L", 97f, 29f, paint)
            drawText("R", 177f, 29f, paint)
            drawRoundRect(106f, 25f, 168f, 27f, 1f, 1f, paint)
            drawCircle(137f + mix[1] * 31, 26f, 4f, paint)
        }
        paint.textSize = 8f
        lanes.forEachIndexed { i, left ->
            val x = left + 7f
            val y = 58.5f - mix[3+i] * 52 / 24
            paint.color = background
            drawRoundRect(x-2, 33f, x+2, 86f, 2f, 2f, paint)
            paint.color = ink
            paint.alpha = 120
            drawRoundRect(x-2, y, x+2, 86f, 2f, 2f, paint)
            paint.color = ink
            drawRoundRect(x-6, y-3, x+6, y+3, 2f, 2f, paint)
            paint.color = surface
            drawRect(x-3, y-.5f, x+3, y+.5f, paint)
            paint.color = ink
            drawText(scaleLabels[i], x, 105f, paint)
        }
    }
}

internal interface WalPlayer {
    val boxes: Map<String, Rect>
    val width: Int
    val height: Int
    val sharedPlay get() = false
    val volumeBottom get() = 0f
    fun travel(id: String): Int
    fun draw(canvas: Canvas, title: String, playing: Boolean, position: Int, duration: Int,
             frame: FloatArray, mix: FloatArray, shuffle: Boolean, repeat: Boolean, eq: Boolean,
             playlist: Boolean, font: Int, size: Int, marquee: Boolean)
}

internal class FixedPlayer(atlas: Map<String, IntArray>) : WalPlayer {
    override val boxes = atlas.filterKeys { it.startsWith("@") }.mapKeys { it.key.drop(1) }.mapValues { (_, b) ->
        Rect(b[0], b[1], b[0]+b[2], b[1]+b[3])
    }
    private val parts = atlas.filterKeys { !it.startsWith("@") }.mapValues { spriteBitmap(it.value) }
    private val base = parts.getValue("base")
    override val width = base.width
    override val height = base.height
    override val sharedPlay = boxes.getValue("play").contains(boxes.getValue("pause").centerX(), boxes.getValue("pause").centerY())
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    // Panel.slider uses negative travel for upward vertical tracks.
    override fun travel(id: String): Int {
        val box = boxes.getValue(id)
        val thumb = parts.getValue(id)
        return if (box.width() == thumb.width) thumb.height - box.height() else box.width() - thumb.width
    }
    override val volumeBottom = boxes.getValue("volume").height() - parts.getValue("volume").height / 2f

    private fun color(rect: Rect) = readable(base.getPixel(rect.centerX(), rect.centerY()), Color.WHITE)

    override fun draw(canvas: Canvas, title: String, playing: Boolean, position: Int, duration: Int,
             frame: FloatArray, mix: FloatArray, shuffle: Boolean, repeat: Boolean, eq: Boolean,
             playlist: Boolean, font: Int, size: Int, marquee: Boolean): Unit = with(canvas) {
        drawBitmap(base, 0f, 0f, null)
        for ((id, box) in boxes) {
            if (sharedPlay && (id == "play" && playing || id == "pause" && !playing)) continue
            val active = when (id) {
                "eq" -> eq
                "pl" -> playlist
                "repeat" -> repeat
                "shuffle" -> shuffle
                "mute" -> mix[0] == 0f
                else -> false
            }
            val bitmap = parts[if (active) "$id.on" else id] ?: parts[id] ?: continue
            val offset = when (id) {
                "seek" -> if (duration > 0) travel(id) * (position.toFloat() / duration).coerceIn(0f,1f) else 0f
                "volume" -> travel(id) * mix[0]
                else -> 0f
            }
            if (id == "volume" && travel(id) < 0) {
                drawBitmap(bitmap, box.left.toFloat(), box.top + (offset - travel(id)).roundToInt().toFloat(), null)
            } else drawBitmap(bitmap, box.left + offset.roundToInt().toFloat(), box.top.toFloat(), null)
        }
        val label = boxes.getValue("title")
        trackTitle(title, position, font, size, marquee, box = label, color = color(label))
        boxes["time"]?.let { box ->
            paint.color = color(box)
            paint.textSize = minOf(box.height() * .72f, box.width() / 3.6f)
            drawText("%02d:%02d".format(position / 60000, position / 1000 % 60),
                box.exactCenterX(), box.exactCenterY() + paint.textSize * .35f, paint)
        }
        boxes["vis"]?.let { box ->
            paint.color = color(box)
            val step = box.width() / 19f
            for (i in 0..18) {
                val x = box.left + step * i
                drawRect(x, box.bottom-box.height()*frame[2+i].coerceIn(0f,1f), x+step*.75f, box.bottom.toFloat(), paint)
            }
        }
    }
}
