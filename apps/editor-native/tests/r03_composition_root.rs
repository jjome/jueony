//! R03 (NR-02): the public `open()` composition root.
//!
//! `open()` prepares the engine adapter once and hands it to a private host. These checks call only
//! the public facade: every `open()` owns its own documents, one command records one revision, a new
//! file save publishes one document file, a refused open or save leaves the editor and its documents
//! as they were, and closing releases only the closed document. The window close and first-frame
//! failure paths are covered by the `r03_` aliases in the isolated Win32 window tests.

use jueony_editor_native::{
    DocumentError, DocumentFormat, DocumentVersion, FileError, Jueony, Paragraph, ReplaceText, TextRange, open,
};
use std::fs;
use std::path::Path;
use std::sync::Arc;

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

fn insert(editor: &mut Jueony, version: DocumentVersion, text: &str) -> DocumentVersion {
    editor
        .replace_text(ReplaceText { version, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: text })
        .unwrap()
}

/// File names of the HWP and HWPX documents in one folder.
fn document_files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx"))
        })
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn r03_each_public_open_composes_its_own_host() {
    let mut first = open();
    let mut second = open();
    assert!(Arc::ptr_eq(&first.review_identity(), &first.review_identity()));
    assert!(!Arc::ptr_eq(&first.review_identity(), &second.review_identity()));

    let blank = first.create_document().unwrap();
    let written = insert(&mut first, blank, "첫 편집기");
    let bytes = first.encode_document(written, DocumentFormat::Hwpx).unwrap();
    let copy = second.open_document(&bytes).unwrap();
    assert_ne!(copy.document, written.document);
    assert_eq!(second.paragraph(written, BODY), Err(DocumentError::DocumentNotFound));
    assert_eq!(first.paragraph(copy, BODY), Err(DocumentError::DocumentNotFound));
    assert_eq!(first.close_document(copy), Err(DocumentError::DocumentNotFound));

    first.close_document(written).unwrap();
    assert_eq!(second.paragraph(copy, BODY), Ok("첫 편집기"));
    drop(first);
    let edited = insert(&mut second, copy, "둘째 ");
    assert_eq!(second.paragraph(edited, BODY), Ok("둘째 첫 편집기"));
}

#[test]
fn r03_one_command_records_one_revision() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    assert_eq!(editor.paragraph(blank, BODY), Ok(""));
    let edited = insert(&mut editor, blank, "한 번");
    assert_eq!(edited.document, blank.document);
    assert_eq!(edited.revision, blank.revision + 1);
    assert_eq!(editor.paragraph(edited, BODY), Ok("한 번"));
    assert_eq!(editor.paragraph(blank, BODY), Err(DocumentError::StaleVersion));

    let undone = editor.undo(edited).unwrap();
    assert_eq!(editor.paragraph(undone, BODY), Ok(""));
    assert!(editor.undo(undone).is_err(), "one command must leave exactly one undo step");
    let redone = editor.redo(undone).unwrap();
    assert_eq!(editor.paragraph(redone, BODY), Ok("한 번"));
    assert!(editor.redo(redone).is_err(), "one command must leave exactly one redo step");
}

#[test]
fn r03_new_file_save_publishes_one_document_file_in_both_formats() {
    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let folder = directory.path().join(extension);
        fs::create_dir(&folder).unwrap();
        let name = format!("조립 검사.{extension}");
        let path = folder.join(&name);
        let blank = editor.create_document().unwrap();
        let version = insert(&mut editor, blank, "저장 한 번");

        let receipt = editor.save_new_file(version, path.clone()).unwrap();
        assert_eq!((receipt.version, receipt.format), (version, format));
        assert_eq!(document_files(&folder), [name.clone()]);
        let saved = fs::read(&path).unwrap();
        assert_eq!(editor.save_new_file(version, path.clone()), Err(FileError::TargetExists));
        assert_eq!(fs::read(&path).unwrap(), saved);

        let updated = insert(&mut editor, version, "다시 ");
        editor.save_document(updated).unwrap();
        assert_eq!(document_files(&folder), [name.clone()]);
        assert_ne!(fs::read(&path).unwrap(), saved);
        let reopened = editor.open_file(path.clone()).unwrap();
        assert_eq!(editor.paragraph(reopened, BODY), Ok("다시 저장 한 번"));
    }
}

#[test]
fn r03_refused_open_and_save_leave_the_editor_and_its_documents_intact() {
    let directory = tempfile::tempdir().unwrap();
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let kept = insert(&mut editor, blank, "보존");

    assert!(editor.open_document(b"not a document").is_err());
    assert!(editor.open_document(&[]).is_err());
    let missing = directory.path().join("없는 문서.hwpx");
    assert!(editor.open_file(missing.clone()).is_err());
    assert!(!missing.exists());

    let target = directory.path().join("문서 아님.txt");
    assert!(editor.save_new_file(kept, target.clone()).is_err());
    assert!(!target.exists());
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 0, "a refused step left a file behind");
    assert_eq!(editor.save_document(kept), Err(FileError::NoFileBinding));

    assert_eq!(editor.paragraph(kept, BODY), Ok("보존"));
    let next = editor.create_document().unwrap();
    assert_ne!(next.document, kept.document);
    let edited = insert(&mut editor, kept, "계속 ");
    assert_eq!(editor.paragraph(edited, BODY), Ok("계속 보존"));
}

#[test]
fn r03_closing_releases_only_the_closed_document() {
    let mut editor = open();
    let first_blank = editor.create_document().unwrap();
    let first = insert(&mut editor, first_blank, "첫째");
    let second_blank = editor.create_document().unwrap();
    let second = insert(&mut editor, second_blank, "둘째");

    assert_eq!(editor.close_document(first_blank), Err(DocumentError::StaleVersion));
    assert_eq!(editor.paragraph(first, BODY), Ok("첫째"));
    editor.close_document(first).unwrap();
    assert_eq!(editor.paragraph(first, BODY), Err(DocumentError::DocumentNotFound));
    assert_eq!(editor.close_document(first), Err(DocumentError::DocumentNotFound));

    assert_eq!(editor.paragraph(second, BODY), Ok("둘째"));
    let bytes = editor.encode_document(second, DocumentFormat::Hwp).unwrap();
    let reopened = editor.open_document(&bytes).unwrap();
    assert_ne!(reopened.document, first.document);
    assert_ne!(reopened.document, second.document);
    assert_eq!(editor.paragraph(reopened, BODY), Ok("둘째"));
}
