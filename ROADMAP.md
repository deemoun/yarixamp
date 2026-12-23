# YarixAmp roadmap

YarixAmp is an independent MIT-licensed fork of [MacAmp](https://github.com/alexrel/macamp).
Keep the classic skinned player fast, usable offline and free of telemetry.
**Phase 9 is in progress. The macOS arm64 candidate is under test.** The desktop, command line,
optional tools and tests build without Swift or an Xcode project. Apple
Silicon macOS is the current validation target. Hardware, live services
and release checks remain open before distribution.

### macOS migration inventory

Keep this inventory in the repository. The desktop uses Rust, Objective-C
system adapters and C plug-in helpers. It preserves the desktop profile. Keep platform migration out of the player UI.

| Area | Rust desktop today | Remaining Mac work |
| --- | --- | --- |
| Playback | Player, queue, seeking, fades, gapless, output selection, EQ, DSP, Opus stereo downmix, AU, MIDI, AAC-LC, local HE-AAC and optional silence trimming | Other system decoders, discrete surround and hardware checks |
| Library | Local SQLite, scans, search, playlists, bookmarks, local album art, File Info, Subsonic, UPnP, library preferences, smart views, separate ID3v1 and ID3v2 controls and bookmark management | Verify unusual third-party tags and large real-world catalogs |
| Radio and video | ICY, station catalog, HLS with AES-128, AAC fMP4 and byte ranges, native video, offline FFmpeg | Live HE-AAC, long playback and physical latency |
| Mac integration | Menus, shortcuts, media keys, Finder services, default applications, document icons, menu bar, login settings, output changes and accessibility controls in five windows | VoiceOver, live Finder Services, login approval, sleep and device disconnection |
| Disc and export | Playlist export, Disk Writer, Audio CD playback and ripping | Physical drive tests |
| Visualization and extensions | Spectrum, waveform, AVS editor, MilkDrop, GOOM Cube, Studio settings, FFmpeg, renderer and DSP plug-ins, ReplayGain, lyrics, notifications, multi-song renderers, remote commands, skinned windows, library and menu integration | Live third-party compatibility and audible DSP transition checks |

Phases 0–7 record historical decisions, including references to the retired
host. Use revision `d175926` for the final comparison source. Current
build commands and ownership are in README.md and AGENTS.md.

## Migration rules

- Keep the Mac app working after each change. Capture existing behavior in fixtures,
  compare against the historical host at `d175926` when checking parity.
- Share one Rust library between the CLI and macOS app. Keep platform APIs, windows, hotkeys and accessibility
  in the host.
  Document ownership, errors and threading at the boundary.
- Test invalid inputs and preserve existing playlists, settings and user files.
  Measure idle CPU, memory and playback performance before replacing an engine.
- Keep network services optional. No accounts, analytics or unsolicited requests
  for local playback. Keep listening history local, optional and erasable.

## Phase 0 — Independent builds and privacy (in progress)

### Ownership and releases

- [x] Retain the original MIT notice and credit the fork in the README.
- [ ] Audit bundled assets, fonts, presets, plug-ins and dependencies. Record license,
      source, modifications and distribution requirements in third-party notices.
      Check projectM and GOOM source and relinking requirements, AVS notices and
      rights to both copies of base-2.91.wsz. Replace uncleared artwork before release.
- [x] Include the original MIT license in app resources and verify the Debug copy.
- [ ] Ship notices and required sources with each distribution. Verify the packaged files.
- [x] Rename the Xcode project, app, UI, built-in skin titles, Finder services
      and build outputs. Credit MacAmp in About and keep shared file types readable.
- [x] Isolate preferences under `com.deemoun.YarixAmp`, session data, library,
      caches, skins, installed plug-ins and the fork's Plex and Jellyfin Keychain services.
      Never import another player's profile automatically.
- [x] Replace upstream release and support links. Remove the upstream Last.fm API credentials.
- [ ] Choose a distinct app icon and check both installed apps side by side on macOS.
      Verify file handlers, login items and global hotkeys with both players running.
- [ ] Prepare and test a release process for this fork before publishing.

### Network behavior

- [x] Remove the upstream updater, signing feed, settings and release tooling.
- [x] Block offline requests through the shared download path, including remote playlists.
- [x] [Audit network access](NETWORK.md) across sessions, streams, LAN discovery and plug-ins.
      Check in-flight requests when switching offline. Make fresh profiles offline by default.
- [x] Remove the embedded browser and Last.fm from the core. Keep radio,
      server access and CD lookups opt-in. Check saved URLs for sensitive data.
- [x] Sample the Debug coordinator at startup, idle and local playback with nettop and lsof.
- [x] Sample the packaged Release app with a loopback control using `scripts/audit_network.py`.
- [x] Test a temporary network restriction on child processes, Remote and Lyrics.
- [x] Prototype [App Sandbox for plug-ins](NETWORK.md#app-sandbox-prototype) with default-deny
      networking, session grants and restart on role changes.
- [ ] Separate listener and client grants, isolate plug-in storage and broker file access.
      Verify descendants, external volumes, credentials and signed distribution builds.
- [ ] Capture packets during packaged app launch, idle, local playback and offline mode.
      Test explicit online actions separately, including third-party plug-ins.

### Build foundation

- [x] Record the Swift baseline. At `a5bb28b` the Debug build succeeded, but
      `SkinTests.swift` failed when resetting the HD skin to the classic skin.
      The standalone runner now finds the tracked WSZ in `YarixAmp/Resources`.
- [x] Run the Swift suite against the renamed target in a temporary home.
      Three optional decoder checks require separate builds of in_mod, in_gme and in_ffmpeg.
      UI snapshots require YARIXAMP_SNAPSHOT_DIR.
- [x] Add a Cargo workspace and configure macOS, Linux and Windows CI.
- [ ] Verify native CI runs on all three platforms.
- [x] Link the Rust static library from Xcode and the standalone Swift test runner.
      Verify Debug on Apple Silicon and the Release bridge on arm64 and x86_64 (Rosetta).
      The C ABI borrows input bytes synchronously. Swift copies each returned buffer
      and releases it once with `yarixamp_free`. A null buffer indicates failure.
- [x] Build the current checkout with run.sh and run.bat. Package native CLI
      archives and native macOS apps on workflow_dispatch with optional Intel packages.

Exit when the independent Mac build passes local playback and privacy checks,
ships the required notices and calls the portable core on both Mac architectures.

## Phase 1 — Playlists and metadata

- [x] Use Rust for M3U EXTINF metadata in the Swift playlist reader.
- [x] Port M3U/M3U8, PLS, XSPF and CUE parsing and export where supported.
      Test encodings, relative paths, URL restrictions and malformed inputs.
- [x] Share queue navigation, repeat, shuffle morphing and ID3v1 reading.
- [x] Compute row order for batch deletion, crop, drag and keyboard moves in Rust.
      Keep visible selection, the current row and autosave in Swift. Rust owns shuffle history.
- [x] Read Vorbis comments from FLAC, Ogg Vorbis and Opus in the portable core.
      Compare with AVFoundation and test truncated blocks and multi-page packets.
- [x] Read common ID3v2.2, ID3v2.3 and ID3v2.4 text frames and comments in Rust.
      Check declared frame lengths before decoding. Test UTF-16, broken tags and
      the shared Rust writer against a disposable MP3 copy.
- [x] Prefer playlist titles, then ID3v2, ID3v1 or Vorbis metadata in the CLI.
- [x] Plan queue insertion, stable sorting and exact URL deduplication in Rust.
      Use the macOS locale for comparisons and keep CUE ranges distinct.
- [x] Read local container metadata, technical properties, MPEG frame flags and embedded pictures in Rust.
      Library and playlist reads skip picture data. The macOS host handles permissions,
      unsupported files and plug-in metadata. Rust includes the MIDI release in playback timing.
- [x] Read AU stream properties and calculate MIDI and RIFF MIDI timing in Rust.
- [ ] Expand parity tests for advanced ID3v2 flags and unusual containers before retiring platform fallbacks.
      Preserve unknown frames and audio payloads before replacing tag writes.

## Phase 2 — Skins

- [x] Load classic WSZ, HD MSZ and directory skins in Rust. Read recognized
      assets in memory, reject unsafe ZIP paths and links, and limit decoded sizes.
- [x] Decode BMP, RLE4, RLE8 and PNG into premultiplied RGBA. Compare all
      36 bundled sheets to the original Swift pixels after transparency masking.
- [x] Share the sprite catalog, bitmap character map, Cyrillic masks and scanline
      color selection. Parse PLEDIT.TXT, VISCOLOR.TXT and REGION.TXT in the core.
- [x] Keep AppKit cursors, sprite cropping, drawing, skin selection, built-in
      fallback and windows in Swift. Include both built-in skins in UI snapshots.
- [ ] Check more third-party skins and compare complete windows across the Swift and Rust hosts.

## Phase 3 — Library

- [x] Move the SQLite store, schema migrations, backups, radio cache, filters and favorites to Rust.
      Keep schema v2 compatible with existing profiles. Test upgrades, rollback and newer schemas on temporary databases.
- [x] Move folder traversal, incremental path indexing, quick search and the saved-view query engine to Rust.
      Swift supplies plug-in extensions and sorts rows using the macOS locale.
      Keep timestamps in seconds since 2001 for compatibility with existing library.sqlite files.
- [x] Apply bookmark additions, deduplication, edits and removals in Rust.
      Keep existing UUIDs, URL strings and the session.json layout.
- [ ] Add optional local listening statistics, smart playlists and album shuffle.

## Phase 4 — Audio

- [x] Add local decoding and optional device playback with Rodio. Exercise
      audio samples and CUE ranges without requiring a physical output device.

- [x] Queue bounded blocks of Rust PCM in the Mac player for supported local
      files. Keep AVAudioFile for preflight and fallback decoding.
- [x] Share the ten-band EQ, preamp, pitch shift and reverb between the Mac
      audio unit and CLI. Compensate pitch when the host changes playback speed.
- [x] Enumerate and route CoreAudio outputs from Rust. Expose CPAL output
      IDs and explicit device selection in the CLI.
- [x] Move track gain, fade curves, equal-power crossfade levels and stereo
      balance into Rust. Mix overlapping CLI tracks through Rodio.
- [x] Replace Accelerate FFTs for player bars, AVS and the spectrogram with
      reusable Rust FFT plans and preallocated buffers.
- [x] Sum the two file players and decoded radio in Rust. Time fades and
      crossfades with a monotonic clock and apply master volume after the tap.
      Swift schedules one-shot completion callbacks for node cleanup.
- [x] Resample supported mono and stereo PCM in Rust on file, range and
      stream producers. Test phase continuity, duration and alias rejection.
- [x] Drive the manual Mac graph from a Rust-managed CoreAudio HAL unit.
      Preserve the native startup fallback and mute verification runs.
- [x] Decode MP3, AAC-LC and Vorbis radio packets in Rust. Feed the mixer
      through a bounded stereo queue with prebuffering and silence on underrun.
- [x] Run the three-bus processing graph in Rust, including plug-in ordering,
      the pre-master visualization queue and final gain. Test muted output.
- [ ] Replace AVAudioEngine source scheduling, format adapters and varispeed
      on the primary path after checking timing and route changes.
- [ ] Cover the remaining system codec and AVPlayer paths, including live HE-AAC and other fragmented audio codecs. Retain native playback until verified.
- [ ] Compare decoding, seeking, gapless playback, crossfade, ReplayGain, EQ, DSP
      and FFT against AVFoundation. Keep the existing engine until parity is verified.
- [ ] Test device changes, sample rates, latency and underruns on real hardware.
      Keep allocation, locks, I/O and Swift callbacks out of the real-time audio callback.

## Phase 4.5 — Shared Rust Player API (complete)

- [x] Share `player::Player` between the Mac mixer and CLI. Publish transport
      state, suppress duplicate transitions, validate seek targets and share
      volume, balance, EQ, preamp, reverb and rate compensation.
- [x] Move Rodio deck ownership, pause, seek, rate and overlap handling out
      of CLI input parsing into `playback::Session`. Test both decks without
      hardware. Keep this adapter available to the desktop client.
- [x] Share load requests, committed track IDs, position, duration and playback
      events through `player::Player`. Reject superseded loads and obsolete
      segment callbacks. Retain the scheduled segment on gapless handoff.
      The CLI uses `Session::load_track`. Mac still opens AVAudioFile and
      remote sources, checks network consent and holds security-scoped access.
- [x] Route next, previous, repeat, peek and shuffle through `player::Queue`.
      Preserve Mac UUID history across playlist edits. Test CUE ranges,
      failed loads, duplicate completion and shuffled repeat boundaries.
- [x] Share transition decisions in `scheduler.rs`. Test exact CUE sample
      continuity, per-channel gain, stale generations, pause, seek, overlapping
      tracks, radio underruns and Mac output recovery. Mac still enqueues
      AVAudioEngine segments. Rodio appends compatible sources on one deck
      and advances crossfades from control-thread ticks. Physical device
      coverage on all platforms remains in Phases 4 and 5.

## Phase 5 — Native Rust desktop

### 5.1 — macOS preview

- [x] Ship a local preview in `crates/desktop` using winit, softbuffer and the
      shared skin renderer assets. Keep the Swift reference available.
- [x] Connect local playback, file drops, multi-file selection, queue navigation,
      seek, volume, balance, repeat, shuffle and waveform display to the Rust session.
- [x] Draw the 275×116 player at 1x and 2x with shade mode, shortcuts and
      switchable playlist and ten-band EQ panels.
- [x] Package the native macOS app with the built-in skin and a separate
      bundle identifier. Check first paint and advancing silent WAV playback on Apple Silicon.

### 5.2 — Windows and skins (macOS implementation complete)

- [x] Create independent player, EQ and playlist windows with one playback
      session. Support per-window shade mode, an in-window context menu,
      always-on-top requests and 1x through 4x scaling.
- [x] Drag all visible skin panels by the player, even across gaps. Move the
      EQ and playlist individually, snap edges and reflow docked panels on
      resize. Resize the playlist in skin tiles.
- [x] Switch local WSZ and 4x MSZ skins from a dialog, file drop or launch
      argument. Fall back per sprite and retain the current skin on load failure.
- [x] Use compositor dragging where global positions are unavailable.
      Type-check the desktop host for Linux x86_64 and Windows MSVC x86_64.
- [x] Apply REGION.TXT to the main player, EQ and both shade modes. Share the
      mask with hit testing. Use native clipping on macOS, Windows and X11.
- [x] Support static CUR and animated RIFF ACON pointers with hotspots,
      timing and sequence tables. Use inactive title sprites and playlist colors.
- [x] Normalize macOS backing scales, handle DPI changes and recover windows
      after monitor removal. Test mixed scales and negative desktop origins.
- [x] Smoke-test all three macOS windows with 12 third-party WSZ files from
      [Webamp's demo collection](https://github.com/captbaritone/webamp/tree/934e9c3b7ddc22a8c250bd942bbadc7068f84c6e/packages/webamp-demo/skins)
      excluding the built-in base skin. Decode 130 cursor files including
      37 animations. Keep external test assets out of distributions.

### 5.3 — Playlist editing (macOS implementation complete)

- [x] Scan dropped folders recursively off the UI and audio threads. Append
      drops to the playlist or replace and play from the main window.
- [x] Select ranges and separate rows, drag groups, move by keyboard, remove,
      crop, sort, reverse and deduplicate without merging distinct cue segments.
- [x] Preserve current row identity and shuffle history through edits. Cancel
      obsolete preloads without cutting off the current source.
- [x] Jump to a track by title, artist or path. Export M3U, M3U8 and PLS
      atomically with local file URLs and segment boundaries.
- [x] Edit title and artist in the list. Require separate confirmation to write
      file tags. Test decoded sample equality on temporary MP3, FLAC, Ogg and WAV files.

### 5.4 — Local preferences (macOS implementation complete)

- [x] Store versioned TOML preferences separately from Swift. Import and export
      settings explicitly from the desktop menu without playlist history.
- [x] Restore skin, zoom, window geometry, panel state, EQ and transport controls.
      Restore queue, shuffle history, cue ranges and position without autoplay.
- [x] Support `--portable` and a `YarixAmp.portable` marker. Relocate media
      and skins under the same root. Lock profiles and replace files atomically.
- [x] Verify session files in isolated macOS smoke tests and type-check Linux
      and Windows builds. Native testing remains in phase 5.8.

### 5.5 — Library and search (macOS implementation complete)

- [x] Open a resizable media library with profile-local SQLite storage,
      portable paths, Unicode text and playlist skin colors.
- [x] Add, rescan and forget local folders. Reuse the core scan index,
      skip unchanged metadata and preserve offline and overlapping roots.
- [x] Run word searches and saved expressions off the UI thread. Filter
      by folder, sort tracks and play or enqueue selections and results.
- [x] Test relocation, cancellation, tag refresh and search. Exercise
      folder-to-playback in the macOS smoke test. Type-check Linux and Windows.

### 5.6 — Visualization and audio controls (macOS implementation complete)

- [x] Render a 19-band FFT spectrum, peak markers and waveform in skin colors.
      Reuse the core analyzer outside the audio callback.
- [x] Enumerate outputs on demand and switch devices while keeping the current
      track, position, DSP settings and pause state. Keep device IDs local.
- [x] Expose speed, pitch, seven reverb presets, fade-in, fade-out and
      crossfade. Persist settings and read profiles from phase 5.4.
- [x] Schedule transitions from source frames across speed changes. Test
      short tracks, stereo spectrum, gapless handoff and silent device switching.
      Smoke-test five windows on macOS and type-check Linux and Windows.

### 5.7 — Performance

- [x] [Measure startup, memory, CPU, redraw cost and package size](PERFORMANCE.md)
      on Apple Silicon at 1×–4× in Rust and 1×–2× in Swift.
- [x] Offload integer skin enlargement to Core Animation on macOS and
      preserve nearest-neighbor scaling in the portable CPU path.
- [ ] Repeat the comparison on a physical Intel Mac.

### 5.8 — Linux and Windows

- [ ] Test pointer capture, pinning, keyboard focus, DPI transitions and monitor
      disconnection on physical displays on all three platforms. Verify native
      region clipping on Windows and X11. Wayland needs an alpha-capable
      presentation path for shaped windows with the current softbuffer backend.

- [x] Package the Linux and Windows Rust GUIs with the embedded classic skin
      and license. Add native builds and extracted archive tests to CI.
- [ ] Confirm the first native CI runs. Check X11, Wayland and Windows
      placement, DPI, file dialogs and output changes on hardware.
- [x] Add a Rust CLI and cross-check it for Linux x86_64 and Windows MSVC x86_64.
- [x] Play direct HTTP(S) streams with explicit CLI opt-in. Test ICY framing
      and initial decoding before EOF on loopback without an output device.
- [ ] Exercise the core through a minimal CLI on both systems. Verify files,
      playlists, live streams, pause, seek and device output.

- [ ] Verify native CLI builds, Unicode paths, output switching and packaged
      artifacts on both systems. Record idle and playback CPU and memory.

## Phase 6 — Desktop parity

- [x] Keep parity tracking in this document and verify direct dependencies
      of the Rust executable and both plug-in helpers during packaging.
- [x] Share Cyrillic text recovery and ICY payload parsing with the Swift client.
- [x] Play local M4A (AAC-LC and Apple Lossless), MP2 and PCM AIFF directly
      in the Mac desktop. Test folder import, seeking and tag edits on copies.
- [x] **6.1 — Local Mac audio.** Play mono and stereo Ogg Opus, AU, standalone
      ADTS AAC-LC, SMF and RIFF MIDI. Reuse the system General MIDI bank.
      Test decoded samples, duration, seeking and tag round trips where supported.
      Retire the Swift renderer and keep the fallback cache adapter.
- [x] **6.2 — Local artwork and tags.** Show embedded covers and nearby JPEG
      or PNG artwork on demand. Follow playback in a separate Album Art panel.
      Open File Info from the queue or library and edit 16 fields, replace,
      remove or export a picture. Keep CUE titles independent.
- [x] Verify writes on staged copies, compare decoded PCM and reject stale edits.
      Test opaque ID3 frames, picture round trips, queue duplicates and SQLite
      search after an edit. Share folder lookup and MP3 writing with the fallback.
- [x] **6.3 — Disk Writer and offline conversion.** Export local files and
      playlist ranges to WAV, AIFF, FLAC, ALAC or AAC. Keep MP3 and Ogg Vorbis
      in the offline helper. Verify decoded frames, cancellation, CUE boundaries
      and collision handling.
- [x] **6.4 — Audio CDs and ripping.** Read mounted CD sessions, play or
      enqueue selected tracks, support opt-in autoplay and explicit MusicBrainz
      lookup. Rip to seven formats with tags, naming templates, relative playlists
      and optional SQLite import. Retire Swift CD and Disk Writer code and ABI.
- [x] Test synthetic two-track discs, enhanced sessions, disc ID, loopback
      lookup, damaged tracks, cancellation, safe names and lossless PCM.
- [ ] Validate insertion, drive changes, playback, seeking, extraction and
      ejection with a physical drive. Check scratched and enhanced discs.
- [x] **6.5 — Subsonic and UPnP.** Add session-only server browsing,
      Subsonic search and playlists, manual SSDP discovery, paged SOAP
      browsing, queue playback, seeking and artwork. Retire Swift clients.
- [ ] Verify real Navidrome and DLNA devices, macOS local network permission,
      slow links and disconnect during playback.
- [x] **6.6 — Default applications.** Group extensions by system type,
      remember previous handlers, add explicit reapplication and Finder Play
      and Enqueue services. Move icon generation and local icon installation
      to Rust. Retire the Swift managers, controls and generator.
- [x] Check aliases, cancellation, handler restoration with fake changes,
      live read-only type resolution and icon changes on disposable signed apps.
- [ ] Confirm system prompts, restoration, Finder Services and icon refresh
      in a disposable macOS account with real default-app changes.
- [x] **6.7 — Library, bookmark and interface settings.** Add per-action
      queue behavior, optional filter restoration, adjustable columns,
      manual radio filters and opt-in startup rescanning. Support batch
      bookmark actions and validated location edits. Add title, playlist,
      window, menu bar, Dock and login controls. Retire corresponding Swift
      preference pages and automatic radio refresh.
- [x] Test portable filter storage and clearing, column limits, bookmark
      identity, invalid settings, panel rendering and packaged playback.
- [ ] Verify login authorization, menu bar and Dock switching in an interactive
      account. Review keyboard navigation and VoiceOver in the desktop.

- [x] Default macOS launch and Make build/run targets to Rust. Keep the Swift
      client accessible through `./run.sh --swift` with its own profile.
- [x] Move the 17 factory presets and EQF codec into Rust. Test Swift round
      trips, remove the duplicate Swift implementation and wire Presets in the GUI.
- [x] Share named EQ preset storage and genre matching through Rust. Support
      explicit preset file import and verify AUTO during crossfade on macOS.
- [x] Remove legacy profile import and migration screens. Preserve existing
      desktop settings, bookmarks, CUE ranges and playlist files.
- [x] Add a classic keyboard and mouse context menu, playlist selection
      bookmarks and independent, portable bookmark storage.
- [x] Connect macOS menus, window commands, Finder documents, optional
      global shortcuts and MediaPlayer controls. Test multi-file launch,
      menu key equivalents and idempotent play and pause on CoreAudio.
- [ ] Verify VoiceOver, physical media keys, headphone routing, shortcut
      conflicts and window recovery across Spaces on macOS.
- [x] Support explicit direct HTTP(S) radio in the macOS Rust desktop with
      ICY metadata, station bookmarks and offline startup.
- [x] Track the global pointer in macOS points across display changes. Verify
      window placement on two monitors and recover inaccessible title bars.
- [ ] Check visual smoothness during live pointer drags across mixed-DPI displays.
- [x] Share Rust HLS variant selection, live sequence tracking, MPEG-TS and packed
      audio extraction with Swift. Test the Rust desktop producer on loopback.
- [x] Share Rust Radio Browser, Icecast, SomaFM and custom list parsing. Add
      confirmed manual downloads, SQLite caching and offline station search on macOS.
- [x] Consolidate desktop General, Audio and radio into Settings.
- [ ] Check public providers and sustained HLS playback on macOS with explicit consent.
- [x] Play local MP4, MOV and M4V on macOS. Route selected audio through the
      Rust Session, sync a muted AVPlayerLayer and handle full screen and subtitles.
      Keep SRT discovery, parsing, drift thresholds and sizing in Rust.
- [x] Add Video, Display and Playback preferences. Preserve offline defaults, EQ and session behavior.
- [x] List audio and subtitle tracks by name, remember languages separately and
      support VIDEO.BMP / MB.BMP frames on the desktop AppKit surface.
- [x] Compare the Rust source clock and muted AVPlayer on a two-hour silent MP4
      for two minutes continuously and after three seeks. See AGENTS.md.
- [x] Test 600 seconds of continuous 4K60 MKV playback at 76 Mb/s and seek
      across a two-hour 4K Main 10 timeline. Verify decoded timing markers,
      B-frame order and exact fragment handoff. See PERFORMANCE.md.
- [ ] Measure physical output latency and uninterrupted two-hour playback on hardware.
- [x] Convert MKV and AVI through a signed offline FFmpeg helper from Rust.
      Verify real fixtures, language and subtitle retention, cancellation and
      rejection of the network helper. Remove the Swift player, track extraction,
      video preferences and movie conversion. Forward legacy opens to Desktop.
- [x] Start MKV and AVI from a bounded window of four-second MP4 fragments.
      Use read-only descriptor input with FFmpeg 1.3. Check forward, backward
      and paused seeks through the offline helper in a packaged app.
- [ ] Complete preferences for advanced visualization, DSP and plug-ins as those features reach parity.
- [x] Verify AES-128 HLS, AAC fMP4 and byte ranges on loopback.
      Keep Swift transport, language detection and UI adapters for the fallback.

- [ ] Compare playback, rendering, keyboard access and session recovery across
      all three platforms. Review tray integration, menus, radio and plug-in management.

## Phase 7 — Visualizers and plug-ins

### 7.1 — Rust Studio on macOS

- [x] Feed stereo PCM to the bundled AVS, projectM and GOOM engines. Render
      in a separate window with fullscreen, preset navigation and automatic
      rotation. Stop periodic rendering when paused, hidden or minimized.
- [x] Add AVS tree and parameter editing, hotkey slots, local preset import,
      live two-second dissolves, favorites, shuffle, per-engine settings,
      remembered selections, Studio docking, GOOM Cube and camera controls.
      Remove the Swift editor, SceneKit cube and duplicate settings controls.
- [x] Verify 62 editable effects, 35 bundled AVS presets and both synthetic
      and projectM 4.1.8 test presets including texture shaders. Exercise
      code editing, list and color changes, save/reload and engine teardown.
- [x] Support the five FyrewurX v1 components in two bundled presets.
      Preserve their flag and color. Particle motion is an approximation.
- [ ] Finish hardware validation alongside phase 8. Compare GPU time,
      idle CPU, energy, latency and dropped frames on Retina and external
      displays. Exercise longer playback and additional third-party packs.
      The smoke test reports wall time, not GPU or display latency.

### 7.2 — Plug-in compatibility and recovery

- [x] 7.2.1 — Manage local .macampplugin packages in the desktop profile.
      Share general and DSP manifest validation with the Swift client through
      Rust. Support install, replacement, removal, configuration, activation
      and per-run network approval. Keep FFmpeg offline.
- [x] 7.2.2 — Run basic API 1 tools through signed helpers. Test Sleep Timer,
      a crash, a stalled partial command, stale messages, bounded restart,
      persistent disablement, role mismatch and loopback network denial.
      Reject missing executables and report unsupported capabilities.
- [x] 7.2.3 — Run external module and chiptune renderers and FFmpeg audio
      through the offline helper. Support the API 1 DSP ring, gain preparation,
      lyrics lines, click-to-seek, notifications, QR display, playlist snapshots,
      EQ, balance, options and skin colors. Replace the four Swift examples
      Enhancer, ReplayGain, Lyrics and Notifications with Rust tools.
- [x] 7.2.4 — Render plug-in sprite sheets, multiple line windows and controls.
      Route menu commands and selection events, browse paged catalogs, search,
      enqueue and resolve tracks using the shared server browser. Load enabled
      AVS and MilkDrop preset packs in Studio. Offer opt-in macOS Keychain
      storage. Replace the Swift Sleep Timer and Library Example with Rust.
- [x] 7.2.5 — Dock plug-in windows to player panels and restore geometry and
      visibility per installation. Stream paged playlist snapshots to Remote
      and ReplayGain. Support track info, server artwork and local tag rereads.
      Replace the Swift Remote example with the Rust HTTP and SSE server.
      Test delivery and indexed playback commands with 10,000 rows.

### 7.3 — API 1 compatibility and Swift host retirement

- [x] Use the SDK contract for Rust package admission, hello and command
      ownership. Remove the duplicate Swift capability table. Return bounded
      errors with request IDs. Test recovery after malformed commands through
      the signed helper.
- [x] Enqueue existing local rows and session-only streams. Support
      track.resolve without requiring a library browser. Reject other owners
      and keep existing server sessions intact.
- [ ] Verify Keychain prompts across app upgrades, window placement on two
      displays, VoiceOver, LAN and Tailscale access, Plex and Jellyfin on
      real servers.
- [x] Retire GeneralPluginHost and PluginWindows with their Swift client
      callers. Keep the two C launchers used by the Rust desktop.
- [ ] Check live Finder installation, live
      LRCLIB opt-in, Notification Center and additional third-party packages.
      Compare gapless and crossfade timing with external DSP on real devices.
- [ ] Evaluate optional classic input, output, DSP, visualization and general
      DLL compatibility in an isolated helper. Wine on macOS is an experiment,
      never a requirement for normal playback. Defer other OS work.

### 7.4 — macOS parity and removal readiness

- [x] Expand numbered soundtrack entries on import and library playback.
      Preserve song identity in M3U, PLS, bookmarks, portable sessions and
      duplicate removal. Probe renderer metadata through the offline helper.
- [x] Compare Swift and Rust on the same local three-song NSF, VGZ and
      tracker module fixtures. Confirm that the Rust renderer produces
      different PCM for two different songs in a synthetic NSF.
- [x] Build and launch the arm64 desktop from a clean source copy without
      Swift files or the Xcode project. Verify signatures after extraction.
      Exercise installation and removal of 16 packages on disposable profiles.
      Make Swift packaging optional in the manual workflow.
- [x] Check device resume, output selection, EQ, local radio and server seeking.
      Check external Enhancer frame processing before and after both preloaded
      and overlapping transitions with a silent WAV. These checks do not
      establish audible continuity, device latency or absence of dropouts.
- [ ] Close the playback, library, HLS, hardware and integration gaps in the
      inventory above. Retest on a real account and physical devices only
      with consent. Compare performance again before retiring the fallback.
- [ ] Move shared assets out of the client tree before deleting it. Preserve
      `YarixAmp/Resources`, `YarixAmp/Assets.xcassets`, vendor AVS and GOOM,
      the helper entitlements, public SDK, licenses and Rust parity fixtures.

### 7.5 — Local audio and HLS

- [x] Play and seek local HE-AAC in ADTS and M4A using macOS codecs from Rust.
      Check playlist timing against decoded audio and preserve AAC-LC and ALAC.
- [x] Decode standard Ogg Opus layouts through eight channels. Fold surround
      into stereo and verify a center-only 5.1 fixture on both output channels.
- [x] Share bounded silence detection through the C bridge. Remove the Swift
      scanner. Keep trimming off by default and exclude streams and CUE ranges.
- [x] Read HLS byte ranges, initialization maps, identity AES-128 segments
      and AAC fragments on the Rust producer. Test transitions to clear
      audio and reject invalid ranges, unsupported key formats and downgrades.
- [ ] Compare live HE-AAC and sustained station playback before retiring
      the Swift network and AVPlayer adapters. DRM is outside this implementation.

### 7.6 — Smart views and metadata

- [x] Give saved searches stable IDs and editable names, queries and browsing
      modes. Preserve existing saved searches. Combine the active view with
      artist, album and text filters without changing the playback queue.
- [x] Share Audio and Video defaults with the fallback. Index local movies
      by filename when container metadata is unavailable.
- [x] Share ID3v1 tail reads, genre names, byte-limited copying and draft
      reconciliation in Rust. Remove duplicate Swift logic. Keep native
      access and the fallback form while the comparison client is supported.
- [x] Confirm tag removal, validate both versions on staged MP3 copies,
      compare decoded samples and refresh the local index after writes.
      Exercise Unicode, placeholder text, cover retention, year filtering,
      view edits, deletion and portable relocation.
- [ ] Verify third-party encodings, accessibility and browsing performance
      on large catalogs before retiring the macOS fallback.

### 7.7 — macOS integration and accessibility

- [x] Add a Playback output menu, device notifications, wake handling and
      login item status refresh. Keep local position on loss of a pinned
      device. Test the missing device path and wake with simulated events
      on a real output using a silent WAV.
- [x] Publish artist and title in Now Playing and disable live seeking.
      Separate the AVS and video shortcuts. Exercise both Finder Services
      with a private pasteboard and open two temporary tracks including a
      Cyrillic filename through Launch Services.
- [x] Expose player, EQ, visible playlist and library rows and settings to
      AppKit accessibility. Check labels and frames in five windows, slider
      actions and scaling. Add keyboard focus for the player and EQ.
- [x] Rehearse a clean arm64 build without Swift or the Xcode project with
      scripts/check_macos_port.sh. Verify extracted signatures, both
      helper entitlements and disposable installs of 16 plug-in packages.
- [ ] Validate VoiceOver navigation including custom menus and secondary
      panels, physical media keys, sleep, unplugging an active device,
      login approval and Finder Services from the Finder UI.

### Product ideas from [Ferramp](https://github.com/404-persona/ferramp)

- [ ] Before release, ship original YarixAmp Classic artwork and verify that
      users can still load their own classic skins locally.
- [ ] Evaluate a Skin Museum browser with explicit online consent, bounded
      previews, validated downloads and local installation. No startup requests.
- [ ] Add per-track EQ overrides ahead of genre matching, headless PNG window
      renders for regression tests and optional HTML playlist export.
- [ ] Revisit Linux packages and checksummed release archives after Mac parity.

## Phase 8 — Retire the macOS fallback and migrate independent tools

- [x] Move the bundled skins, document icons and AVS presets to resources/,
      image catalogs to assets/macos/ and engine sources to vendor/.
      Keep the demo under scripts/fixtures.
- [x] Remove the Swift UI, Xcode project, static library, module maps,
      fallback launch command and comparison workflow. Keep the desktop
      profile, Objective-C platform adapters and signed C launchers.
- [x] Retain only yarixamp_video_tiles in the core C header and verify
      linked symbols in the extracted desktop. Call shared logic from Rust.
- [x] Replace the old test runner with workspace tests, native AppKit
      checks and a clean build. Add playlist metadata, CUE, export and
      large edit regressions. Existing Rust suites cover playback, library,
      profile recovery, skin pixels, layout, visualizers and helper roles.
      Swift view implementation tests were retired with their views.
- [x] Port the starter template, Discord and Finder Tags. Check the JSONL
      contract, local Discord socket and disposable Finder attributes.
- [x] Port the remaining external tools independently and exercise local fixtures.
      - [x] Radio Recorder and SHOUTcast Source with local stream and server tests
      - [x] Signal Processing Studio with the seven factory programs, portable EEL2,
            SPS import and the shared Enhancer process ring
      - [x] Listening Stats with compatible SQLite tables, local chart, replay and covers
      - [x] Auto-Tag with MusicBrainz fixtures and confirmed host writes for MP3, FLAC and M4A
      - [x] Jellyfin and Plex with local service fixtures, shared Keychain
            storage and a loopback relay for byte ranges and covers
- [x] Verify a clean arm64 build, playback from the extracted app, five
      accessible windows on two displays and disposable installs of all
      18 packaged plug-ins. Run signed helper and Keychain tests separately.
- [ ] Verify live Plex sign-in, failover, Quick Connect, reporting and shared
      playlist changes with disposable accounts. Test write permissions for
      Finder Tags and Radio Recorder in the signed helper containers.
- [ ] Check remaining user behavior against the historical suite, especially
      keyboard navigation, custom dialogs, hardware recovery and long playback.
      Recheck CPU, memory, energy, latency, GPU usage and dropouts.

## Phase 9 — Stable release

### 9.1 — macOS arm64 candidate

- [x] Use a fresh bundle for the desktop ZIP and verify its extracted
      contents, helper entitlements, architecture, signature, version,
      bundled notices and SHA-256. Exclude benchmark probes and local
      Rust build paths. Share the packager with manual CI.
- [x] Run 186 workspace tests, 20 signed desktop and device tests, both
      disposable Keychain tests and the native AppKit integration checks.
      Exercise playback, damaged profile recovery, five accessible windows
      on two displays, three visualization engines and the AVS editor.
- [x] Record launch, CPU, memory and frame timing at four scales and
      repeat playback at 2× for 120 seconds. See [PERFORMANCE.md](PERFORMANCE.md).
- [x] Sample the extracted app at startup and idle with a disposable
      profile and a positive loopback control. See [NETWORK.md](NETWORK.md).
- [x] Document the local candidate build and draft release notes.

### 9.2 — Before public macOS distribution

- [ ] Resolve provenance of the bundled skin, icons and preset artwork.
      Ship original YarixAmp Classic artwork and recheck local WSZ and MSZ.
      Review package notices, including crates without root license files.
      Audit optional plug-in distributions separately.
- [ ] Test sustained idle and multi-hour playback, dropouts, memory growth,
      sleep and physical device removal. Check VoiceOver, custom dialogs,
      Finder Services, media keys, physical CDs and videos on real hardware.
- [ ] Close the live account and signed plug-in write checks listed in phase 8.
- [ ] Test the manual workflow and a clean Mac installation. Verify
      Developer ID signing, notarization, Gatekeeper and upgrade behavior.
      Run the optional Intel package on Intel before advertising support.

### Other distributions

- [ ] Complete regression, privacy and license checks for each distribution.
      Verify macOS, Windows and Linux packages on clean systems.
- [ ] Publish reproducible build instructions, notices and release notes.
