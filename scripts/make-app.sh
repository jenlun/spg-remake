#!/bin/bash
# Build "SPG Remake.app" (universal: Apple Silicon + Intel) and a .dmg in dist/.
#
#   scripts/make-app.sh
#
# Signing (optional; without it the app is signed ad hoc for local use):
#   SPG_SIGN_ID="Developer ID Application: Name (TEAMID)"   codesign identity
#   SPG_NOTARY=profile-name    a `xcrun notarytool store-credentials` profile; the dmg
#                              is then notarized and stapled.
#   or, instead of a profile (CI), an Apple ID with an app-specific password:
#   APPLE_ID=you@example.com  APPLE_APP_PASSWORD=xxxx-xxxx-xxxx-xxxx  APPLE_TEAM_ID=TEAMID
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP="dist/SPG Remake.app"
DMG="dist/SPG-Remake-$VERSION.dmg"
BIN=spg-remake

echo "== SPG Remake $VERSION"
rm -rf dist && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

for t in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release -p spg --target $t
done
lipo -create -output "$APP/Contents/MacOS/$BIN" \
  target/aarch64-apple-darwin/release/spg target/x86_64-apple-darwin/release/spg

# Icon, from the VGA font (crates/spg-gui/examples/icon.rs).
ICONSET=dist/AppIcon.iconset
mkdir -p $ICONSET
cargo run -q --release -p spg-gui --example icon -- dist/icon.png
for s in 16 32 128 256 512; do
  sips -z $s $s dist/icon.png --out $ICONSET/icon_${s}x${s}.png >/dev/null
  sips -z $((s*2)) $((s*2)) dist/icon.png --out $ICONSET/icon_${s}x${s}@2x.png >/dev/null
done
iconutil -c icns $ICONSET -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf $ICONSET dist/icon.png

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>SPG Remake</string>
  <key>CFBundleDisplayName</key><string>SPG Remake</string>
  <key>CFBundleIdentifier</key><string>io.github.jenlun.spg-remake</string>
  <key>CFBundleExecutable</key><string>$BIN</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT licence. An unofficial remake; not affiliated with Voyetra.</string>
</dict>
</plist>
PLIST

if [ -n "${SPG_SIGN_ID:-}" ]; then
  codesign --force --options runtime --timestamp -s "$SPG_SIGN_ID" "$APP"
else
  echo "(no SPG_SIGN_ID: ad-hoc signature)"
  codesign --force -s - "$APP"
fi
codesign --verify --strict "$APP"

STAGE=dist/dmg
mkdir -p $STAGE
cp -R "$APP" $STAGE/
ln -s /Applications $STAGE/Applications
hdiutil create -quiet -volname "SPG Remake $VERSION" -srcfolder $STAGE -ov -format UDZO "$DMG"
rm -rf $STAGE
if [ -n "${SPG_SIGN_ID:-}" ]; then
  codesign --force --timestamp -s "$SPG_SIGN_ID" "$DMG"
fi
NOTARY_ARGS=()
if [ -n "${SPG_NOTARY:-}" ]; then
  NOTARY_ARGS=(--keychain-profile "$SPG_NOTARY")
elif [ -n "${APPLE_ID:-}" ]; then
  NOTARY_ARGS=(--apple-id "$APPLE_ID" --team-id "${APPLE_TEAM_ID:?}" --password "${APPLE_APP_PASSWORD:?}")
fi
if [ ${#NOTARY_ARGS[@]} -gt 0 ]; then
  OUT=$(xcrun notarytool submit "$DMG" "${NOTARY_ARGS[@]}" --wait --timeout 30m --output-format json)
  echo "$OUT"
  ID=$(sed -n 's/.*"id" *: *"\([^"]*\)".*/\1/p' <<<"$OUT" | head -1)
  if ! grep -q '"status" *: *"Accepted"' <<<"$OUT"; then
    [ -n "$ID" ] && xcrun notarytool log "$ID" "${NOTARY_ARGS[@]}"
    echo "Notarization failed"; exit 1
  fi
  xcrun stapler staple "$DMG"
  spctl -a -t open --context context:primary-signature -vv "$DMG"
fi
echo "== $APP"
echo "== $DMG"
