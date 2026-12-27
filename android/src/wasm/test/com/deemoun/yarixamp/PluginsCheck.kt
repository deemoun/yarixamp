package com.deemoun.yarixamp

import android.content.Intent
import android.net.TrafficStats
import android.os.SystemClock

internal fun PlaybackCheck.checkPlugins(): String {
    val preview = FloatArray(11)
    check(Wasm.preview(null, preview) == null)
    check(preview.contentEquals(floatArrayOf(-2f,2f,2f,1f,0f,0f,0f,0f,0f,-1f,-1f)))
    val unchanged = preview.copyOf()
    check(Wasm.preview(byteArrayOf(1), preview) != null)
    check(Wasm.preview(ByteArray(65537), preview) != null)
    check(preview.contentEquals(unchanged))
    val activity = startActivitySync(Intent(targetContext, MainActivity::class.java)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
    try {
        val until = SystemClock.elapsedRealtime() + 6000
        while (activity.mediaController == null) {
            check(SystemClock.elapsedRealtime() < until)
            SystemClock.sleep(50)
        }
        val original = activity.player.mix.copyOfRange(3, 14)
        val expected = original.clone()
        val bytes = context.assets.open("warmth.wasm").use { it.readBytes() }
        check(Wasm.preview(bytes, expected) == null)
        val uid = android.os.Process.myUid()
        val sent = TrafficStats.getUidTxBytes(uid)
        runOnMainSync { activity.findViewById<android.view.View>(R.id.settings).performClick() }
        for (decision in listOf("Cancel", "Apply")) {
            click("Plug-ins")
            click("Warmth · built in")
            click(decision)
            waitForIdleSync()
            val actual = activity.player.mix.copyOfRange(3, 14)
            check(actual.contentEquals(if (decision == "Cancel") original else expected))
        }
        val copy = java.io.File(activity.noBackupFilesDir, "eq.wasm")
        check(!copy.exists()) { "Use a disposable profile without an installed module" }
        val source = java.io.File.createTempFile("warmth", ".wasm", activity.cacheDir)
        fun awaitCopy(installed: Boolean) {
            val deadline = SystemClock.elapsedRealtime() + 5000
            while (copy.exists() != installed) {
                check(SystemClock.elapsedRealtime() < deadline)
                SystemClock.sleep(40)
            }
            waitForIdleSync()
        }
        try {
            source.writeBytes(bytes)
            runOnMainSync { activity.importPlugin(android.net.Uri.fromFile(source)) }
            click("Install and apply")
            awaitCopy(true)
            check(copy.readBytes().contentEquals(bytes))
            check(source.delete())
            click("Plug-ins")
            click("Run installed module")
            click("Cancel")
            click("Plug-ins")
            click("Remove installed module")
            click("Remove")
            awaitCopy(false)
        } finally {
            source.delete()
            copy.delete()
        }
        click("Done")
        check(sent >= 0 && TrafficStats.getUidTxBytes(uid) == sent)
        return "PASS WebAssembly preview, cancel, apply, install, reopen, removal and offline traffic"
    } finally {
        runOnMainSync { activity.finish() }
    }
}
