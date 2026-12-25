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
    val mix = player.mix
    fun slider(index: Int, name: String, min: Int, max: Int, units: String, scale: Int = 1) {
        val label = TextView(this).apply { textSize = 16f }
        val bar = SeekBar(this)
        bar.contentDescription = name
        bar.min = min
        bar.max = max
        bar.progress = (mix[index] * scale).roundToInt()
        fun show(value: Int) { label.text = "$name   $value$units" }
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
            floatArrayOf(1f, 0f, 0f, 0f, 50f).copyInto(mix, 14)
            player.updateMix()
        }.setPositiveButton("Done", null).setOnDismissListener {
            val prefs = getSharedPreferences("effects", Context.MODE_PRIVATE).edit()
            for (i in 14..18) prefs.putFloat(i.toString(), mix[i])
            prefs.apply()
        }.show()
}
