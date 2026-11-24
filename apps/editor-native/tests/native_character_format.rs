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
fn declared_character_style_applies_to_reverse_body_selection_and_round_trips() {
    use jueony_editor_native::CharacterStyleSelection;

    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let blank = editor.create_document().unwrap();
    let at = |byte| TextPosition { paragraph: BODY, byte };
    let neighbor = Paragraph { index: 1, ..BODY };
    let text = editor.paste_body(blank, at(0), at(0), "한😀글\n이웃").unwrap().version;
    let (text, source_style) = editor.create_paragraph_style(text, 0, "N012 원형").unwrap();
    let (text, next_style) = editor.create_paragraph_style(text, 0, "N012 다음").unwrap();
    let text = editor.set_next_paragraph_style(text, source_style, next_style).unwrap();
    let text = editor.set_paragraph_style(text, BODY, source_style).unwrap();
    let text = editor.set_paragraph_style(text, neighbor, next_style).unwrap();
    let range = TextRange { paragraph: BODY, bytes: 0.."한😀글".len() };
    let marked = editor.set_body_underline(text, range, true).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let original = editor.encode_document(marked, format).unwrap();
        let input = scratch.path().join(format!("body-source.{extension}"));
        std::fs::write(&input, &original).unwrap();
        let source = editor.open_file(input.clone()).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let style = editor.paragraph_style(source, BODY).unwrap();
        let declared = editor.character_style_declarations(source).unwrap();
        let paragraph_styles = editor.paragraph_style_declarations(source).unwrap();
        let next_geometry = editor.paragraph_geometry(source, neighbor).unwrap();
        let id = declared.first().unwrap().0;
        let select = |anchor, caret| CharacterStyleSelection::Body { anchor: at(anchor), caret: at(caret) };
        assert_eq!(editor.apply_character_style(source, select(7, 4), id), Err(DocumentError::InvalidRange));
        assert_eq!(editor.apply_character_style(source, select(3, 3), id), Err(DocumentError::InvalidRange));
        assert_eq!(editor.apply_character_style(source, select(7, 3), u8::MAX), Err(DocumentError::InvalidRange));
        assert_eq!(editor.apply_character_style(source, select(7, 3), style), Err(DocumentError::InvalidRange));
        assert_eq!(editor.apply_character_style(source, CharacterStyleSelection::Body {
            anchor: at(3), caret: TextPosition { paragraph: neighbor, byte: 0 },
        }, id), Err(DocumentError::InvalidRange));
        assert!(editor.encode_document(source, format).unwrap() == before, "{format:?} rejected edit");
        let changed = editor.apply_character_style(source, select(7, 3), id).unwrap();
        assert_eq!(changed.revision, source.revision + 1);
        assert_eq!(editor.apply_character_style(source, select(7, 3), id), Err(DocumentError::StaleVersion));
        assert_eq!(editor.apply_character_style(changed, select(3, 7), id), Ok(changed));
        let check = |editor: &mut jueony_editor_native::Jueony, version, label, underline| {
            let path = scratch.path().join(format!("body-{label}.{extension}"));
            editor.save_new_file(version, path.clone()).unwrap();
            let reopened = editor.open_file(path).unwrap();
            assert_eq!(editor.paragraph(reopened, BODY), Ok("한😀글"));
            assert_eq!(editor.paragraph(reopened, neighbor), Ok("이웃"));
            assert_eq!(editor.paragraph_style(reopened, BODY), Ok(style));
            assert_eq!(editor.next_paragraph_style(reopened, style), Ok(Some(next_style)));
            assert_eq!(editor.paragraph_style(reopened, neighbor), Ok(next_style));
            assert_eq!(editor.paragraph_geometry(reopened, neighbor), Ok(next_geometry));
            assert_eq!(editor.character_style_declarations(reopened), Ok(declared.clone()));
            assert_eq!(editor.paragraph_style_declarations(reopened), Ok(paragraph_styles.clone()));
            assert_eq!(editor.body_underline_at(reopened, at(0)), Ok(BodyUnderline::Single));
            assert_eq!(editor.body_underline_at(reopened, at(3)), Ok(underline));
            assert_eq!(editor.body_underline_at(reopened, at(7)), Ok(BodyUnderline::Single));
        };
        check(&mut editor, changed, "applied", BodyUnderline::Off);
        let undone = editor.undo(changed).unwrap();
        check(&mut editor, undone, "undone", BodyUnderline::Single);
        let redone = editor.redo(undone).unwrap();
        check(&mut editor, redone, "redone", BodyUnderline::Off);
        assert!(std::fs::read(input).unwrap() == original, "{format:?} source changed");
    }
}

#[test]
fn declared_character_style_applies_to_one_verified_nested_cell_and_round_trips() {
    use jueony_editor_native::{CharacterStyleSelection, Jueony};

    const TEXT: &str = "중첩 셀 🧩";
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let fixture = editor.open_document(include_bytes!("fixtures/nr17-multipage-nested.hwpx")).unwrap();
    let rendered_fonts = |editor: &Jueony, version| {
        let pages = editor.page_layout(version, 0..0).unwrap().total_pages;
        let layout = editor.page_layout(version, 0..pages).unwrap();
        let characters: Vec<_> = layout.pages.iter().flat_map(|page| &page.text)
            .flat_map(|run| run.text.chars().map(|ch| (ch, run.font_family.as_str())))
            .collect();
        characters.windows(TEXT.chars().count())
            .find(|window| window.iter().map(|(ch, _)| *ch).eq(TEXT.chars()))
            .unwrap().iter().map(|(_, font)| (*font).to_owned()).collect::<Vec<_>>()
    };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let original = editor.encode_document(fixture, format).unwrap();
        let input = scratch.path().join(format!("cell-source.{extension}"));
        std::fs::write(&input, &original).unwrap();
        let source = editor.open_file(input.clone()).unwrap();
        let found = editor.find_nested_cell_text(source, TEXT).unwrap();
        assert_eq!(found.matches.len(), 1);
        let found = &found.matches[0];
        let address = found.address().clone();
        let declared = editor.character_style_declarations(source).unwrap();
        let id = declared.iter().find(|(_, name)| name == "쪽 번호").unwrap().0;
        let before = rendered_fonts(&editor, source);
        let start = found.bytes().start + "중첩 ".len();
        let end = found.bytes().end;
        let select = |address, anchor, caret| CharacterStyleSelection::NestedCell { address, anchor, caret };
        assert_eq!(editor.apply_character_style(source, select(address.clone(), end - 1, start), id),
            Err(DocumentError::InvalidRange));
        let mut container = address.clone();
        container.path.truncate(1);
        assert_eq!(editor.apply_character_style(source, select(container, end, start), id),
            Err(DocumentError::InvalidRange));
        let selection = select(address.clone(), end, start);
        let styled = editor.apply_character_style(source, selection.clone(), id).unwrap();
        assert_eq!(styled.revision, source.revision + 1);
        assert_eq!(editor.apply_character_style(styled, selection, id), Ok(styled));
        let reopen = |editor: &mut Jueony, version, label| {
            let path = scratch.path().join(format!("cell-{label}.{extension}"));
            editor.save_new_file(version, path.clone()).unwrap();
            let version = editor.open_file(path).unwrap();
            assert_eq!(editor.nested_cell_text(version, &address), Ok(TEXT));
            assert_eq!(editor.character_style_declarations(version), Ok(declared.clone()));
            rendered_fonts(editor, version)
        };
        let styled_fonts = reopen(&mut editor, styled, "applied");
        assert_eq!(styled_fonts[..3], before[..3]);
        assert_ne!(styled_fonts[3], before[3]);
        let undone = editor.undo(styled).unwrap();
        assert_eq!(reopen(&mut editor, undone, "undone"), before);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(reopen(&mut editor, redone, "redone"), styled_fonts);
        assert!(std::fs::read(input).unwrap() == original, "{format:?} source changed");
    }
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
