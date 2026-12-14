#!/bin/bash
# Publish a GitHub release: scripts/release.sh 0.1.0 [--local]
#
# Default: tags vVERSION and pushes the tag. The Release workflow
# (.github/workflows/release.yml) then builds, signs, notarizes and publishes the dmg.
#
# --local: builds here instead (scripts/make-app.sh; set SPG_SIGN_ID / SPG_NOTARY to sign
# and notarize), then tags and uploads the dmg with `gh release create`.
set -euo pipefail
cd "$(dirname "$0")/.."
V=${1:?usage: release.sh VERSION [--local]}
LOCAL=${2:-}
CUR=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ "$V" = "$CUR" ] || { echo "Cargo.toml says $CUR, not $V"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Working tree not clean"; exit 1; }

if [ "$LOCAL" != "--local" ]; then
  [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] \
    || { echo "HEAD is not origin/main; push main first"; exit 1; }
  git tag -a "v$V" -m "SPG Remake $V"
  git push origin "v$V"
  echo "Tag v$V pushed; the Release workflow builds and publishes it:"
  echo "  gh run watch \$(gh run list -w Release -L 1 --json databaseId -q '.[0].databaseId')"
  exit 0
fi

scripts/make-app.sh
DMG="dist/SPG-Remake-$V.dmg"
NOTES="SPG Remake $V for macOS 11 or later (Apple Silicon and Intel).

Download the .dmg, open it and drag SPG Remake to Applications."
if [ -z "${SPG_NOTARY:-}" ]; then
  NOTES="$NOTES

This build is not notarized. On first start, right-click the app and choose Open (or run
\`xattr -dr com.apple.quarantine \"/Applications/SPG Remake.app\"\`)."
fi
git tag -a "v$V" -m "SPG Remake $V"
git push origin "v$V"
gh release create "v$V" "$DMG" --title "SPG Remake $V" --notes "$NOTES"
