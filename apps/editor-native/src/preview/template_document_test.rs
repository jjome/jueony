//! 바탕 문서: a new document starts from the chosen file and stays untitled.

use super::Preview;

#[test]
fn a_template_starts_an_untitled_copy_and_leaves_the_file_alone() {
    let scratch = tempfile::tempdir().unwrap();
    let template = scratch.path().join("바탕.hwp");
    let mut source = Preview::new().unwrap();
    for unit in "바탕 글".encode_utf16() {
        source.committed_unit(unit);
    }
    source.save_new_file(template.clone()).unwrap();
    let stored = std::fs::read(&template).unwrap();

    let mut preview = Preview::new().unwrap();
    preview.new_document_from_template(template.clone()).unwrap();
    assert_eq!(preview.file_path(), None, "untitled");
    assert_eq!(preview.editor.paragraph(preview.version, preview.caret.paragraph), Ok("바탕 글"));
    for unit in "새".encode_utf16() {
        preview.committed_unit(unit);
    }
    assert_eq!(std::fs::read(&template).unwrap(), stored, "typing never writes the template");
    assert!(preview.new_document_from_template(scratch.path().join("없음.hwp")).is_err());
}
