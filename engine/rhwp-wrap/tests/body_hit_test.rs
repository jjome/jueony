use rhwp_wrap::{
    new_document, open_document, BodyHitTestError, BodyParagraph, CaretRect, Document, DocumentEdit,
    DocumentFormat, NewDocument, PageRange, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };

fn at(paragraph: BodyParagraph, byte: usize) -> TextPosition {
    TextPosition { paragraph, byte }
}

fn insert(document: &mut Document, paragraph: BodyParagraph, text: &str) {
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: text,
    }).unwrap();
}

fn caret_hit(document: &Document, caret: CaretRect) -> Option<TextPosition> {
    document.hit_test_body(caret.page_index, caret.x, caret.y + caret.height / 2.0).unwrap()
}

#[test]
fn blank_body_nearest_start_and_half_open_page_edges() {
    let document = new_document(NewDocument::default()).unwrap();
    let paper = document.layout(PageRange(0..1)).unwrap().pages[0].size;
    let start = document.caret_rect(at(FIRST, 0)).unwrap();
    let y = start.y + start.height / 2.0;
    assert_eq!(caret_hit(&document, start), Some(at(FIRST, 0)));
    assert_eq!(document.hit_test_body(0, paper.x, y).unwrap(), Some(at(FIRST, 0)));
    for (x, y) in [(paper.x - 0.1, y), (paper.x + paper.width, y),
        (start.x, paper.y - 0.1), (start.x, paper.y + paper.height)]
    {
        assert_eq!(document.hit_test_body(0, x, y).unwrap(), None);
    }
    assert_eq!(document.hit_test_body(1, start.x, y), Err(BodyHitTestError::PageOutOfRange));
    assert_eq!(document.hit_test_body(0, f64::NAN, y), Err(BodyHitTestError::InvalidPoint));
    assert_eq!(document.hit_test_body(0, start.x, f64::INFINITY), Err(BodyHitTestError::InvalidPoint));
}

fn assert_body_positions(document: &Document) {
    for (paragraph, text, offsets) in [
        (FIRST, "한🙂글", [0, "한".len(), "한🙂".len(), "한🙂글".len()]),
        (SECOND, "두𐐷째", [0, "두".len(), "두𐐷".len(), "두𐐷째".len()]),
    ] {
        assert_eq!(document.paragraph_text(paragraph).unwrap(), text);
        for byte in offsets {
            let point = document.caret_rect(at(paragraph, byte)).unwrap();
            let hit = caret_hit(document, point).unwrap();
            assert_eq!(hit, at(paragraph, byte));
            assert!(text.is_char_boundary(hit.byte));
        }
    }

    let left = document.caret_rect(at(FIRST, "한".len())).unwrap();
    let right = document.caret_rect(at(FIRST, "한🙂".len())).unwrap();
    let interval = right.x - left.x;
    assert!(interval > 0.0);
    let y = left.y + left.height / 2.0;
    assert_eq!(
        document.hit_test_body(0, left.x + 0.2 * interval, y).unwrap(),
        Some(at(FIRST, "한".len()))
    );
    assert_eq!(
        document.hit_test_body(0, left.x + 0.8 * interval, y).unwrap(),
        Some(at(FIRST, "한🙂".len()))
    );
}

#[test]
fn korean_and_astral_boundaries_are_nearest_in_the_correct_paragraph() {
    let mut document = new_document(NewDocument::default()).unwrap();
    insert(&mut document, FIRST, "한🙂글");
    document.apply(DocumentEdit::SplitParagraph { at: at(FIRST, "한🙂글".len()) }).unwrap();
    insert(&mut document, SECOND, "두𐐷째");
    assert_body_positions(&document);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopened = open_document(&document.encode(format).unwrap()).unwrap();
        assert_body_positions(&reopened);
    }
}

#[test]
fn clicks_place_the_caret_in_a_line_holding_a_field_or_memo() {
    let mut document = new_document(NewDocument::default()).unwrap();
    insert(&mut document, FIRST, "가나다 ");
    document.apply(DocumentEdit::SplitParagraph { at: at(FIRST, "가나다 ".len()) }).unwrap();
    insert(&mut document, SECOND, "메모 줄");
    document.apply(DocumentEdit::InsertInputField { at: at(FIRST, "가나다 ".len()), guide: "입력" }).unwrap();
    document.apply(DocumentEdit::InsertMemo { at: at(SECOND, "메모".len()), text: "확인", author: "사용자" }).unwrap();
    for (paragraph, byte) in [(FIRST, 0), (FIRST, "가".len()), (SECOND, 0), (SECOND, "메".len())] {
        let caret = document.caret_rect(at(paragraph, byte)).unwrap();
        assert_eq!(caret_hit(&document, caret), Some(at(paragraph, byte)));
    }
}

#[test]
fn table_cell_hits_do_not_fall_back_to_body() {
    let mut document = new_document(NewDocument::default()).unwrap();
    insert(&mut document, FIRST, "본문");
    document.apply(DocumentEdit::InsertTable {
        at: at(FIRST, "본문".len()), rows: 2, columns: 2,
    }).unwrap();
    let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
    assert_eq!(page.table_cells.len(), 4);
    for cell in &page.table_cells {
        let rect = cell.bounds;
        assert_eq!(
            document.hit_test_body(page.index, rect.x + rect.width / 2.0, rect.y + rect.height / 2.0).unwrap(),
            None
        );
    }
    let start = document.caret_rect(at(FIRST, 0)).unwrap();
    assert_eq!(caret_hit(&document, start), Some(at(FIRST, 0)));
}
