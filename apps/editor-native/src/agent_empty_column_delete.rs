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
        Self::prepare_checked(editor, selection, require_flat_column_owner)
    }

    fn prepare_checked(
        editor: &Jueony, selection: Selection,
        verify_owner: impl FnOnce(&Jueony, Selection) -> Result<(), AgentEditError>,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let column = cell.column;
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        verify_owner(editor, selection)?;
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

#[cfg(test)]
pub(super) fn assert_hwp_reverse_trial(
    editor: &mut Jueony, selection: Selection, original: &[u8], expected: &jueony_editor_native::PageLayout,
) {
    use jueony_editor_native::{DocumentError, DocumentFormat};
    let Selection { version, cell, .. } = selection;
    let check = |editor: &Jueony, selection: Selection| {
        if selection.format != DocumentFormat::Hwp || selection.page != 0
            || (selection.cell.row, selection.cell.column, selection.cell.paragraph) != (0, 1, 0)
            || !editor.a038_hwp_empty_tail(selection.version, selection.cell.table)
        {
            return Err(AgentEditError::ProtectedRange);
        }
        editor.verified_view_source(selection.version).map_err(|_| AgentEditError::SourceChanged)
    };
    let source = check(editor, selection).unwrap();
    assert!(matches!(EmptyColumnDeleteReview::prepare(editor, selection), Err(AgentEditError::ProtectedRange)));
    let (review, _) = EmptyColumnDeleteReview::prepare_checked(editor, selection,
        |editor, selection| check(editor, selection).map(|_| ())).unwrap();
    let wrong = Selection { cell: jueony_editor_native::CellParagraph { column: 2, ..cell }, ..selection };
    assert_eq!(check(editor, wrong), Err(AgentEditError::ProtectedRange));
    assert_eq!(check(editor, selection).unwrap(), source);
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    let before = editor.page_layout(version, 0..1).unwrap();
    let before_bytes = editor.encode_document(version, selection.format).unwrap();
    let deleted = review.apply_approved(editor, selection).unwrap();
    assert_eq!(deleted.revision, version.revision + 1);
    assert_eq!(&editor.page_layout(deleted, 0..1).unwrap(), expected);
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("reversed.hwp");
    let mut copy = jueony_editor_native::open();
    let bytes = editor.encode_document(deleted, selection.format).unwrap();
    let copy_version = copy.open_document(&bytes).unwrap();
    copy.save_new_file(copy_version, path.clone()).unwrap();
    let reopened = copy.open_file(path).unwrap();
    verify_copy(editor, deleted, &copy, reopened).unwrap();
    let undone = editor.undo(deleted).unwrap();
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
    assert_eq!(editor.encode_document(undone, selection.format).unwrap(), before_bytes);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(source.path).unwrap(), original);
}
