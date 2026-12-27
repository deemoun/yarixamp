#!/bin/bash
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
OUT="$DIR/../../build"
PLUGIN="$OUT/plugins/YarixAmp Jellyfin.yarixplugin"
ZIP="$OUT/YarixAmp-Jellyfin-$VERSION.zip"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-jellyfin.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
cargo test --locked --manifest-path "$DIR/../../Cargo.toml" -p yarixamp-plugins --bin gen_jellyfin
"$DIR/../tools/build-rust" gen_jellyfin "$WORK/gen_jellyfin"
rm -rf "$PLUGIN" "$ZIP"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/gen_jellyfin"
cp "$DIR/manifest.json" "$PLUGIN/"
"$CHECK" "$PLUGIN" --script "$DIR/check.jsonl"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
