use rhwp_wrap::{
    new_document, open_document, AppliedTableRowInsertion, BodyParagraph, CellParagraph,
    CellTextRange, Document, DocumentEdit, DocumentFormat, NewDocument, PageRange, TableAddress,
    TableStructureError, TextPosition, TextRange,
};

const BEFORE: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const HOST: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const AFTER: BodyParagraph = BodyParagraph { section: 0, paragraph: 2 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn put_text(document: &mut Document, paragraph: BodyParagraph, replacement: &str) {
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 },
        replacement,
    }).unwrap();
}

fn cell(table: TableAddress, row: u16, column: u16) -> CellParagraph {
    CellParagraph { table, row, column, paragraph: 0 }
}

fn sample() -> (Document, TableAddress) {
    let mut document = new_document(NewDocument::default()).unwrap();
    put_text(&mut document, BEFORE, "표 앞");
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: BEFORE, byte: "표 앞".len() },
        rows: 2,
        columns: 2,
    }).unwrap();
    put_text(&mut document, AFTER, "표 뒤😀");
    let table = document.tables_in_paragraph(HOST).unwrap()[0];
    for (row, texts) in [(0, ["첫🙂왼쪽", "첫 오른쪽"]), (1, ["둘째 왼쪽", "둘😀오른쪽"])] {
        for (index, text) in texts.into_iter().enumerate() {
            let range = CellTextRange { paragraph: cell(table, row, index as u16), bytes: 0..0 };
            document.replace_cell_text(range, text).unwrap();
        }
    }
    (document, table)
}

#[test]
fn inserting_a_middle_row_and_appending_after_reopen_use_current_cell_addresses() {
    let (mut document, table) = sample();
    let initial = document.layout(PageRange(0..1)).unwrap();
    let template = initial.pages[0].table_cells.iter().find(|cell| cell.row == 1 && cell.column == 0).unwrap();
    let affected = AppliedTableRowInsertion { table, inserted_row: 1, rows: 3, columns: 2 };
    assert_eq!(document.insert_table_row(table, 1), Ok(affected));
    assert_eq!(document.tables_in_paragraph(HOST).unwrap(), [table]);
    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(BEFORE).unwrap(), "표 앞");
        assert_eq!(reopened.paragraph_text(AFTER).unwrap(), "표 뒤😀");
        let table = reopened.tables_in_paragraph(HOST).unwrap()[0];
        for (row, texts) in [(0, ["첫🙂왼쪽", "첫 오른쪽"]), (1, ["", ""]), (2, ["둘째 왼쪽", "둘😀오른쪽"])] {
            for (index, text) in texts.into_iter().enumerate() {
                assert_eq!(reopened.cell_paragraph_text(cell(table, row, index as u16)).unwrap(), text);
            }
        }
        let layout = reopened.layout(PageRange(0..1)).unwrap();
        let regions = &layout.pages[0].table_cells;
        assert_eq!(regions.len(), 6);
        let inserted = regions.iter().find(|cell| cell.row == 1 && cell.column == 0).unwrap();
        assert!((inserted.bounds.height - template.bounds.height).abs() < 0.02);
        assert!((inserted.bounds.width - template.bounds.width).abs() < 0.02);
        assert_eq!(reopened.insert_table_row(table, 3), Ok(AppliedTableRowInsertion { table, inserted_row: 3, rows: 4, columns: 2 }));
        assert_eq!(reopened.cell_paragraph_text(cell(table, 3, 1)).unwrap(), "");
        assert_eq!(reopened.cell_paragraph_text(cell(table, 2, 1)).unwrap(), "둘😀오른쪽");
    }
}

#[test]
fn prepending_and_invalid_indices_are_distinct() {
    let (mut document, table) = sample();
    let before = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(document.insert_table_row(table, 3), Err(TableStructureError::InvalidRowIndex));
    let missing = TableAddress { control: usize::MAX, ..table };
    assert_eq!(document.insert_table_row(missing, 0), Err(TableStructureError::TableNotFound));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    assert_eq!(document.insert_table_row(table, 0), Ok(AppliedTableRowInsertion { table, inserted_row: 0, rows: 3, columns: 2 }));
    assert_eq!(document.cell_paragraph_text(cell(table, 0, 0)).unwrap(), "");
    assert_eq!(document.cell_paragraph_text(cell(table, 1, 0)).unwrap(), "첫🙂왼쪽");
}
