#!/bin/bash
# Builds the General Purpose Radio Recorder: build/YarixAmp-Radio-Recorder-1.2.zip.
set -euo pipefail

MIN_MACOS="14.0"
TOOL="gen_record"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-record.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Radio Recorder.yarixplugin"
trap 'rm -rf "$WORK"' EXIT

export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"
rm -rf "$PLUGIN"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
# Its own window (window.skin): drawn in FigCraft, exported by skin/build_skin_in_figcraft.py
mkdir -p "$PLUGIN/resources"
cp "$DIR/skin/skin.json" "$DIR/skin/skin.png" "$DIR/skin/skin@2x.png" "$DIR/skin/skin@4x.png" "$PLUGIN/resources/"
cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --script "$DIR/check-skin.jsonl"

ZIP="$ROOT/build/YarixAmp-Radio-Recorder-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
