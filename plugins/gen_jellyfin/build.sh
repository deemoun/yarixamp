#!/bin/bash
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
OUT="$DIR/../../build"
PLUGIN="$OUT/plugins/YarixAmp Jellyfin.macampplugin"
VERSION="1.0"
ZIP="$OUT/YarixAmp-Jellyfin-$VERSION.zip"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-jellyfin.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
SDK="$(xcrun --show-sdk-path)"
xcrun swiftc -parse-as-library -sdk "$SDK" "$DIR/Jellyfin.swift" "$DIR/Catalog.swift" "$DIR/Playback.swift" "$DIR/tests/Checks.swift" -o "$WORK/checks"
"$WORK/checks"
for arch in arm64 x86_64; do
    xcrun swiftc -O -parse-as-library -target "$arch-apple-macos14.0" -sdk "$SDK" "$DIR"/*.swift -o "$WORK/$arch"
done
mkdir -p "$PLUGIN/Contents/MacOS"
lipo -create "$WORK/arm64" "$WORK/x86_64" -output "$PLUGIN/Contents/MacOS/gen_jellyfin"
strip -x "$PLUGIN/Contents/MacOS/gen_jellyfin"
cat > "$PLUGIN/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.jellyfin</string>
    <key>CFBundleName</key><string>YarixAmp Jellyfin</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>gen_jellyfin</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>gen_jellyfin</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp Jellyfin $VERSION [gen_jellyfin]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><true/>
    <key>MacAmpPluginRequires</key>
    <array>
        <string>library.source</string><string>track.resolve</string><string>cache</string>
        <string>window.lines</string><string>window.controls</string><string>playlist.read</string><string>menu.items</string>
        <string>settings.button</string><string>settings.secret</string><string>settings.qr</string>
    </array>
    <key>MacAmpPluginSettings</key>
    <array>
        <dict>
            <key>key</key><string>server</string>
            <key>title</key><string>Server</string>
            <key>type</key><string>text</string>
            <key>default</key><string></string>
        </dict>
        <dict>
            <key>key</key><string>quick</string>
            <key>title</key><string>Quick Connect</string>
            <key>type</key><string>button</string>
        </dict>
        <dict>
            <key>key</key><string>username</string>
            <key>title</key><string>Username</string>
            <key>type</key><string>text</string>
            <key>default</key><string></string>
        </dict>
        <dict>
            <key>key</key><string>password</string>
            <key>title</key><string>Password</string>
            <key>type</key><string>secret</string>
            <key>default</key><string></string>
        </dict>
        <dict>
            <key>key</key><string>login</string>
            <key>title</key><string>Sign in</string>
            <key>type</key><string>button</string>
        </dict>
        <dict>
            <key>key</key><string>status</string>
            <key>title</key><string>Jellyfin</string>
            <key>type</key><string>qr</string>
            <key>default</key><string></string>
        </dict>
        <dict>
            <key>key</key><string>refresh</string>
            <key>title</key><string>Refresh Library</string>
            <key>type</key><string>button</string>
        </dict>
        <dict>
            <key>key</key><string>disconnect</string>
            <key>title</key><string>Disconnect...</string>
            <key>type</key><string>button</string>
            <key>confirm</key><string>Sign out of Jellyfin and remove the saved catalog for this account?</string>
        </dict>
    </array>
</dict>
</plist>
PLIST
codesign --force --deep --sign - "$PLUGIN"
"$CHECK" "$PLUGIN" --script "$DIR/check.jsonl"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
