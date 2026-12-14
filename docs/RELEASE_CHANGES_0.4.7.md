# Nexyra Passw v0.4.7 — uppercase branded typography

## User-requested change

Every dynamic GUI heading and section title uses a single `typography::heading` / `typography::title_label` helper, enforcing **UPPERCASE ONLY** before rendering in the named `NexyraDisplay` family at **15 logical pixels**. The app window title is also uppercase (native OS titlebar font remains outside egui). No conversion is applied to URLs, passwords, entry names, user-generated strings or body copy. Navigation buttons, form field labels and messages remain normal-case **Montserrat, 12 logical pixels**.

The exact, original vector NEXYRA brand mark/wordmark is unchanged. The purple-gradient app icon with white PΛSSW label is unchanged. If the owner-supplied Nexyra display TTF/OTF is not present, dynamic title glyphs still use **Montserrat fallback**; neither an SVG wordmark nor a screenshot defines a usable font. The exact branded heading typeface cannot be guaranteed until the owner supplies an authorized font. Existing `assets/fonts/README.md` explains how to provide it.

Release builds now fail closed when Montserrat has not been explicitly prepared by `scripts/prepare-fonts.py`; this avoids silently shipping generic system typography under a Montserrat label. The release installer binaries, when actually built, embed fonts and require no network or font installation at runtime. No raw font files are redistributed in this source ZIP.

## Unchanged platform and security scope

- Linux: single custom combined AMD64+ARM64 `.deb` workflow, with architecture-specific native binaries and OS shared-library dependencies.
- Windows: native x64 and ARM64 installers, TPM integration optional.
- macOS: Apple Silicon (M1+) only, optional Secure Enclave.
- Authenticator and Passw vaults remain isolated. Password storage and hardware paths unchanged.

## Checks and limitations

Static assertions verify no direct `ui.heading()` remains, all branded title labels use uppercase helpers, correct title/body sizes, valid release scripts/configuration, and ZIP integrity. **Rust native builds, installer execution, and hardware/key recovery testing have not been conducted here.** No independent security certification is implied.
