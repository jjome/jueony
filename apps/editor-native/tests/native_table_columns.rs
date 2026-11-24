use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, FontSlant,
    FontWeight, Jueony, Paragraph, ReplaceCellText, TableAddress, TableColumnSide, TableDimensions,
    TextPosition, open,
};

const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const TABLE_HOST: Paragraph = Paragraph { section: 0, index: 1 };
const FIXTURE: &[u8] = include_bytes!("fixtures/narrow-table.hwpx");
const CELL_TEXT: [[&str; 2]; 2] = [["ㄱ🙂 왼쪽", "오른쪽"], ["둘째 왼쪽", "표😀서식"]];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn both_encodings(editor: &Jueony, version: DocumentVersion) -> [Vec<u8>; 2] {
    FORMATS.map(|format| editor.encode_document(version, format).unwrap())
}

fn check_inserted(editor: &Jueony, version: DocumentVersion, inserted_column: u16) {
    let table = editor.tables(version, TABLE_HOST).unwrap()[0];
    for (row, texts) in CELL_TEXT.into_iter().enumerate() {
        for (column, content) in texts.into_iter().enumerate() {
            let column = column as u16;
            let shifted = column + u16::from(column >= inserted_column);
            assert_eq!(editor.cell_paragraph(version, cell(table, row as u16, shifted)).unwrap(), content);
        }
        assert_eq!(editor.cell_paragraph(version, cell(table, row as u16, inserted_column)).unwrap(), "");
    }
    assert_eq!(editor.paragraph(version, BODY).unwrap(), "표 앞");
    assert_eq!(editor.paragraph(version, Paragraph { section: 0, index: 2 }).unwrap(), "표 뒤😀");
    let layout = editor.page_layout(version, 0..1).unwrap();
    let page = &layout.pages[0];
    assert_eq!(page.table_cells.len(), 6);
    let cell_width = |column| {
        page.table_cells.iter().find(|region| region.row == 0 && region.column == column).unwrap().bounds.width
    };
    for (column, expected) in [120.0, 120.0, 12_500.0 / 75.0].into_iter().enumerate() {
        assert!((cell_width(column as u16) - expected).abs() < 0.02);
    }
    let formatted = page.text.iter().filter(|run| run.font_weight == FontWeight::Bold).collect::<Vec<_>>();
    assert_eq!(formatted.iter().map(|run| run.text.as_str()).collect::<String>(), "표😀서식");
    assert!(formatted.iter().all(|run| run.font_slant == FontSlant::Italic && run.font_size == 20.0));
}

#[test]
fn left_and_right_columns_are_single_edits_reopened_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let fixture_version = editor.open_document(FIXTURE).unwrap();
    let hwp = editor.encode_document(fixture_version, DocumentFormat::Hwp).unwrap();

    for (format, ext, input) in [
        (DocumentFormat::Hwp, "hwp", hwp.as_slice()),
        (DocumentFormat::Hwpx, "hwpx", FIXTURE),
    ] {
        let source = scratch.path().join(format!("source.{ext}"));
        std::fs::write(&source, input).unwrap();
        for (side, index) in [(TableColumnSide::Left, 0), (TableColumnSide::Right, 1)] {
            let original = editor.open_file(source.clone()).unwrap();
            let table = editor.tables(original, TABLE_HOST).unwrap()[0];
            let original_layout = editor.page_layout(original, 0..1).unwrap();
            assert_eq!(original_layout.total_pages, 1);
            let before = both_encodings(&editor, original);
            let receipt = editor.insert_table_column(original, table, 0, side).unwrap();
            assert_eq!(receipt.version.document, original.document);
            assert_eq!(receipt.version.revision, original.revision + 1);
            assert_eq!(receipt.table, table);
            assert_eq!(receipt.inserted_column, index);
            assert_eq!(receipt.dimensions, TableDimensions { rows: 2, columns: 3 });
            assert_eq!(editor.insert_table_column(original, table, 0, side), Err(DocumentError::StaleVersion));
            check_inserted(&editor, receipt.version, index);

            let inserted = both_encodings(&editor, receipt.version);
            let copy = scratch.path().join(format!("inserted-{index}.{ext}"));
            assert_eq!(editor.save_new_file(receipt.version, copy.clone()).unwrap().format, format);
            let mut reader = open();
            let reopened = reader.open_file(copy).unwrap();
            assert_eq!(reader.tables(reopened, TABLE_HOST).unwrap(), [table]);
            assert_eq!(reader.page_layout(reopened, 0..1).unwrap().total_pages, 1);
            check_inserted(&reader, reopened, index);
            let undone = editor.undo(receipt.version).unwrap();
            assert_eq!(undone.revision, receipt.version.revision + 1);
            assert_eq!(both_encodings(&editor, undone), before);
            assert_eq!(editor.page_layout(undone, 0..1).unwrap(), original_layout);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(redone.revision, undone.revision + 1);
            assert_eq!(both_encodings(&editor, redone), inserted);
            assert_eq!(editor.redo(redone), Err(DocumentError::HistoryUnavailable));
            for bytes in inserted {
                let reopened = editor.open_document(&bytes).unwrap();
                check_inserted(&editor, reopened, index);
            }
            assert_eq!(std::fs::read(&source).unwrap(), input);
        }
    }
}

#[test]
fn a036_captioned_tables_are_rejected_without_changes_in_both_formats() {
    use jueony_editor_native::{BodyObjectAddress, BodyObjectStory};
    let scratch = tempfile::tempdir().unwrap();
    for (format, ext, input) in [
        (DocumentFormat::Hwp, "hwp", include_bytes!("fixtures/object-stories.hwp").as_slice()),
        (DocumentFormat::Hwpx, "hwpx", include_bytes!("fixtures/object-stories.hwpx").as_slice()),
    ] {
        let source = scratch.path().join(format!("caption.{ext}"));
        std::fs::write(&source, input).unwrap();
        let mut editor = open();
        let original = editor.open_file(source.clone()).unwrap();
        let table = editor.tables(original, TABLE_HOST).unwrap()[0];
        let owner = BodyObjectAddress { anchor: table.anchor, control: table.control };
        let before = editor.page_layout(original, 0..1).unwrap();
        let bytes = editor.encode_document(original, format).unwrap();
        let caption = editor.body_object_text(original, owner, BodyObjectStory::Caption, 0).unwrap().to_owned();
        assert!(!caption.trim().is_empty());
        for side in [TableColumnSide::Left, TableColumnSide::Right] {
            assert_eq!(editor.insert_table_column(original, table, 0, side), Err(DocumentError::Unsupported));
            assert_eq!(editor.body_object_text(original, owner, BodyObjectStory::Caption, 0), Ok(caption.as_str()));
            assert_eq!(editor.page_layout(original, 0..1).unwrap(), before);
            assert_eq!(editor.encode_document(original, format).unwrap(), bytes);
        }
        assert_eq!(editor.undo(original), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source).unwrap(), input);
    }
}

#[test]
fn invalid_stale_and_overflow_failures_keep_the_current_bytes_and_redo_branch() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let opened_table = editor.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
    let table = editor.tables(opened_table, BODY).unwrap()[0];
    let first = cell(table, 0, 0);
    let filled = editor.replace_cell_text(ReplaceCellText {
        version: opened_table,
        range: CellTextRange { paragraph: first, bytes: 0..0 },
        replacement: "되돌릴 셀📝",
    }).unwrap().version;
    let current = editor.undo(filled).unwrap();
    let before = both_encodings(&editor, current);
    let layout = editor.page_layout(current, 0..1).unwrap();
    let missing = TableAddress { control: usize::MAX, ..table };
    assert_eq!(editor.insert_table_column(filled, table, 0, TableColumnSide::Right), Err(DocumentError::StaleVersion));
    assert_eq!(editor.insert_table_column(current, missing, 0, TableColumnSide::Right), Err(DocumentError::InvalidRange));
    assert_eq!(editor.insert_table_column(current, table, 2, TableColumnSide::Left), Err(DocumentError::InvalidRange));
    for side in [TableColumnSide::Left, TableColumnSide::Right] {
        assert_eq!(editor.insert_table_column(current, table, 0, side), Err(DocumentError::TableColumnWouldChangeLayout));
        assert_eq!(both_encodings(&editor, current), before);
        assert_eq!(editor.page_layout(current, 0..1).unwrap(), layout);
    }

    let redone = editor.redo(current).unwrap();
    assert_eq!(redone.revision, current.revision + 1);
    assert_eq!(editor.cell_paragraph(redone, first).unwrap(), "되돌릴 셀📝");
    let empty_table = editor.undo(redone).unwrap();
    assert_eq!(both_encodings(&editor, empty_table), before);
    let removed_table = editor.undo(empty_table).unwrap();
    assert!(editor.tables(removed_table, BODY).unwrap().is_empty());
    assert_eq!(editor.undo(removed_table), Err(DocumentError::HistoryUnavailable));
}
