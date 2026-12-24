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
- [x] Share themed controls across macOS panels, scale auxiliary windows
      with the player, start new profiles at 1× and support offline removal
      of downloaded skins from Installed.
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

- [x] Build the Apple Silicon ZIP, x86-64 and ARM64 AppImages and Windows
      x64 EXE through workflow dispatch. Keep Intel macOS optional.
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

### Product ideas from [Ferramp](https://github.com/404-persona/ferramp)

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
