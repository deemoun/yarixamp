#!/usr/bin/env bash
# Rehearse Swift removal without changing the checkout or the installed app.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$PWD/build/tools/cmake/data/bin:$PATH"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
clang -fobjc-arc -framework AppKit -framework MediaPlayer -framework CoreAudio -framework Carbon \
    scripts/tests/MacIntegration.m -o "$work/integration"
"$work/integration"
mkdir -p "$work/YarixAmp" "$work/build/projectm" "$work/scripts"
rsync -a --exclude='*.swift' --exclude='*.xcodeproj' --exclude=target --exclude=build \
    Cargo.toml Cargo.lock LICENSE crates plugins PluginHost "$work/"
rsync -a YarixAmp/{Assets.xcassets,Resources,Vendor} "$work/YarixAmp/"
cp scripts/build_{desktop,avs,goom,projectm,plugin_hosts}.sh "$work/scripts/"
cp build/projectm/libprojectM-*.tar.gz "$work/build/projectm/"
cd "$work"
test -z "$(find . \( -name '*.swift' -o -name '*.xcodeproj' \) -print -quit)"
CARGO_NET_OFFLINE=true bash scripts/build_desktop.sh
ditto -c -k --keepParent "build/YarixAmp Desktop.app" desktop.zip
ditto -x -k desktop.zip verified
app="verified/YarixAmp Desktop.app"
codesign --verify --deep --strict "$app"
"$app/Contents/MacOS/yarixamp-desktop" --smoke-test
