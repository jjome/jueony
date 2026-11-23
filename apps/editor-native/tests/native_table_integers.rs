use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony,
    Paragraph, ReplaceCellText, TableAddress, TableSpanEdit, TextPosition,
};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn fixture(editor: &mut Jueony, horizontal: bool) -> [Vec<u8>; 2] {
    let blank = editor.create_document().unwrap();
    let mut version = editor.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 4, 4).unwrap();
    let table = editor.tables(version, HOST).unwrap()[0];
    let seeds = if horizontal {
        [(0, 3, "003"), (0, 2, "001"), (0, 1, "old"), (1, 1, "keep")]
    } else {
        [(0, 0, "-3"), (1, 0, "-1"), (2, 0, "old"), (1, 1, "keep")]
    };
    for (row, column, replacement) in seeds {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    if !horizontal {
        version = editor.edit_table_span(version, table, TableSpanEdit::Merge {
            start: (3, 0), end: (3, 1),
        }).unwrap();
    }
    encodings(editor, version)
}

#[test]
fn integer_fill_previews_and_preserves_seeds_padding_and_history() {
    let mut editor = open();
    for input in fixture(&mut editor, true) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let first = cell(table, 0, 3);
        let before = encodings(&editor, original);
        assert_eq!(editor.preview_table_integers(original, first, (0, 0)).unwrap(), ["-001", "-003"]);
        assert_eq!(encodings(&editor, original), before);

        let filled = editor.fill_table_integers(original, first, (0, 0)).unwrap();
        assert_eq!(filled.changed_cells, 2);
        assert_eq!(filled.version.revision, original.revision + 1);
        let after = encodings(&editor, filled.version);
        assert_eq!(editor.fill_table_integers(original, first, (0, 0)), Err(DocumentError::StaleVersion));
        assert_eq!(editor.preview_table_integers(original, first, (0, 0)), Err(DocumentError::StaleVersion));
        let unchanged = editor.fill_table_integers(filled.version, first, (0, 0)).unwrap();
        assert_eq!(unchanged.version, filled.version);
        assert_eq!(unchanged.changed_cells, 0);
        assert_eq!(encodings(&editor, unchanged.version), after);

        let undone = editor.undo(filled.version).unwrap();
        assert_eq!(encodings(&editor, undone), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), after);
        assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
        for bytes in after {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            for (column, expected) in ["-003", "-001", "001", "003"].into_iter().enumerate() {
                assert_eq!(editor.cell_paragraph(reopened, cell(table, 0, column as u16)).unwrap(), expected);
            }
            assert_eq!(editor.cell_paragraph(reopened, cell(table, 1, 1)).unwrap(), "keep");
        }
    }
}

#[test]
fn late_cell_failure_rolls_back_a_prior_write_and_keeps_redo_in_both_formats() {
    let mut editor = open();
    for input in fixture(&mut editor, false) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let first = cell(table, 0, 0);
        let before = encodings(&editor, original);
        assert_eq!(editor.preview_table_integers(original, first, (2, 0)).unwrap(), ["1"]);
        let short = editor.fill_table_integers(original, first, (2, 0)).unwrap();
        let after = encodings(&editor, short.version);
        let undone = editor.undo(short.version).unwrap();
        assert_eq!(editor.preview_table_integers(undone, first, (3, 0)), Err(DocumentError::Unsupported));
        assert_eq!(editor.fill_table_integers(undone, first, (3, 0)), Err(DocumentError::Unsupported));
        assert_eq!(encodings(&editor, undone), before);
        assert_eq!(editor.cell_paragraph(undone, cell(table, 2, 0)).unwrap(), "old");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), after);
    }
}

#[test]
fn integer_series_rejects_out_of_range_values_before_writing() {
    let mut editor = open();
    let input = fixture(&mut editor, false);
    let original = editor.open_document(&input[0]).unwrap();
    let table = editor.tables(original, HOST).unwrap()[0];
    let first = cell(table, 0, 0);
    let version = editor.replace_cell_text(ReplaceCellText {
        version: original, range: CellTextRange { paragraph: cell(table, 1, 0), bytes: 0..2 },
        replacement: "999999999999",
    }).unwrap().version;
    let before = encodings(&editor, version);
    assert_eq!(editor.fill_table_integers(version, first, (2, 0)), Err(DocumentError::InvalidRange));
    assert_eq!(encodings(&editor, version), before);
}
