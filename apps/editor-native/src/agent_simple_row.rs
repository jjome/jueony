use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::agent_split_primary::bound_source;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct SimpleRowReview {
    owner: SplitPrimaryTarget,
    row: u16,
}

impl SimpleRowReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let row = cell.row.checked_add(1).ok_or(AgentEditError::InvalidRange)?;
        verify_writable_source(editor, version)?;
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        preflight_document(editor, version, format, |copy, version| {
            copy.insert_simple_table_row(version, cell.table, row).map(|receipt| receipt.version).map_err(document_error)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        let review = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after: format!("선택 행 바로 아래에 빈 행 하나 삽입 ({}행)", u32::from(row) + 1),
            changed: 1,
        };
        Ok((Self { owner, row }, review))
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        verify_writable_source(editor, version)?;
        editor.insert_simple_table_row(version, cell.table, self.row).map(|receipt| receipt.version).map_err(document_error)
    }
}

fn verify_writable_source(editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
    if let Some((path, _)) = bound_source(editor, version)? {
        let metadata = std::fs::metadata(path).map_err(|_| AgentEditError::SourceUnavailable)?;
        if metadata.permissions().readonly() {
            return Err(AgentEditError::ProtectedRange);
        }
    }
    Ok(())
}
