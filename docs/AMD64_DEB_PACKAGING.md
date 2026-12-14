# Nexyra Passw 0.4.8: local AMD64 Debian build and shlibdeps staging fix

This packaging-only patch preserves all existing Rust sources, assets, and the cross-platform release workflow.

## Rebuild on x86-64 Debian/Ubuntu

```bash
bash build-linux.sh
ls -lh dist/nexyra-passw_0.4.8_amd64.deb
dpkg-deb --field dist/nexyra-passw_0.4.8_amd64.deb Architecture Depends
dpkg-deb --contents dist/nexyra-passw_0.4.8_amd64.deb
sudo apt install ./dist/nexyra-passw_0.4.8_amd64.deb
```

If the native build has already produced `dist/linux-bin/amd64/` with `ARCHITECTURE`, `VERSION`, `SHA256SUMS`, and `deps.txt`, you can package it without recompiling:

```bash
bash scripts/package-amd64-linux.sh
# same command by its Intel alias:
bash scripts/package-intel-linux.sh
```

## What was changed

- `scripts/build-linux.sh`: stage native binaries beneath `debian/nexyra-passw/usr/bin/` inside the temporary dpkg source tree before running `dpkg-shlibdeps`. This addresses **"binaries to analyze should already be installed in their package's directory"**, without suppressing genuine linker/dependency diagnostics. The `libc6` filesystem diversion warning can be unrelated to this fix.
- `scripts/package-amd64-linux.sh`: build a standard `Architecture: amd64` `.deb` with checked ELF x86-64 executables, version markers, SHA-256 checksum verification, dynamically derived Debian dependencies, .desktop launcher, icon, and Montserrat OFL license.
- `scripts/package-intel-linux.sh`: compatibility alias for the same package script.
- Top-level `build-linux.sh`: after a successful native AMD64 build/test, automatically create the AMD64 `.deb`. The CI workflow continues to invoke `scripts/build-linux.sh` directly for both CPU slices, and can still assemble its multi-CPU universal package separately.

## Important portability distinctions

A conventional `amd64.deb` works on appropriately provisioned 64-bit Intel and AMD Debian/Ubuntu systems, **not** ARM64. It is not compiled specifically for your Core i9 (`RUSTFLAGS=-C target-cpu=generic`). The target OS must satisfy its glibc, TPM TSS2 and other shared-library package dependencies. Windows `.exe` and macOS Apple Silicon `.dmg` packaging are unaffected by this Linux-specific change.

The project still requires platform-native compilation, security testing, and review before credentials should be entrusted to it. This patch is not a security certification or installer binary.
