# v0.4.8 Linux packaging patch — validation record

This package is the existing Nexyra v0.4.8 Rust-native source with **two Linux packaging corrections**: the `dpkg-shlibdeps` staging fix and a separate conventional AMD64 `.deb` packager. Windows and macOS application source and installer workflows are unchanged.

## What was verified here

- Bash `-n` syntax validation of every included `.sh` script.
- The AMD64 packager created a structurally valid `Architecture: amd64` `.deb` from temporary **non-Nexyra** x86-64 ELF fixtures, including a desktop launcher, CLI executable path, icon, and license-file path.
- `dpkg-deb --field` reported the expected architecture, version, and test dependency manifest.
- A negative test with an `arm64` architecture marker was rejected before packaging.
- Temporary binaries, test license and the fixture `.deb` were removed before this source ZIP was built.
- Validated the `dpkg-shlibdeps` invocation now points to the `debian/nexyra-passw/usr/bin/` staging tree instead of binaries outside it. **Not** dynamically verified against a real Nexyra binary or the target Ubuntu host's library database.

## Not verified here

No Cargo compilation, Nexyra runtime test, real native `.deb` creation, Windows `.exe` creation, macOS `.dmg` creation, or hardware-security testing was performed. The environment lacks a Rust toolchain and is not the user's Ubuntu host. The packaging fixture test does **not** prove application functionality or eliminate other `dpkg-shlibdeps` warnings, such as `libc6` diversions caused by a particular host's filesystem/package setup.

## Intended user commands (on supported x86-64 Debian/Ubuntu)

```bash
bash build-linux.sh
# Generates dist/nexyra-passw_0.4.8_amd64.deb if compilation and tests pass.

# If you already have dist/linux-bin/amd64/ from a successful build:
bash scripts/package-amd64-linux.sh

dpkg-deb --field dist/nexyra-passw_0.4.8_amd64.deb Architecture Depends
```

The custom multi-CPU CI artifact remains `nexyra-passw_0.4.8_all.deb` and requires **both** real AMD64 and ARM64 build outputs. The local Intel/AMD64 installer is a distinct, conventional package.
