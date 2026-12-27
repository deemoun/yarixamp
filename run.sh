#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
# GUI-only session flags also select the desktop on Linux.
if [[ "${1:-}" == --plugin-catalog ]]; then set -- --gui "$@"; fi
if [[ "$(uname -s)" == Darwin ]]; then
    if [[ -d /Applications/Xcode.app/Contents/Developer ]]; then
        export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
    fi
    if [[ "${1:-}" != --cli ]]; then
        if [[ "${1:-}" == --gui ]]; then shift; fi
        app="$root/build/YarixAmp.app"
        # Do not overwrite a running app's memory-mapped engines.
        if [[ $# == 0 && -d "$app" ]] && ps -axww -o comm= | grep -Fx "$app/Contents/MacOS/YarixAmp" >/dev/null; then
            echo "Reusing local build at $app. Quit it before rebuilding."
            exec open "$app"
        fi
        "$root/scripts/build_desktop.sh"
        # Let Launch Services reactivate the profile owner on repeated launches.
        if [[ $# == 0 ]]; then
            echo "Launching local YarixAmp $(plutil -extract YarixAmpVersion raw "$app/Contents/Info.plist") from $app"
            exec open -W "$app"
        fi
        exec "$app/Contents/MacOS/YarixAmp" "$@"
    fi
fi
if [[ "${1:-}" == --gui ]]; then
    shift
    exec cargo run --locked --release --manifest-path "$root/Cargo.toml" -p yarixamp-desktop -- "$@"
fi
if [[ "${1:-}" == --cli ]]; then shift; fi
exec cargo run --locked --release --manifest-path "$root/Cargo.toml" -p yarixamp -- "$@"
