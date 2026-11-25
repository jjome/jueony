use crate::{
    DocumentFormat, SaveReceipt,
    workspaces::{FolderRelativePath, ResolvedWorkspaceDirectory, WorkspaceId, WorkspaceRootError, WorkspaceStore, WorkspaceStoreError},
};
use jueony_document_history_gix::{Format, WorkspaceHistory as Repository};
use std::path::Path;

#[derive(Debug)]
pub enum HistoryError {
    Workspace(WorkspaceStoreError),
    MissingWorkspace,
    WorkRoot(WorkspaceRootError),
    Backend(jueony_document_history_gix::Error),
}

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
    pub fn open(store: &mut WorkspaceStore, workspace: WorkspaceId) -> Result<Self, HistoryError> {
        let scope = store.history_scope(workspace).map_err(HistoryError::Workspace)?
            .ok_or(HistoryError::MissingWorkspace)?;
        Repository::open(scope).map(Self).map_err(HistoryError::Backend)
    }

    pub(crate) fn record_verified(
        &self, document: &str, name: &str, receipt: &SaveReceipt, bytes: &[u8],
    ) -> Result<(), HistoryError> {
        self.0.record(document, history_format(receipt.format), name, bytes).map_err(HistoryError::Backend)
    }

    pub fn read(&self, document: &str, format: DocumentFormat, name: &str) -> Result<Option<Vec<u8>>, HistoryError> {
        self.0.read(document, history_format(format), name).map_err(HistoryError::Backend)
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
