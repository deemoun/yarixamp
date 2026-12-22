#!/bin/bash
# Builds the DSP/Effect SHOUTcast Source: build/YarixAmp-SHOUTcast-Source-1.0.zip.
# LAME (MP3 encoder, LGPL) is downloaded once, checked and linked in statically, as in the FFmpeg plug-in.
set -euo pipefail

VERSION="1.0"
MIN_MACOS="14.0"
TOOL="dsp_sc"
LAME_VERSION="3.100"
LAME_SHA256="ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e"   # same as scripts/build_ffmpeg_plugin.sh
DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$DIR/../.." && pwd)"
PLUGIN_CHECK="${YARIXAMP_PLUGIN_CHECK:-$DIR/../tools/plugin-check}"
CACHE="$ROOT/build/shoutcast-plugin"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/yarixamp-dsp-sc.XXXXXX")"
PLUGIN="$ROOT/build/plugins/YarixAmp SHOUTcast Source.macampplugin"
SDK="$(xcrun --show-sdk-path)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$CACHE"
TARBALL="$CACHE/lame-$LAME_VERSION.tar.gz"
[ -f "$TARBALL" ] || curl -fsSL -o "$TARBALL" "https://downloads.sourceforge.net/project/lame/lame/$LAME_VERSION/lame-$LAME_VERSION.tar.gz"
echo "$LAME_SHA256  $TARBALL" | shasum -a 256 -c - >/dev/null || { echo "Checksum mismatch: $TARBALL"; exit 1; }
[ -d "$CACHE/lame-$LAME_VERSION" ] || { mkdir -p "$CACHE/lame-$LAME_VERSION" && tar -xf "$TARBALL" -C "$CACHE/lame-$LAME_VERSION" --strip-components 1; }

for pair in arm64:aarch64-apple-darwin x86_64:x86_64-apple-darwin; do
    arch="${pair%%:*}" host="${pair#*:}" prefix="$CACHE/lame-$arch"
    if [ ! -f "$prefix/lib/libmp3lame.a" ]; then
        rm -rf "$CACHE/build-$arch" && mkdir -p "$CACHE/build-$arch" && cd "$CACHE/build-$arch"
        "$CACHE/lame-$LAME_VERSION/configure" --host="$host" --prefix="$prefix" --disable-shared --enable-static \
            --disable-frontend --disable-decoder --disable-gtktest \
            CC="clang -arch $arch" CFLAGS="-O2 -mmacosx-version-min=$MIN_MACOS" LDFLAGS="-mmacosx-version-min=$MIN_MACOS" > configure.log
        make -j"$(sysctl -n hw.ncpu)" > make.log 2>&1 && make install >> make.log 2>&1
    fi
    xcrun swiftc -O -target "$arch-apple-macos$MIN_MACOS" -sdk "$SDK" -import-objc-header "$DIR/lame_bridge.h" \
        -Xcc -I"$prefix/include" -L"$prefix/lib" -lmp3lame "$DIR/$TOOL.swift" -o "$WORK/$TOOL-$arch"
done
lipo -create "$WORK/$TOOL-arm64" "$WORK/$TOOL-x86_64" -output "$WORK/$TOOL"
"$WORK/$TOOL" --selftest
python3 -I "$DIR/fake_server_test.py" "$WORK/$TOOL"

rm -rf "$PLUGIN"
mkdir -p "$PLUGIN/Contents/MacOS" "$PLUGIN/Contents/Resources"
cp "$WORK/$TOOL" "$PLUGIN/Contents/MacOS/$TOOL"
strip -x "$PLUGIN/Contents/MacOS/$TOOL"
cp "$CACHE/lame-$LAME_VERSION/COPYING" "$PLUGIN/Contents/Resources/LICENSE.LAME.txt"
cat > "$PLUGIN/Contents/Resources/SOURCE.txt" <<EOF
YarixAmp SHOUTcast Source $VERSION: https://github.com/deemoun/yarixamp/tree/main/plugins/dsp_sc
With LAME $LAME_VERSION (MP3 encoder, LGPL, https://lame.sourceforge.io), unchanged, linked statically.
To relink with another LAME, build it and run plugins/dsp_sc/build.sh.
EOF
cat > "$PLUGIN/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>com.yarixamp.plugin.shoutcast</string>
    <key>CFBundleName</key><string>YarixAmp SHOUTcast Source</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>MacAmpPluginKind</key><string>dsp</string>
    <key>MacAmpPluginTool</key><string>$TOOL</string>
    <key>MacAmpPluginTitle</key><string>YarixAmp SHOUTcast Source $VERSION [dsp_sc]</string>
    <key>MacAmpPluginAPI</key><integer>1</integer>
    <key>MacAmpPluginNetwork</key><true/>
    <key>MacAmpPluginRequires</key>
    <array><string>audio.process</string><string>settings.qr</string><string>settings.secret</string></array>
    <key>MacAmpPluginSettings</key>
    <array>
        <dict><key>key</key><string>status</string><key>title</key><string>Status</string><key>type</key><string>qr</string><key>default</key><string></string></dict>
        <dict><key>key</key><string>server</string><key>title</key><string>Server</string><key>type</key><string>choice</string><key>default</key><string>Icecast 2</string>
            <key>choices</key><array><string>Icecast 2</string><string>SHOUTcast 1</string></array></dict>
        <dict><key>key</key><string>address</string><key>title</key><string>Address</string><key>type</key><string>text</string><key>default</key><string></string></dict>
        <dict><key>key</key><string>port</string><key>title</key><string>Port</string><key>type</key><string>number</string><key>min</key><integer>1</integer><key>max</key><integer>65534</integer><key>default</key><integer>8000</integer></dict>
        <dict><key>key</key><string>mount</string><key>title</key><string>Mount (Icecast)</string><key>type</key><string>text</string><key>default</key><string>/stream</string></dict>
        <dict><key>key</key><string>user</string><key>title</key><string>User (Icecast)</string><key>type</key><string>text</string><key>default</key><string>source</string></dict>
        <dict><key>key</key><string>password</string><key>title</key><string>Password</string><key>type</key><string>secret</string><key>default</key><string></string></dict>
        <dict><key>key</key><string>name</string><key>title</key><string>Stream name</string><key>type</key><string>text</string><key>default</key><string>YarixAmp</string></dict>
        <dict><key>key</key><string>bitrate</string><key>title</key><string>Bit rate</string><key>type</key><string>choice</string><key>default</key><string>128 kbps</string>
            <key>choices</key><array><string>64 kbps</string><string>96 kbps</string><string>128 kbps</string><string>192 kbps</string><string>256 kbps</string><string>320 kbps</string></array></dict>
        <dict><key>key</key><string>public</string><key>title</key><string>List in the server's directory</string><key>type</key><string>checkbox</string><key>default</key><false/></dict>
    </array>
</dict>
</plist>
EOF
codesign --force --deep --sign - "$PLUGIN"

"$PLUGIN_CHECK" "$PLUGIN" --script "$DIR/check.jsonl"

ZIP="$ROOT/build/YarixAmp-SHOUTcast-Source-$VERSION.zip"
rm -f "$ZIP"
(cd "$(dirname "$PLUGIN")" && ditto -c -k --norsrc --noextattr --noacl --keepParent "$(basename "$PLUGIN")" "$ZIP")
du -sh "$PLUGIN" "$ZIP"
echo "Built: $ZIP"
