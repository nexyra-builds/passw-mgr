#!/usr/bin/env bash
# One .deb with two *real* ELF CPU slices; no emulation or download at runtime.
# Intended for direct distribution, not submission to Debian official archive.
set -euo pipefail
cd "$(dirname "$0")/.."
amd="${1:-dist/linux-bin/amd64}"
arm="${2:-dist/linux-bin/arm64}"
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'ERROR: bad version'; exit 1; }
for pair in "amd64:$amd" "arm64:$arm"; do
  arch="${pair%%:*}"; dir="${pair#*:}"
  for bin in nexyra-passw passw; do
    test -s "$dir/$bin" || { echo "ERROR: missing $arch binary: $dir/$bin" >&2; exit 4; }
    [[ "$(head -c4 "$dir/$bin" | od -An -tx1 | tr -d ' \n')" == 7f454c46 ]] || {
      echo "ERROR: $dir/$bin is not an ELF binary" >&2; exit 4;
    }
  done
  test "$(cat "$dir/ARCHITECTURE")" == "$arch" || { echo "Wrong arch marker for $dir" >&2; exit 4; }
  test "$(cat "$dir/VERSION")" == "$version" || { echo "Wrong app version for $dir" >&2; exit 4; }
  (cd "$dir" && sha256sum -c --status SHA256SUMS) || { echo "Checksum mismatch in $dir" >&2; exit 4; }
  test -s "$dir/deps.txt" || { echo "Missing shared-library dependencies: $dir" >&2; exit 5; }
done
command -v readelf >/dev/null || { echo 'Need binutils readelf' >&2; exit 4; }
for pair in "amd64:$amd:Advanced Micro Devices X86-64" "arm64:$arm:AArch64"; do
  arch="${pair%%:*}"; tmp="${pair#*:}"; dir="${tmp%%:*}"; machine="${tmp#*:}"
  for bin in nexyra-passw passw; do
    actual="$(readelf -h "$dir/$bin" | sed -n 's/^[[:space:]]*Machine:[[:space:]]*//p')"
    [[ "$actual" == "$machine" ]] || { echo "ERROR: $arch/$bin has wrong ELF machine $actual" >&2; exit 6; }
  done
done
# Merge (conservatively) the per-native-builder dpkg-shlibdeps requirements.
# Cross-distro installation MUST pass CI's Docker-based apt+CLI smoke tests.
deps="$(cat "$amd/deps.txt" "$arm/deps.txt" | tr ',' '\n' | sed 's/^[[:space:]]*//;s/[[:space:]]*$//' | grep -v '^$' | LC_ALL=C sort -u | awk 'NR==1{printf "%s",$0;next}{printf ", %s",$0}END{print ""}')"
[[ -n "$deps" ]] || { echo 'No dependencies derived'; exit 6; }
root="dist/stage-universal-${version}"
rm -rf -- "$root"
mkdir -p "$root/usr/share/doc/nexyra-passw"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/applications" "$root/usr/share/icons/hicolor/256x256/apps" \
  "$root/usr/lib/nexyra-passw/amd64" "$root/usr/lib/nexyra-passw/arm64"
for arch in amd64 arm64; do
  dir="$amd"; [[ "$arch" == arm64 ]] && dir="$arm"
  for bin in nexyra-passw passw; do install -m 0755 "$dir/$bin" "$root/usr/lib/nexyra-passw/$arch/$bin"; done
done
for name in nexyra-passw passw; do install -m 0755 packaging/linux/universal-launcher "$root/usr/bin/$name"; done
install -m 0644 packaging/linux/nexyra-passw.desktop "$root/usr/share/applications/nexyra-passw.desktop"
# Multiple icon sizes and a pixmaps fallback to fix menu/dock discovery.
for size in 16 32 64 128 256 512; do
  install -Dm644 "assets/icon-${size}.png" "$root/usr/share/icons/hicolor/${size}x${size}/apps/nexyra-passw.png"
done
install -Dm644 assets/icon-256.png "$root/usr/share/pixmaps/nexyra-passw.png"
# The actual Montserrat OFL license must accompany releases embedding the font.
test -s assets/fonts/OFL-Montserrat.txt || { echo 'Missing Montserrat OFL text. Run python3 scripts/prepare-fonts.py.' >&2; exit 1; }
install -m 0644 assets/fonts/OFL-Montserrat.txt "$root/usr/share/doc/nexyra-passw/OFL-Montserrat.txt"
cat > "$root/DEBIAN/control" <<CTRL
Package: nexyra-passw
Version: $version
Architecture: all
Maintainer: Nexyra Maintainers <maintainers@invalid.example>
Section: utils
Priority: optional
Depends: $deps
Description: Nexyra Passw Generator - offline KDBX4 password vault (amd64 and arm64)
 Native Rust application with CLI, two native ELF CPU slices and runtime dispatcher.
 No cloud or Authenticator datastore integration. External OS libraries required.
CTRL
cat > "$root/DEBIAN/preinst" <<'PREINST'
#!/bin/sh
set -e
case "$(dpkg --print-architecture)" in
  amd64|arm64) exit 0 ;;
  *) echo 'Nexyra Passw supports amd64 and arm64 Debian/Ubuntu only.' >&2; exit 1 ;;
esac
PREINST
chmod 0755 "$root/DEBIAN/preinst"
cat > "$root/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t /usr/share/icons/hicolor || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
exit 0
POSTINST
chmod 0755 "$root/DEBIAN/postinst"
find "$root" -type d -exec chmod 0755 {} +
# GNU chmod preserves inherited setgid on directories; dpkg rejects mode 2755.
find "$root" -type d -exec chmod g-s {} +
mkdir -p dist
output="dist/nexyra-passw_${version}_all.deb"
dpkg-deb --build --root-owner-group "$root" "$output"
[[ "$(dpkg-deb --field "$output" Architecture)" == all ]] || exit 6
listing="$(dpkg-deb --contents "$output")" || exit 6
printf '%s\n' "$listing" | grep -F '/usr/lib/nexyra-passw/amd64/nexyra-passw' >/dev/null || exit 6
printf '%s\n' "$listing" | grep -F '/usr/lib/nexyra-passw/arm64/nexyra-passw' >/dev/null || exit 6
bash scripts/verify-universal-linux.sh "$output"
sha256sum "$output"
echo "ONE multi-CPU Debian installer: $output"
echo 'IMPORTANT: system ABI dependencies must exist on target; bundle is not self-contained across every distro.'
