//! Passwords that protect part of a document: the 쓰기 암호 record and the originals of protected
//! personal details. Windows' own cryptography does the work: PBKDF2 with HMAC-SHA-256 turns a
//! password and a random salt into a key, and AES-256-GCM encrypts, so a wrong password or a
//! changed text is refused instead of giving a wrong original.
//!
//! The document holds only these texts, all numbers in hexadecimal except the iteration count:
//! - 쓰기 암호: `JueonyWrite:1:<iterations>:<salt>:<derived key>`
//! - a detail: `<iterations>:<salt>:<nonce>:<cipher and 16-byte tag>`

use windows::Win32::Security::Cryptography::{
    BCRYPT_AES_GCM_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
    BCRYPT_FLAGS, BCRYPT_HMAC_SHA256_ALG_HANDLE, BCRYPT_KEY_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDecrypt,
    BCryptDeriveKeyPBKDF2, BCryptDestroyKey, BCryptEncrypt, BCryptGenRandom, BCryptGenerateSymmetricKey,
};
use zeroize::Zeroizing;

const ITERATIONS: u64 = 210_000;
/// A record asking for more work than this is not one Jueony wrote.
const MAX_ITERATIONS: u64 = 2_000_000;
const SALT: usize = 16;
const NONCE: usize = 12;
const TAG: usize = 16;
const WRITE_PREFIX: &str = "JueonyWrite:1:";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

fn random<const N: usize>() -> Option<[u8; N]> {
    let mut bytes = [0_u8; N];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(bytes)
}

fn derive(password: &str, salt: &[u8], iterations: u64) -> Option<Zeroizing<[u8; 32]>> {
    if password.is_empty() || !(1..=MAX_ITERATIONS).contains(&iterations) {
        return None;
    }
    let mut key = Zeroizing::new([0_u8; 32]);
    unsafe {
        BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(password.as_bytes()), Some(salt), iterations, &mut key[..], 0)
    }.is_ok().then_some(key)
}

/// The 쓰기 암호 record for `password`.
pub(crate) fn write_record(password: &str) -> Option<String> {
    let salt = random::<SALT>()?;
    let key = derive(password, &salt, ITERATIONS)?;
    Some(format!("{WRITE_PREFIX}{ITERATIONS}:{}:{}", hex(&salt), hex(&key[..])))
}

/// Whether `password` is the one `record` was made from. An unreadable record matches nothing.
pub(crate) fn write_record_matches(record: &str, password: &str) -> bool {
    (|| {
        let mut parts = record.strip_prefix(WRITE_PREFIX)?.split(':');
        let iterations = parts.next()?.parse().ok()?;
        let salt = unhex(parts.next()?)?;
        let expected = unhex(parts.next()?)?;
        let key = derive(password, &salt, iterations)?;
        let same = expected.len() == key.len()
            && expected.iter().zip(key.iter()).fold(0_u8, |difference, (a, b)| difference | (a ^ b)) == 0;
        (parts.next().is_none() && same).then_some(())
    })().is_some()
}

/// The key a password gives with one salt. Details protected together share it, so releasing many
/// derives it once.
pub(crate) struct SealKey {
    iterations: u64,
    salt: Vec<u8>,
    key: Zeroizing<[u8; 32]>,
}

impl SealKey {
    pub(crate) fn new(password: &str) -> Option<Self> {
        let salt = random::<SALT>()?.to_vec();
        let key = derive(password, &salt, ITERATIONS)?;
        Some(Self { iterations: ITERATIONS, salt, key })
    }

    /// The key that `password` gives for the sealed text `sealed`.
    fn for_sealed(password: &str, sealed: &str) -> Option<Self> {
        let mut parts = sealed.split(':');
        let iterations = parts.next()?.parse().ok()?;
        let salt = unhex(parts.next()?)?;
        let key = derive(password, &salt, iterations)?;
        Some(Self { iterations, salt, key })
    }

    fn fits(&self, sealed: &str) -> bool {
        sealed.starts_with(&format!("{}:{}:", self.iterations, hex(&self.salt)))
    }

    pub(crate) fn seal(&self, plain: &str) -> Option<String> {
        let nonce = random::<NONCE>()?;
        let mut tag = [0_u8; TAG];
        let cipher = gcm(&self.key, &nonce, &mut tag, plain.as_bytes(), true)?;
        Some(format!("{}:{}:{}:{}{}", self.iterations, hex(&self.salt), hex(&nonce), hex(&cipher), hex(&tag)))
    }

    fn open(&self, sealed: &str) -> Option<Zeroizing<String>> {
        let mut parts = sealed.split(':').skip(2);
        let nonce: [u8; NONCE] = unhex(parts.next()?)?.try_into().ok()?;
        let body = unhex(parts.next()?)?;
        let (cipher, tag) = body.split_at(body.len().checked_sub(TAG)?);
        let mut tag: [u8; TAG] = tag.try_into().ok()?;
        let plain = gcm(&self.key, &nonce, &mut tag, cipher, false)?;
        if parts.next().is_some() {
            return None;
        }
        String::from_utf8(plain.to_vec()).ok().map(Zeroizing::new)
    }
}

/// Opens sealed texts with one password, keeping the key while the salt stays the same.
pub(crate) struct Opener<'a> {
    password: &'a str,
    key: Option<SealKey>,
}

impl<'a> Opener<'a> {
    pub(crate) fn new(password: &'a str) -> Self {
        Self { password, key: None }
    }

    /// The original text of `sealed`, or None when the password is not the one it was sealed with.
    pub(crate) fn open(&mut self, sealed: &str) -> Option<Zeroizing<String>> {
        if !self.key.as_ref().is_some_and(|key| key.fits(sealed)) {
            self.key = SealKey::for_sealed(self.password, sealed);
        }
        self.key.as_ref()?.open(sealed)
    }

    /// The key of the last text opened, to seal more under the same password.
    pub(crate) fn into_key(self) -> Option<SealKey> {
        self.key
    }
}

fn gcm(key: &[u8; 32], nonce: &[u8; NONCE], tag: &mut [u8; TAG], input: &[u8], encrypt: bool) -> Option<Zeroizing<Vec<u8>>> {
    let mut handle = BCRYPT_KEY_HANDLE::default();
    if !unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut handle, None, key, 0) }.is_ok() {
        return None;
    }
    let mut nonce = *nonce;
    let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
        pbNonce: nonce.as_mut_ptr(),
        cbNonce: NONCE as u32,
        pbTag: tag.as_mut_ptr(),
        cbTag: TAG as u32,
        ..Default::default()
    };
    let padding = Some(std::ptr::from_ref(&info).cast());
    let mut output = Zeroizing::new(vec![0_u8; input.len()]);
    let mut written = 0_u32;
    let status = unsafe {
        if encrypt {
            BCryptEncrypt(handle, Some(input), padding, None, Some(&mut output[..]), &mut written, BCRYPT_FLAGS(0))
        } else {
            BCryptDecrypt(handle, Some(input), padding, None, Some(&mut output[..]), &mut written, BCRYPT_FLAGS(0))
        }
    };
    let _ = unsafe { BCryptDestroyKey(handle) };
    (status.is_ok() && written as usize == input.len()).then_some(output)
}

#[cfg(test)]
mod tests {
    use super::{Opener, SealKey, write_record, write_record_matches};

    #[test]
    fn only_the_password_opens_what_it_sealed() {
        let key = SealKey::new("비밀번호1").unwrap();
        let sealed = key.seal("010-1234-5678").unwrap();
        assert!(!sealed.contains("1234-5678"));
        assert_eq!(Opener::new("비밀번호1").open(&sealed).unwrap().as_str(), "010-1234-5678");
        assert!(Opener::new("비밀번호2").open(&sealed).is_none());
        let record = write_record("쓰기1").unwrap();
        assert!(write_record_matches(&record, "쓰기1"));
        assert!(!write_record_matches(&record, "쓰기2") && !write_record_matches(&record, "") && !write_record_matches("x", "쓰기1"));
    }
}
