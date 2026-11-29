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

pub(super) fn convert(bytes: &[u8]) -> Result<WorkspaceState, WorkspaceStoreError> {
    let mut next = WorkspaceState::default();
    append(bytes, &mut next)?;
    Ok(next)
}

pub(super) fn append(bytes: &[u8], next: &mut WorkspaceState) -> Result<(), WorkspaceStoreError> {
    use WorkspaceStoreError::{InvalidLegacyProfile, UnsupportedLegacyExportVersion, UnsupportedLegacyVersion};

    {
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
    }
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
    Ok(())
}
