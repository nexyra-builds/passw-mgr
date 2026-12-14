# Nexyra v0.4 build-fix 1 — verification and troubleshooting

Date: December 14, 2026. Source ZIP updated from the previously delivered
`nexyra-passw-rust-native-v4-source.zip` (NOT the unrelated earlier archive
`Nexyra-Passw-Rust-Native-v0.4-SOURCE.zip`).

## Confirmed failure in user build log

The build stopped inside `tss-esapi-sys v0.6.0`, before compiling Nexyra,
because `pkg-config` could not find `tss2-sys` and specifically the file
`tss2-sys.pc`. This is a native library dependency, NOT a missing crates.io
Rust dependency. The `tss-esapi` 7.7.0 crate requires TPM2 TSS shared libraries.
The Debian/Ubuntu `libtss2-dev` package supplies the development headers and
pkg-config files. The build script now installs that package and checks
`tss2-sys`, `tss2-esys`, `tss2-mu`, and `tss2-tctildr` explicitly.

## File changes

- `scripts/bootstrap-linux.sh` **NEW**: apt-based installation of Ubuntu/Debian
  native build prerequisites, including TPM2 TSS, X11, Wayland, GL, and C tools;
  checks all four TSS pkg-config modules. Use sudo for apt only.
- `scripts/build-linux.sh` **NEW**: fail-fast compile, Cargo test, runtime-library
  presence checks, and packaging as the regular user. No package is produced
  if compilation or tests fail; creates Cargo.lock on first successful resolution.
- `scripts/package-linux.sh` **UPDATED**: refuses to package absent binaries and
  uses `dpkg-shlibdeps` on both binaries instead of hard-coding old TPM package
  names. Debian/Ubuntu current t64 package names differ from prior releases.
- `.github/workflows/native-build.yml` **UPDATED**: Linux runner invokes the same
  fail-fast local build path; test scope expanded to all targets for native jobs.
- `tests/e2e.rs` **NEW**: additional file-vault lifecycle, rotation, factor,
  and password generator integration test source.
- Documentation and SHA256 source manifest updated.

## GUI API verification

The pinned `eframe = 0.37.0` uses `eframe::App::ui(&mut Ui, &mut Frame)`,
NOT the older `App::update(&Context, &mut Frame)` API. The original
`src/gui.rs` was correctly using `ui` and is **left unchanged**. A suspected
API mismatch was retracted after consulting the version-specific documentation.

## How to build and test on Ubuntu / Debian

As your ordinary logged-in account (NOT sudo for Cargo):

```bash
bash scripts/build-linux.sh
```

This installs native apt dependencies through sudo, downloads Rust crates with
Cargo, compiles the two executables, runs tests and packages a Debian `.deb` if
all gates succeed. For staged operation:

```bash
bash scripts/bootstrap-linux.sh
pkg-config --modversion tss2-sys
cargo build --release --bins
cargo test --all-targets
bash scripts/package-linux.sh
```

If `PKG_CONFIG_PATH` is customized or the TSS libraries were manually installed
under `/usr/local`, it may need to include `/usr/local/lib/pkgconfig` and/or
`/usr/local/lib/x86_64-linux-gnu/pkgconfig`. Try the distro package first.

## Actual validation performed in this environment

**Passed:** archive extracted and source inspected, bash syntax checks for the
four packaging/build scripts, Python TOML parsing of Cargo/rust-toolchain,
PyYAML parse of GitHub Actions workflow, macOS plist parsing, and presence
of pinned Rust GUI API method / bootstrap pkg-config checks.

**Not possible:** No `cargo`/`rustc`, no crates registry connectivity, and no
native TPM in the authoring container. Therefore this version has **NOT** been
successfully compiled or executed here. It is incorrect to claim a guaranteed
100% compilation result, verified executables, production security, working
TPM/Secure Enclave, or installers. The updated scripts ensure you get a full
build-and-test result on your Ubuntu system, and the GitHub Actions workflow
still targets three native operating systems.

## Native runtime versus build dependencies

`libtss2-dev` is a *build* dependency and is not supposed to be bundled in the
installed `.deb`. The generated package declares shared-library requirements
using `dpkg-shlibdeps` on the build distribution (including t64 naming). An
offline install on another distro still requires compatible system libraries
present. The app is local/offline *at runtime*; Cargo resolution is online
unless the crate cache has been pre-vendored.

## Additional release blockers

Cargo.lock is not generated in this environment, and the source has not been
compiled or security audited. Windows and macOS native builds remain unverified.
Before distributing for real credentials, require a successful native build and
tests on each OS, a captured Cargo.lock, KDBX interoperability tests, hardware
recovery drills, secure package signing, and independent review.
