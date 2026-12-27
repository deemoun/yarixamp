#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -d /Applications/Xcode.app/Contents/Developer ]]; then
    export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
fi
export PATH="$PWD/build/tools/cmake/data/bin:$PATH"
MACOSX_DEPLOYMENT_TARGET=$(plutil -extract LSMinimumSystemVersion raw crates/desktop/Info.plist)
export MACOSX_DEPLOYMENT_TARGET
app="${YARIXAMP_STAGE:-build}/YarixAmp.app"
resources="$app/Contents/Resources"
bin=yarixamp-desktop
dest="$app/Contents/MacOS/YarixAmp"
mkdir -p "$resources" "$app/Contents/MacOS"
# Incremental builds may still contain the old bundled skin.
rm -f "$resources/base-2.91.wsz"
helper_archs=$(uname -m)
build=(cargo build --release --locked --target-dir target -p "$bin")
if [[ "${YARIXAMP_WASM_PLUGINS:-0}" == 1 ]]; then build+=(--features wasm-plugins); fi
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
# Strip only the staged binary. Keep the Cargo build for diagnostics.
strip -x "$dest"
if [[ "${YARIXAMP_CACHED_ENGINES:-}" != true ]]; then
    for engine in avs goom projectm; do
        ARCHS="$helper_archs" "scripts/build_$engine.sh"
    done
fi
frameworks="$app/Contents/Frameworks"
mkdir -p "$frameworks"
for lib in build/avs/libavs.dylib build/goom/libgoom.dylib build/projectm/install/lib/libprojectM-4.4.dylib; do
    for arch in $helper_archs; do lipo "$lib" -verify_arch "$arch"; done
    cp -L "$lib" "$frameworks/"
    codesign --force --sign - "$frameworks/${lib##*/}"
done
rsync -a --delete resources/AVS/ "$resources/AVS/"
cp build/avs/AVS-LICENSES.txt build/goom/{GOOM-LICENSE.txt,GOOM-source.zip} \
    build/projectm/{projectM-LGPL-2.1.txt,projectM-source.tar.gz} "$resources/"
helper_tmp=$(mktemp -d)
trap 'rm -rf "$helper_tmp"' EXIT
SRCROOT="$PWD" TARGET_BUILD_DIR="$PWD" CONTENTS_FOLDER_PATH="$app/Contents" \
    TEMP_DIR="$helper_tmp" ARCHS="$helper_archs" \
    bash scripts/build_plugin_hosts.sh
for helper in "$app"/Contents/Helpers/*PluginHost; do
    codesign --verify --strict "$helper"
done
# Check every shipped architecture, including the visualizer libraries.
links=$(otool -arch all -L "$dest" "$app"/Contents/Helpers/*PluginHost "$frameworks"/*.dylib)
if grep -Eq '/libswift[^/]*\.dylib|^[[:space:]]+.*/YarixAmp\.app/Contents/' <<<"$links"; then
    echo "Unexpected Swift or legacy app dependency in the desktop bundle" >&2
    exit 1
fi
cp LICENSE assets/macos/YarixMenu.png "$resources/"
cp -R crates/desktop/licenses "$resources/"
icons=build/Desktop.iconset
mkdir -p "$icons"
for image in assets/macos/AppIcon.appiconset/*.png; do
    name="${image##*/}"
    cp "$image" "$icons/${name/@1x/}"
done
iconutil -c icns "$icons" -o "$resources/AppIcon.icns"
docs=resources/DocumentIcons
cp "$docs/Choices/yarix-icon-203.icns" "$resources/WinampSkin.icns"
cp "$docs/Choices/yarix-icon-204.icns" "$resources/WinampSkinHD.icns"
# Keep local choices across run.sh builds only when they match a shipped icon.
for name in WinampAudioFile.icns WinampPlaylist.icns; do
    source_icon="$docs/Choices/yarix-icon-201.icns"
    if [[ "$name" == WinampPlaylist.icns ]]; then source_icon="$docs/Choices/yarix-icon-202.icns"; fi
    for choice in "$docs"/Choices/*.icns; do
        if cmp -s "$resources/$name" "$choice" ||
           cmp -s "$resources/$name" "$resources/DocumentIconChoices/${choice##*/}"; then
            source_icon="$choice"
            break
        fi
    done
    cp "$source_icon" "$resources/$name"
done
rsync -a --delete "$docs/Choices/" "$resources/DocumentIconChoices/"
# Derive Finder metadata from the same package Cargo compiled for About.
pkg=$(cargo pkgid --locked -p "$bin")
version=${pkg##*[@#]}
plist="$app/Contents/Info.plist"
cp crates/desktop/Info.plist "$plist"
plutil -insert CFBundleShortVersionString -string "${version%%-*}" "$plist"
plutil -insert CFBundleVersion -string "${version%%-*}" "$plist"
plutil -insert YarixAmpVersion -string "$version" "$plist"
plutil -lint "$plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
# Let macOS notice resource changes in an existing app bundle.
touch "$app"
