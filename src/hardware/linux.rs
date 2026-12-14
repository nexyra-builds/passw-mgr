//! Linux TPM 2.0 device-sealed factor, all application logic in Rust.
//! Uses `tss-esapi` Rust bindings to the OS's TCG TSS2 shared libraries.
//! Unlike v0.3, it does NOT spawn tpm2-tools or write plaintext to temp files.
//! NOTE: This implementation requires native compilation and physical TPM testing.
//! It protects against theft of a KDBX+factor-metadata file from another device;
//! it does not protect against a hostile process running as the same user, and
//! archived copies of sealed public/private blobs are not revocable by deletion.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{path::Path, str::FromStr};
use tss_esapi::{
    Context,
    interface_types::{algorithm::{HashingAlgorithm, PublicAlgorithm}, key_bits::RsaKeyBits, resource_handles::Hierarchy},
    structures::{
        Digest, KeyedHashScheme, Private, Public, PublicBuilder, SymmetricDefinitionObject,
        PublicKeyedHashParameters, RsaExponent, SensitiveData,
    },
    tcti_ldr::TctiNameConf,
    traits::{Marshall, UnMarshall},
    utils::create_restricted_decryption_rsa_public,
};
use tss_esapi::attributes::ObjectAttributesBuilder;

pub const NAME: &str = "Linux TPM 2.0 (tss-esapi / hardware device)";
pub const SUPPORTED: bool = true;

pub fn diagnose() -> Result<(), HardwareIssue> {
    let device = Path::new("/dev/tpmrm0");
    if !device.exists() { return Err(HardwareIssue::DeviceMissing); }
    // Precheck differentiates real permission problems from TSS transport
    // failures. The TPM itself remains exclusively managed by the kernel.
    match std::fs::OpenOptions::new().read(true).write(true).open(device) {
        Ok(_) => {},
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(HardwareIssue::PermissionDenied);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(HardwareIssue::DeviceMissing);
        }
        Err(_) => return Err(HardwareIssue::ConnectionFailed),
    }
    let tcti = TctiNameConf::from_str("device:/dev/tpmrm0")
        .map_err(|_| HardwareIssue::ConnectionFailed)?;
    Context::new(tcti)
        .map(|_| ())
        .map_err(|_| HardwareIssue::ConnectionFailed)
}

fn context() -> Result<Context, VaultError> {
    // Never accept simulator or remote TCTI from the environment.
    diagnose().map_err(|issue| VaultError::Hardware(issue.guidance()))?;
    let tcti=TctiNameConf::from_str("device:/dev/tpmrm0")
        .map_err(|_|VaultError::Hardware("invalid local TPM transport"))?;
    Context::new(tcti).map_err(|_|VaultError::Hardware("cannot communicate with TPM 2.0"))
}

fn primary(ctx:&mut Context) -> Result<tss_esapi::handles::KeyHandle,VaultError> {
    let public=create_restricted_decryption_rsa_public(
        SymmetricDefinitionObject::AES_256_CFB,
        RsaKeyBits::Rsa2048, RsaExponent::default())
        .map_err(|_|VaultError::Hardware("TPM parent key template could not be built"))?;
    let result=ctx.execute_with_nullauth_session(|c| {
        c.create_primary(Hierarchy::Owner,public,None,None,None,None)
    }).map_err(|_|VaultError::Hardware("TPM2 primary key creation failed"))?;
    Ok(result.key_handle)
}

fn sealed_public()->Result<Public,VaultError> {
    // A sealed-data object is a *non-signing*, *non-decrypting* KeyedHash object.
    // It contains user-supplied entropy in TPM encrypted private storage.
    let attrs=ObjectAttributesBuilder::new()
        .with_fixed_tpm(true).with_fixed_parent(true)
        .with_user_with_auth(true).with_sign_encrypt(false).with_decrypt(false)
        .with_restricted(false)
        .build().map_err(|_|VaultError::Hardware("TPM sealed object attributes invalid"))?;
    PublicBuilder::new()
        .with_public_algorithm(PublicAlgorithm::KeyedHash)
        .with_name_hashing_algorithm(HashingAlgorithm::Sha256)
        .with_object_attributes(attrs)
        .with_keyed_hash_parameters(PublicKeyedHashParameters::new(KeyedHashScheme::Null))
        .with_keyed_hash_unique_identifier(Digest::default())
        .build().map_err(|_|VaultError::Hardware("TPM sealed object template invalid"))
}


pub fn seal(raw:&[u8])->Result<WrappedFactor,VaultError> {
    if raw.len()!=PAYLOAD_LEN {return Err(VaultError::Hardware("bad TPM payload length"));}
    let mut ctx=context()?;
    let parent=primary(&mut ctx)?;
    let public=sealed_public()?;
    let secret=SensitiveData::try_from(raw.to_vec())
        .map_err(|_|VaultError::Hardware("TPM sealed data capacity exceeded"))?;
    let created=ctx.execute_with_nullauth_session(|c| {
        c.create(parent,public,None,Some(secret),None,None)
    }).map_err(|_|VaultError::Hardware("TPM2 sealed object creation failed"))?;
    // These blobs are TPM-protected; only the matching TPM can unwrap them.
    // TPMT_PUBLIC and TPM2B_PRIVATE marshal independently to avoid ambiguity.
    let p=created.out_public.marshall()
        .map_err(|_|VaultError::Hardware("TPM public marshaling failed"))?;
    let s=created.out_private.value().to_vec();
    if p.is_empty()||s.is_empty()||p.len()>8192||s.len()>8192 {
        return Err(VaultError::Hardware("TPM returned unreasonable sealed blob lengths"));
    }
    Ok(WrappedFactor::LinuxTpm2{public_b64:STANDARD.encode(p),private_b64:STANDARD.encode(s)})
}

pub fn unseal(record:&WrappedFactor)->Result<Zeroizing<Vec<u8>>,VaultError> {
    let WrappedFactor::LinuxTpm2 {public_b64,private_b64}=record
        else {return Err(VaultError::Hardware("wrong OS factor provider"));};
    if public_b64.len()>12000||private_b64.len()>12000 {
        return Err(VaultError::Hardware("oversized TPM metadata"));
    }
    let p=STANDARD.decode(public_b64)
        .map_err(|_|VaultError::Hardware("invalid TPM public base64"))?;
    let s=STANDARD.decode(private_b64)
        .map_err(|_|VaultError::Hardware("invalid TPM private base64"))?;
    if p.is_empty()||s.is_empty()||p.len()>8192||s.len()>8192 {
        return Err(VaultError::Hardware("invalid TPM object blob length"));
    }
    let public=Public::unmarshall(&p)
        .map_err(|_|VaultError::Hardware("invalid TPM public data"))?;
    let private=Private::try_from(s)
        .map_err(|_|VaultError::Hardware("invalid TPM private data"))?;
    let mut ctx=context()?;
    let parent=primary(&mut ctx)?;
    let key=ctx.execute_with_nullauth_session(|c| c.load(parent,private,public))
        .map_err(|_|VaultError::Hardware("TPM sealed blob could not be loaded on this device"))?;
    let secret=ctx.execute_with_nullauth_session(|c| c.unseal(key.into()))
        .map_err(|_|VaultError::Hardware("TPM unseal failed"))?;
    if secret.value().len()!=PAYLOAD_LEN {return Err(VaultError::Hardware("invalid TPM unsealed data length"));}
    Ok(Zeroizing::new(secret.value().to_vec()))
}

pub fn revoke(record:&WrappedFactor)->Result<(),VaultError> {
    if !matches!(record,WrappedFactor::LinuxTpm2{..}) {
        return Err(VaultError::Hardware("wrong OS factor provider"));
    }
    // A TPM2 sealed object is an encrypted blob rather than a persistent slot;
    // deleting local metadata prevents future access through this enrollment.
    // CAUTION: a copied previous blob may still be unsealed by the same TPM.
    // To make prior hardware copies *cryptographically obsolete*, rotate the
    // independent factor and KDBX database after revoking this enrollment.
    Ok(())
}
