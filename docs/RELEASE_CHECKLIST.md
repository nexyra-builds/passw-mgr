# Controlled native release checklist — v0.4

This is a checklist, not a successful release attestation.

- [ ] Commit Cargo.lock produced by trusted Rust toolchain after offline review of dependencies.
- [ ] Verify source and binary from same Git revision, reproducible build materials.
- [ ] Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` on Linux, Windows and macOS.
- [ ] Test `cargo audit` / RustSec advisories and `cargo deny` (licenses, advisories, source provenance).
- [ ] KDBX interop with KeePassXC 2.8 and upstream KeePass.
- [ ] Fuzz parsing, KDF cost metadata, file headers and import payloads.
- [ ] Execute crash-consistent save/backup and recovery tests, including malformed header cost attacks.
- [ ] Physical Windows TPM, Linux TPM2, macOS Secure Enclave tests.
- [ ] Red-team attempt against browser/clipboard/memory/OS user boundary.
- [ ] Close HIGH/CRITICAL first-party audit findings or provide accepted risk disposition.
- [ ] Commission independent cryptography, Windows, Linux and macOS review; publish findings.
- [ ] Provide signed Windows Authenticode installer, notarized macOS DMG, signed Linux APT repo or package attestation.
- [ ] Verify completely offline installation on each supported OS image, including Debian system shared-library requirements.
- [ ] Bundle **actual** native installer binaries and SHA256SUMS into one ZIP via green GitHub Actions native-build workflow.
- [ ] Archive signed source/build provenance, installer hashes, audit report and supply-chain SBOM.

The provided GitHub Actions workflow currently tests and packages development installers, but it has not run. Do not ship it as an enterprise production release until this checklist is independently verified.
