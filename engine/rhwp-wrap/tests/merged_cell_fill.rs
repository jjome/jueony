//! N010 fills over a merged destination. A merged cell wholly inside the selection takes the one
//! value every position it covers computes. A merged cell only partly selected, or one that would
//! get two different values, refuses the fill and leaves the document unchanged.

use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document, DocumentFormat,
    EditDocumentError, NewDocument, PageLength, PageRange, TableAddress, TableDateFillError, TableDateStep,
    TextPosition,
};

const HOST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

/// A 3×4 table whose last column is one merged cell over rows 1 and 2, saved in both formats.
/// Made only through the product's own creation, text and merge commands.
fn shared_column(texts: &[(u16, u16, &str)]) -> [Vec<u8>; 2] {
    let mut document = new_document(NewDocument::default()).expect("new document");
    let table = document.insert_table_with_width(TextPosition { paragraph: HOST, byte: 0 }, 3, 4, PageLength(30_000))
        .expect("new 3x4 table").table;
    for &(row, column, text) in [(0, 0, "구분")].iter().chain(texts) {
        document.replace_cell_text(CellTextRange { paragraph: cell(table, row, column), bytes: 0..0 }, text)
            .expect("cell text");
    }
    document.merge_table_cells(table, (1, 3), (2, 3)).expect("shared merge");
    FORMATS.map(|format| document.encode(format).unwrap_or_else(|error| panic!("{format:?} save: {error:?}")))
}

fn open(format: DocumentFormat, bytes: &[u8]) -> (Document, TableAddress) {
    let document = open_document(bytes).unwrap_or_else(|error| panic!("{format:?} open: {error:?}"));
    let table = document.tables_in_paragraph(HOST).unwrap()[0];
    (document, table)
}

fn assert_texts(document: &Document, table: TableAddress, expected: &[(u16, u16, &str)], label: &str) {
    for &(row, column, text) in expected {
        let found = document.cell_paragraph_text(cell(table, row, column))
            .unwrap_or_else(|error| panic!("{label}: cell {row},{column}: {error:?}"));
        assert_eq!(found, text, "{label}: cell {row},{column}");
    }
}

/// The text drawn inside the merged cell, which `cell_paragraph_text` does not address.
fn shared_text(document: &Document, table: TableAddress) -> String {
    let layout = document.layout(PageRange(0..1)).unwrap();
    let page = &layout.pages[0];
    let regions: Vec<_> = page.merged_cells.iter().filter(|region| region.table == table).collect();
    let [region] = regions[..] else { panic!("one merged cell: {regions:?}") };
    assert_eq!((region.row, region.column), (1, 3));
    let bounds = region.bounds;
    page.text.iter().filter(|run| {
        let x = run.bounds.x + run.bounds.width / 2.0;
        let y = run.bounds.y + run.bounds.height / 2.0;
        x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
    }).map(|run| run.text.as_str()).collect()
}

fn reopened_shared_text(document: &Document, format: DocumentFormat) -> (Document, TableAddress, String) {
    let (saved, table) = open(format, &document.encode(format).unwrap());
    let text = shared_text(&saved, table);
    (saved, table, text)
}

#[test]
fn n010_copy_rectangle_writes_a_shared_merged_cell_once_in_both_formats() {
    for (format, bytes) in FORMATS.into_iter().zip(shared_column(&[(1, 0, "보류"), (2, 0, "보류")])) {
        let (mut document, table) = open(format, &bytes);
        let before = document.encode(format).unwrap();
        let undo = document.checkpoint().unwrap();
        assert_eq!(document.preview_table_copies(cell(table, 1, 0), (2, 3)).unwrap_or_else(|error| panic!("{format:?}: {error:?}")),
            vec!["보류".to_owned(); 5], "{format:?}: two cells in each row and the shared cell once");
        assert_eq!(document.fill_table_copies(cell(table, 1, 0), (2, 3)), Ok(5), "{format:?}");
        let filled = [(1, 1, "보류"), (1, 2, "보류"), (2, 1, "보류"), (2, 2, "보류")];
        assert_texts(&document, table, &filled, &format!("{format:?}"));
        assert_eq!(shared_text(&document, table), "보류", "{format:?}");
        let (saved, saved_table, text) = reopened_shared_text(&document, format);
        assert_texts(&saved, saved_table, &filled, &format!("{format:?} reopened"));
        assert_eq!(text, "보류", "{format:?} reopened");
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
    }
}

#[test]
fn n010_date_and_integer_rectangles_share_a_merged_cell_only_when_rows_agree_in_both_formats() {
    let step = TableDateStep::Months(1);
    let agreeing = [(1, 0, "2024-01-31"), (2, 0, "2024-01-31")];
    for (format, bytes) in FORMATS.into_iter().zip(shared_column(&agreeing)) {
        let (mut document, table) = open(format, &bytes);
        assert_eq!(document.preview_table_date_grid(cell(table, 1, 0), (2, 3), step)
            .unwrap_or_else(|error| panic!("{format:?} date preview: {error:?}")),
            ["2024-02-29", "2024-03-31", "2024-04-30", "2024-02-29", "2024-03-31"]);
        assert_eq!(document.fill_table_date_grid(cell(table, 1, 0), (2, 3), step), Ok(5), "{format:?}");
        assert_eq!(shared_text(&document, table), "2024-04-30", "{format:?}");
        let (_, _, text) = reopened_shared_text(&document, format);
        assert_eq!(text, "2024-04-30", "{format:?} reopened");
    }

    // The two rows would write different dates into the one shared cell.
    let conflicting = [(1, 0, "2024-01-31"), (2, 0, "2024-02-29")];
    for (format, bytes) in FORMATS.into_iter().zip(shared_column(&conflicting)) {
        let (mut document, table) = open(format, &bytes);
        let before = document.encode(format).unwrap();
        let refused = TableDateFillError::Edit(EditDocumentError::UnsupportedContent);
        assert_eq!(document.preview_table_date_grid(cell(table, 1, 0), (2, 3), step), Err(refused), "{format:?}");
        assert_eq!(document.fill_table_date_grid(cell(table, 1, 0), (2, 3), step), Err(refused), "{format:?}");
        assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
    }

    let integers = [(1, 0, "1"), (1, 1, "2"), (2, 0, "1"), (2, 1, "2")];
    for (format, bytes) in FORMATS.into_iter().zip(shared_column(&integers)) {
        let (mut document, table) = open(format, &bytes);
        assert_eq!(document.preview_table_integers(cell(table, 1, 0), (2, 3))
            .unwrap_or_else(|error| panic!("{format:?} integer preview: {error:?}")), ["3", "4", "3"]);
        assert_eq!(document.fill_table_integers(cell(table, 1, 0), (2, 3)), Ok(3), "{format:?}");
        assert_texts(&document, table, &[(1, 2, "3"), (2, 2, "3")], &format!("{format:?} integers"));
        assert_eq!(shared_text(&document, table), "4", "{format:?}");
        let (_, _, text) = reopened_shared_text(&document, format);
        assert_eq!(text, "4", "{format:?} reopened");
    }
}

#[test]
fn n010_a_partly_selected_merged_cell_refuses_every_fill_in_both_formats() {
    let texts = [(1, 0, "2024-01-31"), (1, 1, "1"), (1, 2, "2")];
    for (format, bytes) in FORMATS.into_iter().zip(shared_column(&texts)) {
        let (mut document, table) = open(format, &bytes);
        let before = document.encode(format).unwrap();
        let refused = EditDocumentError::UnsupportedContent;
        // Row 1 alone reaches only the top half of the shared cell.
        assert_eq!(document.preview_table_copies(cell(table, 1, 0), (1, 3)), Err(refused), "{format:?} copies");
        assert_eq!(document.fill_table_copies(cell(table, 1, 0), (1, 3)), Err(refused), "{format:?} copies");
        assert_eq!(document.preview_table_dates(cell(table, 1, 0), (1, 3), TableDateStep::Days(1)),
            Err(TableDateFillError::Edit(refused)), "{format:?} dates");
        assert_eq!(document.fill_table_dates(cell(table, 1, 0), (1, 3), TableDateStep::Days(1)),
            Err(TableDateFillError::Edit(refused)), "{format:?} dates");
        assert_eq!(document.preview_table_integers(cell(table, 1, 1), (1, 3)), Err(refused), "{format:?} integers");
        assert_eq!(document.fill_table_integers(cell(table, 1, 1), (1, 3)), Err(refused), "{format:?} integers");
        assert_eq!(document.encode(format).unwrap(), before, "{format:?}");
    }
}
