use super::{
    MAX_DEFINITIONS, MacroStore, MacroStoreError, Snapshot, SnapshotHeader,
    lock_writers, snapshot_bytes, valid_name,
};
use crate::workspaces::{CheckedDirectory, WorkspaceId};
use serde::{Deserialize, Serialize};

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
        let index = match entries.binary_search_by(|entry| entry.name.as_str().cmp(name)) {
            Ok(index) if entries[index].recipe == *recipe => return Ok(()),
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
