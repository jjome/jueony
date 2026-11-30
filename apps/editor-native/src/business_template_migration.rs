//! Moving forms that macro definitions link into the business template list.
//!
//! A repeat-work macro definition can remember one registered form file. Business templates keep
//! their own list. This module previews which definition forms can become templates, then either
//! merges them (the definitions keep their links and their file is not written) or moves them (the
//! links are released after a byte copy of the previous definition file is kept beside the templates).

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::store::{
    BusinessTemplate, BusinessTemplateError, BusinessTemplateKind, BusinessTemplateStore, InspectedForm, TemplateLabel,
};
use crate::macro_store::{MacroDefinition, MacroStore};
use crate::workspaces::{CheckedDirectory, WorkspaceId};

const MAX_BACKUPS: u32 = 999;

/// What happens to one definition's linked form.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MacroFormOutcome {
    /// The form has `{{항목}}` fields and can be listed under the definition's name.
    Ready { fields: usize },
    /// A template with this name already links the same file.
    AlreadyListed,
    /// A template with this name links another file.
    NameInUse,
    /// The definition name cannot name a template.
    InvalidName,
    /// The form has no supported `{{항목}}` layout. It stays a definition form only.
    NoFields(String),
    /// The file was replaced or edited after the definition linked it.
    ChangedForm,
    MissingForm,
    UnreadableForm,
}

impl MacroFormOutcome {
    pub fn label(&self) -> String {
        match self {
            Self::Ready { fields } => format!("가져올 수 있음 · 입력 항목 {fields}개"),
            Self::AlreadyListed => "이미 같은 양식으로 등록됨".to_owned(),
            Self::NameInUse => "같은 이름의 다른 업무 템플릿이 있음".to_owned(),
            Self::InvalidName => "업무 템플릿 이름으로 쓸 수 없음".to_owned(),
            Self::NoFields(reason) => format!("정의의 등록 양식으로만 사용 · {reason}"),
            Self::ChangedForm => "연결한 뒤 양식 파일이 바뀜".to_owned(),
            Self::MissingForm => "양식 파일을 찾을 수 없음".to_owned(),
            Self::UnreadableForm => "양식 파일을 읽을 수 없음".to_owned(),
        }
    }
}

/// One definition that links a form, as the preview found it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacroFormRow {
    pub name: String,
    pub path: PathBuf,
    pub outcome: MacroFormOutcome,
}

/// A reviewed import plan bound to the exact macro definition list it was made from.
pub struct MacroFormImport {
    workspace: WorkspaceId,
    definitions: Vec<MacroDefinition>,
    rows: Vec<MacroFormRow>,
    ready: Vec<(String, InspectedForm)>,
}

/// The result of moving forms out of macro definitions.
pub struct MacroFormMove {
    pub imported: Vec<BusinessTemplate>,
    /// The byte copy of the definition file taken before any link was released.
    pub backup: Option<PathBuf>,
    /// Definitions whose links were released.
    pub detached: Vec<String>,
    /// Definitions that changed meanwhile and keep their links.
    pub kept: Vec<String>,
}

impl MacroFormImport {
    /// Reads every linked form once. Nothing is written.
    pub fn preview(
        templates: &BusinessTemplateStore, macros: &MacroStore, workspace: WorkspaceId,
    ) -> Result<Self, BusinessTemplateError> {
        let definitions = macros.list(workspace).map_err(BusinessTemplateError::MacroDefinitions)?;
        let listed = templates.list(workspace)?;
        let mut rows = Vec::new();
        let mut ready = Vec::new();
        for definition in &definitions {
            let Some(link) = definition.local_template() else { continue };
            let name = definition.name().to_owned();
            let path = link.path().to_owned();
            let outcome = if let Some(existing) = listed.iter().find(|template| template.name() == name) {
                if existing.form() == link { MacroFormOutcome::AlreadyListed } else { MacroFormOutcome::NameInUse }
            } else if imported_label(&name).check().is_err() {
                MacroFormOutcome::InvalidName
            } else {
                match InspectedForm::open(path.clone()) {
                    Ok(form) if form.link() == link => {
                        let fields = form.fields().len();
                        ready.push((name.clone(), form));
                        MacroFormOutcome::Ready { fields }
                    }
                    Ok(_) | Err(BusinessTemplateError::ChangedForm) => MacroFormOutcome::ChangedForm,
                    Err(BusinessTemplateError::MissingForm) => MacroFormOutcome::MissingForm,
                    Err(BusinessTemplateError::UnreadableForm) => MacroFormOutcome::UnreadableForm,
                    Err(BusinessTemplateError::Form(reason)) => MacroFormOutcome::NoFields(reason),
                    Err(error) => return Err(error),
                }
            };
            rows.push(MacroFormRow { name, path, outcome });
        }
        Ok(Self { workspace, definitions, rows, ready })
    }

    pub fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    /// Every definition that links a form, in definition name order.
    pub fn rows(&self) -> &[MacroFormRow] {
        &self.rows
    }

    /// How many forms the import would add.
    pub fn ready(&self) -> usize {
        self.ready.len()
    }

    fn check_current(&self, macros: &MacroStore) -> Result<(), BusinessTemplateError> {
        let current = macros.list(self.workspace).map_err(BusinessTemplateError::MacroDefinitions)?;
        if current == self.definitions { Ok(()) } else { Err(BusinessTemplateError::ChangedMacroDefinitions) }
    }
}

fn imported_label(name: &str) -> TemplateLabel {
    TemplateLabel { name: name.to_owned(), agency: String::new(), kind: BusinessTemplateKind::Other }
}

impl BusinessTemplateStore {
    /// Adds every ready form under its definition name. The macro definition file is not written.
    pub fn merge_macro_forms(
        &self, macros: &MacroStore, approved: &MacroFormImport,
    ) -> Result<Vec<BusinessTemplate>, BusinessTemplateError> {
        approved.check_current(macros)?;
        let items: Vec<_> = approved.ready.iter().map(|(name, form)| (imported_label(name), form)).collect();
        self.register_all(approved.workspace, &items)
    }

    /// Adds the ready forms, then releases those definitions' links. `macro_directory` is the folder
    /// the macro store was opened on. A byte copy of the definition file is written first and kept.
    pub fn move_macro_forms(
        &self, macros: &MacroStore, macro_directory: &Path, approved: &MacroFormImport,
    ) -> Result<MacroFormMove, BusinessTemplateError> {
        approved.check_current(macros)?;
        if approved.ready.is_empty() {
            return Ok(MacroFormMove { imported: Vec::new(), backup: None, detached: Vec::new(), kept: Vec::new() });
        }
        let source = macro_directory.join(format!("macro-definitions-{}.json", approved.workspace.get()));
        let bytes = fs::read(&source)?;
        // The list is read again after the copy, so the copy holds the reviewed definitions.
        approved.check_current(macros)?;
        let backup = self.keep_definition_copy(approved.workspace, &bytes)?;
        let imported = self.merge_macro_forms(macros, approved)?;
        let mut detached = Vec::new();
        let mut kept = Vec::new();
        for (name, form) in &approved.ready {
            let current = macros.list(approved.workspace).ok()
                .and_then(|definitions| definitions.into_iter().find(|definition| definition.name() == name))
                .filter(|definition| definition.local_template() == Some(form.link()));
            match current.map(|definition| macros.set_local_template(approved.workspace, &definition, None)) {
                Some(Ok(_)) => detached.push(name.clone()),
                _ => kept.push(name.clone()),
            }
        }
        Ok(MacroFormMove { imported, backup: Some(backup), detached, kept })
    }

    fn keep_definition_copy(&self, workspace: WorkspaceId, bytes: &[u8]) -> Result<PathBuf, BusinessTemplateError> {
        let _directory = CheckedDirectory::open_for_store(self.directory())?;
        for number in 1..=MAX_BACKUPS {
            let path = self.directory()
                .join(format!("business-templates-{}.macro-definitions-backup-{number}.json", workspace.get()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    file.write_all(bytes)?;
                    file.sync_all()?;
                    return Ok(path);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(BusinessTemplateError::TooLarge)
    }
}
