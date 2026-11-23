use std::path::{Path, PathBuf};

use jueony_editor_native::workspaces::{ThreadId, WorkspaceId, WorkspaceStore, WorkspaceStoreError};

pub(crate) struct ChatRecording {
    directory: PathBuf,
    workspace: WorkspaceId,
    thread: ThreadId,
    revision: u64,
    destination: String,
    prompt: String,
}

impl ChatRecording {
    pub(crate) fn capture(directory: &Path, prompt: &str) -> Result<Option<Self>, WorkspaceStoreError> {
        let store = WorkspaceStore::open(directory)?;
        let state = store.state();
        let Some(workspace) = state.active_workspace().and_then(|id| state.workspace(id)) else { return Ok(None) };
        let thread = workspace.active_thread();
        let Some(chat) = workspace.threads().iter().find(|chat| chat.id() == thread) else { return Ok(None) };
        Ok(Some(Self {
            directory: directory.to_path_buf(), workspace: workspace.id(), thread, revision: state.revision(),
            destination: format!("{} / {}", workspace.name(), chat.title()),
            prompt: prompt.to_owned(),
        }))
    }

    pub(crate) fn destination(&self) -> &str {
        &self.destination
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
        assert!(ChatRecording::capture(scratch.path(), "기록하지 않을 문장").unwrap().is_none());
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name: "문서 검토" }).unwrap() else {
            panic!("workspace was not created");
        };
        let active = store.state().workspace(workspace).unwrap().active_thread();
        let prompt = "질문 한글 📝\n둘째 줄";
        let reply = "답변 가나다";
        let first = ChatRecording::capture(scratch.path(), prompt).unwrap().unwrap();
        let stale = ChatRecording::capture(scratch.path(), "중복 금지").unwrap().unwrap();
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
