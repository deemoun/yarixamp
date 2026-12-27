# FFmpeg (in_ffmpeg)

**Version 1.5** (FFmpeg 9.0.2 with LAME and libvorbis, LGPL) · input and converter plug-in

Build with `scripts/build_ffmpeg_plugin.sh`

Formats macOS can't play by itself.

- **Video:** MKV, WebM and AVI with MJPEG, VP8 or FFV1, plus compatible H.264 and HEVC tracks for stream copy
- **Audio:** WavPack, TTA and MKA with supported tracks
- **CD Ripping and Disk Writer** gain Ogg Vorbis and MP3.

## Desktop audio export

Choose **File → Disk Writer…** on macOS and select MP3 or Ogg Vorbis.
The offline helper reads a temporary WAV and writes the encoded stream through
standard output. Desktop export does not copy tags or artwork. The converter
lookup order and helper permissions match movie conversion.

## Rust desktop movies

Open a local movie through Finder, the file picker or the playlist. The player
prepares short MOV fragments on demand. Seeking cancels obsolete work.
The converter reads a read-only file descriptor, copies MJPEG, H.264, HEVC and AAC for system playback or converts
VP8 and FFV1 to MJPEG and emits PCM audio. Earlier plug-ins without the open
codec manifest are rejected. Select audio and text
subtitles in the Video menu. External SRT files stay beside the original.
The player keeps the current, previous and next fragments in its working
window. Stop clears the temporary files. Slow encoding may cause buffering.

Both tools run under the offline App Sandbox helper. Only install a trusted
plug-in. The desktop checks the explicit absolute `YARIXAMP_FFMPEG_PLUGIN`
path first, then `Contents/Resources/YarixAmp FFmpeg.yarixplugin` inside
the desktop app, then the installed bundle at
`~/Library/Application Support/YarixAmp/Plug-ins/YarixAmp FFmpeg.yarixplugin`.
Each directory also accepts the older `YarixAmp FFmpeg.macampplugin` name.
An invalid explicit path fails closed. No converter is downloaded at runtime.

## Local macOS build with the converter included

Build the plug-in once with `scripts/build_ffmpeg_plugin.sh` if it is missing.
From the repository root, create a separate local copy of the signed app.
Keep the converter's libraries, source information and license notices together.

```sh
scripts/build_desktop.sh
out="$(mktemp -d "$PWD/build/ff-package.XXXXXX")"
app="$out/YarixAmp.app"
ditto "build/YarixAmp.app" "$app"
ditto "build/plugins/YarixAmp FFmpeg.yarixplugin" "$app/Contents/Resources/YarixAmp FFmpeg.yarixplugin"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ditto -c -k --keepParent "$app" "build/YarixAmp-FFmpeg-macOS-$(uname -m).zip"
```

This ad hoc signature is for local testing. Leave the helper signatures
and sandbox entitlements intact.
