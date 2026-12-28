# YarixAmp {{VERSION}}

Listen to surround recordings on stereo headphones, edit an entire album’s tags in one pass and stretch the playlist to fill your screen. YarixAmp keeps using your existing desktop profile.

## Highlights since 1.0.3

- **Updates.** Desktop notifications require a download for your OS and architecture.
- **Windows setup.** The per-user MSI carries over your registered file types from Inno Setup and earlier MSI releases.
- **Stereo downmix.** Center and surround channels now reach your stereo speakers on 5.1 and 7.1 recordings. Adjust the low-frequency effects channel under **Settings → Audio → LFE mix**.
- **Direct audio.** Match the output rate to the track or request bit-perfect stereo on compatible devices. Windows also supports WASAPI Exclusive and installed ASIO drivers. [Output requirements]({{REPO}}/blob/v{{VERSION}}/MANUAL.md#audio-settings)
- **Batch tag editing.** Select several tracks in the playlist or library, press **F2**, check only the fields to change and confirm.
- **Readable playlists.** Resize the playlist beyond its old limits. Choose separate fonts and sizes for the playlist, library and track title in **Settings → Display**.
- **Windows and Linux.** Windows groups the player panels under one taskbar entry. Linux adds launcher and file association controls and improves track switching on Wayland.
- **Podcasts.** Open **Settings → Podcasts** to subscribe, browse cached episodes, track played episodes and manage downloads. Continue listening online or offline from the same position. Feeds refresh only on request.
- **Radio.** The player buffers through network stalls and retries temporary connection failures. Search saved stations offline. On Windows and Linux, custom station lists appear as soon as the import finishes.
- **Mac audio export.** Disk Writer and CD ripping disable MP3 and Ogg when the required offline encoder is unavailable.
- **Plug-ins.** Open **Plug-ins** and choose **Install…** to install a trusted local `.yarixplugin` folder. [Supported platforms and SDK]({{REPO}}/blob/v{{VERSION}}/plugins/QUICKSTART.md)

**Before enabling bit-perfect playback**, turn down your DAC or amplifier. This mode requires full player volume and bypasses EQ, effects and downmix. Keep the default output mode for crossfade and gapless playback.

## Downloads

| Platform | Download |
|---|---|
| macOS 14+ · Apple Silicon | [DMG]({{ASSET}}-macOS-arm64.dmg) |
| macOS 14+ · Apple Silicon | [ZIP]({{ASSET}}-macOS-arm64.zip) |
| macOS 14+ · Intel | [DMG]({{ASSET}}-macOS-x86_64.dmg) · [ZIP]({{ASSET}}-macOS-x86_64.zip) |
| Windows x64 | [MSI installer]({{ASSET}}-Windows-x86_64.msi) |
| Windows x64 | [Standalone EXE]({{ASSET}}-Windows-x86_64.exe) · [Notices]({{ASSET}}-Windows-x86_64.notices.txt) |
| Linux x86-64 | [AppImage]({{ASSET}}-Linux-x86_64.AppImage) |
| Linux ARM64 | [AppImage]({{ASSET}}-Linux-aarch64.AppImage) |

[SHA-256 checksums]({{REPO}}/releases/download/v{{VERSION}}/SHA256SUMS)

## Install or update

1. Download the file for your system and compare its SHA-256 with **SHA256SUMS**. [Verification commands]({{REPO}}/blob/v{{VERSION}}/MANUAL.md#install-a-desktop-release)
2. Upgrading from 1.0.3? Quit the player and back up your [whole profile]({{REPO}}/blob/v{{VERSION}}/MANUAL.md#desktop-settings-and-sessions). Keep the portable marker and data folder together if you use portable mode.

- **macOS** — Open the DMG and drag YarixAmp to Applications.
- **Windows** — Quit YarixAmp and open the MSI first. If the wizard detects Inno Setup, keep it open while you confirm removal in Windows Settings. Return to the wizard, select **Check again** and review your formats. Your profile stays in place. For standalone use, keep the EXE and notices together.
- **Linux** — Mark the AppImage executable and open it on Ubuntu 24.04 or a compatible desktop.

The Mac app is ad hoc signed without notarization. Windows binaries are unsigned. Your OS may show a warning.

## Compatibility and privacy

- This release contains desktop builds only. The [Android project]({{REPO}}/blob/v{{VERSION}}/android/README.md) uses temporary test signatures.
- AAC, H.264 and HEVC depend on installed system decoders. YarixAmp does not fetch codecs automatically.
- Local playback and manual plug-in installation work offline. Update checks are opt-in. No account or telemetry.

## Screenshots and links

<img src="{{REPO}}/raw/refs/tags/v{{VERSION}}/guide/images/afterglow.png" width="310" alt="Afterglow player, equalizer and resizable playlist">
<img src="{{REPO}}/raw/refs/tags/v{{VERSION}}/guide/images/desktop-audio.png" width="450" alt="Audio settings with output modes, crossfade and LFE mix">

[Full changelog]({{REPO}}/blob/v{{VERSION}}/CHANGELOG.md) · [Manual]({{REPO}}/blob/v{{VERSION}}/MANUAL.md) · [Report a bug]({{REPO}}/issues/new?template=bug_report.md) · [Support development](https://yarygintech.com/support-work/)

YarixAmp is an independent MIT-licensed fork of [MacAmp](https://github.com/alexrel/macamp), maintained by [Dmitry Yarygin](https://github.com/deemoun). Windows and Linux packages include a restricted FFmpeg build under LGPL 2.1 or later.

[Matching sources and relinking instructions]({{ASSET}}-sources.tar.gz) · [Distribution notes]({{REPO}}/blob/v{{VERSION}}/DISTRIBUTION.md)
