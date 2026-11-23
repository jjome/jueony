use jueony_editor_native::{
    DocumentError, DocumentFormat, HeaderFooterKind, HeaderFooterPages, Paragraph, ReplaceHeaderFooterText, open,
};

#[test]
fn edits_one_direct_header_in_a_single_revision_and_preserves_neighbor_text() {
    for (format, fixture) in [
        (DocumentFormat::Hwp, include_bytes!("fixtures/story.hwp").as_slice()),
        (DocumentFormat::Hwpx, include_bytes!("fixtures/story.hwpx").as_slice()),
    ] {
        let mut editor = open();
        let original = editor.open_document(fixture).unwrap();
        let addresses = editor.header_footers(original, 0).unwrap();
        assert_eq!(addresses.len(), 2);
        let header = addresses.iter().copied().find(|address| address.kind == HeaderFooterKind::Header).unwrap();
        let footer = addresses.iter().copied().find(|address| address.kind == HeaderFooterKind::Footer).unwrap();
        assert_eq!(header.pages, HeaderFooterPages::All);
        assert_eq!(footer.pages, HeaderFooterPages::Odd);
        assert_eq!(editor.header_footer_text(original, header).unwrap(), "가😀다");
        assert_eq!(editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: original, address: header, bytes: 4.."가😀".len(), replacement: "잘못된 범위",
        }), Err(DocumentError::InvalidRange));
        let edited = editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: original, address: header, bytes: "가".len().."가😀".len(), replacement: "한글📝",
        }).unwrap();
        assert_eq!(edited.revision, original.revision + 1);
        assert_eq!(editor.header_footer_text(original, header), Err(DocumentError::StaleVersion));
        assert_eq!(editor.header_footer_text(edited, header).unwrap(), "가한글📝다");
        assert_eq!(editor.header_footer_text(edited, footer).unwrap(), "꼬리 그대로");
        assert_eq!(editor.paragraph(edited, Paragraph { section: 0, index: 0 }).unwrap(), "본문 유지");
        let noop = editor.replace_header_footer_text(ReplaceHeaderFooterText {
            version: edited, address: header, bytes: 0..0, replacement: "",
        }).unwrap();
        assert_eq!(noop, edited);
        let undo = editor.undo(edited).unwrap();
        assert_eq!(editor.header_footer_text(undo, header).unwrap(), "가😀다");
        let redo = editor.redo(undo).unwrap();
        let output = editor.encode_document(redo, format).unwrap();
        let reopened = editor.open_document(&output).unwrap();
        let addresses = editor.header_footers(reopened, 0).unwrap();
        let actual = addresses.into_iter().find(|address| address.kind == HeaderFooterKind::Header).unwrap();
        assert_eq!(editor.header_footer_text(reopened, actual).unwrap(), "가한글📝다");
    }
}

#[test]
fn creates_one_versioned_empty_story_and_rejects_an_already_declared_kind() {
    let mut editor = open();
    let base = editor.create_document().unwrap();
    let header = editor.create_header_footer(base, 0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
    assert_eq!(header.version.revision, base.revision + 1);
    assert_eq!(editor.header_footer_text(header.version, header.address).unwrap(), "");
    assert_eq!(editor.create_header_footer(base, 0, HeaderFooterKind::Footer, HeaderFooterPages::Odd), Err(DocumentError::StaleVersion));
    assert_eq!(editor.create_header_footer(header.version, 0, HeaderFooterKind::Header, HeaderFooterPages::Even),
        Err(DocumentError::HeaderFooterAlreadyDeclared));
    let removed = editor.undo(header.version).unwrap();
    assert!(editor.header_footers(removed, 0).unwrap().is_empty());
    let redone = editor.redo(removed).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = editor.encode_document(redone, format).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        let stories = editor.header_footers(reopened, 0).unwrap();
        assert_eq!(stories.len(), 1);
        assert_eq!(stories[0].pages, HeaderFooterPages::All);
        assert_eq!(editor.header_footer_text(reopened, stories[0]).unwrap(), "");
    }
}
