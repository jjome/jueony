use super::{
    MAX_DEFINITIONS, MAX_SNAPSHOT_BYTES, MacroStore, MacroStoreError, Snapshot, SnapshotHeader,
    lock_writers, read_bounded, snapshot_bytes, valid_name, verify_regular,
    BACKUP_SEMANTICS, OPEN_REPARSE_POINT, SHARE_DELETE, SHARE_READ,
};
use crate::workspaces::{CheckedDirectory, LinkedFileIdentity, WorkspaceId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs::{File, OpenOptions}, io::Write, os::windows::fs::OpenOptionsExt, path::Path};
use tempfile::NamedTempFile;

const LEGACY_SCHEMA: u32 = 1;
const SCHEMA: u32 = 2;
const MAX_TEXT_BYTES: usize = 64 * 1024;
const FILE_SUFFIX: &str = "final-two-line-recordings.json";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinalTwoLineFormat { Hwp, Hwpx }

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinalTwoLineDirection { Default, Ltr, Rtl }

/// Portable constraints. A replay must still verify a freshly reviewed live document.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FinalTwoLineRecording {
    pub format: FinalTwoLineFormat,
    pub source: String,
    pub lines: [String; 2],
    pub local_style: String,
    pub english_style: String,
    pub direction: FinalTwoLineDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_format: Option<[u8; 32]>,
}

impl FinalTwoLineRecording {
    fn valid(&self) -> bool {
        [&self.source, &self.lines[0], &self.lines[1]].into_iter().all(|text| {
            !text.is_empty() && text.len() <= MAX_TEXT_BYTES && !text.chars().any(char::is_control)
        }) && (!self.local_style.is_empty() || !self.english_style.is_empty())
            && [&self.local_style, &self.english_style].into_iter().all(|name| {
                name.is_empty() || valid_name(name)
            })
    }
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    recipe: FinalTwoLineRecording,
}

impl MacroStore {
    pub fn list_final_two_line_recordings(
        &self, workspace: WorkspaceId,
    ) -> Result<Vec<(String, FinalTwoLineRecording)>, MacroStoreError> {
        let path = self.workspace_path(workspace, FILE_SUFFIX)?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        Ok(decode(snapshot_bytes(&path)?.as_deref(), workspace)?.into_iter()
            .map(|entry| (entry.name, entry.recipe)).collect())
    }

    pub(crate) fn require_final_two_line_recording(
        &self, workspace: WorkspaceId, name: &str, expected: &FinalTwoLineRecording,
    ) -> Result<(), MacroStoreError> {
        let lock = self.workspace_path(workspace, "recordings.lock")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _writer = lock_writers(&lock)?;
        if self.load_final_two_line_recording(workspace, name)?.as_ref() != Some(expected) {
            return Err(MacroStoreError::ChangedSnapshot);
        }
        Ok(())
    }

    pub fn load_final_two_line_recording(
        &self, workspace: WorkspaceId, name: &str,
    ) -> Result<Option<FinalTwoLineRecording>, MacroStoreError> {
        if !valid_name(name) {
            return Err(MacroStoreError::InvalidName);
        }
        let path = self.workspace_path(workspace, FILE_SUFFIX)?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        Ok(decode(snapshot_bytes(&path)?.as_deref(), workspace)?.into_iter()
            .find(|entry| entry.name == name).map(|entry| entry.recipe))
    }

    pub fn save_final_two_line_recording(
        &self, workspace: WorkspaceId, name: &str, recipe: &FinalTwoLineRecording,
    ) -> Result<(), MacroStoreError> {
        self.save_final_two_line_entry(workspace, name, recipe, false)
    }

    fn save_final_two_line_entry(
        &self, workspace: WorkspaceId, name: &str, recipe: &FinalTwoLineRecording, importing: bool,
    ) -> Result<(), MacroStoreError> {
        if !valid_name(name) {
            return Err(MacroStoreError::InvalidName);
        }
        if !recipe.valid() {
            return Err(MacroStoreError::InvalidRecording);
        }
        let path = self.workspace_path(workspace, FILE_SUFFIX)?;
        let lock = self.workspace_path(workspace, "recordings.lock")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _writer = lock_writers(&lock)?;
        let previous = snapshot_bytes(&path)?;
        let mut entries = decode(previous.as_deref(), workspace)?;
        let _definition_writer = if importing {
            let lock = lock_writers(&self.workspace_path(workspace, "lock")?)?;
            if self.list(workspace)?.iter().any(|definition| definition.name() == name)
                || self.load_recording(workspace, name)?.is_some()
            {
                return Err(MacroStoreError::NameInUse);
            }
            Some(lock)
        } else {
            None
        };
        let index = match entries.binary_search_by(|entry| entry.name.as_str().cmp(name)) {
            Ok(index) if !importing && entries[index].recipe == *recipe => return Ok(()),
            Ok(_) => return Err(MacroStoreError::NameInUse),
            Err(index) => index,
        };
        if entries.len() == MAX_DEFINITIONS {
            return Err(MacroStoreError::TooLarge);
        }
        entries.insert(index, Entry { name: name.to_owned(), recipe: recipe.clone() });
        let schema = if entries.iter().any(|entry| entry.recipe.resolved_format.is_some()) {
            SCHEMA
        } else {
            LEGACY_SCHEMA
        };
        self.publish(&path, previous.as_deref(), workspace, schema, &entries, decode)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    kind: ExchangeKind,
    schema: u32,
    workspace: WorkspaceId,
    recording: Entry,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ExchangeKind { FinalTwoLineRecording }

pub struct FinalTwoLineImport {
    identity: LinkedFileIdentity,
    digest: [u8; 32],
    exchange: Exchange,
}

impl FinalTwoLineImport {
    pub fn name(&self) -> &str { &self.exchange.recording.name }
    pub fn recipe(&self) -> &FinalTwoLineRecording { &self.exchange.recording.recipe }
}

impl MacroStore {
    pub fn export_final_two_line_recording(
        &self, workspace: WorkspaceId, name: &str, reviewed: &FinalTwoLineRecording, target: &Path,
    ) -> Result<(), MacroStoreError> {
        exchange_path(target)?;
        if !reviewed.valid() || reviewed.resolved_format.is_none() {
            return Err(MacroStoreError::InvalidRecording);
        }
        let source_lock = self.workspace_path(workspace, "recordings.lock")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _writer = lock_writers(&source_lock)?;
        if self.load_final_two_line_recording(workspace, name)?.as_ref() != Some(reviewed) {
            return Err(MacroStoreError::ChangedSnapshot);
        }

        let exchange = Exchange {
            kind: ExchangeKind::FinalTwoLineRecording, schema: SCHEMA, workspace,
            recording: Entry { name: name.to_owned(), recipe: reviewed.clone() },
        };
        let bytes = serde_json::to_vec(&exchange).map_err(|_| MacroStoreError::CorruptSnapshot)?;
        publish_exchange(target, &bytes)
    }

    pub fn preview_final_two_line_import(
        source: &Path, workspace: WorkspaceId,
    ) -> Result<FinalTwoLineImport, MacroStoreError> {
        let file = open_exchange_source(source, SHARE_READ | SHARE_DELETE)?;
        Self::read_final_two_line_import(&file, workspace)
    }

    fn read_final_two_line_import(file: &File, workspace: WorkspaceId) -> Result<FinalTwoLineImport, MacroStoreError> {
        if workspace.get() == 0 {
            return Err(MacroStoreError::InvalidWorkspace);
        }
        let identity = LinkedFileIdentity::read(file)?;
        let bytes = read_bounded(file)?;
        let exchange: Exchange = serde_json::from_slice(&bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
        if exchange.schema != SCHEMA {
            return Err(MacroStoreError::UnsupportedSchema(exchange.schema));
        }
        if exchange.workspace != workspace {
            return Err(MacroStoreError::WrongWorkspace);
        }
        let Entry { name, recipe } = &exchange.recording;
        if !valid_name(name) || !recipe.valid() || recipe.resolved_format.is_none() {
            return Err(MacroStoreError::InvalidRecording);
        }
        Ok(FinalTwoLineImport { identity, digest: Sha256::digest(&bytes).into(), exchange })
    }

    pub fn import_final_two_line_recording(
        &self, source: &Path, workspace: WorkspaceId, approved: &FinalTwoLineImport,
    ) -> Result<(), MacroStoreError> {
        if approved.exchange.workspace != workspace {
            return Err(MacroStoreError::WrongWorkspace);
        }
        // Keep this exact file open without write or delete sharing through publication.
        let file = open_exchange_source(source, SHARE_READ)?;
        let current = Self::read_final_two_line_import(&file, workspace)?;
        if current.identity != approved.identity || current.digest != approved.digest {
            return Err(MacroStoreError::ChangedSnapshot);
        }
        self.save_final_two_line_entry(workspace, current.name(), current.recipe(), true)
    }
}

pub(super) fn publish_exchange(target: &Path, bytes: &[u8]) -> Result<(), MacroStoreError> {
    let parent = target.parent().ok_or(MacroStoreError::InvalidEntry)?;
    let directory = CheckedDirectory::open_for_store(parent)?;
    let parent = directory.canonical_path()?;
    let target = parent.join(target.file_name().ok_or(MacroStoreError::InvalidEntry)?);
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(MacroStoreError::TooLarge);
    }
    let mut file = NamedTempFile::new_in(&parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(target).map_err(|error| error.error)?;
    Ok(())
}

pub(super) fn open_exchange_source(path: &Path, share_mode: u32) -> Result<File, MacroStoreError> {
    exchange_path(path)?;
    let file = OpenOptions::new().read(true).share_mode(share_mode)
        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => MacroStoreError::InvalidEntry,
            _ => error.into(),
        })?;
    verify_regular(&file)?;
    Ok(file)
}

pub(super) fn exchange_path(path: &Path) -> Result<(), MacroStoreError> {
    if !path.is_absolute()
        || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        || !path.file_name().is_some_and(|name| !name.as_encoded_bytes().contains(&b':'))
    {
        return Err(MacroStoreError::InvalidEntry);
    }
    Ok(())
}

fn decode(bytes: Option<&[u8]>, workspace: WorkspaceId) -> Result<Vec<Entry>, MacroStoreError> {
    let Some(bytes) = bytes else { return Ok(Vec::new()) };
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
    if !(LEGACY_SCHEMA..=SCHEMA).contains(&header.schema) {
        return Err(MacroStoreError::UnsupportedSchema(header.schema));
    }
    let saved: Snapshot<Vec<Entry>> = serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
    if saved.workspace != workspace || saved.definitions.len() > MAX_DEFINITIONS
        || saved.definitions.windows(2).any(|pair| pair[0].name >= pair[1].name)
        || saved.definitions.iter().any(|entry| {
            !valid_name(&entry.name) || !entry.recipe.valid()
                || (header.schema == LEGACY_SCHEMA && entry.recipe.resolved_format.is_some())
        })
    {
        return Err(MacroStoreError::CorruptSnapshot);
    }
    Ok(saved.definitions)
}
