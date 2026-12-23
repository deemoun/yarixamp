#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
if [[ "$(uname -s)" == Darwin ]]; then
    if [[ -d /Applications/Xcode.app/Contents/Developer ]]; then
        export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
    fi
    if [[ "${1:-}" == --swift ]]; then
        shift
        export PATH="$root/build/tools/cmake/data/bin:$PATH"
        "$root/scripts/build_desktop.sh"
        (cd "$root" && ./build.sh release)
        exec open -n --env "YARIXAMP_DESKTOP_APP=$root/build/YarixAmp Desktop.app" -a "$root/YarixAmp.app" "$@"
    fi
    if [[ "${1:-}" != --cli ]]; then
        if [[ "${1:-}" == --gui ]]; then shift; fi
        "$root/scripts/build_desktop.sh"
        exec "$root/build/YarixAmp Desktop.app/Contents/MacOS/yarixamp-desktop" "$@"
    fi
fi
if [[ "${1:-}" == --gui ]]; then
    shift
    exec cargo run --locked --release --manifest-path "$root/Cargo.toml" -p yarixamp-desktop -- "$@"
fi
if [[ "${1:-}" == --cli ]]; then shift; fi
exec cargo run --locked --release --manifest-path "$root/Cargo.toml" -p yarixamp -- "$@"
