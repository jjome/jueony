use crate::{
    DocumentFormat, SaveReceipt,
    workspaces::{WorkspaceId, WorkspaceStore, WorkspaceStoreError},
};
use jueony_document_history_gix::{Format, WorkspaceHistory as Repository};

#[derive(Debug)]
pub enum HistoryError {
    Workspace(WorkspaceStoreError),
    MissingWorkspace,
    Backend(jueony_document_history_gix::Error),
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
