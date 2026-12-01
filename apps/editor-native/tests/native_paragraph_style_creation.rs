use jueony_editor_native::{open, DocumentError, DocumentFormat, Paragraph, ReplaceText, TextRange};

#[test]
fn create_stored_paragraph_style_is_one_definition_only_edit() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let source = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
    }).unwrap();
    let current = editor.paragraph_style(source, paragraph).unwrap();
    let declarations = editor.paragraph_style_declarations(source).unwrap();
    let before = [DocumentFormat::Hwp, DocumentFormat::Hwpx].map(|format| editor.encode_document(source, format).unwrap());
    assert_eq!(editor.create_paragraph_style(blank, current, "업무 📝"), Err(DocumentError::StaleVersion));
    assert_eq!(editor.create_paragraph_style(source, u8::MAX, "업무 📝"), Err(DocumentError::InvalidRange));
    for invalid in ["", " 바깥 공백", "줄\n바꿈", "줄\u{2028}구분"] {
        assert_eq!(editor.create_paragraph_style(source, current, invalid), Err(DocumentError::InvalidRange));
    }
    assert_eq!(editor.create_paragraph_style(source, current, &declarations[0].1), Err(DocumentError::InvalidRange));

    let (created, id) = editor.create_paragraph_style(source, current, "업무 📝").unwrap();
    assert_eq!(created.revision, source.revision + 1);
    assert_eq!(editor.paragraph_style(created, paragraph), Ok(current));
    let mut expected = declarations.clone();
    expected.push((id, "업무 📝".to_owned()));
    assert_eq!(editor.paragraph_style_declarations(created), Ok(expected.clone()));
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let reopened = editor.open_document(&editor.encode_document(created, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style_declarations(reopened), Ok(expected.clone()));
        let applied = editor.set_paragraph_style(reopened, paragraph, id).unwrap();
        let reopened = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style(reopened, paragraph), Ok(id));
        assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞한📝끝"));
    }
    let undone = editor.undo(created).unwrap();
    assert_eq!(editor.paragraph_style_declarations(undone), Ok(declarations));
    assert!([DocumentFormat::Hwp, DocumentFormat::Hwpx].map(|format| editor.encode_document(undone, format).unwrap()) == before);
    assert_eq!(editor.create_paragraph_style(undone, current, " "), Err(DocumentError::InvalidRange));
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.paragraph_style_declarations(redone), Ok(expected));
    assert_eq!(editor.paragraph_style(redone, paragraph), Ok(current));
}

#[test]
fn a039_existing_paragraph_style_applies_with_reopen_undo_and_refusals_in_both_formats() {
    use jueony_editor_native::{BodyUnderline, ParagraphAlignment, TextPosition};

    let mut editor = open();
    let paragraph = Paragraph { section: 0, index: 0 };
    let missing = Paragraph { section: 0, index: 1 };
    let text = "앞한📝끝";
    let emoji = TextPosition { paragraph, byte: "앞한".len() };
    let first = TextPosition { paragraph, byte: 0 };
    let blank = editor.create_document().unwrap();
    let typed = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
    }).unwrap();
    // The emoji alone carries a direct underline, and the paragraph a direct alignment.
    let underline = TextRange { paragraph, bytes: emoji.byte..emoji.byte + "📝".len() };
    let underlined = editor.set_body_underline(typed, underline, true).unwrap();
    let seed = editor.set_paragraph_alignment(underlined, paragraph, ParagraphAlignment::Center).unwrap();

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = editor.open_document(&editor.encode_document(seed, format).unwrap()).unwrap();
        let current = editor.paragraph_style(source, paragraph).unwrap();
        let declarations = editor.paragraph_style_declarations(source).unwrap();
        let body_style = declarations.iter().find(|(_, name)| name == "본문").expect("stored 본문 style").0;
        assert_ne!(body_style, current);
        let character_style = editor.character_style_declarations(source).unwrap()[0].0;

        // Unknown IDs, character styles and missing paragraphs are refused without an edit.
        for invalid in [u8::MAX, character_style] {
            assert_eq!(editor.set_paragraph_style(source, paragraph, invalid), Err(DocumentError::InvalidRange));
        }
        assert!(editor.set_paragraph_style(source, missing, body_style).is_err());
        assert_eq!(editor.set_paragraph_style(source, paragraph, current), Ok(source));
        let applied = editor.set_paragraph_style(source, paragraph, body_style).unwrap();
        assert_eq!(applied.revision, source.revision + 1);
        assert_eq!(editor.set_paragraph_style(source, paragraph, body_style), Err(DocumentError::StaleVersion));
        assert_eq!(editor.set_paragraph_style(applied, paragraph, body_style), Ok(applied));

        // The whole paragraph takes the style; the direct underline stays on the emoji.
        let reopened = editor.open_document(&editor.encode_document(applied, format).unwrap()).unwrap();
        for version in [applied, reopened] {
            assert_eq!(editor.paragraph_style(version, paragraph), Ok(body_style), "{format:?}");
            assert_eq!(editor.paragraph(version, paragraph), Ok(text));
            assert_eq!(editor.body_underline_at(version, emoji), Ok(BodyUnderline::Single), "{format:?}");
            assert_eq!(editor.body_underline_at(version, first), Ok(BodyUnderline::Off), "{format:?}");
            assert_eq!(editor.paragraph_alignment(version, paragraph), Ok(ParagraphAlignment::Center), "{format:?}");
        }

        let undone = editor.undo(applied).unwrap();
        assert_eq!(editor.paragraph_style(undone, paragraph), Ok(current));
        assert_eq!(editor.body_underline_at(undone, emoji), Ok(BodyUnderline::Single));
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let restored = editor.open_document(&editor.encode_document(undone, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_style(restored, paragraph), Ok(current), "{format:?} undone and reopened");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.paragraph_style(redone, paragraph), Ok(body_style));
    }
}
