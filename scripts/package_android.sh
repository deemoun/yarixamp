#!/usr/bin/env bash
# Package a Gradle build without putting signing material in Gradle or Cargo.
set +x
set -euo pipefail
if [[ ${1:-} == release ]]; then
  : "${ANDROID_KEYSTORE_BASE64:?Missing release keystore}" "${ANDROID_KEYSTORE_PASSWORD:?Missing release password}"
  export -n ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD
fi
cd "$(dirname "$0")/.."
tools="${ANDROID_HOME:?Set ANDROID_HOME}/build-tools/${BUILD_TOOLS:-36.0.0}"
production_cert=c6d3816a145637ed7151fddd8f3ed71da5bc05c92628e93796aab9dd780ecc10
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$ ]]
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

case "${1:-}" in
  release|trial)
    apk="$work/signed.apk"
    store="$work/key.p12"
    if [[ "$1" == release ]]; then
      alias=yarixamp
      printf '%s' "$ANDROID_KEYSTORE_BASE64" | base64 --decode > "$store"
      printf '%s\n' "$ANDROID_KEYSTORE_PASSWORD" > "$work/password"
      unset ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD
      name="YarixAmp-$version-android-release"
    else
      alias=trial
      openssl rand -hex 32 > "$work/password"
      keytool -genkeypair -alias trial -keystore "$store" -storetype PKCS12 \
        -storepass:file "$work/password" -keyalg RSA -keysize 3072 -validity 365 \
        -dname 'CN=YarixAmp Temporary Test Only' -noprompt
      name="YarixAmp-$version-android-release-trial"
    fi
    "$tools/apksigner" sign --ks "$store" --ks-key-alias "$alias" \
      --ks-pass "file:$work/password" --v4-signing-enabled false --out "$apk" \
      android/build/outputs/apk/release/YarixAmp-release-unsigned.apk
    rm -f "$store" "$work/password"
    ;;
  debug)
    apk=android/build/outputs/apk/debug/YarixAmp-debug.apk
    name="YarixAmp-$version-android-debug"
    ;;
  *) echo "Usage: $0 debug|trial|release" >&2; exit 2 ;;
esac

"$tools/apksigner" verify --verbose --print-certs "$apk" | tee "$work/certs"
if [[ "$1" == release ]]; then
  grep -Fxq "Signer #1 certificate SHA-256 digest: $production_cert" "$work/certs" || {
    echo "Unexpected Android release certificate" >&2
    exit 1
  }
fi
"$tools/zipalign" -c -P 16 4 "$apk"
unzip -p "$apk" assets/YarixAmp-LICENSE.txt | cmp - LICENSE
unzip -p "$apk" assets/Rust-notices.txt | cmp - android/build/notices/Rust-notices.txt
info=$("$tools/aapt" dump badging "$apk")
grep -F "package: name='com.deemoun.yarixamp'" <<< "$info" | grep -F "versionName='$version'"
grep -Fx "native-code: 'arm64-v8a' 'x86_64'" <<< "$info"
if [[ "$1" != debug ]] && grep -Eq '^application-debuggable|^application-testOnly' <<< "$info"; then
  echo "Refusing to package a debug or test-only APK" >&2
  exit 1
fi
if grep -Eq 'android.permission.(WRITE_EXTERNAL_STORAGE|MANAGE_EXTERNAL_STORAGE)' <<< "$info"; then
  echo "Unexpected broad storage permission" >&2
  exit 1
fi
for abi in arm64-v8a x86_64; do
  unzip -p "$apk" "lib/$abi/libyarixamp_android.so" > "$work/library.so"
  test -s "$work/library.so"
  if LC_ALL=C grep -aFq "$HOME/" "$work/library.so"; then
    echo "Local home directory found in $abi library" >&2
    exit 1
  fi
done
mkdir -p build/android-apk
cp "$apk" "build/android-apk/$name.apk"
cd build/android-apk
shasum -a 256 "$name.apk" > "$name.apk.sha256"
shasum -a 256 -c "$name.apk.sha256"
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "name=$name" >> "$GITHUB_OUTPUT"
fi
