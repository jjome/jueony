use super::{HistoryError, VersionId, WorkspaceHistory};
use crate::{
    DocumentError, DocumentFormat, Jueony,
    document_compare::{
        ComparisonDestination, ComparisonSelection, ComparisonSide, DocumentCompareError,
        DocumentComparison, compare_documents_with_flat_table,
    },
    file_storage::bytes_format,
    workspaces::{WorkspaceId, WorkspaceStore},
};
use std::fmt;

#[derive(Debug)]
pub enum HistoryVersionCompareError {
    History(HistoryError),
    WorkspaceChanged,
    SameVersion,
    VersionUnavailable(ComparisonSide),
    FormatMismatch(ComparisonSide),
    Open(ComparisonSide, DocumentError),
    Compare(DocumentCompareError),
}

impl fmt::Display for HistoryVersionCompareError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::History(error) => error.fmt(output),
            Self::WorkspaceChanged => output.write_str("활성 업무가 변경됐습니다. 이력을 다시 열어 주세요."),
            Self::SameVersion => output.write_str("서로 다른 저장 버전 두 개를 선택하세요."),
            Self::VersionUnavailable(side) => write!(output, "{side} 저장 버전이 없거나 선택 이후 변경됐습니다."),
            Self::FormatMismatch(side) => write!(output, "{side} 저장 버전의 문서 형식이 이력과 다릅니다."),
            Self::Open(side, _) => write!(output, "{side} 저장 버전의 문서를 열 수 없습니다."),
            Self::Compare(error) => error.fmt(output),
        }
    }
}

impl std::error::Error for HistoryVersionCompareError {}

/// The report owns two privately opened snapshots. Its coordinates belong only to those snapshots.
pub struct HistoryVersionComparison {
    workspace: WorkspaceId,
    document: String,
    format: DocumentFormat,
    before: VersionId,
    after: VersionId,
    editor: Jueony,
    report: DocumentComparison,
}

impl HistoryVersionComparison {
    pub fn scope(&self) -> (WorkspaceId, &str, DocumentFormat) {
        (self.workspace, &self.document, self.format)
    }

    pub fn version_id(&self, side: ComparisonSide) -> &VersionId {
        match side {
            ComparisonSide::Before => &self.before,
            ComparisonSide::After => &self.after,
        }
    }

    pub fn report(&self) -> &DocumentComparison {
        &self.report
    }

    pub fn resolve_destination(
        &self, side: ComparisonSide, selection: ComparisonSelection,
    ) -> Result<Option<ComparisonDestination>, DocumentCompareError> {
        self.report.resolve_destination(&self.editor, &self.editor, side, selection)
    }
}

#[cfg(test)]
#[path = "history_version_compare_tests.rs"]
mod tests;

/// Compare two exact history rows in the active workspace, in the order supplied by the caller.
/// The document ID and format must come from the same selection scope as the two rows.
pub fn compare_workspace_versions(
    store: &mut WorkspaceStore, workspace: WorkspaceId, document: &str, format: DocumentFormat,
    before: &VersionId, after: &VersionId,
) -> Result<HistoryVersionComparison, HistoryVersionCompareError> {
    use HistoryVersionCompareError as Error;

    store.refresh().map_err(|error| Error::History(HistoryError::Workspace(error)))?;
    if store.state().active_workspace() != Some(workspace) {
        return Err(Error::WorkspaceChanged);
    }
    if before == after {
        return Err(Error::SameVersion);
    }
    let generation = store.state().revision();
    let history = WorkspaceHistory::open_existing(store, workspace).map_err(Error::History)?
        .ok_or(Error::VersionUnavailable(ComparisonSide::Before))?;
    let mut editor = crate::open();
    let mut open = |id: &VersionId, side| {
        let bytes = history.read_version(document, format, id).map_err(Error::History)?
            .ok_or(Error::VersionUnavailable(side))?;
        if bytes_format(&bytes) != Some(format) {
            return Err(Error::FormatMismatch(side));
        }
        editor.open_document(&bytes).map_err(|error| Error::Open(side, error))
    };
    let before_version = open(before, ComparisonSide::Before)?;
    let after_version = open(after, ComparisonSide::After)?;
    let report = compare_documents_with_flat_table(&editor, before_version, &editor, after_version)
        .map_err(Error::Compare)?;
    store.refresh().map_err(|error| Error::History(HistoryError::Workspace(error)))?;
    if store.state().active_workspace() != Some(workspace) || store.state().revision() != generation {
        return Err(Error::WorkspaceChanged);
    }
    Ok(HistoryVersionComparison {
        workspace, document: document.to_owned(), format, before: before.clone(), after: after.clone(), editor, report,
    })
}
