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
test "$("$binary" --version)" = "YarixAmp $VERSION"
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
install -Dm755 "$binary" "$dir/usr/bin/YarixAmp"
fonts=(/usr/share/fonts/truetype/dejavu/DejaVu{Sans,Sans-Bold,SansMono,Serif}.ttf)
notice=/usr/share/doc/fonts-dejavu-core/copyright
install -m644 "${fonts[@]}" "$dir/usr/bin/"
install -Dm644 "$notice" "$dir/usr/share/doc/yarixamp/DejaVuSans-LICENSE"
install -Dm644 build/Rust-notices.txt "$dir/usr/share/doc/yarixamp/Rust-notices.txt"
install -Dm644 LICENSE "$dir/usr/share/doc/yarixamp/LICENSE"
icons="$PWD/assets/macos/AppIcon.appiconset"
sizes=(16 32 128 256 512)
for size in "${sizes[@]}"; do
    apps="$dir/usr/share/icons/hicolor/${size}x${size}/apps"
    mkdir -p "$apps"
    cp "$icons/icon_${size}x${size}@1x.png" "$apps/yarixamp.png"
done
cp "$icons/icon_256x256@1x.png" "$dir/yarixamp.png"
cp "$dir/yarixamp.png" "$dir/.DirIcon"
mkdir -p "$dir/usr/share/applications"
cp assets/linux/yarixamp.desktop "$dir/usr/share/applications/yarixamp.desktop"
ln -s usr/share/applications/yarixamp.desktop "$dir/yarixamp.desktop"
ln -s usr/bin/YarixAmp "$dir/AppRun"
desktop-file-validate "$dir/yarixamp.desktop"
mkdir -p build
image="$PWD/build/YarixAmp-$VERSION-Linux-$ARCH.AppImage"
# Always verify extraction, even on runners without FUSE.
"$work/tool" --appimage-extract-and-run --no-appstream --runtime-file "$work/runtime" "$dir" "$image"
chmod +x "$image"
cp LICENSE build/Rust-notices.txt "$work/"
cd "$work"
"$image" --appimage-extract >/dev/null
desktop-file-validate squashfs-root/yarixamp.desktop
for entry in squashfs-root/{,usr/share/applications/}yarixamp.desktop; do
    grep -Fxq 'Icon=yarixamp' "$entry"
    grep -Fxq 'StartupWMClass=yarixamp' "$entry"
done
for icon in squashfs-root/{.DirIcon,yarixamp.png}; do
    cmp "$icons/icon_256x256@1x.png" "$icon"
done
for size in "${sizes[@]}"; do
    cmp "$icons/icon_${size}x${size}@1x.png" \
        "squashfs-root/usr/share/icons/hicolor/${size}x${size}/apps/yarixamp.png"
done
grep '^MimeType=' "$dir/yarixamp.desktop" | cmp - <(grep '^MimeType=' squashfs-root/yarixamp.desktop)
for font in "${fonts[@]}"; do
    cmp "$font" "squashfs-root/usr/bin/${font##*/}"
done
cmp "$notice" squashfs-root/usr/share/doc/yarixamp/DejaVuSans-LICENSE
cmp Rust-notices.txt squashfs-root/usr/share/doc/yarixamp/Rust-notices.txt
cmp LICENSE squashfs-root/usr/share/doc/yarixamp/LICENSE
test "$("$image" --appimage-extract-and-run --version)" = "YarixAmp $VERSION"
if [[ -c /dev/fuse && -r /dev/fuse && -w /dev/fuse ]]; then
    echo "Checking normal AppImage launch with FUSE on $ARCH"
    unset APPIMAGE_EXTRACT_AND_RUN
    test "$(timeout 30 "$image" --version)" = "YarixAmp $VERSION"
    timeout 60 "$image" --smoke-test
else
    echo "::notice::Normal AppImage launch skipped on $ARCH because /dev/fuse is unavailable"
fi
for movie in open-dual.mov sync-open.mkv sync-open.avi; do
    YARIXAMP_TEST_MOVIE="$OLDPWD/scripts/fixtures/$movie" timeout 60 "$image" --appimage-extract-and-run --smoke-test
done
