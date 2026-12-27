#!/bin/bash
# Run scripts/publish_plugins.sh 1.0.4 --check before a separate authorized release.
# Publication also requires a matching local player tag and clean release inputs.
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
    gen_myplugin-1.0-macos-arm64-macos-x64-linux-x64-linux-arm64-windows-x64.zip
    gen_transport-1.0-macos-arm64-macos-x64-linux-x64-linux-arm64-windows-x64.zip
)
cd "$(dirname "$0")/.."
# Pages whose plug-in links must point at this version's set
LINKED_DOCS=(README.md MANUAL.md guide/README.md guide/plugins/*.md)


die() { echo "Error: $*" >&2; exit 1; }
step() { echo "==> $*"; }
http_code() { curl --disable --max-time 20 --proto =https -sSIL -o /dev/null -w '%{http_code}' "$1"; }

VERSION="${1:-}"
MODE="${2:-}"
[[ $# -le 2 && ( -z "$MODE" || "$MODE" == "--check" ) ]] || die "unknown release option"
[[ -n "$VERSION" && "$(python3 scripts/release_version.py --version="$VERSION")" == "$VERSION" ]] || die "usage: scripts/publish_plugins.sh X.Y.Z [--check]"
PLAYER_TAG="v$VERSION"
TAG="plugins-$VERSION"
NOTES=".github/plugin-release-notes.md"

step "Checking $TAG"
if ! commit=$(git rev-parse -q --verify "refs/tags/$PLAYER_TAG^{commit}"); then
    [[ "$MODE" == "--check" ]] || die "no local tag $PLAYER_TAG"
    echo "Pre-tag check only: $PLAYER_TAG is missing. Publication remains blocked."
else
    git diff --quiet "$commit" -- Cargo.toml Cargo.lock plugins scripts "$NOTES" LICENSE vendor/AVS || die "release inputs differ from $PLAYER_TAG"
    [[ -z "$(git ls-files --others --exclude-standard -- plugins scripts "$NOTES")" ]] || die "untracked release inputs"
fi
if git show-ref --verify --quiet "refs/tags/$TAG"; then
    [[ "$(git rev-parse "refs/tags/$TAG^{commit}")" == "$commit" ]] || die "$TAG points to another commit"
fi
[ -e "$NOTES" ] || die "missing $NOTES"
# An old ZIP can outlive a rebuilt plug-in with the same version.
python3 scripts/check_plugin_archives.py --catalog "$TAG" "${ARCHIVES[@]}"
# Any link to another set (the old shared `plugins` release or an earlier version) is left over
stale=$(grep -n -E "releases/(download|tag)/plugins" "${LINKED_DOCS[@]}" | grep -v -E "releases/(download|tag)/$TAG([/)]|$)" || true)
[ -z "$stale" ] || die "links to another plug-in set:"$'\n'"$stale"
# ...and only to archives of this set: an updated plug-in has a new file name
for name in $(grep -h -o -E "releases/download/$TAG/[^)\" ]+" "${LINKED_DOCS[@]}" | sed 's#.*/##' | sort -u); do
    [[ " ${ARCHIVES[*]} " == *" $name "* ]] || die "a page links to $name, which isn't in this set"
done
python3 scripts/package_plugin_sources.py
sdk=$(python3 scripts/package_plugin_sdk.py)
sdk=${sdk##*/}
assets=("${ARCHIVES[@]}" "YarixAmp-Plugin-Notices-$VERSION.txt" "YarixAmp-Plugin-Sources-$VERSION.zip" "$sdk" "$sdk.sha256")
sums="YarixAmp-Plugin-Checksums-$VERSION.txt"
(cd build && shasum -a 256 "${assets[@]}" > "$sums" && shasum -a 256 -c "$sums")
assets+=("$sums")
if [ "$MODE" = "--check" ]; then
    echo "Local asset checks passed. Nothing published."
    exit 0
fi
command -v gh >/dev/null || die "gh is not installed"
gh auth status >/dev/null 2>&1 || die "gh is not logged in (gh auth login)"
! gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1 || die "$TAG is already published"

step "Tagging $TAG at $PLAYER_TAG"
git show-ref --verify --quiet "refs/tags/$TAG" || git tag "$TAG" "$commit"
git push origin "refs/tags/$TAG"

step "Creating the GitHub release $TAG"
# Keep the latest release reserved for the player.
gh release create "$TAG" --repo "$REPO" --verify-tag --title "YarixAmp $VERSION plug-ins" --latest=false \
    --notes-file "$NOTES" LICENSE "${assets[@]/#/build/}"
base="https://github.com/$REPO/releases/download/$TAG"
for name in LICENSE "${assets[@]}"; do
    code=$(http_code "$base/$name")
    [ "$code" = "200" ] || die "$base/$name answers $code"
    echo "    $name: 200"
done
latest=$(curl -sIL -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")
[[ "$latest" != */tag/"$TAG" ]] || die "releases/latest became $TAG: set the player's release as latest"
echo "    releases/latest: ${latest##*/} (the player)"
echo "Done: https://github.com/$REPO/releases/tag/$TAG"
