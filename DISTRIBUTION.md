# Distribution audit

This inventory covers the YarixAmp 1.0 release line. The [MIT notice](LICENSE) covers
project code. Third-party notices travel with their components. Opening the
source repository and publishing downloadable binaries are separate decisions.

## Desktop update policy

Edit [`.github/updates.json`](.github/updates.json) on `main` to choose which
release desktop users see on their next manual or scheduled check. Publish
the file before distributing a build that reads it. Changes take effect
after GitHub's cache refreshes. Older builds that query GitHub directly
ignore these rules.

| Goal | File contents |
| --- | --- |
| Follow GitHub Latest | `{"target":"latest","skip":[]}` |
| Withhold v1.0.8 and resume when Latest changes | `{"target":"latest","skip":["1.0.8"]}` |
| Keep recommending v1.0.7 while v1.0.8 is withdrawn | `{"target":"v1.0.7","skip":["1.0.8"]}` |

Use the exact GitHub tag for a pin, including its `v` if present. Both fields
are required. Use only stable versions in `major.minor.patch` form.
The skip list treats `1.0.8` and `v1.0.8` alike and takes priority over a pin.
A skipped release produces no offer. To offer an earlier stable release,
pin it explicitly. No user is offered a downgrade. Restore `"target":"latest"`
to end a pin. Keep withdrawn versions in `skip` while they could be selected.

The checker validates the public release and matching platform package
on GitHub. Missing files, invalid rules, unknown fields, policies larger
than 4 KiB and failed release lookups stop the check. Run
`cargo test --locked -p yarixamp-desktop updates::` to validate the file
and exercise the loopback tests.

## Plug-in SDK

`python3 scripts/package_plugin_sdk.py` builds a separate source ZIP with the
MIT license, API contract, offline test cases, Cargo lockfile and Rust examples.
It ships no dependency sources, native binaries or private build output. The
SDK archive is independent of desktop release packages. Review the notices
for the actual linked dependencies before distributing compiled example tools.

### Plug-in release preflight

Run `CARGO_NET_OFFLINE=true scripts/publish_plugins.sh 1.0.4 --check`
on macOS after building the plug-ins and caching the locked dependencies.
Without the player tag this checks the local candidate only. Publication
requires matching tagged inputs and separate authorization. The SDK version
comes from its own crate. Keep the SDK ZIP and checksum, native source ZIP,
Rust notices, project license, [release notes](.github/plugin-release-notes.md)
and checksum inventory with the 20 ZIPs. The SDK and source kit are
developer downloads, not installable catalog entries.

[Source packaging](scripts/package_plugin_sources.py) checks the original
six tarballs against the builder pins and compares bundled license texts
with upstream files and the vendored EEL2 notice. The 1.0.4 candidate
covered 177 Rust dependencies. The SDK and two standalone DSP workspaces
were checked against the same inventory. Rebuild in an empty directory
using [the relinking instructions](plugins/RELINKING.md).

The macOS preflight rebuilt Chiptune, Modules, FFmpeg and SHOUTcast Source.
Extracted contents matched except for Mach-O UUIDs and code signatures
in libavcodec and the two SHOUTcast tools. Original ZIP hashes remain
authoritative. Review licensing for the final distribution separately.

## Android trial artifacts

Full [main release runs](.github/workflows/rust.yml) build and lint Android
at the selected version. The debug APK and checksum stay in Actions artifacts.
Only desktop artifacts are downloaded for draft creation.

The [manual release build](android/README.md#manual-apk-build) produces
a non-debuggable `android-release-trial.apk` and a SHA-256 sidecar.
Its temporary certificate cannot sign future updates. Exclude trial and
debug APKs from public releases. Require stable signing and a verified
in-place upgrade before distributing an Android release.

## Android notices and APE decoder

The Gradle build runs [android_notices.py](scripts/android_notices.py)
for both Android ABIs. Check `assets/YarixAmp-LICENSE.txt` against LICENSE
and `assets/Rust-notices.txt` against the generated inventory. Standard
builds list 181 Rust dependencies and experimental WASM builds list 188.
Review Android tooling and non-Cargo dependencies separately before release.

The APK includes the Rust crates oxideav-ape 0.0.6 and oxideav-core 0.1.44.
Their MIT notices are identical and ship in `assets/OxideAV-LICENSE.txt`.
The test-only `scripts/fixtures/tone.ape` is a lossless transcode of
`tone.flac` using OxideAV Normal compression. External APE samples and
reference PCM stay outside both the repository and the APK.

## macOS disk image

The DMG uses the same signed app as the ZIP and a link to /Applications.
Both packages require macOS 14.0 or later, matching the bundled visualizers.
The original Afterglow background is in `assets/macos/Install.png` and
`Install@2x.png`. The packaging tools pinned in `scripts/dmg-requirements.txt`
run only at build time. Verify both checksums and check the Finder layout
on a Mac before publishing. To regenerate the artwork, run
`clang -fobjc-arc -framework Cocoa scripts/build_install_background.m -o build/installer-art && build/installer-art`
from the repository root. Keep the light label areas aligned with Finder's
icon positions in scripts/package_macos.py.

## Windows x64 installer

The manual Windows job uses CPython 3.12 x64 and Windows Installer to package the tested standalone
desktop executable, the project LICENSE and an ICO containing the original
YarixAmp PNGs from `assets/macos/AppIcon.appiconset`. Keep both the per-user MSI
and standalone executable in the draft and checksum list. The installer
registers only the file types selected by the current user. The player can
change those selections in Settings → File types. It can open
Windows Default apps on request. Installation and removal leave the user's
defaults and profile alone. No dependencies are downloaded during setup.
Windows packages are unsigned.

The MSI embeds a Rust x64 helper built with the MSVC toolchain. It opens
Installed apps on request and checks whether the previous Inno registration
still exists. Only Windows handles removal with user consent. Verify that
canceling before removal keeps the old installation, that the MSI refuses
silent migration and that the format page retains the existing choices after
removal. See [migration steps](MANUAL.md#build-the-linux-and-windows-desktop).

The Windows build updates Microsoft Defender definitions and scans the MSI
and standalone EXE before testing installation. It checks their hashes again before upload.
Detections, scan errors and definitions older than 48 hours block packaging
for release. The hosted scanner uses a custom [report-only scan](https://learn.microsoft.com/en-us/defender-endpoint/command-line-arguments-microsoft-defender-antivirus)
to include archives and ignore runner exclusions. This does not reproduce
every cloud or on-access verdict on a user's PC.

To recheck a retained artifact, select **Windows Defender rescan** in Actions.
Copy the artifact ID and ZIP SHA-256 from the final Windows X64 upload step
of the original build. Use the outer archive digest, not an EXE hash.
The manual job checks the archive digest and scans the installer and player
without running them, rebuilding or uploading anything to Releases.
For 1.0.5, the [Windows job](https://github.com/deemoun/yarixamp/actions/runs/52056498420/job/160959514293)
recorded ID `17955535026` and digest
`d3994a2ac39862874709248fa96cf69007a4262a6387b4bb6dab4fd200cc0243`.

## Windows and Linux video

The desktop reads MP4 timed text with re_mp4. The former Rust H.264
decoder and Vulkan Video path have been removed. The CLI and desktop
ship separate inventories. See the codec policy below.

The Windows and Linux executable and CLI statically link a restricted build of
[FFmpeg 9.0.2](https://ffmpeg.org/releases/ffmpeg-9.0.2.tar.xz) under the
[LGPL 2.1 or later](vendor/FFmpeg/COPYING.LGPLv2.1). The unchanged archive
under vendor/FFmpeg is pinned by SHA-256 in scripts/build_video_codecs.sh.
The build disables automatic dependency discovery, networking, protocols,
programs, devices, filters, muxers and encoders. It checks the license,
decoder and demuxer flags before compilation. Packaging includes the license
in both notice inventories. The standalone Windows executable has a matching
notices download that includes the project MIT license.

### Rebuilding and relinking

Keep `YarixAmp-<version>-sources.tar.gz` beside every corresponding release.
It contains the versioned workspace, Cargo.lock, FFmpeg archive, flags,
adapter, assets and launch scripts. See MANUAL.md for platform prerequisites.
From a fresh extraction, run `scripts/build_video_codecs.sh` on Linux or
`scripts\build_video_codecs.bat` in a Windows command prompt. To change
FFmpeg, edit the extracted sources in build/video-codecs and rebuild with
`make -j4` there using the same environment (MSYS2 with the x64 MSVC tools
on Windows). Update the complete marker's modification time. From the
workspace root run `cargo clean -p yarixamp-core` and
`cargo build --locked --release -p yarixamp-desktop -p yarixamp` to relink.
Do not rerun the extraction script over modified library sources.

### Public release review for Windows and Linux

Keep the draft private until these checks have an owner and recorded results.
The player code remains MIT. [FFmpeg's checklist](https://ffmpeg.org/legal.html)
recommends shared libraries. Our static build instead targets section 6(a)
of the [LGPL 2.1](vendor/FFmpeg/COPYING.LGPLv2.1). Verify that recipients
can modify the library, rebuild both executables from the matching source
archive and debug those changes. Test from a clean extraction on each target.
Retain the notice, license, download link and instructions with every copy,
including the portable EXE. Cargo fetches the versions pinned by Cargo.lock.
Review these materials and third-party dependency sources before publication.

### Codec policy for all platforms

Use the explicit [portable inventory](scripts/video-codecs.txt) and the
[Mac converter lists](scripts/build_ffmpeg_plugin.sh). Both builds compare
enabled codecs with their lists. The Apple movie reader checks every audio
and video format description before creating a player item or PCM reader.
The Mac converter requires the open codec manifest. Only use trusted
plug-ins. A manifest cannot attest to arbitrary third-party binary contents.

- Bundled video decoders cover MJPEG, VP8 or FFV1. See the [WebM patent grant](https://www.webmproject.org/license/bitstream/)
  and [FFV1 specification](https://www.rfc-editor.org/rfc/rfc9043.html).
- Keep PCM, FLAC, Vorbis, [Opus](https://opus-codec.org/license/), Apple
  Lossless and MPEG audio. The [Vectis Opus program](https://www.vectis.com/media/vectis-ip-launches-patent-pool-for-the-opus-codec)
  describes a hardware focus and excludes standalone applications from
  its stated scope. The [Fraunhofer MP3 program](https://www.iis.fraunhofer.de/en/ff/amm/consumer-electronics/mp3.html)
  ended in 2017. This does not guarantee clearance for every implementation.
- Use only installed system decoders for [HEVC](https://accessadvance.com/faq/), [AVC](https://www.via-la.com/licensing-programs/avc-h-264/),
  [AAC](https://www.via-la.com/licensing-programs/aac/) in local files.
  Live AAC and HLS follow the same rule. Use only AudioToolbox, the
  Windows Media Foundation AAC transform or an installed GStreamer pipeline.
  GStreamer headers are build inputs. No plug-in pack ships in the AppImage.
  Do not distribute, install or fetch these decoders. AVFoundation and
  AVAudioFile, Windows Media Foundation and GStreamer on Linux are the
  only playback paths for these tracks. Parsing ADTS and copying compressed
  tracks into MOV require no bundled decoder. Keep encoding disabled.
- Exclude MPEG-4 Part 2,
  AC-3, E-AC-3, DTS, WMA and AMR. Also omit [VP9 and AV1](https://www.sisvel.com/licensing-programmes/audio-and-video-coding-decoding/video-coding-platform/)
  as a precaution in view of third-party patent claims.
- The unchanged FFmpeg source tarball contains disabled code. Local
  samples exercise installed decoders, metadata and rejection tests. They are not bundled
  decoders. The system fixture generator runs only during tests.

No distribution rights are inferred from VLC or mpv. This policy limits
exposure without making a worldwide patent clearance claim. Review the
territories, distribution model and exact shipped artifacts before release.

## Windows and Linux audio

The local player uses rumpl for sample-free
General MIDI synthesis on both platforms. Include Rust-notices.txt with
the Windows installation and the Linux desktop packages. Keep the versioned
notices file alongside the standalone Windows EXE in the draft. The locked
Cargo inventory includes these packages and their upstream license texts.
No instrument bank or FFmpeg binary is required for these audio formats.

## Linux desktop font

Both Linux desktop packages include DejaVuSans.ttf, DejaVuSans-Bold.ttf,
DejaVuSansMono.ttf and DejaVuSerif.ttf from the Ubuntu DejaVu packages
installed with `fonts-dejavu-core`. Ship the shared notice from
`/usr/share/doc/fonts-dejavu-core/copyright` unchanged as
`usr/share/doc/yarixamp/DejaVuSans-LICENSE` in the AppImage and
`YarixAmp/copyright` in the desktop tarball. Both packagers compare
all four extracted fonts and the notice with the installed files.

The AppImage uses the original YarixAmp PNGs at 16, 32, 128, 256 and 512 pixels
in the hicolor theme. Check the extracted icons, root PNG, `.DirIcon` and
`yarixamp.desktop` against the packaging inputs on both architectures.

## Source artwork and presets

| Material | Source and packaging |
| --- | --- |
| Afterglow WSZ, app icon, menu and Finder icons | Original [skin](crates/core/examples/afterglow/main.rs) and [icon](crates/core/examples/afterglow/icons.rs) generators. All four [document icons](resources/DocumentIcons/README.md) use Afterglow artwork. |
| AVS | Six original [presets](resources/AVS) generated by [build_avs_presets.py](scripts/build_avs_presets.py). The engine has [separate notices](vendor/AVS/AVS-LICENSE.txt). |
| Classic 2.91 | Optional [Museum download](https://skins.webamp.org/skin/2f245e741b6bd4e1a122a28489f0c7b7) on explicit request. No Classic archive, extracted sheets or preview in the current tree. |
| Documentation | Player and library images come from the desktop renderer with synthetic tracks. Retired screenshots and old app catalogs were removed. |
| Plug-in skins | The five inherited designs include source projects and build scripts beside their rendered assets. Keep upstream MIT attribution. Review artwork and native notices for each plug-in ZIP before release. |
| External preset packs | Neither Winamp installer presets nor third-party MilkDrop collections are included in the release script. Users can import trusted local files. |

History is intentionally preserved. Earlier commits still contain inherited
artwork and presets with unresolved redistribution terms. A public history
makes those files accessible. The audit covers the current tree and package,
and does not establish permission for earlier copies.

## Before publishing

- Check the exact source revision, including new untracked files, for private
  paths and credentials. Keep local builds and private notes excluded.
- Confirm the private reporting channel in [SECURITY.md](SECURITY.md) works
  for this repository. Check the manual workflow on the intended revision.
- For binaries, inspect the extracted archive, verify notices and source
  correspondence below, and record the architectures tested. Disclose ad hoc
  signing and the absence of notarization for macOS downloads.

## Dependencies and notices

The arm64 desktop inventory has 207 external Cargo packages. Intel adds
`core_detect`. The optional Rust plug-in inventory covers the union of both
Mac targets (177 packages). Counts cover the normal Cargo graph, including
transitive dependencies. They do not measure what remains after linking.

- [The packager](scripts/package_macos.py) writes the desktop inventory and
  deduplicated notices to `Contents/Resources/Rust-notices.txt`. Normal
  packaging works from the checked-in files and the local Cargo cache.
- For packages without a top-level license text, the [index](scripts/notices/index.txt)
  pins a supplement by crate and version. Upstream revisions come from the
  crate's Cargo VCS metadata. Verify the notice and revision when updating
  a pin. Missing coverage stops packaging. For cesu8 1.1.0 the published
  crate has no VCS revision. The MIT supplement uses the copyright and
  license declaration in its versioned src/lib.rs.
- For [dispatch 0.2.0](https://github.com/SSheldon/rust-dispatch/blob/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748/Cargo.toml),
  the manifest supplies the author and MIT identifier. The supplement uses
  standard MIT terms. Verify attribution with upstream. Review the
  [objc2 SDK note](scripts/notices/objc2-SDK.txt) and the distribution of
  Symphonia source for the exact release. Keep the source download links
  and check that all notices match the selected versions.
- The app includes AVS notices, GOOM and projectM licenses and source
  archives. Verify source correspondence with the final native libraries.
- Only experimental desktop and Android builds embed the Warmth EQ module built from
  `plugins/wasm/warmth.rs`. Compare the rebuilt bytes before release. Include
  Wasmi and wasmparser notices from `scripts/notices` in runtime inventories.
  The source SDK includes the example source only.

- The [plug-in release script](scripts/publish_plugins.sh) generates a
  separate Rust notice file and includes it and the project license with
  release assets. Keep the final ZIPs intact after pinning their SHA-256
  values in `plugins/catalog.json` and building the desktop. The publisher
  rejects a different tag, asset list, digest, identity, network declaration
  or local home path. Confirm the original and plug-in tags resolve to the
  same commit before publication. It checks 18 macOS tools
  and two SDK examples (including Linux and Windows binary headers) with
  [the archive verifier](scripts/check_plugin_archives.py). Each archive
  needs one `.yarixplugin` root, signed tools for both Mac architectures
  and no Swift runtime dependencies.
  FFmpeg, Modules, Chiptune and SHOUTcast include native license and
  source information. Signal Processing Studio includes EEL2 attribution.
  Check source availability, static linking and relinking materials against
  actual release builds. An inventory alone cannot establish compliance.
  Rebuild the tools from the release lockfile before distributing them.

## Dependency maintenance

In December 2026, phase 16.0 checked 439 distinct external crate/version
pairs from the workspace, dsp_sc, dsp_sps and template lockfiles against a
downloaded [OSV crates.io snapshot](https://google.github.io/osv.dev/data/).
The comparison ran locally without sending the dependency list to a service.

- [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html)
  identified an older bundled SQLite. The lock now uses rusqlite 0.41.1
  and libsqlite3-sys 0.39.1. macOS continues to link system SQLite.
  The test Mac reported 3.54.0. Check the OS library on older Macs.
- For 1.0.6, Linux uses zbus 6.9.0 for MPRIS and the tray
  (RUSTSEC-2026-0724). rfd 0.18 uses system libdbus for the desktop portal
  instead of ashpd. The workspace lockfile no longer includes zvariant,
  zbus_names or zvariant_derive.
- The remaining workspace matches were maintenance notices for `paste` and
  `ttf-parser`. Both occur in the Mac desktop graph. Track upstream replacements with Lofty and
  ab_glyph. Repeat the advisory review at release time, including native
  libraries and optional tools outside Cargo.lock.
