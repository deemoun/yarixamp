package com.deemoun.yarixamp

import android.content.Context
import android.content.res.ColorStateList
import android.widget.*
import kotlin.math.roundToInt

internal fun MainActivity.effects() {
    val ui = Options(this)
    val page = ui.page()
    val playback = ui.section(page, "Playback")
    val space = ui.section(page, "Room and surround")
    val prefs = player.preferences
    val fade = prefs.getInt("crossfade", 0)
    var mode = if (fade > 0) fade + 1 else if (prefs.getBoolean("gapless", true)) 1 else 0
    var gain = prefs.getInt("gain", 0)
    ui.choice(playback, "Local track transitions",
        listOf("Sequential", "Gapless") + (1..12).map { "Crossfade · $it s" }, mode) { mode = it }
    ui.choice(playback, "ReplayGain · next local track", listOf("Off", "Track", "Album"), gain) { gain = it }
    val mix = player.mix
    fun slider(panel: LinearLayout, index: Int, name: String, min: Int, max: Int, units: String, scale: Int = 1) {
        val label = TextView(this).apply {
            textSize = 16f
            setPadding(0, ui.dp(12), 0, 0)
        }
        val bar = SeekBar(this)
        bar.contentDescription = name
        bar.min = min
        bar.max = max
        bar.progress = (mix[index] * scale).roundToInt()
        fun show(value: Int) {
            label.text = getString(R.string.effect_value, name, value, units)
            if (android.os.Build.VERSION.SDK_INT >= 30) bar.stateDescription = "$value$units"
        }
        show(bar.progress)
        bar.thumbTintList = ColorStateList.valueOf(ui.accent)
        bar.progressTintList = bar.thumbTintList
        bar.progressBackgroundTintList = ColorStateList.valueOf(0xff687598.toInt())
        bar.isEnabled = index != 14 || player.radioTitle == null
        bar.setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(b: SeekBar, value: Int, user: Boolean) {
                if (!user) return
                mix[index] = value.toFloat() / scale
                show(value)
                player.updateMix()
            }
            override fun onStartTrackingTouch(b: SeekBar) {}
            override fun onStopTrackingTouch(b: SeekBar) {}
        })
        panel.addView(label)
        panel.addView(bar, LinearLayout.LayoutParams.MATCH_PARENT, ui.dp(48))
    }
    slider(playback, 14, "Local speed", 50, 200, "%", 100)
    slider(playback, 15, "Pitch", -24, 24, " st")
    slider(space, 16, "Reverb", 0, 100, "%")
    val rooms = listOf("Small room", "Medium room", "Large room", "Medium hall",
        "Large hall", "Plate reverb", "Cathedral")
    ui.choice(space, "Reverb room", rooms, mix[17].toInt()) {
        mix[17] = it.toFloat()
        player.updateMix()
    }
    slider(space, 18, "Surround LFE mix", 0, 100, "%")
    options = ui.dialog("Audio effects")
        .setNeutralButton("Reset") { _, _ ->
            mode = 1
            gain = 0
            floatArrayOf(1f, 0f, 0f, 0f, 50f).copyInto(mix, 14)
            player.updateMix()
        }.setOnDismissListener {
            options = null
            val seconds = (mode - 1).coerceAtLeast(0)
            if (seconds != fade || (mode > 0) != prefs.getBoolean("gapless", true) ||
                gain != prefs.getInt("gain", 0)) {
                prefs.edit().putInt("crossfade", seconds).putBoolean("gapless", mode > 0)
                    .putInt("gain", gain).apply()
                player.audioOptions()
                findViewById<Panel>(R.id.equalizer_panel).invalidate()
            }
            val effects = getSharedPreferences("effects", Context.MODE_PRIVATE).edit()
            for (i in 14..18) effects.putFloat(i.toString(), mix[i])
            effects.apply()
        }.show() to ui
}
