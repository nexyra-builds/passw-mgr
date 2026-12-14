#!/usr/bin/env bash
# Build one native CPU slice; the CI release combines both slices into one .deb.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(id -u)" -eq 0 ]]; then echo 'ERROR: never compile/run the vault with sudo.' >&2; exit 2; fi
if [[ "${1:-}" != '--skip-bootstrap' ]]; then bash scripts/bootstrap-linux.sh; fi
source scripts/tpm2-env.sh
bash scripts/doctor-linux.sh
# Resolve Montserrat explicitly at build time. No font/network access at runtime.
command -v python3 >/dev/null || { echo 'Python3 required to prepare Montserrat font'; exit 4; }
if [[ ! -s assets/fonts/Montserrat-SemiBold.ttf || ! -s assets/fonts/Montserrat-Bold.ttf || ! -s assets/fonts/OFL-Montserrat.txt ]]; then
  python3 -m venv .fontbuild-venv
  .fontbuild-venv/bin/python -m pip install --disable-pip-version-check 'fonttools>=4.50,<5'
  .fontbuild-venv/bin/python scripts/prepare-fonts.py
fi
test -s assets/fonts/Montserrat-SemiBold.ttf && test -s assets/fonts/Montserrat-Bold.ttf || { echo 'Montserrat font missing; refusing unbranded release'; exit 4; }
command -v cargo >/dev/null || { echo 'Cargo not installed' >&2; exit 4; }
command -v dpkg-shlibdeps >/dev/null || { echo 'dpkg-dev not installed' >&2; exit 4; }
arch="$(dpkg --print-architecture)"
case "$arch" in amd64|arm64) ;; *) echo "Unsupported arch: $arch" >&2; exit 4 ;; esac
if [[ "${RUSTFLAGS:-}" == *target-cpu=native* || "${RUSTFLAGS:-}" == *target-feature=+* ]]; then
  echo 'Release CPU baseline cannot use target-cpu=native or explicit CPU features' >&2; exit 4
fi
export RUSTFLAGS="${RUSTFLAGS:+${RUSTFLAGS} }-C target-cpu=generic"
if [[ ! -f Cargo.lock ]]; then cargo generate-lockfile; fi
cargo check --locked --all-targets --features linux-tpm
cargo test --locked --all-targets --features linux-tpm
cargo build --release --locked --bins --features linux-tpm
for name in nexyra-passw passw; do
  test -s "target/release/$name" || { echo "Missing compiled $name" >&2; exit 5; }
  readelf -h "target/release/$name" | grep -q 'Class:[[:space:]]*ELF64' || exit 5
  if ldd "target/release/$name" | grep -q 'not found'; then echo "Unresolved runtime libraries: $name" >&2; exit 6; fi
done
case "$arch" in amd64) machine='Advanced Micro Devices X86-64';; arm64) machine='AArch64';; esac
for name in nexyra-passw passw; do
  readelf -h "target/release/$name" | grep -Fq "Machine:                           $machine" || {
    echo "Wrong ELF architecture for $name; wanted $machine" >&2; exit 6;
  }
done
output="dist/linux-bin/$arch"
mkdir -p "$output"
install -m 0755 target/release/nexyra-passw "$output/nexyra-passw"
install -m 0755 target/release/passw "$output/passw"
# Debian's shared-library dependency checker: capture actual ABI requirements.
tmp="$(mktemp -d)"; trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/debian"
cat > "$tmp/debian/control" <<'CTRL'
Source: nexyra-passw
Section: utils
Priority: optional
Maintainer: Nexyra Maintainers <maintainers@invalid.example>
Standards-Version: 4.7.0

Package: nexyra-passw
Architecture: any
Description: Nexyra Passw Generator
CTRL
# dpkg-shlibdeps expects packaged executables beneath debian/<package>/.
# Stage copies inside that tree before analyzing them. This avoids the
# "binaries to analyze should already be installed" warning while preserving
# real ABI-dependent library requirements in deps.txt.
mkdir -p "$tmp/debian/nexyra-passw/usr/bin"
for name in nexyra-passw passw; do
  install -m 0755 "target/release/$name" "$tmp/debian/nexyra-passw/usr/bin/$name"
done
(
 cd "$tmp"
 dpkg-shlibdeps -O \
   -e"debian/nexyra-passw/usr/bin/nexyra-passw" \
   -e"debian/nexyra-passw/usr/bin/passw"
) > "$tmp/substvars"
sed -n 's/^shlibs:Depends=//p' "$tmp/substvars" > "$output/deps.txt"
test -s "$output/deps.txt" || { echo 'dpkg-shlibdeps returned no dependencies' >&2; exit 6; }
sha256sum "$output/nexyra-passw" "$output/passw" | sed "s|$output/||" > "$output/SHA256SUMS"
printf '%s\n' "$arch" > "$output/ARCHITECTURE"
printf '%s\n' "$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)" > "$output/VERSION"
echo "Validated native binaries for $arch: $output"
echo 'ONE universal .deb needs both amd64 and arm64 slices. Build the other slice on native CI; see .github/workflows/native-build.yml.'
