package com.deemoun.yarixamp

import android.content.*
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.media.MediaDescription
import android.media.browse.MediaBrowser.MediaItem
import android.os.*
import android.service.media.MediaBrowserService

private const val AUTO = "com.google.android.projection.gearhead"
private const val ROOT = "root"
private const val QUEUE = "queue"
private const val LIBRARY = "library"

internal fun Context.allowBrowser(name: String, uid: Int): Boolean {
    if (uid == Process.myUid() || uid == Process.SYSTEM_UID) return true
    if (name != AUTO) return false
    return try {
        val app = packageManager.getApplicationInfo(name, 0)
        app.uid == uid && (app.flags and ApplicationInfo.FLAG_SYSTEM != 0 ||
            packageManager.checkSignatures(name, "com.google.android.gms") == PackageManager.SIGNATURE_MATCH)
    } catch (_: PackageManager.NameNotFoundException) { false }
}

// Only the media browser is exported. All controls use the private service's existing session.
class CarBrowser : MediaBrowserService() {
    private var player: PlaybackService? = null
    private var bound = false
    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            val service = (binder as PlaybackService.LocalBinder).player
            player = service
            service.catalogChanged = { notifyChildrenChanged(if (it) LIBRARY else QUEUE) }
            // Serialize initial browsing after the saved queue has loaded.
            service.onStorage({ Unit }) {
                if (player === service && sessionToken == null) setSessionToken(service.session.sessionToken)
            }
        }
        override fun onServiceDisconnected(name: ComponentName) { player = null }
    }

    override fun onGetRoot(clientPackageName: String, clientUid: Int, rootHints: Bundle?): BrowserRoot? {
        if (!allowBrowser(clientPackageName, clientUid)) return null
        if (!bound) bound = bindService(Intent(this, PlaybackService::class.java), connection, BIND_AUTO_CREATE)
        return if (bound) BrowserRoot(ROOT, null) else null
    }

    override fun onLoadChildren(parentId: String, result: Result<MutableList<MediaItem>>) {
        val service = player ?: return result.sendResult(null)
        val items = mutableListOf<MediaItem>()
        fun add(id: String, title: String, details: String = "", folder: Boolean = false) {
            items.add(MediaItem(MediaDescription.Builder().setMediaId(id).setTitle(title.take(160))
                .setSubtitle(details.take(160)).build(),
                if (folder) MediaItem.FLAG_BROWSABLE else MediaItem.FLAG_PLAYABLE))
        }
        val page = parentId.substringAfter(':', "0").toIntOrNull()
        if (page == null || page !in 0..Int.MAX_VALUE / Library.PAGE - 1) return result.sendResult(null)
        val offset = page * Library.PAGE
        when (val section = parentId.substringBefore(':')) {
            ROOT -> {
                add(QUEUE, "Play queue", folder = true)
                add(LIBRARY, "Music library", folder = true)
            }
            QUEUE -> {
                for (i in offset until minOf(offset + Library.PAGE, service.tracks.size)) {
                    val row = service.tracks[i]
                    add("q:${row.id}", row.song.name, row.song.details)
                }
                if (service.tracks.size > offset + Library.PAGE) add("$section:${page+1}", "More tracks", folder = true)
            }
            LIBRARY -> {
                result.detach()
                service.onStorage({ runCatching { service.library.search("", offset) }.getOrNull() }) { rows ->
                    if (rows == null) return@onStorage result.sendResult(null)
                    for (song in rows.take(Library.PAGE)) {
                        val id = song.folderId ?: song.uri.lastPathSegment?.toLongOrNull() ?: continue
                        add("m:$id", song.name, song.details)
                    }
                    if (rows.size > Library.PAGE) add("$section:${page+1}", "More tracks", folder = true)
                    result.sendResult(items)
                }
                return
            }
            else -> return result.sendResult(null)
        }
        result.sendResult(items)
    }

    override fun onDestroy() {
        player?.catalogChanged = null
        player = null
        if (bound) unbindService(connection)
        super.onDestroy()
    }
}
