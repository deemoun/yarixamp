#!/bin/bash
# Run scripts/publish_plugins.sh 1.0.0 --check before a separate authorized release.
# Requires a local v1.0.0 tag, release notes and the matching plug-in ZIPs.
set -euo pipefail

REPO="deemoun/yarixamp"

# Publish only the reviewed tool list. External preset packs are separate.
ARCHIVES=(
    YarixAmp-FFmpeg-9.0.2.zip
    YarixAmp-Modules-0.8.10.zip
    YarixAmp-Chiptune-0.6.5.zip
    YarixAmp-Lyrics-1.1.zip
    YarixAmp-Sleep-Timer-1.3.zip
    YarixAmp-Notifications-1.0.zip
    YarixAmp-Discord-1.0.zip
    YarixAmp-ReplayGain-1.1.zip
    YarixAmp-Remote-1.2.zip
    YarixAmp-Radio-Recorder-1.2.zip
    YarixAmp-Enhancer-1.1.zip
    YarixAmp-SHOUTcast-Source-1.0.zip
    YarixAmp-Auto-Tag-1.0.zip
    YarixAmp-Jellyfin-1.0.zip
    YarixAmp-Plex-1.0.zip
    YarixAmp-Finder-Tags-1.0.zip
    YarixAmp-Listening-Stats-1.0.zip
    YarixAmp-Signal-Processing-Studio-1.0.zip
)
# Pages whose plug-in links must point at this version's set
LINKED_DOCS=(README.md MANUAL.md guide/README.md guide/plugins/*.md)

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

die() { echo "Error: $*" >&2; exit 1; }
step() { echo "==> $*"; }
http_code() { curl -sIL -o /dev/null -w '%{http_code}' "$1"; }

VERSION="${1:-}"
MODE="${2:-}"
[[ $# -le 2 && ( -z "$MODE" || "$MODE" == "--check" ) ]] || die "unknown release option"
[ -n "$VERSION" ] || die "usage: scripts/publish_plugins.sh X.Y [--check]"
PLAYER_TAG="v$VERSION"
TAG="plugins-$VERSION"
NOTES="build/RELEASE-plugins-$VERSION.md"

step "Checking $TAG"
git rev-parse -q --verify "refs/tags/$PLAYER_TAG" >/dev/null || die "no local tag $PLAYER_TAG"
[ -e "$NOTES" ] || die "missing $NOTES"
# An old ZIP can outlive a rebuilt plug-in with the same version.
tool=$(mktemp)
trap 'rm -f "$tool"' EXIT
for name in "${ARCHIVES[@]}"; do
    archive="build/$name"
    [ -f "$archive" ] || die "missing $archive"
    entries=$(unzip -Z1 "$archive" | grep -E '\.macampplugin/Contents/MacOS/[^/]+$') || die "missing tools in $archive"
    while IFS= read -r entry; do
        unzip -p "$archive" "$entry" > "$tool"
        links=$(otool -arch all -L "$tool")
        if grep -q '/libswift' <<<"$links"; then die "rebuild $archive with the Rust plug-in"; fi
    done <<<"$entries"
done
# Any link to another set (the old shared `plugins` release or an earlier version) is left over
stale=$(grep -n -E "releases/(download|tag)/plugins" "${LINKED_DOCS[@]}" | grep -v -E "releases/(download|tag)/$TAG([/)]|$)" || true)
[ -z "$stale" ] || die "links to another plug-in set:"$'\n'"$stale"
# ...and only to archives of this set: an updated plug-in has a new file name
for name in $(grep -h -o -E "releases/download/$TAG/[^)\" ]+" "${LINKED_DOCS[@]}" | sed 's#.*/##' | sort -u); do
    [[ " ${ARCHIVES[*]} " == *" $name "* ]] || die "a page links to $name, which isn't in this set"
done
rust_notices="build/YarixAmp-Plugin-Notices-$VERSION.txt"
python3 - "$rust_notices" <<'PYNOTICES'
from pathlib import Path
import sys
from scripts.package_macos import notices

notices(["aarch64-apple-darwin", "x86_64-apple-darwin"], Path(sys.argv[1]), "yarixamp-plugins")
PYNOTICES
if [ "$MODE" = "--check" ]; then
    echo "All checks passed; nothing published."
    exit 0
fi
command -v gh >/dev/null || die "gh is not installed"
gh auth status >/dev/null 2>&1 || die "gh is not logged in (gh auth login)"
! gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1 || die "$TAG is already published"

step "Tagging $TAG at $PLAYER_TAG"
git rev-parse -q --verify "refs/tags/$TAG" >/dev/null || git tag "$TAG" "$PLAYER_TAG"
git push origin "$TAG"

step "Creating the GitHub release $TAG"
# Keep the latest release reserved for the player.
gh release create "$TAG" --repo "$REPO" --verify-tag --title "YarixAmp $VERSION plug-ins" --latest=false \
    --notes-file "$NOTES" LICENSE "$rust_notices" "${ARCHIVES[@]/#/build/}"
base="https://github.com/$REPO/releases/download/$TAG"
for name in "${ARCHIVES[@]}"; do
    code=$(http_code "$base/$name")
    [ "$code" = "200" ] || die "$base/$name answers $code"
    echo "    $name: 200"
done
latest=$(curl -sIL -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")
[[ "$latest" != */tag/"$TAG" ]] || die "releases/latest became $TAG: set the player's release as latest"
echo "    releases/latest: ${latest##*/} (the player)"
echo "Done: https://github.com/$REPO/releases/tag/$TAG"
