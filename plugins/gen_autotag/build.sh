#!/bin/bash
# Builds the General Purpose Auto-Tag plug-in: build/YarixAmp-Auto-Tag-1.0.zip.
set -euo pipefail

TOOL="gen_autotag"
DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-gen-autotag.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp Auto-Tag.yarixplugin"
ZIP="$ROOT/build/YarixAmp-Auto-Tag-$VERSION.zip"
trap 'rm -rf "$WORK"' EXIT

cargo test --locked --manifest-path "$ROOT/Cargo.toml" -p yarixamp-plugins --bin gen_autotag
"$DIR/../tools/build-rust" "$TOOL" "$WORK/$TOOL"

rm -rf "$PLUGIN"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/$TOOL"
cp "$DIR/manifest.json" "$PLUGIN/"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl"

rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
