#!/bin/bash
# Publish a GitHub release: scripts/release.sh 0.1.0
# Builds the app and dmg (scripts/make-app.sh; set SPG_SIGN_ID / SPG_NOTARY to sign and
# notarize), tags vVERSION and uploads the dmg with `gh release create`.
set -euo pipefail
cd "$(dirname "$0")/.."
V=${1:?usage: release.sh VERSION}
CUR=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[ "$V" = "$CUR" ] || { echo "Cargo.toml says $CUR, not $V"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Working tree not clean"; exit 1; }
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
