use super::*;
use std::collections::HashSet;

const FILE: &str = "common-snippets.json";
const LOCK: &str = "common-snippets.lock";
const MAX_BYTES: u64 = 1_000_000;
const MAX_ENTRIES: usize = 100;
const MAX_TOTAL_CHARS: usize = 100_000;

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommonSnippet {
    name: String,
    text: String,
}

impl CommonSnippet {
    pub fn new(name: &str, text: &str) -> Result<Self, ViewPreferencesError> {
        let name = normalized_name(name).ok_or(ViewPreferencesError::InvalidEntry)?;
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if text.is_empty() || text.chars().count() > 8_000 || text.split('\n').count() > 200
            || text.chars().any(|character| character.is_control() && !matches!(character, '\n' | '\t'))
        {
            return Err(ViewPreferencesError::InvalidEntry);
        }
        Ok(Self { name, text })
    }

    pub fn name(&self) -> &str { &self.name }
    pub fn text(&self) -> &str { &self.text }
}

pub struct CommonSnippetSetting {
    profile: PathBuf,
    _profile_hold: CheckedDirectory,
    bytes: Option<Vec<u8>>,
    snippets: Vec<CommonSnippet>,
}

impl CommonSnippetSetting {
    pub fn snippets(&self) -> &[CommonSnippet] { &self.snippets }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    schema: u32,
    snippets: Vec<CommonSnippet>,
}

fn normalized_name(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')) {
        return None;
    }
    let units: Vec<_> = name.encode_utf16().take(101).collect();
    if units.len() > 100 { return None; }
    #[link(name = "normaliz")]
    unsafe extern "system" {
        fn NormalizeString(form: i32, source: *const u16, length: i32, target: *mut u16, capacity: i32) -> i32;
    }
    const NFC: i32 = 1;
    let length = i32::try_from(units.len()).ok()?;
    let capacity = unsafe { NormalizeString(NFC, units.as_ptr(), length, std::ptr::null_mut(), 0) };
    if capacity <= 0 { return None; }
    let mut normalized = vec![0; capacity as usize];
    let written = unsafe { NormalizeString(NFC, units.as_ptr(), length, normalized.as_mut_ptr(), capacity) };
    if !(1..=100).contains(&written) { return None; }
    String::from_utf16(normalized.get(..written as usize)?).ok()
}

fn validate_collection(snippets: &[CommonSnippet]) -> Result<(), ViewPreferencesError> {
    if snippets.len() > MAX_ENTRIES || snippets.iter().map(|item| item.text.chars().count()).sum::<usize>() > MAX_TOTAL_CHARS {
        return Err(ViewPreferencesError::TooLarge);
    }
    let mut names = HashSet::new();
    for item in snippets {
        if CommonSnippet::new(item.name(), item.text())? != *item || !names.insert(item.name()) {
            return Err(ViewPreferencesError::InvalidEntry);
        }
    }
    Ok(())
}

fn decode(bytes: &[u8]) -> Result<Vec<CommonSnippet>, ViewPreferencesError> {
    let invalid = |_| ViewPreferencesError::CorruptSnapshot;
    let version: SnapshotHeader = serde_json::from_slice(bytes).map_err(invalid)?;
    if version.schema != 1 { return Err(ViewPreferencesError::UnsupportedSchema(version.schema)); }
    let record: Record = serde_json::from_slice(bytes).map_err(invalid)?;
    validate_collection(&record.snippets).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
    Ok(record.snippets)
}

impl ViewPreferencesStore {
    pub fn load_common_snippets(&self) -> Result<CommonSnippetSetting, ViewPreferencesError> {
        if self.document { return Err(ViewPreferencesError::InvalidEntry); }
        let directory = checked_directory(&self.directory)?;
        let bytes = snapshot_bytes(&self.directory.join(FILE), MAX_BYTES)?;
        let snippets = bytes.as_deref().map(decode).transpose()?.unwrap_or_default();
        Ok(CommonSnippetSetting { profile: self.directory.clone(), _profile_hold: directory, bytes, snippets })
    }

    pub fn common_snippets_are_current(&self, expected: &CommonSnippetSetting) -> Result<bool, ViewPreferencesError> {
        if self.document || expected.profile != self.directory { return Ok(false); }
        let _directory = checked_directory(&self.directory)?;
        Ok(snapshot_bytes(&self.directory.join(FILE), MAX_BYTES)? == expected.bytes)
    }

    pub fn register_common_snippet(
        &self, expected: &CommonSnippetSetting, snippet: CommonSnippet,
    ) -> Result<(), ViewPreferencesError> {
        let mut snippets = expected.snippets.clone();
        snippets.push(snippet);
        self.publish_common_snippets(expected, snippets)
    }

    pub fn revise_common_snippet(
        &self, expected: &CommonSnippetSetting, original_name: &str, replacement: Option<CommonSnippet>,
    ) -> Result<(), ViewPreferencesError> {
        let mut snippets = expected.snippets.clone();
        let index = snippets.iter().position(|item| item.name() == original_name).ok_or(ViewPreferencesError::Conflict)?;
        match replacement {
            Some(snippet) => snippets[index] = snippet,
            None => { snippets.remove(index); }
        }
        self.publish_common_snippets(expected, snippets)
    }

    fn publish_common_snippets(
        &self, expected: &CommonSnippetSetting, snippets: Vec<CommonSnippet>,
    ) -> Result<(), ViewPreferencesError> {
        if self.document || expected.profile != self.directory { return Err(ViewPreferencesError::Conflict); }
        let _directory = checked_directory(&self.directory)?;
        let _writer = lock_writers(&self.directory.join(LOCK))?;
        if !self.common_snippets_are_current(expected)? { return Err(ViewPreferencesError::Conflict); }
        if snippets == expected.snippets { return Ok(()); }
        validate_collection(&snippets)?;
        let bytes = serde_json::to_vec(&Record { schema: 1, snippets }).map_err(|_| ViewPreferencesError::CorruptSnapshot)?;
        if bytes.len() as u64 > MAX_BYTES { return Err(ViewPreferencesError::TooLarge); }
        let mut stage = NamedTempFile::new_in(&self.directory)?;
        stage.write_all(&bytes)?;
        stage.as_file().sync_all()?;
        if !self.common_snippets_are_current(expected)? { return Err(ViewPreferencesError::Conflict); }
        let target = self.directory.join(FILE);
        if expected.bytes.is_some() {
            stage.persist(target)
        } else {
            stage.persist_noclobber(target)
        }.map_err(|error| error.error)?;
        Ok(())
    }
}
