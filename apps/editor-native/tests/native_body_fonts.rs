use jueony_editor_native::{
    open, BodyUnderline, DocumentError, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange,
};

#[test]
fn body_font_ids_preserve_mixed_formatting_and_the_utf8_range() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let text = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: "가😀Z끝",
    }).unwrap();
    let source = editor.set_body_underline(text, TextRange { paragraph, bytes: 3..7 }, true).unwrap();
    let at = |byte| TextPosition { paragraph, byte };
    let range = TextRange { paragraph, bytes: 3..8 };
    let original = editor.body_font_ids_at(source, at(3)).unwrap();
    let mut fonts = original;
    fonts[0] = if original[0] == 0 { 1 } else { 0 };
    fonts[1] = if original[1] == 0 { 1 } else { 0 };
    let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    let before = formats.map(|format| editor.encode_document(source, format).unwrap());

    assert_eq!(editor.set_body_font_ids(text, range.clone(), fonts), Err(DocumentError::StaleVersion));
    assert_eq!(editor.body_font_ids_at(source, at(4)), Err(DocumentError::InvalidRange));
    for (start, end) in [(4, 8), (3, 6), (8, 3), (3, 12)] {
        let invalid = TextRange { paragraph, bytes: start..end };
        assert_eq!(editor.set_body_font_ids(source, invalid, fonts), Err(DocumentError::InvalidRange));
    }
    let missing = TextRange { paragraph: Paragraph { index: 1, ..paragraph }, bytes: 3..8 };
    assert_eq!(editor.set_body_font_ids(source, missing, fonts), Err(DocumentError::InvalidRange));
    let mut unknown = fonts;
    unknown[0] = u16::MAX;
    assert_eq!(editor.set_body_font_ids(source, range.clone(), unknown), Err(DocumentError::InvalidRange));
    assert!(formats.map(|format| editor.encode_document(source, format).unwrap()) == before);

    let changed = editor.set_body_font_ids(source, range.clone(), fonts).unwrap();
    assert_ne!(changed, source);
    assert_eq!(editor.set_body_font_ids(changed, range.clone(), fonts), Ok(changed));
    assert_eq!(editor.set_body_font_ids(changed, TextRange { paragraph, bytes: 3..3 }, original), Ok(changed));

    let after = formats.map(|format| editor.encode_document(changed, format).unwrap());
    for format in formats {
        let reopened = editor.open_document(&editor.encode_document(changed, format).unwrap()).unwrap();
        let reopened_text = editor.paragraph(reopened, paragraph).unwrap();
        assert_eq!(reopened_text, "가😀Z끝");
        assert_eq!(&reopened_text[range.bytes.clone()], "😀Z");
        for (byte, expected) in [(0, original), (3, fonts), (7, fonts), (8, original)] {
            assert_eq!(editor.body_font_ids_at(reopened, at(byte)), Ok(expected));
        }
        assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(BodyUnderline::Single));
        assert_eq!(editor.body_underline_at(reopened, at(7)), Ok(BodyUnderline::Off));
        let reverted = editor.set_body_font_ids(reopened, range.clone(), original).unwrap();
        assert_eq!(editor.body_font_ids_at(reverted, at(3)), Ok(original));
        assert_eq!(editor.body_underline_at(reverted, at(3)), Ok(BodyUnderline::Single));
    }
    let undone = editor.undo(changed).unwrap();
    assert_eq!(editor.body_font_ids_at(undone, at(3)), Ok(original));
    assert_eq!(editor.body_font_ids_at(undone, at(7)), Ok(original));
    assert_eq!(editor.body_underline_at(undone, at(3)), Ok(BodyUnderline::Single));
    assert!(formats.map(|format| editor.encode_document(undone, format).unwrap()) == before);
    assert_eq!(
        editor.set_body_font_ids(undone, TextRange { paragraph, bytes: 3..6 }, fonts),
        Err(DocumentError::InvalidRange)
    );
    let redone = editor.redo(undone).unwrap();
    assert!(formats.map(|format| editor.encode_document(redone, format).unwrap()) == after);
    assert_eq!(editor.body_font_ids_at(redone, at(3)), Ok(fonts));
    assert_eq!(editor.body_font_ids_at(redone, at(8)), Ok(original));
}
