use jueony_editor_native::{
    DocumentError, DocumentVersion, Jueony, Paragraph, ReplaceText, TextRange, open,
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };

fn append(editor: &mut Jueony, version: DocumentVersion, text: &str) -> DocumentVersion {
    let at = editor.paragraph(version, BODY).unwrap().len();
    editor.replace_text(ReplaceText {
        version,
        range: TextRange { paragraph: BODY, bytes: at..at },
        replacement: text,
    }).unwrap()
}

#[test]
fn undo_redo_restore_the_native_document_and_advance_the_version() {
    let mut editor = open();
    let blank = editor.create_document().unwrap();
    let first = append(&mut editor, blank, "한글");
    let second = append(&mut editor, first, " 🙂");

    let undone = editor.undo(second).unwrap();
    assert_eq!(undone.document, second.document);
    assert!(undone.revision > second.revision);
    assert_eq!(editor.paragraph(undone, BODY).unwrap(), "한글");
    assert_eq!(editor.undo(second), Err(DocumentError::StaleVersion));

    let redone = editor.redo(undone).unwrap();
    assert!(redone.revision > undone.revision);
    assert_eq!(editor.paragraph(redone, BODY).unwrap(), "한글 🙂");
}

#[test]
fn new_edit_erases_only_that_documents_redo_branch() {
    let mut editor = open();
    let left = editor.create_document().unwrap();
    let right = editor.create_document().unwrap();
    let left_edit = append(&mut editor, left, "왼쪽");
    let right_edit = append(&mut editor, right, "오른쪽");
    let left_restored = editor.undo(left_edit).unwrap();
    let left_branch = append(&mut editor, left_restored, "새 문서");

    assert_eq!(editor.redo(left_branch), Err(DocumentError::HistoryUnavailable));
    assert_eq!(editor.paragraph(left_branch, BODY).unwrap(), "새 문서");
    assert_eq!(editor.paragraph(right_edit, BODY).unwrap(), "오른쪽");
    let right_undone = editor.undo(right_edit).unwrap();
    assert_eq!(editor.paragraph(right_undone, BODY).unwrap(), "");
}
