#!/bin/bash
# Builds the General Purpose Sleep Timer example: build/YarixAmp-Sleep-Timer-1.3.zip.
set -euo pipefail

TOOL="gen_sleep"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-sleep.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Sleep Timer.yarixplugin"
trap 'rm -rf "$WORK"' EXIT

"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"

rm -rf "$PLUGIN"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
# Its own window (window.skin): drawn in FigCraft, exported by skin/build_skin_in_figcraft.py
mkdir -p "$PLUGIN/resources"
cp "$DIR/skin/skin.json" "$DIR/skin/skin.png" "$DIR/skin/skin@2x.png" "$DIR/skin/skin@4x.png" "$PLUGIN/resources/"
cp "$DIR/manifest.json" "$PLUGIN/"

GEN_SLEEP_SECONDS_PER_MINUTE=1 "$PLUGIN_CHECK" "$PLUGIN" \
    --script "$DIR/check-timer.jsonl" \
    --script "$DIR/check-end.jsonl" \
    --script "$DIR/check-skin.jsonl"

ZIP="$ROOT/build/YarixAmp-Sleep-Timer-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
