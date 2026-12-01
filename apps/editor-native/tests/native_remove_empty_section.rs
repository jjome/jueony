use jueony_editor_native::{DocumentError, DocumentFormat, PageLength, Paragraph, TextPosition, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

#[test]
fn empty_section_requires_exact_anchor_and_compatible_ownership() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞임뒤",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: first, byte: "앞".len() }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition {
        paragraph: BodyParagraph { section: 1, paragraph: 0 }, byte: "임".len(),
    }).unwrap();
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: BodyParagraph { section: 1, paragraph: 0 }, bytes: 0.."임".len() },
        replacement: "",
    }).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let input_path = scratch.path().join(format!("middle-input.{extension}"));
        let input = fixture.encode(wire).unwrap();
        std::fs::write(&input_path, &input).unwrap();
        let source = editor.open_file(input_path.clone()).unwrap();
        let baseline = editor.encode_document(source, format).unwrap();
        let before = editor.page_layout(source, 0..3).unwrap();
        assert_eq!(before.total_pages, 3);
        let previous_paper = editor.section_page_setup(source, 0).unwrap();
        let next_paper = editor.section_page_setup(source, 2).unwrap();
        for section in [0, 2] {
            let boundary = TextPosition { paragraph: Paragraph { section, index: 0 }, byte: 0 };
            assert!(!editor.can_remove_empty_section(source, boundary));
            assert_eq!(editor.remove_empty_section(source, boundary), Err(DocumentError::Unsupported));
        }
        assert_eq!(editor.encode_document(source, format).unwrap(), baseline);
        assert_eq!(editor.undo(source), Err(DocumentError::HistoryUnavailable));
        assert!(!editor.can_remove_empty_section(source, TextPosition { byte: 1, ..at }));
        assert!(editor.can_remove_empty_section(source, at), "{format:?}");
        let rect = editor.caret_rect(source, at).unwrap();
        assert_eq!(rect.page_index, 1);
        assert_eq!(editor.hit_test_body(source, rect.page_index, rect.x + 0.1, rect.y + rect.height / 2.0).unwrap(), Some(at));
        let removed = editor.remove_empty_section(source, at).unwrap();
        assert_eq!(removed.caret, at);
        assert_eq!(removed.version.revision, source.revision + 1);
        assert_eq!(editor.remove_empty_section(source, at), Err(DocumentError::StaleVersion));

        let path = scratch.path().join(format!("removed.{extension}"));
        editor.save_new_file(removed.version, path.clone()).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let reopened = editor.open_file(path).unwrap();
        let after = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(after.total_pages, 2);
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), previous_paper);
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), next_paper);
        let after = after.pages;
        assert_eq!(after[0], before.pages[0]);
        let mut next = before.pages[2].clone();
        next.index = 1;
        assert_eq!(after[1], next);
        let restored = editor.undo(removed.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), baseline);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(restored).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), bytes);
        assert_eq!(std::fs::read(&input_path).unwrap(), input);

        let distinct = editor.open_document(&baseline).unwrap();
        let mut other_paper = editor.section_page_setup(distinct, 2).unwrap();
        other_paper.paper_width.0 += 100;
        let distinct = editor.set_section_page_setup(distinct, 2, other_paper).unwrap();
        let distinct_bytes = editor.encode_document(distinct, format).unwrap();
        let distinct = editor.open_document(&distinct_bytes).unwrap();
        let stable = editor.encode_document(distinct, format).unwrap();
        assert!(!editor.can_remove_empty_section(distinct, at));
        assert_eq!(editor.remove_empty_section(distinct, at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(distinct, format).unwrap(), stable);
        assert_eq!(editor.undo(distinct), Err(DocumentError::HistoryUnavailable));

        let whitespace = editor.open_document(&baseline).unwrap();
        let whitespace = editor.paste_body(whitespace, at, at, " ").unwrap().version;
        let whitespace_bytes = editor.encode_document(whitespace, format).unwrap();
        let whitespace = editor.open_document(&whitespace_bytes).unwrap();
        let stable = editor.encode_document(whitespace, format).unwrap();
        assert!(!editor.can_remove_empty_section(whitespace, at));
        assert_eq!(editor.remove_empty_section(whitespace, at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(whitespace, format).unwrap(), stable);
        assert_eq!(editor.undo(whitespace), Err(DocumentError::HistoryUnavailable));

        let blank = rhwp_wrap::new_document(NewDocument::default()).unwrap();
        let single = editor.open_document(&blank.encode(wire).unwrap()).unwrap();
        let single_at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let single_baseline = editor.encode_document(single, format).unwrap();
        assert!(!editor.can_remove_empty_section(single, single_at));
        assert_eq!(editor.remove_empty_section(single, single_at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(single, format).unwrap(), single_baseline);
        assert_eq!(editor.undo(single), Err(DocumentError::HistoryUnavailable));

        let columns = editor.open_document(&baseline).unwrap();
        let columns = editor.set_section_columns(columns, 1, 2, PageLength(1200)).unwrap();
        let stable = editor.encode_document(columns, format).unwrap();
        let columns = editor.open_document(&stable).unwrap();
        let stable = editor.encode_document(columns, format).unwrap();
        assert!(!editor.can_remove_empty_section(columns, at));
        assert_eq!(editor.remove_empty_section(columns, at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(columns, format).unwrap(), stable);
        assert_eq!(editor.undo(columns), Err(DocumentError::HistoryUnavailable));

        let changed = editor.open_document(&baseline).unwrap();
        let mut paper = editor.section_page_setup(changed, 1).unwrap();
        paper.margins.left = PageLength(paper.margins.left.0 + 50);
        let changed = editor.set_section_page_setup(changed, 1, paper).unwrap();
        let stable = editor.encode_document(changed, format).unwrap();
        assert!(!editor.can_remove_empty_section(changed, at));
        assert_eq!(editor.remove_empty_section(changed, at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(changed, format).unwrap(), stable);

        let colored = editor.open_document(&baseline).unwrap();
        let colored = editor.set_section_solid_background(colored, 1, Some([91, 120, 140])).unwrap();
        let stable = editor.encode_document(colored, format).unwrap();
        assert!(!editor.can_remove_empty_section(colored, at));
        assert_eq!(editor.remove_empty_section(colored, at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(colored, format).unwrap(), stable);

        let story = editor.open_document(&baseline).unwrap();
        let story = editor.create_header_footer(story, 0, jueony_editor_native::HeaderFooterKind::Header,
            jueony_editor_native::HeaderFooterPages::All).unwrap().version;
        assert!(!editor.can_remove_empty_section(story, at));
        let stable = editor.encode_document(story, format).unwrap();
        assert_eq!(editor.remove_empty_section(story, at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(story, format).unwrap(), stable);

        let marked = editor.open_document(&baseline).unwrap();
        let anchor = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let marked = editor.add_body_bookmark(marked, anchor, "보존 앵커").unwrap().version;
        assert!(!editor.can_remove_empty_section(marked, at));
        let stable = editor.encode_document(marked, format).unwrap();
        assert_eq!(editor.remove_empty_section(marked, at), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(marked, format).unwrap(), stable);
    }
}

#[test]
fn empty_final_section_returns_to_the_previous_last_paragraph() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let tail = fixture.insert_page_break(rhwp_wrap::TextPosition { paragraph: first, byte: 0 })
        .unwrap().insertion_end.unwrap().paragraph;
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: tail, bytes: 0..0 }, replacement: "끝🙂임",
    }).unwrap();
    let empty = fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: tail, byte: "끝🙂".len() })
        .unwrap().insertion_end.unwrap().paragraph;
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: empty, bytes: 0.."임".len() }, replacement: "",
    }).unwrap();

    let scratch = tempfile::tempdir().unwrap();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let mut editor = open();
        let source_path = scratch.path().join(format!("source.{extension}"));
        let source_bytes = fixture.encode(wire).unwrap();
        std::fs::write(&source_path, &source_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let layout = editor.page_layout(source, 0..3).unwrap();
        let paper = editor.section_page_setup(source, 0).unwrap();
        assert_eq!(layout.total_pages, 3);
        let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
        let end = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: "끝🙂".len() };
        assert!(editor.can_remove_empty_section(source, at), "{format:?}");
        let edit = editor.remove_empty_section(source, at).unwrap();
        assert_eq!(edit.caret, end);
        assert_eq!(edit.version.revision, source.revision + 1);
        let path = scratch.path().join(format!("result.{extension}"));
        editor.save_new_file(edit.version, path.clone()).unwrap();
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.paragraph(reopened, end.paragraph), Ok("끝🙂"));
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(paper));
        assert!(editor.section_page_setup(reopened, 1).is_err());
        let retained = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(retained.total_pages, 2);
        assert_eq!(retained.pages, layout.pages[..2]);
        let restored = editor.undo(edit.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
    }
}

/// G064: with an empty middle section removed, the saved file reads back with two sections that
/// keep their papers and pages, the joined boundary is ordinary body text again, and a later
/// paste of text and a PNG asset there and another save keep the surviving sections intact.
#[cfg(windows)]
#[test]
fn g064_removed_middle_section_survives_file_reopen_and_a_paste_at_the_joined_boundary_in_both_formats() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞임뒤",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: first, byte: "앞".len() }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition {
        paragraph: BodyParagraph { section: 1, paragraph: 0 }, byte: "임".len(),
    }).unwrap();
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: BodyParagraph { section: 1, paragraph: 0 }, bytes: 0.."임".len() },
        replacement: "",
    }).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    let scratch = tempfile::tempdir().unwrap();
    let png = pasted_png();
    let mut editor = open();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let input = scratch.path().join(format!("g064-middle.{extension}"));
        let input_bytes = fixture.encode(wire).unwrap();
        std::fs::write(&input, &input_bytes).unwrap();
        let source = editor.open_file(input.clone()).unwrap();
        let before = editor.page_layout(source, 0..3).unwrap();
        let previous_paper = editor.section_page_setup(source, 0).unwrap();
        let next_paper = editor.section_page_setup(source, 2).unwrap();
        assert!(editor.can_remove_empty_section(source, at), "{format:?}");
        let removed = editor.remove_empty_section(source, at).unwrap();
        assert_eq!(removed.caret, at, "{format:?}");

        let output = scratch.path().join(format!("g064-removed.{extension}"));
        editor.save_new_file(removed.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(reopened, Paragraph { section: 0, index: 0 }), Ok("앞"), "{format:?}");
        assert_eq!(editor.paragraph(reopened, at.paragraph), Ok("뒤"), "{format:?}");
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(previous_paper), "{format:?}");
        assert_eq!(editor.section_page_setup(reopened, 1), Ok(next_paper), "{format:?}");
        assert!(editor.section_page_setup(reopened, 2).is_err(), "{format:?}");
        let pages = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(pages.total_pages, 2, "{format:?}");
        assert_eq!(pages.pages[0], before.pages[0], "{format:?}");
        let mut next = before.pages[2].clone();
        next.index = 1;
        assert_eq!(pages.pages[1], next, "{format:?}");
        assert!(!editor.can_remove_empty_section(reopened, at), "{format:?}: the joined section holds text");

        let pasted = editor.paste_body(reopened, at, at, "붙임").unwrap().version;
        let asset_at = TextPosition { byte: "붙임뒤".len(), ..at };
        let pasted = editor.insert_inline_png(pasted, asset_at, PageLength(1800), PageLength(1200), &png).unwrap();
        let output = scratch.path().join(format!("g064-pasted.{extension}"));
        editor.save_new_file(pasted, output.clone()).unwrap();
        let again = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(again, Paragraph { section: 0, index: 0 }), Ok("앞"), "{format:?}");
        assert_eq!(editor.paragraph(again, at.paragraph), Ok("붙임뒤"), "{format:?}");
        assert_eq!(editor.section_page_setup(again, 0), Ok(previous_paper), "{format:?}");
        assert_eq!(editor.section_page_setup(again, 1), Ok(next_paper), "{format:?}");
        assert!(editor.section_page_setup(again, 2).is_err(), "{format:?}");
        let after = editor.page_layout(again, 0..2).unwrap();
        assert_eq!(after.total_pages, 2, "{format:?}");
        assert_eq!(after.pages[0], before.pages[0], "{format:?}");
        assert_pasted_png(&editor, again, 1, &png, &format!("{format:?}"));
        assert_eq!(std::fs::read(&input).unwrap(), input_bytes, "{format:?}: the input file is untouched");
    }
}

/// G064: with an empty final section removed, the saved file reads back with one section whose
/// last paragraph takes the caret, and a paste of text and a PNG asset there and another save
/// leave no second section.
#[cfg(windows)]
#[test]
fn g064_removed_final_section_survives_file_reopen_and_a_paste_at_the_new_end_in_both_formats() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let tail = fixture.insert_page_break(rhwp_wrap::TextPosition { paragraph: first, byte: 0 })
        .unwrap().insertion_end.unwrap().paragraph;
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: tail, bytes: 0..0 }, replacement: "끝🙂임",
    }).unwrap();
    let empty = fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph: tail, byte: "끝🙂".len() })
        .unwrap().insertion_end.unwrap().paragraph;
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: empty, bytes: 0.."임".len() }, replacement: "",
    }).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    let end = TextPosition { paragraph: Paragraph { section: 0, index: 1 }, byte: "끝🙂".len() };
    let scratch = tempfile::tempdir().unwrap();
    let png = pasted_png();
    let mut editor = open();
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let input = scratch.path().join(format!("g064-final.{extension}"));
        let input_bytes = fixture.encode(wire).unwrap();
        std::fs::write(&input, &input_bytes).unwrap();
        let source = editor.open_file(input.clone()).unwrap();
        let layout = editor.page_layout(source, 0..3).unwrap();
        let paper = editor.section_page_setup(source, 0).unwrap();
        assert!(editor.can_remove_empty_section(source, at), "{format:?}");
        let removed = editor.remove_empty_section(source, at).unwrap();
        assert_eq!(removed.caret, end, "{format:?}");

        let output = scratch.path().join(format!("g064-final-removed.{extension}"));
        editor.save_new_file(removed.version, output.clone()).unwrap();
        let reopened = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(reopened, end.paragraph), Ok("끝🙂"), "{format:?}");
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(paper), "{format:?}");
        assert!(editor.section_page_setup(reopened, 1).is_err(), "{format:?}");
        let pages = editor.page_layout(reopened, 0..2).unwrap();
        assert_eq!(pages.total_pages, 2, "{format:?}");
        assert_eq!(pages.pages, layout.pages[..2], "{format:?}");

        let pasted = editor.paste_body(reopened, end, end, "추가").unwrap().version;
        let asset_at = TextPosition { byte: "끝🙂추가".len(), ..end };
        let pasted = editor.insert_inline_png(pasted, asset_at, PageLength(1800), PageLength(1200), &png).unwrap();
        let output = scratch.path().join(format!("g064-final-pasted.{extension}"));
        editor.save_new_file(pasted, output.clone()).unwrap();
        let again = editor.open_file(output).unwrap();
        assert_eq!(editor.paragraph(again, end.paragraph), Ok("끝🙂추가"), "{format:?}");
        assert_eq!(editor.section_page_setup(again, 0), Ok(paper), "{format:?}");
        assert!(editor.section_page_setup(again, 1).is_err(), "{format:?}");
        let after = editor.page_layout(again, 0..2).unwrap();
        assert_eq!(after.total_pages, 2, "{format:?}");
        assert_eq!(after.pages[0], layout.pages[0], "{format:?}");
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
    let layout = editor.page_layout(version, page..page + 1).unwrap();
    let picture = layout.pages[0].pictures.iter().find(|picture| picture.png == png)
        .unwrap_or_else(|| panic!("{label}: page {page} draws the pasted PNG"));
    let owner = picture.owner.unwrap_or_else(|| panic!("{label}: the pasted PNG has a body owner"));
    assert_eq!(editor.inline_png_size(version, owner), Ok((PageLength(1800), PageLength(1200))), "{label}");
}
