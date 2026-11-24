use jueony_editor_native::{DocumentError, DocumentFormat, Paragraph, TextPosition, open};
use rhwp_wrap::{BodyParagraph, DocumentEdit, NewDocument, TextRange};

fn fixture(text: &str, breaks: &[usize]) -> rhwp_wrap::Document {
    let mut document = rhwp_wrap::new_document(NewDocument::default()).unwrap();
    let first = BodyParagraph { section: 0, paragraph: 0 };
    document.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph: first, bytes: 0..0 }, replacement: text,
    }).unwrap();
    for (paragraph, &byte) in breaks.iter().enumerate() {
        document.insert_page_break(rhwp_wrap::TextPosition {
            paragraph: BodyParagraph { paragraph, ..first }, byte,
        }).unwrap();
    }
    document
}

#[test]
fn copies_one_proven_page_as_text_with_bound_revisions_and_one_undo() {
    let source_fixture = fixture("앞쪽복사 본문끝쪽", &["앞쪽".len(), "복사 본문".len()]);
    let target_fixture = fixture("왼쪽오른쪽", &[]);
    let mut editor = open();
    let scratch = tempfile::tempdir().unwrap();
    let first = Paragraph { section: 0, index: 0 };
    let source_paragraph = Paragraph { section: 0, index: 1 };
    let at = TextPosition { paragraph: first, byte: "왼쪽".len() };
    for (wire, format, extension) in [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ] {
        let source = editor.open_document(&source_fixture.encode(wire).unwrap()).unwrap();
        let target = editor.open_document(&target_fixture.encode(wire).unwrap()).unwrap();
        let original = editor.encode_document(source, format).unwrap();
        let before = editor.encode_document(target, format).unwrap();
        let paper = editor.section_page_setup(target, 0).unwrap();

        assert!(matches!(editor.preview_body_page_text_copy(source, 0, target, at), Err(DocumentError::Unsupported)));
        assert!(matches!(editor.preview_body_page_text_copy(source, 1, target, TextPosition { byte: 1, ..at }), Err(DocumentError::InvalidRange)));
        assert!(matches!(editor.preview_body_page_text_copy(source, 1, source, TextPosition {
            paragraph: source_paragraph, byte: 0,
        }), Err(DocumentError::InvalidRange)));
        let complex = editor.open_document(&original).unwrap();
        let complex = editor.set_section_solid_background(complex, 0, Some([20, 60, 90])).unwrap();
        assert!(matches!(editor.preview_body_page_text_copy(complex, 1, target, at), Err(DocumentError::Unsupported)));

        let stale = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        let changed = editor.paste_body(target, at, at, "!").unwrap().version;
        let changed_bytes = editor.encode_document(changed, format).unwrap();
        assert_eq!(editor.paste_body_page_text(stale), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(changed, format).unwrap(), changed_bytes);
        let target = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(target, format).unwrap(), before);

        let stale = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        let source_edit = TextPosition { paragraph: first, byte: 0 };
        let changed = editor.paste_body(source, source_edit, source_edit, "!").unwrap().version;
        assert_eq!(editor.paste_body_page_text(stale), Err(DocumentError::StaleVersion));
        assert_eq!(editor.encode_document(target, format).unwrap(), before);
        let source = editor.undo(changed).unwrap();
        assert_eq!(editor.encode_document(source, format).unwrap(), original);

        let approval = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        assert_eq!((approval.page(), approval.text(), approval.destination()), (1, "복사 본문", (target, at)));
        let result = editor.paste_body_page_text(approval).unwrap();
        assert_eq!(result.version.revision, target.revision + 1);
        assert_eq!(result.caret, TextPosition { byte: at.byte + "복사 본문".len(), ..at });
        let path = scratch.path().join(format!("copied.{extension}"));
        editor.save_new_file(result.version, path.clone()).unwrap();
        let reopened = editor.open_file(path).unwrap();
        assert_eq!(editor.paragraph(reopened, first).unwrap(), "왼쪽복사 본문오른쪽");
        assert_eq!(editor.section_page_setup(reopened, 0).unwrap(), paper);
        assert_eq!(editor.page_layout(reopened, 0..1).unwrap().total_pages, 1);
        assert_eq!(editor.encode_document(source, format).unwrap(), original);
        let restored = editor.undo(result.version).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), before);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));

        let mut foreign = open();
        assert_eq!(foreign.paste_body_page_text(editor.preview_body_page_text_copy(source, 1, restored, at).unwrap()), Err(DocumentError::StaleVersion));

        let other_page = TextPosition { paragraph: first, byte: 0 };
        let approval = editor.preview_body_page_text_copy(source, 1, source, other_page).unwrap();
        let pasted = editor.paste_body_page_text(approval).unwrap().version;
        assert_eq!(editor.paragraph(pasted, first).unwrap(), "복사 본문앞쪽");
        assert_eq!(editor.paragraph(pasted, source_paragraph).unwrap(), "복사 본문");
        let restored = editor.undo(pasted).unwrap();
        assert_eq!(editor.encode_document(restored, format).unwrap(), original);
    }
}
