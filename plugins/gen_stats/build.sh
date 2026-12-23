#!/bin/bash
# Builds the General Purpose Listening Stats plug-in: build/YarixAmp-Listening-Stats-1.0.zip.
set -euo pipefail

VERSION="1.0"
TOOL="gen_stats"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-stats.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Listening Stats.macampplugin"
ZIP="$ROOT/build/YarixAmp-Listening-Stats-$VERSION.zip"
trap 'rm -rf "$WORK"' EXIT

cargo test --locked --manifest-path "$ROOT/Cargo.toml" -p yarixamp-plugins --bin gen_stats
"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS" "$PLUGIN/Contents/Resources"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
# Its own window (window.skin): drawn in FigCraft, exported by skin/build_skin_in_figcraft.py
cp "$DIR/skin/skin.json" "$DIR/skin/skin.png" "$DIR/skin/skin@2x.png" "$DIR/skin/skin@4x.png" "$PLUGIN/Contents/Resources/"
cat > "$PLUGIN/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.stats</string>
    <key>CFBundleName</key><string>YarixAmp Listening Stats</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>$TOOL</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Listening Stats $VERSION [gen_stats]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><false/>
    <key>MacAmpPluginPlaylistPages</key><true/>
    <key>MacAmpPluginRequires</key>
    <array>
        <string>playlist.read</string>
        <string>track.file</string>
        <string>window.skin</string>
        <string>window.skin.layout</string>
        <string>settings.button</string>
    </array>
    <key>MacAmpPluginSettings</key>
    <array>
        <dict>
            <key>key</key><string>view</string>
            <key>title</key><string>Show</string>
            <key>type</key><string>choice</string>
            <key>default</key><string>Tracks</string>
            <key>choices</key>
            <array><string>Tracks</string><string>Artists</string><string>Stations</string></array>
        </dict>
        <dict>
            <key>key</key><string>period</string>
            <key>title</key><string>Period</string>
            <key>type</key><string>choice</string>
            <key>default</key><string>Week</string>
            <key>choices</key>
            <array><string>3 days</string><string>Week</string><string>Month</string></array>
        </dict>
        <dict>
            <key>key</key><string>reset</string>
            <key>title</key><string>Reset statistics...</string>
            <key>type</key><string>button</string>
            <key>confirm</key><string>Delete all listening history on this Mac? This can't be undone.</string>
        </dict>
    </array>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$PLUGIN"

# Not the user's history: each session of the check keeps one in memory
"$PLUGIN_CHECK" "$PLUGIN" --env "YARIXAMP_STATS_DB=:memory:" --script "$DIR/check.jsonl"

rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
