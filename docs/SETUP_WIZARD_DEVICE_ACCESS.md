# Nexyra Passw v0.5.2 — Guided setup and device access

## What changed

The first-run experience is **Welcome → Master Password → Recovery Backup → Device Protection → Finish**. The GUI uses the OS-native file selection dialog to choose where to save the newly generated independent recovery key; there is no filesystem-path text field. Never place the only recovery backup beside the vault. The actual key material is generated with the OS cryptographic RNG. Nexyra Passw stays completely separate from Nexyra Authenticator's datastore, OS credentials and recovery process.

After setup, the app shows only the master-password field and a simple Unlock action. Device-backed factors can be used without selecting a backup file every time; recovery mode uses the OS file picker. The main UI does **not** expose KDBX file paths, Argon2id, AES, cryptographic algorithm choices or device node names. Credentials remain masked; generation and staged rotation automatically copy the secret to the native clipboard, which is cleared after 15 seconds if unmodified. Deletion remains confirmed and rotation is two-phase. The active vault locks after **20 minutes** without app interaction.

## Linux TPM permission recovery

The TPM 2.0 API is different from the Authenticator app's OS keyring API. TPM availability is inspected without modifying the device. Distinct diagnostics are surfaced for a missing device, denied OS permissions, and failed TPM transport. If permission is denied, **ENABLE DEVICE ACCESS…** requests authorization through the operating system using `pkexec` (if installed). The app only grants access to the logged-in user via the device's existing `tss` or `tpm` group; it never asks for or stores the Linux account password, changes TPM device permissions globally, uses a shell, invokes `sudo`, or runs Nexyra as root. This change requires an explicit click and an OS-native authentication dialog. A logout and login is normally required before the new group membership takes effect.

If the device is managed by a nonstandard group or policy, the app refuses to change it and directs the user to a system administrator. The wizard permits safe completion using the independent recovery factor if TPM setup cannot complete; it never silently treats a software keyring as TPM hardware protection.

The direct TPM method uses the Linux resource-manager device `/dev/tpmrm0`. Linux group access is normally controlled by the OS/udev package, not by the application. This OS permission grant is **not** the same as an interactive OS authentication requirement for every TPM operation: if the access policy allows other processes under the same user, the TPM alone does not prove recent user presence. Windows CNG and macOS Secure Enclave use their platform APIs; only macOS enrollment explicitly requests user presence by its key access policy.

## A security distinction confirmed from the Authenticator assessment

The December 5, 2026 Nexyra Authenticator assessment describes an OS credential store containing a random vault secret. The available assessment does **not** establish that the Authenticator used TPM sealing or Secure Enclave non-exportability. The other application's source archive was not provided or located, so no line-by-line source comparison was possible. This implementation does **not** read or migrate the Authenticator's data.

## Build checks

Ubuntu x86-64 release: `bash build-linux.sh` (compiles with `linux-tpm` feature, tests, creates a local AMD64 `.deb`). The Windows and Apple Silicon macOS code continues to build with the project's native CI packaging. An installed system TPM is required for functional hardware testing; normal Rust compilation alone cannot prove that authorization, sealing, unsealing and recovery work.

## Production limitations

- Native Rust compilation, actual TPM enrollment and unlock, Windows Hello and Apple Secure Enclave testing have not been performed in the authoring environment.
- This is NOT a completed independent security audit, enterprise attestation or signing process.
- OS dialogs and OS security policies may differ by Linux desktop; `pkexec` may be unavailable. A failed authorization operation leaves the current vault and recovery backup unchanged.
- Re-enrolling or removing hardware access must not delete a user's recovery backup. The OS account password must never be gathered in the Nexyra UI.
- Hardware-key operations during cold unlock use the host's security APIs and cannot protect against a compromised signed-in host.

## Distinguish initial OS permission from future vault unlocks

On Linux, the OS's PolicyKit authentication dialog may request the local **administrator** credential to authorize adding the current user to the TPM device-access group. This is a one-time permission change, not a TPM authorization value, not a Nexyra login, and not a per-unlock authentication requirement. The app never collects the Linux login password directly; `pkexec` executes only the system `usermod` executable with a validated `tss`/`tpm` group and the current OS login name. The GUI is **never** run as root. A new login session is normally required for group membership to become active. Policies can forbid this action; it must fail safely.

On macOS, a Secure Enclave access-controlled private key can trigger the native Touch ID / local password dialog at use time. On Windows, using the TPM-backed Platform Crypto Provider does *not*, by itself, enforce a Windows Hello/PIN prompt for every use; that is a separate release requirement if desired. No platform should pretend a login prompt occurred unless the OS actually displayed one.

The hardware permission code intentionally limits requests to `/dev/tpmrm0` character devices whose group has read/write access, for either the `tss` or `tpm` group. It does not modify `udev`, global device permissions, sudoers, or group membership without a user click and OS authorization.
