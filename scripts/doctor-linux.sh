#!/usr/bin/env bash
# No installation or modification. Validates upstream tss-esapi-sys 0.6.0
# prerequisites before spending time compiling hundreds of Rust crates.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Linux ]]; then echo 'ERROR: Linux only.' >&2; exit 2; fi
if ! command -v pkg-config >/dev/null 2>&1; then
  echo 'ERROR: pkg-config missing. Install: sudo apt-get install -y pkg-config' >&2
  exit 2
fi
# shellcheck source=./tpm2-env.sh
source scripts/tpm2-env.sh
printf 'Host: '; if [[ -r /etc/os-release ]]; then (. /etc/os-release; echo "${PRETTY_NAME:-Linux}"); else uname -a; fi
printf 'pkg-config: '; command -v pkg-config
printf 'PKG_CONFIG_PATH=%s\n' "${PKG_CONFIG_PATH:-<not set>}"
if [[ -n "${PKG_CONFIG_LIBDIR:-}" ]]; then printf 'Notice: PKG_CONFIG_LIBDIR=%s (overrides compiled defaults)\n' "$PKG_CONFIG_LIBDIR"; fi
if [[ -n "${PKG_CONFIG_SYSROOT_DIR:-}" ]]; then printf 'Notice: PKG_CONFIG_SYSROOT_DIR=%s (may indicate cross-compilation)\n' "$PKG_CONFIG_SYSROOT_DIR"; fi
if command -v dpkg-query >/dev/null 2>&1; then
  dpkg-query -W -f='Installed: ${binary:Package} ${Version}\n' libtss2-dev 2>/dev/null || echo 'Installed: libtss2-dev MISSING'
  # This is the canonical Debian/Ubuntu package for tss2-sys.pc.
  dpkg-query -L libtss2-dev 2>/dev/null | grep -E '/pkgconfig/tss2-sys[.]pc$' || true
fi
bad=0
for mod in tss2-sys tss2-esys tss2-mu tss2-tctildr; do
  if ! pkg-config --exists "$mod"; then
    printf 'MISSING %s (.pc not found)\n' "$mod" >&2
    bad=1
  elif ! pkg-config --atleast-version=2.4.6 "$mod"; then
    printf 'TOO OLD %s version %s; need >= 2.4.6\n' "$mod" "$(pkg-config --modversion "$mod")" >&2
    bad=1
  else
    printf 'OK %-15s version %s\n' "$mod" "$(pkg-config --modversion "$mod")"
  fi
done
if (( bad )); then
  cat >&2 <<'HELP'
The native TPM 2.0 development package is missing, too old or not discoverable.

On Ubuntu / Debian, run:
    sudo apt-get update
    sudo apt-get install --reinstall -y libtss2-dev pkg-config
    bash scripts/doctor-linux.sh

libtss2-dev contains tss2-sys.pc, normally at:
    /usr/lib/<multiarch>/pkgconfig/tss2-sys.pc

Other debugging commands:
    dpkg -L libtss2-dev | grep 'tss2-sys.pc'
    pkg-config --variable pc_path pkg-config
    env | grep '^PKG_CONFIG_' || true
    find /usr /usr/local -name tss2-sys.pc 2>/dev/null

If libtss2-dev is installed in a custom prefix, export PKG_CONFIG_PATH
pointing to the directory containing tss2-sys.pc before running Cargo.
Do not fabricate a .pc file or symlink to the wrong library version.
HELP
  exit 3
fi
echo 'PASS: all native TSS2 pkg-config modules meet the 2.4.6 minimum.'
