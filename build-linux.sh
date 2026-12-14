#!/usr/bin/env bash
# One-command native Linux build. On Intel/AMD64 produce a conventional .deb.
# Multi-CPU universal packaging remains separately available via CI.
set -euo pipefail
cd "$(dirname "$0")"
bash scripts/build-linux.sh "$@"
if [[ "$(dpkg --print-architecture)" == amd64 ]]; then
  bash scripts/package-amd64-linux.sh
else
  echo 'Native ARM64 slice generated; use CI for the single multi-CPU .deb.'
fi
