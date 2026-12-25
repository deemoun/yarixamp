# YarixAmp for Android

The Android app uses the bundled Afterglow skin, Kotlin touch controls and
the Rust playback engine. Local playback and library search work offline.

## Local music

- Tap **+ Files** or eject to pick individual audio documents. Long-press
  one to select several. This works without granting library access.
- Choose **Library → Scan** to index tracks Android marks as music in MediaStore.
  Android 13+ requests audio access. Android 9–12 uses the older external storage
  read permission. No write or all-files permission is requested.
  Repeat Scan after adding or removing music. Scans never change playlists.
- Search by filename, title, artist or album. Tap a result to append and play,
  long-press to queue it, or use **Add** to append the displayed results.
  **Show more** loads the next 200 matches.

## Playlists and playback

- Tap a queue row to play. Long-press to move or remove it. The queue and
  selected row return after restart with playback stopped.
- Choose **Playlists → Save current as…** to take a named snapshot. Select a
  saved list to open it in place of the current queue, append it or delete it.
  **Clear current queue** keeps saved lists. No playlist action edits media.
  The index and lists live in private app storage and are lost on uninstall.
- Drag the progress strip to seek. Use the sliders above it for volume and
  balance. **Shuffle** and **Loop** change the playback order.
- Tap **EQ** or **PL** to hide or restore a panel. Drag a band vertically
  to enable EQ and see the gain. **On** toggles bypass, **Reset** flattens
  the curve and **Presets** lists the 17 built-in curves.
- Rotate to landscape for a side-by-side playlist. The mix stays with the
  playback service while you switch apps, lock the phone or open the picker.

## Effects, radio and skins

- **Effects** changes playback speed for local files, pitch in semitones,
  reverb level and room, and the LFE contribution to stereo downmix.
  Changes apply immediately. Close to keep the settings or use **Reset**.
- **Radio** accepts a direct HTTP(S) URL or a station name. Tap **Search**
  to query Radio Browser, then tap a result to play. Prefer HTTPS and MP3
  or Vorbis streams. Android AAC radio is currently unavailable. Live audio
  runs at normal speed with seeking disabled. **Stop** disconnects. Tap a
  playlist row to switch back to local music.
- **Skins** opens the installed collection offline. Tap a skin to apply it
  or hold a download to remove it. Search classic skins online by name or
  tap **WAL** to browse modern skins. Tap a result to preview it, then
  **Install & apply**. Modern previews download the archive and map static
  artwork to the classic layout. Animated scripts are disabled.
- The APK includes INTERNET for these explicit actions. No radio URL or
  online search is restored. See the [network audit](../NETWORK.md#android).

## Background controls

Start a track to enable the Android media notification. Tap the card to
return to the player. Use the notification, lock screen or headset controls
to pause, resume and skip tracks. Drag the notification slider to seek.
The system card shows the filename and queue position.

A temporary audio focus interruption pauses playback. Playback resumes
when focus returns unless you paused manually or Android reported a switch
to the speaker. After headset disconnection, press Play to resume.
Stop ends the media session. After ten minutes paused with the player hidden,
the service releases playback resources. Reopening a stopped session restores
the selected row without autoplay.

If access expires, grant audio access via Scan or pick the document again.
Missing entries stay in saved lists. Providers without persistent grants may
require reselection after restart. Whole local files play directly. Pipes and
file slices use a temporary private copy limited to 256 MiB.

## Build on macOS or Linux

Use JDK 17 or 21, Android SDK Platform 36.1, Build Tools 36.x and NDK r27d
(27.3.13750724). Set ANDROID_HOME and JAVA_HOME and put Cargo on PATH.
The default NDK location is `$ANDROID_HOME/ndk/27.3.13750724`. For a standalone
NDK set ANDROID_NDK_HOME to the directory containing source.properties.

From the repository root run

```sh
rustup target add aarch64-linux-android x86_64-linux-android
android/gradlew -p android assembleDebug
```

The Gradle build invokes Cargo with the workspace lockfile and packages both
64-bit libraries into `android/build/outputs/apk/debug/YarixAmp-debug.apk`.
The app requires Android 9 (API 28) or newer. This APK uses a local debug key.

## Test a disposable emulator

Set ANDROID_SERIAL to the intended emulator from `adb devices`. Add the
SDK platform-tools directory to PATH and run

```sh
android/gradlew -p android assembleDebug assembleDebugAndroidTest
adb -s "$ANDROID_SERIAL" install -r android/build/outputs/apk/debug/YarixAmp-debug.apk
adb -s "$ANDROID_SERIAL" install -r android/build/outputs/apk/androidTest/debug/YarixAmp-debug-androidTest.apk
adb -s "$ANDROID_SERIAL" shell am instrument -w com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

Expect `playback=PASS` and instrumentation result code `-1`. The test verifies
Afterglow dimensions, preset data, queue boundaries, repeat and shuffle.
It also reopens a disposable database, checks duplicate order, selection,
rollback and deletion, and exercises a file slice and a pipe.
It plays the test APK's FLAC twice, checks descriptor ownership, progress
and completion, and compares spectrum peaks with EQ bypassed and with
a −12 dB preamp. This does not measure acoustic output.

For a UI check, copy disposable WAV, FLAC and MP3 files into Downloads.
Select all three together. Verify pause and resume, drag near the end
and check that playback advances with the same EQ curve. Rotate during
playback. Move the current row, remove another and verify that the selected
track keeps playing. Clear the list and verify that Downloads is unchanged.


Deny Scan once and verify that a picked document still plays after force-stop
and restart. Allow Scan, search for one file and save the queue under a name.
Clear the queue and open the saved list. Verify silent restoration, selection
and duplicates after restart. Temporarily move a fixture out of MediaStore
and rescan. Check that the library changes while the saved list remains intact.

## Background playback check

Use a disposable emulator with Afterglow selected and the UI in English. Queue local files named `Yarix.flac` and
`Yarix.mp3` in that order as the first two entries. Use 60-second seekable
tracks. Unlock the emulator, stop playback and run with both APKs installed.

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -e media true com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

This opt-in check changes the selected row. It checks app UID transmit
counters at startup and through the offline dialogs, exercises a synthetic
Museum catalog, installs and removes a generated WSZ, previews a static WAL,
and selects a loopback FLAC station from a fixture directory. It does not
contact public catalogs. It uses MediaController to pause,
seek and resume, invokes focus and noisy-route callbacks, finishes the activity,
waits for automatic advance, then tests Previous and Stop. Expect
`playback=PASS` and code `-1`. Also check the system card, lock-screen buttons
and `adb -s "$ANDROID_SERIAL" shell cmd media_session dispatch headsethook`.
Test real headset routes and screen-off audio separately on hardware.
