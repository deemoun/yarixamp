#!/bin/bash
# Builds the General Purpose Lyrics plug-in: build/YarixAmp-Lyrics-1.1.zip.
set -euo pipefail

TOOL="gen_lyrics"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-lyrics.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Lyrics.yarixplugin"
ZIP="$ROOT/build/YarixAmp-Lyrics-$VERSION.zip"
FIXTURES="$DIR/fixtures"
trap 'rm -rf "$WORK"' EXIT

"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"

rm -rf "$PLUGIN"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" \
    --script "$DIR/check.jsonl" \
    --fixtures "$FIXTURES"

rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
