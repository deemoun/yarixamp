#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
if [[ "$(uname -s)" == Darwin ]]; then
    if [[ -d /Applications/Xcode.app/Contents/Developer ]]; then
        export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
    fi
    if [[ "${1:-}" == --gui ]]; then
        shift
        "$root/scripts/build_desktop.sh"
        exec "$root/build/YarixAmp Desktop.app/Contents/MacOS/yarixamp-desktop" "$@"
    fi
    if [[ "${1:-}" != --cli ]]; then
        export PATH="$root/build/tools/cmake/data/bin:$PATH"
        (cd "$root" && ./build.sh release)
        exec open -n -a "$root/YarixAmp.app" "$@"
    fi
fi
if [[ "${1:-}" == --cli ]]; then shift; fi
exec cargo run --locked --release --manifest-path "$root/Cargo.toml" -p yarixamp -- "$@"
