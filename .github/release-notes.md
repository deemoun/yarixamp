# YarixAmp {{VERSION}}

**Classic Winamp spirit. Modern Rust. Now on three platforms.**

YarixAmp brings the familiar experience of a classic desktop music player to macOS, Windows and Linux, with a shared Rust playback engine, customizable skins and offline-first operation.

No telemetry. No accounts. No subscription.

## What's new

### 🖥️ Cross-platform desktop

- Native desktop builds for macOS, Windows and Linux.
- Improved window docking and multi-monitor support.
- Better handling of fractional scaling and different display densities.
- Native Wayland support with a unified player window.
- Single-instance file opening from Windows Explorer and Linux file managers.
- System tray controls on Windows and supported Linux desktops.
- Media key integration through Windows SMTC and Linux MPRIS.

### 🎵 Audio and playback

- Expanded audio format support across all three platforms.
- Gapless playback, configurable crossfade and a ten-band equalizer.
- Personal EQ presets and automatic genre-based selection.
- Internet radio and HLS streaming.
- AAC playback through available system decoders.
- Configurable audio output devices and playback settings.

### 🎬 Video playback

- Skinned video windows on Windows and Linux.
- Audio track selection, subtitles, seeking and fullscreen playback.
- Support for compatible MKV, AVI, WebM, MP4 and MOV files.
- System-provided H.264 and HEVC decoding where available.

Codec availability depends on your operating system and installed components. YarixAmp never automatically downloads codecs.

### 🎨 Skins and customization

- Original Afterglow skin included by default.
- Classic WSZ and MSZ skin support.
- Static artwork compatibility with modern WAL skins.
- Integrated Skin Museum with search, previews and one-click installation.
- Optional Classic 2.91 download.
- Separate player and interface scaling.

### 📦 Installation improvements

- New Windows installer with optional file associations.
- Change registered file types directly from the player settings.
- Linux AppImages for both x86-64 and ARM64.
- Redesigned macOS installer with an Afterglow-inspired background.
- Consistent version information across the application and installers.

## Downloads

| Platform | Download |
|---|---|
| macOS 14+ · Apple Silicon | [DMG]({{ASSET}}-macOS-arm64.dmg) |
| macOS 14+ · Apple Silicon | [ZIP]({{ASSET}}-macOS-arm64.zip) |
| macOS 14+ · Intel | [DMG]({{ASSET}}-macOS-x86_64.dmg) · [ZIP]({{ASSET}}-macOS-x86_64.zip) |
| Windows x64 | [Installer]({{ASSET}}-Windows-x86_64-Setup.exe) |
| Windows x64 | [Standalone EXE]({{ASSET}}-Windows-x86_64.exe) · [Notices]({{ASSET}}-Windows-x86_64.notices.txt) |
| Linux x86-64 | [AppImage]({{ASSET}}-Linux-x86_64.AppImage) |
| Linux ARM64 | [AppImage]({{ASSET}}-Linux-aarch64.AppImage) |

[SHA-256 checksums]({{REPO}}/releases/download/v{{VERSION}}/SHA256SUMS)

## Installation

**macOS** — Open the DMG and drag YarixAmp into Applications. Requires macOS 14 Sonoma or later.

**Windows** — Run the installer and select the file formats you want to associate with YarixAmp. A standalone executable is also available.

**Linux** — Download the AppImage for your architecture, mark it as executable and launch it. Builds target Ubuntu 24.04 or compatible systems.

The macOS application is ad hoc signed and not notarized. Windows binaries are unsigned. Your operating system may display a security warning.

## Privacy

YarixAmp works offline by default.

- No telemetry or analytics.
- No mandatory online services.
- Optional automatic update checks.
- Online skin browsing and radio connections initiated by the user.
- Local storage for settings, playlists and your music library.

## Known limitations

- Some advanced visualizers and external plug-ins remain exclusive to macOS.
- System codec availability varies across platforms.
- Modern WAL skins currently support static artwork without MAKI scripting.
- Linux system tray availability depends on the desktop environment.

## Open source

YarixAmp is an independent MIT-licensed fork of [MacAmp](https://github.com/alexrel/macamp), maintained by [Dmitry Yarygin](https://github.com/deemoun).

Windows and Linux packages include a restricted FFmpeg build under LGPL 2.1 or later.

[Matching sources and relinking instructions]({{ASSET}}-sources.tar.gz) · [Third-party notices]({{REPO}}/blob/v{{VERSION}}/DISTRIBUTION.md)

## Feedback and support

Found a bug? Have an idea for a new feature? I'd love to hear from you.

- [Report a bug]({{REPO}}/issues/new?template=bug_report.md)
- [Suggest a feature]({{REPO}}/issues/new?template=feature_request.md)
- [Read the manual]({{REPO}}/blob/v{{VERSION}}/MANUAL.md)
- [Support development ❤️](https://yarygintech.com/support-work/)

If you enjoy YarixAmp, consider giving the project a star on GitHub.

**Enjoy your music!**
