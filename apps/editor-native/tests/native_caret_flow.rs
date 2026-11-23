use jueony_editor_native::{DocumentError, Paragraph, ReplaceText, TextPosition, TextRange, open};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const START: TextPosition = TextPosition { paragraph: BODY, byte: 0 };

#[test]
fn caret_geometry_uses_the_current_document_and_utf8_position() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let empty = editor.caret_rect(blank, START).unwrap();
    assert_eq!(empty.page_index, 0);
    assert!(empty.height > 0.0);

    let current = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: "한😀글",
    }).unwrap();
    assert_eq!(editor.caret_rect(blank, START), Err(DocumentError::StaleVersion));
    let between = TextPosition { byte: "한".len(), ..START };
    let after_emoji = TextPosition { byte: "한😀".len(), ..START };
    let left = editor.caret_rect(current, between).unwrap();
    let right = editor.caret_rect(current, after_emoji).unwrap();
    assert_eq!(left.page_index, right.page_index);
    assert!(right.x > left.x);
    let y = right.y + right.height / 2.0;
    assert_eq!(editor.hit_test_body(current, right.page_index, right.x, y).unwrap(), Some(after_emoji));
    assert_eq!(editor.hit_test_body(blank, right.page_index, right.x, y), Err(DocumentError::StaleVersion));
    assert_eq!(editor.hit_test_body(current, right.page_index, f64::NAN, y), Err(DocumentError::InvalidPoint));
    assert_eq!(editor.hit_test_body(current, 10, right.x, y), Err(DocumentError::InvalidPageRange));
    assert_eq!(editor.caret_rect(current, TextPosition { byte: between.byte + 1, ..START }),
        Err(DocumentError::InvalidRange));

    let split = editor.split_paragraph(current, after_emoji).unwrap();
    assert!(editor.caret_rect(split.version, split.caret).unwrap().y > right.y);
}
