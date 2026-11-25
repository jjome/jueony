use std::error::Error;
use std::path::PathBuf;

use jueony_editor_native::workspaces::{ThreadId, Workspace, WorkspaceStore};

use crate::chat_record::ChatModelContext;
use crate::profile_directory::{ProfileArea, ProfileDirectory};

pub(crate) struct WorkspaceSession {
    directory: PathBuf,
    store: WorkspaceStore,
}

impl WorkspaceSession {
    pub(crate) fn for_management(directory: Option<PathBuf>) -> Result<Self, Box<dyn Error>> {
        let directory = match directory {
            Some(directory) => directory,
            None => ProfileDirectory::for_current_user(ProfileArea::Workspaces)?.ensure()?,
        };
        Self::open(directory)
    }

    pub(crate) fn existing(directory: Option<PathBuf>) -> Result<Option<Self>, Box<dyn Error>> {
        let directory = match directory {
            Some(directory) => Some(directory),
            None => ProfileDirectory::for_current_user(ProfileArea::Workspaces)?.existing()?,
        };
        directory.map(Self::open).transpose()
    }

    fn open(directory: PathBuf) -> Result<Self, Box<dyn Error>> {
        let store = WorkspaceStore::open(&directory)?;
        Ok(Self { directory, store })
    }

    pub(crate) fn manage<E: Error + 'static>(
        mut self, dialog: impl FnOnce(&mut WorkspaceStore) -> Result<(), E>,
    ) -> Result<String, Box<dyn Error>> {
        dialog(&mut self.store)?;
        Ok(match self.active_chat() {
            Some((workspace, _)) => format!("선택한 업무 {}.", workspace.name()),
            None => "선택한 업무가 없습니다.".to_owned(),
        })
    }

    pub(crate) fn store(&self) -> &WorkspaceStore {
        &self.store
    }

    pub(crate) fn store_mut(&mut self) -> &mut WorkspaceStore {
        &mut self.store
    }

    pub(crate) fn active_workspace_id(&self) -> Option<jueony_editor_native::workspaces::WorkspaceId> {
        self.store.state().active_workspace()
    }

    pub(crate) fn active_chat(&self) -> Option<(&Workspace, ThreadId)> {
        let state = self.store.state();
        let workspace = state.workspace(state.active_workspace()?)?;
        Some((workspace, workspace.active_thread()))
    }

    pub(crate) fn active_generation(&self) -> Option<(jueony_editor_native::workspaces::WorkspaceId, ThreadId, u64)> {
        let (workspace, thread) = self.active_chat()?;
        Some((workspace.id(), thread, self.store.state().revision()))
    }

    pub(crate) fn model_context(directory: Option<PathBuf>) -> Result<Option<ChatModelContext>, Box<dyn Error>> {
        let Some(session) = Self::existing(directory)? else { return Ok(None) };
        Ok(ChatModelContext::from_store(session.directory, session.store)?)
    }
}
