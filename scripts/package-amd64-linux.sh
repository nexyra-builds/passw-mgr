#!/usr/bin/env bash
# Build a conventional Debian/Ubuntu amd64 package from Nexyra's validated
# native x86-64 binaries. This is portable across compatible Intel/AMD CPUs,
# not a machine-specific binary and not a multi-architecture "all" package.
set -euo pipefail
cd "$(dirname "$0")/.."

source_dir="${1:-dist/linux-bin/amd64}"
command -v dpkg-deb >/dev/null || { echo 'ERROR: dpkg-deb not installed (dpkg-dev).' >&2; exit 2; }
command -v readelf >/dev/null || { echo 'ERROR: readelf not installed (binutils).' >&2; exit 2; }
command -v sha256sum >/dev/null || { echo 'ERROR: sha256sum missing.' >&2; exit 2; }
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'ERROR: invalid Cargo package version' >&2; exit 2; }

for required in nexyra-passw passw SHA256SUMS ARCHITECTURE VERSION deps.txt; do
  test -s "$source_dir/$required" || { echo "ERROR: missing $source_dir/$required; first run: bash scripts/build-linux.sh" >&2; exit 3; }
done
[[ "$(cat "$source_dir/ARCHITECTURE")" == amd64 ]] || { echo 'ERROR: source is not AMD64.' >&2; exit 3; }
[[ "$(cat "$source_dir/VERSION")" == "$version" ]] || { echo 'ERROR: stale binary version.' >&2; exit 3; }
(
 cd "$source_dir"
 sha256sum --check --status SHA256SUMS
) || { echo 'ERROR: native binary checksum mismatch.' >&2; exit 3; }
for name in nexyra-passw passw; do
  [[ -x "$source_dir/$name" ]] || { echo "ERROR: $name is not executable." >&2; exit 3; }
  machine="$(readelf -h "$source_dir/$name" | sed -n 's/^[[:space:]]*Machine:[[:space:]]*//p')"
  [[ "$machine" == 'Advanced Micro Devices X86-64' ]] || {
    echo "ERROR: $name is not x86-64 ELF (got $machine)" >&2; exit 3;
  }
done

# dpkg-shlibdeps generates this from both binaries, so do not guess Depends.
deps="$(tr -d '\r' < "$source_dir/deps.txt")"
[[ -n "$deps" && "$deps" != *$'\n'* ]] || { echo 'ERROR: empty/multiline Debian dependencies.' >&2; exit 4; }
# Embedded Montserrat font redistribution requires its actual OFL license.
license=assets/fonts/OFL-Montserrat.txt
[[ -s "$license" ]] || { echo "ERROR: missing $license; first run python3 scripts/prepare-fonts.py" >&2; exit 4; }

stage="$(mktemp -d)"
trap 'rm -rf -- "$stage"' EXIT
install -Dm755 "$source_dir/nexyra-passw" "$stage/usr/bin/nexyra-passw"
install -Dm755 "$source_dir/passw" "$stage/usr/bin/passw"
install -Dm644 packaging/linux/nexyra-passw.desktop "$stage/usr/share/applications/nexyra-passw.desktop"
# Multiple hicolor sizes + pixmaps fallback; Wayland ID matches desktop launcher.
for size in 16 32 64 128 256 512; do
  install -Dm644 "assets/icon-${size}.png" "$stage/usr/share/icons/hicolor/${size}x${size}/apps/nexyra-passw.png"
done
install -Dm644 assets/icon-256.png "$stage/usr/share/pixmaps/nexyra-passw.png"
install -Dm644 "$license" "$stage/usr/share/doc/nexyra-passw/OFL-Montserrat.txt"
mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/postinst" <<'POSTINST'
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
chmod 0755 "$stage/DEBIAN/postinst"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: nexyra-passw
Version: $version
Architecture: amd64
Maintainer: Nexyra Maintainers <maintainers@invalid.example>
Section: utils
Priority: optional
Depends: $deps
Description: Nexyra Passw Generator - native Rust encrypted password vault
 Offline KDBX4 vault with GUI and CLI, installed for compatible Intel/AMD
 x86-64 Debian/Ubuntu computers. No Nexyra Authenticator datastore sharing.
CONTROL
find "$stage" -type d -exec chmod 0755 {} +
find "$stage" -type d -exec chmod g-s {} +
mkdir -p dist
output="dist/nexyra-passw_${version}_amd64.deb"
dpkg-deb --build --root-owner-group "$stage" "$output"
[[ "$(dpkg-deb --field "$output" Architecture)" == amd64 ]] || { echo 'ERROR: unexpected package architecture.' >&2; exit 5; }
# Read the package listing completely before searching it: grep -q in a
# pipe can trigger SIGPIPE from dpkg-deb under `set -o pipefail`.
contents="$(dpkg-deb --contents "$output")" || exit 5
printf '%s\n' "$contents" | grep -E '/usr/bin/nexyra-passw$' >/dev/null || exit 5
printf '%s\n' "$contents" | grep -E '/usr/bin/passw$' >/dev/null || exit 5
sha256sum "$output"
echo "Created stand-alone AMD64 .deb: $output"
echo 'Target compatibility depends on glibc/native library versions; this is not an ARM64 installer.'
