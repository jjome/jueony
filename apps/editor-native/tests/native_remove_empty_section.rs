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
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let baseline = editor.encode_document(source, format).unwrap();
        let before = editor.page_layout(source, 0..3).unwrap();
        assert!(!editor.can_remove_empty_section(source, TextPosition { byte: 1, ..at }));
        assert!(editor.can_remove_empty_section(source, at), "{format:?}");
        let rect = editor.caret_rect(source, at).unwrap();
        assert_eq!(rect.page_index, 1);
        assert_eq!(editor.hit_test_body(source, rect.page_index, rect.x + 0.1, rect.y + rect.height / 2.0).unwrap(), Some(at));
        let removed = editor.remove_empty_section(source, at).unwrap();
        assert_eq!(removed.caret, at);
        assert_eq!(removed.version.revision, source.revision + 1);
        assert_eq!(editor.remove_empty_section(source, at), Err(DocumentError::StaleVersion));
        let bytes = editor.encode_document(removed.version, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let after = editor.page_layout(reopened, 0..2).unwrap().pages;
        assert_eq!(after[0], before.pages[0]);
        let mut next = before.pages[2].clone();
        next.index = 1;
        assert_eq!(after[1], next);
        let restored = editor.undo(removed.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), baseline);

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
