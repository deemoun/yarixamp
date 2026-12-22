# YarixAmp 1.0.0

YarixAmp is an independent fork of [MacAmp](https://github.com/alexrel/macamp) by AlexReL, used under the [MIT License](LICENSE). The [roadmap](ROADMAP.md) tracks the gradual move to a portable Rust core with a native Swift interface on macOS.

## Build and run

Install stable Rust with Cargo. Each launcher builds the current checkout in
release mode, including local edits. It never pulls changes from Git.

| Platform | Command | Requirements |
| --- | --- | --- |
| macOS Rust desktop preview | `./run.sh --gui song.flac` | Apple command line developer tools |
| macOS Swift desktop | `./run.sh` | See Build on macOS below |
| Linux CLI | `./run.sh music.m3u` | ALSA development files and pkg-config (`sudo apt install libasound2-dev pkg-config` on Debian or Ubuntu) |
| Windows CLI | `run.bat "C:\Music\song.mp3"` | MSVC Rust toolchain and Visual Studio C++ Build Tools |
| macOS CLI | `./run.sh --cli song.flac` | Apple command line developer tools |

For the Rust preview on macOS run `./run.sh --gui` or open
`build/YarixAmp Desktop.app` after building. Drop local files onto the window
or press **O** to replace the queue. **Space** toggles playback, **Z/B** skip
tracks, the arrow keys seek and adjust volume, **S/R** toggle shuffle and
repeat, **E/P** show the equalizer or playlist, and **D** cycles through 1x to 4x.
Click the clock to show remaining time. **Q** quits.

Drag a title bar to move a window. Drag the player to move attached windows
together, or drag a secondary window to detach it. Resize the playlist from
its lower-right corner. Right-click for the menu, **W** to fold the active
window, **A** to toggle always on top and **1–4** to select a scale.

Press **K** to choose a local WSZ or MSZ skin, drop one on any window or
pass it alongside audio files, e.g. `./run.sh --gui YarixAmp/Resources/base-2.91-hd.msz song.flac`.
Press **0** to restore the built-in skin. The Mac preview reads shaped
window regions and static or animated skin cursors. Windows retain their
logical size when the display scale changes. If a monitor disappears,
the player tries to bring unreachable title bars back onto a visible screen.

The Swift app remains the default for radio and plug-ins. Both launchers build
for the current Mac architecture. The Rust preview still supports an explicit
`./scripts/build_desktop.sh --universal` with both Darwin Rust targets installed.
See the [macOS performance comparison](PERFORMANCE.md) for measurements and reproduction steps.

### Rust audio setup

Press **U** or choose **Audio Setup** from the player menu or Preferences.
Use **Tab** or Up/Down to select a control and Left/Right to change it.
Click or drag a slider for larger changes. **Esc** closes the window.

- **Output** lists the system default and local playback devices. Use the
  arrows to choose one, then **Apply** or Enter on the output row. **F5**
  refreshes the list. Switching during playback reopens the current track
  at its position. A failed switch keeps the previous stream. When stopped,
  the device opens on Play. If a saved device is missing, choose System
  default, apply it and press Play. This only changes the player's output.
- **Visualization** switches between a 19-band spectrum with peak markers,
  waveform and off. Click the display under the time to cycle modes.
  The renderer reads the active skin's VISCOLOR palette.
- **Effects** adjust speed from 50% to 200%, pitch by up to 24 semitones
  either way and reverb with seven presets. The ten-band EQ stays on **E**.
- **Transitions** use 0 to 60 seconds of track time. Fade-in starts on the
  next load. Fade-out and automatic crossfade respond during playback.
  Crossfade replaces the outgoing fade when a successor exists and the
  current track is longer than twice the overlap. Manual skips are immediate.
  Leave all three at zero for gapless preloading of compatible tracks.
  **Reset effects** resets speed, pitch, reverb and transitions.

### Rust desktop settings and sessions

Press **comma** or choose **Preferences** from the right-click menu. In this
menu **S** toggles session restore and **R** toggles position restore. Both
start enabled. **I** imports settings and **E** exports a TOML file. Exports
include the absolute custom skin path, zoom, pinning, clock mode, audio
controls and restore preferences. The output device ID stays in the local
profile. Exports exclude it, the queue and the listening position.

On clean exit the preview saves `settings.toml` and `session.json` locally.
The session contains file paths, playlist labels, cue ranges, shuffle order,
current track, position and window layout. Reopening stays silent until
**Play** or **Space**. Opening media explicitly still starts playback.
**Stop** clears the resume point. Turning off session restore removes the
saved session on clean exit. Edit settings while the player is closed.

| Platform | Rust desktop profile |
| --- | --- |
| macOS | `~/Library/Application Support/YarixAmp Desktop/` |
| Linux | `$XDG_CONFIG_HOME/yarixamp-desktop/` or `~/.config/yarixamp-desktop/` |
| Windows | `%APPDATA%\YarixAmp Desktop\` |

For portable use run `./run.sh --gui --portable` each time or place an empty
`YarixAmp.portable` file beside the application. The profile lives in
`YarixAmp Desktop Data/` beside the executable or outside the macOS
`.app` bundle in its parent folder. Use a writable folder. Move the marker,
profile, application, music and skins together. Paths under that folder
are relative and other paths stay absolute. Profiles are independent.
If a profile is locked, unreadable or invalid, the preview warns and
disables saving for that run.

### Rust media library

Press **M** in the player or choose **Media Library** from its menu.
Use **Add folder** or drop local folders on the library window. Recursive
scans index MP3, FLAC, Ogg and WAV files. Use **F5** or **Rescan** after
adding files or editing tags. Unchanged tracks reuse cached metadata.
**Cancel** stops an unfinished scan before the database update. Unavailable
folders keep their entries. **Forget folder** removes its catalog entries
after confirmation and keeps tracks covered by other folders. It leaves
audio files and the playback queue intact.

Type in the library to filter by artist, title, album, genre or filename.
All words must match. **Cmd/Ctrl+F** selects the search text for replacement.
Prefix an expression with `?` to use the core query language, for example
`?genre HAS rock AND year >= 1990` or `?artist = "Glass Harbour" OR length > 300`.
Lengths are in seconds. **Save** stores the query for reuse across the whole
library. Select it in the sidebar to run it again. **Esc** clears the text
and closes the window when the search is empty.

Click a column heading to sort or reverse the order. Use Shift for ranges,
Cmd/Ctrl for separate rows and Cmd/Ctrl+A for all results. Double-click a
track or press **Enter** to replace the queue and play the selection.
**Shift+Enter** appends without starting playback. **Play all** and
**Enqueue all** use every matching track in the displayed order.

The desktop profile holds a separate `library.sqlite` with local paths,
tags, folder roots and saved searches. It follows portable mode. Opening
the library reads its index. Scans run only on request. Library data stays
out of settings exports and survives disabling session restore.

### Rust playlist editor

Press **P** to open the playlist. Drop files or folders onto the playlist
to append them. Dropping them onto the player replaces the list and starts
playback. Folder imports include local MP3, FLAC, WAV and Ogg files recursively.
The **ADD**, **REM**, **SEL**, **MISC** and **LIST OPTS** buttons open editing menus.

| Action | Shortcut in the playlist |
| --- | --- |
| Select a range or toggle individual rows | Shift-click or Cmd-click |
| Move selected tracks | Drag the rows or press Cmd+Up / Cmd+Down |
| Select all or remove selected rows | Cmd+A or Delete / Backspace |
| Sort by displayed title, reverse or remove duplicates | Cmd+T, Cmd+R or Cmd+D |
| Play a row | Double-click or Enter |
| Jump by title, artist or path | J, type a query, Tab for the next match, Enter to play |
| Add files, replace the list or save it | Cmd+L, Cmd+O or Cmd+S |
| Edit title and artist | F2 or Cmd+I, Tab to switch fields, Escape to cancel |

Ctrl also works in place of Cmd. Removing a row leaves the file on disk.
Removing the current track stops playback. **LIST ONLY** or Enter updates
the playlist label. Save to M3U, M3U8 or PLS to keep the displayed names
and segment boundaries. **WRITE FILE** or Cmd+Enter asks for confirmation
before replacing the audio file with a verified tagged copy. Segment edits
stay in the playlist.

### Rust CLI

The Rust CLI plays local MP3, FLAC, WAV and Ogg Vorbis files, including
M3U/M3U8, PLS, XSPF and CUE lists. Pass multiple paths, `--shuffle` or
`--repeat`. Type a command followed by Enter during playback. Use `p` to
pause or resume, `n` for next, `b` for previous, `s 30` to seek to 30 seconds
and `q` to quit. Use `--check` to decode once without opening an audio device.

For live radio, use `./run.sh --cli --stream "https://example.org/live.mp3"`
or `run.bat --stream URL`. Replace the example with a direct HTTP(S) audio URL.
Add `--check` to verify the initial decoded buffer without an output device.
Live playback supports pause, resume, effects and quit. Seeking, crossfade,
repeat, shuffle, playlist URLs and HLS are unavailable in this mode.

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
and MIDI timing. Playlist and library scans skip cover data. The macOS app
uses Rust to decode supported local mono and stereo files into queued PCM
buffers and to run fades, balance, the EQ, preamp, pitch shift and reverb.
Rust routes the Mac output through CoreAudio and computes FFTs for the main
display, AVS and spectrogram. The Rust mixer sums both file players and
decoded radio, computes transition gains per frame and applies master volume
after the visualizer tap. Rust converts supported PCM to the graph sample
rate on producer threads and drives a CoreAudio HAL output unit. The Mac
host uses AVAudioEngine for scheduling, format adaptation and variable speed.
One Rust graph orders mixing, built-in effects, the optional plug-in callback,
visualizer capture and master gain. The UI drains captured PCM while visible.
Native output remains available if the HAL unit cannot be opened at startup.

For internet radio the existing Mac network sessions handle ICY and HLS.
AudioFileStream splits packets. Rust decodes MP3, AAC-LC and Ogg Vorbis,
buffers stereo audio and starts playback after 750 ms. Other profiles can
use system codecs. Encrypted HLS and fMP4 can fall back to AVPlayer outside
the graph, with AVPlayer volume and no built-in DSP.
The Mac host also handles tag editing and plug-ins. Rust handles bookmark
edits and deduplication. The app keeps bookmarks in the existing session.json file.

```sh
./run.sh --cli --check scripts/fixtures/tone.flac
```

## Manual builds

In GitHub Actions, select **YarixAmp → Run workflow** and choose a branch.
Each successful platform job uploads a native CLI archive. The macOS job also
uploads separate Swift and Rust ZIPs for the runner architecture. Check
**Also build separate macOS Intel (x86_64) archives** to add a job that
cross-compiles the CLI and both apps and uploads a separate Intel artifact.
This option defaults to off. Pushes and pull requests test native builds
and decode fixtures on all three systems. The workflow does not publish releases.

## Build on macOS

Use full Xcode, CMake 3.21 or later and stable Rust with Cargo. The first
build downloads locked Cargo dependencies and the pinned projectM source.
Debug and Release use only the host Rust target by default.

```sh
cargo test --workspace --locked
./build.sh test
./build.sh run
./build.sh release
```

Open `YarixAmp.xcodeproj` and choose the YarixAmp scheme to build in Xcode.
The Rust build phase compiles the active architectures and links the static
library into the player. The standalone Swift test runner requires Apple Silicon.
If Command Line Tools are selected, set
`export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` in your shell.

## Separate profiles

YarixAmp starts with a fresh profile. It does not migrate MacAmp settings, playlists,
credentials, skins or installed plug-ins. The original files stay in place.

| Data | Location |
| --- | --- |
| Preferences and system registration | `com.deemoun.YarixAmp` |
| Session, playlists, library, skins and plug-ins | `~/Library/Application Support/YarixAmp/` |
| Media, plug-in and conversion caches | `~/Library/Caches/YarixAmp/` |

Both players can open the same music files. Tag edits and explicitly selected
default file handlers affect those files and macOS, respectively. Use the
[plug-ins built from this fork](plugins/README.md) for separate settings and
Keychain services. Third-party executables control their own storage.

**YarixAmp starts offline.** Enable Internet access in Preferences ▸ Setup to
use streams or servers. Press Refresh to load radio stations. Automatic refresh,
UPnP discovery and MusicBrainz CD lookup are separate opt-ins. See the
[network audit](NETWORK.md) for destinations, plug-ins and stored URLs.

Plug-ins run in an [App Sandbox prototype](NETWORK.md#app-sandbox-prototype).
To grant network access, enable the plug-in and select **Allow network when online
for this session** in its configuration. The permission includes listening ports.
Converters always run offline. Direct access to custom file locations may fail.

## Features

- **Main window, Equalizer and Playlist Editor** with magnetic docking, shade modes and Double Size (2x);
  interface scale of 100%, 150% or 200% for large and high-resolution displays.
- **Classic skins** support Winamp 2.x `.wsz` archives, 4x `.msz` archives and skin folders.
  The Rust core loads assets in memory and matches Cyrillic lettering to the skin's font colors.
  Both classic and HD versions of the base 2.91 skin are bundled. More skins are available
  in the [Winamp Skin Museum](https://skins.webamp.org).
- **Playback:** MP3, AAC/M4A, FLAC, WAV/AIFF, Ogg Vorbis/Opus, MP2, AU, MIDI; crossfade and fades,
  follows the system output device.
- **10-band equalizer** with preamp, presets and auto-load by genre; DSP effects (pitch/tempo, reverb).
- **Playlists:** M3U/M3U8, PLS, XSPF and CUE sheets, authentic shuffle/repeat, sort, Jump to File/Time, bookmarks.
- **Internet radio:** SHOUTcast and Icecast streams with live titles.
- **Audio CD:** play and rip to FLAC, ALAC, AAC, WAV or AIFF (Ogg Vorbis and MP3 with the FFmpeg plug-in),
  with M3U/PLS playlists of the rip.
- **Media Library** with local media, playlists, Internet Radio, your Subsonic server (Navidrome, Gonic, Airsonic) and UPnP / DLNA media servers such as a NAS, plus a **Video** window.
- **Visualizer:** spectrum and oscilloscope in the main window, full-screen Visualizer Studio, MilkDrop through projectM, What A Goom! 1.99.4, and Advanced Visualization Studio 2.81d with its editor.
- **Track Info** with ID3 tag editing, Winamp-style Preferences, About, context menus and the 2.95 hotkeys
  (on any keyboard layout), global hotkeys and media keys.
- **Plug-ins** include optional decoders, effects, lyrics, local statistics and server integrations.
  See the [guide](guide/README.md) and [developer kit](plugins/README.md).
  The original `.macampplugin` format and `MacAmpPlugin*` manifest keys remain supported.

## Visualization

YarixAmp ships with GOOM and its effects, the projectM engine for MilkDrop, and Advanced Visualization Studio
(Nullsoft's AVS 2.81d source, BSD, through the libavs fork) with 35 presets from the same release. The app bundle
includes the libraries' licenses; GOOM and projectM also ship their matching source archives. Keys and settings of every
visualizer: [guide/visualizers.md](guide/visualizers.md).

Download MilkDrop presets separately. In **Preferences ▸ Plug-ins ▸ Visualization**, choose
**Open presets folder** and extract the pack there. The folder is
`~/Library/Application Support/YarixAmp/Milkdrop`. Use [Cream of the Crop](https://github.com/projectM-visualizer/presets-cream-of-the-crop)
or the [original MilkDrop pack](https://github.com/projectM-visualizer/presets-milkdrop-original)
with its [texture pack](https://github.com/projectM-visualizer/presets-milkdrop-texture-pack).

Press **Tab** to switch Studio modes. In MilkDrop and GOOM, **L** opens the list, and the highlighted
preset or effect applies immediately. Close the list with **L**, **Return** or **Esc**.

AVS works as in Winamp 2.95: right-click its window for presets and the AVS Editor (also **Configure plug-in**,
⌥K). **Space** picks a random preset, **U** / **Y** step through them, **R** toggles random switching, and
F1–F12 or 0–9 load a hotkey preset (⌃ saves it). Its presets live in `~/Library/Application Support/YarixAmp/AVS`;
**Import presets...** copies `.avs` files or a whole Winamp `Plugins\avs` folder there.

## Credits and license

MacAmp was created by AlexReL. Skin and behavior details were checked against
[Webamp](https://github.com/captbaritone/webamp). YarixAmp is independent of
MacAmp and the owners of the Winamp trademark.

[MIT](LICENSE) covers the original MacAmp code and YarixAmp changes.
Third-party components retain their own licenses.
