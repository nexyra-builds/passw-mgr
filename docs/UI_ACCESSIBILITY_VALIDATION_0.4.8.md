# Nexyra Passw v0.4.8 — UI readability validation

The previous screenshot showed 15-point headings, 12-point body text, and an approximately 650-point-wide form left-aligned inside a much larger window. Version 0.4.8 changes only the native Rust GUI styling and layout.

| Control | Previous | Revised |
|---|---:|---:|
| Main headings | 15 | 26 logical points |
| Body | 12 | 18 logical points |
| Buttons | 12 | 17 logical points |
| Helper text | 12 | 15 logical points |
| Inputs | default | 48-point minimum |
| Main action | 42 | 54 points |
| Card width | fixed 650 | centered, responsive up to 920 solo / 816 split |

Contrast calculations (sRGB/WCAG relative luminance):

- Primary RGB(21,32,57) on white: **16.18:1**.
- Secondary RGB(69,83,108) on white: **7.76:1**.
- Secondary RGB(69,83,108) on light blue RGB(228,238,253): **6.63:1**.
- White primary button on RGB(30,65,155): **9.19:1**.

This supports strong contrast on intended surfaces; it is not an accessibility certification.

Validated here: Bash syntax, TOML and YAML parsing, check scripts, version consistency, delimiter balance, and ZIP integrity.

Not validated here: `cargo check`, running on Linux/Windows/macOS, screenreader accessibility, keyboard navigation, or DPI scaling on physical displays (no Rust compiler/build hosts in this environment).

Run `cargo check --all-targets --features linux-tpm` and `cargo test --all-targets --features linux-tpm` on Ubuntu with TPM libraries installed; follow with `bash build-linux.sh`. Windows and macOS use the existing native CI workflow.
