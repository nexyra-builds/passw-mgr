# Changes in v0.5.2 — Guided first run

- New first-run wizard (welcome, master password, independent recovery backup, device protection, finish).
- No algorithm names, vault paths or manually typed key paths on ordinary screens.
- OS-native save/open dialogs for independent recovery material.
- Linux TPM detection reports missing device, permission denied or connection failure instead of only false.
- Optional, **explicit** user-initiated OS-managed TPM permission request using Linux PolicyKit (`pkexec`); never acquires or stores the user's OS credentials. No `sudo` password-manager process.
- Optional Windows TPM 2.0 and Apple Secure Enclave paths unchanged (native hardware testing still required).
- 20-minute inactivity vault lock, 15-second conditional clipboard clearing retained.
- Same native Rust GUI, matte theme, Nexyra-brand assets and Montserrat fonts.
- Separate Nexyra Passw vaults/recovery/hardware metadata; no Authenticator datastore sharing.
- Maintains portable `.deb` build and native Windows/macOS packaging workflows.
