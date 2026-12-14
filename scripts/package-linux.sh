#!/usr/bin/env bash
# Backward-compatible entry point: always produces one fat universal .deb.
set -euo pipefail
cd "$(dirname "$0")/.."
exec bash scripts/package-universal-linux.sh "$@"
