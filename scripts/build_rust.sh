#!/bin/bash
set -euo pipefail
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH:/opt/homebrew/bin:/usr/local/bin"
cd "$SRCROOT"
profile=debug
if [[ "$CONFIGURATION" == Release ]]; then profile=release; fi
libraries=()
for arch in $ARCHS; do
    case "$arch" in
        arm64) target=aarch64-apple-darwin ;;
        x86_64) target=x86_64-apple-darwin ;;
        *) echo "error: Unsupported Rust architecture $arch" >&2; exit 1 ;;
    esac
    cargo build --locked -p yarixamp-core --target-dir "$SRCROOT/target" \
        --target "$target" --profile "${profile/debug/dev}"
    libraries+=("$SRCROOT/target/$target/$profile/libyarixamp_core.a")
done
lipo -create "${libraries[@]}" -output "$SCRIPT_OUTPUT_FILE_0"
