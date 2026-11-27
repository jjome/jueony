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
        require_flat_column_owner(editor, selection)?;
        preflight_column(editor, selection, verify_copy)?;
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

fn preflight_column(
    editor: &Jueony, selection: Selection,
    verify: impl Fn(&Jueony, DocumentVersion, &Jueony, DocumentVersion) -> Result<(), AgentEditError>,
) -> Result<(), AgentEditError> {
    let Selection { version, cell, format, .. } = selection;
    preflight_document(editor, version, format, |copy, version| {
        copy.insert_table_column(version, cell.table, cell.column, TableColumnSide::Right)
            .map(|receipt| receipt.version).map_err(document_error)
    }, |copy, version, path| {
        copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
    }, verify)
}

pub(super) fn require_flat_column_owner(editor: &Jueony, selection: Selection) -> Result<(), AgentEditError> {
    let Selection { version, page, cell, .. } = selection;
    let end = page.checked_add(1).ok_or(AgentEditError::InvalidRange)?;
    let layout = editor.page_layout(version, page..end).map_err(document_error)?;
    let [shown] = layout.pages.as_slice() else { return Err(AgentEditError::ProtectedRange) };
    if shown.merged_cells.iter().any(|region| region.table == cell.table)
        || !shown.table_cells.iter().any(|region| {
            (region.table, region.row, region.column) == (cell.table, cell.row, cell.column)
        })
    {
        return Err(AgentEditError::ProtectedRange);
    }
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "measure strict HWP preflight for a merged column before opening the product gate"]
fn n007_a036_hwp_no_trailing_body_strict_preflight() {
    use jueony_editor_native::{
        CellParagraph, CellTextRange, DocumentError, DocumentFormat, PageLength, Paragraph,
        ReplaceCellText, TableSpanEdit, TextPosition,
    };

    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(blank, TextPosition {
        paragraph: Paragraph { section: 0, index: 0 }, byte: 0,
    }, 2, 2, PageLength(18_000)).unwrap();
    let table = created.table;
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    let mut version = created.version;
    for (address, replacement) in [(cell(0, 0), "병합🙂"), (cell(0, 1), "위"), (cell(1, 1), "아래")] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: address, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge {
        start: (0, 0), end: (1, 0),
    }).unwrap();
    let format = DocumentFormat::Hwp;
    let original = editor.encode_document(merged, format).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("source.hwp");
    std::fs::write(&source, &original).unwrap();
    let version = editor.open_file(source.clone()).unwrap();
    let original_model_bytes = editor.encode_document(version, format).unwrap();
    let before = editor.page_layout(version, 0..1).unwrap();
    assert_eq!(before.total_pages, 1);
    let [page] = before.pages.as_slice() else { panic!("expected one page") };
    assert_eq!(page.merged_cells.iter().filter(|r| r.table == table)
        .map(|r| (r.row, r.column)).collect::<Vec<_>>(), [(0, 0)]);
    assert_eq!(page.table_cells.iter().filter(|r| r.table == table)
        .map(|r| (r.row, r.column)).collect::<Vec<_>>(), [(0, 1), (1, 1)]);
    let selection = Selection { version, page: 0, cell: cell(0, 0), format };
    assert!(matches!(SimpleColumnReview::prepare(&editor, selection), Err(AgentEditError::ProtectedRange)));
    let owner = SplitPrimaryTarget::seal(&editor, version, 0, selection.cell, format).unwrap();
    owner.verify_writable_source().unwrap();
    let comparisons = std::cell::Cell::new(0);
    let result = preflight_column(&editor, selection, |left, v, right, reopened| {
        comparisons.set(comparisons.get() + 1);
        verify_copy(left, v, right, reopened)
    });
    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));
    assert_eq!(std::fs::read(&source).unwrap(), original);
    assert!(result.is_ok(), "strict HWP preflight failed at/after comparison {}: {result:?}", comparisons.get());
    assert_eq!(comparisons.get(), 2);
    assert_eq!(owner.verify(&editor, version, 0, Some(cell(0, 1)), format), Err(AgentEditError::ChangedContext));
    assert_eq!(owner.verify(&editor, version, 1, Some(selection.cell), format), Err(AgentEditError::ChangedContext));

    // This token is constructed only in the test. The production prepare method above still rejects the owner.
    let inserted = SimpleColumnReview { owner, column: 0 }.apply_approved(&mut editor, selection).unwrap();
    assert_eq!(inserted.revision, version.revision + 1);
    let edited = editor.page_layout(inserted, 0..1).unwrap();
    let edited_model_bytes = editor.encode_document(inserted, format).unwrap();
    assert_eq!(edited.pages[0].merged_cells, page.merged_cells);
    let output = folder.path().join("inserted.hwp");
    let mut copy = jueony_editor_native::open();
    let copy_version = copy.open_document(&edited_model_bytes).unwrap();
    copy.save_new_file(copy_version, output.clone()).unwrap();
    let mut reopened = jueony_editor_native::open();
    let saved = reopened.open_file(output).unwrap();
    verify_copy(&editor, inserted, &reopened, saved).unwrap();
    let merged_text = |page: &jueony_editor_native::DocumentPage| {
        let mut owners = page.merged_cells.iter().filter(|region| region.table == table);
        let owner = owners.next().unwrap();
        assert_eq!((owner.row, owner.column), (0, 0));
        assert!(owners.next().is_none());
        let bounds = owner.bounds;
        page.text.iter().filter(|run| {
            let x = run.bounds.x + run.bounds.width / 2.0;
            let y = run.bounds.y + run.bounds.height / 2.0;
            x >= bounds.x && x < bounds.x + bounds.width
                && y >= bounds.y && y < bounds.y + bounds.height
        }).map(|run| run.text.as_str()).collect::<String>()
    };
    let saved_layout = reopened.page_layout(saved, 0..1).unwrap();
    assert_eq!(merged_text(page), "병합🙂");
    assert_eq!(merged_text(&saved_layout.pages[0]), "병합🙂");
    assert_eq!(reopened.cell_paragraph(saved, cell(0, 0)), Err(DocumentError::InvalidRange));
    for (address, text) in [(cell(0, 1), ""), (cell(1, 1), ""),
        (cell(0, 2), "위"), (cell(1, 2), "아래")] {
        assert_eq!(reopened.cell_paragraph(saved, address), Ok(text));
    }
    let undone = editor.undo(inserted).unwrap();
    assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
    assert_eq!(editor.encode_document(undone, format).unwrap(), original_model_bytes);
    assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.page_layout(redone, 0..1).unwrap(), edited);
    assert_eq!(editor.encode_document(redone, format).unwrap(), edited_model_bytes);
    assert_eq!(std::fs::read(source).unwrap(), original);
}
