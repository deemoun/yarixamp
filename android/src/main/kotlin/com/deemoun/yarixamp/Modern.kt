package com.deemoun.yarixamp

import android.graphics.*
import kotlin.math.roundToInt

// Match crates/desktop/src/view/modern.rs. Draw only the bounded bitmap regions from the WAL reader.
internal class Modern(atlas: Map<String, IntArray>) {
    private val parts = atlas.mapValues { spriteBitmap(it.value) }
    val crossfadeRow = "drawer.eq.button.crossfade" in parts
    private val paint = Paint().apply { isFilterBitmap = false }
    private val tiles = mutableMapOf<String, BitmapShader>()

    companion object {
        const val WIDTH = 354
        const val HEIGHT = 164
        val bands = intArrayOf(99, 151, 169, 187, 205, 223, 241, 259, 277, 295, 313)
        val menu = listOf("file", "play", "options", "view", "help")
        val edges = intArrayOf(5, 36, 71, 122, 160, 197)
        val transport = listOf("previous", "play", "pause", "stop", "next")
    }

    private fun Canvas.part(id: String, x: Int, y: Int, width: Int = 0, height: Int = 0) {
        val bitmap = parts[id] ?: return
        if (width == 0) {
            drawBitmap(bitmap, x.toFloat(), y.toFloat(), paint)
            return
        }
        save()
        translate(x.toFloat(), y.toFloat())
        paint.shader = tiles.getOrPut(id) { BitmapShader(bitmap, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT) }
        drawRect(0f, 0f, width.toFloat(), height.toFloat(), paint)
        paint.shader = null
        restore()
    }

    private fun Canvas.text(value: String, x: Int, y: Int, size: Int = 9) {
        paint.color = 0xff172642.toInt()
        paint.textSize = size.toFloat()
        paint.isAntiAlias = true
        drawText(value, x.toFloat(), y.toFloat(), paint)
        paint.isAntiAlias = false
    }

    private fun Canvas.title(value: String) {
        part("wasabi.frame.top.left", 0, 0)
        part("wasabi.frame.top", 10, 0, 334, 18)
        part("wasabi.frame.top.right", 344, 0)
        paint.textSize = 10f
        paint.isAntiAlias = true
        val left = (WIDTH - paint.measureText(value)) / 2
        paint.color = 0xffa0a9bb.toInt()
        for (y in intArrayOf(5, 11)) {
            drawRect(24f, y.toFloat(), left - 7, y + 1f, paint)
            drawRect(WIDTH - left + 7, y.toFloat(), 330f, y + 1f, paint)
        }
        paint.color = Color.WHITE
        drawText(value, left, 12f, paint)
        paint.isAntiAlias = false
    }

    fun playlist(canvas: Canvas) = with(canvas) {
        title("PLAYLIST EDITOR")
        part("wasabi.button.exit", 337, 4)
        part("player.pl.topleft", 0, 18)
        part("player.pl.topcenter", 6, 18, 342, 5)
        part("player.pl.topright", 348, 18)
    }

    private fun state(on: Boolean) = if (on) "on" else "off"

    fun player(canvas: Canvas, status: String, position: Int, duration: Int, frame: FloatArray,
               mix: FloatArray, shuffle: Boolean, repeat: Boolean, drawer: Boolean, playlist: Boolean,
               kbps: Int = 0, rate: Int = 0) = with(canvas) {
        drawColor(0xff9098aa.toInt())
        title("WINAMP")
        part("wasabi.button.exit", 337, 4)
        part("wasabi.menubar.left", 0, 18)
        part("wasabi.menubar.center", 5, 18, 304, 17)
        part("wasabi.menubar.right", 309, 18)
        menu.forEachIndexed { i, name ->
            val key = "button.menu.$name"
            if (key in parts) part(key, edges[i], 18)
            else text(name.replaceFirstChar { it.uppercase() }, edges[i] + 5, 30, 10)
        }
        part("player.main.left", 0, 35)
        part("player.main.center", 180, 35, 84, 126)
        part("player.main.right", 264, 35)
        part("player.main.bg2.left", 138, 130)
        part("player.main.bg2.center", 198, 130, 66, 31)
        part("player.main.bg2.right", 264, 130)
        for (prefix in listOf("player.display.bg", "player.display")) {
            part("$prefix.left", 5, 38)
            part("$prefix.center", 65, 38, 185, 67)
            part("$prefix.right", 250, 38)
        }
        part("player.status.$status", 24, 53)
        val seconds = position.coerceAtLeast(0) / 1000
        val clock = (seconds / 60).toString().padStart(2, '0') + ":" + (seconds % 60).toString().padStart(2, '0')
        paint.color = Color.WHITE
        clock.take(6).forEachIndexed { i, digit ->
            val x = 33f + 11 * i
            if (digit == ':') {
                drawRect(x + 4, 60f, x + 6, 62f, paint)
                drawRect(x + 4, 67f, x + 6, 69f, paint)
            } else {
                save()
                clipRect(x, 54f, x + 13, 74f)
                parts["bitmapfont.player.bignum"]?.let { drawBitmap(it, x - (digit - '0') * 13, 34f, paint) }
                restore()
            }
        }
        part("player.songinfo.kbps", 101, 55)
        part("player.songinfo.khz", 151, 55)
        if (kbps > 0) label(kbps.toString(), 124, 63, 8)
        if (rate > 0) label((rate / 1000).toString(), 174, 63, 8)
        part("player.songinfo.stereomono", 101, 65)
        part("player.songinfo.eq.${state(mix[2] != 0f)}", 194, 55)
        part("player.visualization.background", 211, 50)
        paint.color = 0xffc6eaff.toInt()
        for (i in 0..18) {
            val x = 216f + i * 4
            drawRect(x, 78f - frame[2+i].coerceIn(0f, 1f) * 24, x + 3, 78f, paint)
        }
        part("player.visualization.overlay", 211, 50)
        part("player.display.left.overlay", 5, 38)
        part("player.display.right.overlay", 289, 38)
        fun mode(name: String, y: Int, x: Int, enabled: Boolean) {
            part("player.songinfo.$name.${state(enabled)}", x, 65)
            part("player.button.$name.bg", 310, y)
            part("player.button.$name", 314, y + 4)
            part("player.led.${state(enabled)}", 335, y + 4)
        }
        mode("repeat", 53, 177, repeat)
        mode("shuffle", 76, 192, shuffle)
        part("player.seekbar.left", 6, 110)
        part("player.seekbar.center", 16, 110, 233, 13)
        part("player.seekbar.right", 249, 110)
        if (duration > 0) {
            val n = (218f * position / duration).coerceIn(0f, 218f).roundToInt()
            paint.color = 0xff79abfa.toInt()
            drawRect(10f, 115f, 10f + n, 118f, paint)
            part("player.button.seek", 6 + n, 110)
        }
        part("player.button.mlpl.bg", 260, 104)
        part("player.button.eject", 268, 110)
        part(if (playlist) "player.button.pl.active" else "player.button.pl", 294, 110)
        part("player.button.ml", 320, 110)
        transport.forEachIndexed { i, id ->
            part("player.button.$id.bg", 4 + 30 * i, 128)
            part("player.button.$id", 4 + 30 * i, 128)
        }
        part("player.button.status.$status", 34, 128)
        part("player.button.mute.bg", 160, 134)
        part("player.button.mute.${state(mix[0] == 0f)}", 164, 139)
        part("player.volume.bg", 183, 135)
        val volume = (65 * mix[0]).roundToInt()
        paint.color = 0xff6395d6.toInt()
        drawRect(185f, 150f, 192f + volume, 152f, paint)
        part("player.button.volume", 183 + volume, 145)
        part("player.button.bolt.bg", 323, 136)
        part("player.button.bolt", 323, 136)
        part("drawer.button.close.bg", 274, 149)
        part(if (drawer) "drawer.button.close" else "drawer.button.open", 282, 154)
    }

    fun equalizer(canvas: Canvas, mix: FloatArray, adjusting: Int?, fade: Int) = with(canvas) {
        part("drawer.main.left", 0, 0)
        part("drawer.main.center", 20, 0, 314, 116)
        part("drawer.main.right", 334, 0)
        part("drawer.eq.bg", 17, 4)
        part("drawer.eq.txtoverlay.dark", 17, 4)
        part("drawer.eq.txtoverlay.bright", 17, 86)
        part("drawer.eq.balance.bg", 22, 5)
        part("drawer.eq.button.balance", 18 + ((mix[1]+1)*27).roundToInt(), 13)
        if (crossfadeRow) {
            part("drawer.eq.button.crossfade", 25, 30)
            part("player.led.${state(fade > 0)}", 44, 28)
            part("drawer.eq.crossfade.display", 68, 30)
            paint.color = Color.WHITE
            paint.textSize = 8f
            drawText(fade.toString(), 69f, 38f, paint)
        }
        part("drawer.eq.button.on", if (crossfadeRow) 33 else 28, if (crossfadeRow) 51 else 31)
        part("player.led.${state(mix[2] != 0f)}", if (crossfadeRow) 53 else 57, if (crossfadeRow) 49 else 27)
        // Android has a manual reset where the original drawer shows AUTO.
        val top = if (crossfadeRow) 64f else 52f
        paint.color = 0xffeff2fa.toInt()
        drawRoundRect(29f, top, 66f, top + 11, 4f, 4f, paint)
        text("RESET", 34, top.toInt() + 9)
        part("drawer.eq.button.presets", if (crossfadeRow) 33 else 28, if (crossfadeRow) 79 else 74)
        bands.forEachIndexed { i, x ->
            part("player.main.eq.button", x, 5 + ((12 - mix[3+i]) * 57 / 24).roundToInt())
        }
        text("EQUALIZER", 26, 108)
        text("OPTIONS", 111, 108)
        text(if (adjusting == null) "SKINS" else "${mix[3+adjusting]} dB", 187, 108)
        part("drawer.button.close.bg", 274, 99)
        part("drawer.button.close", 282, 104)
    }
}
