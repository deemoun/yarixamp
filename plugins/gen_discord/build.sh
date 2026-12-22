#!/bin/bash
# Builds the General Purpose Discord Now Playing plug-in: build/YarixAmp-Discord-1.0.zip.
set -euo pipefail

VERSION="1.0"
MIN_MACOS="14.0"
TOOL="gen_discord"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-discord.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Discord.macampplugin"
SDK="$(xcrun --show-sdk-path)"
trap 'rm -rf "$WORK"' EXIT

xcrun swiftc -O -target "arm64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/gen_discord.swift" -o "$WORK/$TOOL-arm64"
xcrun swiftc -O -target "x86_64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/gen_discord.swift" -o "$WORK/$TOOL-x86_64"
lipo -create "$WORK/$TOOL-arm64" "$WORK/$TOOL-x86_64" -output "$WORK/$TOOL"
"$WORK/$TOOL" --self-test
python3 -I "$DIR/fake_discord_test.py" "$WORK/$TOOL"

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
cat > "$PLUGIN/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.discord</string>
    <key>CFBundleName</key><string>YarixAmp Discord</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Discord Now Playing $VERSION [gen_discord]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><true/>
    <key>MacAmpPluginRequires</key>
    <array><string>player</string></array>
</dict>
</plist>
EOF
codesign --force --deep --sign - "$PLUGIN"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl"

ZIP="$ROOT/build/YarixAmp-Discord-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
