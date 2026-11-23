use jueony_editor_native::{DocumentError, FileError, Paragraph, ReplaceText, TextRange, open};
use std::fs;

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

#[test]
fn selected_pdf_output_does_not_replace_or_rebind_the_editing_document() {
    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();
    let initial = editor.create_document().unwrap();
    let source = directory.path().join("원본.hwpx");
    let target = directory.path().join("내보낸 문서.pdf");
    editor.save_new_file(initial, source.clone()).unwrap();
    let original = fs::read(&source).unwrap();

    let current = editor.replace_text(ReplaceText {
        version: initial,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: "한글 PDF 출력 확인",
    }).unwrap();
    assert_eq!(editor.export_new_pdf(initial, 0..1, target.clone()), Err(FileError::Document(DocumentError::StaleVersion)));
    assert_eq!(editor.export_new_pdf(current, 1..2, target.clone()), Err(FileError::Document(DocumentError::InvalidPageRange)));
    assert!(!target.exists());

    let receipt = editor.export_new_pdf(current, 0..1, target.clone()).unwrap();
    assert_eq!(receipt.version, current);
    assert_eq!(receipt.path, target);
    let output = fs::read(&target).unwrap();
    assert!(output.starts_with(b"%PDF-"));
    assert!(output.trim_ascii_end().ends_with(b"%%EOF"));
    assert_eq!(editor.export_new_pdf(current, 0..1, target.clone()), Err(FileError::TargetExists));
    assert_eq!(fs::read(target).unwrap(), output);
    assert_eq!(fs::read(&source).unwrap(), original);

    assert_eq!(editor.save_document(current).unwrap().path, source);
    let reopened = editor.open_file(source).unwrap();
    assert_eq!(editor.paragraph(reopened, BODY).unwrap(), "한글 PDF 출력 확인");
}
