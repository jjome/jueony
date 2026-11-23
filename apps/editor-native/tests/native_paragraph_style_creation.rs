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
