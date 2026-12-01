//! A031: a new simple table through the public Jueony facade.
//! Acceptance: in created HWP and HWPX files, the table structure, the cell ranges and the page boundary.

use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength, Paragraph,
    ReplaceCellText, ReplaceText, TableAddress, TextPosition, TextRange, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const FORMATS: [(DocumentFormat, &str); 2] = [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")];
const FIRST_LINE: &str = "본문 기준";
const LINE: &str = "다음 줄";
/// 80 mm in HWP units, as the table dialog converts a typed width.
const WIDTH_80_MM: PageLength = PageLength(22_677);
const SLACK: f64 = 1.0;

/// A new blank document whose last, empty body paragraph is the first line after a natural page boundary.
fn new_document_with_second_page(editor: &mut Jueony) -> (DocumentVersion, Paragraph) {
    let mut version = editor.create_document().unwrap();
    version = editor.replace_text(ReplaceText {
        version, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: FIRST_LINE,
    }).unwrap();
    let (mut paragraph, mut end) = (BODY, FIRST_LINE.len());
    for _ in 0..200 {
        let split = editor.split_paragraph(version, TextPosition { paragraph, byte: end }).unwrap();
        (version, paragraph) = (split.version, split.caret.paragraph);
        // The first page always exists, and its projection reports the whole document's page count.
        if editor.page_layout(version, 0..1).unwrap().total_pages == 2 {
            return (version, paragraph);
        }
        version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph, bytes: 0..0 }, replacement: LINE,
        }).unwrap();
        end = LINE.len();
    }
    panic!("the body never crossed a natural page boundary");
}

/// The table sits only on `page`, with one region per cell inside its frame, in row and column order.
fn assert_table_on_page(
    reader: &Jueony, version: DocumentVersion, table: TableAddress, (rows, columns): (u16, u16), page: u32, total: u32,
) {
    let layout = reader.page_layout(version, 0..total).unwrap();
    assert_eq!(layout.total_pages, total);
    for other in layout.pages.iter().filter(|candidate| candidate.index != page) {
        assert!(other.tables.is_empty() && other.table_cells.is_empty(), "page {} has a table", other.index);
    }
    let shown = layout.pages.iter().find(|candidate| candidate.index == page).unwrap();
    assert_eq!(shown.tables.len(), 1);
    let frame = shown.tables[0];
    assert_eq!(shown.table_cells.len(), usize::from(rows) * usize::from(columns));
    assert_eq!(reader.tables(version, table.anchor).unwrap(), [table]);
    let region = |row: u16, column: u16| {
        let found: Vec<_> = shown.table_cells.iter()
            .filter(|cell| cell.table == table && cell.row == row && cell.column == column).collect();
        assert_eq!(found.len(), 1, "cell ({row}, {column})");
        found[0].bounds
    };
    for row in 0..rows {
        for column in 0..columns {
            let cell = region(row, column);
            assert!(cell.width > 0.0 && cell.height > 0.0, "cell ({row}, {column}) is empty");
            assert!(cell.x + SLACK >= frame.x && cell.y + SLACK >= frame.y, "cell ({row}, {column}) starts outside");
            assert!(cell.x + cell.width <= frame.x + frame.width + SLACK, "cell ({row}, {column}) ends right of the table");
            assert!(cell.y + cell.height <= frame.y + frame.height + SLACK, "cell ({row}, {column}) ends below the table");
            if column + 1 < columns {
                assert!(region(row, column + 1).x + SLACK >= cell.x + cell.width, "columns overlap in row {row}");
            }
            if row + 1 < rows {
                assert!(region(row + 1, column).y + SLACK >= cell.y + cell.height, "rows overlap in column {column}");
            }
        }
    }
}

#[test]
fn a031_new_table_keeps_its_structure_and_page_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    for (format, extension) in FORMATS {
        let mut editor = open();
        let (version, anchor) = new_document_with_second_page(&mut editor);
        let before = editor.page_layout(version, 0..2).unwrap();
        assert!(before.pages.iter().all(|page| page.tables.is_empty()));

        let receipt = editor.insert_table_with_width(version, TextPosition { paragraph: anchor, byte: 0 }, 2, 3, WIDTH_80_MM).unwrap();
        assert_eq!(receipt.version.revision, version.revision + 1);
        assert_eq!((receipt.dimensions.rows, receipt.dimensions.columns), (2, 3));
        assert_eq!(receipt.table.anchor, anchor);
        assert!(receipt.width.0.abs_diff(WIDTH_80_MM.0) <= 3, "{:?}", receipt.width);
        let first = CellParagraph { table: receipt.table, row: 0, column: 0, paragraph: 0 };
        let widths: u32 = (0..3).map(|column| editor.table_cell_size(receipt.version, CellParagraph { column, ..first }).unwrap().0.0).sum();
        assert!(widths.abs_diff(receipt.width.0) <= 3, "column widths {widths} against {:?}", receipt.width);
        assert_table_on_page(&editor, receipt.version, receipt.table, (2, 3), 1, 2);
        for row in 0..2 {
            for column in 0..3 {
                assert_eq!(editor.cell_paragraph(receipt.version, CellParagraph { row, column, ..first }).unwrap(), "");
            }
        }

        let path = scratch.path().join(format!("table.{extension}"));
        assert_eq!(editor.save_new_file(receipt.version, path.clone()).unwrap().format, format);
        let mut reader = open();
        let reopened = reader.open_file(path).unwrap();
        assert_table_on_page(&reader, reopened, receipt.table, (2, 3), 1, 2);
        assert_eq!(reader.paragraph(reopened, BODY).unwrap(), FIRST_LINE);

        let undone = editor.undo(receipt.version).unwrap();
        let layout = editor.page_layout(undone, 0..2).unwrap();
        assert_eq!(layout.total_pages, 2);
        assert!(layout.pages.iter().all(|page| page.tables.is_empty() && page.table_cells.is_empty()));
        assert!(editor.tables(undone, anchor).unwrap().is_empty());
        let redone = editor.redo(undone).unwrap();
        assert_table_on_page(&editor, redone, receipt.table, (2, 3), 1, 2);
    }
}

#[test]
fn a031_new_table_cell_ranges_take_only_exact_in_cell_text_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    for (format, extension) in FORMATS {
        let mut editor = open();
        let (version, anchor) = new_document_with_second_page(&mut editor);
        let receipt = editor.insert_table_with_width(version, TextPosition { paragraph: anchor, byte: 0 }, 2, 3, WIDTH_80_MM).unwrap();
        let cell = CellParagraph { table: receipt.table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        let mut current = receipt.version;
        for (target, replacement) in [(cell, "셀😀끝"), (neighbor, "이웃")] {
            current = editor.replace_cell_text(ReplaceCellText {
                version: current, range: CellTextRange { paragraph: target, bytes: 0..0 }, replacement,
            }).unwrap().version;
        }
        let saved = editor.encode_document(current, format).unwrap();

        // A stale revision, a range past the cell text, a range inside the emoji and a cell outside the
        // table change nothing.
        let outside = CellParagraph { row: 2, ..cell };
        for (version, target, bytes) in [
            (receipt.version, cell, 3..7), (current, cell, 3..100), (current, cell, 4..7), (current, outside, 0..0),
        ] {
            assert!(editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph: target, bytes: bytes.clone() }, replacement: "한",
            }).is_err(), "{target:?} {bytes:?}");
            assert_eq!(editor.encode_document(current, format).unwrap(), saved);
        }
        assert_eq!(editor.cell_paragraph(receipt.version, cell), Err(DocumentError::StaleVersion));

        let changed = editor.replace_cell_text(ReplaceCellText {
            version: current, range: CellTextRange { paragraph: cell, bytes: 3..7 }, replacement: "한",
        }).unwrap().version;
        assert_eq!(changed.revision, current.revision + 1);
        assert_eq!(editor.cell_paragraph(changed, cell).unwrap(), "셀한끝");
        assert_eq!(editor.cell_paragraph(changed, neighbor).unwrap(), "이웃");

        let path = scratch.path().join(format!("cells.{extension}"));
        editor.save_new_file(changed, path.clone()).unwrap();
        let mut reader = open();
        let reopened = reader.open_file(path).unwrap();
        assert_table_on_page(&reader, reopened, receipt.table, (2, 3), 1, 2);
        for row in 0..2 {
            for column in 0..3 {
                let expected = match (row, column) { (0, 0) => "셀한끝", (0, 1) => "이웃", _ => "" };
                assert_eq!(reader.cell_paragraph(reopened, CellParagraph { row, column, ..cell }).unwrap(), expected);
            }
        }
        assert_eq!(reader.paragraph(reopened, BODY).unwrap(), FIRST_LINE);

        let undone = editor.undo(changed).unwrap();
        assert_eq!(editor.cell_paragraph(undone, cell).unwrap(), "셀😀끝");
        assert_eq!(editor.cell_paragraph(undone, neighbor).unwrap(), "이웃");
        assert_table_on_page(&editor, undone, receipt.table, (2, 3), 1, 2);
    }
}

#[test]
fn a031_default_width_table_on_the_first_page_reopens_in_both_formats() {
    for (format, _) in FORMATS {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: BODY, byte: 0 };
        let created = editor.insert_table(blank, at, 3, 2).unwrap();
        assert_eq!(created.revision, blank.revision + 1);
        let table = editor.tables(created, BODY).unwrap()[0];
        assert_table_on_page(&editor, created, table, (3, 2), 0, 1);
        let mut reader = open();
        let reopened = reader.open_document(&editor.encode_document(created, format).unwrap()).unwrap();
        assert_table_on_page(&reader, reopened, table, (3, 2), 0, 1);
        let undone = editor.undo(created).unwrap();
        assert!(editor.tables(undone, BODY).unwrap().is_empty());
        assert!(editor.page_layout(undone, 0..1).unwrap().pages[0].tables.is_empty());
    }
}
