use jueony_editor_native::{DocumentVersion, Jueony, TableColumnSide};

use super::agent_cell_width::Selection;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct SimpleColumnReview {
    owner: SplitPrimaryTarget,
    column: u16,
}

impl SimpleColumnReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let column = cell.column;
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        preflight_document(editor, version, format, |copy, version| {
            copy.insert_table_column(version, cell.table, column, TableColumnSide::Right).map(|receipt| receipt.version).map_err(document_error)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        let review = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after: format!("선택 열 바로 오른쪽에 빈 열 하나 삽입 ({}열)", u32::from(column) + 2),
            changed: 1,
        };
        Ok((Self { owner, column }, review))
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        editor.insert_table_column(version, cell.table, self.column, TableColumnSide::Right).map(|receipt| receipt.version).map_err(document_error)
    }
}
