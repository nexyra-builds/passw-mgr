#!/usr/bin/env bash
# Native build and local, potentially unsigned ARM64 installer on M1+ Macs.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]] || {
  echo 'ERROR: Requires macOS on Apple Silicon M1 or later.' >&2; exit 2;
}
export MACOSX_DEPLOYMENT_TARGET=12.0
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C target-cpu=generic"
if [[ ! -s assets/fonts/Montserrat-SemiBold.ttf || ! -s assets/fonts/Montserrat-Bold.ttf || ! -s assets/fonts/OFL-Montserrat.txt ]]; then
  python3 -m venv .fontbuild-venv
  .fontbuild-venv/bin/python -m pip install --disable-pip-version-check 'fonttools>=4.50,<5'
  .fontbuild-venv/bin/python scripts/prepare-fonts.py
fi
if [[ ! -f Cargo.lock ]]; then cargo generate-lockfile; fi
cargo check --all-targets --target aarch64-apple-darwin --locked
cargo test --all-targets --target aarch64-apple-darwin --locked
cargo build --release --bins --target aarch64-apple-darwin --locked
bash scripts/package-macos.sh
printf 'DMG output: dist/nexyra-passw-0.5.2-macos-apple-silicon.dmg\n'
