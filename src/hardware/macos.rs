//! macOS Secure Enclave binding implemented entirely in Rust through Apple's
//! Security.framework (via the `security-framework` Rust crate).
//! The non-exportable P-256 private key is stored in the Data Protection Keychain
//! and protected with user-presence access control (Touch ID OR device password).
//! The key file is always retained separately for recovery after device loss.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use security_framework::{
    access_control::{ProtectionMode, SecAccessControl},
    item::{ItemSearchOptions, KeyClass, Location, Reference, SearchResult},
    key::{Algorithm, GenerateKeyOptions, KeyType, SecKey, Token},
};

pub const NAME: &str = "Apple Secure Enclave P-256 / Keychain user presence";
pub const SUPPORTED: bool = true;
const TAG_PREFIX: &str = "com.nexyra.passw.enclave.";
// kSecAccessControlUserPresence. Authentication is performed by macOS,
// not a second credential invented or stored by Nexyra.
const SEC_ACCESS_CONTROL_USER_PRESENCE: u64 = 1;
const CIPHER: Algorithm = Algorithm::ECIESEncryptionStandardX963SHA256AESGCM;

fn valid_tag(tag: &str) -> bool {
    tag.starts_with(TAG_PREFIX)
        && tag.len() == TAG_PREFIX.len() + 32
        && tag[TAG_PREFIX.len()..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn load_private(tag: &str) -> Result<SecKey, VaultError> {
    if !valid_tag(tag) {
        return Err(VaultError::Hardware("invalid Secure Enclave key label"));
    }
    let records = ItemSearchOptions::new()
        .key_class(KeyClass::private())
        .label(tag)
        .load_refs(true)
        .search()
        .map_err(|_| VaultError::Hardware("Secure Enclave key unavailable or permission denied"))?;
    records.into_iter().find_map(|item| match item {
        SearchResult::Ref(Reference::Key(key)) => Some(key),
        _ => None,
    }).ok_or(VaultError::Hardware("Secure Enclave key could not be located"))
}

pub fn diagnose() -> Result<(), HardwareIssue> {
    // This architecture probe is NON-DESTRUCTIVE. It is not proof that
    // enrollment will work; actual Secure Enclave generation is the test.
    if cfg!(target_arch = "aarch64") { Ok(()) }
    else { Err(HardwareIssue::Unsupported) }
}

pub fn seal(raw: &[u8]) -> Result<WrappedFactor, VaultError> {
    if raw.len() != PAYLOAD_LEN {
        return Err(VaultError::Hardware("invalid factor payload length"));
    }
    let mut nonce = [0u8; 16];
    OsRng.fill_bytes(&mut nonce);
    let tag = format!("{}{}", TAG_PREFIX, hex::encode(nonce));
    let acl = SecAccessControl::create_with_protection(
        Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
        SEC_ACCESS_CONTROL_USER_PRESENCE,
    ).map_err(|_| VaultError::Hardware("could not configure Mac user-presence policy"))?;
    let mut options = GenerateKeyOptions::default();
    options.set_key_type(KeyType::ec())
        .set_size_in_bits(256)
        .set_label(&tag)
        .set_token(Token::SecureEnclave)
        .set_location(Location::DataProtectionKeychain)
        .set_access_control(acl);
    // This cannot fall back to a software private key: token is SecureEnclave.
    let private_key = SecKey::new(&options)
        .map_err(|_| VaultError::Hardware("Secure Enclave enrollment failed"))?;
    let ciphertext = (|| {
        let public = private_key.public_key().ok_or(VaultError::Hardware("Secure Enclave public key missing"))?;
        public.encrypt_data(CIPHER, raw)
            .map_err(|_| VaultError::Hardware("Secure Enclave encryption failed"))
    })();
    match ciphertext {
        Ok(bytes) => Ok(WrappedFactor::MacSecureEnclave {
            key_tag: tag,
            ciphertext_b64: STANDARD.encode(bytes),
        }),
        Err(e) => { let _ = private_key.delete(); Err(e) }
    }
}

pub fn unseal(record: &WrappedFactor) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let WrappedFactor::MacSecureEnclave { key_tag, ciphertext_b64 } = record else {
        return Err(VaultError::Hardware("factor is not a macOS enrollment"));
    };
    if ciphertext_b64.len() > 8192 {
        return Err(VaultError::Hardware("Secure Enclave ciphertext too long"));
    }
    let cipher = STANDARD.decode(ciphertext_b64)
        .map_err(|_| VaultError::Hardware("Secure Enclave ciphertext malformed"))?;
    let key = load_private(key_tag)?;
    // The OS prompts for Touch ID or device credential according to the
    // key's access control. Denying the prompt fails closed.
    let plain = key.decrypt_data(CIPHER, &cipher)
        .map_err(|_| VaultError::Hardware("Secure Enclave decryption denied"))?;
    if plain.len() != PAYLOAD_LEN {
        return Err(VaultError::Hardware("Secure Enclave factor invalid"));
    }
    Ok(Zeroizing::new(plain))
}

pub fn revoke(record: &WrappedFactor) -> Result<(), VaultError> {
    let WrappedFactor::MacSecureEnclave { key_tag, .. } = record else {
        return Err(VaultError::Hardware("factor is not a macOS enrollment"));
    };
    load_private(key_tag)?.delete()
        .map_err(|_| VaultError::Hardware("could not delete Secure Enclave key"))
}
