use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use super::{MessageRole, WorkspaceChange, WorkspaceCommand, WorkspaceState, WorkspaceStoreError};

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyProfile {
    active_workspace_id: Option<String>,
    workspaces: Vec<LegacyWorkspace>,
    chats: Vec<LegacyChat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyWorkspace {
    id: String,
    name: String,
    active_chat_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyChat {
    id: String,
    workspace_id: String,
    title: String,
    messages: Vec<LegacyMessage>,
}

#[derive(Deserialize)]
struct LegacyMessage {
    id: String,
    role: MessageRole,
    text: String,
}

pub(super) fn convert(bytes: &[u8]) -> Result<WorkspaceState, WorkspaceStoreError> {
    use WorkspaceStoreError::{InvalidLegacyProfile, UnsupportedLegacyVersion};

    let header: Header = serde_json::from_slice(bytes).map_err(|_| InvalidLegacyProfile)?;
    if header.version != 1 {
        return Err(UnsupportedLegacyVersion(header.version));
    }
    let source: LegacyProfile = serde_json::from_slice(bytes).map_err(|_| InvalidLegacyProfile)?;
    let mut chats_by_workspace = HashMap::<&str, Vec<&LegacyChat>>::new();
    let mut chat_ids = HashSet::new();
    for chat in &source.chats {
        if chat.id.trim().is_empty() || !chat_ids.insert(chat.id.as_str()) {
            return Err(InvalidLegacyProfile);
        }
        chats_by_workspace.entry(chat.workspace_id.as_str()).or_default().push(chat);
    }

    let mut next = WorkspaceState::default();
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
            next.apply(WorkspaceCommand::SwitchWorkspace { workspace }).map_err(WorkspaceStoreError::Command)?;
        }
        None if workspaces.is_empty() => {},
        None => return Err(InvalidLegacyProfile),
    }
    Ok(next)
}
