#!/bin/bash
# Builds the General Purpose ReplayGain example: build/YarixAmp-ReplayGain-1.1.zip.
set -euo pipefail

VERSION="1.1"
TOOL="gen_replaygain"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-replaygain.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp ReplayGain.macampplugin"
trap 'rm -rf "$WORK"' EXIT

"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"
"$WORK/$TOOL" --selftest # loudness meter against EBU Tech 3341

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
cat > "$PLUGIN/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.replaygain</string>
    <key>CFBundleName</key><string>YarixAmp ReplayGain</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp ReplayGain $VERSION [gen_replaygain]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><false/>
    <key>MacAmpPluginPlaylistPages</key><true/>
    <key>MacAmpPluginRequires</key>
    <array><string>track.gain</string><string>playlist.read</string></array>
    <key>MacAmpPluginSettings</key>
    <array>
        <dict>
            <key>key</key><string>mode</string>
            <key>title</key><string>Mode</string>
            <key>type</key><string>choice</string>
            <key>default</key><string>Track</string>
            <key>choices</key>
            <array><string>Track</string><string>Album</string></array>
        </dict>
        <dict>
            <key>key</key><string>untagged</string>
            <key>title</key><string>Files without tags</string>
            <key>type</key><string>choice</string>
            <key>default</key><string>Measure loudness</string>
            <key>choices</key>
            <array><string>Measure loudness</string><string>Play as recorded</string></array>
        </dict>
    </array>
</dict>
</plist>
EOF
codesign --force --deep --sign - "$PLUGIN"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --fixtures "$ROOT/scripts/fixtures"

ZIP="$ROOT/build/YarixAmp-ReplayGain-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
