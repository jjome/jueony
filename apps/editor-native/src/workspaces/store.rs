use std::fmt;
use std::fs::{self, File, Metadata, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

use crate::model_runtime::{ChatModelApproval, ModelSelection, NetworkConsent};

use super::linked_folders::{CheckedDirectory, FolderId, FolderListing, FolderRelativePath, LinkedFolderError};
use super::{LinkedFileId, LinkedFileIdentity, LinkedReferenceFile};
use super::model::{ThreadId, WorkspaceChange, WorkspaceCommand, WorkspaceError, WorkspaceId, WorkspaceState};

use super::work_root::{OpenedWorkspaceFile, ResolvedWorkspaceDirectory, WorkspaceRoot, WorkspaceRootError};
use super::mutation_service::{PreparedWorkspaceEdit, WorkspaceMutations, save_owner};
use crate::FileError;

const LEGACY_SCHEMA_VERSION: u32 = 1;
const ACTIVITY_SCHEMA_VERSION: u32 = 2;
/// Snapshots with recorded N031 agent runs. Earlier readers refuse them instead of misreading.
const AGENT_RUN_SCHEMA_VERSION: u32 = 3;
const SNAPSHOT_FILE: &str = "workspaces.json";
const LOCK_FILE: &str = "workspaces.lock";
const MAX_SNAPSHOT_BYTES: usize = 4 * 1024 * 1024;

/// Owner and existing-file policy validated before confirming a protected original save.
pub struct ProtectedOriginalSaveApproval {
    profile: PathBuf,
    owner: WorkspaceId,
    root: WorkspaceRoot,
    canonical: PathBuf,
    edit: PreparedWorkspaceEdit,
}

#[derive(Debug)]
pub enum WorkspaceStoreError {
    InvalidDirectory,
    InvalidEntry,
    UnsupportedSchema(u32),
    CorruptSnapshot,
    InvalidLegacyProfile,
    UnsupportedLegacyVersion(u32),
    UnsupportedLegacyExportVersion(u32),
    ImportDestinationExists,
    LegacySourceChanged,
    TooLarge,
    Busy,
    StaleState,
    ModelApprovalRequired,
    Command(WorkspaceError),
    Folder(LinkedFolderError),
    Io(io::Error),
}

impl From<io::Error> for WorkspaceStoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for WorkspaceStoreError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use WorkspaceStoreError::*;
        output.write_str(match self {
            InvalidDirectory | InvalidEntry => "업무 저장 폴더를 확인하세요.",
            UnsupportedSchema(_) => "이 버전의 업무 저장 데이터를 열 수 없습니다.",
            CorruptSnapshot => "업무 저장 데이터를 확인할 수 없습니다.",
            InvalidLegacyProfile => "이전 업무 내보내기 파일의 데이터나 업무 연결을 확인할 수 없습니다.",
            UnsupportedLegacyVersion(_) => "이 버전의 이전 업무 내보내기 파일을 가져올 수 없습니다.",
            UnsupportedLegacyExportVersion(_) => "지원하지 않는 이전 업무 내보내기 형식 버전입니다.",
            ImportDestinationExists => "이미 업무 데이터가 있는 프로필에는 가져올 수 없습니다.",
            LegacySourceChanged => "미리 보기 이후 이전 업무 파일이 변경되었습니다.",
            TooLarge => "업무 저장 데이터가 허용 크기를 초과했습니다.",
            Busy => "다른 창에서 업무를 저장하고 있습니다.",
            StaleState => "업무 데이터가 바뀌었습니다. 목록을 다시 읽으세요.",
            ModelApprovalRequired => "현재 채팅의 모델 전송을 다시 승인하세요.",
            Command(WorkspaceError::InactiveChat) => "저장할 업무와 채팅이 현재 선택과 다릅니다.",
            Command(_) => "업무 변경 요청을 적용할 수 없습니다.",
            Folder(error) => return write!(output, "{error}"),
            Io(_) => "업무 저장 데이터를 읽거나 쓸 수 없습니다.",
        })
    }
}

impl std::error::Error for WorkspaceStoreError {}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot<T> {
    schema: u32,
    state: T,
}

#[derive(Deserialize)]
struct SnapshotHeader {
    schema: u32,
}

pub struct WorkspaceStore {
    directory: PathBuf,
    state: WorkspaceState,
    snapshot_bytes: Option<Vec<u8>>,
}

#[derive(Serialize)]
pub struct LegacyProfilePreview {
    pub sha256: String,
    pub workspaces: Vec<ImportedWorkspaceSummary>,
}

#[derive(Serialize)]
pub struct ImportedWorkspaceSummary {
    pub name: String,
    pub active: bool,
    pub chats: usize,
    pub messages: usize,
    pub active_chat: String,
}

impl WorkspaceStore {
    pub fn open(directory: &Path) -> Result<Self, WorkspaceStoreError> {
        use std::os::windows::fs::MetadataExt;
        if !directory.is_absolute() {
            return Err(WorkspaceStoreError::InvalidDirectory);
        }
        let metadata = fs::symlink_metadata(directory)?;
        if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
            return Err(WorkspaceStoreError::InvalidDirectory);
        }
        let directory = fs::canonicalize(directory)?;
        let (state, snapshot_bytes) = load_snapshot(&directory.join(SNAPSHOT_FILE))?;
        Ok(Self { directory, state, snapshot_bytes })
    }

    pub fn state(&self) -> &WorkspaceState {
        &self.state
    }

    pub(crate) fn history_scope(&mut self, workspace: WorkspaceId) -> Result<Option<(&Path, NonZeroU64)>, WorkspaceStoreError> {
        self.refresh()?;
        Ok(self.state.workspace(workspace).and_then(|_| {
            NonZeroU64::new(workspace.get()).map(|id| (self.directory.as_path(), id))
        }))
    }

    /// Pins a conservative activation generation until the caller finishes publishing.
    pub fn guard_recovery_activation(&mut self, workspace: u64, generation: u64) -> Option<File> {
        self.guard_workspace_activation(workspace, generation).ok()
    }

    /// Hold the workspace writer lock while an approved external operation completes.
    pub fn guard_workspace_activation(&mut self, workspace: u64, generation: u64) -> Result<File, WorkspaceStoreError> {
        self.guard_workspace_activation_snapshot(Some(workspace), generation)
    }

    /// Includes a snapshot in which no workspace was active.
    pub fn guard_workspace_activation_snapshot(
        &mut self, workspace: Option<u64>, generation: u64,
    ) -> Result<File, WorkspaceStoreError> {
        let guard = self.lock_for_write()?;
        self.refresh()?;
        if self.state.revision() != generation || self.state.active_workspace().map(|id| id.get()) != workspace {
            return Err(WorkspaceStoreError::StaleState);
        }
        Ok(guard)
    }

    /// Verify the policy directory itself and hold it in place for one protected-original operation.
    pub fn with_protected_original_policy<R>(
        directory: &Path, operation: impl FnOnce(&mut Self, LinkedFileIdentity) -> Result<R, FileError>,
    ) -> Result<R, FileError> {
        let denied = |_| FileError::PermissionDenied;
        let held = CheckedDirectory::open_for_store(directory).map_err(denied)?;
        let identity = held.identity().map_err(denied)?;
        let mut store = Self::open(directory).map_err(|_| FileError::PermissionDenied)?;
        let result = operation(&mut store, identity);
        drop(held);
        result
    }

    pub fn prepare_protected_original_save(
        &mut self, canonical: &Path,
    ) -> Result<Option<ProtectedOriginalSaveApproval>, FileError> {
        let denied = |_| FileError::PermissionDenied;
        let _guard = self.lock_for_write().map_err(denied)?;
        self.refresh().map_err(denied)?;
        let Some((owner, root, relative)) = self.protected_original_owner(canonical)? else {
            return Ok(None);
        };
        let service = WorkspaceMutations::for_workspace(root, &self.directory, owner)
            .map_err(|_| FileError::PermissionDenied)?;
        let edit = service.prepare_edit(relative).map_err(|_| FileError::PermissionDenied)?;
        Ok(Some(ProtectedOriginalSaveApproval {
            profile: self.directory.clone(), owner, root: root.clone(), canonical: canonical.to_owned(), edit,
        }))
    }

    pub fn commit_protected_original_save(
        &mut self, canonical: &Path, approval: Option<ProtectedOriginalSaveApproval>,
        save: impl FnOnce() -> Result<(), FileError>,
    ) -> Result<(), FileError> {
        let denied = |_| FileError::PermissionDenied;
        // Keep the owner classification stable through the file write, independently
        // of chat/activation revisions. commit_existing holds the mutation-policy lock.
        let _guard = self.lock_for_write().map_err(denied)?;
        self.refresh().map_err(denied)?;
        match (approval, self.protected_original_owner(canonical)?) {
            (None, None) => save(),
            (Some(approval), Some((owner, root, _)))
                if approval.owner == owner && &approval.root == root && approval.profile == self.directory
                    && approval.canonical == canonical =>
            {
                WorkspaceMutations::for_workspace(root, &self.directory, owner)
                    .and_then(|service| service.commit_existing(approval.edit, || Ok(save())))
                    .map_err(|_| FileError::PermissionDenied)?
            }
            _ => Err(FileError::ExternalChange),
        }
    }

    fn protected_original_owner(
        &self, canonical: &Path,
    ) -> Result<Option<(WorkspaceId, &WorkspaceRoot, FolderRelativePath)>, FileError> {
        let roots = self.state.workspaces().iter()
            .filter_map(|workspace| Some((workspace.id(), workspace.work_root()?)));
        save_owner(canonical, roots).map_err(|_| FileError::PermissionDenied)
    }

    /// Canonical directory of the active profile store.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Profile-wide view of the workspace manager.
    pub fn workspace_dialog_split(&self) -> Option<u16> {
        self.state.workspace_dialog_split().ok().flatten()
    }

    pub fn save_workspace_dialog_split(&mut self, share: u16) -> Result<(), WorkspaceStoreError> {
        if share > 1000 {
            return Err(WorkspaceStoreError::InvalidEntry);
        }
        // Keep a first-run profile eligible for the legacy workspace import.
        if self.snapshot_bytes.is_none() {
            return Ok(());
        }
        self.update_snapshot(false, |next| {
            let previous = next.workspace_dialog_split().map_err(|()| WorkspaceStoreError::CorruptSnapshot)?;
            if previous == Some(share) {
                return Ok(((), false));
            }
            next.set_workspace_dialog_split(share);
            Ok(((), true))
        })
    }

    pub fn refresh(&mut self) -> Result<(), WorkspaceStoreError> {
        let (state, snapshot_bytes) = load_snapshot(&self.directory.join(SNAPSHOT_FILE))?;
        self.state = state;
        self.snapshot_bytes = snapshot_bytes;
        Ok(())
    }

    pub fn apply(&mut self, command: WorkspaceCommand<'_>) -> Result<WorkspaceChange, WorkspaceStoreError> {
        self.update(|next| {
            let change = next.apply(command).map_err(WorkspaceStoreError::Command)?;
            Ok((change, change != WorkspaceChange::Unchanged))
        })
    }

    /// Stores or clears a chat model through the same revision and atomic publish path as chat edits.
    pub fn set_chat_model(
        &mut self,
        workspace: WorkspaceId,
        thread: ThreadId,
        expected_revision: u64,
        selection: Option<ModelSelection>,
    ) -> Result<WorkspaceChange, WorkspaceStoreError> {
        self.update(|next| {
            if next.revision() != expected_revision {
                return Err(WorkspaceStoreError::StaleState);
            }
            let change = next.set_chat_model(workspace, thread, selection)
                .map_err(WorkspaceStoreError::Command)?;
            Ok((change, change != WorkspaceChange::Unchanged))
        })
    }

    /// Revalidates the latest active chat immediately before dispatching an approved request.
    pub fn confirm_chat_model(
        &mut self,
        expected_revision: u64,
        approval: ChatModelApproval,
    ) -> Result<(ModelSelection, NetworkConsent), WorkspaceStoreError> {
        self.refresh()?;
        if self.state.revision() != expected_revision {
            return Err(WorkspaceStoreError::StaleState);
        }
        let settings = self.state.active_workspace()
            .and_then(|id| self.state.workspace(id))
            .and_then(|workspace| self.state.thread(workspace.id(), workspace.active_thread()))
            .and_then(|thread| thread.model_settings())
            .ok_or(WorkspaceStoreError::ModelApprovalRequired)?;
        let consent = approval.into_network_consent(settings)
            .map_err(|_| WorkspaceStoreError::ModelApprovalRequired)?;
        Ok((settings.selection().clone(), consent))
    }

    /// Verifies the exact source bytes reviewed in a previous preview before publishing.
    pub fn import_previewed_legacy_profile(&mut self, source: &Path, sha256: &str) -> Result<(), WorkspaceStoreError> {
        if self.snapshot_bytes.is_some() {
            return Err(WorkspaceStoreError::ImportDestinationExists);
        }
        let (_source, bytes) = read_legacy_source(source)?;
        if sha256 != legacy_digest(&bytes) {
            return Err(WorkspaceStoreError::LegacySourceChanged);
        }
        let imported = super::legacy_import::convert(&bytes)?;
        self.update(|next| {
            *next = imported;
            Ok(((), true))
        })
    }

    pub fn has_workspace_snapshot(&self) -> bool {
        self.snapshot_bytes.is_some()
    }

    /// Adds reviewed legacy workspaces under new IDs, retaining the current active workspace.
    pub fn add_previewed_legacy_workspaces(&mut self, source: &Path, sha256: &str) -> Result<bool, WorkspaceStoreError> {
        let (_source, bytes) = read_legacy_source(source)?;
        if sha256 != legacy_digest(&bytes) {
            return Err(WorkspaceStoreError::LegacySourceChanged);
        }
        self.update(|next| {
            let initial_count = next.workspaces().len();
            super::legacy_import::append(&bytes, next)?;
            let added = next.workspaces().len() != initial_count;
            Ok((added, added))
        })
    }

    /// Imports reviewed legacy workspaces into an empty profile, or adds them
    /// under new IDs while keeping the current active workspace, and returns
    /// the documents each imported workspace had open (export version 2).
    pub fn import_previewed_legacy_with_documents(
        &mut self, source: &Path, sha256: &str,
    ) -> Result<(bool, Vec<super::LegacyWorkspaceDocuments>), WorkspaceStoreError> {
        let (_source, bytes) = read_legacy_source(source)?;
        if sha256 != legacy_digest(&bytes) {
            return Err(WorkspaceStoreError::LegacySourceChanged);
        }
        let fresh = self.snapshot_bytes.is_none();
        self.update(|next| {
            if fresh {
                *next = WorkspaceState::default();
            }
            let initial_count = next.workspaces().len();
            let documents = super::legacy_import::append_with_documents(&bytes, next)?;
            let added = next.workspaces().len() != initial_count;
            Ok(((added, documents), added || fresh))
        })
    }

    /// Counts the open documents an export carries, after the same checks as an import.
    pub fn preview_legacy_documents(source: &Path) -> Result<usize, WorkspaceStoreError> {
        let (_source, bytes) = read_legacy_source(source)?;
        let mut scratch = WorkspaceState::default();
        let documents = super::legacy_import::append_with_documents(&bytes, &mut scratch)?;
        Ok(documents.iter().map(|workspace| workspace.documents.len()).sum())
    }

    /// Validates an export and summarizes its supported fields without opening a destination.
    pub fn preview_legacy_profile(source: &Path) -> Result<LegacyProfilePreview, WorkspaceStoreError> {
        let (_source, bytes) = read_legacy_source(source)?;
        let mut imported = super::legacy_import::convert(&bytes)?;
        imported.advance_revision().map_err(WorkspaceStoreError::Command)?;
        encode_snapshot(&imported)?;
        Ok(LegacyProfilePreview { sha256: legacy_digest(&bytes), workspaces: summarize(&imported) })
    }

    /// Summarizes the already loaded snapshot without touching disk.
    pub fn summary(&self) -> Vec<ImportedWorkspaceSummary> {
        summarize(&self.state)
    }

    /// Publishes the exact approved question and answer in one revision of the active chat.
    pub fn append_exchange(
        &mut self,
        workspace: WorkspaceId,
        thread: ThreadId,
        expected_revision: u64,
        user: &str,
        assistant: &str,
    ) -> Result<WorkspaceChange, WorkspaceStoreError> {
        self.update(|next| {
            if next.revision() != expected_revision {
                return Err(WorkspaceStoreError::StaleState);
            }
            let exchange = next.append_exchange(workspace, thread, user, assistant)
                .map_err(WorkspaceStoreError::Command)?;
            Ok((exchange, true))
        })
    }

    /// Assign an explicitly selected local working directory to this workspace.
    pub fn set_work_root(
        &mut self, workspace: WorkspaceId, directory: Option<&Path>,
    ) -> Result<WorkspaceChange, WorkspaceStoreError> {
        let (root, _held) = match directory {
            Some(path) => {
                let (root, held) = WorkspaceRoot::capture(path).map_err(WorkspaceStoreError::Folder)?;
                (Some(root), Some(held))
            }
            None => (None, None),
        };
        self.update(|next| {
            let change = next.set_work_root(workspace, root).map_err(WorkspaceStoreError::Command)?;
            Ok((change, change != WorkspaceChange::Unchanged))
        })
    }

    /// List immediate child folders and HWP/HWPX documents for the specified working root.
    pub fn list_work_root(
        &self, workspace: WorkspaceId, relative: &FolderRelativePath,
    ) -> Result<FolderListing, WorkspaceRootError> {
        self.current_work_root(workspace)?.list(relative)
    }

    /// Resolve a checked relative directory under the specified workspace's bound root.
    pub fn resolve_work_root_directory(
        &self, workspace: WorkspaceId, relative: &FolderRelativePath,
    ) -> Result<ResolvedWorkspaceDirectory, WorkspaceRootError> {
        self.current_work_root(workspace)?.resolve(relative)
    }

    /// Validate a Shell-selected save parent and keep its directory chain pinned.
    pub fn resolve_work_root_save_parent(
        &self, workspace: WorkspaceId, selected_parent: &Path,
    ) -> Result<ResolvedWorkspaceDirectory, WorkspaceRootError> {
        self.current_work_root(workspace)?.resolve_save_parent(selected_parent)
    }

    /// Open a checked relative file without mutating the working directory.
    pub fn open_work_root_file(
        &self, workspace: WorkspaceId, relative: &FolderRelativePath,
    ) -> Result<OpenedWorkspaceFile, WorkspaceRootError> {
        self.current_work_root(workspace)?.open_file(relative)
    }

    fn current_work_root(&self, workspace: WorkspaceId) -> Result<&WorkspaceRoot, WorkspaceRootError> {
        if load_snapshot_bytes(&self.directory.join(SNAPSHOT_FILE)).map_err(WorkspaceRootError::Store)?
            != self.snapshot_bytes
        {
            return Err(WorkspaceRootError::Store(WorkspaceStoreError::StaleState));
        }
        self.state.workspace(workspace).and_then(|workspace| workspace.work_root())
            .ok_or(WorkspaceRootError::NotAssigned)
    }

    /// Rebinds an existing linked folder from the current workspace without changing its ID.
    pub fn relink_folder(
        &mut self, workspace: WorkspaceId, revision: u64, folder: FolderId, directory: &Path,
    ) -> Result<(), WorkspaceStoreError> {
        self.refresh()?;
        if self.state.revision() != revision || self.state.active_workspace() != Some(workspace) {
            return Err(WorkspaceStoreError::StaleState);
        }
        self.state.linked_folder(workspace, folder)
            .ok_or(WorkspaceStoreError::Command(WorkspaceError::FolderNotInWorkspace))?;
        let held = CheckedDirectory::open(directory).map_err(WorkspaceStoreError::Folder)?;
        let canonical = held.canonical_path().map_err(WorkspaceStoreError::Folder)?;
        self.update(|next| {
            next.relink_folder(workspace, folder, canonical).map_err(WorkspaceStoreError::Command)?;
            Ok(((), true))
        })
    }

    pub fn attach_folder(&mut self, workspace: WorkspaceId, directory: &Path) -> Result<FolderId, WorkspaceStoreError> {
        self.update(|next| {
            next.workspace(workspace).ok_or(WorkspaceStoreError::Command(WorkspaceError::UnknownWorkspace))?;
            let directory = CheckedDirectory::open(directory).map_err(WorkspaceStoreError::Folder)?
                .canonical_path().map_err(WorkspaceStoreError::Folder)?;
            let folder = next.attach_folder(workspace, directory).map_err(WorkspaceStoreError::Command)?;
            Ok((folder, true))
        })
    }

    /// Records only the selected file and its display name in the active workspace.
    pub fn attach_reference_file(
        &mut self, workspace: WorkspaceId, path: &Path, display_name: &str,
    ) -> Result<LinkedFileId, WorkspaceStoreError> {
        self.refresh()?;
        if self.state.active_workspace() != Some(workspace) {
            return Err(WorkspaceStoreError::Command(WorkspaceError::InactiveReferenceWorkspace));
        }
        self.attach_reference_file_at_revision(workspace, self.state.revision(), path, display_name)
    }

    /// Registers a file selected against the specified workspace revision.
    pub fn attach_reference_file_at_revision(
        &mut self, workspace: WorkspaceId, revision: u64, path: &Path, display_name: &str,
    ) -> Result<LinkedFileId, WorkspaceStoreError> {
        self.update(|next| {
            if next.revision() != revision || next.active_workspace() != Some(workspace) {
                return Err(WorkspaceStoreError::StaleState);
            }
            let (path, identity, hold) = LinkedReferenceFile::capture(path).map_err(WorkspaceStoreError::Folder)?;
            let id = next.attach_reference_file(workspace, path, display_name, identity).map_err(WorkspaceStoreError::Command)?;
            Ok(((id, hold), true))
        }).map(|(id, _hold)| id)
    }

    pub fn detach_reference_file(&mut self, workspace: WorkspaceId, id: LinkedFileId) -> Result<(), WorkspaceStoreError> {
        self.update(|next| {
            next.detach_reference_file(workspace, id).map_err(WorkspaceStoreError::Command)?;
            Ok(((), true))
        })
    }

    /// Rename only the displayed registration at the reviewed workspace revision.
    pub fn rename_reference_file(
        &mut self, workspace: WorkspaceId, revision: u64, id: LinkedFileId, name: &str,
    ) -> Result<bool, WorkspaceStoreError> {
        self.update(|next| {
            if next.revision() != revision || next.active_workspace() != Some(workspace) {
                return Err(WorkspaceStoreError::StaleState);
            }
            let changed = next.rename_reference_file(workspace, id, name).map_err(WorkspaceStoreError::Command)?;
            Ok((changed, changed))
        })
    }

    /// Rebinds the selected registration to a checked original while retaining its ID and label.
    pub fn relink_reference_file(
        &mut self, workspace: WorkspaceId, revision: u64, id: LinkedFileId, path: &Path,
    ) -> Result<(), WorkspaceStoreError> {
        self.refresh()?;
        if self.state.revision() != revision || self.state.active_workspace() != Some(workspace) {
            return Err(WorkspaceStoreError::StaleState);
        }
        if !self.state.workspace(workspace).is_some_and(|scope| scope.linked_reference_files().iter().any(|file| file.id() == id)) {
            return Err(WorkspaceStoreError::Command(WorkspaceError::ReferenceFileNotInWorkspace));
        }
        let (path, identity, _hold) = LinkedReferenceFile::capture(path).map_err(WorkspaceStoreError::Folder)?;
        self.update(|next| {
            next.relink_reference_file(workspace, id, path, identity).map_err(WorkspaceStoreError::Command)?;
            Ok(((), true))
        })
    }

    pub fn read_reference_file(
        &mut self, workspace: WorkspaceId, id: LinkedFileId,
    ) -> Result<(Vec<u8>, LinkedFileIdentity), WorkspaceStoreError> {
        let (bytes, identity, _) = self.read_reference_file_held(workspace, id)?;
        Ok((bytes, identity))
    }

    pub fn read_reference_file_held(
        &mut self, workspace: WorkspaceId, id: LinkedFileId,
    ) -> Result<(Vec<u8>, LinkedFileIdentity, super::LinkedDocumentHold), WorkspaceStoreError> {
        self.refresh()?;
        if self.state.active_workspace() != Some(workspace) {
            return Err(WorkspaceStoreError::Command(WorkspaceError::InactiveReferenceWorkspace));
        }
        let revision = self.state.revision();
        let file = self.state.workspace(workspace).and_then(|scope| scope.linked_reference_files().iter().find(|file| file.id() == id))
            .ok_or(WorkspaceStoreError::Command(WorkspaceError::ReferenceFileNotInWorkspace))?;
        let (bytes, identity, hold) = file.read().map_err(WorkspaceStoreError::Folder)?;
        self.refresh()?;
        if self.state.revision() != revision || self.state.active_workspace() != Some(workspace) {
            return Err(WorkspaceStoreError::StaleState);
        }
        Ok((bytes, identity, hold))
    }

    pub fn rename_folder_display(
        &mut self, workspace: WorkspaceId, revision: u64, folder: FolderId, name: &str,
    ) -> Result<bool, WorkspaceStoreError> {
        self.update(|next| {
            if next.revision() != revision || next.active_workspace() != Some(workspace) {
                return Err(WorkspaceStoreError::StaleState);
            }
            let changed = next.rename_folder_display(workspace, folder, name).map_err(WorkspaceStoreError::Command)?;
            Ok((changed, changed))
        })
    }

    pub fn detach_folder(&mut self, workspace: WorkspaceId, folder: FolderId) -> Result<(), WorkspaceStoreError> {
        self.update(|next| {
            next.detach_folder(workspace, folder).map_err(WorkspaceStoreError::Command)?;
            Ok(((), true))
        })
    }

    pub fn list_folder(
        &self, workspace: WorkspaceId, folder: FolderId, relative: &FolderRelativePath,
    ) -> Result<FolderListing, LinkedFolderError> {
        self.state.linked_folder(workspace, folder).ok_or(LinkedFolderError::NotAttached)?.list(relative)
    }

    /// Reads exactly one explicitly selected document under this workspace's linked root.
    pub fn read_linked_document(
        &self, workspace: WorkspaceId, folder: FolderId, relative: &FolderRelativePath,
    ) -> Result<Vec<u8>, LinkedFolderError> {
        self.state.linked_folder(workspace, folder).ok_or(LinkedFolderError::NotAttached)?.read_document(relative)
    }

    /// Read an approved relative path and obtain its file ID from the same Windows handle.
    pub fn read_linked_original_snapshot(
        &self, workspace: WorkspaceId, folder: FolderId, path: &FolderRelativePath,
    ) -> Result<(Vec<u8>, super::LinkedFileIdentity), LinkedFolderError> {
        let linked = self.state().linked_folder(workspace, folder).ok_or(LinkedFolderError::NotAttached)?;
        let (bytes, identity) = linked.read_document_snapshot(path, true)?;
        let identity = identity.ok_or_else(|| io::Error::other("linked file identity unavailable"))?;
        Ok((bytes, identity))
    }

    pub fn read_linked_original_held(
        &self, workspace: WorkspaceId, folder: FolderId, path: &FolderRelativePath,
    ) -> Result<(Vec<u8>, super::LinkedFileIdentity, super::LinkedDocumentHold), LinkedFolderError> {
        self.read_linked_original_held_with_budget(workspace, folder, path, None)
    }

    pub fn read_linked_original_held_with_budget(
        &self, workspace: WorkspaceId, folder: FolderId, path: &FolderRelativePath, budget: Option<&mut u64>,
    ) -> Result<(Vec<u8>, super::LinkedFileIdentity, super::LinkedDocumentHold), LinkedFolderError> {
        let linked = self.state().linked_folder(workspace, folder).ok_or(LinkedFolderError::NotAttached)?;
        let (bytes, identity, hold) = linked.read_document_held_with_budget(path, true, budget)?;
        let identity = identity.ok_or_else(|| io::Error::other("linked file identity unavailable"))?;
        Ok((bytes, identity, hold))
    }

    pub(super) fn activity_snapshot(&self) -> Result<(LinkedFileIdentity, [u8; 32]), WorkspaceStoreError> {
        let (identity, bytes) = read_activity_snapshot(self.directory())?;
        if self.snapshot_bytes.as_deref() != Some(bytes.as_slice()) {
            return Err(WorkspaceStoreError::StaleState);
        }
        Ok((identity, Sha256::digest(bytes).into()))
    }

    pub(super) fn update<T>(
        &mut self, edit: impl FnOnce(&mut WorkspaceState) -> Result<(T, bool), WorkspaceStoreError>,
    ) -> Result<T, WorkspaceStoreError> {
        self.update_snapshot(true, edit)
    }

    fn update_snapshot<T>(
        &mut self, advance_revision: bool,
        edit: impl FnOnce(&mut WorkspaceState) -> Result<(T, bool), WorkspaceStoreError>,
    ) -> Result<T, WorkspaceStoreError> {
        let _lock = self.lock_for_write()?;
        let destination = self.directory.join(SNAPSHOT_FILE);
        if load_snapshot(&destination)?.1 != self.snapshot_bytes {
            return Err(WorkspaceStoreError::StaleState);
        }
        let mut next = self.state.clone();
        let (change, changed) = edit(&mut next)?;
        if changed {
            if advance_revision {
                next.advance_revision().map_err(WorkspaceStoreError::Command)?;
            }
            let bytes = self.publish(&destination, &next)?;
            self.state = next;
            self.snapshot_bytes = Some(bytes);
        }
        Ok(change)
    }

    fn lock_for_write(&self) -> Result<File, WorkspaceStoreError> {
        let path = self.directory.join(LOCK_FILE);
        regular_metadata(&path)?;
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        if !lock.metadata()?.is_file() {
            return Err(WorkspaceStoreError::InvalidEntry);
        }
        match lock.try_lock() {
            Ok(()) => Ok(lock),
            Err(TryLockError::WouldBlock) => Err(WorkspaceStoreError::Busy),
            Err(TryLockError::Error(error)) => Err(WorkspaceStoreError::Io(error)),
        }
    }

    fn publish(&self, path: &Path, state: &WorkspaceState) -> Result<Vec<u8>, WorkspaceStoreError> {
        let data = encode_snapshot(state)?;
        let mut staged = NamedTempFile::new_in(&self.directory)?;
        let file = staged.as_file_mut();
        file.write_all(&data)?;
        file.sync_all()?;
        file.seek(SeekFrom::Start(0))?;
        let staged_bytes = read_snapshot_bytes(file)?;
        if staged_bytes != data || &decode_snapshot(&staged_bytes)? != state {
            return Err(WorkspaceStoreError::CorruptSnapshot);
        }
        if load_snapshot_bytes(path)? != self.snapshot_bytes {
            return Err(WorkspaceStoreError::StaleState);
        }
        if self.snapshot_bytes.is_some() {
            persist_replacing(staged, path)?;
        } else {
            staged.persist_noclobber(path).map_err(|error| match error.error.kind() {
                io::ErrorKind::AlreadyExists => WorkspaceStoreError::StaleState,
                _ => error.error.into(),
            })?;
        }
        Ok(data)
    }
}

/// Replaces the published snapshot, waiting out a brief sharing violation.
///
/// On Windows an antivirus or indexer can hold `workspaces.json` open for a moment, and the
/// replacing rename then fails with `ERROR_ACCESS_DENIED`. The write lock is held throughout,
/// so retrying cannot overwrite another writer's state. Any other error returns at once.
fn persist_replacing(mut staged: NamedTempFile, path: &Path) -> io::Result<()> {
    const ATTEMPTS: u32 = 9;
    let mut delay = Duration::from_millis(5);
    for attempt in 1..=ATTEMPTS {
        match staged.persist(path) {
            Ok(_) => return Ok(()),
            Err(error) if error.error.kind() == io::ErrorKind::PermissionDenied && attempt < ATTEMPTS => {
                staged = error.file;
                std::thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(200));
            }
            Err(error) => return Err(error.error),
        }
    }
    unreachable!("the last attempt returns")
}

fn encode_snapshot(state: &WorkspaceState) -> Result<Vec<u8>, WorkspaceStoreError> {
    if !state.is_valid() {
        return Err(WorkspaceStoreError::CorruptSnapshot);
    }
    let schema = if state.has_agent_runs() { AGENT_RUN_SCHEMA_VERSION }
        else if state.has_activity() { ACTIVITY_SCHEMA_VERSION } else { LEGACY_SCHEMA_VERSION };
    let data = serde_json::to_vec(&Snapshot { schema, state })
        .map_err(|_| WorkspaceStoreError::CorruptSnapshot)?;
    if data.len() > MAX_SNAPSHOT_BYTES {
        return Err(WorkspaceStoreError::TooLarge);
    }
    Ok(data)
}

fn summarize(state: &WorkspaceState) -> Vec<ImportedWorkspaceSummary> {
    state.workspaces().iter().map(|workspace| ImportedWorkspaceSummary {
        name: workspace.name().to_owned(),
        active: state.active_workspace() == Some(workspace.id()),
        chats: workspace.threads().len(),
        messages: workspace.threads().iter().map(|thread| thread.messages().len()).sum(),
        active_chat: workspace.threads().iter()
            .find(|thread| thread.id() == workspace.active_thread())
            .map(|thread| thread.title().to_owned()).unwrap_or_default(),
    }).collect()
}

fn legacy_digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn read_legacy_source(source: &Path) -> Result<(File, Vec<u8>), WorkspaceStoreError> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

    if !source.is_absolute()
        || !source.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        || !source.file_name().is_some_and(|name| !name.as_encoded_bytes().contains(&b':'))
    {
        return Err(WorkspaceStoreError::InvalidEntry);
    }
    const SHARE_READ: u32 = 1;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const REPARSE_POINT: u32 = 0x0400;
    let file = OpenOptions::new().read(true).share_mode(SHARE_READ)
        .custom_flags(OPEN_REPARSE_POINT).open(source)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 {
        return Err(WorkspaceStoreError::InvalidEntry);
    }
    if metadata.len() > MAX_SNAPSHOT_BYTES as u64 {
        return Err(WorkspaceStoreError::TooLarge);
    }
    let bytes = read_snapshot_bytes(&file)?;
    Ok((file, bytes))
}

fn regular_metadata(path: &Path) -> Result<Option<Metadata>, WorkspaceStoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(Some(metadata)),
        Ok(_) => Err(WorkspaceStoreError::InvalidEntry),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn load_snapshot(path: &Path) -> Result<(WorkspaceState, Option<Vec<u8>>), WorkspaceStoreError> {
    let bytes = load_snapshot_bytes(path)?;
    let state = bytes.as_deref().map(decode_snapshot).transpose()?.unwrap_or_default();
    Ok((state, bytes))
}

fn load_snapshot_bytes(path: &Path) -> Result<Option<Vec<u8>>, WorkspaceStoreError> {
    let Some(metadata) = regular_metadata(path)? else {
        return Ok(None);
    };
    if metadata.len() > MAX_SNAPSHOT_BYTES as u64 {
        return Err(WorkspaceStoreError::TooLarge);
    }
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(WorkspaceStoreError::InvalidEntry);
    }
    read_snapshot_bytes(file).map(Some)
}

fn read_activity_snapshot(directory: &Path) -> Result<(LinkedFileIdentity, Vec<u8>), WorkspaceStoreError> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let path = directory.join(SNAPSHOT_FILE);
    if regular_metadata(&path)?.is_none() {
        return Err(WorkspaceStoreError::StaleState);
    }
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const REPARSE_POINT: u32 = 0x0400;
    let file = OpenOptions::new().read(true).custom_flags(OPEN_REPARSE_POINT).open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & REPARSE_POINT != 0 {
        return Err(WorkspaceStoreError::InvalidEntry);
    }
    let identity = LinkedFileIdentity::read(&file)?;
    Ok((identity, read_snapshot_bytes(&file)?))
}

pub(super) fn verify_activity_snapshot(
    directory: &Path, expected: (LinkedFileIdentity, [u8; 32]),
) -> Result<(), WorkspaceStoreError> {
    let (identity, bytes) = read_activity_snapshot(directory)?;
    if (identity, <[u8; 32]>::from(Sha256::digest(bytes))) != expected {
        return Err(WorkspaceStoreError::StaleState);
    }
    Ok(())
}

fn read_snapshot_bytes(read: impl Read) -> Result<Vec<u8>, WorkspaceStoreError> {
    let mut data = Vec::new();
    read.take(MAX_SNAPSHOT_BYTES as u64 + 1).read_to_end(&mut data)?;
    if data.len() > MAX_SNAPSHOT_BYTES {
        return Err(WorkspaceStoreError::TooLarge);
    }
    Ok(data)
}

fn decode_snapshot(data: &[u8]) -> Result<WorkspaceState, WorkspaceStoreError> {
    let header: SnapshotHeader = serde_json::from_slice(data).map_err(|_| WorkspaceStoreError::CorruptSnapshot)?;
    if !matches!(header.schema, LEGACY_SCHEMA_VERSION | ACTIVITY_SCHEMA_VERSION | AGENT_RUN_SCHEMA_VERSION) {
        return Err(WorkspaceStoreError::UnsupportedSchema(header.schema));
    }
    let Snapshot { schema, state }: Snapshot<WorkspaceState> =
        serde_json::from_slice(data).map_err(|_| WorkspaceStoreError::CorruptSnapshot)?;
    if !state.is_valid() || (schema == LEGACY_SCHEMA_VERSION && state.has_activity())
        || (schema != AGENT_RUN_SCHEMA_VERSION && state.has_agent_runs())
    {
        return Err(WorkspaceStoreError::CorruptSnapshot);
    }
    Ok(state)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "exchange_tests.rs"]
mod exchange_tests;

#[cfg(test)]
#[path = "store_state_tests.rs"]
mod state_tests;
