#!/bin/bash
# Builds the General Purpose Lyrics plug-in: build/YarixAmp-Lyrics-1.1.zip.
set -euo pipefail

VERSION="1.1"
MIN_MACOS="14.0"
TOOL="gen_lyrics"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-lyrics.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Lyrics.macampplugin"
ZIP="$ROOT/build/YarixAmp-Lyrics-$VERSION.zip"
FIXTURES="$DIR/fixtures"
SDK="$(xcrun --show-sdk-path)"
trap 'rm -rf "$WORK"' EXIT

xcrun swiftc -O -target "arm64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/gen_lyrics.swift" -o "$WORK/$TOOL-arm64"
xcrun swiftc -O -target "x86_64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/gen_lyrics.swift" -o "$WORK/$TOOL-x86_64"
lipo -create "$WORK/$TOOL-arm64" "$WORK/$TOOL-x86_64" -output "$WORK/$TOOL"

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
cat > "$PLUGIN/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.lyrics</string>
    <key>CFBundleName</key><string>YarixAmp Lyrics</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>$TOOL</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Lyrics $VERSION [gen_lyrics]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><true/>
    <key>MacAmpPluginSettings</key>
    <array>
        <dict>
            <key>key</key><string>font</string>
            <key>title</key><string>Font</string>
            <key>type</key><string>choice</string>
            <key>default</key><string>Skin font</string>
            <key>choices</key>
            <array>
                <string>Skin font</string>
                <string>Monaco</string>
                <string>Menlo</string>
                <string>Geneva</string>
                <string>SF Pro Display</string>
                <string>Courier New</string>
                <string>Helvetica</string>
            </array>
        </dict>
        <dict>
            <key>key</key><string>size</string>
            <key>title</key><string>Size</string>
            <key>type</key><string>number</string>
            <key>min</key><integer>7</integer>
            <key>max</key><integer>24</integer>
            <key>default</key><integer>10</integer>
        </dict>
        <dict>
            <key>key</key><string>align</string>
            <key>title</key><string>Align</string>
            <key>type</key><string>choice</string>
            <key>default</key><string>Left</string>
            <key>choices</key>
            <array>
                <string>Left</string>
                <string>Center</string>
                <string>Right</string>
            </array>
        </dict>
    </array>
</dict>
</plist>
EOF
codesign --force --deep --sign - "$PLUGIN"

"$PLUGIN_CHECK" "$PLUGIN" \
    --script "$DIR/check.jsonl" \
    --fixtures "$FIXTURES"

rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
