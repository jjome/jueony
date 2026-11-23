use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextRange, Document,
    CharacterFormat, DocumentEdit, DocumentFormat, FontWeight, NewDocument, PageRange, TableAddress,
    TableStructureError,
    TextPosition, TextRange,
};

const BEFORE: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const HOST: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const AFTER: BodyParagraph = BodyParagraph { section: 0, paragraph: 2 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn sample() -> (Document, TableAddress) {
    let mut document = new_document(NewDocument::default()).unwrap();
    for (paragraph, replacement) in [(BEFORE, "표 앞"), (AFTER, "표 뒤")] {
        if paragraph == AFTER {
            document.apply(DocumentEdit::InsertTable {
                at: TextPosition { paragraph: BEFORE, byte: "표 앞".len() },
                rows: 2,
                columns: 2,
            }).unwrap();
        }
        document.apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph, bytes: 0..0 },
            replacement,
        }).unwrap();
    }
    document.set_body_character_format(
        TextRange { paragraph: AFTER, bytes: 0.."표 뒤".len() },
        CharacterFormat { weight: Some(FontWeight::Bold), slant: None },
    ).unwrap();
    let table = document.tables_in_paragraph(HOST).unwrap()[0];
    for (row, column, marker) in [(0, 0, "왼쪽"), (0, 1, "오른쪽🙂"), (1, 1, "그대로")] {
        document.replace_cell_text(CellTextRange {
            paragraph: CellParagraph { table, row, column, paragraph: 0 },
            bytes: 0..0,
        }, marker).unwrap();
    }
    (document, table)
}

fn text(document: &Document, table: TableAddress, row: u16, column: u16, paragraph: usize) -> &str {
    document.cell_paragraph_text(CellParagraph { table, row, column, paragraph }).unwrap()
}

#[test]
fn merge_split_reopen_both_formats_and_restore_checkpoint() {
    let (mut document, table) = sample();
    let original = FORMATS.map(|format| document.encode(format).unwrap());
    let checkpoint = document.checkpoint().unwrap();
    document.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let table = reopened.tables_in_paragraph(HOST).unwrap()[0];
        assert_eq!(reopened.layout(PageRange(0..1)).unwrap().pages[0].table_cells.len(), 2);

        reopened.split_table_cell(table, (0, 0)).unwrap();
        let split = open_document(&reopened.encode(format).unwrap()).unwrap();
        let table = split.tables_in_paragraph(HOST).unwrap()[0];
        assert_eq!(split.layout(PageRange(0..1)).unwrap().pages[0].table_cells.len(), 4);
        assert_eq!(text(&split, table, 0, 0, 1), "오른쪽🙂");
        assert_eq!(text(&split, table, 0, 1, 0), "");
        assert_eq!(text(&split, table, 1, 1, 0), "그대로");
        assert_eq!(split.paragraph_text(BEFORE).unwrap(), "표 앞");
        assert_eq!(split.paragraph_text(AFTER).unwrap(), "표 뒤");
        assert_eq!(split.body_character_format_at(TextPosition { paragraph: AFTER, byte: 0 }).unwrap().weight, FontWeight::Bold);
    }
    document.restore_checkpoint(&checkpoint).unwrap();
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), original);
}

#[test]
fn overlapping_merge_leaves_existing_grid_and_both_encodings_intact() {
    let (mut document, table) = sample();
    document.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
    let merged = FORMATS.map(|format| document.encode(format).unwrap());
    assert_eq!(document.merge_table_cells(table, (0, 1), (1, 1)), Err(TableStructureError::UnsupportedContent));
    assert_eq!(document.split_table_cell(table, (0, 1)), Err(TableStructureError::UnsupportedContent));
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), merged);
}
