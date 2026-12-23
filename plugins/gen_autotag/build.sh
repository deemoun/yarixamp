#!/bin/bash
# Builds the General Purpose Auto-Tag plug-in: build/YarixAmp-Auto-Tag-1.0.zip.
set -euo pipefail

VERSION="1.0"
TOOL="gen_autotag"
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-autotag.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Auto-Tag.macampplugin"
ZIP="$ROOT/build/YarixAmp-Auto-Tag-$VERSION.zip"
trap 'rm -rf "$WORK"' EXIT

cargo test --locked --manifest-path "$ROOT/Cargo.toml" -p yarixamp-plugins --bin gen_autotag
"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
cat > "$PLUGIN/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.autotag</string>
    <key>CFBundleName</key><string>YarixAmp Auto-Tag</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>$TOOL</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Auto-Tag $VERSION [gen_autotag]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><true/>
    <key>MacAmpPluginPlaylistPages</key><true/>
    <key>MacAmpPluginRequires</key>
    <array>
        <string>playlist.read</string>
        <string>window.controls</string>
        <string>tags.reread</string>
        <string>tags.review</string>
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
