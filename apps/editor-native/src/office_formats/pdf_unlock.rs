//! Opening a PDF locked with a password: the standard security handler of ISO 32000, revisions 2
//! to 6, with Windows' own AES and MD5. Only streams are opened; nothing the conversion reads is
//! a string outside one.
use sha2::{Digest, Sha256, Sha384, Sha512};
use windows::Win32::Security::Cryptography::{
    BCRYPT_AES_CBC_ALG_HANDLE, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCRYPT_MD5_ALG_HANDLE, BCryptDecrypt, BCryptDestroyKey, BCryptEncrypt, BCryptGenerateSymmetricKey,
    BCryptHash,
};

use super::pdf_parse::PdfError;

/// What fills up a password of fewer than 32 bytes.
const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08, 0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C,
    0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];
/// Taking out text and pictures, among the permissions.
const COPYING: i32 = 1 << 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cipher {
    /// The streams are as they are.
    Plain,
    Rc4,
    Aes128,
    Aes256,
}

/// What the file's encryption dictionary says.
#[derive(Debug, Clone)]
pub struct Lock {
    pub cipher: Cipher,
    pub revision: i32,
    /// The key's length in bytes.
    pub length: usize,
    pub permissions: i32,
    pub owner: Vec<u8>,
    pub user: Vec<u8>,
    pub owner_key: Vec<u8>,
    pub user_key: Vec<u8>,
    /// The first part of the file's ID.
    pub id: Vec<u8>,
    pub metadata: bool,
}

pub struct Key {
    cipher: Cipher,
    key: Vec<u8>,
}

impl Lock {
    /// The file's key, when `password` is its user's or its owner's. A user may take the text out
    /// only when the file allows it.
    pub fn open(&self, password: &str) -> Result<Key, PdfError> {
        let (key, owner) = if self.revision >= 5 { self.open_new(password) } else { self.open_old(password) }.ok_or(PdfError::Password)?;
        if !owner && self.permissions & COPYING == 0 {
            return Err(PdfError::NoCopying);
        }
        Ok(Key { cipher: self.cipher, key })
    }

    fn open_old(&self, password: &str) -> Option<(Vec<u8>, bool)> {
        if self.owner.len() < 32 || self.user.len() < 16 {
            return None;
        }
        // These files know only letters of one byte.
        let padded = |password: &str| -> Vec<u8> {
            password.chars().map(|letter| u8::try_from(u32::from(letter)).unwrap_or(b'?')).chain(PAD).take(32).collect()
        };
        let typed = padded(password);
        let length = if self.revision == 2 { 5 } else { self.length.clamp(5, 16) };
        let mut hash = md5(&typed)?;
        if self.revision >= 3 {
            for _ in 0..50 {
                hash = md5(&hash)?;
            }
        }
        let mut user = self.owner[..32].to_vec();
        let turns = if self.revision == 2 { 1u8 } else { 20 };
        for turn in (0..turns).rev() {
            let key: Vec<u8> = hash[..length].iter().map(|byte| byte ^ turn).collect();
            user = rc4(&key, &user);
        }
        // The owner's password hides the user's.
        if let Some(key) = self.user_file_key(&user, length) {
            return Some((key, true));
        }
        self.user_file_key(&typed, length).map(|key| (key, false))
    }

    /// The file's key when `padded` is the user's password.
    fn user_file_key(&self, padded: &[u8], length: usize) -> Option<Vec<u8>> {
        let mut seed = padded.to_vec();
        seed.extend_from_slice(&self.owner[..32]);
        seed.extend_from_slice(&self.permissions.to_le_bytes());
        seed.extend_from_slice(&self.id);
        if self.revision >= 4 && !self.metadata {
            seed.extend_from_slice(&[0xFF; 4]);
        }
        let mut hash = md5(&seed)?;
        if self.revision >= 3 {
            for _ in 0..50 {
                hash = md5(&hash[..length])?;
            }
        }
        let key = hash[..length].to_vec();
        let known = if self.revision == 2 {
            self.user.get(..32)? == rc4(&key, &PAD)
        } else {
            let mut seed = PAD.to_vec();
            seed.extend_from_slice(&self.id);
            let mut proof = md5(&seed)?.to_vec();
            for turn in 0..20u8 {
                let key: Vec<u8> = key.iter().map(|byte| byte ^ turn).collect();
                proof = rc4(&key, &proof);
            }
            self.user[..16] == proof
        };
        known.then_some(key)
    }

    fn open_new(&self, password: &str) -> Option<(Vec<u8>, bool)> {
        if self.owner.len() < 48 || self.user.len() < 48 || self.owner_key.len() < 32 || self.user_key.len() < 32 {
            return None;
        }
        // A password counts up to 127 bytes of UTF-8.
        let password = &password.as_bytes()[..password.len().min(127)];
        let hash = |salt: &[u8], extra: &[u8]| if self.revision == 5 {
            Some(Sha256::new().chain_update(password).chain_update(salt).chain_update(extra).finalize().to_vec())
        } else {
            long_hash(password, salt, extra)
        };
        let user = &self.user[..48];
        if hash(&self.owner[32..40], user)? == self.owner[..32] {
            return Some((aes(&hash(&self.owner[40..48], user)?, &[0; 16], &self.owner_key[..32], false)?, true));
        }
        if hash(&user[32..40], &[])? == user[..32] {
            return Some((aes(&hash(&user[40..48], &[])?, &[0; 16], &self.user_key[..32], false)?, false));
        }
        None
    }
}

impl Key {
    /// The bytes of the stream of object `id`, as they were before the file was locked.
    pub fn stream(&self, (id, generation): (u32, u32), data: &[u8]) -> Option<Vec<u8>> {
        if self.cipher == Cipher::Plain {
            return Some(data.to_vec());
        }
        let own = if self.cipher == Cipher::Aes256 {
            self.key.clone()
        } else {
            let mut seed = self.key.clone();
            seed.extend_from_slice(&id.to_le_bytes()[..3]);
            seed.extend_from_slice(&generation.to_le_bytes()[..2]);
            if self.cipher == Cipher::Aes128 {
                seed.extend_from_slice(b"sAlT");
            }
            md5(&seed)?[..(self.key.len() + 5).min(16)].to_vec()
        };
        if self.cipher == Cipher::Rc4 {
            return Some(rc4(&own, data));
        }
        // The first block only starts the chain; what is short of a block is the file's line end.
        let (vector, blocks) = data.split_at_checked(16)?;
        let blocks = &blocks[..blocks.len() / 16 * 16];
        if blocks.is_empty() {
            return Some(Vec::new());
        }
        let mut out = aes(&own, vector, blocks, false)?;
        // The last byte tells how many were put after the end.
        let added = usize::from(*out.last()?);
        if (1..=16).contains(&added) {
            out.truncate(out.len() - added);
        }
        Some(out)
    }
}

/// The hash of revision 6, ISO 32000-2 7.6.4.3.4.
fn long_hash(password: &[u8], salt: &[u8], extra: &[u8]) -> Option<Vec<u8>> {
    let mut key = Sha256::new().chain_update(password).chain_update(salt).chain_update(extra).finalize().to_vec();
    let mut round = 0u32;
    loop {
        let mixed = aes(&key[..16], &key[16..32], &[password, &key, extra].concat().repeat(64), true)?;
        key = match mixed[..16].iter().map(|byte| u32::from(*byte)).sum::<u32>() % 3 {
            0 => Sha256::digest(&mixed).to_vec(),
            1 => Sha384::digest(&mixed).to_vec(),
            _ => Sha512::digest(&mixed).to_vec(),
        };
        round += 1;
        if round >= 64 && u32::from(*mixed.last()?) <= round - 32 {
            key.truncate(32);
            return Some(key);
        }
    }
}

fn md5(data: &[u8]) -> Option<[u8; 16]> {
    let mut out = [0; 16];
    unsafe { BCryptHash(BCRYPT_MD5_ALG_HANDLE, None, data, &mut out) }.ok().ok()?;
    Some(out)
}

/// RC4 both ways.
fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut table: [u8; 256] = std::array::from_fn(|index| index as u8);
    let mut other = 0u8;
    for index in 0..256 {
        other = other.wrapping_add(table[index]).wrapping_add(key[index % key.len()]);
        table.swap(index, usize::from(other));
    }
    let (mut one, mut other) = (0u8, 0u8);
    data.iter().map(|byte| {
        one = one.wrapping_add(1);
        other = other.wrapping_add(table[usize::from(one)]);
        table.swap(usize::from(one), usize::from(other));
        byte ^ table[usize::from(table[usize::from(one)].wrapping_add(table[usize::from(other)]))]
    }).collect()
}

/// Whole blocks through AES in CBC mode, locked or opened, without padding.
fn aes(key: &[u8], vector: &[u8], data: &[u8], locking: bool) -> Option<Vec<u8>> {
    let mut handle = BCRYPT_KEY_HANDLE::default();
    unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_CBC_ALG_HANDLE, &mut handle, None, key, 0) }.ok().ok()?;
    let mut vector = vector.to_vec();
    let mut out = vec![0u8; data.len()];
    let mut written = 0;
    let done = if locking {
        unsafe { BCryptEncrypt(handle, Some(data), None, Some(&mut vector), Some(&mut out), &mut written, BCRYPT_FLAGS(0)) }
    } else {
        unsafe { BCryptDecrypt(handle, Some(data), None, Some(&mut vector), Some(&mut out), &mut written, BCRYPT_FLAGS(0)) }
    }.ok();
    let _ = unsafe { BCryptDestroyKey(handle) };
    done.ok()?;
    out.truncate(written as usize);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rc4_gives_the_published_vector() {
        assert_eq!(rc4(b"Key", b"Plaintext"), [0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]);
        assert_eq!(md5(b"").unwrap()[..4], [0xD4, 0x1D, 0x8C, 0xD9]);
    }

    /// A lock made as a writer of revision 3 files makes one.
    fn lock(user: &str, owner: &str, permissions: i32) -> Lock {
        let padded = |text: &str| text.bytes().chain(PAD).take(32).collect::<Vec<u8>>();
        let mut hash = md5(&padded(owner)).unwrap();
        for _ in 0..50 {
            hash = md5(&hash).unwrap();
        }
        let mut hidden = padded(user);
        for turn in 0..20u8 {
            hidden = rc4(&hash.map(|byte| byte ^ turn), &hidden);
        }
        let mut lock = Lock {
            cipher: Cipher::Rc4, revision: 3, length: 16, permissions, owner: hidden, user: vec![0; 32], owner_key: Vec::new(), user_key: Vec::new(),
            id: b"0123456789abcdef".to_vec(), metadata: true,
        };
        let seed = [padded(user).as_slice(), &lock.owner, &permissions.to_le_bytes(), &lock.id].concat();
        let mut key = md5(&seed).unwrap();
        for _ in 0..50 {
            key = md5(&key).unwrap();
        }
        let mut proof = md5(&[&PAD[..], &lock.id].concat()).unwrap().to_vec();
        for turn in 0..20u8 {
            proof = rc4(&key.map(|byte| byte ^ turn), &proof);
        }
        lock.user[..16].copy_from_slice(&proof);
        lock
    }

    #[test]
    fn the_user_and_the_owner_open_a_file_and_no_one_else_does() {
        let locked = lock("open", "boss", -4);
        let key = locked.open("open").unwrap();
        assert_eq!(locked.open("boss").unwrap().key, key.key);
        assert_eq!(locked.open("").err(), Some(PdfError::Password));
        let hidden = key.stream((7, 0), "비밀".as_bytes()).unwrap();
        assert_eq!(key.stream((7, 0), &hidden).unwrap(), "비밀".as_bytes());
        assert_ne!(key.stream((8, 0), &hidden).unwrap(), "비밀".as_bytes());
        let kept = lock("", "boss", -4 & !COPYING);
        assert_eq!(kept.open("").err(), Some(PdfError::NoCopying));
        assert!(kept.open("boss").is_ok());
    }
}
