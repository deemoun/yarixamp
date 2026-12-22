#!/bin/bash
# Builds the General Purpose Finder Tags plug-in: build/YarixAmp-Finder-Tags-1.0.zip.
set -euo pipefail

VERSION="1.0"
MIN_MACOS="14.0"
TOOL="gen_finder_tags"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-finder-tags.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Finder Tags.macampplugin"
ZIP="$ROOT/build/YarixAmp-Finder-Tags-$VERSION.zip"
SDK="$(xcrun --show-sdk-path)"
trap 'rm -rf "$WORK"' EXIT

xcrun swiftc -O -parse-as-library -target "arm64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/$TOOL.swift" -o "$WORK/$TOOL-arm64"
xcrun swiftc -O -parse-as-library -target "x86_64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/$TOOL.swift" -o "$WORK/$TOOL-x86_64"
lipo -create "$WORK/$TOOL-arm64" "$WORK/$TOOL-x86_64" -output "$WORK/$TOOL"
"$WORK/$TOOL" --selftest # tags written and read back as Finder stores them

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
cat > "$PLUGIN/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.findertags</string>
    <key>CFBundleName</key><string>YarixAmp Finder Tags</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>$TOOL</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Finder Tags $VERSION [gen_finder_tags]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><false/>
    <key>MacAmpPluginRequires</key>
    <array>
        <string>menu.items</string>
        <string>playlist.selection</string>
        <string>window.controls</string>
    </array>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$PLUGIN"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl"

rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
