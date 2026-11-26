use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct EmptyRowDeleteReview {
    owner: SplitPrimaryTarget,
    row: u16,
    repeated: bool,
}

impl EmptyRowDeleteReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, repeated: bool) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let row = cell.row;
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        preflight_document(editor, version, format, |copy, version| {
            delete_row(copy, version, cell.table, row, repeated)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        let mut before = format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(row) + 1, u32::from(cell.column) + 1);
        let after = if repeated {
            for column in 0..2 {
                let value = editor.cell_paragraph(version, jueony_editor_native::CellParagraph { column, paragraph: 0, ..cell })
                    .map_err(document_error)?;
                before.push_str(&format!("\r\n{}열 [셀 값 시작]{}[셀 값 끝]", column + 1, value));
            }
            format!("반복 제목 유지 · 첫 본문 행 삭제 ({}행)", u32::from(row) + 1)
        } else {
            format!("선택한 빈 행 삭제 ({}행)", u32::from(row) + 1)
        };
        let review = AgentReviewText {
            before, after,
            changed: 1,
        };
        Ok((Self { owner, row, repeated }, review))
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        delete_row(editor, version, cell.table, self.row, self.repeated)
    }
}

fn delete_row(
    editor: &mut Jueony, version: DocumentVersion, table: jueony_editor_native::TableAddress, row: u16, repeated: bool,
) -> Result<DocumentVersion, AgentEditError> {
    let result = if repeated {
        editor.delete_repeated_first_body_row(version, table, row)
    } else {
        editor.delete_empty_table_row(version, table, row)
    };
    result.map(|(version, _)| version).map_err(document_error)
}
