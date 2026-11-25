use jueony_editor_native::{DocumentError, DocumentFormat, PageLength, PageOrientation, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

#[test]
fn whole_document_setup_is_one_edit_and_rejects_changes_to_multicolumn_sections() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: "첫 구역둘째 구역",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition {
        paragraph, byte: "첫 구역".len(),
    }).unwrap();

    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let before = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let bytes = editor.encode_document(before, format).unwrap();
        let layout = editor.page_layout(before, 0..2).unwrap();
        let original = editor.section_page_setup(before, 0).unwrap();
        let mut setup = original;
        setup.paper_width = PageLength(original.paper_width.0 + 1000);
        setup.orientation = PageOrientation::Landscape;
        setup.margins.left = PageLength(7200);
        let local = editor.set_section_page_setup(before, 1, setup).unwrap();
        assert_eq!(editor.section_page_setup(local, 0), Ok(original));
        assert_eq!(editor.page_layout(local, 0..1).unwrap().pages[0], layout.pages[0]);
        let base = editor.undo(local).unwrap();
        assert_eq!(editor.encode_document(base, format).unwrap(), bytes);
        let edited = editor.set_all_section_page_setup(base, setup).unwrap();
        assert_eq!(edited.revision, base.revision + 1);
        assert_eq!(editor.set_all_section_page_setup(edited, setup), Ok(edited));
        assert_eq!(editor.set_all_section_page_setup(base, setup), Err(DocumentError::StaleVersion));
        let saved = editor.encode_document(edited, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        for section in 0..2 {
            assert_eq!(editor.section_page_setup(reopened, section), Ok(setup));
            assert_eq!(editor.section_columns(reopened, section), Ok((1, PageLength(0))));
        }
        let pages = editor.page_layout(reopened, 0..2).unwrap().pages;
        assert_eq!(pages[0].text.iter().map(|run| run.text.as_str()).collect::<String>(), "첫 구역");
        assert_eq!(pages[1].text.iter().map(|run| run.text.as_str()).collect::<String>(), "둘째 구역");
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), bytes);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);

        let columns = editor.set_section_columns(reopened, 1, 2, PageLength(1200)).unwrap();
        let columns_bytes = editor.encode_document(columns, format).unwrap();
        assert_eq!(editor.set_all_section_page_setup(columns, original), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(columns, format).unwrap(), columns_bytes);
        assert_eq!(editor.section_page_setup(columns, 0), Ok(setup));
        assert_eq!(editor.section_columns(columns, 1), Ok((2, PageLength(1200))));
        assert_eq!(editor.set_all_section_page_setup(columns, setup), Ok(columns));
    }
}

#[test]
fn explicit_section_range_reopens_and_rolls_back_as_one_edit() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    let labels = ["앞쪽", "가운데 하나", "가운데 둘", "뒤쪽"];
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: &labels.concat(),
    }).unwrap();
    for (section, label) in labels.iter().take(3).enumerate() {
        fixture.insert_section_break(rhwp_wrap::TextPosition {
            paragraph: BodyParagraph { section, paragraph: 0 }, byte: label.len(),
        }).unwrap();
    }
    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let initial = editor.section_page_setup(source, 0).unwrap();
        let mut last = initial;
        last.margins.right = PageLength(7000);
        let source = editor.set_section_page_setup(source, 3, last).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let original = editor.page_layout(source, 0..4).unwrap();
        let mut setup = initial;
        setup.paper_width = PageLength(initial.paper_width.0 + 900);
        setup.orientation = PageOrientation::Landscape;
        setup.margins.left = PageLength(7500);

        for invalid in [1..1, std::ops::Range { start: 3, end: 2 }, 1..usize::MAX] {
            assert_eq!(editor.set_section_range_page_setup(source, invalid, setup), Err(DocumentError::InvalidRange));
        }
        assert_eq!(editor.encode_document(source, format).unwrap(), before);
        let edited = editor.set_section_range_page_setup(source, 1..3, setup).unwrap();
        assert_eq!(edited.revision, source.revision + 1);
        assert_eq!(editor.set_section_range_page_setup(edited, 1..3, setup), Ok(edited));
        assert_eq!(editor.set_section_range_page_setup(source, 1..3, setup), Err(DocumentError::StaleVersion));
        let encoded = editor.encode_document(edited, format).unwrap();
        let reopened = editor.open_document(&encoded).unwrap();
        for (i, expected) in [initial, setup, setup, last].into_iter().enumerate() {
            assert_eq!(editor.section_page_setup(reopened, i), Ok(expected));
        }
        let pages = editor.page_layout(reopened, 0..4).unwrap().pages;
        assert_eq!(pages[0], original.pages[0]);
        assert_eq!(pages[3], original.pages[3]);
        for (page, text) in pages.iter().zip(labels) {
            assert_eq!(page.text.iter().map(|run| run.text.as_str()).collect::<String>(), text);
        }
        let undone = editor.undo(edited).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), encoded);

        let multi = editor.set_section_columns(reopened, 2, 2, PageLength(1200)).unwrap();
        let saved = editor.encode_document(multi, format).unwrap();
        let multi = editor.open_document(&saved).unwrap();
        let preflight = editor.encode_document(multi, format).unwrap();
        assert_eq!(editor.set_section_range_page_setup(multi, 1..3, initial), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(multi, format).unwrap(), preflight);
        assert_eq!(editor.section_page_setup(multi, 1), Ok(setup));
        assert_eq!(editor.section_columns(multi, 2), Ok((2, PageLength(1200))));

        let complex = editor.open_document(&encoded).unwrap();
        let complex = editor.set_section_master_line(complex, 2, Some("보존할 바탕쪽")).unwrap();
        let complex_bytes = editor.encode_document(complex, format).unwrap();
        assert_eq!(editor.set_section_range_page_setup(complex, 1..3, initial), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(complex, format).unwrap(), complex_bytes);
    }
}

#[test]
fn vertical_margins_keep_equal_columns_and_neighbor_after_round_trip() {
    use jueony_editor_native::{Paragraph, TextPosition};

    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let body = "본문 조판 ".repeat(400);
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 },
        replacement: &format!("{body}다음 구역"),
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition { paragraph, byte: body.len() }).unwrap();
    fixture.set_section_columns(0, 2, rhwp_wrap::PageLength(1200)).unwrap();

    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let scratch = tempfile::tempdir().unwrap();
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let input = scratch.path().join(format!("original.{extension}"));
        let input_bytes = fixture.encode(wire).unwrap();
        std::fs::write(&input, &input_bytes).unwrap();
        for scope in ["current", "selected", "all"] {
            let version = editor.open_file(input.clone()).unwrap();
            let before = editor.encode_document(version, format).unwrap();
            let original = editor.section_page_setup(version, 0).unwrap();
            let last = editor.section_page_setup(version, 1).unwrap();
            let page_count = editor.page_layout(version, 0..1).unwrap().total_pages;
            let before_layout = editor.page_layout(version, 0..page_count).unwrap();
            assert!(before_layout.pages[0].text.iter().any(|run| run.bounds.x > before_layout.pages[0].size.width / 2.0));
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "본문".len() };
            let caret = editor.caret_rect(version, at).unwrap();
            let mut horizontal = original;
            horizontal.margins.left = PageLength(original.margins.left.0 + 100);
            assert_eq!(editor.set_section_range_page_setup(version, 0..2, horizontal), Err(DocumentError::Unsupported));
            let mut invalid = original;
            invalid.margins.top = original.paper_height;
            assert_eq!(editor.set_all_section_page_setup(version, invalid), Err(DocumentError::InvalidPageGeometry));
            assert_eq!(editor.encode_document(version, format).unwrap(), before);
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

            let mut vertical = original;
            vertical.margins.top.0 += 100;
            vertical.margins.bottom.0 += 125;
            vertical.margins.header.0 += 150;
            vertical.margins.footer.0 += 175;
            let request = |editor: &mut jueony_editor_native::Jueony, version| match scope {
                "current" => editor.set_section_page_setup(version, 0, vertical),
                "selected" => editor.set_section_range_page_setup(version, 0..1, vertical),
                "all" => editor.set_all_section_page_setup(version, vertical),
                _ => unreachable!(),
            };
            let updated = request(&mut editor, version).unwrap();
            assert_eq!(updated.revision, version.revision + 1);
            assert_eq!(request(&mut editor, updated), Ok(updated));
            assert_eq!(request(&mut editor, version), Err(DocumentError::StaleVersion));
            let output = scratch.path().join(format!("{scope}.{extension}"));
            editor.save_new_file(updated, output.clone()).unwrap();
            let saved = std::fs::read(&output).unwrap();
            let reopened = editor.open_file(output).unwrap();
            for current in [updated, reopened] {
                assert_eq!(editor.section_page_setup(current, 0), Ok(vertical));
                assert_eq!(editor.section_page_setup(current, 1), Ok(if scope == "all" { vertical } else { last }));
                assert_eq!(editor.section_columns(current, 0), Ok((2, PageLength(1200))));
                assert_eq!(editor.section_columns(current, 1), Ok((1, PageLength(0))));
                assert_eq!(editor.paragraph(current, at.paragraph), Ok(body.as_str()));
                let layout = editor.page_layout(current, 0..page_count).unwrap();
                assert_eq!(layout.total_pages, before_layout.total_pages);
                if scope != "all" {
                    assert_eq!(layout.pages.last(), before_layout.pages.last());
                }
                assert!(layout.pages[0].text.iter().any(|run| run.bounds.x > layout.pages[0].size.width / 2.0));
                let current_caret = editor.caret_rect(current, at).unwrap();
                assert_eq!(current_caret.page_index, caret.page_index);
                assert_eq!(current_caret.x, caret.x);
                assert!(current_caret.y > caret.y);
            }
            assert_eq!(editor.page_layout(updated, 0..page_count), editor.page_layout(reopened, 0..page_count));
            let undone = editor.undo(updated).unwrap();
            assert_eq!(editor.encode_document(undone, format).unwrap(), before);
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.encode_document(redone, format).unwrap(), saved);
            assert_eq!(std::fs::read(&input).unwrap(), input_bytes);
            println!("{format:?} {scope}: exact margins, columns, disk reopen, and Undo/Redo passed");
        }
    }
}
