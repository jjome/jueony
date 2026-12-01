//! A table made in a new document keeps part of every drawn row in its table height.
//! Merged row and column edits store the drawn rows inside the same edit, and fills read
//! the table through its drawn rows without changing its sizes.

use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document, DocumentFormat,
    EditDocumentError, NewDocument, PageLength, PageRange, SpanGridEdit, TableAddress, TableDateStep,
    TextPosition,
};

const HOST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

/// A new 3×3 table whose first row is one title cell, made only through the product's own
/// creation, text and merge commands. Nothing adjusts its stored sizes.
fn new_titled_table(texts: &[(u16, u16, &str)]) -> (Document, TableAddress) {
    let mut document = new_document(NewDocument::default()).expect("new document");
    let table = document.insert_table_with_width(TextPosition { paragraph: HOST, byte: 0 }, 3, 3, PageLength(27_000))
        .expect("new 3x3 table").table;
    for &(row, column, text) in [(0, 0, "일정표🙂")].iter().chain(texts) {
        document.replace_cell_text(CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, text)
            .expect("cell text");
    }
    document.merge_table_cells(table, (0, 0), (0, 2)).expect("title merge");
    (document, table)
}

fn encodings(document: &Document) -> [Vec<u8>; 2] {
    FORMATS.map(|format| document.encode(format).unwrap_or_else(|error| panic!("{format:?} save: {error:?}")))
}

/// Unmerged cells only. `cell_paragraph_text` does not address a merged cell.
fn assert_texts(document: &Document, table: TableAddress, expected: &[(u16, u16, &str)], label: &str) {
    for &(row, column, text) in expected {
        let found = document.cell_paragraph_text(cell(table, row, column))
            .unwrap_or_else(|error| panic!("{label}: cell {row},{column}: {error:?}"));
        assert_eq!(found, text, "{label}: cell {row},{column}");
    }
}

/// Every merged cell the page shows for `table`, with the text drawn inside it.
fn merged_owners(document: &Document, table: TableAddress) -> Vec<(u16, u16, String)> {
    let layout = document.layout(PageRange(0..1)).unwrap();
    assert_eq!(layout.total_pages, 1);
    let page = &layout.pages[0];
    page.merged_cells.iter().filter(|region| region.table == table).map(|region| {
        let bounds = region.bounds;
        let text = page.text.iter().filter(|run| {
            let x = run.bounds.x + run.bounds.width / 2.0;
            let y = run.bounds.y + run.bounds.height / 2.0;
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        }).map(|run| run.text.as_str()).collect();
        (region.row, region.column, text)
    }).collect()
}

fn title() -> Vec<(u16, u16, String)> {
    vec![(0, 0, "일정표🙂".to_owned())]
}

#[test]
fn n007_new_document_merged_table_takes_row_and_column_edits_in_one_step() {
    let (mut document, table) = new_titled_table(&[(1, 0, "가"), (1, 1, "나"), (2, 2, "다")]);
    let page = document.layout(PageRange(0..1)).unwrap();
    let original = encodings(&document);
    let undo = document.checkpoint().unwrap();

    // An occupied row is refused after the drawn rows were stored, so both steps are undone.
    assert_eq!(
        document.edit_span_grid(table, SpanGridEdit::DeleteRow { row: 1, empty_only: true }),
        Err(EditDocumentError::UnsupportedContent),
    );
    assert_eq!(encodings(&document), original);
    assert_eq!(document.layout(PageRange(0..1)).unwrap(), page);

    // A new document has no saved format yet. Its edits are proved through HWP.
    assert_eq!(document.edit_span_grid(table, SpanGridEdit::InsertRow { index: 2 })
        .unwrap_or_else(|error| panic!("insert row 2 under the title: {error:?}")), (4, 3));
    // The rows above the new row are drawn where they were.
    let grown = document.layout(PageRange(0..1)).unwrap();
    for region in page.pages[0].table_cells.iter().filter(|region| region.table == table && region.row < 2) {
        assert!(grown.pages[0].table_cells.contains(region), "{region:?}");
    }
    assert_eq!(document.edit_span_grid(table, SpanGridEdit::InsertColumn { index: 1 })
        .unwrap_or_else(|error| panic!("insert column 1 under the title: {error:?}")), (4, 4));
    let edited = [
        (1, 0, "가"), (1, 1, ""), (1, 2, "나"), (1, 3, ""),
        (2, 0, ""), (2, 1, ""), (2, 2, ""), (2, 3, ""), (3, 0, ""), (3, 1, ""), (3, 3, "다"),
    ];
    assert_texts(&document, table, &edited, "edited");
    assert_eq!(merged_owners(&document, table), title());
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
        let reopened = open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = reopened.tables_in_paragraph(HOST).unwrap()[0];
        assert_texts(&reopened, table, &edited, &format!("{format:?} reopened"));
        assert_eq!(merged_owners(&reopened, table), title(), "{format:?}");
    }

    // The blank column and row come out again, and the table is drawn as it was made.
    assert_eq!(document.edit_span_grid(table, SpanGridEdit::DeleteColumn { column: 1, empty_only: true }), Ok((4, 3)));
    assert_eq!(document.edit_span_grid(table, SpanGridEdit::DeleteRow { row: 2, empty_only: true }), Ok((3, 3)));
    assert_eq!(document.layout(PageRange(0..1)).unwrap(), page);
    document.restore_checkpoint(&undo).unwrap();
    assert_eq!(encodings(&document), original);
}

#[test]
fn n007_saved_new_table_takes_merged_row_edits_after_reopening_in_both_formats() {
    let (document, _) = new_titled_table(&[(1, 0, "가"), (2, 1, "나")]);
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
        let mut reopened = open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = reopened.tables_in_paragraph(HOST).unwrap()[0];
        let page = reopened.layout(PageRange(0..1)).unwrap();
        assert_eq!(reopened.edit_span_grid(table, SpanGridEdit::InsertRow { index: 1 })
            .unwrap_or_else(|error| panic!("{format:?} insert row 1 under the title: {error:?}")), (4, 3));
        assert_texts(&reopened, table, &[(1, 0, ""), (2, 0, "가"), (3, 1, "나")], &format!("{format:?}"));
        let saved = open_document(&reopened.encode(format).unwrap()).unwrap();
        assert_texts(&saved, table, &[(1, 0, ""), (2, 0, "가"), (3, 1, "나")], &format!("{format:?} saved"));
        assert_eq!(merged_owners(&saved, table), title(), "{format:?}");
        assert_eq!(reopened.edit_span_grid(table, SpanGridEdit::DeleteRow { row: 1, empty_only: true }), Ok((3, 3)), "{format:?}");
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages, page.pages, "{format:?}");
        // The HWPX save of a new document is a converted package. Its column edit is proved by
        // its own HWPX save, like the HWP one.
        assert_eq!(reopened.edit_span_grid(table, SpanGridEdit::InsertColumn { index: 1 })
            .unwrap_or_else(|error| panic!("{format:?} insert column 1: {error:?}")), (3, 4));
        let widened = open_document(&reopened.encode(format).unwrap()).unwrap();
        assert_texts(&widened, table, &[(1, 0, "가"), (1, 1, ""), (2, 2, "나")], &format!("{format:?} widened"));
        assert_eq!(merged_owners(&widened, table), title(), "{format:?}");
        assert_eq!(reopened.edit_span_grid(table, SpanGridEdit::DeleteColumn { column: 1, empty_only: true }), Ok((3, 3)), "{format:?}");
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages, page.pages, "{format:?}");
    }
}

#[test]
fn n010_new_document_merged_table_fills_through_its_drawn_rows() {
    let step = TableDateStep::Months(1);
    let (mut dates, table) = new_titled_table(&[(1, 0, "2024.01.31"), (2, 0, "2024.02.29")]);
    let page = dates.layout(PageRange(0..1)).unwrap();
    assert_eq!(dates.preview_table_date_grid(cell(table, 1, 0), (2, 2), step)
        .unwrap_or_else(|error| panic!("date grid preview: {error:?}")),
        ["2024.02.29", "2024.03.31", "2024.03.29", "2024.04.29"]);
    // The merged title is not a seed.
    assert!(dates.preview_table_date_grid(cell(table, 0, 0), (2, 2), step).is_err());
    assert_eq!(dates.fill_table_date_grid(cell(table, 1, 0), (2, 2), step)
        .unwrap_or_else(|error| panic!("date grid fill: {error:?}")), 4);
    let filled = [
        (1, 0, "2024.01.31"), (1, 1, "2024.02.29"), (1, 2, "2024.03.31"),
        (2, 0, "2024.02.29"), (2, 1, "2024.03.29"), (2, 2, "2024.04.29"),
    ];
    assert_texts(&dates, table, &filled, "dates");
    // A fill writes text only. Every cell is drawn where it was.
    let after = dates.layout(PageRange(0..1)).unwrap();
    assert_eq!(after.pages[0].tables, page.pages[0].tables);
    assert_eq!(after.pages[0].table_cells, page.pages[0].table_cells);
    assert_eq!(after.pages[0].merged_cells, page.pages[0].merged_cells);
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&dates)) {
        let reopened = open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = reopened.tables_in_paragraph(HOST).unwrap()[0];
        assert_texts(&reopened, table, &filled, &format!("{format:?} dates"));
    }

    let (mut integers, table) = new_titled_table(&[(1, 0, "1"), (1, 1, "3"), (2, 0, "10"), (2, 1, "20")]);
    let original = encodings(&integers);
    let undo = integers.checkpoint().unwrap();
    assert_eq!(integers.preview_table_integers(cell(table, 1, 0), (2, 2))
        .unwrap_or_else(|error| panic!("integer grid preview: {error:?}")), ["5", "30"]);
    assert_eq!(integers.fill_table_integers(cell(table, 1, 0), (2, 2))
        .unwrap_or_else(|error| panic!("integer grid fill: {error:?}")), 2);
    assert_texts(&integers, table, &[(1, 2, "5"), (2, 2, "30")], "integers");
    for (format, bytes) in FORMATS.into_iter().zip(encodings(&integers)) {
        let mut reopened = open_document(&bytes).unwrap_or_else(|error| panic!("{format:?} reopen: {error:?}"));
        let table = reopened.tables_in_paragraph(HOST).unwrap()[0];
        assert_texts(&reopened, table, &[(1, 2, "5"), (2, 2, "30")], &format!("{format:?} integers"));
        // A saved new table is still read through its drawn rows.
        assert_eq!(reopened.preview_table_integers(cell(table, 1, 0), (2, 2)), Ok(vec!["5".to_owned(), "30".to_owned()]));
        assert_eq!(reopened.fill_table_integers(cell(table, 1, 0), (2, 2)), Ok(0), "{format:?}: nothing left to change");
    }
    integers.restore_checkpoint(&undo).unwrap();
    assert_eq!(encodings(&integers), original);
}
