use jueony_editor_native::{DocumentError, DocumentFormat, PageLength, PageMargins, PageOrientation, SectionPageSetup, open};

#[test]
fn rotated_paper_and_margin_change_round_trip_and_restore_as_one_edit() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let original = editor.section_page_setup(blank, 0).unwrap();
    assert_eq!(original.paper_width, PageLength(59_528));
    assert_eq!(original.paper_height, PageLength(84_186));
    assert_eq!(editor.section_page_setup(blank, 1), Err(DocumentError::InvalidRange));
    assert_eq!(editor.set_section_page_setup(blank, 0, original).unwrap(), blank);

    let invalid = SectionPageSetup { paper_width: PageLength(1), ..original };
    assert_eq!(editor.set_section_page_setup(blank, 0, invalid), Err(DocumentError::InvalidPageGeometry));
    let rotated = SectionPageSetup {
        orientation: PageOrientation::Landscape,
        margins: PageMargins { left: PageLength(original.margins.left.0 + 700), ..original.margins },
        ..original
    };
    let edited = editor.set_section_page_setup(blank, 0, rotated).unwrap();
    assert_eq!(edited.revision, blank.revision + 1);
    assert_eq!(editor.section_page_setup(blank, 0), Err(DocumentError::StaleVersion));
    assert_eq!(editor.set_section_page_setup(blank, 0, original), Err(DocumentError::StaleVersion));
    let edited_layout = editor.page_layout(edited, 0..1).unwrap();
    let page = &edited_layout.pages[0];
    assert!((page.size.width - f64::from(original.paper_height.0) / 75.0).abs() < 0.05);
    assert!((page.size.height - f64::from(original.paper_width.0) / 75.0).abs() < 0.05);

    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.section_page_setup(undone, 0).unwrap(), original);
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.section_page_setup(redone, 0).unwrap(), rotated);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), rotated);
    }
}
