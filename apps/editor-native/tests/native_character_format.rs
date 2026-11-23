use jueony_editor_native::{
    BodyCharacterFormat, CharacterFormat, DocumentError, DocumentFormat, FontSlant, FontWeight,
    FormatBodyText, Paragraph, ReplaceText, TextPosition, TextRange, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

#[test]
fn body_weight_and_slant_survive_both_formats_and_undo() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let text = "한😀글";
    let end = TextPosition { paragraph: BODY, byte: text.len() };
    let default_format = BodyCharacterFormat { weight: FontWeight::Regular, slant: FontSlant::Upright };
    let applied_format = BodyCharacterFormat { weight: FontWeight::Bold, slant: FontSlant::Italic };
    let body = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: text,
    }).unwrap();
    let format = CharacterFormat { weight: Some(FontWeight::Bold), slant: Some(FontSlant::Italic) };
    assert_eq!(editor.set_body_character_format(FormatBodyText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..text.len() },
        format,
    }), Err(DocumentError::StaleVersion));
    let styled = editor.set_body_character_format(FormatBodyText {
        version: body,
        range: TextRange { paragraph: BODY, bytes: 0..text.len() },
        format,
    }).unwrap();
    assert_ne!(styled, body);
    assert_eq!(editor.body_character_format_at(body, end), Err(DocumentError::StaleVersion));
    assert_eq!(editor.body_character_format_at(styled, TextPosition { byte: 1, ..end }), Err(DocumentError::InvalidRange));
    let same = editor.set_body_character_format(FormatBodyText {
        version: styled,
        range: TextRange { paragraph: BODY, bytes: 0..text.len() },
        format,
    }).unwrap();
    assert_eq!(same, styled);

    for file_format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(styled, file_format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.body_character_format_at(reopened, end).unwrap(), applied_format);
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        let runs = &layout.pages[0].text;
        assert_eq!(runs.iter().map(|run| run.text.as_str()).collect::<String>(), text);
        assert!(runs.iter().all(|run| run.font_weight == FontWeight::Bold && run.font_slant == FontSlant::Italic));
    }

    let undone = editor.undo(styled).unwrap();
    assert_eq!(editor.body_character_format_at(undone, end).unwrap(), default_format);
    let layout = editor.page_layout(undone, 0..1).unwrap();
    assert!(layout.pages[0].text.iter().all(|run|
        run.font_weight == FontWeight::Regular && run.font_slant == FontSlant::Upright));
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.body_character_format_at(redone, end).unwrap(), applied_format);
}
