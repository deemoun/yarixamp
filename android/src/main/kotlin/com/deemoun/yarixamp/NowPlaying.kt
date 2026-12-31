package com.deemoun.yarixamp

import android.app.Dialog
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.widget.*
import android.widget.LinearLayout.LayoutParams as LP
import kotlin.math.abs

internal class NowPlaying(private val activity: MainActivity, rows: BaseAdapter, queueColor: Int?) : Dialog(activity, R.style.YarixTheme) {
    private val player = activity.player
    private val accent = Native.skinAccent().takeIf { Color.luminance(it) >= .38f } ?: 0xff55fafa.toInt()
    private val muted = 0xffb5bfdf.toInt()
    private fun dp(n: Int) = (n * context.resources.displayMetrics.density).toInt()
    private fun label(size: Int, ink: Int = Color.WHITE) = TextView(context).apply {
        textSize = size.toFloat()
        setTextColor(ink)
        setSingleLine()
        ellipsize = TextUtils.TruncateAt.END
        gravity = Gravity.CENTER
    }
    private fun icon(image: Int, name: Int, action: (View) -> Unit) = ImageButton(context).apply {
        setImageResource(image)
        contentDescription = context.getString(name)
        setColorFilter(Color.WHITE)
        setBackgroundResource(android.R.drawable.list_selector_background)
        setPadding(0, 0, 0, 0)
        setOnClickListener(action)
    }

    private val art = object : ImageView(context) {
        private var xDown = 0f
        private var yDown = 0f
        // Only horizontal swipes are handled here. Accessible Previous and Next buttons perform both actions.
        @android.annotation.SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(event: MotionEvent): Boolean {
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> { xDown = event.x; yDown = event.y }
                MotionEvent.ACTION_UP -> {
                    val dx = event.x - xDown
                    if (abs(dx) > maxOf(dp(60).toFloat(), abs(event.y - yDown))) player.step(dx > 0)
                }
            }
            return true
        }
    }.apply {
        contentDescription = context.getString(R.string.album_art)
        background = GradientDrawable().apply { cornerRadius = dp(22).toFloat(); setColor(0xff192744.toInt()) }
        clipToOutline = true
        scaleType = ImageView.ScaleType.FIT_CENTER
        elevation = dp(8).toFloat()
    }
    private val title = label(26).apply { setTypeface(null, Typeface.BOLD); isAccessibilityHeading = true }
    private val artist = label(17, muted)
    private val quality = label(13, accent)
    private val elapsed = label(13, muted)
    private val duration = label(13, muted)
    private var dragging = false
    private val seek = SeekBar(context).apply {
        contentDescription = context.getString(R.string.seek)
        progressTintList = ColorStateList.valueOf(accent)
        thumbTintList = progressTintList
        setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onStartTrackingTouch(bar: SeekBar) { dragging = true }
            override fun onStopTrackingTouch(bar: SeekBar) {
                if (dragging) player.seekTo(progress)
                dragging = false
            }
            override fun onProgressChanged(bar: SeekBar, value: Int, fromUser: Boolean) {
                if (fromUser && !dragging) player.seekTo(value)
                elapsed.text = time(value)
            }
        })
    }
    private val play = icon(R.drawable.ic_play, R.string.play) {
        if (player.active) player.togglePause() else player.play(player.current, player.resumeMs)
    }.apply {
        background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(accent) }
        setColorFilter(0xff0b1022.toInt())
    }
    private val previous = icon(R.drawable.ic_previous, R.string.previous) { player.step(true) }
    private val next = icon(R.drawable.ic_next, R.string.next) { player.step(false) }
    private val shuffle = icon(R.drawable.ic_shuffle, R.string.shuffle_queue) {
        player.shuffle = !player.shuffle
        player.sync(false)
    }
    private val repeat = icon(R.drawable.ic_repeat, R.string.repeat_queue) {
        player.cycleRepeat()
    }
    private val output = label(12, accent)
    private val heading = label(15).apply { letterSpacing = .09f; setText(R.string.now_playing) }
    private val queue = QueueEditor(activity, rows, queueColor) { toggleQueue() }.apply { visibility = View.GONE }
    private val showQueue = icon(R.drawable.ic_queue, R.string.queue) { toggleQueue() }
    private val body = LinearLayout(context).apply { gravity = Gravity.CENTER }
    private val scroll = ScrollView(context).apply { isFillViewport = true; addView(body) }

    private val header = LinearLayout(context)
    private val visual = Visualizer(context, player, accent)
    private val stage = FrameLayout(context).apply {
        addView(visual, -1, -1)
        addView(scroll, -1, -1)
    }
    private val modes = listOf("Spectrum", "Oscilloscope", "VU meters")
    private val modeButton = label(16, accent).apply {
        setOnClickListener {
            PopupMenu(context, this).apply {
                modes.forEachIndexed { index, name -> menu.add(0, index, index, name) }
                setOnMenuItemClickListener { selectMode(it.itemId); true }
                show()
            }
        }
    }
    private val visualPlay = icon(R.drawable.ic_play, R.string.play) { play.performClick() }
    private val visualHeader = LinearLayout(context)
    private var full = false
    private var backdrop = player.preferences.getBoolean("visualBackdrop", false)

    private fun selectMode(mode: Int) {
        player.preferences.edit().putInt("visualMode", mode).apply()
        visual.configure(mode, visual.palette, visual.fps)
        modeButton.text = context.getString(R.string.visual_mode, modes[mode])
    }

    private fun options(anchor: View) {
        PopupMenu(context, anchor).apply {
            listOf("Skin colors", "Classic", "Sunset").forEachIndexed { i, name ->
                menu.add(1, i, i, name).isChecked = i == visual.palette
            }
            menu.setGroupCheckable(1, true, true)
            for (rate in listOf(15, 30)) menu.add(2, rate, rate, "$rate fps").isChecked = rate == visual.fps
            menu.setGroupCheckable(2, true, true)
            menu.add(3, 40, 40, "Behind artwork").apply { isCheckable = true; isChecked = backdrop }
            setOnMenuItemClickListener {
                when (it.groupId) {
                    1 -> {
                        visual.configure(visual.mode, it.itemId, visual.fps)
                        player.preferences.edit().putInt("visualPalette", it.itemId).apply()
                    }
                    2 -> {
                        visual.configure(visual.mode, visual.palette, it.itemId)
                        player.preferences.edit().putInt("visualFps", it.itemId).apply()
                    }
                    else -> {
                        backdrop = !backdrop
                        player.preferences.edit().putBoolean("visualBackdrop", backdrop).apply()
                    }
                }
                true
            }
            show()
        }
    }

    @Suppress("DEPRECATION")
    private fun immersive(hide: Boolean) {
        visualHeader.visibility = if (hide || !full) View.GONE else View.VISIBLE
        visual.contentDescription = if (hide) "Show controls" else "Hide controls"
        window?.decorView?.systemUiVisibility = if (hide) View.SYSTEM_UI_FLAG_FULLSCREEN or
            View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY else View.SYSTEM_UI_FLAG_VISIBLE
    }

    private fun showVisual(open: Boolean) {
        full = open
        immersive(false)
        header.visibility = if (open) View.GONE else View.VISIBLE
        scroll.visibility = if (open) View.GONE else View.VISIBLE
        visual.visibility = if (open || backdrop) View.VISIBLE else View.GONE
        visual.alpha = if (open) 1f else .22f
        visual.isClickable = open
        visual.importantForAccessibility = if (open) View.IMPORTANT_FOR_ACCESSIBILITY_YES else View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    init {
        header.apply {
            addView(icon(R.drawable.ic_down, R.string.close) { cancel() }, dp(52), dp(52))
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                addView(heading)
                addView(output)
                setOnClickListener { activity.audioOutput() }
            }, LP(0, -1, 1f))
            addView(icon(R.drawable.ic_visualizer, R.string.visualizer) { showVisual(true) }, dp(52), dp(52))
            addView(showQueue, dp(52), dp(52))
        }
        visual.setOnClickListener { immersive(visualHeader.visibility == View.VISIBLE) }
        visualHeader.apply {
            addView(icon(R.drawable.ic_down, R.string.now_playing) { showVisual(false) }, dp(52), dp(52))
            modeButton.text = context.getString(R.string.visual_mode, modes[visual.mode])
            addView(modeButton, LP(0, -1, 1f))
            addView(visualPlay, dp(52), dp(52))
            addView(icon(R.drawable.ic_visual_options, R.string.visual_options, ::options), dp(52), dp(52))
        }
        val times = LinearLayout(context).apply {
            setPadding(dp(16), 0, dp(16), 0)
            addView(elapsed)
            addView(View(context), LP(0, 1, 1f))
            addView(duration)
        }
        val controls = LinearLayout(context).apply {
            gravity = Gravity.CENTER
            addView(shuffle, LP(0, dp(52), 1f))
            addView(previous, LP(0, dp(56), 1.1f))
            addView(play, dp(72), dp(72))
            addView(next, LP(0, dp(56), 1.1f))
            addView(repeat, LP(0, dp(52), 1f))
        }
        val info = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(title)
            addView(artist, LP(-1, -2).apply { topMargin = dp(4) })
            addView(quality, LP(-1, -2))
            addView(seek, LP(-1, dp(48)))
            addView(times)
            addView(controls, LP(-1, -2))
        }
        body.addView(art, LP(1, 1))
        body.addView(info, LP(1, -2))
        val root = object : LinearLayout(context) {
            private var large: Boolean? = null

            override fun onMeasure(widthSpec: Int, heightSpec: Int) {
                val w = MeasureSpec.getSize(widthSpec) - paddingLeft - paddingRight
                val h = MeasureSpec.getSize(heightSpec) - paddingTop - paddingBottom - dp(52)
                val tablet = w >= dp(600) && h >= dp(480)
                if (large != tablet) {
                    large = tablet
                    title.textSize = if (tablet) 34f else 26f
                    artist.textSize = if (tablet) 21f else 17f
                    quality.textSize = if (tablet) 16f else 13f
                    (quality.layoutParams as LP).topMargin = dp(if (tablet) 18 else 10)
                    (seek.layoutParams as LP).topMargin = dp(if (tablet) 22 else 0)
                    (controls.layoutParams as LP).topMargin = dp(if (tablet) 28 else 14)
                }
                val wide = w >= dp(560) && w > h
                body.orientation = if (wide) HORIZONTAL else VERTICAL
                val gap = dp(if (tablet) 44 else 22)
                val side = if (wide) minOf(w * 43 / 100, h - dp(24), dp(560))
                    else minOf(w - dp(52), h - dp(if (tablet) 390 else 302), dp(560))
                art.layoutParams.apply { width = maxOf(dp(144), side); height = width }
                (info.layoutParams as LP).apply {
                    leftMargin = if (wide) gap else 0
                    topMargin = if (wide) 0 else gap
                    width = minOf(dp(512), w - dp(24) - if (wide) art.layoutParams.width + gap else 0)
                }
                super.onMeasure(widthSpec, heightSpec)
            }
        }.apply {
            fitsSystemWindows = true
            orientation = LinearLayout.VERTICAL
            background = GradientDrawable(GradientDrawable.Orientation.TL_BR,
                intArrayOf(0xff223254.toInt(), 0xff10162e.toInt(), 0xff090d1d.toInt()))
            addView(header, -1, dp(52))
            addView(visualHeader, -1, dp(52))
            addView(stage, -1, -1)
            addView(queue, -1, -1)
        }
        showVisual(false)
        setContentView(root)
        window?.setLayout(-1, -1)
    }

    fun saveScreen(state: android.content.SharedPreferences.Editor) {
        state.putBoolean("playing", true).putBoolean("queue", queue.visibility == View.VISIBLE)
        if (queue.visibility == View.VISIBLE) queue.saveScreen(state)
    }

    fun restoreScreen(state: android.content.SharedPreferences) {
        if (queue.visibility == View.VISIBLE) queue.restoreScreen(state)
    }

    fun toggleQueue() {
        activity.screenChanged()
        val open = queue.visibility != View.VISIBLE
        queue.visibility = if (open) View.VISIBLE else View.GONE
        stage.visibility = if (open) View.GONE else View.VISIBLE
        heading.setText(if (open) R.string.queue else R.string.now_playing)
        showQueue.isSelected = open
        showQueue.setColorFilter(if (open) accent else Color.WHITE)
        showQueue.contentDescription = context.getString(if (open) R.string.now_playing else R.string.queue)
        if (open) queue.open() else {
            queue.clearFocus()
            showQueue.isEnabled = player.tracks.isNotEmpty() || player.removedCount > 0
            showQueue.alpha = if (showQueue.isEnabled) 1f else .3f
        }
    }

    override fun cancel() {
        if (full) showVisual(false)
        else if (queue.visibility != View.VISIBLE) super.cancel() else if (!queue.back()) toggleQueue()
    }

    private fun time(ms: Int): String {
        val seconds = ms / 1000
        return "${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')}"
    }

    fun render(queueChanged: Boolean) {
        visual.update()
        val route = if (player.audioIssue == null) player.outputLabel else "Check audio output"
        if (output.text != route) output.text = route
        if (queueChanged && queue.visibility == View.VISIBLE) queue.refresh()
        val live = player.radioTitle
        val song = player.tracks.getOrNull(player.current)?.song?.takeIf { live == null }
        val meta = player.artwork
        if (queueChanged || art.tag !== meta || title.tag != live || quality.tag != player.kbps) {
            quality.tag = player.kbps
            if (queueChanged) dragging = false
            art.tag = meta
            title.tag = live
            if (meta?.full == null) art.setImageResource(R.drawable.record) else art.setImageBitmap(meta.full)
            val explicit = song?.takeIf { it.segment || it.name != it.source.substringAfterLast('/') }
            title.text = live ?: explicit?.name ?: meta?.title ?: song?.name ?: context.getString(R.string.no_track)
            artist.text = when {
                live != null -> context.getString(R.string.live_radio)
                song == null -> context.getString(R.string.empty_queue)
                else -> listOfNotNull(explicit?.details?.ifBlank { null } ?: meta?.artist, meta?.album)
                    .distinct().joinToString(" · ").ifBlank { song.details }
            }
            quality.text = listOfNotNull(song?.extension?.uppercase()?.take(10), meta?.quality,
                player.kbps.takeIf { live != null && it > 0 }?.let { "$it kbps" })
                .filter { it.isNotBlank() }.joinToString(" · ")
            for (button in listOf(shuffle, previous, next, repeat)) {
                button.isEnabled = song != null
                button.alpha = if (button.isEnabled) 1f else .3f
            }
            shuffle.isSelected = player.shuffle
            repeat.isSelected = player.repeat
            repeat.setImageResource(if (player.repeatOne) R.drawable.ic_repeat_one else R.drawable.ic_repeat)
            repeat.contentDescription = context.getString(if (player.repeatOne) R.string.repeat_one else R.string.repeat_queue)
            for (button in listOf(shuffle, repeat)) button.setColorFilter(if (button.isSelected) accent else muted)
            showQueue.isEnabled = player.tracks.isNotEmpty() || queue.visibility == View.VISIBLE || player.removedCount > 0
            showQueue.alpha = if (showQueue.isEnabled) 1f else .3f
        }
        val playing = player.active && !player.paused
        play.isEnabled = player.active || song != null
        visualPlay.isEnabled = play.isEnabled
        visualPlay.alpha = if (play.isEnabled) 1f else .4f
        play.alpha = if (play.isEnabled) 1f else .4f
        if (play.tag != playing) {
            visualPlay.setImageResource(if (playing) R.drawable.ic_pause else R.drawable.ic_play)
            visualPlay.contentDescription = context.getString(if (playing) R.string.pause else R.string.play)
            play.tag = playing
            play.setImageResource(if (playing) R.drawable.ic_pause else R.drawable.ic_play)
            play.contentDescription = context.getString(if (playing) R.string.pause else R.string.play)
        }
        if (!dragging) {
            val max = (player.frame[1] * 1000).toInt()
            seek.isEnabled = song != null && player.active && max > 0
            if (seek.max != max || duration.text.isEmpty()) {
                seek.max = max
                duration.text = time(max)
                duration.visibility = if (max > 0) View.VISIBLE else View.INVISIBLE
            }
            seek.progress = (player.frame[0] * 1000).toInt()
            if (seek.progress == 0) elapsed.text = time(if (player.active) (player.frame[0] * 1000).toInt() else player.resumeMs)
        }
    }
}
