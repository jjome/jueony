use rhwp_wrap::{
    new_document, BodyParagraph, CaretRect, CaretRectError, Document, DocumentEdit,
    DocumentFormat, NewDocument, PageRange, TextPosition, TextRange,
};

const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };

fn at(paragraph: BodyParagraph, byte: usize) -> TextPosition {
    TextPosition { paragraph, byte }
}

fn type_text(document: &mut Document, text: &str) {
    document
        .apply(DocumentEdit::ReplaceText {
            range: TextRange { paragraph: FIRST, bytes: 0..0 },
            replacement: text,
        })
        .unwrap();
}

fn assert_on_first_page(document: &Document, caret: CaretRect) {
    let layout = document.layout(PageRange(0..1)).unwrap();
    let paper = layout.pages[0].size;
    assert_eq!(caret.page_index, 0);
    assert!(caret.x > paper.x && caret.x < paper.x + paper.width);
    assert!(caret.y > paper.y && caret.height > 0.0);
    assert!(caret.y + caret.height < paper.y + paper.height);
}

#[test]
fn empty_caret_and_astral_scalar_positions_return_native_dips() {
    let mut document = new_document(NewDocument::default()).unwrap();
    let blank = document.caret_rect(at(FIRST, 0)).unwrap();
    assert_on_first_page(&document, blank);

    let line = "한🙂글";
    type_text(&mut document, line);
    let start = document.caret_rect(at(FIRST, 0)).unwrap();
    let after_hangul = document.caret_rect(at(FIRST, "한".len())).unwrap();
    let after_emoji = document.caret_rect(at(FIRST, "한🙂".len())).unwrap();
    let end = document.caret_rect(at(FIRST, line.len())).unwrap();
    for caret in [start, after_hangul, after_emoji, end] {
        assert_on_first_page(&document, caret);
    }
    let line_widths = [start.x, after_hangul.x, after_emoji.x, end.x];
    assert!(line_widths.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn splitting_a_paragraph_moves_the_caret_to_the_next_line() {
    let mut document = new_document(NewDocument::default()).unwrap();
    type_text(&mut document, "앞🙂뒤 한글");
    let start = document.caret_rect(at(FIRST, 0)).unwrap();
    let split = document
        .apply(DocumentEdit::SplitParagraph { at: at(FIRST, "앞🙂".len()) })
        .unwrap();
    let insertion_end = split.insertion_end.unwrap();
    assert_eq!(insertion_end, at(SECOND, 0));
    let following = document.caret_rect(insertion_end).unwrap();
    assert_on_first_page(&document, following);
    assert!((following.x - start.x).abs() < 0.2);
    assert!(following.y > start.y);
}

#[test]
fn invalid_positions_and_table_anchors_do_not_guess_caret_coordinates() {
    let mut document = new_document(NewDocument::default()).unwrap();
    type_text(&mut document, "한🙂");
    let original = document.encode(DocumentFormat::Hwp).unwrap();
    for byte in [1, "한".len() + 1, "한🙂".len() + 1, usize::MAX] {
        assert_eq!(document.caret_rect(at(FIRST, byte)), Err(CaretRectError::InvalidPosition));
    }
    assert_eq!(document.caret_rect(at(SECOND, 0)), Err(CaretRectError::ParagraphNotFound));
    assert_eq!(document.encode(DocumentFormat::Hwp).unwrap(), original);

    document
        .apply(DocumentEdit::InsertTable { at: at(FIRST, "한🙂".len()), rows: 2, columns: 2 })
        .unwrap();
    // A caret can stand before a table, as in Hangul 2024, below the line above it.
    let above = document.caret_rect(at(FIRST, 0)).unwrap();
    let table = document.caret_rect(at(SECOND, 0)).unwrap();
    assert_on_first_page(&document, table);
    assert!(table.y > above.y);
}
