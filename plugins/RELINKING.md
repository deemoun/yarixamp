# Rebuilding native YarixAmp plug-ins

Use an empty working directory on macOS with Xcode, CMake, pkg-config,
Python 3.11+, Rust and both Apple Rust targets. The source ZIP preserves
the builders' relative paths. The six original dependency archives under
`build/*-plugin/download` are checked against SHA-256 values in the scripts.
LAME is shared by FFmpeg and SHOUTcast. From the extracted root run

```sh
mkdir -p build/shoutcast-plugin
cp build/ffmpeg-plugin/download/lame-*.tar.gz build/shoutcast-plugin/
bash scripts/build_chiptune_plugin.sh
bash scripts/build_mod_plugin.sh
bash scripts/build_ffmpeg_plugin.sh
bash plugins/dsp_sc/build.sh
```

The last build needs the locked Cargo dependencies and runs a loopback
server test. FFmpeg uses shared FFmpeg libraries with static LAME, libogg
and libvorbis. Its script removes the obsolete macOS libvorbis configure
flag. The other tools link libgme, libopenmpt or LAME statically.
See the original license files in each source archive and the corresponding
plug-in resources. YarixAmp's own source is under the included MIT license.

To relink a local modification, extract a fresh copy of this kit. Unpack
the dependency into the builder's source directory with its leading
component removed, then edit the source before running the script.
Use `build/chiptune-plugin/src-0.6.5`, `build/mod-plugin/src-0.8.10`,
`build/ffmpeg-plugin/src-9.0.2`, or `build/ffmpeg-plugin/<name>-<version>`
for the codecs. SHOUTcast uses `build/shoutcast-plugin/lame-3.100`.
Keep the original tarballs in place. A fresh tree avoids reusing previously
built static libraries. Install the rebuilt package from `build/plugins`
through the local plug-in manager. The catalog only accepts reviewed ZIPs.
