#![cfg(windows)]

use jueony_editor_native::{DocumentError, DocumentFormat, PageNumberLocation, PageNumberPlacement, Paragraph, open};

#[test]
fn n021_public_page_number_placement_round_trips_both_formats() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let hwp = editor.encode_document(blank, DocumentFormat::Hwp).unwrap();
    let first = Paragraph { section: 0, index: 0 };

    for (format, bytes) in [
        (DocumentFormat::Hwp, hwp.as_slice()),
        (DocumentFormat::Hwpx, include_bytes!("fixtures/n021-numbered.hwpx").as_slice()),
    ] {
        let version = editor.open_document(bytes).unwrap();
        let original: Option<PageNumberPlacement> = editor.page_number_placement(version).unwrap();
        let owner = original.map_or(first, |placement| placement.owner);
        let position = match original.map(|placement| placement.location) {
            Some(PageNumberLocation::BottomCenter) => PageNumberLocation::TopCenter,
            _ => PageNumberLocation::BottomCenter,
        };
        let revised = editor.set_page_number_placement(version, owner, original, position).unwrap();
        assert_eq!(revised.revision, version.revision + 1);
        assert_eq!(editor.set_page_number_placement(version, owner, original, position), Err(DocumentError::StaleVersion));
        let expected = Some(PageNumberPlacement { owner, location: position });
        assert_eq!(editor.page_number_placement(revised), Ok(expected));
        let encoded = editor.encode_document(revised, format).unwrap();
        let reopened = editor.open_document(&encoded).unwrap();
        assert_eq!(editor.page_number_placement(reopened), Ok(expected));
        let layout = editor.page_layout(reopened, 0..1).unwrap();
        assert!(layout.pages[0].text.iter().any(|run| run.text == "- 1 -"));
        let undone = editor.undo(revised).unwrap();
        assert_eq!(editor.page_number_placement(undone), Ok(original));
    }
}
