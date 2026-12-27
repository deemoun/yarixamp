#!/bin/bash
# Builds the DSP/Effect Enhancer: build/YarixAmp-Enhancer-1.1.zip.
set -euo pipefail

TOOL="dsp_enhancer"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-dsp-enhancer.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Enhancer.yarixplugin"
trap 'rm -rf "$WORK"' EXIT

"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"
"$WORK/$TOOL" --selftest # a ring as YarixAmp makes it, one pass

rm -rf "$PLUGIN"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
# Its own window (window.skin): drawn in FigCraft, exported by skin/build_skin_in_figcraft.py
mkdir -p "$PLUGIN/resources"
cp "$DIR/skin/skin.json" "$DIR/skin/skin.png" "$DIR/skin/skin@2x.png" "$DIR/skin/skin@4x.png" "$PLUGIN/resources/"
cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --fixtures "$ROOT/scripts/fixtures"

ZIP="$ROOT/build/YarixAmp-Enhancer-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
