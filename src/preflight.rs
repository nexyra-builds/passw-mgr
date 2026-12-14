//! Conservative *unauthenticated* KDBX4 preflight. All lengths/costs are attacker-controlled.
//! This is not a KDBX parser or an integrity check; the KDBX library authenticates after KDF.
use crate::VaultError;

const ARGON2ID_UUID: [u8; 16] = [0x9e,0x29,0x8b,0x19,0x56,0xdb,0x47,0x73,0xb2,0x3d,0xfc,0x3e,0xc6,0xf0,0xa1,0xe6];
const MAX_SIZE: usize = 16 * 1024 * 1024;
const MAX_HEADER: usize = 128 * 1024;

pub fn check(data: &[u8]) -> Result<(), VaultError> {
    if data.len() > MAX_SIZE || data.len() < 24 { return Err(VaultError::UnsafeHeader); }
    if data.get(0..8) != Some(&[0x03,0xd9,0xa2,0x9a,0x67,0xfb,0x4b,0xb5][..]) { return Err(VaultError::UnsafeHeader); }
    let version = u32::from_le_bytes(data[8..12].try_into().map_err(|_| VaultError::UnsafeHeader)?);
    if (version >> 16) != 4 { return Err(VaultError::UnsafeHeader); }
    let mut at = 12_usize;
    let mut seen_kdf = false;
    let mut seen_end = false;
    let mut compression = None;
    while at + 5 <= data.len() && at < MAX_HEADER {
        let id = data[at]; at += 1;
        let size = u32::from_le_bytes(data[at..at+4].try_into().map_err(|_| VaultError::UnsafeHeader)?) as usize; at += 4;
        if size > MAX_HEADER || at.checked_add(size).ok_or(VaultError::UnsafeHeader)? > data.len() || at+size > MAX_HEADER { return Err(VaultError::UnsafeHeader); }
        let part = &data[at..at+size]; at += size;
        match id {
            0 => { seen_end = true; break; }
            3 => {
                if part.len() != 4 || compression.replace(u32::from_le_bytes(part.try_into().map_err(|_| VaultError::UnsafeHeader)?)).is_some() { return Err(VaultError::UnsafeHeader); }
            }
            11 => {
                if seen_kdf { return Err(VaultError::UnsafeHeader); }
                check_kdf(part)?; seen_kdf = true;
            }
            _ => {}
        }
    }
    // New Nexyra vaults never use gzip. Reject it on import until a bounded
    // decompression strategy and corpus-based parser review are complete.
    if !seen_kdf || !seen_end || compression != Some(0) { return Err(VaultError::UnsafeHeader); }
    Ok(())
}

fn take<'a>(bytes: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8], VaultError> {
    let end = at.checked_add(n).ok_or(VaultError::UnsafeHeader)?;
    let slice = bytes.get(*at..end).ok_or(VaultError::UnsafeHeader)?;
    *at = end;
    Ok(slice)
}
fn read_u32(data: &[u8], at: &mut usize) -> Result<u32, VaultError> {
    Ok(u32::from_le_bytes(take(data,at,4)?.try_into().map_err(|_| VaultError::UnsafeHeader)?))
}
fn read_u64_value(data: &[u8]) -> Result<u64, VaultError> {
    Ok(u64::from_le_bytes(data.try_into().map_err(|_| VaultError::UnsafeHeader)?))
}
fn check_kdf(dict: &[u8]) -> Result<(), VaultError> {
    if dict.len() < 2 || dict[..2] != [0x00,0x01] { return Err(VaultError::UnsafeHeader); }
    let mut at=2;
    let mut alg=None; let mut memory=None; let mut iterations=None; let mut parallel=None; let mut version=None;
    let mut fields=0;
    loop {
        fields += 1; if fields > 32 { return Err(VaultError::UnsafeHeader); }
        let typ=*take(dict,&mut at,1)?.first().ok_or(VaultError::UnsafeHeader)?;
        if typ == 0 { break; }
        let n=read_u32(dict,&mut at)? as usize;
        if n>48 { return Err(VaultError::UnsafeHeader); }
        let name=take(dict,&mut at,n)?;
        let len=read_u32(dict,&mut at)? as usize;
        if len>128 { return Err(VaultError::UnsafeHeader); }
        let value=take(dict,&mut at,len)?;
        match name {
            b"$UUID" => { if typ!=0x42 || alg.replace(value.to_vec()).is_some() { return Err(VaultError::UnsafeHeader); } }
            b"M" => { if typ!=0x05 || memory.replace(read_u64_value(value)?).is_some() { return Err(VaultError::UnsafeHeader); } }
            b"I" => { if typ!=0x05 || iterations.replace(read_u64_value(value)?).is_some() { return Err(VaultError::UnsafeHeader); } }
            b"P" => { if typ!=0x04 || parallel.replace(u32::from_le_bytes(value.try_into().map_err(|_| VaultError::UnsafeHeader)?)).is_some() { return Err(VaultError::UnsafeHeader); } }
            b"V" => { if typ!=0x04 || version.replace(u32::from_le_bytes(value.try_into().map_err(|_| VaultError::UnsafeHeader)?)).is_some() { return Err(VaultError::UnsafeHeader); } }
            _=>{}
        }
    }
    if at != dict.len() || alg.as_deref() != Some(&ARGON2ID_UUID[..]) || version != Some(0x13) { return Err(VaultError::UnsafeHeader); }
    let (Some(m),Some(i),Some(p)) = (memory,iterations,parallel) else { return Err(VaultError::UnsafeHeader); };
    if !(16*1024*1024..=256*1024*1024).contains(&m) || !(1..=10).contains(&i) || !(1..=8).contains(&p) || m.saturating_mul(i) > 1024*1024*1024 { return Err(VaultError::UnsafeHeader); }
    Ok(())
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn rejects_corruption_and_tiny_files() {
        assert!(check(b"").is_err());
        assert!(check(&vec![0_u8; 40]).is_err());
        assert!(check(&vec![0_u8; MAX_SIZE+1]).is_err());
    }
}
