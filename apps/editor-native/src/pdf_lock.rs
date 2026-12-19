//! 열기 암호 and 사용 권한 for a saved PDF: the AES-256 security handler of ISO 32000-2
//! (revision 6), with Windows' own AES and random numbers.

use sha2::{Digest, Sha256, Sha384, Sha512};

use crate::pdf_finish::{damaged, hex_string, value_end};

/// 열기 암호, 권한 암호 and what a reader without the latter may do.
#[derive(Clone, Default)]
pub(crate) struct PdfLock {
    /// Empty opens without a password.
    pub(crate) open: String,
    /// Empty uses a random one: the permissions then cannot be lifted.
    pub(crate) owner: String,
    pub(crate) print: bool,
    pub(crate) copy: bool,
    pub(crate) change: bool,
    pub(crate) annotate: bool,
}

/// The revision 6 password hash of ISO 32000-2, 7.6.4.3.4.
fn password_hash(password: &[u8], salt: &[u8], extra: &[u8]) -> Result<[u8; 32], String> {
    let mut key = Sha256::new().chain_update(password).chain_update(salt).chain_update(extra).finalize().to_vec();
    let mut round = 0_u32;
    loop {
        let mut block = Vec::with_capacity(password.len() + key.len() + extra.len());
        block.extend(password);
        block.extend(&key);
        block.extend(extra);
        let mixed = aes_cbc(&key[..16], &key[16..32], &block.repeat(64), false)?;
        key = match mixed[..16].iter().map(|byte| u32::from(*byte)).sum::<u32>() % 3 {
            0 => Sha256::digest(&mixed).to_vec(),
            1 => Sha384::digest(&mixed).to_vec(),
            _ => Sha512::digest(&mixed).to_vec(),
        };
        round += 1;
        if round >= 64 && u32::from(mixed[mixed.len() - 1]) <= round - 32 {
            break;
        }
    }
    let mut out = [0; 32];
    out.copy_from_slice(&key[..32]);
    Ok(out)
}

impl PdfLock {
    /// The encryption dictionary and the file's key.
    pub(crate) fn dictionary(&self) -> Result<(Vec<u8>, [u8; 32]), String> {
        // A password counts up to 127 bytes of UTF-8.
        let cut = |text: &str| -> Vec<u8> {
            let mut end = text.len().min(127);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.as_bytes()[..end].to_vec()
        };
        let mut key = [0_u8; 32];
        random(&mut key)?;
        let mut salts = [0_u8; 32];
        random(&mut salts)?;
        let user = cut(&self.open);
        let owner = if self.owner.is_empty() {
            let mut unknown = [0_u8; 32];
            random(&mut unknown)?;
            unknown.to_vec()
        } else {
            cut(&self.owner)
        };
        let mut user_entry = password_hash(&user, &salts[..8], &[])?.to_vec();
        user_entry.extend(&salts[..16]);
        let user_key = aes_cbc(&password_hash(&user, &salts[8..16], &[])?, &[0; 16], &key, false)?;
        let mut owner_entry = password_hash(&owner, &salts[16..24], &user_entry)?.to_vec();
        owner_entry.extend(&salts[16..32]);
        let owner_key = aes_cbc(&password_hash(&owner, &salts[24..32], &user_entry)?, &[0; 16], &key, false)?;
        // Bits 7, 8 and 13 up are always 1; bit 10 keeps reading aloud allowed.
        let mut allowed = 0xFFFF_F0C0_u32 | 1 << 9;
        if self.print {
            allowed |= 1 << 2 | 1 << 11;
        }
        if self.change {
            allowed |= 1 << 3 | 1 << 10;
        }
        if self.copy {
            allowed |= 1 << 4;
        }
        if self.annotate {
            allowed |= 1 << 5 | 1 << 8;
        }
        let mut block = [0xFF_u8; 16];
        block[..4].copy_from_slice(&allowed.to_le_bytes());
        block[8..12].copy_from_slice(b"Tadb");
        random(&mut block[12..])?;
        // One block under a zero vector is the plain form the dictionary asks for.
        let permissions = aes_cbc(&key, &[0; 16], &block, false)?;
        let mut out = b"<< /Filter /Standard /V 5 /R 6 /Length 256 /CF << /StdCF << /CFM /AESV3 /AuthEvent /DocOpen /Length 32 >> >> /StmF /StdCF /StrF /StdCF /EncryptMetadata true".to_vec();
        out.extend(format!(" /P {}", allowed as i32).bytes());
        for (name, value) in [("U", &user_entry), ("UE", &user_key), ("O", &owner_entry), ("OE", &owner_key), ("Perms", &permissions)] {
            out.extend(format!(" /{name} ").bytes());
            out.extend(hex_string(value));
        }
        out.extend(b" >>");
        Ok((out, key))
    }
}

pub(crate) fn encrypt_data(data: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, String> {
    let mut vector = [0_u8; 16];
    random(&mut vector)?;
    let mut out = vector.to_vec();
    out.extend(aes_cbc(key, &vector, data, true)?);
    Ok(out)
}

/// `value` with each string in it encrypted.
pub(crate) fn encrypt_strings(value: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(value.len());
    let mut at = 0;
    while at < value.len() {
        if value[at..].starts_with(b"<<") {
            out.extend(b"<<");
            at += 2;
        } else if matches!(value[at], b'(' | b'<') {
            let end = value_end(value, at).ok_or_else(damaged)?;
            out.extend(hex_string(&encrypt_data(&string_bytes(&value[at..end]), key)?));
            at = end;
        } else {
            out.push(value[at]);
            at += 1;
        }
    }
    Ok(out)
}

/// The bytes a `(...)` or `<...>` string stands for.
fn string_bytes(source: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if source.first() == Some(&b'<') {
        let digits: Vec<u8> = source.iter().filter_map(|byte| (*byte as char).to_digit(16).map(|digit| digit as u8)).collect();
        for pair in digits.chunks(2) {
            out.push(pair[0] << 4 | pair.get(1).copied().unwrap_or(0));
        }
        return out;
    }
    let body = &source[1..source.len() - 1];
    let mut at = 0;
    while at < body.len() {
        if body[at] != b'\\' {
            out.push(body[at]);
            at += 1;
            continue;
        }
        at += 1;
        let Some(&escaped) = body.get(at) else { break };
        at += 1;
        match escaped {
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'0'..=b'7' => {
                let mut value = u32::from(escaped - b'0');
                for _ in 0..2 {
                    let Some(&(digit @ b'0'..=b'7')) = body.get(at) else { break };
                    value = value * 8 + u32::from(digit - b'0');
                    at += 1;
                }
                out.push(value as u8);
            }
            b'\r' | b'\n' => {}
            other => out.push(other),
        }
    }
    out
}

pub(crate) fn random(buffer: &mut [u8]) -> Result<(), String> {
    use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    unsafe { BCryptGenRandom(None, buffer, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|_| "암호화에 쓸 난수를 만들 수 없습니다.".to_owned())
}

/// AES in CBC mode with a 16 or 32 byte key; `padded` adds the usual padding, otherwise `data`
/// is whole blocks.
fn aes_cbc(key: &[u8], vector: &[u8], data: &[u8], padded: bool) -> Result<Vec<u8>, String> {
    use windows::Win32::Security::Cryptography::{
        BCRYPT_AES_CBC_ALG_HANDLE, BCRYPT_BLOCK_PADDING, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCryptDestroyKey, BCryptEncrypt, BCryptGenerateSymmetricKey,
    };
    let failed = |_| "PDF를 암호화할 수 없습니다.".to_owned();
    let mut handle = BCRYPT_KEY_HANDLE::default();
    unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_CBC_ALG_HANDLE, &mut handle, None, key, 0) }.ok().map_err(failed)?;
    let mut vector = vector.to_vec();
    let mut out = vec![0_u8; data.len() + 16];
    let mut written = 0;
    let flags = if padded { BCRYPT_BLOCK_PADDING } else { BCRYPT_FLAGS(0) };
    let result = unsafe { BCryptEncrypt(handle, Some(data), None, Some(&mut vector), Some(&mut out), &mut written, flags) }.ok().map_err(failed);
    let _ = unsafe { BCryptDestroyKey(handle) };
    result?;
    out.truncate(written as usize);
    Ok(out)
}
