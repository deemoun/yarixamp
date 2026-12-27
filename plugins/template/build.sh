#!/bin/bash
# Builds, signs, validates, and zips a YarixAmp General Purpose plug-in.
# Works inside plugins/template/ or when copied outside the repository next to tools/ and contract.json.
set -euo pipefail

BUNDLE_NAME="My Plugin"
ZIP_BASENAME="My-Plugin"
MIN_MACOS="14.0"

DIR="$(cd "$(dirname "$0")" && pwd)"
source "$DIR/../tools/remap-paths" "$DIR"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
BUILD_DIR="$DIR/build"
PLUGIN="$BUILD_DIR/$BUNDLE_NAME.yarixplugin"
VERSION="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$DIR/manifest.json")"
[[ "$VERSION" =~ ^[a-zA-Z0-9._+-]+$ ]] || exit 1
ZIP="$BUILD_DIR/$ZIP_BASENAME-$VERSION.zip"

export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
for arch in aarch64 x86_64; do
    cargo build --release --locked --manifest-path "$DIR/Cargo.toml" --target-dir "$BUILD_DIR/target" --target "$arch-apple-darwin"
done
rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/bin/macos-arm64" "$PLUGIN/bin/macos-x64"
cp "$DIR/manifest.json" "$PLUGIN/"
for arch in aarch64 x86_64; do
    platform=macos-arm64
    if [ "$arch" = x86_64 ]; then platform=macos-x64; fi
    tool="$PLUGIN/bin/$platform/gen_myplugin"
    cp "$BUILD_DIR/target/$arch-apple-darwin/release/gen_myplugin" "$tool"
    strip -x "$tool"
    codesign --force --sign - "$tool"
done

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
