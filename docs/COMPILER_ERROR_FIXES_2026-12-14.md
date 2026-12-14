# Rust compiler fixes — source patch v0.4.1 (2026-12-14)

## User-provided evidence

The first real TPM-enabled Rust build (Ubuntu) passed the earlier `tss2-sys` native
library detection issue and surfaced seven Rust errors. This patch changes **source
code**, not just the bootstrap script.

| Compiler diagnostic | Fix | File |
|---|---|---|
| `E0599 Private::as_bytes` | Use TPM crate's `Private::bytes()` accessor. | `src/hardware/linux.rs` |
| `E0308 argon2::Version` | Align direct `argon2` dependency with KDBX library's 0.6.0 instead of 0.5.3. | `Cargo.toml` |
| `E0277` twice, closure `?` | Replace invalid bool-to-tuple `then` with an `if` inside `filter_map` returning `Option<(SystemTime, PathBuf)>`. | `src/lib.rs` |
| `E0716` | Hold `root_mut()` binding while adding and populating the entry. | `src/lib.rs` |
| `E0515` twice | Keep pending-rotation lookups scoped to borrowed entry, and copy the secret into a `Zeroizing<String>` before modifying. | `src/lib.rs` |
| Warning: unused `OsRng/RngCore` | Move imports into their test module. | `src/hardware.rs` |
| Warning: unnecessary `mut` | Remove unused mutability from factor file handle. | `src/lib.rs` |

### Build on Ubuntu/Debian

Run from the extracted project root:

```bash
bash build-linux.sh
```

Or for faster *compilation diagnostics only*, after prerequisites have been installed:

```bash
cargo check --all-targets --features linux-tpm
```

The full wrapper builds with `--release`, runs all tests, and packages a Debian
installer **only if all preceding steps succeed**. The expected version is 0.4.1.

### Verification completed here

- Compared all patch contexts with the supplied v0.4 source.
- Verified exact replacement targets and patched source structure by static checks.
- Performed Bash syntax checks and validated Cargo.toml TOML.
- Created a new ZIP and verified its CRC integrity.

### Verification **not** completed here

**Full Cargo compilation and tests could not run:** the project generation
environment does not have `cargo`/`rustc` and cannot download the toolchain.
This patch addresses the errors **shown in the supplied log**, but a new compiler
run can reveal additional errors in code that wasn't compiled earlier. No claim
of successful runtime TPM operation, production readiness, or audited security
is made. The project may have further bugs and should not yet be used for important
credentials.
