#!/bin/bash
# Builds, signs, validates, and zips the Library Example plug-in (library.source + track.resolve).
# Works inside plugins/gen_library_example/ or when copied outside the repository next to tools/ and contract.json.
set -euo pipefail

# --- Plug-in configuration ---------------------------------------------------
BUNDLE_ID="com.example.yarixamp.library"
BUNDLE_NAME="Library Example"
ZIP_BASENAME="Library-Example"
VERSION="1.0"
TOOL="gen_library_example"
SOURCE="gen_library_example.swift"
TITLE="Library Example $VERSION [$TOOL]"
NETWORK="true"
MIN_MACOS="14.0"
# -----------------------------------------------------------------------------

DIR="$(cd "$(dirname "$0")" && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
BUILD_DIR="$DIR/build"
PLUGIN="$BUILD_DIR/$BUNDLE_NAME.macampplugin"
ZIP="$BUILD_DIR/$ZIP_BASENAME-$VERSION.zip"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-plugin-build.XXXXXX")"
SDK="$(xcrun --show-sdk-path)"
trap 'rm -rf "$WORK"' EXIT

xcrun swiftc -O -target "arm64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/$SOURCE" -o "$WORK/$TOOL-arm64"
xcrun swiftc -O -target "x86_64-apple-macos$MIN_MACOS" -sdk "$SDK" "$DIR/$SOURCE" -o "$WORK/$TOOL-x86_64"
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
    <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
    <key>CFBundleName</key><string>$BUNDLE_NAME</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>$TOOL</string>
    <key>MacAmpPluginKind</key><string>general</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>$TITLE</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><$NETWORK/>
    <key>MacAmpPluginRequires</key>
    <array><string>library.source</string><string>track.resolve</string></array>
    <key>MacAmpPluginSettings</key>
    <array>
        <dict>
            <key>key</key><string>music_url</string>
            <key>title</key><string>Music URL</string>
            <key>type</key><string>text</string>
            <key>default</key><string>http://127.0.0.1:8000/</string>
        </dict>
    </array>
</dict>
</plist>
EOF

codesign --force --deep --sign - "$PLUGIN"

if [ ! -x "$PLUGIN_CHECK" ]; then
    echo "Error: plugin-check not found at $PLUGIN_CHECK (set YARIXAMP_PLUGIN_CHECK or keep tools/ beside this folder)." >&2
    exit 1
fi
# Every check*.jsonl next to this script runs as a --script scenario (see SDK.md, "Custom --script format")
SCRIPTS=()
for script in "$DIR"/check*.jsonl; do [ -e "$script" ] && SCRIPTS+=(--script "$script"); done
"$PLUGIN_CHECK" "$PLUGIN" ${SCRIPTS[@]+"${SCRIPTS[@]}"}

rm -f "$ZIP"
(cd "$BUILD_DIR" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
