# Nexyra v0.4 — First-party source security assessment

**Assessor:** development author (first-party analysis). **Date:** 2026-12-14. **Status:** PRELIMINARY, NOT INDEPENDENT, NOT A CERTIFICATION, NOT A PENETRATION TEST. Native compilation, KDBX interoperability, fuzzing, TPM/Enclave tests and hostile-host tests were **not performed** in the creation environment. This report records code intent, hazards and required follow-up; it cannot establish KeePassXC-equivalent assurance.

## Security boundary map

Master passphrase (`rpassword` in CLI or masked GUI input) + independent random 32-byte factor file → KeePass KDBX `DatabaseKey` composite-key construction → KDBX4.1 Argon2id (64 MiB × 3 iterations; developer-set constant, not calibrated) → KDBX4 encrypted/authenticated blocks (AES-256-CBC + keyed HMAC) → protected credential entries. In hardware mode, the master is still entered, but a TPM/Enclave wrapper locally retrieves **the 32-byte factor**. The key file MUST remain available as offline recovery after device loss.

Application never syncs, uploads or phones home. Opened vault entry contents are in desktop-process memory, so a hostile same-user OS cannot be stopped by application-layer encryption.

## Source control mapping (development claims only)

| Control | Evidence in source | Confidence | Release qualification |
|---|---|---|---|
| KDBX4/Argon2id/AES-256 | `src/lib.rs` (`Session::create`, `read_database`, `persist`) | Architecturally supported by `kplib`; uncompiled | Verify against KeePassXC 2.8 and corrupted-file vectors |
| Two actual factors | `DatabaseKey::with_password` + `.with_keyfile`; key file is 32 CSPRNG bytes | Architecturally sound; untested | Cross-implementation key-file semantics, wrong-factor tests |
| Safe saves | Same-directory stage, `sync_all`, independent read-back, backup, rename, locks | Designed, not crash tested | Kill/power-fail, symlink/race, fsync testing |
| Bounded KDF/header | `src/preflight.rs`, 16 MiB vault / 128 KiB header max, Argon2id-cost caps | Review pending | Parser fuzzing; Unicode / giant entry corpus |
| Windows TPM | `src/hardware/windows.rs`: CNG PCP RSA-OAEP-SHA256 non-exportable persisted key | Native CNG calls written in Rust; uncompiled | Physical TPM + Windows Hello/PIN policy review |
| Linux TPM | `src/hardware/linux.rs`: `tss-esapi`, `/dev/tpmrm0`, sealed KeyedHash object | Native Rust source, uncompiled | Physical TPM2 and actual sealing / object-replay tests |
| macOS Secure Enclave | `src/hardware/macos.rs`: P-256 ECIES, Security.framework Keychain `userPresence` | Native Rust source, uncompiled | Code signing, Touch ID/OS password prompt, Apple Silicon M1+ only |
| Recovery | Durable factor file; all wrapped factors are optional to unlock portable vault | Designed; no physical loss tests | Offline recovery with second device and TPM reset |
| Generator | `generate_password` uses OS RNG and unbiased rejection sampling, 94 ASCII symbols; 39 chars inclusive newline | Code inspected; unexecuted | Property and statistical tests |
| Masked retrieval and native clipboard | `src/gui.rs` renders fixed bullet mask, copies original secret, clears by SHA-256 equality after 15 seconds | Code inspected; unexecuted | Test Windows, Wayland, X11, macOS and clipboard managers |
| Rotation / deletion | `begin_rotation`, `finish_rotation`, `delete`, key changes | Coded, unexecuted | Crash and backup recovery tests |
| Inactivity lock | GUI drops decrypted Session after five minutes without GUI input | Coded, not verified | Inspect memory after lock; suspend/hibernate tests |
| Independent audit | None | **NOT DONE** | External reviewer required |
| Installers | Scripts and CI only | **NO BINARIES BUILT** | Native test/installer artifact checks required |

## First-party findings — ranked by deployment risk

1. **CRITICAL (release block): Native application has never passed compiler, link or real OS tests.** Exact source is not a proven build. GitHub Actions workflow is a proposed native test mechanism, not a successful CI record.
2. **CRITICAL (release block): Independent audit absent.** KeePassXC's independent reviews apply to KeePassXC, not this new Rust code and its third-party KDBX implementation.
3. **HIGH: Windows Hello not enforced.** Microsoft Platform Crypto Provider binds RSA private-key material to TPM but does not itself require the interactive user's presence. Mac uses `userPresence`, Linux TPM2 implementation has neither a PIN nor a PCR/NV authorization policy. The master password remains mandatory, so this is still an additional cryptographic factor against offline stolen-vault attackers, but not equivalent to universal OS-biometric MFA.
4. **HIGH: TPM backup/replay and rollback.** Linux sealed objects can be serialized. Deleting local metadata is not cryptographic invalidation of an archived sealed blob. Rotating the key-file component AND rewriting the KDBX is required for true factor revocation, and historical KDBX copies are inherently replayable.
5. **HIGH: macOS access-control and signing requirements need real Keychain tests.** Secure Enclave keys and user-presence policies can fail without the expected signer, app identity, hardware and OS version. Apple Silicon status detection is only an approximation; enrollment on a physical Apple Silicon Mac is the real availability test. Intel Macs are out of release scope.
6. **HIGH: Rust `kplib` KDBX writing is not covered by the KeePassXC independent audit.** Format creation/import, KDF, HMAC protection, key-file compatibility, attachments and corrupted KDBX handling need cross-implementation test vectors and parser fuzzing.
7. **HIGH: `Cargo.lock` is missing until dependency resolution runs on a Rust-enabled machine.** Pin resolved crates and run RustSec advisories, license review and provenance checks before any release. Never treat a fresh unpinned dependency graph as enterprise supply-chain reproducibility.
8. **HIGH: Linux offline installer portability is limited.** The `.deb` needs OS-provided shared graphics/TPM libraries. A self-contained installer across arbitrary distributions/versions is not implemented.
9. **MEDIUM: Memory hygiene is best-effort.** Master entry buffers are explicitly zeroized; decrypted database, UI, clipboard and native library allocations may retain secrets in memory beyond a lock. Disable OS crash dumps / hibernation depending on the host threat model and test with sanitizers/instrumentation.
10. **MEDIUM: Clipboard clearing is best effort.** A clipboard manager/history, OS sync service or malicious process can capture a copied secret. The GUI avoids clearing user clipboard content that changed after Nexyra's copy; this does not erase clipboard history.
11. **MEDIUM: Deleting credentials does not purge encrypted generation backups.** Backups are intentionally retained to prevent data-loss. Provide an explicit documented backup lifecycle and secure snapshot lifecycle.
12. **MEDIUM: No automatic domain-to-credential matching protection.** The URL/alias is user-provided. Retrieval displays the exact stored URL. A future browser extension would introduce substantial IPC and phishing attack surface.
13. **MEDIUM: Unix mode hardening is incomplete across all path components and races.** The code uses O_NOFOLLOW on files and owner-only vault directories but does not fully protect parent-directory TOCTOU, symlink swaps in every save path and shared-mounted filesystems.
14. **MEDIUM: Code signing missing.** Windows setup Authenticode signing and Mac Developer ID + notarization have not been completed. Unsigned artifacts are for controlled development tests only.

## Mandatory independent validation before production

* Use exact, reproducible Rust toolchain and committed `Cargo.lock`; `cargo fmt`, `cargo clippy`, `cargo test`, `cargo audit`, license/policy review, SBOM.
* Verify format interoperability: a vault written by Nexyra must open in KeePassXC 2.8 with the *same* passphrase and 32-byte key file; edits written by KeePassXC must reopen in Nexyra. Test Argon2id, Unicode, attachments, empty database, key-file migration, passwords with literal newline, corrupted blocks, tampered KDF/header and oversized input.
* Fuzz the KDBX input/preflight with targeted coverage; random byte corruption should cause a clean error, no panic, allocation explosion or partial overwrite.
* Power-loss simulation during each step of stage, backup, sync, rename; verify most recent valid generation and lock ownership.
* On real hardware (not hosted CI emulators), exercise device presence/absence, key enrollment, unlock, removal, hardware theft, TPM reset, Windows Hello vs TPM-only, macOS Touch ID/OS password, Linux user permission, recovery key-file storage and restoration.
* Adversarial same-user memory scraping, ptrace, crash dump, clipboard history, compromised browser and file-system snapshot tests.
* Obtain written independent auditor signoff with full source/build hashes, threat model, critical/high findings resolved, reviewed packaged binaries and platform-specific test logs.

## Non-goals for this development snapshot

No cloud sync, no third-party browser extension, no auto-type, no OAuth login, no local password API service, no keystroke capture, no app telemetry. Their omission intentionally reduces the unlocked-vault attack surface.
