use jueony_editor_native::{open, DocumentError, DocumentFormat, PageLength, Paragraph, TextPosition};

#[test]
fn section_tab_command_advances_history_once_and_preserves_the_neighbor_in_both_formats() {
    let mut editor = open();
    let fixture = editor.open_document(include_bytes!("fixtures/section-default-tabs.hwpx")).unwrap();
    let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "가\t".len() };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let original_bytes = editor.encode_document(fixture, format).unwrap();
        let base = editor.open_document(&original_bytes).unwrap();
        let base_bytes = editor.encode_document(base, format).unwrap();
        let old_spacing = editor.section_default_tab_spacing(base, 0).unwrap();
        let next_spacing = editor.section_default_tab_spacing(base, 1).unwrap();
        let original_layout = editor.page_layout(base, 0..2).unwrap();
        let original_caret = editor.caret_rect(base, at).unwrap();
        let spacing = PageLength(6500);
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, old_spacing), Ok(base));
        assert_eq!(editor.set_section_default_tab_spacing(base, 2, spacing), Err(DocumentError::InvalidRange));
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, PageLength(0)), Err(DocumentError::InvalidPageGeometry));
        assert_eq!(editor.encode_document(base, format).unwrap(), base_bytes);
        assert_eq!(editor.undo(base), Err(DocumentError::HistoryUnavailable));

        let edited = editor.set_section_default_tab_spacing(base, 0, spacing).unwrap();
        assert_eq!(edited.revision, base.revision + 1);
        assert_eq!(editor.set_section_default_tab_spacing(base, 0, old_spacing), Err(DocumentError::StaleVersion));
        assert_eq!(editor.section_default_tab_spacing(base, 0), Err(DocumentError::StaleVersion));
        let edited_caret = editor.caret_rect(edited, at).unwrap();
        assert_eq!(edited_caret.page_index, original_caret.page_index);
        assert!(edited_caret.x > original_caret.x + 20.0, "{format:?}");
        assert_eq!(editor.page_layout(edited, 1..2).unwrap().pages[0], original_layout.pages[1]);
        let edited_bytes = editor.encode_document(edited, format).unwrap();

        let undone = editor.undo(edited).unwrap();
        assert_eq!(undone.revision, edited.revision + 1);
        assert_eq!(editor.encode_document(undone, format).unwrap(), base_bytes);
        assert_eq!(editor.page_layout(undone, 0..2).unwrap(), original_layout);
        assert_eq!(editor.set_section_default_tab_spacing(undone, 0, old_spacing), Ok(undone));
        let redone = editor.redo(undone).unwrap();
        assert_eq!(redone.revision, undone.revision + 1);
        assert_eq!(editor.encode_document(redone, format).unwrap(), edited_bytes);

        let reopened = editor.open_document(&edited_bytes).unwrap();
        assert_eq!(editor.section_default_tab_spacing(reopened, 0), Ok(spacing));
        assert_eq!(editor.section_default_tab_spacing(reopened, 1), Ok(next_spacing));
        assert_eq!(editor.caret_rect(reopened, at).unwrap(), edited_caret);
        assert_eq!(editor.page_layout(reopened, 1..2).unwrap().pages[0], original_layout.pages[1]);
    }
}
