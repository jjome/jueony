//! 덧말 넣기 from the body: the selection becomes a real 덧말 in one undo step, as in Hangul 2024.

use jueony_editor_native::BodyRuby;

use super::Preview;
use crate::selection::Direction;

fn ruby(main: &str, text: &str, below: bool) -> BodyRuby {
    BodyRuby { main: main.into(), ruby: text.into(), below }
}

#[test]
fn a_selection_becomes_a_ruby_and_one_undo_takes_it_back() {
    let mut preview = Preview::new().unwrap();
    for unit in "가漢字나".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.move_horizontal(Direction::Left, false);
    for _ in 0..2 {
        preview.move_horizontal(Direction::Left, true);
    }
    let paragraph = preview.caret.paragraph;
    preview.insert_ruby(&ruby("漢字", "한자", false)).unwrap();
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("가나"));
    assert_eq!(preview.caret.byte, "가".len());
    let rubies = preview.editor.body_rubies(preview.version, paragraph).unwrap();
    assert_eq!(rubies.len(), 1);
    assert_eq!(rubies[0].1, ruby("漢字", "한자", false));
    assert_eq!(preview.ruby_at_caret(), Some(ruby("漢字", "한자", false)));
    // 덧말 고치기 moves it under the 본말; 덧말 지우기 leaves the 본말 as text.
    preview.change_ruby(Some(&ruby("漢字", "한자", true))).unwrap();
    assert!(preview.ruby_at_caret().unwrap().below);
    preview.restore_history(false);
    assert_eq!(preview.ruby_at_caret(), Some(ruby("漢字", "한자", false)));
    // One undo removes the 덧말 and brings the selected text back.
    preview.restore_history(false);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("가漢字나"));
    assert!(preview.editor.body_rubies(preview.version, paragraph).unwrap().is_empty());
    preview.restore_history(true);
    assert_eq!(preview.editor.body_rubies(preview.version, paragraph).unwrap().len(), 1);
}

#[test]
fn typing_after_a_ruby_goes_after_its_main_text_and_removing_keeps_it_as_text() {
    let mut preview = Preview::new().unwrap();
    for unit in "앞".encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    preview.insert_ruby(&ruby("본말", "덧말", false)).unwrap();
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞X"));
    assert_eq!(preview.editor.body_rubies(preview.version, paragraph).unwrap()[0].0.byte, "앞".len());
    preview.move_horizontal(Direction::Left, false);
    assert_eq!(preview.caret.byte, "앞".len());
    preview.change_ruby(None).unwrap();
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞본말X"));
    assert!(preview.ruby_at_caret().is_none());
}
