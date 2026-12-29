package com.deemoun.yarixamp

import android.graphics.Typeface
import android.app.Dialog
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.text.TextUtils
import android.util.LruCache
import android.view.Gravity
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.LinearLayout.LayoutParams as LP
import java.util.concurrent.Executors
import java.util.concurrent.Future
import android.view.View
import android.widget.*

private val listFonts = arrayOf(Typeface.DEFAULT, Typeface.DEFAULT_BOLD, Typeface.MONOSPACE, Typeface.SERIF)

internal fun musicFont(index: Int) = listFonts.getOrElse(index) { Typeface.DEFAULT }

internal fun TextView.styleMusicRow(size: Int, font: Int) {
    val style = size * listFonts.size + font
    if (tag == style) return
    tag = style
    typeface = musicFont(font)
    textSize = 14f + size * 2
    minimumHeight = ((48 + 6 * size) * resources.displayMetrics.density).toInt()
    setPaddingRelative(minimumHeight / 4, 0, minimumHeight / 4, 0)
}

internal fun MainActivity.showLibrary(
    size: Int, font: Int,
    search: (LibraryQuery, Int, (List<LibraryRow>) -> Unit) -> Unit,
    append: (List<Song>, Boolean) -> Unit,
    scan: () -> Unit
): Dialog {
    val accent = Native.skinAccent().takeIf { Color.luminance(it) >= .38f } ?: 0xff55fafa.toInt()
    val muted = 0xffb5bfdf.toInt()
    val surface = 0xff18203b.toInt()
    fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()
    fun shape(color: Int, radius: Int = 12) = GradientDrawable().apply {
        cornerRadius = dp(radius).toFloat()
        setColor(color)
    }
    fun label(sp: Int, ink: Int = Color.WHITE) = TextView(this).apply {
        setTextColor(ink)
        textSize = sp.toFloat()
        setSingleLine()
        ellipsize = TextUtils.TruncateAt.END
    }
    fun button(title: String) = Button(this, null, android.R.attr.borderlessButtonStyle).apply {
        text = title
        isAllCaps = false
        minWidth = dp(48)
        minimumWidth = dp(48)
        minHeight = dp(48)
        textSize = 15f
        setPadding(dp(11), 0, dp(11), 0)
        setTextColor(accent)
    }
    val dialog = object : Dialog(this, R.style.YarixTheme) {
        var goBack: (() -> Unit)? = null
        override fun cancel() {
            goBack?.invoke() ?: super.cancel()
        }
    }
    val header = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
    val back = button("←").apply { textSize = 24f }
    val title = label(23).apply { isAccessibilityHeading = true; setTypeface(null, Typeface.BOLD) }
    val actions = button("Actions").apply { visibility = View.GONE }
    val scanButton = button("Scan")
    val add = button("Add")
    val play = button("Play").apply {
        background = shape(accent)
        setTextColor(0xff0b0f21.toInt())
    }
    header.addView(back)
    header.addView(title, LP(0, -2, 1f))
    header.addView(actions)
    header.addView(scanButton)
    header.addView(add)
    header.addView(play)
    val filter = LinearLayout(this).apply {
        gravity = Gravity.CENTER_VERTICAL
        background = shape(surface, 16)
    }
    val input = SearchView(this).apply {
        isIconified = false
        maxWidth = Int.MAX_VALUE
        imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        clearFocus()
    }
    val sort = button("A–Z")
    filter.addView(input, LP(0, -2, 1f))
    filter.addView(sort)
    val tabs = LinearLayout(this)
    val rail = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    val side = ScrollView(this).apply { addView(rail) }
    val strip = HorizontalScrollView(this).apply {
        isHorizontalScrollBarEnabled = false
        addView(tabs)
    }
    val list = ListView(this).apply {
        id = android.R.id.list
        dividerHeight = 0
    }
    val more = button(getString(R.string.show_more))
    list.addFooterView(more)
    val grid = GridView(this).apply {
        numColumns = GridView.AUTO_FIT
        horizontalSpacing = dp(12)
        verticalSpacing = dp(14)
        stretchMode = GridView.STRETCH_COLUMN_WIDTH
    }
    val status = TextView(this).apply {
        gravity = Gravity.CENTER
        textSize = 16f
        setTextColor(muted)
        setPadding(dp(16), dp(8), dp(16), dp(8))
        accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
    }
    val collection = FrameLayout(this)
    val body = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        addView(header)
        addView(strip)
        addView(collection)
        addView(filter, LP(-1, -2).apply { setMargins(0, dp(6), 0, dp(10)) })
        addView(FrameLayout(context).apply {
            addView(list)
            addView(grid)
            addView(status)
        }, LP(-1, 0, 1f))
    }
    val panel = LinearLayout(this).apply {
        setPadding(dp(12), dp(6), dp(12), dp(8))
        fitsSystemWindows = true
        addView(side, LP(dp(158), -1).apply { marginEnd = dp(12) })
        addView(body, LP(0, -1, 1f))
    }
    dialog.setContentView(panel)
    dialog.show()
    dialog.window?.setLayout(-1, -1)
    val covers = Executors.newSingleThreadExecutor()
    val cache = LruCache<Uri, Artwork>(32)
    val items = mutableListOf<LibraryRow>()
    val chosen = linkedSetOf<LibraryRow>()
    var query = LibraryQuery()
    var detail: LibraryRow? = null
    var parent = query
    var parentIndex = 0
    var revision = 0
    var loading = false
    var hasMore = false
    var restore = 0

    val swatches = intArrayOf(0xff263456.toInt(), 0xff402c50.toInt(), 0xff143e48.toInt(), 0xff343059.toInt())
    class Tile(album: Boolean, val large: Boolean = false) {
        val image = ImageView(this@showLibrary).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            clipToOutline = true
            background = shape(Color.TRANSPARENT)
        }
        val initials = label(if (album || large) 36 else 20, accent).apply {
            gravity = Gravity.CENTER
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
        val name = label((if (large) 19 else 14) + size * 2).apply {
            typeface = musicFont(font)
            if (large) { setSingleLine(false); maxLines = 2 }
        }
        val info = label(12 + size, muted).apply { typeface = musicFont(font) }
        val star = button("☆").apply { textSize = 24f; isFocusable = false }
        var job: Future<*>? = null
        val view = LinearLayout(this@showLibrary).apply {
            tag = this@Tile
            orientation = if (album) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, dp(6), 0, dp(6))
            val art = object : FrameLayout(context) {
                override fun onMeasure(w: Int, h: Int) {
                    super.onMeasure(w, if (album) w else h)
                }
            }
            art.addView(initials)
            art.addView(image)
            val side = dp(if (large) 96 else 50)
            addView(art, if (album) LP(-1, -2) else LP(side, side))
            val lines = LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(if (album) dp(2) else dp(12), dp(5), dp(4), dp(5))
                addView(name)
                addView(info)
            }
            addView(lines, if (album) LP(-1, -2) else LP(0, -2, 1f))
            if (!album && !large) addView(star)
        }
        fun bind(row: LibraryRow) {
            val marked = row in chosen
            view.isSelected = marked
            view.background = if (marked) shape(0xff284563.toInt()) else null
            name.text = if (marked) getString(R.string.marked_title, row.title) else row.title
            info.text = row.subtitle
            val uri = row.song.uri
            job?.cancel(false)
            image.tag = row
            val number = if (detail != null && query.shelf == Shelf.ALBUMS && !large) row.number else 0
            initials.text = if (number > 0) (number % 1000).toString() else row.title.take(1).uppercase()
            initials.background = if (number > 0) null else shape(swatches[row.title.hashCode() and 3])
            star.visibility = if (row.key == null && chosen.isEmpty()) View.VISIBLE else View.GONE
            star.text = if (row.favorite) "★" else "☆"
            star.setTextColor(if (row.favorite) accent else muted)
            star.contentDescription = (if (row.favorite) "Remove from favorites" else "Add to favorites") + ", " + row.title
            if (number > 0) {
                image.setImageDrawable(null)
                return
            }
            val cached = cache.get(uri)
            image.setImageBitmap(cached?.bitmap)
            if (cached == null && !covers.isShutdown) job = covers.submit {
                val result = runCatching { contentResolver.artwork(uri) }.getOrNull()
                    ?: Artwork(null, null, null, null)
                cache.put(uri, result)
                runOnUiThread {
                    if (image.tag === row && dialog.isShowing) image.setImageBitmap(result.bitmap)
                }
            }
        }
    }

    val summary = Tile(false, true)
    collection.addView(summary.view)
    fun layout() {
        val wide = panel.width >= dp(600)
        grid.columnWidth = dp(if (panel.height < dp(440)) 114 else 142)
        val expanded = detail != null && panel.height >= dp(500)
        side.visibility = if (wide) View.VISIBLE else View.GONE
        strip.visibility = if (!wide && detail == null) View.VISIBLE else View.GONE
        collection.visibility = if (expanded) View.VISIBLE else View.GONE
        val selecting = chosen.isNotEmpty()
        actions.visibility = if (selecting) View.VISIBLE else View.GONE
        scanButton.visibility = if (!selecting && detail == null) View.VISIBLE else View.GONE
        val tracks = !selecting && items.firstOrNull()?.key == null && items.isNotEmpty()
        add.visibility = if (tracks) View.VISIBLE else View.GONE
        play.visibility = if (tracks && detail != null) View.VISIBLE else View.GONE
        val heading = if (selecting) getString(R.string.selected_count, chosen.size) else if (expanded) query.shelf.label else detail?.title ?: getString(R.string.library)
        if (title.text != heading) title.text = heading
    }
    panel.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> layout() }

    fun adapter(album: Boolean) = object : BaseAdapter() {
        override fun getCount() = items.size
        override fun getItem(position: Int) = items[position]
        override fun getItemId(position: Int) = position.toLong()
        override fun getView(position: Int, reuse: View?, parent: ViewGroup): View {
            val tile = reuse?.tag as? Tile ?: Tile(album)
            val row = items[position]
            tile.bind(row)
            tile.star.setOnClickListener {
                val favorite = !row.favorite
                onStorage({ player.library.mark(row.song, favorite) }) {
                    if (!dialog.isShowing || items.getOrNull(position) !== row) return@onStorage
                    if (!favorite && query.shelf == Shelf.FAVORITES) items.removeAt(position)
                    else items[position] = row.copy(favorite = favorite)
                    notifyDataSetChanged()
                    add.text = getString(R.string.library_add, items.size)
                    if (items.isEmpty()) {
                        add.visibility = View.GONE
                        status.setText(R.string.favorites_hint)
                        status.visibility = View.VISIBLE
                    }
                }
            }
            return tile.view
        }
    }
    val rows = adapter(false)
    val cards = adapter(true)
    fun albums() = query.shelf == Shelf.ALBUMS && detail == null
    fun showRows() {
        if (albums()) cards.notifyDataSetChanged() else rows.notifyDataSetChanged()
    }
    fun load(offset: Int) {
        val id = ++revision
        loading = true
        if (offset == 0) {
            items.clear()
            showRows()
            status.setText(R.string.library_loading)
            status.visibility = View.VISIBLE
            play.visibility = View.GONE
            add.visibility = View.GONE
        }
        more.visibility = View.GONE
        search(query, offset) { page ->
            if (id != revision || !dialog.isShowing) return@search
            items.addAll(page.take(Library.PAGE))
            hasMore = page.size > Library.PAGE
            more.visibility = if (hasMore) View.VISIBLE else View.GONE
            layout()
            add.text = getString(R.string.library_add, items.size)
            status.visibility = if (items.isEmpty()) View.VISIBLE else View.GONE
            status.text = when {
                query.text.isNotBlank() -> "No matches"
                query.shelf == Shelf.FAVORITES -> getString(R.string.favorites_hint)
                query.shelf == Shelf.RECENT -> "Play an indexed track to see it here."
                query.shelf == Shelf.FOLDERS -> "Use Scan or Playlists → Scan music folder to add folders."
                query.shelf == Shelf.GENRES -> "No genres found. Scan music with genre tags."
                else -> "Tap Scan to index music on this device."
            }
            showRows()
            loading = false
            if (restore >= items.size && hasMore) load(items.size)
            else if (restore > 0) {
                (if (albums()) grid else list).setSelection(restore)
                restore = 0
            }
        }
    }
    val refresh = Runnable { load(0) }
    fun navigate(next: LibraryQuery, selected: LibraryRow? = null, position: Int = 0) {
        chosen.clear()
        restore = position
        input.removeCallbacks(refresh)
        hasMore = false
        query = next
        detail = selected
        if (selected != null) summary.bind(selected)
        layout()
        back.contentDescription = if (selected == null) "Close library" else "Back to ${query.shelf.label}"
        input.clearFocus()
        input.setQuery(query.text, false)
        input.queryHint = if (selected == null) "Search ${query.shelf.label.lowercase()}" else "Search tracks"
        sort.text = when {
            query.shelf == Shelf.RECENT -> if (query.reverse) "Oldest" else "Newest"
            selected != null && query.shelf == Shelf.ALBUMS -> if (query.reverse) "9–1" else "1–9"
            else -> if (query.reverse) "Z–A" else "A–Z"
        }
        sort.contentDescription = "Sort order, ${sort.text}"
        for (bar in listOf(tabs, rail)) for (i in 0 until bar.childCount) {
            val tab = bar.getChildAt(i) as Button
            tab.isSelected = i == query.shelf.ordinal
            tab.background = shape(if (tab.isSelected) surface else Color.TRANSPARENT)
            tab.setTextColor(if (tab.isSelected) accent else muted)
        }
        list.visibility = if (albums()) View.GONE else View.VISIBLE
        grid.visibility = if (albums()) View.VISIBLE else View.GONE
        if (albums()) { list.adapter = null; grid.adapter = cards }
        else { grid.adapter = null; list.adapter = rows }
        load(0)
    }
    fun select(row: LibraryRow?) {
        if (row == null) chosen.clear() else if (!chosen.add(row)) chosen.remove(row)
        layout()
        showRows()
    }
    fun leave() {
        if (chosen.isNotEmpty()) return select(null)
        if (detail == null) dialog.dismiss() else navigate(parent, position = parentIndex)
    }
    for (shelf in Shelf.entries) for (bar in listOf(tabs, rail)) {
        bar.addView(button(shelf.label).apply {
            if (bar === rail) gravity = Gravity.START or Gravity.CENTER_VERTICAL
            setOnClickListener { navigate(LibraryQuery(shelf)) }
        }, LP(if (bar === rail) -1 else -2, -2))
    }
    input.setOnQueryTextListener(object : SearchView.OnQueryTextListener {
        override fun onQueryTextChange(value: String): Boolean {
            if (value == query.text) return true
            query = query.copy(text = value)
            restore = 0
            revision++
            loading = true
            items.clear()
            showRows()
            add.visibility = View.GONE
            play.visibility = View.GONE
            input.removeCallbacks(refresh)
            input.postDelayed(refresh, 150)
            return true
        }
        override fun onQueryTextSubmit(value: String): Boolean { input.clearFocus(); return true }
    })
    for (view in listOf<AbsListView>(list, grid)) {
        view.onItemClickListener = AdapterView.OnItemClickListener { _, _, index, _ ->
            val row = items.getOrNull(index) ?: return@OnItemClickListener
            if (chosen.isNotEmpty()) select(row) else if (row.key != null) {
                parent = query
                parentIndex = view.firstVisiblePosition
                navigate(LibraryQuery(query.shelf, row.key), row)
            } else {
                append(listOf(row.song), true)
                dialog.dismiss()
            }
        }
        view.setOnItemLongClickListener { _, _, index, _ ->
            select(items.getOrNull(index) ?: return@setOnItemLongClickListener false)
            true
        }
        view.setOnScrollListener(object : AbsListView.OnScrollListener {
            override fun onScrollStateChanged(view: AbsListView, state: Int) {}
            override fun onScroll(view: AbsListView, first: Int, count: Int, total: Int) {
                if (!loading && hasMore && count > 0 && first + count >= total - 12) load(items.size)
            }
        })
    }
    actions.setOnClickListener {
        val rows = chosen.toList()
        val shelf = query.shelf
        android.app.AlertDialog.Builder(this).setTitle(title.text)
            .setItems(arrayOf("Play next", "Add to queue", "Add to playlist…")) { _, action ->
                onStorage({ player.library.selection(shelf, rows) }) { songs ->
                    if (!dialog.isShowing) return@onStorage
                    if (songs.isEmpty()) return@onStorage player.message("No tracks available")
                    select(null)
                    when (action) {
                        0 -> player.playNext(songs)
                        1 -> append(songs, false)
                        else -> return@onStorage addToPlaylist(songs)
                    }
                    player.message(if (action == 0) "Playing next · ${songs.size}" else "Added to queue · ${songs.size}")
                }
            }.show()
    }
    add.setOnClickListener { append(items.map { it.song }, false); dialog.dismiss() }
    play.setOnClickListener { append(items.map { it.song }, true); dialog.dismiss() }
    more.setOnClickListener { if (!loading) load(items.size) }
    sort.setOnClickListener { navigate(query.copy(reverse = !query.reverse), detail) }
    back.setOnClickListener { leave() }
    scanButton.setOnClickListener { dialog.dismiss(); scan() }
    dialog.goBack = ::leave
    dialog.setOnDismissListener {
        input.removeCallbacks(refresh)
        covers.shutdownNow()
    }
    navigate(query)
    return dialog
}
