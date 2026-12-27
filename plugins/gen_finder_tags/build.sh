#!/bin/bash
# Builds the General Purpose Finder Tags plug-in: build/YarixAmp-Finder-Tags-1.0.zip.
set -euo pipefail

MIN_MACOS="14.0"
TOOL="gen_finder_tags"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-finder-tags.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Finder Tags.yarixplugin"
ZIP="$ROOT/build/YarixAmp-Finder-Tags-$VERSION.zip"
trap 'rm -rf "$WORK"' EXIT

export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"
rm -rf "$PLUGIN"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl"

rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
