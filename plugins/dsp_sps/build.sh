#!/bin/bash
# Builds the DSP/Effect Signal Processing Studio: build/YarixAmp-Signal-Processing-Studio-1.0.zip.
# EEL2 (Cockos WDL, zlib licence), the expression language its presets are written in, is the copy AVS uses
# (vendor/AVS), compiled portable (no code generation at run time) and linked in statically.
set -euo pipefail

MIN_MACOS="14.0"
TOOL="dsp_sps"
DIR="$(cd "$(dirname "$0")" && pwd)"
source "$DIR/../tools/remap-paths" "$DIR"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
EEL="$ROOT/vendor/AVS/avs/3rdparty/WDL-EEL2"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-dsp-sps.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Signal Processing Studio.yarixplugin"
trap 'rm -rf "$WORK"' EXIT

for arch in arm64 x86_64; do
    mkdir -p "$WORK/eel-$arch"
    for source in "$EEL"/eel2/nseel-*.c; do
        xcrun clang -c -O2 -w -arch "$arch" -mmacosx-version-min="$MIN_MACOS" -DEEL_TARGET_PORTABLE \
            "$source" -o "$WORK/eel-$arch/$(basename "$source" .c).o"
    done
    libtool -static -o "$WORK/libeel2.a" "$WORK/eel-$arch"/*.o
    target="${arch/arm64/aarch64}-apple-darwin"
    MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS" cargo rustc --release --locked --manifest-path "$DIR/Cargo.toml" \
        --target "$target" --target-dir "$ROOT/build/sps-target" -- -L "native=$WORK"
    cp "$ROOT/build/sps-target/$target/release/$TOOL" "$WORK/$TOOL-$arch"
done
lipo -create "$WORK/$TOOL-arm64" "$WORK/$TOOL-x86_64" -output "$WORK/$TOOL"
"$WORK/$TOOL" --selftest # factory presets and .sps parsing

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/resources"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
# Its own window (window.skin): drawn in FigCraft, exported by skin/build_skin_in_figcraft.py
cp "$DIR/skin/skin.json" "$DIR/skin/skin.png" "$DIR/skin/skin@2x.png" "$DIR/skin/skin@4x.png" "$PLUGIN/resources/"
cp "$EEL/LICENSE.txt" "$PLUGIN/resources/LICENSE.EEL2.txt"

cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --fixtures "$ROOT/scripts/fixtures"

ZIP="$ROOT/build/YarixAmp-Signal-Processing-Studio-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
