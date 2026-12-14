# Nexyra Passw v0.4.5 — Apple Silicon and refreshed brand assets

## User-requested changes

1. **New PASSW icon:** original Nexyra ribbon-N paths preserved; bespoke geometric PΛSSW outlines, with the A drawn as a Λ without crossbar; subtle dark-indigo-to-deep-purple gradient based on the supplied reference image. Master vector: `assets/icon.svg`; PNGs and Windows ICO regenerated from it. macOS ICNS is generated from PNG on macOS by `scripts/package-macos.sh`.
2. **macOS Apple Silicon ONLY:** `aarch64-apple-darwin`; M1 or later, macOS 12+; one ARM64-only DMG. Removed Intel/macOS runner, universal2 merge, and Intel macOS artifact. Compile-time guard rejects Intel/macOS builds.
3. **Hardware optional:** Windows and Linux TPM, and macOS Secure Enclave, remain opt-in second-factor helpers. The independent key-file + passphrase unlock path is retained for systems without a hardware enrollment and recovery after device loss.
4. **Linux distribution remains one custom dual-binary AMD64+ARM64 `.deb`.** Windows x64/ARM64 installers remain separate. Authenticator database and hardware namespaces remain isolated.
5. **No change to vault format, master-password KDF, vault database location, or recovery-factor derivation.** This reduces migration risk for existing v0.4.4 vaults.

## Limits and proof

- SVG rasterization, ICO construction, shell syntax, XML/plist and YAML syntax, single-arch Mac build/publish policy, and ZIP integrity are checked in this working environment.
- Native Rust compile, Mac Secure Enclave enrollment and unlock, Linux/Windows TPM tests, notarization, and cross-platform installer execution require appropriate native hardware/build hosts; not yet run.
- The `macos-15` GitHub Actions runner is ARM64; the test task insists on `uname -m=arm64` and checks both executable slices with `lipo`.
- A hardware provider may be absent; it must not silently bypass an enrollment. Unenrolled vaults can be unlocked with their proper backup key file + master password.
- Warning: Linux TPM-enabled binaries still depend on TSS shared libraries even on a machine without a TPM. System package dependencies are not statically bundled in this release.
