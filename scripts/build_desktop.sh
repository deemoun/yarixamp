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
build=(cargo build --release --locked --target-dir target -p "$bin")
case "${1:-}" in
  --intel)
    "${build[@]}" --target x86_64-apple-darwin
    cp "target/x86_64-apple-darwin/release/$bin" "$dest"
    ;;
  --universal)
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
cp LICENSE YarixAmp/Resources/base-2.91.wsz "$resources/"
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
