use jueony_editor_native::{
    open, BodyUnderline, DocumentError, DocumentFormat, Paragraph, ParagraphAlignment,
    ParagraphNumbering, ReplaceText, TextPosition, TextRange,
};

#[test]
fn stored_numbering_is_one_edit_and_preserves_existing_formatting() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let body = Paragraph { section: 0, index: 0 };
    let text = "한🙂글";
    let source = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: text,
    }).unwrap();
    let source = editor.set_paragraph_alignment(source, body, ParagraphAlignment::Center).unwrap();
    let geometry = editor.paragraph_geometry(source, body).unwrap();
    let style = editor.paragraph_style(source, body).unwrap();
    let numbering = Some(ParagraphNumbering { definition_id: 1, level: 0 });
    let formats = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    let before = formats.map(|format| editor.encode_document(source, format).unwrap());

    assert_eq!(editor.paragraph_numbering(source, body), Ok(None));
    assert_eq!(editor.set_paragraph_numbering(blank, body, numbering), Err(DocumentError::StaleVersion));
    let invalid = Some(ParagraphNumbering { definition_id: u16::MAX, level: 0 });
    assert_eq!(editor.set_paragraph_numbering(source, body, invalid), Err(DocumentError::InvalidRange));
    assert_eq!(formats.map(|format| editor.encode_document(source, format).unwrap()), before);
    let changed = editor.set_paragraph_numbering(source, body, numbering).unwrap();
    assert_ne!(changed, source);
    assert_eq!(editor.paragraph_numbering(source, body), Err(DocumentError::StaleVersion));
    assert_eq!(editor.set_paragraph_numbering(changed, body, numbering), Ok(changed));

    for format in formats {
        let bytes = editor.encode_document(changed, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.paragraph_numbering(reopened, body), Ok(numbering));
        assert_eq!(editor.paragraph_alignment(reopened, body), Ok(ParagraphAlignment::Center));
        assert_eq!(editor.paragraph_geometry(reopened, body), Ok(geometry));
        assert_eq!(editor.paragraph_style(reopened, body), Ok(style));
        assert_eq!(editor.body_underline_at(reopened, TextPosition { paragraph: body, byte: 3 }), Ok(BodyUnderline::Off));
    }

    let undone = editor.undo(changed).unwrap();
    assert_eq!(editor.paragraph_numbering(undone, body), Ok(None));
    assert_eq!(formats.map(|format| editor.encode_document(undone, format).unwrap()), before);
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.paragraph_numbering(redone, body), Ok(numbering));
    let cleared = editor.set_paragraph_numbering(redone, body, None).unwrap();
    assert_eq!(editor.paragraph_numbering(cleared, body), Ok(None));

    let mixed = editor.set_body_underline(cleared, TextRange { paragraph: body, bytes: 3..7 }, true).unwrap();
    // Text of mixed looks is numbered too and keeps them (12-20).
    let before_numbering = formats.map(|format| editor.encode_document(mixed, format).unwrap());
    let numbered = editor.set_paragraph_numbering(mixed, body, numbering).unwrap();
    assert_eq!(editor.paragraph_numbering(numbered, body), Ok(numbering));
    for (byte, underline) in [(0, BodyUnderline::Off), (3, BodyUnderline::Single)] {
        assert_eq!(editor.body_underline_at(numbered, TextPosition { paragraph: body, byte }), Ok(underline));
    }
    let mixed = editor.undo(numbered).unwrap();
    assert_eq!(formats.map(|format| editor.encode_document(mixed, format).unwrap()), before_numbering);
    let undo_underline = editor.undo(mixed).unwrap();
    assert_eq!(editor.body_underline_at(undo_underline, TextPosition { paragraph: body, byte: 3 }), Ok(BodyUnderline::Off));
}
