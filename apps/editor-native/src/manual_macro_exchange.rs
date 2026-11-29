use super::*;
use super::final_two_line::{exchange_path, open_exchange_source, publish_exchange};
use crate::workspaces::LinkedFileIdentity;
use sha2::{Digest, Sha256};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    kind: Kind,
    schema: u32,
    workspace: WorkspaceId,
    name: String,
    recipe: DocumentMacro,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    ManualRecording,
}

pub struct ManualImport {
    identity: LinkedFileIdentity,
    digest: [u8; 32],
    exchange: Exchange,
    label: &'static str,
}

impl ManualImport {
    pub fn name(&self) -> &str { &self.exchange.name }
    pub fn label(&self) -> &'static str { self.label }
}

impl MacroStore {
    pub fn export_manual_recording(
        &self, workspace: WorkspaceId, name: &str, reviewed: &DocumentMacro, target: &Path,
    ) -> Result<(), MacroStoreError> {
        exchange_path(target)?;
        if reviewed.manual_exchange_label().is_none() {
            return Err(MacroStoreError::InvalidRecording);
        }
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _writer = lock_writers(&self.workspace_path(workspace, "recordings.lock")?)?;
        if self.load_recording(workspace, name)?.as_ref() != Some(reviewed) {
            return Err(MacroStoreError::ChangedSnapshot);
        }
        let exchange = Exchange {
            kind: Kind::ManualRecording, schema: SCHEMA, workspace,
            name: name.to_owned(), recipe: reviewed.clone(),
        };
        let bytes = serde_json::to_vec(&exchange).map_err(|_| MacroStoreError::CorruptSnapshot)?;
        publish_exchange(target, &bytes)
    }

    pub fn preview_manual_import(source: &Path, workspace: WorkspaceId) -> Result<ManualImport, MacroStoreError> {
        read_import(&open_exchange_source(source, SHARE_READ | SHARE_DELETE)?, workspace)
    }

    pub fn import_manual_recording(
        &self, source: &Path, workspace: WorkspaceId, approved: &ManualImport,
    ) -> Result<(), MacroStoreError> {
        let (_source, current) = hold_approved_import(source, workspace, approved)?;
        let name = &current.exchange.name;
        let _directory = CheckedDirectory::open_for_store(&self.directory)?;
        let _definitions = lock_writers(&self.workspace_path(workspace, "lock")?)?;
        if !self.list(workspace)?.iter().any(|definition| definition.name() == name) {
            return Err(MacroStoreError::InvalidEntry);
        }
        self.insert_recording(workspace, name, &current.exchange.recipe)
    }

    /// Add the approved JSON only to the exact definition selected before confirmation.
    pub fn import_manual_recording_for_reviewed_definition(
        &self, source: &Path, workspace: WorkspaceId, approved: &ManualImport, definition: &MacroDefinition,
    ) -> Result<(), MacroStoreError> {
        if definition.workspace() != workspace {
            return Err(MacroStoreError::WrongWorkspace);
        }
        let (_source, current) = hold_approved_import(source, workspace, approved)?;
        if definition.name() != current.name() {
            return Err(MacroStoreError::ChangedDefinition);
        }
        self.insert_recording_for_reviewed_definition(definition, &current.exchange.recipe)
    }
}

fn hold_approved_import(
    source: &Path, workspace: WorkspaceId, approved: &ManualImport,
) -> Result<(File, ManualImport), MacroStoreError> {
    if approved.exchange.workspace != workspace {
        return Err(MacroStoreError::WrongWorkspace);
    }
    let file = open_exchange_source(source, SHARE_READ)?;
    let current = read_import(&file, workspace)?;
    if current.identity != approved.identity || current.digest != approved.digest {
        return Err(MacroStoreError::ChangedSnapshot);
    }
    Ok((file, current))
}

fn read_import(file: &File, workspace: WorkspaceId) -> Result<ManualImport, MacroStoreError> {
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
    if !valid_name(&exchange.name) {
        return Err(MacroStoreError::InvalidName);
    }
    let label = exchange.recipe.manual_exchange_label().ok_or(MacroStoreError::InvalidRecording)?;
    Ok(ManualImport { identity, digest: Sha256::digest(bytes).into(), exchange, label })
}
