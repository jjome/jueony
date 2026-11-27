use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::agent_simple_column::require_flat_column_owner;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct EmptyColumnDeleteReview {
    owner: SplitPrimaryTarget,
    column: u16,
}

impl EmptyColumnDeleteReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let column = cell.column;
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        require_flat_column_owner(editor, selection)?;
        preflight_document(editor, version, format, |copy, version| {
            copy.delete_empty_table_column(version, cell.table, column).map(|(version, _)| version).map_err(document_error)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        let review = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after: format!("선택한 빈 열 삭제 ({}열)", u32::from(column) + 1),
            changed: 1,
        };
        Ok((Self { owner, column }, review))
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        editor.delete_empty_table_column(version, cell.table, self.column).map(|(version, _)| version).map_err(document_error)
    }
}
