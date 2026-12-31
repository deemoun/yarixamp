package com.deemoun.yarixamp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Rect
import android.app.AlertDialog
import android.view.ViewGroup
import android.graphics.drawable.GradientDrawable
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
    external fun nowPlaying(kbps: IntArray): String?
    external fun skinAccent(): Int
    external fun skinPreview(archive: ByteArray, modern: Boolean, keys: Array<String>, atlas: HashMap<String, IntArray>): Array<IntArray>?
    external fun skin(archive: ByteArray, modern: Boolean, atlas: HashMap<String, IntArray> = hashMapOf()): Boolean
    external fun sprite(key: String): IntArray
    external fun mix(values: FloatArray)
    external fun preset(index: Int, gains: FloatArray): String?
    external fun sync(ids: LongArray, current: Int, shuffle: Boolean, repeat: Boolean, seed: Long, one: Boolean = false, priority: Int = 0)
    external fun step(current: Int, back: Boolean, seed: Long): Int
    external fun open(context: Context, fd: Int, extension: String, resumeMs: Int = 0, gain: Int = 0, start: Double = 0.0, end: Double = -1.0, outputMode: Int = 0)
    external fun outputDevice(): Int
    external fun pause(paused: Boolean)
    external fun stop()
    external fun seek(millis: Int)
    external fun parseList(data: ByteArray, extension: String): String?
    external fun exportList(entries: String, extension: String): String?
    external fun peek(current: Int): Int
    external fun preload(index: Int, fd: Int, extension: String, gain: Int, seconds: Int, start: Double = 0.0, end: Double = -1.0): Boolean
    // -2 ended, -1 unchanged, otherwise the new queue row on the existing output.
    external fun visualization(samples: FloatArray): Boolean
    external fun tick(snapshot: FloatArray, spectrum: Boolean = true): Int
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
    private var wal: Wal? = null
    private val modern get() = wal?.modern != null
    private val columns get() = wal?.fixed?.width ?: if (modern) Modern.WIDTH else 275
    private val panelHeight get() = wal?.fixed?.height ?: if (modern) Modern.HEIGHT else 116
    private val classicPro get() = wal?.classicPro
    private val auxiliary get() = if (classicPro != null || modern) columns else 275
    private val eqHeight get() = if (classicPro != null) ClassicPro.EQ_HEIGHT else 116
    private var unmuted = .8f
    private var followedId: Long? = null
    private var scrolling = false
    private val prefs get() = player.preferences
    private var pendingPick: Pair<Int,Intent>? = null
    private var pickerToken: String? = null
    private var recreated = false
    internal var saveBrowser: ((android.content.SharedPreferences.Editor) -> Unit)? = null
    internal var options: Pair<AlertDialog, Options>? = null
        set(value) {
            field = value
            screenChanged()
        }
    private val screen by lazy { getSharedPreferences("screen", MODE_PRIVATE) }
    private var pendingExport: ByteArray? = null
    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            player = (binder as PlaybackService.LocalBinder).player
            mediaController = player.session.controller
            setup()
            if (intent.action == Intent.ACTION_MAIN || recreated) {
                onStorage({ Unit }) { if (player.ready && !isStopped) restoreScreen() }
            } else handleOpenIntent()
            pendingPick?.let { (request, data) -> documents(request, data) }
            pendingPick = null
        }
        override fun onServiceDisconnected(name: ComponentName) { finish() }
    }

    private lateinit var main: Panel
    private lateinit var eq: Panel
    private lateinit var seek: SeekBar
    private lateinit var sliders: List<SeekBar>
    private var nowPlaying: NowPlaying? = null
    private val outputName by lazy { findViewById<TextView>(R.id.output_name) }
    private val outputState by lazy { findViewById<TextView>(R.id.output_state) }
    private var audioDialog: AlertDialog? = null
    private var updateAudioDialog: (() -> Unit)? = null
    private val art by lazy { findViewById<ImageButton>(R.id.art) }
    private val playlist by lazy { findViewById<RelativeLayout>(R.id.playlist) }
    private val list by lazy { findViewById<ListView>(R.id.tracks) }
    private val scrollTrack by lazy { if (Build.VERSION.SDK_INT >= 29) list.verticalScrollbarTrackDrawable else null }
    private val scrollThumb by lazy { if (Build.VERSION.SDK_INT >= 29) list.verticalScrollbarThumbDrawable else null }
    private val covers = QueueCovers()
    private val rows = object : BaseAdapter() {
        override fun hasStableIds() = true
        override fun getCount() = tracks.size
        override fun getItem(position: Int) = tracks[position]
        override fun getItemId(position: Int) = tracks.getOrNull(position)?.id ?: AdapterView.INVALID_ROW_ID
        override fun getView(position: Int, reuse: View?, parent: ViewGroup): View {
            val row = reuse as? TrackLabel ?: TrackLabel(parent.context)
            row.styleMusicRow(prefs.getInt("rowSize", 1), prefs.getInt("rowFont", 0))
            val song = tracks[position].song
            val issue = if (song.uri.scheme == "missing") FileIssue.MISSING else player.problems[song.uri]
            val title = if (issue == null) song.name else "⚠ ${issue.label} · ${song.name}"
            row.text = getString(R.string.track_row, position + 1, title)
            row.isSelected = player.radioTitle == null && position == current
            row.setBackgroundColor(if (row.isSelected) wal?.selection ?: 0xff193e53.toInt() else 0)
            row.setTextColor(if (row.isSelected) wal?.current ?: 0xff55fafa.toInt() else wal?.text ?: 0xffbcc2ed.toInt())
            row.bind(covers, song.uri.takeIf { issue == null && prefs.getBoolean("queueCovers", true) },
                if (row.isSelected) player.audioStatus else null, player.active, player.paused)
            return row
        }
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        recreated = state != null
        pickerToken = state?.getString("pickerToken")
        bindService(Intent(this, PlaybackService::class.java), connection, BIND_AUTO_CREATE)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("pickerToken", pickerToken)
    }

    private fun restoreScreen() {
        if (screen.contains("first") && tracks.isNotEmpty()) {
            followedId = tracks.getOrNull(current)?.id
            list.setSelectionFromTop(screen.getInt("first", 0).coerceIn(tracks.indices), screen.getInt("top", 0))
        }
        if (screen.getBoolean("library", false)) browse(screen)
        if (screen.getBoolean("playing", false)) {
            openPlayer(screen.getBoolean("queue", false))
            nowPlaying?.restoreScreen(screen)
        }
        when (screen.getString("options", null)) {
            "settings" -> settings()
            "effects" -> effects()
        }
        options?.second?.let {
            it.pageIndex = screen.getInt("tab", 0)
            it.pageScroll = screen.getInt("offset", 0)
        }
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
        findViewById<View>(R.id.audio_route).setOnClickListener { audioOutput() }
        art.setOnClickListener { openPlayer() }
        list.adapter = rows
        list.setOnScrollListener(object : AbsListView.OnScrollListener {
            override fun onScrollStateChanged(view: AbsListView, state: Int) {
                scrolling = state != AbsListView.OnScrollListener.SCROLL_STATE_IDLE
                if (!scrolling) screenChanged()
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
        eq = findViewById(R.id.equalizer_panel)
        findViewById<Button>(R.id.effects).setOnClickListener { effects() }
        findViewById<Button>(R.id.radio).setOnClickListener { radioDialog() }
        findViewById<Button>(R.id.skins).setOnClickListener { museum() }
        eq.visibility = if (prefs.getBoolean("eq", true)) View.VISIBLE else View.GONE
        playlist.visibility = if (prefs.getBoolean("playlist", true)) View.VISIBLE else View.GONE
        findViewById<Button>(R.id.settings).setOnClickListener { settings() }
        bindSkin(null)
        restoreSkin()
        if (!isStopped) attach()
        val root = deck.parent as LinearLayout
        val tools = findViewById<LinearLayout>(R.id.tools)
        val actions = findViewById<LinearLayout>(R.id.playlist_actions)
        val route = findViewById<LinearLayout>(R.id.audio_route)
        root.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            val w = root.width - root.paddingLeft - root.paddingRight
            val h = root.height - root.paddingTop - root.paddingBottom
            if (w <= 0 || h <= 0) return@addOnLayoutChangeListener
            val showList = playlist.visibility == View.VISIBLE
            val wide = showList && (w > h || w >= dp(900))
            val direction = if (wide) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
            val compact = prefs.getBoolean("compactPlayer", false) || w < dp(360) || h < dp(560)
            val bar = dp(if (compact) 48 else 60)
            val panels = panelHeight + if (eq.visibility == View.VISIBLE) eqHeight * columns / auxiliary else 0
            val header = if (classicPro != null) 29 else if (modern) 23 else 20
            val reserve = if (showList && !wide) {
                bar + maxOf(route.height, dp(48)) + dp(if (compact) 60 else 114) + w * header / auxiliary
            } else 0
            val limit = if (wide) w / 2 else w
            val size = minOf(limit, (h - bar - reserve - 2) * columns / panels).coerceAtLeast(1)
            val deckWidth = maxOf(size, minOf(limit, dp(240)))
            if (root.orientation != direction || deck.layoutParams.width != deckWidth) {
                root.orientation = direction
                deck.layoutParams = LinearLayout.LayoutParams(deckWidth, -2)
                playlist.layoutParams = if (wide) LinearLayout.LayoutParams(0, -1, 1f)
                    else LinearLayout.LayoutParams(-1, 0, 1f)
            }
            for (panel in listOf(main, eq)) {
                if (panel.layoutParams.width != size) panel.layoutParams = panel.layoutParams.apply { width = size }
            }
            val listWidth = if (wide) w - deckWidth else w
            tools.fitButtons(bar, deckWidth - dp(96), compact)
            actions.fitButtons(bar, listWidth - dp(16), compact)
            val labels = outputName.paint.measureText(outputName.text.toString()) +
                outputState.paint.measureText(outputState.text.toString())
            val stack = labels + dp(90) > listWidth
            if (stack != (route.orientation == LinearLayout.VERTICAL)) {
                route.orientation = if (stack) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
                outputName.layoutParams = if (stack) LinearLayout.LayoutParams(-1, -2)
                    else LinearLayout.LayoutParams(0, -2, 1f)
                outputState.setPaddingRelative(if (stack) dp(30) else 0, 0, 0, 0)
            }
        }
    }

    internal fun bindSkin(palette: Wal?) {
        wal = palette
        val skin = palette?.takeUnless { it.classic }
        val layout = skin?.modern
        val fixed = skin?.fixed
        val pro = skin?.classicPro
        val surface = palette?.surface ?: 0xff1b203d.toInt()
        val background = palette?.background ?: 0xff080b1c.toInt()
        val accent = palette?.ink ?: 0xff55fafa.toInt()
        if (Build.VERSION.SDK_INT >= 35) {
            val light = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
            window.insetsController?.setSystemBarsAppearance(
                if (android.graphics.Color.luminance(background) > .18f) light else 0, light)
        }
        playlist.setBackgroundColor(surface)
        outputName.setTextColor(accent)
        if (player.cover == null) art.setColorFilter(accent)
        outputName.compoundDrawableTintList = outputName.textColors
        outputState.tag = null
        findViewById<View>(R.id.audio_route).background = android.graphics.drawable.RippleDrawable(
            android.content.res.ColorStateList.valueOf((accent and 0xffffff) or 0x33000000),
            GradientDrawable().apply {
                cornerRadius = dp(12).toFloat()
                setColor(surface)
                setStroke(dp(1), (accent and 0xffffff) or 0x38000000)
            }, null)
        list.setBackgroundColor(background)
        val tools = findViewById<LinearLayout>(R.id.tools)
        tools.setBackgroundColor(surface)
        (tools.parent.parent as View).setBackgroundColor(background)
        for ((id, icon) in listOf(R.id.open to R.drawable.ic_files, R.id.library to R.drawable.ic_library,
            R.id.lists to R.drawable.ic_lists, R.id.effects to R.drawable.ic_effects,
            R.id.radio to R.drawable.ic_radio, R.id.skins to R.drawable.ic_skins, R.id.settings to R.drawable.ic_settings)) {
            val button = findViewById<Button>(id)
            if (button.contentDescription == null) button.contentDescription = button.text
            button.tooltipText = button.contentDescription
            val pink = id == R.id.lists || id == R.id.radio || id == R.id.settings
            val color = palette?.ink ?: if (pink) 0xffff84b8.toInt() else accent
            button.setTextColor(color)
            button.setCompoundDrawablesWithIntrinsicBounds(null, getDrawable(icon)?.mutate()?.apply { setTint(color) }, null, null)
        }
        if (Build.VERSION.SDK_INT >= 29) {
            list.verticalScrollbarTrackDrawable = scrollTrack
            list.verticalScrollbarThumbDrawable = scrollThumb
        }
        if (pro != null) pro.stylePlaylist(playlist)
        rows.notifyDataSetChanged()
        dragging = false
        adjusting = null
        val header = findViewById<Panel>(R.id.playlist_header)
        for (panel in listOf(main, eq, header)) panel.removeAllViews()

        // Keep the Modern drawer flush with the player.
        if (skin != null) tools.bringToFront() else eq.bringToFront()
        val repeatBox = fixed?.boxes?.get("repeat")
        main.bind(panelHeight, columns) {
            val title = player.radioTitle ?: tracks.getOrNull(current)?.song?.name ?: "Tap + Files or Library"
            val state = if (!player.active) "STOP" else if (player.paused) "PAUSE" else "PLAY"
            val position = if (player.radioTitle != null) (player.frame[0]*1000).toInt()
                else if (!player.active) player.resumeMs else seek.progress
            val drawer = eq.visibility == View.VISIBLE
            val pl = playlist.visibility == View.VISIBLE
            val font = prefs.getInt("titleFont", 0)
            val size = prefs.getInt("titleSize", 2)
            val marquee = prefs.getBoolean("marquee", true)
            if (fixed != null) {
                val caption = if (player.kbps > 0) "${player.kbps} kbps · $title" else title
                fixed.draw(this, caption, state == "PLAY", position, seek.max, player.frame, mix,
                    player.shuffle, player.repeat, drawer, pl, font, size, marquee)
            } else if (layout != null) {
                layout.player(this, state.lowercase(), position, seek.max, player.frame, mix,
                    player.shuffle, player.repeat, drawer, pl, player.kbps, player.artwork?.rate ?: 0)
                trackTitle(title, position, font, size, marquee, true)
            } else player(title, state, position, seek.max, player.frame, mix, player.shuffle,
                player.repeat, drawer, pl, player.radioTitle != null, font, size, marquee, player.kbps)
            if (player.repeatOne) when {
                repeatBox != null -> repeatBadge(repeatBox.right - 10, repeatBox.top)
                layout != null -> repeatBadge(336, 59)
                fixed == null -> repeatBadge(237, 91)
            }
        }
        eq.bind(eqHeight, auxiliary) {
            if (layout != null) layout.equalizer(this, mix, adjusting, prefs.getInt("crossfade", 0))
            else if (pro != null) pro.equalizer(this, mix, adjusting, prefs.getInt("crossfade", 0))
            else if (skin != null) skin.equalizer(this, mix, adjusting) else equalizer(mix, adjusting)
        }
        val height = if (pro != null) 29 else if (modern) 23 else 20
        header.bind(height, auxiliary) {
            if (layout != null) layout.playlist(this)
            else if (pro != null) pro.header(this)
            else if (skin != null) skin.header(this) else {
                for (x in 25..225 step 25) sprite("PL_TOP_TILE_S", x, 0)
                sprite("PL_TOP_LEFT_S", 0, 0)
                sprite("PL_TOP_TITLE_S", 87, 0)
                sprite("PL_TOP_RIGHT_S", 250, 0)
            }
        }
        header.button("Hide playlist", Rect(auxiliary-30,0,auxiliary,height)) { toggle(playlist) }
        main.transportGestures(player, modern, fixed)
        setupPlayer()
        setupEq(layout?.crossfadeRow == true)
        render(false)
    }

    private fun about() {
        val version = packageManager.getPackageInfo(packageName, 0).versionName
        fun open(path: String) {
            val url = android.net.Uri.parse("https://github.com/deemoun/yarixamp$path")
            try {
                startActivity(Intent(Intent.ACTION_VIEW, url))
            } catch (_: android.content.ActivityNotFoundException) {
                player.message("No browser available. Visit $url")
            }
        }
        AlertDialog.Builder(this, R.style.OptionsDialog)
            .setTitle("About YarixAmp")
            .setMessage("YarixAmp $version for Android\n© 2026 Dmitry Yarygin\nyarygintech.com\n\nBased on MacAmp by AlexReL.\nReleased under the MIT License.\n\nCompare your version with the latest release on GitHub.")
            .setNeutralButton("Repository") { _, _ -> open("") }
            .setNegativeButton("Check for updates") { _, _ -> open("/releases/latest") }
            .setPositiveButton("OK", null).show()
    }

    internal fun audioOutput() {
        if (audioDialog != null) return
        player.refreshRoute()
        val ui = Options(this)
        val panel = ui.section(ui.page(), "Playback")
        val state = TextView(this).apply {
            textSize = 16f
            setTextColor(0xffdce4ff.toInt())
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
            panel.addView(this)
        }
        val detail = TextView(this).apply {
            textSize = 15f
            setTextColor(0xffffb5d2.toInt())
            setPadding(0, ui.dp(12), 0, 0)
            panel.addView(this)
        }
        val restart = Button(this).apply {
            setText(R.string.restart_audio)
            setTextColor(ui.accent)
            setOnClickListener { player.restartAudio() }
            panel.addView(this, LinearLayout.LayoutParams(-1, -2).apply { topMargin = ui.dp(14) })
        }
        val modes = resources.getStringArray(R.array.output_modes)
        updateAudioDialog = {
            val summary = "${player.outputLabel}  ·  ${player.audioStatus}\n${modes.getOrElse(player.outputMode) { modes.first() }.substringBefore(" ·")}"
            if (state.text != summary) state.text = summary
            if (detail.text.toString() != player.audioIssue.orEmpty()) detail.text = player.audioIssue
            detail.visibility = if (player.audioIssue == null) View.GONE else View.VISIBLE
            restart.isEnabled = player.active
            restart.alpha = if (restart.isEnabled) 1f else .45f
        }
        updateAudioDialog?.invoke()
        audioDialog = ui.dialog("Audio output").setOnDismissListener {
            updateAudioDialog = null
            audioDialog = null
        }.show()
    }

    private fun settings() {
        val ui = Options(this)
        val playerPage = ui.page("Player")
        val playback = ui.section(playerPage, "Playback")
        val controls = ui.section(playerPage, "Controls")
        val textPage = ui.page("Text")
        val lists = ui.section(textPage, "Playlist and library")
        val title = ui.section(textPage, "Track title")

        fun option(panel: LinearLayout, key: String, label: String, enabled: Boolean, change: (Boolean) -> Unit = {}) {
            ui.toggle(panel, label, enabled) { on ->
                prefs.edit().putBoolean(key, on).apply()
                change(on)
            }
        }
        fun choice(panel: LinearLayout, key: String, name: Int, values: Int, default: Int) {
            ui.choice(panel, getString(name), resources.getStringArray(values).toList(), prefs.getInt(key, default)) { index ->
                prefs.edit().putInt(key, index).apply()
                if (key.startsWith("title")) main.invalidate() else rows.notifyDataSetChanged()
            }
        }
        option(playback, "resume", "Remember playback position", prefs.getBoolean("resume", true)) {
            if (!it) player.checkpoint(0)
        }
        if (Build.VERSION.SDK_INT >= 33) option(playback, "bluetoothResume", "Resume on Bluetooth reconnect",
            prefs.getBoolean("bluetoothResume", false))
        option(playback, "skipUnreadable", "Skip unreadable tracks on advance", prefs.getBoolean("skipUnreadable", false))
        option(playback, "follow", "Follow the playing track", prefs.getBoolean("follow", true))
        playback.addView(Button(this).apply {
            setText(R.string.audio_recovery)
            setTextColor(ui.accent)
            setOnClickListener { audioOutput() }
        }, LinearLayout.LayoutParams(-1, -2))
        playback.addView(Button(this).apply {
            text = "Recovery log"
            setTextColor(ui.accent)
            setOnClickListener {
                AlertDialog.Builder(this@MainActivity, R.style.OptionsDialog).setTitle("Recovery log · On this device")
                    .setMessage(incidents().ifBlank { "No recent errors." })
                    .setNegativeButton("Close", null)
                    .setNeutralButton("Clear") { _, _ -> clearIncidents() }.show()
            }
        }, LinearLayout.LayoutParams(-1, -2))
        choice(playback, "outputMode", R.string.output_mode, R.array.output_modes, 0)
        option(controls, "gestures", "Swipe to skip · double-tap ±10\u00a0s", prefs.getBoolean("gestures", true))
        option(controls, "eq", "Show equalizer", eq.visibility == View.VISIBLE) { toggle(eq, false) }
        option(controls, "playlist", "Show playlist", playlist.visibility == View.VISIBLE) { toggle(playlist, false) }
        wal?.fixed?.boxes?.let { boxes ->
            if ("shuffle" !in boxes) ui.toggle(controls, "Shuffle", player.shuffle) {
                player.shuffle = it
                player.sync(false)
            }
            if ("repeat" !in boxes) ui.choice(controls, "Repeat",
                listOf("Off", getString(R.string.repeat_queue), getString(R.string.repeat_one)),
                player.repeatMode, player::selectRepeat)
        }
        pluginControls(controls)
        option(lists, "queueCovers", "Album covers in playlist", prefs.getBoolean("queueCovers", true)) {
            rows.notifyDataSetChanged()
        }
        option(controls, "compactPlayer", "Compact player controls", prefs.getBoolean("compactPlayer", false)) {
            playlist.requestLayout()
        }
        choice(lists, "rowFont", R.string.list_font, R.array.list_fonts, 0)
        choice(lists, "rowSize", R.string.list_text, R.array.list_sizes, 1)
        choice(lists, "libraryFont", R.string.library_font, R.array.list_fonts, 0)
        choice(lists, "librarySize", R.string.library_text, R.array.list_sizes, 1)
        choice(title, "titleFont", R.string.title_font, R.array.list_fonts, 0)
        choice(title, "titleSize", R.string.title_text, R.array.title_sizes, 2)
        option(title, "marquee", getString(R.string.scroll_titles), prefs.getBoolean("marquee", true)) { main.invalidate() }
        options = ui.dialog(getString(R.string.settings)).setNeutralButton("About") { _, _ -> about() }
            .setOnDismissListener { options = null }.show() to ui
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
        val fixed = wal?.fixed
        fun button(id: String, label: String, fallback: Rect, action: () -> Unit) {
            val box = if (fixed == null) fallback else fixed.boxes[id] ?: return
            main.button(label, box, action)
        }
        val edges = if (modern) intArrayOf(0,34,64,94,124,157) else intArrayOf(0,39,62,85,108,133,162)
        buttons.forEachIndexed { i, text ->
            val box = when {
                !modern -> Rect(edges[i],85,edges[i+1],116)
                i == 5 -> Rect(259,102,290,131)
                else -> Rect(edges[i],127,edges[i+1],164)
            }
            if (fixed?.sharedPlay == true && i == 2) return@forEachIndexed
            if (fixed?.sharedPlay == true && i == 1) {
                button("play", "Play or pause", box) {
                    if (player.active && !player.paused) player.togglePause() else actions[1]()
                }
            } else button(text.lowercase(), if (i == 5) "Add files" else text, box, actions[i])
        }
        button("shuffle", "Shuffle", if (modern) Rect(306,74,354,102) else Rect(162,85,210,116)) {
            player.shuffle = !player.shuffle
            player.sync(false)
        }
        button("repeat", "Repeat playlist, one track or off", if (modern) Rect(306,44,354,74) else Rect(210,85,248,116)) {
            player.cycleRepeat()
        }
        button("eq", "Equalizer", if (modern) Rect(269,131,319,164) else Rect(216,43,242,71)) { toggle(eq) }
        button("pl", "Playlist", if (modern) Rect(290,102,319,131) else Rect(242,43,275,71)) { toggle(playlist) }
        val volume = main.slider("Volume", fixed?.boxes?.get("volume") ?: if (modern) Rect(183,127,269,164) else Rect(102,43,174,71),
            100, fixed?.travel("volume") ?: if (modern) 65 else 54, fixed?.volumeBottom ?: 0f) { value, _ ->
            mix[0] = value / 100f
            updateMix()
        }
        volume.progress = (mix[0] * 100).roundToInt()
        if (modern || fixed != null) {
            button("mute", "Mute", Rect(157,127,183,164)) {
                if (mix[0] > 0) {
                    unmuted = mix[0]
                    mix[0] = 0f
                } else mix[0] = unmuted
                volume.progress = (mix[0] * 100).roundToInt()
                updateMix()
            }
            button("ml", "Media library", Rect(319,102,354,131)) { browse() }
        }
        if (modern || fixed == null) {
            main.button("About YarixAmp", if (modern) Rect(319,131,354,164) else Rect(248,85,275,116)) { about() }
            main.button("Close player", if (modern) Rect(324,0,354,28) else Rect(251,0,275,21)) {
                player.stop(clearPosition = false)
                finishAndRemoveTask()
            }
        }
        if (modern) {
            val menu = listOf<() -> Unit>({ pick() }, actions[1], { settings() }, {
                AlertDialog.Builder(this).setTitle("View").setItems(arrayOf("Equalizer", "Playlist", "Skins")) { _, i ->
                    when (i) { 0 -> toggle(eq); 1 -> toggle(playlist); else -> museum() }
                }.show()
            }, {
                AlertDialog.Builder(this).setTitle("Winamp Modern")
                    .setMessage("CONFIG toggles the equalizer. PL shows the playlist. ML opens your media library.")
                    .setPositiveButton("OK", null).show()
            })
            Modern.menu.forEachIndexed { i, name ->
                main.button(name, Rect(Modern.edges[i],0,Modern.edges[i+1],38), menu[i])
            }
        }
        if (classicPro != null) {
            main.button("Settings", Rect(0,0,32,26)) { settings() }
            main.button("Audio effects", Rect(341,120,377,168)) { effects() }
        }
        (if (modern || fixed != null) eq else main).slider("Balance",
            if (classicPro != null) Rect(291,65,377,105) else if (fixed != null) Rect(86,14,188,37) else if (modern) Rect(17,0,96,27) else Rect(174,43,216,71),
            200, if (classicPro != null || modern) 54 else if (fixed != null) 62 else 24) { value, _ ->
            mix[1] = (value - 100) / 100f
            updateMix()
        }.progress = ((mix[1]+1) * 100).roundToInt()
        seek = main.slider("Seek", fixed?.boxes?.get("seek") ?: if (modern) Rect(0,103,259,127) else Rect(5,71,274,85), 0, fixed?.travel("seek") ?: if (modern) 218 else 219) { value, end ->
            dragging = !end
            main.invalidate()
            if (end) player.seekTo(value)
        }
        seek.isEnabled = false
    }

    private fun setupEq(crossfade: Boolean) {
        val pro = classicPro != null
        val onTop = if (crossfade) 45 else 27
        val resetTop = if (crossfade) 62 else 48
        val presetsTop = if (crossfade) 76 else 69
        if (pro) eq.button("Crossfade", Rect(291,28,377,64)) { effects() }
        if (crossfade) eq.button("Crossfade", Rect(17,27,96,onTop)) { effects() }
        if (modern) {
            eq.button("Options", Rect(101,91,169,116)) { settings() }
            eq.button("Skins", Rect(169,91,259,116)) { museum() }
        }
        eq.button("Enable or bypass EQ", if (pro) Rect(0,0,42,27) else if (modern) Rect(17,onTop,96,resetTop) else Rect(0,10,43,37)) {
            mix[2] = 1f - mix[2]
            updateMix()
        }
        eq.button("Reset EQ", if (pro) Rect(42,0,98,27) else if (modern) Rect(17,resetTop,96,presetsTop) else Rect(43,10,86,37)) { setGains(FloatArray(11)) }
        eq.button("Hide equalizer", if (pro) Rect(345,0,377,28) else if (modern) Rect(259,91,328,116) else Rect(249,0,275,14)) { toggle(eq) }
        eq.button("Presets", if (pro) Rect(280,0,345,28) else if (modern) Rect(17,presetsTop,96,91) else Rect(201,14,275,37)) {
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
        sliders = (if (pro) ClassicPro.centers else if (modern) Modern.bands else lanes).mapIndexed { i, x ->
            val box = if (pro) Rect(x-11,28,x+11,115)
                else if (modern) Rect(x-2,0,x+16,91)
                else if (i == 0) Rect(0,37,60,116) else Rect(x-2,37,x+16,116)
            eq.slider(bands[i], box, 48, if (modern) -57 else -52, if (pro) 64.5f else if (modern) 73.5f else 58.5f) { value, end ->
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
        player.refreshRoute()
        render(true)
    }

    private fun render(queueChanged: Boolean) {
        if (art.tag !== player.cover) {
            art.tag = player.cover
            if (player.cover == null) {
                art.setImageResource(R.drawable.ic_disc)
                art.setColorFilter(outputName.currentTextColor)
            } else {
                art.clearColorFilter()
                art.setImageBitmap(player.cover)
            }
        }
        val statusChanged = outputState.tag != player.audioStatus
        if (statusChanged || outputName.text != player.outputLabel) {
            outputName.text = player.outputLabel
            outputState.tag = player.audioStatus
            outputState.text = getString(R.string.output_status, player.audioStatus)
            outputState.setTextColor(wal?.ink ?: if (player.audioIssue != null) 0xffff94bd.toInt() else 0xffc4cbed.toInt())
            findViewById<View>(R.id.audio_route).contentDescription = "Audio output, ${player.outputLabel}, ${player.audioStatus}"
        }
        updateAudioDialog?.invoke()
        libraryPlayer?.invoke()
        if (statusChanged && !queueChanged) rows.notifyDataSetChanged()
        nowPlaying?.render(queueChanged || statusChanged)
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

    internal fun openPlayer(queue: Boolean = false) {
        nowPlaying = NowPlaying(this, rows, wal?.background).apply {
            setOnDismissListener { nowPlaying = null; screenChanged() }
            show()
            render(true)
            if (queue) toggleQueue()
            screenChanged()
        }
    }

    internal val repair = Repair(this)

    private fun playlists() {
        if (!player.ready) return
        onStorage({ library.names() }) { names ->
            val actions = listOf("Save current as…", "Import playlist or CUE…", "Export queue…", "Scan music folder…", "Clear current queue", "Manage queue…", "Repair playlist…") + names.map { "♫  $it" }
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
                        5 -> openPlayer(true)
                        6 -> repair.check()
                        else -> {
                            val name = names[i-7]
                            AlertDialog.Builder(this).setTitle(name)
                                .setItems(arrayOf("Open", "Append", "Delete saved list", "Repair playlist…")) { _, action ->
                                    if (action == 3) repair.check(name)
                                    else if (action == 2) confirm("Delete “$name”? Files will stay.", "Delete") {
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

    private fun saveAs(names: List<String>, songs: List<Song>? = null) {
        if (songs == null && tracks.isEmpty()) return player.message("Add tracks first.")
        val input = EditText(this).apply {
            hint = "Playlist name"
            setSingleLine()
            filters = arrayOf(android.text.InputFilter.LengthFilter(80))
        }
        AlertDialog.Builder(this).setTitle("Save playlist").setView(input)
            .setNegativeButton("Cancel", null).setPositiveButton("Save") { _, _ ->
                val name = input.text.toString().trim()
                if (name.isBlank()) return@setPositiveButton player.message("Enter a playlist name.")
                val queue = if (songs == null) player.snapshot() else Playlist(songs, 0)
                val save = { onStorage({ library.save(name, queue) }) { player.message("Saved $name") } }
                if (name in names) confirm("Replace “$name”?", "Replace", save) else save()
            }.show()
    }

    internal var libraryPlayer: (() -> Unit)? = null
    internal var refreshLibrary: (() -> Unit)? = null
    internal var browser: android.app.Dialog? = null

    private fun browse(saved: android.content.SharedPreferences? = null) {
        if (!player.ready) return
        showLibrary(prefs.getInt("librarySize", 1), prefs.getInt("libraryFont", 0),
            { query, offset, result -> onStorage({ library.browse(query, offset) }, done = result) },
            player::append, saved) {
            if (checkSelfPermission(Library.permission) == PackageManager.PERMISSION_GRANTED) scan()
            else requestPermissions(arrayOf(Library.permission), 2)
        }
    }

    private var scanning: android.os.CancellationSignal? = null
    private var scanDialog: AlertDialog? = null

    private fun scan() {
        if (scanning != null) return
        val signal = android.os.CancellationSignal()
        scanning = signal
        val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            isIndeterminate = true
            val pad = (24 * resources.displayMetrics.density).toInt()
            setPadding(pad, pad / 2, pad, pad / 2)
        }
        val dialog = AlertDialog.Builder(this).setTitle("Scanning music")
            .setMessage("Reading device library…").setView(bar)
            .setNegativeButton("Cancel") { _, _ -> signal.cancel() }
            .setOnCancelListener { signal.cancel() }.show()
        scanDialog = dialog
        val db = library
        onStorage({
            runCatching {
                db.scan(signal) { count, total ->
                    runOnUiThread {
                        if (dialog.isShowing && !signal.isCanceled) {
                            bar.isIndeterminate = false
                            bar.max = total
                            bar.progress = count
                            dialog.setMessage(getString(R.string.scan_progress, count, total))
                        }
                    }
                }
            }
        }) { result ->
            scanning = null
            scanDialog = null
            dialog.dismiss()
            result.fold({ count ->
                player.catalogChanged?.invoke(true)
                if (!isStopped) repair.check(null, "Found $count tracks")
                refreshLibrary?.invoke()
            }, { error ->
                player.message(when (error) {
                    is android.os.OperationCanceledException -> "Scan cancelled. Library unchanged."
                    is android.database.sqlite.SQLiteFullException -> "Storage full. Free space and scan again."
                    is SecurityException -> "Music access lost. Allow access and scan again."
                    else -> "Scan failed. Check storage and try again. Library unchanged."
                })
            })
        }
    }

    override fun onRequestPermissionsResult(request: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(request, permissions, results)
        if (request == 2) {
            if (results.firstOrNull() == PackageManager.PERMISSION_GRANTED) scan()
            else player.message("Music access denied. You can still use + Files.")
        }
    }

    internal fun addToPlaylist(songs: List<Song>) {
        onStorage({ library.names() }) { names ->
            AlertDialog.Builder(this).setTitle("Add to playlist")
                .setItems((listOf("New playlist…") + names).toTypedArray()) { _, i ->
                    if (i == 0) saveAs(names, songs) else {
                        val name = names[i - 1]
                        onStorage({ library.addToPlaylist(name, songs) }) { player.message("Added to $name") }
                    }
                }.show()
        }
    }

    private fun edit(index: Int) {
        val track = tracks.getOrNull(index) ?: return
        val transport = when {
            index != current || player.radioTitle != null || !player.active -> "Play now"
            player.paused -> "Resume"
            else -> "Pause"
        }
        val options = mutableListOf(transport, "Manage queue…", "Add to playlist…")
        if (index != current) options.add("Play next")
        if (index > 0) options.add("Move up")
        if (index < tracks.lastIndex) options.add("Move down")
        options.add("Repair file…")
        options.add("Remove from playlist")
        AlertDialog.Builder(this).setTitle(track.song.name).setItems(options.toTypedArray()) { _, i ->
            val at = tracks.indexOfFirst { it.id == track.id }
            if (at < 0) return@setItems
            when (options[i]) {
                "Play now" -> player.play(at)
                "Resume" -> if (at == current && player.radioTitle == null && player.paused) player.resume()
                "Pause" -> if (at == current && player.radioTitle == null && player.active && !player.paused) player.togglePause()
                "Manage queue…" -> openPlayer(true)
                "Add to playlist…" -> addToPlaylist(listOf(track.song))
                "Repair file…" -> repair.check(one = tracks[at].song)
                "Play next" -> player.moveNext(setOf(track.id))
                "Move up" -> player.move(track.id, at - 1)
                "Move down" -> player.move(track.id, at + 1)
                else -> player.removeRows(setOf(track.id))
            }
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
        pickDocuments(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
            putExtra(Intent.EXTRA_LOCAL_ONLY, true)
        }, if (lists.isEmpty()) 3 else 4, lists)
    }

    internal fun pickDocuments(intent: Intent, request: Int, songs: List<Song>) {
        if (songs.isEmpty()) return startActivityForResult(intent, request)
        val token = java.util.UUID.randomUUID().toString()
        val file = SessionFile(applicationContext, "picker")
        onStorage({ file.write(Playlist(songs, 0), token) }) {
            pickerToken = token
            startActivityForResult(intent, request)
        }
    }

    private fun takeDocuments(done: (List<Song>) -> Unit) {
        val token = pickerToken ?: return player.message("Select the files again.")
        pickerToken = null
        val file = SessionFile(applicationContext, "picker")
        onStorage({
            val songs = file.read(token)?.songs ?: throw PlaylistError("Select the files again.")
            file.clear()
            songs
        }, done = done)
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
            if (request == 8 || request == 9) repair.dismiss()
            pendingExport = null
            if (pickerToken != null && request in listOf(4, 8, 9)) {
                pickerToken = null
                val file = SessionFile(applicationContext, "picker")
                if (::player.isInitialized) onStorage({ file.clear() }) {}
            }
            return
        }
        if (::player.isInitialized) documents(request, data) else pendingPick = request to data
    }

    private fun documents(request: Int, data: Intent) {
        if (request == 1 || request == 2) return importFiles(data, request == 2)
        val uri = data.data?.takeIf { it.scheme == "content" } ?: return
        if (request == 8 || request == 9) return takeDocuments { repair.preview(uri, request == 9, it) }
        if (request == 7) return importSkin(uri)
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
        if (request == 4) takeDocuments { readFolder(uri, it) } else readFolder(uri, emptyList())
    }

    private fun readFolder(uri: android.net.Uri, lists: List<Song>) {
        val scan = lists.isEmpty()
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
                player.catalogChanged?.invoke(true)
                if (!isStopped) {
                    browse()
                    repair.check(null, result.report())
                }
            } else addImported(result, uri)
        }
    }

    private fun addSongs(songs: List<Song>, play: Boolean, tree: android.net.Uri? = null) {
        onStorage({
            val grants = if (tree != null) listOf(tree).filter { songs.any { it.uri.scheme == "content" } }
                else songs.map { it.uri }.filter { it.scheme == "content" }.distinct()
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

    private val saveScreen = Runnable {
        if (player.ready) {
            val state = screen.edit().clear()
            if (!isFinishing) {
                state.putInt("first", list.firstVisiblePosition).putInt("top", list.getChildAt(0)?.top ?: 0)
                saveBrowser?.invoke(state)
                nowPlaying?.saveScreen(state)
                options?.takeIf { it.first.isShowing }?.second?.let {
                    state.putString("options", if (it.hasTabs) "settings" else "effects")
                        .putInt("tab", it.pageIndex).putInt("offset", it.pageScroll)
                }
            }
            state.apply()
        }
    }

    internal fun screenChanged() {
        if (isStopped || isDestroyed) return
        window.decorView.removeCallbacks(saveScreen)
        window.decorView.postDelayed(saveScreen, 350)
    }

    override fun onStop() {
        isStopped = true
        if (::player.isInitialized && player.changed === observer) player.changed = null
        if (::player.isInitialized) {
            player.checkpoint()
            window.decorView.removeCallbacks(saveScreen)
            saveScreen.run()
        }
        super.onStop()
    }

    override fun onDestroy() {
        covers.close()
        scanning?.cancel()
        scanDialog?.dismiss()
        repair.dismiss()
        browser?.dismiss()
        audioDialog?.dismiss()
        options?.first?.dismiss()
        nowPlaying?.dismiss()
        unbindService(connection)
        super.onDestroy()
    }
}
