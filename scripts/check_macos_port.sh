#!/usr/bin/env bash
# Verify a standalone desktop build without changing the checkout or the installed app.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$PWD/build/tools/cmake/data/bin:$PATH"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# Check the source tree before staging a subset for the standalone build.
legacy=$(find . \( -name .git -o -name target -o -name build -o -name DerivedData \) -prune -o \
    \( -iname '*.swift' -o -iname '*.xcodeproj' -o -iname '*.xcworkspace' \) -print -quit)
if [[ -n "$legacy" ]]; then
    echo "Unexpected legacy source or project: $legacy" >&2
    exit 1
fi
clang -fobjc-arc -framework AppKit -framework MediaPlayer -framework CoreAudio -framework Carbon -framework UserNotifications -framework CoreImage -framework ImageIO -framework Security \
    scripts/tests/MacIntegration.m -o "$work/integration"
"$work/integration"
mkdir -p "$work/assets" "$work/build/projectm" "$work/scripts"
rsync -a --exclude=target --exclude=build \
    Cargo.toml Cargo.lock LICENSE crates plugins PluginHost "$work/"
rsync -a resources vendor "$work/"
rsync -a assets/macos "$work/assets/"
cp scripts/build_{desktop,avs,goom,projectm,plugin_hosts}.sh "$work/scripts/"
cp build/projectm/libprojectM-*.tar.gz "$work/build/projectm/"
cd "$work"
test -z "$(find . \( -name '*.swift' -o -name '*.xcodeproj' \) -print -quit)"
CARGO_NET_OFFLINE=true bash scripts/build_desktop.sh
ditto -c -k --keepParent "build/YarixAmp Desktop.app" desktop.zip
ditto -x -k desktop.zip verified
app="verified/YarixAmp Desktop.app"
codesign --verify --deep --strict "$app"
test "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = com.deemoun.YarixAmp.desktop
test "$(nm -gU "$app/Contents/MacOS/yarixamp-desktop" | awk '/ _yarixamp_/ {print $NF}')" = _yarixamp_video_tiles
for binary in "$app"/Contents/{MacOS,Helpers,Frameworks}/*; do
    links=$(otool -arch all -L "$binary")
    if grep '/libswift' <<<"$links"; then exit 1; fi
done
"$app/Contents/MacOS/yarixamp-desktop" --smoke-test
