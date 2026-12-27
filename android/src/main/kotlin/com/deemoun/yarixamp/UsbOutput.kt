package com.deemoun.yarixamp

import android.content.Context
import android.media.*
import android.os.Build
import android.os.SystemClock
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.roundToLong

internal class UsbOutput(
    private val select: (Int) -> AudioTrack,
    private val valid: (AudioTrack) -> Boolean,
    private val restore: () -> Unit
) {
    companion object {
        @JvmStatic fun open(context: Context): UsbOutput? {
            if (Build.VERSION.SDK_INT < 34) return null
            return runCatching {
                val manager = context.getSystemService(AudioManager::class.java)
                val attr = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()
                val device = manager.getAudioDevicesForAttributes(attr).singleOrNull() ?: return null
                if (device.type != AudioDeviceInfo.TYPE_USB_DEVICE && device.type != AudioDeviceInfo.TYPE_USB_HEADSET) return null
                val formats = manager.getSupportedMixerAttributes(device).filter {
                    it.mixerBehavior == AudioMixerAttributes.MIXER_BEHAVIOR_BIT_PERFECT &&
                        it.format.channelMask == AudioFormat.CHANNEL_OUT_STEREO &&
                        it.format.encoding in listOf(AudioFormat.ENCODING_PCM_24BIT_PACKED,
                            AudioFormat.ENCODING_PCM_32BIT, AudioFormat.ENCODING_PCM_FLOAT)
                }
                if (formats.isEmpty()) return null
                val previous = manager.getPreferredMixerAttributes(attr, device)
                var selected = previous
                UsbOutput(select = { rate ->
                    val mixer = formats.first { it.format.sampleRate == rate }
                    check(manager.getAudioDevicesForAttributes(attr).singleOrNull()?.id == device.id)
                    check(manager.getPreferredMixerAttributes(attr, device) == selected)
                    if (selected != mixer) {
                        check(manager.setPreferredMixerAttributes(attr, device, mixer))
                        selected = mixer
                    }
                    val track = AudioTrack.Builder().setAudioAttributes(attr).setAudioFormat(mixer.format)
                        .setTransferMode(AudioTrack.MODE_STREAM).build()
                    try {
                        check(track.setPreferredDevice(device) && track.audioFormat == mixer.format.encoding)
                        track
                    } catch (e: Exception) {
                        track.release()
                        throw e
                    }
                }, valid = { track ->
                    track.routedDevice?.id == device.id && manager.getPreferredMixerAttributes(attr, device) == selected
                }, restore = {
                    if (selected != previous && manager.getPreferredMixerAttributes(attr, device) == selected) {
                        if (previous == null) manager.clearPreferredMixerAttributes(attr, device)
                        else manager.setPreferredMixerAttributes(attr, device, previous)
                    }
                })
            }.getOrNull()
        }
    }

    private var current: AudioTrack? = null
    private var written = 0
    private var frameBytes = 0
    private var reducedBuffer = false

    // Called after joining the writer. Both counters wrap at 2^32 stereo frames.
    private fun drain(track: AudioTrack) {
        val deadline = SystemClock.elapsedRealtime() + 500
        while (written != track.playbackHeadPosition) {
            check(valid(track) && SystemClock.elapsedRealtime() < deadline)
            SystemClock.sleep(2)
        }
    }

    fun configure(rate: Int): Boolean = try {
        releaseTrack()
        written = 0
        val track = select(rate)
        current = track
        check(track.sampleRate == rate && track.channelCount == 2)
        frameBytes = if (track.audioFormat == AudioFormat.ENCODING_PCM_24BIT_PACKED) 6 else 8
        // Keep at most 40 ms queued where the driver allows it. Back off on starvation.
        val capacity = track.bufferCapacityInFrames
        reducedBuffer = capacity > rate / 25 && track.setBufferSizeInFrames(rate / 25) in 1 until capacity
        track.play()
        // Establish and verify the route with silence before sending any music.
        val bytes = track.write(ByteBuffer.allocateDirect(1536), 1536, AudioTrack.WRITE_NON_BLOCKING)
        check(bytes > 0)
        written = bytes / frameBytes
        val deadline = SystemClock.elapsedRealtime() + 500
        while (!valid(track) && SystemClock.elapsedRealtime() < deadline) SystemClock.sleep(5)
        valid(track)
    } catch (_: Exception) { false }

    private val buffer = ByteBuffer.allocateDirect(4096).order(ByteOrder.LITTLE_ENDIAN)
    fun write(samples: FloatArray): Boolean = try {
        val track = checkNotNull(current)
        if (reducedBuffer && track.underrunCount > 0) {
            track.setBufferSizeInFrames(track.bufferCapacityInFrames)
            reducedBuffer = false
        }
        buffer.clear()
        when (track.audioFormat) {
            AudioFormat.ENCODING_PCM_FLOAT -> for (v in samples) buffer.putFloat(v)
            AudioFormat.ENCODING_PCM_32BIT -> for (v in samples)
                buffer.putInt((v * 2147483648.0).roundToLong().coerceIn(-2147483648L, 2147483647L).toInt())
            else -> for (v in samples) {
                val n = (v * 8388608.0).roundToLong().coerceIn(-8388608L, 8388607L).toInt()
                buffer.putShort(n.toShort()).put((n shr 16).toByte())
            }
        }
        buffer.flip()
        val deadline = SystemClock.elapsedRealtime() + 500
        while (buffer.hasRemaining()) {
            check(SystemClock.elapsedRealtime() < deadline && valid(track))
            val count = track.write(buffer, buffer.remaining(), AudioTrack.WRITE_NON_BLOCKING)
            check(count >= 0)
            written += count / frameBytes
            if (count == 0) SystemClock.sleep(2)
        }
        true
    } catch (_: Exception) { false }

    private fun releaseTrack() {
        val track = current ?: return
        current = null
        try {
            check(valid(track))
            drain(track)
        } finally {
            track.release()
        }
    }

    fun close() {
        runCatching { releaseTrack() }
        runCatching { restore() }
    }
}
