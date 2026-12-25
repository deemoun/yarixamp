# YarixAmp for Android

This foreground prototype uses Kotlin views and the Rust playback session via
JNI. It opens one local audio document at a time. The app requests no internet
or broad storage permissions. Choose **Open audio file** and select a seekable,
whole local file. Stop releases the device. Leaving the activity also stops
playback. The current selection is held in memory only.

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

Expect `playback=PASS` and instrumentation result code `-1`. The test APK
contains a short FLAC tone. The check closes the caller's descriptor, removes
the temporary file, then checks playback progress, spectrum and completion.
It exercises the Android output stream without measuring acoustic output.

For a UI check, copy local WAV, FLAC and MP3 files into Downloads. Select
each in the picker. Verify the timer and spectrum, pause, seek, resume, stop,
replay and leave the app. Check that playback stops when the app is hidden.
