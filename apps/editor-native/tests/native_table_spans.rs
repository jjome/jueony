use jueony_editor_native::{open, DocumentError, DocumentFormat, DocumentVersion, Jueony, Paragraph, TableSpanEdit};

const HOST: Paragraph = Paragraph { section: 0, index: 1 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const MERGE: TableSpanEdit = TableSpanEdit::Merge { start: (0, 0), end: (0, 1) };
const SPLIT: TableSpanEdit = TableSpanEdit::Split { cell: (0, 0) };

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

#[test]
fn merge_and_split_are_single_versioned_edits_and_failures_keep_redo() {
    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/narrow-table.hwpx")).unwrap();
    for input in encodings(&editor, fixture) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let merged = editor.edit_table_span(original, table, MERGE).unwrap();
        assert_eq!(merged.document, original.document);
        assert_eq!(merged.revision, original.revision + 1);
        assert_eq!(editor.edit_table_span(original, table, SPLIT), Err(DocumentError::StaleVersion));
        let merged_bytes = encodings(&editor, merged);
        let undone = editor.undo(merged).unwrap();
        assert_eq!(encodings(&editor, undone), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        assert_eq!(editor.edit_table_span(undone, table, SPLIT), Err(DocumentError::Unsupported));
        assert_eq!(encodings(&editor, undone), before);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), merged_bytes);
        assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));

        for bytes in merged_bytes {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            let before_split = encodings(&editor, reopened);
            let split = editor.edit_table_span(reopened, table, SPLIT).unwrap();
            assert_eq!(split.revision, reopened.revision + 1);
            assert_eq!(editor.page_layout(split, 0..1).unwrap().pages[0].table_cells.len(), 4);
            let split_bytes = encodings(&editor, split);
            let undone = editor.undo(split).unwrap();
            assert_eq!(encodings(&editor, undone), before_split);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(encodings(&editor, redone), split_bytes);
        }
    }
}
