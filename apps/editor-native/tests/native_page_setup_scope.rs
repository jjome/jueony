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
