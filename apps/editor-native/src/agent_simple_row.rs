use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowInsertion {
    BelowSelection,
    BeforeFirstRepeatedTableBodyRow,
}

impl RowInsertion {
    fn apply(
        self, editor: &mut Jueony, version: DocumentVersion,
        table: jueony_editor_native::TableAddress, row: u16,
    ) -> Result<DocumentVersion, AgentEditError> {
        let result = match self {
            Self::BelowSelection => editor.insert_simple_table_row(version, table, row),
            Self::BeforeFirstRepeatedTableBodyRow => editor.insert_repeated_first_body_row(version, table, row),
        };
        result.map(|receipt| receipt.version).map_err(document_error)
    }
}

pub(crate) struct SimpleRowReview {
    insertion: RowInsertion,
    owner: SplitPrimaryTarget,
    row: u16,
}

impl SimpleRowReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, insertion: RowInsertion) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let row = match insertion {
            RowInsertion::BelowSelection => cell.row.checked_add(1).ok_or(AgentEditError::InvalidRange)?,
            RowInsertion::BeforeFirstRepeatedTableBodyRow => cell.row,
        };
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        preflight_document(editor, version, format, |copy, version| {
            insertion.apply(copy, version, cell.table, row)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        let review = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after: match insertion {
                RowInsertion::BelowSelection => format!("선택 행 바로 아래에 빈 행 하나 삽입 ({}행)", u32::from(row) + 1),
                RowInsertion::BeforeFirstRepeatedTableBodyRow => format!("반복 제목을 유지하고 첫 본문 행 앞에 빈 행 하나 삽입 ({}행)", u32::from(row) + 1),
            },
            changed: 1,
        };
        Ok((Self { owner, row, insertion }, review))
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        self.insertion.apply(editor, version, cell.table, self.row)
    }
}
