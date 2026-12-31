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
    saved: android.content.SharedPreferences? = null,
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
    var gallery = player.preferences.getBoolean("albumGrid", true)
    val mode = button("List").apply { visibility = View.GONE }
    filter.addView(input, LP(0, -2, 1f))
    filter.addView(mode)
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
    val miniArt = ImageView(this).apply {
        scaleType = ImageView.ScaleType.CENTER_CROP
        background = shape(0xff253150.toInt(), 8)
        clipToOutline = true
        setImageResource(R.drawable.record)
    }
    val miniTitle = label(15).apply { setTypeface(null, Typeface.BOLD) }
    val miniDetail = label(12, muted)
    fun control(icon: Int, description: Int, click: () -> Unit) = ImageButton(this).apply {
        setBackgroundResource(android.R.drawable.list_selector_background)
        setColorFilter(accent)
        setImageResource(icon)
        contentDescription = getString(description)
        setOnClickListener { click() }
    }
    val toggle = control(R.drawable.ic_play, R.string.play) {
        if (player.active) player.togglePause() else if (!player.session.isActive) player.play(player.current, player.resumeMs)
    }
    val skip = control(R.drawable.ic_next, R.string.next) { player.step(false) }
    val mini = LinearLayout(this).apply {
        gravity = Gravity.CENTER_VERTICAL
        background = shape(surface, 16)
        setPadding(dp(8), dp(6), dp(6), dp(6))
        setOnClickListener { openPlayer() }
        addView(miniArt, LP(dp(42), dp(42)))
        addView(LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(miniTitle)
            addView(miniDetail)
        }, LP(0, -2, 1f).apply { marginStart = dp(12) })
        addView(toggle, LP(dp(48), dp(48)))
        addView(skip, LP(dp(48), dp(48)))
    }
    body.addView(mini, LP(-1, -2).apply { topMargin = dp(6) })
    libraryPlayer = {
        val song = player.tracks.getOrNull(player.current)?.song
        val live = player.radioTitle
        mini.visibility = if (song == null && live == null) View.GONE else View.VISIBLE
        val playing = player.active && !player.paused
        if (toggle.tag != playing) {
            toggle.tag = playing
            toggle.setImageResource(if (playing) R.drawable.ic_pause else R.drawable.ic_play)
            toggle.contentDescription = getString(if (playing) R.string.pause else R.string.play)
        }
        skip.visibility = if (live == null) View.VISIBLE else View.GONE
        val caption = live ?: player.artwork?.title ?: song?.name.orEmpty()
        val line = player.artwork?.artist?.takeIf { it.isNotBlank() } ?: player.audioStatus
        if (miniTitle.text != caption) miniTitle.text = caption
        if (miniDetail.text != line) miniDetail.text = line
        if (miniArt.tag !== player.cover) {
            miniArt.tag = player.cover
            if (player.cover == null) miniArt.setImageResource(R.drawable.record)
            else miniArt.setImageBitmap(player.cover)
        }
    }
    libraryPlayer?.invoke()
    val feature = ScrollView(this)
    val panel = LinearLayout(this).apply {
        setPadding(dp(12), dp(6), dp(12), dp(8))
        fitsSystemWindows = true
        addView(side, LP(dp(158), -1).apply { marginEnd = dp(12) })
        addView(feature, LP(dp(200), -1).apply { marginEnd = dp(16) })
        addView(body, LP(0, -1, 1f))
    }
    browser = dialog
    dialog.setContentView(panel)
    dialog.show()
    dialog.window?.setLayout(-1, -1)
    val covers = Executors.newSingleThreadExecutor()
    val cache = object : LruCache<Uri, Artwork>(8 * 1024 * 1024) {
        override fun sizeOf(key: Uri, value: Artwork) = 4096 + (value.bitmap?.allocationByteCount ?: 0)
    }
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
    var restoreTop = saved?.getInt("positionTop", 0) ?: 0

    val swatches = intArrayOf(0xff263456.toInt(), 0xff402c50.toInt(), 0xff143e48.toInt(), 0xff343059.toInt())
    class Tile(val album: Boolean, val large: Boolean = false) {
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
            val edge = if (album || large) dp(8) else 0
            setPadding(edge, dp(8), edge, dp(8))
            val art = object : FrameLayout(context) {
                override fun onMeasure(w: Int, h: Int) {
                    super.onMeasure(w, if (album) w else h)
                }
            }
            art.addView(initials)
            art.addView(image)
            val side = dp(if (large) 128 else 50)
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
            view.background = when {
                marked -> shape(0xff284563.toInt())
                album || large -> shape(surface, 16)
                else -> null
            }
            name.text = if (marked) getString(R.string.marked_title, row.title) else row.title
            info.text = row.subtitle
            val number = if (detail != null && query.shelf == Shelf.ALBUMS && !large) row.number else 0
            star.visibility = if (row.key == null && chosen.isEmpty()) View.VISIBLE else View.GONE
            star.text = if (row.favorite) "★" else "☆"
            star.setTextColor(if (row.favorite) accent else muted)
            star.contentDescription = (if (row.favorite) "Remove from favorites" else "Add to favorites") + ", " + row.title
            if (image.tag === row) return
            val uri = row.song.uri
            job?.cancel(false)
            image.tag = row
            initials.text = if (number > 0) (number % 1000).toString() else row.title.take(1).uppercase()
            val swatch = swatches[row.title.hashCode() and 3]
            initials.background = when {
                number > 0 -> null
                album || large -> GradientDrawable(GradientDrawable.Orientation.TL_BR,
                    intArrayOf(swatch, 0xff10162c.toInt())).apply { cornerRadius = dp(12).toFloat() }
                else -> shape(swatch)
            }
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
    val spotlight = Tile(true, true)
    feature.addView(spotlight.view)
    fun layout() {
        val wide = panel.width >= dp(600)
        grid.columnWidth = dp(if (panel.height < dp(440)) 114 else 142)
        val album = detail != null && query.shelf == Shelf.ALBUMS
        val split = album && wide
        val expanded = !split && detail != null && panel.height >= dp(560)
        side.visibility = if (wide && !split) View.VISIBLE else View.GONE
        feature.visibility = if (split) View.VISIBLE else View.GONE
        val width = (panel.width / 3).coerceIn(dp(172), dp(312))
        if (split && feature.layoutParams.width != width) {
            feature.layoutParams = feature.layoutParams.apply { this.width = width }
        }
        val cover = if (split) spotlight else summary
        if ((expanded || split) && cover.image.tag !== detail) cover.bind(checkNotNull(detail))
        mode.visibility = if (query.shelf == Shelf.ALBUMS && detail == null) View.VISIBLE else View.GONE
        strip.visibility = if (!wide && detail == null) View.VISIBLE else View.GONE
        collection.visibility = if (expanded) View.VISIBLE else View.GONE
        val selecting = chosen.isNotEmpty()
        actions.visibility = if (selecting) View.VISIBLE else View.GONE
        scanButton.visibility = if (!selecting && detail == null) View.VISIBLE else View.GONE
        val tracks = !selecting && items.firstOrNull()?.key == null && items.isNotEmpty()
        add.visibility = if (tracks) View.VISIBLE else View.GONE
        play.visibility = if (tracks && detail != null) View.VISIBLE else View.GONE
        val heading = if (selecting) getString(R.string.selected_count, chosen.size) else if (expanded || split) query.shelf.label else detail?.title ?: getString(R.string.library)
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
                    add.text = if (hasMore) getString(R.string.library_all) else getString(R.string.library_add, items.size)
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
    fun albums() = gallery && query.shelf == Shelf.ALBUMS && detail == null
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
            add.text = if (hasMore) getString(R.string.library_all) else getString(R.string.library_add, items.size)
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
            else if (restore > 0 || restoreTop != 0) {
                (if (albums()) grid else list).setSelectionFromTop(restore.coerceAtMost(items.lastIndex.coerceAtLeast(0)), restoreTop)
                restore = 0
                restoreTop = 0
            }
        }
    }
    val refresh = Runnable { load(0) }
    fun display() {
        mode.text = if (gallery) "List" else "Grid"
        mode.contentDescription = if (gallery) "Show album list" else "Show album grid"
        list.visibility = if (albums()) View.GONE else View.VISIBLE
        grid.visibility = if (albums()) View.VISIBLE else View.GONE
        if (albums()) { list.adapter = null; grid.adapter = cards }
        else { grid.adapter = null; list.adapter = rows }
    }
    mode.setOnClickListener {
        val first = (if (albums()) grid else list).firstVisiblePosition
        gallery = !gallery
        player.preferences.edit().putBoolean("albumGrid", gallery).apply()
        display()
        (if (albums()) grid else list).setSelection(first)
    }
    fun navigate(next: LibraryQuery, selected: LibraryRow? = null, position: Int = 0) {
        chosen.clear()
        restore = position
        input.removeCallbacks(refresh)
        hasMore = false
        screenChanged()
        query = next
        detail = selected
        feature.scrollTo(0, 0)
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
        display()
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
            screenChanged()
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
            override fun onScrollStateChanged(view: AbsListView, state: Int) {
                if (state == AbsListView.OnScrollListener.SCROLL_STATE_IDLE) screenChanged()
            }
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
    fun enqueue(start: Boolean) {
        if (hasMore) {
            val request = query
            add.isEnabled = false
            play.isEnabled = false
            status.setText(R.string.library_loading)
            status.visibility = View.VISIBLE
            onStorage({ player.library.matches(request) }, {
                add.isEnabled = true
                play.isEnabled = true
                if (items.isNotEmpty()) status.visibility = View.GONE
            }) { songs ->
                if (dialog.isShowing && request == query && songs.isNotEmpty()) {
                    append(songs, start)
                    dialog.dismiss()
                }
            }
        } else {
            append(items.map { it.song }, start)
            dialog.dismiss()
        }
    }
    add.setOnClickListener { enqueue(false) }
    play.setOnClickListener { enqueue(true) }
    more.setOnClickListener { if (!loading) load(items.size) }
    sort.setOnClickListener { navigate(query.copy(reverse = !query.reverse), detail) }
    back.setOnClickListener { leave() }
    scanButton.setOnClickListener { scan() }
    refreshLibrary = {
        cache.evictAll()
        navigate(query, detail)
    }
    dialog.goBack = ::leave
    dialog.setOnDismissListener {
        input.removeCallbacks(refresh)
        if (browser === dialog) {
            saveBrowser = null
            screenChanged()
            browser = null
            libraryPlayer = null
            refreshLibrary = null
        }
        covers.shutdownNow()
    }
    saveBrowser = { state ->
        val visible = if (albums()) grid else list
        state.putBoolean("library", true).putString("shelf", query.shelf.name)
            .putString("query", query.text.take(512)).putBoolean("reverse", query.reverse)
            .putInt("positionTop", if (restore > 0) restoreTop else visible.getChildAt(0)?.top ?: 0)
            .putInt("position", if (restore > 0) restore else visible.firstVisiblePosition)
        detail?.let {
            state.putString("group", it.key).putString("title", it.title).putString("subtitle", it.subtitle)
                .putString("cover", it.song.uri.toString()).putInt("parentIndex", parentIndex)
                .putString("parentQuery", parent.text.take(512)).putBoolean("parentReverse", parent.reverse)
        }
    }
    if (saved == null) navigate(query) else {
        val shelf = Shelf.entries.firstOrNull { it.name == saved.getString("shelf", null) } ?: Shelf.TRACKS
        parent = LibraryQuery(shelf, text = saved.getString("parentQuery", "").orEmpty(), reverse = saved.getBoolean("parentReverse", false))
        parentIndex = saved.getInt("parentIndex", 0)
        val key = saved.getString("group", null)?.takeIf { shelf.group != null }
        val row = key?.let {
            val name = saved.getString("title", "").orEmpty()
            LibraryRow(Song(Uri.parse(saved.getString("cover", "").orEmpty()), name), name,
                saved.getString("subtitle", "").orEmpty(), key)
        }
        navigate(LibraryQuery(shelf, key, saved.getString("query", "").orEmpty(), saved.getBoolean("reverse", false)),
            row, saved.getInt("position", 0))
    }
    return dialog
}
