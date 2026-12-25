# YarixAmp for Android

The Android app uses the bundled Afterglow skin, Kotlin touch controls and
the Rust playback engine. It requests no internet or broad storage permissions.

- Tap **+ Add files** or eject. Select a local audio document or long-press
  one and select several. Choose whole, seekable files.
- Tap a row to play. Long-press to move or remove it. **Clear** empties
  the playlist after confirmation. These actions leave the files intact.
- Drag the progress strip to seek. Use the sliders above it for volume and
  balance. **Shuffle** and **Loop** change the playback order.
- Tap **EQ** or **PL** to hide or restore a panel. Drag a band vertically
  to enable EQ and see the gain. **On** toggles bypass, **Reset** flattens
  the curve and **Presets** lists the 17 built-in curves.
- Rotate to landscape for a side-by-side playlist. Leaving the activity,
  including opening the file picker, stops playback. The playlist and mix
  last only for the current activity.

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
It plays the test APK's FLAC twice, checks descriptor ownership, progress
and completion, and compares spectrum peaks with EQ bypassed and with
a −12 dB preamp. This does not measure acoustic output.

For a UI check, copy disposable WAV, FLAC and MP3 files into Downloads.
Select all three together. Verify pause and resume, drag near the end
and check that playback advances with the same EQ curve. Rotate during
playback. Move the current row, remove another and verify that the selected
track keeps playing. Clear the list and verify that Downloads is unchanged.
