use jueony_editor_native::{DocumentError, FileError, Paragraph, ReplaceText, TextRange, open};
use std::fs;

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

#[test]
fn saves_reopens_and_guards_the_current_file_in_both_formats() {
    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();

    for extension in ["hwp", "hwpx"] {
        let path = directory.path().join(format!("업무 문서.{extension}"));
        let blank = editor.create_document().unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "한글 본문",
        }).unwrap();
        assert_eq!(editor.save_document(edited), Err(FileError::NoFileBinding));
        assert_eq!(editor.save_new_file(edited, path.clone()).unwrap().version, edited);
        assert_eq!(editor.save_new_file(edited, path.clone()), Err(FileError::TargetExists));

        let original = fs::read(&path).unwrap();
        let reopened = editor.open_file(path.clone()).unwrap();
        assert_eq!(editor.paragraph(reopened, BODY).unwrap(), "한글 본문");

        let updated = editor.replace_text(ReplaceText {
            version: edited,
            range: TextRange { paragraph: BODY, bytes: 0.."한글".len() },
            replacement: "새 문서의",
        }).unwrap();
        assert_eq!(editor.save_document(edited), Err(FileError::Document(DocumentError::StaleVersion)));
        assert_eq!(fs::read(&path).unwrap(), original);
        editor.save_document(updated).unwrap();
        assert_ne!(fs::read(&path).unwrap(), original);

        // Replacing the current on-disk contents must not grant fresh write authority.
        fs::write(&path, &original).unwrap();
        assert_eq!(editor.save_document(updated), Err(FileError::ExternalChange));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(editor.paragraph(updated, BODY).unwrap(), "새 문서의 본문");
    }
}

#[test]
fn a_file_with_the_wrong_extension_cannot_acquire_a_binding() {
    let folder = tempfile::tempdir().unwrap();
    let mut editor = open();
    let doc = editor.create_document().unwrap();
    let hwp = folder.path().join("correct.hwp");
    let wrong = folder.path().join("wrong.hwpx");

    editor.save_new_file(doc, hwp.clone()).unwrap();
    fs::copy(hwp, &wrong).unwrap();
    assert_eq!(editor.open_file(wrong), Err(FileError::FormatMismatch));
}

#[test]
fn non_document_extensions_cannot_acquire_a_save_binding() {
    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();
    let document = editor.create_document().unwrap();
    for extension in ["hwt", "docx", "pdf", "txt"] {
        let target = directory.path().join(format!("unsupported.{extension}"));
        assert_eq!(editor.save_new_file(document, target.clone()), Err(FileError::InvalidTarget));
        assert!(!target.exists());
        assert_eq!(editor.save_document(document), Err(FileError::NoFileBinding));
    }
}

#[cfg(windows)]
#[test]
fn a_same_byte_external_replacement_requires_an_explicit_new_binding() {
    let directory = tempfile::tempdir().unwrap();
    for (extension, names) in [
        ("hwp", ["bound", "previous", "pending"]),
        ("hwpx", ["bound", "previous", "pending"]),
        ("hwp", ["원본📄", "이전📄", "대기📄"]),
        ("hwpx", ["원본📄", "이전📄", "대기📄"]),
    ] {
        let [source, previous, copy] = names.map(|name| directory.path().join(format!("{name}.{extension}")));
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        editor.save_new_file(blank, source.clone()).unwrap();
        let original = fs::read(&source).unwrap();
        let edited = editor.replace_text(ReplaceText {
            version: blank,
            range: TextRange { paragraph: BODY, bytes: 0..0 },
            replacement: "저장 대기",
        }).unwrap();

        fs::rename(&source, &previous).unwrap();
        fs::copy(&previous, &source).unwrap();
        assert_eq!(editor.view_source(edited), Err(FileError::ExternalChange));
        assert_eq!(editor.save_document(edited), Err(FileError::ExternalChange));
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&previous).unwrap(), original);
        assert_eq!(editor.paragraph(edited, BODY), Ok("저장 대기"));

        let receipt = editor.save_new_file(edited, copy.clone()).unwrap();
        assert_eq!((receipt.path, receipt.version), (copy.clone(), edited));
        let mut reader = open();
        let reopened = reader.open_file(copy).unwrap();
        assert_eq!(reader.paragraph(reopened, BODY), Ok("저장 대기"));
        assert_eq!(fs::read(source).unwrap(), original);
    }
}
