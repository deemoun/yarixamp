#!/bin/bash
# Builds the DSP/Effect SHOUTcast Source: build/YarixAmp-SHOUTcast-Source-1.0.zip.
# LAME (MP3 encoder, LGPL) is downloaded once, checked and linked in statically, as in the FFmpeg plug-in.
set -euo pipefail

MIN_MACOS="14.0"
TOOL="dsp_sc"
LAME_VERSION="3.100"
LAME_SHA256="ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e"   # same as scripts/build_ffmpeg_plugin.sh
DIR="$(cd "$(dirname "$0")" && pwd)"
source "$DIR/../tools/remap-paths" "$DIR"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
CACHE="$ROOT/build/shoutcast-plugin"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-dsp-sc.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp SHOUTcast Source.yarixplugin"
export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$CACHE"
TARBALL="$CACHE/lame-$LAME_VERSION.tar.gz"
[ -f "$TARBALL" ] || curl -fsSL -o "$TARBALL" "https://downloads.sourceforge.net/project/lame/lame/$LAME_VERSION/lame-$LAME_VERSION.tar.gz"
echo "$LAME_SHA256  $TARBALL" | shasum -a 256 -c - >/dev/null || { echo "Checksum mismatch: $TARBALL"; exit 1; }
[ -d "$CACHE/lame-$LAME_VERSION" ] || { mkdir -p "$CACHE/lame-$LAME_VERSION" && tar -xf "$TARBALL" -C "$CACHE/lame-$LAME_VERSION" --strip-components 1; }

for pair in arm64:aarch64-apple-darwin x86_64:x86_64-apple-darwin; do
    arch="${pair%%:*}" host="${pair#*:}" prefix="$CACHE/lame-$arch"
    if [ ! -f "$prefix/lib/libmp3lame.a" ]; then
        rm -rf "$CACHE/build-$arch" && mkdir -p "$CACHE/build-$arch" && cd "$CACHE/build-$arch"
        "$CACHE/lame-$LAME_VERSION/configure" --host="$host" --prefix="$prefix" --disable-shared --enable-static \
            --disable-frontend --disable-decoder --disable-gtktest \
            CC="clang -arch $arch" CFLAGS="-O2 -mmacosx-version-min=$MIN_MACOS" LDFLAGS="-mmacosx-version-min=$MIN_MACOS" > configure.log
        make -j"$(sysctl -n hw.ncpu)" > make.log 2>&1 && make install >> make.log 2>&1
    fi
    cargo rustc --release --locked --manifest-path "$DIR/Cargo.toml" --target-dir "$CACHE/target" --target "$host" -- -L "native=$prefix/lib"
    cp "$CACHE/target/$host/release/$TOOL" "$WORK/$TOOL-$arch"
done
lipo -create "$WORK/$TOOL-arm64" "$WORK/$TOOL-x86_64" -output "$WORK/$TOOL"
python3 -I "$DIR/fake_server_test.py" "$WORK/$TOOL"

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/resources"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
cp "$CACHE/lame-$LAME_VERSION/COPYING" "$PLUGIN/resources/LICENSE.LAME.txt"
cat > "$PLUGIN/resources/SOURCE.txt" <<EOF
YarixAmp SHOUTcast Source $VERSION: https://github.com/deemoun/yarixamp/tree/main/plugins/dsp_sc
With LAME $LAME_VERSION (MP3 encoder, LGPL, https://lame.sourceforge.io), unchanged, linked statically.
To relink with another LAME, build it and run plugins/dsp_sc/build.sh.
EOF
cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl"

ZIP="$ROOT/build/YarixAmp-SHOUTcast-Source-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
