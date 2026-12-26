#!/usr/bin/env bash
# Compile the offline core without an Android SDK, NDK, device or desktop codec build.
set -euo pipefail
cd "$(dirname "$0")/.."
for target in aarch64-linux-android x86_64-linux-android; do
    args=(--locked -p yarixamp-core --target "$target" --no-default-features --features local-playback,ape)
    deps=$(cargo tree "${args[@]}" --edges normal --prefix none)
    if grep -E '^(libsqlite3-sys|rusqlite|ureq|winit|rfd|softbuffer) ' <<<"$deps"; then
        echo "Unexpected storage, network or desktop dependency for $target" >&2
        exit 1
    fi
    cargo build "${args[@]}" --release --lib
    cargo check "${args[@]}" --tests
done
