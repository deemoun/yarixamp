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
Install the hashed build tools from scripts/dmg-requirements.txt in a Python 3.11+ virtual environment.
Run `python3 scripts/package_macos.py` on a logged-in Mac. Use the same
packager in manual CI. Build the ZIP in fresh staging, validate the extracted
app, compare both helper entitlements with the checked-in policy and keep
a checksum alongside each ZIP and DMG. Build the DMG from the verified app.
Check its Applications link, signature and contents after mounting read-only. Cross-built Intel archives need a native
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
Keep scheduled GitHub checks opt-in per profile in updates.rs. Validate
`.github/updates.json` from main before manual and scheduled release checks.
Never bypass a failed policy lookup or open a feed-supplied URL. Store consent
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

### Android core and Kotlin host · Phases 13.0–13.31

Android and desktop now share `main`. Keep the core
an rlib. Keep JNI in `crates/android` and use only the application context
for process-wide CPAL initialization. PlaybackService owns the Rust session,
queue, mix, focus, MediaSession and notification. Keep JNI transport and
polling on its HandlerThread. MainActivity binds locally and detaches its
observer when hidden. Never retain an activity in the background service.
Use PlaybackService.stop(clearPosition = false) for task removal and the
player close button. Preserve playback on Home, screen lock and rotation.
Keep shared Android AAudio output in playback/output/android.rs. Request
stop and wait for the stream on the control thread before closing it.
Reopen interrupted local playback on Play. Never auto-switch a USB DAC to speakers.
Promote playback only after a user action. Release the wake lock on pause
and stop. A noisy route or manual pause must cancel pending focus resume.
Use the opt-in media instrumentation only on a disposable fixture queue.
Use `yarixamp-core` with `default-features = false` and `features = ["radio"]`
for the app. Keep `local-playback` independent of HTTP for the offline core.
The default `library` feature provides SQLite. Desktop `playback` also
enables the library and network dependencies. Gate native movie readers
on `movie_codecs`. Keep process-based decoders out of Android builds.

Use the shared WSZ reader and sprite catalog for the embedded Afterglow skin.
Use 275-unit classic panels in Afterglow.kt and the core-validated 354-unit
Winamp Modern artwork in Modern.kt. Match desktop view/modern.rs and keep
touch regions, gesture limits and panel measurements in the same coordinates.
Resolve fixed WAL players in crates/core/src/skin/wal/layout.rs. Use the
validated regions in Wal.kt for previews, drawing and touch targets. Keep
playlist and toolbar colors in sync when applying or removing a WAL.
Validate ClassicPro 1.x and 2.x sheet sets in wal/layout.rs. Keep the 377-unit
player, EQ and playlist artwork in ClassicPro.kt. Never load the external
ClassicPro engine. Test the three panels and removal with generated artwork.
Keep the panel IDs in player.xml aligned with MainActivity and Museum.
Share TrackLabel with QueueEditor. Load covers off the main and playback
threads in PlayerUi.kt. Keep compact buttons accessible and preserve
ClassicPro file icons. Apply WSZ list colors without switching panel layouts.
Share Settings and Effects sections in Options.kt. Reflow on width changes.
Keep WSZ and WAL previews on the download worker with the same layout
as playback. Never replace the active skin or sprite cache during
preview. Import only picked local skin documents up to 8 MiB. Keep private
copies separate from Museum IDs and never delete the source document.
Keep Android Museum searches opt-in. Limit thumbnails to the selected WSZ
page, search the WAL index in memory and fetch WAL files only on selection.
Exercise both formats with the offline gallery fixtures in PlaybackCheck.
Run `android/gradlew -p android lintDebug` after Android UI changes.
Keep queue edits keyed by stable row IDs and send the full mix to the worker.
Apply it before starting each new session. Test portrait and landscape on an emulator.

Keep Android About in MainActivity.kt. Open GitHub only on an explicit tap.
Preserve the final position and duration in Native.tick before clearing a deck.
Keep playback recovery in PlaybackService.kt. Read the media route on Android
13+ and use the AAudio device ID when needed. Never infer the active route
from the list of connected devices. Keep route details and station addresses
in memory only. Exercise interruptions and restarts in RouteCheck.kt. Only skip failed automatic
opens on system output. Bound retries by stable row ID. Check failures with
RecoveryCheck.kt through the disposable media instrumentation.

Keep Android file checks and picker previews in Repair.kt. Never open a
missing playlist reference as a provider URI. Commit confirmed repairs in
Library.repair and keep stable queue IDs. Release affected decks promptly
on eject and never autoplay on mount. Run RepairCheck on disposable data.

Keep recovery snapshots in Session.kt on the storage executor. Back up only
the working queue, preserve damaged databases and never resume automatically.
Keep picker tokens in saved state and diagnostics limited to fixed categories.
Run SessionCheck with disposable data only.

Keep search and gestures in QueueEditor.kt and edits in PlaybackService.
Hold removed document grants through Undo. Keep Play Next and Repeat One
consistent across native peek, preload, handoff and manual skip.

Keep Visualizer.kt on the existing session scope. Allow one outstanding
read on the playback worker and suspend sampling when paused or hidden.
Check the spectrum, waveform and stereo levels with PlaybackCheck.

Keep NowPlaying.kt on MainActivity's existing playback observer. Reuse the
queue adapter and service transport. Read metadata and bounded local artwork
on the storage executor in Artwork.kt. Keep system thumbnails at most 256 px.

Use Android SQLite in Library.kt for the MediaStore index and playlists.
Share Library.catalog between paged browsing and full-result queue actions.
Keep the adaptive grid, list, album detail and mini-player in Browser.kt.
Keep MediaStore changes transactional and cancellable. Preserve offline
volumes and check incremental writes with LibraryCheck.kt. Preload audio
on the dedicated executor so scans cannot delay the next file. Key favorites and play
history by document and CUE position. Record only successful local opens
and handoffs. Load bounded local covers off the UI and playback threads.
Keep queries and transactions on the storage executor, separate from playback.
Reserve the empty list name for silent queue restoration. Preserve row order,
duplicates and references to unavailable documents. Never modify media files.
Request audio access only on Scan. Keep + Files usable without library access.
Retain read grants only for referenced documents and bound temporary stream copies.
Resolve playlist paths only against picked documents or a granted tree in
PlaylistFiles.kt. Keep folder scans separate from MediaStore. Use the shared
Rust playlist parser and preserve source names independently of titles.
Keep folder CUE rows in source-time order. Give each deck its own cursor.
Bound unlinked album copies to 2 GiB and reserve free space. Keep optional
FLAC metadata out of the picker range reader in playback/flac.rs.
Pass CUE ranges to both decks and keep seeks relative to the track. Check
PlaylistCheck.kt through PlaybackCheck and compare PCM in the core player tests.
Enable the core `ape` feature in the Android bridge only. Use the seekable
OxideAV demuxer in playback/ape.rs on the PCM producer for both decks.
Keep external APE samples under ignored build paths. See android/README.md
for the optional real-file checks. Keep the OxideAV notice in the APK.

Install the Rust targets with
`rustup target add aarch64-linux-android x86_64-linux-android`.
Run `scripts/check_android_core.sh` to build both release rlibs and
type-check tests. Run `cargo test --locked -p yarixamp-core --no-default-features --features local-playback`
on the host and the full workspace tests for desktop regressions.
Record device testing separately from cross-compilation.

Store resume milliseconds only on the working queue in Library.kt. Update
selection and offset together on the storage executor. Keep restoration
silent until Play. Stop clears the offset. Keep the title gestures away
from sliders and avoid moving the playlist during a user scroll or fling.
Test disabled preferences, rotation, page boundaries and cold restart.

Pass an owned, seekable regular file to `Session::prepare_file_at` on the
control thread. Run the returned job on a worker and commit the result
with `play_prepared`. Pass only the extension as a decoder hint.
Never turn `content://` into a path or reopen a display name. The host
must handle partial descriptors, pipes and revoked access before handoff.
Keep the APK offline by default. Use disposable media and loopback stations.
The 19-value JNI mix ends with rate, semitones, reverb percent, room and LFE
percent. Force rate 1 for live sources. Use live::Tuner on explicit selection
only. Never persist stream URLs or restore a network connection. Keep catalog
hosts fixed and archive IDs validated. Reuse the Rust WSZ and static WAL
readers and fall back to Afterglow for missing sprites. See NETWORK.md.

Build the APK with `android/gradlew -p android assembleDebug`. Read
[Android build and test steps](android/README.md) before running the
instrumentation check on a disposable emulator. Validate both ABIs,
16 KB alignment and the absence of write and all-files permissions.
INTERNET supports user-initiated radio and skin requests only.
Limit READ_EXTERNAL_STORAGE to API 32 and below. Use READ_MEDIA_AUDIO on API 33+.
Keep signing keys, SDK paths, APKs and generated media out of Git.
Keep Android MediaExtractor input descriptor-only. Feed the system
MediaCodec compressed AAC packets from the existing radio parser. Compile
the NDK bridge with the Android app's radio feature. Preserve the SDK-free
local core check. Keep AAC samples in test assets only. Peek before preload,
invalidate on seek and queue edits, and advance only on a successful handoff.
Apply ReplayGain per source before playback. Exercise both AAC profiles on
loopback and run the gapless mixer and tagged gain tests after audio changes.

Keep PlaybackService private. CarBrowser must validate callers before binding
and publish the existing session token. Resolve car IDs against queue rows
or the local index. Never accept a path, stream or content URI from a client.
Keep artwork local, bounded and off the control and audio threads. Reject
stale results after a row change. Keep widget controls explicit and immutable,
with periodic updates disabled. Exercise SystemCheck.kt through the media
test on a disposable emulator. Report head-unit testing separately from
platform MediaBrowser and simulated headset checks.

Keep android.yml (debug) and rust.yml (Main Release) manual-only.
Share .github/actions/android-apk. Keep production signing on a separate
read-only runner. Only the draft job has write access. See phase 16.2 below.
Skip the spectrum on hidden playback ticks. Keep fast polling near handoffs.
Release local output after five seconds on pause and reopen at the selected
position. Run BackgroundCheck on a disposable queue and verify cold recovery.
Keep long playback probes in androidTest. Use the [soak procedure](android/README.md#long-playback-check)
on a disposable queue. Compare visible and screen-off samples separately.
Verify the playback wake lock is released after Stop. Emulator CPU time,
memory and playback position cannot establish battery life or audible continuity.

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
Keep the output sink alive. For manual desktop selections, reserve with `prepare_track` before dispatch,
signal cancellation on replacement or Stop and reuse up to four workers
with unbuffered job channels. If all four workers are busy, run the same
desktop executable in local decoder mode. Keep a single replaceable child
and pipe relay. Keep file paths on stdin, PCM bounded and process cleanup
off the mixer. Never use this path for plug-ins, converters or streams.
Call `play_prepared`
only on the control thread for the latest selection. Keep non-selection
commands ordered. Run the silent `switch_on_device` probe in PERFORMANCE.md.
Use `load_track` for automatic local playback and CUE handoffs,
and `load` for an explicitly opened stream. Send controls via `session.player()`.
Call `tick` and drain `poll_event` on the control thread. Handle completion
once using the current track ID and overlap. The queue retains at most 64
events and combines consecutive position updates. Use `track()` and `status()`
for the current state. Keep CLI parsing in the CLI.
Use `seek_target` for local playback. Reject direct seeks on live decks.
Keep HTTP and HLS decoding on the producer in core/live.rs. Route desktop
episode seeks through Tuner and live seeks through the bounded PCM window.
Keep the stream list in memory, separate from the local queue. Never restore
stream URLs on launch. Test with loopback servers and disposable profiles.
Test both decks with an in-memory mixer and run the Mac suite for bridge changes.

Keep decoded surround PCM in standard speaker order. Route both current
and gapless decks through playback/downmix.rs after DSP. Set the session
output channel count when opening or replacing a device. Run
`cargo test --locked -p yarixamp-core --features local-playback surround`.
Set YARIXAMP_TEST_FFMPEG to a local FFmpeg executable to encode extra
disposable test files. Never launch it from playback.

Keep transition decisions in [scheduler.rs](crates/core/src/scheduler.rs).
Report progress before scheduling. Use the playable end for trimmed tracks.
A crossfade emits Finished once with the remaining overlap. A gapless action
only prepares the next source. Advance the queue at the boundary and retain
the playing deck. Keep scheduler locks, file opening and event polling off
the render thread. Run `cargo test --locked --workspace --test player` for
sample continuity and fade envelopes. Phase 5 needs native device tests.

### Desktop stream recovery

Keep recovery in live.rs and live/episode.rs on the producer thread.
Use the tuner lifetime for cancelable waits. Keep live reconnection separate
from HLS sequence retries and validated podcast byte ranges. Do not mark a
failed transfer as played. Use loopback fixtures for disconnects and EOF.
Do not add background connections or hardcoded service shortcuts.

### Desktop podcast subscriptions

Keep RSS parsing and bounded transfers in live/podcast.rs and the profile
index, temporary downloads and UI in setup/podcasts.rs. Fetch only on
explicit action. Never request artwork or reconnect on offline playback.
Keep new profiles and the RSS input empty. Never ship preset feed URLs.
Test with loopback feeds. The ignored radio_t test additionally requires
YARIXAMP_TEST_RADIO_T=1 and downloads a real episode into a disposable profile.
Keep it out of automated runs.
Match downloaded episodes only inside the profile Podcasts directory.
Share episode_id between online and offline playback. Keep playback history
in session.json and leave the confirmed download queue in memory. Check
episode_stream_to_download with a local audio device and a loopback server.
Delete only indexed, confirmed copies. Preserve the subscription and marks.

Phase 17.4 keeps OPML import and export local on the podcast worker. Never
fetch imported feeds, follow OPML includes or export listening data. Pass
episode-to-feed fingerprints to the audio worker. Keep podcast-speeds.json
separate from the global speed and session restore. Reuse Player::set_speed
for pitch compensation. Keep sleep deadlines in memory on the audio worker,
route expiry through Stop and test expiry without waiting in real time.

### Native windows and skins

Keep Afterglow as the only bundled skin and default (`None`). Accept the
legacy `builtin:Afterglow` setting. Keep Museum access opt-in in museum.rs and museum/.
Use App::panel for auxiliary windows. Keep Settings and Skin Museum drawing,
input and accessibility aligned with windows::PanelFit when resizing.
Use Display::panel_dpi for the library and support dialogs. Use YarixCheck and YarixPopup in native panels (theme.m). Preserve
saved zoom and default new profiles to 1.5×. Confirm removal and validate the
download inside the profile's Skins directory before touching the file.
Open Installed locally. Only explicit online searches, pagination, installation
and explicit Classic or Winamp Modern downloads may contact the Museum. Build URLs from fixed hosts and validated
IDs. Map static WAL resources in crates/core/src/skin/wal.rs. Never execute
MAKI or resolve external resources. WAL previews and installs share validated
archive bytes only on the requested page. Keep restoration, hotkeys and automated tests offline. Regenerate
`resources/Afterglow.wsz` with `cargo run --locked -p yarixamp-core --example afterglow`.
Append `-- --icons` on macOS to regenerate the app, menu and Finder artwork.
Refresh public previews using the phase 16.4 procedure below.

Keep `./run.sh --gui` as a macOS alias. The player in `crates/desktop` uses
winit for events, softbuffer for pixels and rfd for local file selection.
Keep hit testing in skin coordinates. Keep transient menus in windows/popup.rs
and view/context.rs, independent of saved window geometry. Scale menus with
player zoom within readable limits. Anchor Modern dropdowns to their headings.
Use YARIXAMP_TEST_POPUP=1 with --smoke-test to verify the main and EQ menus,
page navigation and dismissal. Keep preset hit tests and labels in view/context.rs.
Share tooltip targets in cursor.rs and use the current playlist mode. Keep
Settings navigation, focus and accessibility on the same sidebar geometry.
Test mixed DPI and monitor removal in layout.rs. Keep the original Modern WAL
outside Git. Set YARIXAMP_TEST_MODERN to its path for the ignored
verified_modern_install loopback test. Keep Winamp Modern drawing and hit
targets together in view/modern.rs. Check the CONFIG drawer seam in layout.rs.
Use YARIXAMP_PREVIEW_SKIN and YARIXAMP_SNAPSHOT_DIR with a local Modern WAL
for desktop previews. Preserve static fallback for other WAL layouts.
Send commands to the audio worker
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
Keep profile-local geometry in `windows/geometry.rs` and `windows.json`,
independent of playlist restore. Use stable keys for native windows in
`desktop_track_window`. Retain the normal size under maximization, capture
closed panels and test DPI changes and missing monitors with temporary profiles.
Create secondary windows on demand and drop them on close. On native
Wayland keep the three skin panels in a single compositor-managed window. Keep docking and reflow in `layout.rs`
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
Keep About, support and update prompts linked to player zoom. Settings,
Media Library, Skin Museum and themed Mac panels use the independent
interface scale (110% by default) before display DPI and screen fitting. Keep label clipping in logical coordinates.
Check all five interface scales at 1× and 2× backing density in panel_preview.
Keep long labels ellipsized and scroll proportional track titles by measured width.
Check Latin and Cyrillic coverage with system_font_previews on macOS and Windows.
Keep font sample PNGs in separate CI artifacts outside the release. Keep third-party
archives and rendered images under ignored build paths.
### Playlist editor

Keep playlist and title fonts in DisplayOptions and library text in
library::Options.text. Use controls::music_font and TextLine::music at display resolution.
Keep the baseline independent of the visible characters during scrolling.
Use playlist_size and the library row height consistently for drawing,
hit testing, drag targets and scrolling. Keep the DejaVu filenames in
controls.rs, build_appimage.sh and package_desktop.py aligned. Android
stores rowFont/rowSize, libraryFont/librarySize and titleFont/titleSize
independently.

Keep desktop row identity, scanning and file operations in `list.rs`, input
and dialogs in `editor.rs` and playlist drawing in `view/playlist.rs`.
Route direct row playback through `App::play_row`. Keep the pending title
local to the view until the worker acknowledges the selection. Never read
tags while drawing playlist labels. Keep cached audio details out of sessions.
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
explicit playback. Pair a library row with its replacement queue in
Command::Select and acknowledge the stable row ID. Invalidate whole-query
reuse on a new search or playlist edit. Keep the decorated library window in `library/ui.rs`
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

### Direct audio · Phase 15.0

Keep output negotiation in crates/core/src/playback/output.rs and its
platform modules. Prepare the decoder before opening a track-rate output.
Keep system output as the default. Never fall back to shared audio for an
exclusive request, raise player volume automatically or enable direct
mode through a settings import. Keep driver code on the output worker.
Load installed ASIO drivers only on explicit selection. Bundle no drivers.
Keep Android USB mixer selection and restoration in UsbOutput.kt and
join its writer before draining or releasing AudioTrack. Keep the original
mixer preference across rate changes. Prepare direct USB successors without
appending them to the old mixer. Keep unsupported routes silent.
Apply the same bit-perfect policy to normal and isolated loads. Bypass DSP,
gain, fades, speed, silence trimming and downmix. Require stereo at unity.
Run cargo test --locked -p yarixamp-core --features playback direct_wav
and repeat with --lib playback::output. Use Output::switch_rate for
desktop and CLI transitions. Preserve stereo frame boundaries and hold
the Mac lease until stop or error. Never reopen a failed direct output
on an automatic skip. Only shorten a track for an explicit skip. Keep
one prepared direct successor and check row identity at handoff.
Recheck pending selections after device negotiation.
Use silent inputs for direct_rate_switches as
described in PERFORMANCE.md. Check PlaybackCheck on Android and run the
hardware matrix in ROADMAP.md before claiming end-to-end bit accuracy.

### Desktop performance

Follow [PERFORMANCE.md](PERFORMANCE.md) for isolated macOS Release comparisons.
Compare an installed Classic and Afterglow with `--skin /path/to/Classic.wsz` and `--skin afterglow`.
Keep frame logging behind the Rust `benchmark` feature. Never package benchmark builds.
Recheck the Core Animation layer layout after softbuffer upgrades and
preserve nearest-neighbor CPU scaling for unsupported surfaces.

### Phase 10.1 — Windows and Linux local audio

Keep AUDIO_EXTENSIONS in desktop list.rs shared across all three desktops.
Use core playback/formats.rs for the CLI and GUI and audio/midi.rs for bounded offline synthesis. Preserve
cancellation and release timing. Never download instruments at runtime.
Keep Windows Setup, the two Settings pages, installer tests, AppImage MIME
types and Rust notices in sync. Never modify real user defaults in tests.
Run `cargo test --locked -p yarixamp-desktop local_audio_formats` and
`cargo test --locked -p yarixamp-core --features local-playback playback::formats`.
Keep the native CLI fixture step in manual CI and test hardware separately.

### Phase 10.2 — Local video and panel docking

Use desktop movie.rs and movie/screen.rs on Windows and Linux. Decode local
VP8, FFV1 and MJPEG on the picture worker with core video/reader.rs.
Follow Session source time and keep only one outstanding request.
Use the same reader for a supported audio track or a seekable silent clock. Keep MP4, MOV and M4V in VIDEO_EXTENSIONS. Never
launch external converters or player plug-ins from this path. Keep
AVFoundation and the signed offline converter role on macOS.
Run the reordered_frames, local_movies and movie_clock_uses tests and set
YARIXAMP_TEST_MOVIE to an absolute local fixture only during --smoke-test
on Windows and Linux. Verify a displayed frame and actual window positions.
Use the backend selected by winit. Test the physical cursor on Windows and X11.
Ship YarixAmp.app and YarixAmp executables. Keep the internal Cargo package,
existing profile paths and application identifiers stable across upgrades.

### Codec policy (supersedes Phase 10.3)

For local H.264, HEVC and AAC, use only installed Apple media APIs,
Windows Media Foundation or Linux GStreamer. Never bundle, fetch or
install these codecs. Allow stream copy in the offline Mac converter.
Keep MPEG-4 Part 2, VP9, AV1, AC-3, E-AC-3 and DTS disabled. Keep the AVFoundation format check for
every track and require the open codec manifest in both converter paths.
Allowlist required small synthetic fixtures in .gitignore. Keep long samples under build/.
The FFmpeg source archive stays unmodified for license compliance.

### Phase 10.4 — Skinned video and tracks

Use movie/catalog.rs for bounded tx3g reads and movie/overlay.rs for skin
tiles, hit testing and captions. Keep window events in movie/screen.rs and
use the existing Session and SeekDrag for transport. Audio IDs on Windows
and Linux are FFmpeg stream indices. Keep language matching and local
SRT loading in video/tracks.rs. Use scripts/fixtures/open-dual.mp4 for
named_audio_and_timed_text and skinned_movie_controls. Set YARIXAMP_SNAPSHOT_DIR
to an existing folder to inspect the video renders. Verify gestures and
fullscreen on a real desktop separately.

### Phase 10.5 — Extended local video

The Windows and Linux builds use scripts/build_video_codecs.sh and the MSVC
wrapper scripts/build_video_codecs.bat. Keep the exact FFmpeg archive and
license in vendor/FFmpeg, and include the matching player source in each
draft. Rebuild the native libraries after changes to the build flags.
Use core video/reader.c only for the FFmpeg API. Keep file ownership, time
conversion, picture requests and PCM in video/reader.rs. Never enable URL
protocols, external inputs, networking, encoders or a system FFmpeg fallback.
Keep all movie audio behind the bounded PCM worker during device playback.
Test with movie_codec_sync and system_aac. Set YARIXAMP_TEST_SYSTEM_CODECS=1
on equipped Windows and Linux hosts to require H.264 and AAC. Linux builds
need the gstreamer-app-1.0 headers. Keep runtime loading optional.
On a Mac run scripts/build_video_codecs.sh, then
`YARIXAMP_TEST_CODECS=1 cargo test --locked -p yarixamp-core --features playback --lib movie_codec_sync -- --nocapture`.
Never set this test variable when packaging macOS.
Keep the three long 4K30 decoder jobs exclusive to video_only dispatches.
Respect clean_build in both modes. Bypass cache restores and saves together.
Include the compiler, platform and source inputs in native cache keys.
Never change file timestamps to force a cache hit. Keep the macOS desktop
and helper deployment targets aligned with LSMinimumSystemVersion (14.0).
Check normal AppImage launch when FUSE is accessible and always verify
extraction. Windows Setup and Settings read `Capabilities\FileAssociations`.
Apply the resolved version in both modes. Keep movie_codec_sync mandatory
in the release workspace tests. Check tag availability before the build
matrix and again before creating a draft. Revalidate cached codec builds
against the same allowlist as a clean build. Invalidate native caches when
changing their inputs. Follow PERFORMANCE.md for the generated file.
Keep scripts/video-codecs.txt aligned with the reviewed codec set and
check DISTRIBUTION.md before adding any decoder.
Keep per-format choices
aligned across list.rs, setup/pages.rs, package_windows.py and installer tests.

### Linux and Windows desktop

Keep Linux MIME groups in profile/launcher.rs aligned with assets/linux/yarixamp.desktop.
Only change confirmed groups. Test with a fake xdg-mime in a temporary directory.

Keep Windows Explorer handoff in desktop windows/instance.rs. Route local
paths through the existing import queue. Keep smoke tests and isolated
decoders independent of the running player.
Keep the CLI as the default on Linux and Windows. Use `./run.sh --gui` or
`run.bat --gui` for the desktop. Embed the Afterglow WSZ in both executables
and share archive validation with the disk loader. After a native release
build run `scripts/package_desktop.py` with Python 3.11+ to verify the extracted
app outside the checkout. Linux CI uses Xvfb and Weston. Test real desktops and
physical audio outputs separately. Ship DejaVu Sans and its package notice in both Linux desktop formats.
On Windows run `python scripts/package_windows.py` after packaging.
Keep the MSI UpgradeCode stable and the per-user install separate from
the roaming profile. Keep Windows file handlers in `scripts/package_windows.py`
aligned with the desktop loader and crates/desktop/src/windows/file_types.rs.
Exercise registry edits under a unique test key only. Require per-format opt-in for Open with and let users
choose defaults in Windows Settings. Run `scripts/tests/windows_installer.py` only on a
disposable GitHub-hosted Windows runner.
Keep both native Linux jobs and pinned AppImage
hashes in sync. Run `python3 -m unittest discover -s scripts/tests -p 'test_release*.py'`
for version handling. Keep the default in the root Cargo.toml workspace
package and refresh Cargo.lock with `cargo update --workspace --offline`.
Generate Mac version fields in the staged plist only. Only apply CI
version overrides in a disposable checkout.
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
Test Finder with two silent WAVs via `open -n -W -a "$PWD/build/YarixAmp.app" first.wav second.wav --args --smoke-test`.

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
`YARIXAMP_FFMPEG_PLUGIN="$PWD/build/plugins/YarixAmp FFmpeg.yarixplugin" cargo test --locked -p yarixamp-desktop sandboxed_movies -- --ignored` on macOS. Test both tracks in `scripts/fixtures/open-dual.mov` and use a silent MJPEG MOV
for GUI smoke tests. Require a displayed frame and a saved position.
For clock checks use a silent local movie at least one hour long, ideally
with two audio tracks, embedded captions and a neighboring language-tagged SRT.
Run `open -n -W -a "$PWD/build/YarixAmp.app" /path/to/movie.mov --args --smoke-test --video-sync`
with stdout and stderr captured. Allow 120 seconds at the start, then 10 seconds
each at halfway, 30 seconds before the end and back at one minute. Skip the
first 1.5 seconds of each interval for seek recovery. For MKV and AVI use
at least 100 seconds of footage. The probe samples 14 seconds at the start
and six seconds per jump, then checks three rapid seeks while paused. Require p95 below 150 ms
and maximum below 400 ms. For a longer first interval set
`YARIXAMP_VIDEO_SOAK_SECONDS=600` with a silent file at least 602 seconds
long. Reject gaps of 500 ms or more between ready playback samples with
advancing audio. These are clock samples, not physical A/V latency.
Keep EBML out of the raw audio probe. Use MJPEG and PCM for converted tracks and copy H.264, HEVC and AAC into temporary MOV files.
See PERFORMANCE.md for the 4K and synchronization checks.
Keep new settings compatible with older profiles. Cover manual advance, relative playlist export
and read-only movie tags with disposable fixtures.

### Mac desktop parity

Keep migration status in ROADMAP.md only. Do not expose legacy profile
imports or migration controls in the desktop. Use `tags.rs` for Cyrillic recovery and ICY title parsing.
Keep built-in audio codecs in the core local-playback feature. Update
`list.rs`, Finder document types, scan tests and tag round trips together.
The AIFF reader in `playback/aiff.rs` bounds SSND reads for Symphonia 0.5.
The lossless M4A and AIFF fixtures are transcodes of `scripts/fixtures/tone.flac`.
Compare decoded samples before removing the boundary check.
Keep AU and Ogg Opus sources in `playback/formats.rs`. Render MIDI offline in `audio/midi.rs` and use
`metadata::read_for_playback` for release timing in both clients.
### Local artwork and File Info

Keep batch selection and per-file verification in file_info/batch.rs.
Apply only checked fields. Test clearing tags and stale files on disposable copies.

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

### Portable plug-in host · Phase 14.2

Keep package policy, API compatibility, validated settings and start eligibility
in `crates/core/src/plugins/package.rs`. Use `plugins/protocol.rs` in Core for
capability checks, owned URLs, command validation, JSON Lines limits, replies
and playlist paging. Create a fresh reader, permission set and reply budget
for each process. Poll the partial-line timeout even when no bytes arrive.
Check process identity before routing any event. Only pass fields authorized
for the receiving process to the playlist serializer.
Keep process launch, file staging, secrets and live network grants in the
platform adapter. Never launch a plug-in directly. Require native isolation
checks before executing external code. Keep automatic loading disabled.
Run `cargo test --locked -p yarixamp-core --lib plugins::` and check the
portable library with `cargo check --locked -p yarixamp-core --lib --no-default-features --target x86_64-pc-windows-msvc --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu`.

### Plug-in verification · Phase 14.8

Keep YARIXAMP_TEST_ZIPS (20 pinned archives) separate from YARIXAMP_TEST_CATALOG
(18 extracted macOS tools). Run signed tests with --test-threads=1 and remove
temporary installations before dropping the profile to reset converter discovery.
Discard results after leaving the catalog. Check the SDK examples with separate
read and control permissions in check_isolation. Verify failure without Bubblewrap
and run the Windows probe on Windows before marking AppContainer verified.

### WebAssembly EQ · Phase 14.7

Keep WebAssembly experimental and off by default. Opt in with the client
Cargo feature `wasm-plugins` or Android Gradle property `-PwasmPlugins=true`.
Use the existing Plug-ins manager only. Never add a separate Settings page.
Build both variants without cleaning and verify the standard APK has no
guest asset, Wasm class or JNI export. Preserve existing eq.wasm files. Use
crates/core/src/plugins/wasm.rs on a worker. Reject host imports and start
functions. Bound compilation input, execution, memory, stack and table growth.
Never run on the audio callback or at startup. Apply only a confirmed complete
curve and save the exact previewed bytes. Keep native tools outside this API.
Rebuild plugins/wasm/warmth.wasm from the SDK instructions and keep it in sync
with its source. Run `cargo test --locked -p yarixamp-core --features wasmi --lib plugins::wasm`
and the disposable Android WebAssembly check in android/README.md.

### Desktop plug-in catalog · Phase 14.6

Keep manual installation available by default. Gate the catalog, its shortcuts and downloads behind the per-launch `--plugin-catalog` flag.
Keep plugins/catalog.json embedded and local. Filter targets in setup/catalog.rs.
Only Get from GitHub can download a plug-in. Do not enable redirects for other
download callers. Verify the pinned bytes before extraction and pass the staged
package to the normal manager for consent. Never start a tool on installation.
Run `YARIXAMP_TEST_ZIPS="$PWD/build" cargo test --locked -p yarixamp-desktop -- --include-ignored setup::catalog catalog_transport`
with the exact release ZIPs. Review hashes after rebuilding and before compiling
the player. Keep the release tag and archive allowlist in scripts/publish_plugins.sh
aligned with the embedded index. Publication requires separate approval.

### Plug-in SDK · Phase 14.5

Keep the standalone Cargo workspace in plugins/template. Share its sdk client
between the greeting and transport examples. Keep portableHost and desktopTargets
in plugins/contract.json aligned with both hosts. Use plugins/QUICKSTART.md
for build and test commands. Only run plugin-check sessions on trusted tools.
Use --target for static inspection. Exercise both real hosts with YARIXAMP_TEST_SDK
as described in plugins/SDK.md. Run python3 scripts/package_plugin_sdk.py and
retest the extracted source archive. Do not ship build output or credentials.

### Windows and Linux plug-in manager · Phase 14.4

Keep installed copies in PortablePlugins under the locked desktop profile.
Use plugin-host/src/manager.rs for UUID directories and validated settings,
setup/manager.rs for the F11 page and portable_plugin.rs for session routing.
Never restore grants, private fields or running sessions. Check permissions
in the host and discard stale session IDs. Test both permission states and
removal with check_isolation in a disposable profile.

### Windows and Linux isolated launch · Phase 14.3

Keep `--plugin` explicit, local and limited to one general API 1 package.
Use `crates/plugin-host` for staging and per-process transport and
`crates/desktop/src/portable_plugin.rs` for playback events. Do not forward
the option via single-instance IPC, restore a plug-in at startup or enable
it in smoke or benchmark runs. Never send private file paths or station URLs.
Require the system Bubblewrap binary on Linux. Never weaken namespace flags.
On Windows verify AppContainer membership, zero capabilities and job
membership before resuming the suspended child. A manifest cannot grant network.
Run `cargo run --locked -p yarixamp-plugin-host --example check_isolation`
on each target. Use only loopback and disposable files. Check fail-closed
startup in a disposable Linux VM without Bubblewrap. Keep the probe out of
release packages. Record native Windows verification separately from builds.

### Plug-in packages · Phase 14.1

Use `.yarixplugin` and the [template](plugins/template/manifest.json) for new
packages. Keep `.macampplugin`, legacy plist keys, document types and installed
registry records working without migration. Never infer a second format if
the selected manifest fails validation. Keep formatVersion independent of API 1.
Use `plugins/contract.json` for the field map and capabilities. Normalize JSON
in `yarixamp_core::plugins::package_manifest` and validate both formats through
`parse_info`. Resolve binaries and resources in desktop `plugins/package.rs`.
Keep the same ID across layouts. Require confirmation and reset permissions
and settings on replacement. Never auto-enable discovered tools.
Keep first-party IDs and API fields stable in each manifest. Stage signed tools
with `plugins/tools/stage-macos`. Set `YARIXAMP_PLUGIN_UNIVERSAL=1` for release
builds and run `python3 scripts/check_plugin_archives.py` on the actual tool ZIPs.
Set `YARIXAMP_TEST_CATALOG` to a clean folder containing the 18 extracted packages
and `YARIXAMP_TEST_PRESETS` to a disposable 9,795-entry MilkDrop package.
Run `cargo test --locked -p yarixamp-desktop -- --ignored release_catalog large_preset_catalog`.
Keep preset packs separate from tool releases. Preserve the 4,096-entry
limit for tools and allow 16,384 entries only for data-only preset packs.
Run `plugins/template/build.sh`, `plugin-check` on a trusted legacy example,
and the signed host tests below. Use disposable profiles and loopback only.

### macOS plug-ins

Keep package copies, live grants, event routing
and failure budgets in `crates/desktop/src/plugins.rs` and its submodules.
Only execute through the signed helper for the selected role. Never persist
network grants or secret fields. Never pass stream credentials to tools.
Use UUIDs for managed directories and fresh tokens for each child process.

Use a disposable profile and set `YARIXAMP_TEST_PLUGINS` to a Sleep Timer
bundle for the GUI smoke test. For signed tests set `YARIXAMP_TEST_APP` to
the app bundle, `YARIXAMP_TEST_SLEEP` to the local Sleep Timer bundle and
`YARIXAMP_FFMPEG_PLUGIN` to the FFmpeg bundle. Also set the two catalog paths above and
`YARIXAMP_SILENT_AUDIO` to a local silent WAV for DSP transitions.
Use absolute paths and run
`cargo test --locked -p yarixamp-desktop plugins:: -- --include-ignored --test-threads=1`.
The network fixture only connects to loopback. Place the Modules, Lyrics,
Notifications, ReplayGain and Enhancer bundles alongside the FFmpeg bundle
for the signed decoder, track and DSP tests.

### External audio and plug-in tools

Build the Rust examples with their existing `plugins/*/build.sh` scripts.
Use `plugins/tools/build-rust` and the locked Cargo workspace. Test all
first-party API 1 tools with `plugin-check` before shipping. Keep decoder
discovery in `plugins/decoder.rs`, AppKit event handling in `plugins/protocol.rs`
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

### Phase 10.6 — Live AAC and HLS

Use the core playback feature for every desktop and CLI. Keep HTTP, ICY,
playlist resolution, cancellation and bounded queues in live.rs. Only
the producer can call live/aac.rs. Validate ADTS before passing frames
to AudioToolbox in live/aac.c, the Windows Media Foundation AAC transform
in video/media_foundation.cpp or the installed GStreamer appsrc pipeline
in video/gstreamer.c. Never pass station URLs to native decoders, stage
streams on disk, fetch codecs or bundle an AAC implementation.
Keep the station cache offline until an explicit list download. Confirm
each desktop connection, including bookmarks. Keep the missing-codec
message actionable and free of addresses, query strings and keys.

Run `cargo test --locked -p yarixamp-core --features playback --lib live:: -- --nocapture`
on loopback. On equipped Windows and Linux hosts set
`YARIXAMP_TEST_SYSTEM_CODECS=1` to require successful AAC decoding.
Also test missing components without installing anything.

### Local audio and HLS

Keep the macOS bounded silence scan in audio/native.rs.
Use metadata::read_local for desktop files. Keep Opus pre-roll intact. Only trim
whole local tracks on load. Verify with local_audio_formats and playback::formats.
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

### Phases 11.1 and 11.2 — Desktop integration

Use layout::drag_dpi with the original mouse-down frames. Avoid rebasing
a live drag on asynchronous window moves. On Wayland keep only displays[0]
for the skin panels. Use layout::stack for rendering and input, preserve
capture through release and leave saved X11 positions alone. Keep the
Wayland app ID aligned with yarixamp.desktop. Test layout:: locally and
check both AppImages under Weston and Xvfb in manual CI. Use
Canvas::draw_stacked for panels narrower than the Wayland window so
playlist resizing preserves display-resolution title text.

Keep Linux handoff in crates/desktop/src/windows/linux_instance.rs.
Use an abstract Unix socket per effective UID and canonical profile.
Check credentials on both ends before sharing paths. Keep requests bounded,
reject remote paths and route batches through Message::OpenFiles. Keep %F
in the AppImage entry. Skip the listener for smoke tests, benchmarks and
isolated decoders. Run the Linux forwards_to_linux_profile_owner test
with a disposable profile. Never change real file associations in tests.

### Phase 11.3 — System playback controls

Share label filtering and media key mapping in crates/desktop/src/media.rs.
Keep the macOS bridge in macos.rs and macos.m. Use media/session.rs to
coalesce Windows and Linux updates. Keep native callbacks on Message::Media
and send commands through App::send. Preserve RemotePlay and RemotePause
semantics and check the track ID again on the audio worker for Scrub.
Never open a path or URL from a media control. Exclude smoke and benchmark
launches from system registration.

Attach SMTC to the main HWND in media/smtc.rs and release event tokens on
shutdown. Do not duplicate SMTC presses through focused-window key events.
Use a local session bus in media/mpris.rs. Never replace another profile's
bus name. Keep file paths and station URLs out of metadata. Check Linux
integration only on an isolated bus with
`YARIXAMP_TEST_MPRIS=1 dbus-run-session -- cargo test --locked -p yarixamp-desktop --bin yarixamp-desktop media::mpris::isolated_session -- --ignored --exact`.
Test rfd with a disposable file chooser portal and a timeout:
`YARIXAMP_TEST_PORTAL=1 timeout 90 dbus-run-session -- cargo test --locked -p yarixamp-desktop --bin yarixamp-desktop portal_test::isolated_chooser -- --ignored --exact`.
Run `cargo test --locked -p yarixamp-desktop media::` for shared controls.
Check headset and lock-screen behavior separately on actual desktops.

### Phase 11.4 — Windows and Linux system tray

Keep the action list and player visibility in crates/desktop/src/tray.rs.
Post Message::Tray from native callbacks and reuse App::send, the existing
file picker and normal event-loop exit. Leave the saved panel selection,
playback worker and auxiliary windows intact. Restore on OpenFiles and on
tray loss. Without a confirmed icon use normal minimization. Keep Close
as Quit. Suppress tray registration in smoke tests and benchmarks.

Use tray/win.rs for Shell_NotifyIconW, the main HWND subclass and Explorer
restarts. Keep the winit icon borrowed. Use tray/linux.rs for StatusNotifierItem
and DBusMenu on the local session bus. Only hide after watcher registration
and host confirmation. Remap the Wayland stack from the live view on Show.
Use `YARIXAMP_TEST_TRAY=1 dbus-run-session -- cargo test --locked -p yarixamp-desktop --bin yarixamp-desktop tray::linux::isolated_tray -- --ignored --exact`
on Linux. Exercise tray loss and repaint in the disposable desktop smoke test.
Check real shell menus, focus and media keys separately.

### Phase 12.0 — Launch

Use the [launch checklist](ROADMAP.md#phase-120--launch) for stable 1.0
builds. Read the default version from workspace.package.version in Cargo.toml.
Use a new numeric patch version for a new public build. Check About, CLI,
installers, archive names and the GitHub tag against the resolved version.
Keep README download instructions and workflow notes aligned with the actual
assets. Use original Afterglow screenshots and disclose signing and codec
limits. Keep matching sources and notices next to binary downloads.
Run release tests and actionlint after changing packaging or workflow notes.
Keep workflow_dispatch as the only trigger and release creation draft-only.
Never mark native checks complete from a cross-build. Record actual results
before publication. Pushing, dispatching CI and publishing need explicit approval.

### Phase 16.0 — Pre-release audit

Test a disposable copy made from `git ls-files -co --exclude-standard -z`
before staging. Compare the final staged set against that copy. Scan all Git
refs including merge diffs and the actual candidate files with redaction.
Inspect archive findings individually. Never upload the checkout, lockfiles,
signing keys or scan results to a scanning service. Check the workspace,
both DSP lockfiles and the SDK lockfile against local advisory data.

Keep the Android Gradle notice task aligned with the selected features and
both ABIs. Verify the APK contains LICENSE and Rust notices. Preserve path
remapping in Android, the SDK and native plug-in builders. Check every ZIP
with scripts/check_plugin_archives.py and test catalog installation from
the exact pinned bytes. Never change hashes just to satisfy a failing test.
Keep the plug-in tag on the matching player commit. Use local checks only
unless the user authorizes dispatch, push or publication separately.

### Phase 16.1 — Playback stability and upgrades

Follow PERFORMANCE.md for the accelerated FLAC and repeated switch probes.
Keep real-time, accelerated and device measurements separate. Run memory
inspection separately from timing. Report obscured windows and failed runs.
Keep benchmark launches out of system media controls. Check transport
transitions before diagnosing a redraw stall. Preserve media controls in
normal builds and run the Mac integration probe after menu ABI changes.
Use disposable 1.0.3 profiles with update checks off. Quit normally and
compare settings, session rows, shuffle order and position after two
reopens. Keep the original session fixture independent of current serializers.

### Phase 16.2 — Android release signing

Follow [the Android build guide](android/README.md#manual-apk-build).
Build assembleRelease and lintRelease before running
`bash scripts/package_android.sh trial`. Sign only a copy with a fresh
temporary key outside the workspace. Do not save keys or passwords in
Gradle, caches or artifacts. Keep debug checks intact. Use a disposable
emulator for installation. Never uninstall an existing user profile or
publish a trial. For production, run package_android.sh release
only with the permanent key. Keep the certificate pin, main-only
android-production environment and step-scoped secrets. Transfer only
the unsigned APK and notices to the signing runner.

### Phase 16.3 — Plug-in release audit

Run `CARGO_NET_OFFLINE=true scripts/publish_plugins.sh 1.0.4 --check`
from a prepared checkout with all reviewed ZIPs and cached native sources.
A pre-tag check verifies local assets only. Never omit --check during an
audit. Keep the SDK version independent of the catalog tag. Follow
[RELINKING.md](plugins/RELINKING.md) in a fresh extraction of the native
source kit. Never overwrite pinned packages with rebuilt ZIPs.
Check the SDK examples with the signed offline helper. Verify the public
tag and asset URLs separately after authorized publication.

### Phase 16.4 — Release documentation

Compare CHANGELOG.md and .github/release-notes.md with the previous
desktop release. Keep the optional Intel links on a single line. Render
the template locally with and without Intel, check every asset and tagged
image, and keep unpublished plug-ins and Android trials out of downloads.

On macOS create an empty folder under build/ and set YARIXAMP_SNAPSHOT_DIR
to its absolute path. Run `cargo test --locked -p yarixamp-desktop --
afterglow_is_default_and_reversible render_catalog controls_and_preview`.
Review the synthetic Afterglow renders. Copy only afterglow.png,
desktop-audio.png, desktop-radio.png and desktop-catalog.png into guide/images/, plus
library.png as desktop-library-1x.png. Use the unfiltered library view.
Check README and manual anchors after renaming any headings.

### Phase 16.6 — Desktop release candidate

Keep radio actions aligned with the selected station and available pages.
Check the enabled offline encoder for each optional Disk Writer and CD format
before decoding. Keep the signed helper and staging checks at execution time.
Use a clean manual build for 1.0.5 and verify draft assets against SHA256SUMS.
Leave the prior draft, plug-in archives and Android signing keys untouched.

Keep the Defender scan before the first installer test and verify the MSI and EXE
hashes again before upload. Keep the manual Windows Defender rescan read-only.
Never run recovered binaries. Use the original artifact ID and ZIP digest
from the upload log. A missing scan or stale definitions must fail the job.

### Desktop 1.0.6

Build the MSI with CPython 3.12 x64 and Rust MSVC on Windows. Snapshot
registered formats in AppSearch before showing migration only for an existing
per-user Inno installation. Keep scripts/windows_migration.rs limited to the
fixed Settings URI and checking the uninstall key. Never run an uninstall
command from the registry. Require user confirmation in Windows Settings.
Test silent refusal with and without DisplayVersion and format retention
using disposable keys. Verify MSI
upgrades. Require matching uploaded release assets before notifying.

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
