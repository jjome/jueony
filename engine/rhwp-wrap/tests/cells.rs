use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellParagraph, CellTextPosition, CellTextRange,
    Document, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, PageRange,
    ReadDocumentError, TextPosition,
};

const ANCHOR: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

fn new_table() -> Document {
    let mut document = new_document(NewDocument::default()).unwrap();
    document
        .apply(DocumentEdit::InsertTable {
            at: TextPosition { paragraph: ANCHOR, byte: 0 },
            rows: 2,
            columns: 2,
        })
        .unwrap();
    document
}

fn cell(document: &Document, row: u16, column: u16) -> CellParagraph {
    let tables = document.tables_in_paragraph(ANCHOR).unwrap();
    assert_eq!(tables.len(), 1);
    CellParagraph { table: tables[0], row, column, paragraph: 0 }
}

fn range(paragraph: CellParagraph, bytes: std::ops::Range<usize>) -> CellTextRange {
    CellTextRange { paragraph, bytes }
}

#[test]
fn cell_edit_round_trips_korean_and_emoji_without_touching_other_cells() {
    let mut document = new_table();
    let target = cell(&document, 1, 0);
    let neighbor = cell(&document, 0, 1);
    document.replace_cell_text(range(target, 0..0), "초안🙂 표").unwrap();
    document.replace_cell_text(range(neighbor, 0..0), "이웃 셀").unwrap();
    assert_eq!(document.paragraph_text(ANCHOR).unwrap(), "");

    for format in FORMATS {
        let mut reopened = open_document(&document.encode(format).unwrap()).unwrap();
        let target = cell(&reopened, 1, 0);
        let neighbor = cell(&reopened, 0, 1);
        let prior_width = reopened.layout(PageRange(0..1)).unwrap().pages[0].tables[0].width;
        assert_eq!(
            reopened.read_cell_text(range(target, 0.."초안🙂".len())).unwrap(),
            "초안🙂"
        );
        let edit = reopened
            .replace_cell_text(range(target, 0.."초안🙂".len()), "확정😀")
            .unwrap();
        assert!(edit.changed);
        assert_eq!(edit.caret, CellTextPosition { paragraph: target, byte: "확정😀".len() });
        assert_eq!(reopened.cell_paragraph_text(neighbor).unwrap(), "이웃 셀");

        let reopened = open_document(&reopened.encode(format).unwrap()).unwrap();
        assert_eq!(reopened.cell_paragraph_text(cell(&reopened, 1, 0)).unwrap(), "확정😀 표");
        assert_eq!(reopened.cell_paragraph_text(cell(&reopened, 0, 1)).unwrap(), "이웃 셀");
        assert_eq!(reopened.cell_paragraph_text(cell(&reopened, 0, 0)).unwrap(), "");
        assert_eq!(reopened.paragraph_text(ANCHOR).unwrap(), "");
        let width_after = reopened.layout(PageRange(0..1)).unwrap().pages[0].tables[0].width;
        assert_eq!(width_after, prior_width);
    }
}

#[test]
fn invalid_paths_ranges_and_noops_leave_both_formats_unchanged() {
    let mut document = new_table();
    let target = cell(&document, 1, 0);
    document.replace_cell_text(range(target, 0..0), "셀🙂").unwrap();
    let original = FORMATS.map(|format| document.encode(format).unwrap());
    // (0, 2) would flatten to (1, 0) without a column bound check.
    let invalid_column = CellParagraph { row: 0, column: 2, ..target };
    assert_eq!(document.cell_paragraph_text(invalid_column), Err(ReadDocumentError::ParagraphNotFound));
    assert_eq!(
        document.replace_cell_text(range(invalid_column, 0..0), "X"),
        Err(EditDocumentError::ParagraphNotFound)
    );
    let missing_paragraph = CellParagraph { paragraph: 1, ..target };
    assert_eq!(
        document.replace_cell_text(range(missing_paragraph, 0..0), "X"),
        Err(EditDocumentError::ParagraphNotFound)
    );
    let inside_emoji = "셀".len() + 1;
    assert_eq!(
        document.read_cell_text(range(target, 0..inside_emoji)),
        Err(ReadDocumentError::InvalidRange)
    );
    assert_eq!(
        document.replace_cell_text(range(target, inside_emoji.."셀🙂".len()), "X"),
        Err(EditDocumentError::InvalidRange)
    );
    assert_eq!(
        document.replace_cell_text(range(target, 0.."셀".len()), "두\n줄"),
        Err(EditDocumentError::UnsupportedContent)
    );
    let unchanged = document.replace_cell_text(range(target, 0.."셀".len()), "셀").unwrap();
    assert!(!unchanged.changed);
    assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), original);
}
