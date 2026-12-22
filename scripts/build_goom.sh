#!/bin/bash
set -euo pipefail
ARCHS="${ARCHS:-$(uname -m)}"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE="$ROOT/YarixAmp/Vendor/GOOM"
WORK="$ROOT/build/goom"
LIBRARY="$WORK/libgoom.dylib"
LICENSE="$WORK/GOOM-LICENSE.txt"
ARCHIVE="$WORK/GOOM-source.zip"

mkdir -p "$WORK"
if [ "${1:-}" != --locked ]; then
    exec /usr/bin/lockf -k "$WORK/build.lock" /bin/bash "$0" --locked
fi
if [ "$LIBRARY" -nt "$0" ] && [ "$(lipo -archs "$LIBRARY")" = "$ARCHS" ] && [ "$LICENSE" -nt "$0" ] && [ "$ARCHIVE" -nt "$0" ] \
    && [ -z "$(find "$SOURCE" -type f -newer "$LIBRARY" -print -quit)" ]; then
    exit 0
fi

STAGING="$(mktemp -d "$WORK/.build.XXXXXX")"
trap 'rm -rf "$STAGING"' EXIT
(
    cd "$SOURCE"
    flags=()
    for arch in $ARCHS; do flags+=(-arch "$arch"); done
    xcrun clang -std=gnu11 -O2 -fwrapv -fvisibility=hidden \
        -Wno-pointer-sign -Wno-absolute-value -Wno-deprecated-non-prototype -Wno-comment \
        "${flags[@]}" -mmacosx-version-min=14.0 \
        -dynamiclib -install_name @rpath/libgoom.dylib -current_version 1.99.4 \
        MacAmpGoom.c core/{filters,gfontlib,goom_core,graphic,ifs,ifs_display,lines,readme,surf3d,surface,tentacle3d}.c \
        -o "$STAGING/libgoom.dylib"
)
# One arch per call: Xcode 27's lipo rejects -verify_arch with two
for arch in $ARCHS; do lipo "$STAGING/libgoom.dylib" -verify_arch "$arch"; done
(
    cd "$ROOT"
    zip -qr "$STAGING/GOOM-source.zip" YarixAmp/Vendor/GOOM scripts/build_goom.sh
)
cp "$SOURCE/GOOM-LICENSE.txt" "$STAGING/GOOM-LICENSE.txt"
mv -f "$STAGING/GOOM-LICENSE.txt" "$LICENSE"
mv -f "$STAGING/GOOM-source.zip" "$ARCHIVE"
mv -f "$STAGING/libgoom.dylib" "$LIBRARY"
echo "Built GOOM 1.99.4 for $ARCHS and packaged its corresponding source."
