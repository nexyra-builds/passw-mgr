#!/usr/bin/env bash
# Alias for the conventional amd64 Debian package builder.
set -euo pipefail
cd "$(dirname "$0")/.."
exec bash scripts/package-amd64-linux.sh "$@"
