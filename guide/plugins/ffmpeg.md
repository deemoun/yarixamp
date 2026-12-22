# FFmpeg (in_ffmpeg)

**Version 1.2** (FFmpeg 9.0.2 with LAME and libvorbis, LGPL) · input and converter plug-in · needs YarixAmp 0.12

build: `scripts/build_ffmpeg_plugin.sh`

Formats macOS can't play by itself.

- **Video:** MKV, WebM, AVI, WMV, FLV, MPEG, TS, 3GP
- **Audio:** WMA, APE, WavPack, TTA, AC-3, DTS, MKA, AMR, DSF, DFF (DSD)
- **CD Ripping and Disk Writer** gain Ogg Vorbis and MP3, tags included.

## How it works

YarixAmp converts such a file once into MP4 or FLAC and then plays it like any other: equalizer, visualizer, seeking.
The converted copy is kept in the cache (its size and **Clear cache** are in **Preferences ▸ Setup**), so the second
play starts at once. The plug-in is a separate program, so a broken file can't take the player down.

## Install

Unzip and open `YarixAmp FFmpeg.macampplugin`. No switch: the formats work right away. Have 1.0 or 1.1? Install 1.2 over it
for DSF/DFF (DSD), Ogg Vorbis and MP3.

To open them from Finder with a double-click, tick them in **Preferences ▸ Setup ▸ File types** (YarixAmp 0.16 and
newer); they are listed there while the plug-in is installed and go back to their old app when it is removed.
