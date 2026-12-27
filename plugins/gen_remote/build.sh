#!/bin/bash
# Builds the General Purpose Remote plug-in: build/YarixAmp-Remote-1.2.zip.
set -euo pipefail

TOOL="gen_remote"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-remote.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Remote.yarixplugin"
trap 'rm -rf "$WORK"' EXIT

"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"
rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/resources"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
cp "$DIR/remote.html" "$PLUGIN/resources/remote.html"
cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --script "$DIR/check-newcode.jsonl"

ZIP="$ROOT/build/YarixAmp-Remote-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
