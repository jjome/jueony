use std::error::Error;
use std::path::PathBuf;

use jueony_editor_native::{
    macro_store::{MacroDefinition, MacroStore, MacroStoreError, final_two_line::FinalTwoLineRecording},
    workspaces::{ThreadId, Workspace, WorkspaceId, WorkspaceStore, WorkspaceStoreError},
};

use crate::chat_record::ChatModelContext;
use crate::profile_directory::{ProfileArea, ProfileDirectory};

pub(crate) struct WorkspaceSession {
    directory: PathBuf,
    store: WorkspaceStore,
}

pub(crate) struct MacroLibraryObservation {
    pub(crate) directory: PathBuf,
    pub(crate) workspaces: WorkspaceStore,
    pub(crate) workspace: WorkspaceId,
    pub(crate) revision: u64,
    pub(crate) workspace_name: String,
    pub(crate) location: ProfileDirectory,
    pub(crate) store: Option<MacroStore>,
    pub(crate) definitions: Vec<MacroDefinition>,
    pub(crate) recordings: Result<Vec<(String, FinalTwoLineRecording)>, MacroStoreError>,
}

impl WorkspaceSession {
    pub(crate) fn observe_macro_library(profile: &ProfileDirectory) -> Result<MacroLibraryObservation, Box<dyn Error>> {
        let missing = "반복 치환 정의를 관리할 업무를 먼저 선택하세요.";
        let session = Self::open(profile.existing()?.ok_or(missing)?)?;
        let (active, _) = session.active_chat().ok_or(missing)?;
        let workspace = active.id();
        let workspace_name = active.name().to_owned();
        let revision = session.store.state().revision();
        let location = profile.with_area(ProfileArea::MacroDefinitions);
        let store = location.existing()?.map(|path| MacroStore::open(&path)).transpose()?;
        let definitions = store.as_ref().map(|store| store.list(workspace)).transpose()?.unwrap_or_default();
        let recordings = store.as_ref().map(|store| store.list_final_two_line_recordings(workspace))
            .transpose().map(Option::unwrap_or_default);
        Ok(MacroLibraryObservation {
            directory: session.directory, workspaces: session.store, workspace, revision, workspace_name,
            location, store, definitions, recordings,
        })
    }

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

/// Workspace store access for the editor window (R12). The window asks here instead of opening
/// the store itself.
impl WorkspaceSession {
    /// The store in a workspace folder that the caller already resolved.
    pub(crate) fn store_at(directory: &std::path::Path) -> Result<WorkspaceStore, WorkspaceStoreError> {
        WorkspaceStore::open(directory)
    }

    /// The store in the workspace folder next to a profile area, when that folder exists.
    pub(crate) fn existing_store(profile: &ProfileDirectory) -> Option<WorkspaceStore> {
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).existing().ok()??;
        WorkspaceStore::open(&workspace_dir).ok()
    }

    /// The active workspace in the workspace folder next to a profile area, when the folder exists.
    pub(crate) fn existing_active_workspace(profile: &ProfileDirectory) -> Option<WorkspaceId> {
        Self::existing_store(profile)?.state().active_workspace()
    }

    /// The active workspace after creating the workspace folder next to a profile area. The outer
    /// `None` means that the folder or the store could not be opened.
    pub(crate) fn ensured_active_workspace(profile: &ProfileDirectory) -> Option<Option<WorkspaceId>> {
        let workspaces = profile.with_area(ProfileArea::Workspaces);
        Some(WorkspaceStore::open(&workspaces.ensure().ok()?).ok()?.state().active_workspace())
    }

    /// Holds the workspace activation snapshot that an unprotected copy was approved against.
    pub(crate) fn guard_activation_snapshot(
        directory: &std::path::Path, active: Option<u64>, revision: u64,
    ) -> Result<std::fs::File, WorkspaceStoreError> {
        WorkspaceStore::open(directory).and_then(|mut store| {
            store.guard_workspace_activation_snapshot(active, revision)
        })
    }

    /// Runs one protected original operation while the workspace folder stays held.
    pub(crate) fn with_protected_original_policy<R>(
        directory: &std::path::Path,
        operation: impl FnOnce(&mut WorkspaceStore, jueony_editor_native::workspaces::LinkedFileIdentity)
            -> Result<R, jueony_editor_native::FileError>,
    ) -> Result<R, jueony_editor_native::FileError> {
        WorkspaceStore::with_protected_original_policy(directory, operation)
    }

    /// The macro store of a workspace profile area, creating its folder first.
    pub(crate) fn macro_store(location: &ProfileDirectory) -> Result<MacroStore, Box<dyn Error>> {
        Ok(MacroStore::open(&location.ensure()?)?)
    }

    /// The macro store in a macro definition folder that the caller already resolved.
    pub(crate) fn macro_store_at(directory: &std::path::Path) -> Result<MacroStore, MacroStoreError> {
        MacroStore::open(directory)
    }

    /// The business template store in a template folder that the caller already resolved.
    pub(crate) fn business_template_store_at(
        directory: &std::path::Path,
    ) -> Result<jueony_editor_native::business_template::BusinessTemplateStore, jueony_editor_native::business_template::BusinessTemplateError> {
        jueony_editor_native::business_template::BusinessTemplateStore::open(directory)
    }

    /// The reopen list of one workspace in a workspace folder that the caller already resolved.
    pub(crate) fn open_tab_store_at(
        directory: &std::path::Path, workspace: WorkspaceId,
    ) -> Result<jueony_editor_native::workspaces::OpenTabStore, jueony_editor_native::workspaces::OpenTabsError> {
        jueony_editor_native::workspaces::OpenTabStore::open(directory, workspace)
    }

    /// Reads a manual recording exchange file for one workspace before the user approves it.
    pub(crate) fn preview_manual_macro_import(
        source: &std::path::Path, workspace: WorkspaceId,
    ) -> Result<jueony_editor_native::macro_store::manual_exchange::ManualImport, MacroStoreError> {
        MacroStore::preview_manual_import(source, workspace)
    }

    /// Reads a final two-line recording exchange file for one workspace before the user approves it.
    pub(crate) fn preview_final_two_line_import(
        source: &std::path::Path, workspace: WorkspaceId,
    ) -> Result<jueony_editor_native::macro_store::final_two_line::FinalTwoLineImport, MacroStoreError> {
        MacroStore::preview_final_two_line_import(source, workspace)
    }

    /// Reads an earlier replacement definition export for one workspace before the user approves it.
    pub(crate) fn preview_macro_definition_export(
        source: &std::path::Path, workspace: WorkspaceId,
    ) -> Result<jueony_editor_native::macro_store::MacroDefinitionImport, MacroStoreError> {
        MacroStore::preview_definition_export(source, workspace)
    }

    /// Reads an earlier launcher profile before the user approves importing it.
    pub(crate) fn preview_legacy_profile(
        source: &std::path::Path,
    ) -> Result<jueony_editor_native::workspaces::LegacyProfilePreview, WorkspaceStoreError> {
        WorkspaceStore::preview_legacy_profile(source)
    }

    /// Counts the documents an earlier launcher profile would reopen as tabs.
    pub(crate) fn preview_legacy_documents(source: &std::path::Path) -> Result<usize, WorkspaceStoreError> {
        WorkspaceStore::preview_legacy_documents(source)
    }
}

/// Rechecks that the workspace a macro flow captured is still active at the same revision.
pub(crate) fn current_macro_workspace(
    store: &mut WorkspaceStore, workspace: WorkspaceId, revision: u64,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    store.refresh()?;
    if store.state().active_workspace() == Some(workspace) && store.state().revision() == revision {
        Ok(())
    } else {
        Err("작업하는 동안 업무가 바뀌었습니다. 반복 치환 정의를 다시 선택하세요.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::workspaces::WorkspaceCommand;

    #[test]
    fn r12_macro_workspace_check_rejects_a_workspace_changed_by_another_handle() {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceSession::store_at(scratch.path()).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        let revision = store.state().revision();
        assert!(current_macro_workspace(&mut store, workspace, revision).is_ok());

        // Another window creates and activates a workspace. The first handle sees it on refresh.
        let mut other = WorkspaceSession::store_at(scratch.path()).unwrap();
        other.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        assert!(current_macro_workspace(&mut store, workspace, revision).is_err());
    }

    #[test]
    fn r12_workspace_reads_leave_a_missing_folder_alone_until_asked_to_create_it() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        assert!(WorkspaceSession::existing_store(&profile).is_none());
        assert_eq!(WorkspaceSession::existing_active_workspace(&profile), None);
        assert!(profile.with_area(ProfileArea::Workspaces).existing().unwrap().is_none());

        assert!(WorkspaceSession::ensured_active_workspace(&profile).is_some(), "the folder and store open");
        let directory = profile.with_area(ProfileArea::Workspaces).existing().unwrap().unwrap();
        let mut store = WorkspaceSession::store_at(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "업무" }).unwrap();
        let active = store.state().active_workspace();
        assert!(active.is_some());
        assert!(WorkspaceSession::existing_store(&profile).is_some());
        assert_eq!(WorkspaceSession::existing_active_workspace(&profile), active);
        assert_eq!(WorkspaceSession::ensured_active_workspace(&profile), Some(active));
    }
}
