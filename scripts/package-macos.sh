#!/usr/bin/env bash
# Run only on Apple Silicon macOS after native ARM64 Rust binaries compile.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p dist
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'Invalid application version' >&2; exit 1; }
# Fail if app identity was ever accidentally changed to the Authenticator's.
/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' packaging/macos/Info.plist | grep -qx 'com.nexyra.passw' || {
  echo 'ERROR: macOS app bundle must have Passw-only identity' >&2; exit 1;
}
app="dist/Nexyra Passw Generator.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp packaging/macos/Info.plist "$app/Contents/Info.plist"
# Apple Silicon only: the binary slice is ARM64, runs on M1 and newer Macs.
# No Intel target, no Rosetta, no Universal 2 fat binary.
for bin in nexyra-passw passw; do
  source="target/aarch64-apple-darwin/release/$bin"
  test -s "$source" || { echo "ERROR: missing Apple Silicon binary $source" >&2; exit 3; }
  test "$(lipo -archs "$source")" = arm64 || {
    echo "ERROR: $bin contains a non-ARM64 or multi-arch slice" >&2; exit 3;
  }
  install -m 0755 "$source" "$app/Contents/MacOS/$bin"
  test "$(lipo -archs "$app/Contents/MacOS/$bin")" = arm64 || exit 3
done
# Bundled Rust binary contains Montserrat; distribute the required OFL license.
test -s assets/fonts/OFL-Montserrat.txt || { echo 'Missing Montserrat license. Run python3 scripts/prepare-fonts.py' >&2; exit 1; }
install -m 0644 assets/fonts/OFL-Montserrat.txt "$app/Contents/Resources/OFL-Montserrat.txt"
# Update metadata to the exact Rust package version so upgrades are ordered.
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $version" "$app/Contents/Info.plist"
# Generate a genuine macOS .icns asset via Apple tools (not a mislabeled PNG).
iconset="dist/AppIcon.iconset"
rm -rf "$iconset" && mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" assets/icon-1024.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  twice=$((size*2))
  sips -z "$twice" "$twice" assets/icon-1024.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
# No App Groups or keychain-access-groups may be specified; this app must
# retain its private code-signing identifier and Keychain default group.
if grep -Eq 'com[.]apple[.]security[.](application-groups|keychain-access-groups)' packaging/macos/entitlements.plist; then
  echo 'ERROR: shared application or keychain access groups are forbidden' >&2
  exit 1
fi
# Fail before producing a release artifact if notarization cannot be signed.
if [[ -n "${MAC_NOTARY_PROFILE:-}" && -z "${MAC_CODESIGN_IDENTITY:-}" ]]; then
  echo 'ERROR: notarization needs MAC_CODESIGN_IDENTITY first' >&2
  exit 5
fi
# A signed and notarized release needs configured Apple credentials.
if [[ -n "${MAC_CODESIGN_IDENTITY:-}" ]]; then
  codesign --force --options runtime --timestamp --entitlements packaging/macos/entitlements.plist \
    --sign "$MAC_CODESIGN_IDENTITY" "$app/Contents/MacOS/passw"
  codesign --force --options runtime --timestamp --entitlements packaging/macos/entitlements.plist \
    --sign "$MAC_CODESIGN_IDENTITY" "$app"
  codesign --verify --deep --strict --verbose=2 "$app"
else
  echo 'WARNING: DMG is UNSIGNED. For production distribution provide signing and notarization.' >&2
fi
hdiutil create -volname 'Nexyra Passw' -srcfolder "$app" -ov -format UDZO \
  "dist/nexyra-passw-${version}-macos-apple-silicon.dmg"
if [[ -n "${MAC_NOTARY_PROFILE:-}" ]]; then
  xcrun notarytool submit dist/nexyra-passw-${version}-macos-apple-silicon.dmg \
    --keychain-profile "$MAC_NOTARY_PROFILE" --wait
  xcrun stapler staple dist/nexyra-passw-${version}-macos-apple-silicon.dmg
fi
