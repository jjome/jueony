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

    let mut editor = open();
    let target = Paragraph { section: 0, index: 0 };
    let at = TextPosition { paragraph: target, byte: "앞🙂".len() };
    let next = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: 0 };
    for (engine_format, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let version = editor.open_document(&fixture.encode(engine_format).unwrap()).unwrap();
        let before = editor.encode_document(version, format).unwrap();
        let old_layout = editor.page_layout(version, 0..3).unwrap();
        let section_setup = editor.section_page_setup(version, 0).unwrap();
        let invalid = TextPosition { byte: "앞".len() + 1, ..at };
        let unsupported = TextPosition { byte: 0, ..at };
        assert_eq!(editor.insert_section_break(version, invalid), Err(DocumentError::InvalidRange));
        assert_eq!(editor.insert_section_break(version, unsupported), Err(DocumentError::Unsupported));
        assert_eq!(editor.encode_document(version, format).unwrap(), before);
        assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable));

        let edit = editor.insert_section_break(version, at).unwrap();
        assert_eq!(edit.caret, next);
        assert_eq!(edit.version.revision, version.revision + 1);
        assert_eq!(editor.insert_section_break(version, at), Err(DocumentError::StaleVersion));
        let edited = editor.encode_document(edit.version, format).unwrap();
        let undone = editor.undo(edit.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), before);
        assert_eq!(editor.page_layout(undone, 0..3).unwrap(), old_layout);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), edited);
        assert_eq!(redone.revision, version.revision + 3);

        let reopened = editor.open_document(&edited).unwrap();
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), section_setup);
        assert_eq!(editor.section_page_setup(reopened, 1).unwrap(), section_setup);
        assert_eq!(editor.caret_rect(reopened, next).unwrap().page_index, 1);
        let existing = TextPosition { paragraph: Paragraph { section: 1, index: 1 }, byte: 0 };
        assert_eq!(editor.caret_rect(reopened, existing).unwrap().page_index, 2);
        let result = editor.page_layout(reopened, 0..4).unwrap();
        assert_eq!(result.total_pages, 4);
        for (old, new) in [(1, 2), (2, 3)] {
            let mut expected = old_layout.pages[old].clone();
            expected.index = new as u32;
            assert_eq!(result.pages[new], expected);
        }
    }
}
