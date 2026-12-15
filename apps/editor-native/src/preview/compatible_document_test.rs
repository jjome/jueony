//! 호환 문서: the program is read from the document, changed as one undo step and saved.

use super::Preview;
use jueony_editor_native::CompatibleProgram;

#[test]
fn the_program_is_set_undone_and_kept_in_both_formats() {
    let scratch = tempfile::tempdir().unwrap();
    let mut preview = Preview::new().unwrap();
    for unit in "호환".encode_utf16() {
        preview.committed_unit(unit);
    }
    assert_eq!(preview.compatible_program().unwrap(), CompatibleProgram::Hangul);
    assert!(!preview.set_compatible_program(CompatibleProgram::Hangul).unwrap(), "already 한글 문서");
    let before = preview.version;
    assert!(preview.set_compatible_program(CompatibleProgram::MsWord).unwrap());
    assert_ne!(preview.version, before);
    assert_eq!(preview.compatible_program().unwrap(), CompatibleProgram::MsWord);
    preview.restore_history(false);
    assert_eq!(preview.compatible_program().unwrap(), CompatibleProgram::Hangul, "one undo takes it back");
    preview.restore_history(true);
    assert_eq!(preview.compatible_program().unwrap(), CompatibleProgram::MsWord, "redo brings it again");

    for name in ["word.hwpx", "word.hwp"] {
        let path = scratch.path().join(name);
        let mut copy = Preview::new().unwrap();
        for unit in "호환".encode_utf16() {
            copy.committed_unit(unit);
        }
        copy.set_compatible_program(CompatibleProgram::MsWord).unwrap();
        copy.save_new_file(path.clone()).unwrap();
        let mut reopened = Preview::new().unwrap();
        reopened.open_file(path).unwrap();
        assert_eq!(reopened.compatible_program().unwrap(), CompatibleProgram::MsWord, "{name}");
        reopened.set_compatible_program(CompatibleProgram::Hangul).unwrap();
        assert_eq!(reopened.compatible_program().unwrap(), CompatibleProgram::Hangul, "{name}");
    }
}

#[test]
fn an_ms_word_document_is_laid_out_with_taller_lines() {
    let mut preview = Preview::new().unwrap();
    for unit in "Word 호환".encode_utf16() {
        preview.committed_unit(unit);
    }
    let caret = preview.caret;
    let rect = |preview: &Preview| {
        let rect = preview.editor.caret_rect(preview.version, caret).unwrap();
        (rect.y, rect.height)
    };
    let hangul = rect(&preview);
    preview.set_compatible_program(CompatibleProgram::MsWord).unwrap();
    let word = rect(&preview);
    // 한글 2024: a line of the same text is 1.3 times its font's height in an MS 워드 호환 문서.
    assert_ne!(word, hangul);
    assert!(word.0 + word.1 > hangul.0 + hangul.1, "the line reaches further down: {word:?} after {hangul:?}");
    preview.restore_history(false);
    assert_eq!(rect(&preview), hangul, "undone, the lines are as before");
}
