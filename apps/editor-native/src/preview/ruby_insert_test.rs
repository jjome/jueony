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
fn typing_right_before_a_ruby_goes_before_it_in_one_undo_step() {
    // Hangul 2024 (12-14): X typed right before the 덧말 in 앞漢字뒤 gives 앞X漢字뒤 with the
    // caret still before it; Y typed right after it gives 앞X漢字Y뒤.
    let (mut preview, paragraph) = ruby_between_words();
    let rubies = |preview: &Preview| preview.editor.body_rubies(preview.version, paragraph).unwrap().into_iter().map(|(at, _)| at.byte).collect::<Vec<_>>();
    preview.move_horizontal(Direction::Left, false);
    preview.move_horizontal(Direction::Left, false);
    assert_eq!(preview.caret_ruby_side(), Some(false));
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞X뒤"));
    assert_eq!(rubies(&preview), ["앞X".len()]);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), ("앞X".len(), Some(false)));
    let before = preview.displayed_caret_at(preview.caret.byte, true).unwrap();
    let (left, _) = preview.editor.ruby_caret_sides(preview.version, preview.caret).unwrap().unwrap();
    assert!((before.x - left.x).abs() < 0.5, "drawn before the 본말: {before:?} {left:?}");
    // One undo takes the character back and leaves the 덧말 where it was.
    preview.restore_history(false);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞뒤"));
    assert_eq!(rubies(&preview), ["앞".len()]);
    preview.restore_history(true);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞X뒤"));
    assert_eq!(rubies(&preview), ["앞X".len()]);
    // Right after it, typing goes after it.
    assert!(preview.place_caret_beside_ruby(jueony_editor_native::TextPosition { paragraph, byte: "앞X".len() }, true));
    preview.committed_unit(u16::from(b'Y'));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞XY뒤"));
    assert_eq!(rubies(&preview), ["앞X".len()]);
    assert_eq!(preview.caret.byte, "앞XY".len());
}

#[test]
fn clicking_on_a_ruby_puts_the_caret_on_the_clicked_side() {
    let (mut preview, paragraph) = ruby_between_words();
    let at = jueony_editor_native::TextPosition { paragraph, byte: "앞".len() };
    let (before, after) = preview.editor.ruby_caret_sides(preview.version, at).unwrap().unwrap();
    let y = before.y + before.height / 2.0;
    let click = |preview: &mut Preview, x: f64| {
        preview.begin_text_drag(x, y).expect("a body click");
        (preview.caret.byte, preview.caret_ruby_side())
    };
    let width = after.x - before.x;
    assert_eq!(click(&mut preview, before.x + width * 0.25), (at.byte, Some(false)), "left half of the 본말");
    assert_eq!(click(&mut preview, before.x + width * 0.75), (at.byte, Some(true)), "right half of the 본말");
    assert_eq!(click(&mut preview, before.x - 2.0), (at.byte, Some(false)), "right half of 앞");
    assert_eq!(click(&mut preview, after.x + 2.0), (at.byte, Some(true)), "left half of 뒤");
    // Typing after the click goes on that side.
    preview.committed_unit(u16::from(b'Y'));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞Y뒤"));
    assert_eq!(preview.editor.body_rubies(preview.version, paragraph).unwrap()[0].0.byte, "앞".len());
    click(&mut preview, before.x + width * 0.25);
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞XY뒤"));
    assert_eq!(preview.editor.body_rubies(preview.version, paragraph).unwrap()[0].0.byte, "앞X".len());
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
