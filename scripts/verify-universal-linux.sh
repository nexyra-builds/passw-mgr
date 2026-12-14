#!/usr/bin/env bash
# Structural verification; does not replace executing compiled binaries on each CPU.
set -euo pipefail
source_path="${1:?Usage: bash scripts/verify-universal-linux.sh path/to/file.deb}"
test -s "$source_path" || { echo "Missing .deb: $source_path" >&2; exit 2; }
test "$(dpkg-deb --field "$source_path" Architecture)" == all || { echo 'Expected Architecture: all' >&2; exit 2; }
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
dpkg-deb --extract "$source_path" "$tmp"
for arch in amd64 arm64; do
  machine='Advanced Micro Devices X86-64'
  [[ "$arch" == arm64 ]] && machine='AArch64'
  for executable in passw nexyra-passw; do
    bin="$tmp/usr/lib/nexyra-passw/$arch/$executable"
    test -s "$bin" || { echo "Missing architecture slice: $bin" >&2; exit 3; }
    actual="$(readelf -h "$bin" | sed -n 's/^[[:space:]]*Machine:[[:space:]]*//p')"
    test "$actual" = "$machine" || { echo "Wrong ELF arch for $bin: $actual" >&2; exit 3; }
    type="$(readelf -h "$bin" | sed -n 's/^[[:space:]]*Type:[[:space:]]*//p')"
    [[ "$type" == EXEC* || "$type" == DYN* ]] || { echo "Not an executable ELF: $bin" >&2; exit 3; }
  done
done
for launcher in nexyra-passw passw; do
  test -x "$tmp/usr/bin/$launcher" || { echo "Missing launcher: $launcher" >&2; exit 3; }
  sh -n "$tmp/usr/bin/$launcher"
done
printf '%s\n' 'Validated one .deb, Architecture=all, both real-ELF architecture headers, and both launchers.'
