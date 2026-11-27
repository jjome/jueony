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

#[test]
fn n042_export_and_print_worker_input_share_the_pdf_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    for (extension, bytes) in [
        ("hwp", include_bytes!("fixtures/win32-input-field.hwp").as_slice()),
        ("hwpx", include_bytes!("fixtures/win32-input-field.hwpx").as_slice()),
    ] {
        let mut editor = open();
        let input = scratch.path().join(format!("source.{extension}"));
        fs::write(&input, bytes).unwrap();
        let version = editor.open_file(input.clone()).unwrap();
        let path = scratch.path().join(format!("export-{extension}.pdf"));
        editor.export_new_pdf(version, 0..1, path.clone()).unwrap();
        let export = fs::read(path).unwrap();
        let worker_input = editor.pdf_bytes(version, 0..1).unwrap();
        let preview = editor.preview_pdf_pages(version, &[0]).unwrap();
        assert_eq!(worker_input, export);
        assert_eq!(preview, export);
        assert_eq!(fs::read(input).unwrap(), bytes);

        if let Some(output) = std::env::var_os("JUEONY_N042_TEST_PDF_OUTPUT") {
            use std::io::Write;
            for (route, pdf) in [("export", export), ("print-worker", worker_input), ("preview", preview)] {
                let path = std::path::Path::new(&output).join(format!("{route}-{extension}.pdf"));
                fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap()
                    .write_all(&pdf).unwrap();
            }
        }
    }
}
