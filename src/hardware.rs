//! Device-bound *second factor* for cold KDBX unlock. This never caches the master
//! passphrase and never changes the portable KDBX composite-key construction.
//!
//! Enrollment must be performed from a successfully unlocked vault, with the
//! same independent factor file backed up OFF the device. TPM/Enclave loss must
//! not mean permanent loss of the database.
use crate::{factor_bytes, private_dir, private_file_opts, VaultError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs::{self, File, OpenOptions}, io::{Read, Write}, path::{Path, PathBuf}};
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 8] = b"NEXYRAH1";
const PAYLOAD_LEN: usize = 8 + 32 + 32;
const MAX_METADATA: u64 = 128 * 1024;

/// A hardware sealed 32-byte key-file factor. No plaintext factor or password
/// is written to this JSON envelope. Windows key and Mac key are non-exportable;
/// Linux pub/priv objects are TPM-wrapped, not ordinary encrypted strings.
#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "provider", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum WrappedFactor {
    WindowsTpm { key_name: String, ciphertext_b64: String },
    LinuxTpm2 { public_b64: String, private_b64: String },
    MacSecureEnclave { key_tag: String, ciphertext_b64: String },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Enrollment {
    version: u8,
    vault_path_sha256: String,
    wrapped: WrappedFactor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HardwareIssue {
    NotCompiled,
    DeviceMissing,
    PermissionDenied,
    ConnectionFailed,
    Unsupported,
}

impl HardwareIssue {
    pub fn guidance(self) -> &'static str {
        match self {
            Self::NotCompiled => "This edition does not include device protection. Install a TPM-enabled Nexyra build.",
            Self::DeviceMissing => "This system is not exposing a compatible device. You can use the recovery backup instead.",
            Self::PermissionDenied => "Your computer has a security device, but your login cannot use it yet. Enable access and sign in again.",
            Self::ConnectionFailed => "The device is present but could not be opened. Try again, or ask your system administrator to check it.",
            Self::Unsupported => "This computer does not support this hardware protection option.",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct HardwareStatus {
    pub provider: &'static str,
    pub supported_on_this_os: bool,
    pub provider_reachable: bool,
    pub issue: Option<HardwareIssue>,
    pub guidance: &'static str,
    pub enrolled: bool,
    pub cold_unlock_requires_master_passphrase: bool,
    pub recovery_factor_required_for_device_loss: bool,
}

pub fn metadata_path(db: &Path) -> PathBuf {
    crate::isolation::hardware_metadata_for(db)
}

fn check_enrollment_namespace(db: &Path) -> Result<(), VaultError> {
    if crate::isolation::is_managed_vault(db) {
        crate::isolation::verify_owned_directory(&crate::isolation::data_root()?)?;
        crate::isolation::verify_owned_directory(&crate::isolation::hardware_dir()?)?;
    }
    Ok(())
}

fn binding(db: &Path) -> Result<[u8; 32], VaultError> {
    // Canonical path is a *relocation guard*, not a monotonic anti-rollback
    // counter. Moving a vault requires re-enrollment with a recovery key file.
    let canonical = fs::canonicalize(db)?;
    let normalized = canonical.to_string_lossy();
    let mut h = Sha256::new();
    h.update(b"com.nexyra.passw.hardware.factor.path.binding.v2\0");
    h.update(normalized.as_bytes());
    Ok(h.finalize().into())
}

fn payload(db: &Path, factor: &[u8]) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    if factor.len() != 32 { return Err(VaultError::Hardware("factor must contain 32 bytes")); }
    let mut raw = Zeroizing::new(Vec::with_capacity(PAYLOAD_LEN));
    raw.extend_from_slice(MAGIC);
    raw.extend_from_slice(&binding(db)?);
    raw.extend_from_slice(factor);
    Ok(raw)
}

fn validate_payload(db: &Path, raw: &[u8]) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    if raw.len() != PAYLOAD_LEN { return Err(VaultError::Hardware("device factor payload malformed")); }
    let expected = binding(db)?;
    // Constant-time-ish compare for fixed size; no master passphrase involved.
    let mut difference = 0u8;
    for (a, b) in raw[..8].iter().zip(MAGIC.iter()) { difference |= a ^ b; }
    for (a, b) in raw[8..40].iter().zip(expected.iter()) { difference |= a ^ b; }
    if difference != 0 { return Err(VaultError::Hardware("hardware factor does not belong to this vault")); }
    Ok(Zeroizing::new(raw[40..72].to_vec()))
}

fn read_enrollment(db: &Path) -> Result<Enrollment, VaultError> {
    check_enrollment_namespace(db)?;
    let file = metadata_path(db);
    let mut opts = OpenOptions::new(); opts.read(true); private_file_opts(&mut opts);
    let source = opts.open(&file)?;
    let md = source.metadata()?;
    if !md.is_file() || md.len() > MAX_METADATA { return Err(VaultError::Hardware("hardware metadata is invalid")); }
    let mut data = Vec::new();
    source.take(MAX_METADATA + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_METADATA { return Err(VaultError::Hardware("hardware metadata too large")); }
    let record: Enrollment = serde_json::from_slice(&data).map_err(|_| VaultError::Hardware("hardware metadata is malformed"))?;
    if record.version != 1 || record.vault_path_sha256 != hex::encode(binding(db)?) {
        return Err(VaultError::Hardware("hardware metadata refers to a different vault"));
    }
    Ok(record)
}

fn write_record(db: &Path, record: &Enrollment) -> Result<(), VaultError> {
    check_enrollment_namespace(db)?;
    let path = metadata_path(db);
    let parent = path.parent().ok_or(VaultError::Hardware("invalid hardware metadata directory"))?;
    private_dir(parent)?;
    let mut opts = OpenOptions::new(); opts.write(true).create_new(true); private_file_opts(&mut opts);
    // Do not replace a prior valid enrollment automatically. Explicit revoke
    // is required, avoiding accidental loss of a working hardware key.
    let mut f = opts.open(&path)?;
    let data = serde_json::to_vec(record).map_err(|_|VaultError::Hardware("cannot serialize device enrollment"))?;
    if data.len() as u64 > MAX_METADATA { drop(f); let _ = fs::remove_file(&path); return Err(VaultError::Hardware("hardware metadata too large")); }
    if let Err(e) = f.write_all(&data).and_then(|_|f.sync_all()) {
        drop(f); let _=fs::remove_file(&path); return Err(VaultError::Io(e));
    }
    #[cfg(unix)] {let _=File::open(parent).and_then(|p|p.sync_all());}
    Ok(())
}

/// This requires a verified, working recovery file. Never delete that file or
/// duplicate it into the same directory as the KDBX vault.
pub fn enroll(db: &Path, factor_file: &Path) -> Result<(), VaultError> {
    check_enrollment_namespace(db)?;
    if metadata_path(db).exists() {return Err(VaultError::Hardware("device factor already enrolled; revoke before enrolling again"));}
    let factor = factor_bytes(factor_file)?;
    let mut raw = payload(db, &factor)?;
    let wrapped = platform::seal(&raw)?;
    raw.zeroize();
    let record = Enrollment { version: 1, vault_path_sha256: hex::encode(binding(db)?), wrapped };
    if let Err(err) = write_record(db, &record) {
        let _ = platform::revoke(&record.wrapped);
        return Err(err);
    }
    Ok(())
}

/// No silent password-only fallback. The caller must still supply the master
/// passphrase; this only recovers the external 32-byte KDBX key-file component.
pub fn unseal_factor(db: &Path) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let record = read_enrollment(db)?;
    let raw = platform::unseal(&record.wrapped)?;
    validate_payload(db, &raw)
}

/// Revoke on successful key-file rotation or when the user requests it. If a
/// backend refuses deletion the function FAILS rather than claiming revocation.
pub fn revoke(db: &Path) -> Result<(), VaultError> {
    check_enrollment_namespace(db)?;
    let file = metadata_path(db);
    if !file.exists() {return Ok(());}
    let record = read_enrollment(db)?;
    platform::revoke(&record.wrapped)?;
    fs::remove_file(&file)?;
    #[cfg(unix)] if let Some(parent)=file.parent(){let _=File::open(parent).and_then(|p|p.sync_all());}
    Ok(())
}

pub fn status(db: &Path) -> HardwareStatus {
    let device = platform::diagnose();
    let issue = device.err();
    HardwareStatus {
        provider: platform::NAME,
        supported_on_this_os: platform::SUPPORTED,
        provider_reachable: issue.is_none(),
        issue,
        guidance: issue.map(HardwareIssue::guidance).unwrap_or("Device protection is available. Enroll it to verify that hardware key operations work."),
        enrolled: check_enrollment_namespace(db).is_ok() && metadata_path(db).is_file(),
        cold_unlock_requires_master_passphrase: true,
        recovery_factor_required_for_device_loss: true,
    }
}

/// Request Linux's own authorization prompt to give this *OS account* access
/// to the TPM group. Never ask for a computer password in Nexyra, never run
/// the password manager as root, and never edit global device permissions.
/// An explicit user click is required and group changes take effect only in
/// a new login session.
#[cfg(target_os="linux")]
pub fn request_linux_device_access() -> Result<(), &'static str> {
    use std::ffi::CStr;
    use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
    use std::process::{Command, Stdio};
    use std::path::Path;
    // Never elevate for an unavailable or already accessible device, or for
    // a generic TPM transport failure. Only the permission-denied case can
    // be repaired by authorizing this OS account.
    if platform::diagnose() != Err(HardwareIssue::PermissionDenied) {
        return Err("Device access is not blocked by your account permissions. Use CHECK AGAIN or contact your device administrator");
    }
    let device = std::fs::metadata("/dev/tpmrm0").map_err(|_| "Security hardware device is not available")?;
    if !device.file_type().is_char_device() {
        return Err("Security hardware has an unexpected device type");
    }
    if (device.permissions().mode() & 0o060) != 0o060 {
        return Err("Security device permissions are controlled by your administrator; granting group membership would not help");
    }
    let group = unsafe {
        let g = libc::getgrgid(device.gid());
        if g.is_null() { return Err("Cannot identify the device access group"); }
        CStr::from_ptr((*g).gr_name).to_string_lossy().into_owned()
    };
    // Only known TPM-specific system groups are eligible. Never change
    // ownership or chmod the device (which could enable every local user).
    if group != "tss" && group != "tpm" {
        return Err("This device uses a custom access policy. Ask your administrator to enable access for this account");
    }
    let user = unsafe {
        let p = libc::getpwuid(libc::geteuid());
        if p.is_null() { return Err("Could not identify your local login account"); }
        CStr::from_ptr((*p).pw_name).to_string_lossy().into_owned()
    };
    if user.is_empty() { return Err("Local login account name is missing"); }
    let usermod = if Path::new("/usr/sbin/usermod").exists() { "/usr/sbin/usermod" }
        else if Path::new("/sbin/usermod").exists() { "/sbin/usermod" }
        else { return Err("The operating system's user-management utility is unavailable"); };
    if !Path::new("/usr/bin/pkexec").exists() {
        return Err("This desktop does not provide the system authorization dialog; ask an administrator to authorize access");
    }
    // No shell, no dynamic executable selection, no master password, no
    // arbitrary scripts. The OS prompts for credentials under its policy.
    let status = Command::new("/usr/bin/pkexec")
        .arg(usermod).arg("-aG").arg(group).arg(user)
        .stdin(Stdio::null())
        .status().map_err(|_| "Unable to open the system authorization dialog")?;
    if !status.success() { return Err("System authorization was canceled or denied"); }
    Ok(())
}


#[cfg(all(target_os="linux", feature="linux-tpm"))]
#[path="hardware/linux.rs"]
mod platform;

// A developer-only plain `cargo build` must not silently claim TPM support.
// The Linux packaging script rejects binaries built without the feature.
#[cfg(all(target_os="linux", not(feature="linux-tpm")))]
mod platform {
    use super::*;
    pub const NAME: &str = "Linux TPM 2.0 (not compiled; use TPM-enabled release build)";
    pub const SUPPORTED: bool = false;
    pub fn diagnose() -> Result<(), HardwareIssue> { Err(HardwareIssue::NotCompiled) }
    pub fn seal(_: &[u8]) -> Result<WrappedFactor,VaultError> {
        Err(VaultError::Hardware("TPM backend not compiled: run bash scripts/build-linux.sh"))
    }
    pub fn unseal(_: &WrappedFactor) -> Result<Zeroizing<Vec<u8>>,VaultError> {
        Err(VaultError::Hardware("TPM backend not compiled: run bash scripts/build-linux.sh"))
    }
    pub fn revoke(_: &WrappedFactor) -> Result<(),VaultError> {
        Err(VaultError::Hardware("TPM backend not compiled: run bash scripts/build-linux.sh"))
    }
}

#[cfg(target_os="windows")]
#[path="hardware/windows.rs"]
mod platform;
#[cfg(target_os="macos")]
#[path="hardware/macos.rs"]
mod platform;
#[cfg(not(any(target_os="linux",target_os="windows",target_os="macos")))]
mod platform {
    use super::*;
    pub const NAME: &str = "unsupported";
    pub const SUPPORTED: bool = false;
    pub fn diagnose() -> Result<(),HardwareIssue>{Err(HardwareIssue::Unsupported)}
    pub fn seal(_: &[u8]) -> Result<WrappedFactor,VaultError> {Err(VaultError::Hardware("unsupported OS"))}
    pub fn unseal(_: &WrappedFactor)->Result<Zeroizing<Vec<u8>>,VaultError>{Err(VaultError::Hardware("unsupported OS"))}
    pub fn revoke(_: &WrappedFactor)->Result<(),VaultError>{Err(VaultError::Hardware("unsupported OS"))}
}

#[cfg(test)] mod tests {
    use super::*;
    use rand::{rngs::OsRng, RngCore};
    #[test] fn diagnostics_have_user_facing_guidance() {
        assert!(HardwareIssue::PermissionDenied.guidance().contains("login"));
        assert!(HardwareIssue::DeviceMissing.guidance().contains("device"));
        assert!(HardwareIssue::NotCompiled.guidance().contains("edition"));
    }
    #[test] fn binding_and_payload_reject_wrong_vault() {
        let dir = std::env::temp_dir().join(format!("nexyra-hw-test-{:016x}", OsRng.next_u64()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.kdbx"); let b = dir.join("b.kdbx");
        fs::write(&a,b"test").unwrap();fs::write(&b,b"test").unwrap();
        let sample=[0x83u8;32];
        let raw=payload(&a,&sample).unwrap();
        assert_eq!(validate_payload(&a,&raw).unwrap().as_slice(),sample.as_slice());
        assert!(validate_payload(&b,&raw).is_err());
        let mut modified=raw.to_vec();modified[4]^=1;
        assert!(validate_payload(&a,&modified).is_err());
        modified.zeroize();
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod device_auth_tests {
    use super::*;

    #[test]
    fn permissions_prompt_is_specific_to_os_access_denial() {
        assert!(HardwareIssue::PermissionDenied.guidance().contains("access"));
        assert!(!HardwareIssue::DeviceMissing.guidance().contains("sign in again"));
        assert!(!HardwareIssue::NotCompiled.guidance().contains("sign in again"));
    }

    #[test]
    fn factor_wrapper_does_not_claim_os_login_is_an_unlock_secret() {
        let message = HardwareIssue::PermissionDenied.guidance();
        assert!(!message.contains("Enter your password into Nexyra"));
    }
}
