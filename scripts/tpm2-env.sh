#!/usr/bin/env bash
# Source from Linux build shells (not an executable installer).
# Export native pkg-config discovery paths. Never change Cargo/TSS cryptography.
# Avoid altering PKG_CONFIG_LIBDIR or hiding toolchain overrides.
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  echo 'ERROR: source scripts/tpm2-env.sh rather than execute it.' >&2
  exit 2
fi
if [[ "$(uname -s)" != Linux ]]; then
  echo 'ERROR: scripts/tpm2-env.sh is intended for native Linux builds.' >&2
  return 2
fi
# Prefer the verified package-installed pkg-config file over stale third-party paths.
_pkg_pc=""
if command -v dpkg-query >/dev/null 2>&1; then
  _pkg_pc="$(dpkg-query -L libtss2-dev 2>/dev/null | grep -m1 '/pkgconfig/tss2-sys[.]pc$' || true)"
fi
if [[ -n "$_pkg_pc" && -f "$_pkg_pc" ]]; then
  _pkg_dir="$(dirname -- "$_pkg_pc")"
  case ":${PKG_CONFIG_PATH:-}:" in
    *":$_pkg_dir:"*) : ;;
    *) PKG_CONFIG_PATH="$_pkg_dir${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}" ;;
  esac
  unset _pkg_dir
fi
unset _pkg_pc
triplet=""
if command -v dpkg-architecture >/dev/null 2>&1; then
  triplet="$(dpkg-architecture -qDEB_HOST_MULTIARCH 2>/dev/null || true)"
fi
if [[ -z "$triplet" ]] && command -v gcc >/dev/null 2>&1; then
  triplet="$(gcc -dumpmachine 2>/dev/null || true)"
fi
# pkgconf uses PKG_CONFIG_PATH before its compiled defaults, and will consult
# PKG_CONFIG_LIBDIR if it is defined; add known system paths explicitly.
_candidates=()
[[ -n "$triplet" ]] && _candidates+=("/usr/lib/$triplet/pkgconfig" "/usr/local/lib/$triplet/pkgconfig")
_candidates+=(/usr/lib/pkgconfig /usr/local/lib/pkgconfig /usr/share/pkgconfig)
for _dir in "${_candidates[@]}"; do
  if [[ -d "$_dir" ]]; then
    case ":${PKG_CONFIG_PATH:-}:" in
      *":$_dir:"*) : ;;
      *) PKG_CONFIG_PATH="${PKG_CONFIG_PATH:+${PKG_CONFIG_PATH}:}$_dir" ;;
    esac
  fi
done
export PKG_CONFIG_PATH
unset _dir _candidates triplet
