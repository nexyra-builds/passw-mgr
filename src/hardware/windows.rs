//! Windows TPM-backed second factor using the Microsoft Platform Crypto Provider.
//! Native NCrypt ABI, RSA-2048 OAEP-SHA256, explicitly non-exportable persisted key.
//! The TPM is a device possession factor; Windows Hello user-presence is NOT
//! implied/enforced by this adapter. Master passphrase remains mandatory.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{ffi::c_void, ptr::null_mut};

pub const NAME: &str = "Windows CNG TPM Platform Crypto Provider";
pub const SUPPORTED: bool = true;
const OAEP: u32 = 4; // NCRYPT_PAD_OAEP_FLAG
const KEY_PREFIX: &str = "com.nexyra.passw.tpm.";

#[repr(C)]
struct OaepInfo { hash_algorithm: *const u16, label: *mut u8, label_len: u32 }

#[link(name="ncrypt")]
extern "system" {
    fn NCryptOpenStorageProvider(handle: *mut usize, name: *const u16, flags: u32) -> i32;
    fn NCryptCreatePersistedKey(provider: usize, key: *mut usize, algorithm: *const u16, name: *const u16, legacy: u32, flags: u32) -> i32;
    fn NCryptOpenKey(provider: usize, key: *mut usize, name: *const u16, legacy: u32, flags: u32) -> i32;
    fn NCryptSetProperty(key: usize, name: *const u16, value: *const u8, len: u32, flags: u32) -> i32;
    fn NCryptFinalizeKey(key: usize, flags: u32) -> i32;
    fn NCryptEncrypt(key: usize, input: *const u8, input_len: u32, padding: *const c_void, output: *mut u8, output_len: u32, result: *mut u32, flags: u32) -> i32;
    fn NCryptDecrypt(key: usize, input: *const u8, input_len: u32, padding: *const c_void, output: *mut u8, output_len: u32, result: *mut u32, flags: u32) -> i32;
    fn NCryptDeleteKey(key: usize, flags: u32) -> i32;
    fn NCryptFreeObject(handle: usize) -> i32;
}

fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(std::iter::once(0)).collect()}
fn ok(status:i32)->Result<(),VaultError>{
    if status==0 {Ok(())}else{Err(VaultError::Hardware("Windows TPM CNG operation rejected (no software-key fallback)"))}
}
struct Handle{raw:usize,free_on_drop:bool}
impl Drop for Handle{
    fn drop(&mut self){if self.raw!=0 && self.free_on_drop {unsafe{let _=NCryptFreeObject(self.raw);}}}
}
fn provider()->Result<Handle,VaultError>{
    let mut raw=0usize;
    ok(unsafe{NCryptOpenStorageProvider(&mut raw,wide("Microsoft Platform Crypto Provider").as_ptr(),0)})?;
    if raw==0 {return Err(VaultError::Hardware("TPM key-storage provider unavailable"));}
    Ok(Handle{raw,free_on_drop:true})
}
fn valid_name(name:&str)->bool{
    name.starts_with(KEY_PREFIX) && name.len()==KEY_PREFIX.len()+32 && name[KEY_PREFIX.len()..].bytes().all(|b|b.is_ascii_hexdigit())
}
fn open_key(provider:&Handle, name:&str)->Result<Handle,VaultError>{
    if !valid_name(name){return Err(VaultError::Hardware("invalid TPM key identifier"));}
    let mut raw=0usize;
    ok(unsafe{NCryptOpenKey(provider.raw,&mut raw,wide(name).as_ptr(),0,0)})?;
    if raw==0{return Err(VaultError::Hardware("TPM key does not exist"));}
    Ok(Handle{raw,free_on_drop:true})
}
fn transform(key:&Handle,bytes:&[u8],decrypt:bool)->Result<Zeroizing<Vec<u8>>,VaultError>{
    if bytes.len()>4096{return Err(VaultError::Hardware("invalid TPM input size"));}
    // Ensure the digest string stays alive across both native calls.
    let digest=wide("SHA256");
    let padding=OaepInfo{hash_algorithm:digest.as_ptr(),label:null_mut(),label_len:0};
    let p=&padding as *const OaepInfo as *const c_void;
    let mut len=0u32;
    let operation=|out:*mut u8,output_len:u32,result:&mut u32|{
        if decrypt {unsafe{NCryptDecrypt(key.raw,bytes.as_ptr(),bytes.len() as u32,p,out,output_len,result,OAEP)}}
        else {unsafe{NCryptEncrypt(key.raw,bytes.as_ptr(),bytes.len() as u32,p,out,output_len,result,OAEP)}}
    };
    ok(operation(null_mut(),0,&mut len))?;
    if len==0||len>4096{return Err(VaultError::Hardware("TPM output length invalid"));}
    let mut out=Zeroizing::new(vec![0u8;len as usize]);
    let mut written=0u32;
    ok(operation(out.as_mut_ptr(),len,&mut written))?;
    if written==0||written>len {return Err(VaultError::Hardware("TPM output length invalid"));}
    out.truncate(written as usize);
    Ok(out)
}
pub fn diagnose()->Result<(),HardwareIssue>{ provider().map(|_|()).map_err(|_|HardwareIssue::ConnectionFailed) }
pub fn seal(raw:&[u8])->Result<WrappedFactor,VaultError>{
    if raw.len()!=PAYLOAD_LEN {return Err(VaultError::Hardware("invalid hardware factor payload"));}
    let provider=provider()?;
    let mut random=[0u8;16];OsRng.fill_bytes(&mut random);
    let key_name=format!("{KEY_PREFIX}{}",hex::encode(random));
    let mut key_raw=0usize;
    ok(unsafe{NCryptCreatePersistedKey(provider.raw,&mut key_raw,wide("RSA").as_ptr(),wide(&key_name).as_ptr(),0,0)})?;
    if key_raw==0 {return Err(VaultError::Hardware("could not create TPM key"));}
    let mut key=Handle{raw:key_raw,free_on_drop:true};
    let result=(||{
        // An explicit zero export policy means no plaintext private-key export.
        // If a TPM provider rejects these properties, enrollment fails closed.
        let bits=2048u32.to_le_bytes();
        ok(unsafe{NCryptSetProperty(key.raw,wide("Length").as_ptr(),bits.as_ptr(),4,0)})?;
        let export_policy=0u32.to_le_bytes();
        ok(unsafe{NCryptSetProperty(key.raw,wide("Export Policy").as_ptr(),export_policy.as_ptr(),4,0)})?;
        ok(unsafe{NCryptFinalizeKey(key.raw,0)})?;
        let encrypted=transform(&key,raw,false)?;
        Ok::<_,VaultError>(STANDARD.encode(encrypted.as_slice()))
    })();
    match result {
        Ok(ciphertext_b64)=>Ok(WrappedFactor::WindowsTpm{key_name,ciphertext_b64}),
        Err(e)=>{if unsafe{NCryptDeleteKey(key.raw,0)}==0 {key.free_on_drop=false;}Err(e)}
    }
}
pub fn unseal(record:&WrappedFactor)->Result<Zeroizing<Vec<u8>>,VaultError>{
    let WrappedFactor::WindowsTpm{key_name,ciphertext_b64}=record else{return Err(VaultError::Hardware("enrollment belongs to another OS"))};
    let ciphertext=STANDARD.decode(ciphertext_b64).map_err(|_|VaultError::Hardware("invalid TPM ciphertext"))?;
    if ciphertext.len()>4096||ciphertext.len()<128{return Err(VaultError::Hardware("TPM ciphertext length invalid"));}
    let provider=provider()?;
    let key=open_key(&provider,key_name)?;
    transform(&key,&ciphertext,true)
}
pub fn revoke(record:&WrappedFactor)->Result<(),VaultError>{
    let WrappedFactor::WindowsTpm{key_name,..}=record else{return Err(VaultError::Hardware("enrollment belongs to another OS"))};
    let provider=provider()?;
    let mut key=open_key(&provider,key_name)?;
    ok(unsafe{NCryptDeleteKey(key.raw,0)})?;
    key.free_on_drop=false;
    Ok(())
}
