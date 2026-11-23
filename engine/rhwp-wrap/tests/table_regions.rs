use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document, DocumentEdit,
    DocumentFormat, LayoutDocumentError, NewDocument, PageRange, Rect, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn add_table(document: &mut Document, anchor: BodyParagraph, rows: u16, columns: u16, marker: &str) {
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: anchor, byte: 0 },
        rows,
        columns,
    }).unwrap();
    let table = document.tables_in_paragraph(anchor).unwrap()[0];
    let first_cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph: first_cell, bytes: 0..0 }, marker).unwrap();
}

fn contains(bounds: Rect, point: (f64, f64)) -> bool {
    bounds.x <= point.0 && point.0 < bounds.x + bounds.width
        && bounds.y <= point.1 && point.1 < bounds.y + bounds.height
}

fn assert_two_tables(document: &Document) {
    let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
    assert_eq!(page.table_cells.len(), 7);
    let first = document.tables_in_paragraph(FIRST).unwrap()[0];
    let second = document.tables_in_paragraph(SECOND).unwrap()[0];
    assert_ne!(first, second);
    let mut vertical_positions = Vec::new();

    for (table, marker, expected) in [(first, "첫표", 4), (second, "다른표", 3)] {
        let cells: Vec<_> = page.table_cells.iter().filter(|region| region.table == table).collect();
        assert_eq!(cells.len(), expected);
        let cell = cells.iter().find(|region| region.row == 0 && region.column == 0).unwrap();
        let words = page.text.iter().find(|run| run.text == marker).unwrap();
        let midpoint = (words.bounds.x + words.bounds.width / 2.0, words.baseline_y);
        assert!(contains(cell.bounds, midpoint), "marker {marker} left its owning cell");
        let address = CellParagraph { table, row: cell.row, column: cell.column, paragraph: 0 };
        assert_eq!(document.cell_paragraph_text(address).unwrap(), marker);
        vertical_positions.push(cell.bounds.y);
    }
    assert!(vertical_positions[0] < vertical_positions[1]);

    for cell in &page.table_cells {
        let bounds = cell.bounds;
        assert!(contains(page.size, (bounds.x, bounds.y)));
        assert!(bounds.width > 0.0 && bounds.height > 0.0);
        assert!(bounds.x + bounds.width <= page.size.x + page.size.width + 1e-6);
        assert!(bounds.y + bounds.height <= page.size.y + page.size.height + 1e-6);
    }
}

#[test]
fn overlapping_row_and_column_numbers_keep_their_owning_tables_on_reopen() {
    let mut document = new_document(NewDocument::default()).unwrap();
    add_table(&mut document, FIRST, 2, 2, "첫표");
    add_table(&mut document, SECOND, 1, 3, "다른표");
    assert_two_tables(&document);
    for format in FORMATS {
        let bytes = document.encode(format).unwrap();
        assert_two_tables(&open_document(&bytes).unwrap());
    }
}

#[test]
fn empty_or_invalid_page_ranges_do_not_synthesize_table_regions() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let page = document.layout(PageRange(0..1)).unwrap();
    assert!(page.pages[0].table_cells.is_empty());
    add_table(&mut document, FIRST, 1, 1, "내용");
    let bytes = FORMATS.map(|format| document.encode(format).unwrap());
    assert!(document.layout(PageRange(1..1)).unwrap().pages.is_empty());
    assert_eq!(document.layout(PageRange(1..2)), Err(LayoutDocumentError::InvalidPageRange));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), bytes);
}

#[test]
fn table_moves_across_an_automatic_page_boundary_after_body_edit() {
    let mut document = new_document(NewDocument::default()).unwrap();
    for index in 0..38 {
        let paragraph = BodyParagraph { section: 0, paragraph: index };
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 },
            replacement: "본문",
        }).unwrap();
        if index < 37 {
            document.apply(DocumentEdit::SplitParagraph {
                at: TextPosition { paragraph, byte: "본문".len() },
            }).unwrap();
        }
    }
    let predecessor = BodyParagraph { section: 0, paragraph: 37 };
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: predecessor, byte: "본문".len() },
        rows: 3,
        columns: 2,
    }).unwrap();
    let anchor = BodyParagraph { section: 0, paragraph: 38 };
    let table = document.tables_in_paragraph(anchor).unwrap()[0];
    let target = CellParagraph { table, row: 2, column: 1, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph: target, bytes: 0..0 }, "경계표").unwrap();

    let before = document.layout(PageRange(0..1)).unwrap();
    assert_eq!(before.total_pages, 1);
    assert_eq!(before.pages[0].table_cells.len(), 6);
    let checkpoint = document.checkpoint().unwrap();

    for _ in 0..4 {
        document.apply(DocumentEdit::SplitParagraph {
            at: TextPosition { paragraph: FIRST, byte: 0 },
        }).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: "추가",
        }).unwrap();
    }

    let anchor = BodyParagraph { section: 0, paragraph: 42 };
    let table = document.tables_in_paragraph(anchor).unwrap()[0];
    let target = CellParagraph { table, ..target };
    document.replace_cell_text(CellTextRange { paragraph: target, bytes: 0.."경계표".len() }, "경계편집").unwrap();
    for format in FORMATS {
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let layout = reopened.layout(PageRange(0..2)).unwrap();
        assert_eq!(layout.total_pages, 2);
        assert!(layout.pages[0].table_cells.is_empty());
        let page = &layout.pages[1];
        assert_eq!(page.table_cells.len(), 6);
        let table = reopened.tables_in_paragraph(anchor).unwrap()[0];
        assert!(page.table_cells.iter().all(|cell| cell.table == table));
        let region = page.table_cells.iter().find(|cell| cell.row == 2 && cell.column == 1).unwrap();
        let run = page.text.iter().find(|run| run.text == "경계편집").unwrap();
        assert!(contains(region.bounds, (run.bounds.x + run.bounds.width / 2.0, run.baseline_y)));
        assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, ..target }).unwrap(), "경계편집");
    }

    document.restore_checkpoint(&checkpoint).unwrap();
    assert_eq!(document.layout(PageRange(0..1)).unwrap(), before);
    let original = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 38 }).unwrap()[0];
    assert_eq!(document.cell_paragraph_text(CellParagraph { table: original, ..target }).unwrap(), "경계표");
}
