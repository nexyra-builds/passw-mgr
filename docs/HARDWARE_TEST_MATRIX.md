# Required physical platform test protocol (not executed)

For EACH platform, run every test against a throwaway vault and arbitrary test passwords. Record OS build, computer model, TPM/Enclave type, Rust toolchain, compiled binary SHA-256, signing identity and outcome.

| Test | Windows 11 TPM2 | Ubuntu 24.04 TPM2 | macOS Apple Silicon M1+ (macOS 12+) |
|---|---|---|---|
| Build both native Rust binaries | Pending | Pending | Pending, ARM64 ONLY |
| Create vault / backup factor | Pending | Pending | Pending |
| Enroll factor with same password+recovery key | Pending | Pending | Pending |
| Reject wrong master passphrase | Pending | Pending | Pending |
| Reject wrong or missing hardware | Pending | Pending | Pending |
| Hardware unwrap + master unlock | Pending | Pending | Pending |
| Verify OS user-presence prompt | **No Hello policy implemented** | **No PIN policy implemented** | Pending Touch ID / macOS password |
| Refuse hardware software fallback | Pending | Pending | Pending |
| Close / relaunch / OS reboot | Pending | Pending | Pending |
| Suspend/hibernate/unlock | Pending | Pending | Pending |
| Reset/revoke/destroy hardware key, recover from file | Pending | Pending | Pending |
| Verify sealed-object old backup replay behavior | N/A persisted key | **Known risk** | N/A nonexportable key |
| Tampered hardware metadata | Pending | Pending | Pending |
| Denied operating-system credentials | N/A absent policy | N/A absent policy | Pending |
| Offline installer on clean OS | Pending | Pending, dependencies preinstalled | Pending signed/notarized |
| Desktop copy/rotate/delete/recovery | Pending | Pending | Pending |

**Release blocker:** This matrix is entirely pending. Changing the text to Passed without real logs is prohibited. An independent auditor must review the combined hardware factor semantics, not just run successful unlocks.

## Optional-device test cases (mandatory for release acceptance)

- macOS ARM64 without an enrolled Secure Enclave key: vault unlock using master passphrase + external recovery key-file must work; failed optional enrollment must preserve existing vault contents and recovery path.
- macOS ARM64 with Secure Enclave enrollment: test OS user-presence consent, rejection, reboot and key revocation on a **physical** M1+ computer; hosted CI is not hardware proof.
- Linux/Windows without a physical TPM: vault initialization, key-file unlock, generator, rotation, deletion and backups must continue working. Hardware enrollment must fail closed (not fall back to a fake software TPM).
- Linux package runtime libraries (TSS2) must be tested separately from physical TPM absence: a TPM-free machine can still require TSS2 shared libraries to launch the TPM-enabled binary.
- Verify macOS DMG binaries are **arm64 only** using `lipo -archs` and there is no Rosetta/x86_64 fallback.
