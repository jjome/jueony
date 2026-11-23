use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, ReplaceText, TextRange, open};

#[test]
fn edits_and_reopens_hwp_and_hwpx_through_the_public_facade() {
    let mut editor = open();
    let paragraph = Paragraph {
        section: 0,
        index: 0,
    };
    let initial = editor.create_document().unwrap();
    let edited = editor
        .replace_text(ReplaceText {
            version: initial,
            range: TextRange {
                paragraph,
                bytes: 0..0,
            },
            replacement: "한글 문서 편집",
        })
        .unwrap();

    assert_eq!(editor.paragraph(initial, paragraph), Err(DocumentError::StaleVersion));
    let layout = editor.page_layout(edited, 0..1).unwrap();
    assert_eq!(layout.total_pages, 1);
    assert!(layout.pages[0].text.iter().any(|run| run.text.contains("한글")));
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(edited, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        assert_ne!(reopened.document, edited.document);
        assert_eq!(editor.paragraph(reopened, paragraph).unwrap(), "한글 문서 편집");
        editor.close_document(reopened).unwrap();
        assert_eq!(editor.paragraph(reopened, paragraph), Err(DocumentError::DocumentNotFound));
    }
    assert_eq!(editor.paragraph(edited, paragraph).unwrap(), "한글 문서 편집");
}
