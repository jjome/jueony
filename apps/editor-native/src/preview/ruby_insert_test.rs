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

/// "앞" + 덧말(본말 "漢字") + "뒤" with the caret at the end, as Hangul's 12-14 measurement typed it.
fn ruby_between_words() -> (Preview, jueony_editor_native::Paragraph) {
    let mut preview = Preview::new().unwrap();
    for unit in "앞".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.insert_ruby(&ruby("漢字", "한자", false)).unwrap();
    assert_eq!(preview.caret_ruby_side(), Some(true), "Hangul leaves the caret after the 덧말 it puts in");
    for unit in "뒤".encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    (preview, paragraph)
}

#[test]
fn arrows_cross_a_ruby_in_two_steps_and_the_caret_is_drawn_on_its_side() {
    let (mut preview, paragraph) = ruby_between_words();
    let at = "앞".len();
    assert_eq!(preview.caret_ruby_side(), None);
    // ← from after 뒤: right after the 덧말; ← again: right before it, at the same position.
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (at, Some(true)));
    let after = preview.displayed_caret_at(at, true).unwrap();
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (at, Some(false)));
    let before = preview.displayed_caret_at(at, true).unwrap();
    assert!(after.x > before.x + 10.0, "the 본말 lies between {before:?} and {after:?}");
    assert_eq!(preview.ruby_to_delete(false), Some(preview.caret), "Delete right before it takes it");
    assert_eq!(preview.ruby_to_delete(true), None, "Backspace before it takes 앞");
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (0, None));
    // → arrives before it, then steps over it, then on past 뒤.
    preview.move_horizontal(Direction::Right, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (at, Some(false)));
    preview.move_horizontal(Direction::Right, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (at, Some(true)));
    assert_eq!(preview.ruby_to_delete(true), Some(preview.caret), "Backspace right after it takes it");
    assert_eq!(preview.ruby_to_delete(false), None, "Delete after it takes 뒤");
    preview.move_horizontal(Direction::Right, false);
    assert_eq!(preview.caret.byte, "앞뒤".len());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞뒤"));
}

#[test]
fn deleting_beside_a_ruby_takes_its_main_text_too_in_one_undo_step() {
    let (mut preview, paragraph) = ruby_between_words();
    preview.move_horizontal(Direction::Left, false);
    // 고치기 from here finds the 덧말 right before the caret.
    let target = preview.modify_target().unwrap();
    assert_eq!((target.kind, target.at.byte), (jueony_editor_native::ModifyKind::Ruby, "앞".len()));
    preview.delete_ruby_at_caret().unwrap();
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞뒤"));
    assert!(preview.editor.body_rubies(preview.version, paragraph).unwrap().is_empty());
    assert_eq!(preview.caret.byte, "앞".len());
    assert_eq!(preview.caret_ruby_side(), None);
    assert!(preview.modify_target().is_none(), "nothing is left for 고치기");
    preview.restore_history(false);
    assert_eq!(preview.editor.body_rubies(preview.version, paragraph).unwrap()[0].1, ruby("漢字", "한자", false));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞뒤"));
}

#[test]
fn delete_before_a_joined_contents_mark_removes_only_the_mark() {
    let mut preview = Preview::new().unwrap();
    for unit in "가나다".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.committed_unit(13);
    for unit in "라마바".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.mark_contents(false).unwrap();
    // BackSpace at the start of the marked paragraph joins it; the mark stays where it began,
    // right after the caret.
    preview.committed_unit(8);
    let paragraph = preview.caret.paragraph;
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("가나다라마바"));
    assert_eq!(preview.caret.byte, "가나다".len());
    assert_eq!(preview.contents_mark_to_delete(), Some(true));
    preview.remove_contents_mark_at_caret().unwrap();
    assert_eq!(preview.contents_mark_to_delete(), None);
    assert!(preview.editor.contents_marks(preview.version).unwrap().is_empty());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("가나다라마바"));
    preview.restore_history(false);
    assert_eq!(preview.editor.contents_marks(preview.version).unwrap().len(), 1);
}
