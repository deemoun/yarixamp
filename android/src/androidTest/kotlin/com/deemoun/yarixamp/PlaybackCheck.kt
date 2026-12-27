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
import android.view.accessibility.AccessibilityNodeInfo
import java.io.ByteArrayOutputStream
import java.net.ServerSocket
import java.net.InetAddress
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Exercise the real Android sink, JNI descriptor handoff and Rust mixer on one thread. */
class PlaybackCheck : Instrumentation() {
    private var soak: String? = null
    private var checkWasm = false
    private var checkMedia = false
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
        soak = arguments?.getString("soak")
        checkWasm = arguments?.getString("wasm") == "true"
        checkAlbum = arguments?.getString("album") == "true"
        externalApe = arguments?.getString("ape") == "true"
        checkMedia = arguments?.getString("media") == "true"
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

    internal fun click(text: String, hold: Boolean = false) {
        repeat(60) {
            val nodes = uiAutomation.rootInActiveWindow?.findAccessibilityNodeInfosByText(text)
            var node = nodes?.firstOrNull { it.text?.toString().equals(text, true) }
            while (node != null) {
                val action = if (hold) AccessibilityNodeInfo.ACTION_LONG_CLICK else AccessibilityNodeInfo.ACTION_CLICK
                if (node.performAction(action)) return
                node = node.parent
            }
            SystemClock.sleep(80)
        }
        error("Control unavailable: $text")
    }

    // Opt in only on a disposable emulator with the local Yarix fixtures already queued.
    private fun museumCheck(activity: MainActivity) {
        val id = "0123456789abcdef0123456789abcdef"
        val key = "$id.wsz"
        val json = """{"data":{"search_classic_skins":[
            {"md5":"$id","filename":"Emulator.wsz","nsfw":false},
            {"md5":"../outside","filename":"Bad","nsfw":false},
            {"md5":"$id","filename":"Blocked","nsfw":true}]}}"""
        check(museumRows(json, false).first == listOf(MuseumRow(key, "Emulator")))
        val png = ByteArrayOutputStream().apply png@{
            Bitmap.createBitmap(275, 116, Bitmap.Config.ARGB_8888).apply {
                eraseColor(0xff302052.toInt())
                compress(Bitmap.CompressFormat.PNG, 100, this@png)
            }
        }.toByteArray()
        val zip = ByteArrayOutputStream().apply {
            ZipOutputStream(this).use { out ->
                out.putNextEntry(ZipEntry("main.png"))
                out.write(png)
            }
        }.toByteArray()
        val wal = ByteArrayOutputStream().apply {
            ZipOutputStream(this).use { out ->
                out.putNextEntry(ZipEntry("skin.xml"))
                out.write("<WasabiXML><bitmap id='main' file='main.png'/></WasabiXML>".toByteArray())
                out.putNextEntry(ZipEntry("main.png"))
                out.write(png)
            }
        }.toByteArray()
        val original = Native.sprite("MAIN_BG")
        check(Native.walPreview(wal)?.size == original.size)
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
        runOnMainSync { activity.radioDialog() }
        click("Close")
        runOnMainSync { activity.effects() }
        click("Done")
        runOnMainSync {
            activity.museum { url, _ ->
                requests.incrementAndGet()
                when {
                    url.startsWith("https://skins.webamp.org/graphql?query=") -> json.toByteArray()
                    url == "https://r2.webampskins.org/screenshots/$id.png" -> png
                    url == "https://r2.webampskins.org/skins/$key" -> zip
                    else -> error("Unexpected request")
                }
            }
        }
        waitForIdleSync()
        check(requests.get() == 0)
        click("Search")
        click("Emulator")
        click("Install & apply")
        waitForSkin(key)
        check(requests.get() == 3 && Native.sprite("MAIN_BG")[2] == 0xff302052.toInt())
        check(!Native.skin(byteArrayOf(1, 2), false))
        check(Native.sprite("MAIN_BG")[2] == 0xff302052.toInt())
        runOnMainSync { activity.museum() }
        click("Afterglow")
        waitForSkin("")
        runOnMainSync { activity.museum() }
        click("Emulator", true)
        click("Remove")
        waitForIdleSync()
        check(!prefs.contains(key))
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
                check(SystemClock.elapsedRealtime() < until) { "Timed out: $label" }
                SystemClock.sleep(50)
            }
        }
        await("service binding") { activity.mediaController != null && activity.player.ready }
        val player = activity.player
        val controller = activity.mediaController!!
        val controls = controller.transportControls
        check(player.tracks.take(2).map { it.song.name } == listOf("Yarix.flac", "Yarix.mp3"))
        try {
            lateinit var dialog: android.app.AlertDialog
            lateinit var list: android.widget.ListView
            val pages = mutableListOf<Int>()
            runOnMainSync {
                dialog = activity.showLibrary(2, 0, { _, offset, done ->
                    pages.add(offset)
                    val page = List(if (offset == 0) Library.PAGE + 1 else 40) {
                        Song(Uri.parse("content://fixture/${offset + it}"), "Track ${offset + it}")
                    }
                    activity.window.decorView.post { done(page) }
                }, { _, _ -> error("Scrolling must not enqueue tracks") }, {})
                list = dialog.findViewById(android.R.id.list)
            }
            await("first library page") { list.count == Library.PAGE + 1 && list.childCount > 0 }
            runOnMainSync { list.setSelection(Library.PAGE - 16) }
            await("library scroll") { list.firstVisiblePosition == Library.PAGE - 16 }
            runOnMainSync { list.smoothScrollToPosition(Library.PAGE - 1) }
            await("automatic library paging") {
                list.count == Library.PAGE + 41 && list.firstVisiblePosition > Library.PAGE - 16
            }
            runOnMainSync {
                check(pages == listOf(0, Library.PAGE))
                dialog.dismiss()
            }
            systemCheck(activity, ::await)
            museumCheck(activity)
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
                    server.accept().use { socket ->
                        socket.soTimeout = 5000
                        val input = socket.getInputStream().bufferedReader()
                        while (!input.readLine().isNullOrBlank()) {}
                        val output = socket.getOutputStream()
                        output.write("HTTP/1.1 200 OK\r\nContent-Type: audio/${name.substringAfterLast('.')}\r\nicy-name: Test FM\r\nConnection: close\r\n\r\n".toByteArray())
                        context.assets.open(name).use { it.copyTo(output) }
                    }
                    await("$name radio signal") {
                        player.radioTitle == "Test FM" && player.frame[0] > 0f && player.frame.drop(2).max() > .01f
                    }
                    check(controller.playbackState!!.actions and PlaybackState.ACTION_SEEK_TO == 0L)
                    await("radio end") { !player.active && player.radioTitle == null }
                }
            }
            val fade = player.preferences.getInt("crossfade", 0)
            try {
                runOnMainSync {
                    player.preferences.edit().putInt("crossfade", 2).apply()
                    player.audioOptions()
                    player.play(0)
                }
                await("first deck") { player.frame[1] > 10f }
                val start = SystemClock.elapsedRealtime()
                controls.seekTo((player.frame[1] * 1000).toLong() - 3400)
                await("crossfade handoff") { player.current == 1 && player.frame[0] > .15f }
                val elapsed = SystemClock.elapsedRealtime() - start
                check(elapsed in 1000..2700) { "Expected a two-second overlap, handoff after $elapsed ms" }
                android.util.Log.i("YarixAudio", "Crossfade handoff after $elapsed ms")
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
            await("headset resume") { !player.paused }
            runOnMainSync { player.noisy.onReceive(player, Intent(AudioManager.ACTION_AUDIO_BECOMING_NOISY)) }
            await("headset disconnect") { player.paused }
            controls.play()
            await("resume before leaving") { !player.paused }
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
            soak?.let { return@runCatching playbackSoak(it.toInt()) }
            if (checkWasm) return@runCatching checkPlugins()
            if (checkMedia) mediaCheck()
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
                    while (Native.tick(frame) != -2) {
                        check(SystemClock.elapsedRealtime() < deadline) { "Playback stalled" }
                        if (frame[0] > .15f) peak = maxOf(peak, frame.drop(2).max())
                        position = maxOf(position, frame[0])
                        SystemClock.sleep(25)
                    }
                    android.util.Log.i("YarixAudio", "$name position=$position peak=$peak")
                    check(position > start / 1000f + 0.3f && peak > 0.01f) { "$name no PCM signal or clock progress" }
                    return peak
                }
                peak(false, mode = 1)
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
