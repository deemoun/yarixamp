# YarixAmp manual

[Overview and screenshots](README.md) · [Installation](#install-a-desktop-release) · [Build and run](#build-and-run) ·
[Playlists](#playlist-editor) · [Media library](#media-library) ·
[Audio settings](#audio-settings) · [Profiles](#desktop-settings-and-sessions) ·
[CLI](#cli) · [Manual builds](#manual-builds)

## Install a desktop release

Open [GitHub Releases](https://github.com/deemoun/yarixamp/releases/latest) and expand **Assets**. The examples below use 1.0.6. Match the filename and version to the release you downloaded. The source archives are for developers.

### Verify your download

Download **SHA256SUMS** from the same release. Open a terminal or PowerShell in the download folder and run the command for your file. Compare the full result with the line for that exact filename. Discard the download if they differ.

| Platform | Command |
| --- | --- |
| macOS · Apple Silicon | `shasum -a 256 YarixAmp-1.0.6-macOS-arm64.dmg` |
| Windows · x64 | `Get-FileHash -Algorithm SHA256 .\YarixAmp-1.0.6-Windows-x86_64.msi` |
| Linux · x86-64 | `sha256sum YarixAmp-1.0.6-Linux-x86_64.AppImage` |
| Linux · ARM64 | `sha256sum YarixAmp-1.0.6-Linux-aarch64.AppImage` |
| Android · ARM64 and x86-64 | `sha256sum YarixAmp-1.0.6-android-release.apk` |

The macOS app is ad hoc signed without notarization. Windows binaries are unsigned. You may see an operating system warning.

### Install or upgrade from 1.0.3

Quit YarixAmp before updating. Copy the [entire profile folder](#desktop-settings-and-sessions) to a backup location. A settings export omits the session, library and bookmarks. For portable installations, keep the marker and data folder beside the application. After restarting, check your playlist and settings before removing the backup.

- **macOS 14 or later** — Choose `arm64` for Apple Silicon or `x86_64` for Intel when offered. Open the DMG, drag **YarixAmp.app** into **Applications**, eject the disk image and launch from Applications. [Mac updates and removal](#install-update-or-remove-yarixamp-on-macos)
- **Windows x64** — Run the MSI for your account. File associations are optional. Choose the formats you want and confirm defaults in Windows Settings. For standalone use keep the EXE and its matching notices together. [Windows installer and file types](#build-the-linux-and-windows-desktop)
- **Linux** — Use `uname -m` to identify your architecture. Save the matching AppImage in a permanent directory on Ubuntu 24.04 or a compatible system. From that directory run the commands below. If the filename or location changes, refresh the [application launcher](#linux-launcher-and-icon).

```sh
chmod +x "YarixAmp-1.0.6-Linux-$(uname -m).AppImage"
"./YarixAmp-1.0.6-Linux-$(uname -m).AppImage"
```

If FUSE is unavailable, append `--appimage-extract-and-run` to the second command. For Android, see the [debug and production APK instructions](android/README.md#manual-apk-build). Only production builds use a persistent signing key.

## Build and run

Install stable Rust with Cargo. Each launcher builds the current checkout in
release mode, including local edits. It never pulls changes from Git.

| Platform | Command | Requirements |
| --- | --- | --- |
| macOS desktop (default) | `./run.sh song.flac` | Xcode, CMake 3.21+ and macOS 14 Sonoma or later |
| Linux desktop | `./run.sh --gui song.flac` | Linux CLI dependencies, X11 or Wayland, libxkbcommon and DejaVu Sans |
| Windows desktop | `run.bat --gui "C:\Music\song.mp3"` | Same build tools as the Windows CLI |
| Linux CLI | `./run.sh music.m3u` | ALSA and GStreamer development files and pkg-config (`sudo apt install libasound2-dev libgstreamer-plugins-base1.0-dev pkg-config` on Debian or Ubuntu) |
| Windows CLI | `run.bat "C:\Music\song.mp3"` | MSVC Rust toolchain and Visual Studio C++ Build Tools |
| macOS CLI | `./run.sh --cli song.flac` | Apple command line developer tools |

For packaged builds see the [platform downloads](README.md#from-a-packaged-build).
All desktop builds include Afterglow. On macOS open `build/YarixAmp.app` after building.

### Choose a skin

Use **Settings → General → Player skin** to choose Afterglow, an installed
skin or **Open skin file...**. Select **Browse skins** to open the Museum.
You can also open **Skins → Skin Museum** from the player menu or **File → Skins → Skin Museum**
on macOS. It starts on **Installed** every time. This view reads Afterglow
and local WSZ, MSZ or WAL files from the profile's `Skins` folder.

1. Type a name and press **Enter** to filter the current view.
   Click **×** to clear the field and keep typing. Clearing sends no request.
2. Choose **Classic online** to send a search to the Museum or **WAL online**
   to download the modern index and search filenames locally.
   Leave the field empty to browse. **Next** and **Previous** change pages.
3. Click a thumbnail to enlarge it. Click again or press **Esc** to return.
4. Choose **Install & apply** to save a skin and switch to it.
   **Apply** reuses a local copy. Choose **Installed** to return offline.

To remove a download, open **Installed** and click **Delete** on its card
or press **Delete** or **Backspace** while the card has focus. Check the
file path before confirming. macOS moves the archive to Trash. Other platforms
delete it permanently. Removing the active skin switches to Afterglow.
The built-in skin and files outside the profile's Skins folder are protected.

Use **Tab** or **Shift+Tab** to move between controls, **Space** to preview
a focused skin and **Enter** to activate it. Use **Command+A** or **Ctrl+A**
to replace the search. **Esc** closes the browser from the grid.
The classic catalog uses the Museum's content filter. WAL uploads can be
unrated. Each WAL page downloads up to six archives (8 MiB each) into memory
to show how they will look in YarixAmp. Installation saves the previewed copy.

**Other WAL skins** use the standard layout. YarixAmp maps supported Wasabi
background layers, transport buttons, shuffle, repeat, EQ and playlist toggles,
slider handles and colors onto the standard player, equalizer and playlist.
Bitmap files can be relative to the skin root or to an included XML file.
Missing controls use matching native fallbacks. Freeform layouts, MAKI scripts,
animations and external engines are unsupported. A skin with no usable
artwork cannot be applied. You can also open a local WAL with **K** offline.

Afterglow is built in and selected by default. Press **9** to return to it.
For [Classic 2.91](https://skins.webamp.org/skin/2f245e741b6bd4e1a122a28489f0c7b7),
right-click the player and choose **Skins → Get Classic (Museum)**. On macOS
use **File → Skins → Get Classic from Skin Museum**. This downloads, verifies
and applies the skin without enabling streaming or other online features.

The player saves Classic in `Skins/Classic.wsz` inside the [desktop profile](#desktop-settings-and-sessions).
Press **0** to switch to the installed copy offline. The player remembers
your selection. If the file is missing at startup, Afterglow takes over
without a download. To uninstall Classic, switch to Afterglow and remove
that file. A failed download leaves the current skin in place.

Choose **Skins → Get Winamp Modern** or **Settings → General → Player skin →
Get Winamp Modern online...** for the Museum WAL. The first selection
downloads and checks the archive. Subsequent selections use the installed
copy. Remove it under **Skin Museum → Installed**.

**Winamp Modern** uses a dedicated desktop layout. Click **PL** for the
resizable playlist or **ML** for the media library. Use the arrow beside
the display to expand the visualization. Open **CONFIG** beside the volume
control for **Equalizer**, **Options** and **Color Themes**. The player
remembers your color choice. You can also press **K** to open the original
WAL offline. Controls and menus use YarixAmp commands. Colors can differ
from Winamp 5 and the player does not execute MAKI scripts.

Right-click the player and choose **Windows → About YarixAmp** for credits
and the project link. On macOS you can also use the application menu.

The support invitation appears once per profile. Choose **Don't ask again**
or press **Escape** to dismiss it. Both the invitation and About follow the
current skin. Use **Tab** and **Enter** to activate a button. **GitHub** in
About opens the project. **Support YarixAmp** opens the donation page.

Drop local files onto the window
or press **O** to replace the queue. **Space** toggles playback, **Z/B** skip
tracks, the arrow keys seek and adjust volume, **S** toggles shuffle,
**R** cycles repeat modes, **E/P** show the equalizer or playlist, and **D** cycles through 1x to 4x.
Click **Repeat** or press **R** once to repeat the playlist, twice to loop the
current track (marked **1**) and a third time to turn repeat off. Previous and
Next still change tracks. Manual advance stops playback at the track boundary.

Drag the seek bar to hear the music as you move. Release to land on the
selected time. Dragging while paused keeps playback paused.
Hover over controls for help, including EQ frequencies and playlist actions.
Toggle **Player tooltips** in **Settings → Playback** on Windows and Linux
or **Settings → Interface** on macOS.
Click the clock to show remaining time. **Q** quits.

On macOS, swipe vertically on the trackpad to scroll the playlist, library
or library sidebar. The lists follow the gesture and its momentum.

On macOS, click any player panel to bring the group to the front.
Drag the player's title bar to move the player, equalizer and playlist
together, even with gaps between them. Drag the equalizer or playlist by
its own title bar to move it independently. Resize the playlist from
its lower-right corner. The playlist remembers its size and can extend to
the bottom of the screen. On Windows, the playlist and equalizer share
the main taskbar entry. Right-click for the menu, **W** to fold the active
window, **A** to toggle always on top and **1–4** to select a scale.
Choose **Settings → General → Player size** or press **D** to cycle through
1×, 1.25×, 1.5×, 1.75×, 2×, 2.5×, 3× and 4×.
New profiles start at **1.5×**. Existing profiles keep their saved scale.
About, support and update prompts follow the player size.
**Settings → General → Interface scale** separately sets the size of
Settings, Media Library, Skin Museum and themed macOS panels. Choose
90%, 100%, **110%** (default), 125% or 150%. Windows fit the available
screen space. Resize or maximize Settings and the Skin
Museum to enlarge their contents. The layout stays centered. A larger
library window shows more rows and wider columns.

Press **K** to choose a local WSZ, MSZ or WAL skin, drop one on any window or
pass it alongside audio files, e.g. `./run.sh --gui my-skin.msz song.flac`.
The Mac player reads shaped
window regions and static or animated skin cursors. Afterglow keeps the
system arrow. Windows retain their logical size when the display scale changes. If a monitor disappears,
the player tries to bring unreachable title bars back onto a visible screen.

YarixAmp remembers window positions and sizes on clean exit, even when
playlist restoration is off. Reopening Settings, the library or the Skin
Museum restores the previous size and position. The player keeps docked
panels together when the display scale changes. On Windows and X11, drag the main title bar
to move the whole group. Drag the equalizer or playlist separately to
detach it. On native Wayland the three panels share a single window.
Drag a panel title bar to move the stack. Panels can still be hidden
or rolled up individually. To use separate panels with XWayland, quit
the player and run it with `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET ./run.sh --gui`
in a session with XWayland available. On macOS, **Resize to video dimensions** can override
the remembered video size when a new movie starts.

On macOS `./run.sh` and `make run` start the Rust player. `--gui` remains an alias.
Builds target the current Mac architecture. For a universal bundle, use
`./scripts/build_desktop.sh --universal` with both Darwin Rust targets installed.
See the [macOS performance comparison](PERFORMANCE.md) for measurements and reproduction steps.

### WebAssembly EQ

This experiment is disabled in standard builds. See the [SDK quickstart](plugins/QUICKSTART.md)
for build options. On macOS open **YarixAmp → Plug-ins**, select
**WebAssembly EQ (experimental)**, choose an action and click **Run**.
On Windows and Linux use **Settings → Plug-ins → WASM EQ**. On Android
open **Settings → Plug-ins**. Preview **Warmth** to lift the bass and
soften the highest bands. Each run starts from your current EQ, so repeated applications
add up. Cancel leaves your sound unchanged.

Import a local `.wasm` file to preview its preamp and ten bands. Confirm to
enable EQ and keep a private copy, replacing the previous import. Run it again
manually or remove the copy. Removal keeps the current EQ and the original
file. Installed modules never run on startup. See the [EQ interface](plugins/SDK.md#webassembly-eq-v1)
to build a module.

### Desktop plug-in catalog

By default, plug-in installation is manual. Open **YarixAmp → Plug-ins**
on macOS or **Settings → Plug-ins** on Windows and Linux. Click **Install…**
and select an unpacked `.yarixplugin` folder. macOS also accepts `.macampplugin`.

To test the optional catalog, quit the player and start it with
`./run.sh --plugin-catalog` or `run.bat --gui --plugin-catalog`.
The flag applies only to this launch. Restart normally to hide the catalog.

![Afterglow plug-in catalog on macOS with network permission labels](guide/images/desktop-catalog.png)

In Settings, press **F3** or select **Plug-in catalog**. Type a name,
description or package ID. Use the arrow keys or scroll to see details.
Browsing is offline. The catalog shows 18 macOS tools plus two SDK examples
on macOS. Linux x64, Linux ARM64 and Windows x64 offer the two examples.

- **From ZIP folder…** (Enter) selects the directory containing the original
  release ZIPs. Use **Install local ZIP** for another item in that folder.
  Closing Settings forgets the folder. Missing files never trigger a download.
- **Get from GitHub…** requests only the selected archive. It requires the
  matching plug-in release to be published separately from the player.
  If GitHub returns 404, use the matching ZIP folder if available or wait
  for that release. ZIPs from another release may fail checksum verification.

Stay on the catalog page until the installation prompt appears. Leaving
the page discards the result even if the download finishes later.
The player checks the archive and installs
a private copy only after confirmation. Open **Plug-ins** to configure,
start or remove it. Network access requires separate approval on macOS.
For a custom build, use the local manager with the unpacked package.

### Offline plug-ins on Windows and Linux

Open **Settings → Plug-ins** (F11 in Settings). Select **Install…**, pick
a trusted local `.yarixplugin` folder and confirm. Installation copies only
the manifest and the native executable into your profile. No tool starts
automatically. Choose an installed tool from the list.

- Check **Share track details and player state** to allow metadata, position,
  playback state and volume. **Allow playback controls** separately enables
  transport, volume and balance commands. Both are off initially.
- Select **Start**. **Stop** revokes both grants and clears private fields.
  To change permissions while running, confirm the stop and set them again.
- Change options in the skin controls. Press Enter to save typed values or
  Escape to cancel. Ordinary settings persist. Secrets and QR values stay
  in memory. Buttons require a running tool.
- **Remove…** stops the tool and deletes its installed copy and settings
  after confirmation. Keep the original folder if you plan to reinstall.

The command-line shortcut grants both playback permissions for one session.
Quit the player first. Start the desktop with one trusted local
`.yarixplugin` directory for this session. From a source checkout, use
`./run.sh --gui --plugin "/path/Example.yarixplugin"` on Linux or
`run.bat --gui --plugin "C:\Music\Example.yarixplugin"` on Windows.
For packaged builds, pass `--plugin` and the directory directly to the
AppImage or EXE. Omit the option on the next start to run without the tool.

This supports general API 1 tools built for the current system. The tool
can read display metadata and control playback. Network access stays off.
Linux requires `/usr/bin/bwrap` with user namespaces and `--disable-userns`
support. Windows requires AppContainer and job support. The player stays
usable if the tool fails. A macOS binary cannot run on Windows or Linux.
See the [SDK](plugins/SDK.md#offline-tools-on-windows-and-linux) for layouts and tests.

### Plug-ins on macOS

Open **YarixAmp → Plug-ins…** and choose **Install…**, or drop a local
`.yarixplugin` or `.macampplugin` onto the player. Review the package and select **Enable**.
Existing installations keep working. A matching plug-in ID prompts for
replacement even if the package name or format has changed.
New and replacement copies start disabled. Replacement resets the package
settings. Removal only deletes the managed copy and its settings.

Try Sleep Timer by selecting **Timer → Configure…** after enabling it.
The macOS desktop runs one external DSP effect at a time. Select a setting
and click **Configure…**. Use **Show** to reopen the lyrics window.
The **Plug-ins** menu lists windows and library sources. Drag a plug-in
window near a player, playlist or equalizer edge and release to dock it.
Drag it away to detach it. The desktop remembers placement and visibility. Right-click a
playlist row and choose **Plug-in Actions…** to act on the selection.
Enabled library sources also appear below local views in **Media Library**.
Open a folder, search, select tracks and choose **Play** or **Enqueue**.
Grant network access before queuing network audio. Changing that grant
restarts the tool and disconnects its current library.
Enable an AVS or MilkDrop pack and reopen Studio to refresh the preset list.

Passwords stay in memory unless you select **Remember in macOS Keychain**.
Clear a saved field and apply to forget it. Remote codes stay in memory. QR links also
appear as selectable text. FFmpeg changes apply to new conversions.

| Package | What to try |
| --- | --- |
| Modules and Chiptune | Open a module or soundtrack. Multi-song files expand into separate playlist entries. Rendering finishes before playback. |
| FFmpeg | Play TTA and WavPack using a temporary FLAC. |
| Enhancer | Change stereo width or bass while playing. Allow about 100 ms for processing. |
| ReplayGain | Select Track or Album mode. Untagged audio can be measured in the background. |
| Lyrics | Read embedded text or a matching local LRC. Click a timed line to seek. |
| Notifications | Show title and artist after a second of uninterrupted playback. |
| Listening Stats | Review local play counts, album covers and listening time. |
| Finder Tags | Inspect tags on selected readable files. The helper cannot write tags in read-only Music folders. |
| Auto-Tag | Look up metadata after a network grant. Apply opens desktop confirmation for up to ten files. |
| Radio Recorder | Record a direct public stream after a network grant. Use a writable location within the helper container. |
| Signal Processing Studio | Try the seven bundled effects or open a local SPS preset. |
| Plex and Jellyfin | Grant network access and sign in to browse a server. Disconnect to remove its stored login. |
| Discord and SHOUTcast Source | Use the session network grant to publish playback information or stream audio. |
| Remote | Allow network access once and use the QR link on a trusted network. |

Build [Remote](guide/plugins/remote.md) with `plugins/gen_remote/build.sh`.
Reinstall the latest Remote and ReplayGain packages to receive all pages of
large playlists. Replacement resets the package settings.
Build Sleep Timer with `plugins/gen_sleep/build.sh` and Library Example with
`plugins/gen_library_example/build.sh` (output in `plugins/gen_library_example/build/`).
Build additional Rust examples individually with `plugins/dsp_enhancer/build.sh`,
`plugins/gen_replaygain/build.sh`, `plugins/gen_lyrics/build.sh` and
`plugins/gen_notify/build.sh`. Packages appear in `build/plugins/`.
Use `YARIXAMP_PLUGIN_UNIVERSAL=1` with both Mac Rust targets for a universal tool.
Sandboxed tools can only read tracks and sidecars in permitted locations.
Music is readable by default.

Use **Allow Network Once…** only for trusted tools. This allows incoming
and outgoing connections until revoked or the process ends. See the
[network audit](NETWORK.md#app-sandbox-prototype) for the access limits.

### Visualizers on macOS

Open **Visualizers → AVS** (⌥⌘4), **MilkDrop** (⌘6) or **GOOM** (⌘7).
In the Studio window, use **1/2/3** to switch engines, **←/→** to change
presets or effects, **Space** to toggle automatic rotation, **F** for
fullscreen and **Esc** to close. **K** opens settings, **L** selects a
preset and **E** opens the AVS editor. **M** toggles GOOM Cube and **+ / −**
move its camera. Use **Visualizers → Dock / Undock Studio** to move the
window with the player. Pause freezes the animation. See the
[Studio guide](guide/visualizers.md) for editing and hotkeys.

AVS ships with [six original presets](guide/plugins/avs-presets.md). Put trusted local `.avs` and `.milk` files in
the desktop profile's `AVS/` and `MilkDrop/` folders and reopen the engine
to reload the list. With no files, projectM displays its idle preset.
The first source build downloads the pinned projectM archive if missing.
Playback and preset discovery do not need network access.

### Local audio on macOS, Windows and Linux

Play MP3, MP2, WAV, FLAC, PCM AIFF, M4A (Apple Lossless), Ogg Vorbis, Ogg Opus and Sun AU without a converter.
Local AAC in ADTS (.aac) or M4A needs an installed system decoder. HE-AAC support varies.
Standard Opus layouts up to eight channels play through the stereo mixer.

On macOS, **Settings → Audio → Trim silence** defaults to Off. Try −40 dB to skip
up to ten seconds at either end of the next local track. This disables gapless
preloading and leaves CUE ranges, streams and original files untouched.

MID, MIDI, KAR and RMI use General MIDI instruments. Windows and Linux
use a built-in synthesizer without external sound banks. Instruments can
sound different from the macOS system bank. The player renders them to a temporary WAV before playback.
Long sequences can take time to start. The file closes with the track.
See the [Mac inventory](ROADMAP.md#macos-migration-inventory) for remaining work.

### macOS menus and shortcuts

Use Finder's **Open With → YarixAmp** for MP3, MP2, M4A, AAC, AIF, AIFF, WAV, FLAC, OGG, OGA, OPUS, AU, SND, MID, MIDI, RMI, KAR, MP4, M4V, MOV, MKV, WebM, AVI,
M3U, M3U8, PLS, XSPF, CUE, WSZ, MSZ and WAL files. Opening media or playlists
replaces the queue and starts playback by default. Opening a skin keeps the queue.
Finder Services also offers **Play in YarixAmp** and **Enqueue in YarixAmp**.

On macOS, open **YarixAmp → File Types…** or **Settings → General →
File types and document icons** in the packaged app. It registers as an alternate
viewer. Check the formats you want or click **All audio**, then **Apply**.
macOS can ask for confirmation per type. Extensions with the same system type
share one checkbox. Uncheck a type to restore its previous installed handler.
If it is unavailable, use Finder → Get Info → Open with → Change All.
A canceled request stops the batch and keeps earlier successful changes.

**Enqueue Finder files** appends to a nonempty playlist. **Reapply selected
defaults at launch** is off by default and unavailable in portable mode.
The desktop profile stores these choices and previous application paths in
`file-types.json`, outside exported playback settings.

Fresh Mac builds use Afterglow icons for audio files and playlists.
Local ad-hoc builds can assign any of the four Afterglow designs to audio files or playlists.
Applying icons requires write access to the app's parent directory and
space for a temporary copy. Finder may cache icons until the next login.
Local rebuilds keep the chosen icons. A freshly installed copy uses the
bundled artwork. Media files are never rewritten.

| Shortcut | Action |
| --- | --- |
| ⌘O / ⇧⌘O / ⌘K | Open media or playlists / folder / skin |
| ⌘4 | Show the current movie or open a file |
| ⌘U | Open an HTTP(S) or HLS radio stream |
| ⌘, / ⌘2 / ⌘3 | Settings / Media Library / Audio Settings |
| ⌘G / ⌘E | Toggle equalizer / playlist |
| ⌘M / ⌘1 | Minimize the player group / bring it back |
| ⇧⌘W / ⇧⌘D / ⇧⌘T | Fold the active panel / cycle scale / pin panels |
| ⇧⌘Space / ⌘. | Play or pause / stop |
| ⌘[ / ⌘] / ⇧⌘R | Previous / next / cycle repeat modes |
| ⌘− / ⌘= / ⇧⌘M | Volume down / up / mute or restore |
| ⌘W / ⌘Q | Close the focused window / quit |

Closing the main player quits. Click the Dock icon to bring the player
back. Classic letter shortcuts use their physical keys on Cyrillic layouts
while text fields keep the active input language.

Use **Tab** or **Shift-Tab** in the main player and equalizer to move the
focus outline. Press **Space** or **Return** on buttons, use the arrow keys
on sliders and press **Escape** to leave control navigation. The player,
equalizer, playlist, library and settings expose named controls to macOS
accessibility tools. Leave Global Shortcuts off if Control-Option is your
VoiceOver modifier.

Choose **Playback → Audio Output** to follow the system default or select a
specific device. If that device disappears, playback stops and the player
keeps the local position. Pick an available output and press Play. Stop
radio, server streams and converted tracks before switching outputs.
After a route change, reconnect streams manually.

### Linux launcher and icon

Move the AppImage to its permanent location first. Open **Settings → General →
Application launcher and icon → Add / update...** and confirm. Reopen YarixAmp
from the applications menu. If you pinned an older launcher, unpin it and
pin the new one. Repeat after moving or renaming the AppImage.

The launcher and icon are installed for your user only. This does not change
your default player. File managers with AppImage thumbnail support can show
the embedded icon. YarixAmp also asks GIO to set the file icon when you
confirm. Some file managers ignore custom icons.

To remove the launcher, delete the YarixAmp-managed
`applications/yarixamp.desktop` and `icons/hicolor/256x256/apps/yarixamp.png`
under `$XDG_DATA_HOME` (normally `~/.local/share`). Reset the custom file
icon in the file manager if needed.

### Linux file associations

Keep the AppImage in its permanent location. Open **Settings → File types**
(F9) for audio or **More types** (F10) for playlists and video. Check the
formats you want, choose **Set defaults...** and confirm on each page.
This also adds or updates the launcher for your user. It requires
`xdg-mime` from `xdg-utils`.

The checkboxes show pending changes and clear after success. Linux groups
extensions by MIME type, so several extensions may share one default.
To switch back, choose another app in your file manager before removing
the launcher.

### System tray on Windows and Linux

Click the player's minimize button or choose **Windows → Minimize** in the
player menu to hide the main player, equalizer and playlist together.
Music keeps playing. Other windows, including the library and video,
stay independent. Closing the main player still quits YarixAmp.

Click the YarixAmp icon to toggle the player. Right-click for **Show Player**,
**Minimize to Tray**, playback controls, **Open Files…**, **Media Library**,
**Settings…** and **Quit YarixAmp**. Some Linux desktops open the menu
on a single click. On Windows, check the taskbar overflow area if the icon
is out of sight. Launching YarixAmp again with the same profile also shows
the player.

Linux needs a StatusNotifierItem host for a tray icon. Without a tray,
the minimize button uses the desktop's normal minimize action. If the
tray goes away while the player is hidden, YarixAmp brings it back.

### Media keys and system controls

Use Play, Pause, Play/Pause, Stop, Previous and Next from a keyboard,
headset or the system media panel. The operating system chooses the active
player. Select YarixAmp in the panel if another app has taken over.

YarixAmp reports the title, artist, duration, position and playback speed
to macOS Now Playing, Windows System Media Transport Controls (SMTC)
or Linux MPRIS. Seek from the system panel when it provides a timeline.
Live radio uses the in-player timeshift bar. The system may display these labels on the
lock screen.

Linux desktops with a local D-Bus session can also change volume and
speed through MPRIS. If you already use playerctl, try
`playerctl --player=yarixamp play-pause`. System integration is optional
for playback. Windows and Linux can handle media keys sent directly to a
focused player window when the system service is unavailable.

On macOS, for background keyboard control, enable **Playback → Global Shortcuts**.
Hold Control and Option with **Z/X/C/V/B** for previous, play, toggle,
stop and next. Space toggles playback, left/right skip tracks, up/down
change volume and **M** toggles mute. This local setting defaults to off.

### Local video on Windows and Linux

Drop a local MOV, MP4, M4V, MKV, WebM or AVI onto the player or press **O**.
Check the streams inside the container. Try VP8 with Opus or Vorbis in WebM,
FFV1 with FLAC in MKV or MJPEG with PCM in MOV or AVI. H.264, HEVC and AAC use Windows
Media Foundation or the installed Linux GStreamer runtime and its local
demuxers, parsers and decoders. Availability varies, especially for HEVC
and Windows N. The player never launches an installer or fetches a codec.
MPEG-4 Part 2, VP9, AV1, AC-3, E-AC-3 and DTS are unsupported
on all platforms. Renaming a file does not change its codec.
Video-only files use a silent clock. The window uses the
current skin's `VIDEO.BMP`, then `MB.BMP`, then the Afterglow frame.
Drag the title bar to move it or the lower-right corner to resize it.
The five buttons open fullscreen, set 1× or 2× size, open the library
and show the track menu.

- **Space** pauses or resumes playback. Drag the seek bar in either window
  or press **Left** or **Right** to jump five seconds.
- Double-click the picture or press **F** or **F11** to toggle fullscreen.
  **Esc** dismisses the menu first, then leaves fullscreen. In a normal
  window with the menu closed, **Esc** stops playback.
- Right-click the picture or press **M** to choose audio or subtitles.
  Scroll long lists. **A** cycles audio tracks. **S** cycles captions and Off.
- Select embedded MP4 timed text (tx3g) or place `Film.srt` or `Film.ru.srt`
  next to `Film.mp4`. The profile remembers audio and subtitle languages
  separately. Unmatched audio defaults to the first supported track. Unmatched
  subtitles stay off. Select **Subtitles Off** to disable captions.

Place a matching SRT next to the movie. The built-in video path also reads embedded MKV SubRip.
ASS, image subtitles and HDR tone mapping are not supported. A supported extension alone does not
guarantee a supported codec.

### Local video on macOS

Open a local MP4, M4V or MOV file with **⌘O**, Finder or a drop on the
player. AVFoundation handles H.264, HEVC and AAC on supported Macs as well as MJPEG and PCM. Every audio and video track must pass the codec check before playback. The video window follows
the Rust player. Its audio goes through the selected output, EQ and effects.
Use **Space** to pause, the left and right arrows to seek five seconds,
double-click for full screen and **Esc** to leave it. The **Video** menu
offers half, actual and double size. Right-click the picture or use the arrow
on the bottom bar to open the same menu. The window uses the current skin's
`VIDEO.BMP`, then `MB.BMP`, then the Afterglow frame.

Select **Audio Track** or **Subtitles** by title and language. The desktop
profile remembers the two languages independently. If a language is missing,
the player uses the first audio track and leaves unmatched subtitles off.
**Subtitles → Off** disables automatic subtitles. A track without a language
tag can be chosen by name but cannot be matched by language on the next movie.

For `Film.mp4`, put `Film.srt` or `Film.ru.srt` in the same readable folder.
Access to a single movie through Finder may not grant access to its neighbors.
The desktop reads up to 32 regular SRT files within an 8 MiB total budget.
**Settings → Video** controls aspect ratio, automatic window behavior,
sleep prevention, stopping on close and automatic subtitles. Movie tags
are read-only.

### MKV and AVI on macOS

The Rust desktop runs the [FFmpeg converter](guide/plugins/ffmpeg.md) through
the offline PluginHost. The standard build expects an installed plug-in.
A build with the plug-in in Contents/Resources works directly. For a local
checkout with the plug-in already built, run

```sh
YARIXAMP_FFMPEG_PLUGIN="$PWD/build/plugins/YarixAmp FFmpeg.yarixplugin" ./run.sh /path/to/movie.mkv
```

Playback starts with the first four-second fragment. Seeking prioritizes
the requested position, including while paused. The player prepares one
fragment ahead and keeps the previous one for short backward seeks. Stop
or select another row to cancel. Use FFmpeg plug-in 1.5 with the open codec manifest.
It copies H.264, HEVC, AAC and MJPEG without decoding. It converts VP8 and FFV1 to MJPEG and other supported audio to PCM in
temporary MOV files. High-resolution material may require substantial free space.
Audio tracks and supported text subtitles are retained. Image subtitles are skipped.
Playlists, sidecar subtitles and saved sessions refer to the original file.



### Internet radio

The player starts offline. On Windows and Linux, open **Settings → Radio
directory** (F4 in Settings). Type a public stream address in the search
field and choose **Play URL**, or select a saved station and choose
**Connect**. Confirm the destination. For a custom directory, select
**Custom M3U or PLS**, type the list URL and choose **Download list**.
After a successful import the search box clears to show the new stations.
A search typed while the download is running is preserved.

![Radio directory with sample stations matching ambient](guide/images/desktop-radio.png)

On macOS, choose **File → Open Radio Stream…**
or **H → Play → Open radio stream…**. Paste an HTTP(S) audio, M3U, PLS or HLS URL
and click **Connect Once**. Each station needs a new confirmation.
**Stop** cancels the connection. Pause can continue buffering.
Stop radio before switching output devices.

#### Streams and podcast episodes

Open **Settings → Podcasts**. Enter the public RSS address of your podcast.
Choose **Subscribe** and confirm. The arrows beside the title switch feeds.
**Refresh** checks the selected feed once. The cached list remains available
if the server is down. Use the wheel, arrow keys or footer arrows to browse.

- **Import OPML** merges subscriptions from a local UTF-8 file, including
  nested folders. Duplicate and unsupported URLs are skipped. Choose a feed
  and click **Refresh** to load its episodes. **Export OPML** saves feed
  names and URLs only. The file limit is 16 MiB and each import can add
  up to 4,096 feeds.
- **Stream** opens the selected episode through the radio player.
- **Download** saves one episode in the profile’s Podcasts folder. You can
  cancel while downloading. **Play offline** selects the local copy or appends
  it to the local playlist and starts playback. It never retries online.
- **Downloads** includes saved episodes even after **Unsubscribe** or when
  a publisher removes an episode from its feed. Check the total size here.
  Stop local playback before using **Delete copy**. After confirmation this
  removes the managed file and its local playlist rows, keeping the feed and
  listening history.
- While a file downloads, select another episode and choose **Queue**.
  Up to 32 confirmed episodes can wait behind the active transfer. Use
  **Unqueue** to remove a waiting episode or **Cancel active** to skip to
  the next one. Pending requests are discarded on quit.
- The elapsed time follows the same episode between streaming and the
  downloaded copy. A completed episode shows **Played** and restarts at
  the beginning. **Mark played** and **Mark unplayed** change the label
  without losing an unfinished position. Session restoration keeps up to
  4,096 marks across clean exits. Enable position saving too for the last
  64 unfinished positions. A changed episode URL counts as a new episode.

Use public UTF-8 RSS feeds with MP3, FLAC, Ogg or WAV enclosures. Feed and
episode addresses with embedded credentials or query strings are excluded.
The limits are 4 MiB and 1,000 supported items per feed and 512 MiB per file.

For a direct episode URL use **Radio directory**. The playlist switches to streams
while connected. **ADD** opens another URL. Choose a row or press Next or
Previous to switch between up to 32 streams opened in this listening session.
Click the current row to pause or resume. **BACK** or Stop clears the stream
list and restores the local playlist. Press Play to resume local listening.

- In the player, Left jumps back 15 seconds and Right jumps forward 30
  seconds for streams and podcast downloads. Jumps stay within the available
  audio. Other local tracks keep five-second steps. The **Playback** menu
  also offers both jumps. In Settings → Podcasts the arrows switch feeds.
  For a file
  with a known length and decodable duration, the player requests byte ranges.
  Seeking can be approximate for VBR audio and slow without server range
  support. For completed HLS playlists, seeking uses segment durations.
- **Buffering...** means playback is waiting for about 1.5 seconds of audio
  after running out. The episode clock holds its place. **Reconnecting...**
  means the player is trying to rejoin a live station. It keeps the recent
  audio already received. Audio missed during the outage cannot be recovered
  from a live station. Stop cancels retries. If recovery fails, reopen the URL.
- During live radio the bar covers up to 90 seconds of recent audio, limited
  to 32 MiB of stereo PCM. The row shows the delay or LIVE. Pause keeps
  recording into memory and the oldest samples expire. Drag right to catch up.
- **Speed** in the stream playlist opens a picker from 1× to 3× in 0.25× steps.
  Use `[` and `]` for 10 percentage point steps or `\` for normal speed.
  Audio settings allow 50–300%. Speed changes preserve the selected pitch. During an
  episode, the − and + buttons in Podcasts adjust the playing episode and
  clicking the percentage resets it to 100%. The speed follows the RSS feed
  across episodes and downloads. Direct episodes outside a feed use their
  individual URL. Local music keeps its own speed. Live playback returns to
  100% near the live edge.
  Bit-perfect output always plays at normal speed.
- Right-click the player and choose **Options → Sleep timer** for 15, 30,
  45 or 60 minutes. The timer continues during pause and track changes.
  Choose **Off** to cancel it without stopping. Stop or quit clears it.
  Expiry stops playback, leaving unfinished episodes unplayed.
- The display uses ICY bitrate or a frame estimate for MP3 and AAC streams.
  Episodes show average bitrate when available. A missing value stays blank.
- With session restoration and position saving enabled, reopening the same
  episode URL resumes from a saved position. This never opens a URL at startup.

All desktops support **Settings → Radio directory**. On macOS you can also choose **File → Radio Directory…**.
Select Radio Browser, SomaFM, Icecast / Xiph or a custom M3U/PLS source.
Confirm **Download list…** once to cache up to 5,000 stations per source.
Type to search locally by station, genre, country, language or codec.
Click **×** to clear the search and show all saved stations.
Click the source list or press **Tab** to open it. Left/Right switches sources
and Up/Down selects a station when the list is closed. Press **Enter**
or **Connect…** to review the URL before connecting. **Connect…** appears
only when a saved station is selected. Page arrows appear when there are
more results in that direction. The cache stores
full station URLs locally. Use public lists without access tokens.

HLS supports packed MP3 and AAC, MPEG transport streams, fragmented MP4
with AAC, byte ranges and whole-segment AES-128 with identity keys.
Direct AAC stations must send ADTS. Use mono or stereo AAC-LC for best
compatibility. HE-AAC support depends on the installed decoder.
If AAC is unavailable, try an MP3 station. The player uses AudioToolbox
on macOS, Media Foundation on Windows and GStreamer with an AAC parser
and decoder on Linux. It never installs components or opens a store.
SAMPLE-AES and DRM are unsupported. Playlists, segments and keys can use
different hosts. Live playback starts near the live edge.

The player displays the station and current song when the server sends ICY
metadata. A supplied genre can trigger EQ AUTO. On macOS use **⌘B** to bookmark a
station and **⌘N** to open it again. Only save public addresses. The app
rejects embedded credentials and excludes query strings and fragments
from bookmark storage by refusing to save those addresses. Bookmarks,
playlist imports and session restore never connect in the background.

### Classic menu and bookmarks

Right-click the player or press **H** to open the two-column skin menu.
Hover over a category, then click an action. Use **Up/Down** to highlight
a row, **Right** to enter a submenu, **Enter** to choose and **Left/Esc**
to go back or close. A right-click on a playlist row opens its edit menu.

Press **N** for Bookmarks. Add the current track or the playlist selection.
On macOS use **⌘B** and **⇧⌘B** to add bookmarks. **⌘N** or **Settings →
Bookmarks** opens the manager. Use Command or Shift to select multiple
local files. **Open** replaces the queue, **Enqueue** appends and **Remove**
asks before deleting bookmarks. **Edit** changes the title and location
of one entry. Use a local path or a file URL with a CUE range. Open radio
stations individually with the connection prompt.

In the classic menu, select a bookmark to play, enqueue, rename or remove it. Play reuses a
matching queue entry or appends one. Enqueue always appends. Removing a
bookmark leaves the media file and playlist alone. Bookmarks are saved
immediately in the desktop profile's `bookmarks.json`, independently of
session restore. Files under the portable root move with the player.

### Equalizer presets

Press **E** and click **Presets** or press **F** in the equalizer. Choose
**Flat** to reset the preamp and ten bands or select one of 17 built-in
presets. The menu opens outside the equalizer. Click **Prev** or **Next**
or press **Left/Right** or **Page Up/Page Down** to change pages.
Use the mouse wheel or trackpad to move through the list.
**Up/Down** move the selection, **Enter** applies it and **Esc** cancels.
The EQ on/off switch stays unchanged. Page two loads the first preset from
a Winamp EQF library or saves the current gains as a single preset.

In **Presets**, press **S**, type a name such as `Soft Rock` and press
**Enter** to save the current gains. Press **U** to jump to the user page.
Click a name to apply it or click its **X** to confirm deletion. You can
also press **Delete** or **Backspace** on a selected user preset.

Press **I** in **Presets** to select a saved JSON preset library. Import keeps
existing names with identical spelling and leaves the original file intact.
The desktop stores `eq_presets.json` in its own profile, including in portable mode.

Click **AUTO** or press **G** in the equalizer to match presets by genre.
This setting starts off and persists independently of **ON**. The player
checks the current track when you enable it and each new track at playback
start. Exact matches ignore case and beat partial matches. For partial
matches the longest matching text wins. User presets win ties with factory presets.
If nothing matches, the gains stay unchanged.

### Audio settings

![Afterglow audio settings on macOS with an example output rate, effects and LFE mix](guide/images/desktop-audio.png)

Press **U**, choose **Window → Audio Settings…**, or open **Settings → Audio**.
Use **Tab** or Up/Down to select a control and Left/Right to change it.
Click or drag a slider for larger changes. **Esc** closes the window.

- **Output** lists the system default and local playback devices. Open the
  dropdown with a click or **Space**. Choose a device, then click **Apply**
  or press **Enter** on the output row to switch. **F5**
  refreshes the list. Switching during playback reopens the current track
  at its position. A failed switch keeps the previous stream. When stopped,
  the device opens on Play. If a saved device is missing, choose System
  default, apply it and press Play. This only changes the player's output.
- **Output mode** applies while stopped. **System default rate** keeps
  ordinary shared playback. **Match track rate** asks for the decoded
  sample rate on each load. The Hz readout shows the stream requested
  from the driver. Shared mixers and Bluetooth can still convert it.
  Rate-following modes disable crossfade and gapless playback. In bit-perfect
  mode the desktop app prepares the next eligible local file during the
  last second. Changing rates can still pause playback while the device
  locks to the new clock. On manual rate changes the player looks for a
  quiet stereo frame within 3 ms of audio to reduce clicks. Some recordings
  and DACs can still click. Use system playback for video and externally
  converted files.
- On Windows, select **WASAPI Exclusive** or an installed **ASIO** driver
  under **Output**, then **Apply**. Both follow the track rate regardless
  of the mode and use the first stereo pair. Close other audio apps if
  the device is busy. No driver is installed by YarixAmp.
- **Bit-perfect** requests a direct stereo path at the decoded rate.
  **Lower the amplifier or DAC volume before setting the player to 100%.**
  A volume change stops playback. EQ, balance, speed, pitch, DSP, gain,
  silence trimming, fades and downmix are bypassed. The player rejects
  unsupported channels, rates and devices. Choose System to return to
  ordinary playback and reselect a shared endpoint on Windows.
  Windows uses WASAPI Exclusive unless you select ASIO. macOS requests
  exclusive Core Audio access and restores the previous nominal rate on
  release if unchanged. Bluetooth and AirPlay are rejected in macOS
  bit-perfect mode. Linux requires a free **ALSA hw:** device.
  If a direct output disconnects, reconnect or select a new output,
  check the amplifier volume and start playback again.
  These paths require at least 24-bit output precision. The internal float
  path preserves integer stereo PCM through 24 bits. It cannot guarantee
  32-bit integer transparency, DSD, DoP or downstream driver processing.
  Use a digital loopback capture to verify a specific device.
- **Visualization** switches between a 19-band spectrum with peak markers,
  waveform and off. Click the display under the time to cycle modes.
  The renderer reads the active skin's VISCOLOR palette.
- **Effects** adjust speed from 50% to 300%, pitch by up to 24 semitones
  either way and reverb with seven presets. The ten-band EQ stays on **E**.
- **LFE mix** controls how much of the low-frequency effects channel goes to
  both stereo speakers. The default is 50%. Choose Off to omit that channel
  without cutting bass in the other channels. Adjust during playback or type
  `lfe 0` through `lfe 100` in the interactive CLI.
  For standard 5.1 and 7.1 audio, center goes to both speakers and surround
  channels stay on their own side. Gain is normalized to prevent overload
  when channels add together, so surround tracks can sound quieter.
  Outputs with enough channels keep discrete audio.
- **Transitions** use 0 to 60 seconds of track time. Fade-in starts on the
  next load. Fade-out and automatic crossfade respond during playback.
  Crossfade replaces the outgoing fade when a successor exists and the
  current track is longer than twice the overlap. Manual skips are immediate.
  Leave all three at zero for gapless preloading of compatible tracks.
  **Reset effects** resets speed, pitch, reverb, LFE mix and transitions.

For the CLI use `--devices` to list local IDs. Pass `--device "ID"` with
`--match-rate` or `--bit-perfect`. The latter starts at full volume.
`--check` exercises decoding only and does not verify a device.

### Desktop settings and sessions

Press **comma** or **⌘,** on macOS to open Settings. The classic menu
also offers **Options → Settings**. Reopening Settings returns to the last
page used during this run. **Ctrl+Tab** cycles through pages and
**Ctrl+Shift+Tab** goes back. Use the sidebar or press **F1** for General
and **F2** for Audio. **F4** opens Radio directory. On macOS **F6** opens Video. **F7** opens Display, including playlist numbering,
cursor style, analyzer peaks, window snapping and playlist sorting on open.
Choose System, Bold, Monospace or Serif independently for the playlist,
media library and track title. An unavailable face falls back to the default.
The playlist uses 11–18 logical pixels (default 15), the library uses 13–20
(default 16) and the title uses 8–14 (default 13). Player zoom scales the
playlist and title. Interface scale controls the library.
Older profiles using the bitmap title switch to System. Select **Skin bitmap**
under **Track title font** to restore the skin's fixed-size lettering.
**Scroll long titles** is on Display on Windows and Linux and on Interface
(F10) on macOS. Short titles stay still.
Relative playlist export uses paths inside the destination folder where possible.
Segments and ambiguous paths retain their file URLs. **F8** opens Playback
for shuffle, repeat, manual advance, EQ and genre presets. Manual advance
stops at the end of the current item and disables automatic transitions.
Playback also controls equalizer scaling and playlist button behavior on
macOS. Turn off single-click menus to press, drag to an item and release.

Additional macOS pages are available from the sidebar.

| Key | Page | Options |
| --- | --- | --- |
| F9 | Library | Playback action, query and playlist behavior, search history, column resizing, folder scans and lightning bolt action |
| F10 | Interface | Dock, menu bar, snap distance, tooltips, clutter bar, title scrolling, clock, playlist extensions, volume wheel direction and random skins |
| F11 | Bookmarks | Manage saved entries, bookmark the current track or add a selection |
| F12 | Radio filters | Sources, comma-separated languages and a 10–10000 station limit per manual download |

Random skin selection uses the current local skin's folder. Hiding the Dock
icon keeps the menu bar controls available. Manage any existing login item in
macOS System Settings. Settings imports leave Dock, menu bar, random skins
and automatic rescanning unchanged.

Use **Tab** and **Shift+Tab** to move between options. **Home** and **End**
jump to the first and last controls. Click a checkbox or its row to toggle
it, or press **Space**. Click a dropdown or press **Enter** to open it.
Use the arrow keys to highlight a choice, **Enter** to select it and
**Esc** to cancel. Long lists support scrolling and **Page Up/Down**.
**Ctrl+Page Up** and **Ctrl+Page Down** cycle through pages in either
direction. **Esc** closes Settings.
The radio directory keeps its own search and station navigation keys.
**General** includes session restore, resume on Play, clock mode, pinning,
size, skins and TOML import and export. Exports
include the absolute custom skin path, zoom, pinning, clock mode, audio
controls and restore preferences. The output device ID stays in the local
profile. Exports exclude it, the queue and the listening position.

The first launch with no saved update preference offers **Keep offline** and
**Check weekly**. Closing the prompt or pressing **Esc** keeps checks off.
**Check weekly** checks GitHub immediately and then every seven days while
YarixAmp is running. If a check is overdue, it runs at the next launch.
Use **Settings → General → Automatic update checks** to turn checks off,
choose daily, weekly or every 30 days, or run **Check GitHub now...** once.
Manual checks work with the schedule off. Both kinds of check follow the
project's [release rules](DISTRIBUTION.md#desktop-update-policy). A maintainer
can recommend a specific release or withhold a version. Notifications require
a newer stable release with a download for this operating system and
architecture. A manual check explains when a release is skipped or has no
matching build. Confirm to open that version’s GitHub release page.
The player never installs updates. The schedule stays in the current profile
and is independent of TOML imports and exports.

On clean exit the player saves `settings.toml` and `windows.json` locally.
With session restore enabled it also saves `session.json`.
The session contains file paths, playlist labels, cue ranges, shuffle order,
current track, position and window layout. Reopening stays silent until
**Play** or **Space**. Opening media explicitly still starts playback.
**Stop** clears the resume point. Turning off session restore removes the
saved session on clean exit. Edit settings while the player is closed.

| Platform | Desktop profile |
| --- | --- |
| macOS | `~/Library/Application Support/YarixAmp Desktop/` |
| Linux | `$XDG_CONFIG_HOME/yarixamp-desktop/` or `~/.config/yarixamp-desktop/` |
| Windows | `%APPDATA%\YarixAmp Desktop\` |

These are per-user folders. The desktop keeps settings, session, bookmarks,
downloaded skins and the library database together. On Windows, open
`%APPDATA%\YarixAmp Desktop` in File Explorer. On Linux, an empty or relative
`XDG_CONFIG_HOME` falls back to `~/.config`. Replacing the executable or
AppImage keeps the same normal profile.

For portable use run `./run.sh --gui --portable` or `run.bat --gui --portable` each time or place an empty
`YarixAmp.portable` file beside the application. The profile lives in
`YarixAmp Desktop Data/` beside the executable or outside the macOS
`.app` bundle in its parent folder. For AppImage, put the marker beside the AppImage file. The temporary mount is read-only. Use a writable folder. Move the marker,
profile, application, music and skins together. Paths under that folder
are relative and other paths stay absolute. Profiles are independent.
On macOS, launching `./run.sh` again without arguments brings the running
app forward. Quit normally to save. A damaged settings or session file
is backed up beside the original as `<name>.<id>.bak` before replacement.
The other file stays usable. If the profile is locked, inaccessible or
cannot be backed up, the app warns and disables saving for that run.

### Install, update or remove YarixAmp on macOS

The app requires macOS 14.0 or later. Choose arm64 for Apple Silicon
or x86_64 for Intel when an Intel download is available.

1. Verify the [download](#verify-a-macos-release), open the DMG and drag
   **YarixAmp.app** onto **Applications**. If upgrading from **YarixAmp Desktop.app**, quit and remove the old app bundle to avoid two launchers. Your profile stays in place. Eject the disk image
   and open the app from Applications. For portable use, extract the ZIP
   to a writable folder and keep the marker and data folder beside the app.
2. Before an update, quit the player and back up the **whole profile**
   listed above. A settings export omits the session, library and bookmarks.
   Replace the app bundle as a unit. Keep the same profile location and
   portable marker. Open the new copy and check the playlist and settings
   before discarding the old copy. For rollback, restore both the previous
   app and its matching profile backup with the player closed.
3. Before removal, remove any YarixAmp login item in macOS System Settings
   and undo any file associations
   under **File types and document icons**. Disconnect servers and sign
   out of plug-ins if you want to remove saved Keychain logins. Quit and
   move the app to Trash. This leaves the profile and media in place.
4. For a fresh start, move the profile aside while the app is closed.
   Check for personal files and plug-in data before deleting any backup.
   Leave unrelated applications and their profiles alone.

### Media library

Press **M** in the player or choose **Media Library** from its menu.
The lightning bolt opens **About YarixAmp** by default. To open the library instead, choose **Settings → Library → Lightning bolt opens → Library**.
Use **Add folder** or drop local folders on the library window. Recursive
scans index [local audio](#local-audio-on-macos-windows-and-linux) on all three platforms. Video files are indexed by supported extension. Use **F5** or **Rescan** after
adding files or editing tags. Unchanged tracks reuse cached metadata.
**Cancel** stops an unfinished scan before the database update. Unavailable
folders keep their entries. **Forget folder** removes its catalog entries
after confirmation and keeps tracks covered by other folders. It leaves
audio files and the playback queue intact.

Switch between **List** and **Albums** above the library. The library remembers
the layout and keeps the same search and source when switching. Albums group
matching tracks by artist and album, or by folder when the album tag is missing.
The number beside the artist counts matching tracks. Click a tile to select
those tracks in track-number order, then choose **Play** or **Enqueue**.
Double-click or press **Enter** for the configured activation action.
Use the arrow keys to move between tiles and Shift to extend a selection.

The gallery reads embedded artwork from the first matching track, then checks
its folder for a local JPEG or PNG such as `cover.jpg` or `Folder.png`.
A record graphic stands in for missing or unreadable artwork. No artwork
requests go online.

Type in the library to filter by artist, title, album, genre or filename.
All words must match. **Cmd/Ctrl+F** selects the search text for replacement.
Prefix an expression with `?` to use the core query language, for example
`?genre HAS rock AND year >= 1990` or `?artist = "Glass Harbour" OR length > 300`.
Lengths are in seconds. **Save…** stores the query for reuse across the whole
library. On macOS, give the view a name and optionally enable artist and album
browsing. Select a smart view in the sidebar to run it on the current catalog.
Typing narrows those results. **×** resets the extra search and artist
and album choices. Select **All music** to leave the view.

**Audio** and **Video** are built in. Choose **Audio → Artists and albums…**
to filter by either field. For a custom view use **Edit…** to change the name,
rule or browsing mode, **Browse…** to pick an artist and album, and **Delete**
to forget only the view. **Esc** clears the search text or closes the window
when the search is empty.

Click a column heading to sort or reverse the order. Use Shift for ranges,
Cmd/Ctrl for separate rows and Cmd/Ctrl+A for all results. Double-click a
track or press **Enter** to play it by default. **Shift+Enter** reverses
the configured action. On macOS, **Library → Settings** can make Enqueue
the default. For a single selection, play can load the entire playlist
(on by default) or all query results (off by default) starting at that track.
Drag column boundaries to resize. Adjacent mode adjusts the next column,
Selected moves following columns and Proportional shares the remaining space.
When resizing the window, Selected gives extra width to the sorted column.
**Play all** and
**Enqueue all** use every matching track in the displayed order.

The desktop profile holds a separate `library.sqlite` with local paths,
tags, folder roots and smart views. It follows portable mode. Opening
the library reads its index. Startup scanning requires an explicit opt-in.
Column widths live in `library-view.json`. Remember search and sort also
saves the current filter, folder or playlist and sort order there. Turning
it off clears the stored filter on clean exit. Library data stays out of
settings exports and survives disabling session restore.

### Playlist editor

Press **P** to open the playlist. Drop files or folders onto the playlist
to append them. Dropping them onto the player replaces the list and starts
playback. Folder imports recursively include supported local audio and movie files.
The **ADD**, **REM**, **SEL**, **MISC** and **LIST OPTS** buttons open editing menus.

| Action | Shortcut in the playlist |
| --- | --- |
| Select a range or toggle individual rows | Shift-click or Cmd-click |
| Move selected tracks | Drag the rows or press Cmd+Up / Cmd+Down |
| Select all or remove selected rows | Cmd+A or Delete / Backspace |
| Sort by displayed title, reverse or remove duplicates | Cmd+T, Cmd+R or Cmd+D |
| Play a row | Double-click or Enter |
| Jump by title, artist or path | J, type a query, Tab or Down for next, Shift+Tab or Up for previous, Enter to play, Esc to cancel |
| Add files, replace the list or save it | Cmd+L, Cmd+O or Cmd+S |
| Open File Info | F2 or Cmd+I, Tab to switch fields, Escape to cancel |

Ctrl also works in place of Cmd. Removing a row leaves the file on disk.
Removing the current track stops playback. Save to M3U, M3U8 or PLS to
keep the displayed names and segment boundaries.

### Media servers on macOS

Open **File → Media Servers…** or **Servers…** in the library. Opening
either window stays offline.

- For Subsonic (including Navidrome), enter the server base URL, username
  and password, then click **Connect**. Prefer HTTPS. Browse artists,
  albums and playlists, or search for songs.
- For UPnP / DLNA, click **Discover**, then open a local server by IP
  address and browse its folders. macOS may ask for local network access.
  Discovery supports IPv4 servers advertising their own IP address.

Select tracks and choose **Play** or **Enqueue**. File Info shows available
artwork and read-only details. Servers supporting byte ranges allow
progressive playback and seeking. Otherwise playback waits for a temporary
download of up to 512 MiB.

Closing the window leaves playback active. **Disconnect**, connecting again
or starting discovery removes previous server tracks from the queue. Server
credentials and tracks are never restored on launch or exported in playlists.

### Audio CDs on macOS

Insert a disc and choose **File → Audio CD…** after Finder mounts it.
Select the tracks and choose **Play**, **Enqueue**, **Rip…** or **Eject**.
**File → Play Inserted Audio CDs** enables autoplay while the app runs.
It starts off. Only **Look Up** sends a disc ID and offsets to MusicBrainz.
Playing and ripping work without a network connection.

Ripping defaults to FLAC. The other six Disk Writer formats are available
below. Use `<Artist>`, `<Album>`, `<Year>`, `<#>` and `<Title>` in names,
with `/` for subfolders. Select **Write tags** to embed the disc metadata.
**Add to library** indexes only the files saved by this job. A complete rip
can also create a library playlist and relative M3U or PLS files. Stop or
Cancel keeps finished tracks. A failed track is reported and the next one
is attempted. Existing files get numbered alternatives.

### Disk Writer on macOS

Choose **File → Disk Writer…** or **Playlist → Disk Writer…** in the context
menu. Export selected rows, the entire playlist, everything from the focused
row, or files chosen separately. **From next Play to end** arms a single
silent export. Choose the output folder before pressing Play. Stop or Cancel
discards the unfinished file and keeps completed tracks. Existing names get
numbered alternatives.

WAV, AIFF, FLAC and Apple Lossless use 16-bit audio. Apple Lossless uses an M4A container. Disk Writer and CD ripping disable MP3 and Ogg Vorbis
until you install and enable the [offline FFmpeg plug-in](guide/plugins/ffmpeg.md)
with the matching encoders.
Choose 128–320 kbps for lossy formats. Export uses the decoded source and CUE
range, without player effects, tags or artwork. Allow space for a temporary
WAV when using the plug-in.

### Batch tag editing

Select several tracks in the playlist or library and press **F2**. Type
a shared value such as an album name. Typing checks that field for you.
Unchecked fields keep each track's own values. **Checking a blank field
clears that tag** on every selected file. On Windows and Linux, Ctrl+Space
toggles the current field.

Choose **Write tags** and review the changes before confirming. Duplicate
paths, streams, movies and individual CUE segments are skipped. Each file
is verified and saved separately. If one fails, earlier saves remain in
place. Review the summary for skipped files and errors.

### File Info on Windows and Linux

Select a playlist or library track and press **F2**. You can also right-click
a playlist row and choose **File Info / Tags**, or click **File info** in
the library. Use Tab and Shift+Tab to move between fields. Typing replaces
the selected text. Use the arrow keys to edit part of a value.

**List only** changes the title and artist of that playlist entry without
writing to disk. **Write tags** or Enter asks for confirmation before saving
to a local file. The editor checks the tags and decoded audio on a temporary
copy before replacing the original. Successful writes refresh matching
playlist rows and indexed library entries. Available fields depend on the
format. Movie files and individual CUE segments cannot be retagged here.
Escape closes the editor without saving.

### Album art and File Info on macOS

Use **Window → Album Art** (⌘5) for a separate resizable panel that follows
the playing track. The player prefers embedded artwork. It then looks beside
the local file for JPEG or PNG images named folder, cover, front, album,
albumart or albumartsmall, in that order. Lookup is case-insensitive and offline.

Open **File → File Info** (⌘I) or press **F2** on a playlist or library row.
Edit title, artist, album, album artist, recording date, track and disc numbers
and totals, genre, composer, comment, copyright, encoder, original artist and URL.
Available fields depend on the format. **Choose** accepts JPEG or PNG up to
16 MiB. **Remove** clears the embedded picture. **Export** saves a copy under
a new name. Editing text leaves nearby image files alone.

For MPEG audio, the upper fields edit ID3v2 and the lower fields edit ID3v1.
Check the versions you want to keep. Clearing ID3v2 also removes its artwork
and extra frames when you confirm the write. **Copy to ID3v1** shortens
text to fit whole characters in the available bytes. Titles, artists and
albums allow 30 bytes each, years allow 4 and comments allow 30 without
a track number or 28 with one. Track 0 means unset. **Copy to ID3v2**
skips empty fields and question-mark placeholders. **Undo Changes** reloads
the file. Nothing is written until you confirm **Write Tags**.

**List Only** updates just the selected playlist label. Use this for CUE
segments. **Write Tags** asks for confirmation, then checks the tags and
compares decoded audio before replacing the original. Large files can take
time. Successful writes update matching full-track rows and refresh indexed
library results. A file outside the library stays outside it.

### CLI

The CLI supports the [desktop audio formats](#local-audio-on-macos-windows-and-linux) and
M3U/M3U8, PLS, XSPF and CUE lists. Pass multiple paths, `--shuffle` or
`--repeat`. Type a command followed by Enter during playback. Use `p` to
pause or resume, `n` for next, `b` for previous, `s 30` to seek to 30 seconds
and `q` to quit. Use `--check` to decode once without opening an audio device.

For live radio, use `./run.sh --cli --stream "https://example.org/live.mp3"`
or `run.bat --stream URL`. Use an HTTP(S) audio, M3U, PLS or HLS URL.
Add `--check` to verify the initial decoded buffer without an output device.
Live playback supports pause, resume, effects and quit. Seeking, crossfade,
repeat and shuffle are unavailable in this mode.

During playback try `eq 5 -3` (bands 1–10, ±12 dB), `preamp -6` (±12 dB),
`pitch 2` (±24 semitones), `rate 1.25` (0.5–2) or `reverb 20` (0–100%).
Set stereo balance with `balance -0.5` (−1 left to +1 right) and level with
`volume 50` (0–100). Settings carry over to the next track until the CLI exits.

Run `./run.sh --cli --devices` on macOS, `./run.sh --devices` on Linux or
`run.bat --devices` on Windows. Copy the first column into `--device "ID"`
to choose an output for this run. An unavailable explicit output fails to open.
Omit the option to use the default output. By default, the CLI preloads the
next local track in the last second for gapless playback. This needs a known
duration, a predictable next row and matching channel count and sample rate.
Other tracks start through normal loading.

Use `--fade-in 0.3 --fade-out 1` for smooth starts and endings, or
`--crossfade 3` for equal-power overlap. Each option accepts 0–60 seconds.
Explicit fades disable gapless preloading. Crossfade takes precedence between
tracks and needs normal speed and a duration longer than twice the overlap.
Changing speed disables automatic overlap for the rest of that track.
These options apply to local playback only.

The CLI prefers the playlist title. For MP3 it reads ID3v2 text first and
fills missing fields from ID3v1. For FLAC and Ogg Vorbis it reads Vorbis
comments. Without a title it displays the file path. Local inputs reject web URLs and network
share paths. The Rust core also manages SQLite storage for the media library
and cached radio stations. It scans folders, indexes paths and modification
times, and evaluates quick searches and saved views. The CLI does not open a library database.

The shared Rust reader extracts local tags, audio properties, embedded covers
and MIDI timing. Playlist and library scans skip cover data. Rust handles local
playback, queue transitions, EQ, built-in DSP and spectrum analysis.
The CLI and desktop share the playback session. macOS uses native SDK
adapters for windows, media keys and video presentation.

```sh
./run.sh --cli --check scripts/fixtures/tone.flac
```

## Manual builds

Open [Actions → YarixAmp Main Release](https://github.com/deemoun/yarixamp/actions/workflows/rust.yml),
click **Run workflow** and select `main` for a full release.
Pushes and pull requests never start a build.

The default version lives in `[workspace.package]` in the root `Cargo.toml`.
For a permanent bump, change that one value and run `cargo update --workspace --offline`
to refresh `Cargo.lock`. Commit both files together. Quit any running local copy
before using `./run.sh` to rebuild. This launches the app in `build/`, which can
differ from the app in Applications.

- Leave **Release version** empty to use the workspace version from `Cargo.toml`.
  Enter `1.2.3` or `v1.2.3-rc.1` to override it for this run. Build checkouts
  use that version for About, update checks, the CLI, packages and the draft.
  The workflow never commits
  those edits. A suffix like `-rc.1` marks the draft as a pre-release.
- The desktop builds run on Apple Silicon, Linux x86-64, Linux ARM64 and Windows
  x64. Select **Also build separate macOS Intel** for a fifth, cross-built desktop target.
- A full run builds and lints [Android](android/README.md#manual-apk-build)
  at the selected version. A separate runner signs the APK and verifies
  its certificate. Windows-only and video-only runs skip Android.
  For debug builds use **YarixAmp Android Debug APK**.
- Leave **video_only** and **windows_only** off to build a release. The workflow checks the tag
  before starting the builds and again before creating the draft. Short
  video sync checks run on Windows and Linux as part of the workspace tests.
- Select **video_only** for the separate ten-minute 4K checks on both Linux
  architectures and Windows. This mode accepts an existing version, skips
  packaging and never creates a draft.
- Select **windows_only** to rebuild and verify Windows x64 without creating a draft.
  Leave Intel Mac and 4K checks disabled in this mode.
- Select **clean_build** in any mode to bypass all project cache reads and
  writes for that run. Existing caches remain available for future runs.
- After all release builds succeed, the workflow creates an **unpublished draft**
  for the selected commit. Its assets are the macOS DMG and ZIP, both Linux AppImages,
  the Windows installer and standalone EXE, the signed Android APK,
  corresponding source, notices, the license and `SHA256SUMS`.
  CLI archives, extra Linux tarballs and the Windows ZIP stay in the
  workflow artifacts.
- Only the draft job needs write access to repository contents. An existing tag
  or release with the requested version stops draft creation. Inspect any
  existing draft before retrying, including incomplete uploads. Publication
  is a separate manual step under **Releases**.

## Build the Linux and Windows desktop

**Switching from Inno Setup:** Close the player, back up your profile and
open the MSI **before** removing the old version. Only an existing per-user
Inno installation triggers the migration page. The wizard remembers your
registered formats for this session.

1. Leave the wizard open and select **Open Installed apps**.
2. In Windows Settings, find **YarixAmp** and confirm **Uninstall** only if
   you want to proceed. Opening Settings alone does not remove anything.
3. Return to the wizard and select **Check again**. Once removal is confirmed,
   choose **Next**, review the preselected formats and select **Install**.

You can cancel before uninstalling to keep the old version. After removal,
closing the wizard discards the format selection and does not restore the
old version. Your profile remains in place. Windows controls default apps,
so you may need to confirm your defaults again. Silent migration is blocked.
Standalone copies and ordinary MSI upgrades skip this page.

On Windows x64, run the download ending in `-Windows-x86_64.msi`.
It installs for the current account under `%LOCALAPPDATA%\Programs\YarixAmp`
by default, adds YarixAmp to Start and offers a desktop shortcut. Close
YarixAmp and run a newer installer to update it. To remove the app, open
**Settings → Apps → Installed apps** and choose **Uninstall** for YarixAmp.
Your profile stays in `%APPDATA%\YarixAmp Desktop`. The standalone EXE
shares that profile unless you use portable mode.

On **File types and shortcuts**, select the formats you want to list
under **Open with**. MP3, WAV, FLAC, OGG, MP2, M4A, AIF, AIFF, OPUS, OGA,
AU, SND, MID, MIDI, KAR, RMI, M3U, M3U8, PLS, XSPF, CUE, MP4, MOV, M4V, MKV, WebM and AVI
are all optional and unchecked on first install. A newer MSI reads the formats currently registered by the player.
Playlists must reference local media.
Opening a track or playlist in File Explorer brings the running player
for that profile to the front and replaces its queue. Portable copies
with separate profiles can run independently.

To change formats later, open **Settings → File types** (F9) or **More types** (F10).
Each checkbox updates **Open with** immediately for your Windows account.
Select **Default apps** to confirm default player changes in Windows.
Setup reads your current choices on the next upgrade. Standalone copies
register nothing automatically. If you enable formats from a standalone
copy, keep that EXE in place or clear the checkboxes before moving it.

To run a downloaded AppImage, check `uname -m` and pick the matching file.
For example, in a directory with just the desired x86-64 build, run
`chmod +x YarixAmp-*-Linux-x86_64.AppImage` and open it. Use the
`aarch64` file on ARM64. If FUSE is unavailable, pass
`--appimage-extract-and-run`. Portable mode writes beside the AppImage.
The AppImage advertises audio, video and playlist types to desktop integration tools.
Once integrated, use your file manager's **Open With** to select YarixAmp.
Launching the AppImage alone leaves system associations unchanged.
Opening local files or playlists again sends the selection to the running
player for the same profile and replaces its queue. Launching without files
leaves the queue alone. The desktop controls whether the window gets focus.
Portable copies in separate directories have independent profiles.

Source builds compile the bundled FFmpeg libraries once. Linux needs GNU
Make, a C compiler, Bash, tar, xz and NASM on x86-64. Windows needs Visual Studio C++ tools
and MSYS2 with make, diffutils, perl, tar and xz. Set `MSYS2_ROOT` if MSYS2
is outside `C:\msys64`. Packaged builds include the open codecs. AAC, H.264 and HEVC require system decoders.

The Linux AppImages target Ubuntu 24.04 or compatible systems with ALSA,
X11 or Wayland, libxkbcommon and DejaVu Sans. Use a desktop session with
an XDG file chooser portal for file dialogs. Windows uses the x64 MSVC
toolchain and NASM for TLS and video decoding. The Windows 1.0.0
download requires the [Microsoft Visual C++ x64 Redistributable](https://aka.ms/vc14/vc_redist.x64.exe)
if Windows reports a missing `VCRUNTIME140.dll`. New x64 MSVC builds link
the runtime statically.

For a source build run `cargo build --locked --release -p yarixamp-desktop`.
Use Python 3.11+ and `python3 scripts/package_desktop.py` (Windows
`python scripts/package_desktop.py`) to package the desktop in `build/`
and test the extracted executable in a disposable profile.
On Windows x64, use 64-bit CPython 3.12 and run
`py -3.12 scripts/package_windows.py` after packaging. The MSI builder
uses the Rust MSVC toolchain for its migration helper and the Windows-only module `msilib` from that version.
The installer and separate EXE are in `build/`.

On Ubuntu install `libasound2-dev libgstreamer-plugins-base1.0-dev pkg-config libxkbcommon-x11-0 fonts-dejavu-core
desktop-file-utils squashfs-tools curl xvfb xauth`. On x86-64 also install
`nasm` for the video reader. Check the build headers with
`pkg-config --cflags alsa gstreamer-app-1.0`. Cross-builds need the target
architecture's development files and pkg-config paths. The player loads
GStreamer at runtime only for system decoding. Run
`xvfb-run -a scripts/build_appimage.sh` on each Linux architecture.
The script verifies the downloads of appimagetool 1.9.1 and the 20251108
runtime by SHA-256, then tests the generated AppImage without FUSE.
Both Linux desktop packages include DejaVu Sans and its license. For a
standalone build, install DejaVu Sans or a compatible font available
through Fontconfig. No audio device is required for the window checks.

## Build and verify on macOS

Install stable Rust, the macOS SDK and CMake 3.21 or later. The first build
can fetch Cargo dependencies and the pinned projectM source archive.

```sh
./build.sh release
./build.sh test
./build.sh dmg
```

The release bundle is `build/YarixAmp.app`. The test command runs
the Rust workspace, native integration tests and a clean build in a temporary
directory. Run it from a logged-in desktop with a display. The disk image
uses a local ad hoc signature. Developer ID signing and notarization
are separate steps outside this workflow. Optional plug-ins build independently. See the
[developer kit](plugins/README.md) and [network audit](NETWORK.md).

### Verify a macOS release

From a clean checkout on a logged-in Mac with Python 3.11+, full Xcode,
CMake and stable Rust, run the workspace tests above. In a Python virtual
environment, run `python3 -m pip install --require-hashes -r scripts/dmg-requirements.txt`
and `python3 scripts/package_macos.py`. The manual GitHub Actions build runs
the same command. For a separate Intel build on Apple Silicon install the
`x86_64-apple-darwin` Rust target and add `--intel`. Test both packages on Intel.

The packager uses the locked dependencies and a new staging directory.
It checks the extracted signatures, helper permissions, architecture and
resources. On the host architecture it also checks the version, starts the
app, upgrades earlier settings and recovers damaged settings and session
files in disposable profiles.
Both the DMG and ZIP contain the same verified desktop and built-in engines. Install optional
plug-ins separately. Download `SHA256SUMS` from the same release.
Run `shasum -a 256` followed by the path to the DMG or ZIP and compare
the result with the entry for that exact filename. Stop if they differ.

The app is ad hoc signed and not notarized. Build timestamps and signatures can change
the checksum. Review the [release checklist](ROADMAP.md#phase-120--launch)
before distributing any archive.

## Visualization

YarixAmp ships with GOOM and its effects, the projectM engine for MilkDrop, and Advanced Visualization Studio
(Nullsoft's AVS 2.81d source, BSD, through the libavs fork) with six original YarixAmp presets. The app bundle
includes the libraries' licenses; GOOM and projectM also ship their matching source archives. Keys and settings of every
visualizer: [guide/visualizers.md](guide/visualizers.md).

For local MilkDrop presets use **Visualizers → Open Presets Folder**.
Optional packs include [Cream of the Crop](https://github.com/projectM-visualizer/presets-cream-of-the-crop)
and [original MilkDrop presets](https://github.com/projectM-visualizer/presets-milkdrop-original).
Keep their textures alongside the presets in the desktop MilkDrop folder.

## Credits and license

[YarixAmp](https://github.com/deemoun/yarixamp) is maintained by Dmitry Yarygin.
[MacAmp](https://github.com/alexrel/macamp) was created by AlexReL. Skin and behavior details were checked against
[Webamp](https://github.com/captbaritone/webamp). YarixAmp is independent of
MacAmp and the owners of the Winamp trademark.

[MIT](LICENSE) covers the original MacAmp code and YarixAmp changes.
Third-party components retain their own licenses. See the
[distribution audit](DISTRIBUTION.md) for notice coverage and open artwork questions.
