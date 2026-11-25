use jueony_editor_native::{open, DocumentError, DocumentFormat, Paragraph, TextPosition};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

#[test]
fn section_break_has_one_history_entry_and_preserves_an_existing_page_break_in_both_formats() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 },
        replacement: "앞🙂뒤",
    }).unwrap();
    let page = fixture.insert_page_break(rhwp_wrap::TextPosition {
        paragraph: first, byte: "앞🙂뒤".len(),
    }).unwrap().insertion_end.unwrap().paragraph;
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: page, bytes: 0..0 },
        replacement: "기존 쪽이웃 구역",
    }).unwrap();
    fixture.insert_section_break(rhwp_wrap::TextPosition {
        paragraph: page, byte: "기존 쪽".len(),
    }).unwrap();

    let mut neighbor_setup = fixture.section_page_setup(1).unwrap();
    neighbor_setup.paper_width.0 += 100;
    fixture.set_section_page_setup(1, neighbor_setup).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let target = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph: target, byte: "앞🙂".len() };
    let next = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    for (engine_format, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let extension = if format == DocumentFormat::Hwp { "hwp" } else { "hwpx" };
        let input_path = scratch.path().join(format!("split-input.{extension}"));
        let input = fixture.encode(engine_format).unwrap();
        std::fs::write(&input_path, &input).unwrap();
        let version = editor.open_file(input_path.clone()).unwrap();
        let before = editor.encode_document(version, format).unwrap();
        let old_layout = editor.page_layout(version, 0..3).unwrap();
        let section_setup = editor.section_page_setup(version, 0).unwrap();
        let neighbor_setup = editor.section_page_setup(version, 1).unwrap();
        assert_ne!(section_setup, neighbor_setup);
        let invalid = TextPosition { byte: "앞".len() + 1, ..at };
        let unsupported = TextPosition { byte: 0, ..at };
        assert_eq!(editor.insert_section_break(version, invalid), Err(DocumentError::InvalidRange));
        assert_eq!(editor.insert_section_break(version, unsupported), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(version, format).unwrap(), before);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let _cancelled = editor.preview_section_break(version, at).unwrap();
        drop(_cancelled);
        assert_eq!(editor.encode_document(version, format).unwrap(), before);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let review = editor.preview_section_break(version, at).unwrap();
        assert_eq!(editor.apply_section_break(review, version, TextPosition { byte: "앞".len(), ..at }),
            Err(DocumentError::StaleVersion));
        let review = editor.preview_section_break(version, at).unwrap();
        assert_eq!(open().apply_section_break(review, version, at), Err(DocumentError::StaleVersion));

        let target_copy = editor.open_document(&before).unwrap();
        let stale = editor.preview_section_break(target_copy, at).unwrap();
        let start = TextPosition { byte: 0, ..at };
        let revised = editor.paste_body(target_copy, start, start, "!").unwrap().version;
        let revised_bytes = editor.encode_document(revised, format).unwrap();
        assert_eq!(editor.apply_section_break(stale, target_copy, at), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(revised, format).unwrap(), revised_bytes);

        let bookmarked = editor.open_document(&before).unwrap();
        let bookmarked = editor.add_body_bookmark(bookmarked, start, "보호").unwrap().version;
        assert!(matches!(editor.preview_section_break(bookmarked, at), Err(DocumentError::Unsupported)));

        let table = editor.open_document(&before).unwrap();
        let table = editor.insert_table(table, start, 1, 1).unwrap();
        assert!(matches!(editor.preview_section_break(table, at), Err(DocumentError::Unsupported)));
        let note = editor.open_document(&before).unwrap();
        let note = editor.add_body_note(note, start, jueony_editor_native::note_editing::BodyNoteKind::Footnote).unwrap().version;
        assert!(matches!(editor.preview_section_break(note, at), Err(DocumentError::Unsupported)));
        let columns = editor.open_document(&before).unwrap();
        let columns = editor.set_section_columns(columns, 0, 2, jueony_editor_native::PageLength(1200)).unwrap();
        assert!(matches!(editor.preview_section_break(columns, at), Err(DocumentError::Unsupported)));


        for protected in [bookmarked, table, note, columns] {
            let bytes = editor.encode_document(protected, format).unwrap();
            assert_eq!(editor.insert_section_break(protected, at), Err(DocumentError::Unsupported));
            assert_eq!(editor.encode_document(protected, format).unwrap(), bytes);
        }
        let review = editor.preview_section_break(version, at).unwrap();
        let edit = editor.apply_section_break(review, version, at).unwrap();
        assert_eq!(edit.caret, next);
        assert_eq!(edit.version.revision, version.revision + 1);
        assert_eq!(editor.insert_section_break(version, at), Err(DocumentError::StaleVersion));
        let edited = editor.encode_document(edit.version, format).unwrap();
        let undone = editor.undo(edit.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.page_layout(undone, 0..3).unwrap(), old_layout);
        assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), edited);
        assert_eq!(redone.revision, version.revision + 3);

        let path = scratch.path().join(match format {
            DocumentFormat::Hwp => "approved-copy.hwp",
            DocumentFormat::Hwpx => "approved-copy.hwpx",
        });
        editor.save_new_file(redone, path.clone()).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), edited);
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), section_setup);
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), section_setup);
        assert_eq!(editor.section_page_setup(reopened, 2).unwrap(), neighbor_setup);
        assert_eq!(editor.caret_rect(reopened, next).unwrap().page_index, 1);
        let existing = TextPosition { paragraph: Paragraph { section: 1, index: 1 }, byte: 0 };
        assert_eq!(editor.caret_rect(reopened, existing).unwrap().page_index, 2);
        let result = editor.page_layout(reopened, 0..4).unwrap();
        assert_eq!(result.total_pages, 4);
        for (section, index, text) in [(0, 0, "앞🙂"), (1, 0, "뒤"), (1, 1, "기존 쪽"), (2, 0, "이웃 구역")] {
            assert_eq!(editor.paragraph(reopened, Paragraph { section, index }), Ok(text));
        }
        assert_eq!(std::fs::read(&input_path).unwrap(), input);
        for (old, new) in [(1, 2), (2, 3)] {
            let mut expected = old_layout.pages[old].clone();
            expected.index = new as u32;
            assert_eq!(result.pages[new], expected);
        }
    }
}
