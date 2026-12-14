# Universal single-.deb design and validation — v0.4.8

## Why one file is possible, and its limits

Debian's normal practice is separate native packages for each architecture. Here a **single, identical** `Architecture: all` package contains both executable architectures and a runtime dispatching script. This is a **custom fat .deb** for direct distribution, not a standard Debian archive architecture-independent package. APT still must resolve native shared-library requirements. It cannot supply a single ELF executable that runs on both AMD64 and ARM64.

### Installed file layout

```
/usr/bin/nexyra-passw                   # shell launcher
/usr/bin/passw                          # shell launcher
/usr/lib/nexyra-passw/amd64/nexyra-passw  # native GUI, x86-64 baseline
/usr/lib/nexyra-passw/amd64/passw         # native CLI, x86-64 baseline
/usr/lib/nexyra-passw/arm64/nexyra-passw  # native GUI, ARMv8 baseline
/usr/lib/nexyra-passw/arm64/passw         # native CLI, ARMv8 baseline
/usr/share/applications/nexyra-passw.desktop
/usr/share/icons/hicolor/256x256/apps/nexyra-passw.png
```

The launchers use `dpkg --print-architecture` and explicitly reject CPUs other than `amd64` and `arm64`. The `preinst` script also rejects unsupported architectures before unpacking. The build validates the ELF machine for each embedded file and SHA256 checksums from independent architecture builders, rather than trusting filenames. GUI, CLI and vault data are the same Rust source on all platforms; OS-specific hardware implementations are gated by `cfg` and need physical testing.

### Build commands

On each native build machine (never as root):

```bash
bash scripts/build-linux.sh  # produces dist/linux-bin/<host-arch>/, NOT a misleading partial DEB
```

Copy each binary slice to the same build workspace, then run:

```bash
bash scripts/package-universal-linux.sh dist/linux-bin/amd64 dist/linux-bin/arm64
# dist/nexyra-passw_0.4.8_all.deb
```

The recommended build is the supplied GitHub Actions workflow, which builds both slices, unifies them, installs the **same** `.deb` on both CPU runner types in eight fresh Debian/Ubuntu containers, and publishes exactly one Linux installer.

### Verify the final .deb

```bash
dpkg-deb -f dist/nexyra-passw_0.4.8_all.deb Architecture  # all
dpkg-deb -c dist/nexyra-passw_0.4.8_all.deb | grep nexyra-passw/
sudo apt install ./dist/nexyra-passw_0.4.8_all.deb
passw --help
nexyra-passw
```

### Offline requirements

The Rust binaries, app icon and launcher require no network connection at runtime. However, `.deb` **does not bundle every system library** required by graphical Debian/Ubuntu distributions or TPM (libc, Mesa/X11/Wayland, TPM2 TSS). Installing a file offline requires those dependencies already present or delivered from an offline OS repository. Linux TPM hardware must be accessible to the user; a library on disk is not sufficient for hardware enrollment.

### Portability ceiling

This is not suitable for Alpine Linux, non-`glibc` distros, 32-bit systems, RISC-V, or every historic Debian/Ubuntu release. Build against a declared minimum glibc baseline and test each supported distribution. Windows `.exe` and macOS `.dmg` remain separate products. Their cross-OS behavior is unverified until native CI and hardware tests pass.

### Security note

The universal launcher only selects a compiled binary. It does not share vaults with Nexyra Authenticator, change master-key derivation, disable TPM, or perform privilege escalation. Binary tests do not replace security audit.
