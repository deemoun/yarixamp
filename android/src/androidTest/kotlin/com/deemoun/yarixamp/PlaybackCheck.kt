package com.deemoun.yarixamp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.media.AudioFormat
import android.media.AudioTrack
import android.media.session.PlaybackState
import android.content.res.AssetFileDescriptor
import android.net.Uri
import android.app.Instrumentation
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import java.io.File
import android.graphics.Bitmap
import android.net.TrafficStats
import android.view.MotionEvent
import android.view.accessibility.AccessibilityNodeInfo
import java.io.ByteArrayOutputStream
import java.net.ServerSocket
import java.net.InetAddress
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Exercise the real Android sink, JNI descriptor handoff and Rust mixer on one thread. */
class PlaybackCheck : Instrumentation() {
    private var checkRepair = false
    private var checkSession = false
    private var background: String? = null
    private var soak: String? = null
    private var checkWasm = false
    private var checkMedia = false
    private var checkLibrary = false
    private var checkUi = false
    private var checkAlbum = false
    private var externalApe = false

    // Exercise real streaming tracks with a synthetic route. The emulator has no USB mixer.
    private fun checkRateChanges() {
        val rates = listOf(44100, 48000, 96000, 44100)
        var routed = true
        var restored = 0
        var last: AudioTrack? = null
        val output = UsbOutput(select = { rate ->
            check(last == null || last?.state == AudioTrack.STATE_UNINITIALIZED)
            AudioTrack.Builder().setAudioFormat(AudioFormat.Builder()
                .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                .setEncoding(AudioFormat.ENCODING_PCM_FLOAT).setSampleRate(rate).build())
                .setTransferMode(AudioTrack.MODE_STREAM).build().also { last = it }
        }, valid = { routed }, restore = { restored++ })
        try {
            val silence = FloatArray(1024)
            repeat(3) {
                for (rate in rates) {
                    check(output.configure(rate)) { "AudioTrack handoff failed at $rate Hz" }
                    repeat(8) { check(output.write(silence)) }
                    check(restored == 0)
                }
            }
            routed = false
            check(!output.write(silence) && !output.configure(48000))
        } finally {
            output.close()
        }
        check(restored == 1 && last?.state == AudioTrack.STATE_UNINITIALIZED)
    }

    override fun onCreate(arguments: Bundle?) {
        checkRepair = arguments?.getString("repair") == "true"
        checkSession = arguments?.getString("session") == "true"
        background = arguments?.getString("background")
        soak = arguments?.getString("soak")
        checkWasm = arguments?.getString("wasm") == "true"
        checkAlbum = arguments?.getString("album") == "true"
        externalApe = arguments?.getString("ape") == "true"
        checkMedia = arguments?.getString("media") == "true"
        checkLibrary = arguments?.getString("library") == "true"
        checkUi = arguments?.getString("ui") == "true"
        super.onCreate(arguments)
        start()
    }

    private fun persistence(app: Context, file: File) {
        val database = "test-${file.name}.db"
        val a = Song(Uri.parse("content://fixture/1"), "Кино.flac")
        val b = Song(Uri.parse("content://fixture/2"), "Song.mp3")
        val saved = Playlist(listOf(a, b, a), 2)
        try {
            Library(app, database).use { db ->
                db.save("", saved)
                db.save("Mix", saved.copy(resumeMs = 7000))
                db.select(1, 32000)
                check(runCatching {
                    db.save("Mix", Playlist(listOf(b, Song(Uri.EMPTY, "bad")), 0))
                }.isFailure)
            }
            Library(app, database).use { db ->
                check(db.names() == listOf("Mix") && db.load("Mix") == saved)
                check(db.load("") == saved.copy(selected = 1, resumeMs = 32000))
                db.save("", Playlist(emptyList(), 0))
                check(db.load("").songs.isEmpty() && db.load("Mix") == saved)
                val cue = b.copy(start = 2.5, end = 5.0)
                db.addToPlaylist("Mix", listOf(cue, a))
                check(db.load("Mix") == saved.copy(songs = saved.songs + listOf(cue, a)))
                check(runCatching { db.addToPlaylist("", listOf(b)) }.isFailure)
                check(db.load("").songs.isEmpty())
                db.remove("Mix")
                check(db.names().isEmpty())
            }
        } finally {
            app.deleteDatabase(database)
        }

        val fd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
        AssetFileDescriptor(fd, 1, 3).withAudioFile(app.cacheDir) {
            check(it.statSize == 3L)
            check(ParcelFileDescriptor.AutoCloseInputStream(it).readBytes().decodeToString() == "LaC")
        }
        val pipe = ParcelFileDescriptor.createPipe()
        ParcelFileDescriptor.AutoCloseOutputStream(pipe[1]).use { it.write(byteArrayOf(1,2,3)) }
        AssetFileDescriptor(pipe[0], 0, -1).withAudioFile(app.cacheDir) {
            check(it.statSize == 3L)
        }
    }

    internal fun click(text: String, hold: Boolean = false, whenVisible: String = text) {
        repeat(60) {
            val root = uiAutomation.rootInActiveWindow
            val nodes = if (root != null && (whenVisible == text || root.findAccessibilityNodeInfosByText(whenVisible).isNotEmpty()))
                root.findAccessibilityNodeInfosByText(text) else null
            var node = nodes?.firstOrNull { it.text?.toString().equals(text, true) || it.contentDescription?.toString().equals(text, true) }
            while (node != null) {
                val action = if (hold) AccessibilityNodeInfo.ACTION_LONG_CLICK else AccessibilityNodeInfo.ACTION_CLICK
                if (node.performAction(action)) return
                node = node.parent
            }
            SystemClock.sleep(80)
        }
        error("Control unavailable: $text")
    }

    // Use a disposable emulator with Afterglow selected.
    private fun museumCheck(activity: MainActivity) {
        val id = "0123456789abcdef0123456789abcdef"
        val key = "$id.wsz"
        val json = """{"data":{"search_classic_skins":[
            {"md5":"$id","filename":"Emulator.wsz","nsfw":false},
            {"md5":"../outside","filename":"Bad","nsfw":false},
            {"md5":"$id","filename":"Blocked","nsfw":true}]}}"""
        val classicRows = org.json.JSONObject(json).getJSONObject("data").getJSONArray("search_classic_skins")
        check(museumRows(classicRows, false) == listOf(MuseumRow(key, "Emulator")))
        val png = ByteArrayOutputStream().apply png@{
            Bitmap.createBitmap(275, 116, Bitmap.Config.ARGB_8888).apply {
                eraseColor(0xff302052.toInt())
                setPixel(1, 0, 0xff32ddaa.toInt())
                compress(Bitmap.CompressFormat.PNG, 100, this@png)
            }
        }.toByteArray()
        val zip = ByteArrayOutputStream().apply {
            ZipOutputStream(this).use { out ->
                out.putNextEntry(ZipEntry("main.png"))
                out.write(png)
                out.putNextEntry(ZipEntry("PLEDIT.TXT"))
                out.write("[Text]\nNormalBG=#142638\nNormal=#FFFFFF\nCurrent=#FFFF00\nSelectedBG=#101010".toByteArray())
            }
        }.toByteArray()
        val wal = ByteArrayOutputStream().apply {
            ZipOutputStream(this).use { out ->
                out.putNextEntry(ZipEntry("skin.xml"))
                out.write("""<WasabiXML><bitmap id="main" file="main.png"/>
                    <bitmap id="go" file="main.png" x="1" w="1" h="1"/>
                    <button action="play" image="go"/></WasabiXML>""".toByteArray())
                out.putNextEntry(ZipEntry("main.png"))
                out.write(png)
            }
        }.toByteArray()
        val original = Native.sprite("MAIN_BG")
        val preview = skinPreview(wal, true)
        check(preview.width == 275 && preview.height == 116)
        check(preview.getPixel(45, 94) == 0xff32ddaa.toInt())
        check(preview.getPixel(45, 5) != 0xff302052.toInt())
        check(runCatching { skinPreview(byteArrayOf(1, 2), true) }.isFailure)
        check(Native.sprite("MAIN_BG").contentEquals(original))
        val prefs = activity.getSharedPreferences("skins", Context.MODE_PRIVATE)
        check(!prefs.contains(key) && prefs.getString("active", "").isNullOrEmpty())
        val requests = java.util.concurrent.atomic.AtomicInteger()
        fun waitForSkin(active: String) {
            repeat(60) {
                if (prefs.getString("active", "") == active) return
                SystemClock.sleep(80)
            }
            error("Skin not applied")
        }
        runOnMainSync {
            val ui = Options(activity)
            val page = ui.page("Player")
            val left = ui.section(page, "Playback")
            val right = ui.section(page, "Controls")
            for (width in listOf(320, 720, 320)) {
                val spec = android.view.View.MeasureSpec.makeMeasureSpec(ui.dp(width), android.view.View.MeasureSpec.EXACTLY)
                page.measure(spec, 0)
                page.layout(0, 0, page.measuredWidth, page.measuredHeight)
                check(left.width > 0 && right.width > 0)
                check(if (width == 320) left.bottom <= right.top else left.right <= right.left)
            }
            activity.findViewById<android.view.View>(R.id.settings).performClick()
        }
        click("About")
        click("OK", whenVisible = "Dmitry Yarygin")
        click("About YarixAmp")
        click("OK", whenVisible = "for Android")
        runOnMainSync { activity.findViewById<android.view.View>(R.id.settings).performClick() }
        click("Text")
        val options = activity.player.preferences
        if (checkUi) {
            val covers = options.getBoolean("queueCovers", true)
            click("Album covers in playlist")
            check(options.getBoolean("queueCovers", true) != covers)
            click("Album covers in playlist")
            check(options.getBoolean("queueCovers", true) == covers)
            val fonts = activity.resources.getStringArray(R.array.list_fonts)
            val before = options.getInt("rowFont", 0)
            val after = (before + 1) % fonts.size
            click(fonts[before])
            click(fonts[after])
            waitForIdleSync()
            check(options.getInt("rowFont", -1) == after)
            click(fonts[after])
            click(fonts[before])
        }
        click("Player")
        click("Done")
        if (checkUi) {
            val mix = activity.player.mix
            runOnMainSync {
                options.edit().putInt("gain", 2).putBoolean("gapless", false).putInt("crossfade", 3).apply()
                floatArrayOf(1.4f, -3f, 55f, 2f, 10f).copyInto(mix, 14)
                activity.findViewById<android.view.View>(R.id.effects).performClick()
            }
            click("Reset")
            waitForIdleSync()
            val defaults = floatArrayOf(1f, 0f, 0f, 0f, 50f)
            val saved = activity.getSharedPreferences("effects", Context.MODE_PRIVATE)
            check(defaults.indices.all { mix[it + 14] == defaults[it] &&
                saved.getFloat((it + 14).toString(), -1f) == defaults[it] })
            check(options.getInt("gain", -1) == 0 && options.getBoolean("gapless", false) &&
                options.getInt("crossfade", -1) == 0)
        }
        runOnMainSync { activity.effects() }
        click("Done")
        if (checkUi && android.os.Build.VERSION.SDK_INT >= 29) {
            fun pick(name: String, bytes: ByteArray, action: String) {
                val resolver = activity.contentResolver
                val uri = checkNotNull(resolver.insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                    android.content.ContentValues().apply { put(android.provider.OpenableColumns.DISPLAY_NAME, name) }))
                try {
                    checkNotNull(resolver.openOutputStream(uri)).use { it.write(bytes) }
                    val filter = android.content.IntentFilter(Intent.ACTION_OPEN_DOCUMENT).apply {
                        addCategory(Intent.CATEGORY_OPENABLE)
                        addDataType("*/*")
                    }
                    val monitor = addMonitor(filter, ActivityResult(Activity.RESULT_OK, Intent().setData(uri)), true)
                    try {
                        runOnMainSync { activity.findViewById<android.view.View>(R.id.skins).performClick() }
                        click("Import")
                        click(action, whenVisible = "Install & apply")
                        waitForIdleSync()
                        check(monitor.hits == 1)
                    } finally {
                        removeMonitor(monitor)
                    }
                    check(checkNotNull(resolver.openInputStream(uri)).use { it.readBytes() }.contentEquals(bytes))
                } finally {
                    resolver.delete(uri, null, null)
                }
            }
            fun install(name: String, bytes: ByteArray, modern: Boolean = false) {
                pick(name, bytes, "Install & apply")
                downloads.submit {}.get()
                val active = prefs.getString("active", "")!!
                check(active.endsWith("." + name.substringAfterLast('.').lowercase()))
                check(activity.filesDir.resolve(active).readBytes().contentEquals(bytes))
                waitForIdleSync()
                runOnMainSync {
                    val panel = activity.findViewById<Panel>(R.id.player_panel)
                    val eq = activity.findViewById<Panel>(R.id.equalizer_panel)
                    val pro = name.startsWith("ClassicPro")
                    val width = if (pro) 377 else if (modern) 354 else 275
                    val height = if (pro) 168 else if (modern) 164 else 116
                    check(kotlin.math.abs(panel.height - panel.width * height.toFloat() / width) <= 1)
                    if (name != "Fixed.wal") {
                        val repeatButton = (0 until panel.childCount).map { panel.getChildAt(it) }
                            .first { it.contentDescription?.startsWith("Repeat") == true }
                        for (mode in listOf(1, 2, 0)) {
                            repeatButton.performClick()
                            check(activity.player.repeatMode == mode) { "$name repeat mode $mode" }
                        }
                    }
                    if (pro) {
                        val header = activity.findViewById<Panel>(R.id.playlist_header)
                        fun pixel(view: Panel, x: Int, y: Int, h: Int): Int {
                            val image = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
                            view.draw(android.graphics.Canvas(image))
                            return image.getPixel(x*view.width/377, y*view.height/h)
                        }
                        check(pixel(panel, if (name == "ClassicPro2.wal") 316 else 46, 136, 168) == 0xff804020.toInt())
                        check(pixel(eq, 155, 45, 121) == 0xff206080.toInt())
                        check(pixel(header, 75, 14, 29) == 0xff403050.toInt())
                        check(activity.findViewById<android.widget.Button>(R.id.open).compoundDrawables[1] != null)
                    }
                    val tracks = activity.findViewById<android.widget.ListView>(R.id.tracks)
                    check(tracks.height > 0 && tracks.bottom <= activity.findViewById<android.view.View>(R.id.audio_route).top)
                    if (name == "Local.WSZ") {
                        check((tracks.background as android.graphics.drawable.ColorDrawable).color == 0xff142638.toInt())
                    }
                    if (name == "Fixed.wal") {
                        val play = (0 until panel.childCount).map { panel.getChildAt(it) }
                            .first { it.contentDescription == "Play or pause" }
                        check(play.tag == android.graphics.Rect(87, 96, 103, 112))
                        val list = activity.findViewById<android.view.View>(R.id.tracks)
                        check((list.background as android.graphics.drawable.ColorDrawable).color == 0xff204060.toInt())
                    }
                    if (modern) {
                        check(eq.top == panel.bottom && eq.bottom <= activity.findViewById<android.view.View>(R.id.tools).top)
                        fun control(name: String) = (0 until panel.childCount).map { panel.getChildAt(it) }
                            .first { it.contentDescription == name }
                        val play = control("PLAY")
                        check(play.left <= panel.width * 49 / width && play.right >= panel.width * 49 / width)
                        check(play.top <= panel.height * 142 / height && play.bottom >= panel.height * 142 / height)
                        val volume = activity.player.mix[0]
                        control("Mute").performClick()
                        check(activity.player.mix[0] == 0f)
                        control("Mute").performClick()
                        check(activity.player.mix[0] == volume)
                    }
                    activity.museum()
                }
                click("Afterglow")
                waitForSkin("")
                downloads.submit {}.get()
                runOnMainSync {
                    check(activity.findViewById<android.widget.Button>(R.id.open).compoundDrawables[1] is android.graphics.drawable.VectorDrawable)
                    activity.museum()
                }
                click(name.substringBeforeLast('.'))
                waitForSkin(active)
                runOnMainSync { activity.museum() }
                click("✓  " + name.substringBeforeLast('.'), true)
                click("Remove")
                waitForSkin("")
                downloads.submit {}.get()
                check(!prefs.contains(active) && !activity.filesDir.resolve(active).exists())
                check(Native.sprite("MAIN_BG").contentEquals(original))
            }
            val beforeCancel = prefs.all
            pick("Sample.wal", wal, "Cancel")
            check(prefs.all == beforeCancel && Native.sprite("MAIN_BG").contentEquals(original))
            install("Local.WSZ", zip)
            install("Mapped.wal", wal)
            val fixed = ByteArrayOutputStream().apply {
                ZipOutputStream(this).use { out ->
                    out.putNextEntry(ZipEntry("skin.xml"))
                    out.write("""<WasabiXML><bitmap id="main" file="main.png"/>
                        <color id="wasabi.list.background" value="32,64,96"/>
                        <bitmap id="key" file="main.png" x="1" w="16" h="16"/>
                        <layout id="normal" background="main">
                            <button action="play" image="key" x="87" y="-20" relatY="1"/>
                            <button action="pause" image="key" x="87" y="96"/>
                            <button action="stop" image="key" x="110" y="96"/>
                            <button action="prev" image="key" x="66" y="96"/>
                            <button action="next" image="key" x="132" y="96"/>
                            <text display="songname" x="32" y="25" w="160" h="16"/>
                            <slider action="seek" thumb="key" y="55" w="210" h="16"/>
                            <slider action="volume" thumb="key" x="235" w="16" h="90" orientation="vertical"/>
                        </layout></WasabiXML>""".toByteArray())
                    out.putNextEntry(ZipEntry("main.png"))
                    out.write(png)
                }
            }.toByteArray()
            check(skinPreview(fixed, true).getPixel(87,96) == 0xff32ddaa.toInt())
            check(Native.sprite("MAIN_BG").contentEquals(original))
            install("Fixed.wal", fixed)
            fun classicPro(two: Boolean) = ByteArrayOutputStream().apply {
                ZipOutputStream(this).use { out ->
                    out.putNextEntry(ZipEntry("skin.xml"))
                    out.write("<WasabiXML/>".toByteArray())
                    fun sheet(name: String, w: Int, h: Int, color: Long) {
                        out.putNextEntry(ZipEntry("$name.png"))
                        Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).apply {
                            eraseColor(color.toInt())
                            compress(Bitmap.CompressFormat.PNG, 100, out)
                        }
                    }
                    if (two) {
                        out.putNextEntry(ZipEntry("ClassicPro.xml"))
                        out.write("""<ClassicPro version="2.00" engine="two"/>""".toByteArray())
                        sheet("base",50,50,0xff152235)
                        sheet("playbuttons",395,98,0xff804020)
                        sheet("titlebuttons",230,32,0xff102030)
                        sheet("seek",71,38,0xff304050)
                        sheet("vol",71,26,0xff304050)
                        sheet("SUI/sui_eq",436,120,0xff206080)
                        sheet("SUI/sui",353,79,0xff403050)
                        sheet("SUI/sui_comp_buttons",607,119,0xff102030)
                        sheet("SUI/sui_tab_icons",229,25,0xff102030)
                        sheet("SUI/scrollbars",117,61,0xff304050)
                    } else {
                        sheet("mainframe",329,190,0xff152235)
                        sheet("buttons",297,198,0xff804020)
                        sheet("eq",436,120,0xff206080)
                        sheet("comp_but",521,71,0xff102030)
                        sheet("seekvol",97,94,0xff304050)
                        sheet("suiframe",247,120,0xff403050)
                    }
                }
            }.toByteArray()
            val pro = classicPro(false)
            check(skinPreview(pro, true).getPixel(46,136) == 0xff804020.toInt())
            check(Native.sprite("MAIN_BG").contentEquals(original))
            install("ClassicPro.wal", pro)
            val two = classicPro(true)
            check(skinPreview(two, true).getPixel(316,136) == 0xff804020.toInt())
            install("ClassicPro2.wal", two)
            val atlas = ByteArrayOutputStream().apply {
                ZipOutputStream(this).use { out ->
                    out.putNextEntry(ZipEntry("skin.xml"))
                    out.write("""<WasabiXML>
                        <bitmap id="main" file="main.png"/>
                        <bitmap id="player.main.left" file="main.png" w="180" h="126"/>
                        <bitmap id="player.pl.topleft" file="main.png" w="6" h="5"/>
                        <bitmap id="drawer.eq.bg" file="main.png" w="318" h="89"/>
                        <bitmap id="player.button.play" file="main.png" w="30" h="29"/>
                        <bitmap id="shade.bg.left" file="main.png" w="303" h="25"/>
                    </WasabiXML>""".toByteArray())
                    out.putNextEntry(ZipEntry("main.png"))
                    Bitmap.createBitmap(354, 164, Bitmap.Config.ARGB_8888).apply {
                        eraseColor(0xff237956.toInt())
                        compress(Bitmap.CompressFormat.PNG, 100, out)
                    }
                }
            }.toByteArray()
            val sample = skinPreview(atlas, true)
            check(sample.width == 354 && sample.height == 164 && sample.getPixel(49,142) == 0xff237956.toInt())
            check(Native.sprite("MAIN_BG").contentEquals(original))
            install("Drawer.wal", atlas, true)
        }
        val others = (1..12).joinToString(",") {
            """{"md5":"${it.toString().padStart(32,'0')}","filename":"Other $it.wal","nsfw":null}"""
        }
        val modern = """{"data":{"modern_skins":{"count":15,"nodes":[$others,
            {"md5":"$id","filename":"Neon Blue.wal","nsfw":null},
            {"md5":"$id","filename":"Blocked.wal","nsfw":true},
            {"md5":"$id","filename":"Missing.wal"}]}}}"""
        val modernRows = org.json.JSONObject(modern).getJSONObject("data").getJSONObject("modern_skins").getJSONArray("nodes")
        check(museumRows(modernRows, true).size == 13 && museumRows(modernRows, false).isEmpty())
        val archives = java.util.concurrent.atomic.AtomicInteger()
        val failOnce = java.util.concurrent.atomic.AtomicBoolean(true)
        fun openGallery() {
            val before = requests.get()
            runOnMainSync {
                activity.museum { url, _ ->
                    requests.incrementAndGet()
                    when {
                        url.startsWith("https://skins.webamp.org/graphql?query=") ->
                            when {
                                "modern_skins" in url -> modern.toByteArray()
                                "Blue" in url && failOnce.getAndSet(false) -> error("Offline")
                                "Blue" in url -> json.replace("Emulator.wsz", "Emulator Blue.wsz").toByteArray()
                                else -> json.toByteArray()
                            }
                        url == "https://r2.webampskins.org/screenshots/$id.png" -> png
                        url == "https://r2.webampskins.org/skins/$id.wal" -> wal.also { archives.incrementAndGet() }
                        url == "https://r2.webampskins.org/skins/$key" -> zip.also { archives.incrementAndGet() }
                        else -> error("Unexpected request")
                    }
                }
            }
            waitForIdleSync()
            check(requests.get() == before)
            click("Online")
        }
        fun search(term: String, visible: String) {
            repeat(60) {
                val root = uiAutomation.rootInActiveWindow
                if (root != null && root.findAccessibilityNodeInfosByText(visible).isNotEmpty()) {
                    val field = root.findAccessibilityNodeInfosByText("Search skins").firstOrNull { it.isEditable }
                    if (field != null && field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply {
                        putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, term)
                    })) return click("Search")
                }
                SystemClock.sleep(80)
            }
            error("Search unavailable for $visible")
        }
        fun remove(name: String, installed: String) {
            waitForSkin(installed)
            runOnMainSync { activity.museum() }
            click("Afterglow")
            waitForSkin("")
            runOnMainSync { activity.museum() }
            click(name, true)
            click("Remove")
            waitForIdleSync()
            downloads.submit {}.get()
            check(!prefs.contains(installed))
        }
        openGallery()
        click("Modern · WAL", whenVisible = "Emulator")
        click("Next", whenVisible = "Other 1")
        click("Previous", whenVisible = "Neon Blue")
        waitForIdleSync()
        search("BLUE neon", "Other 1")
        click("Neon Blue")
        click("Cancel", whenVisible = "Install & apply")
        waitForIdleSync()
        check(!prefs.contains("$id.wal") && Native.sprite("MAIN_BG").contentEquals(original))
        click("Neon Blue")
        click("Install & apply")
        remove("Neon Blue", "$id.wal")
        check(archives.get() == 2)
        openGallery()
        click("Emulator")
        click("Cancel", whenVisible = "Install & apply")
        waitForIdleSync()
        check(!prefs.contains(key))
        search("Blue", "Emulator")
        click("Cancel", whenVisible = "Retry")
        click("Emulator")
        click("Cancel", whenVisible = "Install & apply")
        failOnce.set(true)
        click("Search")
        click("Retry")
        click("Emulator Blue")
        click("Install & apply")
        waitForSkin(key)
        check(archives.get() == 3 && Native.sprite("MAIN_BG")[2] == 0xff302052.toInt())
        check(!Native.skin(byteArrayOf(1, 2), false))
        check(Native.sprite("MAIN_BG")[2] == 0xff302052.toInt())
        remove("Emulator Blue", key)
        if (!checkUi) {
            runOnMainSync { activity.radioDialog() }
            click("Close")
        }
    }

    private fun mediaCheck() {
        val uid = android.os.Process.myUid()
        val sent = TrafficStats.getUidTxBytes(uid)
        val activity = startActivitySync(Intent(targetContext, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
        fun await(label: String, condition: () -> Boolean) {
            val until = SystemClock.elapsedRealtime() + 6000
            while (true) {
                var ok = false
                runOnMainSync { ok = condition() }
                if (ok) return
                check(SystemClock.elapsedRealtime() < until) {
                    val p = activity.player
                    "Timed out: $label (row=${p.current}, state=${p.audioStatus}, position=${p.frame[0]}, issue=${p.audioIssue})"
                }
                SystemClock.sleep(50)
            }
        }
        await("service binding") { activity.mediaController != null && activity.player.ready }
        if (checkSession) return sessionCheck(activity, ::await)
        if (checkRepair) return repairCheck(activity, ::await)
        background?.let { return backgroundCheck(activity, it.toInt(), ::await) }
        run {
            lateinit var dialog: android.app.Dialog
            lateinit var list: android.widget.ListView
            val pages = mutableListOf<Int>()
            runOnMainSync {
                dialog = activity.showLibrary(2, 0, { _, offset, done ->
                    pages.add(offset)
                    val page = List(if (offset == 0) Library.PAGE + 1 else 40) {
                        LibraryRow(Song(Uri.parse("content://fixture/${offset + it}"), "Track ${offset + it}"), "Track ${offset + it}", "")
                    }
                    activity.window.decorView.post { done(page) }
                }, { _, _ -> error("Scrolling must not enqueue tracks") }, null, {})
                list = dialog.findViewById(android.R.id.list)
            }
            await("first library page") { list.count == Library.PAGE + 1 && list.childCount > 0 }
            // Leave a full viewport before the paging threshold, even on tall tablets.
            var start = 0
            runOnMainSync {
                start = Library.PAGE - list.childCount - 16
                list.setSelection(start)
            }
            await("library scroll") { list.firstVisiblePosition == start }
            runOnMainSync { list.smoothScrollToPosition(Library.PAGE - 1) }
            await("automatic library paging") {
                list.count == Library.PAGE + 41 && list.firstVisiblePosition > start
            }
            runOnMainSync {
                check(pages == listOf(0, Library.PAGE))
                dialog.dismiss()
            }
        }
        if (checkUi) {
            try {
                runOnMainSync { check(activity.findViewById<android.view.View>(R.id.art).performClick()) }
                click("Visualizer")
                click("Hide controls")
                click("Show controls")
                click("Now Playing")
                click("Close", whenVisible = "Now Playing")
                if (android.os.Build.VERSION.SDK_INT >= 29) {
                    val uri = coverFixture()
                    try {
                        val resolver = targetContext.contentResolver
                        val art = checkNotNull(resolver.artwork(uri, playing = true))
                        check(checkNotNull(art.full).width in 1..768 && checkNotNull(art.bitmap).width in 1..256)
                        if (android.os.Build.VERSION.SDK_INT < 31) check(art.quality.startsWith("16-bit · 8 kHz"))
                    } finally {
                        targetContext.contentResolver.delete(uri, null, null)
                    }
                }
                museumCheck(activity)
            } finally {
                runOnMainSync { activity.finish() }
            }
            return
        }
        val player = activity.player
        val controller = activity.mediaController!!
        val controls = controller.transportControls
        check(player.tracks.take(2).map { it.song.source.substringAfterLast('/') } == listOf("Yarix.flac", "Yarix.mp3"))
        try {
            val list = activity.findViewById<android.widget.ListView>(R.id.tracks)
            runOnMainSync { list.setSelection(0) }
            await("first playlist row") { list.firstVisiblePosition == 0 && list.childCount > 0 }
            fun action(name: String) {
                runOnMainSync {
                    check(list.onItemLongClickListener!!.onItemLongClick(list, list.getChildAt(0), 0, list.getItemIdAtPosition(0)))
                }
                await("playlist menu") { !activity.hasWindowFocus() }
                waitForIdleSync()
                // AlertDialog list items can acknowledge ACTION_CLICK without selecting the row.
                val bounds = android.graphics.Rect()
                val until = SystemClock.elapsedRealtime() + 6000
                while (bounds.isEmpty) {
                    check(SystemClock.elapsedRealtime() < until) { "Missing menu action $name" }
                    uiAutomation.rootInActiveWindow?.findAccessibilityNodeInfosByText(name)
                        ?.firstOrNull { it.text?.toString().equals(name, true) && it.isVisibleToUser }
                        ?.getBoundsInScreen(bounds)
                    if (bounds.isEmpty) SystemClock.sleep(50)
                }
                val down = SystemClock.uptimeMillis()
                for (event in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
                    val tap = MotionEvent.obtain(down, SystemClock.uptimeMillis(), event,
                        bounds.exactCenterX(), bounds.exactCenterY(), 0)
                    try { sendPointerSync(tap) } finally { tap.recycle() }
                }
                await("playlist menu closed") { activity.hasWindowFocus() }
            }
            action("Play now")
            await("playlist play") { player.current == 0 && player.frame[0] > 0f }
            action("Pause")
            await("playlist pause") { player.paused }
            action("Resume")
            await("playlist resume") { player.active && !player.paused }
            runOnMainSync { player.stop() }
            systemCheck(activity, ::await)
            routeCheck(activity, ::await)
            recoveryCheck(activity, ::await)
            runOnMainSync { player.play(0) }
            await("playing before skin changes") { player.frame[0] > .15f }
            museumCheck(activity)
            runOnMainSync {
                check(player.active && !player.paused && player.current == 0 && player.frame[0] > 1f)
                player.stop()
            }
            check(sent >= 0 && TrafficStats.getUidTxBytes(uid) == sent) { "Unexpected network activity" }
            for (name in listOf("tone.flac", "tone.aac", "test-he.aac")) {
                ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { server ->
                    server.soTimeout = 5000
                    runOnMainSync {
                        activity.radioDialog { url, _ ->
                            check(url.startsWith("https://de2.api.radio-browser.info/json/stations/search?"))
                            """[{"name":"Fixture","url_resolved":"http://127.0.0.1:${server.localPort}/live"}]""".toByteArray()
                        }
                    }
                    click("Search")
                    click("Fixture")
                    repeat(if (name == "tone.flac") 3 else 1) { attempt ->
                        if (attempt == 1) runOnMainSync { player.restartAudio() }
                        if (attempt == 2) runOnMainSync {
                            player.noisy.onReceive(player, Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
                            check(player.paused && player.radioTitle != null)
                            player.resume()
                        }
                        server.accept().use { socket ->
                            socket.soTimeout = 5000
                            val input = socket.getInputStream().bufferedReader()
                            while (!input.readLine().isNullOrBlank()) {}
                            val output = socket.getOutputStream()
                            output.write("HTTP/1.1 200 OK\r\nContent-Type: audio/${name.substringAfterLast('.')}\r\nicy-br: 128\r\nicy-name: Test FM\r\nConnection: close\r\n\r\n".toByteArray())
                            context.assets.open(name).use { it.copyTo(output) }
                        }
                        await("$name radio signal") {
                            player.radioTitle == "Test FM" && player.kbps == 128 && player.frame[0] > 0f && player.frame.drop(2).max() > .01f
                        }
                    }
                    check(controller.playbackState!!.actions and PlaybackState.ACTION_SEEK_TO == 0L)
                    if (name == "tone.flac") runOnMainSync {
                        player.onTaskRemoved(activity.intent)
                        check(!player.session.isActive && !player.active && player.radioTitle == null)
                    }
                    await("radio end") { !player.active && player.radioTitle == null && player.kbps == 0 }
                }
            }
            val fade = player.preferences.getInt("crossfade", 0)
            try {
                runOnMainSync {
                    player.preferences.edit().putInt("crossfade", 2).apply()
                    player.audioOptions()
                    player.play(0)
                }
                await("first deck") { player.frame[1] > 10f && player.kbps > 0 }
                val start = SystemClock.elapsedRealtime()
                controls.seekTo((player.frame[1] * 1000).toLong() - 3400)
                await("crossfade handoff") { player.current == 1 && player.frame[0] > .15f }
                val elapsed = SystemClock.elapsedRealtime() - start
                check(elapsed in 1000..2700) { "Expected a two-second overlap, handoff after $elapsed ms" }
                android.util.Log.i("YarixAudio", "Crossfade handoff after $elapsed ms")
                val replacement = PlaybackService.Track(Long.MAX_VALUE, player.tracks.first().song.copy(start = 1.0, end = 9.0))
                runOnMainSync { player.play(0) }
                await("first deck for edit") { player.frame[1] > 10f }
                controls.seekTo((player.frame[1] * 1000).toLong() - 5000)
                await("old successor near fade") { player.frame[0] > player.frame[1] - 4.2f }
                runOnMainSync {
                    player.tracks.add(1, replacement)
                    player.sync(false)
                }
                try {
                    await("replacement at fade") { player.current == 1 && player.frame[0] > .1f }
                    runOnMainSync {
                        check(player.tracks[player.current] === replacement)
                        check(player.frame[1] in 7.9f..8.1f)
                    }
                } finally {
                    runOnMainSync {
                        player.stop()
                        player.tracks.remove(replacement)
                        player.current = 0
                        player.sync(false)
                    }
                }
            } finally {
                runOnMainSync {
                    player.preferences.edit().putInt("crossfade", fade).apply()
                    player.audioOptions()
                }
            }
            runOnMainSync { player.play(0) }
            await("playing") { player.frame[0] > .25f && player.frame[1] > 10f }
            runOnMainSync { player.mix[14] = 1.5f; player.updateMix() }
            await("speed") { controller.playbackState?.playbackSpeed == 1.5f }
            runOnMainSync { player.mix[14] = 1f; player.updateMix() }
            controls.pause()
            await("media pause") { player.paused && controller.playbackState?.state == PlaybackState.STATE_PAUSED }
            controls.seekTo(3000)
            await("paused seek") { player.frame[0] == 3f }
            if (player.preferences.getBoolean("resume", true)) {
                runOnMainSync { check(player.resumeMs == 3000) }
            }
            controls.play()
            await("resume") { player.frame[0] > 3.2f }
            runOnMainSync { player.focusChanged(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) }
            await("interruption") { player.paused }
            runOnMainSync { player.focusChanged(AudioManager.AUDIOFOCUS_GAIN) }
            await("focus restored") { !player.paused }
            runOnMainSync {
                player.focusChanged(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
                player.noisy.onReceive(player, Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
                player.focusChanged(AudioManager.AUDIOFOCUS_GAIN)
            }
            await("no auto-resume on speaker") { player.paused }
            controls.play()
            await("headset resume") { player.active && !player.paused && player.frame[0] > 3.2f }
            runOnMainSync { player.noisy.onReceive(player, Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY)) }
            await("headset disconnect") { player.paused }
            controls.play()
            await("resume before leaving") { player.active && !player.paused && player.frame[0] > 3.2f }
            runOnMainSync { activity.finish() }
            await("activity destroyed") { activity.isDestroyed }
            controls.seekTo((player.frame[1] * 1000).toLong() - 1200)
            await("background advance") { player.current == 1 && player.frame[0] > .2f }
            controls.skipToPrevious()
            await("previous") { player.current == 0 && player.frame[0] > .2f }
            controls.stop()
            await("service stopped") { !player.active && !player.session.isActive && player.resumeMs == 0 }
        } finally {
            runOnMainSync {
                if (player.session.isActive) player.stop()
                if (!activity.isFinishing) activity.finish()
            }
        }
    }

    override fun onStart() {
        val result = runCatching {
            if (checkLibrary) return@runCatching libraryCheck(targetContext.applicationContext)
            soak?.let { return@runCatching playbackSoak(it.toInt()) }
            if (checkWasm) return@runCatching checkPlugins()
            if (checkMedia || checkUi || checkSession || checkRepair || background != null) mediaCheck()
            if (checkSession) return@runCatching "PASS session snapshot, diagnostics and UI recreation"
            if (checkRepair) return@runCatching "PASS missing files, repair preview, CUE, marks and storage"
            if (background != null) return@runCatching "PASS background playback, pause, seek and $background switches"
            if (checkUi) return@runCatching "PASS Now Playing, Settings, effects Reset and WSZ/WAL gallery"
            val app = targetContext.applicationContext
            runOnMainSync {
                fun title(text: String, position: Int, scroll: Boolean = true): Bitmap {
                    val image = Bitmap.createBitmap(275, 116, Bitmap.Config.ARGB_8888)
                    android.graphics.Canvas(image).trackTitle(text, position, 2, 3, scroll)
                    return image
                }
                val long = "Кино — Звезда по имени Солнце".repeat(2)
                check(title("Кино", 0).sameAs(title("Кино", 900)))
                check(!title(long, 0).sameAs(title(long, 900)))
                check(title(long, 0, false).sameAs(title(long, 900, false)))
                for (face in 0..3) for (size in 0..3) for (scale in listOf(1f, 1.5f, 3f)) {
                    val image = Bitmap.createBitmap((275 * scale).toInt(), (40 * scale).toInt(), Bitmap.Config.ARGB_8888)
                    android.graphics.Canvas(image).apply {
                        scale(scale, scale)
                        trackTitle("ЙЁgy", 0, face, size, true)
                    }
                    val ink = android.graphics.Rect()
                    for (y in 0 until image.height) for (x in 0 until image.width) {
                        val pixel = image.getPixel(x, y)
                        if (pixel and 255 > 60) ink.union(x, y, x + 1, y + 1)
                    }
                    check(!ink.isEmpty && kotlin.math.abs(ink.exactCenterX() / scale - 187.5f) <= 2 &&
                        kotlin.math.abs(ink.exactCenterY() / scale - 28.5f) <= 1.5f) {
                        "Title bounds $ink for face $face, size $size at $scale"
                    }
                }
                val row = android.widget.TextView(app)
                row.styleMusicRow(1, 0)
                val original = row.textSize
                row.styleMusicRow(1, 2)
                check(row.typeface == android.graphics.Typeface.MONOSPACE && row.textSize == original)
                row.styleMusicRow(3, 3)
                check(row.typeface == android.graphics.Typeface.SERIF && row.textSize > original)
            }
            val file = File.createTempFile("test-", ".flac", app.cacheDir)
            try {
                context.assets.open("tone.flac").use { input ->
                    file.outputStream().use { input.copyTo(it) }
                }
                persistence(app, file)
                playlistCheck(app, file)
                if (checkAlbum) albumCheck(app)
                val bg = Native.sprite("MAIN_BG")
                check(bg[0] == 275 && bg[1] == 116 && bg.size == 275 * 116 + 2)
                val gains = FloatArray(11)
                check(Native.preset(12, gains) == "Rock" && gains.any { it != 0f })
                val ids = longArrayOf(10, 20, 30)
                Native.sync(ids, 0, false, false, 1)
                check(Native.step(0, false, 1) == 1 && Native.step(2, false, 1) == -1)
                Native.sync(ids, 2, false, true, 2)
                check(Native.step(2, false, 2) == 0)
                Native.sync(ids, 0, true, false, 3)
                val next = Native.step(0, false, 3)
                check(next in 1..2 && Native.step(next, true, 3) == 0)

                Native.sync(longArrayOf(10, 40, 50, 20, 30), 0, true, false, 4, priority = 2)
                check(Native.peek(0) == 1 && Native.step(0, false, 5) == 1)
                check(Native.peek(1) == 2 && Native.step(1, true, 6) == 0)
                Native.sync(ids, 1, false, false, 7, one = true)
                check(Native.peek(1) == 1 && Native.step(1, false, 8) == 2)

                fun peak(eq: Boolean, name: String = "tone.flac", gain: Int = 0, start: Int = 0, mode: Int = 0): Float {
                    context.assets.open(name).use { input -> file.outputStream().use { input.copyTo(it) } }
                    if (gain != 0) {
                        // Replace one equal-length Vorbis comment on the disposable FLAC.
                        val comment = "DESCRIPTION=Baseline test fixture"
                        val tag = "REPLAYGAIN_TRACK_GAIN=-12 dB".padEnd(comment.length)
                        val bytes = file.readText(Charsets.ISO_8859_1)
                        check(comment in bytes)
                        file.writeText(bytes.replaceFirst(comment, tag), Charsets.ISO_8859_1)
                    }
                    Native.mix(FloatArray(19).apply {
                        this[14] = 1f
                        this[0] = 1f
                        this[2] = if (eq) 1f else 0f
                        this[3] = -12f
                    })
                    ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                        Native.open(app, it.fd, name.substringAfterLast('.'), start, gain, outputMode = mode)
                    }
                    if (eq) check(file.delete())
                    val frame = FloatArray(21)
                    val deadline = SystemClock.elapsedRealtime() + 5000
                    var peak = 0f
                    var position = 0f
                    val visuals = if (name == "tone.flac" && mode == 1)
                        listOf(FloatArray(19), FloatArray(76), FloatArray(2)) else emptyList()
                    var signal = visuals.isEmpty()
                    while (Native.tick(frame) != -2) {
                        check(SystemClock.elapsedRealtime() < deadline) { "Playback stalled" }
                        if (frame[0] > .15f) peak = maxOf(peak, frame.drop(2).max())
                        if (!signal && frame[0] > .15f) {
                            signal = visuals.all { data ->
                                check(Native.visualization(data) && data.all { it.isFinite() })
                                data.any { kotlin.math.abs(it) > .001f }
                            }
                        }
                        position = maxOf(position, frame[0])
                        SystemClock.sleep(25)
                    }
                    check(signal) { "Missing spectrum, waveform or stereo levels" }
                    android.util.Log.i("YarixAudio", "$name position=$position peak=$peak")
                    check(position > start / 1000f + 0.3f && peak > 0.01f) { "$name no PCM signal or clock progress" }
                    return peak
                }
                peak(false, mode = 1)
                // Exercise closing AAudio while its callback is still producing PCM.
                repeat(12) { cycle ->
                    ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                        Native.open(app, it.fd, "flac", outputMode = cycle % 2)
                    }
                    val frame = FloatArray(21)
                    val deadline = SystemClock.elapsedRealtime() + 3000
                    while (frame[0] == 0f) {
                        check(Native.tick(frame) == -1 && SystemClock.elapsedRealtime() < deadline)
                        SystemClock.sleep(10)
                    }
                    Native.stop()
                }
                if (android.os.Build.HARDWARE.startsWith("ranchu")) {
                    checkRateChanges()
                    val failure = runCatching { peak(false, mode = 2) }.exceptionOrNull()
                    check(failure is java.io.IOException && failure.message?.startsWith("Output:") == true)
                }
                peak(false, "tone.ape")
                checkApe(app, file, 1f)
                if (externalApe) checkExternalApe(app)
                for (name in listOf("tone.aac", "test-he.aac", "test-he.m4a")) peak(false, name)
                context.assets.open("tone.flac").use { input -> file.outputStream().use { input.copyTo(it) } }
                Native.sync(ids, 0, false, false, 1)
                ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                    Native.open(app, it.fd, "flac")
                    check(Native.peek(0) == 1)
                }
                ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                    check(Native.preload(1, it.fd, "flac", 0, 0))
                }
                val samples = FloatArray(21)
                val until = SystemClock.elapsedRealtime() + 3000
                while (true) {
                    val row = Native.tick(samples)
                    if (row == 1) break
                    check(row == -1 && SystemClock.elapsedRealtime() < until) { "No gapless handoff" }
                    SystemClock.sleep(20)
                }
                check(samples[0] < .2f && Native.peek(1) == 2)
                ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                    check(Native.preload(2, it.fd, "flac", 0, 0))
                }
                Native.sync(ids, 1, false, false, 8, one = true)
                check(Native.peek(1) == 1)
                // Each deck needs its own file offset, as in PlaybackService.
                ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use {
                    check(Native.preload(1, it.fd, "flac", 0, 0))
                }
                val deadline = SystemClock.elapsedRealtime() + 3000
                while (true) {
                    val row = Native.tick(samples)
                    if (row == 1) break
                    check(row == -1 && SystemClock.elapsedRealtime() < deadline) { "Repeat one failed" }
                    SystemClock.sleep(20)
                }
                Native.stop()
                val flat = peak(false)
                peak(false, "test-he.m4a", start = 800)
                val normalized = peak(false, gain = 1)
                check(normalized < flat - .1f) { "ReplayGain had no effect: $flat -> $normalized" }
                val reduced = peak(true)
                check(reduced < flat) { "EQ preamp had no effect: $flat -> $reduced" }
                "PASS bypass=$flat replayGain=$normalized preamp=$reduced"
            } finally {
                Native.stop()
                file.delete()
            }
        }
        finish(if (result.isSuccess) Activity.RESULT_OK else Activity.RESULT_CANCELED,
            Bundle().apply { putString("playback", result.getOrElse { it.stackTraceToString() }) })
    }
}
