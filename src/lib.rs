//! Nexyra Passw Generator — offline KDBX4 vault core.
//! SECURITY NOTE: source draft, not independently audited or production certified.
//! This module deliberately shares all mutations between GUI and CLI.
// Release policy: macOS builds run natively on Apple Silicon M1 or newer.
// This guard is deliberately compile-time so an accidental Intel/macOS
// artifact cannot be published or installed under the Passw release name.
#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
compile_error!("Nexyra Passw for macOS supports Apple Silicon (M1 or later) only");

mod preflight;
pub mod hardware;
pub mod isolation;
use argon2::Version;
use fs2::FileExt;
use keepass::{config::{CompressionConfig,KdfConfig,DatabaseVersion,InnerCipherConfig,OuterCipherConfig}, db::{fields, EntryId}, Database, DatabaseKey};
use rand::{rngs::OsRng, Rng, RngCore};
use std::{fs::{self, File, OpenOptions}, io::{Read, Write}, path::{Path,PathBuf}};
use zeroize::Zeroizing;

const MAX_VAULT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;
const ROTATION_FIELD: &str = "Nexyra.PendingPassword";
const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!@#$%^&*()-_=+[]{};:,.<>?/\\|~`'\"";

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("file error: {0}")] Io(#[from] std::io::Error),
    #[error("invalid vault header, unreasonable KDF cost, unsupported compression, or oversized file")]
    UnsafeHeader,
    #[error("unable to open vault; invalid credentials or corrupt database")]
    Unlock,
    #[error("unable to save KDBX vault")]
    Save,
    #[error("vault already exists")]
    Exists,
    #[error("recovery key file already exists; choose an unused filename (existing keys are never overwritten)")]
    FactorExists,
    #[error("recovery key destination is a directory; select a filename inside it or use the setup form to create one automatically")]
    FactorIsDirectory,
    #[error("recovery key path is a symlink or unsupported file type; select a real folder or an unused filename")]
    FactorUnsafePath,
    #[error("vault is not initialized")]
    Missing,
    #[error("entry not found")]
    NotFound,
    #[error("entry already exists; rotate it instead")]
    Duplicate,
    #[error("another Nexyra session has opened this vault")]
    LockedByOtherProcess,
    #[error("a rotation is already pending for this entry")]
    PendingRotation,
    #[error("a rotation has not been started")]
    NoRotation,
    #[error("invalid input: {0}")]
    Input(&'static str),
    #[error("hardware factor error: {0}")]
    Hardware(&'static str),
}

#[derive(Clone, Debug)]
pub struct EntrySummary { pub url: String, pub pending: bool }

pub struct Session {
    path: PathBuf,
    db: Database,
    key: DatabaseKey,
    _instance_lock: File,
}

pub fn default_db() -> PathBuf {
    // Do not silently fall back to a potentially shared current directory.
    isolation::default_database().expect("OS local data directory required for isolated Passw vault")
}

fn filename_suffix() -> String { format!("{:016x}", OsRng.next_u64()) }

#[cfg(unix)]
fn private_file_opts(opts:&mut OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    opts.mode(0o600);
    opts.custom_flags(libc::O_NOFOLLOW);
}
#[cfg(windows)]
fn private_file_opts(opts:&mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;
    // Opening the final reparse point instead of following a symlink reduces
    // casual path-swap attacks. Native ACL/reparse testing remains required.
    const FILE_FLAG_OPEN_REPARSE_POINT:u32=0x0020_0000;
    opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
}
#[cfg(not(any(unix,windows)))]
fn private_file_opts(_opts:&mut OpenOptions) {}

/// Resolves a new recovery-key destination without overwriting existing data.
/// If an existing *real directory* is selected, create an explicit filename
/// inside it; never interpret an existing key file as a folder.
pub const DEFAULT_RECOVERY_KEY_NAME: &str = "nexyra-passw-recovery.key";

pub fn new_factor_destination(requested: &Path) -> Result<PathBuf, VaultError> {
    if !requested.is_absolute() {
        return Err(VaultError::Input("recovery key location must be an absolute path"));
    }
    let destination = match fs::symlink_metadata(requested) {
        Ok(meta) if meta.file_type().is_dir() => requested.join(DEFAULT_RECOVERY_KEY_NAME),
        Ok(meta) if meta.file_type().is_symlink() => return Err(VaultError::FactorUnsafePath),
        Ok(meta) if meta.file_type().is_file() => return Err(VaultError::FactorExists),
        Ok(_) => return Err(VaultError::FactorUnsafePath),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => requested.to_path_buf(),
        Err(err) => return Err(VaultError::Io(err)),
    };
    isolation::validate_recovery_factor(&destination)?;
    match fs::symlink_metadata(&destination) {
        Ok(meta) if meta.file_type().is_symlink() => Err(VaultError::FactorUnsafePath),
        Ok(meta) if meta.file_type().is_dir() => Err(VaultError::FactorIsDirectory),
        Ok(meta) if meta.file_type().is_file() => Err(VaultError::FactorExists),
        Ok(_) => Err(VaultError::FactorUnsafePath),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(destination),
        Err(err) => Err(VaultError::Io(err)),
    }
}

/// Creates an exclusively new recovery key file. Refuses directories and
/// existing files, even when the caller bypasses the GUI destination helper.
pub fn create_factor_file(path: &Path) -> Result<(),VaultError> {
    isolation::validate_recovery_factor(path)?;
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_dir() => return Err(VaultError::FactorIsDirectory),
        Ok(meta) if meta.file_type().is_symlink() => return Err(VaultError::FactorUnsafePath),
        Ok(_) => return Err(VaultError::FactorExists),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {},
        Err(err) => return Err(VaultError::Io(err)),
    }
    if path.is_relative() { return Err(VaultError::Input("use an absolute factor file path")); }
    if let Some(parent)=path.parent() { fs::create_dir_all(parent)?; }
    let mut secret=Zeroizing::new([0u8;32]); OsRng.fill_bytes(&mut *secret);
    let mut options=OpenOptions::new(); options.write(true).create_new(true);private_file_opts(&mut options);
    let mut file=options.open(path)?;
    file.write_all(&*secret)?; file.sync_all()?;
    Ok(())
}
fn factor_bytes(path: &Path) -> Result<Zeroizing<Vec<u8>>,VaultError> {
    isolation::validate_recovery_factor(path)?;
    if path.is_relative() { return Err(VaultError::Input("factor file must use an absolute path")); }
    // The file handle, not just its pathname, must be regular and exactly 32 bytes.
    // On Unix, O_NOFOLLOW blocks a symlink swap after preliminary inspection.
    let mut options=OpenOptions::new();options.read(true);private_file_opts(&mut options);
    let source=options.open(path)?;
    let info=source.metadata()?;
    if !info.is_file() || info.len()!=32 { return Err(VaultError::Input("factor must be a regular 32-byte file")); }
    let mut bytes=Zeroizing::new(Vec::with_capacity(32));
    source.take(33).read_to_end(&mut bytes)?;
    if bytes.len()!=32 {return Err(VaultError::Input("factor changed while being read"));}
    Ok(bytes)
}
fn key_from(master:&str, factor_path:&Path)->Result<DatabaseKey,VaultError> {
    let factor=factor_bytes(factor_path)?;
    let mut reader=&factor[..];
    DatabaseKey::new().with_password(master).with_keyfile(&mut reader).map_err(|_|VaultError::Unlock)
}
fn key_from_bytes(master: &str, bytes: &[u8]) -> Result<DatabaseKey, VaultError> {
    if bytes.len()!=32 { return Err(VaultError::Hardware("hardware factor is not 32 bytes")); }
    let mut factor = bytes;
    DatabaseKey::new().with_password(master).with_keyfile(&mut factor).map_err(|_|VaultError::Unlock)
}
fn private_dir(path:&Path)->Result<(),VaultError> {
    // NEVER chmod a preexisting parent directory (e.g. /tmp or /home).
    isolation::verify_owned_directory(path)?;
    let existed=path.exists();
    #[cfg(unix)] {
        use std::os::unix::fs::DirBuilderExt;
        // Create new owned directory components with private mode immediately.
        fs::DirBuilder::new().recursive(true).mode(0o700).create(path)?;
    }
    #[cfg(not(unix))] fs::create_dir_all(path)?;
    isolation::verify_owned_directory(path)?;
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        if !existed {fs::set_permissions(path,fs::Permissions::from_mode(0o700))?;}
        let mode=fs::metadata(path)?.permissions().mode();
        if mode & 0o077 != 0 {return Err(VaultError::Input("vault directory must not be accessible to group/others (chmod 700)"));}
    }
    #[cfg(not(unix))] { let _=existed; }
    Ok(())
}
fn open_exclusive_lock(path:&Path)->Result<File,VaultError> {
    let lp=path.with_extension("kdbx.lock");
    if let Ok(metadata)=fs::symlink_metadata(&lp) {
        if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
            return Err(VaultError::Input("lock file must be a regular non-symlink file"));
        }
    }
    let mut opts=OpenOptions::new();opts.read(true).write(true).create(true);private_file_opts(&mut opts);
    let f=opts.open(lp)?;
    f.try_lock_exclusive().map_err(|_|VaultError::LockedByOtherProcess)?;
    Ok(f)
}
fn check_vault_path(path:&Path)->Result<(),VaultError>{
    let md=fs::symlink_metadata(path)?;
    if !md.file_type().is_file() || md.file_type().is_symlink() || md.len()>MAX_VAULT_BYTES {return Err(VaultError::UnsafeHeader);}
    Ok(())
}
fn read_database(path:&Path, key:DatabaseKey)->Result<Database,VaultError>{
    check_vault_path(path)?;
    let mut options=OpenOptions::new();options.read(true);private_file_opts(&mut options);
    let f=options.open(path)?;
    if !f.metadata()?.is_file(){return Err(VaultError::UnsafeHeader);}
    let mut data=Vec::new(); f.take(MAX_VAULT_BYTES+1).read_to_end(&mut data)?;
    preflight::check(&data)?;
    let database=Database::parse(&data,key).map_err(|_|VaultError::Unlock)?;
    if database.iter_all_entries().take(MAX_ENTRIES+1).count()>MAX_ENTRIES {return Err(VaultError::UnsafeHeader);}
    Ok(database)
}

pub fn initialized(path:&Path)->bool {path.is_file()}

fn ensure_vault_input(url:&str)->Result<(),VaultError>{
    if url.trim()!=url || url.is_empty() || url.len()>2048 || url.chars().any(char::is_control) {return Err(VaultError::Input("URL/alias must be 1–2048 characters, no controls or surrounding spaces"));}
    Ok(())
}
fn ensure_secret(password:&str)->Result<(),VaultError>{
    if password.is_empty() || password.len()>8192 {return Err(VaultError::Input("password must be 1–8192 bytes"));}
    Ok(())
}
fn ensure_master(master:&str)->Result<(),VaultError>{
    if master.chars().count()<14 || master.len()>4096 {return Err(VaultError::Input("master passphrase must be at least 14 characters and no more than 4096 bytes"));}
    Ok(())
}

impl Session {
    pub fn create(path:PathBuf, master:String, factor_path:&Path)->Result<Self,VaultError>{
        let master=Zeroizing::new(master); ensure_master(master.as_str())?;
        if fs::symlink_metadata(&path).is_ok(){return Err(VaultError::Exists);}
        if path.is_relative(){return Err(VaultError::Input("use an absolute KDBX vault path"));}
        if isolation::is_managed_vault(&path){private_dir(&isolation::data_root()?)?;}
        if let Some(parent)=path.parent(){private_dir(parent)?;}
        if factor_path.parent() == path.parent(){return Err(VaultError::Input("factor cannot be stored in the same directory as the vault"));}
        let key=key_from(&master,factor_path)?;
        let lock=open_exclusive_lock(&path)?;
        let mut db=Database::new();
        db.config.version=DatabaseVersion::KDB4(1);
        db.config.outer_cipher_config=OuterCipherConfig::AES256;
        db.config.inner_cipher_config=InnerCipherConfig::ChaCha20;
        db.config.kdf_config=KdfConfig::Argon2id{iterations:3,memory:64*1024*1024,parallelism:1,version:Version::V0x13};
        db.config.compression_config=CompressionConfig::None;
        persist(&path,&db,&key)?;
        Ok(Self{path,db,key,_instance_lock:lock})
    }
    pub fn unlock(path:PathBuf, master:String, factor_path:&Path)->Result<Self,VaultError>{
        let master=Zeroizing::new(master);
        if !initialized(&path){return Err(VaultError::Missing);}
        if isolation::is_managed_vault(&path){private_dir(&isolation::data_root()?)?;}
        if let Some(parent)=path.parent(){private_dir(parent)?;}
        check_vault_path(&path)?;
        let lock=open_exclusive_lock(&path)?;
        let key=key_from(&master,factor_path)?;
        let db=read_database(&path,key.clone())?;
        Ok(Self{path,db,key,_instance_lock:lock})
    }
    /// Cold unlock using TPM/Secure Enclave-derived second factor, PLUS master.
    /// Device hardware is never a substitute for the master passphrase.
    pub fn unlock_hardware(path:PathBuf, master:String)->Result<Self,VaultError>{
        let master=Zeroizing::new(master);
        if !initialized(&path){return Err(VaultError::Missing);}
        if isolation::is_managed_vault(&path){private_dir(&isolation::data_root()?)?;}
        if let Some(parent)=path.parent(){private_dir(parent)?;}
        check_vault_path(&path)?;
        let lock=open_exclusive_lock(&path)?;
        let factor=hardware::unseal_factor(&path)?;
        let key=key_from_bytes(master.as_str(), &factor)?;
        let db=read_database(&path,key.clone())?;
        Ok(Self{path,db,key,_instance_lock:lock})
    }
    /// Requires proof of the currently working cold factors before enrolling.
    /// Keep the original factor file offline for recovery.
    pub fn enroll_hardware(&self, master:String, factor_path:&Path)->Result<(),VaultError>{
        let master=Zeroizing::new(master);
        let key=key_from(master.as_str(),factor_path)?;
        let _=read_database(&self.path,key)?;
        hardware::enroll(&self.path,factor_path)
    }
    /// Requires an unlocked session; failure to remove OS key is reported.
    pub fn revoke_hardware(&self)->Result<(),VaultError>{hardware::revoke(&self.path)}
    pub fn change_master_hardware(&mut self,current:String,new_master:String)->Result<(),VaultError>{
        let current=Zeroizing::new(current);let new_master=Zeroizing::new(new_master);
        ensure_master(new_master.as_str())?;
        let factor=hardware::unseal_factor(&self.path)?;
        read_database(&self.path,key_from_bytes(current.as_str(),&factor)?)?;
        let new_key=key_from_bytes(new_master.as_str(),&factor)?;
        persist(&self.path,&self.db,&new_key)?;
        self.key=new_key;
        Ok(())
    }
    fn entry_id(&self, url:&str)->Option<EntryId>{
        self.db.iter_all_entries().find(|e| e.get_url()==Some(url)).map(|e|e.id())
    }
    pub fn list(&self)->Vec<EntrySummary>{
        let mut entries:Vec<EntrySummary>=self.db.iter_all_entries()
            .filter_map(|e|e.get_url().map(|url|EntrySummary{url:url.to_string(),pending:e.get(ROTATION_FIELD).is_some()}))
            .collect();
        entries.sort_by(|a,b|a.url.to_lowercase().cmp(&b.url.to_lowercase()));
        entries
    }
    /// Return an owned zeroizing secret to prevent leaking a borrow of mutable vault state.
    pub fn get(&self,url:&str)->Option<Zeroizing<String>>{
        self.entry_id(url).and_then(|id|self.db.entry(id))
          .and_then(|e|e.get_password().map(|s|Zeroizing::new(s.to_string())))
    }
    pub fn pending(&self,url:&str)->Option<Zeroizing<String>>{
        self.entry_id(url).and_then(|id|self.db.entry(id))
          .and_then(|e|e.get(ROTATION_FIELD).map(|s|Zeroizing::new(s.to_string())))
    }
    fn save(&mut self)->Result<(),VaultError>{
        if let Err(error)=persist(&self.path,&self.db,&self.key){
            // A failed stage/save must not leave in-memory entries modified when
            // the encrypted file has not changed. Revert from the last valid file.
            if let Ok(previous)=read_database(&self.path,self.key.clone()){self.db=previous;}
            return Err(error);
        }
        Ok(())
    }
    pub fn generate(&mut self,url:&str,newline:bool)->Result<(),VaultError>{
        ensure_vault_input(url)?;
        if self.entry_id(url).is_some(){return Err(VaultError::Duplicate);}
        if self.db.iter_all_entries().take(MAX_ENTRIES+1).count()>=MAX_ENTRIES{return Err(VaultError::Input("vault entry limit reached"));}
        let secret=Zeroizing::new(generate_password(39,newline));
        {
            // The root group must outlive the EntryMut borrowed from it.
            let mut root = self.db.root_mut();
            let mut entry = root.add_entry();
            entry.set_unprotected(fields::TITLE,url);
            entry.set_unprotected(fields::URL,url);
            entry.set_protected(fields::PASSWORD,secret.as_str());
        }
        self.save()
    }
    /// Start rotation but keep existing password active. Candidate is saved in encrypted KDBX.
    pub fn begin_rotation(&mut self,url:&str,newline:bool,manual:Option<&str>)->Result<(),VaultError>{
        let id=self.entry_id(url).ok_or(VaultError::NotFound)?;
        if self.db.entry(id).is_some_and(|e| e.get(ROTATION_FIELD).is_some()){return Err(VaultError::PendingRotation);}
        let candidate=Zeroizing::new(match manual {Some(p)=>{ensure_secret(p)?;p.to_string()},None=>generate_password(39,newline)});
        self.db.entry_mut(id).ok_or(VaultError::NotFound)?.set_protected(ROTATION_FIELD,candidate.as_str());
        self.save()
    }
    pub fn finish_rotation(&mut self,url:&str,confirm_updated:bool)->Result<(),VaultError>{
        let id=self.entry_id(url).ok_or(VaultError::NotFound)?;
        // Own the pending secret; do not let a reference escape an Entry wrapper.
        let pending: Zeroizing<String> = self.db.entry(id)
            .and_then(|entry| entry.get(ROTATION_FIELD).map(|value| Zeroizing::new(value.to_owned())))
            .ok_or(VaultError::NoRotation)?;
        {
            let mut entry = self.db.entry_mut(id).ok_or(VaultError::NotFound)?;
            if confirm_updated {entry.set_protected(fields::PASSWORD,pending.as_str());}
            entry.fields.remove(ROTATION_FIELD);
        }
        self.save()
    }
    /// Removes KDBX live entry; historical encrypted backups and filesystem snapshots may retain it.
    pub fn delete(&mut self,url:&str)->Result<(),VaultError>{
        let id=self.entry_id(url).ok_or(VaultError::NotFound)?;
        self.db.entry_mut(id).ok_or(VaultError::NotFound)?.remove();
        self.save()
    }
    /// Re-encrypt KDBX under a new master component after verifying current credentials.
    pub fn change_master(&mut self,current:String,new_master:String,factor_path:&Path)->Result<(),VaultError>{
        let current=Zeroizing::new(current); let new_master=Zeroizing::new(new_master);
        ensure_master(new_master.as_str())?;
        let old_key=key_from(&current,factor_path)?;
        read_database(&self.path,old_key)?; // Reject a mistaken old password before re-keying.
        let new_key=key_from(&new_master,factor_path)?;
        persist(&self.path,&self.db,&new_key)?;
        self.key=new_key;
        Ok(())
    }
    pub fn change_factor(&mut self,current_master:String,old_factor:&Path,new_factor:&Path)->Result<(),VaultError>{
        // Revoke the device binding first and recover using the external factor.
        // A failure must not leave an old device binding silently active.
        if hardware::metadata_path(&self.path).exists() {
            return Err(VaultError::Input("revoke device enrollment before rotating the recovery factor"));
        }
        let master=Zeroizing::new(current_master);
        let old_key=key_from(&master,old_factor)?;
        read_database(&self.path,old_key)?;
        if new_factor.parent() == self.path.parent(){return Err(VaultError::Input("factor must be stored separately from vault"));}
        let new_key=key_from(&master,new_factor)?;
        persist(&self.path,&self.db,&new_key)?;
        self.key=new_key;
        Ok(())
    }
}

/// KDBX saves are always staged in the target directory, checked and renamed atomically.
fn persist(path:&Path, db:&Database, key:&DatabaseKey)->Result<(),VaultError>{
    let parent=path.parent().ok_or(VaultError::Input("vault must have a parent directory"))?;
    if isolation::is_managed_vault(path){private_dir(&isolation::data_root()?)?;}
    private_dir(parent)?;
    let tmp=path.with_extension(format!("stage-{}",filename_suffix()));
    let mut opts=OpenOptions::new();opts.write(true).create_new(true);private_file_opts(&mut opts);
    let mut f=opts.open(&tmp)?;
    if db.save(&mut f,key).is_err(){let _=fs::remove_file(&tmp);return Err(VaultError::Save)}
    f.sync_all()?;
    drop(f);
    if read_database(&tmp,key.clone()).is_err(){let _=fs::remove_file(&tmp);return Err(VaultError::Save);}
    if path.exists(){
        check_vault_path(path)?;
        // The original is preserved until both its encrypted backup and replacement are safe.
        let backups=isolation::backup_dir_for(path)?;
        private_dir(&backups)?;
        let stem=path.file_stem().and_then(|s|s.to_str()).ok_or(VaultError::Input("invalid vault filename"))?;
        let backup=backups.join(format!("{stem}.bak-{}.kdbx",filename_suffix()));
        let mut source=File::open(path)?;
        let mut options=OpenOptions::new();options.write(true).create_new(true);private_file_opts(&mut options);
        let mut dest=options.open(&backup)?;
        std::io::copy(&mut source,&mut dest)?; dest.sync_all()?;
    }
    atomic_replace(&tmp,path)?;
    #[cfg(unix)] {let _=File::open(parent).and_then(|p|p.sync_all());}
    // Keep only two encrypted backups. Users can archive older encrypted generations separately.
    prune_backups(path,2);
    Ok(())
}
#[cfg(not(windows))]
fn atomic_replace(stage:&Path, target:&Path)->Result<(),VaultError>{
    fs::rename(stage,target).map_err(VaultError::Io)
}
#[cfg(windows)]
fn atomic_replace(stage:&Path,target:&Path)->Result<(),VaultError>{
    use std::os::windows::ffi::OsStrExt;
    #[link(name="kernel32")]
    extern "system" {
        fn ReplaceFileW(replaced:*const u16, replacement:*const u16, backup:*const u16, flags:u32, exclude:*const std::ffi::c_void, reserved:*const std::ffi::c_void)->i32;
        fn MoveFileExW(existing:*const u16, newer:*const u16, flags:u32)->i32;
    }
    let to_wide=|path:&Path|path.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let stage_w=to_wide(stage);let dest_w=to_wide(target);
    let replaced=if target.exists(){
        // ReplaceFileW provides same-volume atomic replacement when supported.
        // Never delete the old vault as a fallback for a failed replacement.
        unsafe{ReplaceFileW(dest_w.as_ptr(),stage_w.as_ptr(),std::ptr::null(),2,std::ptr::null(),std::ptr::null())}
    }else{
        // MOVEFILE_WRITE_THROUGH (0x8); stage and target share a directory.
        unsafe{MoveFileExW(stage_w.as_ptr(),dest_w.as_ptr(),8)}
    };
    if replaced==0 {return Err(VaultError::Io(std::io::Error::last_os_error()));}
    Ok(())
}

fn prune_backups(path:&Path, keep:usize){
    let Ok(parent)=isolation::backup_dir_for(path) else{return};
    let Some(stem)=path.file_stem().and_then(|s|s.to_str()) else{return};
    let Ok(rd)=fs::read_dir(&parent) else{return};
    let mut candidates:Vec<_>=rd.flatten().filter_map(|e|{
        let p=e.path();
        let name=p.file_name()?.to_str()?;
        if name.starts_with(&format!("{stem}.bak-")) && name.ends_with(".kdbx") {
            let modified = e.metadata().ok()?.modified().ok()?;
            Some((modified, p))
        } else {
            None
        }
    }).collect();
    candidates.sort_by(|a,b|b.0.cmp(&a.0));
    for (_,p) in candidates.into_iter().skip(keep){let _=fs::remove_file(p);}
}

pub fn generate_password(length:usize,newline:bool)->String{
    assert!((26..=8192).contains(&length));
    let mut rng=OsRng;
    let count=if newline{length-1}else{length};
    let mut chars:Vec<char>=(0..count).map(|_|ALPHABET[rng.gen_range(0..ALPHABET.len())] as char).collect();
    if newline {let pos=rng.gen_range(10..=25);chars.insert(pos,'\n');}
    chars.into_iter().collect()
}

#[cfg(test)] mod tests {
    use super::*;
    #[test]
    fn recovery_key_setup_accepts_existing_folder_without_overwriting() {
        let root = std::env::temp_dir().join(format!("nexyra-recovery-folder-{}", filename_suffix()));
        let folder = root.join("keys");
        fs::create_dir_all(&folder).unwrap();
        let destination = new_factor_destination(&folder).unwrap();
        assert_eq!(destination, folder.join(DEFAULT_RECOVERY_KEY_NAME));
        create_factor_file(&destination).unwrap();
        assert_eq!(fs::metadata(&destination).unwrap().len(), 32);
        assert!(matches!(new_factor_destination(&folder), Err(VaultError::FactorExists)));
        assert!(matches!(create_factor_file(&destination), Err(VaultError::FactorExists)));
        assert!(matches!(create_factor_file(&folder), Err(VaultError::FactorIsDirectory)));
        assert_eq!(fs::metadata(&destination).unwrap().len(), 32);
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn existing_recovery_file_is_not_confused_with_existing_vault() {
        let root = std::env::temp_dir().join(format!("nexyra-factor-exists-{}", filename_suffix()));
        fs::create_dir_all(&root).unwrap();
        let existing = root.join("my-recovery.key");
        fs::write(&existing, b"do-not-overwrite").unwrap();
        assert!(matches!(new_factor_destination(&existing), Err(VaultError::FactorExists)));
        assert!(matches!(create_factor_file(&existing), Err(VaultError::FactorExists)));
        assert_eq!(fs::read(&existing).unwrap(), b"do-not-overwrite");
        let _=fs::remove_dir_all(root);
    }
    #[test] fn generator_meets_exact_policy(){
        for _ in 0..1000 {let p=generate_password(39,true);assert_eq!(p.chars().count(),39);let i=p.find('\n').unwrap();assert!((10..=25).contains(&i));}
        assert_eq!(generate_password(39,false).chars().count(),39);
    }
    #[test] fn wrong_factor_is_not_a_ui_only_gate() {
        let dir=std::env::temp_dir().join(format!("nexyra-kdbx-factor-{}",filename_suffix()));
        let f1_dir=std::env::temp_dir().join(format!("nexyra-factor-a-{}",filename_suffix()));
        let f2_dir=std::env::temp_dir().join(format!("nexyra-factor-b-{}",filename_suffix()));
        for p in [&dir,&f1_dir,&f2_dir] {private_dir(p).unwrap();}
        let db=dir.join("vault.kdbx"); let k1=f1_dir.join("keyfile");let k2=f2_dir.join("keyfile");
        create_factor_file(&k1).unwrap();create_factor_file(&k2).unwrap();
        let session=Session::create(db.clone(),"test master passphrase with sufficient length".into(),&k1).unwrap();
        drop(session);
        assert!(Session::unlock(db.clone(),"test master passphrase with sufficient length".into(),&k2).is_err());
        assert!(Session::unlock(db.clone(),"incorrect master password".into(),&k1).is_err());
        assert!(Session::unlock(db.clone(),"test master passphrase with sufficient length".into(),&k1).is_ok());
        let _=fs::remove_dir_all(&dir);let _=fs::remove_dir_all(&f1_dir);let _=fs::remove_dir_all(&f2_dir);
    }
    #[test] fn pending_rotation_cancel_keeps_original() {
        let dir=std::env::temp_dir().join(format!("nexyra-kdbx-cancel-{}",filename_suffix()));
        let fdir=std::env::temp_dir().join(format!("nexyra-key-cancel-{}",filename_suffix()));
        private_dir(&dir).unwrap();private_dir(&fdir).unwrap();
        let path=dir.join("vault.kdbx");let factor=fdir.join("keyfile");
        create_factor_file(&factor).unwrap();
        let mut session=Session::create(path.clone(),"test master passphrase with sufficient length".into(),&factor).unwrap();
        session.generate("https://github.com",false).unwrap();
        let original=session.get("https://github.com").unwrap();
        session.begin_rotation("https://github.com",false,Some("replacement value not yet activated")).unwrap();
        assert!(session.pending("https://github.com").is_some());
        session.finish_rotation("https://github.com",false).unwrap();
        assert_eq!(session.get("https://github.com").as_deref().map(String::as_str),Some(original.as_str()));
        assert!(session.pending("https://github.com").is_none());
        drop(session);
        let _=fs::remove_dir_all(dir);let _=fs::remove_dir_all(fdir);
    }
    #[test] fn roundtrip_rotation_delete_and_rekey() {
        let dir=std::env::temp_dir().join(format!("nexyra-v2-test-{}",filename_suffix()));
        let factor_dir=std::env::temp_dir().join(format!("nexyra-v2-factor-{}",filename_suffix()));
        private_dir(&dir).unwrap(); private_dir(&factor_dir).unwrap();
        let path=dir.join("vault.kdbx");let factor=factor_dir.join("factor.key");
        create_factor_file(&factor).unwrap();
        let mut s=Session::create(path.clone(),"correct horse battery staple 2".into(),&factor).unwrap();
        s.generate("https://gitlab.com",false).unwrap();
        let original=s.get("https://gitlab.com").unwrap().to_string();
        s.begin_rotation("https://gitlab.com",true,None).unwrap();
        assert_eq!(s.get("https://gitlab.com").as_deref().map(String::as_str),Some(original.as_str()));
        assert_eq!(s.pending("https://gitlab.com").unwrap().chars().count(),39);
        s.finish_rotation("https://gitlab.com",true).unwrap();
        assert_ne!(s.get("https://gitlab.com").as_deref().map(String::as_str),Some(original.as_str()));
        s.change_master("correct horse battery staple 2".into(),"another very long master passphrase".into(),&factor).unwrap();
        drop(s);
        assert!(Session::unlock(path.clone(),"correct horse battery staple 2".into(),&factor).is_err());
        let mut s=Session::unlock(path.clone(),"another very long master passphrase".into(),&factor).unwrap();
        s.delete("https://gitlab.com").unwrap();assert_eq!(s.list().len(),0);
        drop(s);
        let _=fs::remove_dir_all(dir);let _=fs::remove_dir_all(factor_dir);
    }
}
