use jueony_editor_native::{
    BodyCharacterFormat, BodyUnderline, CharacterFormat, DocumentError, DocumentFormat, FontSlant, FontWeight,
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

#[test]
fn body_underline_marks_only_the_selected_unicode_range_and_round_trips() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let source = editor.replace_text(ReplaceText {
        version: blank,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: "한😀글",
    }).unwrap();
    let emoji = TextPosition { paragraph: BODY, byte: 3 };
    let range = TextRange { paragraph: BODY, bytes: 3..7 };
    assert_eq!(editor.body_underline_at(source, emoji).unwrap(), BodyUnderline::Off);
    assert_eq!(editor.set_body_underline(blank, range.clone(), true), Err(DocumentError::StaleVersion));
    let styled = editor.set_body_underline(source, range.clone(), true).unwrap();
    assert_eq!(editor.set_body_underline(styled, range.clone(), true).unwrap(), styled);

    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(styled, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.body_underline_at(reopened, emoji).unwrap(), BodyUnderline::Single);
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        let marked = layout.pages[0].text.iter().filter(|run| run.underline == BodyUnderline::Single)
            .map(|run| run.text.as_str()).collect::<String>();
        assert_eq!(marked, "😀");
    }

    let cleared = editor.set_body_underline(styled, range, false).unwrap();
    assert_eq!(editor.body_underline_at(cleared, emoji).unwrap(), BodyUnderline::Off);
    let undone = editor.undo(cleared).unwrap();
    assert_eq!(editor.body_underline_at(undone, emoji).unwrap(), BodyUnderline::Single);
}
#[test]
fn paragraph_alignment_is_one_edit_and_round_trips_for_both_native_formats() {
    use jueony_editor_native::{DocumentError, Paragraph, ParagraphAlignment, TextPosition, open};

    let mut editor = open();
    let start = editor.create_document().unwrap();
    let paragraph = Paragraph { section: 0, index: 0 };
    let initial = editor.paragraph_alignment(start, paragraph).unwrap();
    let alignment = if initial == ParagraphAlignment::Center { ParagraphAlignment::Right } else { ParagraphAlignment::Center };
    let aligned = editor.set_paragraph_alignment(start, paragraph, alignment).unwrap();
    assert_eq!(aligned.revision, start.revision + 1);
    assert_eq!(editor.paragraph_alignment(start, paragraph), Err(DocumentError::StaleVersion));
    assert_eq!(editor.set_paragraph_alignment(aligned, paragraph, alignment).unwrap(), aligned);
    let undone = editor.undo(aligned).unwrap();
    assert_eq!(editor.paragraph_alignment(undone, paragraph).unwrap(), initial);
    let redone = editor.redo(undone).unwrap();
    let caret = TextPosition { paragraph, byte: 0 };
    assert!(editor.caret_rect(redone, caret).unwrap().x > 0.0);
    for format in [jueony_editor_native::DocumentFormat::Hwp, jueony_editor_native::DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.paragraph_alignment(reopened, paragraph).unwrap(), alignment);
    }
}
