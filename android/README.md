# YarixAmp for Android

Play local albums offline on **Android 9 or newer** with the same Rust playback
engine as [YarixAmp for desktop](../README.md). The Android app pairs the
Afterglow player and ten-band EQ with touch controls for phones and tablets.

Starting with 1.0.6, look for the signed `YarixAmp-<version>-android-release.apk` in
[GitHub Releases](https://github.com/deemoun/yarixamp/releases).
One APK supports ARM64 and x86-64. For testing, [build a debug APK](#build-on-macos-or-linux)
or [use the debug workflow](#manual-apk-build). Use a disposable emulator
when switching signing keys to avoid losing private playlists and settings.

<p align="center">
  <img src="../guide/images/android-player.png" width="39%" alt="Afterglow player with the equalizer and local playlist">
  <img src="../guide/images/android-now-playing.png" width="40.4%" alt="Now Playing with cover art, FLAC details and transport controls">
</p>

Tap **+ Files** to play a song, then tap the cover or record icon for
[Now Playing](#now-playing-and-visualizer). To start with a collection, open
**Library → Scan**. The screenshots use sample tracks on an Android emulator.

[Music library](#local-music) · [Play queue](#playlists-and-playback) · [Effects and skins](#effects-radio-and-skins) · [Widget](#home-screen-widget) · [Android Auto](#android-auto)

## Local music

- Tap **+ Files** or eject to pick individual audio documents. Long-press
  one to select several. This works without granting library access.
- Choose **Library → Scan** to index tracks Android marks as music in MediaStore.
  Android 13+ requests audio access. Android 9–12 uses the older external storage
  read permission. No write or all-files permission is requested.
  Repeat Scan after adding, editing or removing music. Scan checks the
  catalog for changes and writes only new or changed rows. Android 11+
  supplies per-volume versions and per-track generations. Older versions
  compare metadata. Cancel or a failed scan keeps the previous index.
  Scans never change playlists. On Android 10+ tracks previously scanned
  with volume information stay indexed while their card is disconnected.
  Reconnect the card and scan again to refresh them.
- Browse **Tracks**, **Albums**, **Artists**, **Genres** and **Folders**.
  Swipe the category strip on a phone. Wide screens have a sidebar.
  After upgrading, scan again to populate the new categories. Repeat folder
  scans for separately indexed folders. Device categories use MediaStore
  tags and, on Android 10+, relative folder names. Folder scans group music
  by directory and CUE source. Albums use local cover art when available.
  In Albums, switch between **List** and **Grid**. The library remembers
  the layout. Tap an album to see the cover above the tracks on a phone
  or alongside them on a wide screen. The mini-player appears for a queue
  or live station. Tap its title for Now Playing or use the transport buttons
  without leaving the library.
- Search within the current view by filename, title, artist, album, folder
  or genre. Enter several words in any order. Tap the sort control to reverse
  the order. Tap a result to append and play. Long-press a track or album
  to select it, tap more items, then choose **Actions → Play next**,
  **Add to queue** or **Add to playlist**. Selected albums include every
  track, even across pages. Back cancels selection. Use **Add** or **Add all** to
  append every matching track in the current sort order, including pages
  you have not scrolled to. **Play** in a collection does the same and starts
  the first match.
  Scrolling near the end loads another 200 matches automatically.
  **Show more** also loads the next page.
- Tap a track's star to toggle **Favorites**. **Recently played** lists
  indexed tracks in playback order, newest first. These lists stay on
  the device. Each CUE track has its own star and playback history.

## CUE albums and playlists

- In **Playlists → Import playlist or CUE…**, pick a CUE, M3U, M3U8, PLS or
  XSPF file together with its music, or pick the list and then choose its
  folder. For example, select both `album.cue` and `album.flac`. Choose
  **Play** or **Append**. If a file manager doesn't offer YarixAmp under
  **Open with**, use this picker instead.
- Use **Playlists → Scan music folder…** to add a folder and its subfolders
  to Library. CUE tracks replace the corresponding whole file in that scan.
  MediaStore is a separate index and may also list the full album. Repeat
  the folder scan to refresh it. Seek and resume positions are track-relative.
- Use **Playlists → Export queue…** and save the UTF-8 list beside the music
  or at the root of the selected folder. Audio files are never copied.
  Keep the same relative paths when moving the collection. Different files
  with the same export path cannot be saved together.
- Choose **CUE** for complete albums in order (up to 99 tracks). Other
  formats use `#t=start,end` for track ranges. Other players may ignore these
  ranges and play the full file.

Import skips remote links and unsafe paths. Missing relative audio references
stay in the list with a warning. Limits are 2 MiB per list, 16 MiB per import,
20,000 folder items and 10,000 tracks per import or export.

### Repair a playlist

Choose **Playlists → Repair playlist** for the queue or open a saved list's
menu and choose **Repair playlist**. Library scans also check files referenced
by the queue and saved lists. The check tests access. Some decoding errors
only appear during playback.

Tap a problem to pick a file, or long-press a player row and choose
**Repair file**. **Find in folder** searches only the selected folder and
its subfolders. Review the proposed paths, tick the matches you trust and
press **Apply**. A matching name alone cannot verify the recording. Pick
ambiguous files individually. Changes affect every occurrence of the same
document across the queue and saved lists. Titles, duplicates, CUE ranges,
favorites and listening history stay with the tracks. Audio files are untouched.

If storage disconnects, reconnect it and use **Recheck** if needed.
Press **Play** to resume. If temporary space runs out, free space or choose
a local seekable copy. The app reserves 64 MiB when copying provider streams.

### Monkey's Audio

Use **+ Files** to open an `.ape` file. For an album, select both `album.cue`
and `album.ape` in **Import playlist or CUE…**. If Android's music index
misses the album, use **Scan music folder…**. No codec download or conversion
is required. The Rust decoder supports integer PCM starting with APE 3.93.
Older files, floating-point audio and frames over 4,194,304 interleaved
samples are unsupported.

## Settings and gestures

Tap the logo next to Repeat on Afterglow or Winamp Modern, or choose
**Settings → About** on any skin. **Repository** opens the project on GitHub.
**Check for updates** opens the latest public release in your browser so
you can compare it with the installed version shown in About.

Tap the gear next to **Skins**. **Player** groups playback, audio output,
gestures and panel visibility. **Text** groups font and scrolling choices.
Settings and Effects stack their sections on narrow screens and place them
side by side when space allows. Rotate with a page open to keep editing.

**Compact player controls** in **Settings → Player** keeps both action bars
at icon size. This also happens automatically on small screens. Long-press
an icon to see its label. On wide screens, the playlist sits beside the
player and equalizer. Tap the output strip to check the route or restart audio.

**Settings → Text → Album covers in playlist** controls local thumbnails in
the playlist and Now Playing queue. A note marks a song without a cover.
The highlighted track shows a play, pause or level icon. Long-press a row
to play, pause, resume, move, queue next or add it to a playlist. Removing
a row leaves the file on disk.

**Skip unreadable tracks on advance** is off by default. With System output,
turn it on to continue past missing or undecodable files when advancing
automatically. The player keeps those rows in the queue and stops if it runs
out of candidates. Manual selections, Repeat One and output errors still stop
on failure. A failed reopen preserves the saved position for a later retry.

With System output, if a standalone FLAC ends more than a second before
its declared duration, the player tries to reopen it once at the last
decoded position. If the file is incomplete, check the original or try a
local copy. Enable **Remember playback position** to keep the recovery point.

On **Text**, choose System, Bold, Monospace or Serif
independently for the playlist, library and track title. Both lists offer
14, 16, 18 or 20 sp and default to System at 16 sp. On upgrade the library
inherits your playlist settings once. The title has four sizes from Compact
to Extra large and defaults to Large. Turn off **Scroll long titles** to
keep long track names still. Choices persist across restarts.
Toggle the equalizer and playlist and choose whether the list follows the
current track. While scrolling, the list keeps your place. The panel buttons
also remember visibility between launches.

Swipe left or right on the title or clock to skip to the next or previous
track. Double-tap the left or right half of this area to seek back or forward
ten seconds. These shortcuts work on local tracks. Turn off gestures in
Settings to use just the transport controls.

**Remember playback position** is on by default. Local playback saves the
position about every five seconds at normal speed, on pause, on seek and
when leaving the player. After restart, press **Play** to continue. Tapping
a playlist row starts it from the beginning. **Stop** or disabling the option
clears the saved position. Named playlists and live radio never resume.

Leaving the player keeps the music running. The service skips spectrum
calculations while hidden and polls more often near transitions. Pause
releases the playback wake lock immediately. After five seconds on pause,
local playback also releases the decoder and output. Play reopens the
document at the paused or newly selected position. Radio keeps its live
buffer until Stop or session expiry.

### Session recovery

When Android recreates the player, it can reopen the library or play queue
with its search and scroll position. The player also remembers the Settings
tab. Press Play to resume. An interrupted folder import or file repair can
continue when Android returns the picker result to the same task. If Android
discards the task or revokes access, choose the documents again.

The working queue has a separate private backup. If SQLite detects corruption,
the app preserves the damaged database separately and tries to restore that
queue. Export important named playlists separately. The queue backup does
not contain the library index, named lists or music files.

If a skin fails during startup, the player can switch back to Afterglow.
**Settings → Player → Recovery log** shows up to 20 local diagnostic events.
Use **Clear** to remove them. The log contains times and categories only.

## Playlists and playback

<p align="center">
  <img src="../guide/images/android-library.png" width="39%" alt="Library tracks with a search box and favorite stars">
  <img src="../guide/images/android-queue.png" width="39%" alt="Play queue with search and drag handles for reordering">
</p>

- Open **Now Playing → Play queue** or **Playlists → Manage queue**.
  Tap a row to play. Search by track title, details or source name.
  Drag the right handle to reorder the unfiltered queue. Swipe across a
  title to remove it. **Undo** restores the last removal for eight seconds.
- Long-press a queue row and tap others to select them. Use **Actions** to
  move them after the current track, add them to a saved list or remove them.
  **Play next** prioritizes these tracks even during shuffle. The skinned
  playlist also offers single-row actions on long-press.
- In any player skin or Now Playing, tap Repeat to cycle through playlist, one track and off.
  Repeat One keeps playing the current track until you skip or switch modes.
  The queue and selected row return after restart with playback stopped.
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

![Tablet layout with the player and equalizer on the left and the queue on the right](../guide/images/android-tablet.png)

## Audio output

Choose **Settings → Player → Audio output** before starting a track. **System** is
the default. **Match track rate** requests the decoded rate, although the
system mixer may still resample it. Neither rate-following mode mixes
adjacent tracks or promises gapless playback.

Tap the output row below the playlist, the heading in **Now Playing** or
**Settings → Player → Audio output & recovery** to see the selected device,
playback mode and any playback error. **System default** means Android has
not identified a single output. The list of connected devices alone cannot
tell you which one is playing.

**Restart audio engine** reopens the current track at its playback position
or reconnects a playing radio station. While paused it releases the output
and waits for **Play**. When stopped, select a track or station to start.
A temporary focus loss, such as a voice message, pauses playback. Returning
focus can resume playback unless you paused manually or the output changed.

After a headset disconnects, press **Play** to resume the local track at
the paused position on the current output. In System and Match track rate,
if the playback clock stalls for five seconds, the player pauses and prompts
you to retry. On Android 13+ with System output, if a preloaded track stays
at zero for 1.5 seconds, the player tries reopening it once when Android
confirms the same output. If you selected Bit-perfect USB and want to listen
without the DAC, choose **System** explicitly before pressing Play.

**Bit-perfect USB** requires Android 14 or later and an active USB device
advertising the bit-perfect mixer for the exact stereo rate with packed
24-bit, 32-bit or float PCM. Lower the DAC volume before setting the
player to 100%. The app bypasses effects, balance, playback speed and
ReplayGain. It refuses unsupported routes and rechecks routing before each
write attempt. A noisy-route notification stops USB playback and saves
the position. Reconnect the DAC and restart playback manually.
During the last second the player tries to prepare the next local file.
It keeps the same USB device and reuses the stream for matching rates.
For a new rate it drains queued frames, changes the mixer directly and
checks the new route with silence. Manual rate changes look for a quiet
stereo frame without changing sample values. The DAC may still pause or
click when its clock changes.
Use local lossless stereo PCM up to 24 bits for verification. Choose System
or Match track rate for radio. See the [Android USB mixer guide](https://developer.android.com/media/platform/improve-audio-playback).

## Local audio and transitions

AAC-LC and HE-AAC playback uses the device's installed Android decoder.
The app does not include or download AAC codecs. Support depends on the
device and file. Use **Effects** to change the following settings.

- **Gapless** is the default. The player appends compatible tracks with the
  same sample rate and channel count before the first one ends. A format
  change may introduce a short pause. **Sequential** disables preloading.
- **Crossfade** overlaps the end of a local track with the next one for
  1–12 seconds. Tracks no longer than twice the selected overlap use the
  gapless path instead. Manual skips start the selected track directly.
  An unpredictable shuffle boundary or unavailable next file can prevent
  preloading.
- **ReplayGain** defaults to **Off**. Select **Track** or **Album** for
  the next local load. If the preferred tag is absent the player tries
  the other mode. Peak tags limit boosts. With no peak the player only
  attenuates. Untagged music plays at its original level.

## Effects, radio and skins

![Audio effects on a tablet with playback and room controls side by side](../guide/images/android-effects.png)

- **Effects** changes playback speed for local files, pitch in semitones,
  reverb level and room, and the LFE contribution to stereo downmix.
  Adjust the sliders in **Playback** and **Room and surround** to hear
  changes immediately. Tap **Done** to keep the settings or **Reset** to
  restore the defaults, including gapless transitions and ReplayGain off.
- **Radio** accepts a direct HTTP(S) URL or a station name. Tap **Search**
  to query Radio Browser, then tap a result to play. Prefer HTTPS. MP3,
  Vorbis and system-supported AAC streams are available. Live audio
  runs at normal speed with seeking disabled. **Stop** disconnects. Tap a
  playlist row to switch back to local music.
- **Skins → Import** opens the Android file picker. Choose a local WSZ or
  WAL file up to 8 MiB. Check the sample player, then tap **Install & apply**
  to save a private copy. **Cancel** leaves your collection and active skin
  unchanged. Tap an installed skin to switch, or hold it to remove the copy.
  The original file stays where it is. Choose **Afterglow** for the default.
- **Skins → Online** opens the Museum with classic WSZ thumbnails. Choose
  **Modern · WAL** for the unrated modern catalog. Type a name and tap
  **Search**, or clear the field and search to browse all results.
  **Previous** and **Next** change pages. WAL search matches all words in
  the filename locally. Tap a result to preview it, then **Install & apply**
  or **Cancel** to keep browsing the same page. WAL previews download the
  selected archive. Winamp Modern uses its original player, equalizer
  drawer and playlist title bar. **CONFIG** toggles the drawer, **PL**
  toggles the playlist and **ML** opens the library. Balance is in the
  drawer. WMP Aero, WinVista WMP11, Aqua x1, Xbox Amp and other compatible
  fixed layouts use their own player artwork and control positions. Shared
  Play/Pause buttons change with playback. Xbox Amp has a vertical volume
  control. Use Settings for shuffle or repeat if the skin omits those buttons.
  The Android playlist, toolbar and bottom actions use the WAL palette.
  Compatible ClassicPro 1.x and 2.x skins use their own frame, transport, sliders,
  equalizer, playlist header and action icons. Tap **EQ** or **Playlist**
  at the top to toggle those panels. The track rows and file actions retain
  Android behavior. ClassicPro 2.x support covers the Minimal, HOLOlike
  and Aluminum layouts with a combined play/pause button. The renderer
  uses the static artwork in each WAL. No ClassicPro installation is required.
  Unsupported layouts use static artwork on the classic player.
  The player never runs skin scripts. If a page fails to load, choose
  **Retry** or **Cancel** to return to the previous results.
- The APK includes INTERNET for these explicit actions. No radio URL or
  online search is restored. See the [network audit](../NETWORK.md#android).

## Now Playing and visualizer

Tap the cover or record icon in the player's toolbar to open **Now Playing**.
Swipe left or right on the artwork to skip forward or back. Use the queue
button at the top right to pick a track. Back closes the queue, then returns
to the skinned player without interrupting playback. Rotate to put controls
beside the cover on wide screens.

The player reads embedded images and can use local MediaStore thumbnails on
Android 10+. Missing art never triggers an online lookup. Audio details include
bitrate, sample rate and bit depth when available. On Android 9–11 the player
reads sample rate and bit depth directly from local FLAC headers.
Skins also show bitrate in kbps. If a file has no reported bitrate, the
player estimates the average from file size and duration when both are
available. Radio uses the bitrate reported by the station or decoder.

![Now Playing in landscape with album art beside the playback controls](../guide/images/android-landscape.png)

Tap the waveform button beside the queue to open **Visualizer**. Use the
mode name to choose **Spectrum**, **Oscilloscope** or **VU meters**. The
meters show left and right RMS levels in dB relative to digital full scale.
Tap the display to hide or restore controls. Back returns to Now Playing.

Use the sliders icon for skin colors, Classic or Sunset, a 15 or 30 fps
target and **Behind artwork**. The background is off by default. These
choices stay on the device. Visualizations read the player's audio samples
without microphone access and suspend when paused or hidden.

![Spectrum analyzer with falling peaks in landscape](../guide/images/android-spectrum.png)

## Background controls

Press Home or lock the screen to keep listening. To end playback, swipe
YarixAmp away in Recents or tap **×** on the classic or Winamp Modern
player title bar. Closing disconnects radio and saves the local position
if **Remember playback position** is enabled. Reopen the app and press
**Play** to resume.

Start a track to enable the Android media notification. Tap the card to
return to the player. Use the notification, lock screen or headset controls
to pause, resume and skip tracks. Drag the notification slider to seek.
The card shows the local title, artist and album art when available.

For headsets that send individual hook or play/pause events, click once to
toggle playback, twice for the next track or three times for the previous
track. Dedicated fast-forward and rewind commands seek ten seconds in local
audio. Some headsets and voice assistants handle multiple clicks themselves.

A temporary audio focus interruption pauses playback. Playback resumes
when focus returns unless you paused manually or Android reported a switch
to the speaker. By default, press Play after reconnecting headphones.
On Android 13+, **Settings → Player → Resume on Bluetooth reconnect** can
resume local playback with System output if Android reports the lost device
as the only media route again within one minute. A manual pause or Stop
cancels the pending resume. Route reporting varies by device.
Stop ends the media session. After ten minutes paused with the player hidden,
the service releases playback resources. Reopening a stopped session restores
the selected row without autoplay.

If access expires, grant audio access via Scan or pick the document again.
Missing entries stay in saved lists. Providers without persistent grants may
require reselection after restart. Whole local files play directly. Pipes and
file slices use a temporary private copy limited to 256 MiB for individual
files or 2 GiB for segmented albums, leaving at least 64 MiB available at
the start of copying. CUE tracks share one temporary copy with independent
read positions. Stop releases it. Folder results sort album tracks by time.

## Home screen widget

Long-press the home screen, choose **Widgets → YarixAmp** and add the
widget. Tap the cover or title to open the player. Play resumes the local
queue after a cold start. While playing, use the transport buttons to pause,
resume or change tracks. Radio hides track navigation. Updates follow player
events with no periodic timer.

## Android Auto

Build a queue or use **Library → Scan** on the phone before connecting.
In Android Auto choose YarixAmp, then **Play queue** or **Music library**.
Browse additional pages with **More tracks**. A library selection plays
an existing matching row or appends the song. A search request plays the
first local match. The player does not send search text to a web service.
The voice assistant may process speech separately. Browsing alone never
starts music or reconnects a station.

## Experimental offline EQ plug-ins

Standard builds omit the interpreter and plug-in menu. To opt in, run
`android/gradlew -p android -PwasmPlugins=true assembleDebug assembleDebugAndroidTest`.
Omit the property to switch back. The standard build leaves a saved module untouched.

In **Settings → Player → Plug-ins**, preview Warmth or import a local
`.wasm` file. Confirm to enable the curve and replace the private imported
copy. Run or remove that copy from the same menu. Native desktop tools are
unsupported. See the [SDK](../plugins/SDK.md#webassembly-eq-v1).

On an unlocked disposable emulator with both debug APKs installed, run
`adb -s "$ANDROID_SERIAL" shell am instrument -w -e wasm true com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck`.
The test changes the EQ, exercises Cancel and Apply, installs a temporary
module, removes its source, reopens the saved copy and removes it. It checks
that UID bytes sent stay unchanged. It requires a profile without a saved module.

## Build on macOS or Linux

Use Python 3.11+, JDK 17 or 21, Android SDK Platform 36.1, Build Tools 36.x and NDK r27d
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
It also generates the Rust dependency notices for the selected features and
includes them alongside the project license in the APK assets.
The app targets Android 16 (API 36) and requires Android 9 (API 28) or newer.
This APK uses a local debug key. Run `android/gradlew -p android lintDebug`
to check the Android resources and code locally.

## Manual APK build

[YarixAmp Main Release](../.github/workflows/rust.yml) on `main` builds and
lints the Android release variant alongside the desktop builds. A separate
runner signs and verifies the APK. The shared draft includes
`YarixAmp-<version>-android-release.apk` and its digest in `SHA256SUMS`.
The one-day `unsigned-android-*` artifact is only for transfer between jobs.

For Android testing alone, choose **Run workflow** on
[YarixAmp Android Debug APK](../.github/workflows/android.yml). It runs lint
and builds both debug APKs. Only the player and its checksum are uploaded.
Gradle signs debug APKs automatically without production secrets.

The `android-production` environment allows only the `main` branch.
Its secrets are `ANDROID_KEYSTORE_BASE64` (single-line Base64 of the
PKCS12 file, alias `yarixamp`) and `ANDROID_KEYSTORE_PASSWORD` (the same
password for the store and key). Only the signing step receives them.
The packager checks the certificate SHA-256 fingerprint before staging.
Keep independent, secure backups of the keystore and password. Reuse the
same key and increment the version code for updates.

To reproduce the trial locally with JDK 21 and Build Tools 36.0.0, run

```sh
android/gradlew -p android --no-daemon assembleRelease lintRelease
bash scripts/package_android.sh trial
```

Find the signed APK and SHA-256 file under `build/android-apk/`. The
Gradle output remains unsigned. The packaging script verifies the signature,
version, package name, both JNI libraries, 16 KB ZIP alignment and notices.
Run `shasum -a 256 -c *.apk.sha256` in the extracted artifact directory.

**Use a disposable emulator for trial builds.** The package name is the
same as the regular app. Each trial has a different signing certificate.
Android rejects updates across different keys, including debug builds.
Uninstalling deletes private playlists and settings. Never publish a
trial APK. Test in-place upgrades between production builds before distribution.

## Test a disposable emulator

Set ANDROID_SERIAL to the intended emulator from `adb devices`. Add the
SDK platform-tools directory to PATH and run

```sh
android/gradlew -p android assembleDebug assembleDebugAndroidTest
adb -s "$ANDROID_SERIAL" install -r android/build/outputs/apk/debug/YarixAmp-debug.apk
adb -s "$ANDROID_SERIAL" install -r android/build/outputs/apk/androidTest/debug/YarixAmp-debug-androidTest.apk
adb -s "$ANDROID_SERIAL" shell am instrument -w com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

Use a disposable English-language Android 16 emulator with playback position
enabled for file recovery tests. This check temporarily replaces the queue,
creates pending FLAC documents and checks preview cancellation, rollback,
stable IDs, CUE playback and favorites. Run in both orientations on phones
and tablets. Separately test a removable volume during playback, verifying
that the process survives eject and reconnection waits for Play.

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -e repair true com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

On a disposable emulator only, exercise queue snapshots, interrupted writes,
diagnostic limits and activity recreation. This check replaces the queue
temporarily and clears the local diagnostic log.

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -e session true com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

To check Now Playing, immersive visualizer controls, Settings, Audio effects
and a generated WAL preview without a music queue, use a disposable
English-language emulator with Afterglow active.
Run the check in portrait and landscape. It changes and restores the playlist
font and resets effects to defaults. On Android 10 and later it supplies
temporary Downloads documents to the picker callback, cancels a WAL preview,
then installs, switches and removes local WSZ and WAL copies. On all versions
the test browses a simulated Museum, searches both formats, cancels previews,
installs skins and removes the test copies. A generated Winamp Modern fixture
checks preview isolation, player and drawer dimensions, the Play touch target
and mute restoration. A fixed player fixture checks shared Play/Pause
placement, preview pixels and playlist color. Generated ClassicPro 1.x and 2.x skins
check player, equalizer and playlist artwork and restoration of the file
actions after a switch. No live catalog is used.

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -e ui true com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

PlaybackCheck cycles through twelve active AAudio opens and stops, alternating
System and Match track rate. The media test also freezes the native playback
clock and checks that Play reopens the same track at the saved position.
On the emulator, PlaybackCheck exercises streaming AudioTrack replacement
at 44.1, 48 and 96 kHz with a simulated route, injects route loss and checks
that real USB mode rejects the missing DAC. Check clock lock, digital
samples and audible transitions separately on a physical Android 14+ device.

For the optional album regression, create a disposable `Music/Yarix144`
directory on the emulator with a 2400-second `large.flac` over 256 MiB and
an `album.cue` pointing to it. Use four AUDIO tracks with INDEX 01 at
`00:00:00`, `04:02:37`, `26:13:42` and `34:10:12`. Use non-silent audio at
each start. Select it via **Playlists → Scan music folder → Use this folder**.
Add `-e album true` after `instrument -w`. This plays the first track in full and checks individual starts,
handoffs at all three boundaries, ordering and independent reads of a file slice.

Expect `playback=PASS` and instrumentation result code `-1`. The FLAC check
verifies a signal for all three visualizations. The test also verifies
Afterglow dimensions, preset data, queue boundaries, repeat and shuffle.
It also reopens a disposable database, checks duplicate order, selection,
rollback and deletion, and exercises a file slice and a pipe.
It plays local AAC-LC and HE-AAC fixtures, seeks into HE-AAC M4A,
checks gapless FLAC and APE handoffs and compares the spectrum with a −12 dB
ReplayGain tag and a −12 dB EQ preamp. This does not measure acoustic output.

For optional real-file checks, use a disposable emulator. Keep
[`sh3.ape`](https://samples.ffmpeg.org/monkeyaudio/sh3.ape) and the
[FATE samples](https://fate-suite.ffmpeg.org/lossless-audio/)
`sine-24bit-mono-mac1326-c5000.ape`, `sine-24bit-mac1326-c5000.ape` and
`luckynight-mac392b2-c2000.ape` (rename to `legacy.ape`) in `build/ape-test`.
After installing both APKs, run from the repository root with ANDROID_SERIAL set.

```sh
export YARIXAMP_APE_TEST_DIR="$PWD/build/ape-test"
ffmpeg -v error -i "$YARIXAMP_APE_TEST_DIR/sh3.ape" -f f32le "$YARIXAMP_APE_TEST_DIR/sh3.ape.raw"
cargo test --locked -p yarixamp-core --features ape --lib playback::ape
adb shell run-as com.deemoun.yarixamp mkdir -p cache
for name in sh3.ape sine-24bit-mono-mac1326-c5000.ape sine-24bit-mac1326-c5000.ape legacy.ape; do
  adb shell -T "run-as com.deemoun.yarixamp sh -c 'cat > cache/$name'" < "$YARIXAMP_APE_TEST_DIR/$name"
done
adb shell am instrument -w -e ape true com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

The 16-bit check compares every sample after seeks. The 24-bit checks use
the stored frame CRCs and sample counts. The legacy file must be rejected.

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

## Large library check

Run the following on a disposable emulator with both debug APKs installed.

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -e library true com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

The test feeds a generated 50,000-row cursor into the production merge
using a temporary database. It checks unchanged and changed rows, rollback,
a disconnected volume, the last page, search, a 500-track album, favorites
and a saved playlist. Timings exclude Android media discovery. Also scan
real files during playback, cancel a rescan and compare the previous index.
Verify Add all before scrolling to the second page.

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
and selects loopback FLAC, AAC-LC and HE-AAC stations from a fixture
directory. RouteCheck requests competing audio focus, restarts playback
through the output dialog and injects Bluetooth, USB, wired and speaker
transitions into the service. The radio test reconnects on manual restart
and on Play after a noisy-route event. These checks do not establish
physical routing or audible continuity. Test a real headset with Bluetooth
resume both on and off. Unplug USB while playing and while paused, switch
outputs during a call and verify that focus return never starts the speaker
after headset loss.

The test checks task removal during local playback and radio,
manual pause during focus loss, resume after an output
error, disabled resume, playback during skin changes and a replacement CUE
segment queued near a crossfade. On Android 10+ it also opens deleted and
corrupt disposable documents and checks skip and repeat limits.
It also times a two-second crossfade and restores the saved duration. It does not
contact public catalogs. It also scrolls across a page boundary with 240 synthetic library rows.
SystemCheck connects a platform MediaBrowser, verifies the session token
and tests queue playback, headset clicks, widget controls and Stop. Scan
the fixture folder first to include the indexed track and search checks.
On API 29+ the test creates and removes a pending MediaStore FLAC containing
the app icon as artwork. Check the real launcher and dashboard separately.
It uses MediaController to pause,
seek and resume, invokes focus and noisy-route callbacks, finishes the activity,
waits for automatic advance, then tests Previous and Stop. Expect
`playback=PASS` and code `-1`. Also check the system card, lock-screen buttons
and `adb -s "$ANDROID_SERIAL" shell cmd media_session dispatch headsethook`.
Test real headset routes and screen-off audio separately on hardware.
For USB headsets, unplug during local playback and again while paused.
Check that the speaker stays silent until Play. Reconnect the headset and
check that playback advances from the paused position on the intended route.

## Background playback and resource check

On an unlocked disposable Android 10+ emulator, queue only two 60-second
continuous tones, `Yarix.flac` then `Yarix.mp3`. Use default playback settings
and system output. Enable position saving. Install both APKs as above.
This test modifies the queue and local play history.

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -e background 200 \
  com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
adb -s "$ANDROID_SERIAL" logcat -d -s YarixBackground:I
```

Check for PASS and result code -1. The test adds temporary APE and AAC
fixtures, checks progress on each switch and samples file descriptors,
threads, native allocations and PSS after Stop every 50 switches. Compare
the visible and Home samples separately. The display stays on. The test
checks wake lock ownership, native session release, paused seek and resume.
CPU time and clock updates cannot establish battery life or audible continuity.

For cold recovery, play the second track, press Home and wait at least
12 seconds. Force-stop the app and reopen it. Check that the same queue
and selection return silently. Press Play to verify the saved offset,
then Stop and restart to check the offset was cleared.

## Long playback check

Install both APKs as above on a disposable test device. Queue only
`Yarix.flac`, `Yarix.mp3` and `Yarix.wav` in that order, allowing duplicates.
Use 60-second continuous tones, normal speed, shuffle off and playback stopped.
The probe starts at row zero, enables repeat and changes the saved selection.
Keep the device unlocked at the start. Use a muted test output.

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -e soak 720 \
  com.deemoun.yarixamp.test/com.deemoun.yarixamp.PlaybackCheck
```

The duration is in seconds (60–86400). In another terminal, turn off the
screen after about two minutes. Sample while playing and again after Stop.

```sh
adb -s "$ANDROID_SERIAL" shell input keyevent KEYCODE_SLEEP
adb -s "$ANDROID_SERIAL" shell dumpsys power | grep YarixAmp
adb -s "$ANDROID_SERIAL" shell dumpsys gfxinfo com.deemoun.yarixamp
adb -s "$ANDROID_SERIAL" shell dumpsys batterystats --charged com.deemoun.yarixamp
adb -s "$ANDROID_SERIAL" logcat -d -s YarixSoak:I
```

Expect `playback=PASS`, result code `-1` and no held `YarixAmp:Playback`
lock after Stop. Check the final result even if adb exits successfully.
The probe samples the service every 250 ms and logs every 15 seconds.
While hidden it requests a test-only spectrum sample about once per second.
It rejects a three-second progress stall, four seconds without spectrum
signal, unexpected queue order, less than 95% source progress or app UID
transmission. The largest sample gap includes polling and track changes.
It cannot measure audible gaps. Divide the change in process CPU milliseconds
by elapsed milliseconds for a fraction of one core. Exclude intervals
spanning screen changes. PSS includes a proportional share of shared pages.

For battery testing use a physical device, disconnected from power, with
matching initial charge, temperature, volume, output route and radio state.
Compare several hours of idle and local playback with the screen off,
without instrumentation or a connected debugger. Record charge counter
and battery stats before and after each run. Repeat in reverse order.
Keep raw device logs private. Emulator estimates cannot predict phone runtime.

### Android 17 emulator baseline

The 1.0.4 debug APK with release Rust libraries ran on a headless ARM64
emulator with SwiftShader and host audio disabled. The six 60-second rows
were FLAC, MP3, WAV, FLAC, FLAC and MP3. Over 720 seconds the probe observed
718.48 seconds of source progress, 11 ordered transitions including a wrap,
no signal timeout and no increase in UID bytes sent. The longest observed
progress interval was 512 ms. Sampling misses the ends of tracks.

| Sample window | Process CPU, one core | PSS range |
| --- | ---: | ---: |
| Visible, 15–120 s | 2.27% | 53,436–55,452 KiB |
| Screen off, 135–720 s | 1.55% | 53,529–54,420 KiB |

CPU includes test sampling. BatteryStats recorded 595.56 seconds with the
screen off and zero charge loss on the virtual battery. The playback lock
covered 595.45 seconds of screen-off time. Android logged its release on
Stop and no player service remained. No phone energy estimate follows from this.

The frame count stayed at 1,589 after screen-off through the check at 619 s.
For visible playback, gfxinfo reported 17 ms median and 19 ms p95 with
1,531 missed frame deadlines and 1,528 slow draw-command submissions.
Repeat on a physical GPU before drawing conclusions about UI smoothness.
