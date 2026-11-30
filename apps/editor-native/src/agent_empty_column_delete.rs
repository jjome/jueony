use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::agent_simple_column::{require_flat_column_owner, span_grid_owner};
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct EmptyColumnDeleteReview {
    owner: SplitPrimaryTarget,
    column: u16,
    reverse_source: Option<jueony_editor_native::view_preferences::VerifiedViewSource>,
    /// The structure list rows, recorded while the selected cell is known.
    units: Vec<crate::review_structure::StructureUnit>,
}

impl EmptyColumnDeleteReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let column = cell.column;
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        let mut span_grid = false;
        let reverse_source = match require_flat_column_owner(editor, selection) {
            Ok(()) => None,
            Err(AgentEditError::ProtectedRange) => match reverse_source(editor, selection) {
                Ok(source) => Some(source),
                Err(AgentEditError::ProtectedRange) if span_grid_owner(editor, selection)? => {
                    span_grid = true;
                    None
                }
                Err(error) => return Err(error),
            },
            Err(error) => return Err(error),
        };
        let preflight = preflight_document(editor, version, format, |copy, version| {
            delete_column(copy, version, cell.table, column)
        }, |copy, version, path| {
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy);
        match preflight {
            // The last column of a merged table or a column outside it cannot be offered.
            Err(AgentEditError::InvalidRange) if span_grid => return Err(AgentEditError::ProtectedRange),
            result => result?,
        }
        let mut after = format!("선택한 빈 열 삭제 ({}열)", u32::from(column) + 1);
        if span_grid {
            after.push_str("\r\n병합 셀 구조 유지 · 삭제 열을 지나는 가로 병합은 한 열 좁아짐");
        }
        let review = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after,
            changed: 1,
        };
        let units = {
            use crate::review_structure::{StructureKind, StructureUnit};
            let location = format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
            let merge = if span_grid { " · 지나는 가로 병합 한 열 축소" } else { "" };
            vec![StructureUnit::delete(StructureKind::Table, &location,
                &format!("빈 열 ({}열){merge}", u32::from(column) + 1))]
        };
        let token = Self { owner, column, reverse_source, units };
        if token.is_reverse() {
            token.verify(editor, selection)?;
        }
        Ok((token, review))
    }

    /// The deleted column, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }

    pub(crate) fn is_reverse(&self) -> bool {
        self.reverse_source.is_some()
    }

    pub(crate) fn verify(&self, editor: &Jueony, selection: Selection) -> Result<(), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        if let Some(expected) = &self.reverse_source {
            if reverse_source(editor, selection)? != *expected {
                return Err(AgentEditError::ChangedContext);
            }
        }
        Ok(())
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        self.verify(editor, selection)?;
        delete_column(editor, selection.version, selection.cell.table, self.column)
    }
}

/// Deletes the verified empty column, through the merged grid edit when the simple port refuses the table.
fn delete_column(
    editor: &mut Jueony, version: DocumentVersion, table: jueony_editor_native::TableAddress, column: u16,
) -> Result<DocumentVersion, AgentEditError> {
    match editor.delete_empty_table_column(version, table, column) {
        Err(jueony_editor_native::DocumentError::Unsupported) => editor.edit_merged_table_grid(
            version, table, jueony_editor_native::MergedTableEdit::DeleteColumn { column, empty_only: true },
        ),
        result => result,
    }.map(|(version, _)| version).map_err(document_error)
}

fn reverse_source(
    editor: &Jueony, selection: Selection,
) -> Result<jueony_editor_native::view_preferences::VerifiedViewSource, AgentEditError> {
    use jueony_editor_native::DocumentFormat;
    let Selection { version, page, cell, format } = selection;
    if format != DocumentFormat::Hwp || page != 0
        || (cell.row, cell.column, cell.paragraph) != (0, 1, 0)
        || !editor.a038_hwp_empty_tail(version, cell.table)
    {
        return Err(AgentEditError::ProtectedRange);
    }
    editor.verified_view_source(version).map_err(|_| AgentEditError::SourceChanged)
}

#[cfg(test)]
pub(super) fn assert_hwp_reverse_trial(
    editor: &mut Jueony, selection: Selection, original: &[u8], expected: &jueony_editor_native::PageLayout,
) {
    use jueony_editor_native::DocumentError;
    let Selection { version, cell, .. } = selection;
    let source = reverse_source(editor, selection).unwrap();
    let (review, _) = EmptyColumnDeleteReview::prepare(editor, selection).unwrap();
    assert!(review.is_reverse());
    let wrong = Selection { cell: jueony_editor_native::CellParagraph { column: 2, ..cell }, ..selection };
    assert!(matches!(EmptyColumnDeleteReview::prepare(editor, wrong), Err(AgentEditError::ProtectedRange)));
    assert_eq!(review.verify(editor, wrong), Err(AgentEditError::ChangedContext));
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    let before = editor.page_layout(version, 0..1).unwrap();
    let before_bytes = editor.encode_document(version, selection.format).unwrap();
    let (blocked_review, _) = EmptyColumnDeleteReview::prepare(editor, selection).unwrap();
    let (stale_review, _) = EmptyColumnDeleteReview::prepare(editor, selection).unwrap();
    let original_permissions = std::fs::metadata(&source.path).unwrap().permissions();
    let mut readonly = original_permissions.clone();
    readonly.set_readonly(true);
    std::fs::set_permissions(&source.path, readonly).unwrap();
    let blocked = blocked_review.apply_approved(editor, selection);
    std::fs::set_permissions(&source.path, original_permissions).unwrap();
    assert_eq!(blocked, Err(AgentEditError::ProtectedRange));
    assert_eq!(editor.page_layout(version, 0..1).unwrap(), before);
    assert_eq!(editor.encode_document(version, selection.format).unwrap(), before_bytes);
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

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
    assert_eq!(
        stale_review.apply_approved(editor, Selection { version: undone, ..selection }),
        Err(AgentEditError::ChangedContext),
    );
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
    assert_eq!(editor.encode_document(undone, selection.format).unwrap(), before_bytes);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    let redone = editor.redo(undone).unwrap();
    assert_eq!(&editor.page_layout(redone, 0..1).unwrap(), expected);
    assert_eq!(editor.encode_document(redone, selection.format).unwrap(), bytes);
    assert_eq!(std::fs::read(source.path).unwrap(), original);
}
