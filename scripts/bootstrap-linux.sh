#!/usr/bin/env bash
# Install Debian/Ubuntu native build dependencies as the build user.
# Uses sudo only for apt; never run Nexyra with sudo.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ! -r /etc/os-release ]]; then
  echo 'ERROR: /etc/os-release is unavailable.' >&2; exit 2
fi
# shellcheck disable=SC1091
source /etc/os-release
case " ${ID:-} ${ID_LIKE:-} " in
  *' debian '*|*' ubuntu '*) ;;
  *) echo "ERROR: Ubuntu/Debian required, found ${ID:-unknown}." >&2; exit 2 ;;
esac
if ! command -v apt-get >/dev/null 2>&1; then echo 'ERROR: apt-get missing.' >&2; exit 2; fi
if [[ "$(id -u)" -eq 0 ]]; then
  echo 'ERROR: Run this bootstrap as your ordinary user; it will use sudo only for apt.' >&2; exit 2
fi
command -v sudo >/dev/null 2>&1 || { echo 'ERROR: sudo missing; administrator installation is required.' >&2; exit 2; }
# The v0.6.0 tss-esapi-sys build script probes these .pc modules and requires
# each to be >=2.4.6. Debian/Ubuntu put all four in libtss2-dev.
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential ca-certificates pkg-config dpkg-dev python3-venv python3-pip \
  libtss2-dev libx11-dev libxkbcommon-dev libwayland-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libgl1-mesa-dev libssl-dev
# Fix broken or incomplete installation if package metadata is missing.
# Do not hide the problem by creating a fake .pc file.
# shellcheck source=./tpm2-env.sh
source scripts/tpm2-env.sh
if ! pkg-config --atleast-version=2.4.6 tss2-sys; then
  echo 'WARN: tss2-sys still not visible; reinstalling the owning package.' >&2
  sudo apt-get install --reinstall -y libtss2-dev
fi
bash scripts/doctor-linux.sh
if ! command -v cargo >/dev/null 2>&1; then
  echo 'ERROR: Cargo missing; install Rust stable as your regular user.' >&2
  exit 4
fi
printf 'Cargo: '; cargo --version
printf 'rustc: '; rustc --version
