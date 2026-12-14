//! Passw-only storage identity and path policy.
//! Both binaries share this single policy; neither reads Authenticator stores.
//! This is namespace separation, NOT an OS sandbox against same-user malware.
use crate::VaultError;
use std::{fs, io, path::{Component, Path, PathBuf}};

pub const APP_IDENTIFIER: &str = "com.nexyra.passw";
pub const APP_DIR_NAME: &str = "nexyra-passw";

/// OS data-local location: XDG_DATA_HOME on Linux, LocalAppData on Windows,
/// and ~/Library/Application Support on macOS. Never fall back to '.' or /tmp.
pub fn data_root() -> Result<PathBuf, VaultError> {
    let base = dirs::data_local_dir().ok_or(VaultError::Input("OS local application-data directory unavailable"))?;
    if !base.is_absolute() {
        return Err(VaultError::Input("OS local application-data path must be absolute"));
    }
    Ok(base.join(APP_DIR_NAME))
}

pub fn vault_dir() -> Result<PathBuf, VaultError> { Ok(data_root()?.join("vault")) }
pub fn default_database() -> Result<PathBuf, VaultError> {
    Ok(vault_dir()?.join("passw.kdbx"))
}
pub fn hardware_dir() -> Result<PathBuf, VaultError> { Ok(data_root()?.join("hardware")) }
pub fn config_dir() -> Result<PathBuf, VaultError> {
    Ok(dirs::config_local_dir()
        .ok_or(VaultError::Input("OS configuration directory unavailable"))?
        .join(APP_DIR_NAME))
}
pub fn cache_dir() -> Result<PathBuf, VaultError> {
    Ok(dirs::cache_dir()
        .ok_or(VaultError::Input("OS cache directory unavailable"))?
        .join(APP_DIR_NAME))
}

/// Prevent an owned storage component from being redirected through a symlink
/// (or a directory-reparse point when the OS exposes it as a symlink).
pub(crate) fn verify_owned_directory(path: &Path) -> Result<(), VaultError> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.file_type().is_symlink() || !info.file_type().is_dir() =>
            Err(VaultError::Input("Passw storage directory must be a real directory, not a link")),
        #[cfg(windows)]
        Ok(info) if {
            use std::os::windows::fs::MetadataExt;
            // Windows junctions and other directory reparse points are not
            // necessarily reported as symlinks by Rust's FileType.
            info.file_attributes() & 0x0000_0400 != 0
        } => Err(VaultError::Input("Passw storage cannot use a Windows directory junction")),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(VaultError::Io(e)),
    }
}

pub(crate) fn validate_vault_in_root(root: &Path, requested: &Path) -> Result<(), VaultError> {
    let allowed = root.join("vault");
    if !requested.is_absolute()
        || requested.parent() != Some(allowed.as_path())
        || requested.extension().and_then(|v| v.to_str()) != Some("kdbx")
        || requested.file_name().and_then(|v| v.to_str()).map_or(true, |name| name.is_empty())
        || requested.components().any(|p| matches!(p, Component::ParentDir | Component::CurDir))
    {
        return Err(VaultError::Input("vault must be a .kdbx inside Nexyra Passw's own vault directory"));
    }
    verify_owned_directory(root)?;
    verify_owned_directory(&allowed)?;
    Ok(())
}

/// Applies to BOTH desktop and CLI. There is deliberately no path override
/// enabling either binary to open the Authenticator's database by accident.
pub fn validate_vault_path(path: &Path) -> Result<(), VaultError> {
    validate_vault_in_root(&data_root()?, path)
}

pub fn is_managed_vault(path: &Path) -> bool {
    vault_dir().map(|v| path.parent() == Some(v.as_path())).unwrap_or(false)
}

pub fn backup_dir_for(path: &Path) -> Result<PathBuf, VaultError> {
    if is_managed_vault(path) {
        Ok(data_root()?.join("backups"))
    } else {
        // Low-level library test/import paths outside the application are kept
        // wholly separate from the user's managed default vault.
        Ok(path.parent().ok_or(VaultError::Input("vault needs a parent"))?.join("backups"))
    }
}

pub fn hardware_metadata_for(path: &Path) -> PathBuf {
    if is_managed_vault(path) {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(path.to_string_lossy().as_bytes());
        // Full path digest avoids collisions between multiple named Passw vaults.
        data_root().expect("local Passw data directory missing")
            .join("hardware")
            .join(format!("passw-{}.hardware.json", hex::encode(digest)))
    } else {
        path.with_extension("hardware.json")
    }
}

/// A recovery file must be separate from Passw, shared legacy Nexyra, and
/// the known Authenticator root. Caller-supplied files are NOT auto-created in
/// either application's datastore. They should live on removable backup media.
pub fn validate_recovery_factor(path: &Path) -> Result<(), VaultError> {
    if !path.is_absolute() || path.components().any(|p| matches!(p, Component::ParentDir | Component::CurDir)) {
        return Err(VaultError::Input("recovery key-file must have an absolute normalized path"));
    }
    let data = dirs::data_local_dir()
        .ok_or(VaultError::Input("OS local application-data directory unavailable"))?;
    let mut storage_bases = vec![data];
    if let Some(c) = dirs::config_local_dir() { storage_bases.push(c); }
    if let Some(c) = dirs::cache_dir() { storage_bases.push(c); }
    for base in storage_bases {
        for owned in [base.join(APP_DIR_NAME), base.join("nexyra"), base.join("nexyra-authenticator")] {
            if path.starts_with(&owned) {
                return Err(VaultError::Input("recovery file must not reside in Passw, legacy shared Nexyra, or Authenticator storage"));
            }
        }
    }
    // Extra guard for removable devices or nonstandard Authenticator paths.
    for component in path.components() {
        if let Component::Normal(part) = component {
            let part = part.to_string_lossy();
            if part.eq_ignore_ascii_case("nexyra-authenticator")
                || part.eq_ignore_ascii_case("nexyra authenticator")
            {
                return Err(VaultError::Input("recovery file must not be placed under Nexyra Authenticator"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cross_app_storage_is_distinct() {
        let root = data_root().unwrap();
        assert_eq!(root.file_name().and_then(|name| name.to_str()), Some(APP_DIR_NAME));
        assert!(!root.to_string_lossy().ends_with("/nexyra"));
        assert!(default_database().unwrap().starts_with(&root));
        assert!(config_dir().unwrap().to_string_lossy().contains(APP_DIR_NAME));
        assert!(cache_dir().unwrap().to_string_lossy().contains(APP_DIR_NAME));
    }
    #[test]
    fn vault_selection_never_targets_other_application() {
        let base = std::env::temp_dir().join("nexyra-isolation-policy-fixture");
        let root = base.join(APP_DIR_NAME);
        let allowed = root.join("vault").join("test.kdbx");
        assert!(validate_vault_in_root(&root, &allowed).is_ok());
        for blocked in [
            base.join("nexyra-authenticator").join("vault").join("test.kdbx"),
            base.join("nexyra").join("passw.kdbx"),
            root.join("..") .join("nexyra-authenticator").join("vault").join("test.kdbx"),
            root.join("hardware").join("test.kdbx"),
            root.join("vault").join("key.txt"),
        ] {
            assert!(validate_vault_in_root(&root, &blocked).is_err(), "allowed: {}", blocked.display());
        }
    }
    #[cfg(unix)]
    #[test]
    fn reject_symlink_redirect_of_passw_directory() {
        use std::os::unix::fs::symlink;
        use rand::{rngs::OsRng, RngCore};
        let temp = std::env::temp_dir().join(format!("nexyra-iso-symlink-{:016x}", OsRng.next_u64()));
        let auth = temp.join("nexyra-authenticator");
        let passw = temp.join(APP_DIR_NAME);
        fs::create_dir_all(&auth).unwrap();
        symlink(&auth, &passw).unwrap();
        assert!(validate_vault_in_root(&passw, &passw.join("vault/passw.kdbx")).is_err());
        fs::remove_file(&passw).unwrap();
        fs::remove_dir_all(temp).unwrap();
    }
    #[test]
    fn recovery_must_not_live_in_managed_app_data() {
        assert!(validate_recovery_factor(&data_root().unwrap().join("recovery.key")).is_err());
        let legacy = dirs::data_local_dir().unwrap().join("nexyra").join("recovery.key");
        assert!(validate_recovery_factor(&legacy).is_err());
        let auth = dirs::data_local_dir().unwrap().join("nexyra-authenticator").join("recovery.key");
        assert!(validate_recovery_factor(&auth).is_err());
    }
    #[test]
    fn metadata_backups_and_config_all_have_passw_identity() {
        let db = default_database().unwrap();
        assert!(hardware_metadata_for(&db).starts_with(hardware_dir().unwrap()));
        assert_eq!(backup_dir_for(&db).unwrap(), data_root().unwrap().join("backups"));
        assert!(config_dir().unwrap().ends_with(APP_DIR_NAME));
    }
}
