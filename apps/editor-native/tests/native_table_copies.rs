use jueony_editor_native::{
    open, CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength,
    Paragraph, ReplaceCellText, TableAddress, TableSpanEdit, TableValueEdit, TableValueOutcome, TextPosition,
};

const HOST: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

/// A 3×3 table saved in both formats, with the first row optionally merged into one title cell.
fn fixture(editor: &mut Jueony, texts: &[(u16, u16, &str)], merged_title: bool) -> [Vec<u8>; 2] {
    let blank = editor.create_document().unwrap();
    let created = editor.insert_table_with_width(
        blank, TextPosition { paragraph: HOST, byte: 0 }, 3, 3, PageLength(30_000),
    ).unwrap();
    let table = created.table;
    let mut version = created.version;
    for (row, height) in [(0, 2400), (1, 2600), (2, 2800)] {
        let (width, _) = editor.table_cell_size(version, cell(table, row, 0)).unwrap();
        version = editor.set_table_cell_size(version, cell(table, row, 0), (width, PageLength(height))).unwrap();
    }
    for &(row, column, replacement) in texts {
        version = editor.replace_cell_text(ReplaceCellText {
            version, range: CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    if merged_title {
        version = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end: (0, 2) }).unwrap();
    }
    encodings(editor, version)
}

fn assert_cells(editor: &Jueony, version: DocumentVersion, table: TableAddress, expected: &[(u16, u16, &str)]) {
    for &(row, column, text) in expected {
        assert_eq!(editor.cell_paragraph(version, cell(table, row, column)).unwrap(), text, "cell {row},{column}");
    }
}

#[test]
fn n010_fixed_value_line_and_rectangle_copies_are_single_edits_in_both_formats() {
    let mut editor = open();
    let texts = [(0, 0, "검토 완료🙂"), (1, 0, "보류"), (2, 2, "기존")];
    for input in fixture(&mut editor, &texts, false) {
        let original = editor.open_document(&input).unwrap();
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);

        // Along the first row from its left cell.
        assert_eq!(editor.preview_table_copies(original, cell(table, 0, 0), (0, 2)).unwrap(), ["검토 완료🙂", "검토 완료🙂"]);
        let line = editor.edit_table_values(original, TableValueEdit::FillCopies {
            first: cell(table, 0, 0), through: (0, 2),
        }).unwrap();
        assert_eq!(line.outcome, TableValueOutcome::CopiesFilled(2));
        assert_eq!(line.version.revision, original.revision + 1);
        assert_cells(&editor, line.version, table, &[(0, 1, "검토 완료🙂"), (0, 2, "검토 완료🙂"), (2, 2, "기존")]);

        // A rectangle copies each row's left cell. The unchanged first row counts no cells.
        assert_eq!(
            editor.preview_table_copies(line.version, cell(table, 2, 2), (0, 0)),
            Err(DocumentError::Unsupported),
            "row 2 has an empty left seed",
        );
        let rectangle = editor.edit_table_values(line.version, TableValueEdit::FillCopies {
            first: cell(table, 0, 0), through: (1, 2),
        }).unwrap();
        assert_eq!(rectangle.outcome, TableValueOutcome::CopiesFilled(2));
        let filled = [
            (0, 0, "검토 완료🙂"), (0, 1, "검토 완료🙂"), (0, 2, "검토 완료🙂"),
            (1, 0, "보류"), (1, 1, "보류"), (1, 2, "보류"), (2, 2, "기존"),
        ];
        assert_cells(&editor, rectangle.version, table, &filled);
        for bytes in encodings(&editor, rectangle.version) {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            assert_cells(&editor, reopened, table, &filled);
        }

        let unchanged = editor.edit_table_values(rectangle.version, TableValueEdit::FillCopies {
            first: cell(table, 0, 0), through: (1, 2),
        }).unwrap();
        assert_eq!((unchanged.version, unchanged.outcome), (rectangle.version, TableValueOutcome::CopiesFilled(0)));
        let first_undo = editor.undo(rectangle.version).unwrap();
        let second_undo = editor.undo(first_undo).unwrap();
        assert_eq!(encodings(&editor, second_undo), before);
    }
}

#[test]
fn n010_fixed_value_copy_beside_a_merged_title_refuses_the_title_in_both_formats() {
    let mut editor = open();
    let texts = [(0, 0, "일정표"), (1, 0, "가"), (2, 0, "나")];
    // The fixture is a new table whose rows were resized, so it keeps the extra display height
    // of a new table. The rectangle fill reads it through its drawn rows.
    for (format, input) in FORMATS.into_iter().zip(fixture(&mut editor, &texts, true)) {
        let original = editor.open_document(&input).unwrap_or_else(|error| panic!("{format:?} open input: {error:?}"));
        let table = editor.tables(original, HOST).unwrap()[0];
        let before = encodings(&editor, original);
        // The merged title can be neither the seed of a rectangle nor the destination of a line.
        for (first, through) in [((0, 0), (2, 2)), ((1, 0), (0, 0))] {
            let refused = editor.edit_table_values(original, TableValueEdit::FillCopies {
                first: cell(table, first.0, first.1), through,
            });
            assert!(refused.is_err(), "{first:?}..{through:?}: {refused:?}");
            assert_eq!(encodings(&editor, original), before);
        }
        let receipt = editor.edit_table_values(original, TableValueEdit::FillCopies {
            first: cell(table, 1, 0), through: (2, 2),
        }).unwrap_or_else(|error| panic!("{format:?} copy rectangle under the title: {error:?}"));
        assert_eq!(receipt.outcome, TableValueOutcome::CopiesFilled(4));
        let filled = [(1, 0, "가"), (1, 1, "가"), (1, 2, "가"), (2, 0, "나"), (2, 1, "나"), (2, 2, "나")];
        for bytes in encodings(&editor, receipt.version) {
            let reopened = editor.open_document(&bytes).unwrap();
            let table = editor.tables(reopened, HOST).unwrap()[0];
            assert_cells(&editor, reopened, table, &filled);
            let layout = editor.page_layout(reopened, 0..1).unwrap();
            let titles: Vec<_> = layout.pages[0].merged_cells.iter().filter(|region| region.table == table)
                .map(|region| (region.row, region.column)).collect();
            assert_eq!(titles, [(0, 0)]);
        }
        let undone = editor.undo(receipt.version).unwrap();
        assert_eq!(encodings(&editor, undone), before);
    }
}
