# YarixAmp Plug-in SDK

The macOS host accepts both `.yarixplugin` and `.macampplugin` directories.
Native executable plug-ins run in child processes. The independent WebAssembly
interface below uses an interpreter inside the player process.

For machine-readable definitions of every key, event, command, field, range, capability, error code, and limit, see
[contract.json](contract.json).

---

### WebAssembly EQ v1

This experimental interface requires a build-time opt-in. Use the same standalone `.wasm` on macOS, Windows, Linux and Android.
Export `yarix_eq_v1(i32, f32) -> f32`. A fresh interpreter calls the export
in order from 0 (preamp) through 10 (highest frequency). The second argument
is the current gain in dB. Return the proposed gain in dB. An invalid value
(non-finite or outside ±12), trap or exhausted budget discards the entire
preview. State can carry between bands only within that preview.

Use no imports, WASI or start function. Limits are 64 KiB of bytecode,
one 2 MiB memory, one table of up to 1,024 elements, recursion depth 64 and
100,000 Wasmi fuel units shared by all calls. The host handles installation
and consent. No native API 1 handshake, JSON manifest or audio callback is
involved. The interpreter runs on a worker within the application process.
See [Warmth](wasm/warmth.rs) and the build instructions in the SDK quickstart.

### Rust client and compatibility checks

The [Rust client](template/sdk/lib.rs) implements the API 1 handshake,
bounded JSON Lines input, settings and offline state, command validation and
flushing. The portable command enum covers both examples. Use `Host::send`
for extensions and validate those messages against the contract. See the
[track example](template/main.rs) and [controls example](template/transport/main.rs).
From the SDK directory run `python3 tools/plugin-build template` and
`python3 tools/plugin-build template/transport`. The SDK version, package
version, manifest format and host API are independent.

`python3 tools/plugin-check PATH --target windows-x64` checks the selected
general tool without executing it. Use `--portable` without `--target` to run
a **trusted local tool** with portable events. No user files or network
permissions are simulated by the portable profile. The checker executes
directly outside the player and cannot enforce isolation. Only the player
hosts enforce permissions. Android does not load desktop plug-in binaries.

In the player repository, extract the two example ZIPs into one directory
and set `YARIXAMP_TEST_SDK` to its absolute path. On Windows or Linux run
`cargo run --locked -p yarixamp-plugin-host --example check_isolation`.
On macOS set `YARIXAMP_TEST_APP` to a signed app and run
`cargo test --locked -p yarixamp-desktop signed_sdk_examples -- --ignored`.
Both probes use the offline host and leave the player's profile untouched.

### Offline tools on Windows and Linux

Use **Settings → Plug-ins → Install…** or start the desktop with
`--plugin /path/Example.yarixplugin` for one session. Provide the
same UTF-8 `manifest.json` as the [template](template/manifest.json).
Use kind `general`, API 1 and a standalone native tool up to 128 MiB.
For `"tool": "gen_myplugin"`, place the executable in the matching directory.

| Target | Relative executable |
|---|---|
| Windows x64 | `bin/windows-x64/gen_myplugin.exe` |
| Windows ARM64 | `bin/windows-arm64/gen_myplugin.exe` |
| Linux x64 | `bin/linux-x64/gen_myplugin` |
| Linux ARM64 | `bin/linux-arm64/gen_myplugin` |

Build the starter on the target with
`cargo build --release --locked --manifest-path plugins/template/Cargo.toml`.
Copy its executable from `plugins/template/target/release` and the template
manifest into the layout above. Only the selected executable is staged.
Use system libraries. No custom DLLs, package resources, DSP, converters or
network grants are available here. Managed installations receive saved
settings in `hello`, then `settings` and `button` events. Secret and QR fields
are transient. The CLI uses defaults and grants both playback permissions.
For managed tools, read and control permissions start off independently.
Expect `denied` for requests without the relevant grant.

The host advertises `player` and `errors`. It sends `hello` with `offline: true`,
then `track`, `state` and `volume` with read permission. Use `get` to refresh. Supported commands are
`play` without an index, `pause`, `stop`, `next`, `previous`, `seek`, `volume`,
`balance` and `status`. The status text appears in the native window title.
Commands use the API 1 limits. Missing platform isolation stops startup.

Run `cargo run --locked -p yarixamp-plugin-host --example check_isolation`
on Linux or Windows. This local probe checks loopback isolation, file and
environment privacy, command validation, a partial-line timeout and invalid
tool paths. It does not contact Internet services.

### Rust desktop compatibility on macOS

Check `hello.supports` at runtime. The desktop opens up to eight API 1 line
windows per tool and one custom sprite window. The native window frame and
control bars use AppKit. Line views use the player palette. Reopen windows
from **Plug-ins**. Layout updates are validated together. Windows remember
their panel anchor, size, position and visibility per installation.
Selection snapshots have a 60 KB budget. A partial selection has
`truncated: true`.
Library sources require both `library.source` and `track.resolve`. The server
browser follows up to 128 pages and 10,000 rows. Requests time out after
12 seconds, or two seconds for optional track info. Only an active grant
permits playback resolution, track info and HTTP(S) artwork requests. Server
rows last for the connection. Cache directories are temporary. Secret fields
use optional Keychain storage. See [network rules](https://github.com/deemoun/yarixamp/blob/main/NETWORK.md).
Studio reads enabled AVS and MilkDrop packs in place on next open.

## 1. Package layout, signing, installation, and removal

```text
Example.yarixplugin/
├── manifest.json
├── bin/
│   ├── macos-arm64/example-tool
│   └── macos-x64/example-tool
└── resources/
```

Use the [starter manifest](template/manifest.json). A minimal tool declares

```json
{
  "formatVersion": 1,
  "id": "org.example.timer",
  "title": "Timer",
  "version": "1.0",
  "kind": "general",
  "api": 1,
  "tool": "example-tool",
  "network": false
}
```

The extension selects a single manifest. Renaming a legacy directory does
not convert it. Use UTF-8 JSON up to 1 MiB. All packages require integer
`formatVersion` 1 and nonempty strings `id`, `title`, `version` and `kind`.
Use a stable reverse-DNS ID (up to 255 ASCII letters, digits, dots, hyphens
and underscores). On macOS, reusing an ID across formats prompts for replacement. Windows and Linux require removal before reinstalling.
The old copy remains active until confirmation. Replacement starts disabled
with fresh settings. No automatic migration or network grant occurs.

Keep packages within 512 MiB and 16 directory levels. The installer counts
files and directories, including the package root. It accepts 4,096 entries
for tools and 16,384 for AVS and MilkDrop preset packs. Both layouts reject
links and special files.

- **general / dsp** require `tool` and integer `api`. Optional fields are
  `network`, `requires`, `settings` and `playlistPages`. API 1 uses the existing
  events, settings and capabilities below. `network` defaults to false.
- **converter** supports `renderer`, `audioExtensions` and `trackExtensions`.
  The reserved open-codec FFmpeg package uses `com.yarixamp.plugin.ffmpeg`,
  `openCodecs: true`, `videoExtensions`, `audioExtensions`, `encoders` and
  `fileDescriptor`. Supply ffmpeg and ffprobe in each target directory and
  shared libraries in `bin/Frameworks`. Converters always run offline.
- **avs-presets / milkdrop-presets** provide only data under `resources/`.
  Tool skins use `resources/skin.json` and PNGs. Other kinds and unknown
  top-level keys are rejected. The field mapping is in
  [contract.json](contract.json) under `yarixplugin`.

Provide executable filenames only. The host selects the matching architecture
directory. A single target is sufficient for a platform-specific package.
Sign each tool, then zip the directory with its top-level name intact.
Run `tools/plugin-check` only on trusted code. It runs the local tool directly
for development, outside the player's sandbox. See [build steps](README.md).

### Legacy layout

The following plist field names remain valid for legacy packages. Their
corresponding JSON fields use the same API semantics.

```text
Example.macampplugin/
└── Contents/
    ├── Info.plist
    ├── MacOS/
    │   └── example-tool
    └── Resources/
```

- Executable names in `Info.plist` (`MacAmpPluginTool`, `MacAmpPluginRenderer`) are **filenames only** inside
  `Contents/MacOS/` — `/` is rejected.
- Tools must have the executable bit set (`chmod +x`), should be universal (`arm64` + `x86_64` via `lipo`), and should
  be ad-hoc signed:

  ```sh
  codesign --force --sign - "Example.macampplugin/Contents/MacOS/example-tool"
  codesign --force --deep --sign - "Example.macampplugin"
  ```

- **Distribution:** zip the bundle keeping its top-level `.macampplugin` folder:

  ```sh
  ditto -c -k --norsrc --noextattr --noacl --keepParent "Example.macampplugin" "Example-1.0.zip"
  ```

- Choose **YarixAmp → Plug-ins… → Install…** or drop
  a package onto the player. Review the requested access. The player stores
  a managed copy in the active profile's `Plug-ins` directory and tracks
  it in `plugins.json`. New and replacement packages start disabled.
- Choose **Remove…** in the same panel. This leaves the
  original package in place.

## 2. Plug-in kinds and manifest (`Info.plist`)

Common `Info.plist` keys:

| Key | Type | Required | Description |
|---|---|---|---|
| `MacAmpPluginKind` | string | Yes | One of `general`, `dsp`, `converter`, `avs-presets`, `milkdrop-presets`, `skins` |
| `MacAmpPluginTitle` | string | No | Label in the plug-in panel. Falls back to `CFBundleName`, then the identifier. |
| `CFBundleIdentifier` | string | No | Reverse-DNS identifier used for settings and window identity, defaults to bundle basename |
| `CFBundleShortVersionString` | string | No | Version string shown in About |

Other standard bundle keys (`CFBundleName`, `CFBundleExecutable`, `CFBundlePackageType`) are allowed and ignored by
YarixAmp. A `dsp` package is a General Purpose plug-in that may also change the sound (`audio.process`, section 4a): the
same keys, events and commands, managed in the same plug-in panel.

### Resource-only packs (`avs-presets`, `milkdrop-presets`, `skins`)

These bundles do not execute code:

- `avs-presets`: folders/files with `.avs` under `Contents/Resources/` are copied into the user's AVS preset folder
  (existing files are preserved).
- `milkdrop-presets`: folders/files with `.milk` under `Contents/Resources/` are copied into the user's MilkDrop preset
  folder (existing files are preserved).
- `skins`: `.wsz` / `.msz` files under `Contents/Resources/` are copied into the user's Skins folder (same-named skins
  are replaced).

---

## 3. General Purpose plug-ins (`general`)

### Manifest keys

```xml
<key>CFBundleIdentifier</key><string>com.example.yarixamp.my-plugin</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>MacAmpPluginKind</key><string>general</string>
<key>MacAmpPluginTool</key><string>my-plugin</string>
<key>MacAmpPluginTitle</key><string>My Plug-in 1.0 [gen_myplugin]</string>
<key>MacAmpPluginAPI</key><integer>1</integer>
<key>MacAmpPluginNetwork</key><false/>
```

| Key | Type | Required | Rules |
|---|---|---|---|
| `MacAmpPluginTool` | string | Yes | Non-empty executable filename inside `Contents/MacOS/`; must not contain `/` |
| `MacAmpPluginAPI` | integer | Yes | `1` (values `< 1` or non-integers reject the bundle; higher values install as incompatible: `needs a newer YarixAmp: API N`). The number changes only for an incompatible contract; new features arrive as capabilities |
| `MacAmpPluginNetwork` | boolean | No | Defaults to `false`; must be a strict boolean if present; shown during installation and in About |
| `MacAmpPluginRequires` | array of strings | No | Non-empty capability names required to run; non-array or empty strings reject the bundle; unknown/unsupported names mark the plug-in incompatible (`needs a newer YarixAmp: …`) |
| `MacAmpPluginSettings` | array of dicts | No | Setting descriptors drawn in Configure (see **Settings and Configure**) |

### Process lifecycle

1. Choose **Enable** in **YarixAmp → Plug-ins…**. Check the package
   status there if activation is unavailable.
2. The signed helper starts the tool offline. The host sends `hello` with
   the current settings. Network access requires a separate session grant.
3. Treat EOF as shutdown. The host can end the process group on disable,
   permission changes or exit. Save important state before shutdown.
4. The host retries a failed offline tool once. A second failure or a
   failure with network access disables it. Inspect the status before
   re-enabling it.

### Process environment

- YarixAmp runs the tool through a signed [App Sandbox helper](https://github.com/deemoun/yarixamp/blob/main/NETWORK.md#app-sandbox-prototype).
  Use absolute paths. HOME is a container directory and PATH contains system tools only.
  Use hello.cache for writable files. A track path does not grant access to the file.
- MacAmpPluginNetwork requests access. It defaults to false. The user must also grant
  permission with **Allow Network Once…**. Without the grant, the player
  refuses web enqueue, stream resolution and remote artwork requests.
- A role change restarts the process and can change its container home. Handle
  EOF promptly and restore state from the next hello event.
- `codesign` printing "replacing existing signature" during a build is harmless: the compiler can already sign its output.

### Transport (JSON Lines)

- **YarixAmp → plug-in (`stdin`):** one UTF-8 JSON object per line terminated by `\n`.
- **Plug-in → YarixAmp (`stdout`):** one UTF-8 JSON object per line terminated by `\n`, **flushed immediately**.
  Never write prose, banners, stack traces, or pretty-printed multi-line JSON to `stdout`.
- The desktop discards `stderr`. Use the standalone validator for diagnostics.
- **Keep draining `stdin`:** always read `stdin` until `{"event":"quit"}` or EOF, even if you ignore most events;
  otherwise unread bytes back up in YarixAmp's write queue.

---

## 4. Contract, capabilities, and `error` events

YarixAmp's plug-in contract follows six rules:

1. **Additive only.** Within API 1, YarixAmp only adds events, commands, fields, and capability names. Plug-ins must
   ignore unknown events and unknown fields; YarixAmp ignores unknown fields in commands.
2. **Named capabilities.** Working features are advertised in `hello.supports`. Inspect `hello.supports` at runtime and
   fall back cleanly when a capability is absent.
3. **Declare hard requirements upfront.** Put mandatory capabilities in `MacAmpPluginRequires`. Missing requirements
   produce `needs a newer YarixAmp: …` rather than runtime failures.
4. **Refusals always reply with `error`.** Malformed JSON, unknown commands, unsupported features, invalid arguments,
   missing targets, and limit violations return an `error` event (exceeding the 20 lines/sec command rate limit is
   dropped silently). Any command may include an optional `req` field (string up to **64 characters** or an integer),
   which YarixAmp echoes in `error`. An invalid `req` is ignored and omitted from `error` without rejecting an otherwise
   valid command.
   On the Rust desktop more than 64 lines in one second or a line over 1 MiB
   ends the process. Error replies are limited to ten per second.
5. **Nothing from a plug-in can crash YarixAmp.** All input is strictly validated (strict booleans, exact integers,
   bounded line sizes and collections).
6. **Zero idle CPU.** YarixAmp runs no polling timers; plug-ins must block on `readLine()` when idle and only schedule
   work while needed (e.g. while a window is shown or a deadline is armed).

### Stable capabilities (`hello.supports`)

| Capability | Provides |
|---|---|
| `player` | `hello`, `track`, `state`, `seek`, `volume`, `settings`, `quit` events; `play`, `pause`, `stop`, `next`, `previous`, `seek`, `fadeout`, `stop_after_current`, `volume`, `enqueue`, `status`, `get` commands |
| `settings` | `MacAmpPluginSettings` (`checkbox`, `text`, `choice`) and `setting` command |
| `settings.number` | Integer `number` setting (`min`, `max`, `default`) |
| `settings.qr` | Read-only `qr` setting: a value the plug-in sets, shown as selectable text and a QR code (since 0.14) |
| `settings.secret` | `secret` setting: a password the user types, kept encrypted outside `session.json`, dots in Configure (since 0.18) |
| `settings.button` | `button` setting: a push button in Configure, with a warning to accept first (`confirm`), `button` event (since 0.19) |
| `cache` | `hello.cache` per-plug-in cache directory |
| `radio.record` | Optional `stationURL` on radio track events after explicit network approval. No credentials, queries or fragments. |
| `track.file` | Local `file` path on `track` events |
| `errors` | `error` event and optional `req` correlation field |
| `window` | `window`, `window_show`, `window_hide` commands; `window_shown`, `window_hidden` events |
| `window.lines` | `window` with `content: "lines"`, `window_lines`, `window_select`, `window_style`, `window_click` |
| `notify` | `notify` command: a macOS notification shown by YarixAmp (since 0.14) |
| `track.gain` | `prepare` event and `gain` command: a plug-in sets each local file's level before it plays (since 0.14) |
| `playlist.read` | `playlist` event: the whole playlist, for plug-ins that require it (since 0.14) |
| `player.options` | `options` (shuffle, repeat) and `balance` events and commands (since 0.14) |
| `player.eq` | `eq` event and command: the EQ and its Auto on or off, its Presets menu (since 0.14) |
| `skin.colors` | `skin` event: semantic hex colour palette of the active skin (since 0.15) |
| `audio.process` | `dsp` plug-ins only: `audio_subscribe` / `audio_unsubscribe` commands, `audio_ready` / `audio_flush` events — the plug-in changes the sound YarixAmp plays (since 0.16) |
| `window.skin` | Its own skinned window from `Contents/Resources/skin.json`, its controls bound to the plug-in's settings; `skin_text` fills its text fields (section 4b, since 0.16) |
| `window.skin.layout` | `skin_set` moves, hides, turns off, fills and gives tooltips to controls of the skinned window in one line; `bar`, `image` and `button` controls of the plug-in's own, `skin_click` event (section 4b, since 0.19) |
| `window.controls` | `window_controls` and `window_set` commands, `window_control` event: buttons, text fields, checks and labels in bars above and below a lines window (section 6, since 0.18) |
| `tags.review` | After a user Apply action, propose up to ten edits for desktop confirmation. Requires playlist.read and tags.reread. |
| `tags.reread` | `reread` command: after the plug-in wrote a file's tags, the playlist reads them again (section 6, since 0.19) |
| `track.resolve` | `enqueue` of the plug-in's own `plugin://` entries, `resolve` event and `resolved` command: the plug-in gives an entry's stream each time it plays (section 6, since 0.19) |
| `library.source` | The plug-in's own section in the Library: `browse` and `search` events, `items` and `library_changed` commands; needs `track.resolve` too (section 6, since 0.19) |
| `playlist.selection` | `selection` event: the selected playlist entries, each time the selection settles, for plug-ins that require it (section 6, since 0.20) |
| `track.info` | `track_info` event and command: what the plug-in knows about one of its `plugin://` entries, for the File info box (section 6, since 0.20) |
| `menu.items` | `menu` command: items of the plug-in's own at the bottom of the playlist's item menu; `menu_click` event with the selected entries (section 6, since 0.20) |

### Reserved names (`planned` — returns `unsupported` today)

These capability, command, and content names are reserved for future YarixAmp versions. Sending them returns `error`
with `code: "unsupported"` (never `unknown_command`):

- **Capabilities:** `window.assets`, `window.surface`, `window.frame.none`, `window.resize`,
  `audio.tap`, `audio.mix`, `vis.data`, `playlist.edit`, `hotkeys`.
- **Commands:** `window_assets`, `surface_present`.
- **`audio_subscribe` streams:** `tap` and `mix` (`unsupported`; `process` is supported for `dsp` plug-ins).
- **`window.content` values:** `"controls"`, `"surface"` (`unsupported`; omitted or `"lines"` is supported; any other
  value returns `invalid`).

### `error` event

```json
{"event":"error","cmd":"window","req":"w1","code":"unsupported","message":"window content controls is not supported"}
```

- `cmd` is omitted when the line is not a JSON object or has no valid `cmd` string.
- `req` is included only when the command carried a valid `req` (string ≤ 64 characters or integer).
- Plug-ins that do not handle `error` simply ignore it, like any unknown event.

| Code | When returned |
|---|---|
| `unknown_command` | Command name does not exist in any status |
| `unsupported` | Reserved `planned` command or `window.content`, or capability disallowed for this kind |
| `invalid` | Malformed JSON, wrong field type, out-of-range value, bad URL, or invalid `window.id` / `window.content` |
| `not_found` | Unknown window ID or undeclared setting key |
| `limit` | Window count limit (`4`), line count limit (`2000`), or line byte limit (`1 MiB`) exceeded |
| `denied` | Action disallowed in the current state (reserved for runtime policy/permission refusals) |

### Events and commands at a glance

YarixAmp tells plug-ins what happens and, at a few fixed points, asks them (events). Plug-ins tell YarixAmp what to do
(commands). YarixAmp makes no decision for a plug-in and does not know what a plug-in is for: it carries out commands and
applies answers. A new feature belongs in a plug-in; YarixAmp gains at most a new general action.

Who gets what, and how often:

- Every running plug-in gets the player events (`track`, `state`, `seek`, `volume`, `options`, `balance`, `eq`,
  `settings`), each sent once, when
  that thing changes. There are no timers or periodic ticks: a plug-in that shows time (like Lyrics) computes it from
  the last `state`.
- A plug-in that does not need an event ignores it; most plug-ins answer nothing and only send commands when they
  decide to (Lyrics fills its window, Notifications sends `notify`).
- Questions go only to plug-ins that list their capability in `MacAmpPluginRequires` (today `prepare` for
  `track.gain` and `resolve` for `track.resolve`). Only for questions does YarixAmp wait, and only for a bounded time. Large data goes the same way: the
  `playlist` event only to plug-ins that require `playlist.read`.
- Data that changes continuously (spectrum, audio) will come by subscription at a rate the plug-in asks for; the
  names are reserved (`vis.data`, `audio.tap`). The sound itself goes to a `dsp` plug-in through shared memory, not
  through events (`audio.process`, section 4a).

**Events (YarixAmp → plug-in)**

| Event | Sent when | YarixAmp waits for |
|---|---|---|
| `hello` | The process starts (always first) | — |
| `track` | The current track changes, or a radio station reports a new song | — |
| `state` | Playback becomes `playing`, `paused` or `stopped` | — |
| `seek` | The user seeks | — |
| `volume` | The volume changes | — |
| `options`, `balance` | Shuffle or repeat, or the balance, changes | — |
| `eq` | The EQ or Auto is turned on or off, a slider moves, a preset is applied or saved | — |
| `settings` | A setting or `offline` changes | — |
| `playlist` | At start, on `get`, and once changes to the playlist settle; only to plug-ins that require `playlist.read` | — |
| `prepare` | Before a local file loads, and early for the file expected next; only to plug-ins that require `track.gain` | `gain` for that file, up to 0.3 s (nothing for the early one) |
| `resolve` | One of the plug-in's own `plugin://` entries is about to play; only to plug-ins that require `track.resolve` | `resolved` for that entry, up to 10 s |
| `track_info` | The user opens File info on one of the plug-in's own `plugin://` entries; only to plug-ins that require `track.resolve` | `track_info` for that request, up to 10 s |
| `browse`, `search` | The user opens the plug-in's section of the Library or one of its folders, or searches there; only to plug-ins that require `library.source` | `items` for that request, up to 10 s a page |
| `window_shown`, `window_hidden` | A plug-in window opens or closes | — |
| `window_click` | The user clicks a line in a plug-in window | — |
| `window_control` | The user presses a button in a plug-in window, presses Return in its text field or ticks its check | — |
| `skin_click` | The user presses a `button` control in the plug-in's skinned window | — |
| `button` | The user presses a `button` setting in Configure (and accepts its `confirm`) | — |
| `menu_click` | The user picks one of the plug-in's items in the playlist's item menu | — |
| `selection` | At start, on `get`, and once the playlist's selection settles; only to plug-ins that require `playlist.selection` | — |
| `audio_ready` | A `dsp` plug-in's ring is ready (after `audio_subscribe`, and again with a new ring when the format changes) | — |
| `audio_flush` | The user seeked: what the plug-in's filters remember belongs to the old position | — |
| `error` | YarixAmp refused a command | — |
| `quit` | The plug-in is about to stop | Exit promptly. Also handle EOF. |

**Commands (plug-in → YarixAmp)**

| Command | What YarixAmp does |
|---|---|
| `play`, `pause`, `stop`, `next`, `previous`, `fadeout` | The same as the main window buttons (`fadeout` = Stop with fadeout); `play` with `index` plays that playlist entry |
| `seek` | Moves playback to `seconds` |
| `stop_after_current` | Turns Stop after current on or off |
| `volume` | Sets the volume slider |
| `options`, `balance` | Turns shuffle / repeat on or off, sets the balance slider |
| `eq` | Turns the EQ or Auto on or off, applies a preset |
| `enqueue` | Adds a file, a stream or one of the plug-in's own `plugin://` entries to the end of the playlist |
| `status` | Shows a short text in the main window's song title |
| `get` | Sends `track`, `state`, `volume`, `options`, `balance` and `eq` again (and `playlist` to its readers) |
| `setting` | Saves one of the plug-in's own settings |
| `notify` | Shows a macOS notification (one per plug-in) |
| `gain` | Sets a file's level in dB; the answers of all plug-ins add up |
| `track_info` | Answers `track_info`: a `plugin://` entry's tags, format, size and cover |
| `resolved` | Gives the stream of the `plugin://` entry about to play (and its cover), or says why it can't |
| `items` | Gives a page of folders and tracks for a `browse` or `search`, or says why there's nothing |
| `library_changed` | The plug-in's Library section loads the folder shown again |
| `window`, `window_show`, `window_hide` | Declares, opens and closes a skinned window |
| `window_lines`, `window_select`, `window_style` | Fills a window with lines, highlights one, sets its font |
| `window_controls`, `window_set` | Puts buttons, text fields, checks and labels around a window's lines, changes one of them |
| `audio_subscribe`, `audio_unsubscribe` | A `dsp` plug-in takes the sound YarixAmp plays, or gives it back |
| `reread` | Reads a file's tags again into the playlist entries that play it |
| `menu` | Puts items of the plug-in's own at the bottom of the playlist's item menu |

### Fallback pattern

```text
if "window.controls" in hello.supports:
    put a search field and its button in the window (window_controls)
else:
    take the search text from a MacAmpPluginSettings text setting
```

---

## 4a. DSP/Effect plug-ins (`dsp`, `audio.process`)

A DSP/Effect plug-in changes the sound, like Winamp's `dsp_*.dll` (Enhancer, DFX). It is a General Purpose plug-in
with `MacAmpPluginKind` `dsp` and `audio.process` in `MacAmpPluginRequires`. Enable it in **YarixAmp → Plug-ins…**. Only one external DSP can be active at a time. Its settings appear in Configure as usual.

The sound goes through a **ring** in shared memory, never through stdin/stdout. YarixAmp's audio thread never waits for
the plug-in: a block it hasn't processed in time plays unchanged, so a slow, stuck or crashed plug-in can't stop the
sound.

```json
{"cmd":"audio_subscribe","stream":"process"}
{"event":"audio_ready","stream":"process","path":"…/audio-1.ring","rate":44100,"channels":2,"format":"f32","frames":65536,"latency":4410}
{"event":"audio_flush","stream":"process"}
{"cmd":"audio_unsubscribe","stream":"process"}
```

- Send `audio_subscribe` after `hello`. YarixAmp answers `audio_ready` when the sound starts, and again with a **new
  file** when the output format changes: map the new one, let go of the old. The file lives in `hello.cache`.
- `audio_flush`: the user seeked. Clear your filters' memory if it matters; nothing else to do.
- `audio_unsubscribe` gives the sound back. Quitting, crashing or being switched off does the same.
- Another `stream` (`tap`, `mix`) returns `unsupported` for now; a `general` plug-in gets `unsupported` for both commands.

**The ring file** (`mmap` it read-write, `MAP_SHARED`). Little-endian; offsets in bytes:

| Offset | Type | Field |
|---|---|---|
| 0 | UInt32 | magic `0x5244414D` (`MADR`) |
| 4 | UInt32 | version, `1` |
| 8 | UInt32 | sample rate, Hz |
| 12 | UInt32 | channels (1–8) |
| 16 | UInt32 | `frames`: frames in each half, a power of two |
| 20 | UInt32 | `latency`: frames between YarixAmp writing a block and playing it (0.1 s) |
| 64 | UInt64 | `written`: frames YarixAmp has written so far (only YarixAmp writes it) |
| 128 | UInt64 | `processed`: frames the plug-in has finished (only the plug-in writes it) |
| 4096 | Float32 × frames × channels | `in`: what YarixAmp plays, interleaved |
| 4096 + frames × channels × 4 | Float32 × frames × channels | `out`: what the plug-in gives back, same layout |

Frame number `n` (counting from 0 since the ring was made) is at index `n % frames` in both halves. The loop:

1. Read `written` (then a memory barrier); if it's more than `processed`, the frames `processed ..< written` are new.
2. For each new frame read `in`, write the changed frame to `out` at the same index. Don't change the number of frames:
   no tempo or pitch-by-resampling effects in version 1.
3. Memory barrier, then store `processed = written`.
4. Nothing new: sleep ~2 ms and look again. Only while `state` is `playing`; otherwise block on stdin as any plug-in.

You have `latency` frames of time: YarixAmp plays frame `n` once it has written frame `n + latency`, from `out` if
`processed` has passed it, else from `in`. If you fall more than a whole ring behind (the Mac slept), skip ahead.
The ring's `out` half only ever holds what you wrote, so keep the order: samples first, `processed` after.

The [Rust Enhancer](https://github.com/deemoun/yarixamp/blob/main/plugins/dsp_enhancer/main.rs) uses positional file access to
the same ring layout. Its build checks stereo width and bypass. The desktop
signed test verifies the actual samples exchanged with the helper.

## 4b. A skinned window of its own (`window.skin`)

Like DFX or MP3 Remix in Winamp, a plug-in can bring a window with its own drawing, the same under every player skin.
Put `skin.json`, `skin.png` and, for Retina screens, `skin@2x.png` (exactly twice the size) and/or `skin@4x.png`
(exactly four times, sharp at Double Size) in `Contents/Resources`; YarixAmp draws the sharpest one there is.
YarixAmp draws the window and handles the mouse; every control is one of the plug-in's settings, so the plug-in hears
a moved slider as an ordinary `settings` event. There is nothing to send. While the plug-in runs, the window is listed
with the plug-in's windows in the main menu, where the user opens and closes it (turning the plug-in on doesn't open
it). Use **Configure…** for settings and **Show** to reopen the window.
The window docks beside the player and remembers
whether it was open; it closes when the plug-in is turned off.

Coordinates are 1x points from the top left; sprites are `[x, y]` (or `[x, y, width, height]`) in `skin.png`.

```json
{
  "version": 1, "image": "skin.png", "size": [275, 116], "background": [0, 0], "title": "YarixAmp Enhancer",
  "titleInactive": [0, 142, 275, 14],
  "controls": [
    {"type": "slider", "setting": "bass", "rect": [88, 22, 120, 11], "thumb": [0, 116, 7, 11],
     "thumbPressed": [7, 116], "fill": [14, 116]},
    {"type": "toggle", "setting": "power", "rect": [229, 21, 26, 26], "on": [134, 116], "pressed": [160, 116]},
    {"type": "choice", "setting": "output", "value": "Headphones", "rect": [216, 94, 52, 12], "on": [186, 128]},
    {"type": "close", "rect": [264, 3, 9, 9], "pressed": [238, 116]},
    {"type": "text", "id": "left", "rect": [12, 20, 150, 16], "color": "#ffb000", "size": 13, "bold": true,
     "align": "center", "text": "OFF"}
  ]
}
```

| Control | Setting | Sprites |
|---|---|---|
| `slider` | `number` (its `min`...`max`) | `thumb` (required, with its size), `thumbPressed`, `fill`: the lit track, the size of `rect`, shown from the low end up to the thumb; `track`: the unlit track, the size of `rect`, under it (draw the track here rather than on the background when `skin_set` moves or hides the slider). Vertical when `rect` is taller than wide (0 at the bottom). The wheel steps it. |
| `toggle` | `checkbox` | `on` (required, the size of `rect`), `pressed`, `disabled` (while `skin_set` has turned it off) |
| `choice` | `choice`, with the `value` it picks | `on`, `pressed`, `disabled` |
| `close` | none | `pressed`; hides the window |
| `bar` (since 0.19) | none: `id` | `fill` (required): the lit bar, the size of `rect`, shown from the low end up to its level; `track`: the unlit one under it. Vertical when `rect` is taller than wide (0 at the bottom). `value` 0–1 to start with; the plug-in sets it with `skin_set` (a chart's columns, a meter) |
| `image` (since 0.19) | none: `id` | none: a picture the plug-in sends with `skin_set` (a cover), drawn filling `rect` and cut to it; draw its frame on the background |
| `button` (since 0.19) | none: `id`, `title` for VoiceOver | `pressed`, `disabled`; draw it up on the background. A click sends `{"event":"skin_click","id":"play1"}`: a key that does something rather than keeps a setting (Play on a list's row) |
| `text` | none | none: lettering the plug-in fills with `skin_text` (below). `id` (1–32 letters, digits, `_`, `-`, unique), `color` `#rrggbb`, `size` 4–40 points, `align` `left` / `center` / `right`, `bold`, `text` shown until the plug-in sends its own. One line, vertically centred, cut with "…" when too long. |

`{"cmd":"skin_text","id":"left","text":"23 MIN"}` sets a text control (up to 200 characters; an empty string clears
it); YarixAmp redraws only the window, not the player's marquee as `status` does, so send it as often as the text
changes (a countdown once a minute). An unknown `id`, or no skinned window, answers `not_found`. The text is not saved:
send it again after `hello`.

`{"cmd":"skin_set","controls":[{"setting":"slider4","visible":false},{"setting":"trig2","enabled":false},{"setting":"slider1","at":[60,48]},{"id":"name1","at":[41,98],"text":"Width"}]}`
(capability `window.skin.layout`, since 0.19) lays the window out by what its controls mean now, such as an effect
with two sliders out of four: each item names the controls of a `setting`, or a text control by `id`, and gives any of
`at` (the new top left, `[x, y]` in skin points; the size stays, it must stay inside the window, and the setting must
have one control), `visible` (`false`: not drawn, not clicked, hidden from VoiceOver), `enabled` (`false`: still drawn,
a toggle, choice or button with its `disabled` sprite, but the mouse, the wheel and VoiceOver can't change it), `tip` (the
tooltip under the mouse, up to 200 characters, which VoiceOver reads as the control's help; `""` takes it away: a chart's
column can say its day and numbers) and, with `id`, `text` (as `skin_text`), `value` (a bar's level, 0–1) or `image` (an image control's picture: a PNG or JPEG as
base64, up to 256 KB and 512 pixels a side; `""` takes it away). Everything is checked before anything changes: a bad item answers `invalid`, an unknown
setting or id `not_found`, and nothing changes. Send a whole change in one line, texts included: it shows at once,
where lines one by one show bit by bit under the rate limit. Like `skin_text`, it is not saved: send it again after
`hello`.

The background is `size` at `background`; draw controls in their off state there. Anywhere that isn't a control moves
the window. `titleInactive` (optional, `[x, y, width, height]`) is the title bar unlit: YarixAmp draws it at the window's
top left over the background while the window isn't focused, as it dims the player's title bars (Settings → Display → Dim inactive title bars); keep the close key's place the same in both. `size` is on the playlist's steps, so the window lines up with the player's when docked beside or under them: width 275 + 25·n, height 58 + 29·n (58, 87, 116, 145, 174...; the main window and the equalizer are 116; `tools/plugin-check` fails another size, YarixAmp still shows it); at most 1000 points a side, at most 200 controls (100 before 0.19), each inside the window and every sprite inside
the image. Use `tools/plugin-check` to find invalid skins. A DSP/Effect plug-in should cover every setting
you want changeable (the check warns about the rest); a General Purpose one keeps them all in Configure too. `window_shown` / `window_hidden` arrive with `"window": "@skin"`. VoiceOver reads the controls by their
settings' titles.

Enhancer's and Sleep Timer's skins are drawn in FigCraft: each `skin/build_skin_in_figcraft.py` writes the sheet,
`skin.json` and the editable `.figcraft`, with the shared pieces (chassis, keys, wells, the FigCraft steps) in
`tools/figcraft_skin.py`. Its title bar (pin stripes, nameplate, title keys, `titleInactive`) is the same code the
YarixAmp Graphite player skin draws its own title bars with, so the plug-in windows match it. Sleep Timer (`gen_sleep`) is the small example with `text` and `skin_text`.

---

## 5. Events: YarixAmp to plug-in

### `hello` (always first)

```json
{"event":"hello","api":1,"version":"1.0.0","offline":false,"cache":"/Users/example/Library/Caches/YarixAmp/Plugins/example-session","settings":{"greeting":"Hello"},"supports":["player","settings","settings.number","cache","track.file","errors","window","window.lines","notify","track.gain","playlist.read","settings.qr","player.options","player.eq"]}
```

- `api` (int): echoes the plug-in's declared `MacAmpPluginAPI`.
- `version` (string): YarixAmp version string.
- `offline` (bool) is true unless the user grants network access for this run.
  Treat a missing flag as offline. Stop network requests, reconnects and LAN
  listeners when offline. Keep local and cached functionality available.
- `settings` (object): current values for keys declared in `MacAmpPluginSettings`.
- `supports` (array of strings): stable capability names this YarixAmp offers, in table order.
- `cache` (string): temporary writable directory for this process. Use the supplied path
  and expect a new directory after a restart.

### `track`

```json
{"event":"track","url":"/Music/Album/Song.mp3","file":"/Music/Album/Song.mp3","title":"Song","artist":"Artist","album":"Album","duration":245.2,"index":4,"stream":false}
```

- `url` (string): local path for files, or URL for streams / Subsonic tracks / plug-ins' `plugin://` entries.
- `file` (string, optional): local filesystem path when a local copy exists (regular file or downloaded Subsonic cache
  file); omitted otherwise.
- `title` (string), `artist` (string), `album` (string, optional). Any of them may be empty: an untagged file has an
  empty `artist` and its file name as `title`; a radio stream has its playlist title (station name or URL) as
  `title` and usually an empty `artist`. Do not build "artist - title" without checking for empty parts.
- `duration` (number): track duration in seconds (`0` if unknown).
- `index` (int): 1-based playlist index.
- `stream` (bool): `true` for radio streams, `false` for local files and Subsonic tracks. A `plugin://` entry is a
  stream while its `duration` is `0`.
- `bitrate` (int, kbps), `sampleRate` (int, Hz), `channels` (int, `1` mono, `2` stereo), since 0.14: the format of the
  loaded track, what the main window shows; present only while this track is the one loaded (a track selected while
  stopped before it ever played has none). A stream reports the kHz its server announced (`sampleRate` 44000 or 22000).

A radio stream sends `track` again, with the same `url` and `index`, whenever its station reports a new song title
(ICY / HLS metadata); `title` and `artist` then hold the song. YarixAmp may also repeat an unchanged `track`, so compare
with the last one you handled before acting on it.

### `state`

```json
{"event":"state","state":"playing","position":12.5}
{"event":"state","state":"paused","position":38.0}
{"event":"state","state":"stopped","position":0}
```

Sent only when playback state changes. There are no periodic position ticks: compute elapsed time locally from a
monotonic clock while `state == "playing"`.

**Ordering.** `track` and `state` are independent notifications: when a new track starts they can arrive in either
order, and moving to the next track may pass through a short `stopped`. `track` alone does not mean playback started
(YarixAmp also sends it for a track selected while stopped). Keep the last of each and derive what you show from both;
if a brief `stopped` matters (for example you clear a file on stop), apply it only when no `state: playing` follows
within a moment.

### `seek`, `volume`, `options`, `balance`, `eq`, `settings`, `quit`

```json
{"event":"seek","position":90.0}
{"event":"volume","value":55}
{"event":"options","shuffle":true,"repeat":false}
{"event":"balance","value":-20}
{"event":"settings","offline":true,"settings":{"timer":"30 minutes","action":"Pause"}}
{"event":"quit"}
```

- `seek`: `position` (number ≥ 0, seconds).
- `volume`: `value` (int `0`–`100`).
- `options` (capability `player.options`): `shuffle` and `repeat` (bool), both always present. Repeat is on or off,
  as in Winamp 2.95.
- `balance` (capability `player.options`): `value` (int `-100` left … `0` centre … `100` right).
- `eq` (capability `player.eq`): `on` (bool), `auto` (bool, the AUTO button: a preset by the track's genre), `presets` (array of the names in the equalizer's Presets menu:
  built-in, then saved ones, each once), and `preset` (string, the preset the sliders match now: a saved one first,
  then built-in, then `Flat`; absent when they match none), `preamp` and `bands` (the preamp and the 10 band sliders,
  60 Hz to 16 kHz, in dB from -12 to 12, tenths; to draw the curve). YarixAmp keeps no chosen preset, as Winamp:
  `preset` names what the sliders show, however they got there. Sent only when a field changes: a slider drag sends
  one event per tenth of a dB, like `volume`.
- `settings`: sent whenever any declared setting or `offline` changes. It is always a **full snapshot**: every key
  declared in `MacAmpPluginSettings`, with the default for keys the user never changed (the same holds for
  `hello.settings`).
- `quit`: sent before stopping; exit promptly with code `0`.

### `playlist`

On the Rust desktop set the Boolean Info.plist key
`MacAmpPluginPlaylistPages` and require `playlist.read` to receive all pages.
Each line is at most 64 KiB. The zero-based `offset` starts at zero for
each replacement. Append consecutive `tracks` until `more` is false.
`total` counts all rows and `index` remains one-based across pages.
Without the key the desktop sends the first page automatically. Request
another page with `{"cmd":"get","offset":500}` using the actual number
of tracks received. Older hosts send a single snapshot without offsets.
The desktop uses opaque URLs and shares playlist file paths only with
gain or tag reread tools.

```json
{"event":"playlist","tracks":[{"url":"/Music/Album/01.flac","title":"Intro","artist":"Band","duration":61.5,"index":1,"stream":false,"file":"/Music/Album/01.flac"},
                              {"url":"http://radio.example/stream","title":"Radio","artist":"","duration":0,"index":2,"stream":true}]}
```

- Capability `playlist.read`; sent only to plug-ins that list it in `MacAmpPluginRequires` (a playlist can hold tens of
  thousands of entries).
- `tracks`: every entry in playlist order, with the fields of `track` (`index` counts from 1, so `track.index` points
  into it). Durations and titles fill in while YarixAmp reads tags in the background, so the event comes again.
- Sent after `hello` / `track` / `state` / `volume`, in reply to `get`, and once changes settle: a burst of changes
  (adding a folder, tags being read) goes out as one event 0.5 s after its first change. It is always the whole list.

### `window_shown`, `window_hidden`, `window_click`

```json
{"event":"window_shown","window":"lyrics"}
{"event":"window_hidden","window":"lyrics"}
{"event":"window_click","window":"lyrics","line":1}
```

- `window_shown` / `window_hidden`: sent when the user opens/closes the window, hides/unhides (`⌘H`) or
  minimizes/restores YarixAmp, or when a previously open window is restored on `window` declaration. Do window work only
  while shown.
- `window_click`: zero-based `line` index clicked by the user.

### `skin_click` (`window.skin.layout`, since 0.19)

```json
{"event":"skin_click","id":"play1"}
```

- A `button` control of the plug-in's skinned window was pressed (the mouse released over it, or VoiceOver's press);
  `id` is the control's. A button turned off with `skin_set` sends nothing.

### `window_control`

```json
{"event":"window_control","window":"search","id":"go","values":{"q":"health","hd":true}}
```

- Sent when the user presses a button, presses Return in a text field or ticks a check (`window.controls`). `id` is that
  control's.
- `values` holds every text field's text and every check's state, by control id, so a plug-in never has to follow
  typing. Text fields report nothing while the user types.

---

## 6. Commands: plug-in to YarixAmp

Every command may optionally include `"req"` (string ≤ 64 chars or integer) for `error` correlation.

### Transport & player commands

```json
{"cmd":"play"}
{"cmd":"play","index":4}
{"cmd":"pause"}
{"cmd":"stop"}
{"cmd":"next"}
{"cmd":"previous"}
{"cmd":"fadeout"}
{"cmd":"seek","seconds":90.0}
{"cmd":"stop_after_current","on":true}
{"cmd":"volume","value":40}
{"cmd":"options","shuffle":true}
{"cmd":"options","repeat":false}
{"cmd":"balance","value":0}
{"cmd":"enqueue","url":"file:///Music/Song.mp3"}
{"cmd":"enqueue","url":"https://example.test/live.mp3"}
{"cmd":"status","text":"Sleep timer: 30 min"}
{"cmd":"get"}
{"cmd":"setting","key":"timer","value":"Off"}
```

- `play`: without `index`, the Play button. With `index` (integer `>= 1`, the number from `track.index` or
  `playlist`, since 0.14), plays that playlist entry, as a double-click in the playlist does; no such entry returns
  `not_found`. YarixAmp 0.13 ignores `index`, so a plug-in that needs it requires `player.options` (same version).
- `seek`: `seconds` finite number `>= 0`.
- `stop_after_current`: `on` strict boolean (same flag as `⌃V`).
- `volume`: `value` finite number `0`–`100`.
- `options` (capability `player.options`): `shuffle` and/or `repeat`, strict booleans; at least one. The main window
  buttons follow, and an `options` event comes back.
- `balance` (capability `player.options`): `value` finite number `-100`–`100`, rounded; a `balance` event comes back.
- `eq` (capability `player.eq`): `on` and/or `auto` (strict bools) and/or `preset` (a name from the `eq` event; a
  saved preset wins over a built-in one with the same name); at least one. The equalizer window follows as if clicked,
  and an `eq` event comes back when something changed. An unknown preset name answers `not_found`.
- `enqueue`: `url` string — only an existing, non-directory `file://` URL, an `http://` / `https://` URL, or the
  plug-in's own `plugin://` entry with optional `title`, `artist` and `duration` (capability `track.resolve`, below).
  The Rust desktop accepts local file URLs only for existing playlist paths.
  Web and plug-in URLs need a per-run network grant. They stay in memory and
  cannot replace a different active source. Enqueue does not start playback.
  A resolver can enqueue its own entries without declaring `library.source`.
- `status`: non-empty string shown temporarily in the main window marquee (truncated to 200 characters).
- `skin_text` (capability `window.skin`): `id` of a `text` control in the plug-in's `skin.json`, `text` string
  (truncated to 200 characters); `not_found` without such a control (section 4b).
- `skin_set` (capability `window.skin.layout`, since 0.19): `controls` array of `{setting | id, at?, visible?, enabled?,
  tip?, text?, value?, image?}`; moves (`at` `[x, y]`), hides, turns off, gives tooltips to (`tip`) and fills (`text`, with `id`)
  controls of the skinned window, all or nothing; `invalid` / `not_found` (section 4b).
- `get`: replies with current `track` (if any), `state`, `volume`, `options`, `balance` and `eq`, and `playlist` to plug-ins
  that require `playlist.read`.
- `setting`: updates one of the plug-in's own declared keys (`not_found` if undeclared, `invalid` if wrong type or out
  of range), saves it, refreshes an open Configure window, and returns a `settings` event.

### Tag review

The desktop accepts one `review_tags` command within five seconds of a user
click on the window control named `apply`. Send an `items` array containing
one to ten objects with a local `file` and six `fields` strings in title,
artist, album, year, track and total order. Empty optional strings preserve
existing values. Each file must occur once in the playlist and must be a
whole MP3, FLAC or M4A file. The host requests native confirmation, stages
and verifies edits independently and returns `tag_results.saved` in order.
An empty array means cancellation or invalid input. No helper gains write
access.

### Tags read again (`tags.reread`, since 0.19)

```json
{"cmd":"reread","url":"/Music/Album/Song.mp3"}
```

- YarixAmp reads tags only when a file is added (and on the playlist's **Read extended info on selection**). A plug-in
  that wrote a file's tags sends `reread` with the file's absolute path (`track.file`, `playlist[].file`), and every
  playlist entry that plays that file shows the new artist and title; the playing one updates the main window's title
  too. A CUE track keeps its name from the sheet.
- No playlist entry plays the file: `not_found`. A path that doesn't start with `/`: `invalid`.
- The playlist changes, so plug-ins that require `playlist.read` get a `playlist` event once the rereads settle.
- YarixAmp writes nothing: writing the tags is the plug-in's job (the [Auto-Tag](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_autotag/) example writes ID3v2,
  FLAC Vorbis comments and M4A iTunes tags). Each `reread` is one command: keep under the 20 commands a second.

### Playlist menu items and selection (`menu.items`, `playlist.selection`, since 0.20)

```json
{"cmd":"menu","items":[{"id":"tags","title":"Finder Tags..."}]}
```

```json
{"event":"menu_click","id":"tags","tracks":[{"url":"/Music/Song.mp3","file":"/Music/Song.mp3","title":"Song","artist":"Band","duration":200,"index":3,"stream":false}]}
```

- `menu` replaces all of the plug-in's items; `[]` removes them. They sit at the bottom of the playlist's item menu
  (right-click on an entry), after a separator, below Winamp's own items; several plug-ins' items go by plug-in title.
- Each item: `id` unique among the plug-in's items, 1–64 characters of `A-Z a-z 0-9 _ -`; `title` non-empty,
  truncated to 80 characters. At most **8** items (more: `limit`); one bad item refuses the whole command (`invalid`)
  and the items sent before stay.
- `menu_click` comes when the user picks one: `tracks` are the selected entries in playlist order, with the fields of
  `track` (a right-click on an entry that wasn't selected selects it first). A stream has no `file`; for a file, `url`
  is its path (`file` of a Subsonic or media server track is YarixAmp's cached copy, not the user's file).
- The items go when the plug-in stops; send `menu` again after each `hello`. YarixAmp shows the items and passes the
  selection on, nothing more: what an item does is the plug-in's. Keep titles in Winamp's style ("Finder Tags...",
  with "..." when the item opens a window).
- A window that should follow the selection (the tags of the entry clicked now) requires `playlist.selection`: the
  `selection` event comes when the plug-in starts, on `get`, and 0.15 s after the first change of a burst of clicks or
  arrow keys, with the same `tracks` (empty when nothing is selected).

```json
{"event":"selection","tracks":[{"url":"/Music/Other.mp3","file":"/Music/Other.mp3","title":"Other","artist":"Band","duration":180,"index":4,"stream":false}]}
```

### Notifications

```json
{"cmd":"notify","title":"Song","text":"Artist"}
```

- `notify` (capability `notify`): YarixAmp shows a macOS notification under its own name and icon. `title` is a
  non-empty string, `text` an optional string; both are truncated to 200 characters.
- macOS asks the user once whether YarixAmp may send notifications; if they decline, `notify` does nothing.
  Notifications appear only while YarixAmp is not the active app. Each plug-in keeps one notification: a new one replaces
  it, and YarixAmp removes it from Notification Center when the plug-in is disabled or stops, or when YarixAmp quits
  (Stop and Pause leave it).
- Put `notify` in `MacAmpPluginRequires` if notifications are the plug-in's purpose: YarixAmp 0.13 does not have it.

### Track gain

```json
{"event":"prepare","url":"/Music/Album/Song.flac"}
{"cmd":"gain","url":"/Music/Album/Song.flac","db":-7.25}
```

- `prepare` (capability `track.gain`): sent before a local file loads, only to plug-ins that list `track.gain` in
  `MacAmpPluginRequires`. `url` is the file's path: a CUE track's whole file, the original of a converted file, a
  Subsonic track's cached copy. Streams get no `prepare`.
- Answer every `prepare` with `gain` for the same `url`, `db` a number from -60 to 60; send `0` when you have nothing
  to say. YarixAmp waits up to 0.3 s for all such plug-ins, so the track starts at its level, crossfades included. An
  answer that comes later still applies, as a step in volume, and the plug-in log notes the delay.
- When a track starts, YarixAmp also sends `prepare` for the local file expected next (playlist order, or the shuffle
  order while it is known) and does not wait: a plug-in that needs seconds to get ready has the whole current track.
  Answer it like any `prepare`. When that file loads YarixAmp asks again and waits as usual.
- A plug-in enabled while a local file plays gets `prepare` for that file right after `hello`; its answer applies to
  the playing track at once.
- `gain` may also come unasked for any of the last 8 files YarixAmp asked about (for example after the user changes a
  setting, or once a slow answer is ready): the level of the playing track follows at once. Since the next file is asked
  about early, re-answer all recent files, not only the last one. `gain` for a file with no recent `prepare` returns
  `not_found`.
- YarixAmp adds up the answers of all plug-ins: below 0 dB a track gets quieter, above it louder, up to +20 dB (a larger
  sum plays at +20). YarixAmp does not know the file's peaks: a plug-in that raises a track keeps it from clipping (for
  example, no higher than its peak allows). The user's volume slider never moves. A plug-in that is disabled,
  uninstalled or stops for good no longer counts, and the playing track goes back to what the others said.

### Entries resolved when they play (`track.resolve`, since 0.19)

For music whose web address expires, or carries a key that doesn't belong in a saved playlist: the playlist keeps the
plug-in's own entry, and YarixAmp asks for the real address each time the entry plays.

```json
{"cmd":"enqueue","url":"plugin://com.example.yarixamp.music/track/42","title":"Song","artist":"Artist","duration":245.2}
{"event":"resolve","url":"plugin://com.example.yarixamp.music/track/42"}
{"cmd":"resolved","url":"plugin://com.example.yarixamp.music/track/42","stream":"https://cdn.example.test/42.m4a?expires=1765900000"}
{"cmd":"resolved","url":"plugin://com.example.yarixamp.music/track/42","error":"Sign in first: YarixAmp, Plug-ins, Configure"}
```

- Put `track.resolve` in `MacAmpPluginRequires`: without it `plugin://` entries are refused and nothing is asked.
- The entry is `plugin://`, the plug-in's own `CFBundleIdentifier`, then any item name of yours (percent-encoded).
  Another plug-in's id or an entry without an item returns `invalid`. `title` (the item's name if left out) and `artist`
  are what the playlist shows, cut to 200 characters; YarixAmp doesn't replace them with the file's tags. `duration`
  (seconds) shows until the entry plays, then the file's own length does; leave it out for a live stream.
- The entry is saved with the playlist, so it can play weeks later or after a restart: keep in the item all you need to
  find the track again, and nothing secret.
- Treat the item as untrusted: a playlist file from elsewhere can name any `plugin://` entry of yours, so check it
  before you ask your service about it.
- Answer every `resolve` with `resolved` for the same `url`: `stream`, an `http://` or `https://` URL, or `error`, a
  short reason shown to the user. YarixAmp waits up to 10 s (a track still playing goes on meanwhile); then, or when the
  plug-in isn't running, the entry doesn't play and the main window says why. An answer YarixAmp no longer waits for (too
  late, or the user picked another track) returns `not_found`; ignore it.
- A file in a format macOS plays (MP3, Apple Lossless / M4A, FLAC, WAV, AIFF, CAF) on a server that takes `Range` requests plays
  like a file: its length, seeking, crossfade and an end. Anything else plays like a radio station: no length, no
  seeking, and YarixAmp connects again when the connection ends, so a song would start over.
- YarixAmp asks once per play, not on a seek or after a pause: give an address that outlives the track. No headers can be
  added; put a key in the URL. With `offline: true` nothing is asked.
- With the stream, `art` may give an `http://` or `https://` address of the track's cover: the Album Art window shows it.

### File info for the plug-in's entries (`track.info`, since 0.20)

File info (⌥3) can't read a `plugin://` entry's file, so it asks the plug-in. It shows the playlist's title, artist and
length at once, and adds the answer when it comes.

```json
{"event":"track_info","request":3,"url":"plugin://com.example.yarixamp.music/track/42"}
{"cmd":"track_info","request":3,"title":"Song","artist":"Artist","album":"Album","year":2019,"genre":"Dream Pop","track":3,"disc":1,"duration":245.2,"format":"FLAC","bitrate":912,"sampleRate":44100,"channels":2,"size":27954112,"path":"/music/Artist/Album/03 Song.flac","art":"https://cdn.example.test/42.jpg"}
```

- It comes to a plug-in that has `track.resolve` in `MacAmpPluginRequires`; nothing more to require. An older YarixAmp
  never asks, and a plug-in that doesn't answer loses nothing but the details.
- Send what you know: a field left out isn't shown, or stays as the playlist has it. `year`, `track`, `disc`,
  `bitrate` (kbps), `sampleRate` (Hz), `channels` and `size` (bytes) are whole numbers. One bad field refuses the answer.
- If signed out or disconnected, answer `error` with a short reason.
- `path` is text for the user, where the file is on its server. Never an address with a key.
- `art` is the cover, as in `resolved`; without it the box shows the one given when the entry last played.
- The box is read-only for these entries. Check the item first, as for `resolve`.

### The plug-in's section of the Library (`library.source`, since 0.19)

For a music service or server: the plug-in gets its own entry in the Library tree while it runs, named by its title
without "YarixAmp", the version and tool ("Plex" for `YarixAmp Plex 1.0 [gen_plex]`). YarixAmp draws its folders and tracks the way it draws
a media server's, with Search, Play, Enqueue and Play all; the plug-in only answers what's in a folder.
[gen_library_example/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_library_example/) is a complete small one to start from: a fixed catalog, paging, search,
and streams with covers from a local folder.

```json
{"event":"browse","request":7,"folder":"","offset":0}
{"cmd":"items","request":7,"items":[{"folder":"lib/1","title":"Music"},{"folder":"pl/9","title":"Road trip"}]}
{"event":"browse","request":8,"folder":"pl/9","offset":0}
{"cmd":"items","request":8,"more":true,"items":[{"url":"plugin://com.example.yarixamp.music/track/42","title":"Song","artist":"Artist","album":"Album","duration":245.2}]}
{"event":"browse","request":9,"folder":"pl/9","offset":1}
{"event":"search","request":10,"query":"beatles","offset":0}
{"cmd":"items","request":10,"error":"Sign in first: YarixAmp, Plug-ins, Configure"}
{"cmd":"library_changed"}
```

- Put both `library.source` and `track.resolve` in `MacAmpPluginRequires`: the tracks are your own `plugin://` entries
  and play through `resolve` (above). Without both, nothing is asked and `items` is refused.
- `browse` names a `folder` id from one of your earlier answers, or `""` for the top of your section (libraries,
  playlists...). `search` carries what the user typed; it comes once typing stops.
- Answer each with `items` for the same `request`: `items`, a list of folders and tracks, or `error`, a short reason
  shown on the page. A folder is `folder` (your id, up to 1000 characters) and `title`; a track is `url`, your own
  `plugin://` entry, with `title`, `artist`, `album` and `duration` (seconds), as `enqueue` takes them. Folders show
  above the tracks, in your order. One bad item refuses the whole answer, and the page says so.
- Paging: with `more: true` YarixAmp asks again for the same folder or search with `offset`, the count it already has,
  until `more` is false, a page is empty, or it holds 10,000 items. Each answer may come up to 10 s after its event;
  then the page says the plug-in didn't answer. An answer YarixAmp no longer waits for (the user opened another folder)
  returns `not_found`; ignore it.
- Play and Enqueue on a folder (its right-click, or your section's in the tree) ask for it, then for each of its
  subfolders in turn, the same `browse` events, up to 10,000 tracks; a folder id met twice is asked once. A big top
  folder means many requests, so keep your top to libraries and playlists.
- Since 0.20 the tree shows your top's folders under your section's name, as Subsonic's playlists: clicking one opens
  it, double-click plays it, right-click has Play and Enqueue. YarixAmp asks for the top (`browse` with `""`) while the
  Library is open and again after `library_changed`; an `error` there leaves the section without branches. A folder
  with tracks lists its subfolders only as high as they need, so a lone `..` takes one row.
- `library_changed` loads the folder the user sees again: send it after a sign-in or when a playlist changed.
- Folder ids and items come back to you as they are: treat them as untrusted, as `resolve`'s entries. YarixAmp asks
  with `offline: true` too; answer with an `error` if you need the network.

### Window commands

Skinned windows use YarixAmp's `GEN.BMP` frame, magnetic docking, shared scale, Always On Top, Escape / `⌃F4` close, and
Dock minimize/restore. Position and visibility are persisted by `<plugin id>.<window id>`; newly declared windows start
closed. Each declared window automatically gets a checkable toggle item in the main **Window** menu and the Winamp
context menu (beside Album Art, ordered by plug-in title).

```json
{"cmd":"window","id":"lyrics","title":"Lyrics","height":290}
{"cmd":"window_lines","window":"lyrics","lines":["One more time","We're gonna celebrate"]}
{"cmd":"window_select","window":"lyrics","line":1}
{"cmd":"window_select","window":"lyrics","line":null}
{"cmd":"window_style","window":"lyrics","font":null,"size":10,"align":"left"}
{"cmd":"window_show","window":"lyrics"}
{"cmd":"window_hide","window":"lyrics"}
```

- `window`: declares or updates a window.
  - `id`: non-empty string, ≤ 64 characters, ASCII letters/digits/`_`/`-` only (`^[A-Za-z0-9_-]+$`; no dots).
  - `title`: non-empty string (truncated to 80 characters).
  - `height`: finite positive number, clamped to `116`–`1000` logical px and snapped to Winamp's 29 px vertical grid.
  - `content`: optional; omitted or `"lines"` is supported; `"controls"` / `"surface"` return `unsupported` (controls go
    around a lines window: `window_controls`); anything else returns `invalid`.
  - Sending `window` again with an existing `id` updates its title and height.
- `window_lines`: replaces the scrollable line list rendered in `PLEDIT.TXT` skin colors (`lines`: array of strings,
  at most **2,000** items — exceeding returns `limit`; each line truncated to **500** characters).
- `window_select`: highlights zero-based integer `line` (or clears selection with `null`) and scrolls it to center.
- `window_style`: updates `font` (name string or `null` = skin playlist font; unknown names fall back to skin font),
  `size` (integer `7`–`24`), and/or `align` (`"left"`, `"center"`, `"right"`).
- `window_show` / `window_hide`: opens or closes a declared window (`not_found` if unknown).

### Window controls (`window.controls`, since 0.18)

A lines window can have a bar of controls above its list, below it, or both, laid out like the Media Library's
"Search:" row and its buttons. Winamp 2.9 gave its plug-ins the same: `wa_dlg.h` skinned the buttons, edit boxes,
check boxes and static text of a plug-in's own dialog with the skin's `GENEX.BMP`. YarixAmp draws them the same way, in
the skin's `GENEX.BMP` colours and button art.

```json
{"cmd":"window_controls","window":"search","controls":[
  {"id":"label","type":"label","text":"Search:"},
  {"id":"q","type":"edit","text":""},
  {"id":"go","type":"button","text":"Search","width":50},
  {"id":"hd","type":"check","text":"HD only","value":false,"bar":"bottom"}]}
{"cmd":"window_set","window":"search","id":"go","enabled":false}
{"cmd":"window_set","window":"search","id":"q","text":""}
```

- `window_controls`: replaces all of a window's controls (at most **16**; more returns `limit`). `[]` removes the bars.
  Each control:
  - `id`: unique in the window, ≤ 32 characters, `^[A-Za-z0-9_-]+$`.
  - `type`: `button`, `edit` (a one-line text field), `check` or `label`.
  - `text`: a button's, check's or label's caption, or an edit's content (truncated to 200 characters).
  - `value`: a check's state (default `false`); on any other type it returns `invalid`.
  - `enabled`: default `true`.
  - `width`: optional, integer `8`–`1000` skin pixels. Without one, an edit takes the room left in its bar and the
    others fit their text.
  - `bar`: `"top"` (default) or `"bottom"`.
  - Controls sit left to right in the order sent. Each bar is 21 px tall and comes out of the list's height.
- `window_set`: changes one control's `text`, `value` (checks only) and/or `enabled`. With none of them, or `value` on
  another type, it returns `invalid`; an unknown `id` returns `not_found`.
- Send `window_controls` once when you declare the window, then change single controls with `window_set`: sending
  `window_controls` again replaces what the user typed.
- Answers arrive as `window_control` events (section 5).

---

## 7. Limits

| Limit | Value | On overflow |
|---|---|---|
| Command rate | `20` lines / `1 s` per process | Excess lines dropped silently |
| `error` reply rate | `10` events / `1 s` per process | Excess `error` events suppressed (still logged) |
| Max input line size | `1,048,576` bytes (1 MiB) | `error` with code `limit` |
| Shutdown timeout after `quit` | `1 s` | Process terminated (`SIGTERM`) |
| `req` string length | `64` chars | `req` omitted; command still runs |
| `status` text length | `200` chars | Truncated |
| `resolved` answer to a `resolve` | `10 s` | The entry doesn't play |
| `track_info` answer to a `track_info` | `10 s` | File info keeps what the playlist knows |
| `items` answer to a `browse` or `search` | `10 s` a page | The page shows the error |
| Items of one folder or search | `10,000`, every page together | YarixAmp stops asking |
| Folder id length (`items`) | `1000` chars | `error` with code `invalid` |
| Items in the playlist's item menu (`menu`) | `8` per plug-in | `error` with code `limit` |
| Windows per plug-in | `4` | `error` with code `limit` |
| Window `id` length | `64` chars (`^[A-Za-z0-9_-]+$`) | `error` with code `invalid` |
| Window `title` length | `80` chars | Truncated |
| Window `height` | `116`–`1000` logical px | Clamped & snapped to 29 px grid |
| `window_lines` count | `2,000` lines | `error` with code `limit` |
| `window_lines` item length | `500` chars | Truncated |
| `window_style` font `size` | `7`–`24` | `error` with code `invalid` |
| Controls per window (`window_controls`) | `16` | `error` with code `limit` |
| Control `id` length | `32` chars (`^[A-Za-z0-9_-]+$`) | `error` with code `invalid` |
| Control `text` length | `200` chars | Truncated |

---

## 8. Settings and Configure

`MacAmpPluginSettings` is an optional array of dicts in `Info.plist`. YarixAmp draws them with Win32-style controls in
Configure and persists values automatically. Keys must be non-empty and unique.

| `type` | Value type | Required keys | Validation |
|---|---|---|---|
| `checkbox` | boolean | `key`, `title`, `type`, `default` | `default` is a strict boolean |
| `text` | string | `key`, `title`, `type`, `default` | `default` is a string |
| `choice` | string | `key`, `title`, `type`, `default`, `choices` | `choices` is a non-empty `[string]` containing `default` |
| `number` | integer | `key`, `title`, `type`, `min`, `max`, `default` | strict integers with `min <= default <= max` |
| `qr` | string | `key`, `title`, `type`, `default` | `default` is a string (usually empty); needs `settings.qr` |
| `secret` | string | `key`, `title`, `type`, `default` | `default` must be `""`; needs `settings.secret` |
| `button` | none | `key`, `title`, `type` | `confirm`, optional, a non-empty string; needs `settings.button` |

Configure shows each setting as a label (`title`) and a control in one row, without a help text field: keep titles
short (about 30 characters) and explain details in your README. A `text` value may be saved empty; treat an empty value
as "use the default" when that makes sense.

A `qr` setting is for the user to read, not to edit: the plug-in fills it with `setting` (for example a link to open on
a phone), and Configure shows the value as text that can be selected and copied, with a QR code below when the value
is a link (contains `://`; other text, such as a message that the port is busy, shows alone). The value shows only
while the plug-in is enabled; send it at start and whenever it changes. Put `settings.qr` in `MacAmpPluginRequires`: YarixAmp 0.13 does not know the type and refuses the
whole bundle.

Use a `secret` field for passwords and include `settings.secret` in
`MacAmpPluginRequires`. Leave its default empty. Configure masks the field.
The host keeps it in memory unless the user selects **Remember in macOS
Keychain**. The tool receives its value in `hello` and `settings`. Never log
the value or return it in a `setting` command.

A `button` setting is an action, not a value: Configure shows a push button titled `title` (end it with "..." when it
asks first), enabled while the plug-in runs, and a press sends `{"event":"button","key":"reset"}`. With `confirm`,
YarixAmp first shows that text in a warning with OK and Cancel, and only OK sends the event: give one to a button that
deletes something ("Delete all listening history? This can't be undone."). A button is never in `hello` or `settings`,
and `setting` refuses its key. Put `settings.button` in `MacAmpPluginRequires`: YarixAmp 0.18 and older refuse the bundle.

```xml
<key>MacAmpPluginSettings</key>
<array>
  <dict>
    <key>key</key><string>enabled</string>
    <key>title</key><string>Enable notifications</string>
    <key>type</key><string>checkbox</string>
    <key>default</key><false/>
  </dict>
  <dict>
    <key>key</key><string>prefix</string>
    <key>title</key><string>Prefix</string>
    <key>type</key><string>text</string>
    <key>default</key><string>Now playing:</string>
  </dict>
  <dict>
    <key>key</key><string>action</string>
    <key>title</key><string>Action</string>
    <key>type</key><string>choice</string>
    <key>default</key><string>Stop</string>
    <key>choices</key>
    <array><string>Stop</string><string>Pause</string></array>
  </dict>
  <dict>
    <key>key</key><string>size</string>
    <key>title</key><string>Size</string>
    <key>type</key><string>number</string>
    <key>min</key><integer>7</integer>
    <key>max</key><integer>24</integer>
    <key>default</key><integer>10</integer>
  </dict>
</array>
```

---

## 9. Converter plug-ins (`converter`)

A `converter` plug-in adds audio or video formats that macOS AVFoundation cannot open natively. YarixAmp runs the tool
per file and caches the converted output under `Caches/YarixAmp/Converted/`.

### Manifest keys

| Key | Type | Required | Description |
|---|---|---|---|
| `MacAmpPluginKind` | string | Yes | `"converter"` |
| `MacAmpPluginTitle` | string | No | Line shown in **YarixAmp → Plug-ins…** |
| `MacAmpPluginRenderer` | string | No | Executable filename in `Contents/MacOS/` (no `/`). When omitted, both `Contents/MacOS/ffmpeg` and `Contents/MacOS/ffprobe` must exist and be executable |
| `MacAmpPluginAudioExtensions` | array of strings | No | Lowercase audio extensions without dot (e.g. `mod`, `xm`, `wma`) |
| `MacAmpPluginVideoExtensions` | array of strings | No | Lowercase video extensions without dot (e.g. `mkv`, `avi`) |
| `MacAmpPluginEncoders` | array of strings | No | Output extensions (e.g. `ogg`, `mp3`) supported by bundled `ffmpeg` for CD Ripping and Disk Writer |
| `MacAmpPluginTrackExtensions` | array of strings | No | Multi-song container extensions (e.g. `nsf`, `gbs`) whose `--info` reports `tracks=N` |

If `Contents/Resources/SOURCE.txt` is present, its first line is appended to the plug-in's About text.

### Mode A: Custom renderer (`MacAmpPluginRenderer`)

YarixAmp invokes the renderer in two modes (with `stdin` attached to `/dev/null`):

1. **Metadata probe (`--info`, always first argument):**
   ```text
   <tool> --info [--track N] <input>
   ```
   - `--track N` (1-based) is passed only for a song inside a `MacAmpPluginTrackExtensions` container (`file#track=N`).
   - On the Rust desktop, declare each multi-song extension in both audio and
     track extensions. Report 1 to 512 songs. Each response must fit in 64 KiB.
     The desktop allows 60 seconds for metadata across one input file.
   - Print UTF-8 `key=value` lines to `stdout` and exit `0`:
     ```text
     duration=142.500
     title=Song Title
     artist=Composer Name
     tracks=4
     ```
   - `duration` (decimal seconds) is required for YarixAmp to accept the info response; `title`, `artist`, and `tracks`
     (integer, defaults to `1`) are optional.
   - Return non-zero if the file cannot be inspected; YarixAmp falls back to the filename and `0:00` until playback.

2. **Audio render to WAV:**
   ```text
   <tool> [--track N] <input> <output.wav>
   ```
   - Write a standard little-endian PCM WAV (e.g. 44.1 kHz, 16-bit, stereo) to `<output.wav>`. YarixAmp passes a
     `.partial.wav` path and moves it into cache only after exit `0`.
   - Optionally print `progress=<0.0...1.0>` lines to `stdout` (flushed) while rendering; YarixAmp displays conversion
     progress in the marquee.
   - On error, exit non-zero. Do not rely on the player forwarding stderr.
   - YarixAmp sends `SIGTERM` if the user presses Stop or switches tracks; exit promptly without leaving temp files.

### Mode B: Bundled `ffmpeg` + `ffprobe`

When `MacAmpPluginRenderer` is omitted, `Contents/MacOS/ffmpeg` and `Contents/MacOS/ffprobe` are required (shared
libraries may sit in `Contents/Frameworks/` with `@executable_path/../Frameworks` install names):

- **Probe:** `ffprobe -v error -print_format json -show_streams -show_format <input>` — returns JSON with `streams`
  (`index`, `codec_type`, `codec_name`, `height`, `disposition.attached_pic`) and `format` (`duration`, `tags`).
- **Audio conversion:** `ffmpeg -nostdin -y -v error -i <input> -map 0:a:0 -vn -sn -c:a flac -map_metadata 0 -progress pipe:1 -nostats <output.partial.flac>`
- **Video conversion:** `ffmpeg -nostdin -y -v error -i <input> ... -progress pipe:1 -nostats <output.partial.mp4>` —
  copies `h264`/`hevc`/`vp9`/`av1` video (otherwise encodes with `h264_videotoolbox`), copies
  `aac`/`mp3`/`ac3`/`eac3`/`alac` audio (otherwise encodes `aac` 192k), converts text subtitles to `mov_text`, and
  reads `out_time_us=<microseconds>` from stdout for progress.
- **Encoders (`MacAmpPluginEncoders`):** when `"ogg"` or `"mp3"` is declared, CD Ripping and Disk Writer call `ffmpeg`
  with `-c:a libvorbis` or `-c:a libmp3lame` and `-b:a <kbps>k`, and tag output files using `-map 0 -c copy -metadata key=value`.

---

## 10. Debugging and testing without YarixAmp

### Diagnostics

Check the package status in **YarixAmp → Plug-ins…**. The desktop discards
tool stderr. Reproduce protocol errors using the standalone validator with
test inputs. Keep secrets and private paths out of diagnostic messages.

### Standalone validator (`tools/plugin-check`)

Use [tools/plugin-check](tools/plugin-check) (Python 3 standard library only) to validate a trusted `.yarixplugin` or `.macampplugin` without
launching YarixAmp:

```sh
# Standard package + session + behavior + idle CPU check (general plug-ins)
plugins/tools/plugin-check "My Plugin.yarixplugin"

# Run with a custom verification script and offline mode
plugins/tools/plugin-check "My Plugin.yarixplugin" --script self-check.jsonl

# Point side effects at a scratch path and test the online path (default is offline: true)
plugins/tools/plugin-check "My Plugin.yarixplugin" --env MY_PLUGIN_OUTPUT=/tmp/out.txt --online

# Validate a converter plug-in (optionally probing a sample file with --info)
plugins/tools/plugin-check "My Converter.yarixplugin" --file sample.mod
```

`plugin-check` validates:
1. Package layout, JSON or legacy plist fields against [contract.json](contract.json),
   local tool signatures, architecture and required capabilities.
2. Standard session: sends `hello` (with `supports` and, on macOS, a temporary `cache`), `track`, `state`, `volume`, `settings`,
   `window_shown`/`window_hidden` (if any window is declared), an `error` event, an unknown future event, and `quit`;
   every stdout line is checked against `contract.json` (command name, field types, ranges, limits, `req`).
3. Behavior: exits ≤ 1 s after `quit` and after EOF on stdin, emits only JSON Lines on stdout, stays within 20
   lines/sec, and uses near-zero CPU during a 3-second idle window.
4. Network note: if `MacAmpPluginNetwork` is `true`, prints a `WARN` noting that network isolation cannot be enforced
   without a sandbox and must be verified manually with `offline: true`.

Exit code is `0` when there are no `FAIL` items and non-zero on any `FAIL`.

Only run trusted tools and scenario files. The child inherits your environment
and can have real side effects. On macOS the checker sets a temporary
`CFFIXED_USER_HOME` for Foundation. This does not restrict file or network
access. The standard session requests offline behavior by default. The
macOS profile accepts `--online` to test a network grant. The builder runs
each adjacent `check*.jsonl` as a scenario.

### Custom `--script` format (JSON Lines)

A `--script` file contains one JSON object per line. Each line is one of:

- **Event to send to the plug-in:** any object with `"event"` (e.g. `{"event":"track", ...}`). String values may use
  placeholders `${CACHE}` (temp cache dir), `${FIXTURES}` (directory passed via `--fixtures` or script directory), and
  `${WORK}` (temp scratch dir).
- **Wait for a matching command:** `{"expect": { ... }, "timeout": 3.0}` — reads commands from the plug-in until one
  matches every key/value in `expect` (exact equality; use `"$any": true` to require key presence or `"$ne": value` to
  skip intermediate messages such as `"Loading lyrics..."`). Optional `"forbid": true` fails if a matching command
  arrives within `timeout`.
- **Pause before next step:** `{"sleep": 1.2}` — sleeps `N` seconds while continuing to read and validate stdout.
- **Create a temporary fixture file:** `{"write_file": "${WORK}/song.lrc", "content": "[00:01.00]Line\n"}` — creates a
  file before sending subsequent events.
- **Check a file the plug-in writes:** `{"expect_file": "${WORK}/now-playing.txt", "content": "Artist - Song\n",
  "timeout": 3.0}` — waits until the file exists with exactly this `content` (or, with `"contains": "…"`, includes the
  text). Point the plug-in at a scratch path with `--env` (for example `--env MY_PLUGIN_OUTPUT=/tmp/my-plugin-check.txt`)
  and check that same path.

---

## 11. Examples

- **Starter template:** [template/](template/) — minimal Rust plug-in (`main.rs`, `build.sh`,
  `AGENTS.md`). Keep the SDK tools and contract alongside the template.
- **Quick Volume:** [transport](template/transport/main.rs) handles button events and permission denial.
  The remaining examples live in the main repository.
- **Sleep Timer:** [gen_sleep/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_sleep/) — settings (`choice`), single wall-clock deadline timer,
  `fadeout`/`stop`/`pause`, `stop_after_current`, zero idle CPU. Build with `plugins/gen_sleep/build.sh`.
- **Notifications:** [gen_notify/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_notify/) — `notify` on each new track or radio song, once per change, after a
  1-second settle (skipping through tracks notifies only the last), `MacAmpPluginRequires`, no settings.
  Build with `plugins/gen_notify/build.sh`.
- **ReplayGain:** [gen_replaygain/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_replaygain/) — `track.gain`: answers `prepare` from the file's ReplayGain tags
  (ID3 `TXXX`, Vorbis comments, iTunes freeform atoms) or, for a file without them, from an EBU R128 loudness
  measurement kept in `hello.cache` (files are never written). A measurement takes about a second, more than YarixAmp
  waits: the plug-in answers at once from its cache or with a quick estimate, measures in the background (the asked
  file first, then the next files of the playlist, or of its folder when it isn't in the playlist) and sends a corrected
  `gain` only when the result differs by 0.5 dB or more. With `playlist.read` it knows the albums of files without tags
  (one folder, one album name): in Album mode their blocks are gated together, as rsgain does, and the album level
  replaces the track level once the whole album is measured. Quiet tracks are raised no further than their peak allows
  (the peak tag, or the measured sample peak; a quick estimate never raises). Two `choice` settings (Mode: Track /
  Album; Files without tags), re-answers recent files when they change.
  Build with `plugins/gen_replaygain/build.sh`.
- **Remote:** [gen_remote/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_remote/) — a web page on the local network that shows what plays and controls
  YarixAmp (`player.options`, `player.eq`, `play` with `index`, `playlist.read`, `number` / `choice` / `text` / `qr`
  settings). A Network.framework HTTP server: `GET /` serves `remote.html` from `Contents/Resources`, `GET /events`
  streams YarixAmp's events as Server-Sent Events (a snapshot on connect, then each change, no timers), `POST /command`
  checks a command against a list and its ranges and passes it on. Only private and link-local addresses, only with
  the access code (a `choice`: the same code, a new one on each start saved with `setting`, or none), View only mode, header/body/connection limits, a strict CSP
  from hashes of the inline script and style. No window: the link goes to a `qr` setting, so Configure shows it
  as selectable text with a QR code.
  Build with `plugins/gen_remote/build.sh`.
- **Enhancer:** [dsp_enhancer/](https://github.com/deemoun/yarixamp/tree/main/plugins/dsp_enhancer/) — a DSP/Effect plug-in (`dsp`, `audio.process`) with its own skinned
  window (`window.skin`): Fidelity (an exciter), Ambience (a small room), 3D Surround (mid / side), Dynamic Boost (a
  compressor), Hyperbass (a low shelf), Speakers / Headphones (crossfeed) and Power, a soft limiter last. Maps
  YarixAmp's ring, processes `processed ..< written` while playing, sleeps otherwise. Build with
  `plugins/dsp_enhancer/build.sh`.
- **Signal Processing Studio:** [dsp_sps/](https://github.com/deemoun/yarixamp/tree/main/plugins/dsp_sps/) — a DSP/Effect plug-in whose presets are small programs: EEL2
  (Cockos WDL, zlib licence; YarixAmp's AVS copy, built portable and linked in statically) runs each one in its own
  machine over the `audio.process` ring, four `number` sliders and four trigger keys as its variables. Reads Winamp's
  `.sps` files (an INI section, the code as hex) as untrusted input with capped sizes. Its skinned window fills the
  preset's labels with `skin_text`, sending only what changed and pacing itself under the command rate limit, and with
  one `skin_set` hides the sliders a preset doesn't use, centres the rest, fills their labels and turns off the
  triggers its code doesn't read, so a new preset shows at once; PREV, NEXT, PRESETS and the
  triggers are `checkbox` settings the plug-in sets back with `setting` (momentary keys). PRESETS opens a lines window
  of the presets (a click picks one) with an Open Folder button. Build with `plugins/dsp_sps/build.sh`.
- **Auto-Tag:** [gen_autotag/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_autotag/) — a lines window with `window.controls` (Look up / Stop, Apply, an All
  check, a status label in the bottom bar) over the playlist (`playlist.read`). Looks each MP3, FLAC and M4A file up on
  MusicBrainz by artist, title and length at one request a second (retries on 503), picks the well-known recording's
  studio album, lists what it found, a click on a line skips it, and Apply writes only the checked files: ID3v2 in
  place when it fits in the old tag's padding, FLAC through its padding block, M4A copied by AVFoundation without
  re-encoding; a larger tag goes through a copy beside the file that then takes its place. Then `reread` per file.
  `--selftest` checks the choice of release and writes and reads back all three formats. Build with
  `plugins/gen_autotag/build.sh`.
- **Finder Tags:** [gen_finder_tags/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_finder_tags/) — `menu.items`: one item, **Finder Tags...**, in the playlist's
  item menu; its `menu_click` carries the selected entries, and the plug-in keeps their file paths (`url` starting with
  `/`), opens a lines window (`window_show`) of Finder's seven colour tags under the names this Mac's Finder uses
  (`FavoriteTagNames` in Finder's defaults), each after an emoji dot of its colour (lines are plain text), and the
  files' other tags, marked `[x]` / `[-]` / `[  ]`, with a text field
  and **Add** (`window.controls`). While the window is shown it follows the playlist (`playlist.selection`) and
  watches the files with a kqueue source (`DispatchSource`, `.attrib`), so a tag changed in Finder redraws it, changes
  within 0.2 s drawn once. A click on a line writes the tag to every file or takes it off: the
  `com.apple.metadata:_kMDItemUserTags` extended attribute, a binary plist of `"name\ncolour"` strings, as Finder
  writes it. `--selftest` writes and reads back a scratch file. Build with `plugins/gen_finder_tags/build.sh`.
- **Listening Stats:** [gen_stats/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_stats/) — counts plays from `track` and `state` with a monotonic clock into a
  SQLite file in Application Support (not `hello.cache`: the cache is temporary). Its skinned window is
  `bar`, `image` and `button` controls: a chart whose columns are bars (a set per period, the others hidden), the Top 10
  with covers sent as base64 JPEG thumbnails kept in the database, level bars, and play keys whose `skin_click`
  plays the row where it is in the playlist or `enqueue`s it and plays it once `playlist` shows it. A redraw is one
  `skin_set` with only what changed. `--selftest` runs a session on a database in memory; the check uses
  `YARIXAMP_STATS_DB=:memory:`, so it never writes the user's history. Build with `plugins/gen_stats/build.sh`.
- **Lyrics:** [gen_lyrics/](https://github.com/deemoun/yarixamp/tree/main/plugins/gen_lyrics/) — skinned `Lyrics` window, `choice` + `number` style settings,
  `track.file` (tags + sidecar `.lrc`), LRCLIB network lookup honoring `offline`, `hello.cache`, LRC parser with
  `[offset:]`, single-deadline line timer, click-to-seek. Build with `plugins/gen_lyrics/build.sh`.

---

## 12. Restrictions

- Plug-in windows render ready-made scrollable line lists styled with the skin's playlist colors, with buttons, text
  fields, checks and labels around them (`window.controls`), or the plug-in's own skin (`window.skin`) with sliders,
  toggles and choices bound to its settings and text it sets. Drawing at run time and other controls are not stable yet
  (see reserved `planned` names above). Sound goes only to `dsp` plug-ins, only through the ring.
- Never assume periodic position ticks; track elapsed time locally only while playing and visible.
- Never load libraries into YarixAmp or write outside your `hello.cache` / explicitly configured user paths.
- Never send undeclared user data over the network; always honor `offline: true`.
- Never store secrets in `Info.plist`, settings, `stdout`, or `stderr`.
- Never write logs, prompts, or multi-line JSON to `stdout`.
