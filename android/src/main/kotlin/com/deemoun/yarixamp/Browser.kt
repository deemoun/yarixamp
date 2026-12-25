package com.deemoun.yarixamp

import android.app.Activity
import android.app.AlertDialog
import android.view.View
import android.widget.*

internal fun Activity.showLibrary(
    search: (String, Int, (List<Song>) -> Unit) -> Unit,
    append: (List<Song>, Boolean) -> Unit,
    scan: () -> Unit
) {
    val query = SearchView(this).apply {
        isIconified = false
        queryHint = "Title, artist or album"
        clearFocus()
    }
    val list = ListView(this).apply { setBackgroundColor(0xff080b1c.toInt()) }
    val more = Button(this).apply { text = "Show more"; visibility = View.GONE }
    val empty = TextView(this).apply {
        gravity = android.view.Gravity.CENTER
        setTextColor(0xff55fafa.toInt())
    }
    val content = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        addView(query)
        addView(empty)
        addView(list, LinearLayout.LayoutParams(-1, (resources.displayMetrics.heightPixels * .32f).toInt(), 1f))
    }
    val items = ArrayAdapter<Song>(this, android.R.layout.simple_list_item_1)
    list.addFooterView(more)
    list.adapter = items
    val dialog = AlertDialog.Builder(this).setTitle("Music library")
        .setView(content).setPositiveButton("Scan") { _, _ -> scan() }
        .setNegativeButton("Close", null).setNeutralButton("Add shown", null).show()
    val add = dialog.getButton(AlertDialog.BUTTON_NEUTRAL)
    var revision = 0
    fun load(offset: Int) {
        val id = ++revision
        val text = query.query.toString()
        more.isEnabled = false
        add.isEnabled = false
        if (offset == 0) items.clear()
        search(text, offset) { page ->
            if (id != revision || !dialog.isShowing) return@search
            items.addAll(page.take(Library.PAGE))
            more.visibility = if (page.size > Library.PAGE) View.VISIBLE else View.GONE
            more.isEnabled = true
            add.isEnabled = items.count > 0
            add.text = if (items.isEmpty) "Add" else "Add ${items.count}"
            empty.visibility = if (items.isEmpty) View.VISIBLE else View.GONE
            empty.text = if (text.isBlank()) "Tap Scan to index music on this device." else "No matches"
        }
    }
    more.setOnClickListener { load(items.count) }
    query.setOnQueryTextListener(object : SearchView.OnQueryTextListener {
        override fun onQueryTextChange(value: String): Boolean { load(0); return true }
        override fun onQueryTextSubmit(value: String): Boolean { query.clearFocus(); return true }
    })
    list.setOnItemClickListener { _, _, index, _ ->
        if (index < items.count) {
            append(listOf(items.getItem(index)!!), true)
            dialog.dismiss()
        }
    }
    list.setOnItemLongClickListener { _, _, index, _ ->
        if (index < items.count) {
            append(listOf(items.getItem(index)!!), false)
            Toast.makeText(this, "Added to queue", Toast.LENGTH_SHORT).show()
        }
        true
    }
    add.setOnClickListener {
        append(List(items.count) { items.getItem(it)!! }, false)
        dialog.dismiss()
    }
    load(0)
}
