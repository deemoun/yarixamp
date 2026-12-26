package com.deemoun.yarixamp

import android.app.AlertDialog
import android.content.Context
import android.view.View
import android.widget.*
import kotlin.math.roundToInt

internal fun MainActivity.effects() {
    val panel = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        val pad = (20 * resources.displayMetrics.density).toInt()
        setPadding(pad, pad / 2, pad, pad)
    }
    val prefs = player.preferences
    fun choice(name: String, choices: List<String>, selected: Int): Spinner {
        panel.addView(TextView(this).apply { text = name; setTextColor(0xff55fafa.toInt()) })
        return Spinner(this).apply {
            contentDescription = name
            adapter = ArrayAdapter(context, android.R.layout.simple_spinner_dropdown_item, choices)
            setSelection(selected.coerceIn(choices.indices))
            panel.addView(this)
        }
    }
    val fade = prefs.getInt("crossfade", 0)
    val transition = choice("Local track transitions",
        listOf("Sequential", "Gapless") + (1..12).map { "Crossfade · $it s" },
        if (fade > 0) fade + 1 else if (prefs.getBoolean("gapless", true)) 1 else 0)
    val gain = choice("ReplayGain · next local track", listOf("Off", "Track", "Album"), prefs.getInt("gain", 0))
    val mix = player.mix
    fun slider(index: Int, name: String, min: Int, max: Int, units: String, scale: Int = 1) {
        val label = TextView(this).apply { textSize = 16f }
        val bar = SeekBar(this)
        bar.contentDescription = name
        bar.min = min
        bar.max = max
        bar.progress = (mix[index] * scale).roundToInt()
        fun show(value: Int) { label.text = getString(R.string.effect_value, name, value, units) }
        show(bar.progress)
        bar.minimumHeight = (48 * resources.displayMetrics.density).toInt()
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
        panel.addView(bar)
    }
    slider(14, "Local speed", 50, 200, "%", 100)
    slider(15, "Pitch", -24, 24, " st")
    slider(16, "Reverb", 0, 100, "%")
    val rooms = arrayOf("Small room", "Medium room", "Large room", "Medium hall",
        "Large hall", "Plate reverb", "Cathedral")
    panel.addView(Spinner(this).apply {
        contentDescription = "Reverb room"
        adapter = ArrayAdapter(context, android.R.layout.simple_spinner_dropdown_item, rooms)
        setSelection(mix[17].toInt())
        onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
            override fun onItemSelected(parent: AdapterView<*>, v: View?, i: Int, id: Long) {
                mix[17] = i.toFloat()
                player.updateMix()
            }
            override fun onNothingSelected(parent: AdapterView<*>) {}
        }
    })
    slider(18, "Surround LFE mix", 0, 100, "%")
    AlertDialog.Builder(this).setTitle("Audio effects")
        .setView(ScrollView(this).apply { addView(panel) })
        .setNeutralButton("Reset") { _, _ ->
            transition.setSelection(1)
            gain.setSelection(0)
            floatArrayOf(1f, 0f, 0f, 0f, 50f).copyInto(mix, 14)
            player.updateMix()
        }.setPositiveButton("Done", null).setOnDismissListener {
            val mode = transition.selectedItemPosition
            val seconds = (mode - 1).coerceAtLeast(0)
            if (seconds != fade || (mode > 0) != prefs.getBoolean("gapless", true) ||
                gain.selectedItemPosition != prefs.getInt("gain", 0)) {
                prefs.edit().putInt("crossfade", seconds).putBoolean("gapless", mode > 0)
                    .putInt("gain", gain.selectedItemPosition).apply()
                player.audioOptions()
            }
            val effects = getSharedPreferences("effects", Context.MODE_PRIVATE).edit()
            for (i in 14..18) effects.putFloat(i.toString(), mix[i])
            effects.apply()
        }.show()
}
