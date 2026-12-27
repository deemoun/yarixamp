# YarixAmp Plug-in Developer Kit

Start with the [cross-platform SDK quick start](QUICKSTART.md) for Rust,
the two standalone examples and the desktop compatibility matrix. Run
`python3 scripts/package_plugin_sdk.py` from the repository root to assemble
the independent source archive and SHA-256 file locally.

Build new desktop plug-ins as `.yarixplugin` directories with a UTF-8
[manifest.json](template/manifest.json). On macOS, existing `.macampplugin` bundles
use the same API 1 protocol and can be installed unchanged. YarixAmp never loads third-party code into its own process:
executable plug-ins run as child processes and communicate over UTF-8 JSON Lines on stdin/stdout (or via CLI arguments
for audio/video converters).

Use the repository Cargo workspace to build the Rust examples. The standalone
validator runs without the player.

For explicit offline sessions on Windows and Linux, see the
[portable SDK instructions](SDK.md#offline-tools-on-windows-and-linux).

## What plug-ins can do on macOS

| Kind | Purpose | Executable? |
|---|---|---|
| `general` | React to playback/track/volume/settings events, send player commands, show notifications, set each track's level, declare skinned windows | Yes (JSON Lines child process) |
| `converter` | Decode extra audio/video formats or provide `ffmpeg`/`ffprobe` encoders for CD Ripping & Disk Writer | Yes (per-file CLI tool) |
| `avs-presets` | Install `.avs` visualizer preset packs | No |
| `milkdrop-presets` | Install `.milk` visualizer preset packs | No |
| `skins` | Install `.wsz` / `.msz` skin packs | No |

## Contents

- [SDK.md](SDK.md) — complete, self-contained specification (manifest, lifecycle, transport, all events/commands, errors,
  capabilities, limits, debugging, `converter` contract, and `plugin-check` script format)
- [contract.json](contract.json) — machine-readable contract (capabilities, manifest keys, events, commands, fields,
  types, ranges, limits, error codes)
- [tools/plugin-check](tools/plugin-check) — standalone validator ("YarixAmp in a box", Python 3 standard library only)
- [tools/figcraft_skin.py](tools/figcraft_skin.py) — the drawing kit YarixAmp's own plug-in window skins share (FigCraft vectors to `skin.png` / `skin@2x.png` / `skin@4x.png` / `skin.json`); optional, any PNG editor works
- [template/](template/) — ready-to-build Rust starter plug-in (`main.rs`, `build.sh`, `AGENTS.md`)
- [gen_sleep/](gen_sleep/) — complete small example (Sleep Timer: settings, a minute-by-minute countdown, transport commands, a skinned window with `skin_text`)
- [gen_jellyfin/](gen_jellyfin/) — Jellyfin music and playlists in the Library tree (`library.source`), selected song actions in the Playlist Editor (`menu.items`), playback through `track.resolve` and a playlist editor. See the [guide](../guide/plugins/jellyfin.md).
- [gen_plex/](gen_plex/) — Plex music libraries, playlists and search in the Library tree (`library.source`), sign-in in the browser from a `button` setting, and playback through `track.resolve` with a small relay that keeps the token out of the stream address. See the [guide](../guide/plugins/plex.md).
- [gen_library_example/](gen_library_example/) — Rust example of a plug-in section in the Library (`library.source`): folders, paging and search over a fixed catalog, its tracks played through `track.resolve` with covers; start here for a music server (Plex, Jellyfin...)
- [gen_notify/](gen_notify/) — smallest complete example (Notifications: `notify` on track and radio song changes)
- [gen_discord/](gen_discord/) — Discord Now Playing: the playing track as Discord Rich Presence over Discord's local socket (`track`, `state`, `seek`, `offline`, a self-test and a fake Discord in `build.sh`)
- [gen_record/](gen_record/) — Radio Recorder: saves the playing radio stream to a file per song (own `URLSession` connection, splits on `track` title changes, `text` and `checkbox` settings, a skinned window with REC and a live `skin_text` display)
- [gen_remote/](gen_remote/) — Remote: a web page on the local network to see and control YarixAmp from a phone (HTTP server, Server-Sent Events, access code, optional Tailscale access, `player.options`, `player.eq`, `playlist.read`, links and QR codes in Configure)
- [gen_replaygain/](gen_replaygain/) — ReplayGain: answers `prepare` with each file's level from its tags or an EBU R128 measurement, album gain for untagged albums (`track.gain`, `playlist.read`, session cache, background work)
- [dsp_enhancer/](dsp_enhancer/) — Enhancer: a DSP/Effect plug-in (`dsp`, `audio.process`) that changes the sound YarixAmp plays through a shared ring, with its own skinned window (`window.skin`, drawn in FigCraft)
- [dsp_sc/](dsp_sc/) — SHOUTcast Source: reads the `audio.process` ring without changing the sound, encodes MP3 with LAME (static, LGPL) and streams to SHOUTcast 1 / Icecast 2 with titles (`settings.secret` password, `settings.qr` status, fake servers in `build.sh`)
- [dsp_sps/](dsp_sps/) — Signal Processing Studio: a DSP/Effect plug-in that runs scripted presets (EEL2, linked in statically) over the `audio.process` ring, reads Winamp's `.sps` files, a skinned window whose labels come from the preset (`skin_text`), only the sliders a preset uses, centred, and its unused trigger keys turned off (`skin_set`), momentary keys (checkboxes the plug-in sets back) and a lines window listing the presets (`window.lines`, `window.controls`)
- [gen_autotag/](gen_autotag/) — Auto-Tag: fixes the playlist files' tags from MusicBrainz after the user checks what was found (`playlist.read`, `window.controls`, `tags.reread`, `tags.review`, confirmed desktop edits for MP3, FLAC and M4A)
- [gen_finder_tags/](gen_finder_tags/) — Finder Tags: an item in the playlist's right-click menu (`menu.items`) opens a lines window that follows the selection (`playlist.selection`) and watches the files (kqueue) of Finder's colour tags and the selected files' own (`window.controls`); a click puts a tag on every selected file or takes it off, written as Finder writes them; a self-test
- [gen_stats/](gen_stats/) — Listening Stats: counts plays into SQLite (`track`, `state`, a monotonic clock), a skinned window with a chart (`bar` columns, a set per period), the Top 10 with covers (`image`, JPEG thumbnails in the database) and play keys (`button`, `skin_click`, `enqueue` then `play` by `playlist.read`), batched `skin_set` changes; a self-test on a database in memory
- [gen_lyrics/](gen_lyrics/) — complete example with a window (Lyrics: skinned window, style settings, `track.file`, optional LRCLIB lookup, click-to-seek)

## Rust examples

The 18 first-party tools and Library Example build as `.yarixplugin` directories.
For Rust plug-ins, edit the adjacent `manifest.json` to change the package version.
The three converter builders in `scripts/build_*_plugin.sh` generate manifests
alongside their native tools. The optional MilkDrop pack is data only and
ships separately.

Most Rust examples use the Cargo workspace.
Their build scripts run the existing JSONL contract tests and package the
host architecture. Set `YARIXAMP_PLUGIN_UNIVERSAL=1` to include both Mac
architectures. The standalone template builds both Mac architectures by default.
Install both with `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

## Prerequisites

- Stable Rust and Cargo for Rust tools

- macOS 14+ with Xcode Command Line Tools (`xcode-select --install`): `lipo`, `codesign`, `strip`, `ditto`
- `python3` (for `tools/plugin-check`, uses only the standard library)

## macOS quick start (5 steps)

1. **Copy the template:**
   ```sh
   cp -R plugins/template plugins/my-plugin
   cd plugins/my-plugin
   ```
2. **Edit `manifest.json`** to set the ID, title, version, settings and required capabilities.
   Keep the tool filename in sync with the executable in `build.sh`. Change the package
   and ZIP names there.
3. **Write your plug-in logic** in `main.rs` (keep the blocking input loop, JSON output flushing, and `quit`
   handling).
4. **Build and verify without YarixAmp:**
   ```sh
   YARIXAMP_PLUGIN_CHECK=/path/to/plugins/tools/plugin-check ./build.sh
   ```
   (If you keep your copy inside `plugins/`, `../tools/plugin-check` is found automatically.)
5. **Install in YarixAmp:** double-click the generated `.yarixplugin` (or unzip from `build/`), confirm installation,
   and enable it in **YarixAmp → Plug-ins…**.

## For AI agents

If you are an AI coding agent asked to build a YarixAmp plug-in:

1. Read in this order:
   1. This `README.md`
   2. [SDK.md](SDK.md)
   3. [contract.json](contract.json)
   4. [template/AGENTS.md](template/AGENTS.md)
2. Pick only capabilities marked `"status": "stable"` in `contract.json` (never assume `"planned"` capabilities work).
3. Start from `template/` (or study `gen_sleep/`, `gen_notify/` and `gen_lyrics/` for idioms).
4. **"Done" means:**
   - On Windows and Linux, use `python3 tools/plugin-build template` and check the isolated host.
   - On macOS, `./build.sh` succeeds and produces a `.yarixplugin` with signed ARM64 and x86-64 tools and a distribution ZIP.
   - `tools/plugin-check` exits `0` with **zero `FAIL`** items on both the default session and any custom `--script`
     verification scenarios for your plug-in's features.
   - Idle CPU is near zero (no polling loops or unnecessary timers), stdout emits only valid JSON Lines, and `quit`
     exits cleanly in under 1 second.
