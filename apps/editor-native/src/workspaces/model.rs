use super::activity_record::{ActivityRecord, MAX_ACTIVITY_PER_THREAD};
use super::activity_record::{AgentRunActivity, MAX_AGENT_RUNS_PER_THREAD};
use super::work_root::WorkspaceRoot;
use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model_runtime::{ChatModelSettings, ModelSelection};

use super::linked_folders::{FolderId, LinkedFolder};
use super::{LinkedFileId, LinkedFileIdentity, LinkedReferenceFile};

const MAX_LINKED_FILES: usize = 64;

const MAX_WORKSPACES: usize = 128;
const MAX_THREADS_PER_WORKSPACE: usize = 128;
const MAX_MESSAGES_PER_THREAD: usize = 1024;
const MAX_FOLDERS_PER_WORKSPACE: usize = 128;
const MAX_LABEL_BYTES: usize = 512;
const MAX_MESSAGE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct WorkspaceId(u64);

impl WorkspaceId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ThreadId(u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChatMessage {
    role: MessageRole,
    text: String,
}

impl ChatMessage {
    pub fn role(&self) -> MessageRole {
        self.role
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ChatThread {
    id: ThreadId,
    title: String,
    messages: Vec<ChatMessage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    activity: Vec<ActivityRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model_settings: Option<ChatModelSettings>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    agent_runs: Vec<AgentRunActivity>,
}

impl ChatThread {
    pub fn activity(&self) -> &[ActivityRecord] { &self.activity }

    /// N031 agent runs the user chose to record in this chat, oldest first.
    pub fn agent_runs(&self) -> &[AgentRunActivity] { &self.agent_runs }

    pub fn id(&self) -> ThreadId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn messages(&self) -> &[ChatMessage] {
        &self.messages
    }

    pub fn model_settings(&self) -> Option<&ChatModelSettings> {
        self.model_settings.as_ref()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    id: WorkspaceId,
    name: String,
    active_thread: ThreadId,
    threads: Vec<ChatThread>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    linked_folders: Vec<LinkedFolder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    linked_reference_files: Vec<LinkedReferenceFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    work_root: Option<WorkspaceRoot>,
}

impl Workspace {
    pub fn linked_reference_files(&self) -> &[LinkedReferenceFile] {
        &self.linked_reference_files
    }

    pub fn id(&self) -> WorkspaceId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn active_thread(&self) -> ThreadId {
        self.active_thread
    }

    pub fn threads(&self) -> &[ChatThread] {
        &self.threads
    }

    pub fn work_root(&self) -> Option<&WorkspaceRoot> {
        self.work_root.as_ref()
    }

    pub fn linked_folders(&self) -> &[LinkedFolder] {
        &self.linked_folders
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceState {
    revision: u64,
    next_id: u64,
    active_workspace: Option<WorkspaceId>,
    workspaces: Vec<Workspace>,
    #[serde(default, deserialize_with = "present_split", skip_serializing_if = "Option::is_none")]
    workspace_dialog_split: Option<serde_json::Value>,
}

fn present_split<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(deserializer).map(Some)
}

impl Default for WorkspaceState {
    fn default() -> Self {
        Self { revision: 0, next_id: 1, active_workspace: None, workspaces: Vec::new(), workspace_dialog_split: None }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum WorkspaceCommand<'a> {
    CreateWorkspace { name: &'a str },
    RenameWorkspace { workspace: WorkspaceId, name: &'a str },
    SwitchWorkspace { workspace: WorkspaceId },
    CreateThread { workspace: WorkspaceId, title: &'a str },
    RenameThread { workspace: WorkspaceId, thread: ThreadId, title: &'a str },
    SwitchThread { workspace: WorkspaceId, thread: ThreadId },
    AppendMessage { workspace: WorkspaceId, thread: ThreadId, role: MessageRole, text: &'a str },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceChange {
    WorkspaceCreated(WorkspaceId),
    ThreadCreated(ThreadId),
    Updated,
    Unchanged,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceError {
    InvalidLabel,
    InvalidMessage,
    InvalidActivity,
    ActivityConflict,
    InactiveChat,
    UnknownWorkspace,
    ThreadNotInWorkspace,
    FolderNotInWorkspace,
    DuplicateFolder,
    ReferenceFileNotInWorkspace,
    DuplicateReferenceFile,
    InactiveReferenceWorkspace,
    OverlappingWorkRoot,
    LimitReached,
    IdExhausted,
    RevisionExhausted,
}

impl WorkspaceState {
    pub(super) fn workspace_dialog_split(&self) -> Result<Option<u16>, ()> {
        self.workspace_dialog_split.as_ref().map(|value| {
            value.as_u64().filter(|share| *share <= 1000).map(|share| share as u16).ok_or(())
        }).transpose()
    }

    pub(super) fn set_workspace_dialog_split(&mut self, share: u16) {
        self.workspace_dialog_split = Some(serde_json::Value::from(share));
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn active_workspace(&self) -> Option<WorkspaceId> {
        self.active_workspace
    }

    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    pub fn workspace(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.iter().find(|item| item.id == id)
    }

    pub fn thread(&self, workspace: WorkspaceId, thread: ThreadId) -> Option<&ChatThread> {
        self.workspace(workspace)?.threads.iter().find(|item| item.id == thread)
    }

    pub fn linked_folder(&self, workspace: WorkspaceId, folder: FolderId) -> Option<&LinkedFolder> {
        self.workspace(workspace)?.linked_folders.iter().find(|item| item.id() == folder)
    }

    pub(super) fn apply(&mut self, command: WorkspaceCommand<'_>) -> Result<WorkspaceChange, WorkspaceError> {
        match command {
            WorkspaceCommand::CreateWorkspace { name } => self.create_workspace(name),
            WorkspaceCommand::RenameWorkspace { workspace, name } => {
                let name = checked_name(name.trim())?;
                let workspace = self.workspace_mut(workspace)?;
                Ok(set_if_changed(&mut workspace.name, name.to_owned()))
            }
            WorkspaceCommand::SwitchWorkspace { workspace } => {
                self.workspace(workspace).ok_or(WorkspaceError::UnknownWorkspace)?;
                Ok(set_if_changed(&mut self.active_workspace, Some(workspace)))
            }
            WorkspaceCommand::CreateThread { workspace, title } => self.create_thread(workspace, title),
            WorkspaceCommand::RenameThread { workspace, thread, title } => {
                let title = checked_name(title.trim())?;
                let thread = find_thread(self.workspace_mut(workspace)?, thread)?;
                Ok(set_if_changed(&mut thread.title, title.to_owned()))
            }
            WorkspaceCommand::SwitchThread { workspace, thread } => {
                let workspace = self.workspace_mut(workspace)?;
                find_thread(workspace, thread)?;
                Ok(set_if_changed(&mut workspace.active_thread, thread))
            }
            WorkspaceCommand::AppendMessage { workspace, thread, role, text } => {
                if !valid_message(text) {
                    return Err(WorkspaceError::InvalidMessage);
                }
                let thread = find_thread(self.workspace_mut(workspace)?, thread)?;
                if thread.messages.len() >= MAX_MESSAGES_PER_THREAD {
                    return Err(WorkspaceError::LimitReached);
                }
                thread.messages.push(ChatMessage { role, text: text.to_owned() });
                Ok(WorkspaceChange::Updated)
            }
        }
    }

    pub(super) fn has_activity(&self) -> bool {
        self.workspaces.iter().any(|workspace| workspace.threads.iter().any(|thread| !thread.activity.is_empty()))
    }

    pub(super) fn has_agent_runs(&self) -> bool {
        self.workspaces.iter().any(|workspace| workspace.threads.iter().any(|thread| !thread.agent_runs.is_empty()))
    }

    pub(super) fn append_agent_run(
        &mut self, workspace: WorkspaceId, thread: ThreadId, entry: AgentRunActivity,
    ) -> Result<WorkspaceChange, WorkspaceError> {
        if !entry.is_valid() {
            return Err(WorkspaceError::InvalidActivity);
        }
        if self.active_workspace != Some(workspace) {
            return Err(WorkspaceError::InactiveChat);
        }
        let workspace = self.workspace_mut(workspace)?;
        if workspace.active_thread != thread {
            return Err(WorkspaceError::InactiveChat);
        }
        let thread = find_thread(workspace, thread)?;
        if let Some(previous) = thread.agent_runs.iter().find(|stored| stored.run == entry.run) {
            return if previous == &entry { Ok(WorkspaceChange::Unchanged) } else { Err(WorkspaceError::ActivityConflict) };
        }
        if thread.agent_runs.len() >= MAX_AGENT_RUNS_PER_THREAD {
            return Err(WorkspaceError::LimitReached);
        }
        thread.agent_runs.push(entry);
        Ok(WorkspaceChange::Updated)
    }

    pub(super) fn append_activity(
        &mut self, workspace: WorkspaceId, thread: ThreadId, record: ActivityRecord,
    ) -> Result<WorkspaceChange, WorkspaceError> {
        if self.active_workspace != Some(workspace) {
            return Err(WorkspaceError::InactiveChat);
        }
        let workspace = self.workspace_mut(workspace)?;
        if workspace.active_thread != thread {
            return Err(WorkspaceError::InactiveChat);
        }
        let thread = find_thread(workspace, thread)?;
        if let Some(previous) = thread.activity.iter().find(|entry| entry.run == record.run) {
            return if previous == &record { Ok(WorkspaceChange::Unchanged) } else { Err(WorkspaceError::ActivityConflict) };
        }
        if thread.activity.len() >= MAX_ACTIVITY_PER_THREAD {
            return Err(WorkspaceError::LimitReached);
        }
        thread.activity.push(record);
        Ok(WorkspaceChange::Updated)
    }

    pub(super) fn append_exchange(
        &mut self,
        workspace: WorkspaceId,
        thread: ThreadId,
        user: &str,
        assistant: &str,
    ) -> Result<WorkspaceChange, WorkspaceError> {
        if self.active_workspace != Some(workspace) {
            return Err(WorkspaceError::InactiveChat);
        }
        let workspace = self.workspace_mut(workspace)?;
        if workspace.active_thread != thread {
            return Err(WorkspaceError::InactiveChat);
        }
        if !valid_message(user) || !valid_message(assistant) {
            return Err(WorkspaceError::InvalidMessage);
        }
        let thread = find_thread(workspace, thread)?;
        if thread.messages.len() > MAX_MESSAGES_PER_THREAD - 2 {
            return Err(WorkspaceError::LimitReached);
        }
        thread.messages.extend([
            ChatMessage { role: MessageRole::User, text: user.to_owned() },
            ChatMessage { role: MessageRole::Assistant, text: assistant.to_owned() },
        ]);
        Ok(WorkspaceChange::Updated)
    }

    pub(super) fn set_chat_model(
        &mut self, workspace: WorkspaceId, thread: ThreadId, selection: Option<ModelSelection>,
    ) -> Result<WorkspaceChange, WorkspaceError> {
        let chat = find_thread(self.workspace_mut(workspace)?, thread)?;
        let settings = selection.map(|selection| ChatModelSettings::new(workspace, thread, selection));
        Ok(set_if_changed(&mut chat.model_settings, settings))
    }

    pub(super) fn set_work_root(
        &mut self, workspace: WorkspaceId, root: Option<WorkspaceRoot>,
    ) -> Result<WorkspaceChange, WorkspaceError> {
        if root.as_ref().is_some_and(|root| self.workspaces.iter()
            .any(|other| other.id != workspace && other.work_root().is_some_and(|existing| existing.overlaps(root))))
        {
            return Err(WorkspaceError::OverlappingWorkRoot);
        }
        Ok(set_if_changed(&mut self.workspace_mut(workspace)?.work_root, root))
    }

    pub(super) fn attach_folder(&mut self, workspace: WorkspaceId, directory: PathBuf) -> Result<FolderId, WorkspaceError> {
        let roots = &self.workspace(workspace).ok_or(WorkspaceError::UnknownWorkspace)?.linked_folders;
        if roots.iter().any(|root| root.directory() == directory) {
            return Err(WorkspaceError::DuplicateFolder);
        }
        if roots.len() >= MAX_FOLDERS_PER_WORKSPACE {
            return Err(WorkspaceError::LimitReached);
        }
        let id = FolderId(self.reserve_ids(1)?);
        self.workspace_mut(workspace)?.linked_folders.push(LinkedFolder { id, directory, display_name: None });
        Ok(id)
    }

    pub(super) fn detach_folder(&mut self, workspace: WorkspaceId, folder: FolderId) -> Result<(), WorkspaceError> {
        let roots = &mut self.workspace_mut(workspace)?.linked_folders;
        let index = roots.iter().position(|root| root.id() == folder).ok_or(WorkspaceError::FolderNotInWorkspace)?;
        roots.remove(index);
        Ok(())
    }

    pub(super) fn relink_folder(&mut self, workspace: WorkspaceId, folder: FolderId, directory: PathBuf) -> Result<(), WorkspaceError> {
        let roots = &mut self.workspace_mut(workspace)?.linked_folders;
        if roots.iter().any(|root| root.id() != folder && root.directory() == directory) {
            return Err(WorkspaceError::DuplicateFolder);
        }
        let root = roots.iter_mut().find(|root| root.id() == folder).ok_or(WorkspaceError::FolderNotInWorkspace)?;
        root.directory = directory;
        Ok(())
    }

    pub(super) fn rename_folder_display(
        &mut self, workspace: WorkspaceId, id: FolderId, name: &str,
    ) -> Result<bool, WorkspaceError> {
        if self.active_workspace != Some(workspace) { return Err(WorkspaceError::InactiveReferenceWorkspace); }
        let name = name.trim();
        let name = if name.is_empty() { None } else { Some(checked_name(name)?.to_owned()) };
        let root = self.workspace_mut(workspace)?.linked_folders.iter_mut()
            .find(|root| root.id() == id).ok_or(WorkspaceError::FolderNotInWorkspace)?;
        if root.display_name == name { return Ok(false); }
        root.display_name = name;
        Ok(true)
    }

    pub(super) fn attach_reference_file(
        &mut self, workspace: WorkspaceId, path: PathBuf, name: &str, identity: LinkedFileIdentity,
    ) -> Result<LinkedFileId, WorkspaceError> {
        if self.active_workspace != Some(workspace) { return Err(WorkspaceError::InactiveReferenceWorkspace); }
        let name = checked_name(name.trim())?;
        let files = self.workspace(workspace).ok_or(WorkspaceError::UnknownWorkspace)?.linked_reference_files();
        if files.iter().any(|file| file.path() == path) { return Err(WorkspaceError::DuplicateReferenceFile); }
        if files.len() >= MAX_LINKED_FILES { return Err(WorkspaceError::LimitReached); }
        let id = LinkedFileId(self.reserve_ids(1)?);
        self.workspace_mut(workspace)?.linked_reference_files
            .push(LinkedReferenceFile::from_path(id, name.to_owned(), path, identity));
        Ok(id)
    }

    pub(super) fn detach_reference_file(&mut self, workspace: WorkspaceId, id: LinkedFileId) -> Result<(), WorkspaceError> {
        if self.active_workspace != Some(workspace) { return Err(WorkspaceError::InactiveReferenceWorkspace); }
        let files = &mut self.workspace_mut(workspace)?.linked_reference_files;
        let index = files.iter().position(|file| file.id() == id).ok_or(WorkspaceError::ReferenceFileNotInWorkspace)?;
        files.remove(index);
        Ok(())
    }

    pub(super) fn rename_reference_file(
        &mut self, workspace: WorkspaceId, id: LinkedFileId, name: &str,
    ) -> Result<bool, WorkspaceError> {
        if self.active_workspace != Some(workspace) { return Err(WorkspaceError::InactiveReferenceWorkspace); }
        let name = checked_name(name.trim())?;
        let file = self.workspace_mut(workspace)?.linked_reference_files.iter_mut()
            .find(|file| file.id() == id).ok_or(WorkspaceError::ReferenceFileNotInWorkspace)?;
        if file.display_name == name { return Ok(false); }
        file.display_name = name.to_owned();
        Ok(true)
    }

    pub(super) fn relink_reference_file(
        &mut self, workspace: WorkspaceId, id: LinkedFileId, path: PathBuf, identity: LinkedFileIdentity,
    ) -> Result<(), WorkspaceError> {
        if self.active_workspace != Some(workspace) { return Err(WorkspaceError::InactiveReferenceWorkspace); }
        let files = &mut self.workspace_mut(workspace)?.linked_reference_files;
        if files.iter().any(|file| file.id() != id && file.path() == path) {
            return Err(WorkspaceError::DuplicateReferenceFile);
        }
        let file = files.iter_mut().find(|file| file.id() == id).ok_or(WorkspaceError::ReferenceFileNotInWorkspace)?;
        *file = LinkedReferenceFile::from_path(id, file.display_name().to_owned(), path, identity);
        Ok(())
    }

    fn create_workspace(&mut self, name: &str) -> Result<WorkspaceChange, WorkspaceError> {
        let name = name.trim();
        let name = checked_name(if name.is_empty() { "새 업무" } else { name })?;
        if self.workspaces.len() >= MAX_WORKSPACES {
            return Err(WorkspaceError::LimitReached);
        }
        let id = self.reserve_ids(2)?;
        let workspace = WorkspaceId(id);
        let thread = ThreadId(id + 1);
        self.workspaces.push(Workspace {
            id: workspace,
            name: name.to_owned(),
            active_thread: thread,
            threads: vec![ChatThread { id: thread, title: "첫 채팅".to_owned(), messages: Vec::new(), activity: Vec::new(), model_settings: None, agent_runs: Vec::new() }],
            linked_folders: Vec::new(),
            linked_reference_files: Vec::new(),
            work_root: None,
        });
        self.active_workspace = Some(workspace);
        Ok(WorkspaceChange::WorkspaceCreated(workspace))
    }

    fn create_thread(&mut self, workspace: WorkspaceId, title: &str) -> Result<WorkspaceChange, WorkspaceError> {
        let title = title.trim();
        let title = checked_name(if title.is_empty() { "새 채팅" } else { title })?;
        let count = self.workspace(workspace).ok_or(WorkspaceError::UnknownWorkspace)?.threads.len();
        if count >= MAX_THREADS_PER_WORKSPACE {
            return Err(WorkspaceError::LimitReached);
        }
        let id = ThreadId(self.reserve_ids(1)?);
        let workspace = self.workspace_mut(workspace)?;
        workspace.threads.push(ChatThread { id, title: title.to_owned(), messages: Vec::new(), activity: Vec::new(), model_settings: None, agent_runs: Vec::new() });
        workspace.active_thread = id;
        Ok(WorkspaceChange::ThreadCreated(id))
    }

    fn workspace_mut(&mut self, id: WorkspaceId) -> Result<&mut Workspace, WorkspaceError> {
        self.workspaces.iter_mut().find(|item| item.id == id).ok_or(WorkspaceError::UnknownWorkspace)
    }

    fn reserve_ids(&mut self, count: u64) -> Result<u64, WorkspaceError> {
        let first = self.next_id;
        self.next_id = first.checked_add(count).ok_or(WorkspaceError::IdExhausted)?;
        Ok(first)
    }

    pub(super) fn advance_revision(&mut self) -> Result<(), WorkspaceError> {
        self.revision = self.revision.checked_add(1).ok_or(WorkspaceError::RevisionExhausted)?;
        Ok(())
    }

    pub(super) fn is_valid(&self) -> bool {
        if self.next_id == 0 || self.workspaces.len() > MAX_WORKSPACES
            || self.active_workspace.map_or(!self.workspaces.is_empty(), |id| self.workspace(id).is_none())
        {
            return false;
        }
        let mut ids = HashSet::new();
        let mut add_id = |id| id > 0 && id < self.next_id && ids.insert(id);
        self.workspaces.iter().all(|workspace| {
            let mut paths = HashSet::new();
            let mut file_paths = HashSet::new();
            add_id(workspace.id.0)
                && checked_name(&workspace.name).is_ok()
                && workspace.threads.len() <= MAX_THREADS_PER_WORKSPACE
                && workspace.threads.iter().any(|thread| thread.id == workspace.active_thread)
                && workspace.threads.iter().all(|thread| {
                    let mut activity_ids = HashSet::new();
                    let mut agent_run_ids = HashSet::new();
                    add_id(thread.id.0)
                        && checked_name(&thread.title).is_ok()
                        && thread.activity.len() <= MAX_ACTIVITY_PER_THREAD
                        && thread.activity.iter().all(|entry| entry.is_valid() && activity_ids.insert(entry.run))
                        && thread.agent_runs.len() <= MAX_AGENT_RUNS_PER_THREAD
                        && thread.agent_runs.iter().all(|entry| entry.is_valid() && agent_run_ids.insert(entry.run))
                        && thread.messages.len() <= MAX_MESSAGES_PER_THREAD
                        && thread.messages.iter().all(|message| valid_message(&message.text))
                        && thread.model_settings.as_ref().is_none_or(|settings| settings.belongs_to(workspace.id, thread.id))
                })
                && workspace.work_root().is_none_or(|root| root.is_valid()
                    && self.workspaces.iter().filter(|other| other.id.0 < workspace.id.0)
                        .filter_map(Workspace::work_root).all(|other| !root.overlaps(other)))
                && workspace.linked_folders.len() <= MAX_FOLDERS_PER_WORKSPACE
                && workspace.linked_folders.iter().all(|folder| {
                    if folder.display_name().is_some_and(|name| checked_name(name).is_err()) { return false; }
                    add_id(folder.id().0) && folder.is_valid() && paths.insert(folder.directory())
                })
                && workspace.linked_reference_files.len() <= MAX_LINKED_FILES
                && workspace.linked_reference_files.iter().all(|file| {
                    add_id(file.id().0) && file.is_valid() && checked_name(file.display_name()).is_ok()
                        && file_paths.insert(file.path())
                })
        })
    }
}

fn find_thread(workspace: &mut Workspace, id: ThreadId) -> Result<&mut ChatThread, WorkspaceError> {
    workspace.threads.iter_mut().find(|thread| thread.id == id).ok_or(WorkspaceError::ThreadNotInWorkspace)
}

fn checked_name(value: &str) -> Result<&str, WorkspaceError> {
    if value.is_empty() || value.len() > MAX_LABEL_BYTES || value != value.trim()
        || value.chars().any(char::is_control)
    {
        return Err(WorkspaceError::InvalidLabel);
    }
    Ok(value)
}

fn valid_message(text: &str) -> bool {
    text.len() <= MAX_MESSAGE_BYTES && !text.trim().is_empty() && !text.contains('\0')
}

fn set_if_changed<T: Eq>(current: &mut T, next: T) -> WorkspaceChange {
    if *current == next {
        WorkspaceChange::Unchanged
    } else {
        *current = next;
        WorkspaceChange::Updated
    }
}
