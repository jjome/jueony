use std::{
    fmt, fs,
    fs::{File, Metadata, OpenOptions},
    io::{self, Read, Seek, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    slice, str,
};

use sha2::{Digest, Sha256};
use tempfile::Builder;
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    },
    core::PCWSTR,
};
use zeroize::{Zeroize, Zeroizing};

use super::{ApiKey, ProviderId};

const FILE_HEADER: &[u8] = b"JUEONY-DPAPI\x01";
const ENVELOPE_HEADER: &[u8] = b"Jueony.ModelCredential\x01";
const DIGEST_SIZE: usize = 32;
/// The largest protected payload: an API key or a connected-account record.
const MAX_KEY_BYTES: usize = 8192;
const MAX_FILE_BYTES: usize = 64 * 1024;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x0000_0003;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialError {
    InvalidDirectory,
    InvalidEntry,
    Damaged,
    ProtectFailed(i32),
    DecryptFailed(i32),
    VerifyFailed,
    File(io::ErrorKind, Option<i32>),
}

impl fmt::Display for CredentialError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use CredentialError::*;
        output.write_str(match self {
            InvalidDirectory => "모델 키 저장 폴더를 사용할 수 없습니다.",
            InvalidEntry => "모델 키 저장 위치를 확인하세요.",
            Damaged | DecryptFailed(_) => "이 Windows 계정에서 저장된 모델 키를 열 수 없습니다.",
            ProtectFailed(_) => "Windows에서 모델 키를 보호할 수 없습니다.",
            VerifyFailed => "모델 키 저장 결과를 확인할 수 없습니다.",
            File(_, _) => "모델 키 파일에 접근할 수 없습니다.",
        })
    }
}

impl std::error::Error for CredentialError {}

pub struct CredentialStore {
    directory: PathBuf,
    _directory_handle: File,
}

impl CredentialStore {
    /// Opens an existing app-owned directory supplied by the settings service.
    pub fn open(directory: &Path) -> Result<Self, CredentialError> {
        if !directory.is_absolute() {
            return Err(CredentialError::InvalidDirectory);
        }
        // Pin the final app-owned entry while this store is in use. Omitting
        // delete sharing prevents replacement of the directory beneath its slots.
        let directory_handle = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(directory).map_err(file_error)?;
        let metadata = directory_handle.metadata().map_err(file_error)?;
        if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(CredentialError::InvalidDirectory);
        }
        let directory = directory.canonicalize().map_err(file_error)?;
        if !directory.is_dir() {
            return Err(CredentialError::InvalidDirectory);
        }
        Ok(Self { directory, _directory_handle: directory_handle })
    }

    /// Publishes ciphertext only, after testing decryption from the staged file.
    pub fn set(&self, provider: ProviderId, key: &ApiKey) -> Result<(), CredentialError> {
        let slot = Slot::for_provider(provider).ok_or(CredentialError::InvalidEntry)?;
        // A connected-account access token belongs to its registration slot, never to a key slot.
        if key.is_account_access() {
            return Err(CredentialError::InvalidEntry);
        }
        self.publish(slot.filename, slot.entropy, key.expose().as_bytes())
    }

    fn publish(&self, filename: &str, entropy: &[u8], raw: &[u8]) -> Result<(), CredentialError> {
        let destination = self.directory.join(filename);
        existing_regular_file(&destination)?;

        let protected = protect_payload(entropy, raw)?;
        let data = protected.bytes(MAX_FILE_BYTES - FILE_HEADER.len())?;
        let mut staged = Builder::new().prefix(".credential-").tempfile_in(&self.directory)
            .map_err(file_error)?;
        let file = staged.as_file_mut();
        file.write_all(FILE_HEADER).and_then(|()| file.write_all(data))
            .and_then(|()| file.sync_all()).and_then(|()| file.rewind()).map_err(file_error)?;
        drop(protected);

        let restored = read_payload(file, entropy).map_err(|_| CredentialError::VerifyFailed)?;
        if restored.as_slice() != raw {
            return Err(CredentialError::VerifyFailed);
        }
        drop(restored);
        existing_regular_file(&destination)?;
        staged.persist(&destination).map_err(|error| file_error(error.error))?;
        Ok(())
    }

    /// Publishes a key only into an empty slot. A file already in the slot,
    /// including one that appears while this call runs, is left unchanged.
    pub fn set_if_absent(&self, provider: ProviderId, key: &ApiKey) -> Result<bool, CredentialError> {
        let slot = Slot::for_provider(provider).ok_or(CredentialError::InvalidEntry)?;
        if key.is_account_access() {
            return Err(CredentialError::InvalidEntry);
        }
        let destination = self.directory.join(slot.filename);
        if existing_regular_file(&destination)? {
            return Ok(false);
        }
        let raw = key.expose().as_bytes();
        let protected = protect_payload(slot.entropy, raw)?;
        let data = protected.bytes(MAX_FILE_BYTES - FILE_HEADER.len())?;
        let mut staged = Builder::new().prefix(".credential-").tempfile_in(&self.directory)
            .map_err(file_error)?;
        let file = staged.as_file_mut();
        file.write_all(FILE_HEADER).and_then(|()| file.write_all(data))
            .and_then(|()| file.sync_all()).and_then(|()| file.rewind()).map_err(file_error)?;
        drop(protected);

        let restored = read_payload(file, slot.entropy).map_err(|_| CredentialError::VerifyFailed)?;
        if restored.as_slice() != raw {
            return Err(CredentialError::VerifyFailed);
        }
        drop(restored);
        match staged.persist_noclobber(&destination) {
            Ok(_) => Ok(true),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(error) => Err(file_error(error.error)),
        }
    }

    pub fn get(&self, provider: ProviderId) -> Result<Option<ApiKey>, CredentialError> {
        let slot = Slot::for_provider(provider).ok_or(CredentialError::InvalidEntry)?;
        self.load(slot.filename, |file| read_key(file, slot))
    }

    fn load<T>(&self, filename: &str, read: impl FnOnce(&mut File) -> Result<T, CredentialError>)
        -> Result<Option<T>, CredentialError>
    {
        let path = self.directory.join(filename);
        if !existing_regular_file(&path)? {
            return Ok(None);
        }
        let mut file = match OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(file_error(error)),
        };
        if !is_regular(&file.metadata().map_err(file_error)?) {
            return Err(CredentialError::InvalidEntry);
        }
        read(&mut file).map(Some)
    }

    /// Removes only the chosen provider's app-owned key file.
    pub fn delete(&self, provider: ProviderId) -> Result<bool, CredentialError> {
        let slot = Slot::for_provider(provider).ok_or(CredentialError::InvalidEntry)?;
        self.remove(slot.filename)
    }

    fn remove(&self, filename: &str) -> Result<bool, CredentialError> {
        let path = self.directory.join(filename);
        if !existing_regular_file(&path)? {
            return Ok(false);
        }
        match fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(file_error(error)),
        }
    }
}

#[derive(Clone, Copy)]
struct Slot {
    filename: &'static str,
    entropy: &'static [u8],
}

impl Slot {
    fn for_provider(provider: ProviderId) -> Option<Self> {
        Some(match provider {
            ProviderId::OpenAiResponses => Self {
                filename: "openai-responses.dpapi",
                entropy: b"Jueony.Native.ModelCredential.OpenAiResponses.v1",
            },
            ProviderId::AnthropicMessages => Self {
                filename: "anthropic-messages.dpapi",
                entropy: b"Jueony.Native.ModelCredential.AnthropicMessages.v1",
            },
            ProviderId::GeminiGenerateContent => Self {
                filename: "gemini-generate-content.dpapi",
                entropy: b"Jueony.Native.ModelCredential.GeminiGenerateContent.v1",
            },
            ProviderId::HyperClovaChatCompletions => Self {
                filename: "hyperclova-chat-completions.dpapi",
                entropy: b"Jueony.Native.ModelCredential.HyperClovaChatCompletions.v1",
            },
            ProviderId::OpenAiCompatibleLoopback(_) => return None,
        })
    }
}

fn is_regular(metadata: &Metadata) -> bool {
    metadata.is_file() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
}

fn existing_regular_file(path: &Path) -> Result<bool, CredentialError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_regular(&metadata) => Ok(true),
        Ok(_) => Err(CredentialError::InvalidEntry),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(file_error(error)),
    }
}

fn protect_payload(scope: &[u8], raw: &[u8]) -> Result<DpapiOutput, CredentialError> {
    let mut envelope = Zeroizing::new(Vec::with_capacity(ENVELOPE_HEADER.len() + DIGEST_SIZE + raw.len()));
    envelope.extend_from_slice(ENVELOPE_HEADER);
    let digest = Zeroizing::new(payload_digest(scope, raw));
    envelope.extend_from_slice(digest.as_slice());
    envelope.extend_from_slice(raw);

    let mut extra = scope.to_vec();
    let entropy = input_blob(&mut extra);
    let input = input_blob(&mut envelope);
    let mut output = DpapiOutput::default();
    // All pointers refer to this call's buffers. Current-user protection is the default.
    unsafe {
        CryptProtectData(&input, PCWSTR::null(), Some(&entropy), None, None,
            CRYPTPROTECT_UI_FORBIDDEN, &mut output.blob)
    }.map_err(|error| CredentialError::ProtectFailed(error.code().0))?;
    output.initialized = true;
    Ok(output)
}

fn read_key(file: &mut File, slot: Slot) -> Result<ApiKey, CredentialError> {
    let raw = read_payload(file, slot.entropy)?;
    let raw = str::from_utf8(&raw).map_err(|_| CredentialError::Damaged)?;
    ApiKey::new(raw.to_owned()).map_err(|_| CredentialError::Damaged)
}

fn read_payload(file: &mut File, scope: &[u8]) -> Result<Zeroizing<Vec<u8>>, CredentialError> {
    let mut bytes = Vec::new();
    file.take((MAX_FILE_BYTES + 1) as u64).read_to_end(&mut bytes).map_err(file_error)?;
    if bytes.len() > MAX_FILE_BYTES || !bytes.starts_with(FILE_HEADER)
        || bytes.len() == FILE_HEADER.len()
    {
        return Err(CredentialError::Damaged);
    }
    let mut extra = scope.to_vec();
    let entropy = input_blob(&mut extra);
    let encrypted = input_blob(&mut bytes[FILE_HEADER.len()..]);
    let mut output = DpapiOutput::default();
    // The output remains inside its zeroizing LocalFree guard throughout decoding.
    unsafe {
        CryptUnprotectData(&encrypted, None, Some(&entropy), None, None,
            CRYPTPROTECT_UI_FORBIDDEN, &mut output.blob)
    }.map_err(|error| CredentialError::DecryptFailed(error.code().0))?;
    output.initialized = true;
    let contents = output.bytes(ENVELOPE_HEADER.len() + DIGEST_SIZE + MAX_KEY_BYTES)?;
    let (digest, raw) = contents.strip_prefix(ENVELOPE_HEADER)
        .and_then(|rest| rest.split_at_checked(DIGEST_SIZE)).ok_or(CredentialError::Damaged)?;
    let calculated = Zeroizing::new(payload_digest(scope, raw));
    if digest != calculated.as_slice() {
        return Err(CredentialError::Damaged);
    }
    Ok(Zeroizing::new(raw.to_vec()))
}

fn payload_digest(scope: &[u8], payload: &[u8]) -> [u8; DIGEST_SIZE] {
    let mut hash = Sha256::new();
    hash.update(scope);
    hash.update(payload);
    hash.finalize().into()
}

fn input_blob(bytes: &mut [u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_mut_ptr() }
}

#[derive(Default)]
struct DpapiOutput {
    blob: CRYPT_INTEGER_BLOB,
    initialized: bool,
}

impl DpapiOutput {
    fn bytes(&self, max: usize) -> Result<&[u8], CredentialError> {
        let length = self.blob.cbData as usize;
        if !self.initialized || self.blob.pbData.is_null() || length == 0 || length > max {
            return Err(CredentialError::Damaged);
        }
        // DPAPI owns a live allocation and initializes exactly these bytes on success.
        Ok(unsafe { slice::from_raw_parts(self.blob.pbData, length) })
    }

}

impl Drop for DpapiOutput {
    fn drop(&mut self) {
        if self.blob.pbData.is_null() {
            return;
        }
        let length = self.blob.cbData as usize;
        if self.initialized && length <= isize::MAX as usize {
            // The successful DPAPI call initialized this uniquely owned allocation.
            unsafe { slice::from_raw_parts_mut(self.blob.pbData, length) }.zeroize();
        }
        let _ = unsafe { LocalFree(Some(HLOCAL(self.blob.pbData.cast()))) };
    }
}

fn file_error(error: io::Error) -> CredentialError {
    CredentialError::File(error.kind(), error.raw_os_error())
}

#[path = "model_credentials_google_account.rs"]
pub mod google_account_store;

#[path = "model_credentials_chatgpt_account.rs"]
pub mod chatgpt_account_store;

#[cfg(test)]
#[path = "model_credentials_google_slot_test.rs"]
mod google_slot_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, process::{self, Command}, thread, time::{Duration, Instant}};

    const PROVIDER: ProviderId = ProviderId::OpenAiResponses;

    #[cfg(feature = "workspace-reparse-tests")]
    #[test]
    fn credential_store_rejects_redirected_profile_directory() {
        let scratch = tempfile::tempdir().unwrap();
        let target = scratch.path().join("synthetic-other-profile");
        let link = scratch.path().join("redirected-profile");
        fs::create_dir(&target).unwrap();
        let store = CredentialStore::open(&target).unwrap();
        store.set(PROVIDER, &key("synthetic-n024")).unwrap();
        let slot = target.join(Slot::for_provider(PROVIDER).unwrap().filename);
        let ciphertext = fs::read(&slot).unwrap();
        let result = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:JUEONY_TEST_CREDENTIAL_LINK -Target $env:JUEONY_TEST_CREDENTIAL_TARGET | Out-Null"])
            .env("JUEONY_TEST_CREDENTIAL_LINK", &link)
            .env("JUEONY_TEST_CREDENTIAL_TARGET", &target)
            .output().unwrap();
        assert!(result.status.success(), "junction fixture: {}", String::from_utf8_lossy(&result.stderr));
        assert!(matches!(CredentialStore::open(&link), Err(CredentialError::InvalidDirectory)));
        assert_eq!(fs::read(&slot).unwrap(), ciphertext);
        assert!(store.get(PROVIDER).unwrap().is_some());
    }
    const ORIGINAL: &str = "synthetic-original-key-for-dpapi-test";
    const UPDATED: &str = "synthetic-updated-key-for-dpapi-test";
    const PROCESS_TEST: &str = "current_user_key_restores_in_a_new_process";
    const PHASE: &str = "JUEONY_DPAPI_TEST_PHASE";
    const DIRECTORY: &str = "JUEONY_DPAPI_TEST_DIRECTORY";
    const DIR_PREFIX: &str = "jueony-dpapi-test-";

    #[test]
    fn credential_replacement_and_exact_delete_preserve_other_files() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let key_path = scratch.path().join(Slot::for_provider(PROVIDER).unwrap().filename);
        let unrelated = scratch.path().join("another-entry.dpapi");
        fs::write(&unrelated, b"synthetic other entry").unwrap();
        assert!(store.get(PROVIDER).unwrap().is_none());
        assert!(!store.delete(PROVIDER).unwrap());

        store.set(PROVIDER, &key(ORIGINAL)).unwrap();
        let encrypted = fs::read(&key_path).unwrap();
        assert!(encrypted.starts_with(FILE_HEADER));
        assert!(!encrypted.windows(ORIGINAL.len()).any(|bytes| bytes == ORIGINAL.as_bytes()));
        let loaded = store.get(PROVIDER).unwrap().unwrap();
        assert_eq!(loaded.expose(), ORIGINAL);
        assert!(!format!("{loaded:?}").contains(ORIGINAL));

        store.set(PROVIDER, &key(UPDATED)).unwrap();
        let updated = fs::read(&key_path).unwrap();
        assert_ne!(encrypted, updated);
        assert_eq!(store.get(PROVIDER).unwrap().unwrap().expose(), UPDATED);
        assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 2);

        assert!(store.delete(PROVIDER).unwrap());
        assert!(store.get(PROVIDER).unwrap().is_none());
        assert!(!store.delete(PROVIDER).unwrap());
        assert_eq!(fs::read(unrelated).unwrap(), b"synthetic other entry");
    }

    #[test]
    fn openai_and_claude_slots_are_independent_under_current_user_dpapi() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let claude = ProviderId::AnthropicMessages;
        let claude_key = "synthetic-claude-key-for-dpapi-test";
        let openai_slot = Slot::for_provider(PROVIDER).unwrap();
        let claude_slot = Slot::for_provider(claude).unwrap();
        assert_eq!(openai_slot.filename, "openai-responses.dpapi");
        assert_eq!(openai_slot.entropy, b"Jueony.Native.ModelCredential.OpenAiResponses.v1");
        assert_ne!(claude_slot.filename, openai_slot.filename);

        store.set(PROVIDER, &key(ORIGINAL)).unwrap();
        let openai_file = scratch.path().join(openai_slot.filename);
        let original_bytes = fs::read(&openai_file).unwrap();
        store.set(claude, &key(claude_key)).unwrap();
        assert_eq!(fs::read(&openai_file).unwrap(), original_bytes);
        assert_eq!(store.get(PROVIDER).unwrap().unwrap().expose(), ORIGINAL);
        assert_eq!(store.get(claude).unwrap().unwrap().expose(), claude_key);

        let mut other_slot = File::open(scratch.path().join(claude_slot.filename)).unwrap();
        assert!(matches!(read_key(&mut other_slot, openai_slot), Err(CredentialError::DecryptFailed(_))));
        drop(other_slot);
        assert!(store.delete(claude).unwrap());
        assert!(store.get(claude).unwrap().is_none());
        assert_eq!(fs::read(openai_file).unwrap(), original_bytes);
    }

    #[test]
    fn active_store_keeps_slots_in_the_opened_directory() {
        let scratch = tempfile::tempdir().unwrap();
        let original = scratch.path().join("profile");
        let moved = scratch.path().join("retired-profile");
        fs::create_dir(&original).unwrap();
        let provider = ProviderId::AnthropicMessages;
        let key = ApiKey::new("synthetic-directory-continuity".to_owned()).unwrap();
        let store = CredentialStore::open(&original).unwrap();
        store.set(provider, &key).unwrap();
        assert!(fs::rename(&original, &moved).is_err());
        assert!(!moved.exists());
        assert_eq!(store.get(provider).unwrap().unwrap().expose(), key.expose());
        assert!(store.get(PROVIDER).unwrap().is_none());
        drop(store);

        fs::rename(&original, &moved).unwrap();
        fs::create_dir(&original).unwrap();
        assert!(CredentialStore::open(&original).unwrap().get(provider).unwrap().is_none());
        let original_store = CredentialStore::open(&moved).unwrap();
        assert!(original_store.delete(provider).unwrap());
        assert!(original_store.get(provider).unwrap().is_none());
    }

    #[test]
    fn gemini_slot_rejects_cross_provider_decrypt_and_preserves_existing_slots() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let claude = ProviderId::AnthropicMessages;
        let gemini = ProviderId::GeminiGenerateContent;
        let old_slots = [PROVIDER, claude].map(|provider| {
            store.set(provider, &key(ORIGINAL)).unwrap();
            let slot = Slot::for_provider(provider).unwrap();
            let path = scratch.path().join(slot.filename);
            let existing = fs::read(&path).unwrap();
            (slot, path, existing)
        });

        store.set(gemini, &key(UPDATED)).unwrap();
        let gemini_file = scratch.path().join("gemini-generate-content.dpapi");
        let ciphertext = fs::read(&gemini_file).unwrap();
        assert!(!ciphertext.windows(UPDATED.len()).any(|bytes| bytes == UPDATED.as_bytes()));
        assert_eq!(store.get(gemini).unwrap().unwrap().expose(), UPDATED);
        for (old_slot, path, original) in &old_slots {
            assert_eq!(fs::read(path).unwrap(), *original);
            let mut wrong_slot = File::open(&gemini_file).unwrap();
            assert!(matches!(read_key(&mut wrong_slot, *old_slot), Err(CredentialError::DecryptFailed(_))));
        }
        assert!(store.delete(gemini).unwrap());
        assert!(store.get(gemini).unwrap().is_none());
        for (_, path, original) in old_slots {
            assert_eq!(fs::read(path).unwrap(), original);
        }
    }

    #[test]
    fn clova_slot_keeps_prior_provider_ciphertexts_and_rejects_cross_slot_decrypt() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let clova = ProviderId::HyperClovaChatCompletions;
        let existing = [PROVIDER, ProviderId::AnthropicMessages, ProviderId::GeminiGenerateContent]
            .map(|provider| {
                store.set(provider, &key(ORIGINAL)).unwrap();
                let slot = Slot::for_provider(provider).unwrap();
                let path = scratch.path().join(slot.filename);
                let ciphertext = fs::read(&path).unwrap();
                (slot, path, ciphertext)
            });
        store.set(clova, &key(UPDATED)).unwrap();
        let clova_file = scratch.path().join("hyperclova-chat-completions.dpapi");
        let ciphertext = fs::read(&clova_file).unwrap();
        assert!(!ciphertext.windows(UPDATED.len()).any(|bytes| bytes == UPDATED.as_bytes()));
        assert_eq!(store.get(clova).unwrap().unwrap().expose(), UPDATED);
        for (slot, path, original) in &existing {
            assert_eq!(fs::read(path).unwrap(), *original);
            let mut protected = File::open(&clova_file).unwrap();
            assert!(matches!(read_key(&mut protected, *slot), Err(CredentialError::DecryptFailed(_))));
        }
        assert!(store.delete(clova).unwrap());
        assert!(store.get(clova).unwrap().is_none());
        for (_, path, original) in existing {
            assert_eq!(fs::read(path).unwrap(), original);
        }
    }

    #[test]
    fn plaintext_at_native_slot_is_rejected_without_rewrite() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let path = scratch.path().join(Slot::for_provider(PROVIDER).unwrap().filename);
        let plaintext = b"synthetic-plaintext-fixture";
        fs::write(&path, plaintext).unwrap();
        assert_eq!(store.get(PROVIDER).unwrap_err(), CredentialError::Damaged);
        assert_eq!(fs::read(path).unwrap(), plaintext);
    }

    #[test]
    fn tampered_and_mis_scoped_dpapi_files_are_rejected_and_preserved() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let slot = Slot::for_provider(PROVIDER).unwrap();
        let path = scratch.path().join(slot.filename);
        store.set(PROVIDER, &key(ORIGINAL)).unwrap();
        let wrong = Slot { entropy: b"synthetic wrong provider scope", ..slot };
        let mut entry = File::open(&path).unwrap();
        assert!(matches!(read_key(&mut entry, wrong), Err(CredentialError::DecryptFailed(_))));
        drop(entry);

        let mut bytes = fs::read(&path).unwrap();
        let offset = (bytes.len() + FILE_HEADER.len()) / 2;
        bytes[offset] ^= 0x40;
        fs::write(&path, &bytes).unwrap();
        let failure = store.get(PROVIDER).unwrap_err();
        assert!(matches!(failure, CredentialError::DecryptFailed(_) | CredentialError::Damaged));
        assert!(!format!("{failure:?} {failure}").contains(ORIGINAL));
        assert_eq!(fs::read(&path).unwrap(), bytes);

        fs::write(&path, vec![0; MAX_FILE_BYTES + 1]).unwrap();
        assert_eq!(store.get(PROVIDER).unwrap_err(), CredentialError::Damaged);
    }

    #[test]
    fn blocked_atomic_replace_leaves_existing_key_until_retry() {
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let path = scratch.path().join(Slot::for_provider(PROVIDER).unwrap().filename);
        store.set(PROVIDER, &key(ORIGINAL)).unwrap();
        let encrypted = fs::read(&path).unwrap();
        let no_delete_sharing = OpenOptions::new().read(true).share_mode(1 | 2).open(&path).unwrap();
        assert!(matches!(store.set(PROVIDER, &key(UPDATED)), Err(CredentialError::File(_, _))));
        assert_eq!(store.get(PROVIDER).unwrap().unwrap().expose(), ORIGINAL);
        assert_eq!(fs::read(&path).unwrap(), encrypted);
        assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 1);
        drop(no_delete_sharing);
        store.set(PROVIDER, &key(UPDATED)).unwrap();
        assert_eq!(store.get(PROVIDER).unwrap().unwrap().expose(), UPDATED);
    }

    #[test]
    fn invalid_directories_and_occupied_slots_are_non_destructive() {
        assert!(matches!(CredentialStore::open(Path::new("relative")), Err(CredentialError::InvalidDirectory)));
        let scratch = tempfile::tempdir().unwrap();
        let store = CredentialStore::open(scratch.path()).unwrap();
        let occupied = scratch.path().join(Slot::for_provider(PROVIDER).unwrap().filename);
        fs::create_dir(&occupied).unwrap();
        let child = occupied.join("untouched");
        fs::write(&child, b"synthetic collision").unwrap();
        assert_eq!(store.set(PROVIDER, &key(ORIGINAL)), Err(CredentialError::InvalidEntry));
        assert_eq!(store.get(PROVIDER).unwrap_err(), CredentialError::InvalidEntry);
        assert_eq!(store.delete(PROVIDER), Err(CredentialError::InvalidEntry));
        assert_eq!(fs::read(child).unwrap(), b"synthetic collision");
    }

    #[test]
    fn current_user_key_restores_in_a_new_process() {
        if let Ok(phase) = env::var(PHASE) {
            let directory = env::var_os(DIRECTORY).unwrap();
            let directory = Path::new(&directory);
            assert!(directory.is_absolute());
            assert!(directory.file_name().unwrap().to_string_lossy().starts_with(DIR_PREFIX));
            let store = CredentialStore::open(directory).unwrap();
            match phase.as_str() {
                "write" => store.set(PROVIDER, &key(ORIGINAL)).unwrap(),
                "read" => assert_eq!(store.get(PROVIDER).unwrap().unwrap().expose(), ORIGINAL),
                _ => panic!("unexpected DPAPI test phase"),
            }
            fs::write(directory.join(format!("{phase}.ok")), process::id().to_le_bytes()).unwrap();
            return;
        }

        let scratch = Builder::new().prefix(DIR_PREFIX).tempdir().unwrap();
        let deadline = Instant::now() + Duration::from_secs(25);
        for phase in ["write", "read"] {
            let (_, module) = module_path!().split_once("::").unwrap();
            let test = format!("{module}::{PROCESS_TEST}");
            let mut child = Command::new(env::current_exe().unwrap()).args(["--exact", &test])
                .env(PHASE, phase).env(DIRECTORY, scratch.path()).spawn().unwrap();
            let pid = child.id();
            loop {
                if let Some(status) = child.try_wait().unwrap() {
                    assert!(status.success(), "DPAPI {phase} child failed {status}");
                    assert_eq!(fs::read(scratch.path().join(format!("{phase}.ok"))).unwrap(), pid.to_le_bytes());
                    break;
                }
                if Instant::now() >= deadline {
                    child.kill().expect("terminate only the owned DPAPI test process");
                    child.wait().expect("reap the owned DPAPI test process");
                    panic!("DPAPI {phase} child timed out");
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn key(value: &str) -> ApiKey {
        ApiKey::new(value.to_owned()).unwrap()
    }
}
