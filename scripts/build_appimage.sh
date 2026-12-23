#!/usr/bin/env bash
# Run on native Linux after building the release desktop executable.
set -euo pipefail
cd "$(dirname "$0")/.."
ARCH=$(uname -m)
export ARCH
case "$ARCH" in
  x86_64)
    tool_hash=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    runtime_hash=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64)
    tool_hash=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    runtime_hash=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  *) echo "Unsupported AppImage architecture: $ARCH" >&2; exit 1 ;;
esac
VERSION=$(python3 scripts/release_version.py)
export VERSION
binary=target/release/yarixamp-desktop
test "$("$binary" --version)" = "YarixAmp Desktop $VERSION"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fetch() {
  curl --fail --silent --show-error --location --proto '=https' --retry 3 \
    "https://github.com/AppImage/$1" -o "$work/$2"
  printf '%s  %s\n' "$3" "$work/$2" | sha256sum -c -
}
fetch "appimagetool/releases/download/1.9.1/appimagetool-$ARCH.AppImage" tool "$tool_hash"
fetch "type2-runtime/releases/download/20251108/runtime-$ARCH" runtime "$runtime_hash"
chmod +x "$work/tool"
dir="$work/YarixAmp.AppDir"
install -Dm755 "$binary" "$dir/usr/bin/yarixamp-desktop"
install -Dm644 LICENSE "$dir/usr/share/doc/yarixamp/LICENSE"
install -Dm644 assets/macos/AppIcon.appiconset/icon_256x256@1x.png "$dir/yarixamp.png"
ln -s usr/bin/yarixamp-desktop "$dir/AppRun"
cat > "$dir/yarixamp.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=YarixAmp
Exec=yarixamp-desktop %F
Icon=yarixamp
Categories=AudioVideo;Audio;Player;
Terminal=false
DESKTOP
mkdir -p build
image="$PWD/build/YarixAmp-Desktop-$VERSION-Linux-$ARCH.AppImage"
# GitHub-hosted runners do not need FUSE for either packaging or verification.
"$work/tool" --appimage-extract-and-run --no-appstream --runtime-file "$work/runtime" "$dir" "$image"
chmod +x "$image"
cp LICENSE "$work/LICENSE"
cd "$work"
"$image" --appimage-extract >/dev/null
cmp LICENSE squashfs-root/usr/share/doc/yarixamp/LICENSE
test "$("$image" --appimage-extract-and-run --version)" = "YarixAmp Desktop $VERSION"
"$image" --appimage-extract-and-run --smoke-test
