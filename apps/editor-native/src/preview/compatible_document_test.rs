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

#[test]
fn new_documents_start_with_the_program_kept_for_them() {
    // 12-16: after 현재 설정 값을 새 문서에 적용, Hangul's 새 문서, new tab and first blank document
    // are that program from the start, unchanged and with nothing to undo.
    crate::phrases::save_new_document_program(CompatibleProgram::MsWord);
    let made = std::panic::catch_unwind(|| {
        let mut preview = Preview::new().unwrap();
        let first = (preview.compatible_program().unwrap(), preview.has_unsaved_changes(), preview.editor.history_availability(preview.version));
        preview.new_document().unwrap();
        (first, (preview.compatible_program().unwrap(), preview.has_unsaved_changes(), preview.editor.history_availability(preview.version)))
    });
    crate::phrases::save_new_document_program(CompatibleProgram::Hangul);
    let (first, next) = made.unwrap();
    for made in [first, next] {
        assert_eq!(made, (CompatibleProgram::MsWord, false, (false, false)));
    }
    assert_eq!(Preview::new().unwrap().compatible_program().unwrap(), CompatibleProgram::Hangul);
}

#[test]
fn a_tab_past_the_right_edge_stays_on_the_line_in_a_hunmin_document() {
    // Hangul 2024 saved this 훈민정음 호환 문서 (12-16); paragraph 3 is 42 "가", a tab and "끝".
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../engine/rhwp-wrap/tests/fixtures/hangul-compatible-layout-tabs-hunmin.hwpx");
    let mut preview = Preview::new().unwrap();
    preview.open_file(path).unwrap();
    assert_eq!(preview.compatible_program().unwrap(), CompatibleProgram::Hunmin);
    let end = jueony_editor_native::TextPosition {
        paragraph: jueony_editor_native::Paragraph { section: 0, index: 3 },
        byte: "가".len() * 42 + "\t끝".len(),
    };
    let start = jueony_editor_native::TextPosition { byte: 0, ..end };
    let rect = |preview: &Preview, at| preview.editor.caret_rect(preview.version, at).unwrap();
    preview.set_compatible_program(CompatibleProgram::Hangul).unwrap();
    let hangul = rect(&preview, end);
    preview.set_compatible_program(CompatibleProgram::Hunmin).unwrap();
    let hunmin = rect(&preview, end);
    // Both put "끝" on the second line; a 한글 문서 starts that line with the tab (4000 HWPUNIT),
    // a 훈민정음 document leaves the tab at the end of the first line.
    let first = rect(&preview, start);
    assert!(hangul.y > first.y && (hunmin.y - hangul.y).abs() < 0.5, "{hangul:?} {hunmin:?}");
    assert!(hangul.x - hunmin.x > 40.0, "the tab is not on the second line: {hangul:?} {hunmin:?}");
}

#[test]
fn own_tab_stops_count_from_the_column_like_hangul() {
    // Hangul 2024 saved this 한글 문서 (12-17). Paragraph 5 is "가가␉나" with a 10000 left margin
    // and a left stop at 41000.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../engine/rhwp-wrap/tests/fixtures/hangul-compatible-layout-hunmin-hangul.hwpx");
    let mut preview = Preview::new().unwrap();
    preview.open_file(path).unwrap();
    let at = |index: usize, byte: usize| jueony_editor_native::TextPosition {
        paragraph: jueony_editor_native::Paragraph { section: 0, index },
        byte,
    };
    let rect = |preview: &Preview, position| preview.editor.caret_rect(preview.version, position).unwrap();
    for program in [CompatibleProgram::Hunmin, CompatibleProgram::Hangul] {
        preview.set_compatible_program(program).unwrap();
        // The stop counts from the column, so the line keeps "나" (it broke before the tab).
        let (start, end) = (rect(&preview, at(5, 0)), rect(&preview, at(5, "가가\t나".len())));
        assert!((end.y - start.y).abs() < 0.5, "{program:?}: {start:?} {end:?}");
    }
}
