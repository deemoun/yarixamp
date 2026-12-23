<img align="right" src="assets/macos/AppIcon.appiconset/icon_128x128@1x.png" width="84" alt="YarixAmp icon">

# YarixAmp

A Winamp-style music player written in Rust. Drop in your music, build a playlist and tune the sound with a ten-band equalizer. Local playback works offline, with no telemetry. Automatic update checks are off by default.

**macOS** · 1.0.0 release candidate &nbsp; **Linux and Windows** · desktop previews

[Get started](#get-started) · [Manual](MANUAL.md) · [Plug-ins](guide/README.md) · [What's new](CHANGELOG.md) · [♥ Support YarixAmp](https://yarygintech.com/support-work/)

<p align="center">
  <img src="guide/images/afterglow.png" width="412" alt="Afterglow player, equalizer and playlist with cyan meters and pink accents">
</p>

**Afterglow is the default.** It works offline and comes with every build. [Get the standalone skin](resources/Afterglow.wsz)

Explore more skins from **Skins → Skin Museum**. It opens offline. Choose **Classic online** or **WAL online** to browse, click a preview to enlarge it, then choose **Install & apply**. Find saved skins under **Installed**.

Prefer Classic? Right-click the player and choose **Skins → Get Classic (Museum)**. YarixAmp downloads [Classic 2.91](https://skins.webamp.org/skin/2f245e741b6bd4e1a122a28489f0c7b7) once, verifies it and applies it. After that, press **0** for Classic or **9** for Afterglow, even offline. Press **K** to open your own WSZ, MSZ or WAL. [Modern skin compatibility](MANUAL.md#choose-a-skin) adapts artwork to the player’s layout.

## Get started

### From a packaged build

Choose a [published release](https://github.com/deemoun/yarixamp/releases) when available, or unzip your platform artifact from a successful [manual build](https://github.com/deemoun/yarixamp/actions/workflows/rust.yml).

| Platform | Desktop download |
| --- | --- |
| macOS Apple Silicon | Extract the arm64 ZIP and open `YarixAmp Desktop.app` · [Install or update](MANUAL.md#install-update-or-remove-yarixamp-on-macos) |
| Linux x86-64 or ARM64 | Choose the `x86_64` or `aarch64` AppImage, mark it executable and open it · [Linux instructions](MANUAL.md#build-the-linux-and-windows-desktop) |
| Windows x64 | Open the standalone `Windows-x86_64.exe`. No installer is needed. |

The builds are for testing. The Mac app is ad hoc signed. See the [release checks](MANUAL.md#macos-release-candidate) for details.

### From source

Install stable Rust and the [build tools for your platform](MANUAL.md#build-and-run). Run the command from the repository folder. The launcher builds the current checkout and opens the player.

| macOS | Linux | Windows |
| --- | --- | --- |
| `./run.sh` | `./run.sh --gui` | `run.bat --gui` |

On Linux and Windows, leaving out `--gui` starts the [command-line player](MANUAL.md#cli). To build all three platforms on GitHub, choose **Actions → YarixAmp → Run workflow**. [Manual build options](MANUAL.md#manual-builds)

## Play your music

Drag files onto the player or press **O** to open a new queue. Drag the top bar to move the three windows together. Right-click for the full menu.

| To do this | Press |
| --- | --- |
| Play or pause | **Space** |
| Previous or next track | **Z** / **B** |
| Seek or change volume | **←** **→** / **↑** **↓** |
| Show the equalizer or playlist | **E** / **P** |
| Shuffle or repeat | **S** / **R** |
| Change the player size | **D** |

### Find a track

Press **M**, choose **Add folder**, then type an artist, album or song title. Choose **Play** to listen now or **Enqueue** to add your selection to the playlist. Save searches you use often as [smart views](MANUAL.md#media-library).

![Media library with a saved year filter, demo tracks and playback controls](guide/images/desktop-library-1x.png)

## Explore more

Choose **Settings → General → Player skin** to switch skins, or **Browse skins** to open the Museum.

On first launch, choose **Keep offline** or **Check weekly**. Change the schedule in **Settings → General → Automatic update checks**. To check for a new stable version manually, right-click the player and choose
**Windows → Check for Updates**. On macOS you can also use the **YarixAmp** menu.
If an update is available, you can open [GitHub Releases](https://github.com/deemoun/yarixamp/releases) to download it.

- [Edit playlists](MANUAL.md#playlist-editor), [save EQ presets](MANUAL.md#equalizer-presets) and [set up crossfade](MANUAL.md#audio-settings).
- [Keep your settings on a portable drive](MANUAL.md#desktop-settings-and-sessions).
- On macOS, try [internet radio](MANUAL.md#internet-radio-on-macos), [video](MANUAL.md#local-video-on-macos), [visualizers](MANUAL.md#visualizers-on-macos) and [plug-ins](MANUAL.md#plug-ins-on-macos). [Network access](NETWORK.md) starts off.

## Contributing

See [how to contribute](CONTRIBUTING.md) for local checks, artwork sources and bug reports. Please [report security issues privately](SECURITY.md).

## Credits and license

[YarixAmp](https://github.com/deemoun/yarixamp) is an independent fork of [MacAmp](https://github.com/alexrel/macamp) by AlexReL.

© 2026 [Dmitry Yarygin](https://github.com/deemoun) for YarixAmp contributions. Original MacAmp code © 2026 AlexReL. Both are covered by the [MIT License](LICENSE). Third-party artwork and components have separate terms. See the [distribution audit](DISTRIBUTION.md) and [roadmap](ROADMAP.md).
