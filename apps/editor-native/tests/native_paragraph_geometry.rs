use jueony_editor_native::{
    open, BodyUnderline, DocumentError, DocumentFormat, Paragraph, ParagraphGeometry, ReplaceText,
    TextPosition, TextRange,
};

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

#[test]
fn a030_body_paragraph_formats_save_reopen_undo_and_refuse_stale_or_invalid_input() {
    use jueony_editor_native::{DocumentVersion, Jueony, ParagraphAlignment};

    type Formats = (ParagraphAlignment, i32, ParagraphGeometry);
    fn formats(editor: &Jueony, version: DocumentVersion, paragraph: Paragraph) -> Formats {
        (
            editor.paragraph_alignment(version, paragraph).unwrap(),
            editor.body_percent_line_spacing(version, paragraph).unwrap(),
            editor.paragraph_geometry(version, paragraph).unwrap(),
        )
    }

    let mut editor = open();
    let body = Paragraph { section: 0, index: 0 };
    let missing = Paragraph { section: 0, index: 1 };
    let blank = editor.create_document().unwrap();
    let text = "한😀글";
    // Percentage line spacing is supported in a one-paragraph, one-page body.
    let seed = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: text,
    }).unwrap();
    let geometry = ParagraphGeometry {
        margin_left: 2400, margin_right: 1200, indent: -600, spacing_before: 400, spacing_after: 800,
    };

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
        let initial = formats(&editor, source, body);
        let alignment = if initial.0 == ParagraphAlignment::Center { ParagraphAlignment::Right } else { ParagraphAlignment::Center };
        let spacing = if initial.1 == 200 { 180 } else { 200 };
        assert_ne!(initial.2, geometry);

        // Each edit is one history entry. A stale version or invalid input changes nothing.
        let aligned = editor.set_paragraph_alignment(source, body, alignment).unwrap();
        assert_eq!(editor.set_paragraph_alignment(source, body, alignment), Err(DocumentError::StaleVersion));
        assert!(editor.set_paragraph_alignment(aligned, missing, alignment).is_err());
        for invalid in [99, 301] {
            assert_eq!(editor.set_body_percent_line_spacing(aligned, body, invalid), Err(DocumentError::InvalidRange));
        }
        let spaced = editor.set_body_percent_line_spacing(aligned, body, spacing).unwrap();
        assert_eq!(editor.set_body_percent_line_spacing(aligned, body, spacing), Err(DocumentError::StaleVersion));
        assert!(editor.set_paragraph_geometry(spaced, missing, geometry).is_err());
        let applied = editor.set_paragraph_geometry(spaced, body, geometry).unwrap();
        assert_eq!(editor.set_paragraph_geometry(spaced, body, geometry), Err(DocumentError::StaleVersion));
        assert_eq!(editor.set_paragraph_geometry(applied, body, geometry), Ok(applied));

        let expected = (alignment, spacing, geometry);
        assert_eq!(formats(&editor, applied, body), expected, "{format:?}");
        let reopened = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph(reopened, body), Ok(text));
        assert_eq!(formats(&editor, reopened, body), expected, "{format:?} reopened");

        // The three edits undo one at a time, back to the opened file.
        let geometry_undone = editor.undo(applied).unwrap();
        assert_eq!(formats(&editor, geometry_undone, body), (alignment, spacing, initial.2));
        let spacing_undone = editor.undo(geometry_undone).unwrap();
        assert_eq!(formats(&editor, spacing_undone, body), (alignment, initial.1, initial.2));
        let undone = editor.undo(spacing_undone).unwrap();
        assert_eq!(formats(&editor, undone, body), initial, "{format:?} undone");
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let restored = editor.open_document(&editor.encode_document(undone, format).unwrap()).unwrap();
        assert_eq!(formats(&editor, restored, body), initial, "{format:?} undone and reopened");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(formats(&editor, redone, body).0, alignment);
    }
}
