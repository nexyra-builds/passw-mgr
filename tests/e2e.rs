//! Integration contract for both GUI and CLI through the shared Rust vault core.
//! Run with `cargo test --test e2e` on each supported operating system.
//! These tests do not establish TPM/Secure Enclave operation: real-hardware
//! acceptance tests are separate and mandatory before a production release.
use nexyra_vault::{create_factor_file, generate_password, Session};
use std::{fs, path::PathBuf};

fn test_dir(label: &str) -> PathBuf {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let path = std::env::temp_dir().join(format!("nexyra-{label}-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    path
}

#[test]
fn vault_lifecycle_with_recovery_key_and_rotations() {
    let root = test_dir("e2e");
    let vault_home = root.join("private-vault");
    let factor_home = root.join("external-factor");
    fs::create_dir_all(&vault_home).unwrap();
    fs::create_dir_all(&factor_home).unwrap();
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        for path in [&vault_home, &factor_home] {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }
    let db = vault_home.join("passw.kdbx");
    let recovery = factor_home.join("keyfile");
    let other = factor_home.join("wrong-keyfile");
    create_factor_file(&recovery).unwrap();
    create_factor_file(&other).unwrap();

    let original_master = "correct horse battery staple + unique words";
    let new_master = "separate new long master password + extra words";
    let mut s = Session::create(db.clone(), original_master.into(), &recovery).unwrap();
    assert!(db.exists());
    s.generate("https://gitlab.com", false).unwrap();
    s.generate("https://github.com", true).unwrap();
    assert_eq!(s.list().len(), 2);
    assert_eq!(s.get("https://github.com").unwrap().chars().count(), 39);
    assert_eq!(s.get("https://github.com").unwrap().matches('\n').count(), 1);
    let existing = s.get("https://gitlab.com").unwrap().to_string();
    assert!(s.generate("https://gitlab.com", false).is_err(), "duplicates must not overwrite");

    // Staged rotation leaves the current active credential usable.
    s.begin_rotation("https://gitlab.com", false, None).unwrap();
    assert_eq!(s.get("https://gitlab.com").unwrap().as_str(), existing);
    let proposed = s.pending("https://gitlab.com").unwrap().to_string();
    assert_ne!(proposed, existing);
    s.finish_rotation("https://gitlab.com", false).unwrap();
    assert_eq!(s.get("https://gitlab.com").unwrap().as_str(), existing);
    assert!(s.pending("https://gitlab.com").is_none());

    s.begin_rotation("https://gitlab.com", false, Some("known-change-tested-on-site")).unwrap();
    s.finish_rotation("https://gitlab.com", true).unwrap();
    assert_eq!(s.get("https://gitlab.com").unwrap().as_str(), "known-change-tested-on-site");
    s.change_master(original_master.into(), new_master.into(), &recovery).unwrap();
    s.delete("https://github.com").unwrap();
    assert_eq!(s.list().len(), 1);
    drop(s);

    assert!(Session::unlock(db.clone(), original_master.into(), &recovery).is_err());
    assert!(Session::unlock(db.clone(), new_master.into(), &other).is_err());
    assert!(Session::unlock(db.clone(), "entirely incorrect master".into(), &recovery).is_err());
    let s = Session::unlock(db, new_master.into(), &recovery).unwrap();
    assert_eq!(s.list().len(), 1);
    assert_eq!(s.get("https://gitlab.com").unwrap().as_str(), "known-change-tested-on-site");
    drop(s);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn password_generator_meets_position_and_total_length_policy() {
    for _ in 0..1000 {
        let with = generate_password(39, true);
        assert_eq!(with.chars().count(), 39);
        assert_eq!(with.chars().filter(|&c| c == '\n').count(), 1);
        assert!((10..=25).contains(&with.find('\n').unwrap()));
        let without = generate_password(39, false);
        assert_eq!(without.chars().count(), 39);
        assert!(!without.contains('\n'));
    }
}

#[test]
fn onboarding_existing_folder_creates_unique_recovery_key_and_can_unlock() {
    use nexyra_vault::{new_factor_destination, initialized, VaultError, DEFAULT_RECOVERY_KEY_NAME};
    let root = test_dir("onboarding-directory");
    let keys = root.join("keys");
    fs::create_dir_all(&keys).unwrap();
    let vault = root.join("encrypted").join("vault.kdbx");
    let expected = keys.join(DEFAULT_RECOVERY_KEY_NAME);
    let destination = new_factor_destination(&keys).unwrap();
    assert_eq!(destination, expected);
    create_factor_file(&destination).unwrap();
    assert_eq!(fs::metadata(&destination).unwrap().len(), 32);
    let master = "correctly separated long master for onboarding";
    let session = Session::create(vault.clone(), master.to_string(), &destination).unwrap();
    assert!(initialized(&vault));
    drop(session);
    assert!(matches!(new_factor_destination(&keys), Err(VaultError::FactorExists)));
    let unlocked = Session::unlock(vault.clone(), master.to_string(), &destination).unwrap();
    assert!(unlocked.list().is_empty());
    drop(unlocked);
    fs::remove_dir_all(root).unwrap();
}
