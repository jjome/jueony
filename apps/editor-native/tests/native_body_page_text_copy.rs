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

#[test]
fn cross_format_page_text_keeps_the_destination_paper_and_page_boundaries() {
    use jueony_editor_native::{PageLength, PageOrientation};

    let source_fixture = fixture("원본앞옮길 텍스트원본뒤", &["원본앞".len(), "옮길 텍스트".len()]);
    let target_fixture = fixture("대상앞왼쪽오른쪽대상뒤", &["대상앞".len(), "왼쪽오른쪽".len()]);
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = open();
    let target_paragraph = Paragraph { section: 0, index: 1 };
    let at = TextPosition { paragraph: target_paragraph, byte: "왼쪽".len() };
    let color = Some([217, 228, 239]);

    let formats = [
        (rhwp_wrap::DocumentFormat::Hwp, DocumentFormat::Hwp, "hwp"),
        (rhwp_wrap::DocumentFormat::Hwpx, DocumentFormat::Hwpx, "hwpx"),
    ];
    for (source_index, target_index) in [(0, 1), (1, 0)] {
        let (source_wire, source_format, source_ext) = formats[source_index];
        let (target_wire, target_format, target_ext) = formats[target_index];
        let source_path = scratch.path().join(format!("paper-source.{source_ext}"));
        let target_path = scratch.path().join(format!("paper-target.{target_ext}"));
        let output_path = scratch.path().join(format!("paper-output.{target_ext}"));

        let source_bytes = source_fixture.encode(source_wire).unwrap();
        std::fs::write(&source_path, &source_bytes).unwrap();
        let source = editor.open_file(source_path.clone()).unwrap();
        let source_before = editor.page_layout(source, 0..3).unwrap();
        let source_paper = editor.section_page_setup(source, 0).unwrap();

        let draft = editor.open_document(&target_fixture.encode(target_wire).unwrap()).unwrap();
        let mut target_paper = source_paper;
        target_paper.paper_height = PageLength(source_paper.paper_height.0 + 8000);
        target_paper.orientation = PageOrientation::Landscape;
        target_paper.margins.left = PageLength(source_paper.margins.left.0 + 1600);
        let draft = editor.set_section_page_setup(draft, 0, target_paper).unwrap();
        let draft = editor.set_section_solid_background(draft, 0, color).unwrap();
        editor.save_new_file(draft, target_path.clone()).unwrap();
        let target_bytes = std::fs::read(&target_path).unwrap();
        let target = editor.open_file(target_path.clone()).unwrap();
        let target_before = editor.page_layout(target, 0..3).unwrap();
        let undo_bytes = editor.encode_document(target, target_format).unwrap();
        let source_undo_bytes = editor.encode_document(source, source_format).unwrap();
        assert_eq!(editor.section_page_setup(target, 0), Ok(target_paper));
        assert_ne!(source_before.pages[1].size, target_before.pages[1].size);
        assert_eq!(editor.caret_rect(target, at).unwrap().page_index, 1);

        let protected = editor.open_document(&target_bytes).unwrap();
        let protected = editor.add_body_bookmark(protected, at, "대상 보호 앵커").unwrap().version;
        let protected_before = editor.encode_document(protected, target_format).unwrap();
        assert!(matches!(editor.preview_body_page_text_copy(source, 1, protected, at), Err(DocumentError::Unsupported)));
        assert_eq!(editor.encode_document(protected, target_format).unwrap(), protected_before);

        let approved = editor.preview_body_page_text_copy(source, 1, target, at).unwrap();
        let pasted = editor.paste_body_page_text(approved).unwrap();
        assert_eq!(pasted.version.revision, target.revision + 1);
        assert_eq!(pasted.caret, TextPosition { byte: at.byte + "옮길 텍스트".len(), ..at });
        assert_eq!(editor.caret_rect(pasted.version, pasted.caret).unwrap().page_index, 1);
        editor.save_new_file(pasted.version, output_path.clone()).unwrap();
        let reopened = editor.open_file(output_path).unwrap();
        assert_eq!(editor.paragraph(reopened, target_paragraph).unwrap(), "왼쪽옮길 텍스트오른쪽");
        assert_eq!(editor.section_page_setup(reopened, 0), Ok(target_paper));
        assert_eq!(editor.section_solid_background(reopened, 0), Ok(color));
        assert_eq!(editor.caret_rect(reopened, pasted.caret).unwrap().page_index, 1);
        let after = editor.page_layout(reopened, 0..3).unwrap();
        assert_eq!(after.total_pages, 3);
        assert_eq!(after.pages[0], target_before.pages[0]);
        assert_eq!(after.pages[1].size, target_before.pages[1].size);
        assert_eq!(after.pages[1].solid_background, target_before.pages[1].solid_background);
        assert_eq!(after.pages[2], target_before.pages[2]);

        let restored = editor.undo(pasted.version).unwrap();
        assert_eq!(editor.encode_document(restored, target_format).unwrap(), undo_bytes);
        assert_eq!(editor.undo(restored), Err(DocumentError::HistoryUnavailable));
        assert_eq!(editor.page_layout(source, 0..3).unwrap(), source_before);
        assert_eq!(editor.encode_document(source, source_format).unwrap(), source_undo_bytes);
        assert_eq!(std::fs::read(source_path).unwrap(), source_bytes);
        assert_eq!(std::fs::read(target_path).unwrap(), target_bytes);
    }
}
