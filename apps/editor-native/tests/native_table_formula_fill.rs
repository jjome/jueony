use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony,
    Paragraph, ReplaceCellText, TableAddress, TableFormulaFill, TablePrecision, TableSpanEdit, TextPosition,
};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn fixture(editor: &mut Jueony, merge_last: bool) -> [Vec<u8>; 2] {
    let blank = editor.create_document().unwrap();
    let mut version = editor.insert_table(blank, TextPosition { paragraph: HOST, byte: 0 }, 4, 5).unwrap();
    let table = editor.tables(version, HOST).unwrap()[0];
    for (row, column, replacement) in [
        (0, 0, "1"), (1, 0, "2"), (2, 0, "3"), (0, 1, "10"), (1, 1, "20"), (2, 1, "30"),
        (0, 3, "old first"), (1, 3, "old second"), (2, 2, "keep"),
    ] {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    if merge_last {
        version = editor.edit_table_span(version, table, TableSpanEdit::Merge {
            start: (2, 3), end: (2, 4),
        }).unwrap();
    }
    encodings(editor, version)
}

fn request(table: TableAddress) -> TableFormulaFill<'static> {
    TableFormulaFill {
        first: cell(table, 0, 3), through: (2, 3),
        template: "=SUM(A1:B1)+$A$1+A$2+$B1",
        precision: TablePrecision::Integer, group_thousands: false,
    }
}

#[test]
fn formula_fill_resolves_horizontal_and_vertical_anchors_and_round_trips() {
    let mut editor = open();
    for input in fixture(&mut editor, false) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let vertical = editor.fill_table_formulas(original, request(table)).unwrap();
        assert_eq!(vertical.revision, original.revision + 1);
        assert_eq!(editor.fill_table_formulas(original, request(table)), Err(DocumentError::StaleVersion));
        let vertical_bytes = encodings(&editor, vertical);
        let undone = editor.undo(vertical).unwrap();
        assert_eq!(encodings(&editor, undone), before);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), vertical_bytes);
        assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));

        let horizontal = editor.fill_table_formulas(redone, TableFormulaFill {
            first: cell(table, 3, 3), through: (3, 4), template: "=A$1+$B2", ..request(table)
        }).unwrap();
        for bytes in encodings(&editor, horizontal) {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            let layout = editor.page_layout(reopened, 0..1).unwrap();
            for (row, column, value) in [(0, 3, "24"), (1, 3, "45"), (2, 3, "66"), (3, 3, "21"), (3, 4, "30")] {
                let region = layout.pages[0].table_cells.iter()
                    .find(|cell| cell.row == row && cell.column == column).unwrap();
                assert!(layout.pages[0].text.iter().any(|run| {
                    let x = run.bounds.x + run.bounds.width / 2.0;
                    run.text == value && x >= region.bounds.x && x < region.bounds.x + region.bounds.width
                        && run.baseline_y >= region.bounds.y && run.baseline_y < region.bounds.y + region.bounds.height
                }), "missing result {value} in ({row}, {column})");
            }
            assert_eq!(editor.cell_paragraph(reopened, cell(table, 2, 2)).unwrap(), "keep");
            assert_eq!(editor.cell_paragraph(reopened, cell(table, 0, 0)).unwrap(), "1");
        }
    }
}

#[test]
fn range_errors_and_late_destination_failure_keep_source_and_redo() {
    let mut editor = open();
    for input in fixture(&mut editor, true) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let fill = request(table);
        let short = editor.fill_table_formulas(original, TableFormulaFill { through: (1, 3), ..fill }).unwrap();
        let after = encodings(&editor, short);
        let undone = editor.undo(short).unwrap();

        assert_eq!(editor.fill_table_formulas(undone, TableFormulaFill { template: "=A4", ..fill }), Err(DocumentError::InvalidTableFormula));
        assert_eq!(editor.fill_table_formulas(undone, TableFormulaFill { through: (4, 3), ..fill }), Err(DocumentError::InvalidRange));
        assert_eq!(editor.fill_table_formulas(undone, fill), Err(DocumentError::Unsupported));
        assert_eq!(encodings(&editor, undone), before);
        assert_eq!(editor.cell_paragraph(undone, cell(table, 0, 3)).unwrap(), "old first");
        assert_eq!(editor.cell_paragraph(undone, cell(table, 1, 3)).unwrap(), "old second");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), after);
    }
}
