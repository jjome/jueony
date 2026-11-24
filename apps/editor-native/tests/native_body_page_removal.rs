use jueony_editor_native::{DocumentError, DocumentFormat, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};

#[test]
fn verified_body_page_removal_binds_page_and_revision_and_preserves_neighbors() {
    let mut fixture = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "앞쪽첫대상둘째대상뒤쪽",
    }).unwrap();
    for (paragraph, text) in ["앞쪽", "첫대상", "둘째대상"].into_iter().enumerate() {
        fixture.insert_page_break(TextPosition { paragraph: BodyParagraph { paragraph, ..first }, byte: text.len() }).unwrap();
    }
    let mut editor = open();
    for (wire, format) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx),
    ] {
        let source = editor.open_document(&fixture.encode(wire).unwrap()).unwrap();
        let baseline = editor.encode_document(source, format).unwrap();
        let before = editor.page_layout(source, 0..4).unwrap();
        let approval = editor.preview_body_page_removal(source, 1).unwrap();
        assert_eq!(approval.text(), "첫대상");
        assert_eq!(editor.remove_body_page(source, 2, approval), Err(DocumentError::InvalidRange));
        assert!(editor.preview_body_page_removal(source, 0).is_err());
        assert!(editor.preview_body_page_removal(source, 3).is_err());
        let mut other_editor = open();
        let other = other_editor.open_document(&baseline).unwrap();
        let approval = other_editor.preview_body_page_removal(other, 1).unwrap();
        assert_eq!(editor.remove_body_page(source, 1, approval), Err(DocumentError::StaleVersion));
        let stale = editor.preview_body_page_removal(source, 1).unwrap();
        let changed = editor.set_section_solid_background(source, 0, Some([185, 220, 240])).unwrap();
        assert_eq!(editor.remove_body_page(changed, 1, stale), Err(DocumentError::StaleVersion));
        assert!(editor.preview_body_page_removal(changed, 1).is_err());
        let source = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(source, format).unwrap(), baseline);
        let approval = editor.preview_body_page_removal(source, 1).unwrap();
        let applied = editor.remove_body_page(source, 1, approval).unwrap();
        let saved = editor.encode_document(applied.version, format).unwrap();
        let reopened = editor.open_document(&saved).unwrap();
        let after = editor.page_layout(reopened, 0..3).unwrap();
        let mut expected = before.pages.clone();
        expected.remove(1);
        for (index, page) in expected.iter_mut().enumerate() {
            page.index = index as u32;
        }
        assert_eq!(after.pages, expected);
        let undone = editor.undo(applied.version).unwrap();
        assert_eq!(editor.encode_document(undone, format).unwrap(), baseline);
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.encode_document(redone, format).unwrap(), saved);

        let inherited = editor.open_document(&baseline).unwrap();
        let inherited = editor.create_header_footer(inherited, 0, jueony_editor_native::HeaderFooterKind::Header,
            jueony_editor_native::HeaderFooterPages::All).unwrap().version;
        assert!(editor.preview_body_page_removal(inherited, 1).is_err());
        let split = editor.open_document(&baseline).unwrap();
        let split = editor.insert_section_break(split, jueony_editor_native::TextPosition {
            paragraph: jueony_editor_native::Paragraph { section: 0, index: 0 }, byte: "앞".len(),
        }).unwrap().version;
        let split = editor.create_header_footer(split, 0, jueony_editor_native::HeaderFooterKind::Header,
            jueony_editor_native::HeaderFooterPages::All).unwrap().version;
        assert!(editor.preview_body_page_removal(split, 2).is_err());
        let table = editor.open_document(&baseline).unwrap();
        let table = editor.insert_table(table, jueony_editor_native::TextPosition {
            paragraph: jueony_editor_native::Paragraph { section: 0, index: 1 }, byte: 0,
        }, 1, 1).unwrap();
        assert!(editor.preview_body_page_removal(table, 1).is_err());
        let anchored = editor.open_document(&baseline).unwrap();
        let anchor = jueony_editor_native::TextPosition { paragraph: jueony_editor_native::Paragraph { section: 0, index: 0 }, byte: 0 };
        let anchored = editor.add_body_bookmark(anchored, anchor, "보호 표시").unwrap().version;
        assert!(editor.preview_body_page_removal(anchored, 1).is_err());
    }
}
