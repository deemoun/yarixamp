# YarixAmp roadmap

YarixAmp is an independent MIT-licensed fork of [MacAmp](https://github.com/alexrel/macamp).
Keep the classic skinned player fast, usable offline and free of telemetry.

**Release — [1.0.7 · Playback fixes](#107--playback-fixes) in development.**

**Audio — 15.0 · Direct output and track-rate switching (hardware validation pending).**

**Plug-ins — [14.8 · Plug-in manager and isolation checks](#phase-148--plug-in-manager-and-isolation-checks).**

**Android — [13.31 · Session Recovery & Crash Protection](#phase-1331--session-recovery--crash-protection).**

**Desktop — 17.7 · Settings controls and static WAL artwork (1.0.6).**

Android development started from desktop 1.0.4 (`67a2a0d`) on `feature/android`.
Phase 14 development continues on `main` after the desktop and Android merges.
Keep the [1.0 launch checklist](#phase-120--launch) for release validation.

### Phase 12.1 · Stereo downmix (1.0.5)

- [x] Route 5.1 and 7.1 PCM to stereo with peak protection, adjustable LFE
  and discrete playback when the output has enough channels.
- [x] Test individual speakers in WAV, FLAC, ALAC, AAC and Opus files through
  the Rust playback session and in-memory stereo mixer on macOS.
- [ ] Verify physical stereo and surround devices and native Windows and Linux builds.

### Phase 12.2 · Windows panels and desktop tag editing

- [x] Attach Windows skin panels to the main window and check panel recreation,
  shade toggling and taskbar styles in the Windows smoke test.
- [x] Allow pixel-level playlist resizing beyond 775 × 696 and restore the
  new dimensions. Use a proportional Windows playlist font at display resolution.
- [x] Add playlist font and size controls on all desktops and Android.
  Render at display resolution on macOS, Windows and Linux, including
  stacked Wayland panels. Include four DejaVu faces in Linux packaging.
- [x] Add independent media library and scrolling title fonts and sizes on
  all desktops and Android. Keep fixed-size skin titles available on desktop.
- [x] Check title centering and list layout on Afterglow, Classic, AmigaPPC
  and Mac OS X Aqua at 1×–4× on macOS. Check Android title bounds at
  1×, 1.5× and 3× on the emulator.
- [ ] Confirm one Explorer preview after tray restore and check playlist
  text and resizing at 100%, 125% and 150% on native Windows.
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
| Mac integration | Menus, shortcuts, media keys, Finder services, default applications, document icons, menu bar, output changes and accessibility controls in five windows | VoiceOver, live Finder Services, sleep and device disconnection |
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
      distribution build, including file associations.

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
- [x] Check Linux x86_64 window geometry locally on Xvfb at 100%, 125%,
      150% and 200% and on Weston at 100% and 200%. Preserve title pixels
      when the playlist widens. Recheck output detection after tray restore.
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

- [x] Preserve FLAC samples and source time during temporary decoder stalls.
      Compare resumed PCM in a controlled host test with one, two and six
      channels. Check a 90-second 24-bit/96 kHz stereo FLAC through screen
      sleep and wake on the Android 11 x86-64 emulator.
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
- [x] Check a 40-minute FLAC and CUE through the Android folder picker.
      Test four starts, three gapless boundaries, library ordering and a
      262 MiB provider slice on the emulator. Test stale seek points in Rust.
- [ ] Check long albums on physical devices, including high compression levels.

## Phase 13.12 — Settings, effects and skin previews

- [x] Group Android Settings into Player and Text pages. Keep the existing
      preferences, native accessibility controls and optional plug-in entry.
- [x] Adapt Settings and Audio effects to the available width. Use the active
      skin accent when readable, and keep the controls scrollable.
- [x] Preview WAL transport, toggles, sliders and time with the player’s
      sprite layout. Keep the active skin unchanged until Apply.
- [x] Check Player, Text and Effects layouts and scrolling at 320 and 640 dp
      in host renders. Verify WAL Play artwork and active skin isolation on API 28.
- [x] Import local WSZ and WAL documents, preview them offline and keep
      private copies only after confirmation.
- [x] Verify font selection, Effects Reset, WAL cancellation and offline WSZ
      and WAL installation, switching and removal on Android 11 (API 30,
      x86_64 emulator). Pass portrait → landscape → portrait at 360 × 720
      and 720 × 360. Check cold restart and recovery from a missing active skin.

## Phase 13.13 — Online skin gallery

- [x] Browse and search WSZ and WAL pages. Keep the current page when
      cancelling a preview and keep installed skins available offline.
- [x] Load classic thumbnails only for the requested page. Filter the
      bounded modern index locally and request WAL artwork on selection.
- [x] Exercise both formats, cancellation and retry on the Android 11
      x86_64 emulator at 360 × 720 and 720 × 360 with fixture responses.
      Install a live WSZ and WAL and reapply both with networking disabled.

## Phase 13.14 — Winamp Modern on Android

- [x] Use the original 354 × 164 player and 354 × 116 equalizer drawer
      for validated Winamp Modern artwork. Keep previews separate from playback.
- [x] Align touch controls and playlist framing with the selected skin.
      Retain the Android toolbar and the classic fallback for other layouts.
- [x] Check both Winamp Modern WAL variants and switching to Afterglow.
      Pass the Android 11 x86_64 UI suite at 360 × 720, 720 × 360,
      720 × 1280 and 1280 × 720 on the emulator.

## Phase 13.15 — Fixed WAL layouts

- [x] Read bounded normal layouts from local Wasabi artwork. Use the same
      regions for previews, controls and accessibility. Keep scripts disabled.
- [x] Style the Android equalizer, playlist, selection and action bars from
      the WAL palette. Restore the default colors on switching to Afterglow.
- [x] Check WMP Aero, WinVista WMP11, Aqua x1, Xbox Amp and Winamp Modern
      on the Android 11 x86_64 emulator at 360 × 720 and 720 × 1280
      and in both rotated orientations. Pass the offline UI suite at all four sizes.

## Phase 13.16 — ClassicPro skins

- [x] Validate ClassicPro 1.x sprite sheets and use the original player,
      EQ and playlist artwork on Android without the external engine.
- [x] Share the player layout between preview and playback. Keep the
      static fallback for incomplete or incompatible sheet sets.
- [x] Check gallery examples and skin switching on the Android 11 x86_64
      emulator at 360×720 and 720×1280 in both orientations. Gallery
      samples included Azenis, FutureUncertain, Windows XP, Winamp Classic,
      Cup of Tea, Aperture, Zen and Steam.

## Phase 13.17 — ClassicPro 2.x skins

- [x] Recognize the Minimal, HOLOlike and Aluminum player sheets. Validate
      the shared SUI equalizer, playlist, tab and scrollbar artwork.
- [x] Check all three Museum archives during playback on the Android 11
      x86_64 emulator at 360×720 and 720×1280 in both orientations.
      Test preview, apply and removal with generated sheets at all four sizes.

## Phase 13.19 — Music library

- [x] Browse tracks, albums, artists, genres and folders with local artwork,
      multi-word search, sort order and a paged track list.
- [x] Keep favorites and recently played tracks across restarts and folder
      rescans. Preserve CUE boundaries, saved queues and playlist order.
- [x] Check the library on Android 11 x86-64 at 360×720 and 720×1280
      in both orientations. Verify tagged FLACs, embedded art, gapless
      album order, favorites and recent tracks on the emulator.
- [ ] Check large removable libraries and older MediaStore providers on devices.

## Phase 13.20 — Now Playing

- [x] Open a full-screen player from the toolbar, with bounded local album
      artwork, track details and available audio format information.
- [x] Share transport, seeking, shuffle, repeat and the live queue with the
      skinned player. Support horizontal swipes on the cover.
- [x] Check phone (360×720) and tablet (720×1280) layouts in both orientations
      on Android 11 x86-64. Verify cover replacement, FLAC details, seeking,
      pause, swipes, queue selection, shuffle and repeat controls.

## Phase 13.21 — Smart queue and playlists

- [x] Select library tracks or whole albums to play next, append to the
      queue or add to a new or existing saved playlist.
- [x] Search the working queue, move rows by handle, swipe to remove and
      undo the last removal. Preserve duplicate tracks and CUE boundaries.
- [x] Support Repeat One and give Play Next priority during shuffle.
- [x] Check Android 11 x86-64 at 360×720 and 720×1280 in both orientations.
      Verify that the active row stays selected while moving, removing and
      restoring other rows, including duplicate tracks.

## Phase 13.22 — Playback reliability and recovery

- [x] Preserve the saved position after a failed reopen or output loss.
      Follow stable row IDs through queue edits during a handoff.
- [x] Offer bounded skipping on automatic advance and optional Bluetooth
      reconnection on Android 13+. Default both options to off.
- [x] Check missing and corrupt files, repeat, focus changes, skin switching,
      crossfade edits, revoked access and cold restart on Android 11 x86-64.
      Run 145 seconds of FLAC, MP3 and WAV playback with two screen-off
      handoffs. Confirm the wake lock releases on Stop.
- [ ] Check real calls, Bluetooth reconnect, USB DAC loss, removable storage
      and overnight playback on physical devices.

## Phase 13.23 — Visualizations and spectrum analyzer

- [x] Open a full-screen spectrum analyzer with falling peaks, oscilloscope
      or stereo VU meters from Now Playing. Tap to hide and restore controls.
- [x] Remember skin colors, Classic or Sunset, a 15 or 30 fps target and
      an optional dim background behind the artwork. Suspend reads when
      paused or hidden and reuse the Rust session without microphone access.
- [x] Check audio signals, rotation, immersive controls and background mode
      on Android 11 x86-64 at 360×720 and 720×1280 in both orientations.

## Phase 13.24 — Android playback recovery and About

- [x] Open About from the classic and Modern logos or Settings. Show the
      installed version and offer manual links to GitHub and the latest release.
- [x] Distinguish premature EOF from normal completion for standalone FLAC
      on System output. Retry once and retain the resume point on failure.
- [x] Confirm the Pixel 10 sample ends at 1:01.080 in an independent decoder.
      Verify recovery on the emulator when the same document becomes readable again.

## Phase 13.25 — Closing the player

- [x] Stop local playback and radio when the user removes the task from
      Recents or taps the classic or Modern player close button. Preserve
      local resume preferences and cancel pending playback requests.
- [x] Reproduce playback after a Recents swipe on 1.0.6 and verify shutdown
      on 1.0.7 in an Android 11 x86-64 emulator. Check Home, screen lock,
      rotation, resume, loopback radio and the classic and Modern close
      buttons in portrait and landscape.

## Phase 13.26 — Audio Recovery 2.0

- [x] Show the media output, playback state and actionable errors in the
      playlist and Now Playing. Offer a manual restart from Settings too.
- [x] Reopen the playing track at its current position without another history
      entry. Keep a paused track silent until Play. Never persist a radio URL.
- [x] Verify manual restart, focus loss, a simulated GSM call, loopback radio
      recovery and background FLAC to MP3 playback on the Android 14 emulator.
      Run media checks in both orientations with injected Bluetooth, USB,
      wired headphone and speaker transitions. Check tablet layouts visually.
- [ ] Verify physical Bluetooth and USB handoffs during calls and voice messages.

## Phase 13.27 — Music Library 2.0

- [x] Merge changed MediaStore rows in one cancellable transaction, show progress
      and preserve indexed tracks on disconnected volumes on Android 10+.
      Keep playback preloading independent of the scan.
- [x] Switch albums between a list and a cover grid. Keep the mini-player
      visible with a queue or station. Show cover art beside the track list
      on wide screens. Limit the thumbnail cache to 8 MiB.
- [x] Apply Add all and collection Play to the full ordered search result.
      Keep browsing in pages of 200. Check a 500-track album, 50,000 indexed
      tracks, incremental updates and rollback on the Android 14 emulator.
- [x] Check phone and tablet layouts in portrait and landscape. Cancel a scan
      during playback, then index 10,002 MediaStore tracks and verify Add all
      appends all 10,002 without scrolling past the first page.
- [ ] Check SD card ejection and reinsertion on physical devices and verify
      behavior with older vendor MediaStore providers.

## Phase 13.28 — Background Playback & Battery

- [x] Skip hidden spectrum work and slow steady playback polling to 750 ms.
      Keep faster polling for preload, crossfade and USB handoff.
- [x] Release the wake lock on pause and close local playback after five
      seconds on pause. Support seeking before the output reopens.
- [x] Coalesce notification and widget updates. Use a fresh notification ID
      after removal so delayed System UI dismissal cannot stop a new track.
- [x] Verify silent restoration and explicit Play after force-stop on Android
      15 and 16. Save the working position every five seconds at normal speed.
      Verify progress during a seven-second screen lock and reset on Stop.
- [x] Check 200 FLAC, MP3, APE and AAC switches per emulator, wake locks,
      paused seeks, output release and focus return after a noisy route.
      In 6.5 seconds Android 15 and 16 reported 70 and 69 visible updates
      and eight each after Home. Maximum observed clock gaps were 133 and
      157 ms visible, 762 and 802 ms hidden. These are UI sampling gaps.
- [ ] Measure battery use and long screen-off playback on physical devices.

## Phase 13.29 — Player UI 2.0

- [x] Apply WSZ and WAL playlist colors to the action bars and audio output
      strip. Preserve original panel art and ClassicPro file controls.
- [x] Add optional local artwork and playback state to playlist rows.
      Keep the cover cache within 4 MiB and reject stale thumbnail results.
      Add Play, Pause and Resume to the stable-ID long-press menu.
- [x] Fit compact controls on small displays and place the playlist beside
      the player on wide displays. Keep labels available to accessibility tools.
- [x] Check phone and tablet emulators in both orientations with gesture
      navigation on Android 15 and 16. Test 320 × 480 at 160% font scale,
      412 × 860 and 800 × 1280. Check Afterglow and Winamp Classic WSZ,
      Winamp Modern, WMP Aero, Sony Walkman (mapped controls), ClassicPro
      Aperture and ClassicPro 2 Aluminum WAL. Stack output labels when tight.

## Phase 13.30 — File Recovery & Storage Reliability

- [x] Retain safe missing local references on playlist import. Show file
      problems in the queue and report inaccessible references after scans.
- [x] Preview individual files and folder matches. Require explicit selection
      for folder replacements and skip ambiguous matches. Update references
      and favorites together without changing order, duplicates or CUE ranges.
- [x] Release the playing document on volume eject. Recheck availability
      on mount and wait for Play. Stop automatic skips on storage exhaustion.
- [x] Exercise recovery on Android 16 in both orientations at 412 × 860
      and 800 × 1280. Check virtual SD eject during FLAC playback, remount
      and manual resume. Physical media testing remains open.

## Phase 13.31 — Session Recovery & Crash Protection

- [x] Keep a separate atomic working queue snapshot. Preserve damaged SQLite
      files for recovery and validate player and effects preferences.
- [x] Remember library and queue searches, navigation and scroll positions.
      Keep pending picker rows outside Android saved state.
- [x] Fall back to Afterglow after a failed skin load. Keep only the last
      20 local diagnostic events without paths, station addresses or titles.
- [x] Upgrade debug 1.0.6 to 1.0.7 in place on Android 16. Check schema 4
      to 5, 510 library rows, named list, duplicate and CUE entries, audio
      permission, settings and silent resume at 7.2 seconds.
- [x] Exercise session recreation on an Android 16 phone and tablet in both
      orientations. Kill the app during file selection and verify the repair
      preview. Resume M3U folder selection after a process kill and append
      all three tracks in order. Test bad preferences, corrupt WAL and a damaged database.
      Restore the four-row queue with a 10.88 s resume point on first launch.

## Phase 14.0 — YarixAmp packages

- [x] Define a versioned JSON manifest for `.yarixplugin` directories with
      platform-specific tools and shared resources. Keep API 1 unchanged.
- [x] Accept both formats through macOS Finder registration, drop handling,
      the installer and registry restoration. Preserve existing installations.
      Require confirmation before replacing a matching ID across formats.
- [x] Route both formats through the same signed hosts, network grants,
      capability validation, converter restrictions and preset checks.
- [x] Ship a two-architecture starter project, update the SDK and validate
      both formats with plugin-check. Test signed probes, Sleep Timer and
      FFmpeg with disposable copies of both package layouts.
- [ ] Verify Finder double-click installation on a fresh Mac and native Intel execution.

## Phase 14.1 — First-party catalog

- [x] Build all 18 release tools and Library Example as `.yarixplugin` packages.
      Preserve package IDs, API 1, settings definitions and permissions.
      Keep existing `.macampplugin` installations readable without conversion.
- [x] Stage signed Apple Silicon and Intel tools separately. Check both
      architectures, signatures and Swift dependencies in release ZIPs.
- [x] Convert the optional MilkDrop pack and test installation with 9,795
      synthetic presets. Keep the smaller tool package limit.
- [x] Install the 18 extracted ZIPs into a disposable profile, reopen the
      registry with all packages disabled and smoke-test both Sleep Timer
      formats. Check old and new FFmpeg through the signed offline helper.
- [ ] Test the original third-party preset content and run the tools on Intel.

## Phase 14.2 — Portable plug-in host

- [x] Share normalized package validation, API compatibility, settings,
      permissions and converter rules between both package formats in Rust Core.
- [x] Move bounded JSON Lines input, command checks, reply limits, URL ownership
      and playlist paging into Core. Reject a row that cannot fit on a page.
- [x] Keep macOS package staging, signed helper selection, live grants,
      process tokens and UI in the desktop adapter. Keep external execution
      disabled on Windows and Linux until isolation is available.
- [x] Cross-check the portable Rust library for Windows x64 and Linux x64
      and ARM64. Native process tests belong to phase 14.3.

## Phase 14.3 — Isolated plug-in launch

- [x] Accept one explicit local API 1 general package per Windows or Linux
      desktop session. Use a private executable copy, bounded JSON Lines,
      default settings and a limited playback command set. Never auto-start.
- [x] Require Bubblewrap with private Linux namespaces and a read-only tool.
      Run the isolation probe as an unprivileged user in Debian x64 and
      ARM64 VMs. Verify that missing Bubblewrap blocks startup.
- [x] Launch Windows tools suspended in a fresh AppContainer with no
      capabilities, restricted handle inheritance and a single-process job.
      Verify the token and job before resuming. Cross-build the x64 probe.
- [ ] Run the Windows isolation probe on native Windows and verify profile
      cleanup. Exercise the desktop integration on both graphical systems.

## Phase 14.4 — Desktop plug-in manager

- [x] Install and remove local general API 1 packages in Windows and Linux
      Settings. Keep native tools isolated and require manual starts.
- [x] Validate and save public settings. Keep private fields and separate
      permissions for track data and playback commands in memory.
- [x] Exercise install, permission denial, settings, isolation and removal
      on Linux x64 and ARM64. Cross-check the Windows GUI and build its probe.
- [ ] Verify the skinned manager on native graphical desktops and run the
      Windows probe. Network and macOS-only capabilities remain unavailable.

## Phase 14.5 — Plug-in SDK

- [x] Build an independent Rust API 1 client, two offline examples, a local
      package builder, a source archive and an architecture-aware validator.
- [x] Test signed macOS ARM64 and isolated Linux ARM64 and x64 hosts. Verify
      macOS x64 signatures and Windows x64 PE headers. Test both Windows
      architecture mappings with synthetic headers.
- [x] Type-check the client and both examples for Android ARM64 and x64.
      Android supports the isolated WebAssembly EQ interface in phase 14.7.
- [ ] Run the examples on native Windows and Intel macOS. Build and verify
      the Windows ARM64 tools on a compatible system.
- [ ] Publish the source SDK separately after release approval.

## Phase 14.6 — Desktop plug-in catalog

- [x] Default to manual plug-in installation. Enable the catalog for one
      session with `./run.sh --plugin-catalog`.
- [x] Embed a searchable offline catalog in Settings (F3). Show descriptions,
      versions, access requirements and installation state for compatible tools.
- [x] Support a local ZIP folder and explicit GitHub downloads. Pin archives
      by SHA-256 and confirm installation through the existing managers.
- [x] Check 18 macOS tools and two SDK examples in a disposable Mac profile.
      Cross-check Linux ARM64, Linux x64 and Windows x64 desktop code and tests.
- [ ] Publish the reviewed plug-in set separately after approval. Verify live
      downloads and native Windows and Linux installation from Settings.

## Phase 14.7 — Experimental offline WebAssembly EQ plug-ins

- [x] Share a bounded Wasmi interpreter and the versioned EQ function across
      macOS, Windows, Linux and Android. Reject imports and start functions.
- [x] Bundle Warmth, support one replaceable local module per profile, and
      require a preview and explicit confirmation before applying gains.
- [x] Verify the module and failure cases on macOS. Cross-check Linux ARM64,
      Linux x64 and Windows x64. Build both Android ABIs and exercise the
      preview, cancellation, application and UID traffic on an ARM64 emulator.
- [x] Keep the runtime, built-in module and interface out of default builds.
      Route experimental EQ actions through Plug-ins. Check both build modes
      on Android, including a switch back to the standard APK without cleaning.
- [ ] Verify picker, replacement, removal and playback on physical devices
      and native Linux and Windows desktops. Native API 1 tools remain desktop-only.

## Phase 14.8 — Plug-in manager and isolation checks

- [x] Run the signed macOS Apple Silicon tests with disposable profiles, both
      helper roles, all 20 pinned ZIPs and the 18 extracted tools. Refresh
      installation state after external changes and ignore late prompts.
- [x] Run both SDK tools with separate grants in Debian ARM64 and x64 guests.
      Check private settings, restart, teardown, invalid packages and refusal
      to start without Bubblewrap. Clear pending edits on host failure.
- [x] Check ZIP installation and removal, keyboard navigation and manager
      rendering at 15 scales in a headless Debian x64 guest. This isolated
      panel test used a substitute font and excluded video playback.
- [x] Cross-check the Windows x64 manager in both build modes and build
      the Windows isolation probe. Keep the runtime check open below.
- [x] Exercise experimental Android EQ import, confirmation, offline reuse
      and removal on an ARM64 emulator. Recheck standard playback and APK
      contents after disabling the feature. Desktop tools stay desktop-only.
- [ ] Run the Windows AppContainer probe and verify cleanup on Windows.
      Exercise real Settings windows on Windows and Linux, Intel Mac helpers
      and a physical Android device. Check live downloads after publication.

## Phase 15.0 — Direct audio output

- [x] Keep system output as the default. Add track-rate and bit-perfect
      modes to desktop Audio settings, the CLI and Android. Display the
      negotiated stream rate on desktop.
- [x] Enumerate installed Windows ASIO drivers and WASAPI Exclusive endpoints.
      Open stereo output at the decoded rate. Keep driver files out of packages.
- [x] Request the Core Audio nominal rate and restore it on release. Require
      hog mode for direct playback. Require raw ALSA hw devices on Linux.
- [x] Use Android 14+ USB bit-perfect mixer attributes for local stereo
      playback. Test normal playback, rate matching and missing USB on an emulator.
- [x] Compare WAV and FLAC samples through the mixer at 44.1, 48, 96 and
      192 kHz. Check volume, DSP bypass, surround rejection and 128 direct
      loads with switches between the two channels of a stereo frame.
- [x] Verify nominal rates and restoration on the built-in Mac output,
      busy and missing endpoints, pause and simulated wake. Run 120 warm
      switches with queued selections. See [measurements](PERFORMANCE.md).
- [x] Inject output loss before same-rate and mixed-rate skips. Reject
      automatic reopening of a failed output. Check paused direct devices,
      Windows driver stalls and Android USB write retries in the code.
- [x] Prepare one eligible desktop track before a bit-perfect handoff.
      Recheck selection after clock changes, test reorder cancellation
      and bound the quiet stereo cut on manual mixed-rate skips. Measure
      automatic and manual switches on the built-in Mac output.
- [x] Reuse the Android USB mixer selection across tracks, prepare one
      successor, drain the old stream before switching and reuse matching
      rates. Exercise 44.1, 48 and 96 kHz AudioTracks and simulated route
      loss on the emulator. See [measurements](PERFORMANCE.md).
- [ ] Capture digital output on real Windows ASIO and WASAPI, macOS, Linux
      and Android USB devices. Compare 16/24-bit lossless reference samples
      including the beginning and end of each track. Check busy devices,
      unplug, driver reset, suspend, rapid changes and restoration after stop.
      Cross-compilation and mixer tests cannot establish hardware transparency.

## Phase 16.0 — Pre-release audit

- [x] Build and test a clean copy of tracked and non-ignored new files.
      Check Git integrity, history including merges, archive contents, local
      signing material and missing release inputs. Keep local results ignored.
- [x] Compare all four Cargo lockfiles against a bulk OSV snapshot locally.
      Record the five maintenance warnings in [DISTRIBUTION.md](DISTRIBUTION.md#dependency-maintenance).
- [x] Generate desktop, plug-in and Android Rust notices. Package project
      and Rust notices in the APK and check both Android libraries for local paths.
- [x] Tighten plug-in archive checks, including catalog permissions, file
      types, local build paths and release tag consistency.
- [x] Rebuild the 19 archives containing local paths and verify all 20
      catalog ZIPs. Check both Mac slices and the portable example headers.
      Retain the exact checked ZIPs for the separate plug-in release.
- [ ] Verify the exact release commit on native Windows, Linux and macOS.
      Recheck the Windows AppContainer, real devices and final signed artifacts.

## Phase 16.1 — Playback stability and upgrades

- [x] Check every stereo frame, clock progress and completion through two
      hours of accelerated FLAC playback in the core mixer.
- [x] Exercise repeated desktop selections and blocked decoder recovery.
      Record memory, visible stalls and timing in [PERFORMANCE.md](PERFORMANCE.md).
- [x] Upgrade a disposable macOS portable profile written by 1.0.3 and
      reopen twice. Preserve custom title size, duplicate rows, Unicode
      paths, shuffle order, current track and resume position.
- [x] Trace the interruption to a macOS remote Pause, isolate benchmark
      media controls and verify 38 min 37 s of real-time playback, frame
      updates, memory and session position on macOS arm64.

## Phase 16.2 — Android release signing

- [x] Build and lint the non-debuggable 1.0.4 release variant for ARM64
      and x86_64. Sign a copy with a disposable key and verify the signature,
      16 KB ZIP alignment, permissions, JNI libraries, notices and checksum.
- [x] Install and cold-start the signed trial on a clean ARM64 emulator
      with 16 KB pages. Confirm version code 1000004 and target API 36.
- [x] Include the signed Android APK and its checksum in the shared
      [Main Release](.github/workflows/rust.yml) draft. Keep the
      [debug workflow](.github/workflows/android.yml) separate.
- [x] Set up a permanent signing key and main-only GitHub environment.
      Isolate signing from Gradle and verify the release certificate.
- [ ] Before public Android distribution, verify in-place upgrades and
      test the production workflow on GitHub with explicit approval.
      Never attach a temporary-key APK to a public release.

## Phase 16.3 — Plug-in release audit

- [x] Verify all 20 pinned ZIPs, both macOS slices, portable executable
      headers, local installation and removal. Check linked libraries.
- [x] Test the extracted SDK and both examples through the macOS offline host.
- [x] Match bundled license texts to native sources, check Rust notices
      and rebuild four tools from the separate source kit.
- [x] Prepare SDK, sources, notices and checksums with the catalog release.
      Report HTTP 404 and offer local ZIP installation without retries.
- [ ] The public plugins-1.0.4 page and 20 downloads returned HTTP 404
      during preflight. After separate approval, verify matching tags,
      publish the reviewed set and retest downloads against the embedded hashes.
      Native Windows and Linux execution still needs validation.

## Phase 16.4 — Release documentation

- [x] Describe desktop changes since 1.0.3 in the changelog and release
      template. Keep Android trials and optional plug-in releases separate.
- [x] Refresh the Afterglow player, library, Audio and plug-in catalog
      screenshots with synthetic data from the desktop renderer.
- [x] Show the Android 1.0.6 test build in both READMEs with sample music
      on phone and tablet layouts. Keep trial APK instructions separate
      from desktop downloads.
- [x] Document file selection, checksums, portable profiles and upgrades.
- [x] Preview release links locally with and without the Intel downloads.

## Phase 16.5 — Desktop build verification

- [x] Stage the unpublished 1.0.4 draft using both Linux CI builds, a local
      Apple Silicon build and a Windows-only rebuild with bounded installer checks.

## Phase 16.6 — Desktop release candidate

- [x] Default to manual plug-in installation and explain how to add a local package.
- [x] Gate unavailable radio actions and Mac export formats. Keep custom
      station imports visible without clearing a newer search.
- [x] Refresh release notes, installation instructions and Afterglow screenshots.
- [x] Verify all ten files and the notes in the unpublished 1.0.5 draft
      against commit `b7529ff`. Windows x64 and both Linux targets passed
      [CI](https://github.com/deemoun/yarixamp/actions/runs/52056498420).
      GitHub could not allocate a Mac runner. A clean Apple Silicon build
      from the same commit passed local packaging and profile upgrade checks.
- [x] Reproduce the Unix profile lock issue with a duplicate descriptor
      and verify immediate reopening after relocation.
- [x] Match the original Windows artifact to its upload digest and both
      public EXEs. Add pre-install Defender checks and a manual artifact rescan.
- [ ] Verify the new checks on Windows and resolve the reported installer
      detection before restoring Windows downloads.
- [ ] Check playback and upgrades on physical desktops.

## 1.0.7 — Playback fixes

- [x] Switch the desktop library between tracks and a local album artwork grid.
- [x] Align desktop library controls, sortable headers and track rows at compact widths.
- [x] Cycle desktop and Android skin Repeat through playlist, one track and off. Keep manual
      track changes available and preload the selected repeat target.
- [x] [Stop Android playback when closing the player](#phase-1325--closing-the-player).
- [x] Show local track and radio bitrate in Android skins and Now Playing.
- [x] Reopen local Android playback on Play after headset removal or a stalled audio clock.
- [ ] Verify unplug and reconnect on a physical USB headset during playback and pause.

## 1.0.6 — Windows MSI and desktop updates

- [x] Move player and playlist menus outside the skin bounds with DPI-aware
      sizing, keyboard navigation and monitor-edge placement where supported.
- [x] Replace the Inno Setup build with a per-user MSI, keep the standalone
      EXE and include the MIT license with its dependency notices.
- [x] Read desktop update rules from `.github/updates.json` on `main`.
      Support exact release pins and skipped versions for manual and scheduled checks.
- [x] Match uploaded desktop packages by OS, architecture and version before announcing updates.
- [x] Show the migration wizard only for an existing Inno installation. Preserve
      the file selection in the MSI session while Windows confirms removal.
- [x] Update Linux MPRIS and tray support to zbus 6.9 and remove the old
      indirect zbus dependency from file dialogs. Test on a private session bus.
- [x] Test interactive format and shortcut choices, upgrade, downgrade refusal,
      repair and uninstall on Windows x64 with isolated MSI registrations.
      Check migration cancellation and retained choices with a simulated
      Inno registration, including an entry without DisplayVersion.
- [x] Include and verify the update policy in the matching source archive.
      Refresh the desktop release notes with changes since 1.0.5.
- [x] Verify the [Windows-only build](https://github.com/deemoun/yarixamp/actions/runs/52634332200)
      at `d303e30`, including Defender, per-user MSI registration, upgrades,
      repair, removal and installed playback.
- [x] Check fresh portable profiles and copies written by Linux 1.0.3 and
      1.0.5 on Windows x64 and Linux x86_64 under WSL. Reopen twice with
      update checks off, then resume. Verify duplicate and Unicode rows,
      selection, shuffle order, EQ, balance and the 1.0.5 Modern skin.
      The local Windows 1.0.6 build predates the focus fixes.
- [x] Verify X11 menu focus and dismissal and prevent replayed focus keys
      from restarting a resumed track. Exercise popup and profile upgrade
      checks in the Windows and Linux archive smoke test.
- [ ] Recheck repeated launches on a physical Wayland desktop. Weston 14
      passed at 1× and 2× with animations off. With fades enabled, Weston
      crashed on the third 2× launch and disconnected the player.
- [x] Run [clean Windows x64 CI](https://github.com/deemoun/yarixamp/actions/runs/52642195269)
      on `main` at `0d8ae85`. Installer checks passed. The pre-install scan
      and [independent rescan](https://github.com/deemoun/yarixamp/actions/runs/52644486050)
      found no threats and reported matching EXE and MSI hashes for artifact
      `18195787811`. The first rescan stopped during a signature update
      (`0x80070652`). A fresh runner passed on the same artifact.
- [ ] Verify the hashes and scan any rebuilt Windows binaries before publication.
- [ ] Verify migration from a real Inno installation before release.

## Phase 17.0 — Desktop streams and podcast episodes

- [x] Keep the local queue and selection intact while a stream list is active.
- [x] Read episode titles, duration and bitrate. Seek with HTTP byte ranges
      or completed HLS segments and save episode positions without storing URLs.
- [x] Add bounded live timeshift, speed controls and live-edge catch-up.
- [x] Exercise HTTP range validation, sequential fallback, HLS, ICY, paused
      seeks, stream controls and playlist restoration with loopback fixtures.
- [ ] Verify native output on Linux and Windows and long sessions with real
      stations before release.

## Phase 17.1 — Desktop RSS podcasts

- [x] Subscribe, switch feeds, refresh manually and browse cached episodes.
- [x] Stream through the existing transport or download, validate and play
      local copies. Keep downloads after unsubscribe.
- [x] Test interrupted downloads, failed refresh and offline playback on loopback.
- [x] Verify Radio-T 1044 in a disposable profile. Start streaming at 60 seconds
      (128 kbps), download all 140,043,393 bytes and decode local audio after
      unsubscribing and reopening the index.
- [ ] Check native playback and interaction on Windows and Linux.

## Phase 17.2 — Desktop podcast history and download management

- [x] Share resume positions across direct streams and profile downloads.
      Clear the position at completion. Support manual played and unplayed marks.
- [x] Queue confirmed transfers, cancel individual requests, show disk use
      and remove a selected offline copy with confirmation.
- [x] Test session relocation, managed file deletion and a muted MP3 switch
      from loopback streaming to local playback through completion on macOS.
- [ ] Repeat native transport and download UI checks on Windows and Linux.

## Phase 17.3 — Desktop stream recovery

- [x] Refill the audio buffer after starvation without advancing episode time.
      Show buffering and reconnecting in the player.
- [x] Retry temporary failures with bounded delays. Preserve live timeshift,
      continue interrupted HTTP files at the next byte and retry HLS segments
      without advancing the sequence.
- [x] Test disconnects, temporary server errors, changed files, cancellation,
      short final buffers and normal end of playback on loopback.
- [ ] Exercise unstable Wi-Fi and actual device changes on all desktop platforms.

## Phase 17.4 — Desktop podcast controls, OPML and sleep timer

- [x] Seek back 15 seconds or forward 30 seconds in episodes and live buffers.
      Keep five-second arrow steps for other local tracks.
- [x] Remember speed per feed for streams and offline copies. Verify pitch
      compensation with a 440 Hz signal at 0.75×, 1.25×, 1.5× and 2×.
- [x] Merge and export OPML subscriptions offline in Settings → Podcasts.
      Fetch episodes only on explicit refresh.
- [x] Stop playback after 15, 30, 45 or 60 minutes. Test cancellation and
      simulated expiry without marking unfinished episodes played.
- [ ] Check native file pickers and playback on Windows and Linux, and
      exercise a full sleep timer interval on hardware.

## Phase 17.5 — Desktop menus, Settings and multi-monitor docking

- [x] Open EQ presets in a separate skin-aware popup with keyboard, wheel
      and pointer navigation. Test initial focus and dismissal on macOS.
- [x] Share player, equalizer and playlist tooltip targets. Update Settings
      navigation, shortcut labels and General controls for the active skin.
- [x] Preserve docked groups that fit after display removal. Check fractional
      scaling, negative coordinates and screen-edge snapping in layout tests.
- [x] Add an optional verified Winamp Modern download and reuse its local
      artwork offline. Keep Afterglow as the default and MAKI disabled.
- [ ] Test physical monitor transitions across different DPIs on macOS,
      Windows and Linux. Check popup focus and tooltip placement on Windows,
      X11 and native Wayland.

## Phase 17.6 — Winamp Modern desktop layout

- [x] Recognize the original WAL bitmap layout and use its player, transport,
      compact mode, expanded display and resizable playlist on desktop.
- [x] Dock the CONFIG drawer and keep its equalizer, options and saved color
      theme selection in sync with the desktop controls.
- [x] Check local WAL installation, rendering at multiple scales, control
      targets and drawer alignment. Smoke-test on macOS.
- [ ] Exercise the layout on Windows, X11 and Wayland with physical displays.

## Phase 17.7 — Settings controls and static WAL artwork

- [x] Replace stream speed buttons with a 1×–3× pitch-preserving picker.
- [x] Remove the macOS login option and leave existing login items unchanged.
- [x] Open compact dropdowns under Modern player and playlist headings.
      Scale popup menus with player zoom and fit them to the screen.
- [x] Refresh the shared desktop sliders, fields, buttons and checkboxes using
      the skin palette and existing keyboard, pointer and accessibility targets.
- [x] Resolve archive-local bitmaps alongside included XML. Map normal layout
      background layers, toggle states and slider handles in the shared reader.
- [ ] Check Settings on native Windows and macOS and test a selection of local
      WAL archives on desktop and Android, including portrait and landscape.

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
