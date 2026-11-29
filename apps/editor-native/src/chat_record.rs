use std::path::PathBuf;

use jueony_editor_native::model_runtime::{ChatModelApproval, ChatModelSettings, ModelSelection, NetworkConsent, ProviderId};
use jueony_editor_native::workspaces::{ThreadId, WorkspaceId, WorkspaceStore, WorkspaceStoreError};

pub(crate) struct ChatModelContext {
    directory: PathBuf,
    store: WorkspaceStore,
    workspace: WorkspaceId,
    thread: ThreadId,
    destination: String,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ChatActivationScope {
    directory: PathBuf,
    workspace: WorkspaceId,
    thread: ThreadId,
    revision: u64,
}

impl ChatModelContext {
    #[cfg(test)]
    pub(crate) fn open(directory: &std::path::Path) -> Result<Option<Self>, WorkspaceStoreError> {
        let store = WorkspaceStore::open(directory)?;
        Self::from_store(directory.to_owned(), store)
    }

    pub(crate) fn from_store(directory: PathBuf, store: WorkspaceStore) -> Result<Option<Self>, WorkspaceStoreError> {
        let state = store.state();
        let Some(workspace) = state.active_workspace().and_then(|id| state.workspace(id)) else { return Ok(None) };
        let thread = workspace.active_thread();
        let chat = state.thread(workspace.id(), thread)
            .ok_or(WorkspaceStoreError::CorruptSnapshot)?;
        Ok(Some(Self {
            directory, workspace: workspace.id(), thread,
            destination: format!("{} / {}", workspace.name(), chat.title()), store,
        }))
    }

    fn selection(&self) -> Option<&ModelSelection> {
        self.store.state().thread(self.workspace, self.thread)?.model_settings().map(ChatModelSettings::selection)
    }

    pub(crate) fn preferred_model(
        &self, requested: Option<ProviderId>, fallback: ProviderId,
    ) -> (ProviderId, Option<&str>) {
        let selection = self.selection();
        let provider = requested.or_else(|| selection.map(ModelSelection::provider)).unwrap_or(fallback);
        let model = selection.filter(|model| model.provider() == provider).map(ModelSelection::name);
        (provider, model)
    }

    pub(crate) fn revision(&self) -> u64 {
        self.store.state().revision()
    }

    pub(crate) fn activation_scope(&self) -> ChatActivationScope {
        ChatActivationScope {
            directory: self.directory.clone(), workspace: self.workspace, thread: self.thread, revision: self.revision(),
        }
    }

    pub(crate) fn hold_current(&self) -> Result<std::fs::File, WorkspaceStoreError> {
        let mut current = WorkspaceStore::open(&self.directory)?;
        let guard = current.guard_workspace_activation(self.workspace.get(), self.revision())?;
        if current.state().workspace(self.workspace).is_none_or(|workspace| workspace.active_thread() != self.thread) {
            return Err(WorkspaceStoreError::StaleState);
        }
        Ok(guard)
    }

    /// Rechecks the pre-dialog snapshot without storing the transient local model.
    pub(crate) fn confirm_local_settings(
        &self, selection: ModelSelection,
    ) -> Result<ChatModelSettings, WorkspaceStoreError> {
        if !matches!(selection.provider(), ProviderId::OpenAiCompatibleLoopback(_)) {
            return Err(WorkspaceStoreError::ModelApprovalRequired);
        }
        let current = WorkspaceStore::open(&self.directory)?;
        let state = current.state();
        if state.revision() != self.revision() || state.active_workspace() != Some(self.workspace)
            || state.workspace(self.workspace).is_none_or(|workspace| workspace.active_thread() != self.thread)
        {
            return Err(WorkspaceStoreError::StaleState);
        }
        Ok(ChatModelSettings::new(self.workspace, self.thread, selection))
    }

    /// Commits the reviewed choice against the snapshot from before the modal dialogs.
    pub(crate) fn confirm(
        &mut self, selection: ModelSelection,
    ) -> Result<(ModelSelection, NetworkConsent), WorkspaceStoreError> {
        let revision = self.store.state().revision();
        let settings = ChatModelSettings::new(self.workspace, self.thread, selection.clone());
        let approval = ChatModelApproval::from_user_approval(&settings);
        self.store.set_chat_model(self.workspace, self.thread, revision, Some(selection))?;
        self.store.confirm_chat_model(self.store.state().revision(), approval)
    }

    pub(crate) fn activity_scope(&self) -> Option<jueony_editor_native::workspaces::ActivityRecordScope> {
        self.store.capture_activity_scope(self.workspace, self.thread).ok()
    }

    pub(crate) fn recording(self, prompt: &str) -> ChatRecording {
        ChatRecording {
            directory: self.directory, workspace: self.workspace, thread: self.thread,
            revision: self.store.state().revision(), destination: self.destination, prompt: prompt.to_owned(),
            require_current_revision: false,
        }
    }
}

pub(crate) struct ChatRecording {
    directory: PathBuf,
    workspace: WorkspaceId,
    thread: ThreadId,
    revision: u64,
    destination: String,
    prompt: String,
    require_current_revision: bool,
}

impl ChatRecording {
    pub(crate) fn require_current_revision(mut self) -> Self {
        self.require_current_revision = true;
        self
    }

    pub(crate) fn destination(&self) -> &str {
        &self.destination
    }

    pub(crate) fn save_destination_is_current(&self) -> Result<bool, WorkspaceStoreError> {
        let store = WorkspaceStore::open(&self.directory)?;
        let state = store.state();
        Ok(state.revision() == self.revision && state.active_workspace() == Some(self.workspace)
            && state.workspace(self.workspace).is_some_and(|workspace| workspace.active_thread() == self.thread))
    }

    pub(crate) fn destination_rejection(&self, distinguish_closed: bool) -> Result<Option<&'static str>, WorkspaceStoreError> {
        let store = WorkspaceStore::open(&self.directory)?;
        let state = store.state();
        let active = state.active_workspace() == Some(self.workspace)
            && state.workspace(self.workspace).is_some_and(|workspace| workspace.active_thread() == self.thread);
        if !active && (distinguish_closed || !self.require_current_revision) {
            return Ok(Some("요청을 승인한 업무 채팅이 현재 열려 있지 않습니다."));
        }
        if self.require_current_revision && (!active || state.revision() != self.revision) {
            return Ok(Some("참고 자료 요청을 승인한 업무 채팅 상태가 바뀌어 응답을 표시하지 않았습니다."));
        }
        Ok(None)
    }

    /// Call only after the user confirms the displayed chat destination.
    pub(crate) fn save(self, response: &str) -> Result<(), WorkspaceStoreError> {
        let mut store = WorkspaceStore::open(&self.directory)?;
        store.append_exchange(self.workspace, self.thread, self.revision, &self.prompt, response)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::workspaces::{MessageRole, WorkspaceChange, WorkspaceCommand};

    #[test]
    fn same_approved_chat_receives_both_strings_and_stale_capture_cannot_write() {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        assert!(ChatModelContext::open(scratch.path()).unwrap().is_none());
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "문서 검토" }).unwrap() else {
            panic!("workspace was not created");
        };
        let active = store.state().workspace(workspace).unwrap().active_thread();
        let prompt = "질문 한글 📝\n둘째 줄";
        let reply = "답변 가나다";
        let first = ChatModelContext::open(scratch.path()).unwrap().unwrap().recording(prompt);
        let stale = ChatModelContext::open(scratch.path()).unwrap().unwrap().recording("중복 금지");
        assert!(first.destination().starts_with("문서 검토 / "));
        first.save(reply).unwrap();
        assert!(matches!(stale.save("중복"), Err(WorkspaceStoreError::StaleState)));

        store.refresh().unwrap();
        let workspace = store.state().workspace(workspace).unwrap();
        let chat = workspace.threads().iter().find(|chat| chat.id() == active).unwrap();
        assert_eq!(chat.messages().iter().map(|message| (message.role(), message.text())).collect::<Vec<_>>(),
            [(MessageRole::User, prompt), (MessageRole::Assistant, reply)]);
    }
}
