<img align="right" src="assets/macos/AppIcon.appiconset/icon_128x128@1x.png" width="84" alt="YarixAmp icon">

# YarixAmp

A Winamp-style music player for **macOS, Windows, Linux and Android**. Queue an album, tune the ten-band equalizer and watch the spectrum move with the music. Desktop and Android share a Rust playback engine. Local playback works offline without an account or telemetry.

**[Downloads](https://github.com/deemoun/yarixamp/releases/latest)** · **[Android](#android)** · [Installation](#from-a-packaged-build) · [Desktop manual](MANUAL.md) · [What's new](CHANGELOG.md) · [Report a bug](https://github.com/deemoun/yarixamp/issues/new?template=bug_report.md)

<p align="center">
  <img src="guide/images/afterglow.png" width="48%" alt="Desktop Afterglow player with spectrum display, ten-band equalizer and playlist">
  <img src="guide/images/android-now-playing.png" width="33%" alt="Android Now Playing with album art, FLAC details and playback controls">
</p>

## Highlights in 1.0.6

- **Android** — Browse local albums, swipe through tracks in Now Playing and rearrange the queue. Open the visualizer for a spectrum analyzer, oscilloscope or stereo VU meters.
- **Skins** — Winamp Modern has a dedicated player, equalizer drawer and playlist on desktop and Android. Desktop menus follow display scaling, and Settings controls use your skin's colors.
- **Desktop podcasts** — Download episodes for offline listening. Choose **Speed** in the stream playlist to listen at up to 3× while preserving pitch. YarixAmp remembers your speed for each feed.
- **Windows** — Choose the per-user MSI for installation or the portable EXE to run directly.
- **Desktop updates** — If you enable update notifications, YarixAmp checks that a download is available for your platform before recommending a release.

Screenshots show YarixAmp 1.0.6 on macOS and an Android emulator with the bundled Afterglow skin and sample tracks.

## Android

**Android 9 or newer · ARM64 and x86-64.** Starting with 1.0.6, download the signed `YarixAmp-<version>-android-release.apk` from [GitHub Releases](https://github.com/deemoun/yarixamp/releases). For testing, use the [separate debug build](android/README.md#manual-apk-build). Android cannot update a differently signed debug or trial installation in place. Uninstalling clears private playlists and settings.

<p align="center">
  <img src="guide/images/android-player.png" width="31%" alt="Android Afterglow player with equalizer and playlist">
  <img src="guide/images/android-library.png" width="31%" alt="Android music library with local tracks and favorite stars">
  <img src="guide/images/android-queue.png" width="31%" alt="Android play queue with search, current track and drag handles">
</p>

1. Tap **+ Files** to play selected files without library access, or **Library → Scan** to browse music by album, artist, genre or folder.
2. Tap the cover or record icon for **Now Playing**. Swipe the artwork to skip tracks. Open **Play queue** to search or drag tracks into order. Swipe a row to remove it and tap **Undo** within eight seconds to bring it back.
3. Tap the waveform in **Now Playing** to open the visualizer. Rotate the phone for a wider view, or tap the display to hide the controls.

Open **Skins → Import** for a local WSZ or WAL file, or **Skins → Online** to search the Skin Museum. Preview a skin before applying it. Compatible ClassicPro 1.x and 2.x skins use their own player, EQ and playlist artwork.

<details>
<summary>See the tablet player and landscape spectrum analyzer</summary>

<img src="guide/images/android-tablet.png" alt="Android tablet with the player and equalizer beside the playlist">
<img src="guide/images/android-spectrum.png" alt="Spectrum analyzer in landscape with peak markers and playback controls">

</details>

[Android guide](android/README.md) · [CUE albums and playlists](android/README.md#cue-albums-and-playlists) · [Audio effects and skins](android/README.md#effects-radio-and-skins) · [Android Auto](android/README.md#android-auto)

## Get started

The following sections cover macOS, Windows and Linux. For phones and tablets, see the [Android guide](android/README.md).

### From a packaged build

Open the [latest desktop release](https://github.com/deemoun/yarixamp/releases/latest) and expand **Assets**. Check the version on the release page. This branch may be ahead of the published downloads.

| System | File to choose | Installation |
| --- | --- | --- |
| macOS 14 Sonoma or later · Apple Silicon | `…-macOS-arm64.dmg` | Open the disk image and drag YarixAmp to Applications. [Install or update](MANUAL.md#install-update-or-remove-yarixamp-on-macos) |
| Windows · x64 | `…-Windows-x86_64.msi` | Open the MSI before removing an older version. [Migration steps](MANUAL.md#build-the-linux-and-windows-desktop) Select only the formats you want to open with YarixAmp. Choose defaults in Windows Settings. |
| Linux · Intel or AMD 64-bit | `…-Linux-x86_64.AppImage` | Allow the file to run as a program in its properties, then open it. |
| Linux · ARM64 | `…-Linux-aarch64.AppImage` | Mark the AppImage executable and open it on an ARM64 desktop. |

For Intel Macs, use the `…-macOS-x86_64.dmg` if the release includes it. For Windows without installation, keep `…-Windows-x86_64.exe` and its matching `.notices.txt` together. Linux builds target Ubuntu 24.04 or compatible systems. [System requirements](MANUAL.md#build-the-linux-and-windows-desktop)

The Mac app is ad hoc signed and not notarized. Windows downloads are unsigned. Your system may show a warning. Compare the SHA-256 of your file with its entry in **SHA256SUMS** from the same release before opening it. [Checksum commands and installation steps](MANUAL.md#install-a-desktop-release)

**Updating an existing desktop installation?** Quit YarixAmp and back up your [profile folder](MANUAL.md#desktop-settings-and-sessions). Replace the application without deleting that folder. If you use portable mode, keep `YarixAmp.portable` and `YarixAmp Desktop Data` beside the new copy.

### Troubleshooting

- **macOS won't open the app.** Check your macOS version and processor in **About This Mac**. Quit the old copy, drag YarixAmp to Applications and launch it from there. If the download is damaged or its checksum differs, discard it and download a fresh copy.
- **Windows opens a different player.** In YarixAmp, open **Settings → File types** or **More types** and check the extensions you want. Then choose YarixAmp for those extensions in **Windows Settings → Apps → Default apps**. Setup remembers your selections on upgrade.
- **Linux shows a generic icon.** Keep the AppImage in a permanent location. In **Settings → General → Application launcher and icon**, choose **Add / update...** and reopen YarixAmp from the applications menu. [Linux icon help](MANUAL.md#linux-launcher-and-icon)
- **Choose a default player on Linux.** Open **Settings → File types** or **More types**, select formats and confirm. [File associations](MANUAL.md#linux-file-associations)
- **Edit several tracks at once.** Select tracks in the playlist or library and press **F2**. Only checked fields change. [Batch tag editing](MANUAL.md#batch-tag-editing)
- **Linux reports a FUSE error.** Open a terminal in the download folder and run `./YarixAmp.AppImage --appimage-extract-and-run`, replacing `YarixAmp.AppImage` with the exact filename. For a permission error, first run `chmod +x YarixAmp.AppImage` with the same filename. [Linux and Windows help](MANUAL.md#build-the-linux-and-windows-desktop)

### Play your first album

1. Drag music onto the player or press **O** to open files.
2. Press **P** to toggle the playlist or **E** for the equalizer. Drag the top bar to move the player group. Right-click for the full menu.
3. Choose [gapless playback or crossfade](MANUAL.md#audio-settings) and [save an EQ preset](MANUAL.md#equalizer-presets). Use your keyboard's media keys to control playback from another app.

| Player shortcut | Action |
| --- | --- |
| **Space** | Play or pause |
| **Z** / **B** | Previous / next track |
| **←** / **→** | Seek backward / forward |
| **↑** / **↓** | Volume up / down |
| **S** / **R** | Shuffle / cycle repeat (playlist, one track, off) |
| **D** | Change player size |

On Windows and Linux, minimize to the system tray and right-click its icon for playback controls. Without a tray, the player minimizes normally. Closing the main window quits the player.

## Find a track

Press **M**, choose **Add folder** and search by artist, album or title. Choose **Play** to listen now or **Enqueue** to add a selection to the [playlist](MANUAL.md#playlist-editor). Save searches you use often as [smart views](MANUAL.md#media-library).

![Media library with All music selected, nine sample tracks and Play and Enqueue controls](guide/images/desktop-library-1x.png)

## Tune your sound

Press **U** to choose an output, adjust crossfade or set how much of the LFE channel you hear in stereo. Keep **System default rate** for everyday listening. For a compatible DAC, read the [direct output and volume precautions](MANUAL.md#audio-settings) before switching modes.

<details>
<summary>Audio settings and saved radio stations on macOS</summary>

<img src="guide/images/desktop-audio.png" width="48%" alt="Audio output, playback effects, crossfade and LFE mix">
<img src="guide/images/desktop-radio.png" width="48%" alt="Local radio search with four example stations">

</details>

## Make it yours

**Afterglow** comes with every build. Press **K** to open a local WSZ, MSZ or WAL file. [Winamp Modern](MANUAL.md#choose-a-skin) has a dedicated desktop layout. Other WAL skins adapt static artwork to the standard player. [Download Afterglow separately](resources/Afterglow.wsz).

Right-click and choose **Skins → Skin Museum**. It opens offline. Select **Classic online** or **WAL online**, search, preview a skin and choose **Install & apply**. Manage saved skins under **Installed**.

Choose **Skins → Get Winamp Modern** to download the verified WAL once and use it offline. Open **CONFIG** beside the volume control for the equalizer, options and color themes.

For [Classic 2.91](https://skins.webamp.org/skin/2f245e741b6bd4e1a122a28489f0c7b7), choose **Skins → Get Classic (Museum)**. After the optional download, press **0** for Classic or **9** for Afterglow, even offline.

## Music, radio and video

- **Local audio** — Play MP3, MP2, WAV, FLAC, PCM AIFF, Apple Lossless, Ogg Vorbis, Opus, AU and MIDI on all three desktop platforms. [Format guide](MANUAL.md#local-audio-on-macos-windows-and-linux)
- **Radio and podcasts** — Subscribe to a public RSS feed and queue downloads in **Settings → Podcasts**. Import or export OPML subscriptions offline. Switch between streams and downloads without losing your place or preferred podcast speed. Use **Options → Sleep timer** to stop after 15–60 minutes. Open a direct episode URL, adjust speed, seek within recordings or rewind live radio by up to 90 seconds. Open **Settings → Radio directory**. Search saved stations offline and confirm a station to connect. [Radio and HLS](MANUAL.md#internet-radio)
- **Video** — Right-click the picture to choose audio and subtitles. Double-click for fullscreen. On [Windows and Linux](MANUAL.md#local-video-on-windows-and-linux), try VP8 with Vorbis in WebM or FFV1 with FLAC in MKV. On [macOS](MANUAL.md#local-video-on-macos), MKV, WebM and AVI need the [offline converter](guide/plugins/ffmpeg.md).
- **Install a plug-in** — Choose **YarixAmp → Plug-ins** on macOS or **Settings → Plug-ins** on Windows and Linux. Click **Install…** and select a trusted local `.yarixplugin` folder.
- **Build a plug-in** — Use the [Rust SDK and examples](plugins/QUICKSTART.md) for macOS, Linux and Windows.
- **Windows and Linux plug-ins** — Open Settings → Plug-ins (F11) to [install local tools](MANUAL.md#offline-plug-ins-on-windows-and-linux) and choose their permissions.
- **macOS extras** — Explore [visualizers](MANUAL.md#visualizers-on-macos) and [optional plug-ins](guide/README.md).

AAC, H.264 and HEVC rely on installed system decoders. Support depends on the OS, container and codec profile. YarixAmp never downloads these codecs. MPEG-4 Part 2, VP9, AV1, AC-3, E-AC-3 and DTS are disabled.

## Privacy and updates

Automatic checks are off by default. Choose **Keep offline** or **Check weekly** on first launch. Change the schedule in **Settings → General → Automatic update checks**. For a manual check, right-click the player and choose **Windows → Check for Updates**. On macOS, use the **YarixAmp** menu. You decide when to download a new version from GitHub.

[Network behavior](NETWORK.md) · [Settings and portable mode](MANUAL.md#desktop-settings-and-sessions)

## From source

For Android, follow the [SDK setup and APK build instructions](android/README.md#build-on-macos-or-linux).

Install stable Rust and the [build tools for your platform](MANUAL.md#build-and-run). Run the launcher from the repository folder.

| macOS | Linux | Windows |
| --- | --- | --- |
| `./run.sh` | `./run.sh --gui` | `run.bat --gui` |

On Linux and Windows, omit `--gui` for the [command-line player](MANUAL.md#cli). [Manual build options](MANUAL.md#manual-builds)

## Feedback and support

[Report a bug](https://github.com/deemoun/yarixamp/issues/new?template=bug_report.md) with the version from About, your OS and steps to reproduce it. Remove private paths and credentials. [Report security issues privately](SECURITY.md).

[Suggest a feature](https://github.com/deemoun/yarixamp/issues/new?template=feature_request.md) · [Contribute](CONTRIBUTING.md) · [Roadmap](ROADMAP.md) · [♥ Support YarixAmp](https://yarygintech.com/support-work/)

## Credits and license

YarixAmp is an independent fork of [MacAmp](https://github.com/alexrel/macamp) by AlexReL.

© 2026 [Dmitry Yarygin](https://github.com/deemoun) for YarixAmp contributions. Original MacAmp code © 2026 AlexReL. Both are covered by the [MIT License](LICENSE). Third-party artwork and components have [separate terms](DISTRIBUTION.md).

Windows and Linux builds use [FFmpeg](https://ffmpeg.org/) under LGPL 2.1 or later. See the matching sources archive in the release and the [rebuild instructions](DISTRIBUTION.md#windows-and-linux-video).
