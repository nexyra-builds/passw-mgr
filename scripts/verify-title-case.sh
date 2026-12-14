#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# The contract requires all title-rendering calls to go through centralized uppercase helpers.
if grep -Eq 'ui\.heading\(' src/gui.rs; then
  echo 'FAIL: direct ui.heading call bypasses uppercase normalization' >&2; exit 1
fi
if grep -Eq '\.font\(typography::title_font\(' src/gui.rs; then
  echo 'FAIL: direct title font call bypasses uppercase normalization' >&2; exit 1
fi
grep -q 'uppercase_title(text)' src/typography.rs
grep -q 'typography::heading(ui,' src/gui.rs
grep -q 'typography::title_label(ui,' src/gui.rs
grep -q 'eframe::run_native("NEXYRA PASSW GENERATOR"' src/gui.rs
grep -q 'TITLE_PX: f32 = 29.0' src/typography.rs
grep -q 'BODY_PX: f32 = 21.0' src/typography.rs
echo 'PASS: branded headings uppercase; 29pt title / 21pt body; native title uppercase'
