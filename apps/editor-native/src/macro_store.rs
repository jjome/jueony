use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::business_form::{BusinessFormTemplate, LocalBusinessFormBinding};
use crate::macro_recipe::{BodyReplacementRecipe, MacroRecipeError};
use crate::macro_replay::DocumentMacro;
use crate::workspaces::{CheckedDirectory, LinkedFileIdentity, LinkedFolderError, WorkspaceId};

#[path = "final_two_line_store.rs"]
pub mod final_two_line;
#[path = "manual_macro_exchange.rs"]
pub mod manual_exchange;
#[path = "legacy_body_exchange.rs"]
pub mod legacy_body_exchange;
#[path = "macro_store_diagnostic.rs"]
mod diagnostic;

const SCHEMA: u32 = 1;
const LOCAL_TEMPLATE_SCHEMA: u32 = 2;
const RECORDING_ALIAS_SCHEMA: u32 = 3;
const LATEST_RECORDING_SCHEMA: u32 = 37;
const MAX_NAME_BYTES: usize = 512;
const MAX_DEFINITIONS: usize = 128;
const MAX_SNAPSHOT_BYTES: usize = 4 * 1024 * 1024;
const REPARSE_POINT: u32 = 0x400;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_READ: u32 = 1;
const SHARE_WRITE: u32 = 2;
const SHARE_DELETE: u32 = 4;

#[derive(Debug)]
pub enum MacroStoreError {
    InvalidDirectory,
    InvalidEntry,
    InvalidWorkspace,
    InvalidName,
    InvalidDefinition(MacroRecipeError),
    InvalidRecording,
    NameInUse,
    WrongWorkspace,
    ChangedDefinition,
    ChangedTemplate,
    RecordingNameReserved,
    RemoveRecordingFirst,
    ChangedRecording,
    UnsupportedSchema(u32),
    CorruptSnapshot,
    TooLarge,
    Busy,
    ChangedSnapshot,
    Io(io::Error),
}

impl fmt::Display for MacroStoreError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use MacroStoreError::*;
        output.write_str(match self {
            InvalidDirectory | InvalidEntry => "반복 치환 정의의 저장 폴더나 파일을 확인하세요.",
            InvalidWorkspace | WrongWorkspace => "반복 치환 정의를 관리할 업무를 확인하세요.",
            InvalidName => "앞뒤 공백이나 제어 문자 없이 정의 이름을 입력하세요.",
            InvalidDefinition(error) => return write!(output, "{error}"),
            InvalidRecording => "기록된 명령과 변수 선언을 확인하세요.",
            NameInUse => "이 업무에 같은 이름의 반복 치환 정의가 있습니다.",
            RecordingNameReserved => "다른 일반 업무 기록에서 이 이름을 사용하고 있습니다.",
            RemoveRecordingFirst => "이 정의에 연결된 일반 업무 기록을 먼저 삭제하세요.",
            ChangedRecording => "승인한 업무 기록이 바뀌었습니다. 목록을 다시 확인하세요.",
            ChangedDefinition => "선택한 정의가 바뀌었습니다. 목록을 다시 확인하세요.",
            ChangedTemplate => "연결할 양식 파일이 변경되었습니다. 파일을 다시 선택하세요.",
            UnsupportedSchema(_) => "이 버전의 반복 치환 정의를 열 수 없습니다.",
            CorruptSnapshot => "저장된 반복 치환 정의를 확인할 수 없습니다.",
            TooLarge => "반복 치환 정의의 개수 또는 저장 크기 제한을 초과했습니다.",
            Busy => "다른 창에서 이 업무의 반복 치환 정의를 저장하고 있습니다.",
            ChangedSnapshot => "저장하는 동안 반복 치환 정의 목록이 변경되었습니다.",
            Io(_) => "반복 치환 정의를 읽거나 저장할 수 없습니다.",
        })
    }
}

impl std::error::Error for MacroStoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidDefinition(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for MacroStoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<LinkedFolderError> for MacroStoreError {
    fn from(error: LinkedFolderError) -> Self {
        match error {
            LinkedFolderError::Io(error) => Self::Io(error),
            _ => Self::InvalidDirectory,
        }
    }
}

fn diagnose_io<T, E: Into<MacroStoreError>>(
    stage: &'static str, result: Result<T, E>,
) -> Result<T, MacroStoreError> {
    result.map_err(|error| {
        let error = error.into();
        if let MacroStoreError::Io(cause) = &error {
            diagnostic::report(stage, cause);
        }
        error
    })
}

#[derive(Clone, Eq, PartialEq)]
pub struct MacroDefinition {
    workspace: WorkspaceId,
    entry: Entry,
    snapshot: SnapshotStamp,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct SnapshotStamp {
    identity: LinkedFileIdentity,
    digest: [u8; 32],
}

impl SnapshotStamp {
    fn capture(file: &File, bytes: &[u8]) -> Result<Self, MacroStoreError> {
        Ok(Self { identity: LinkedFileIdentity::read(file)?, digest: Sha256::digest(bytes).into() })
    }
}

pub struct ReviewedRecordingRemoval<'a> {
    definition: &'a MacroDefinition,
    snapshot: SnapshotStamp,
}

impl MacroDefinition {
    pub fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    pub fn name(&self) -> &str {
        &self.entry.name
    }

    pub fn needle_template(&self) -> &str {
        &self.entry.needle_template
    }

    pub fn replacement_template(&self) -> &str {
        &self.entry.replacement_template
    }

    pub fn local_template(&self) -> Option<&LocalBusinessFormBinding> {
        self.entry.local_template.as_ref()
    }
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    needle_template: String,
    replacement_template: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    local_template: Option<LocalBusinessFormBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recording_key: Option<String>,
}

impl Entry {
    fn recording_key(&self) -> &str { self.recording_key.as_deref().unwrap_or(&self.name) }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyEntry {
    name: String,
    needle_template: String,
    replacement_template: String,
}

impl From<LegacyEntry> for Entry {
    fn from(entry: LegacyEntry) -> Self {
        Self { name: entry.name, needle_template: entry.needle_template, replacement_template: entry.replacement_template,
            local_template: None, recording_key: None }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyLocalEntry {
    name: String,
    needle_template: String,
    replacement_template: String,
    local_template: Option<LocalBusinessFormBinding>,
}

impl From<LegacyLocalEntry> for Entry {
    fn from(entry: LegacyLocalEntry) -> Self {
        Self { name: entry.name, needle_template: entry.needle_template, replacement_template: entry.replacement_template,
            local_template: entry.local_template, recording_key: None }
    }
}

#[derive(Deserialize)]
struct SnapshotHeader {
    schema: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot<D> {
    schema: u32,
    workspace: WorkspaceId,
    definitions: D,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Recording {
    name: String,
    recipe: DocumentMacro,
}

pub struct MacroDefinitionImport {
    workspace: WorkspaceId,
    digest: [u8; 32],
    entries: Vec<Entry>,
}

impl MacroDefinitionImport {
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.name.as_str())
    }

    pub fn sha256(&self) -> [u8; 32] {
        self.digest
    }
}

pub struct MacroStore {
    directory: PathBuf,
}

enum RecordingWrite<'a> {
    Insert,
    AllowIdentical,
    SaveReviewed(Option<&'a DocumentMacro>),
}

impl MacroStore {
    /// Previews a legacy native v1 macro-definition file for its exact workspace.
    /// This does not open the destination or execute a macro.
    pub fn preview_definition_export(
        source: &Path, workspace: WorkspaceId,
    ) -> Result<MacroDefinitionImport, MacroStoreError> {
        if workspace.get() == 0 {
            return Err(MacroStoreError::InvalidWorkspace);
        }
        if !source.is_absolute()
            || !source.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            || !source.file_name().is_some_and(|name| !name.as_encoded_bytes().contains(&b':'))
        {
            return Err(MacroStoreError::InvalidEntry);
        }
        let bytes = snapshot_bytes(source)?.ok_or(MacroStoreError::InvalidEntry)?;
        let entries = decode_definitions(Some(&bytes), workspace, false)?;
        // Serde also accepts positional arrays for structs. The public export
        // accepts only named definition fields, like the workspace export.
        let document: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| MacroStoreError::CorruptSnapshot)?;
        if !document.get("definitions").and_then(serde_json::Value::as_array)
            .is_some_and(|definitions| definitions.iter().all(serde_json::Value::is_object))
        {
            return Err(MacroStoreError::CorruptSnapshot);
        }
        Ok(MacroDefinitionImport {
            workspace,
            digest: <sha2::Sha256 as sha2::Digest>::digest(&bytes).into(),
            entries,
        })
    }

    /// Commits a reviewed file to an unused definition slot in the same workspace.
    pub fn import_definition_export(
        &self, source: &Path, workspace: WorkspaceId, approved: &MacroDefinitionImport,
    ) -> Result<(), MacroStoreError> {
        if workspace != approved.workspace {
            return Err(MacroStoreError::WrongWorkspace);
        }
        let current = Self::preview_definition_export(source, workspace)?;
        if current.digest != approved.digest {
            return Err(MacroStoreError::ChangedSnapshot);
        }
        let path = self.workspace_path(workspace, "json")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _writer = lock_writers(&self.workspace_path(workspace, "lock")?)?;
        if snapshot_bytes(&path)?.is_some() {
            return Err(MacroStoreError::ChangedSnapshot);
        }
        self.publish(&path, None, workspace, SCHEMA, &current.entries, decode_snapshot)
    }

    /// Uses an existing caller-owned local profile directory without creating state.
    pub fn open(directory: &Path) -> Result<Self, MacroStoreError> {
        let checked = diagnose_io("directory", CheckedDirectory::open_for_store(directory))?;
        let directory = diagnose_io("directory", checked.canonical_path())?;
        if directory.parent().is_none() {
            return Err(MacroStoreError::InvalidDirectory);
        }
        Ok(Self { directory })
    }

    /// Reads just this workspace's validated definitions in exact name order.
    pub fn list(&self, workspace: WorkspaceId) -> Result<Vec<MacroDefinition>, MacroStoreError> {
        let path = self.workspace_path(workspace, "json")?;
        let _directory = diagnose_io("directory", CheckedDirectory::open_for_store(&self.directory))?;
        let Some((snapshot, bytes)) = read_stamped_snapshot(&path)? else { return Ok(Vec::new()) };
        Ok(decode_snapshot(Some(&bytes), workspace)?.into_iter()
            .map(|entry| MacroDefinition { workspace, entry, snapshot }).collect())
    }

    /// Stores templates with no variable bindings. A name can only be reused with identical templates.
    pub fn save(
        &self, workspace: WorkspaceId, name: &str, needle_template: &str, replacement_template: &str,
    ) -> Result<MacroDefinition, MacroStoreError> {
        if !valid_name(name) {
            return Err(MacroStoreError::InvalidName);
        }
        BodyReplacementRecipe::new(needle_template, replacement_template).map_err(MacroStoreError::InvalidDefinition)?;
        let (entry, snapshot) = self.update(workspace, |definitions, _| {
            let insertion = match definitions.binary_search_by(|entry| entry.name.as_str().cmp(name)) {
                Ok(index) => {
                    let entry = &definitions[index];
                    if entry.needle_template != needle_template || entry.replacement_template != replacement_template {
                        return Err(MacroStoreError::NameInUse);
                    }
                    return Ok((entry.clone(), false));
                }
                Err(index) => index,
            };
            if definitions.len() == MAX_DEFINITIONS {
                return Err(MacroStoreError::TooLarge);
            }
            if definitions.iter().any(|entry| entry.recording_key.as_deref() == Some(name)) {
                return Err(MacroStoreError::RecordingNameReserved);
            }
            let entry = Entry { name: name.into(), needle_template: needle_template.into(),
                replacement_template: replacement_template.into(), local_template: None, recording_key: None };
            definitions.insert(insertion, entry.clone());
            Ok((entry, true))
        })?;
        Ok(MacroDefinition { workspace, entry, snapshot: snapshot.ok_or(MacroStoreError::ChangedSnapshot)? })
    }

    /// Update the selected local binding in the same transaction as its definition.
    pub fn set_local_template(
        &self, workspace: WorkspaceId, selected: &MacroDefinition,
        reviewed: Option<(&BusinessFormTemplate, &LocalBusinessFormBinding)>,
    ) -> Result<MacroDefinition, MacroStoreError> {
        if selected.workspace() != workspace {
            return Err(MacroStoreError::WrongWorkspace);
        }
        let _source = reviewed.map(|(form, binding)| form.hold_local_binding(binding)).transpose()
            .map_err(|_| MacroStoreError::ChangedTemplate)?;
        let binding = reviewed.map(|(_, binding)| binding.clone());
        let (entry, snapshot) = self.update(workspace, |definitions, snapshot| {
            let index = definitions.binary_search_by(|entry| entry.name.as_str().cmp(selected.name()))
                .map_err(|_| MacroStoreError::ChangedDefinition)?;
            let entry = &mut definitions[index];
            if *entry != selected.entry || snapshot != Some(selected.snapshot) {
                return Err(MacroStoreError::ChangedDefinition);
            }
            let changed = entry.local_template != binding;
            entry.local_template = binding;
            Ok((entry.clone(), changed))
        })?;
        Ok(MacroDefinition { workspace, entry, snapshot: snapshot.ok_or(MacroStoreError::ChangedSnapshot)? })
    }

    /// Rename a definition and keep any ordinary recording under its stable storage key.
    pub fn rename_definition(
        &self, workspace: WorkspaceId, selected: &MacroDefinition, name: &str,
    ) -> Result<MacroDefinition, MacroStoreError> {
        if selected.workspace() != workspace { return Err(MacroStoreError::WrongWorkspace); }
        if !valid_name(name) { return Err(MacroStoreError::InvalidName); }
        let recording = self.load_recording(workspace, selected.name())?;
        self.rename_reviewed_definition(workspace, selected, name, recording.as_ref())
    }

    /// Rename only while the selected ordinary recording still matches the catalog review.
    pub fn rename_reviewed_definition(
        &self, workspace: WorkspaceId, selected: &MacroDefinition, name: &str, reviewed: Option<&DocumentMacro>,
    ) -> Result<MacroDefinition, MacroStoreError> {
        if selected.workspace() != workspace {
            return Err(MacroStoreError::WrongWorkspace);
        }
        if !valid_name(name) {
            return Err(MacroStoreError::InvalidName);
        }
        // Keep the gate and exact ordinary sidecar alive through the single definition publication.
        let ((entry, _recordings), snapshot) = self.update(workspace, |definitions, snapshot| {
            let source = definitions.binary_search_by(|entry| entry.name.as_str().cmp(selected.name()))
                .map_err(|_| MacroStoreError::ChangedDefinition)?;
            if definitions[source] != selected.entry || snapshot != Some(selected.snapshot) {
                return Err(MacroStoreError::ChangedDefinition);
            }
            if selected.name() == name {
                return Ok(((selected.entry.clone(), None), false));
            }
            let destination = definitions.binary_search_by(|entry| entry.name.as_str().cmp(name))
                .err().ok_or(MacroStoreError::NameInUse)?;
            let recordings = lock_writers(&self.workspace_path(workspace, "recordings.lock")?)?;
            let (sidecar, entries) = self.hold_ordinary_recordings(workspace)?;
            let key = selected.entry.recording_key();
            let recipe = ordinary_recipe(&entries, selected.name(), key)?;
            if reviewed != recipe {
                return Err(MacroStoreError::ChangedRecording);
            }
            if (name != key && entries.iter().any(|entry| entry.name == name))
                || definitions.iter().enumerate().any(|(index, entry)| index != source && entry.recording_key.as_deref() == Some(name))
            {
                return Err(MacroStoreError::RecordingNameReserved);
            }
            let mut entry = definitions.remove(source);
            entry.name = name.into();
            entry.recording_key = (name != key && (recipe.is_some() || entry.recording_key.is_some())).then(|| key.to_owned());
            definitions.insert(destination - usize::from(source < destination), entry.clone());
            Ok(((entry, Some((recordings, sidecar))), true))
        })?;
        Ok(MacroDefinition { workspace, entry, snapshot: snapshot.ok_or(MacroStoreError::ChangedSnapshot)? })
    }

    /// Removes the exact selected definition if it is still present in this workspace.
    pub fn remove(&self, workspace: WorkspaceId, selected: &MacroDefinition) -> Result<bool, MacroStoreError> {
        if selected.workspace() != workspace {
            return Err(MacroStoreError::WrongWorkspace);
        }
        let ((removed, _recordings), _) = self.update(workspace, |definitions, snapshot| {
            let Ok(index) = definitions.binary_search_by(|entry| entry.name.as_str().cmp(selected.name())) else {
                return Ok(((false, None), false));
            };
            if definitions[index] != selected.entry || snapshot != Some(selected.snapshot) {
                return Err(MacroStoreError::ChangedDefinition);
            }
            let gate = if let Some(key) = selected.entry.recording_key.as_deref() {
                let gate = lock_writers(&self.workspace_path(workspace, "recordings.lock")?)?;
                let (sidecar, entries) = self.hold_ordinary_recordings(workspace)?;
                if ordinary_recipe(&entries, selected.name(), key)?.is_some() {
                    return Err(MacroStoreError::RemoveRecordingFirst);
                }
                Some((gate, sidecar))
            } else {
                None
            };
            definitions.remove(index);
            Ok(((true, gate), true))
        })?;
        Ok(removed)
    }

    pub fn load_recording(
        &self, workspace: WorkspaceId, name: &str,
    ) -> Result<Option<DocumentMacro>, MacroStoreError> {
        if !valid_name(name) {
            return Err(MacroStoreError::InvalidName);
        }
        let _directory = diagnose_io("directory", CheckedDirectory::open_for_store(&self.directory))?;
        let path = self.workspace_path(workspace, "json")?;
        let selected = read_stamped_snapshot(&path)?;
        let definitions = decode_snapshot(selected.as_ref().map(|(_, bytes)| bytes.as_slice()), workspace)?;
        let recordings = self.ordinary_recordings(workspace)?;
        let recipe = recording_key(&definitions, name).map(|key| ordinary_recipe(&recordings, name, key))
            .transpose()?.flatten().cloned();
        if read_stamped_snapshot(&path)?.map(|(stamp, _)| stamp) != selected.map(|(stamp, _)| stamp) {
            return Err(MacroStoreError::ChangedDefinition);
        }
        Ok(recipe)
    }

    fn ordinary_recordings(&self, workspace: WorkspaceId) -> Result<Vec<Recording>, MacroStoreError> {
        let path = self.workspace_path(workspace, "recordings.json")?;
        decode_recordings(snapshot_bytes(&path)?.as_deref(), workspace)
    }

    fn hold_ordinary_recordings(&self, workspace: WorkspaceId) -> Result<(Option<File>, Vec<Recording>), MacroStoreError> {
        let path = self.workspace_path(workspace, "recordings.json")?;
        let file = open_snapshot_with_sharing(&path, SHARE_READ)?;
        let bytes = file.as_ref().map(read_bounded).transpose()?;
        let entries = decode_recordings(bytes.as_deref(), workspace)?;
        Ok((file, entries))
    }

    /// Binds removal to the selected definition and this exact ordinary recording snapshot.
    pub fn review_recording_removal<'a>(
        &self, selected: &'a MacroDefinition,
    ) -> Result<Option<ReviewedRecordingRemoval<'a>>, MacroStoreError> {
        let workspace = selected.workspace();
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        if !self.list(workspace)?.contains(selected) {
            return Err(MacroStoreError::ChangedDefinition);
        }
        let path = self.workspace_path(workspace, "recordings.json")?;
        let Some((snapshot, bytes)) = read_stamped_snapshot(&path)? else { return Ok(None) };
        let recordings = decode_recordings(Some(&bytes), workspace)?;
        Ok(ordinary_recipe(&recordings, selected.name(), selected.entry.recording_key())?.is_some()
            .then_some(ReviewedRecordingRemoval { definition: selected, snapshot }))
    }

    pub fn remove_reviewed_recording(&self, removal: ReviewedRecordingRemoval<'_>) -> Result<(), MacroStoreError> {
        let selected = removal.definition;
        let workspace = selected.workspace();
        let path = self.workspace_path(workspace, "recordings.json")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _definitions = lock_writers(&self.workspace_path(workspace, "lock")?)?;
        let _recordings = lock_writers(&self.workspace_path(workspace, "recordings.lock")?)?;
        if !self.list(workspace)?.contains(selected) {
            return Err(MacroStoreError::ChangedDefinition);
        }
        let (snapshot, bytes) = read_stamped_snapshot(&path)?.ok_or(MacroStoreError::ChangedRecording)?;
        if snapshot != removal.snapshot {
            return Err(MacroStoreError::ChangedRecording);
        }
        let mut recordings = decode_recordings(Some(&bytes), workspace)?;
        let key = selected.entry.recording_key();
        ordinary_recipe(&recordings, selected.name(), key)?;
        let index = recordings.binary_search_by(|entry| entry.name.as_str().cmp(key))
            .map_err(|_| MacroStoreError::ChangedRecording)?;
        recordings.remove(index);
        let schema = recordings.iter().map(|entry| entry.recipe.recording_schema()).max().unwrap_or(SCHEMA);
        self.publish_with(&path, Some(&bytes), workspace, schema, &recordings, decode_recordings, |_, _| {
            if read_stamped_snapshot(&path)?.map(|(stamp, _)| stamp) != Some(snapshot) {
                return Err(MacroStoreError::ChangedRecording);
            }
            Ok(())
        })
    }

    pub fn save_recording(
        &self, workspace: WorkspaceId, name: &str, recipe: &DocumentMacro,
    ) -> Result<(), MacroStoreError> {
        self.save_recording_entry(workspace, name, recipe, RecordingWrite::AllowIdentical)
    }

    pub fn insert_recording(
        &self, workspace: WorkspaceId, name: &str, recipe: &DocumentMacro,
    ) -> Result<(), MacroStoreError> {
        self.save_recording_entry(workspace, name, recipe, RecordingWrite::Insert)
    }

    pub fn insert_recording_for_reviewed_definition(
        &self, destination: &MacroDefinition, recipe: &DocumentMacro,
    ) -> Result<(), MacroStoreError> {
        self.write_recording_for_reviewed_definition(destination, recipe, RecordingWrite::Insert)
    }

    pub fn save_recording_for_reviewed_definition(
        &self, destination: &MacroDefinition, recipe: &DocumentMacro,
    ) -> Result<(), MacroStoreError> {
        self.write_recording_for_reviewed_definition(destination, recipe, RecordingWrite::AllowIdentical)
    }

    /// Publishes a manual re-recording only while its reviewed definition and recipe still match.
    pub fn save_reviewed_recording(
        &self, destination: &MacroDefinition, expected: Option<&DocumentMacro>, recipe: &DocumentMacro,
    ) -> Result<(), MacroStoreError> {
        self.write_recording_for_reviewed_definition(destination, recipe, RecordingWrite::SaveReviewed(expected))
    }

    fn write_recording_for_reviewed_definition(
        &self, destination: &MacroDefinition, recipe: &DocumentMacro, write: RecordingWrite<'_>,
    ) -> Result<(), MacroStoreError> {
        let workspace = destination.workspace();
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _definitions = lock_writers(&self.workspace_path(workspace, "lock")?)?;
        if !self.list(workspace)?.contains(destination) {
            return Err(MacroStoreError::ChangedDefinition);
        }
        self.save_recording_entry(workspace, destination.name(), recipe, write)
    }

    fn save_recording_entry(
        &self, workspace: WorkspaceId, name: &str, recipe: &DocumentMacro, write: RecordingWrite<'_>,
    ) -> Result<(), MacroStoreError> {
        if !valid_name(name) {
            return Err(MacroStoreError::InvalidName);
        }
        if !recipe.is_valid_recording() {
            return Err(MacroStoreError::InvalidRecording);
        }
        let path = self.workspace_path(workspace, "recordings.json")?;
        let lock = self.workspace_path(workspace, "recordings.lock")?;
        let _directory = diagnose_io("directory", CheckedDirectory::open_for_store(&self.directory))?;
        let _writer = lock_writers(&lock)?;
        let definition_path = self.workspace_path(workspace, "json")?;
        let definitions = decode_snapshot(snapshot_bytes(&definition_path)?.as_deref(), workspace)?;
        let key = recording_key(&definitions, name).ok_or(MacroStoreError::RecordingNameReserved)?;
        let previous = snapshot_bytes(&path)?;
        let mut recordings = decode_recordings(previous.as_deref(), workspace)?;
        let existing = ordinary_recipe(&recordings, name, key)?;
        let position = recordings.binary_search_by(|entry| entry.name.as_str().cmp(key));
        if matches!(write, RecordingWrite::SaveReviewed(expected) if expected != existing) {
            return Err(MacroStoreError::ChangedRecording);
        }
        let insertion = match position {
            Ok(index) if !matches!(write, RecordingWrite::Insert) && &recordings[index].recipe == recipe => return Ok(()),
            Ok(_) => return Err(MacroStoreError::NameInUse),
            Err(index) => index,
        };
        if recordings.len() == MAX_DEFINITIONS {
            return Err(MacroStoreError::TooLarge);
        }
        recordings.insert(insertion, Recording { name: key.into(), recipe: recipe.clone() });
        let schema = recordings.iter().map(|entry| entry.recipe.recording_schema()).max().unwrap_or(SCHEMA);
        self.publish(&path, previous.as_deref(), workspace, schema, &recordings, decode_recordings)
    }

    fn update<T>(
        &self, workspace: WorkspaceId,
        edit: impl FnOnce(&mut Vec<Entry>, Option<SnapshotStamp>) -> Result<(T, bool), MacroStoreError>,
    ) -> Result<(T, Option<SnapshotStamp>), MacroStoreError> {
        let path = self.workspace_path(workspace, "json")?;
        let lock = self.workspace_path(workspace, "lock")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _writer = lock_writers(&lock)?;
        let previous = read_stamped_snapshot(&path)?;
        let snapshot = previous.as_ref().map(|(stamp, _)| *stamp);
        let bytes = previous.as_ref().map(|(_, bytes)| bytes.as_slice());
        let mut definitions = decode_snapshot(bytes, workspace)?;
        let (result, changed) = edit(&mut definitions, snapshot)?;
        let snapshot = if changed {
            let schema = if definitions.iter().any(|entry| entry.recording_key.is_some()) {
                RECORDING_ALIAS_SCHEMA
            } else if definitions.iter().any(|entry| entry.local_template.is_some()) {
                LOCAL_TEMPLATE_SCHEMA
            } else {
                SCHEMA
            };
            Some(self.publish_with(&path, bytes, workspace, schema, &definitions, decode_snapshot, |file, bytes| {
                if read_stamped_snapshot(&path)?.map(|(stamp, _)| stamp) != snapshot {
                    return Err(MacroStoreError::ChangedSnapshot);
                }
                SnapshotStamp::capture(file, bytes)
            })?)
        } else {
            snapshot
        };
        Ok((result, snapshot))
    }

    fn publish<T: Serialize + PartialEq>(
        &self, path: &Path, previous: Option<&[u8]>, workspace: WorkspaceId, schema: u32, definitions: &[T],
        decode: impl FnOnce(Option<&[u8]>, WorkspaceId) -> Result<Vec<T>, MacroStoreError>,
    ) -> Result<(), MacroStoreError> {
        self.publish_with(path, previous, workspace, schema, definitions, decode, |_, _| Ok(()))
    }

    fn publish_with<T: Serialize + PartialEq, S>(
        &self, path: &Path, previous: Option<&[u8]>, workspace: WorkspaceId, schema: u32, definitions: &[T],
        decode: impl FnOnce(Option<&[u8]>, WorkspaceId) -> Result<Vec<T>, MacroStoreError>,
        inspect: impl FnOnce(&File, &[u8]) -> Result<S, MacroStoreError>,
    ) -> Result<S, MacroStoreError> {
        let data = serde_json::to_vec(&Snapshot { schema, workspace, definitions })
            .map_err(|_| MacroStoreError::CorruptSnapshot)?;
        if data.len() > MAX_SNAPSHOT_BYTES {
            return Err(MacroStoreError::TooLarge);
        }
        let mut staged = diagnose_io("stage-create", NamedTempFile::new_in(&self.directory))?;
        let file = staged.as_file_mut();
        diagnose_io("stage-write", file.write_all(&data))?;
        diagnose_io("stage-sync", file.sync_all())?;
        diagnose_io("stage-seek", file.seek(SeekFrom::Start(0)))?;
        let staged_bytes = diagnose_io("stage-read", read_bounded(file))?;
        if decode(Some(&staged_bytes), workspace)?.as_slice() != definitions {
            return Err(MacroStoreError::CorruptSnapshot);
        }
        if snapshot_bytes(path)?.as_deref() != previous {
            return Err(MacroStoreError::ChangedSnapshot);
        }
        // Cooperating writers are serialized by the gate throughout the replacement.
        let inspected = inspect(staged.as_file(), &staged_bytes)?;
        let published = match previous {
            Some(_) => staged.persist(path),
            None => staged.persist_noclobber(path),
        };
        diagnose_io("publish", published.map_err(|error| error.error))?;
        Ok(inspected)
    }

    fn workspace_path(&self, workspace: WorkspaceId, extension: &str) -> Result<PathBuf, MacroStoreError> {
        let id = workspace.get();
        if id == 0 {
            return Err(MacroStoreError::InvalidWorkspace);
        }
        Ok(self.directory.join(format!("macro-definitions-{id}.{extension}")))
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_NAME_BYTES && name.trim() == name && !name.chars().any(char::is_control)
}

fn recording_key<'a>(definitions: &'a [Entry], name: &'a str) -> Option<&'a str> {
    if let Ok(index) = definitions.binary_search_by(|entry| entry.name.as_str().cmp(name)) {
        return Some(definitions[index].recording_key());
    }
    (!definitions.iter().any(|entry| entry.recording_key.as_deref() == Some(name))).then_some(name)
}

fn ordinary_recipe<'a>(entries: &'a [Recording], name: &str, key: &str) -> Result<Option<&'a DocumentMacro>, MacroStoreError> {
    if name != key && entries.iter().any(|entry| entry.name == name) {
        return Err(MacroStoreError::RecordingNameReserved);
    }
    Ok(entries.iter().find(|entry| entry.name == key).map(|entry| &entry.recipe))
}

fn decode_snapshot(bytes: Option<&[u8]>, workspace: WorkspaceId) -> Result<Vec<Entry>, MacroStoreError> {
    decode_definitions(bytes, workspace, true)
}

fn decode_definitions(bytes: Option<&[u8]>, workspace: WorkspaceId, allow_local_templates: bool) -> Result<Vec<Entry>, MacroStoreError> {
    let Some(bytes) = bytes else { return Ok(Vec::new()) };
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
    let saved: Snapshot<Vec<Entry>> = match header.schema {
        SCHEMA => {
            let legacy: Snapshot<Vec<LegacyEntry>> = serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
            Snapshot { schema: legacy.schema, workspace: legacy.workspace, definitions: legacy.definitions.into_iter().map(Entry::from).collect() }
        }
        LOCAL_TEMPLATE_SCHEMA if allow_local_templates => {
            let legacy: Snapshot<Vec<LegacyLocalEntry>> = serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
            Snapshot { schema: legacy.schema, workspace: legacy.workspace, definitions: legacy.definitions.into_iter().map(Entry::from).collect() }
        }
        RECORDING_ALIAS_SCHEMA if allow_local_templates => serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?,
        _ => return Err(MacroStoreError::UnsupportedSchema(header.schema)),
    };
    if saved.workspace != workspace || saved.definitions.len() > MAX_DEFINITIONS
        || saved.definitions.windows(2).any(|pair| pair[0].name >= pair[1].name)
        || saved.definitions.iter().any(|entry| {
            !valid_name(&entry.name) || BodyReplacementRecipe::new(&entry.needle_template, &entry.replacement_template).is_err()
                || entry.local_template.as_ref().is_some_and(|template| !template.valid())
        })
    {
        return Err(MacroStoreError::CorruptSnapshot);
    }
    let mut keys = std::collections::BTreeSet::new();
    let names: std::collections::BTreeSet<_> = saved.definitions.iter().map(|entry| entry.name.as_str()).collect();
    for key in saved.definitions.iter().filter_map(|entry| entry.recording_key.as_deref()) {
        if !valid_name(key) || !keys.insert(key) || names.contains(key) {
            return Err(MacroStoreError::CorruptSnapshot);
        }
    }
    Ok(saved.definitions)
}

fn decode_recordings(bytes: Option<&[u8]>, workspace: WorkspaceId) -> Result<Vec<Recording>, MacroStoreError> {
    let Some(bytes) = bytes else { return Ok(Vec::new()) };
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
    if !(SCHEMA..=LATEST_RECORDING_SCHEMA).contains(&header.schema) {
        return Err(MacroStoreError::UnsupportedSchema(header.schema));
    }
    let saved: Snapshot<Vec<Recording>> = serde_json::from_slice(bytes).map_err(|_| MacroStoreError::CorruptSnapshot)?;
    if saved.workspace != workspace || saved.definitions.len() > MAX_DEFINITIONS
        || saved.definitions.windows(2).any(|pair| pair[0].name >= pair[1].name)
        || saved.definitions.iter().any(|entry| {
            !valid_name(&entry.name) || !entry.recipe.is_valid_recording()
                || saved.schema < entry.recipe.recording_schema()
        })
    {
        return Err(MacroStoreError::CorruptSnapshot);
    }
    Ok(saved.definitions)
}

fn lock_writers(path: &Path) -> Result<File, MacroStoreError> {
    diagnose_io("lock", open_writer_lock(path))
}

fn open_writer_lock(path: &Path) -> Result<File, MacroStoreError> {
    let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .share_mode(SHARE_READ | SHARE_WRITE).custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)?;
    verify_regular(&lock)?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => Err(MacroStoreError::Busy),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

fn read_stamped_snapshot(path: &Path) -> Result<Option<(SnapshotStamp, Vec<u8>)>, MacroStoreError> {
    let Some(mut file) = open_snapshot(path)? else { return Ok(None) };
    let bytes = read_bounded(&mut file)?;
    Ok(Some((SnapshotStamp::capture(&file, &bytes)?, bytes)))
}

fn snapshot_bytes(path: &Path) -> Result<Option<Vec<u8>>, MacroStoreError> {
    diagnose_io("snapshot", open_snapshot(path).and_then(|file| file.map(read_bounded).transpose()))
}

fn open_snapshot(path: &Path) -> Result<Option<File>, MacroStoreError> {
    open_snapshot_with_sharing(path, SHARE_READ | SHARE_DELETE)
}

fn open_snapshot_with_sharing(path: &Path, share_mode: u32) -> Result<Option<File>, MacroStoreError> {
    match OpenOptions::new().read(true).share_mode(share_mode)
        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)
    {
        Ok(file) => {
            verify_regular(&file)?;
            Ok(Some(file))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn verify_regular(file: &File) -> Result<(), MacroStoreError> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 {
        return Err(MacroStoreError::InvalidEntry);
    }
    Ok(())
}

fn read_bounded(file: impl Read) -> Result<Vec<u8>, MacroStoreError> {
    let mut data = Vec::new();
    file.take(MAX_SNAPSHOT_BYTES as u64 + 1).read_to_end(&mut data)?;
    if data.len() > MAX_SNAPSHOT_BYTES {
        return Err(MacroStoreError::TooLarge);
    }
    Ok(data)
}

#[cfg(test)]
#[path = "macro_store_tests.rs"]
mod tests;
