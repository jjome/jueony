use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::Value;

use super::{MessageRole, WorkspaceChange, WorkspaceCommand, WorkspaceState, WorkspaceStoreError};

const EXPORT_FORMAT: &str = "jueony-webview-workspace-export";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyExport {
    format: String,
    export_version: u32,
    state: LegacyProfile,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyProfile {
    version: u32,
    active_workspace_id: Option<String>,
    workspaces: Vec<LegacyWorkspace>,
    chats: Vec<LegacyChat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyWorkspace {
    id: String,
    name: String,
    active_chat_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyChat {
    id: String,
    workspace_id: String,
    title: String,
    messages: Vec<LegacyMessage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyMessage {
    id: String,
    role: MessageRole,
    text: String,
}

/// Export version 2 adds, per workspace, the open document order and active
/// document, and the documents themselves. The previous editor kept open
/// documents as bytes with browser file handles, not paths, so the bytes are
/// the only faithful way to carry them.
const DOCUMENTS_EXPORT_VERSION: u64 = 2;
const MAX_LEGACY_DOCUMENTS: usize = 64;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyExportWithDocuments {
    format: String,
    export_version: u32,
    state: LegacyProfileWithDocuments,
    #[serde(default)]
    documents: Vec<LegacyDocumentRecord>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyProfileWithDocuments {
    version: u32,
    active_workspace_id: Option<String>,
    workspaces: Vec<LegacyWorkspaceWithDocuments>,
    chats: Vec<LegacyChat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyWorkspaceWithDocuments {
    id: String,
    name: String,
    active_chat_id: String,
    #[serde(default)]
    active_document_id: Option<String>,
    #[serde(default)]
    document_order: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LegacyDocumentRecord {
    id: String,
    workspace_id: String,
    name: String,
    format: LegacyDocumentFormat,
    /// Standard base64 of the document bytes.
    bytes: String,
    /// Lowercase hexadecimal SHA-256 of the decoded bytes.
    sha256: String,
    #[serde(default)]
    dirty: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum LegacyDocumentFormat {
    Hwp,
    Hwpx,
}

/// One document a previous-editor workspace had open, in tab order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyTabDocument {
    pub name: String,
    pub format: crate::DocumentFormat,
    pub bytes: Vec<u8>,
    pub dirty: bool,
}

/// The documents an imported workspace had open, and the active one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LegacyWorkspaceDocuments {
    pub workspace: super::WorkspaceId,
    pub documents: Vec<LegacyTabDocument>,
    pub active: Option<usize>,
}

pub(super) fn convert(bytes: &[u8]) -> Result<WorkspaceState, WorkspaceStoreError> {
    let mut next = WorkspaceState::default();
    append(bytes, &mut next)?;
    Ok(next)
}

pub(super) fn append(bytes: &[u8], next: &mut WorkspaceState) -> Result<(), WorkspaceStoreError> {
    append_with_documents(bytes, next).map(|_| ())
}

/// Adds the workspaces and chats of an export and returns, for export
/// version 2, the documents each imported workspace had open.
pub(super) fn append_with_documents(
    bytes: &[u8], next: &mut WorkspaceState,
) -> Result<Vec<LegacyWorkspaceDocuments>, WorkspaceStoreError> {
    use WorkspaceStoreError::{InvalidLegacyProfile, UnsupportedLegacyVersion};

    let version = serde_json::from_slice::<Value>(bytes).ok()
        .and_then(|json| json.get("exportVersion").and_then(Value::as_u64));
    if version == Some(DOCUMENTS_EXPORT_VERSION) {
        check_record_shapes(bytes)?;
        let export: LegacyExportWithDocuments = serde_json::from_slice(bytes).map_err(|_| InvalidLegacyProfile)?;
        if export.format != EXPORT_FORMAT || u64::from(export.export_version) != DOCUMENTS_EXPORT_VERSION {
            return Err(InvalidLegacyProfile);
        }
        if export.state.version != 1 {
            return Err(UnsupportedLegacyVersion(export.state.version));
        }
        let state = export.state;
        let tabs: Vec<_> = state.workspaces.iter()
            .map(|workspace| (workspace.active_document_id.clone(), workspace.document_order.clone())).collect();
        let profile = LegacyProfile {
            version: state.version,
            active_workspace_id: state.active_workspace_id,
            workspaces: state.workspaces.into_iter().map(|workspace| LegacyWorkspace {
                id: workspace.id, name: workspace.name, active_chat_id: workspace.active_chat_id,
            }).collect(),
            chats: state.chats,
        };
        let created = append_checked_profile(&profile, next)?;
        return legacy_documents(&profile, &tabs, &created, export.documents);
    }
    append_v1(bytes, next)?;
    Ok(Vec::new())
}

fn check_record_shapes(bytes: &[u8]) -> Result<(), WorkspaceStoreError> {
    use WorkspaceStoreError::InvalidLegacyProfile;
    let json: Value = serde_json::from_slice(bytes).map_err(|_| InvalidLegacyProfile)?;
    let state = json.get("state").ok_or(InvalidLegacyProfile)?;
    let workspaces = state.get("workspaces").and_then(Value::as_array).ok_or(InvalidLegacyProfile)?;
    let chats = state.get("chats").and_then(Value::as_array).ok_or(InvalidLegacyProfile)?;
    let chats_are_objects = chats.iter().all(|chat| {
        chat.get("messages").and_then(Value::as_array)
            .is_some_and(|messages| messages.iter().all(Value::is_object))
    });
    if !workspaces.iter().all(Value::is_object) || !chats_are_objects {
        return Err(InvalidLegacyProfile);
    }
    Ok(())
}

fn legacy_documents(
    profile: &LegacyProfile, tabs: &[(Option<String>, Vec<String>)],
    created: &HashMap<String, super::WorkspaceId>, records: Vec<LegacyDocumentRecord>,
) -> Result<Vec<LegacyWorkspaceDocuments>, WorkspaceStoreError> {
    use WorkspaceStoreError::InvalidLegacyProfile;

    if records.len() > MAX_LEGACY_DOCUMENTS {
        return Err(InvalidLegacyProfile);
    }
    let mut ids = HashSet::new();
    for record in &records {
        if record.id.trim().is_empty() || !ids.insert(record.id.as_str()) || record.name.trim().is_empty()
            || !created.contains_key(&record.workspace_id)
        {
            return Err(InvalidLegacyProfile);
        }
    }
    let mut imported = Vec::new();
    for (workspace, (active_document, order)) in profile.workspaces.iter().zip(tabs) {
        let owned: Vec<&LegacyDocumentRecord> = records.iter()
            .filter(|record| record.workspace_id == workspace.id).collect();
        let mut ordered: Vec<&LegacyDocumentRecord> = Vec::new();
        for id in order {
            let record = owned.iter().copied().find(|record| record.id == *id).ok_or(InvalidLegacyProfile)?;
            if ordered.iter().any(|seen| seen.id == record.id) {
                return Err(InvalidLegacyProfile);
            }
            ordered.push(record);
        }
        for record in owned.iter().copied() {
            if !ordered.iter().any(|seen| seen.id == record.id) {
                ordered.push(record);
            }
        }
        let active = match active_document {
            Some(id) => Some(ordered.iter().position(|record| record.id == *id).ok_or(InvalidLegacyProfile)?),
            None => None,
        };
        if ordered.is_empty() {
            continue;
        }
        let documents = ordered.into_iter().map(|record| {
            let bytes = decode_base64(&record.bytes).ok_or(InvalidLegacyProfile)?;
            let format = match record.format {
                LegacyDocumentFormat::Hwp => crate::DocumentFormat::Hwp,
                LegacyDocumentFormat::Hwpx => crate::DocumentFormat::Hwpx,
            };
            if lowercase_sha256(&bytes) != record.sha256 || !has_format_signature(&bytes, format) {
                return Err(InvalidLegacyProfile);
            }
            Ok(LegacyTabDocument { name: record.name.clone(), format, bytes, dirty: record.dirty })
        }).collect::<Result<Vec<_>, _>>()?;
        let workspace = *created.get(&workspace.id).ok_or(InvalidLegacyProfile)?;
        imported.push(LegacyWorkspaceDocuments { workspace, documents, active });
    }
    Ok(imported)
}

fn lowercase_sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// HWP is an OLE compound file and HWPX a ZIP package.
fn has_format_signature(bytes: &[u8], format: crate::DocumentFormat) -> bool {
    match format {
        crate::DocumentFormat::Hwp => bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        crate::DocumentFormat::Hwpx => bytes.starts_with(b"PK\x03\x04"),
    }
}

/// Standard base64 with padding, as JavaScript `btoa` writes it.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| -> Option<u32> {
        let value: u8 = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        Some(u32::from(value))
    };
    let input = text.as_bytes();
    if input.is_empty() || input.len() % 4 != 0 {
        return None;
    }
    let quads = input.len() / 4;
    let mut output = Vec::with_capacity(quads * 3);
    for (index, chunk) in input.chunks(4).enumerate() {
        let padding = chunk.iter().rev().take_while(|&&byte| byte == b'=').count();
        if padding > 2 || (padding > 0 && index + 1 != quads) {
            return None;
        }
        let mut quad = 0u32;
        for (position, &byte) in chunk.iter().enumerate() {
            let value = if position >= 4 - padding { 0 } else { digit(byte)? };
            quad = (quad << 6) | value;
        }
        let decoded = [(quad >> 16) as u8, (quad >> 8) as u8, quad as u8];
        output.extend_from_slice(&decoded[..3 - padding]);
    }
    Some(output)
}

fn append_v1(bytes: &[u8], next: &mut WorkspaceState) -> Result<(), WorkspaceStoreError> {
    use WorkspaceStoreError::{InvalidLegacyProfile, UnsupportedLegacyExportVersion, UnsupportedLegacyVersion};

    check_record_shapes(bytes)?;
    // Deserialize the original bytes so duplicate object keys are rejected.
    let export: LegacyExport = serde_json::from_slice(bytes).map_err(|_| InvalidLegacyProfile)?;
    if export.format != EXPORT_FORMAT {
        return Err(InvalidLegacyProfile);
    }
    if export.export_version != 1 {
        return Err(UnsupportedLegacyExportVersion(export.export_version));
    }
    let source = export.state;
    if source.version != 1 {
        return Err(UnsupportedLegacyVersion(source.version));
    }
    append_checked_profile(&source, next).map(|_| ())
}

/// Creates the workspaces and chats of a checked profile and returns the
/// native workspace created for each previous workspace ID.
fn append_checked_profile(
    source: &LegacyProfile, next: &mut WorkspaceState,
) -> Result<HashMap<String, super::WorkspaceId>, WorkspaceStoreError> {
    use WorkspaceStoreError::InvalidLegacyProfile;

    let mut chats_by_workspace = HashMap::<&str, Vec<&LegacyChat>>::new();
    let mut chat_ids = HashSet::new();
    for chat in &source.chats {
        if chat.id.trim().is_empty() || !chat_ids.insert(chat.id.as_str()) {
            return Err(InvalidLegacyProfile);
        }
        chats_by_workspace.entry(chat.workspace_id.as_str()).or_default().push(chat);
    }

    let current_workspace = next.active_workspace();
    let mut workspaces = HashMap::new();
    for workspace in &source.workspaces {
        if workspace.id.trim().is_empty() || workspace.name.trim().is_empty() || workspaces.contains_key(workspace.id.as_str()) {
            return Err(InvalidLegacyProfile);
        }
        let chats = chats_by_workspace.remove(workspace.id.as_str()).ok_or(InvalidLegacyProfile)?;
        let WorkspaceChange::WorkspaceCreated(id) = next.apply(WorkspaceCommand::CreateWorkspace { name: &workspace.name })
            .map_err(WorkspaceStoreError::Command)? else { return Err(InvalidLegacyProfile) };
        workspaces.insert(workspace.id.as_str(), id);
        let first_thread = next.workspace(id).ok_or(InvalidLegacyProfile)?.active_thread();
        let mut active_thread = None;
        for (index, chat) in chats.into_iter().enumerate() {
            if chat.title.trim().is_empty() {
                return Err(InvalidLegacyProfile);
            }
            let thread = if index == 0 {
                next.apply(WorkspaceCommand::RenameThread { workspace: id, thread: first_thread, title: &chat.title })
                    .map_err(WorkspaceStoreError::Command)?;
                first_thread
            } else {
                let WorkspaceChange::ThreadCreated(thread) = next.apply(WorkspaceCommand::CreateThread {
                    workspace: id, title: &chat.title,
                }).map_err(WorkspaceStoreError::Command)? else { return Err(InvalidLegacyProfile) };
                thread
            };
            if chat.id == workspace.active_chat_id {
                active_thread = Some(thread);
            }
            let mut message_ids = HashSet::new();
            for message in &chat.messages {
                if message.id.trim().is_empty() || !message_ids.insert(message.id.as_str()) {
                    return Err(InvalidLegacyProfile);
                }
                next.apply(WorkspaceCommand::AppendMessage {
                    workspace: id, thread, role: message.role, text: &message.text,
                }).map_err(WorkspaceStoreError::Command)?;
            }
        }
        next.apply(WorkspaceCommand::SwitchThread {
            workspace: id, thread: active_thread.ok_or(InvalidLegacyProfile)?,
        }).map_err(WorkspaceStoreError::Command)?;
    }
    if !chats_by_workspace.is_empty() {
        return Err(InvalidLegacyProfile);
    }
    match source.active_workspace_id.as_deref() {
        Some(active) => {
            let workspace = *workspaces.get(active).ok_or(InvalidLegacyProfile)?;
            next.apply(WorkspaceCommand::SwitchWorkspace { workspace: current_workspace.unwrap_or(workspace) })
                .map_err(WorkspaceStoreError::Command)?;
        }
        None if workspaces.is_empty() => {},
        None => return Err(InvalidLegacyProfile),
    }
    Ok(workspaces.into_iter().map(|(legacy, id)| (legacy.to_owned(), id)).collect())
}
