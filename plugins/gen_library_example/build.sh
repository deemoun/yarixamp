#!/bin/bash
# Builds, signs, validates, and zips the Library Example plug-in (library.source + track.resolve).
# Works inside plugins/gen_library_example/.
set -euo pipefail

# --- Plug-in configuration ---------------------------------------------------
BUNDLE_NAME="Library Example"
ZIP_BASENAME="Library-Example"
TOOL="gen_library_example"

# -----------------------------------------------------------------------------

DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
BUILD_DIR="$DIR/build"
PLUGIN="$BUILD_DIR/$BUNDLE_NAME.yarixplugin"
ZIP="$BUILD_DIR/$ZIP_BASENAME-$VERSION.zip"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-plugin-build.XXXXXX")"

trap 'rm -rf "$WORK"' EXIT

"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"

rm -rf "$PLUGIN"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"

cp "$DIR/manifest.json" "$PLUGIN/"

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
