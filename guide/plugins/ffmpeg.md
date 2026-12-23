# FFmpeg (in_ffmpeg)

**Version 1.4** (FFmpeg 9.0.2 with LAME and libvorbis, LGPL) · input and converter plug-in · needs YarixAmp 0.12

build: `scripts/build_ffmpeg_plugin.sh`

Formats macOS can't play by itself.

- **Video:** MKV, WebM, AVI, WMV, FLV, MPEG, TS, 3GP
- **Audio:** WMA, APE, WavPack, TTA, AC-3, DTS, MKA, AMR, DSF, DFF (DSD)
- **CD Ripping and Disk Writer** gain Ogg Vorbis and MP3.

## Desktop audio export

Choose **File → Disk Writer…** on macOS and select MP3 or Ogg Vorbis.
The offline helper reads a temporary WAV and writes the encoded stream through
standard output. Desktop export does not copy tags or artwork. The converter
lookup order and helper permissions match movie conversion.

## Rust desktop movies

Open a local movie through Finder, the file picker or the playlist. The player
prepares short MP4 fragments on demand. Seeking cancels obsolete work.
Since version 1.3 the converter reads a read-only file descriptor. Older
versions clone or copy the input first. Version 1.4 preserves H.264 and
HEVC frame presentation order when copying video with B-frames. Other picture
tracks use H.264 and other sound tracks use AAC. Select audio and text
subtitles in the Video menu. External SRT files stay beside the original.
The player keeps the current, previous and next fragments in its working
window. Stop clears the temporary files. Slow encoding may cause buffering.

Both tools run under the offline App Sandbox helper. Only install a trusted
plug-in. The desktop checks the explicit absolute `YARIXAMP_FFMPEG_PLUGIN`
path first, then `Contents/Resources/YarixAmp FFmpeg.macampplugin` inside
the desktop app, then the installed bundle at
`~/Library/Application Support/YarixAmp/Plug-ins/YarixAmp FFmpeg.macampplugin`.
An invalid explicit path fails closed. No converter is downloaded at runtime.

## Swift fallback

Use **File → Audio CD… → Rip…** in YarixAmp Desktop for tagged MP3 or Ogg output.
The Swift app forwards movies to Desktop and uses the installed plug-in for
extra audio input formats. Unzip and open
`YarixAmp FFmpeg.macampplugin` in the Swift app to install it, or copy the
bundle to the installed location above. Audio conversions use the Swift cache
under **Preferences ▸ Setup**.

## Local macOS build with the converter included

Build the plug-in once with `scripts/build_ffmpeg_plugin.sh` if it is missing.
From the repository root, create a separate local copy of the signed app.
Keep the converter's libraries, source information and license notices together.

```sh
scripts/build_desktop.sh
out="$(mktemp -d "$PWD/build/ff-package.XXXXXX")"
app="$out/YarixAmp Desktop.app"
ditto "build/YarixAmp Desktop.app" "$app"
ditto "build/plugins/YarixAmp FFmpeg.macampplugin" "$app/Contents/Resources/YarixAmp FFmpeg.macampplugin"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent "$app" "build/YarixAmp-Desktop-FFmpeg-macOS-$(uname -m).zip"
```

This ad hoc signature is for local testing. Leave the helper signatures
and sandbox entitlements intact.
