use std::collections::BTreeMap;
use std::fmt;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::business_form::{
    BodyFormFields, BusinessFormTemplate, LocalBusinessFormBinding, valid_form_field_name, valid_form_field_value,
};
use crate::workspaces::{CheckedDirectory, LinkedFileIdentity, LinkedFolderError, WorkspaceId};
use crate::{DocumentFormat, FileError};

const SCHEMA: u32 = 1;
const MAX_NAME_BYTES: usize = 512;
const MAX_AGENCY_UNITS: usize = 120;
/// The number of agency form templates one workspace can keep.
pub const MAX_TEMPLATES: usize = 64;
const MAX_FIELDS: usize = 30;
const MAX_SNAPSHOT_BYTES: usize = 2 * 1024 * 1024;
const REPARSE_POINT: u32 = 0x400;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_READ: u32 = 1;
const SHARE_WRITE: u32 = 2;
const SHARE_DELETE: u32 = 4;

#[derive(Debug)]
pub enum BusinessTemplateError {
    InvalidDirectory,
    InvalidEntry,
    InvalidWorkspace,
    WrongWorkspace,
    InvalidName,
    InvalidAgency,
    /// The named field cannot keep this value as a reusable agency fact.
    InvalidDefault(String),
    NameInUse,
    TooMany,
    MissingForm,
    UnreadableForm,
    /// The registered file was replaced, edited or moved after it was linked.
    ChangedForm,
    /// The registered file is intact but no longer declares the reviewed fields.
    ChangedFields,
    /// Another window changed or removed the selected template.
    ChangedTemplate,
    /// The form has no supported `{{항목}}` layout; carries the user-facing reason.
    Form(String),
    /// The macro definitions reviewed for a form import changed before it was applied.
    ChangedMacroDefinitions,
    /// The macro definition store could not be read or written.
    MacroDefinitions(crate::macro_store::MacroStoreError),
    UnsupportedSchema(u32),
    CorruptSnapshot,
    TooLarge,
    Busy,
    ChangedSnapshot,
    Io(io::Error),
}

impl fmt::Display for BusinessTemplateError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use BusinessTemplateError::*;
        output.write_str(match self {
            InvalidDirectory | InvalidEntry => "업무 템플릿의 저장 폴더나 파일을 확인하세요.",
            InvalidWorkspace | WrongWorkspace => "업무 템플릿을 관리할 업무를 확인하세요.",
            InvalidName => "앞뒤 공백이나 제어 문자 없이 템플릿 이름을 입력하세요.",
            InvalidAgency => "기관 이름은 한 줄 120자 이내로 입력하세요.",
            InvalidDefault(name) => return write!(output, "항목 ‘{name}’의 기본값은 자리표식 없이 한 줄 180자까지 저장할 수 있습니다."),
            NameInUse => "이 업무에 같은 이름의 업무 템플릿이 있습니다.",
            TooMany => "한 업무에 업무 템플릿을 64개까지 등록할 수 있습니다.",
            MissingForm => "등록한 양식 파일을 찾을 수 없습니다. 양식을 다시 연결하세요.",
            UnreadableForm => "선택한 양식 파일의 경로와 형식을 확인하세요.",
            ChangedForm => "등록한 양식 파일이 변경되었습니다. 양식을 다시 연결하세요.",
            ChangedFields => "등록한 양식의 입력 항목이 달라졌습니다. 양식을 다시 연결하세요.",
            ChangedTemplate => "선택한 업무 템플릿이 바뀌었습니다. 목록을 다시 확인하세요.",
            Form(reason) => reason.as_str(),
            ChangedMacroDefinitions => "확인한 뒤 매크로 정의가 바뀌었습니다. 가져올 양식을 다시 확인하세요.",
            MacroDefinitions(error) => return write!(output, "{error}"),
            UnsupportedSchema(_) => "이 버전의 업무 템플릿을 열 수 없습니다.",
            CorruptSnapshot => "저장된 업무 템플릿을 확인할 수 없습니다.",
            TooLarge => "업무 템플릿의 저장 크기 제한을 초과했습니다.",
            Busy => "다른 창에서 이 업무의 업무 템플릿을 저장하고 있습니다.",
            ChangedSnapshot => "저장하는 동안 업무 템플릿 목록이 변경되었습니다.",
            Io(_) => "업무 템플릿을 읽거나 저장할 수 없습니다.",
        })
    }
}

impl std::error::Error for BusinessTemplateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::MacroDefinitions(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for BusinessTemplateError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<LinkedFolderError> for BusinessTemplateError {
    fn from(error: LinkedFolderError) -> Self {
        match error {
            LinkedFolderError::Io(error) => Self::Io(error),
            _ => Self::InvalidDirectory,
        }
    }
}

fn form_file_error(error: FileError) -> BusinessTemplateError {
    match error {
        FileError::NotFound => BusinessTemplateError::MissingForm,
        FileError::ExternalChange => BusinessTemplateError::ChangedForm,
        _ => BusinessTemplateError::UnreadableForm,
    }
}

/// The document family a template is filed under in the catalog.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BusinessTemplateKind {
    OfficialLetter,
    Plan,
    Report,
    Other,
}

impl BusinessTemplateKind {
    pub const ALL: [Self; 4] = [Self::OfficialLetter, Self::Plan, Self::Report, Self::Other];

    pub fn label(self) -> &'static str {
        match self {
            Self::OfficialLetter => "공문",
            Self::Plan => "계획",
            Self::Report => "결과 보고",
            Self::Other => "기타",
        }
    }

    /// Reads the label a user typed. Unknown text is not guessed.
    pub fn parse_label(label: &str) -> Option<Self> {
        let label = label.trim();
        Self::ALL.into_iter().find(|kind| kind.label() == label)
    }
}

/// What the user chooses when registering or relabelling a template.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateLabel {
    pub name: String,
    pub agency: String,
    pub kind: BusinessTemplateKind,
}

impl TemplateLabel {
    pub(super) fn check(&self) -> Result<(), BusinessTemplateError> {
        if !valid_name(&self.name) {
            return Err(BusinessTemplateError::InvalidName);
        }
        if !valid_agency(&self.agency) {
            return Err(BusinessTemplateError::InvalidAgency);
        }
        Ok(())
    }
}

/// One `{{항목}}` or `{{본문:항목}}` field recorded when the form was reviewed.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateField {
    name: String,
    narrative: bool,
}

impl TemplateField {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Narrative fields are written per document and never keep a reusable default.
    pub fn narrative(&self) -> bool {
        self.narrative
    }
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    agency: String,
    kind: BusinessTemplateKind,
    form: LocalBusinessFormBinding,
    fields: Vec<TemplateField>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    defaults: BTreeMap<String, String>,
}

impl Entry {
    fn valid(&self) -> bool {
        valid_name(&self.name) && valid_agency(&self.agency) && self.form.valid()
            && !self.fields.is_empty() && self.fields.len() <= MAX_FIELDS
            && self.fields.windows(2).all(|pair| pair[0].name < pair[1].name)
            && self.fields.iter().all(|field| valid_form_field_name(&field.name))
            && check_defaults(&self.fields, &self.defaults).is_ok()
    }
}

#[derive(Deserialize)]
struct SnapshotHeader {
    schema: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot<T> {
    schema: u32,
    workspace: WorkspaceId,
    templates: T,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct SnapshotStamp {
    identity: LinkedFileIdentity,
    digest: [u8; 32],
}

impl SnapshotStamp {
    fn capture(file: &File, bytes: &[u8]) -> Result<Self, BusinessTemplateError> {
        Ok(Self { identity: LinkedFileIdentity::read(file)?, digest: Sha256::digest(bytes).into() })
    }
}

/// A form file read once for registration: its identity, exact bytes and discovered fields.
pub struct InspectedForm {
    template: BusinessFormTemplate,
    binding: LocalBusinessFormBinding,
    fields: BodyFormFields,
}

impl InspectedForm {
    /// Reads a candidate form without changing it and without touching any store.
    pub fn open(path: PathBuf) -> Result<Self, BusinessTemplateError> {
        let template = BusinessFormTemplate::open(path).map_err(form_file_error)?;
        let binding = template.local_binding().map_err(form_file_error)?;
        let fields = BusinessFormTemplate::open_registered(&binding).map_err(form_file_error)?
            .discover_body_fields().map_err(|error| BusinessTemplateError::Form(error.to_string()))?;
        Ok(Self { template, binding, fields })
    }

    pub fn path(&self) -> &Path {
        self.binding.path()
    }

    pub fn format(&self) -> DocumentFormat {
        self.fields.format()
    }

    pub fn fields(&self) -> Vec<TemplateField> {
        field_snapshot(&self.fields)
    }

    /// The link that would name this exact file in a template or macro definition.
    pub(super) fn link(&self) -> &LocalBusinessFormBinding {
        &self.binding
    }
}

/// One template exactly as a catalog listed it. Mutations are refused once the catalog moved on.
#[derive(Clone, Eq, PartialEq)]
pub struct BusinessTemplate {
    workspace: WorkspaceId,
    entry: Entry,
    snapshot: SnapshotStamp,
}

impl BusinessTemplate {
    pub fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    pub fn name(&self) -> &str {
        &self.entry.name
    }

    pub fn agency(&self) -> &str {
        &self.entry.agency
    }

    pub fn kind(&self) -> BusinessTemplateKind {
        self.entry.kind
    }

    pub fn form_path(&self) -> &Path {
        self.entry.form.path()
    }

    pub fn form(&self) -> &LocalBusinessFormBinding {
        &self.entry.form
    }

    pub fn fields(&self) -> &[TemplateField] {
        &self.entry.fields
    }

    /// Reusable agency facts keyed by field name.
    pub fn defaults(&self) -> &BTreeMap<String, String> {
        &self.entry.defaults
    }

    pub fn label(&self) -> TemplateLabel {
        TemplateLabel { name: self.entry.name.clone(), agency: self.entry.agency.clone(), kind: self.entry.kind }
    }

    /// Opens the registered file only while its identity, bytes and field list all still match.
    pub fn open_form(&self) -> Result<BodyFormFields, BusinessTemplateError> {
        let fields = self.open_original()?.discover_body_fields()
            .map_err(|error| BusinessTemplateError::Form(error.to_string()))?;
        if field_snapshot(&fields) != self.entry.fields {
            return Err(BusinessTemplateError::ChangedFields);
        }
        Ok(fields)
    }

    /// Opens the exact registered snapshot, for a read-only view or a copy.
    pub fn open_original(&self) -> Result<BusinessFormTemplate, BusinessTemplateError> {
        BusinessFormTemplate::open_registered(&self.entry.form).map_err(form_file_error)
    }

    /// Value entry lines that start from this template's saved agency facts.
    pub fn fill_lines(&self, form: &BodyFormFields) -> String {
        form.prefilled_value_lines(&self.entry.defaults)
    }

    /// The part of a completed fill that could be kept as reusable agency facts.
    /// Narrative values belong to one document and are left out.
    pub fn defaults_from_values(&self, values: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        self.entry.fields.iter().filter(|field| !field.narrative)
            .filter_map(|field| values.get(&field.name).map(|value| (field.name.clone(), value.clone())))
            .filter(|(_, value)| value.trim() == value && valid_form_field_value(value))
            .collect()
    }

    /// What a completed fill suggests keeping: every plain value on first use, and afterwards only
    /// the saved facts that this fill changed. `None` when the saved facts already match.
    pub fn suggested_defaults(&self, values: &BTreeMap<String, String>) -> Option<BTreeMap<String, String>> {
        let entered = self.defaults_from_values(values);
        if self.entry.defaults.is_empty() {
            return (!entered.is_empty()).then_some(entered);
        }
        let mut updated = self.entry.defaults.clone();
        let mut changed = false;
        for (name, saved) in updated.iter_mut() {
            if let Some(value) = entered.get(name).filter(|value| **value != *saved) {
                *saved = value.clone();
                changed = true;
            }
        }
        changed.then_some(updated)
    }

    /// One `항목=값` line per plain field, showing `candidates` or else the saved agency facts.
    pub fn default_lines(&self, candidates: Option<&BTreeMap<String, String>>) -> String {
        let shown = candidates.unwrap_or(&self.entry.defaults);
        self.entry.fields.iter().filter(|field| !field.narrative)
            .map(|field| format!("{}={}", field.name, shown.get(&field.name).map_or("", String::as_str)))
            .collect::<Vec<_>>().join("\r\n")
    }

    /// Reads edited `항목=값` lines. A plain field left blank keeps no reusable value.
    pub fn parse_default_lines(&self, source: &str) -> Result<BTreeMap<String, String>, BusinessTemplateError> {
        let mut defaults = BTreeMap::new();
        for line in source.lines().filter(|line| !line.trim().is_empty()) {
            let (name, value) = line.split_once('=')
                .ok_or_else(|| BusinessTemplateError::InvalidDefault(line.trim().to_owned()))?;
            let value = value.trim();
            if value.is_empty() {
                if !self.entry.fields.iter().any(|field| field.name == name && !field.narrative) {
                    return Err(BusinessTemplateError::InvalidDefault(name.to_owned()));
                }
                continue;
            }
            if defaults.insert(name.to_owned(), value.to_owned()).is_some() {
                return Err(BusinessTemplateError::InvalidDefault(name.to_owned()));
            }
        }
        check_defaults(&self.entry.fields, &defaults)?;
        Ok(defaults)
    }
}

pub struct BusinessTemplateStore {
    directory: PathBuf,
}

impl BusinessTemplateStore {
    /// Uses an existing caller-owned local profile directory without creating state.
    pub fn open(directory: &Path) -> Result<Self, BusinessTemplateError> {
        let checked = CheckedDirectory::open_for_store(directory)?;
        let directory = checked.canonical_path()?;
        if directory.parent().is_none() {
            return Err(BusinessTemplateError::InvalidDirectory);
        }
        Ok(Self { directory })
    }

    /// Reads just this workspace's validated templates in exact name order.
    pub fn list(&self, workspace: WorkspaceId) -> Result<Vec<BusinessTemplate>, BusinessTemplateError> {
        let path = self.workspace_path(workspace, "json")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let Some((snapshot, bytes)) = read_stamped_snapshot(&path)? else { return Ok(Vec::new()) };
        Ok(decode_snapshot(Some(&bytes), workspace)?.into_iter()
            .map(|entry| BusinessTemplate { workspace, entry, snapshot }).collect())
    }

    /// Links a reviewed form under a new name. The file stays where the user keeps it.
    pub fn register(
        &self, workspace: WorkspaceId, label: &TemplateLabel, form: &InspectedForm,
    ) -> Result<BusinessTemplate, BusinessTemplateError> {
        label.check()?;
        let fields = field_snapshot(&form.fields);
        // Keep the reviewed bytes in place until the link that describes them is published.
        let _source = form.template.hold_local_binding(&form.binding)
            .map_err(|_| BusinessTemplateError::ChangedForm)?;
        let (entry, snapshot) = self.update(workspace, |templates, _| {
            let insertion = templates.binary_search_by(|entry| entry.name.as_str().cmp(label.name.as_str()))
                .err().ok_or(BusinessTemplateError::NameInUse)?;
            if templates.len() == MAX_TEMPLATES {
                return Err(BusinessTemplateError::TooMany);
            }
            let entry = Entry {
                name: label.name.clone(), agency: label.agency.clone(), kind: label.kind,
                form: form.binding.clone(), fields, defaults: BTreeMap::new(),
            };
            templates.insert(insertion, entry.clone());
            Ok((entry, true))
        })?;
        Ok(BusinessTemplate { workspace, entry, snapshot: snapshot.ok_or(BusinessTemplateError::ChangedSnapshot)? })
    }

    pub(super) fn directory(&self) -> &Path {
        &self.directory
    }

    /// Links several reviewed forms in one publication. Nothing is added unless every name is free.
    pub(super) fn register_all(
        &self, workspace: WorkspaceId, items: &[(TemplateLabel, &InspectedForm)],
    ) -> Result<Vec<BusinessTemplate>, BusinessTemplateError> {
        for (label, _) in items {
            label.check()?;
        }
        // Keep every reviewed file in place until the links that describe them are published.
        let _sources = items.iter().map(|(_, form)| form.template.hold_local_binding(&form.binding))
            .collect::<Result<Vec<_>, _>>().map_err(|_| BusinessTemplateError::ChangedForm)?;
        let (entries, snapshot) = self.update(workspace, |templates, _| {
            let mut added = Vec::new();
            for (label, form) in items {
                let insertion = templates.binary_search_by(|entry| entry.name.as_str().cmp(label.name.as_str()))
                    .err().ok_or(BusinessTemplateError::NameInUse)?;
                if templates.len() == MAX_TEMPLATES {
                    return Err(BusinessTemplateError::TooMany);
                }
                let entry = Entry {
                    name: label.name.clone(), agency: label.agency.clone(), kind: label.kind,
                    form: form.binding.clone(), fields: field_snapshot(&form.fields), defaults: BTreeMap::new(),
                };
                templates.insert(insertion, entry.clone());
                added.push(entry);
            }
            let changed = !added.is_empty();
            Ok((added, changed))
        })?;
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let snapshot = snapshot.ok_or(BusinessTemplateError::ChangedSnapshot)?;
        Ok(entries.into_iter().map(|entry| BusinessTemplate { workspace, entry, snapshot }).collect())
    }

    /// Replaces the saved agency facts of the exact selected template.
    pub fn save_defaults(
        &self, selected: &BusinessTemplate, defaults: &BTreeMap<String, String>,
    ) -> Result<BusinessTemplate, BusinessTemplateError> {
        check_defaults(&selected.entry.fields, defaults)?;
        let (entry, snapshot) = self.edit_selected(selected, |templates, index| {
            let entry = &mut templates[index];
            let changed = &entry.defaults != defaults;
            entry.defaults = defaults.clone();
            Ok((entry.clone(), changed))
        })?;
        Ok(BusinessTemplate {
            workspace: selected.workspace, entry, snapshot: snapshot.ok_or(BusinessTemplateError::ChangedSnapshot)?,
        })
    }

    /// Changes the name, agency and kind while keeping the form link and saved facts.
    pub fn relabel(
        &self, selected: &BusinessTemplate, label: &TemplateLabel,
    ) -> Result<BusinessTemplate, BusinessTemplateError> {
        label.check()?;
        let (entry, snapshot) = self.edit_selected(selected, |templates, index| {
            if templates[index].name == label.name {
                let entry = &mut templates[index];
                let changed = entry.agency != label.agency || entry.kind != label.kind;
                entry.agency = label.agency.clone();
                entry.kind = label.kind;
                return Ok((entry.clone(), changed));
            }
            let destination = templates.binary_search_by(|entry| entry.name.as_str().cmp(label.name.as_str()))
                .err().ok_or(BusinessTemplateError::NameInUse)?;
            let mut entry = templates.remove(index);
            entry.name = label.name.clone();
            entry.agency = label.agency.clone();
            entry.kind = label.kind;
            templates.insert(destination - usize::from(index < destination), entry.clone());
            Ok((entry, true))
        })?;
        Ok(BusinessTemplate {
            workspace: selected.workspace, entry, snapshot: snapshot.ok_or(BusinessTemplateError::ChangedSnapshot)?,
        })
    }

    /// Points the template at a newly reviewed file. Facts for fields the new form lacks are dropped.
    pub fn relink(
        &self, selected: &BusinessTemplate, form: &InspectedForm,
    ) -> Result<BusinessTemplate, BusinessTemplateError> {
        let fields = field_snapshot(&form.fields);
        let _source = form.template.hold_local_binding(&form.binding)
            .map_err(|_| BusinessTemplateError::ChangedForm)?;
        let (entry, snapshot) = self.edit_selected(selected, |templates, index| {
            let entry = &mut templates[index];
            let mut defaults = std::mem::take(&mut entry.defaults);
            defaults.retain(|name, _| fields.iter().any(|field| field.name == *name && !field.narrative));
            let changed = entry.form != form.binding || entry.fields != fields || defaults != selected.entry.defaults;
            entry.form = form.binding.clone();
            entry.fields = fields;
            entry.defaults = defaults;
            Ok((entry.clone(), changed))
        })?;
        Ok(BusinessTemplate {
            workspace: selected.workspace, entry, snapshot: snapshot.ok_or(BusinessTemplateError::ChangedSnapshot)?,
        })
    }

    /// Removes the exact selected template. The form file is never touched.
    pub fn remove(&self, selected: &BusinessTemplate) -> Result<bool, BusinessTemplateError> {
        let (removed, _) = self.update(selected.workspace, |templates, snapshot| {
            let Ok(index) = templates.binary_search_by(|entry| entry.name.as_str().cmp(selected.name())) else {
                return Ok((false, false));
            };
            if templates[index] != selected.entry || snapshot != Some(selected.snapshot) {
                return Err(BusinessTemplateError::ChangedTemplate);
            }
            templates.remove(index);
            Ok((true, true))
        })?;
        Ok(removed)
    }

    fn edit_selected<T>(
        &self, selected: &BusinessTemplate,
        change: impl FnOnce(&mut Vec<Entry>, usize) -> Result<(T, bool), BusinessTemplateError>,
    ) -> Result<(T, Option<SnapshotStamp>), BusinessTemplateError> {
        self.update(selected.workspace, |templates, snapshot| {
            let index = templates.binary_search_by(|entry| entry.name.as_str().cmp(selected.name()))
                .map_err(|_| BusinessTemplateError::ChangedTemplate)?;
            if templates[index] != selected.entry || snapshot != Some(selected.snapshot) {
                return Err(BusinessTemplateError::ChangedTemplate);
            }
            change(templates, index)
        })
    }

    fn update<T>(
        &self, workspace: WorkspaceId,
        edit: impl FnOnce(&mut Vec<Entry>, Option<SnapshotStamp>) -> Result<(T, bool), BusinessTemplateError>,
    ) -> Result<(T, Option<SnapshotStamp>), BusinessTemplateError> {
        let path = self.workspace_path(workspace, "json")?;
        let lock = self.workspace_path(workspace, "lock")?;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _writer = lock_writers(&lock)?;
        let previous = read_stamped_snapshot(&path)?;
        let snapshot = previous.as_ref().map(|(stamp, _)| *stamp);
        let bytes = previous.as_ref().map(|(_, bytes)| bytes.as_slice());
        let mut templates = decode_snapshot(bytes, workspace)?;
        let (result, changed) = edit(&mut templates, snapshot)?;
        let snapshot = if changed {
            Some(self.publish(&path, bytes, workspace, &templates, snapshot)?)
        } else {
            snapshot
        };
        Ok((result, snapshot))
    }

    fn publish(
        &self, path: &Path, previous: Option<&[u8]>, workspace: WorkspaceId, templates: &[Entry],
        expected: Option<SnapshotStamp>,
    ) -> Result<SnapshotStamp, BusinessTemplateError> {
        let data = serde_json::to_vec(&Snapshot { schema: SCHEMA, workspace, templates })
            .map_err(|_| BusinessTemplateError::CorruptSnapshot)?;
        if data.len() > MAX_SNAPSHOT_BYTES {
            return Err(BusinessTemplateError::TooLarge);
        }
        let mut staged = NamedTempFile::new_in(&self.directory)?;
        let file = staged.as_file_mut();
        file.write_all(&data)?;
        file.sync_all()?;
        file.seek(SeekFrom::Start(0))?;
        let staged_bytes = read_bounded(file)?;
        if decode_snapshot(Some(&staged_bytes), workspace)?.as_slice() != templates {
            return Err(BusinessTemplateError::CorruptSnapshot);
        }
        if snapshot_bytes(path)?.as_deref() != previous
            || read_stamped_snapshot(path)?.map(|(stamp, _)| stamp) != expected
        {
            return Err(BusinessTemplateError::ChangedSnapshot);
        }
        // Cooperating writers are serialized by the gate throughout the replacement.
        let stamp = SnapshotStamp::capture(staged.as_file(), &staged_bytes)?;
        let published = match previous {
            Some(_) => staged.persist(path),
            None => staged.persist_noclobber(path),
        };
        published.map_err(|error| BusinessTemplateError::Io(error.error))?;
        Ok(stamp)
    }

    fn workspace_path(&self, workspace: WorkspaceId, extension: &str) -> Result<PathBuf, BusinessTemplateError> {
        let id = workspace.get();
        if id == 0 {
            return Err(BusinessTemplateError::InvalidWorkspace);
        }
        Ok(self.directory.join(format!("business-templates-{id}.{extension}")))
    }
}

fn field_snapshot(fields: &BodyFormFields) -> Vec<TemplateField> {
    fields.field_names().map(|(name, narrative)| TemplateField { name: name.to_owned(), narrative }).collect()
}

fn check_defaults(fields: &[TemplateField], defaults: &BTreeMap<String, String>) -> Result<(), BusinessTemplateError> {
    for (name, value) in defaults {
        let declared = fields.iter().any(|field| field.name == *name && !field.narrative);
        if !declared || value.trim() != value || !valid_form_field_value(value) {
            return Err(BusinessTemplateError::InvalidDefault(name.clone()));
        }
    }
    Ok(())
}

fn single_line(text: &str) -> bool {
    !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_NAME_BYTES && name.trim() == name && single_line(name)
}

fn valid_agency(agency: &str) -> bool {
    agency.trim() == agency && agency.encode_utf16().count() <= MAX_AGENCY_UNITS && single_line(agency)
}

fn decode_snapshot(bytes: Option<&[u8]>, workspace: WorkspaceId) -> Result<Vec<Entry>, BusinessTemplateError> {
    let Some(bytes) = bytes else { return Ok(Vec::new()) };
    let header: SnapshotHeader = serde_json::from_slice(bytes).map_err(|_| BusinessTemplateError::CorruptSnapshot)?;
    if header.schema != SCHEMA {
        return Err(BusinessTemplateError::UnsupportedSchema(header.schema));
    }
    let saved: Snapshot<Vec<Entry>> = serde_json::from_slice(bytes)
        .map_err(|_| BusinessTemplateError::CorruptSnapshot)?;
    if saved.workspace != workspace || saved.templates.len() > MAX_TEMPLATES
        || saved.templates.windows(2).any(|pair| pair[0].name >= pair[1].name)
        || saved.templates.iter().any(|entry| !entry.valid())
    {
        return Err(BusinessTemplateError::CorruptSnapshot);
    }
    Ok(saved.templates)
}

fn lock_writers(path: &Path) -> Result<File, BusinessTemplateError> {
    let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .share_mode(SHARE_READ | SHARE_WRITE).custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS).open(path)?;
    verify_regular(&lock)?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => Err(BusinessTemplateError::Busy),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

fn read_stamped_snapshot(path: &Path) -> Result<Option<(SnapshotStamp, Vec<u8>)>, BusinessTemplateError> {
    let Some(mut file) = open_snapshot(path)? else { return Ok(None) };
    let bytes = read_bounded(&mut file)?;
    Ok(Some((SnapshotStamp::capture(&file, &bytes)?, bytes)))
}

fn snapshot_bytes(path: &Path) -> Result<Option<Vec<u8>>, BusinessTemplateError> {
    open_snapshot(path)?.map(read_bounded).transpose()
}

fn open_snapshot(path: &Path) -> Result<Option<File>, BusinessTemplateError> {
    match OpenOptions::new().read(true).share_mode(SHARE_READ | SHARE_DELETE)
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

fn verify_regular(file: &File) -> Result<(), BusinessTemplateError> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 {
        return Err(BusinessTemplateError::InvalidEntry);
    }
    Ok(())
}

fn read_bounded(file: impl Read) -> Result<Vec<u8>, BusinessTemplateError> {
    let mut data = Vec::new();
    file.take(MAX_SNAPSHOT_BYTES as u64 + 1).read_to_end(&mut data)?;
    if data.len() > MAX_SNAPSHOT_BYTES {
        return Err(BusinessTemplateError::TooLarge);
    }
    Ok(data)
}
