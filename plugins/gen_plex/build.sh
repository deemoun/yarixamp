#!/bin/bash
# Builds and checks YarixAmp Plex: build/plugins/YarixAmp Plex.macampplugin and build/YarixAmp-Plex-<version>.zip
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
OUT="$DIR/../../build"
PLUGIN="$OUT/plugins/YarixAmp Plex.macampplugin"
VERSION="1.0"
ZIP="$OUT/YarixAmp-Plex-$VERSION.zip"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-plex.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
SDK="$(xcrun --show-sdk-path)"

# The client and the relay against a made-up plex.tv and server: no network
xcrun swiftc -parse-as-library -sdk "$SDK" "$DIR/Plex.swift" "$DIR/Relay.swift" "$DIR/tests/Checks.swift" -o "$WORK/checks"
"$WORK/checks"

for arch in arm64 x86_64; do
    xcrun swiftc -O -parse-as-library -target "$arch-apple-macos14.0" -sdk "$SDK" "$DIR"/*.swift -o "$WORK/$arch"
done
rm -rf "$PLUGIN" "$ZIP"
mkdir -p "$PLUGIN/Contents/MacOS"
lipo -create "$WORK/arm64" "$WORK/x86_64" -output "$PLUGIN/Contents/MacOS/gen_plex"
strip -x "$PLUGIN/Contents/MacOS/gen_plex"
cat > "$PLUGIN/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.plex</string>
    <key>CFBundleName</key><string>YarixAmp Plex</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>gen_plex</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>gen_plex</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Plex $VERSION [gen_plex]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><true/>
    <key>MacAmpPluginRequires</key>
    <array>
        <string>library.source</string><string>track.resolve</string>
        <string>settings.button</string><string>settings.qr</string>
    </array>
    <key>MacAmpPluginSettings</key>
    <array>
        <dict>
            <key>key</key><string>signin</string>
            <key>title</key><string>Sign in...</string>
            <key>type</key><string>button</string>
        </dict>
        <dict>
            <key>key</key><string>status</string>
            <key>title</key><string>Plex</string>
            <key>type</key><string>qr</string>
            <key>default</key><string></string>
        </dict>
        <dict>
            <key>key</key><string>signout</string>
            <key>title</key><string>Sign out...</string>
            <key>type</key><string>button</string>
            <key>confirm</key><string>Sign out of Plex on this Mac? Plex tracks in your playlists won't play until you sign in again.</string>
        </dict>
    </array>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$PLUGIN"
# Signed out, also on a Mac that is signed in
"$CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --env YARIXAMP_PLEX_KEYCHAIN=com.yarixamp.plugin.plex.check
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
