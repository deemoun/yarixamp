#!/bin/bash
# Builds the General Purpose Listening Stats plug-in: build/YarixAmp-Listening-Stats-1.0.zip.
set -euo pipefail

TOOL="gen_stats"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-stats.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Listening Stats.yarixplugin"
ZIP="$ROOT/build/YarixAmp-Listening-Stats-$VERSION.zip"
trap 'rm -rf "$WORK"' EXIT

cargo test --locked --manifest-path "$ROOT/Cargo.toml" -p yarixamp-plugins --bin gen_stats
"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/resources"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
# Its own window (window.skin): drawn in FigCraft, exported by skin/build_skin_in_figcraft.py
cp "$DIR/skin/skin.json" "$DIR/skin/skin.png" "$DIR/skin/skin@2x.png" "$DIR/skin/skin@4x.png" "$PLUGIN/resources/"
cp "$DIR/manifest.json" "$PLUGIN/"

# Not the user's history: each session of the check keeps one in memory
"$PLUGIN_CHECK" "$PLUGIN" --env "YARIXAMP_STATS_DB=:memory:" --script "$DIR/check.jsonl"

rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
