# Nexyra Passw v0.4.6 — native Rust typography integration

## Typography
- Body: Montserrat, 12 logical pixels. The official Google Fonts font is acquired **explicitly at build time** by `scripts/prepare-fonts.py` and embedded into the Rust executable for offline runtime. The source ZIP does NOT include or redistribute font files.
- Headings and section titles: 15 logical pixels, assigned the `NexyraDisplay` named egui font family. The **authentic** brand font is used when the original licensed `assets/fonts/Nexyra-Display.ttf` or `.otf` is supplied before compilation. If not supplied, Montserrat is the named-family fallback. This is stated openly; no synthetic typeface is described as the original.
- Header wordmark: vector paths from the provided original Nexyra SVG (including its exact N mark), with the brand A altered to match the specified crossbar-free Λ; rasterized for the native GUI and packaged as PNG/ICO assets. No webview, Javascript or online font fetch on launch.
- Icon: re-rendered Nexyra N on purple gradient with white PΛSSW lettering; source SVG and PNG/ICO regeneration checked.
- Native OS titlebars use the system titlebar font (cannot be overridden by egui); contents use the fonts above.

## Release build
The source ZIP contains no downloadable font files. For reproducible production packaging, `python3 scripts/prepare-fonts.py` fetches official Montserrat and the SIL OFL license into `assets/fonts/` before Cargo compilation. For exact Nexyra headings, an authorized original font file **must** be provided separately; none was included in the supplied logo SVG. A release packager should add the original font's license information separately as required.

All previous platform and encrypted-store architecture is retained: Linux single multi-CPU `.deb`, Windows x64/ARM64 installers, macOS Apple Silicon M1+ only; device hardware protection optional and app-specific storage namespaces unchanged.

## Verification limit
This package was statically checked. It was NOT built with Cargo or tested on Windows, macOS or hardware devices in this environment. Use GitHub Actions/native builders, verify the resulting release logs, and do not treat it as a passed independent security audit.
