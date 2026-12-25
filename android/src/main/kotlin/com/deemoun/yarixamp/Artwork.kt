package com.deemoun.yarixamp

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.util.Size

internal data class Artwork(val title: String?, val artist: String?, val album: String?, val bitmap: Bitmap?)

internal fun thumbnail(bytes: ByteArray): Bitmap? {
    if (bytes.size !in 1..(16 shl 20)) return null
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
    val side = maxOf(options.outWidth, options.outHeight)
    if (side !in 1..16384) return null
    options.inJustDecodeBounds = false
    options.inSampleSize = 1
    while (side > 256 * options.inSampleSize) options.inSampleSize *= 2
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
}

// Never pass a URI string to the platform retriever. Only read a seekable local descriptor.
internal fun ContentResolver.artwork(uri: Uri): Artwork? {
    if (uri.scheme != "content") return null
    val reader = MediaMetadataRetriever()
    try {
        openAssetFileDescriptor(uri, "r")?.use { asset ->
            if (asset.parcelFileDescriptor.statSize <= 0) return null
            if (asset.declaredLength >= 0) reader.setDataSource(asset.fileDescriptor, asset.startOffset, asset.declaredLength)
            else reader.setDataSource(asset.fileDescriptor)
        } ?: return null
        fun text(key: Int) = reader.extractMetadata(key)?.trim()?.takeIf { it.isNotEmpty() }?.take(200)
        val cover = reader.embeddedPicture?.let(::thumbnail) ?: if (Build.VERSION.SDK_INT >= 29 && uri.authority == "media") {
            runCatching { loadThumbnail(uri, Size(256, 256), null) }.getOrNull()
        } else null
        return Artwork(text(MediaMetadataRetriever.METADATA_KEY_TITLE),
            text(MediaMetadataRetriever.METADATA_KEY_ARTIST), text(MediaMetadataRetriever.METADATA_KEY_ALBUM), cover)
    } finally {
        reader.release()
    }
}
