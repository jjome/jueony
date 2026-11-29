use crate::{
    DocumentFormat, SaveReceipt,
    workspaces::{FolderRelativePath, ResolvedWorkspaceDirectory, WorkspaceId, WorkspaceRootError, WorkspaceStore, WorkspaceStoreError},
};
use jueony_document_history_gix::{Format, WorkspaceHistory as Repository};
pub use jueony_document_history_gix::{LabeledVersion, Version, VersionId};
use std::{fmt, path::Path};
pub use crate::automatic_history::ApprovedEditHistory;

#[path = "history_version_compare.rs"]
mod version_compare;
pub use version_compare::{HistoryVersionComparison, HistoryVersionCompareError, compare_workspace_versions};

#[derive(Debug)]
pub enum HistoryError {
    Workspace(WorkspaceStoreError),
    MissingWorkspace,
    WorkRoot(WorkspaceRootError),
    Backend(jueony_document_history_gix::Error),
}

impl fmt::Display for HistoryError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Workspace(_) => "업무 상태를 확인할 수 없습니다.",
            Self::MissingWorkspace => "업무를 찾을 수 없습니다.",
            Self::WorkRoot(_) => "업무 작업 폴더를 확인할 수 없습니다.",
            Self::Backend(_) => "Git 이력 저장소를 확인할 수 없습니다.",
        })
    }
}

impl std::error::Error for HistoryError {}

pub(crate) fn authorize_save_path(
    store: &mut WorkspaceStore, workspace: WorkspaceId, path: &Path,
) -> Result<ResolvedWorkspaceDirectory, HistoryError> {
    let parent = path.parent().ok_or(HistoryError::WorkRoot(WorkspaceRootError::OutsideRoot))?;
    let name = path.file_name().ok_or(HistoryError::WorkRoot(WorkspaceRootError::OutsideRoot))?;
    FolderRelativePath::parse(Path::new(name)).map_err(|error| HistoryError::WorkRoot(error.into()))?;
    store.refresh().map_err(HistoryError::Workspace)?;
    store.resolve_work_root_save_parent(workspace, parent).map_err(HistoryError::WorkRoot)
}

pub struct WorkspaceSaveOutcome {
    pub receipt: SaveReceipt,
    pub history: Result<(), HistoryError>,
}

pub struct WorkspaceHistory(Repository);

impl WorkspaceHistory {
    pub fn open_existing(store: &mut WorkspaceStore, workspace: WorkspaceId) -> Result<Option<Self>, HistoryError> {
        let scope = store.history_scope(workspace).map_err(HistoryError::Workspace)?
            .ok_or(HistoryError::MissingWorkspace)?;
        Repository::open_existing(scope).map(|history| history.map(Self)).map_err(HistoryError::Backend)
    }

    pub fn open(store: &mut WorkspaceStore, workspace: WorkspaceId) -> Result<Self, HistoryError> {
        let scope = store.history_scope(workspace).map_err(HistoryError::Workspace)?
            .ok_or(HistoryError::MissingWorkspace)?;
        Repository::open(scope).map(Self).map_err(HistoryError::Backend)
    }

    pub(crate) fn record_verified(
        &self, document: &str, name: &str, receipt: &SaveReceipt, bytes: &[u8],
    ) -> Result<(), HistoryError> {
        self.0.record_and_schedule_pack(document, history_format(receipt.format), name, bytes)
            .map_err(HistoryError::Backend)
    }

    pub fn read(&self, document: &str, format: DocumentFormat, name: &str) -> Result<Option<Vec<u8>>, HistoryError> {
        self.0.read(document, history_format(format), name).map_err(HistoryError::Backend)
    }

    pub(crate) fn record_edit(
        &self, document: &str, format: DocumentFormat, name: &str, before: &[u8], after: &[u8],
    ) -> Result<(), HistoryError> {
        self.0.record_edit(document, history_format(format), name, before, after).map_err(HistoryError::Backend)
    }

    pub fn read_before_version(&self, document: &str, format: DocumentFormat, id: &VersionId) -> Result<Option<Vec<u8>>, HistoryError> {
        self.0.read_before_version(document, history_format(format), id).map_err(HistoryError::Backend)
    }

    pub fn versions(&self, document: &str, format: DocumentFormat) -> Result<Vec<Version>, HistoryError> {
        self.0.versions(document, history_format(format)).map_err(HistoryError::Backend)
    }

    pub fn read_version(&self, document: &str, format: DocumentFormat, id: &VersionId) -> Result<Option<Vec<u8>>, HistoryError> {
        self.0.read_version(document, history_format(format), id).map_err(HistoryError::Backend)
    }

    pub fn label_version(
        &self, document: &str, format: DocumentFormat, id: &VersionId, label: &str,
    ) -> Result<(), HistoryError> {
        self.0.label_version(document, history_format(format), id, label).map_err(HistoryError::Backend)
    }

    pub fn remove_label(
        &self, document: &str, format: DocumentFormat, id: &VersionId, label: &str,
    ) -> Result<(), HistoryError> {
        self.0.remove_label(document, history_format(format), id, label).map_err(HistoryError::Backend)
    }

    pub fn version_by_label(&self, document: &str, format: DocumentFormat, label: &str) -> Result<Option<Version>, HistoryError> {
        self.0.version_by_label(document, history_format(format), label).map_err(HistoryError::Backend)
    }

    pub fn labeled_versions(&self, document: &str, format: DocumentFormat) -> Result<Vec<LabeledVersion>, HistoryError> {
        self.0.labeled_versions(document, history_format(format)).map_err(HistoryError::Backend)
    }
}

fn history_format(format: DocumentFormat) -> Format {
    match format {
        DocumentFormat::Hwp => Format::Hwp,
        DocumentFormat::Hwpx => Format::Hwpx,
    }
}

#[cfg(test)]
#[path = "document_history_tests.rs"]
mod tests;
