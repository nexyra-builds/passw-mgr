> Historical validation log for v0.4.1. For current isolation work, see V0.4.2_VALIDATION.md.

# Validation status — build-fix 1

Static checks performed on December 14, 2026:

| Check | Status |
| --- | --- |
| Ubuntu/Debian native dependency bootstrap present | PASS |
| `libtss2-dev` installed in target machine | USER BUILD REQUIRED |
| Four `tss2-*` pkg-config module checks present | PASS |
| Shell syntax (`bootstrap`, `build`, `package-linux`, `package-macos`) | PASS |
| Cargo.toml / rust-toolchain.toml TOML parsing | PASS |
| GitHub Actions YAML parsing | PASS |
| macOS plist parsing | PASS |
| `eframe 0.37` GUI implementation (`App::ui`) | PASS (API verified from docs) |
| Rust compiler present in authoring environment | NO |
| Rust build/test execution | NOT RUN |
| Native installers built | NO |
| Independent security audit | NO |

The user's specific `tss-esapi-sys` failure is addressed by the new bootstrap
script, but success of the entire compilation cannot be guaranteed or claimed
without a real Cargo build and its subsequent error log.
