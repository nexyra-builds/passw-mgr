# Nexyra Linux TPM2 build dependency fix

## Observed problem

`tss-esapi-sys v0.6.0` failed in its custom build script with:

```
Failed to find tss2-sys library.
Package 'tss2-sys' was not found in the pkg-config search path.
```

The missing file is a **native system development package**, not a Rust crate:

**Ubuntu/Debian package:** `libtss2-dev` (provides `tss2-sys.pc`, `tss2-esys.pc`, `tss2-mu.pc`, and `tss2-tctildr.pc`).

**Verified in official files:**
- https://packages.ubuntu.com/noble/all/libtss2-dev/filelist
- https://packages.ubuntu.com/jammy/amd64/libtss2-dev/filelist
- https://packages.debian.org/sid/amd64/libtss2-dev/filelist
- https://docs.rs/crate/tss-esapi-sys/0.6.0/source/build.rs

The exact `tss-esapi-sys 0.6.0` build script requests TSS2 library versions **>=2.4.6**. Debian/Ubuntu use `/usr/lib/<multiarch>/pkgconfig/tss2-sys.pc` for the `.pc` file. The failure is expected on a machine lacking `libtss2-dev`, even when Rust dependencies have downloaded successfully.

## Recommended one-command build

From the extracted project directory, using your normal (non-root) account:

```bash
bash scripts/build-linux.sh
```

It installs the required native packages using `sudo apt-get`, adds the native pkg-config paths in the Cargo build shell, checks all four modules and their versions, then compiles, tests, and packages. It aborts on any failure.

If you prefer installing dependencies separately:

```bash
sudo apt-get update
sudo apt-get install --reinstall -y libtss2-dev pkg-config dpkg-dev
bash scripts/doctor-linux.sh
bash scripts/build-linux.sh --skip-bootstrap
```

If the package is installed but Cargo still does not see it:

```bash
export PKG_CONFIG_PATH="/usr/lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH)/pkgconfig:${PKG_CONFIG_PATH:-}"
for lib in tss2-sys tss2-esys tss2-mu tss2-tctildr; do
    pkg-config --modversion "$lib" || exit 1
done
```

If any check still fails, inspect `dpkg -L libtss2-dev | grep tss2-sys.pc`, `PKG_CONFIG_LIBDIR`, and `PKG_CONFIG_SYSROOT_DIR`. An overridden `PKG_CONFIG_LIBDIR` can hide the default directory; the build script explicitly adds the native multiarch path via `PKG_CONFIG_PATH`. **Do not create an empty or fake .pc file.**

## Why the previous ZIP did not resolve this reliably

The preceding package *did* list `libtss2-dev` in `bootstrap-linux.sh`, but calling `cargo build --release --bins` directly never executes that script. The original error log also contained an unconditional `; bash scripts/package-linux.sh`, which attempted to package an executable even after compilation failed. The updated workflow makes preflight explicit; `build-linux.sh` is the supported entry point and exits immediately on failure.

## Remaining limitations

This patch addresses the verified missing-system-package error only. It does **not** prove that the Rust application compiles or that native TPM hardware operations succeed. A `.deb` built this way may depend on distro-managed shared libraries; it is **not** a fully self-contained installer. No Rust compiler or physical TPM was available for a complete build/hardware test in the patch environment.
