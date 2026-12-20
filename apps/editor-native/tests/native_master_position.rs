use jueony_editor_native::{DocumentError, DocumentFormat, FontWeight, PageLength, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, MasterPageText, NewDocument, TextPosition, TextRange};

#[test]
fn master_position_preserves_custom_style_neighbor_and_original_bytes() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞 구역뒤 구역",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "앞 구역".len() }).unwrap();
    let style = MasterPageText {
        text: "바탕쪽 서식".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
        font_size: 1400, color: [14, 75, 142], bold: true,
    };
    fixture.set_section_master_text(0, Some(&style)).unwrap();
    let moved = PageLength(2600);
    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let initial = editor.section_master_position(source, 0).unwrap();
        // The second section has no master page of its own, so it shows the first one's.
        let neighbor = body_texts(&editor, source, &style.text);
        assert_eq!(editor.set_section_master_position(source, 0, initial), Ok(source));
        assert_eq!(editor.set_section_master_position(source, 1, moved), Err(DocumentError::Unsupported));
        assert_eq!(editor.set_section_master_position(source, 0, PageLength(u32::MAX)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.encode_document(source, format).unwrap(), before);

        let changed = editor.set_section_master_position(source, 0, moved).unwrap();
        assert_eq!(editor.set_section_master_position(source, 0, moved), Err(DocumentError::StaleVersion));
        let saved = editor.encode_document(changed, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        let wrap = rhwp_wrap::open_document(&saved).unwrap();
        let expected = MasterPageText {
            x: rhwp_wrap::PageLength(moved.0), ..style.clone()
        };
        assert_eq!(wrap.section_master_text(0), Ok(Some(expected)));
        assert_eq!(wrap.section_master_text(1), Ok(None));
        assert_eq!(body_texts(&editor, reopened, &style.text), neighbor);
        for page in &editor.page_layout(reopened, 0..2).unwrap().pages {
            let run = page.text.iter().find(|run| run.text == style.text).unwrap();
            assert_eq!(run.font_weight, FontWeight::Bold);
            assert!((run.bounds.x - f64::from(moved.0) / 75.0).abs() < 0.1);
        }
        let restored = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), before);
        let redone = editor.redo(restored).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
    }
}

/// What the second page draws besides the master page line `master`.
fn body_texts(
    editor: &jueony_editor_native::Jueony, version: jueony_editor_native::DocumentVersion, master: &str,
) -> Vec<jueony_editor_native::PageTextRun> {
    let mut runs = editor.page_layout(version, 1..2).unwrap().pages.remove(0).text;
    runs.retain(|run| run.text != master);
    assert!(!runs.is_empty());
    runs
}

/// G057: a manual edit of a basic master-page line's text and position, saved to disk, reads
/// back from the file with its size, color and weight intact, leaves the neighbouring section
/// alone, and survives a later paste of text into the section and of a PNG asset into the next
/// one, with the PNG drawn the same after reopening.
#[cfg(windows)]
#[test]
fn g057_master_text_and_position_survive_file_reopen_and_a_later_paste_in_both_formats() {
    use jueony_editor_native::{Paragraph, TextPosition as At};

    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞 구역뒤 구역",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "앞 구역".len() }).unwrap();
    let style = MasterPageText {
        text: "바탕쪽 서식".into(), x: rhwp_wrap::PageLength(1200), y: rhwp_wrap::PageLength(3000),
        font_size: 1400, color: [14, 75, 142], bold: true,
    };
    fixture.set_section_master_text(0, Some(&style)).unwrap();
    let moved = PageLength(2600);
    let expected = MasterPageText { text: "고친 바탕쪽".into(), x: rhwp_wrap::PageLength(moved.0), ..style.clone() };
    let at = At { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let asset_at = At { paragraph: Paragraph { section: 1, index: 0 }, byte: "뒤 구역".len() };
    let png = pasted_png();
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let input = scratch.path().join(format!("g057-input.{extension}"));
        let input_bytes = fixture.encode(wire).unwrap();
        std::fs::write(&input, &input_bytes).unwrap();
        let source = editor.open_file(input.clone()).unwrap();
        let neighbor = body_texts(&editor, source, &style.text);
        assert_eq!(editor.section_master_line(source, 0), Ok(Some(style.text.clone())), "{format:?}");
        let retexted = editor.set_section_master_line(source, 0, Some(expected.text.as_str())).unwrap();
        let edited = editor.set_section_master_position(retexted, 0, moved).unwrap();
        assert_eq!(edited.revision, source.revision + 2);

        let output = scratch.path().join(format!("g057-master.{extension}"));
        editor.save_new_file(edited, output.clone()).unwrap();
        let saved = std::fs::read(&output).unwrap();
        let reopened = editor.open_file(output).unwrap();
        let check = |editor: &jueony_editor_native::Jueony, version, bytes: &[u8], label: &str, neighbor_untouched: bool| {
            let wrap = rhwp_wrap::open_document(bytes).unwrap();
            assert_eq!(wrap.section_master_text(0), Ok(Some(expected.clone())), "{format:?} {label}");
            assert_eq!(editor.section_master_line(version, 0), Ok(Some(expected.text.clone())), "{format:?} {label}");
            assert_eq!(editor.section_master_position(version, 0), Ok(moved), "{format:?} {label}");
            if neighbor_untouched {
                assert_eq!(wrap.section_master_text(1), Ok(None), "{format:?} {label}");
                assert_eq!(body_texts(editor, version, &expected.text), neighbor, "{format:?} {label}");
            }
            let layout = editor.page_layout(version, 0..1).unwrap();
            let run = layout.pages[0].text.iter().find(|run| run.text == expected.text)
                .unwrap_or_else(|| panic!("{format:?} {label}: the master line is drawn"));
            assert_eq!(run.font_weight, FontWeight::Bold, "{format:?} {label}");
        };
        check(&editor, reopened, &saved, "reopened", true);

        let pasted = editor.paste_body(reopened, at, at, "붙임").unwrap().version;
        let pasted = editor.insert_inline_png(pasted, asset_at, PageLength(1800), PageLength(1200), &png).unwrap();
        let output = scratch.path().join(format!("g057-pasted.{extension}"));
        editor.save_new_file(pasted, output.clone()).unwrap();
        let resaved = std::fs::read(&output).unwrap();
        let again = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(again, at.paragraph), Ok("붙임앞 구역"), "{format:?}");
        check(&editor, again, &resaved, "after paste", false);
        assert_pasted_png(&editor, again, 1, &png, &format!("{format:?} after paste"));
        assert_eq!(std::fs::read(&input).unwrap(), input_bytes, "{format:?}: the input file is untouched");
    }
}

/// A 2×1 RGB PNG pasted into the body as an embedded asset.
#[cfg(windows)]
fn pasted_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
    writer.finish().unwrap();
    bytes
}

/// Asserts that `page` draws the pasted PNG with its bytes and its 1800×1200 size.
#[cfg(windows)]
fn assert_pasted_png(
    editor: &jueony_editor_native::Jueony, version: jueony_editor_native::DocumentVersion, page: u32, png: &[u8], label: &str,
) {
    let layout = editor.page_layout(version, page..page + 1).unwrap();
    let picture = layout.pages[0].pictures.iter().find(|picture| picture.png == png)
        .unwrap_or_else(|| panic!("{label}: page {page} draws the pasted PNG"));
    let owner = picture.owner.unwrap_or_else(|| panic!("{label}: the pasted PNG has a body owner"));
    assert_eq!(editor.inline_png_size(version, owner), Ok((PageLength(1800), PageLength(1200))), "{label}");
}
