#!/bin/bash
# ==============================================================================
# YarixAmp Build & Run Script
# ==============================================================================
# Usage:
#   ./build.sh              # Fast Debug build (default)
#   ./build.sh run          # Build Debug and launch YarixAmp.app
#   ./build.sh release      # Build Release configuration
#   ./build.sh run-release  # Build Release and launch YarixAmp.app
#   ./build.sh clean        # Clean build artifacts (DerivedData & build)
#   ./build.sh dmg          # Build Release and generate DMG installer
#   ./build.sh help         # Show help and available options
# ==============================================================================

set -euo pipefail

APP_NAME="YarixAmp"
SCHEME="YarixAmp"

BUILD_DIR="build"
DERIVED_DATA="DerivedData"
DEBUG_APP="$DERIVED_DATA/Build/Products/Debug/$APP_NAME.app"
RELEASE_APP="$DERIVED_DATA/Build/Products/Release/$APP_NAME.app"
# No version in the name: the site links releases/latest/download/YarixAmp.dmg (the version is inside the app)
DMG_PATH="$BUILD_DIR/$APP_NAME.dmg"
# DMG window (Finder points, from the top left): the app on the left, an arrow, the Applications link on the right
DMG_WINDOW_LEFT=200
DMG_WINDOW_TOP=120
DMG_WINDOW_WIDTH=600
DMG_WINDOW_HEIGHT=380
# Finder's bounds include the title bar; without it the background would not fit and the window would scroll
DMG_TITLE_BAR_HEIGHT=28
DMG_ICON_SIZE=128
DMG_ICON_Y=150
DMG_APP_X=150
DMG_APPLICATIONS_X=450
DMG_HINT_Y=290
DMG_HINT="Drag $APP_NAME to Applications"
DMG_BACKGROUND=".background/background.tiff"
# How long to wait for Finder to write the window layout into .DS_Store
DMG_DS_STORE_TIMEOUT=20

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
BOLD='\033[1m'
NC='\033[0m'

log_info()  { echo -e "${CYAN}ℹ️  $1${NC}"; }
log_step()  { echo -e "${YELLOW}⚡ $1...${NC}"; }
log_ok()    { echo -e "${GREEN}✅ $1${NC}"; }
log_err()   { echo -e "${RED}❌ $1${NC}" >&2; }

print_banner() {
    echo -e "${BLUE}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
    echo -e "${BOLD}${CYAN}   YarixAmp macOS — Build Tool${NC}"
    echo -e "${BLUE}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
}

clean_artifacts() {
    log_step "Cleaning build artifacts"
    rm -rf "$DERIVED_DATA" "$BUILD_DIR"
    log_ok "Build artifacts cleaned"
}

LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"

# build/YarixAmp.app and ./YarixAmp.app point at the built bundle instead of being copies of it: macOS indexes every
# copy, marks duplicates launch-disabled and, with stale ones around, opens files in another app instead.
link_and_register() {
    local app bundle_id
    app="$(cd "$1" && pwd -P)"
    mkdir -p "$BUILD_DIR"
    rm -rf "$BUILD_DIR/$APP_NAME.app"
    ln -sfn "$app" "$BUILD_DIR/$APP_NAME.app"
    ln -sfn "$BUILD_DIR/$APP_NAME.app" "./$APP_NAME.app" # -n: replace the link, never write inside the bundle

    # Forget every other YarixAmp copy Launch Services knows (deleted builds, the other configuration, DMG volumes)
    bundle_id="$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$app/Contents/Info.plist")"
    "$LSREGISTER" -dump 2>/dev/null | awk -v id="$bundle_id" '
        /^-{20,}/ { if (found && path != "") print path; found = 0; path = ""; next }
        /^path:/ { sub(/^path: */, ""); sub(/ \(0x[0-9a-f]+\)$/, ""); path = $0 }
        /^identifier:/ { if ($2 == id) found = 1 }
    ' | sort -u | while IFS= read -r other; do
        [ "$other" != "$app" ] && "$LSREGISTER" -u "$other" 2>/dev/null || true
    done
    "$LSREGISTER" -f "$app"
}

# An ad-hoc signature names the app by its hash, so after every build the Keychain asked again for the Subsonic
# password. A free Apple Development certificate names it by Team ID instead (docs: logstalgia keychain-signing.md).
# YARIXAMP_SIGN_IDENTITY picks the certificate ("-": stay ad-hoc); without one the build stays ad-hoc.
signing_identity() {
    if [ -n "${YARIXAMP_SIGN_IDENTITY:-}" ]; then echo "$YARIXAMP_SIGN_IDENTITY"; return; fi
    local found
    found=$(security find-identity -v -p codesigning 2>/dev/null | grep -m1 '"Apple Development' | awk '{print $2}')
    echo "${found:--}"
}

sign_app() {
    local app="$1" identity lib
    identity=$(signing_identity)
    # Always signed here, ad-hoc included: Xcode skips an unchanged build, which would keep an earlier certificate
    # signature (and its e-mail) in a published DMG
    # Nested code first, the bundle last
    for lib in "$app"/Contents/Helpers/*PluginHost; do
        codesign --force --sign "$identity" --preserve-metadata=identifier,entitlements "$lib"
    done
    for lib in "$app"/Contents/Frameworks/*.dylib "$app"/Contents/MacOS/*.dylib; do
        [ -e "$lib" ] && codesign --force --sign "$identity" "$lib"
    done
    if ! codesign --force --sign "$identity" --preserve-metadata=entitlements,flags "$app"; then
        log_err "Couldn't sign with $identity; the build stays ad-hoc"
        codesign --force --deep --sign - --preserve-metadata=entitlements,flags "$app"
    fi
}

build_debug() {
    log_step "Building Debug configuration"
    xcodebuild -quiet -scheme "$SCHEME" \
               -configuration Debug \
               -derivedDataPath "$DERIVED_DATA" \
               build
    
    if [ -d "$DEBUG_APP" ]; then
        sign_app "$DEBUG_APP"
        link_and_register "$DEBUG_APP"
        log_ok "Debug build succeeded: $BUILD_DIR/$APP_NAME.app (and ./$APP_NAME.app)"
    else
        log_err "Debug build failed"
        exit 1
    fi
}

build_release() {
    log_step "Building Release configuration"
    # DEPLOYMENT_POSTPROCESSING: a plain build skips STRIP_INSTALLED_PRODUCT (archive turns it on); symbols stay in the dSYM
    # A build that skips the link reruns dsymutil on the stripped binary and leaves an empty dSYM: always link anew
    rm -rf "$RELEASE_APP" "$RELEASE_APP.dSYM"
    xcodebuild -quiet -scheme "$SCHEME" \
               -configuration Release \
               -destination "generic/platform=macOS" \
               -derivedDataPath "$DERIVED_DATA" \
               ARCHS="${ARCHS:-$(uname -m)}" ONLY_ACTIVE_ARCH=NO DEPLOYMENT_POSTPROCESSING=YES \
               build
    
    if [ -d "$RELEASE_APP" ]; then
        sign_app "$RELEASE_APP"
        link_and_register "$RELEASE_APP"
        log_ok "Release build succeeded: $BUILD_DIR/$APP_NAME.app (and ./$APP_NAME.app)"
    else
        log_err "Release build failed"
        exit 1
    fi
}

run_app() {
    local target_app="$1"
    if [ ! -d "$target_app" ]; then
        log_err "Application bundle not found at $target_app"
        exit 1
    fi
    
    log_step "Closing any existing YarixAmp instance"
    # SIGTERM makes YarixAmp quit normally (it saves the playlist and session); wait for it, kill only if it hangs
    pkill -x "$APP_NAME" 2>/dev/null || true
    for _ in $(seq 50); do pgrep -x "$APP_NAME" >/dev/null || break; sleep 0.1; done
    pkill -9 -x "$APP_NAME" 2>/dev/null || true
    
    log_step "Launching $target_app"
    open "$target_app"
    log_ok "YarixAmp launched successfully!"
}

build_dmg() {
    # Published builds stay ad-hoc unless asked: a certificate signature shows the Apple ID's e-mail to anyone
    YARIXAMP_SIGN_IDENTITY="${YARIXAMP_SIGN_IDENTITY:--}" build_release
    
    log_step "Creating DMG package"
    mkdir -p "$BUILD_DIR"
    
    # Detach any existing mounts
    for dev in $(hdiutil info | grep -i "$APP_NAME" | awk '{print $1}'); do
        hdiutil detach -force "$dev" 2>/dev/null || true
    done
    
    local temp_dir staging dmg_temp mount_dir
    temp_dir="$(mktemp -d)"
    staging="$temp_dir/dmg"
    mkdir -p "$staging"
    
    cp -R "$RELEASE_APP" "$staging/"
    ln -s /Applications "$staging/Applications"
    mkdir -p "$staging/$(dirname "$DMG_BACKGROUND")"
    swift scripts/build_dmg_background.swift "$staging/$DMG_BACKGROUND" "$DMG_WINDOW_WIDTH" "$DMG_WINDOW_HEIGHT" \
          $(( (DMG_APP_X + DMG_APPLICATIONS_X) / 2 )) "$DMG_ICON_Y" "$DMG_HINT_Y" "$DMG_HINT"
    
    dmg_temp="$temp_dir/${APP_NAME}-temp.dmg"
    rm -f "$DMG_PATH" "$dmg_temp"
    
    hdiutil create -volname "$APP_NAME" \
                   -srcfolder "$staging" \
                   -ov -format UDRW \
                   "$dmg_temp" >/dev/null
    
    mount_dir="/Volumes/${APP_NAME}-dmg-$$"
    [ -d "$mount_dir" ] && hdiutil detach -force "$mount_dir" 2>/dev/null || true
    
    # Visible to Finder (no -nobrowse) so it can lay out the window; the layout is kept in the volume's .DS_Store.
    # Finder resolves the volume by its name, which is why other mounted YarixAmp images are detached above.
    hdiutil attach "$dmg_temp" -mountpoint "$mount_dir" -noautoopen >/dev/null
    osascript - "$mount_dir" >/dev/null <<EOF
on run argv
    tell application "Finder"
        set dmgVolume to (POSIX file (item 1 of argv) as alias)
        open dmgVolume
        set dmgWindow to container window of dmgVolume
        set current view of dmgWindow to icon view
        set toolbar visible of dmgWindow to false
        set statusbar visible of dmgWindow to false
        set pathbar visible of dmgWindow to false
        set sidebar width of dmgWindow to 0
        set bounds of dmgWindow to {$DMG_WINDOW_LEFT, $DMG_WINDOW_TOP, $((DMG_WINDOW_LEFT + DMG_WINDOW_WIDTH)), $((DMG_WINDOW_TOP + DMG_TITLE_BAR_HEIGHT + DMG_WINDOW_HEIGHT))}
        set viewOptions to icon view options of dmgWindow
        set arrangement of viewOptions to not arranged
        set icon size of viewOptions to $DMG_ICON_SIZE
        set background picture of viewOptions to (POSIX file ((item 1 of argv) & "/$DMG_BACKGROUND") as alias)
        set position of item "$APP_NAME.app" of dmgVolume to {$DMG_APP_X, $DMG_ICON_Y}
        set position of item "Applications" of dmgVolume to {$DMG_APPLICATIONS_X, $DMG_ICON_Y}
        update dmgVolume without registering applications
        delay 1
        close dmgWindow
    end tell
end run
EOF
    local waited=0
    until [ -f "$mount_dir/.DS_Store" ] || [ "$waited" -ge "$DMG_DS_STORE_TIMEOUT" ]; do sleep 1; waited=$((waited + 1)); done
    [ -f "$mount_dir/.DS_Store" ] || { log_err "Finder did not save the DMG window layout"; exit 1; }
    rm -rf "$mount_dir/.fseventsd"

    # Detach and convert to compressed UDZO
    sync
    hdiutil detach "$mount_dir" >/dev/null 2>&1 || diskutil unmount force "$mount_dir" >/dev/null 2>&1 || true
    
    hdiutil convert "$dmg_temp" \
                   -format UDZO \
                   -imagekey zlib-level=9 \
                   -o "$DMG_PATH" >/dev/null
    
    rm -rf "$temp_dir"
    log_ok "DMG package created: $DMG_PATH"
}

run_tests() {
    build_debug
    log_step "Compiling & executing verification test suite"
    mkdir -p "$DERIVED_DATA/ModuleCache"
    # Xcode can leave stale objects from deleted sources in an incremental build.
    local obj_files=() object
    while IFS= read -r object; do
        if [[ "$object" != */YarixAmpApp.o ]]; then obj_files+=("$object"); fi
    done < "$DERIVED_DATA/Build/Intermediates.noindex/YarixAmp.build/Debug/YarixAmp.build/Objects-normal/arm64/YarixAmp.LinkFileList"
    swiftc -module-cache-path "$DERIVED_DATA/ModuleCache" \
           -target arm64-apple-macos14.0 \
           -DDEBUG -Xcc -DDEBUG=1 \
           -I "$DERIVED_DATA/Build/Products/Debug/" \
           -I crates/core/include "$DERIVED_DATA/Build/Products/Debug/libyarixamp_core.a" \
           -I YarixAmp/Vendor/GOOM \
           -I YarixAmp/Vendor/AVS \
           -I YarixAmp/Audio/ObjCBridge \
           -framework Cocoa -framework AVFoundation -framework AppKit -framework Carbon \
           -framework OpenGL -framework SceneKit -lsqlite3 \
           -L "$PWD/$BUILD_DIR/projectm/install/lib" -lprojectM-4 \
           -L "$PWD/$BUILD_DIR/goom" -lgoom \
           -L "$PWD/$BUILD_DIR/avs" -lavs \
           -Xlinker -rpath -Xlinker "$PWD/$BUILD_DIR/projectm/install/lib" \
           -Xlinker -rpath -Xlinker "$PWD/$BUILD_DIR/goom" \
           -Xlinker -rpath -Xlinker "$PWD/$BUILD_DIR/avs" \
           "${obj_files[@]}" scripts/tests/*.swift -o "$BUILD_DIR/run_all_tests"
    
    # Run against a throwaway home directory: tests save session/playlist/skins through
    # PersistenceManager and must never touch the user's real ~/Library/Application Support/YarixAmp.
    local test_home
    test_home=$(mktemp -d -t yarixamp-test-home)
    local status=0
    # Test tools write fixtures only inside the disposable profile.
    local physical_home
    physical_home=$(cd "$test_home" && pwd -P)
    local name rights
    for name in PluginHost NetworkPluginHost; do
        cp "$DEBUG_APP/Contents/Helpers/$name" "$test_home/$name"
        rights="$test_home/$name.plist"
        codesign -d --entitlements - --xml "$test_home/$name" > "$rights"
        /usr/libexec/PlistBuddy -c "Add :com.apple.security.temporary-exception.files.absolute-path.read-write array" \
            -c "Add :com.apple.security.temporary-exception.files.absolute-path.read-write:0 string $physical_home/" \
            -c "Add :com.apple.security.temporary-exception.files.absolute-path.read-only array" \
            -c "Add :com.apple.security.temporary-exception.files.absolute-path.read-only:0 string $PWD/build/plugins/" \
            -c "Add :com.apple.security.temporary-exception.files.absolute-path.read-only:1 string $PWD/scripts/fixtures/" "$rights"
        codesign -fs - --entitlements "$rights" "$test_home/$name"
    done
    CFFIXED_USER_HOME="$test_home" YARIXAMP_TEST_HOME="$test_home" "$BUILD_DIR/run_all_tests" || status=$?
    rm -rf "$test_home"
    return $status
    log_ok "All YarixAmp tests passed successfully!"
}

show_help() {
    print_banner
    echo "Usage: ./build.sh [COMMAND]"
    echo ""
    echo "Commands:"
    echo "  (none) / build   Fast incremental Debug build (default)"
    echo "  run              Build Debug and launch YarixAmp"
    echo "  test             Run test suite and verification checks"
    echo "  release          Build optimized Release configuration"
    echo "  run-release      Build Release and launch YarixAmp"
    echo "  clean            Remove DerivedData and build directories"
    echo "  dmg              Build Release and create distributable DMG"
    echo "  help             Show this help message"
    echo ""
}

# Main Command Dispatch
COMMAND="${1:-build}"

case "$COMMAND" in
    build|debug|"")
        print_banner
        build_debug
        ;;
    run)
        print_banner
        build_debug
        run_app "$DEBUG_APP"
        ;;
    test|tests)
        print_banner
        run_tests
        ;;
    release)
        print_banner
        build_release
        ;;
    run-release)
        print_banner
        build_release
        run_app "$RELEASE_APP"
        ;;
    clean)
        print_banner
        clean_artifacts
        ;;
    dmg)
        print_banner
        build_dmg
        ;;
    help|-h|--help)
        show_help
        ;;
    *)
        log_err "Unknown command: '$COMMAND'"
        echo ""
        show_help
        exit 1
        ;;
esac
