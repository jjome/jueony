use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength,
    Paragraph, ReplaceCellText, TableAddress, TableDateStep, TableSpanEdit, TableValueEdit, TableValueOutcome,
    TextPosition,
};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

#[path = "support/merged_grid_fixture.rs"]
mod merged_grid_fixture;

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format)
        .unwrap_or_else(|error| panic!("{format:?} save: {error:?}")))
}

/// A 3×3 table whose first row is one title cell, saved in both formats.
fn title_fixture(editor: &mut Jueony, texts: &[(u16, u16, &str)]) -> [Vec<u8>; 2] {
    let blank = editor.create_document().expect("fixture: blank document");
    let created = editor.insert_table_with_width(
        blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3, PageLength(30_000),
    ).expect("fixture: 3x3 table");
    let table = created.table;
    let mut version = created.version;
    for &(row, column, replacement) in [(0, 0, "일정표🙂")].iter().chain(texts) {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).expect("fixture: cell text").version;
    }
    let merged = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 2) })
        .expect("fixture: merge");
    // A created table keeps an extra display height above its rows, so its stored rows are not the
    // drawn rows. Store explicit row heights and their exact sum, as a Hangul file does.
    let package = editor.encode_document(merged, DocumentFormat::Hwpx).expect("fixture: HWPX save");
    let exact = editor.open_document(&merged_grid_fixture::exact_row_heights(&package, &[2400, 2600, 2800]))
        .expect("fixture: reopen with exact row heights");
    encodings(editor, exact)
}

fn assert_cells(editor: &Jueony, version: DocumentVersion, table: TableAddress, expected: &[(u16, u16, &str)]) {
    for &(row, column, text) in expected {
        assert_eq!(editor.cell_paragraph(version, cell(table, row, column)).unwrap(), text, "cell {row},{column}");
    }
}

fn title_text(editor: &Jueony, version: DocumentVersion, table: TableAddress) -> String {
    let layout = editor.page_layout(version, 0..1).unwrap();
    let page = &layout.pages[0];
    let mut owners = page.merged_cells.iter().filter(|region| region.table == table);
    let owner = owners.next().unwrap();
    assert!(owners.next().is_none());
    assert_eq!((owner.row, owner.column), (0, 0));
    let bounds = owner.bounds;
    page.text.iter().filter(|run| {
        let x = run.bounds.x + run.bounds.width / 2.0;
        let y = run.bounds.y + run.bounds.height / 2.0;
        x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
    }).map(|run| run.text.as_str()).collect()
}

#[test]
fn n010_date_grid_below_a_merged_title_fills_once_and_reopens_in_both_formats() {
    let mut editor = open();
    let inputs = title_fixture(&mut editor, &[(1, 0, "2024.01.31"), (2, 0, "2024.02.29"), (2, 2, "유지")]);
    for (format, input) in FORMATS.into_iter().zip(inputs) {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open input: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        let step = TableDateStep::Months(1);
        assert_eq!(
            editor.preview_table_date_grid(original, cell(table, 1, 0), (2, 2), step)
                .unwrap_or_else(|error| panic!("{format:?} date grid preview below the title: {error:?}")),
            ["2024.02.29", "2024.03.31", "2024.03.29", "2024.04.29"],
        );
        // A rectangle that includes the merged title has no unmerged seed and changes nothing.
        let refused = editor.edit_table_values(original, TableValueEdit::FillDateGrid {
            top_left: cell(table, 0, 0), bottom_right: (2, 2), step,
        });
        assert!(matches!(refused, Err(DocumentError::Unsupported | DocumentError::InvalidRange)), "{refused:?}");
        assert_eq!(encodings(&editor, original), before);
        assert_eq!(editor.undo(original), Err(DocumentError::HistoryUnavailable));

        let receipt = editor.edit_table_values(original, TableValueEdit::FillDateGrid {
            top_left: cell(table, 1, 0), bottom_right: (2, 2), step,
        }).unwrap_or_else(|error| panic!("{format:?} date grid fill: {error:?}"));
        assert_eq!(receipt.outcome, TableValueOutcome::DatesFilled(4));
        assert_eq!(receipt.version.revision, original.revision + 1);
        let filled = [
            (1, 0, "2024.01.31"), (1, 1, "2024.02.29"), (1, 2, "2024.03.31"),
            (2, 0, "2024.02.29"), (2, 1, "2024.03.29"), (2, 2, "2024.04.29"),
        ];
        assert_cells(&editor, receipt.version, table, &filled);
        let filled_bytes = encodings(&editor, receipt.version);
        for bytes in &filled_bytes {
            let reopened = editor.open_document(bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            assert_cells(&editor, reopened, table, &filled);
            assert_eq!(title_text(&editor, reopened, table), "일정표🙂");
        }
        let undone = editor.undo(receipt.version).unwrap();
        assert_eq!(encodings(&editor, undone), before);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(encodings(&editor, redone), filled_bytes);
    }
}

#[test]
fn n010_integer_grid_and_date_line_beside_a_merged_title_in_both_formats() {
    let mut editor = open();
    let texts = [(1, 0, "1"), (1, 1, "3"), (2, 0, "10"), (2, 1, "20"), (2, 2, "2024년 12월 31일")];
    for (format, input) in FORMATS.into_iter().zip(title_fixture(&mut editor, &texts)) {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open input: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);

        // Each row continues from its own left two cells.
        assert_eq!(editor.preview_table_integers(original, cell(table, 1, 0), (2, 2))
            .unwrap_or_else(|error| panic!("{format:?} integer grid preview: {error:?}")), ["5", "30"]);
        let integers = editor.fill_table_integers(original, cell(table, 1, 0), (2, 2))
            .unwrap_or_else(|error| panic!("{format:?} integer grid fill: {error:?}"));
        assert_eq!(integers.version.revision, original.revision + 1);
        assert_cells(&editor, integers.version, table, &[(1, 2, "5"), (2, 2, "30")]);
        assert_eq!(title_text(&editor, integers.version, table), "일정표🙂");
        let undone = editor.undo(integers.version).unwrap();
        assert_eq!(encodings(&editor, undone), before);

        // A straight Korean date line upward stops below the merged title.
        let line = editor.edit_table_values(undone, TableValueEdit::FillDates {
            seed: cell(table, 2, 2), through: (1, 2), step: TableDateStep::Days(-1),
        }).unwrap_or_else(|error| panic!("{format:?} upward date line: {error:?}"));
        assert_eq!(line.outcome, TableValueOutcome::DatesFilled(1));
        assert_cells(&editor, line.version, table, &[(1, 2, "2024년 12월 30일"), (2, 2, "2024년 12월 31일")]);
        let over_title = editor.edit_table_values(line.version, TableValueEdit::FillDates {
            seed: cell(table, 2, 2), through: (0, 2), step: TableDateStep::Days(-1),
        });
        assert!(over_title.is_err(), "{over_title:?}");
        for bytes in encodings(&editor, line.version) {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            assert_cells(&editor, reopened, table, &[(1, 2, "2024년 12월 30일"), (2, 2, "2024년 12월 31일")]);
            assert_eq!(title_text(&editor, reopened, table), "일정표🙂");
        }
    }
}
