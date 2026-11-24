use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document,
    DocumentEdit, DocumentFormat, NewDocument, PageRange, TableAddress, TablePageBreak,
    TablePagination, TableStructureError, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample() -> (Document, TableAddress) {
    sample_rows(12)
}

fn sample_rows(rows: u16) -> (Document, TableAddress) {
    let mut document = new_document(NewDocument::default()).unwrap();
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: "본문",
    }).unwrap();
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: FIRST, byte: "본문".len() },
        rows,
        columns: 2,
    }).unwrap();
    let table = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap()[0];
    for (row, marker) in [(0, "첫제목"), (1, "둘째제목"), (2, "처음데이터"), (rows - 1, "마지막데이터")] {
        let paragraph = CellParagraph { table, row, column: 0, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, marker).unwrap();
    }
    (document, table)
}

#[test]
fn repeated_heading_insertion_only_accepts_the_first_body_boundary() {
    let (mut document, table) = sample_rows(4);
    let options = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    document.set_table_pagination(table, options).unwrap();
    for format in FORMATS {
        let input = document.encode(format).unwrap();
        let mut copy = open_document(&input).unwrap();
        let before = copy.encode(format).unwrap();
        for index in [0, 1, 3, 4] {
            assert_eq!(copy.insert_table_row(table, index), Err(TableStructureError::UnsupportedContent));
        }
        assert!(copy.encode(format).unwrap() == before, "{format:?}");
        assert_eq!(copy.insert_table_row(table, 2).unwrap().rows, 5, "{format:?}");
        let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.table_pagination(table).unwrap(), options);
        for (row, text) in [(0, "첫제목"), (1, "둘째제목"), (2, ""), (3, "처음데이터"), (4, "마지막데이터")] {
            let cell = CellParagraph { table, row, column: 0, paragraph: 0 };
            assert_eq!(reopened.cell_paragraph_text(cell).unwrap(), text);
        }
        assert_eq!(reopened.layout(PageRange(0..0)).unwrap().total_pages, 1);
    }
}

#[test]
fn repeated_heading_deletion_keeps_a_body_row_and_preserves_the_heading() {
    let (mut document, table) = sample_rows(4);
    let options = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    document.set_table_pagination(table, options).unwrap();
    for format in FORMATS {
        let mut copy = open_document(&document.encode(format).unwrap()).unwrap();
        let before = copy.encode(format).unwrap();
        for (index, by_row) in [(0, true), (1, true), (3, true), (0, false)] {
            assert!(!copy.can_delete_table_strip(table, index, by_row));
        }
        assert!(copy.encode(format).unwrap() == before);
        assert_eq!(copy.delete_table_strip(table, 2, true).unwrap(), (3, 2), "{format:?}");
        let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
        assert!(!reopened.can_delete_table_strip(table, 2, true));
        assert_eq!(reopened.table_pagination(table).unwrap(), options);
        assert_eq!(reopened.layout(PageRange(0..0)).unwrap().total_pages, 1);
        for (row, text) in [(0, "첫제목"), (1, "둘째제목"), (2, "마지막데이터")] {
            assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, row, column: 0, paragraph: 0 }).unwrap(), text);
        }
    }
}

#[test]
fn page_modes_and_heading_rows_survive_both_formats() {
    let (mut document, table) = sample();
    let malformed = TablePagination { page_break: TablePageBreak::Row, header_rows: 0, repeat_header: true };
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(document.set_table_pagination(table, malformed), Err(TableStructureError::UnsupportedContent));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);

    for page_break in [TablePageBreak::Row, TablePageBreak::Cell, TablePageBreak::None] {
        let options = TablePagination { page_break, header_rows: 2, repeat_header: true };
        document.set_table_pagination(table, options).unwrap();
        assert_eq!(document.table_pagination(table).unwrap(), options);
        for format in FORMATS {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let table = reopened.tables_in_paragraph(table.anchor).unwrap()[0];
            assert_eq!(reopened.table_pagination(table).unwrap(), options);
            assert_eq!(reopened.cell_paragraph_text(CellParagraph { table, row: 11, column: 0, paragraph: 0 }).unwrap(), "마지막데이터");
        }
    }
}

#[test]
fn row_break_repeats_both_heading_rows_on_continuation_page() {
    let (mut document, table) = sample();
    let options = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
    document.set_table_pagination(table, options).unwrap();
    for _ in 0..35 {
        document.apply(DocumentEdit::SplitParagraph {
            at: TextPosition { paragraph: FIRST, byte: 0 },
        }).unwrap();
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: "본문",
        }).unwrap();
    }
    for format in FORMATS {
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let layout = reopened.layout(PageRange(0..2)).unwrap();
        assert_eq!(layout.total_pages, 2);
        for page in &layout.pages {
            assert!(page.text.iter().any(|run| run.text == "첫제목"), "page {}", page.index);
            assert!(page.text.iter().any(|run| run.text == "둘째제목"), "page {}", page.index);
        }
        assert!(layout.pages[0].text.iter().any(|run| run.text == "처음데이터"));
        assert!(layout.pages[1].text.iter().any(|run| run.text == "마지막데이터"));
    }
}
