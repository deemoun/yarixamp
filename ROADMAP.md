# YarixAmp roadmap

YarixAmp is an independent MIT-licensed fork of [MacAmp](https://github.com/alexrel/macamp).
Keep the classic skinned player fast, usable offline and free of telemetry.

**Android — [13.11 · Monkey's Audio](#phase-1311--monkeys-audio).**

**Desktop — 12.3 · Linux file associations and batch tag editing (1.0.4, in development).**

Android development started from desktop 1.0.4 (`67a2a0d`) on `feature/android`.
Desktop release work stays on `release/1.0.4`.
Keep the [1.0 launch checklist](#phase-120--launch) for release validation.

### Phase 12.1 · Stereo downmix (1.0.4, in development)

- [x] Route 5.1 and 7.1 PCM to stereo with peak protection, adjustable LFE
  and discrete playback when the output has enough channels.
- [x] Test individual speakers in WAV, FLAC, ALAC, AAC and Opus files through
  the Rust playback session and in-memory stereo mixer on macOS.
- [ ] Verify physical stereo and surround devices and native Windows and Linux builds.

### Phase 12.2 · Windows panels and desktop tag editing

- [x] Attach Windows skin panels to the main window and check panel recreation,
  shade toggling and taskbar styles in the Windows smoke test.
- [x] Share staged, PCM-verified File Info writes and library refresh across
  desktops. Add a skinned 16-field editor for Windows and Linux.
- [x] Cross-check the core, CLI, desktop and test targets for Linux x86-64
  and ARM64 with GStreamer 1.26.2 development headers and strict Clippy.

### Phase 12.3 · Linux file associations and batch tag editing

- [x] Package Linux icons and offer explicit per-user launcher registration.
- [x] Confirm selected Linux MIME groups and verify each default with xdg-mime.
- [x] Edit checked fields across a playlist or library selection, verify each
  staged copy and report skipped files and conflicts.
- [x] Defer Wayland selection painting to the frame callback and request
  short Linux audio periods with device-default fallback.
- [ ] Measure selection feedback and audible switching on MX Linux with
  Wayland and PipeWire, including rapid playlist and library clicks.
- [ ] Test default handlers in disposable GNOME and KDE accounts and check
  multi-file launches from the file manager.
- [ ] Check AppImage thumbnails and pinned launchers in GNOME and KDE.
- [ ] Run native Windows panel checks and visually inspect minimize, restore
  and shade transitions at mixed DPI. Exercise tag editing on Windows and Linux.

### macOS migration inventory

Keep this inventory in the repository. The desktop uses Rust, Objective-C
system adapters and C plug-in helpers. It preserves the desktop profile. Keep platform migration out of the player UI.

| Area | Rust desktop today | Remaining Mac work |
| --- | --- | --- |
| Playback | Player, queue, seeking, fades, gapless, output selection, EQ, DSP, 5.1 and 7.1 stereo downmix, AU, MIDI, ALAC and optional silence trimming | Physical surround and stereo checks |
| Library | Local SQLite, scans, search, playlists, bookmarks, local album art, File Info, Subsonic, UPnP, library preferences, smart views, separate ID3v1 and ID3v2 controls and bookmark management | Verify unusual third-party tags and large real-world catalogs |
| Radio and video | ICY, station catalog, HLS with AES-128 and MP3 byte ranges, native video, offline FFmpeg | Long playback and physical latency |
| Mac integration | Menus, shortcuts, media keys, Finder services, default applications, document icons, menu bar, login settings, output changes and accessibility controls in five windows | VoiceOver, live Finder Services, login approval, sleep and device disconnection |
| Disc and export | Playlist export, Disk Writer, Audio CD playback and ripping | Physical drive tests |
| Visualization and extensions | Spectrum, waveform, AVS editor, MilkDrop, GOOM Cube, Studio settings, FFmpeg, renderer and DSP plug-ins, ReplayGain, lyrics, notifications, multi-song renderers, remote commands, skinned windows, library and menu integration | Live third-party compatibility and audible DSP transition checks |

See [migration history](MIGRATION.md) for phases 0–7. Use revision `d175926` for the final comparison source. Current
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

## Phase 8 — Retire the macOS fallback and migrate independent tools

- [x] Move the bundled skins, document icons and AVS presets to resources/,
      app artwork to assets/macos/ and engine sources to vendor/.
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

- [x] Replace inherited player artwork, document icons and AVS presets.
- [ ] Review package notices, including crates without root license files.
      Audit optional plug-in distributions separately.
- [ ] Test sustained idle and multi-hour playback, dropouts, memory growth,
      sleep and physical device removal. Check VoiceOver, custom dialogs,
      Finder Services, media keys, physical CDs and videos on real hardware.
- [ ] Close the live account and signed plug-in write checks listed in phase 8.
- [ ] Test the manual workflow and a clean Mac installation. Verify
      Developer ID signing, notarization, Gatekeeper and upgrade behavior.
      Run the optional Intel package on Intel before advertising support.

### 9.3 — Remove obsolete code and check the packaged app

- [x] Remove unused timeline and station queries. Check direct Cargo dependency
      uses and keep the video tile boundary. Share the test app path across
      signed helper, conversion, CD, plug-in and icon checks.
- [x] Keep playback running on a failed skin presentation. Report the error
      and fail smoke tests if the player cannot render.

### 9.4 — Product identity and documentation

- [x] Remove the obsolete MacAmp title-bar generator and retire migration-era
      instructions. Preserve profile paths, document types and plug-in keys.
- [x] Correct plug-in installation, removal and network controls in the guides.
      Keep the original attribution and the separate artwork review in 9.2.

### 9.5 — Settings and window navigation

- [x] Reuse the Settings window and its last page during the session.
      Share focus navigation across audio and settings pages. Keep function
      keys and add forward and reverse page cycling. Restore hidden panels
      from Show Player and check native Settings menu commands.

### 9.6 — YarixAmp visual identity

- [x] Bundle only [Afterglow](guide/images/afterglow.png) as the default.
      Offer explicit Classic installation from the Skin Museum. Restore
      saved skins offline and use generated fixtures for HD and cursor tests.
- [x] Use the vinyl and lightning Y badge for the app and a monochrome
      lightning Y for the Mac menu bar. Use a waveform for audio files and
      list rows for playlists. Preserve existing Finder icon choices.
- [x] Theme player menus, playlist dialogs, the tag editor and Mac utility panels.
      Open About from the lightning bolt unless Library is explicitly selected.
- [x] Apply the active playlist palette to Settings and Media Library,
      including open windows, controls and macOS title bars.
- [x] Check Museum Classic and 12 third-party WSZ files. Derive panel and
      button colors from skin sheets, check text contrast and handle legacy
      clock digits, short seek bars and sliders with built-in handles.

### 9.7 — macOS startup and stability

- [x] Show the optional support invitation once per profile after first paint.
      Use skinned About and support windows with keyboard controls.
      Open the support page only on request.
- [x] Offer a manual stable release check with an optional GitHub Releases
      link. Keep startup offline by default.
- [x] Ask once per profile about scheduled checks, persist consent separately
      and expose the interval, installed skins and Skin Museum in General.
- [x] Standardize checkboxes and dropdowns across desktop Settings. Keep
      audio device changes explicit and radio source selection local.
- [x] Add fractional player sizes, keep numeric shortcuts and restore existing
      integer zoom settings. Scale companion windows with the player.
- [x] Remember window geometry outside the playlist session, restore panel
      positions in logical units and recover windows after monitor removal.
- [x] Fit Settings and the Skin Museum to resized windows and align mouse
      and accessibility targets with the centered contents.
- [x] Share themed controls across macOS panels, start new profiles at
      1.5× and support offline removal of downloaded skins from Installed.
- [x] Separate interface scale (90–150%, default 110%) from player zoom,
      increase Settings spacing and keep About linked to the player.
- [x] Package DejaVu Sans with Linux desktops and use Fontconfig as a
      fallback for standalone builds.
- [x] Paint playlist selection on mouse-down and preview the requested
      current row with the title until playback acknowledges it.
- [x] Preview playlist selections while the worker opens a track, collapse
      adjacent pending selections, keep visible rows in place and reuse
      metadata for unchanged local files.
- [x] Paint library and search selections on press, reuse unchanged query
      queues and send manual playback through the playlist decoder pool.
- [x] Prefer native output buffers on desktop, let a new local selection
      bypass four blocked decoders and measure first mixer progress on macOS.
- [x] Reuse four local decoder workers. When saturated, stream PCM from one
      replaceable child process and verify seek, repeated selections and Stop.
- [x] Cancel superseded local loads and interrupt MIDI rendering, silence
      scans and ReplayGain waits when a new selection or Stop arrives.
- [x] Check desktop font coverage, add fallback fonts and export native
      Mac and Windows samples in manual CI. Map typographic punctuation
      in bitmap titles and measure proportional titles before scrolling.
- [ ] Review the native Windows font samples from the next manual build.
- [x] Check all five interface scales on Afterglow, Classic, AmigaPPC-dark
      and MacOSXAqua1-5. Cover 1× and 2× backing densities in Rust renders,
      native Mac panels and plug-in fixtures. Ellipsize overflowing labels
      and keep the player title scrolling.
- [x] Check 1× and 2× panel rendering with Afterglow, Winamp Classic,
      AmigaPPC-dark and MacOSXAqua1-5. Test label visibility below the
      midpoint of dialogs on standard and high-density displays.
- [x] Check native dialogs, plug-in controls and the five bundled plug-in
      skins at 1× and 2×. Verify table space and editable fields after resize.
- [x] Check Windows roaming and Linux XDG settings paths, profile round trips
      and portable AppImage placement with disposable directories.
- [x] Link the Windows x64 MSVC runtime statically and check desktop and CLI
      imports in CI before publishing artifacts.
- [x] Share a blinking caret, scrolling text and inline clear button across
      Skin Museum, library and radio searches. Clearing stays offline.
- [x] Raise the visible macOS player panels together and restrict window
      transparency to panels with a skin mask.
- [ ] Verify MilkDrop on a GPU-equipped Mac before publishing if GitHub
      Actions reports that the accelerated OpenGL 4.1 window was unavailable.
- [x] Reproduce the idle startup stall with covered panels. Request the
      first frame after a skin change and test skin loading in the native
      packager. All 60 launches of the extracted app passed.
- [x] Compare both built-in skins at 2× in 150 s idle and muted playback
      runs. Record [CPU, memory and playback progress](PERFORMANCE.md).
      Multi-hour playback and physical output checks remain in 9.2.

### Post-migration cleanup

- [x] Audit Swift sources, Xcode projects, app dependencies and all 18
      release plug-in ZIPs. Replace the stale Lyrics and Notifications
      archives with universal Rust builds. Check packaged executables
      for Swift runtime links before publishing.

### 9.8 — Dependency and distribution audit

- [x] Inventory Mac dependencies, add versioned upstream notices and check
      native engines, optional plug-in packages and artwork. See
      [DISTRIBUTION.md](DISTRIBUTION.md) for findings.
- [x] Compare the lockfile against OSV, update the SQLite bindings and
      retain system SQLite on Mac. Track transitive maintenance notices.
- [ ] Review optional plug-in artwork, remaining notice questions and the
      exact public artifacts before shipping.

### 9.11 — Dependency and size cleanup

- [x] Remove an unused legacy logo, limit Mac codec dependencies to playback
      builds and strip local symbols from the staged app. Keep diagnostics
      in Cargo outputs and verify exported symbols and signed helpers.

### 9.12 — Interface and keyboard navigation

- [x] Add reverse matching, mouse controls and accessibility actions to Jump
      to Track. Mark the active Settings page and support Ctrl+Page Up/Down.
- [ ] Run a human VoiceOver pass on the dialogs and Settings.

### 9.13 — Install, upgrade and removal

- [x] Check portable install, replacement and removal with disposable copies.
      Run old settings and corrupt profile smoke tests in the native packager.
      Document profile location, backup and rollback in the README.
- [ ] Test Finder installation and upgrades on a clean Mac with a signed
      distribution build, including login items and file associations.

### 9.14 — Public repository preparation

- [x] Remove unused source sheets, app catalogs, guide screenshots and the
      Winamp preset extraction workflow. Keep existing Git history.
- [x] Generate four original Finder icons and six AVS presets. Check the
      extracted Mac package against the icon files and preset generator.
- [x] Refresh the manual, plug-in guides, contributor instructions and issue
      templates. Document source provenance in [DISTRIBUTION.md](DISTRIBUTION.md).
- [x] Verify the working tree and 188 local commits with Gitleaks. Check
      local documentation links, workflow syntax and the arm64 ZIP.
- [x] Document a fallback contact request in [SECURITY.md](SECURITY.md).
      Private vulnerability reporting was disabled at the time of review.
- [ ] Run the manual workflow against the chosen source revision and confirm
      security reporting settings when opening the repository. Earlier
      commits still contain the artwork listed in [DISTRIBUTION.md](DISTRIBUTION.md).

### 9.15 — Manual release builds

- [x] Build the Apple Silicon DMG and ZIP, x86-64 and ARM64 AppImages and Windows
      x64 EXE through workflow dispatch. Keep Intel macOS optional.
- [x] Package a per-user Windows x64 installer alongside the standalone
      executable and gate the draft on installation, reinstall and removal.
- [x] Ask for each Open with format in Setup, default to none and offer
      the Windows Default apps page at the end of interactive setup.
- [x] Forward Explorer opens to the running Windows player for the same
      profile before starting a second audio worker.
- [x] Edit Windows Open with formats in Settings and preserve them on upgrade.
- [x] Build an Afterglow drag-to-Applications disk image for each Mac target.
- [ ] Check Explorer playback and the Default apps handoff on Windows 10 and 11.
- [ ] Verify the installer on the Windows runner and update an older install
      on a clean Windows desktop.
- [x] Check About, CLI, package metadata and native binaries against the build version.
- [x] Resolve the version from the input or Cargo workspace. Prepare a draft
      with checksums only after every requested platform succeeds.
- [ ] Confirm all native builds, downloads and the unpublished draft in GitHub
      Actions. Check the AppImages with FUSE and on Wayland.

### Other distributions

- [x] Include Linux and Windows desktop previews and CLI archives in manual
      builds. Verify the packaged MIT notice and link the project from About.
      Both x86_64 GNU targets passed workspace compile checks. Native package
      checks still need a manual run on GitHub Actions.

- [ ] Complete regression, privacy and license checks for each distribution.
      Verify macOS, Windows and Linux packages on clean systems.
- [ ] Publish reproducible build instructions, notices and release notes.

## Phase 10 — Cross-platform playback

### 10.1 — Local audio on Windows and Linux

- [x] Share the macOS list of 17 local audio extensions across desktop
      file pickers, folder imports and library scans. Use the same local
      decoding path for the CLI, playback workers and isolated fallback.
- [x] Enable MP2, AIFF, AU/SND, Ogg Opus including surround downmix,
      and ALAC. Keep AAC decoders out of the binaries.
- [x] Render MID, MIDI, KAR and RIFF MIDI offline with a portable General
      MIDI synth. Keep Apple's instrument bank on macOS.
- [x] Offer the formats individually in Windows Setup and Settings.
      Advertise audio and playlist MIME types in the AppImage desktop entry.
      Leave OS defaults under user control.
- [x] Exercise decoding, non-silent samples, timing, seeking, damaged files
      and associations in the manual workflow. Package decoder notices.
- [ ] Run the updated workflow on Windows x64 and Linux x86-64 and ARM64.
      Check real playback, seeking, file manager integration and existing
      Windows associations after an upgrade on clean machines.
- [ ] Check large MIDI arrangements.

### 10.2 — Local video on Windows and Linux

- [x] Play MJPEG in local MP4, MOV and M4V files. Use the first supported audio
      track or a silent clock for video-only files. Keep AVFoundation on macOS.
- [x] Reorder pictures, follow Session time on pause and seek, fit the picture
      to a resizable window and stop decoding when the window closes.
- [x] Add movie imports, read-only library rows, optional Windows associations
      and AppImage MIME types. Keep converters and external plug-ins isolated.
- [x] Use YarixAmp for the app, packaged executables and release downloads.
      Preserve bundle IDs, installer upgrades, profile locations and consent.
- [x] Support docking on X11 and XWayland. Read global pointer coordinates
      on X11 and Windows and prioritize panel seams over monitor edges.
- [x] Add movie decode, seek, display and docking checks to manual CI.
- [ ] Run the workflow on Windows x64 and both Linux architectures. Verify
      sound, long-file sync, rapid scrubbing and actual drag gestures across
      displays. Check XWayland and native Wayland separately.

### 10.3 — Hardware video decoding (retired)

The open codec policy supersedes the H.264 hardware experiment. Neither
the Vulkan Video path nor the Rust AVC decoder ships.

### 10.4 — Skinned video on Windows and Linux

- [x] Share the skin frame with macOS. Add drag, resize, size buttons,
      timeline scrubbing, keyboard controls and borderless fullscreen.
- [x] Select audio tracks by name and language, display embedded tx3g and
      local SubRip subtitles and remember audio and caption languages separately.
- [x] Test track selection, seeking and caption timing on the dual-audio
      fixture. Save video previews in the manual workflow.
- [ ] Run the workflow and exercise the packaged windows on Windows, X11
      and Wayland. Verify paused audio changes, high-DPI resizing, rapid
      seeks, fullscreen transitions and actual sync on a long movie.

### 10.5 — Extended local video and release validation

- [x] Use installed system decoders for local H.264, HEVC and AAC.
      Allow offline stream copy on macOS and keep codec installation out
      of the player, installer and plug-ins.
- [ ] Verify Media Foundation and GStreamer playback with and without the
      optional components on real machines.
- [x] Enforce the [codec distribution policy](DISTRIBUTION.md#codec-policy-for-all-platforms)
      across system playback, packaged codecs, offline conversion, export,
      HLS and file associations. The policy supersedes earlier format lists.

- [x] Decode MKV, AVI and WebM on demand with a restricted build of FFmpeg.
      Read embedded Matroska SubRip. Keep MJPEG, FFV1, VP8, local sidecars,
      track controls and plug-in boundaries.
- [x] Add optional MKV and AVI associations to Windows Setup, Settings
      and the AppImage. Exercise installed and extracted builds in manual CI.
- [x] Check enabled codecs, protocol isolation, LGPL notices and source
      packaging. Compare flash and tone timestamps after forward and reverse seeks.
- [x] Add the 600-second 4K30 VP8 decoder test, repeated pulse and seek
      checks, exact decoder inventory and a distribution review checklist.
- [ ] Run the manual workflow on all native targets, including Windows Setup
      upgrades and removal. Review corresponding source and codec rights
      before publishing. Measure long playback and physical A/V latency.
- [ ] Evaluate ASS and image subtitles and measure 4K VP8
      performance on Windows and Linux hardware.

### 10.6 — System AAC radio and HLS

- [x] Connect the desktop radio directory, station bookmarks and live
      transport on macOS, Windows and Linux. Keep the CLI opt-in with
      `--stream`. Never reconnect from saved state.
- [x] Pass validated ADTS frames from ICY, packed audio, MPEG-TS and
      fragmented MP4 HLS to the installed system AAC decoder. Preserve
      bounded reads, byte ranges, AES-128, metadata and cancellation.
- [x] Explain unavailable AAC support in the player and CLI. Keep all
      three AAC implementations outside the distributed decoder inventory.
- [x] Cover station metadata, malformed input, URL policy and encrypted
      HLS with local tests. Keep the workflow manual and the release a draft.
- [ ] Validate native Windows and Linux packages with and without installed
      AAC support. Verify sustained live playback on actual output devices.

### 10.7 — Publication checklist

- [ ] Run the manual workflow for a new stable version. Check every
      package, checksum, matching source archive, MIT and third-party notice.
- [ ] Install the DMG and Windows Setup on clean machines. Run both Linux
      AppImages. Verify upgrade, offline launch, radio stop, track changes,
      fullscreen, seeking and sync on long movies.
- [ ] Review redistribution rights and the draft notes before publishing.
      Hold publication until the native checks pass.

## Phase 11 — Desktop integration

### 11.1 — Docking, Wayland and mixed DPI

- [x] Keep the pointer anchored to its grab point. Rebuild docked seams from
      the original drag positions as Windows and X11 report scale changes.
- [x] Use one native Wayland window for the visible player, equalizer and
      playlist. Share physical boundaries for painting and input, including
      shade, independent EQ zoom and playlist resizing.
- [x] Add fractional-scale layout tests and headless Weston smoke checks for
      both Linux AppImages alongside Xvfb in the manual workflow.
- [ ] Run both native Linux jobs and Windows. Check real drags, screen
      removal, mixed 100/125/150/200% displays, GNOME and KDE. Verify
      playlist scrolling, title bars and auxiliary windows on each backend.

### 11.2 — Linux file manager handoff

- [x] Route local file batches to one desktop per user and canonical profile.
      Keep the profile lock, portable isolation and offline startup.
- [x] Test a second process, Unicode, relative paths, playlists, empty
      activation and rejection of unsafe requests in the Linux test suite.
- [ ] Run the Linux tests and verify Open With from Files and Dolphin with
      an integrated AppImage. Check concurrent launches and crash recovery.

### 11.3 — Media keys and system playback controls

- [x] Share transport commands and public track labels across the macOS
      media center, Windows SMTC and Linux MPRIS. Keep Play and Pause
      idempotent. Reject stale seeks and seeking in live streams.
- [x] Publish status, artist, title, rate and local playback position.
      Keep system calls off the audio and GUI threads. Accept Linux
      volume and speed changes without accepting arbitrary URIs.
- [x] Cover key mapping, time conversion, private metadata and transport
      guards. Add a private D-Bus integration test to both manual Linux jobs.
- [ ] Run the native CI jobs. Verify SMTC and MPRIS from the desktop with
      the player minimized. Check headset keys, one action per press, seeking,
      switching tracks and profiles, live radio and cleanup on exit.

### 11.4 — Windows and Linux system tray

- [x] Add the YarixAmp icon and a shared menu for player visibility,
      transport, opening files, the library, settings and clean exit.
- [x] Use the Windows notification area and re-register after Explorer
      restarts. Use StatusNotifierItem and DBusMenu on Linux.
- [x] Hide the visible skin panels together while playback continues.
      Use normal minimization without a tray. Restore the player on tray
      loss or file manager handoff. Keep Close as Quit.
- [x] Add a disposable Linux watcher test and exercise hide and restore
      in packaged smoke tests without registering a real desktop icon.
- [ ] Run manual CI on native targets. Check Explorer restart, the Windows
      overflow menu, KDE, GNOME with and without a tray host, and repeated
      minimize and restore across DPI changes during audio playback.

## Phase 12.0 — Launch

- [x] Prepare the 1.0 installation guide, screenshots, first playback steps,
      feedback links and stable release notes for all three platforms.
- [x] Keep the manual build and unpublished draft as separate steps from
      the maintainer’s decision to publish.
- [x] Check for duplicate tags before packaging, cache native dependencies
      and keep the long 4K tests in a separate manual mode.
- [x] Add clean builds, compiler-aware cache keys, conditional FUSE launch
      checks, shared Windows format selection and a macOS 14 minimum.
- [ ] Verify clean and cached builds on native runners and confirm that
      video-only runs produce test artifacts without a draft.
- [ ] Confirm the version in Cargo.toml has no prerelease suffix and the
      tag is unused. Run the manual workflow on the intended commit.
      Compare About, package names, the installer and the draft tag.
- [ ] Complete [the distribution checks](#107--publication-checklist) and
      native checks in phases 11.1–11.4 on the release packages. Record
      the OS, architecture and results for each platform.
- [ ] On a fresh profile, decline update checks, open a local album offline,
      switch tracks, change the EQ, quit and reopen. Repeat with a copy
      of an existing profile and verify the queue, skin and settings survive.
- [ ] Review [distribution rights and notices](DISTRIBUTION.md#before-publishing),
      checksums, signing disclosures and the private reporting channel.
- [ ] After explicit approval, publish the verified draft as a stable release.
      Check public downloads and update discovery from an older version.
      Triage launch reports for installation, playback and data loss first.

## Phase 13.0 — Android core

- [x] Build local playback independently of desktop video codecs, radio,
      child processes and SQLite. Keep the desktop library enabled by default.
- [x] Accept a whole, seekable file from the Android document picker.
      Decode on a producer thread and use the shared player, queue, DSP,
      stereo downmix and latest-request checks.
- [x] Cross-compile the Rust library for Android ARM64 and x86-64 and
      type-check the tests with `scripts/check_android_core.sh`.

## Phase 13.1 — Android playback

- [x] Build a Kotlin app with a Rust JNI library for ARM64 and x86-64.
      Verify the debug APK signature, 16 KB alignment and empty permission list.
- [x] Play WAV, FLAC and MP3 from the system picker on an Android 17 ARM64
      emulator with 16 KB pages. Check pause, seek, resume, stop, completion
      and AAudio teardown when leaving the activity.
- [x] Add a [repeatable emulator test](android/README.md) for descriptor
      ownership, PCM activity, clock progress and completion.
- [ ] Check real sound, latency and routing on an ARM64 phone. Run on an
      x86-64 emulator. The first emulator run had host audio disabled.

## Phase 13.2 — Afterglow on Android

- [x] Render the bundled Afterglow sprites in the classic three-panel layout.
      Support touch transport, seeking, volume, balance and live spectrum.
      Stack panels in portrait and move the playlist to the right in landscape.
- [x] Add multiple local documents, tap to play, reorder, remove and clear.
      Use the Rust queue for previous, next, automatic advance, shuffle and repeat.
- [x] Connect the preamp, ten EQ bands, bypass, reset and 17 factory presets
      to Rust playback. Keep the mix across tracks.
- [x] Exercise WAV, MP3 and FLAC, rotation, queue edits and EQ on the Android 17
      ARM64 emulator. Compare the spectrum with and without preamp attenuation.
      Host sound was disabled. Physical routing remains a device check.

## Phase 13.3 — Android media library and saved playlists

- [x] Scan MediaStore music on request. Index names, titles, artists and albums
      in private Android SQLite storage. Search locally and page results.
- [x] Restore the working queue and selection silently. Keep named playlists
      independent, including duplicate entries. Confirm replacement and deletion.
- [x] Persist individual document read grants where supported. Handle missing
      files, revoked access, pipes and partial descriptors without resolving paths.
- [x] Verify search, rescan, denial, revocation, restart, queue edits and named
      playlist recovery on Android 17 ARM64. Test transaction rollback, partial
      descriptors and pipes in instrumentation.
- [ ] Exercise the legacy read permission on Android 9–12 and large physical
      libraries on removable storage.

## Phase 13.4 — Android background playback

- [x] Keep one Rust session, queue and mix in a local media playback service.
      Restore the UI without restarting playback. Stop on completion, explicit
      Stop or ten minutes paused in the background.
- [x] Publish MediaSession transport, position and title through a MediaStyle
      notification. Handle headset keys, audio focus changes and noisy routes.
- [x] Check notification seeking, lock-screen pause and next, headset key
      dispatch, background advance after activity destruction and service teardown
      on the Android 17 ARM64 emulator. Exercise focus and route callbacks directly.
- [ ] Verify real wired and Bluetooth disconnects, calls, audible continuity,
      long screen-off playback and lock-screen scrubbing on a phone. Dragging
      the emulator lock-screen slider did not change the session position.

## Phase 13.5 — Android effects, radio and skins

- [x] Connect local speed, pitch, seven reverb rooms and surround LFE mix
      to the Rust player. Remember settings and support reset.
- [x] Add direct streams, Radio Browser search, ICY titles and background
      media controls. Keep live playback separate from the saved queue.
- [x] Open Installed offline. Add classic search, WAL browsing, paging,
      previews, installation, selection and confirmed removal. Use only
      static assets and keep Afterglow bundled.
- [x] Test on Android 17 ARM64 with a synthetic Museum catalog, WSZ install,
      WAL preview, loopback radio, media controls and UID traffic counters.
- [ ] Check public service compatibility and physical devices.

## Phase 13.6 — Android stability and APK builds

- [x] Add an opt-in [long playback check](android/README.md#long-playback-check)
      for source progress, signal, queue order, CPU, memory and offline playback.
- [x] Run a [12-minute ARM64 emulator baseline](android/README.md#android-17-emulator-baseline)
      across FLAC, MP3 and WAV. Check screen-off playback beyond the initial
      wake lock timeout and release on Stop.
- [x] Add a separate [manual APK workflow](.github/workflows/android.yml)
      with lint, signature, alignment, version, ABI and checksum checks.
- [ ] Dispatch on GitHub once the workflow exists on the default branch.
- [ ] Compare unplugged idle and playback sessions on physical phones.
      Check real audio output, frame deadlines and thermal behavior over several hours.

## Phase 13.7 — Android controls and resume

- [x] Add persistent [touch and display preferences](android/README.md#settings-and-gestures)
      and adapt panel sizing to portrait, landscape and hidden panels.
- [x] Keep manual playlist scrolling independent of transport updates.
      Debounce library searches and fetch the next page near the end of the list.
- [x] Migrate the working queue in place. Restore the local position on explicit
      Play before buffering audio. Keep named playlists and radio free of offsets.
- [x] Check gestures, disabled options, font size, rotation, upgrade and cold
      restart on Android 17 ARM64. Exercise 240 library rows and local audio.
- [ ] Measure scrolling on physical GPUs and check larger system font sizes.

## Phase 13.8 — Android audio and transitions

- [x] Use installed Android MediaCodec decoders for AAC-LC and HE-AAC in
      local ADTS and M4A files and for AAC radio. Keep codecs out of the APK.
- [x] Reuse the Rust session and output across automatic transitions.
      Preload a predictable next row and cancel on seek or queue changes.
      Offer sequential playback, gapless and a 1–12 second crossfade.
- [x] Read ReplayGain track and album tags with peak protection per deck.
      Leave untagged tracks unchanged.
- [x] Exercise HE-AAC seek, loopback AAC radio, adjacent FLAC tracks,
      crossfade timing and a tagged FLAC on Android 17 ARM64. Check the
      PCM boundary and gain independently in the Rust mixer.
- [ ] Check other vendors' decoders, Bluetooth output, physical gapless
      playback and sustained background power with crossfade enabled.

## Phase 13.9 — Android system integration

- [x] Expose the local queue and indexed library to Android Auto through a
      checked MediaBrowserService. Reuse the private playback session and
      support play by media ID, queue selection and local text search.
- [x] Add a home screen widget with playback controls and local artwork.
      Show bounded artwork in the player, notification and media session.
- [x] Add single, double and triple headset clicks plus ten-second seeks.
      Keep pause on route loss and audio focus handling.
- [x] Check playlist bounds and slider tap versus drag behavior, split widget
      metadata by API level and verify both orientations with Android Lint clean.
- [x] Exercise the platform MediaBrowser, session callbacks, search intent,
      Pixel Launcher widget, embedded FLAC cover and headset key events on
      the Android 17 ARM64 emulator.
- [ ] Verify the Android Auto dashboard on a head unit or Desktop Head Unit,
      test real wired and Bluetooth controls and check other launchers.

## Phase 13.10 — CUE and playlists

- [x] Import local CUE, M3U, M3U8, PLS and XSPF through the document picker
      and compatible Open with handlers. Export the queue with relative paths.
- [x] Scan selected folders for CUE albums, index individual tracks and keep
      source names, ranges and resume positions across queue restoration.
- [x] Verify legacy Cyrillic input, multi-file sheets, all five round trips,
      SQLite migration, seeking and gapless FLAC playback on the ARM64 API 37
      emulator. Compare split FLAC samples with uninterrupted playback on host.
- [x] Check platform APE availability. The emulator has no system decoder.
- [ ] Verify on physical devices with removable storage.

## Phase 13.11 — Monkey's Audio

- [x] Decode local integer PCM APE files (3.93 and later) frame by frame
      with the Android-only Rust feature. Keep the decoder offline.
- [x] Resolve APE references during CUE and playlist import and folder scans.
      Use the same seek, resume and gapless paths as FLAC.
- [x] Compare 16-bit stereo samples and seeks with reference PCM, validate
      24-bit mono and stereo frame checksums and reject damaged test data.
- [x] Exercise standalone APE and CUE transitions on the ARM64 API 37 emulator.
- [ ] Check long albums on physical devices, including high compression levels.

## Product ideas from [Ferramp](https://github.com/404-persona/ferramp)

- [x] Add original player artwork alongside local classic skins (9.6).
- [x] Browse Winamp Skin Museum from the Skins menu. Open Installed offline,
      fetch only requested search pages and bounded previews, and validate
      classic WSZ files before installing and applying them.
- [x] Add static WAL compatibility, local filename search in the opt-in
      modern catalog, native previews and offline reuse of installed skins.
- [ ] Expand declarative Wasabi layout and sprite coverage beyond the native
      player geometry. Keep executable skin code disabled.
- [ ] Add per-track EQ overrides ahead of genre matching, headless PNG window
      renders for regression tests and optional HTML playlist export.
- [x] Add Linux AppImages and a desktop release checksum manifest.
