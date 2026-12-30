# YarixAmp {{VERSION}}

YarixAmp {{VERSION}} brings a new Windows installer, a dedicated Winamp Modern layout and offline podcast listening. Your existing desktop profile carries over.

## Highlights since 1.0.5

- **Android.** Browse albums, manage the queue and open visualizations from Now Playing. This release also improves FLAC playback and supports more WAL skins.
- **Windows setup.** The per-user MSI remembers your file types while you remove an older Inno Setup installation. You can also download the standalone player.
- **Winamp Modern and other WAL skins.** Install Winamp Modern from the Skin Museum to use its original player layout, CONFIG drawer, color themes and resizable playlist. More WAL skins now show their own backgrounds, buttons and sliders.
- **Settings and menus.** Settings uses your skin’s colors for sliders, fields and checkboxes. Larger menus follow your display scaling, and the Settings sidebar shows keyboard shortcuts.
- **Podcasts.** Subscribe in **Settings → Podcasts**, import or export OPML, and queue episodes for offline listening. Switch from streaming to a download without losing your place. YarixAmp remembers playback speed for each feed.
- **Radio and playback.** Streams recover from temporary connection failures. Skip back 15 seconds or forward 30 seconds in buffered radio and podcasts. Use **Options → Sleep timer** to stop playback after 15, 30, 45 or 60 minutes.
- **Linux.** A D-Bus fix improves the reliability of media controls and the system tray.
- **Update checks.** Manual and scheduled checks follow the [project’s release policy]({{REPO}}/blob/v{{VERSION}}/DISTRIBUTION.md#desktop-update-policy) so a withdrawn version can be skipped. Notifications require a matching download for your operating system and processor. Confirm to open the recommended release on GitHub.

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
| Android 9+ · ARM64 and x86-64 | [Signed APK]({{ASSET}}-android-release.apk) |

[SHA-256 checksums]({{REPO}}/releases/download/v{{VERSION}}/SHA256SUMS)

## Install or update

1. Download the file for your system and compare its SHA-256 with **SHA256SUMS**. [Verification commands]({{REPO}}/blob/v{{VERSION}}/MANUAL.md#install-a-desktop-release)
2. Upgrading a desktop installation? Quit the player and back up your [whole profile]({{REPO}}/blob/v{{VERSION}}/MANUAL.md#desktop-settings-and-sessions). Keep the portable marker and data folder together if you use portable mode.

- **macOS** — Open the DMG and drag YarixAmp to Applications.
- **Windows** — Quit YarixAmp and open the MSI first. If the wizard detects Inno Setup, keep it open while you confirm removal in Windows Settings. Return to the wizard, select **Check again** and review your formats. Your profile stays in place. For standalone use, keep the EXE and notices together.
- **Linux** — Mark the AppImage executable and open it on Ubuntu 24.04 or a compatible desktop.
- **Android** — Open the signed APK to install. Android cannot update a debug or trial build signed with a different key. Uninstalling clears private playlists and settings. [Android guide]({{REPO}}/blob/v{{VERSION}}/android/README.md)

The Mac app is ad hoc signed without notarization. Windows binaries are unsigned. Your OS may show a warning.

## Compatibility and privacy

- AAC, H.264 and HEVC depend on installed system decoders. YarixAmp does not fetch codecs automatically.
- Local playback and manual plug-in installation work offline. Update checks are opt-in. No account or telemetry.

## Screenshots and links

<img src="{{REPO}}/raw/refs/tags/v{{VERSION}}/guide/images/afterglow.png" width="310" alt="Afterglow player, equalizer and resizable playlist">
<img src="{{REPO}}/raw/refs/tags/v{{VERSION}}/guide/images/desktop-audio.png" width="450" alt="Audio settings with output modes, crossfade and LFE mix">

[Full changelog]({{REPO}}/blob/v{{VERSION}}/CHANGELOG.md) · [Manual]({{REPO}}/blob/v{{VERSION}}/MANUAL.md) · [Report a bug]({{REPO}}/issues/new?template=bug_report.md) · [Support development](https://yarygintech.com/support-work/)

YarixAmp is an independent MIT-licensed fork of [MacAmp](https://github.com/alexrel/macamp), maintained by [Dmitry Yarygin](https://github.com/deemoun). Windows and Linux packages include a restricted FFmpeg build under LGPL 2.1 or later.

[Matching sources and relinking instructions]({{ASSET}}-sources.tar.gz) · [Distribution notes]({{REPO}}/blob/v{{VERSION}}/DISTRIBUTION.md)
