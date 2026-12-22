#!/bin/bash
# Builds the DSP/Effect Signal Processing Studio: build/YarixAmp-Signal-Processing-Studio-1.0.zip.
# EEL2 (Cockos WDL, zlib licence), the expression language its presets are written in, is the copy AVS uses
# (YarixAmp/Vendor/AVS), compiled portable (no code generation at run time) and linked in statically.
set -euo pipefail

VERSION="1.0"
MIN_MACOS="14.0"
TOOL="dsp_sps"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
EEL="$ROOT/YarixAmp/Vendor/AVS/avs/3rdparty/WDL-EEL2"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-dsp-sps.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Signal Processing Studio.macampplugin"
SDK="$(xcrun --show-sdk-path)"
trap 'rm -rf "$WORK"' EXIT

for arch in arm64 x86_64; do
    mkdir -p "$WORK/eel-$arch"
    for source in "$EEL"/eel2/nseel-*.c; do
        xcrun clang -c -O2 -w -arch "$arch" -mmacosx-version-min="$MIN_MACOS" -DEEL_TARGET_PORTABLE \
            "$source" -o "$WORK/eel-$arch/$(basename "$source" .c).o"
    done
    libtool -static -o "$WORK/libeel2-$arch.a" "$WORK/eel-$arch"/*.o
    xcrun swiftc -O -parse-as-library -target "$arch-apple-macos$MIN_MACOS" -sdk "$SDK" \
        -import-objc-header "$DIR/sps_bridge.h" -Xcc -I"$EEL/eel2" "$WORK/libeel2-$arch.a" \
        "$DIR/$TOOL.swift" "$DIR/$TOOL+Presets.swift" -o "$WORK/$TOOL-$arch"
done
lipo -create "$WORK/$TOOL-arm64" "$WORK/$TOOL-x86_64" -output "$WORK/$TOOL"
"$WORK/$TOOL" --selftest # the presets, a .sps file and a ring as YarixAmp makes it

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS" "$PLUGIN/Contents/Resources"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
# Its own window (window.skin): drawn in FigCraft, exported by skin/build_skin_in_figcraft.py
cp "$DIR/skin/skin.json" "$DIR/skin/skin.png" "$DIR/skin/skin@2x.png" "$DIR/skin/skin@4x.png" "$PLUGIN/Contents/Resources/"
cp "$EEL/LICENSE.txt" "$PLUGIN/Contents/Resources/LICENSE.EEL2.txt"

checkbox() { echo "        <dict><key>key</key><string>$1</string><key>title</key><string>$2</string><key>type</key><string>checkbox</string><key>default</key><$3/></dict>"; }
slider() { echo "        <dict><key>key</key><string>slider$1</string><key>title</key><string>Slider $1</string><key>type</key><string>number</string><key>min</key><integer>0</integer><key>max</key><integer>1000</integer><key>default</key><integer>500</integer></dict>"; }
cat > "$PLUGIN/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.sps</string>
    <key>CFBundleName</key><string>YarixAmp Signal Processing Studio</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>MacAmpPluginKind</key><string>dsp</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Signal Processing Studio $VERSION [dsp_sps]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><false/>
    <key>MacAmpPluginRequires</key>
    <array><string>audio.process</string><string>settings.number</string><string>window.skin</string><string>window.skin.layout</string><string>window.lines</string></array>
    <key>MacAmpPluginSettings</key>
    <array>
$(checkbox enabled "Enable processing" true)
$(for n in 1 2 3 4; do slider "$n"; done)
$(for n in 1 2 3 4; do checkbox "trig$n" "Trigger $n" false; done)
$(checkbox prev "Previous preset" false)
$(checkbox next "Next preset" false)
$(checkbox presets "Preset list" false)
    </array>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$PLUGIN"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --fixtures "$ROOT/scripts/fixtures"

ZIP="$ROOT/build/YarixAmp-Signal-Processing-Studio-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
