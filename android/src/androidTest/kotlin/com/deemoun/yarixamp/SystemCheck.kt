package com.deemoun.yarixamp

import android.app.Instrumentation
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.media.browse.MediaBrowser
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.widget.FrameLayout
import android.widget.TextView

internal fun Instrumentation.systemCheck(activity: MainActivity, await: (String, () -> Boolean) -> Unit) {
    val player = activity.player
    val controller = activity.mediaController!!
    runOnMainSync {
        val tracks = activity.findViewById<View>(R.id.tracks)
        if (tracks.isShown) {
            check(tracks.height > 0 && tracks.top >= activity.findViewById<View>(R.id.playlist_header).bottom)
            check(tracks.bottom <= activity.findViewById<View>(R.id.playlist_actions).top)
        }
        var commits = 0
        var clicks = 0
        val slider = Panel(activity, null).slider("Test", android.graphics.Rect(0, 0, 275, 20), 100, 275) {
            _, end -> if (end) commits++
        }
        slider.layout(0, 0, 550, 40)
        slider.setOnClickListener { clicks++ }
        fun touch(action: Int, x: Float) {
            val event = MotionEvent.obtain(0, 0, action, x, 20f, 0)
            try { slider.onTouchEvent(event) } finally { event.recycle() }
        }
        touch(MotionEvent.ACTION_DOWN, 275f)
        touch(MotionEvent.ACTION_UP, 275f)
        check(commits == 1 && clicks == 1 && slider.progress == 50)
        touch(MotionEvent.ACTION_DOWN, 275f)
        touch(MotionEvent.ACTION_MOVE, 495f)
        touch(MotionEvent.ACTION_UP, 495f)
        check(commits == 2 && clicks == 1 && slider.progress == 90)
    }
    check(!activity.allowBrowser("untrusted.player", 12345))
    check(!activity.allowBrowser("com.google.android.projection.gearhead", 12345))
    val auto = "com.google.android.projection.gearhead"
    val uid = runCatching { activity.packageManager.getPackageUid(auto, 0) }.getOrNull()
    if (uid != null) check(activity.allowBrowser(auto, uid))
    lateinit var browser: MediaBrowser
    val pages = mutableMapOf<String, List<MediaBrowser.MediaItem>>()
    val callback = object : MediaBrowser.SubscriptionCallback() {
        override fun onChildrenLoaded(parentId: String, children: List<MediaBrowser.MediaItem>) {
            pages[parentId] = children
        }
    }
    runOnMainSync {
        browser = MediaBrowser(activity, ComponentName(activity, CarBrowser::class.java),
            object : MediaBrowser.ConnectionCallback() {
                override fun onConnected() { browser.subscribe(browser.root, callback) }
            }, null)
        browser.connect()
    }
    try {
        await("car catalog") { pages["root"]?.size == 2 }
        runOnMainSync {
            check(browser.sessionToken == player.session.sessionToken)
            for (entry in pages.getValue("root")) browser.subscribe(entry.mediaId!!, callback)
        }
        await("queue and library") { "queue" in pages && "library" in pages }
        runOnMainSync {
            check(!player.active)
            val rows = pages.getValue("queue")
            check(rows.first().isPlayable && rows.first().description.mediaUri == null)
            controller.transportControls.playFromMediaId(rows.first().mediaId!!, null)
        }
        await("play from car") { player.active && player.current == 0 && player.frame[0] > .1f }
        fun press(count: Int) {
            repeat(count) {
                for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
                    check(controller.dispatchMediaButtonEvent(KeyEvent(action, KeyEvent.KEYCODE_HEADSETHOOK)))
                }
            }
        }
        press(1)
        await("headset pause") { player.paused }
        controller.transportControls.fastForward()
        await("headset forward") { player.frame[0] >= 10 }
        controller.transportControls.rewind()
        await("headset rewind") { player.frame[0] < 5 }
        press(1)
        await("headset resume") { !player.paused }
        press(2)
        await("double click") { player.current == 1 && player.active }
        press(3)
        await("triple click") { player.current == 0 && player.active }
        val mp3 = player.tracks[1].song.uri
        val indexed = pages.getValue("library").firstOrNull {
            it.description.title == "Yarix.mp3" || mp3.authority == "media" && it.mediaId == "m:${mp3.lastPathSegment}"
        }
        if (indexed != null) {
            controller.transportControls.playFromMediaId(indexed.mediaId!!, null)
            await("play indexed track") { player.active && player.tracks[player.current].song.source.substringAfterLast('/') == "Yarix.mp3" }
            controller.transportControls.playFromSearch("Yarix.flac", null)
            await("voice search") { player.active && player.tracks[player.current].song.source.substringAfterLast('/') == "Yarix.flac" }
        }
        val provider = ComponentName(activity, PlayerWidget::class.java)
        check(AppWidgetManager.getInstance(activity).installedProviders.any { it.provider == provider })
        fun widget(playing: Boolean) = runOnMainSync {
            val view = PlayerWidget.views(activity, "Fixture", player.cover, playing)
                .apply(activity, FrameLayout(activity))
            check(view.findViewById<TextView>(R.id.now_playing).text.toString() == "Fixture")
            check(view.findViewById<View>(R.id.play_pause).performClick())
        }
        widget(true)
        await("widget pause") { player.paused }
        widget(false)
        await("widget resume") { !player.paused }
        controller.transportControls.stop()
        await("stop from car") { !player.session.isActive }
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            val uri = coverFixture()
            try {
                runOnMainSync {
                    player.tracks.add(PlaybackService.Track(Long.MAX_VALUE, Song(uri, "YarixCover.flac")))
                    player.sync(false)
                    player.play(player.tracks.lastIndex)
                }
                await("embedded cover in player and session") {
                    val bitmap = controller.metadata?.getBitmap(android.media.MediaMetadata.METADATA_KEY_ALBUM_ART)
                    bitmap != null && bitmap.width in 1..256 && bitmap.height in 1..256 &&
                        activity.findViewById<View>(R.id.art).isShown
                }
                val list = activity.findViewById<android.widget.ListView>(R.id.tracks)
                lateinit var label: TrackLabel
                runOnMainSync {
                    list.setSelection(player.current)
                }
                await("playlist art") {
                    label = list.getChildAt(player.current - list.firstVisiblePosition) as? TrackLabel ?: return@await false
                    label.compoundDrawablesRelative[0] is android.graphics.drawable.BitmapDrawable
                }
                runOnMainSync {
                    check(label.compoundDrawablesRelative[2] != null)
                    val recycled = list.adapter.getView(0, label, list) as TrackLabel
                    check(recycled === label && recycled.uri != uri &&
                        recycled.compoundDrawablesRelative[0] !is android.graphics.drawable.BitmapDrawable)
                    player.play(0)
                }
                await("stale cover removed") {
                    val button = activity.findViewById<android.widget.ImageButton>(R.id.art)
                    player.cover == null && button.isShown && button.tag == null && button.drawable != null
                }
            } finally {
                runOnMainSync {
                    player.stop()
                    player.tracks.removeAll { it.song.uri == uri }
                    player.current = 0
                    player.sync(false)
                }
                targetContext.contentResolver.delete(uri, null, null)
            }
        }
    } finally {
        runOnMainSync { browser.disconnect() }
    }
}

// Insert only on the disposable emulator. Keep the original queue and media untouched.
internal fun Instrumentation.coverFixture(): android.net.Uri {
    val resolver = targetContext.contentResolver
    val uri = checkNotNull(resolver.insert(android.provider.MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
        android.content.ContentValues().apply {
            put("_display_name", "YarixCover-${System.nanoTime()}.flac")
            put("mime_type", "audio/flac")
            put("is_pending", 1)
        }))
    try {
        val png = targetContext.resources.openRawResource(R.drawable.yarixamp).use { it.readBytes() }
        val flac = context.assets.open("tone.flac").use { it.readBytes() }
        check(flac[4].toInt() == 0 && flac[7].toInt() == 34)
        java.io.DataOutputStream(checkNotNull(resolver.openOutputStream(uri))).use { out ->
            out.write(flac, 0, 42)
            out.writeInt((6 shl 24) or (32 + 9 + png.size))
            out.writeInt(3)
            out.writeInt(9)
            out.writeBytes("image/png")
            for (value in intArrayOf(0, 256, 256, 32, 0, png.size)) out.writeInt(value)
            out.write(png)
            out.write(flac, 42, flac.size - 42)
        }
        return uri
    } catch (failure: Throwable) {
        resolver.delete(uri, null, null)
        throw failure
    }
}
