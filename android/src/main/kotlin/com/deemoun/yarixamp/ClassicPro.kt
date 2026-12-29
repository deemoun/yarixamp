package com.deemoun.yarixamp

import android.graphics.*
import android.graphics.drawable.BitmapDrawable
import android.os.Build
import android.widget.ListView
import android.widget.Button
import android.widget.RelativeLayout
import kotlin.math.roundToInt

// ClassicPro sheets are validated in skin/wal/layout.rs before any source rectangle is sampled.
internal class ClassicPro(atlas: Map<String, IntArray>, text: Int) : WalPlayer {
    private val parts = atlas.mapValues { spriteBitmap(it.value) }
    private val frame = parts.getValue("mainframe")
    private val controls = parts.getValue("buttons")
    private val sliders = parts.getValue("seekvol")
    private val equalizer = parts.getValue("eq")
    private val components = parts.getValue("comp_but")
    private val window = parts.getValue("suiframe")
    private val source = Rect()
    private val target = Rect()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val two = "tabs" in parts
    private val holo = "title" in parts
    private val aluminum = two && !holo && "overlay" !in parts
    override val sharedPlay get() = two
    val surface = when {
        holo -> frame.getPixel(0,0)
        aluminum -> window.getPixel(26,33)
        else -> frame.getPixel(150,181)
    } or Color.BLACK
    private val display = readable(if (two) surface else frame.getPixel(151, 38), text)
    private val menu = readable(surface, Color.WHITE)
    // Some packs reserve the first row for nearly invisible inactive buttons.
    private val transportY = if (Color.alpha(controls.getPixel(40,13)) < 32 ||
        Color.luminance(controls.getPixel(40,13)) > .55f && Color.luminance(surface) > .9f) 29 else 0
    private val volumeFill = !two && sliders.getPixel(48,86) != 0xffff0080.toInt()
    private val seekThumb = Color.alpha(sliders.getPixel(51,10)) != 0
    private val hasScale = two || (102..119).any { y ->
        (3..25).any { x ->
            val c = equalizer.getPixel(x,y)
            Color.alpha(c) > 128 && kotlin.math.abs(Color.luminance(c) - Color.luminance(surface)) > .32f
        }
    }
    private val labels = bands.map { it.replace(" Hz","").replace(" kHz","k") }
    private val eqText = readable(equalizer.getPixel(286,45).takeIf { Color.alpha(it) > 128 } ?: surface, text)
    override val width = WIDTH
    override val height = 168
    // Fractional tablet scaling can sample the pink gutters between adjacent sprites.
    private val player = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    private val playerCanvas = Canvas(player)
    private val eqPanel = Bitmap.createBitmap(width, EQ_HEIGHT, Bitmap.Config.ARGB_8888)
    private val eqCanvas = Canvas(eqPanel)
    private val scalePaint = Paint(Paint.FILTER_BITMAP_FLAG)
    override val boxes = if (two) buildMap {
        put("title", Rect(if (holo) 110 else 12, 34, 365, 56))
        put("eq", Rect(131,0,179,26))
        put("pl", Rect(179,0,242,26))
        put("ml", Rect(242,0,301,26))
        put("mute", Rect(207,58,252,96))
        put("volume", Rect(252,58,365,96))
        put("seek", Rect(if (holo) 110 else 10,96,367,120))
        val order = when {
            aluminum -> listOf("shuffle","repeat","prev","play","next","stop","eject")
            holo -> listOf("prev","stop","next","eject","shuffle","repeat","play")
            else -> listOf("play","prev","stop","next","eject","shuffle","repeat")
        }
        order.forEachIndexed { i,id -> put(id, Rect(4+i*48,120,52+i*48,168)) }
    } else mapOf(
        "title" to Rect(105, 30, 363, 49),
        "eq" to Rect(131, 0, 179, 26), "pl" to Rect(179, 0, 242, 26),
        "ml" to Rect(242, 0, 301, 26), "mute" to Rect(218, 67, 266, 99),
        "volume" to Rect(268, 69, 365, 99), "seek" to Rect(10, 99, 367, 120),
        "prev" to Rect(7,120,38,165), "play" to Rect(38,120,65,165),
        "pause" to Rect(65,120,92,165), "stop" to Rect(92,120,119,165),
        "next" to Rect(119,120,152,165), "eject" to Rect(211,120,259,165),
        "shuffle" to Rect(259,120,303,165), "repeat" to Rect(303,120,341,165)
    )
    override fun travel(id: String) = boxes.getValue(id).width() - when {
        two -> 0
        id == "seek" -> if (seekThumb) 38 else 0
        else -> if (Color.alpha(sliders.getPixel(87,22)) != 0) 20 else 0
    }

    companion object {
        const val WIDTH = 377
        const val EQ_HEIGHT = 121
        val centers = intArrayOf(13,70,92,114,136,158,180,202,224,246,268)
    }

    private fun Canvas.part(sheet: Bitmap, x: Int, y: Int, w: Int, h: Int,
                            left: Int, top: Int, width: Int = w, height: Int = h) {
        source.set(x,y,x+w,y+h)
        target.set(left,top,left+width,top+height)
        drawBitmap(sheet, source, target, null)
    }

    private fun Canvas.caption(value: String, x: Int, y: Int, color: Int, size: Int = 12) {
        paint.color = color
        paint.textSize = size.toFloat()
        drawText(value,x.toFloat(),y.toFloat(),paint)
    }

    override fun draw(canvas: Canvas, title: String, playing: Boolean, position: Int, duration: Int,
                      frame: FloatArray, mix: FloatArray, shuffle: Boolean, repeat: Boolean, eq: Boolean,
                      playlist: Boolean, font: Int, size: Int, marquee: Boolean) = with(playerCanvas) {
        val clock = "%02d:%02d".format(java.util.Locale.ROOT, position/60000, position/1000%60)
        val fraction = if (duration > 0) (position.toFloat()/duration).coerceIn(0f,1f) else 0f
        if (two) {
            playerTwo(clock, playing, fraction, mix[0], shuffle, repeat)
        } else {
            val sheet = this@ClassicPro.frame
            drawColor(surface)
            part(sheet,0,0,143,100,0,0)
            for (x in 143 until 203 step 10) part(sheet,144,0,10,100,x,0)
            part(sheet,155,0,174,100,203,0)
            part(sheet,0,122,157,68,0,100)
            part(sheet,158,122,10,68,157,100,60)
            part(sheet,169,122,160,68,217,100)
            if (sheet.getPixel(6,3) == Color.YELLOW) part(controls,108,109,17,19,6,3)
            if (sheet.getPixel(304,63) == Color.YELLOW) part(sheet,290,61,10,5,350,61)
            paint.color = surface
            drawRoundRect(130f,3f,291f,23f,5f,5f,paint)
            val digits = parts["numfont.png"]
            if (digits != null && clock.length == 5) {
                clock.forEachIndexed { i, c ->
                    part(digits, if (c == ':') 180 else (c-'0')*15, 31, 15, 31, 20+15*i, 34)
                }
            } else caption(clock,58,57,display,20)
            parts["pb_status.png"]?.let { part(it,0,if (playing) 0 else 17,16,16,209,49) }
            paint.color = display
            for (i in 0..18) {
                val x = 20f + i*6
                drawRect(x, 89f - 17*frame[i+2].coerceIn(0f,1f), x+4, 90f, paint)
            }
            part(controls,258,if (mix[0] == 0f) 81 else 0,39,26,222,72)
            val volume = (mix[0]*travel("volume")).roundToInt()
            if (volumeFill) {
                part(sliders,0,63,97,15,268,81)
                val filled = (97*mix[0]).roundToInt()
                if (filled > 0) part(sliders,0,79,filled,15,268,81)
            }
            part(sliders,77,15,20,15,268+volume,81)
            val seek = (fraction*travel("seek")).roundToInt()
            if (seek > 0) part(sliders,11,21,10,20,10,100,seek)
            part(sliders,33,0,38,20,10+seek,100)
            for (i in 0..4) part(controls,28*i,transportY,27,28,11+27*i,123)
            part(controls,218,81,39,26,217,124)
            part(controls,140,if (shuffle) 81 else 0,40,26,263,124)
            part(controls,181,if (repeat) 81 else 0,36,26,303,124)
        }
        caption("EQ",155,17,menu)
        caption("Playlist",210,17,menu)
        caption("Library",271,17,menu)
        paint.color = menu
        if (eq) drawRect(146f,20f,164f,21f,paint)
        if (playlist) drawRect(190f,20f,230f,21f,paint)
        trackTitle(title, position, font, size, marquee, box = boxes.getValue("title"), color = display)
        canvas.drawBitmap(player, 0f, 0f, scalePaint)
    }

    private fun Canvas.playerTwo(clock: String, playing: Boolean, fraction: Float, volume: Float,
                                 shuffle: Boolean, repeat: Boolean) {
        drawColor(surface)
        val seek = boxes.getValue("seek")
        val filled = (fraction * seek.width()).roundToInt()
        val level = (volume * 113).roundToInt()
        when {
            holo -> {
                part(frame,0,0,50,50,0,0,width,height)
                part(parts.getValue("title"),0,0,32,32,4,1,24,24)
                parts["art"]?.let { part(it,0,0,450,450,12,30,87,87) }
                part(sliders,0,0,10,12,seek.left,106,seek.width(),4)
                if (filled > 0) part(sliders,33,0,32,12,seek.left,106,filled,4)
                part(controls,if (volume == 0f) 363 else 330,0,32,32,214,61)
                val vol = parts.getValue("volume")
                part(vol,0,0,10,8,252,73,113)
                if (level > 0) part(vol,0,9,10,8,252,73,level)
            }
            aluminum -> {
                part(frame,0,0,105,28,0,0)
                part(frame,106,0,10,28,105,0,137)
                part(frame,117,0,135,28,242,0)
                part(frame,255,1,69,17,12,3)
                part(sliders,118,164,10,40,10,30,357,65)
                part(sliders,118,164,10,40,10,95,357,23)
                if (filled > 0) part(sliders,118,41,10,40,10,95,filled,23)
                part(sliders,12,205,3,40,10,30,3,88)
                part(sliders,231,205,3,40,364,30,3,88)
                part(controls,0,0,223,30,4,124,368,40)
                part(controls,371,if (volume == 0f) 128 else 68,17,19,219,69)
                part(controls,393,11,75,8,252,74,113)
                if (level > 0) part(controls,393,104,71,7,252,74,level)
            }
            else -> {
                part(frame,0,122,157,68,0,100,width)
                part(parts.getValue("overlay"),144,0,10,71,0,0,width,96)
                part(controls,193,162,34,34,2,0,26,26)
                part(sliders,11,95,10,8,10,104,357)
                if (filled > 0) part(sliders,33,95,38,8,10,104,filled)
                part(controls,258,if (volume == 0f) 81 else 0,39,26,210,64)
                part(sliders,0,63,97,15,252,69,113)
                if (level > 0) part(sliders,0,79,(volume*97).roundToInt().coerceAtLeast(1),15,252,69,level)
            }
        }
        caption(clock,if (holo) 155 else 70,85,display,22)
        fun control(id: String, x: Int, y: Int, w: Int, h: Int) {
            val cx = boxes.getValue(id).centerX()
            part(controls,x,y,w,h,cx-w/2,144-h/2)
        }
        when {
            holo -> {
                control("play",if (playing) 33 else 0,0,32,32)
                control("prev",99,0,32,32)
                control("next",132,0,32,32)
                control("stop",66,0,32,32)
                control("eject",165,0,32,32)
                control("shuffle",198,if (shuffle) 33 else 0,32,32)
                control("repeat",231,if (repeat) 33 else 0,32,32)
            }
            aluminum -> {
                control("play",95,if (playing) 124 else 32,34,26)
                control("prev",63,34,32,23)
                control("next",129,34,32,23)
                control("stop",161,36,29,19)
                control("eject",191,36,29,19)
                control("shuffle",5,if (shuffle) 159 else 128,28,19)
                control("repeat",34,if (repeat) 159 else 128,29,19)
            }
            else -> {
                control("play",if (playing) 330 else 299,0,30,38)
                control("prev",0,0,27,28)
                control("next",112,0,27,28)
                control("stop",84,0,27,28)
                control("eject",218,81,39,26)
                control("shuffle",140,if (shuffle) 81 else 0,40,26)
                control("repeat",181,if (repeat) 81 else 0,36,26)
            }
        }
        part(components,320,0,31,19,343,135)
    }

    fun equalizer(canvas: Canvas, mix: FloatArray, adjusting: Int?, fade: Int) = with(eqCanvas) {
        drawColor(surface)
        part(equalizer,0,0,377,82,0,21)
        if (two) part(equalizer,0,83,377,17,0,103)
        else if (hasScale) part(equalizer,0,102,377,18,0,103)
        if (two) part(components,544,if (mix[2] != 0f) 60 else 0,31,19,6,1)
        else part(components,395,if (mix[2] != 0f) 54 else 0,31,17,6,2)
        caption("Reset",66,15,menu)
        caption(if (adjusting == null) "EQUALIZER" else "${bands[adjusting]}   ${mix[adjusting+3]} dB",
            185,15,menu)
        if (two) caption("Presets",317,15,menu)
        else part(components,467,0,54,17,290,2)
        caption("×",361,16,menu,17)
        centers.forEachIndexed { i,x ->
            if (!hasScale) caption(if (i == 0) "PRE" else labels[i],x,115,menu,9)
            part(equalizer,378,0,14,7,x-7,63-(mix[i+3]*26/12).roundToInt())
        }
        part(equalizer,378,if (fade > 0) 69 else 24,27,14,298,40)
        caption(fade.toString(),349,50,eqText,10)
        part(equalizer,393,0,7,14,331+(mix[1]*27).roundToInt(),77)
        if (!aluminum) caption("Balance",334,69,eqText,10)
        canvas.drawBitmap(eqPanel, 0f, 0f, scalePaint)
    }

    fun header(canvas: Canvas) = with(canvas) {
        drawColor(surface)
        if (two) {
            part(window,0,0,3,25,0,0,3,29)
            part(window,25,0,6,25,3,0,371,29)
            part(window,32,0,3,25,374,0,3,29)
            part(parts.getValue("tabs"),0,0,22,25,8,2)
        } else {
            part(window,78,0,10,29,0,0)
            part(window,89,0,10,29,10,0,357)
            part(window,100,0,10,29,367,0)
            part(components,360,0,32,17,8,6)
        }
        val bg = window.getPixel(if (two) 27 else 94,14)
        val text = readable(if (Color.alpha(bg) > 128) bg else surface,Color.WHITE)
        caption("PLAYLIST",188,19,text,13)
        caption("×",361,20,text,18)
    }

    fun stylePlaylist(playlist: RelativeLayout) {
        val res = playlist.resources
        val rails = Bitmap.createBitmap(WIDTH, 15, Bitmap.Config.ARGB_8888)
        with(Canvas(rails)) {
            drawColor(surface)
            if (two) {
                part(window,25,30,10,10,0,0,WIDTH,15)
            } else {
                part(window,0,55,4,15,0,0,12)
                part(window,16,55,4,15,365,0,12)
            }
        }
        playlist.background = BitmapDrawable(res, rails)
        if (Build.VERSION.SDK_INT >= 29) (parts["scroll"] ?: parts["pledit.bmp"])?.let { sheet ->
            val list = playlist.findViewById<ListView>(R.id.tracks)
            list.verticalScrollbarTrackDrawable = BitmapDrawable(res, if (two)
                Bitmap.createBitmap(sheet,42,0,13,61) else Bitmap.createBitmap(sheet,31,42,15,29))
            list.verticalScrollbarThumbDrawable = BitmapDrawable(res, if (two)
                Bitmap.createBitmap(sheet,0,15,13,31) else Bitmap.createBitmap(sheet,52,54,8,17))
        }
        val scale = res.displayMetrics.density
        for ((id, x) in listOf(R.id.open to 0, R.id.library to (if (two) 128 else 129), R.id.lists to (if (two) 160 else 295))) {
            val icon = BitmapDrawable(res, Bitmap.createBitmap(components,x,0,if (two) 31 else 32,if (two) 19 else 17))
            icon.setBounds(0,0,(38*scale).roundToInt(),(20*scale).roundToInt())
            playlist.findViewById<Button>(id).setCompoundDrawables(null, icon, null, null)
        }
    }
}
