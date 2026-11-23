use jueony_editor_native::{
    open, DocumentError, DocumentFormat, Paragraph, ParagraphAlignment, ParagraphTabStop,
    ParagraphTabs, ReplaceText, TextRange,
};

#[test]
fn body_tabs_are_a_single_edit_and_roundtrip_in_both_formats() {
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let text = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: body, bytes: 0..0 },
            replacement: "탭 본문",
        }).unwrap();
        let aligned = editor.set_paragraph_alignment(text, body, ParagraphAlignment::Center).unwrap();
        let fixture = editor.encode_document(aligned, format).unwrap();
        let source = editor.open_document(&fixture).unwrap();
        let before = editor.encode_document(source, format).unwrap();
        let original = editor.paragraph_tabs(source, body).unwrap();
        let geometry = editor.paragraph_geometry(source, body).unwrap();
        let tabs = ParagraphTabs {
            stops: vec![
                ParagraphTabStop { position: 7200, alignment: 0, leader: 0 },
                ParagraphTabStop { position: 14400, alignment: 1, leader: 1 },
            ],
            auto_left: false,
            auto_right: true,
        };
        let mut invalid = tabs.clone();
        invalid.stops.swap(0, 1);
        assert_eq!(editor.set_paragraph_tabs(source, body, invalid), Err(DocumentError::InvalidRange));
        assert_eq!(editor.paragraph_tabs(source, body), Ok(original.clone()));
        assert!(editor.encode_document(source, format).unwrap() == before, "{format:?} changed after invalid input");

        let changed = editor.set_paragraph_tabs(source, body, tabs.clone()).unwrap();
        assert_ne!(changed, source);
        assert_eq!(editor.set_paragraph_tabs(source, body, tabs.clone()), Err(DocumentError::StaleVersion));
        assert_eq!(editor.set_paragraph_tabs(changed, body, tabs.clone()), Ok(changed));
        let reopened = editor.open_document(&editor.encode_document(changed, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_tabs(reopened, body), Ok(tabs.clone()));
        assert_eq!(editor.paragraph_alignment(reopened, body), Ok(ParagraphAlignment::Center));
        assert_eq!(editor.paragraph_geometry(reopened, body), Ok(geometry));

        let undone = editor.undo(changed).unwrap();
        assert_eq!(editor.paragraph_tabs(undone, body), Ok(original));
        assert!(editor.encode_document(undone, format).unwrap() == before, "{format:?} did not restore on Undo");
        let redone = editor.redo(undone).unwrap();
        assert_eq!(editor.paragraph_tabs(redone, body), Ok(tabs));
        let cleared = editor.set_paragraph_tabs(redone, body, ParagraphTabs::default()).unwrap();
        let cleared = editor.open_document(&editor.encode_document(cleared, format).unwrap()).unwrap();
        assert_eq!(editor.paragraph_tabs(cleared, body), Ok(ParagraphTabs::default()));
    }
}
