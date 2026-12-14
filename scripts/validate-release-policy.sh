#!/usr/bin/env bash
# Verify static release invariants. Does not compile Rust or prove hardware works.
set -euo pipefail
cd "$(dirname "$0")/.."

grep -q '^version = "0.5.2"' Cargo.toml
grep -q 'not(target_arch = "aarch64")' src/lib.rs
if grep -Eq 'macos-15-intel|x86_64-apple-darwin|lipo -create' .github/workflows/native-build.yml scripts/package-macos.sh; then
  echo 'ERROR: Intel macOS packaging path still present' >&2; exit 1
fi
grep -q 'aarch64-apple-darwin' .github/workflows/native-build.yml
for name in nexyra-passw passw; do
  grep -q 'lipo -archs' scripts/package-macos.sh
done
grep -q 'macos-apple-silicon.dmg' scripts/package-macos.sh
for file in assets/icon.svg assets/icon.png assets/icon.ico; do test -s "$file"; done
# Crossbar-free, hand-outlined Λ in the icon master file.
# v0.5.2 uses the brand owner's real raster artwork, not synthetic SVG glyph paths.
grep -q 'href="icon.png"' assets/icon.svg
grep -q 'with_app_id("nexyra-passw")' src/gui.rs
grep -q '^StartupWMClass=nexyra-passw' packaging/linux/nexyra-passw.desktop
for size in 16 32 64 128 256 512; do test -s "assets/icon-${size}.png"; done
grep -q 'MONTSERRAT_SEMIBOLD_FONT' src/typography.rs
grep -q 'MONTSERRAT_BOLD_FONT' src/typography.rs
# The Linux custom dual-binary .deb and Windows installers are intentionally retained.
grep -q 'dist/linux-bin/amd64' .github/workflows/native-build.yml
grep -q 'windows-11-arm' .github/workflows/native-build.yml
grep -q 'tss-esapi' Cargo.toml

bash scripts/verify-title-case.sh
echo 'Static icon, platform-policy, typography and packaging assertions passed.'
