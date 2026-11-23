use jueony_editor_native::{
    open, BodyUnderline, DocumentError, DocumentFormat, Paragraph, ParagraphGeometry, ReplaceText,
    TextPosition, TextRange,
};

#[test]
fn paragraph_style_is_a_single_versioned_edit() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let source = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: "본문",
    }).unwrap();
    let before = editor.paragraph_style(source, paragraph).unwrap();
    // Style 1 is 본문 in the built-in blank template.
    let target = 1;
    assert_ne!(before, target);
    assert_eq!(editor.set_paragraph_style(blank, paragraph, target), Err(DocumentError::StaleVersion));
    assert_eq!(editor.set_paragraph_style(source, paragraph, u8::MAX), Err(DocumentError::InvalidRange));
    assert_eq!(editor.paragraph_style(source, paragraph), Ok(before));
    let styled = editor.set_paragraph_style(source, paragraph, target).unwrap();
    assert_ne!(styled, source);
    assert_eq!(editor.set_paragraph_style(styled, paragraph, target), Ok(styled));
    assert_eq!(editor.paragraph_style(styled, paragraph), Ok(target));
    let undone = editor.undo(styled).unwrap();
    assert_eq!(editor.paragraph_style(undone, paragraph), Ok(before));
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.paragraph_style(redone, paragraph), Ok(target));
}

#[test]
fn geometry_is_versioned_and_preserves_mixed_character_formatting() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let body = Paragraph { section: 0, index: 0 };
    let range = TextRange { paragraph: body, bytes: 3..7 };
    let text = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: body, bytes: 0..0 },
        replacement: "한😀글",
    }).unwrap();
    let source = editor.set_body_underline(text, range, true).unwrap();
    let before = editor.paragraph_geometry(source, body).unwrap();
    let geometry = ParagraphGeometry {
        margin_left: 2400,
        margin_right: 1200,
        indent: -600,
        spacing_before: 400,
        spacing_after: 800,
    };

    assert_eq!(editor.set_paragraph_geometry(blank, body, geometry), Err(DocumentError::StaleVersion));
    let edited = editor.set_paragraph_geometry(source, body, geometry).unwrap();
    assert_ne!(edited, source);
    assert_eq!(editor.paragraph_geometry(source, body), Err(DocumentError::StaleVersion));
    assert_eq!(editor.set_paragraph_geometry(edited, body, geometry).unwrap(), edited);

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let encoded = editor.encode_document(edited, format).unwrap();
        let reopened = editor.open_document(&encoded).unwrap();
        assert_eq!(editor.paragraph_geometry(reopened, body).unwrap(), geometry);
        for (byte, underline) in [(0, BodyUnderline::Off), (3, BodyUnderline::Single), (7, BodyUnderline::Off)] {
            assert_eq!(editor.body_underline_at(reopened, TextPosition { paragraph: body, byte }).unwrap(), underline);
        }
    }

    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.paragraph_geometry(undone, body).unwrap(), before);
    assert_eq!(editor.body_underline_at(undone, TextPosition { paragraph: body, byte: 3 }).unwrap(), BodyUnderline::Single);
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.paragraph_geometry(redone, body).unwrap(), geometry);
}
