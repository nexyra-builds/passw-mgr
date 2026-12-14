# Changes from 0.4.2/0.4.3 to 0.4.4

- Removed an accidental duplicated `#[test]` attribute reported in earlier revisions (current `src/isolation.rs` has one per test).
- Retained corrected Linux `tss-esapi` `.value().to_vec()` call, not `.bytes()` iterator.
- Fixed `egui` global font metrics: Heading 15, Body 12, Button 12, Monospace 12, Small 12. Nexyra header 15, subtitle 12.
- Replaced app icon with Nexyra original ribbon-N and 8-unit white `PASSW` label at reference size 64x64; regenerated `.ico` and `.png` for all three OS packages.
- Wired the same icon into the native desktop window with `ViewportBuilder::with_icon`.
- Linux build now yields only validated native slice(s), no misleading one-architecture Debian installer.
- Added `scripts/package-universal-linux.sh` which strictly requires real `amd64` and `arm64` ELF builds and creates `nexyra-passw_0.4.4_all.deb`.
- Added two self-contained launcher scripts in the package which dispatch to the matching ELF by `dpkg --print-architecture`.
- Updated CI: Linux builds both on native runners, packages **one** `.deb`, tests its APT installation and CLI startup on eight Debian/Ubuntu environments; other OS installers remain separately built.

## Verified in creation environment

- Python-validated YAML/TOML parsing; Bash syntax checks; image icon dimensions; zip integrity; package assembler rejecting missing artifacts; isolation namespace strings.
- **Not verified:** Cargo compilation, Rust tests, actual full `.deb` creation with real Rust binaries, native Windows/macOS installation, hardware-backed key tests, KDBX round-trip tests, independent security audit.

## Known release constraints

- A single multi-CPU `.deb` is a custom fat package, not a normal Debian archive package.
- `.deb` runtime library dependencies remain external; offline installation requires them already installed.
- The app is still a development prototype, not production-approved.
