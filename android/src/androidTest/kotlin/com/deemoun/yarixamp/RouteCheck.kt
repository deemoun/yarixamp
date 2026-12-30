package com.deemoun.yarixamp

import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager

internal fun PlaybackCheck.routeCheck(activity: MainActivity, await: (String, () -> Boolean) -> Unit) {
    val player = activity.player
    val speaker = AudioRoute(1, AudioDeviceInfo.TYPE_BUILTIN_SPEAKER)
    val usb = AudioRoute(2, AudioDeviceInfo.TYPE_USB_HEADSET)
    val bt = AudioRoute(3, AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, "test-headset")
    val wired = AudioRoute(4, AudioDeviceInfo.TYPE_WIRED_HEADPHONES)
    check(listOf(speaker, bt, usb, wired).map { it.label } == listOf("Speaker", "Bluetooth", "USB", "Headphones"))
    check(bt.sameBluetooth(bt.copy(id = 5)) && !bt.sameBluetooth(usb))
    check(!bt.sameBluetooth(bt.copy(address = "other")) && !bt.copy(address = "").sameBluetooth(bt.copy(address = "")))
    val hidden = bt.copy(address = "02:00:00:00:00:00")
    check(!hidden.sameBluetooth(hidden))
    runOnMainSync { player.play(0, 5000) }
    await("route playback") { player.frame[0] > 5.35f && player.route != null }
    val start = player.frame[0]
    runOnMainSync { activity.findViewById<android.view.View>(R.id.audio_route).performClick() }
    click("Restart audio engine")
    click("Done")
    await("engine restart") { player.active && player.current == 0 && player.frame[0] > start + .3f }

    // Ask Android for competing focus with a separate listener, like a call or voice message.
    val audio = activity.getSystemService(AudioManager::class.java)
    for (gain in listOf(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT, AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)) {
        val request = AudioFocusRequest.Builder(gain)
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
            .setOnAudioFocusChangeListener { }.build()
        check(audio.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED)
        try {
            await("voice focus $gain") { player.paused }
        } finally {
            audio.abandonAudioFocusRequest(request)
        }
        await("focus return $gain") { player.active && !player.paused }
    }

    // Use the same route transitions as the callbacks without requiring physical USB or Bluetooth.
    runOnMainSync {
        val original = player.route
        player.routeChanged(bt)
        player.focusChanged(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
        player.routeChanged(usb)
        check(player.paused && player.outputLabel == "USB" && player.audioIssue != null)
        player.routeChanged(speaker)
        player.focusChanged(AudioManager.AUDIOFOCUS_GAIN)
        check(player.paused && player.outputLabel == "Speaker")
        player.routeChanged(original)
        player.resume()
    }
    await("resume after switch") { player.active && !player.paused && player.frame[0] > start }
    runOnMainSync {
        val original = player.route
        player.routeChanged(usb)
        player.routeChanged(speaker)
        check(player.paused && player.audioIssue != null)
        player.routeChanged(original)
        player.resume()
    }
    await("USB unplug and manual play") { player.active && !player.paused && player.frame[0] > start }
    runOnMainSync {
        val original = player.route
        player.togglePause()
        player.routeChanged(usb)
        player.routeChanged(wired)
        player.routeChanged(usb)
        player.restartAudio()
        player.focusChanged(AudioManager.AUDIOFOCUS_GAIN)
        check(player.paused && player.audioIssue != null)
        player.routeChanged(original)
        player.resume()
    }
    await("paused headset reconnect") { player.active && !player.paused && player.audioIssue == null && player.frame[0] > start }
    runOnMainSync {
        player.stop()
        player.restartAudio()
        check(!player.session.isActive && !player.active && player.audioIssue == null)
    }
}
