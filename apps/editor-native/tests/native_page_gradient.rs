use jueony_editor_native::{BackgroundParity, DocumentError, DocumentFormat, PageGradient, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};

#[test]
fn two_color_page_background_round_trips_in_each_format() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째셋째",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "첫째둘째".len() }).unwrap();
    fixture.insert_page_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();
    let common = PageGradient { start: [11, 45, 177], end: [240, 214, 81], angle: 90 };
    let odd = PageGradient { start: [195, 57, 108], end: [48, 217, 150], angle: 0 };
    let base_color = Some([230, 232, 237]);
    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let source = editor.set_section_solid_background(source, 0, base_color).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let normal = editor.open_document(&before).unwrap();
        let original = editor.page_layout(normal, 0..3).unwrap();
        let policy = editor.section_page_border_policy(normal, 0).unwrap();
        for invalid in [PageGradient { angle: 361, ..common }, PageGradient { end: common.start, ..common }] {
            assert_eq!(editor.set_section_page_gradient(normal, 0, None, invalid), Err(DocumentError::InvalidPageGeometry));
        }
        assert_eq!(editor.encode_document(normal, format).unwrap(), before);
        let applied = editor.set_section_page_gradient(normal, 0, None, common).unwrap();
        assert_eq!(editor.set_section_page_gradient(applied, 0, None, common), Ok(applied));
        assert_eq!(editor.set_section_page_gradient(normal, 0, None, common), Err(DocumentError::StaleVersion));
        let modified = editor.set_section_page_gradient(applied, 0, Some(BackgroundParity::Odd), odd).unwrap();
        let saved = editor.encode_document(modified, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.section_page_gradient(reopened, 0, None), Ok(Some(common)));
        assert_eq!(editor.section_page_gradient(reopened, 0, Some(BackgroundParity::Odd)), Ok(Some(odd)));
        assert_eq!(editor.section_page_gradient(reopened, 0, Some(BackgroundParity::Even)), Ok(Some(common)));
        assert_eq!(editor.section_page_gradient(reopened, 1, None), Ok(None));
        assert_eq!(editor.set_section_solid_background(reopened, 0, base_color), Err(DocumentError::Unsupported));
        assert!(jueony_editor_native::macro_replay::SectionBackgroundProposal::preview(
            &editor, reopened, 0, base_color,
        ).is_err());
        let pages = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(pages.pages[2], original.pages[2]);
        for (index, expected) in [odd, common].into_iter().enumerate() {
            let page = &pages.pages[index];
            assert_eq!(page.text, original.pages[index].text);
            assert!(page.solid_background.is_none());
            let paint = page.gradient_background.as_ref().unwrap();
            assert_eq!(paint.stops.first().unwrap(), &(0.0, expected.start));
            assert_eq!(paint.stops.last().unwrap(), &(1.0, expected.end));
            if expected.angle == 0 {
                assert!(paint.end.1 < paint.start.1);
            } else {
                assert!(paint.end.0 > paint.start.0);
            }
        }
        let changed = editor.replace_section_page_gradient(reopened, 0, Some(BackgroundParity::Odd), base_color).unwrap();
        assert_eq!(changed.revision, reopened.revision + 1);
        assert_eq!(editor.replace_section_page_gradient(reopened, 0, None, None), Err(DocumentError::StaleVersion));
        assert_eq!(editor.section_parity_background(changed, 0, BackgroundParity::Odd), Ok(base_color));
        assert_eq!(editor.section_page_gradient(changed, 0, Some(BackgroundParity::Even)), Ok(Some(common)));
        let cleared = editor.replace_section_page_gradient(changed, 0, None, None).unwrap();
        assert_eq!(editor.replace_section_page_gradient(cleared, 0, None, None), Ok(cleared));
        let cleared_bytes = editor.encode_document(cleared, format).unwrap();
        let restored_file = editor.open_document(&cleared_bytes).unwrap();
        let restored_pages = editor.page_layout(restored_file, 0..3).unwrap();
        assert!(restored_pages.pages.iter().all(|page| page.gradient_background.is_none()));
        assert_eq!(restored_pages.pages[0].solid_background.unwrap().1, base_color.unwrap());
        assert_eq!(restored_pages.pages[1].solid_background.unwrap().1, [255, 255, 255]);
        assert_eq!(restored_pages.pages[2], original.pages[2]);
        assert_eq!(editor.section_page_border_policy(restored_file, 0), Ok(policy));
        let restored = editor.undo(cleared).unwrap();
        let restored = editor.undo(restored).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), saved);
        let undone = editor.undo(modified).unwrap();
        assert_eq!(editor.section_page_gradient(undone, 0, Some(BackgroundParity::Odd)), Ok(Some(common)));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
        let undone = editor.undo(redone).unwrap();
        let original_version = editor.undo(undone).unwrap();
        assert_eq!(editor.encode_document(original_version, format).unwrap(), before);
        assert_eq!(editor.section_page_border_policy(original_version, 0), Ok(policy));
    }
}

/// G054: a two-color page background with an odd-page override, saved to disk, reads back from
/// the file with the same paint, keeps it through a later paste of text into the section and of
/// a PNG asset into the next one, and a solid revert of one parity survives the next reopen
/// while the other parity keeps its gradient and the PNG is still drawn.
#[cfg(windows)]
#[test]
fn g054_two_color_background_survives_file_reopen_a_paste_and_a_solid_revert_in_both_formats() {
    use jueony_editor_native::{PageLength, Paragraph, TextPosition as At};

    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "첫째둘째셋째",
    }).unwrap();
    fixture.insert_section_break(TextPosition { paragraph, byte: "첫째둘째".len() }).unwrap();
    fixture.insert_page_break(TextPosition { paragraph, byte: "첫째".len() }).unwrap();
    let common = PageGradient { start: [11, 45, 177], end: [240, 214, 81], angle: 90 };
    let odd = PageGradient { start: [195, 57, 108], end: [48, 217, 150], angle: 0 };
    let base_color = Some([230, 232, 237]);
    let at = At { paragraph: Paragraph { section: 0, index: 1 }, byte: 0 };
    let asset_at = At { paragraph: Paragraph { section: 1, index: 0 }, byte: "셋째".len() };
    let png = pasted_png();
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let input = scratch.path().join(format!("g054-input.{extension}"));
        let input_bytes = fixture.encode(wire).unwrap();
        std::fs::write(&input, &input_bytes).unwrap();
        let source = editor.open_file(input.clone()).unwrap();
        let source = editor.set_section_solid_background(source, 0, base_color).unwrap();
        let original = editor.page_layout(source, 0..3).unwrap();
        let common_applied = editor.set_section_page_gradient(source, 0, None, common).unwrap();
        let applied = editor.set_section_page_gradient(common_applied, 0, Some(BackgroundParity::Odd), odd).unwrap();

        let output = scratch.path().join(format!("g054-gradient.{extension}"));
        editor.save_new_file(applied, output.clone()).unwrap();
        let saved = std::fs::read(&output).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.encode_document(reopened, format).unwrap(), saved, "{format:?}: reopen keeps the bytes");
        let pages = editor.page_layout(reopened, 0..3).unwrap();
        let check = |editor: &jueony_editor_native::Jueony, version, label: &str, neighbor_untouched: bool| {
            assert_eq!(editor.section_page_gradient(version, 0, None), Ok(Some(common)), "{format:?} {label}");
            assert_eq!(editor.section_page_gradient(version, 0, Some(BackgroundParity::Odd)), Ok(Some(odd)), "{format:?} {label}");
            assert_eq!(editor.section_page_gradient(version, 0, Some(BackgroundParity::Even)), Ok(Some(common)), "{format:?} {label}");
            let layout = editor.page_layout(version, 0..3).unwrap();
            if neighbor_untouched {
                assert_eq!(editor.section_page_gradient(version, 1, None), Ok(None), "{format:?} {label}");
                assert_eq!(layout.pages[2], original.pages[2], "{format:?} {label}: the next section is untouched");
            }
            for (index, expected) in [odd, common].into_iter().enumerate() {
                let page = &layout.pages[index];
                assert!(page.solid_background.is_none(), "{format:?} {label} page {index}");
                let paint = page.gradient_background.as_ref().unwrap();
                assert_eq!(paint.stops.first().unwrap(), &(0.0, expected.start), "{format:?} {label} page {index}");
                assert_eq!(paint.stops.last().unwrap(), &(1.0, expected.end), "{format:?} {label} page {index}");
            }
        };
        check(&editor, reopened, "reopened", true);

        let pasted = editor.paste_body(reopened, at, at, "붙임").unwrap().version;
        let pasted = editor.insert_inline_png(pasted, asset_at, PageLength(1800), PageLength(1200), &png).unwrap();
        let output = scratch.path().join(format!("g054-pasted.{extension}"));
        editor.save_new_file(pasted, output.clone()).unwrap();
        let again = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(again, at.paragraph), Ok("붙임둘째"), "{format:?}");
        check(&editor, again, "after paste", false);
        assert_pasted_png(&editor, again, 2, &png, &format!("{format:?} after paste"));
        let painted = editor.page_layout(again, 0..3).unwrap();
        for index in 0..2 {
            assert_eq!(painted.pages[index].gradient_background, pages.pages[index].gradient_background, "{format:?} page {index}");
        }

        let reverted = editor.replace_section_page_gradient(again, 0, Some(BackgroundParity::Odd), base_color).unwrap();
        assert_eq!(reverted.revision, again.revision + 1);
        let output = scratch.path().join(format!("g054-reverted.{extension}"));
        editor.save_new_file(reverted, output.clone()).unwrap();
        let last = editor.open_file(output).unwrap();
        assert_eq!(editor.section_parity_background(last, 0, BackgroundParity::Odd), Ok(base_color), "{format:?}");
        assert_eq!(editor.section_page_gradient(last, 0, Some(BackgroundParity::Even)), Ok(Some(common)), "{format:?}");
        let layout = editor.page_layout(last, 0..3).unwrap();
        assert!(layout.pages[0].gradient_background.is_none(), "{format:?}: the odd page is solid again");
        assert_eq!(layout.pages[0].solid_background.as_ref().map(|(_, color)| *color), base_color, "{format:?}");
        assert_eq!(layout.pages[1].gradient_background, pages.pages[1].gradient_background, "{format:?}");
        assert_pasted_png(&editor, last, 2, &png, &format!("{format:?} after revert"));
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
    use jueony_editor_native::PageLength;
    let layout = editor.page_layout(version, page..page + 1).unwrap();
    let picture = layout.pages[0].pictures.iter().find(|picture| picture.png == png)
        .unwrap_or_else(|| panic!("{label}: page {page} draws the pasted PNG"));
    let owner = picture.owner.unwrap_or_else(|| panic!("{label}: the pasted PNG has a body owner"));
    assert_eq!(editor.inline_png_size(version, owner), Ok((PageLength(1800), PageLength(1200))), "{label}");
}
