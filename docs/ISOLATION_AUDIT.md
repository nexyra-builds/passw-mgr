# Nexyra Passw ↔ Nexyra Authenticator isolation change review (v0.4.2)

**Scope:** Code change and static review of this Passw repository on December 14, 2026. This is not an independent security audit or a claim that the Authenticator's source was inspected. Native compilation and testing against actual Windows, macOS and Linux accounts remain outstanding in this environment.

## Application security boundary

- Passw GUI and CLI use `src/isolation.rs` with app ID `com.nexyra.passw` and data directory name `nexyra-passw`.
- The Passw GUI's vault filename is read-only and is always resolved by `default_db()`; no user-supplied path to an Authenticator database is accepted.
- The CLI rejects any `--db` option outside the Passw-only `vault/` directory; it accepts only direct `.kdbx` filenames, with no `..` traversal.
- `src/lib.rs` uses the isolated OS data directory and **does not fall back to the current working directory**.
- `src/lib.rs` places encrypted backup generations in `nexyra-passw/backups/`, not alongside arbitrary `nexyra/` files; `src/hardware.rs` stores enrollment metadata in `nexyra-passw/hardware/` with the vault path hash in its filename.
- File-backed hardware factor payload binding is now domain-separated by `com.nexyra.passw.hardware.factor.path.binding.v2`, and the TPM/Enclave key namespaces are Passw-specific.
- Recovery factors cannot be automatically generated or read from managed Passw, known legacy shared Nexyra, or known Authenticator data/config/cache folders. User-selected recovery media must be a separate path.
- Storage directories are checked for symlink redirection; Windows reparse point checks are added for the managed directories. New Unix app-owned directories use mode 0700, files mode 0600.
- No Authenticator APIs, socket connections, shared IPC protocols, combined encrypted datastore, TOTP API calls, or shared OS keyring item names were added.

## Operating system mapping

| OS | Passw vault | Hardware factor namespace | Packaging app ID |
|---|---|---|---|
| Windows | `%LOCALAPPDATA%\\nexyra-passw\\vault\\passw.kdbx` | `com.nexyra.passw.tpm.<random>` via Microsoft CNG TPM provider; enrollment JSON under Passw data root | NSIS install directory `Program Files\\Nexyra Passw`; independent registry uninstall entry and `Nexyra Passw` Start Menu folder |
| Linux | `${XDG_DATA_HOME:-$HOME/.local/share}/nexyra-passw/vault/passw.kdbx` | Local TPM2 sealed blob only in Passw's hardware directory; no TPM key shared with Authenticator | `nexyra-passw` dpkg package and desktop file |
| macOS | `~/Library/Application Support/nexyra-passw/vault/passw.kdbx` (unsandboxed build) | `com.nexyra.passw.enclave.<random>` Secure Enclave key label; default Keychain group derived from signed `com.nexyra.passw` app ID | `CFBundleIdentifier=com.nexyra.passw`; no shared App Groups or keychain-access-groups entitlement |

`dirs::data_local_dir()` selects these platform roots, not a hard-coded environment variable that ignores OS conventions. Linux honors `XDG_DATA_HOME` if set. The macOS path is the unsandboxed application's path; enabling an app sandbox changes path resolution and CLI/Keychain compatibility requirements.

## Migration safety

1. **No automatic migration.** The previous release's `.../nexyra/passw.kdbx` remains untouched. The Authenticator store is never inspected.
2. If an earlier file really belongs to Passw, manually copy **only that encrypted vault** into `nexyra-passw/vault/passw.kdbx` using a trusted local file manager, after preserving its original.
3. Unlock the copied KDBX using the original master password and original external factor file. Do not use the original hardware enrollment metadata: it was path-bound, and the domain-separation tag changed.
4. Re-enroll Passw's hardware second factor using the recovered external factor file. Verify unlock, rotation and backup before discontinuing any old Passw installation. Do not delete anything from Authenticator.
5. Hardware enrollment is device-specific and separate from the portable KDBX recovery factors.

## Coverage / release acceptance

| Check | State |
|---|---|
| Default data directory changed to Passw-only | Updated in Rust source |
| GUI vault path immutable | Updated in Rust source |
| CLI override restricted to Passw directory | Updated in Rust source |
| Backups and hardware enrollment moved into Passw namespace | Updated in Rust source |
| Separate CNG key, Secure Enclave key, Linux TPM object binding | Namespaced in Rust source |
| Linux file permissions and symlink controls | Source-reviewed; runtime verification needed |
| Windows directory junction protection | Added; requires real NTFS tests |
| macOS Keychain signing identity and separate default access group | Configured by distinct app bundle ID; needs signed native test |
| No read or mutation of existing Authenticator files | No Authenticator file operations in Passw code; independent Authenticator implementation was not reviewed |
| `cargo test --all-targets` on Linux/Windows/macOS | **Not executed here** |
| Native sandbox/OS-level mandatory app isolation | **Not implemented** |
| Third-party independent security audit | **Not completed** |

### Important security limitation

Separate storage paths, separate cryptographic keys and distinct Keychain/TPM labels prevent **accidental data sharing**, but do **not** establish hostile-process isolation against another application running under the same OS account. On Windows and Linux, standard per-user files remain readable by other software with that user's authority. On unsandboxed macOS, the same applies to ordinary files. App Sandbox, AppContainer, Flatpak permissions, account separation or equivalent restrictions require an additional deployment/security engineering pass. Nothing here establishes an independent audit, enterprise certification, or physical TPM/Enclave qualification.
