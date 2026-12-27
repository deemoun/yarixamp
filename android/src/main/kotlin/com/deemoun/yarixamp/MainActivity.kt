package com.deemoun.yarixamp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Rect
import android.app.AlertDialog
import android.view.ViewGroup
import android.text.TextUtils
import kotlin.math.roundToInt
import android.content.ComponentName
import android.content.ServiceConnection
import android.os.IBinder
import android.os.Bundle
import android.content.pm.PackageManager
import android.os.Build
import android.view.View
import android.widget.*

internal object Native {
    init { System.loadLibrary("yarixamp_android") }
    external fun tune(context: Context, address: String)
    external fun ready(outputMode: Int = 0): Boolean
    external fun nowPlaying(): String?
    external fun walPreview(archive: ByteArray): IntArray?
    external fun skin(archive: ByteArray, modern: Boolean): Boolean
    external fun sprite(key: String): IntArray
    external fun mix(values: FloatArray)
    external fun preset(index: Int, gains: FloatArray): String?
    external fun sync(ids: LongArray, current: Int, shuffle: Boolean, repeat: Boolean, seed: Long)
    external fun step(current: Int, back: Boolean, seed: Long): Int
    external fun open(context: Context, fd: Int, extension: String, resumeMs: Int = 0, gain: Int = 0, start: Double = 0.0, end: Double = -1.0, outputMode: Int = 0)
    external fun pause(paused: Boolean)
    external fun stop()
    external fun seek(millis: Int)
    external fun parseList(data: ByteArray, extension: String): String?
    external fun exportList(entries: String, extension: String): String?
    external fun peek(current: Int): Int
    external fun preload(index: Int, fd: Int, extension: String, gain: Int, seconds: Int, start: Double = 0.0, end: Double = -1.0): Boolean
    // -2 ended, -1 unchanged, otherwise the new queue row on the existing output.
    external fun tick(snapshot: FloatArray): Int
}

class MainActivity : Activity() {
    internal lateinit var player: PlaybackService
        private set
    private val tracks get() = player.tracks
    private val current get() = player.current
    private val library get() = player.library
    private val mix get() = player.mix
    private var adjusting: Int? = null
    private var dragging = false
    private var followedId: Long? = null
    private var scrolling = false
    private val prefs get() = player.preferences
    private var pendingPick: Pair<Int,Intent>? = null
    private var pendingLists = emptyList<Song>()
    private var pendingExport: ByteArray? = null
    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            player = (binder as PlaybackService.LocalBinder).player
            mediaController = player.session.controller
            setup()
            handleOpenIntent()
            pendingPick?.let { (request, data) -> documents(request, data) }
            pendingPick = null
        }
        override fun onServiceDisconnected(name: ComponentName) { finish() }
    }

    private lateinit var main: Panel
    private lateinit var eq: Panel
    private lateinit var seek: SeekBar
    private lateinit var sliders: List<SeekBar>
    private val art by lazy { findViewById<ImageButton>(R.id.art) }
    private val playlist by lazy { findViewById<RelativeLayout>(R.id.playlist) }
    private val list by lazy { findViewById<ListView>(R.id.tracks) }
    private val rows = object : BaseAdapter() {
        override fun hasStableIds() = true
        override fun getCount() = tracks.size
        override fun getItem(position: Int) = tracks[position]
        override fun getItemId(position: Int) = tracks.getOrNull(position)?.id ?: AdapterView.INVALID_ROW_ID
        override fun getView(position: Int, reuse: View?, parent: ViewGroup): View {
            val row = reuse as? TextView ?: TextView(parent.context).apply {
                setSingleLine()
                ellipsize = TextUtils.TruncateAt.MIDDLE
                gravity = android.view.Gravity.CENTER_VERTICAL
            }
            row.styleMusicRow(prefs.getInt("rowSize", 1), prefs.getInt("rowFont", 0))
            row.text = getString(R.string.track_row, position + 1, tracks[position].song.name)
            row.isSelected = player.radioTitle == null && position == current
            row.setBackgroundColor(if (row.isSelected) 0xff54305e.toInt() else 0)
            row.setTextColor(if (row.isSelected) 0xff55fafa.toInt() else 0xffbcc2ed.toInt())
            return row
        }
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        bindService(Intent(this, PlaybackService::class.java), connection, BIND_AUTO_CREATE)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (::player.isInitialized) handleOpenIntent()
    }

    private fun handleOpenIntent() {
        if (intent.action == Intent.ACTION_VIEW) {
            val uri = intent.data
            intent.action = null
            if (uri?.scheme == "content" && intent.flags and Intent.FLAG_GRANT_READ_URI_PERMISSION != 0) {
                importFiles(Intent().setData(uri), true)
            } else player.message("Choose the file in Playlists → Import playlist or CUE.")
            return
        }
        if (intent.action != android.provider.MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH) return
        val query = intent.getStringExtra(android.app.SearchManager.QUERY).orEmpty()
        intent.action = null
        onStorage({ Unit }) { mediaController?.transportControls?.playFromSearch(query, null) }
    }

    private fun setup() {
        if (!prefs.contains("libraryFont")) {
            prefs.edit().putInt("libraryFont", prefs.getInt("rowFont", 0))
                .putInt("librarySize", prefs.getInt("rowSize", 1)).apply()
        }
        setContentView(R.layout.player)
        art.setOnClickListener {
            val cover = player.cover ?: return@setOnClickListener
            AlertDialog.Builder(this).setView(ImageView(this).apply {
                adjustViewBounds = true
                setImageBitmap(cover)
            }).setPositiveButton("Close", null).show()
        }
        list.adapter = rows
        list.setOnScrollListener(object : AbsListView.OnScrollListener {
            override fun onScrollStateChanged(view: AbsListView, state: Int) {
                scrolling = state != AbsListView.OnScrollListener.SCROLL_STATE_IDLE
            }
            override fun onScroll(view: AbsListView, first: Int, count: Int, total: Int) {}
        })
        list.setOnItemClickListener { _, _, i, _ -> player.play(i) }
        list.setOnItemLongClickListener { _, _, i, _ -> edit(i); true }
        findViewById<Button>(R.id.open).setOnClickListener { pick() }
        findViewById<Button>(R.id.library).setOnClickListener { browse() }
        findViewById<Button>(R.id.lists).setOnClickListener { playlists() }
        val deck = findViewById<LinearLayout>(R.id.deck)
        main = findViewById(R.id.player_panel)
        main.bind {
            player(player.radioTitle ?: tracks.getOrNull(current)?.song?.name ?: "Tap + Files or Library",
                if (!player.active) "STOP" else if (player.paused) "PAUSE" else "PLAY",
                if (player.radioTitle != null) (player.frame[0]*1000).toInt() else if (!player.active) player.resumeMs else seek.progress, seek.max, player.frame, mix, player.shuffle, player.repeat, eq.visibility == View.VISIBLE,
                playlist.visibility == View.VISIBLE, player.radioTitle != null,
                prefs.getInt("titleFont", 0), prefs.getInt("titleSize", 2), prefs.getBoolean("marquee", true))
        }
        eq = findViewById(R.id.equalizer_panel)
        eq.bind { equalizer(mix, adjusting) }
        val header = findViewById<Panel>(R.id.playlist_header)
        header.bind(20) {
            for (x in 25..225 step 25) sprite("PL_TOP_TILE_S", x, 0)
            sprite("PL_TOP_LEFT_S", 0, 0)
            sprite("PL_TOP_TITLE_S", 87, 0)
            sprite("PL_TOP_RIGHT_S", 250, 0)
        }
        header.button("Hide playlist", Rect(245,0,275,20)) { toggle(playlist) }
        findViewById<Button>(R.id.effects).setOnClickListener { effects() }
        findViewById<Button>(R.id.radio).setOnClickListener { radioDialog() }
        findViewById<Button>(R.id.skins).setOnClickListener { museum() }
        eq.visibility = if (prefs.getBoolean("eq", true)) View.VISIBLE else View.GONE
        playlist.visibility = if (prefs.getBoolean("playlist", true)) View.VISIBLE else View.GONE
        findViewById<Button>(R.id.settings).setOnClickListener { settings() }
        main.transportGestures(player)
        restoreSkin()
        setupPlayer()
        setupEq()
        if (!isStopped) attach()
        val root = deck.parent as LinearLayout
        root.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            val w = root.width - root.paddingLeft - root.paddingRight
            val h = root.height - root.paddingTop - root.paddingBottom
            val wide = w > h
            val direction = if (wide) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
            val usable = (h - findViewById<View>(R.id.tools).height).coerceAtLeast(1)
            val panels = if (eq.visibility == View.VISIBLE) 232 else 116
            val showList = playlist.visibility == View.VISIBLE
            val size = minOf(if (wide && showList) w / 2 else w,
                usable * 275 / (panels + if (!wide && showList) 168 else 0))
            if (root.orientation != direction || deck.layoutParams.width != size) {
                root.orientation = direction
                deck.layoutParams = LinearLayout.LayoutParams(size, -2)
                playlist.layoutParams = if (wide) LinearLayout.LayoutParams(0, -1, 1f)
                    else LinearLayout.LayoutParams(size, 0, 1f)
            }
        }
    }

    private fun settings() {
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            val pad = (20 * resources.displayMetrics.density).roundToInt()
            setPadding(pad, pad / 2, pad, pad)
        }
        fun option(key: String, label: String, enabled: Boolean, change: (Boolean) -> Unit = {}) {
            content.addView(CheckBox(this).apply {
                text = label
                textSize = 16f
                minHeight = (48 * resources.displayMetrics.density).roundToInt()
                isChecked = enabled
                setOnCheckedChangeListener { _, on ->
                    prefs.edit().putBoolean(key, on).apply()
                    change(on)
                }
            })
        }
        option("resume", "Remember playback position", prefs.getBoolean("resume", true)) {
            if (!it) player.checkpoint(0)
        }
        option("follow", "Follow the playing track", prefs.getBoolean("follow", true))
        option("gestures", "Swipe to skip · double-tap ±10 s", prefs.getBoolean("gestures", true))
        pluginControls(content)
        option("eq", "Show equalizer", eq.visibility == View.VISIBLE) { toggle(eq, false) }
        option("playlist", "Show playlist", playlist.visibility == View.VISIBLE) { toggle(playlist, false) }
        fun choice(key: String, title: Int, values: Int, default: Int) {
            content.addView(TextView(this).apply { setText(title); setTextColor(0xff55fafa.toInt()) })
            content.addView(Spinner(this).apply {
                contentDescription = getString(title)
                adapter = ArrayAdapter.createFromResource(context, values, android.R.layout.simple_spinner_dropdown_item)
                setSelection(prefs.getInt(key, default))
                onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                    override fun onItemSelected(parent: AdapterView<*>, view: View?, index: Int, id: Long) {
                        if (index == prefs.getInt(key, default)) return
                        prefs.edit().putInt(key, index).apply()
                        if (key.startsWith("title")) main.invalidate() else rows.notifyDataSetChanged()
                    }
                    override fun onNothingSelected(parent: AdapterView<*>) {}
                }
            })
        }
        choice("outputMode", R.string.output_mode, R.array.output_modes, 0)
        choice("rowFont", R.string.list_font, R.array.list_fonts, 0)
        choice("rowSize", R.string.list_text, R.array.list_sizes, 1)
        choice("libraryFont", R.string.library_font, R.array.list_fonts, 0)
        choice("librarySize", R.string.library_text, R.array.list_sizes, 1)
        choice("titleFont", R.string.title_font, R.array.list_fonts, 0)
        choice("titleSize", R.string.title_text, R.array.title_sizes, 2)
        option("marquee", getString(R.string.scroll_titles), prefs.getBoolean("marquee", true)) { main.invalidate() }
        AlertDialog.Builder(this).setTitle("Settings")
            .setView(ScrollView(this).apply { addView(content) }).setPositiveButton("Done", null).show()
    }

    private fun toggle(panel: View, save: Boolean = true) {
        panel.visibility = if (panel.visibility == View.VISIBLE) View.GONE else View.VISIBLE
        if (save) prefs.edit().putBoolean(if (panel === eq) "eq" else "playlist", panel.visibility == View.VISIBLE).apply()
        main.invalidate()
    }

    private fun setupPlayer() {
        val actions = listOf<() -> Unit>({ player.step(true) }, {
            when {
                player.radioTitle != null -> player.resume()
                tracks.isEmpty() -> pick()
                !player.active -> player.play(current, player.resumeMs)
                player.paused -> player.resume()
                else -> player.seekTo(0)
            }
        }, { player.togglePause() }, { player.stop() }, { player.step(false) }, { pick() })
        val edges = intArrayOf(0,39,62,85,108,133,162)
        buttons.forEachIndexed { i, text ->
            main.button(if (i == 5) "Add files" else text, Rect(edges[i],85,edges[i+1],116), actions[i])
        }
        main.button("Shuffle", Rect(162,85,210,116)) { player.shuffle = !player.shuffle; player.sync(false) }
        main.button("Repeat playlist", Rect(210,85,248,116)) { player.repeat = !player.repeat; player.sync(false) }
        main.button("Equalizer", Rect(216,43,242,71)) { toggle(eq) }
        main.button("Playlist", Rect(242,43,275,71)) { toggle(playlist) }
        main.slider("Volume", Rect(102,43,174,71), 100, 54) { value, _ ->
            mix[0] = value / 100f
            updateMix()
        }.progress = (mix[0] * 100).roundToInt()
        main.slider("Balance", Rect(174,43,216,71), 200, 24) { value, _ ->
            mix[1] = (value - 100) / 100f
            updateMix()
        }.progress = ((mix[1]+1) * 100).roundToInt()
        seek = main.slider("Seek", Rect(5,71,274,85), 0, 219) { value, end ->
            dragging = !end
            main.invalidate()
            if (end) player.seekTo(value)
        }
        seek.isEnabled = false
    }

    private fun setupEq() {
        eq.button("Enable or bypass EQ", Rect(0,10,43,37)) {
            mix[2] = 1f - mix[2]
            updateMix()
        }
        eq.button("Reset EQ", Rect(43,10,86,37)) { setGains(FloatArray(11)) }
        eq.button("Hide equalizer", Rect(249,0,275,14)) { toggle(eq) }
        eq.button("Presets", Rect(201,14,275,37)) {
            val presets = mutableListOf<Pair<String, FloatArray>>()
            while (true) {
                val values = FloatArray(11)
                val name = Native.preset(presets.size, values) ?: break
                presets.add(name to values)
            }
            AlertDialog.Builder(this).setTitle("Equalizer presets")
                .setItems(presets.map { it.first }.toTypedArray()) { _, i -> setGains(presets[i].second) }
                .show()
        }
        sliders = lanes.mapIndexed { i, x ->
            val box = if (i == 0) Rect(0,37,60,116) else Rect(x-2,37,x+16,116)
            eq.slider(bands[i], box, 48, -52) { value, end ->
                adjusting = if (end) null else i
                mix[2] = 1f
                mix[3+i] = value / 2f - 12
                updateMix()
            }.apply { progress = ((mix[3+i]+12)*2).roundToInt() }
        }
    }

    internal fun setGains(values: FloatArray) {
        mix[2] = 1f
        values.copyInto(mix, 3)
        sliders.forEachIndexed { i, bar -> bar.progress = ((values[i]+12)*2).roundToInt() }
        updateMix()
    }

    private fun updateMix() {
        player.updateMix()
        eq.invalidate()
        main.invalidate()
    }

    private val observer = ::render

    private fun attach() {
        player.changed = observer
        render(true)
    }

    private fun render(queueChanged: Boolean) {
        if (art.tag !== player.cover) {
            art.tag = player.cover
            art.setImageBitmap(player.cover)
            art.visibility = if (player.cover == null) View.GONE else View.VISIBLE
        }
        if (queueChanged) {
            dragging = false
            rows.notifyDataSetChanged()
            main.contentDescription = player.radioTitle ?: tracks.getOrNull(current)?.song?.name ?: "Local player"
            val id = tracks.getOrNull(current)?.id
            if (id != null && id != followedId && !scrolling && prefs.getBoolean("follow", true)) {
                val first = list.firstVisiblePosition
                val last = list.lastVisiblePosition
                if (last < first || current !in (first - 10)..(last + 10)) list.setSelection(current)
                else if (current !in first..last) list.smoothScrollToPosition(current)
            }
            followedId = id
        }
        if (!dragging) {
            seek.max = (player.frame[1] * 1000).toInt()
            seek.isEnabled = seek.max > 0
            seek.progress = (player.frame[0] * 1000).toInt()
        }
        main.invalidate()
    }

    internal fun <T> onStorage(task: () -> T, complete: () -> Unit = {}, done: (T) -> Unit) {
        player.onStorage(task, complete) { if (!isDestroyed && !isFinishing) done(it) }
    }

    private fun playlists() {
        if (!player.ready) return
        onStorage({ library.names() }) { names ->
            val actions = listOf("Save current as…", "Import playlist or CUE…", "Export queue…", "Scan music folder…", "Clear current queue") + names.map { "♫  $it" }
            AlertDialog.Builder(this).setTitle("Playlists · ${tracks.size} tracks")
                .setItems(actions.toTypedArray()) { _, i ->
                    when (i) {
                        0 -> saveAs(names)
                        1 -> pick(true)
                        2 -> export()
                        3 -> folder(emptyList())
                        4 -> confirm("Clear the current queue? Saved lists and files will stay.", "Clear") {
                            player.restore(Playlist(emptyList(), 0), true)
                        }
                        else -> {
                            val name = names[i-5]
                            AlertDialog.Builder(this).setTitle(name)
                                .setItems(arrayOf("Open", "Append", "Delete saved list")) { _, action ->
                                    if (action == 2) confirm("Delete “$name”? Files will stay.", "Delete") {
                                        onStorage({ library.remove(name) }) { player.message("Playlist deleted") }
                                    } else onStorage({ library.load(name) }) {
                                        if (action == 0) player.restore(it, true) else player.append(it.songs, false)
                                    }
                                }.show()
                        }
                    }
                }.show()
        }
    }

    internal fun confirm(question: String, label: String, action: () -> Unit) {
        AlertDialog.Builder(this).setMessage(question).setNegativeButton("Cancel", null)
            .setPositiveButton(label) { _, _ -> action() }.show()
    }

    private fun saveAs(names: List<String>) {
        if (tracks.isEmpty()) return player.message("Add tracks first.")
        val input = EditText(this).apply {
            hint = "Playlist name"
            setSingleLine()
            filters = arrayOf(android.text.InputFilter.LengthFilter(80))
        }
        AlertDialog.Builder(this).setTitle("Save playlist").setView(input)
            .setNegativeButton("Cancel", null).setPositiveButton("Save") { _, _ ->
                val name = input.text.toString().trim()
                if (name.isBlank()) return@setPositiveButton player.message("Enter a playlist name.")
                val queue = player.snapshot()
                val save = { onStorage({ library.save(name, queue) }) { player.message("Saved $name") } }
                if (name in names) confirm("Replace “$name”?", "Replace", save) else save()
            }.show()
    }

    private val permission get() = if (Build.VERSION.SDK_INT >= 33)
        android.Manifest.permission.READ_MEDIA_AUDIO else android.Manifest.permission.READ_EXTERNAL_STORAGE

    private fun browse() {
        if (!player.ready) return
        showLibrary(prefs.getInt("librarySize", 1), prefs.getInt("libraryFont", 0), { query, offset, result -> onStorage({ library.search(query, offset) }, done = result) },
            { songs, start -> player.append(songs, start) }, {
                if (checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) scan()
                else requestPermissions(arrayOf(permission), 2)
            })
    }

    private var scanning = false

    private fun scan() {
        if (scanning) return
        scanning = true
        val progress = Toast.makeText(this, "Scanning music…", Toast.LENGTH_SHORT)
        progress.show()
        onStorage({ library.scan() }, { scanning = false; progress.cancel() }) { count ->
            player.catalogChanged?.invoke(true)
            player.message("Found $count tracks")
            if (!isStopped) browse()
        }
    }

    override fun onRequestPermissionsResult(request: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(request, permissions, results)
        if (request == 2) {
            if (results.firstOrNull() == PackageManager.PERMISSION_GRANTED) scan()
            else player.message("Music access denied. You can still use + Files.")
        }
    }

    private fun edit(index: Int) {
        val track = tracks.getOrNull(index) ?: return
        val options = mutableListOf("Remove from playlist")
        if (index > 0) options.add("Move up")
        if (index < tracks.lastIndex) options.add("Move down")
        AlertDialog.Builder(this).setTitle(track.song.name).setItems(options.toTypedArray()) { _, i ->
            val selected = tracks[current]
            tracks.removeAt(index)
            when (options[i]) {
                "Move up" -> tracks.add(index-1, track)
                "Move down" -> tracks.add(index+1, track)
                else -> if (selected == track && player.radioTitle == null) player.stop()
            }
            player.current = tracks.indexOf(selected).takeIf { it >= 0 } ?: minOf(index, tracks.lastIndex.coerceAtLeast(0))
            player.sync()
        }.show()
    }

    private fun pick(playlist: Boolean = false) {
        if (!player.ready) return
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
            // Some document providers classify Monkey’s Audio as binary data.
            if (!playlist) putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("audio/*", "application/octet-stream"))
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
            putExtra(Intent.EXTRA_LOCAL_ONLY, true)
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        }, if (playlist) 2 else 1)
    }

    private fun folder(lists: List<Song>) {
        pendingLists = lists
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
            putExtra(Intent.EXTRA_LOCAL_ONLY, true)
        }, if (lists.isEmpty()) 3 else 4)
    }

    private fun export() {
        if (tracks.isEmpty()) return player.message("Add tracks first.")
        val queue = tracks.map { it.song }
        AlertDialog.Builder(this).setTitle("Export queue · relative paths")
            .setItems(playlistFormats.map { it.uppercase() }.toTypedArray()) { _, i ->
                val format = playlistFormats[i]
                onStorage({ exportQueue(queue, format) }) { bytes ->
                    pendingExport = bytes
                    startActivityForResult(Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        type = "application/octet-stream"
                        putExtra(Intent.EXTRA_LOCAL_ONLY, true)
                        putExtra(Intent.EXTRA_TITLE, "YarixAmp.$format")
                    }, 5)
                }
            }.show()
    }

    @Deprecated("Platform document picker callback")
    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        super.onActivityResult(request, result, data)
        if (result != RESULT_OK || data == null) {
            pendingExport = null
            pendingLists = emptyList()
            return
        }
        if (::player.isInitialized) documents(request, data) else pendingPick = request to data
    }

    private fun documents(request: Int, data: Intent) {
        if (request == 1 || request == 2) return importFiles(data, request == 2)
        val uri = data.data?.takeIf { it.scheme == "content" } ?: return
        if (request == 6) return importPlugin(uri)
        if (request == 5) {
            val bytes = pendingExport ?: return player.message("Please export again.")
            pendingExport = null
            onStorage({
                val output = contentResolver.openOutputStream(uri, "wt") ?: throw PlaylistError("Cannot write playlist.")
                output.use { it.write(bytes) }
            }) { player.message("Playlist exported") }
            return
        }
        if (request != 3 && request != 4) return
        val scan = request == 3
        val lists = pendingLists
        pendingLists = emptyList()
        if (!scan && lists.isEmpty()) return player.message("Please select the playlist again.")
        onStorage({
            val files = contentResolver.folderFiles(uri)
            val result = contentResolver.importLists(lists, files, scan)
            if (scan) {
                if (result.songs.isNotEmpty())
                    contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                library.indexFolder(uri, result.songs)
            }
            result
        }) { result ->
            if (scan) {
                player.message(result.report())
                player.catalogChanged?.invoke(true)
                if (!isStopped) browse()
            } else addImported(result, uri)
        }
    }

    private fun addSongs(songs: List<Song>, play: Boolean, tree: android.net.Uri? = null) {
        onStorage({
            val grants = if (tree != null) listOf(tree) else songs.map { it.uri }.distinct()
            var temporary = false
            for (uri in grants) {
                try {
                    contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                } catch (_: SecurityException) { temporary = true }
            }
            temporary
        }) { temporary ->
            if (temporary) player.message("Some files may need to be picked again after restart.")
            player.append(songs, play && !isStopped)
        }
    }

    private fun addImported(result: Imported, tree: android.net.Uri? = null) {
        if (result.songs.isEmpty()) return player.message(result.report())
        AlertDialog.Builder(this).setTitle("Import · ${result.report()}")
            .setNegativeButton("Cancel", null)
            .setNeutralButton("Append") { _, _ -> addSongs(result.songs, false, tree) }
            .setPositiveButton("Play") { _, _ -> addSongs(result.songs, true, tree) }.show()
    }

    private fun importFiles(data: Intent, playlist: Boolean) {
        val uris = data.clipData?.let { clip -> List(clip.itemCount) { clip.getItemAt(it).uri } }
            ?: listOfNotNull(data.data)
        onStorage({
            uris.filterNotNull().filter { it.scheme == "content" }.map { library.document(it) }
        }) { added ->
            if (added.isEmpty()) return@onStorage
            val (lists, audio) = added.partition { it.extension in playlistFormats }
            when {
                lists.isEmpty() && playlist && audio.any { it.extension != "ape" } -> player.message("Choose APE, CUE, M3U, M3U8, PLS or XSPF.")
                lists.isEmpty() -> addSongs(audio, true)
                audio.isEmpty() -> confirm("Choose the music folder referenced by the playlist. Only local files inside it will be matched.",
                    "Choose folder") { folder(lists) }
                else -> onStorage({ contentResolver.importLists(lists, audio, false) }) { addImported(it) }
            }
        }
    }

    private var isStopped = false

    override fun onStart() {
        super.onStart()
        isStopped = false
        if (::player.isInitialized) attach()
    }

    override fun onStop() {
        isStopped = true
        if (::player.isInitialized && player.changed === observer) player.changed = null
        if (::player.isInitialized) player.checkpoint()
        super.onStop()
    }

    override fun onDestroy() {
        unbindService(connection)
        super.onDestroy()
    }
}
