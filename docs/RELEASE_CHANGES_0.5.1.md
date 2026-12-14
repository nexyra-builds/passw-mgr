# Nexyra Passw v0.5.1 — Recovery setup screen fix

## Observed defect
The GUI displayed **Operation failed: vault already exists** while still showing **CREATE YOUR PRIVATE VAULT**. The screenshot's recovery location was `/home/linux/Documents/keys`, which appears to be a directory rather than a filename. In v0.5.0, `create_factor_file` returned the **vault** `Exists` error whenever any filesystem object existed at the recovery-key location, including a directory. The vault might not have been created at all.

## Corrected behavior
- If the user selects an existing real directory as a new recovery-key destination, Nexyra creates a new file called `nexyra-passw-recovery.key` inside it (never overwrites existing data).
- If a recovery key file already exists, creation aborts with **recovery key file already exists**, NOT **vault already exists**.
- Symlinks/unsupported file types are rejected; there is no unsafe overwrite or migration.
- The GUI displays the exact path to the generated key file and tells the user to back it up offline.
- The CLI `passw init --create-factor` and `passw change-factor --create-factor` use the same shared Rust helper on Windows, Linux and macOS.
- Existing key-file locations are still required when unlocking; a folder cannot unlock an existing vault.
- The vault store, KDBX4 encryption and app isolation are unchanged. **No existing password database or key file is deleted or migrated.**

## Test coverage added
`cargo test --all-targets --features linux-tpm` includes unit tests for existing-folder resolution and no-overwrite behavior. Run equivalent `cargo test --all-targets` on Windows and Apple Silicon macOS. The code has *not* been compiled or run in this environment; physical hardware tests and independent auditing are still outstanding.

## Ubuntu local rebuild
```bash
bash build-linux.sh
sudo apt install ./dist/nexyra-passw_0.5.1_amd64.deb
```

If the key is saved in `/home/linux/Documents/keys`, the generated recovery file will be `/home/linux/Documents/keys/nexyra-passw-recovery.key`, provided no file already exists there. Keep a second copy off the computer. If a vault exists from a previous successful initialization, select that **existing key file** on the UNLOCK screen; never generate a replacement key for the same vault.
