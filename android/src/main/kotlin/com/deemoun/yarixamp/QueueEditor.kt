package com.deemoun.yarixamp

import android.app.AlertDialog
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.*
import android.widget.LinearLayout.LayoutParams as LP
import kotlin.math.abs

// Created only by Now Playing with its bound service and playlist adapter.
@android.annotation.SuppressLint("ViewConstructor")
internal class QueueEditor(
    private val activity: MainActivity, private val rows: BaseAdapter, color: Int?,
    private val close: () -> Unit
) : LinearLayout(activity) {
    private val player = activity.player
    private val tracks get() = player.tracks
    private val chosen = mutableSetOf<Long>()
    private var matches: List<Int>? = null
    private fun index(position: Int) = matches?.getOrNull(position) ?: position
    private fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()
    private fun button(label: Int, action: () -> Unit) = Button(context, null, android.R.attr.borderlessButtonStyle).apply {
        setText(label)
        isAllCaps = false
        setTextColor(0xff55fafa.toInt())
        setOnClickListener { action() }
    }
    private val search = SearchView(context).apply {
        queryHint = context.getString(R.string.queue_search)
        isIconified = false
        maxWidth = Int.MAX_VALUE
        imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_EXTRACT_UI
    }
    private val actions = button(R.string.queue) { menu() }
    private val empty = TextView(context).apply { gravity = Gravity.CENTER }
    private val removed = TextView(context)
    private val undo = LinearLayout(context).apply {
        gravity = Gravity.CENTER_VERTICAL
        setBackgroundColor(0xff28365a.toInt())
        setPadding(dp(16), 0, dp(8), 0)
        addView(removed, LP(0, -2, 1f))
        addView(button(R.string.undo) { player.undoRemoval() })
    }

    private val results = object : BaseAdapter() {
        override fun hasStableIds() = true
        override fun getCount() = matches?.size ?: tracks.size
        override fun getItem(position: Int) = tracks[index(position)]
        override fun getItemId(position: Int) = rows.getItemId(index(position))
        override fun getView(position: Int, reuse: View?, parent: ViewGroup): View {
            val recycled = reuse as? LinearLayout
            val text = rows.getView(index(position), recycled?.getChildAt(0), parent) as TextView
            val row = recycled ?: LinearLayout(context).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(text, LP(0, -2, 1f))
                addView(ImageView(context).apply {
                    setImageResource(R.drawable.ic_drag)
                    scaleType = ImageView.ScaleType.CENTER
                    alpha = .75f
                    contentDescription = context.getString(R.string.queue_drag)
                }, dp(48), dp(48))
            }
            val selected = getItemId(position) in chosen
            row.isActivated = selected
            row.background = text.background
            text.background = null
            text.setPadding(dp(18), 0, 0, 0)
            if (selected) row.setBackgroundColor(0x554fe4f3)
            val handle = row.getChildAt(1) as ImageView
            handle.setColorFilter(text.currentTextColor)
            handle.visibility = if (matches == null && chosen.isEmpty()) View.VISIBLE else View.GONE
            if (selected) text.text = context.getString(R.string.marked_title, text.text)
            return row
        }
    }

    private val list = object : ListView(activity) {
        private var startX = 0f
        private var startY = 0f
        private var source = INVALID_ROW_ID
        private var handle = false
        private var editing = false
        private var target: View? = null
        private val slop = ViewConfiguration.get(context).scaledTouchSlop

        override fun dispatchTouchEvent(event: MotionEvent): Boolean {
            if (event.actionMasked == MotionEvent.ACTION_DOWN) search.clearFocus()
            val dx = event.x - startX
            val dy = event.y - startY
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    startX = event.x
                    startY = event.y
                    handle = matches == null && event.x >= width - dp(48)
                    source = getItemIdAtPosition(pointToPosition(event.x.toInt(), event.y.toInt()))
                }
                MotionEvent.ACTION_MOVE -> {
                    if (!editing && source != INVALID_ROW_ID && chosen.isEmpty() && maxOf(abs(dx), abs(dy)) > slop) {
                        if (!handle && abs(dx) <= abs(dy)) source = INVALID_ROW_ID
                        else {
                            val cancel = MotionEvent.obtain(event)
                            cancel.action = MotionEvent.ACTION_CANCEL
                            super.dispatchTouchEvent(cancel)
                            cancel.recycle()
                            editing = true
                        }
                    }
                    if (editing) {
                        val y = if (handle) event.y else startY
                        val position = pointToPosition(width / 2, y.toInt())
                        target?.alpha = 1f
                        target?.translationX = 0f
                        target = getChildAt(position - firstVisiblePosition)
                        if (handle) {
                            target?.alpha = .48f
                            if (y < dp(32)) scrollListBy(-dp(10))
                            if (y > height - dp(32)) scrollListBy(dp(10))
                        } else target?.translationX = dx
                        return true
                    }
                }
                MotionEvent.ACTION_CANCEL, MotionEvent.ACTION_UP -> if (editing) {
                    editing = false
                    target?.alpha = 1f
                    target?.translationX = 0f
                    target = null
                    if (event.actionMasked == MotionEvent.ACTION_UP) {
                        if (handle) {
                            val at = pointToPosition(width / 2, event.y.toInt().coerceIn(0, height - 1))
                            player.move(source, if (at < 0) tracks.lastIndex else at)
                        } else if (abs(dx) > minOf(width / 3, dp(128))) player.removeRows(setOf(source))
                    }
                    return true
                }
            }
            return super.dispatchTouchEvent(event)
        }
    }

    init {
        orientation = VERTICAL
        isFocusableInTouchMode = true
        val tools = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(search, LP(0, -2, 1f))
            addView(actions)
        }
        addView(tools)
        addView(FrameLayout(context).apply {
            color?.let { setBackgroundColor(it) }
            addView(list)
            addView(empty)
        }, LP(-1, 0, 1f))
        addView(undo)
        list.adapter = results
        list.setOnScrollChangeListener { _, _, _, _, _ -> activity.screenChanged() }
        list.emptyView = empty
        list.setOnItemClickListener { _, _, position, id ->
            val i = index(position)
            if (tracks.getOrNull(i)?.id != id) return@setOnItemClickListener
            if (chosen.isNotEmpty()) select(id) else {
                player.play(i)
                close()
            }
        }
        list.setOnItemLongClickListener { _, _, _, id -> select(id); true }
        search.setOnQueryTextListener(object : SearchView.OnQueryTextListener {
            override fun onQueryTextChange(value: String): Boolean {
                refresh()
                list.setSelection(0)
                activity.screenChanged()
                return true
            }
            override fun onQueryTextSubmit(value: String): Boolean { search.clearFocus(); return true }
        })
    }

    private fun select(id: Long) {
        search.clearFocus()
        requestFocus()
        if (!chosen.add(id)) chosen.remove(id)
        refresh()
    }

    private fun menu() {
        val ids = chosen.toSet()
        val entries = tracks.filter { it.id in ids }
        val options = mutableListOf("Add to playlist…", "Remove from queue")
        if (entries.any { it !== tracks.getOrNull(player.current) }) options.add(0, "Play next")
        if (entries.size == 1) {
            val index = tracks.indexOf(entries.single())
            if (index > 0) options.add("Move up")
            if (index < tracks.lastIndex) options.add("Move down")
        }
        options.add("Clear selection")
        AlertDialog.Builder(activity).setTitle(actions.text).setItems(options.toTypedArray()) { _, i ->
            chosen.clear()
            when (options[i]) {
                "Play next" -> player.moveNext(ids)
                "Add to playlist…" -> activity.addToPlaylist(entries.map { it.song })
                "Remove from queue" -> player.removeRows(ids)
                "Move up", "Move down" -> {
                    val id = entries.single().id
                    val at = tracks.indexOfFirst { it.id == id }
                    player.move(id, at + if (options[i] == "Move up") -1 else 1)
                }
            }
            refresh()
        }.show()
    }

    fun back(): Boolean {
        if (chosen.isNotEmpty()) {
            chosen.clear()
            refresh()
        } else if (search.query.isNotEmpty()) search.setQuery("", false)
        else return false
        return true
    }

    fun saveScreen(state: android.content.SharedPreferences.Editor) {
        state.putString("queueQuery", search.query.toString().take(512))
            .putInt("queueFirst", list.firstVisiblePosition).putInt("queueTop", list.getChildAt(0)?.top ?: 0)
    }

    fun restoreScreen(state: android.content.SharedPreferences) {
        search.setQuery(state.getString("queueQuery", ""), false)
        search.clearFocus()
        refresh()
        list.setSelectionFromTop(state.getInt("queueFirst", 0).coerceIn(0, (results.count - 1).coerceAtLeast(0)),
            state.getInt("queueTop", 0))
    }

    fun open() {
        requestFocus()
        refresh()
        list.setSelection(matches?.indexOf(player.current)?.coerceAtLeast(0) ?: player.current)
    }

    fun refresh() {
        val words = search.query.toString().split(' ').filter(String::isNotBlank)
        matches = if (words.isEmpty()) null else tracks.indices.filter { i ->
            val song = tracks[i].song
            words.all { song.name.contains(it, true) || song.details.contains(it, true) || song.source.contains(it, true) }
        }
        if (chosen.isNotEmpty()) chosen.retainAll(tracks.mapTo(mutableSetOf()) { it.id })
        actions.visibility = if (chosen.isEmpty()) GONE else VISIBLE
        actions.text = context.getString(R.string.queue_actions, chosen.size)
        empty.setText(if (tracks.isEmpty()) R.string.queue_empty else R.string.queue_no_match)
        undo.visibility = if (player.removedCount == 0) GONE else VISIBLE
        removed.text = context.getString(R.string.queue_removed, player.removedCount)
        results.notifyDataSetChanged()
    }
}
