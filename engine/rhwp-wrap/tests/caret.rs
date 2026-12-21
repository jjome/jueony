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

/// A Hangul-made paragraph holding a floating picture and 앞🙂뒤-like text with an emoji: every
/// letter boundary stands right of the one before it, so the end is after the last letter.
#[test]
fn letters_after_an_emoji_beside_a_floating_picture_keep_their_own_caret_places() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/editor-native/tests/fixtures/floating-png.hwpx");
    let document = rhwp_wrap::open_document(&std::fs::read(path).unwrap()).unwrap();
    let paragraph = (0..8)
        .map(|paragraph| BodyParagraph { section: 0, paragraph })
        .find(|&place| document.paragraph_text(place).is_ok_and(|text| text.chars().any(|ch| u32::from(ch) > 0xFFFF)))
        .expect("a paragraph with an emoji");
    let text = document.paragraph_text(paragraph).unwrap().to_owned();
    let places: Vec<(usize, f64)> = text.char_indices().map(|(byte, _)| byte).chain([text.len()])
        .map(|byte| (byte, document.caret_rect(at(paragraph, byte)).unwrap().x)).collect();
    for pair in places.windows(2) {
        assert!(pair[1].1 > pair[0].1 + 0.5, "{text:?}: {places:?}");
    }
}

/// End on that line goes after its last letter, not before it.
#[test]
fn the_line_of_an_emoji_beside_a_floating_picture_ends_after_its_last_letter() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/editor-native/tests/fixtures/floating-png.hwpx");
    let document = rhwp_wrap::open_document(&std::fs::read(path).unwrap()).unwrap();
    let paragraph = (0..8)
        .map(|paragraph| BodyParagraph { section: 0, paragraph })
        .find(|&place| document.paragraph_text(place).is_ok_and(|text| text.chars().any(|ch| u32::from(ch) > 0xFFFF)))
        .expect("a paragraph with an emoji");
    let text = document.paragraph_text(paragraph).unwrap().to_owned();
    let (lines, drawn) = document.visible_body_line_end(0, at(paragraph, 0)).expect("a visible line");
    assert_eq!(lines, 0..text.len(), "{text:?}");
    let end = document.caret_rect(at(paragraph, text.len())).unwrap();
    let before_last = document.caret_rect(at(paragraph, text.len() - "뒤".len())).unwrap();
    if let Some(drawn) = drawn {
        assert!((drawn.x - end.x).abs() < 0.5, "drawn {drawn:?} end {end:?} before_last {before_last:?}");
    }
}

/// An emoji takes 0.763 of a Hangul syllable's width, as Hangul 2024 lays it out (12-22: 76 emoji
/// a line where 58 syllables fit), not half of it.
#[test]
fn an_emoji_is_as_wide_as_hangul_makes_it() {
    let mut document = new_document(NewDocument::default()).unwrap();
    type_text(&mut document, "가🙂가");
    let x = |byte| document.caret_rect(at(FIRST, byte)).unwrap().x;
    let syllable = x("가".len()) - x(0);
    let emoji = x("가🙂".len()) - x("가".len());
    assert!((emoji / syllable - 0.763).abs() < 0.03, "가 {syllable}, 🙂 {emoji}");
}

#[test]
#[ignore = "prints the engine's advance of each probe letter, as a share of 가"]
fn print_script_advances() {
    let probes = ['A', 'α', 'Α', 'ж', 'Ж', 'À', 'é', 'ž', 'ẞ', 'ა', 'Ⅰ', '→'];
    let mut line = String::from("가가");
    for ch in probes { line.push(ch); line.push('가'); }
    let mut document = new_document(NewDocument::default()).unwrap();
    type_text(&mut document, &line);
    let x = |byte| document.caret_rect(at(FIRST, byte)).unwrap().x;
    let syllable = x("가가".len()) - x("가".len());
    let mut report = Vec::new();
    let mut byte = "가가".len();
    for ch in probes {
        let width = x(byte + ch.len_utf8()) - x(byte);
        report.push(format!("{ch} U+{:04X} {:.3}", u32::from(ch), width / syllable));
        byte += ch.len_utf8() + "가".len();
    }
    panic!("{}", report.join(" | "));
}
