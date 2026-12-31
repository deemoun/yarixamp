package com.deemoun.yarixamp

import android.app.AlertDialog
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.*
import android.widget.*
import kotlin.math.roundToInt

internal fun adaptiveColumns(context: Context): LinearLayout = object : LinearLayout(context) {
    override fun onMeasure(width: Int, height: Int) {
        val wide = MeasureSpec.getSize(width) >= 560 * resources.displayMetrics.density
        orientation = if (wide) HORIZONTAL else VERTICAL
        for (i in 0 until childCount) {
            val params = getChildAt(i).layoutParams as LayoutParams
            params.width = if (wide) 0 else MATCH_PARENT
            params.weight = if (wide) 1f else 0f
        }
        super.onMeasure(width, height)
    }
}

internal class Options(context: Context) : LinearLayout(context) {
    val accent = Native.skinAccent().takeIf { Color.luminance(it) >= .38f } ?: 0xff55fafa.toInt()
    private val tabs = RadioGroup(context).apply { orientation = HORIZONTAL }
    private val pages = FrameLayout(context)

    init {
        orientation = VERTICAL
        setPadding(dp(8), dp(6), dp(8), 0)
        addView(tabs)
        addView(pages, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    val hasTabs get() = tabs.childCount > 0
    var pageIndex: Int
        get() = (0 until tabs.childCount).firstOrNull { tabs.getChildAt(it).id == tabs.checkedRadioButtonId } ?: 0
        set(index) { tabs.getChildAt(index)?.let { tabs.check(it.id) } }

    var pageScroll: Int
        get() = pages.getChildAt(pageIndex)?.scrollY ?: 0
        set(y) { pages.getChildAt(pageIndex)?.let { it.post { it.scrollTo(0, y) } } }

    fun dialog(title: String) = AlertDialog.Builder(context, R.style.OptionsDialog)
        .setTitle(title).setView(this).setPositiveButton("Done", null)

    fun dp(n: Int) = (n * resources.displayMetrics.density).roundToInt()

    private fun surface(color: Int, radius: Int) = GradientDrawable().apply {
        cornerRadius = dp(radius).toFloat()
        setColor(color)
    }

    fun page(name: String? = null): LinearLayout {
        val columns = adaptiveColumns(context)
        val scroll = ScrollView(context).apply {
            addView(columns)
            visibility = if (pages.childCount == 0) VISIBLE else GONE
        }
        pages.addView(scroll, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        if (name != null) {
            val tab = RadioButton(context).apply {
                id = View.generateViewId()
                text = name
                gravity = Gravity.CENTER
                buttonDrawable = null
                setTextColor(0xffc4cbed.toInt())
                minHeight = dp(48)
                setOnCheckedChangeListener { _, on ->
                    scroll.visibility = if (on) VISIBLE else GONE
                    setTextColor(if (on) accent else 0xffc4cbed.toInt())
                    background = surface(if (on) 0xff10152c.toInt() else Color.TRANSPARENT, 12)
                }
            }
            tabs.addView(tab, RadioGroup.LayoutParams(0, WRAP_CONTENT, 1f))
            if (tabs.childCount == 1) tabs.check(tab.id)
        }
        return columns
    }

    fun section(page: LinearLayout, title: String) = LinearLayout(context).apply {
        orientation = VERTICAL
        setPadding(dp(14), dp(14), dp(14), dp(12))
        background = surface(0xff10152c.toInt(), 16)
        addView(TextView(context).apply {
            text = title
            textSize = 18f
            isAccessibilityHeading = true
            setTextColor(accent)
            setPadding(0, 0, 0, dp(6))
        })
        page.addView(this, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            setMargins(dp(5), dp(6), dp(5), dp(6))
        })
    }

    fun toggle(panel: LinearLayout, name: String, checked: Boolean, change: (Boolean) -> Unit) {
        panel.addView(Switch(context).apply {
            text = name
            textSize = 16f
            minHeight = dp(48)
            switchPadding = dp(12)
            thumbTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()),
                intArrayOf(accent, 0xffaab1d2.toInt()))
            isChecked = checked
            setOnCheckedChangeListener { _, on -> change(on) }
        })
    }

    fun choice(panel: LinearLayout, name: String, items: List<String>, selected: Int, change: (Int) -> Unit) {
        panel.addView(TextView(context).apply {
            text = name
            setTextColor(0xffc4cbed.toInt())
            setPadding(0, dp(10), 0, dp(4))
        })
        var index = selected.coerceIn(items.indices)
        panel.addView(Button(context).apply {
            fun display() {
                text = items[index]
                contentDescription = "$name, ${items[index]}"
            }
            display()
            textSize = 16f
            gravity = Gravity.CENTER_VERTICAL or Gravity.START
            minHeight = dp(48)
            backgroundTintList = null
            background = RippleDrawable(ColorStateList.valueOf(0x33ffffff),
                surface(0xff202949.toInt(), 10).apply { setStroke(dp(1), 0xff58668c.toInt()) }, null)
            setPadding(dp(12), dp(6), dp(12), dp(6))
            setCompoundDrawablesRelativeWithIntrinsicBounds(0, 0, R.drawable.expand, 0)
            setOnClickListener {
                AlertDialog.Builder(context).setTitle(name)
                    .setSingleChoiceItems(items.toTypedArray(), index) { dialog, i ->
                        if (index != i) {
                            index = i
                            display()
                            change(i)
                        }
                        dialog.dismiss()
                    }.show()
            }
        })
    }
}
