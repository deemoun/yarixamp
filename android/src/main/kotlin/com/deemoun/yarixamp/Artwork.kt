package com.deemoun.yarixamp

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.util.Size
import kotlin.math.roundToInt

internal data class Artwork(val title: String?, val artist: String?, val album: String?, val bitmap: Bitmap?,
    val full: Bitmap? = bitmap, val quality: String = "", val kbps: Int = 0, val rate: Int = 0)

internal fun thumbnail(bytes: ByteArray, limit: Int): Bitmap? {
    if (bytes.size !in 1..(16 shl 20)) return null
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
    val side = maxOf(options.outWidth, options.outHeight)
    if (side !in 1..16384) return null
    options.inJustDecodeBounds = false
    options.inSampleSize = 1
    while (side > limit * options.inSampleSize) options.inSampleSize *= 2
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
}

// Never pass a URI string to the platform retriever. Only read a seekable local descriptor.
internal fun ContentResolver.artwork(uri: Uri, playing: Boolean = false): Artwork? {
    if (uri.scheme != "content") return null
    val reader = MediaMetadataRetriever()
    var rate: Int? = null
    var bits: Int? = null
    try {
        val bytes = openAssetFileDescriptor(uri, "r")?.use { asset ->
            if (asset.parcelFileDescriptor.statSize <= 0) return null
            // Before Android 12 the retriever omits sample rate and depth. Read only FLAC STREAMINFO.
            if (playing && Build.VERSION.SDK_INT < 31 && asset.length >= 42) {
                val header = ByteArray(22)
                val count = runCatching { android.system.Os.pread(asset.fileDescriptor, header, 0, 22, asset.startOffset) }.getOrNull()
                if (count == 22 && String(header, 0, 4) == "fLaC" && header[4].toInt() and 127 == 0 &&
                    header[5].toInt() == 0 && header[6].toInt() == 0 && header[7].toInt() == 34) {
                    val format = java.nio.ByteBuffer.wrap(header).getInt(18)
                    rate = format ushr 12
                    bits = ((format ushr 4) and 31) + 1
                }
            }
            if (asset.declaredLength >= 0) reader.setDataSource(asset.fileDescriptor, asset.startOffset, asset.declaredLength)
            else reader.setDataSource(asset.fileDescriptor)
            asset.length
        } ?: return null
        fun text(key: Int) = reader.extractMetadata(key)?.trim()?.takeIf { it.isNotEmpty() }?.take(200)
        if (playing && Build.VERSION.SDK_INT >= 31) {
            rate = text(MediaMetadataRetriever.METADATA_KEY_SAMPLERATE)?.toIntOrNull()
            bits = text(MediaMetadataRetriever.METADATA_KEY_BITS_PER_SAMPLE)?.toIntOrNull()
        }
        val kbps = if (!playing) 0 else {
            val bps = text(MediaMetadataRetriever.METADATA_KEY_BITRATE)?.toLongOrNull() ?: 0
            val ms = text(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0
            when {
                bps > 0 -> (bps / 1000.0).roundToInt()
                bytes > 0 && ms > 0 -> (bytes * 8.0 / ms).roundToInt()
                else -> 0
            }
        }
        val quality = if (!playing) "" else listOfNotNull(
            bits?.takeIf { it > 0 }?.let { "$it-bit" },
            rate?.takeIf { it > 0 }?.let { "${(it / 1000.0).toString().removeSuffix(".0")} kHz" },
            kbps.takeIf { it > 0 }?.let { "$it kbps" }
        ).joinToString(" · ")
        val full = reader.embeddedPicture?.let { thumbnail(it, if (playing) 768 else 256) } ?: if (Build.VERSION.SDK_INT >= 29 && uri.authority == "media") {
            runCatching { loadThumbnail(uri, Size(256, 256), null) }.getOrNull()
        } else null
        val cover = full?.let {
            val side = maxOf(it.width, it.height)
            if (side <= 256) it else Bitmap.createScaledBitmap(it, maxOf(1, it.width * 256 / side),
                maxOf(1, it.height * 256 / side), true)
        }
        return Artwork(text(MediaMetadataRetriever.METADATA_KEY_TITLE),
            text(MediaMetadataRetriever.METADATA_KEY_ARTIST), text(MediaMetadataRetriever.METADATA_KEY_ALBUM), cover, full, quality, kbps, rate ?: 0)
    } finally {
        reader.release()
    }
}
