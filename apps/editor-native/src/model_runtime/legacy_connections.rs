//! Model keys remembered by the previous Jueony launcher.
//!
//! The launcher kept every remembered connection in one current-user DPAPI blob,
//! `%LOCALAPPDATA%\Jueony\connections.dpapi`, whose clear text was
//! `{"version":1,"connections":[{"config":{…},"key":"…"}]}`. This module reads
//! that blob in place and copies an approved key into an empty native provider
//! slot. The source file is never rewritten or deleted, clear text never reaches
//! the disk, and a native key that already exists is never replaced.

use std::{
    fmt,
    fs::OpenOptions,
    io::{self, Read},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    slice,
};

use serde::{Deserialize, Deserializer, de::IgnoredAny};
use sha2::{Digest, Sha256};
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData},
};
use zeroize::{Zeroize, Zeroizing};

use super::{
    ApiKey, ProviderId,
    model_credentials::{CredentialError, CredentialStore},
};

/// File name the previous launcher used directly under the product folder.
pub const LEGACY_CONNECTIONS_FILE: &str = "connections.dpapi";

const LEGACY_ENTROPY: &[u8] = b"Jueony.Connections.v1";
const LEGACY_VERSION: u64 = 1;
const MAX_SOURCE_BYTES: usize = 1_000_000;
const MAX_CONNECTIONS: usize = 64;
const MAX_ID_UNITS: usize = 100;
const MAX_LABEL_UNITS: usize = 200;
const PREVIEW_LABEL_CHARS: usize = 40;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

const PROVIDER_ORDER: [ProviderId; 4] = [
    ProviderId::OpenAiResponses,
    ProviderId::AnthropicMessages,
    ProviderId::GeminiGenerateContent,
    ProviderId::HyperClovaChatCompletions,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegacyKeyError {
    /// The previous launcher left no connection file in this Windows profile.
    Missing,
    InvalidSource,
    /// The blob opened but is not the version 1 connection list.
    Damaged,
    DecryptFailed(i32),
    UnsupportedVersion(u64),
    /// The source bytes or the native slots differ from the approved preview.
    SourceChanged,
    NothingToImport,
    File(io::ErrorKind, Option<i32>),
    Store(CredentialError),
}

impl fmt::Display for LegacyKeyError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use LegacyKeyError::*;
        match self {
            Missing => output.write_str("이전 편집기에서 저장한 모델 연결이 없습니다."),
            InvalidSource => output.write_str("이전 모델 연결 파일의 위치를 확인하세요."),
            Damaged | DecryptFailed(_) => output.write_str(
                "이 Windows 계정에서 이전 모델 연결 파일을 열 수 없습니다. 파일은 그대로 두었습니다."),
            UnsupportedVersion(version) => write!(output,
                "지원하지 않는 이전 모델 연결 형식(버전 {version})입니다. 파일은 그대로 두었습니다."),
            SourceChanged => output.write_str(
                "미리 보기 뒤에 이전 연결 파일 또는 저장된 모델 키가 바뀌었습니다. 다시 확인하세요."),
            NothingToImport => output.write_str("가져올 수 있는 이전 모델 키가 없습니다."),
            File(_, _) => output.write_str("이전 모델 연결 파일에 접근할 수 없습니다."),
            Store(error) => error.fmt(output),
        }
    }
}

impl std::error::Error for LegacyKeyError {}

impl From<CredentialError> for LegacyKeyError {
    fn from(error: CredentialError) -> Self {
        Self::Store(error)
    }
}

/// What the import would do with one remembered connection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegacyKeyState {
    /// The key is copied into this provider's empty native slot on approval.
    Ready(ProviderId),
    /// The native slot already holds a file; it is kept as it is.
    NativeKeyExists(ProviderId),
    /// Several previous connections of one provider hold different keys.
    Ambiguous(ProviderId),
    /// The previous connection sent its key to an address other than the
    /// provider's official host, so the key is not reused for that host.
    CustomEndpoint,
    /// Browser sign-in tokens are bound to the previous app registration.
    NeedsGoogleSignIn,
    /// Local OpenAI-compatible connections keep no key in the native profile.
    NoNativeSlot,
    /// The stored text cannot be used as a native model key.
    InvalidKey,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyKeyEntry {
    /// The connection name typed in the previous editor, shortened for display.
    pub label: String,
    pub state: LegacyKeyState,
}

/// A read-only review of the previous connection file. It holds no key text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyKeyPreview {
    sha256: String,
    entries: Vec<LegacyKeyEntry>,
}

impl LegacyKeyPreview {
    /// Lowercase SHA-256 of the exact protected bytes that were reviewed.
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    pub fn entries(&self) -> &[LegacyKeyEntry] {
        &self.entries
    }

    /// Providers whose key would be copied, each listed once in menu order.
    pub fn importable(&self) -> Vec<ProviderId> {
        PROVIDER_ORDER.into_iter()
            .filter(|provider| self.entries.iter().any(|entry| entry.state == LegacyKeyState::Ready(*provider)))
            .collect()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LegacyKeyImportReceipt {
    pub imported: Vec<ProviderId>,
    /// A native key appeared after the review; it was kept.
    pub kept_existing: Vec<ProviderId>,
    pub failed: Vec<(ProviderId, CredentialError)>,
}

/// Reviews the previous connection file without changing either store.
///
/// `store` is `None` while the native key folder has not been created; every
/// native slot is then empty.
pub fn preview_legacy_keys(source: &Path, store: Option<&CredentialStore>) -> Result<LegacyKeyPreview, LegacyKeyError> {
    let reviewed = review(source, store)?;
    Ok(LegacyKeyPreview { sha256: reviewed.sha256, entries: reviewed.entries })
}

/// Copies the keys of an approved preview into empty native slots.
///
/// The source is read again; changed bytes or changed native slots end the
/// import before any key is written. Each slot is published without replacing
/// an existing file, so a key saved meanwhile by another window survives.
pub fn import_previewed_legacy_keys(
    source: &Path, store: &CredentialStore, approved: &LegacyKeyPreview,
) -> Result<LegacyKeyImportReceipt, LegacyKeyError> {
    let reviewed = review(source, Some(store))?;
    if reviewed.sha256 != approved.sha256 || reviewed.entries != approved.entries {
        return Err(LegacyKeyError::SourceChanged);
    }
    if reviewed.candidates.is_empty() {
        return Err(LegacyKeyError::NothingToImport);
    }
    let mut receipt = LegacyKeyImportReceipt::default();
    for candidate in &reviewed.candidates {
        match store.set_if_absent(candidate.provider, &candidate.key) {
            Ok(true) => receipt.imported.push(candidate.provider),
            Ok(false) => receipt.kept_existing.push(candidate.provider),
            Err(error) => receipt.failed.push((candidate.provider, error)),
        }
    }
    Ok(receipt)
}

struct Candidate {
    provider: ProviderId,
    key: ApiKey,
}

struct Reviewed {
    sha256: String,
    entries: Vec<LegacyKeyEntry>,
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
struct VersionProbe {
    #[serde(default)]
    version: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyStore {
    version: u64,
    connections: Vec<LegacyRecord>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyRecord {
    config: LegacyConfig,
    #[serde(default)]
    key: Option<Secret>,
    #[serde(default)]
    oauth: Option<LegacyOAuth>,
}

#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyConfig {
    id: String,
    adapter_id: String,
    label: String,
    #[serde(default)]
    endpoint: Option<String>,
    #[serde(default)]
    model_id: Option<IgnoredAny>,
    #[serde(default)]
    max_output_tokens: Option<IgnoredAny>,
}

/// Sign-in tokens are skipped while parsing, so they are never copied.
#[allow(dead_code)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyOAuth {
    binding: IgnoredAny,
    refresh: IgnoredAny,
}

struct Secret(Zeroizing<String>);

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|value| Self(Zeroizing::new(value)))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Adapter {
    Native(ProviderId),
    LocalCompatible,
}

fn adapter(name: &str) -> Option<Adapter> {
    Some(match name {
        "openai-responses" => Adapter::Native(ProviderId::OpenAiResponses),
        "anthropic" => Adapter::Native(ProviderId::AnthropicMessages),
        "gemini" => Adapter::Native(ProviderId::GeminiGenerateContent),
        "hyperclova" => Adapter::Native(ProviderId::HyperClovaChatCompletions),
        "openai-compatible" => Adapter::LocalCompatible,
        _ => return None,
    })
}

fn official_host(provider: ProviderId) -> Option<&'static str> {
    Some(match provider {
        ProviderId::OpenAiResponses => "api.openai.com",
        ProviderId::AnthropicMessages => "api.anthropic.com",
        ProviderId::GeminiGenerateContent => "generativelanguage.googleapis.com",
        ProviderId::HyperClovaChatCompletions => "clovastudio.stream.ntruss.com",
        ProviderId::OpenAiCompatibleLoopback(_) => return None,
    })
}

/// Whether the previous connection sent its key to the provider's official host.
fn is_official_endpoint(endpoint: &str, host: &str) -> bool {
    const SCHEME: &str = "https://";
    if endpoint.len() <= SCHEME.len() || !endpoint.is_char_boundary(SCHEME.len())
        || !endpoint[..SCHEME.len()].eq_ignore_ascii_case(SCHEME)
        || endpoint.chars().any(|ch| ch.is_whitespace() || ch.is_control() || ch == '\\')
    {
        return false;
    }
    let rest = &endpoint[SCHEME.len()..];
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if authority.contains('@') {
        return false;
    }
    authority.strip_suffix(":443").unwrap_or(authority).eq_ignore_ascii_case(host)
}

fn display_label(label: &str) -> String {
    let cleaned: String = label.chars()
        .map(|ch| if ch.is_control() || ch.is_whitespace() { ' ' } else { ch })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return "(이름 없음)".to_owned();
    }
    let mut shown: String = trimmed.chars().take(PREVIEW_LABEL_CHARS).collect();
    if trimmed.chars().count() > PREVIEW_LABEL_CHARS {
        shown.push('…');
    }
    shown
}

fn review(source: &Path, store: Option<&CredentialStore>) -> Result<Reviewed, LegacyKeyError> {
    use LegacyKeyError::Damaged;

    let mut protected = read_source(source)?;
    let sha256: String = Sha256::digest(&protected).iter().map(|byte| format!("{byte:02x}")).collect();
    let clear = unprotect(&mut protected)?;
    let clear = clear.bytes()?;

    let probe: VersionProbe = serde_json::from_slice(clear).map_err(|_| Damaged)?;
    match probe.version {
        Some(LEGACY_VERSION) => {}
        Some(version) => return Err(LegacyKeyError::UnsupportedVersion(version)),
        None => return Err(Damaged),
    }
    let parsed: LegacyStore = serde_json::from_slice(clear).map_err(|_| Damaged)?;
    if parsed.version != LEGACY_VERSION || parsed.connections.len() > MAX_CONNECTIONS {
        return Err(Damaged);
    }

    // Classify each record first; keys stay inside zeroizing owners throughout.
    let mut entries = Vec::with_capacity(parsed.connections.len());
    let mut keyed: Vec<(usize, ProviderId, ApiKey)> = Vec::new();
    for record in &parsed.connections {
        let config = &record.config;
        let adapter = adapter(&config.adapter_id).ok_or(Damaged)?;
        if config.id.is_empty() || config.id.encode_utf16().count() > MAX_ID_UNITS
            || config.label.encode_utf16().count() > MAX_LABEL_UNITS
        {
            return Err(Damaged);
        }
        let state = match adapter {
            Adapter::LocalCompatible => LegacyKeyState::NoNativeSlot,
            Adapter::Native(_) if record.oauth.is_some() => LegacyKeyState::NeedsGoogleSignIn,
            Adapter::Native(provider) => {
                let official = official_host(provider).zip(config.endpoint.as_deref())
                    .is_some_and(|(host, endpoint)| is_official_endpoint(endpoint, host));
                match &record.key {
                    _ if !official => LegacyKeyState::CustomEndpoint,
                    None => LegacyKeyState::InvalidKey,
                    Some(secret) => match ApiKey::new(secret.0.as_str().to_owned()) {
                        Ok(key) => {
                            keyed.push((entries.len(), provider, key));
                            LegacyKeyState::Ready(provider)
                        }
                        Err(_) => LegacyKeyState::InvalidKey,
                    },
                }
            }
        };
        entries.push(LegacyKeyEntry { label: display_label(&config.label), state });
    }
    drop(parsed);

    let mut candidates = Vec::new();
    for provider in PROVIDER_ORDER {
        let mut same_provider = keyed.iter().filter(|(_, owner, _)| *owner == provider);
        let Some((_, _, first)) = same_provider.next() else { continue };
        let state = if same_provider.any(|(_, _, other)| other.expose() != first.expose()) {
            Some(LegacyKeyState::Ambiguous(provider))
        } else if !native_slot_is_empty(store, provider) {
            Some(LegacyKeyState::NativeKeyExists(provider))
        } else {
            None
        };
        match state {
            Some(state) => {
                for (index, owner, _) in &keyed {
                    if *owner == provider {
                        entries[*index].state = state;
                    }
                }
            }
            None => {
                let key = ApiKey::new(first.expose().to_owned()).map_err(|_| Damaged)?;
                candidates.push(Candidate { provider, key });
            }
        }
    }
    Ok(Reviewed { sha256, entries, candidates })
}

/// Any file, damaged or unreadable, in the slot counts as an existing key.
fn native_slot_is_empty(store: Option<&CredentialStore>, provider: ProviderId) -> bool {
    store.is_none_or(|store| matches!(store.get(provider), Ok(None)))
}

fn read_source(source: &Path) -> Result<Vec<u8>, LegacyKeyError> {
    use LegacyKeyError::{InvalidSource, Missing};

    if !source.is_absolute() {
        return Err(InvalidSource);
    }
    let file = match OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(source) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(Missing),
        Err(error) => return Err(file_error(error)),
    };
    let metadata = file.metadata().map_err(file_error)?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(InvalidSource);
    }
    let mut bytes = Vec::new();
    file.take((MAX_SOURCE_BYTES + 1) as u64).read_to_end(&mut bytes).map_err(file_error)?;
    if bytes.is_empty() || bytes.len() > MAX_SOURCE_BYTES {
        return Err(LegacyKeyError::Damaged);
    }
    Ok(bytes)
}

fn unprotect(protected: &mut [u8]) -> Result<ClearText, LegacyKeyError> {
    let mut extra = LEGACY_ENTROPY.to_vec();
    let entropy = CRYPT_INTEGER_BLOB { cbData: extra.len() as u32, pbData: extra.as_mut_ptr() };
    let input = CRYPT_INTEGER_BLOB { cbData: protected.len() as u32, pbData: protected.as_mut_ptr() };
    let mut output = ClearText::default();
    // Both blobs point at buffers owned by this call. Current-user scope is the
    // DPAPI default and matches how the previous launcher protected the file.
    unsafe {
        CryptUnprotectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output.blob)
    }.map_err(|error| LegacyKeyError::DecryptFailed(error.code().0))?;
    output.initialized = true;
    Ok(output)
}

/// DPAPI output that is wiped before Windows releases it.
#[derive(Default)]
struct ClearText {
    blob: CRYPT_INTEGER_BLOB,
    initialized: bool,
}

impl ClearText {
    fn bytes(&self) -> Result<&[u8], LegacyKeyError> {
        let length = self.blob.cbData as usize;
        if !self.initialized || self.blob.pbData.is_null() || length == 0 || length > MAX_SOURCE_BYTES {
            return Err(LegacyKeyError::Damaged);
        }
        // A successful DPAPI call initialized exactly these bytes of its allocation.
        Ok(unsafe { slice::from_raw_parts(self.blob.pbData, length) })
    }
}

impl Drop for ClearText {
    fn drop(&mut self) {
        if self.blob.pbData.is_null() {
            return;
        }
        let length = self.blob.cbData as usize;
        if self.initialized && length <= isize::MAX as usize {
            // This guard is the only owner of the DPAPI allocation.
            unsafe { slice::from_raw_parts_mut(self.blob.pbData, length) }.zeroize();
        }
        let _ = unsafe { LocalFree(Some(HLOCAL(self.blob.pbData.cast()))) };
    }
}

fn file_error(error: io::Error) -> LegacyKeyError {
    LegacyKeyError::File(error.kind(), error.raw_os_error())
}

#[cfg(test)]
#[path = "legacy_connections_tests.rs"]
mod tests;
