#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ -d /Applications/Xcode.app/Contents/Developer ]]; then
    export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
fi
case "${1:-release}" in
    release|build) exec scripts/build_desktop.sh ;;
    run|run-release) shift; exec ./run.sh "$@" ;;
    test)
        cargo test --workspace --locked
        if [[ $(uname -s) == Darwin ]]; then
            scripts/build_desktop.sh
            scripts/check_macos_port.sh
        fi ;;
    clean) cargo clean; rm -rf "build/YarixAmp Desktop.app" ;;
    dmg)
        scripts/build_desktop.sh
        staging=$(mktemp -d)
        trap 'rm -rf "$staging"' EXIT
        ditto "build/YarixAmp Desktop.app" "$staging/YarixAmp.app"
        ln -s /Applications "$staging/Applications"
        hdiutil create -ov -format UDZO -volname YarixAmp -srcfolder "$staging" build/YarixAmp.dmg
        hdiutil verify build/YarixAmp.dmg ;;
    *) echo "Usage: ./build.sh [release|run|test|clean|dmg]" >&2; exit 2 ;;
esac
