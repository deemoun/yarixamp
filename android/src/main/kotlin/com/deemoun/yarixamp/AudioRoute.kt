package com.deemoun.yarixamp

import android.media.AudioDeviceInfo
import android.media.AudioDeviceInfo.*

internal data class AudioRoute(val id: Int, val type: Int, val address: String = "") {
    constructor(device: AudioDeviceInfo) : this(device.id, device.type, device.address)

    val bluetooth = when (type) {
        TYPE_BLUETOOTH_A2DP, TYPE_BLUETOOTH_SCO, TYPE_BLE_HEADSET,
        TYPE_BLE_SPEAKER, TYPE_HEARING_AID, TYPE_BLE_BROADCAST -> true
        else -> false
    }
    val label = when (type) {
        TYPE_BUILTIN_SPEAKER, TYPE_BUILTIN_SPEAKER_SAFE -> "Speaker"
        TYPE_BUILTIN_EARPIECE -> "Earpiece"
        TYPE_USB_DEVICE, TYPE_USB_HEADSET, TYPE_USB_ACCESSORY -> "USB"
        TYPE_WIRED_HEADSET, TYPE_WIRED_HEADPHONES, TYPE_LINE_ANALOG -> "Headphones"
        TYPE_HDMI, TYPE_HDMI_ARC, TYPE_HDMI_EARC -> "HDMI"
        else -> if (bluetooth) "Bluetooth" else "Audio device"
    }

    fun sameBluetooth(other: AudioRoute?) = bluetooth && address.isNotBlank() && address != "02:00:00:00:00:00" &&
        other?.type == type && other.address == address
}
