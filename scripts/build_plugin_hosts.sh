#!/bin/bash
set -euo pipefail

cd "$SRCROOT"
output="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Helpers"
mkdir -p "$output"
arch_flags=()
for arch in $ARCHS; do arch_flags+=(-arch "$arch"); done
for name in PluginHost NetworkPluginHost; do
    rights="$TEMP_DIR/$name.entitlements"
    cp PluginHost/PluginHost.entitlements "$rights"
    network=0
    if [[ "$name" == NetworkPluginHost ]]; then
        network=1
        for role in client server; do
            /usr/libexec/PlistBuddy -c "Add :com.apple.security.network.$role bool true" "$rights"
        done
    fi
    info="$TEMP_DIR/$name.plist"
    plutil -create xml1 "$info"
    plutil -insert CFBundleIdentifier -string "com.deemoun.YarixAmp.$name" "$info"
    plutil -insert CFBundleExecutable -string "$name" "$info"
    plutil -insert CFBundleVersion -string 1 "$info"
    xcrun clang "${arch_flags[@]}" -mmacosx-version-min="$MACOSX_DEPLOYMENT_TARGET" \
        -Wl,-sectcreate,__TEXT,__info_plist,"$info" -DNETWORK="$network" -framework Security -framework CoreFoundation PluginHost/main.c -o "$output/$name"
    codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" --identifier "com.deemoun.YarixAmp.$name" \
        --entitlements "$rights" "$output/$name"
done
