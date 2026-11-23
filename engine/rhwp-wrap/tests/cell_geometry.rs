use rhwp_wrap::{
    new_document, open_document, BodyParagraph, CellGeometryError, CellParagraph, CellTextPosition,
    CellTextRange, DocumentEdit, DocumentFormat, NewDocument, PageRange, TextPosition,
    TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const TABLE_ANCHOR: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
const CELL_TEXT: &str = "셀🙂끝";

#[test]
fn cell_carets_and_nearest_utf8_hit_keep_their_owner_in_both_formats() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let body = "표 위 본문";
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: FIRST, bytes: 0..0 },
        replacement: body,
    }).unwrap();
    document.apply(DocumentEdit::SplitParagraph {
        at: TextPosition { paragraph: FIRST, byte: body.len() },
    }).unwrap();
    document.apply(DocumentEdit::InsertTable {
        at: TextPosition { paragraph: TABLE_ANCHOR, byte: 0 },
        rows: 2,
        columns: 2,
    }).unwrap();
    let table = document.tables_in_paragraph(TABLE_ANCHOR).unwrap()[0];
    let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, CELL_TEXT).unwrap();

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = document.encode(format).unwrap();
        let document = open_document(&source).unwrap();
        let before_queries = document.encode(format).unwrap();
        let table = document.tables_in_paragraph(TABLE_ANCHOR).unwrap()[0];
        let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
        let bounds = page.table_cells.iter().find(|region| {
            region.table == table && region.row == 0 && region.column == 0
        }).unwrap().bounds;
        let boundaries = [0, "셀".len(), "셀🙂".len(), CELL_TEXT.len()];
        let carets = boundaries.map(|byte| {
            let position = CellTextPosition { paragraph, byte };
            let caret = document.cell_caret_rect(position).unwrap();
            assert_eq!(caret.page_index, 0);
            assert!(caret.x >= bounds.x && caret.x < bounds.x + bounds.width);
            assert!(caret.y >= bounds.y && caret.y + caret.height <= bounds.y + bounds.height + 0.11);
            let hit = document.hit_test_cell(caret.page_index, caret.x, caret.y + caret.height / 2.0);
            assert_eq!(hit, Ok(Some(position)));
            caret
        });
        let (left, right) = (carets[1], carets[2]);
        assert!(left.x < right.x);
        for (fraction, byte) in [(0.2, boundaries[1]), (0.8, boundaries[2])] {
            let x = left.x + (right.x - left.x) * fraction;
            assert_eq!(document.hit_test_cell(0, x, left.y + left.height / 2.0),
                Ok(Some(CellTextPosition { paragraph, byte })));
        }

        let empty = CellTextPosition { paragraph: CellParagraph { column: 1, ..paragraph }, byte: 0 };
        let caret = document.cell_caret_rect(empty).unwrap();
        assert!(caret.x >= bounds.x + bounds.width);
        assert_eq!(document.hit_test_cell(0, caret.x, caret.y + caret.height / 2.0), Ok(Some(empty)));

        let caret = document.caret_rect(TextPosition { paragraph: FIRST, byte: 0 }).unwrap();
        assert_eq!(document.hit_test_cell(0, caret.x, caret.y + caret.height / 2.0), Ok(None));
        assert_eq!(document.hit_test_cell(0, page.size.width, 140.0), Ok(None));
        assert_eq!(document.hit_test_cell(0, f64::NAN, 140.0), Err(CellGeometryError::InvalidPoint));
        assert_eq!(document.hit_test_cell(1, 200.0, 140.0), Err(CellGeometryError::PageOutOfRange));
        assert_eq!(document.cell_caret_rect(CellTextPosition { paragraph, byte: boundaries[1] + 1 }),
            Err(CellGeometryError::InvalidPosition));
        let missing = CellTextPosition { paragraph: CellParagraph { column: 2, ..paragraph }, byte: 0 };
        assert_eq!(document.cell_caret_rect(missing), Err(CellGeometryError::ParagraphNotFound));
        assert_eq!(document.encode(format).unwrap(), before_queries);
    }
}
