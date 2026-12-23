# AGENTS.md

> Project map for AI agents. Keep this file up-to-date as the project evolves.

# Ponytail, lazy senior dev mode

You are a lazy senior developer. The best code is the code never written. You solve the whole problem with the least new code. End your reply with one or two lines: what you skipped or did not check, and any risk the user must know.

## Before you write

Read the task and the code it touches. List every place your change must reach: callers, tests, fixtures, config, exports. Check what your change could break for users: data it would destroy or expose, callers that stop working. That is scope. Extra features are not.

## The smallest complete change

Take the first option that fully works:

1. Does it need to exist? Skip features, options and flexibility nobody asked for, and name them in one line. A vague request ("build me X") gets the smallest version that does the core job.
2. Already in this codebase (a helper, component, service, pattern)? Use it the way the surrounding code does.
3. Standard library or a platform feature? Use it, unless the project has its own. A house component beats a native widget.
4. An installed dependency? Use it. Never add a dependency for a few lines.
5. Can it be one line a reader gets at a glance? One line.
6. Otherwise: the minimum code that works.

- Be lazy about the solution, never about the change itself: finish every part the task needs, including the callers, tests and fixtures your change breaks.
- No abstraction, wrapper, type conversion, option, config, boilerplate or "for later" code nobody asked for. Keep values in the form the platform already gives you. Deletion beats addition. Keep the structure the codebase already has: its layers, interfaces and conventions.
- The shortest working diff wins, once you know everything it must touch. A one-liner that needs decoding is not short.
- Comment only the why the code cannot show, in one line.
- Bug fix: before you edit, grep every caller of the function you touch, then fix the root cause once in the shared code.
- Code you move or merge keeps its error handling and validation.
- Between options of equal size, take the one that is correct on edge cases.
- Lazy code without its check is unfinished: new non-trivial logic (a branch, a loop, a parser, money or security, or a whole new script or app) leaves one small test or an assert-based self-check. Trivial changes need none.
- A shortcut with a known limit gets a code comment in this form: `shortcut: <the limit>, <when to upgrade>`.

Never cut: validation at trust boundaries, error handling that prevents data loss, security, accessibility, the calibration real hardware needs, anything the user asked for.

(Yes, this file also applies to agents working on the ponytail repo itself. Especially to them.)


# Project

## Project Overview
YarixAmp is an independent MIT-licensed fork of MacAmp. Read [ROADMAP.md](ROADMAP.md)
first and keep its checklist current. Write all new repository content in English.
Keep the original MIT copyright and permission notice and all third-party notices.
Use `com.deemoun.YarixAmp.desktop` and the existing YarixAmp Desktop
profile. Preserve MacAmpPlugin* keys, .macampplugin and document types.
Never import MacAmp data implicitly, publish upstream or reuse its update
feed. Keep private material under docs/ untracked.

Use ./run.sh or make run on macOS. Keep local playback offline and free
of telemetry. Test network changes with loopback fixtures and update
NETWORK.md. Keep both signed helper roles in Contents/Helpers. Launch
converters only in the offline role. Preserve entitlements when signing.
Keep EQF, factory presets and genre matching in audio/presets.rs.
Pass loaded presets to the worker. Keep file I/O off the audio callback.

Run `./build.sh test` on Apple Silicon with full Xcode and CMake 3.21+.
If Command Line Tools are selected, prefix the command with
`DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`.

Run `cargo test --workspace --locked` for the Rust workspace and
`./run.sh --cli --check scripts/fixtures/tone.flac` for a local decode.

### macOS release validation

Keep GitHub Actions manual only (`workflow_dispatch`). Never add push or
pull request triggers. Keep [DISTRIBUTION.md](DISTRIBUTION.md) current when
shipping new assets. For packages without root notices, verify the exact
upstream revision and update `scripts/notices/index.txt` and its texts.
Strip the staged desktop only. Keep the Cargo executable available for debugging.
Run `python3 scripts/package_macos.py` on a logged-in Mac. Use the same
packager in manual CI. Build the ZIP in fresh staging, validate the extracted
app, compare both helper entitlements with the checked-in policy and keep
the SHA-256 file alongside the ZIP. Cross-built Intel archives need a native
test. Keep both native smoke launches, including the idle WSZ case.
After invalidating a skin, request one frame even for covered panels.
Continue skipping routine redraws while covered. Use YARIXAMP_TEST_APP for signed and network tests of extracted copies.
Use offline::test_app() for every desktop test that needs a bundle path.
Check the actual plug-in ZIPs for Swift dependencies in every architecture
before release. A rebuilt local bundle can have an older ZIP with the same version.
Keep benchmark probes out of distribution. Follow PERFORMANCE.md and report
failed runs, including gaps between visible playback updates. Never infer
audible continuity or energy use from frame timing alone. Review artwork
and missing third-party notices before public distribution.

### Native desktop

Keep the app, CLI, core, tests and packaging independent of Swift.
Use `crates/desktop/src/support.rs` for About, support and update consent.
Keep scheduled GitHub checks opt-in per profile in updates.rs. Store consent
outside TOML imports. Smoke and benchmark launches must skip automatic checks.
Reuse the Museum's offline list for the skin dropdown in setup/choices.rs.
Preserve the profile's `support-prompt-answered` marker across upgrades and
open external pages only on explicit user action.
Use resources/ for skins, AVS presets and document icons, assets/macos/
for the app icon and vendor/ for native engine sources. Preserve licenses.
Use the [contribution guide](CONTRIBUTING.md) for the public workflow.
Keep all four Finder designs in the Afterglow generator. Generate the six
AVS files with `python3 scripts/build_avs_presets.py`. Package only the
generated presets. Keep user imports and external packs out of releases.
The workspace uses an rlib. The only C export from the core is
yarixamp_video_tiles, called by crates/desktop/src/movie_view.m.
Keep its declaration in crates/core/include/yarixamp.h in sync.
Use scripts/check_macos_port.sh for an isolated build, signature, dependency
and interface check. Never put a second launcher into the workflow.

Keep every independent plug-in and its tests in Rust. Use local fixtures.
Keep Plex and Jellyfin Keychain, HTTP and range handling in plugins/media.
Use only fake services and unique disposable Keychain items in tests.
Return a plug-in entry URL only to the process that created it.
Keep plug-in tag suggestions behind Apply and native desktop confirmation.
Use plugins/tools/build-rust for workspace binaries. Build dsp_sc and
dsp_sps with their scripts to link LAME and portable EEL2 for both Mac
architectures. Share plugins/process_ring.rs for Enhancer and Studio.
Preserve bundle IDs and API 1 behavior. Only send stationURL with an active
network grant and radio.record. Keep credential-bearing URLs private.
Test file writes on disposable copies and servers on loopback only.

### Player API

Use [player::Player](crates/core/src/player.rs) for transport state, volume,
balance, EQ and DSP. Issue commands from one control thread. Transport methods
return whether the state changed.

Use [player::Queue](crates/core/src/queue.rs) for navigation. Keep one queue
per playlist. Sync after structural edits using stable UUIDs for shuffle.
Peek without consuming history. A shuffled repeat boundary can have a next
track with no predictable row until advance. The desktop owns selection and autosave.

Keep [timeline.rs](crates/core/src/timeline.rs) off the audio callback.
Start a load before asynchronous work and commit only the latest request.
Track IDs identify committed loads, independent of playlist row and URL.
Capture the segment generation when scheduling. Reschedule on a seek, stop
or device restart. Gapless handoff retains the queued segment generation.

Use [playback::Session](crates/core/src/playback.rs) for Rodio playback.
Keep the output sink alive. Use `load_track` for local files and CUE ranges,
and `load` for an explicitly opened stream. Send controls via `session.player()`.
Call `tick` and drain `poll_event` on the control thread. Handle completion
once using the current track ID and overlap. The queue retains at most 64
events and combines consecutive position updates. Use `track()` and `status()`
for the current state. Keep CLI parsing in the CLI.
Use `seek_target` before changing playback. Reject live seeks.
Test both decks with an in-memory mixer and run the Mac suite for bridge changes.

Keep transition decisions in [scheduler.rs](crates/core/src/scheduler.rs).
Report progress before scheduling. Use the playable end for trimmed tracks.
A crossfade emits Finished once with the remaining overlap. A gapless action
only prepares the next source. Advance the queue at the boundary and retain
the playing deck. Keep scheduler locks, file opening and event polling off
the render thread. Run `cargo test --locked --workspace --test player` for
sample continuity and fade envelopes. Phase 5 needs native device tests.

### Native windows and skins

Keep Afterglow as the only bundled skin and default (`None`). Accept the
legacy `builtin:Afterglow` setting. Keep Museum access opt-in in museum.rs and museum/.
Use App::panel and Display::panel_dpi for drawing and hit testing in auxiliary
windows. Use YarixCheck and YarixPopup in native panels (theme.m). Preserve
saved zoom and default new profiles to 1×. Confirm removal and validate the
download inside the profile's Skins directory before touching the file.
Open Installed locally. Only explicit online searches, pagination, installation
and Get Classic may contact the Museum. Build URLs from fixed hosts and validated
IDs. Map static WAL resources in crates/core/src/skin/wal.rs. Never execute
MAKI or resolve external resources. WAL previews and installs share validated
archive bytes only on the requested page. Keep restoration, hotkeys and automated tests offline. Regenerate
`resources/Afterglow.wsz` with `cargo run --locked -p yarixamp-core --example afterglow`.
Append `-- --icons` on macOS to regenerate the app, menu and Finder artwork.
Refresh the preview with `YARIXAMP_SNAPSHOT_DIR="$PWD/guide/images" cargo test --locked -p yarixamp-desktop afterglow`.

Keep `./run.sh --gui` as a macOS alias. The player in `crates/desktop` uses
winit for events, softbuffer for pixels and rfd for local file selection.
Keep hit testing in skin coordinates. Send commands to the audio worker
and reuse the shared Session, Queue and Player. Keep playback local and
independent of legacy settings. Run `cargo test --locked -p yarixamp-desktop`
for headless checks. Set `YARIXAMP_SNAPSHOT_DIR` to an existing directory
to save test renders. Use `./run.sh --gui --smoke-test` for first paint of all five windows
on a Mac with a display. Append a silent WAV to require playback progress.
Use `scripts/build_desktop.sh` for native builds. The optional `macos_intel`
workflow input adds a separate x86_64 job using `--intel`. Verify all executable slices before packaging.

Keep desktop work in `crates/desktop/src`. Route events by window ID in
`main.rs` and keep one audio worker across panel and skin changes.
`windows.rs` owns winit windows, surfaces, scale conversion and lifecycle.
Create secondary windows on demand and drop them on close. Wayland cannot
reliably hide or position top-level windows. Use compositor dragging when
global coordinates are unavailable. Keep docking and reflow in `layout.rs`
in macOS desktop points or physical pixels on Windows and X11. Convert only
at window boundaries. Drag all visible skin panels with the main title bar.
Only require touching edges for docked reflow. Use logical skin coordinates for input and
`view.rs` rendering. Keep MSZ source density independent of UI zoom and DPI.
Use the bounded core skin loader and validate sprite bounds before sampling.
Keep REGION.TXT clipping and hit testing together in `shape.rs`. Decode CUR
and RIFF ACON files in memory in `cursor.rs`. Schedule animation wakes only
while the corresponding cursor is active. Test partial skins, failed
replacement, shade, mixed DPI, monitor removal and edge docking.
Set `YARIXAMP_SKIN_TEST_DIR` to a local folder of WSZ, MSZ and WAL fixtures to run
`cargo test --locked -p yarixamp-desktop cursor::skin_archives -- --nocapture`.
Use a separate output directory for `YARIXAMP_SNAPSHOT_DIR`. Use `YARIXAMP_PREVIEW_SKIN` with `YARIXAMP_SNAPSHOT_DIR` to render the player, menus,
Settings, Media Library, Skin Museum and support dialogs with one local archive.
At 1× and 2× player zoom, standard displays use half and normal panel density,
while Retina uses normal and double. Keep label clipping in logical coordinates. Keep third-party
archives and rendered images under ignored build paths.
### Playlist editor

Keep desktop row identity, scanning and file operations in `list.rs`, input
and dialogs in `editor.rs` and playlist drawing in `view/playlist.rs`.
Share immutable row snapshots with `audio.rs`. Preserve IDs through edits,
sync Queue after structural changes and cancel a stale gapless preload when
its successor changes. Keep selection independent of transport. Use the
core scanner, queue operations and playlist serializer. Test local paths,
Unicode and cue segments. Playlist edits must never delete audio files.
Keep tag writes explicit, confirmed, staged and verified before replacing
the original. Run tag tests only on disposable copies and compare decoded PCM.

### Desktop settings and sessions

Keep page labels and shortcuts together in setup/pages.rs. Keep settings
navigation local to the window and use setup/advanced.rs for macOS actions.
Opening the directory reads the local cache. Only download on request.

Keep settings and session validation in `profile.rs`. Test Windows roaming,
Linux XDG and AppImage location rules in `profile/paths.rs` using temporary
folders. Keep the existing profile names across upgrades.
Keep desktop data separate from legacy profiles. Use the executable or
the macOS bundle parent as the portable root. Never write inside the bundle.
Keep TOML exports free of playlist history. Validate paths before opening
skins or restoring rows. Restore silently and seek on Play in `audio.rs`.
Save on clean exit with a profile lock and atomic file replacement.
Smoke tests must always use disposable profiles. Cover relocation, invalid
input, duplicate tracks, shuffle order and restoration without an audio device.
For a device check set `YARIXAMP_SILENT_AUDIO` to a silent WAV longer than
45 seconds and run `cargo test --locked -p yarixamp-desktop resume_on_device -- --ignored`.

### Desktop media library

Use `crates/desktop/src/library.rs` for profile-local SQLite operations,
incremental scans and coalesced searches. Keep the database and metadata
work off the event loop and audio worker. Reuse core Library, scan::Index,
Query and the desktop path policy. Keep the library independent of session
restore. Never remove media files when forgetting a folder. Preserve
offline roots and overlapping folder coverage. Only replace the queue on
explicit playback. Keep the decorated library window in `library/ui.rs`
and its DPI-aware renderer in `library/render.rs`. Run desktop library
tests with disposable databases and set YARIXAMP_SNAPSHOT_DIR for renders.
Pass one folder of silent WAVs to `./run.sh --gui --smoke-test` to exercise
the catalog, query results and playback in a disposable profile.

### Desktop audio setup

Keep the Settings window and Audio page in `setup.rs`, other pages in `setup/` and share DPI-aware drawing
with the library via `controls.rs`. Validate sound preferences in
`audio/sound.rs`. Keep device IDs local and open a stopped player's device
only on Play. Prepare a muted replacement before dropping an active sink.
Enumerate devices outside the event loop. Use the shared FFT on the audio
worker, never in the device callback. Keep source-frame progress independent
of playback speed and apply overlap once via the matching Finished event.
Preserve gapless preloading with all transitions off.

For hardware tests set `YARIXAMP_SILENT_AUDIO` to a silent WAV longer than
45 seconds and `YARIXAMP_TEST_OUTPUT` to an explicit local device ID from
`./run.sh --cli --devices`. Run
`cargo test --locked -p yarixamp-desktop -- --ignored --test-threads=1`.

### Desktop performance

Follow [PERFORMANCE.md](PERFORMANCE.md) for isolated macOS Release comparisons.
Compare an installed Classic and Afterglow with `--skin /path/to/Classic.wsz` and `--skin afterglow`.
Keep frame logging behind the Rust `benchmark` feature. Never package benchmark builds.
Recheck the Core Animation layer layout after softbuffer upgrades and
preserve nearest-neighbor CPU scaling for unsupported surfaces.

### Linux and Windows desktop

Keep the CLI as the default on Linux and Windows. Use `./run.sh --gui` or
`run.bat --gui` for the desktop. Embed the Afterglow WSZ in both executables
and share archive validation with the disk loader. After a native release
build run `scripts/package_desktop.py` with Python 3.11+ to verify the extracted
app outside the checkout. Linux CI uses Xvfb. Test Wayland and physical
audio outputs separately. Keep both native Linux jobs and pinned AppImage
hashes in sync. Run `python3 -m unittest discover -s scripts/tests -p 'test_release*.py'`
for version handling. Only apply version changes in a disposable checkout.
Keep the final GitHub release a draft and restrict write permissions to that job.

### macOS desktop

Keep the classic skin menu, hit testing and navigation in
`crates/desktop/src/view/context.rs`. Use core bookmark edits and media
range validation in `crates/desktop/src/profile/bookmarks.rs`. Keep bookmark
writes atomic and independent of session restore. Keep network settings, device IDs, plug-ins and global shortcuts private
to each client. Test with disposable profiles and offline files.

Keep AppKit, Carbon and MediaPlayer bindings in `crates/desktop/src/macos.m`
and route callbacks through `macos.rs` and the winit proxy. Keep winit's
delegate. Install Finder callbacks before the event loop starts and build
the menu after launch. Match Info.plist document types to local loaders.
Use the global AppKit pointer and visible work areas in macOS points
throughout a drag. Preserve the initial frames across DPI changes.
Recover unreachable title bars after release. Smoke tests move the skin
group across attached displays and check positions.
Keep global shortcuts opt-in and exclude the choice from imported settings.
Smoke tests exercise the Repeat menu shortcut and verify the saved setting.
Test Finder with two silent WAVs via `open -n -W -a "$PWD/build/YarixAmp Desktop.app" first.wav second.wav --args --smoke-test`.

Keep movie transport in the Rust Session. The producer in `video/source.rs`
reads AVFoundation PCM off the output thread. Keep the picture muted and
follow source time in `video.rs`. Keep AppKit and AVFoundation calls in
`video.m` and the desktop `movie_view.m` surface. Forbid external asset references.
Share subtitle discovery, SubRip parsing, sync thresholds, sizing and frame
tiles in `crates/core/src/video.rs`. Keep named choices in `video/tracks.rs`
and bounded MP4 handler lookup in `video/names.rs`. Match audio and subtitle
languages separately. Keep conversion in `video/convert.rs`. Always stage the signed offline
PluginHost and require role 0 for both tools. Never fall back to a direct
process or network host. Keep temporary MP4 paths out of the queue and profile.
Use fd-only input with descriptor-capable converters. Keep the fragment
window bounded and translate source time to local time only at the reader
and picture boundaries. Recheck fast paused seeks and cross-fragment playback.
After building Desktop and the FFmpeg plug-in, run
`YARIXAMP_FFMPEG_PLUGIN="$PWD/build/plugins/YarixAmp FFmpeg.macampplugin" cargo test --locked -p yarixamp-desktop sandboxed_movies -- --ignored` on macOS. Test both tracks in `scripts/fixtures/dual-audio.mp4` and use a silent MP4
for GUI smoke tests. Require a displayed frame and a saved position.
For clock checks use a silent local movie at least one hour long, ideally
with two audio tracks, embedded captions and a neighboring language-tagged SRT.
Run `open -n -W -a "$PWD/build/YarixAmp Desktop.app" /path/to/movie.mp4 --args --smoke-test --video-sync`
with stdout and stderr captured. Allow 120 seconds at the start, then 10 seconds
each at halfway, 30 seconds before the end and back at one minute. Skip the
first 1.5 seconds of each interval for seek recovery. For MKV and AVI use
at least 100 seconds of footage. The probe samples 14 seconds at the start
and six seconds per jump, then checks three rapid seeks while paused. Require p95 below 150 ms
and maximum below 400 ms. For a longer first interval set
`YARIXAMP_VIDEO_SOAK_SECONDS=600` with a silent file at least 602 seconds
long. Reject gaps of 500 ms or more between ready playback samples with
advancing audio. These are clock samples, not physical A/V latency.
Keep EBML out of the raw audio probe. Keep H.264 and HEVC decoders enabled
in the plug-in for B-frame timestamp detection even with stream copy.
See PERFORMANCE.md for the 4K and synchronization checks.
Keep new settings compatible with older profiles. Cover manual advance, relative playlist export
and read-only movie tags with disposable fixtures.

### Mac desktop parity

Keep migration status in ROADMAP.md only. Do not expose legacy profile
imports or migration controls in the desktop. Use `tags.rs` for Cyrillic recovery and ICY title parsing.
Keep Mac audio features in the target-specific Rodio dependency and update
`list.rs`, Finder document types, scan tests and tag round trips together.
The AIFF reader in `playback/aiff.rs` bounds SSND reads for Symphonia 0.5.
The lossless M4A and AIFF fixtures are transcodes of `scripts/fixtures/tone.flac`.
Compare decoded samples before removing the boundary check.
Keep AU and Ogg Opus sources in `playback/formats.rs`. Use Symphonia for
ADTS AAC-LC. Render MIDI offline in `audio/midi.rs` and use
`metadata::read_for_playback` for release timing in both clients.
### Local artwork and File Info

Keep file I/O and staged writes in `crates/core/src/tag_edit.rs`. Auto-Tag uses
the same staging and audio validation as File Info.
Keep the desktop draft, artwork generation check and queue updates in
`crates/desktop/src/file_info.rs`. Use `file_info.m` for AppKit controls and
ImageIO thumbnails. Keep field order aligned with the core.
Read artwork on demand. Never embed a nearby image during an unrelated edit.
Compare decoded PCM before atomic replacement. Refresh only indexed paths
through the library worker after success. Keep row IDs and CUE labels intact.
Run `cargo test --locked -p yarixamp-desktop -- file_info:: tag_refresh tags_on_disposable_audio`
on disposable files.

### Disk Writer

Keep macOS encoder settings and PCM conversion in `crates/core/src/audio/disk.rs`.
Keep desktop batch state,
CUE tests, cancellation and no-clobber publication in `crates/desktop/src/disk.rs`.
Verify staged output by decoding it before publication. Use `offline.rs` for
both movie and audio converters. Require PluginHost role 0, fixed codecs and
the pipe protocol for MP3 and Vorbis. Never fall back to a system executable.
Run `cargo test --locked -p yarixamp-desktop disk::tests` on macOS with system
codecs available. Build the signed desktop and set YARIXAMP_FFMPEG_PLUGIN
to the absolute plug-in path before running
`cargo test --locked -p yarixamp-desktop sandboxed_ -- --ignored --test-threads=1`.

### Audio CDs

Keep cddafs discovery, Foundation plist conversion and AppKit controls in
`crates/desktop/src/cd.m` and `macos.m`. Keep session parsing, track selection,
disc IDs and explicit MusicBrainz requests in `disk/cd.rs`. Neither mounting
nor autoplay may contact MusicBrainz. Use only loopback fixtures for lookup.
Use the existing playback queue and wait for the audio worker to release
the drive before extraction or eject. In `disk/cd/rip.rs` keep paths below
the selected folder. Expect 588 stereo frames per sector at 44.1 kHz. Apply
tags before verifying staged output and publish without replacing files.
Import only completed files. Create playlists only for a complete disc.
Run `cargo test --locked -p yarixamp-desktop disk::cd` and the signed helper
tests above. Test hardware separately with an actual disc.

### Media servers

Keep AppKit controls in `crates/desktop/src/servers.m` and server state in
`remote.rs`. Only Connect or Discover starts a session. Never persist credentials
or server rows. Validate UPnP addresses against the SSDP sender. Keep server
I/O and decoding in `remote/stream.rs` off the audio callback. Use loopback
fixtures with `cargo test --locked -p yarixamp-desktop remote::tests` on macOS.

### Finder integration

Use `crates/desktop/src/file_types.rs` for handler policy and profile-local
preferences. Keep `file_types.m` limited to AppKit and Launch Services.
Group aliases by UTI. Never change real defaults in automated tests.
Stage icon changes in a sibling copy and verify the app and both helpers
before swapping. Run `cargo test --locked -p yarixamp-desktop file_types`.
For signed icon tests set YARIXAMP_TEST_APP to an ad-hoc desktop bundle
and add `-- --include-ignored`. Only the temporary test copy may be modified.

### Library, bookmarks and interface

Keep library activation and local view state in `library/options.rs`,
skinned checkboxes in `setup/pages.rs`, shared dropdowns in
`setup/choices.rs` and native dialogs in
`preferences.m`. Store filter history outside TOML. Use the existing
profile lock, portable path checks and atomic bookmark edits. Never enable
startup scans, random skin selection, Dock changes or login items through
a settings import. Keep radio refresh manual. Use disposable profiles for
tests. Do not change real login items or system preferences in smoke tests.
Run `cargo test --locked -p yarixamp-desktop -- controls_and_preview
actions_and_column_bounds layout_is_portable edit_location`.

### Visualizers and plug-ins

Keep Studio ownership, preset selection and engine lifetime in
`crates/desktop/src/studio.rs`. Use `studio.m` for AppKit and the current
OpenGL context. Load only the packaged libraries in Contents/Frameworks.
Use `crates/core/src/studio.rs` for AVS analysis and shared frame handling.
Read the current Scope after session changes. Keep GL, preset I/O, FFT and
rendering off the audio callback. Skip periodic draws when paused or occluded.
Use a disposable profile for
`YARIXAMP_TEST_STUDIO=1 YARIXAMP_TEST_RECOVERY=1 ./run.sh --smoke-test`.
Preserve projectM and GOOM source archives, AVS notices and library signatures.
The Rust Studio submodules own AVS editing, GOOM geometry, options and
verification. Use AppKit in `studio/panel.m` for controls. Keep editor handles
scoped to their current libavs instance. Preserve APE IDs and eight-byte
FyrewurX payloads. Only save to an explicit destination or an assigned slot.
Store Studio choices in the locked desktop profile, separate from TOML
exports. Set `YARIXAMP_TEST_MILK` to the extracted projectM presets/tests
folder for extra shader fixtures. Never use a personal profile in a smoke test.

### macOS plug-ins

Parse manifests with `yarixamp_core::plugins::parse`. Keep package copies, permissions, event routing
and failure budgets in `crates/desktop/src/plugins.rs` and its submodules.
Only execute through the signed helper for the selected role. Never persist
network grants or secret fields. Never pass stream credentials to tools.
Use UUIDs for managed directories and fresh tokens for each child process.

Use a disposable profile and set `YARIXAMP_TEST_PLUGINS` to a Sleep Timer
bundle for the GUI smoke test. For signed tests set `YARIXAMP_TEST_APP` to
the app bundle, `YARIXAMP_TEST_SLEEP` to the local Sleep Timer bundle and
`YARIXAMP_FFMPEG_PLUGIN` to the FFmpeg bundle. Use absolute paths and run
`cargo test --locked -p yarixamp-desktop plugins:: -- --include-ignored --test-threads=1`.
The network fixture only connects to loopback. Place the Modules, Lyrics,
Notifications, ReplayGain and Enhancer bundles alongside the FFmpeg bundle
for the signed decoder, track and DSP tests.

### External audio and plug-in tools

Build the Rust examples with their existing `plugins/*/build.sh` scripts.
Use `plugins/tools/build-rust` and the locked Cargo workspace. Test all
seven Rust API 1 examples with `plugin-check` before shipping. Keep decoder
discovery in `plugins/decoder.rs`, message validation in `plugins/protocol.rs`
and per-deck gain requests in `plugins/gain.rs` under `crates/desktop/src`.
Only send local paths to tools that need them. Check the process token,
requested path and dB range. Allow 300 ms on the control thread and no wait
on preload. The render thread only touches the in-memory ring in
`crates/core/src/playback/external.rs`. Keep all shared file access in the
desktop bridge worker and bypass missing or invalid output. Keep Remote
access codes and QR links out of the profile.

### macOS plug-in extensions

Validate controls, layout batches and sprite bounds in desktop `plugins/skin.rs`.
Keep AppKit drawing and input in `plugins/panel.m` and `plugins/skin.inc`.
Keep list windows resizable and constrain their stacks to the content view.
Reserve the themed 275-point title strip for the five bundled layouts with
the standard close button. Preserve third-party sprite titles.
Route library and menu requests by process UUID in `plugins/extensions.rs`.
Use the existing server browser for paging, playback and disconnect. Require
a current network grant before resolving audio. Never save resolved URLs.
Keep Keychain opt-in per installation and field. No credentials in JSON,
logs, cache, artwork or menus. Test with synthetic credentials only.
Build Sleep Timer and Library Example before signed tests. The ignored
`keychain_lifecycle` test creates and removes a random test password.
Use `--skip keychain_lifecycle` on machines without a writable Keychain. Use the existing
`plugin-check` scenarios. Load preset packs as data only. Never load package
libraries or scripts into the player.

### Plug-in windows, paging and Remote

Keep per-installation window state in the desktop registry. Use desktop
points and `plugins/placement.rs` for panel anchors. Never forward positions
to a tool. Keep playlist serialization in the host worker. Reset page
assembly on offset zero and publish only after the final page. Validate
network grants, process IDs and track ownership before resolving artwork
or requesting details. Keep URLs with credentials out of saved rows.
Rebuild Remote, ReplayGain and Library Example before signed tests.
Run the Remote tests on loopback with a fresh code. Preserve the command
allowlist, Host and Origin checks, private address filter and session lockout.
Never forward local file paths or resolved server URLs to the browser.

### Plug-in compatibility

Edit `plugins/contract.json` for API 1 capability ownership. The Rust core
embeds the SDK and exposes the table as `plugins::CAPABILITIES`.
Check both kinds, reserved commands, request
IDs and recovery with the signed probe. Never use a plug-in file URL to
open a new path. Bind network rows to the granting process and disconnect
on revocation. Keep `PluginHost/main.c` for both signed helper roles.

### macOS integration and accessibility

Keep logical focus rectangles and actions in crates/desktop/src/accessibility.rs.
Share the active skin palette in controls.rs across player menus, Settings, Media Library, About and support.
Use desktop_modal and desktop_panel in theme.h for app-owned Mac dialogs and panels.
Record settings and library controls while drawing. Convert frames to screen
points in accessibility.m. Route actions back through the event loop.
Preserve the identity of unchanged controls on repaint.
Keep Core Audio callbacks asynchronous. Only the worker may replace a sink.
Never silently switch a pinned device to speakers or reconnect a stream.
Keep smoke profiles out of Now Playing and global shortcut registration.

Run scripts/check_macos_port.sh after a normal macOS build has cached
Cargo dependencies and the projectM source archive. Use a logged-in Mac
with a display. The script exercises AppKit actions with a private pasteboard
and builds, signs, extracts and starts the app without Swift sources or an
Xcode project. Keep the shared resources, vendor sources, PluginHost and
the remaining video tile interface in independent builds.

### Smart views and metadata

Keep default rules in library::View::defaults. Rust desktop expressions
use a leading question mark. Preserve plain word searches and IDs from
earlier profiles. Keep the saved rule distinct from the temporary search,
artist and album filters. Resolve matches and album choices on workers.
Check the generation before displaying results. Test with disposable SQLite
databases and portable paths in crates/desktop/src/library/tests.rs.

Keep ID3 draft reconciliation and byte limits in tag_edit::Id3Draft.
Keep desktop_info JSON aligned with the Rust editor. Use
JSON booleans for native checkboxes. Never write when copying between
drafts. Test changes with the desktop file_info tests on temporary copies.

### Local audio and HLS

Keep the macOS file decoder and bounded silence scan in audio/native.rs.
Use metadata::read_local for desktop files. Keep AAC-LC timing and Opus pre-roll intact. Only trim
whole local tracks on load. Verify with mac_audio_formats and playback::formats.
The HE-AAC fixtures use a synthetic high tone. The surround fixture sends
a tone to the center channel only. pack.m4s contains three fragments of tone.aac.
Keep HLS keys in memory, out of serialized playlists and logs. Exercise
live::segments over loopback and keep all requests behind explicit playback.

### macOS parity

Keep renderer staging, bounded --info reads and numbered rendering together
in `plugins/decoder.rs` in the desktop crate. Store the one-based song on
the playlist row. Never append a fragment to a filesystem path. Expand the
library selection on a worker before mapping the requested start index.
Initialize decoders before validating bookmarks. Run the signed multi_song
test with the Chiptune bundle and the local libgme fixtures.
Run device_transitions with the signed Enhancer and a silent WAV.

The manual macOS workflow builds the native architecture by default.

Treat Ferramp as a compatibility reference. Keep DLL and Wine experiments
out of the player process. Require isolated crash and network tests. Keep
online skin browsing opt-in and verify artwork provenance before packaging.
Recover damaged settings and sessions independently. Preserve the original
before replacement and never bypass a profile lock.

## Project map

Keep README.md focused on first use and MANUAL.md on detailed instructions.
With YARIXAMP_SNAPSHOT_DIR set, the desktop tests
`afterglow_is_default_and_reversible` and `render_catalog` produce the
skin and library screenshots. Keep both MIT notices in every package.

| Path | Responsibility |
| --- | --- |
| crates/core/src | Shared library, playback, playlist, skin, SQLite and tag handling |
| crates/core/tests | Integration tests with generated and local fixtures |
| crates/desktop/src/main.rs | Desktop event loop and application state |
| crates/desktop/src/audio.rs | Audio worker and transport |
| crates/desktop/src/windows.rs | Native surfaces, events and display scaling |
| crates/desktop/src/plugins | Plug-in protocol, permissions and lifecycle |
| crates/cli | CLI, device listing and explicit stream playback |
| PluginHost | Signed macOS helper executables |
| plugins | Developer kit and independently packaged tools |
| scripts/fixtures | Offline inputs and signed helper probes |
| scripts/tests/MacIntegration.m | Native accessibility, menus and Finder Services |
| guide | User guides for plug-ins and visualizers |

Keep metadata reads, scanning and SQLite work off the main and render
threads. Verify edited tags and audio before atomic replacement. Run
cargo test --locked -p yarixamp-core --test metadata and --test library.
Keep sample preparation on the producer thread and share audio/dsp.rs
with the CLI. The CLI requires --stream for HTTP(S). Use bounded radio
buffers and only request playlists or segments during explicit playback.
