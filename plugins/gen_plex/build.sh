#!/bin/bash
# Builds and checks YarixAmp Plex: build/plugins/YarixAmp Plex.yarixplugin and build/YarixAmp-Plex-<version>.zip
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(plutil -extract version raw "$DIR/manifest.json")"
CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
OUT="$DIR/../../build"
PLUGIN="$OUT/plugins/YarixAmp Plex.yarixplugin"
ZIP="$OUT/YarixAmp-Plex-$VERSION.zip"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-plex.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
cargo test --locked --manifest-path "$DIR/../../Cargo.toml" -p yarixamp-plugins --bin gen_plex
"$DIR/../tools/build-rust" gen_plex "$WORK/gen_plex"
rm -rf "$PLUGIN" "$ZIP"
"$DIR/../tools/stage-macos" "$PLUGIN" "$WORK/gen_plex"
cp "$DIR/manifest.json" "$PLUGIN/"
# Signed out, also on a Mac that is signed in
"$CHECK" "$PLUGIN" --script "$DIR/check.jsonl" --env YARIXAMP_PLEX_KEYCHAIN=com.yarixamp.plugin.plex.check
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
