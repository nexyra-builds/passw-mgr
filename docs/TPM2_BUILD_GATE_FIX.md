# Linux TPM build: repeated `tss2-sys` errors — 2026-12-14

## Root cause observed

The `tss-esapi-sys v0.6.0` crate calls `pkg-config` to locate four TPM2-TSS
libraries (including `tss2-sys >= 2.4.6`). It **cannot compile its Linux
backend until the native development package is installed**.

The reported log shows a subsequent error from `scripts/package-linux.sh`:
`ERROR: target/release/nexyra-passw missing. Run 'bash scripts/build-linux.sh'`.
That message means packaging was invoked despite Cargo failing. In the
previous ZIP, `scripts/build-linux.sh` has `set -e` and **cannot** reach the
package step after Cargo fails. The evidence therefore strongly suggests the
manual command `cargo build --release --bins; bash scripts/package-linux.sh`
was run instead of the supported script.

## What changed in this archive

1. `tss-esapi` is now an **optional** dependency enabled by feature `linux-tpm`.
   A plain `cargo build` does **not** link TPM2-TSS. This is a
   *software-only development build*, and hardware enrollment/unlock will
   explicitly report that the TPM backend was not compiled.
2. `build-linux.sh` invokes `scripts/build-linux.sh`, which installs Debian/
   Ubuntu native dependencies, verifies all four modules, and then uses
   `cargo build --release --bins --locked --features linux-tpm`.
3. Packaging now checks a SHA-256 marker of the binaries produced by the
   successful TPM-enabled build/tests. Direct or stale builds cannot be
   packaged as a TPM-capable Linux release through these scripts.
4. The environment helper now puts the directory actually installed by
   `libtss2-dev` first in `PKG_CONFIG_PATH`.

## Supported command (run as normal user)

```bash
bash build-linux.sh
```

Do **not** use `sudo cargo build` or chain commands with `;`.
`bash build-linux.sh` installs required Ubuntu/Debian system packages via sudo
and fails **before Cargo** if the TPM developer libraries are still missing.

To verify the machine without building:

```bash
bash scripts/doctor-linux.sh
```

If the doctor fails, run:

```bash
sudo apt-get update
sudo apt-get install -y --reinstall libtss2-dev pkg-config
dpkg-query -L libtss2-dev | grep 'tss2-sys.pc'
pkg-config --modversion tss2-sys
```

If the library is installed but still undiscoverable, inspect
`PKG_CONFIG_PATH`, `PKG_CONFIG_LIBDIR`, `PKG_CONFIG_SYSROOT_DIR`, and whether
Cargo was started with `sudo` or from a stale extracted directory. Do not
fabricate a `.pc` file.

## Build modes

| Command | TPM backend | `.deb` package? |
|---|---|---|
| `cargo build --release --bins` | **Disabled** | Blocked by package gate |
| `bash build-linux.sh` | **Enabled** (requires TPM2-TSS development package) | Built only after tests pass |

**This is not a verified Rust compile.** The build machine running this report
has no Cargo or native TPM libraries; only shell/config and negative
packaging-gate checks could be executed. The default, TPM-enabled, Windows,
and macOS builds remain to be compiled and tested on real supported hosts.
A functional TPM chip is not needed to compile the Linux binding, but it is
needed to test enrollment and unlocking.
