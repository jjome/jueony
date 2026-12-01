use jueony_editor_native::{BackgroundParity, DocumentError, DocumentFormat, PageBorderInclusion, PageBorderPages, SectionLineNumbers, open};

#[test]
fn page_border_policy_round_trips_without_changing_background_or_line_numbers() {
    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/section-default-tabs.hwpx")).unwrap();
    let odd_fill = Some([225, 195, 175]);
    let even_fill = Some([135, 188, 226]);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let source = editor.encode_document(fixture, format).unwrap();
        let loaded = editor.open_document(&source).unwrap();
        let colored = editor.set_section_solid_background(loaded, 0, even_fill).unwrap();
        let colored = editor.set_section_parity_background(colored, 0, BackgroundParity::Odd, odd_fill).unwrap();
        let line = SectionLineNumbers { enabled: true, start: 5, distance: 400, ..Default::default() };
        let prepared = if format == DocumentFormat::Hwpx {
            editor.set_section_line_numbers(colored, 0, line).unwrap()
        } else {
            colored
        };
        let before = editor.encode_document(prepared, format).unwrap();
        let started = editor.open_document(&before).unwrap();
        let geometry = editor.page_layout(started, 0..2).unwrap();
        let original = editor.section_page_border_policy(started, 0).unwrap();
        let neighbor = editor.section_page_border_policy(started, 1).unwrap();
        let mut policy = original;
        policy.pages = PageBorderPages::FirstOnly;
        policy.both = PageBorderInclusion { header: true, footer: true };
        policy.odd = PageBorderInclusion { header: true, footer: false };
        policy.even = PageBorderInclusion { header: false, footer: true };
        let applied = editor.set_section_page_border_policy(started, 0, policy).unwrap_or_else(|e| panic!("{format:?}: {e:?}"));
        assert_eq!(applied.revision, started.revision + 1);
        assert_eq!(editor.set_section_page_border_policy(applied, 0, policy), Ok(applied));
        assert_eq!(editor.set_section_page_border_policy(started, 0, policy), Err(DocumentError::StaleVersion));
        let saved = editor.encode_document(applied, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        assert_eq!(editor.section_page_border_policy(reopened, 0), Ok(policy));
        assert_eq!(editor.section_page_border_policy(reopened, 1), Ok(neighbor));
        assert_eq!(editor.page_layout(reopened, 0..2).unwrap(), geometry);
        assert_eq!(editor.section_parity_background(reopened, 0, BackgroundParity::Odd), Ok(odd_fill));
        assert_eq!(editor.section_parity_background(reopened, 0, BackgroundParity::Even), Ok(even_fill));
        if format == DocumentFormat::Hwpx {
            assert_eq!(editor.section_line_numbers(reopened, 0), Ok(line));
        }
        let alternate = editor.set_section_page_border_policy(reopened, 0,
            jueony_editor_native::SectionPageBorderPolicy { pages: PageBorderPages::ExceptFirst, ..policy }
        ).unwrap();
        let reopened = editor.open_document(&editor.encode_document(alternate, format).unwrap()).unwrap();
        assert_eq!(editor.section_page_border_policy(reopened, 0).unwrap().pages, PageBorderPages::ExceptFirst);
        let undone = editor.undo(applied).unwrap();
        assert_eq!(editor.section_page_border_policy(undone, 0), Ok(original));
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
    }
}

/// G053: a border scope and its inclusions, saved to disk, read back from the file unchanged,
/// leave the neighbour and the page geometry alone, and survive a later paste of text into the
/// section and of a PNG asset into the next one, with the PNG drawn the same after reopening.
#[cfg(windows)]
#[test]
fn g053_page_border_policy_survives_file_reopen_and_a_later_paste_in_both_formats() {
    use jueony_editor_native::{PageLength, Paragraph, TextPosition};

    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/section-default-tabs.hwpx")).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let asset_at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    let png = pasted_png();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let input = scratch.path().join(format!("g053-input.{extension}"));
        let input_bytes = editor.encode_document(fixture, format).unwrap();
        std::fs::write(&input, &input_bytes).unwrap();
        let started = editor.open_file(input.clone()).unwrap();
        let geometry = editor.page_layout(started, 0..2).unwrap();
        let neighbor = editor.section_page_border_policy(started, 1).unwrap();
        let mut policy = editor.section_page_border_policy(started, 0).unwrap();
        policy.pages = PageBorderPages::FirstOnly;
        policy.both = PageBorderInclusion { header: true, footer: true };
        policy.odd = PageBorderInclusion { header: true, footer: false };
        policy.even = PageBorderInclusion { header: false, footer: true };
        let applied = editor.set_section_page_border_policy(started, 0, policy)
            .unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
        assert_eq!(applied.revision, started.revision + 1);

        let output = scratch.path().join(format!("g053-policy.{extension}"));
        editor.save_new_file(applied, output.clone()).unwrap();
        let saved = std::fs::read(&output).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.encode_document(reopened, format).unwrap(), saved, "{format:?}: reopen keeps the bytes");
        assert_eq!(editor.section_page_border_policy(reopened, 0), Ok(policy), "{format:?}");
        assert_eq!(editor.section_page_border_policy(reopened, 1), Ok(neighbor), "{format:?}");
        assert_eq!(editor.page_layout(reopened, 0..2).unwrap(), geometry, "{format:?}");

        let pasted = editor.paste_body(reopened, at, at, "붙임").unwrap().version;
        let pasted = editor.insert_inline_png(pasted, asset_at, PageLength(1800), PageLength(1200), &png).unwrap();
        let output = scratch.path().join(format!("g053-pasted.{extension}"));
        editor.save_new_file(pasted, output.clone()).unwrap();
        let again = editor.open_file(output).unwrap();
        assert!(editor.paragraph(again, at.paragraph).unwrap().starts_with("붙임"), "{format:?}");
        assert_eq!(editor.section_page_border_policy(again, 0), Ok(policy), "{format:?}");
        assert_eq!(editor.page_layout(again, 0..2).unwrap().total_pages, 2, "{format:?}");
        assert_pasted_png(&editor, again, 1, &png, &format!("{format:?}"));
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
