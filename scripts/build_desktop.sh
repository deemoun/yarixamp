#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -d /Applications/Xcode.app/Contents/Developer ]]; then
    export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
fi
export PATH="$PWD/build/tools/cmake/data/bin:$PATH"
app="build/YarixAmp Desktop.app"
resources="$app/Contents/Resources"
bin=yarixamp-desktop
dest="$app/Contents/MacOS/$bin"
mkdir -p "$resources" "$app/Contents/MacOS"
helper_archs=$(uname -m)
build=(cargo build --release --locked --target-dir target -p "$bin")
case "${1:-}" in
  --intel)
    helper_archs=x86_64
    "${build[@]}" --target x86_64-apple-darwin
    cp "target/x86_64-apple-darwin/release/$bin" "$dest"
    ;;
  --universal)
    helper_archs="arm64 x86_64"
    "${build[@]}"
    other=x86_64-apple-darwin
    if [[ "$(rustc -vV)" == *"host: x86_64-apple-darwin"* ]]; then other=aarch64-apple-darwin; fi
    "${build[@]}" --target "$other"
    lipo -create "target/release/$bin" "target/$other/release/$bin" -output "$dest"
    ;;
  "")
    "${build[@]}"
    cp "target/release/$bin" "$dest"
    ;;
  *) echo "Usage: $0 [--intel|--universal]" >&2; exit 2 ;;
esac
helper_tmp=$(mktemp -d)
trap 'rm -rf "$helper_tmp"' EXIT
SRCROOT="$PWD" TARGET_BUILD_DIR="$PWD" CONTENTS_FOLDER_PATH="$app/Contents" \
    TEMP_DIR="$helper_tmp" ARCHS="$helper_archs" MACOSX_DEPLOYMENT_TARGET=11.0 \
    bash scripts/build_plugin_hosts.sh
for helper in "$app"/Contents/Helpers/*PluginHost; do
    codesign --verify --strict "$helper"
done
# The desktop and its two helpers must launch independently of the Swift fallback.
links=$(otool -arch all -L "$dest" "$app"/Contents/Helpers/*PluginHost)
if grep -Eq '/libswift[^/]*\.dylib|/YarixAmp\.app/Contents/' <<<"$links"; then
    echo "Unexpected Swift dependency in the Rust desktop or a plug-in helper" >&2
    exit 1
fi
cp LICENSE YarixAmp/Resources/base-2.91.wsz "$resources/"
cp -R crates/desktop/licenses "$resources/"
icons=build/Desktop.iconset
mkdir -p "$icons"
for image in YarixAmp/Assets.xcassets/AppIcon.appiconset/*.png; do
    name="${image##*/}"
    cp "$image" "$icons/${name/@1x/}"
done
iconutil -c icns "$icons" -o "$resources/AppIcon.icns"
cp crates/desktop/Info.plist "$app/Contents/"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
