#!/bin/bash
# Builds, signs, validates, and zips a YarixAmp General Purpose plug-in.
# Works inside plugins/template/ or when copied outside the repository next to tools/ and contract.json.
set -euo pipefail

# --- Plug-in configuration ---------------------------------------------------
BUNDLE_ID="com.example.yarixamp.my-plugin"
BUNDLE_NAME="My Plugin"
ZIP_BASENAME="My-Plugin"
VERSION="1.0"
TOOL="gen_myplugin"
TITLE="My Plugin $VERSION [$TOOL]"
NETWORK="false"
MIN_MACOS="14.0"
# -----------------------------------------------------------------------------

DIR="$(cd "$(dirname "$0")" && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
BUILD_DIR="$DIR/build"
PLUGIN="$BUILD_DIR/$BUNDLE_NAME.macampplugin"
ZIP="$BUILD_DIR/$ZIP_BASENAME-$VERSION.zip"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-plugin-build.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
for arch in aarch64 x86_64; do
    cargo build --release --locked --manifest-path "$DIR/Cargo.toml" --target-dir "$BUILD_DIR/target" --target "$arch-apple-darwin"
done
lipo -create "$BUILD_DIR/target"/{aarch64,x86_64}-apple-darwin/release/gen_myplugin -output "$WORK/$TOOL"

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
    <key>MacAmpPluginSettings</key>
    <array>
        <dict>
            <key>key</key><string>greeting</string>
            <key>title</key><string>Greeting</string>
            <key>type</key><string>text</string>
            <key>default</key><string>Now playing</string>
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
