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
The Xcode project, scheme and app are YarixAmp. Use `com.deemoun.YarixAmp` and
the YarixAmp support and cache folders. Never import or modify MacAmp data implicitly.
Preserve the .macampplugin format, MacAmpPlugin* keys and shared document types. Never publish to upstream or
reuse its update feed. Keep private material under `docs/` untracked.

Default macOS launches to the Rust app (`./run.sh`, `make run`). Preserve
`./run.sh --swift` as a working fallback for missing features. Delete each
duplicate Swift implementation only after verifying its Rust replacement.
Keep EQF conversion, factory presets, named preset storage and genre matching
in `crates/core/src/audio/presets.rs`. Pass loaded presets to the audio worker.
Keep file I/O out of the audio callback. Keep Swift and desktop profiles
separate and import presets only on request. Preserve classic skin compatibility, accessibility
and low idle CPU. Move portable behavior to Rust incrementally with shared fixtures
and parity tests before deleting Swift implementations. Keep local playback offline
and telemetry-free. Test network changes with loopback fixtures. Keep [NETWORK.md](NETWORK.md)
current when changing endpoints, permissions or background work.
Launch plug-in tools only through PluginSandbox. Keep converters offline. Check
both signed helpers in Contents/Helpers and preserve entitlements when signing.

Run `./build.sh test` on Apple Silicon with full Xcode and CMake 3.21+.
If Command Line Tools are selected, prefix the command with
`DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`.

Run `cargo test --workspace --locked` for the portable core. Xcode runs
`scripts/build_rust.sh` for each configuration. Keep the C header, Rust ABI,
Xcode build inputs and standalone Swift test link step in sync. Default to the host architecture in
Debug and Release. Keep Xcode helpers and visualizer libraries on the same
architectures as the main executable. Swift calls YarixAmpCore for playlist
import and export, CUE timing, queue edits, sorting, URL deduplication, navigation,
shuffle, bookmarks and metadata. Keep row indices tied to the
original list until Swift applies the result. Sorting calls the host comparator
synchronously for locale-aware ordering. The metadata readers borrow
fresh file descriptors. Swift closes the original handles. Preserve
file resolution and atomic writes in the Mac host. Run
`./run.sh --cli --check scripts/fixtures/tone.flac` to exercise decoding without audio hardware.

### Phase 4.5 — Player API

Use [player::Player](crates/core/src/player.rs) for transport state, volume,
balance, EQ and DSP. Issue commands from one control thread. Transport methods
return whether the state changed. Keep status values in sync with the C header
and AudioEngine. Swift borrows the player from its mixer and must never free it
or retain it beyond the mixer lifetime. AVFoundation still schedules Mac nodes.

Use [player::Queue](crates/core/src/queue.rs) for navigation. Keep one queue
per playlist. Sync after structural edits using stable UUIDs for shuffle.
Peek without consuming history. A shuffled repeat boundary can have a next
track with no predictable row until advance. Swift owns selection and autosave.

Keep [timeline.rs](crates/core/src/timeline.rs) off the audio callback.
Start a load before asynchronous work and commit only the latest request.
Track IDs identify committed loads, independent of playlist row and URL.
Capture the segment generation when scheduling. Reschedule on a seek, stop
or device restart. Gapless handoff retains the queued segment generation.
Swift forwards accepted transitions to its existing callbacks.

Use [playback::Session](crates/core/src/playback.rs) for Rodio playback.
Keep the output sink alive. Use `load_track` for local files and CUE ranges,
and `load` for an explicitly opened stream. Send controls via `session.player()`.
Call `tick` and drain `poll_event` on the control thread. Handle completion
once using the current track ID and overlap. The queue retains at most 64
events and combines consecutive position updates. Use `track()` and `status()`
for the current state. Keep CLI parsing in the CLI.
Use `yarixamp_seek_target` before changing playback. Reject live seeks.
Test both decks with an in-memory mixer and run the Mac suite for bridge changes.

Keep transition decisions in [scheduler.rs](crates/core/src/scheduler.rs).
Report progress before scheduling. Use the playable end for trimmed tracks.
A crossfade emits Finished once with the remaining overlap. A gapless action
only prepares the next source. Advance the queue at the boundary and retain
the playing deck. Keep scheduler locks, file opening and event polling off
the render thread. Run `cargo test --locked --workspace --test player` for
sample continuity and fade envelopes. Phase 5 needs native device tests.

### Phase 5.2 — Native windows and skins

Keep `./run.sh --gui` as a macOS alias. The preview in `crates/desktop` uses
winit for events, softbuffer for pixels and rfd for local file selection.
Keep hit testing in skin coordinates. Send commands to the audio worker
and reuse the shared Session, Queue and Player. Keep playback local and
independent of Swift settings. Run `cargo test --locked -p yarixamp-desktop`
for headless checks. Set `YARIXAMP_SNAPSHOT_DIR` to an existing directory
to save test renders. Use `./run.sh --gui --smoke-test` for first paint of all five windows
on a Mac with a display. Append a silent WAV to require playback progress.
Use `scripts/build_desktop.sh` for native builds. The optional `macos_intel`
workflow input adds a separate x86_64 job using `--intel` for Rust and
`ARCHS=x86_64` for Swift. Verify all executable slices before packaging.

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
Set `YARIXAMP_SKIN_TEST_DIR` to a local folder of WSZ and MSZ fixtures to run
`cargo test --locked -p yarixamp-desktop cursor::skin_archives -- --nocapture`.
Use a separate output directory for `YARIXAMP_SNAPSHOT_DIR`. Keep third-party
archives and rendered images under ignored build paths.
### Phase 5.3 — Playlist editor

Keep desktop row identity, scanning and file operations in `list.rs`, input
and dialogs in `editor.rs` and playlist drawing in `view/playlist.rs`.
Share immutable row snapshots with `audio.rs`. Preserve IDs through edits,
sync Queue after structural changes and cancel a stale gapless preload when
its successor changes. Keep selection independent of transport. Use the
core scanner, queue operations and playlist serializer. Test local paths,
Unicode and cue segments. Playlist edits must never delete audio files.
Keep tag writes explicit, confirmed, staged and verified before replacing
the original. Run tag tests only on disposable copies and compare decoded PCM.

### Phase 5.4 — Desktop settings and sessions

Keep settings, session validation and portable paths in `profile.rs`.
Keep desktop data separate from Swift and MacAmp. Use the executable or
the macOS bundle parent as the portable root. Never write inside the bundle.
Keep TOML exports free of playlist history. Validate paths before opening
skins or restoring rows. Restore silently and seek on Play in `audio.rs`.
Save on clean exit with a profile lock and atomic file replacement.
Smoke tests must always use disposable profiles. Cover relocation, invalid
input, duplicate tracks, shuffle order and restoration without an audio device.
For a device check set `YARIXAMP_SILENT_AUDIO` to a silent WAV longer than
45 seconds and run `cargo test --locked -p yarixamp-desktop resume_on_device -- --ignored`.

### Phase 5.5 — Desktop media library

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

### Phase 5.6 — Desktop audio setup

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

### Phase 5.7 — Desktop performance

Follow [PERFORMANCE.md](PERFORMANCE.md) for isolated macOS Release comparisons.
Keep frame logging behind the Rust `benchmark` feature and Swift
`YARIXAMP_BENCHMARK` condition. Never package these builds. Compare process
CPU at the observed draw rate. Swift only times the analyzer subview.
Recheck the Core Animation layer layout after softbuffer upgrades and
preserve nearest-neighbor CPU scaling for unsupported surfaces.

### Phase 5.8 — Linux and Windows desktop

Keep the CLI as the default on Linux and Windows. Use `./run.sh --gui` or
`run.bat --gui` for the desktop. Embed the classic WSZ in both executables
and share archive validation with the disk loader. After a native release
build run `scripts/package_desktop.py` with Python 3 to verify the extracted
app outside the checkout. Linux CI uses Xvfb. Test Wayland and physical
audio outputs separately.

### Phase 6 — macOS desktop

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
The Swift fallback forwards movies to Desktop and retains audio converters.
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

### Phase 6 — Mac desktop parity

Keep migration status in ROADMAP.md only. Do not expose legacy profile
imports or migration controls in the desktop. Keep the Rust desktop and both helper binaries independent of the
Swift fallback. Use `tags.rs` for Cyrillic recovery and ICY title parsing.
Keep Mac audio features in the target-specific Rodio dependency and update
`list.rs`, Finder document types, scan tests and tag round trips together.
The AIFF reader in `playback/aiff.rs` bounds SSND reads for Symphonia 0.5.
The lossless M4A and AIFF fixtures are transcodes of `scripts/fixtures/tone.flac`.
Compare decoded samples before removing the boundary check.
Keep AU and Ogg Opus sources in `playback/formats.rs`. Use Symphonia for
ADTS AAC-LC. Render MIDI offline in `audio/midi.rs` and use
`metadata::read_for_playback` for release timing in both clients.
### Phase 6.2 — Local artwork and File Info

Keep file I/O and staged writes in `crates/core/src/tag_edit.rs`. The fallback
uses the same MP3 writer and folder image lookup through the C ABI.
Keep the desktop draft, artwork generation check and queue updates in
`crates/desktop/src/file_info.rs`. Use `file_info.m` for AppKit controls and
ImageIO thumbnails. Keep field order aligned with the core and Swift adapter.
Read artwork on demand. Never embed a nearby image during an unrelated edit.
Compare decoded PCM before atomic replacement. Refresh only indexed paths
through the library worker after success. Keep row IDs and CUE labels intact.
Run `cargo test --locked -p yarixamp-desktop -- file_info:: tag_refresh tags_on_disposable_audio`
on disposable files.

### Phase 6.3 — Disk Writer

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

### Phase 6.4 — Audio CDs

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

### Phase 6.5 — Media servers

Keep AppKit controls in `crates/desktop/src/servers.m` and server state in
`remote.rs`. Only Connect or Discover starts a session. Never persist credentials
or server rows. Validate UPnP addresses against the SSDP sender. Keep server
I/O and decoding in `remote/stream.rs` off the audio callback. Use loopback
fixtures with `cargo test --locked -p yarixamp-desktop remote::tests` on macOS.

### Phase 6.6 — Finder integration

Use `crates/desktop/src/file_types.rs` for handler policy and profile-local
preferences. Keep `file_types.m` limited to AppKit and Launch Services.
Group aliases by UTI. Never change real defaults in automated tests.
Stage icon changes in a sibling copy and verify the app and both helpers
before swapping. Run `cargo test --locked -p yarixamp-desktop file_types`.
For signed icon tests set YARIXAMP_TEST_APP to an ad-hoc desktop bundle
and add `-- --include-ignored`. Only the temporary test copy may be modified.

### Phase 6.7 — Library, bookmarks and interface

Keep library activation and local view state in `library/options.rs`,
macOS preference controls in `setup/pages.rs` and native dialogs in
`preferences.m`. Store filter history outside TOML. Use the existing
profile lock, portable path checks and atomic bookmark edits. Never enable
startup scans, random skin selection, Dock changes or login items through
a settings import. Keep radio refresh manual. Use disposable profiles for
tests. Do not change real login items or system preferences in smoke tests.
Run `cargo test --locked -p yarixamp-desktop -- controls_and_preview
actions_and_column_bounds layout_is_portable edit_location`.

### Phase 7 — Visualizers and plug-ins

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

### Phase 7.2 — macOS plug-ins

Share manifest rules in `crates/core/src/plugins.rs` through
`yarixamp_plugin_general`. Keep package copies, permissions, event routing
and failure budgets in `crates/desktop/src/plugins.rs` and its submodules.
Only execute through the signed helper for the selected role. Never persist
network grants or secret fields. Never pass stream credentials to tools.
Use UUIDs for managed directories and fresh tokens for each child process.
Keep the Swift host for capabilities that the desktop cannot provide yet.

Use a disposable profile and set `YARIXAMP_TEST_PLUGINS` to a Sleep Timer
bundle for the GUI smoke test. For signed tests set `YARIXAMP_TEST_APP` to
the app bundle, `YARIXAMP_TEST_SLEEP` to the local Sleep Timer bundle and
`YARIXAMP_FFMPEG_PLUGIN` to the FFmpeg bundle. Use absolute paths and run
`cargo test --locked -p yarixamp-desktop plugins:: -- --include-ignored --test-threads=1`.
The network fixture only connects to loopback. Place the Modules, Lyrics,
Notifications, ReplayGain and Enhancer bundles alongside the FFmpeg bundle
for the signed decoder, track and DSP tests.

### Phase 7.2.3 — External audio and plug-in tools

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

### Phase 7.2.4 — macOS plug-in extensions

Validate controls, layout batches and sprite bounds in desktop `plugins/skin.rs`.
Keep AppKit drawing and input in `plugins/panel.m` and `plugins/skin.inc`.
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

### Phase 7.2.5 — Plug-in windows, paging and Remote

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

### Phase 7.3 — Plug-in compatibility

Edit `plugins/contract.json` for API 1 capability ownership. The Rust core
embeds the SDK and exports the table through `yarixamp_plugin_capabilities`.
Keep it in the Xcode input list. Check both kinds, reserved commands, request
IDs and recovery with the signed probe. Never use a plug-in file URL to
open a new path. Bind network rows to the granting process and disconnect
on revocation. Keep `PluginHost/main.c` for both signed helper roles.

### Phase 7.7 — macOS integration and accessibility

Keep logical focus rectangles and actions in crates/desktop/src/accessibility.rs.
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
core C interfaces still used by Rust when retiring the fallback.

### Phase 7.6 — Smart views and metadata

Keep default rules in library::View::defaults. Rust desktop expressions
use a leading question mark. Preserve plain word searches and IDs from
earlier profiles. Keep the saved rule distinct from the temporary search,
artist and album filters. Resolve matches and album choices on workers.
Check the generation before displaying results. Test with disposable SQLite
databases and portable paths in crates/desktop/src/library/tests.rs.

Keep ID3 draft reconciliation and byte limits in tag_edit::Id3Draft.
Update the Swift adapter, C header and desktop_info JSON together. Use
JSON booleans for native checkboxes. Never write when copying between
drafts. Test changes with the desktop file_info tests on temporary copies
and check the Swift suite after bridge changes.

### Phase 7.5 — Local audio and HLS

Keep the macOS file decoder and bounded silence scan in audio/native.rs.
Use metadata::read_local for desktop files and the descriptor reader for
the Swift bridge. Keep AAC-LC timing and Opus pre-roll intact. Only trim
whole local tracks on load. Verify with mac_audio_formats and playback::formats.
The HE-AAC fixtures use a synthetic high tone. The surround fixture sends
a tone to the center channel only. pack.m4s contains three fragments of tone.aac.
Keep HLS keys in memory, out of serialized playlists and logs. Exercise
live::segments over loopback and keep all requests behind explicit playback.

### Phase 7.4 — macOS parity

Keep renderer staging, bounded --info reads and numbered rendering together
in `plugins/decoder.rs` in the desktop crate. Store the one-based song on
the playlist row. Never append a fragment to a filesystem path. Expand the
library selection on a worker before mapping the requested start index.
Initialize decoders before validating bookmarks. Run the signed multi_song
test with the Chiptune bundle and the same local libgme fixtures as Swift.
Run device_transitions with the signed Enhancer and a silent WAV.

The manual macOS workflow builds the Rust desktop by default. Select
`swift_fallback` for a comparison build. Keep the local fallback working.
The Rust build still needs the assets and vendor sources in the client
tree. Follow the removal checklist in ROADMAP.md before pruning those paths.

Treat Ferramp as a compatibility reference. Keep DLL and Wine experiments
out of the player process. Require isolated crash and network tests. Keep
online skin browsing opt-in and verify artwork provenance before packaging.
Recover damaged settings and sessions independently. Preserve the original
before replacement and never bypass a profile lock.

### Audio backends

Keep file I/O and decoding on the LocalFeed producer. The built-in audio unit
and CLI share crates/core/src/audio/dsp.rs. Allocate processor state before
rendering and pass live settings through atomic controls.
Rust audio/device.rs owns Mac HAL output creation, routing, start and stop.
Keep the manual rendering block alive until HAL disposal. Use resample.rs on
producer queues and stream.rs for packet decoding and bounded radio playback.
Keep Swift offline checks, ICY/HLS requests, proxy support and AVPlayer fallback
in the Mac sessions. Share HLS parsing and demux in `hls.rs` and provider URLs
and station parsing in `directory.rs` through the C bridge. Keep the Rust desktop
directory in `setup/radio.rs`. Only a confirmed download can update the cache.
Never connect on startup, source selection, search or restore. Use loopback tests
for master playlists, live reloads and cancellation. Set YARIXAMP_TEST_HLS_SEGMENT
to a local non-silent AAC-LC MPEG-TS fixture for the directory_to_hls_audio test.
Test with loopback stations and mute both the HAL unit and its render callback
in the disposable profile. Swift owns listeners, device descriptions and
AVAudioEngine source scheduling. Keep processing order in audio/graph.rs. Keep mixer.rs gain
curves in sync across both hosts. Keep all three single-source format adapters
connected to the Rust sum unit, including idle radio. CoreAudio leaves the graph
pending if a bus lacks a source. Keep the Rust master after the visualizer tap.
Use one-shot host callbacks for cleanup only. Reuse analyzer.rs for display FFTs.
The macOS desktop and CLI use `playback`. Other desktop targets use
`local-playback`. Require explicit `--stream` in the CLI and **Connect Once**
in the Mac GUI. Keep the tuner in `audio/radio.rs` and HTTP, decoder and
ICY parsing in the core producer in `live.rs`. Keep station URLs out of
sessions, local queues and Now Playing. Only save public station bookmarks
on request. Test on loopback, including cancellation before redirects.
Linux needs pkg-config and ALSA headers.
Keep run.sh, run.bat and the manual GitHub Actions build in sync.

### Metadata, library and skins

Use the shared Rust container reader for local metadata. Pass a null cover
output for playlist and library reads. Swift owns security-scoped access,
fallback readers and the legacy tag form. Bookmark changes preserve
session UUIDs. Swift saves session.json and refreshes the menu. Run
`cargo test --locked -p yarixamp-core --test metadata` for both features.

Rust owns library.sqlite, migrations, online backups, radio queries, folder
traversal, the path and modification-time index, and saved-view and word searches.
Swift supplies the active plug-in extensions, schedules reads and sorts by
the macOS locale. Invalidate the path index when removing or reordering rows.
Keep the Swift LibraryDatabase adapter and C ABI in sync. Use temporary databases for
migration tests. Run `cargo test --locked -p yarixamp-core --test library`.
Link system SQLite on macOS. Linux and Windows build bundled SQLite.

Skin archives stay in memory. Rust owns the sprite coordinates, sheet decoding,
color keys, palettes, regions and bitmap glyph data. Swift keeps native drawing,
cursor construction and fallback behavior. The synchronous asset callback transfers
each buffer once. Core Graphics releases image buffers when the last crop goes
away. Test changes with `cargo test --locked -p yarixamp-core --test skin`.
Set `YARIXAMP_SNAPSHOT_DIR` for macOS window snapshots at 1x and 2x.

## Tech Stack
- **Languages:** Rust desktop and core, Objective-C and C adapters, Swift fallback
- **Framework:** winit, softbuffer and AppKit, SwiftUI for the fallback
- **Audio:** Rust PCM decoding and DSP, Rodio CLI output, Rust graph and HAL output with AVFoundation scheduling on Mac
- **Scale:** 1x and 2x (ScaleFactor enum)

## Project Structure
```
crates/core/               # Portable Rust library, C ABI, playback and tests
crates/core/src/metadata.rs # Container tags, artwork, MPEG properties and MIDI timing
crates/core/src/tag_edit.rs # macOS staged writes, artwork and legacy ID3 adapter
crates/core/src/bookmarks.rs # Session-compatible bookmark edits
crates/core/src/library/   # SQLite, radio, folder scanning, path index and queries
crates/core/src/skin/      # Archive reader, image decoders, styles, sprite and font tables
crates/desktop/examples/document_icons.rs # macOS Finder icon generator
crates/cli/                # Local command-line player for Linux, Windows and macOS
YarixAmp/
├── Core/                  # AppConstants, Enums, PlayerCoordinator extensions, Plugins (+Kinds/Capabilities/GeneralPlugins+Process+Log+Player+Playlist+Controls+Resolve+Library+Menu/PluginWindows+Lines+Controls), hotkeys
├── Skin/                  # Native skin adapters, cursors, cropping and selection
├── Audio/                 # AudioEngine (+Rust/Playback/Visualizer/Streaming/Fades/DSP/Output), TrackMetadata, AudioMetadataService (+ID3v1/ID3v2, AudioMetadataTypes), EqualizerPresets, FFTAnalyzer
├── Playlist/              # PlaylistModel (selection, authentic shuffle/repeat), PlaylistIO (M3U/PLS/XSPF), CueSheet, Bookmarks
├── Windowing/             # WinampWindow (borderless), WindowLayoutManager (magnetic docking, scale, shade)
├── UI/
│   ├── Components/        # SkinControls (SkinButton, SkinToggle), SkinSlider, BitmapFont, Marquee, Time, Vis, Win32Theme (+Win32Buttons/Fields/Trackbar/Tabs)
│   ├── MainWindow/        # MainWindowView (275x116 main player + 275x14 shade mode)
│   ├── EqualizerWindow/   # EqualizerWindowView (10 band sliders + preamp + curve display + presets menu)
│   ├── PlaylistWindow/    # PlaylistWindowView (+Drop/Menus/Drawing/Keyboard/Mouse), SkinnedPopupMenuView
│   ├── PreferencesWindow/ # PreferencesView (+Setup/Options/Plugins/Skins), PreferencesViewModel, PreferencesWindow
│   └── VisualizerStudio/  # RetroVisualizerView (+Input/Presets/AVS), MilkdropView, GoomView and AVSView fallback adapters
├── State/                 # AppState, PersistenceManager
├── Resources/             # Bundled base-2.91.wsz (canonical Winamp skin archive), DocumentIcons
└── YarixAmpApp.swift        # App entry point (AppDelegate + PlayerCoordinator lifecycle)
ROADMAP.md                 # Migration phases and release requirements
scripts/                   # tests/ (all tests by module, run with ./build.sh test), extract_builtin_cursors.py
guide/                     # Public user guide: a page per plug-in (guide/plugins/), visualizers.md, images/; update the page with its plug-in
plugins/                   # Public plug-in Developer Kit (README, SDK, contract.json, tools/plugin-check, template/, gen_sleep/, gen_notify/, gen_replaygain/, gen_lyrics/, gen_remote/)
```
File layout rule: keep the type and stored properties in the main file, split topics into adjacent `Type+Topic.swift` files, and keep each file under ~600 lines.

## Key Entry Points
| File | Purpose |
|------|---------|
| [PlayerCoordinator.swift](YarixAmp/Core/PlayerCoordinator.swift) | Central coordinator connecting audio, playlist, skin and windows |
| [SkinManager.swift](YarixAmp/Skin/SkinManager.swift) | Dynamic skin loading, switching, and fallback to base-2.91.wsz |
| [SpriteCatalog.swift](YarixAmp/Skin/SpriteCatalog.swift) | Swift names for the [Rust sprite catalog](crates/core/src/skin/sprites.rs) |
| [AudioEngine.swift](YarixAmp/Audio/AudioEngine.swift) | Mac graph host for Rust mixing controls, DSP and visualizer analysis |
| [Plugins.swift](YarixAmp/Core/Plugins.swift) | Plug-in discovery, installation, execution and shared cache |
| [WindowLayoutManager.swift](YarixAmp/Windowing/WindowLayoutManager.swift) | Magnetic docking, edge snapping, 2x scale, and shade mode |
