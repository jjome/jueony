//! 덧말 넣기 from the body: the selection becomes a real 덧말 in one undo step, as in Hangul 2024.

use jueony_editor_native::BodyRuby;

use super::Preview;
use crate::selection::Direction;

fn ruby(main: &str, text: &str, below: bool) -> BodyRuby {
    BodyRuby { main: main.into(), ruby: text.into(), below, style: 0 }
}

/// Hangul 2024 (12-14, a private COM instance): 덧말 넣기 works in a table cell, and the dialog's
/// 적용할 스타일 is stored with the 덧말 as its style ID.
#[test]
fn a_ruby_goes_into_a_table_cell_with_its_style_in_one_undo_step() {
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    let cell = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "앞".encode_utf16() {
        preview.committed_unit(unit);
    }
    let styles = preview.ruby_styles();
    assert_eq!(styles.first(), Some(&(0, "바탕글".to_owned())), "{styles:?}");
    assert!(styles.windows(2).all(|pair| pair[0].0 < pair[1].0), "{styles:?}");
    let styled = BodyRuby { style: 1, ..ruby("漢字", "한자", false) };
    preview.insert_ruby(&styled).unwrap();
    let at = preview.cell_focus.expect("the caret stays in the cell").caret;
    assert_eq!(at, jueony_editor_native::CellTextPosition { paragraph: cell, byte: "앞".len() });
    assert_eq!(preview.editor.cell_rubies(preview.version, cell).unwrap(), [(at, styled.clone())]);
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞"));
    assert_eq!(preview.ruby_at_caret(), Some(styled.clone()));
    // As in the body, the caret is after the 덧말 it put in: typing goes after it.
    assert_eq!(preview.caret_ruby_side(), Some(true));
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞X"));
    assert_eq!(preview.editor.cell_rubies(preview.version, cell).unwrap()[0].0.byte, "앞".len());
    assert_eq!(preview.cell_focus.unwrap().caret.byte, "앞X".len());
    assert_eq!(preview.ruby_at_caret(), None);
    // ← comes back after it, ← again goes before it, where typing goes in front of it.
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side()), ("앞".len(), Some(true)));
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side()), ("앞".len(), Some(false)));
    preview.committed_unit(u16::from(b'Y'));
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞YX"));
    assert_eq!(preview.editor.cell_rubies(preview.version, cell).unwrap()[0].0.byte, "앞Y".len());
    assert_eq!((preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side()), ("앞Y".len(), Some(false)));
    assert_eq!(preview.ruby_at_caret(), Some(styled.clone()));
    // 고치기 moves it under its 본말; 지우기 leaves the 본말 as text after the caret.
    preview.change_ruby(Some(&BodyRuby { below: true, ..styled.clone() })).unwrap();
    assert!(preview.ruby_at_caret().unwrap().below);
    preview.change_ruby(None).unwrap();
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞Y漢字X"));
    assert!(preview.editor.cell_rubies(preview.version, cell).unwrap().is_empty());
    // Each was one undo step.
    preview.restore_history(false);
    assert!(preview.editor.cell_rubies(preview.version, cell).unwrap()[0].1.below);
    preview.restore_history(false);
    preview.restore_history(false);
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞X"));
    preview.restore_history(false);
    preview.restore_history(false);
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞"));
    assert!(preview.editor.cell_rubies(preview.version, cell).unwrap().is_empty());
}

/// 12-15: the cell caret keeps its side of a 덧말 as the body caret does: ← and → cross it in two
/// steps and the caret is drawn on its side; Backspace right after and Delete right before it
/// are the window's question, whose 지움 takes it with its 본말 in one undo step.
#[test]
fn the_cell_caret_crosses_a_ruby_in_two_steps_as_in_the_body() {
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    let cell = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "앞뒤".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.move_horizontal(Direction::Left, false);
    preview.insert_ruby(&ruby("漢字", "한자", false)).unwrap();
    let at = "앞".len();
    let state = |preview: &Preview| (preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side());
    assert_eq!(state(&preview), (at, Some(true)));
    let here = preview.cell_focus.unwrap().caret;
    let (before, after) = preview.editor.cell_ruby_caret_sides(preview.version, here).unwrap().expect("both sides");
    assert!(after.x > before.x + 20.0, "{before:?} {after:?}");
    assert_eq!(preview.displayed_caret_at(at, false).unwrap().x, after.x);
    assert_eq!((preview.cell_ruby_to_delete(true), preview.cell_ruby_to_delete(false)), (Some(here), None));
    assert_eq!(preview.ruby_to_delete(true), None, "the body caret's question is not asked in a cell");
    // BackSpace right after it is left to the window's question.
    assert!(preview.committed_unit(8));
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞뒤"));
    assert_eq!(preview.editor.cell_rubies(preview.version, cell).unwrap().len(), 1);
    preview.move_horizontal(Direction::Left, false);
    assert_eq!(state(&preview), (at, Some(false)));
    assert_eq!(preview.displayed_caret_at(at, false).unwrap().x, before.x);
    assert_eq!((preview.cell_ruby_to_delete(true), preview.cell_ruby_to_delete(false)), (None, Some(here)));
    preview.move_horizontal(Direction::Left, false);
    assert_eq!(state(&preview), (0, None));
    preview.move_horizontal(Direction::Right, false);
    assert_eq!(state(&preview), (at, Some(false)));
    preview.move_horizontal(Direction::Right, false);
    assert_eq!(state(&preview), (at, Some(true)));
    preview.move_horizontal(Direction::Right, false);
    assert_eq!(state(&preview), (at + "뒤".len(), None));
    preview.move_horizontal(Direction::Left, false);
    assert_eq!(state(&preview), (at, Some(true)), "arriving from after it");
    // Before it, X goes in front; BackSpace takes the X back and the caret stays before it.
    preview.move_horizontal(Direction::Left, false);
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞X뒤"));
    assert_eq!(state(&preview), ("앞X".len(), Some(false)));
    preview.committed_unit(8);
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞뒤"));
    assert_eq!(state(&preview), (at, Some(false)));
    // 지움 takes the 덧말 and its 본말; one undo brings them back.
    preview.delete_ruby_at_caret().unwrap();
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞뒤"));
    assert!(preview.editor.cell_rubies(preview.version, cell).unwrap().is_empty());
    assert_eq!(state(&preview), (at, None));
    preview.restore_history(false);
    assert_eq!(preview.editor.cell_rubies(preview.version, cell).unwrap().len(), 1);
}

/// 두 번 누르기 on a 덧말 in a table cell finds it, as in the body, and leaves the cell caret at
/// it for 덧말 고치기 (12-16).
#[test]
fn double_clicking_a_cells_ruby_finds_it_for_modify() {
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    for unit in "앞뒤".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.move_horizontal(Direction::Left, false);
    preview.insert_ruby(&ruby("漢字", "한자", false)).unwrap();
    let here = preview.cell_focus.unwrap().caret;
    let (before, after) = preview.editor.cell_ruby_caret_sides(preview.version, here).unwrap().expect("both sides");
    let (middle, y) = ((before.x + after.x) / 2.0, before.y + before.height / 2.0);
    assert_eq!(preview.cell_ruby_at_point(middle, y), Some(here), "on the 본말");
    assert_eq!(preview.cell_ruby_at_point(middle, before.y - 2.0), None, "on the 덧말 over it, Hangul selects the word");
    assert_eq!(preview.cell_ruby_at_point(before.x - 4.0, y), None, "on 앞");
    assert_eq!(preview.cell_ruby_at_point(after.x + 4.0, y), None, "on 뒤");
    assert_eq!(preview.ruby_at_point(middle, y), None, "not a body 덧말");
    // From elsewhere in the cell the caret comes to the 덧말, where 덧말 고치기 finds it.
    preview.move_horizontal(Direction::Right, false);
    assert_eq!(preview.ruby_at_caret(), None);
    assert!(preview.place_cell_caret_beside_ruby(here, false));
    assert_eq!((preview.cell_focus.unwrap().caret, preview.caret_ruby_side()), (here, Some(false)));
    assert_eq!(preview.ruby_at_caret(), Some(ruby("漢字", "한자", false)));
    preview.change_ruby(Some(&ruby("漢字", "한자", true))).unwrap();
    assert!(preview.editor.cell_rubies(preview.version, here.paragraph).unwrap()[0].1.below);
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

/// Hangul 2024 (12-16, posted double clicks swept across 앞漢字뒤 in a private instance): 덧말
/// 편집 opens from a quarter of a character left of the 본말 to five eighths of a character
/// short of its right end; further right and on the text around it the word is selected.
#[test]
fn double_clicking_opens_modify_over_the_part_of_the_main_text_hangul_uses() {
    let (preview, paragraph) = ruby_between_words();
    let at = jueony_editor_native::TextPosition { paragraph, byte: "앞".len() };
    let (before, after) = preview.editor.ruby_caret_sides(preview.version, at).unwrap().unwrap();
    let (width, y) = (after.x - before.x, before.y + before.height / 2.0);
    for (share, opens) in [(-0.3, false), (-0.05, true), (0.25, true), (0.5, true), (0.65, true), (0.75, false), (0.95, false), (1.2, false)] {
        assert_eq!(preview.ruby_at_point(before.x + width * share, y).is_some(), opens, "{share} of the 본말 width");
    }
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

/// Hangul 2024 (12-15): Delete right before a 차례 숨기기 mark a join left inside a paragraph asks
/// "[차례 숨김] 을 지울까요?"; 지움 takes the mark and leaves the text, and one undo brings it back.
#[test]
fn delete_before_a_joined_hide_mark_removes_only_the_mark() {
    let mut preview = Preview::new().unwrap();
    for unit in "가나다".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.committed_unit(13);
    for unit in "라마바".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.mark_contents(true).unwrap();
    preview.committed_unit(8);
    let paragraph = preview.caret.paragraph;
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("가나다라마바"));
    assert_eq!(preview.caret.byte, "가나다".len());
    assert_eq!(preview.contents_mark_to_delete(), Some(false));
    preview.remove_contents_mark_at_caret().unwrap();
    assert_eq!(preview.contents_mark_to_delete(), None);
    assert!(preview.editor.contents_marks(preview.version).unwrap().is_empty());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("가나다라마바"));
    preview.restore_history(false);
    assert_eq!(preview.editor.contents_marks(preview.version).unwrap().len(), 1);
}

/// 하이퍼링크 고치기 (12-14, Hangul 2024): from inside the link, not after it; the text and the
/// address change in place as one undo step.
#[test]
fn modify_changes_a_link_in_place_as_one_undo_step() {
    use jueony_editor_native::{ModifyData, ModifyKind};
    let mut preview = Preview::new().unwrap();
    for unit in "앞 ".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.insert_hyperlink("링크글", "https://example.com/a").unwrap();
    let paragraph = preview.caret.paragraph;
    assert!(preview.modify_target().is_none(), "Hangul finds nothing right after a link");
    preview.move_horizontal(Direction::Left, false);
    let target = preview.modify_target().unwrap();
    assert_eq!((target.kind, target.at.byte), (ModifyKind::Hyperlink, "앞 ".len()));
    assert_eq!(preview.modify_data(target), Some(ModifyData::Hyperlink { text: "링크글".into(), uri: "https://example.com/a".into() }));
    let changed = ModifyData::Hyperlink { text: "새 링크".into(), uri: "https://example.org/b".into() };
    assert!(preview.set_modify_data(target, &changed).unwrap());
    assert!(!preview.set_modify_data(target, &changed).unwrap(), "the same values change nothing");
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 새 링크"));
    assert_eq!(preview.caret.byte, "앞 ".len());
    assert_eq!(preview.modify_data(target), Some(changed));
    preview.restore_history(false);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 링크글"));
    assert_eq!(preview.editor.body_hyperlinks(preview.version, paragraph).unwrap(),
        vec![("앞 ".len().."앞 링크글".len(), "https://example.com/a".to_owned())]);
}

/// 하이퍼링크 넣기 at a caret types the text and links it as one edit: one 되돌리기 takes both back
/// (12-16; the window test found the text staying behind after one undo).
#[test]
fn a_typed_link_goes_in_and_comes_out_as_one_undo_step() {
    let mut preview = Preview::new().unwrap();
    for unit in "앞 ".encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    let before = preview.version;
    preview.insert_hyperlink("링크글", "https://example.com/a").unwrap();
    assert_eq!(preview.version.revision, before.revision + 1);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 링크글"));
    assert_eq!(preview.editor.body_hyperlinks(preview.version, paragraph).unwrap(),
        vec![("앞 ".len().."앞 링크글".len(), "https://example.com/a".to_owned())]);
    assert_eq!(preview.caret.byte, "앞 링크글".len());
    preview.restore_history(false);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 "));
    assert!(preview.editor.body_hyperlinks(preview.version, paragraph).unwrap().is_empty());
    preview.restore_history(true);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 링크글"));
    assert_eq!(preview.editor.body_hyperlinks(preview.version, paragraph).unwrap().len(), 1);
}

/// 필드 입력 고치기 on a 누름틀: its guide, memo and name change in place as one undo step.
#[test]
fn modify_changes_a_click_here_field_in_place() {
    use jueony_editor_native::{ModifyData, ModifyKind};
    let mut preview = Preview::new().unwrap();
    preview.insert_input_field("안내").unwrap();
    let target = preview.modify_target().unwrap();
    assert_eq!(target.kind, ModifyKind::ClickHere);
    let Some(ModifyData::ClickHere { guide, editable, .. }) = preview.modify_data(target) else { panic!("not a 누름틀") };
    assert_eq!(guide, "안내");
    let changed = ModifyData::ClickHere { guide: "새 안내".into(), memo: "메모".into(), name: "이름".into(), editable: !editable };
    assert!(preview.set_modify_data(target, &changed).unwrap());
    assert_eq!(preview.modify_data(target), Some(changed));
    preview.restore_history(false);
    assert!(matches!(preview.modify_data(target), Some(ModifyData::ClickHere { guide, .. }) if guide == "안내"));
}
/// 고치기 on a 날짜/시간 코드 (Hangul 2024, 12-14): from right before it, not right after it; 설정
/// with another row changes its format in place and 문자열로 넣기 leaves its date as text, each
/// as one undo step.
#[test]
fn modify_changes_a_date_code_in_place_or_leaves_its_date_as_text() {
    use jueony_editor_native::{FieldInputSpec, ModifyData, ModifyKind, TextPosition};
    let mut preview = Preview::new().unwrap();
    for unit in "앞 ".encode_utf16() {
        preview.committed_unit(unit);
    }
    let code = FieldInputSpec::Date { command: r"\:1년 2월 3일;0;".into(), format: "YYYY년 M월 D일".into(), shown: "2026년 12월 14일".into() };
    preview.insert_field_input(&code, false).unwrap();
    let paragraph = preview.caret.paragraph;
    assert!(preview.modify_target().is_none(), "Hangul finds nothing right after a field");
    let start = TextPosition { paragraph, byte: "앞 ".len() };
    assert!(preview.place_body_caret(start));
    let target = preview.modify_target().unwrap();
    assert_eq!((target.kind, target.at), (ModifyKind::FieldInput, start));
    assert_eq!(preview.modify_data(target), Some(ModifyData::Field { field: code.clone(), editable: false }));
    let changed = ModifyData::Field {
        field: FieldInputSpec::Date { command: r"\:1. 2. 3.;0;".into(), format: "YYYY. M. D.".into(), shown: "2026. 12. 14.".into() },
        editable: false,
    };
    assert!(preview.set_modify_data(target, &changed).unwrap());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 2026. 12. 14."));
    assert_eq!(preview.modify_data(target), Some(changed));
    preview.restore_history(false);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 2026년 12월 14일"));
    assert!(preview.place_body_caret(start));
    let target = preview.modify_target().unwrap();
    assert!(preview.set_modify_data(target, &ModifyData::DateText { text: "2026. 12. 14.".into() }).unwrap());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞 2026. 12. 14."));
    assert_eq!(preview.caret.byte, "앞 2026. 12. 14.".len());
    assert!(preview.modify_target().is_none(), "no code is left");
    preview.restore_history(false);
    assert!(preview.place_body_caret(start));
    assert_eq!(preview.modify_target().map(|found| found.kind), Some(ModifyKind::FieldInput));
}

/// 고치기 in an HWP Hangul 2024 saved (12-16). The engine cannot write that file's section again
/// byte for byte from its model, and 고치기 used to answer "그 내용을 적용할 수 없습니다" there. The
/// wrapper now writes only the field's paragraph into the stored records: each 고치기 is one undo
/// step and the saved HWP opens with the change.
#[test]
fn modify_changes_fields_of_an_hwp_hangul_saved_as_one_undo_each() {
    use jueony_editor_native::{DocumentFormat, FieldInputSpec, ModifyData, ModifyKind, Paragraph, TextPosition};
    const HWP: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-modify-fields.hwp");
    let mut preview = Preview::new().unwrap();
    preview.version = preview.editor.open_document(HWP).unwrap();
    let paragraph = |index: usize| Paragraph { section: 0, index };
    let cases = [
        (1, "요약 ", ModifyKind::FieldInput,
            ModifyData::Field { field: FieldInputSpec::Summary { command: "$author".into(), shown: "지은이".into() }, editable: true }, "요약 지은이 끝"),
        (4, "참조 ", ModifyKind::CrossReference,
            ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into(), link: false, open: 0 }, "참조 갈피1 끝"),
        (5, "머지 ", ModifyKind::MailMerge, ModifyData::MailMerge { name: "성명".into() }, "머지 {{성명}} 끝"),
        (0, "날짜 ", ModifyKind::FieldInput, ModifyData::DateText { text: "2026. 12. 14.".into() }, "날짜 2026. 12. 14. 끝"),
    ];
    for (index, lead, kind, data, text) in cases {
        let before = preview.editor.paragraph(preview.version, paragraph(index)).unwrap().to_owned();
        assert!(preview.place_body_caret(TextPosition { paragraph: paragraph(index), byte: lead.len() }), "{data:?}");
        let target = preview.modify_target().unwrap();
        assert_eq!(target.kind, kind, "{data:?}");
        assert!(preview.set_modify_data(target, &data).unwrap(), "{data:?}");
        assert_eq!(preview.editor.paragraph(preview.version, paragraph(index)), Ok(text), "{data:?}");
        let saved = preview.editor.encode_document(preview.version, DocumentFormat::Hwp).unwrap();
        let mut reopened = Preview::new().unwrap();
        reopened.version = reopened.editor.open_document(&saved).unwrap();
        assert_eq!(reopened.editor.paragraph(reopened.version, paragraph(index)), Ok(text), "{data:?}: saved as HWP");
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, paragraph(index)), Ok(before.as_str()), "{data:?}: one undo");
    }
}

/// 책갈피 이름 바꾸기 (Hangul 2024, 12-15): 고치기 on a 책갈피 renames it in place as one undo
/// step, keeping the spaces typed; an empty name changes nothing.
#[test]
fn modify_renames_a_bookmark_as_one_undo_step() {
    use jueony_editor_native::{ModifyData, ModifyKind};
    let mut preview = Preview::new().unwrap();
    for unit in "앞뒤".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.move_horizontal(Direction::Left, false);
    let (_, at) = preview.body_insertion().unwrap();
    let owner = preview.bookmark_navigation_owner();
    preview.add_body_bookmark(owner, at, "갈피1").unwrap();
    let target = preview.modify_target().expect("the 책갈피 right at the caret");
    assert_eq!((target.kind, target.at), (ModifyKind::Bookmark, at));
    let named = |name: &str| ModifyData::Bookmark { name: name.into(), others: Vec::new() };
    assert_eq!(preview.modify_data(target), Some(named("갈피1")));
    assert!(preview.set_modify_data(target, &named("")).is_err(), "확인 is off for an empty name");
    assert!(preview.set_modify_data(target, &named(" 새 갈피 ")).unwrap());
    assert!(!preview.set_modify_data(target, &named(" 새 갈피 ")).unwrap(), "the same name changes nothing");
    assert_eq!(preview.modify_data(target), Some(named(" 새 갈피 ")));
    assert_eq!(preview.editor.paragraph(preview.version, at.paragraph), Ok("앞뒤"));
    let names: Vec<String> = preview.editor.body_bookmarks(preview.version).unwrap().into_iter().map(|mark| mark.name).collect();
    assert_eq!(names, [" 새 갈피 ".to_owned()]);
    preview.restore_history(false);
    assert_eq!(preview.modify_data(target), Some(named("갈피1")), "one undo step");
}

/// 숨은 설명 고치기 (Hangul 2024, 12-15): Hangul opens the comment's own editing screen with the
/// caret at its start and keeps what is not retyped. Jueony's text window changes the comment's
/// paragraphs the same way: the text that stays keeps its 글자 모양 and 문단 모양, a comment
/// holding a table opens too and keeps the table, and each 고치기 is one undo step.
#[test]
fn modify_changes_a_hidden_comment_in_its_own_paragraphs_as_one_undo_step() {
    use jueony_editor_native::{ModifyData, ModifyKind, Paragraph, TextPosition};
    let mut preview = Preview::new().unwrap();
    preview.version = preview.editor.open_document(
        include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment.hwpx"),
    ).unwrap();
    let comment = |text: &str, objects: usize| ModifyData::HiddenComment { text: text.into(), objects };
    let first = Paragraph { section: 0, index: 0 };
    assert_eq!(preview.editor.paragraph(preview.version, first), Ok("설명  뒤끝"));
    assert!(preview.place_body_caret(TextPosition { paragraph: first, byte: "설명  뒤끝".len() }));
    let target = preview.modify_target().unwrap();
    assert_eq!(target.kind, ModifyKind::HiddenComment);
    assert_eq!(preview.modify_data(target), Some(comment("더첫줄굵게\n둘째줄", 0)));
    let changed = comment("고친 더첫줄굵게\n둘째줄\n셋째 줄", 0);
    assert!(preview.set_modify_data(target, &changed).unwrap());
    assert!(!preview.set_modify_data(target, &changed).unwrap(), "the same text changes nothing");
    assert_eq!(preview.modify_data(target), Some(changed));
    assert_eq!(preview.editor.paragraph(preview.version, first), Ok("설명  뒤끝"));
    preview.restore_history(false);
    assert_eq!(preview.modify_data(target), Some(comment("더첫줄굵게\n둘째줄", 0)), "one undo step");
    // The comment that holds a table: its text changes and the table is still counted.
    let third = Paragraph { section: 0, index: 2 };
    assert!(preview.place_body_caret(TextPosition { paragraph: third, byte: "표설명 ".len() }));
    let target = preview.modify_target().unwrap();
    assert_eq!(target.kind, ModifyKind::HiddenComment);
    assert_eq!(preview.modify_data(target), Some(comment("표 앞글\n\n", 1)));
    let changed = comment("표 앞 글\n\n아래 줄", 1);
    assert!(preview.set_modify_data(target, &changed).unwrap());
    assert_eq!(preview.modify_data(target), Some(changed));
    assert!(preview.set_modify_data(target, &comment("표 앞글\u{1}", 1)).is_err(), "a control code is refused");
    preview.restore_history(false);
    assert_eq!(preview.modify_data(target), Some(comment("표 앞글\n\n", 1)), "one undo step");
    // The window says the table stays.
    assert!(crate::story_dialog::hidden_comment_label(1).contains("표·개체 1개"));
    assert!(!crate::story_dialog::hidden_comment_label(0).contains("개체"));
}

/// 숨은 설명's editing screen (Hangul 2024, 12-15 and 12-17): 고치기 opens the comment's paragraphs
/// as a document of their own with the caret before the first letter; letters typed and made
/// bold and a paragraph divided there go back into the comment on 닫기 as one undo step of the
/// document, in Hangul's HWPX and HWP. A screen left unchanged has nothing to put back.
#[test]
fn the_hidden_comment_screen_edits_its_paragraphs_and_closes_as_one_undo_step() {
    use jueony_editor_native::{FontWeight, ModifyData, ModifyKind, Paragraph, TextPosition};
    let comment = |text: &str, objects: usize| ModifyData::HiddenComment { text: text.into(), objects };
    let sources: [&[u8]; 2] = [
        include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment.hwpx"),
        include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment.hwp"),
    ];
    let first = Paragraph { section: 0, index: 0 };
    let second = Paragraph { section: 0, index: 1 };
    let at = |paragraph: Paragraph, byte: usize| TextPosition { paragraph, byte };
    for (index, bytes) in sources.into_iter().enumerate() {
        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.open_document(bytes).unwrap();
        assert!(preview.place_body_caret(at(first, "설명  뒤끝".len())));
        let target = preview.modify_target().unwrap();
        assert_eq!(target.kind, ModifyKind::HiddenComment);
        let mut screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story(target).unwrap()).unwrap();
        assert_eq!(screen.caret, at(first, 0), "{index}: the caret before the first letter");
        assert_eq!(screen.editor.paragraph(screen.version, first), Ok("더첫줄굵게"), "{index}");
        assert_eq!(screen.editor.paragraph(screen.version, second), Ok("둘째줄"), "{index}");
        assert_eq!(screen.hidden_comment_screen_story(), Ok(None), "{index}: nothing to put back yet");
        for unit in "새 ".encode_utf16() {
            assert!(screen.committed_unit(unit), "{index}");
        }
        assert!(screen.set_body_selection(at(first, "새".len()), at(first, 0), true).is_some(), "{index}");
        screen.toggle_character_format(super::CharacterCommand::Bold);
        assert_eq!(screen.editor.body_character_format_at(screen.version, at(first, 0)).unwrap().weight, FontWeight::Bold, "{index}");
        assert!(screen.place_body_caret(at(second, "둘째".len())), "{index}");
        assert!(screen.committed_unit(13), "{index}: Enter divides the paragraph");
        let edited = screen.hidden_comment_screen_story().unwrap().expect("what was edited");
        let before = preview.version;
        preview.set_hidden_comment_story(target, &edited).unwrap();
        assert_ne!(preview.version, before, "{index}");
        assert_eq!(preview.modify_data(target), Some(comment("새 더첫줄굵게\n둘째\n줄", 0)), "{index}");
        assert_eq!(preview.caret, target.at, "{index}: the caret at the comment");
        assert_eq!(preview.editor.paragraph(preview.version, first), Ok("설명  뒤끝"), "{index}");
        preview.restore_history(false);
        assert_eq!(preview.modify_data(target), Some(comment("더첫줄굵게\n둘째줄", 0)), "{index}: one undo step");
        // The comment holding a table opens on the screen too, the table with it.
        let third = Paragraph { section: 0, index: 2 };
        assert!(preview.place_body_caret(at(third, "표설명 ".len())));
        let table = preview.modify_target().unwrap();
        let screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story(table).unwrap()).unwrap();
        assert_eq!(screen.editor.paragraph(screen.version, first), Ok("표 앞글"), "{index}");
        assert_eq!(screen.hidden_comment_screen_story(), Ok(None), "{index}");
    }
}

/// 입력 > 주석 > 숨은 설명 (Hangul 2024 `Comment`, 12-17): a new, empty comment goes in at the
/// body caret as one undo step and opens on the editing screen with the caret on its empty
/// paragraph; what is typed there goes into the comment on 닫기, and the screen's own steps undo
/// one by one (a run of typing is one), as Hangul undoes them on the screen; undoing the
/// insertion takes the comment away. In a table cell it is refused.
#[test]
fn a_new_hidden_comment_opens_on_its_screen_and_undoes_step_by_step() {
    use jueony_editor_native::{ModifyData, ModifyKind, Paragraph, TextPosition};
    let comment = |text: &str| ModifyData::HiddenComment { text: text.into(), objects: 0 };
    let sources: [&[u8]; 2] = [
        include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment.hwpx"),
        include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment.hwp"),
    ];
    let first = Paragraph { section: 0, index: 0 };
    let second = Paragraph { section: 0, index: 1 };
    let at = |paragraph: Paragraph, byte: usize| TextPosition { paragraph, byte };
    for (index, bytes) in sources.into_iter().enumerate() {
        let mut preview = Preview::new().unwrap();
        preview.version = preview.editor.open_document(bytes).unwrap();
        let text = preview.editor.paragraph(preview.version, second).unwrap().to_owned();
        assert!(preview.place_body_caret(at(second, text.len())), "{index}");
        let target = preview.insert_hidden_comment().unwrap_or_else(|error| panic!("{index}: {error:?}"));
        assert_eq!((target.kind, target.at), (ModifyKind::HiddenComment, at(second, text.len())), "{index}");
        assert_eq!(preview.modify_data(target), Some(comment("")), "{index}");
        assert_eq!(preview.caret, target.at, "{index}: the caret stays at the comment");
        assert_eq!(preview.editor.paragraph(preview.version, second), Ok(text.as_str()), "{index}");
        // Its screen: one empty paragraph, the caret on it.
        let mut screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story(target).unwrap()).unwrap();
        assert_eq!(screen.caret, at(first, 0), "{index}");
        assert_eq!(screen.editor.paragraph(screen.version, first), Ok(""), "{index}");
        for unit in "가나".encode_utf16() {
            assert!(screen.committed_unit(unit), "{index}");
        }
        assert!(screen.committed_unit(13), "{index}: Enter");
        for unit in "다".encode_utf16() {
            assert!(screen.committed_unit(unit), "{index}");
        }
        let edited = screen.hidden_comment_screen_story().unwrap().expect("what was typed");
        preview.set_hidden_comment_story(target, &edited).unwrap();
        assert_eq!(preview.modify_data(target), Some(comment("가나\n다")), "{index}");
        // Undoing 닫기 gives the comment back as it was; the screen undoes its own steps.
        let closed = preview.version;
        preview.restore_history(false);
        assert_ne!(preview.version, closed, "{index}");
        assert_eq!(preview.modify_data(target), Some(comment("")), "{index}");
        let mut steps = Vec::new();
        while screen.history_menu_availability().0 {
            screen.restore_history(false);
            steps.push(screen.editor.paragraph(screen.version, first).unwrap().to_owned());
            assert!(steps.len() < 10, "{index}: {steps:?}");
        }
        assert_eq!(steps.last().map(String::as_str), Some(""), "{index}: {steps:?}");
        assert!(steps.len() >= 2, "{index}: Enter and the typing are steps of their own: {steps:?}");
        assert_eq!(screen.hidden_comment_screen_story(), Ok(None), "{index}: nothing is left to put back");
        // Then the document's undo takes the new comment away.
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph(preview.version, second), Ok(text.as_str()), "{index}");
        assert_ne!(preview.modify_target().map(|found| (found.kind, found.at)), Some((ModifyKind::HiddenComment, target.at)), "{index}");
    }
}

/// 고치기 of the 색인 표시 and 숨은 설명 in an HWP Hangul 2024 saved (12-16): both change as one
/// undo step each, where Jueony used to say the change could not be applied.
#[test]
fn modify_changes_an_index_mark_and_a_hidden_comment_of_an_hwp_hangul_saved() {
    use jueony_editor_native::{ModifyData, ModifyKind, Paragraph, TextPosition};
    let mut preview = Preview::new().unwrap();
    preview.version = preview.editor.open_document(
        include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-comment-index.hwp"),
    ).unwrap();
    let mark = |first: &str, second: &str| ModifyData::IndexMark { first: first.into(), second: second.into() };
    let first = Paragraph { section: 0, index: 0 };
    assert!(preview.place_body_caret(TextPosition { paragraph: first, byte: "색인 ".len() }));
    let target = preview.modify_target().unwrap();
    assert_eq!(target.kind, ModifyKind::IndexMark);
    assert_eq!(preview.modify_data(target), Some(mark("첫낱말", "둘낱말")));
    assert!(preview.set_modify_data(target, &mark("고친낱말", "")).unwrap());
    assert_eq!(preview.modify_data(target), Some(mark("고친낱말", "")));
    let second = Paragraph { section: 0, index: 1 };
    assert!(preview.place_body_caret(TextPosition { paragraph: second, byte: "설명 ".len() }));
    let comment = preview.modify_target().unwrap();
    assert_eq!(comment.kind, ModifyKind::HiddenComment);
    let changed = ModifyData::HiddenComment { text: "고친 글\n둘째 줄".into(), objects: 0 };
    assert!(preview.set_modify_data(comment, &changed).unwrap());
    assert_eq!(preview.modify_data(comment), Some(changed));
    assert_eq!(preview.editor.paragraph(preview.version, second), Ok("설명  뒤"));
    preview.restore_history(false);
    assert_eq!(preview.modify_data(comment), Some(ModifyData::HiddenComment { text: "숨은 글\n둘째 줄".into(), objects: 0 }), "one undo step");
    preview.restore_history(false);
    assert_eq!(preview.modify_data(target), Some(mark("첫낱말", "둘낱말")), "one undo step");
}

/// Delete right before a 색인 표시 or 숨은 설명 (Hangul 2024, 12-17: "[색인 표시] 를 지울까요?",
/// "[숨은 설명] 을 지울까요?", 지움 takes it away) and the 숨은 설명 window's 숨은 설명 지우기: the
/// control goes, the text around it stays, and each is one undo step, in an HWP Hangul saved.
#[test]
fn delete_takes_an_index_mark_and_a_hidden_comment_away_as_one_undo_step_each() {
    use jueony_editor_native::{ModifyData, ModifyKind, Paragraph, TextPosition};
    use crate::story_dialog::{HiddenCommentEdit, hidden_comment_outcome};
    let mut preview = Preview::new().unwrap();
    preview.version = preview.editor.open_document(
        include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-comment-index.hwp"),
    ).unwrap();
    let first = Paragraph { section: 0, index: 0 };
    let at = |paragraph: Paragraph, byte: usize| TextPosition { paragraph, byte };
    // Only right before the mark: not a letter earlier, not after the blank behind it.
    for byte in ["색인".len(), "색인  ".len()] {
        assert!(preview.place_body_caret(at(first, byte)));
        assert_eq!(preview.marked_control_to_delete(), None, "{byte}");
    }
    assert!(preview.place_body_caret(at(first, "색인 ".len())));
    let mark = preview.marked_control_to_delete().expect("the 색인 표시 right after the caret");
    assert_eq!((mark.kind, mark.at), (ModifyKind::IndexMark, at(first, "색인 ".len())));
    preview.delete_marked_control(mark).unwrap();
    assert_eq!(preview.editor.paragraph(preview.version, first), Ok("색인  뒤"));
    assert_eq!(preview.caret, mark.at);
    assert_eq!(preview.marked_control_to_delete(), None);
    assert_eq!(preview.modify_target(), None, "no control is left before the caret");
    let second = Paragraph { section: 0, index: 1 };
    assert!(preview.place_body_caret(at(second, "설명 ".len())));
    let comment = preview.marked_control_to_delete().expect("the 숨은 설명 right after the caret");
    assert_eq!(comment.kind, ModifyKind::HiddenComment);
    preview.delete_marked_control(comment).unwrap();
    assert_eq!(preview.editor.paragraph(preview.version, second), Ok("설명  뒤"));
    assert_ne!(preview.modify_target().map(|target| target.kind), Some(ModifyKind::HiddenComment));
    preview.restore_history(false);
    assert_eq!(preview.modify_data(comment), Some(ModifyData::HiddenComment { text: "숨은 글\n둘째 줄".into(), objects: 0 }), "one undo step");
    preview.restore_history(false);
    assert_eq!(preview.modify_data(mark), Some(ModifyData::IndexMark { first: "첫낱말".into(), second: "둘낱말".into() }), "one undo step");
    // The 숨은 설명 window: 숨은 설명 지우기 wins over the text; 닫기 gives the text, a line a paragraph.
    assert_eq!(hidden_comment_outcome(Some("글".into()), true), Some(HiddenCommentEdit::Remove));
    assert_eq!(hidden_comment_outcome(Some("첫\r\n둘".into()), false), Some(HiddenCommentEdit::Change("첫\n둘".into())));
    assert_eq!(hidden_comment_outcome(None, false), None);
}

/// 글자 겹치기's 넣기 (Hangul 2024, 12-15): a real control goes in at the body caret as one undo
/// step, typing goes on after it, 고치기 finds it with its values, and Backspace right after it
/// takes it away.
#[test]
fn a_char_overlap_goes_in_as_a_control_and_is_modified_and_removed() {
    use jueony_editor_native::{ModifyData, ModifyKind};
    let mut preview = Preview::new().unwrap();
    for unit in "앞".encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    let at = preview.caret;
    preview.insert_char_overlap("가나", 7, 2, true).unwrap();
    assert_eq!(preview.caret, at);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞"));
    assert_eq!(preview.editor.body_char_overlaps(preview.version, paragraph).unwrap(), [at]);
    assert_eq!(preview.char_overlap_to_delete(true), Some(at));
    let target = preview.modify_target().expect("고치기 finds the 글자 겹치기");
    assert_eq!(target.kind, ModifyKind::CharOverlap);
    assert_eq!(preview.modify_data(target), Some(ModifyData::CharOverlap { chars: "가나".into(), shape: 7, size: 2, inside: true }));
    // Typing goes on after it; the caret is no longer right after it.
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞X"));
    assert_eq!(preview.char_overlap_to_delete(true), None);
    preview.restore_history(false);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞"));
    // Backspace right after it removes it; one undo brings it back, another takes the insert back.
    preview.delete_char_overlap_at_caret().unwrap();
    assert!(preview.editor.body_char_overlaps(preview.version, paragraph).unwrap().is_empty());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞"));
    preview.restore_history(false);
    assert_eq!(preview.editor.body_char_overlaps(preview.version, paragraph).unwrap(), [at]);
    preview.restore_history(false);
    assert!(preview.editor.body_char_overlaps(preview.version, paragraph).unwrap().is_empty());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞"));
    // What cannot be stored is refused.
    assert!(preview.insert_char_overlap("가 나", 1, -3, false).is_err());
    assert!(preview.insert_char_overlap("가", 14, -3, false).is_err());
}

/// 글자 겹치기's 넣기 in a table cell (Hangul 2024, 12-16: a control in the cell paragraph, stored
/// and drawn as in the body): it goes in at the cell caret as one undo step, typing goes on after
/// it and Backspace right after it takes it away; the header, note and text box ways are the
/// engine's (`char_overlap_story` tests).
#[test]
fn a_char_overlap_goes_into_a_table_cell_and_out_again() {
    use jueony_editor_native::{ModifyData, StoryParagraph};
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    let cell = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "앞".encode_utf16() {
        preview.committed_unit(unit);
    }
    let story = StoryParagraph::Cell(cell);
    preview.insert_char_overlap("12", 1, -3, false).unwrap();
    let at = jueony_editor_native::CellTextPosition { paragraph: cell, byte: "앞".len() };
    assert_eq!(preview.cell_focus.expect("the caret stays in the cell").caret, at);
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞"));
    let circle = ModifyData::CharOverlap { chars: "12".into(), shape: 1, size: -3, inside: false };
    assert_eq!(preview.editor.story_char_overlaps(preview.version, story).unwrap(), [("앞".len(), circle.clone())]);
    assert_eq!(preview.cell_char_overlap_to_delete(true), Some(at));
    // Typing goes on after it.
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞X"));
    assert_eq!(preview.editor.story_char_overlaps(preview.version, story).unwrap(), [("앞".len(), circle.clone())]);
    assert_eq!(preview.cell_char_overlap_to_delete(true), None);
    preview.restore_history(false);
    let version = preview.version;
    preview.publish_cell_caret(version, at);
    // Backspace right after it removes it; undo brings it back.
    preview.delete_char_overlap_at_caret().unwrap();
    assert!(preview.editor.story_char_overlaps(preview.version, story).unwrap().is_empty());
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞"));
    preview.restore_history(false);
    assert_eq!(preview.editor.story_char_overlaps(preview.version, story).unwrap(), [("앞".len(), circle)]);
    // What cannot be stored is refused.
    assert!(preview.insert_char_overlap("가 나", 1, -3, false).is_err());
}

/// Hangul 2024 (12-16, a private COM instance, 앞⑫뒤): the caret stops in front of the 글자 겹치기
/// and after it, X typed in front of it gives 앞X⑫뒤 with the caret still in front, Backspace
/// after it and Delete in front of it meet it (Hangul asks "[글자 겹치기] 를 지울까요?"), and
/// Backspace in front of it takes 앞.
#[test]
fn the_caret_stands_on_each_side_of_a_char_overlap_and_types_in_front_of_it() {
    let mut preview = Preview::new().unwrap();
    for unit in "앞뒤".encode_utf16() {
        preview.committed_unit(unit);
    }
    let paragraph = preview.caret.paragraph;
    preview.move_horizontal(Direction::Left, false);
    let at = "앞".len();
    preview.insert_char_overlap("12", 1, -3, false).unwrap();
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (at, Some(true)));
    assert!(!preview.caret_beside_ruby(), "no 덧말 menu items");
    let after = preview.displayed_caret_at(at, true).unwrap();
    assert_eq!((preview.char_overlap_to_delete(true), preview.char_overlap_to_delete(false)), (Some(preview.caret), None));
    // ← stays at the same position, in front of it; ← again goes before 앞.
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (at, Some(false)));
    let before = preview.displayed_caret_at(at, true).unwrap();
    assert!(after.x - before.x > 8.0, "the 글자 겹치기 lies between {before:?} and {after:?}");
    assert_eq!((preview.char_overlap_to_delete(true), preview.char_overlap_to_delete(false)), (None, Some(preview.caret)));
    assert_eq!(preview.ruby_to_delete(false), None, "no 덧말 question");
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (0, None));
    preview.move_horizontal(Direction::Right, false);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), (at, Some(false)));
    // Typing there goes in front of it, the caret staying in front; one undo takes it back.
    preview.committed_unit(u16::from(b'X'));
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞X뒤"));
    assert_eq!(preview.editor.body_char_overlaps(preview.version, paragraph).unwrap(), [jueony_editor_native::TextPosition { paragraph, byte: "앞X".len() }]);
    assert_eq!((preview.caret.byte, preview.caret_ruby_side()), ("앞X".len(), Some(false)));
    preview.restore_history(false);
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞뒤"));
    assert_eq!(preview.editor.body_char_overlaps(preview.version, paragraph).unwrap(), [jueony_editor_native::TextPosition { paragraph, byte: at }]);
    // 지움 in front of it takes it away and leaves the text.
    preview.place_body_caret(jueony_editor_native::TextPosition { paragraph, byte: at });
    preview.move_horizontal(Direction::Left, false);
    assert_eq!(preview.char_overlap_to_delete(false), Some(preview.caret));
    preview.delete_char_overlap_at_caret().unwrap();
    assert!(preview.editor.body_char_overlaps(preview.version, paragraph).unwrap().is_empty());
    assert_eq!(preview.editor.paragraph(preview.version, paragraph), Ok("앞뒤"));
}

/// The cell caret has the same two sides of a 글자 겹치기 (12-16).
#[test]
fn the_cell_caret_types_in_front_of_a_char_overlap() {
    use jueony_editor_native::StoryParagraph;
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    let cell = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "앞".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.insert_char_overlap("12", 1, -3, false).unwrap();
    assert_eq!(preview.caret_ruby_side(), Some(true));
    assert_eq!(preview.cell_char_overlap_to_delete(true).map(|at| at.byte), Some("앞".len()));
    preview.move_horizontal(Direction::Left, false);
    assert_eq!((preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side()), ("앞".len(), Some(false)));
    assert_eq!(preview.cell_char_overlap_to_delete(false).map(|at| at.byte), Some("앞".len()));
    preview.committed_unit(u16::from(b'Y'));
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞Y"));
    let bytes: Vec<usize> = preview.editor.story_char_overlaps(preview.version, StoryParagraph::Cell(cell)).unwrap().into_iter().map(|(byte, _)| byte).collect();
    assert_eq!(bytes, ["앞Y".len()]);
    assert_eq!((preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side()), ("앞Y".len(), Some(false)));
}

/// 글자 겹치기 asked for from a 머리말 box (12-16): it goes into the header paragraph in place of
/// the box's block as one undo step.
#[test]
fn a_char_overlap_goes_into_a_header_from_its_box() {
    use jueony_editor_native::{HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, StoryParagraph};
    let mut preview = Preview::new().unwrap();
    let target = preview.header_footer_target();
    preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
    let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
    assert!(preview.apply_header_footer_text(version, address, &original, "머리뒤").unwrap());
    let story = StoryParagraph::HeaderFooter { owner: address, paragraph: 0 };
    let at = "머리".len();
    preview.insert_char_overlap_in_story(story, at..at, "12", 1, -3, false).unwrap();
    let overlaps = preview.editor.story_char_overlaps(preview.version, story).unwrap();
    assert_eq!(overlaps, [(at, jueony_editor_native::ModifyData::CharOverlap { chars: "12".into(), shape: 1, size: -3, inside: false })]);
    preview.restore_history(false);
    assert!(preview.editor.story_char_overlaps(preview.version, story).unwrap().is_empty());
    assert!(preview.insert_char_overlap_in_story(story, at..at, "가 나", 1, -3, false).is_err());
}

/// 12-17: a 머리말 holding a 글자 겹치기 (Hangul saved 머리⑫뒤) opens in its box as its text with
/// a mark where the overlap stands. Text typed around the mark goes around it, 고치기 from the box
/// changes it and taking the mark out takes it away, each one undo step, and it stays through
/// saving.
#[test]
fn a_header_holding_a_char_overlap_is_edited_in_its_box() {
    use jueony_editor_native::{DocumentFormat, HeaderFooterKind, ModifyData, OVERLAP_MARK, StoryParagraph};
    const HWP: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-char-overlap-story.hwp");
    let mut preview = Preview::new().unwrap();
    let version = preview.editor.open_document(HWP).unwrap();
    preview.refresh_story_page(version);
    let header = HeaderFooterKind::Header;
    assert!(preview.header_footer_for_edit(header).is_err(), "the plain box refuses it");
    let (version, address, original) = preview.overlap_header_footer_for_edit(header).unwrap();
    assert_eq!(original, format!("머리{OVERLAP_MARK}뒤"));
    let story = StoryParagraph::HeaderFooter { owner: address, paragraph: 0 };
    let circle = ModifyData::CharOverlap { chars: "12".into(), shape: 1, size: -3, inside: false };
    let edited = format!("새 머리{OVERLAP_MARK}X뒤");
    assert!(preview.apply_overlap_header_footer_text(version, address, &original, &edited).unwrap());
    assert_eq!(preview.story_overlaps(story), [("새 머리".len(), circle.clone())]);
    let (version, _, shown) = preview.overlap_header_footer_for_edit(header).unwrap();
    assert_eq!(shown, edited);
    assert!(!preview.apply_overlap_header_footer_text(version, address, &shown, &shown).unwrap());
    // A typed mark is refused and changes nothing.
    assert!(preview.apply_overlap_header_footer_text(version, address, &shown, &format!("{OVERLAP_MARK}{shown}")).is_err());
    assert_eq!(preview.version, version);
    // 고치기 of the mark, from the box.
    let at = "새 머리".len();
    preview.change_char_overlap_in_story(story, at, Some(("가", 3, -3, false))).unwrap();
    assert_eq!(preview.story_overlaps(story), [(at, ModifyData::CharOverlap { chars: "가".into(), shape: 3, size: -3, inside: false })]);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut reopened = Preview::new().unwrap();
        let saved = reopened.editor.open_document(&preview.editor.encode_document(preview.version, format).unwrap()).unwrap();
        reopened.refresh_story_page(saved);
        assert_eq!(reopened.overlap_header_footer_for_edit(header).unwrap().2, edited, "{format:?}");
    }
    preview.restore_history(false);
    assert_eq!(preview.story_overlaps(story), [(at, circle.clone())]);
    // Taking the mark out takes it away; the header is a plain one again, and undo brings it back.
    let (version, _, shown) = preview.overlap_header_footer_for_edit(header).unwrap();
    assert!(preview.apply_overlap_header_footer_text(version, address, &shown, "새 머리X뒤").unwrap());
    assert!(preview.story_overlaps(story).is_empty());
    assert_eq!(preview.header_footer_for_edit(header).unwrap().unwrap().2, "새 머리X뒤");
    preview.restore_history(false);
    assert_eq!(preview.story_overlaps(story), [(at, circle)]);
}

/// 12-17: with a merged cell chosen (Jueony gives it no caret), 글자 겹치기 goes in at the end of
/// its text as a control; 고치기 and Backspace take the one at its end, each one undo step.
#[test]
fn a_char_overlap_goes_into_a_chosen_merged_cell() {
    use jueony_editor_native::{CellParagraph, DocumentFormat, ModifyData, StoryParagraph, TableSpanEdit};
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 3 }, None).unwrap();
    let first = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "합친".encode_utf16() {
        preview.committed_unit(unit);
    }
    let version = preview.editor.edit_table_span(preview.version, first.table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    preview.refresh_story_page(version);
    preview.cell_focus = None;
    preview.merged_cell = Some((version, CellParagraph { paragraph: 0, ..first }));
    let story = StoryParagraph::Cell(CellParagraph { paragraph: 0, ..first });
    let end = "합친".len();
    assert!(preview.merged_cell_char_overlap().is_none());
    preview.insert_char_overlap("12", 1, -3, false).unwrap();
    let circle = ModifyData::CharOverlap { chars: "12".into(), shape: 1, size: -3, inside: false };
    assert_eq!(preview.story_overlaps(story), [(end, circle.clone())]);
    assert_eq!(preview.selected_merged_cell(), Some(CellParagraph { paragraph: 0, ..first }), "the cell stays chosen");
    assert_eq!(preview.merged_cell_char_overlap(), Some((story, end, circle.clone())));
    preview.change_table_char_overlap(Some(("가", 3, -3, false))).unwrap();
    let square = ModifyData::CharOverlap { chars: "가".into(), shape: 3, size: -3, inside: false };
    assert_eq!(preview.story_overlaps(story), [(end, square.clone())]);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut reopened = jueony_editor_native::open();
        let saved = reopened.open_document(&preview.editor.encode_document(preview.version, format).unwrap()).unwrap();
        assert_eq!(reopened.story_char_overlaps(saved, story).unwrap(), [(end, square.clone())], "{format:?}");
        assert_eq!(reopened.story_paragraph_text(saved, story).unwrap(), "합친", "{format:?}");
    }
    preview.change_table_char_overlap(None).unwrap();
    assert!(preview.story_overlaps(story).is_empty());
    assert_eq!(preview.editor.story_paragraph_text(preview.version, story).unwrap(), "합친");
    preview.restore_history(false);
    assert_eq!(preview.story_overlaps(story), [(end, square)]);
}

/// 12-17: in a cell of a table inside a table cell the overlap goes in at the caret as a control,
/// typing goes on after it, and Backspace and 고치기 right after it take it.
#[test]
fn a_char_overlap_goes_into_a_nested_table_cell() {
    use jueony_editor_native::{DocumentFormat, ModifyData};
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    preview.insert_table_in_cell(1, 2).unwrap();
    assert!(preview.cell_view_active());
    assert_eq!(preview.type_in_nested_cell("앞"), Some(true));
    preview.insert_char_overlap("12", 1, -3, false).unwrap();
    let circle = ModifyData::CharOverlap { chars: "12".into(), shape: 1, size: -3, inside: false };
    let (address, at, data) = preview.nested_cell_char_overlap().expect("the caret stands right after it");
    assert_eq!((at, data), ("앞".len(), circle.clone()));
    assert_eq!(preview.type_in_nested_cell("X"), Some(true));
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞X"));
    assert_eq!(preview.editor.nested_cell_char_overlaps(preview.version, &address).unwrap(), [(at, circle.clone())]);
    assert!(preview.nested_cell_char_overlap().is_none(), "the caret is after X");
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut reopened = jueony_editor_native::open();
        let saved = reopened.open_document(&preview.editor.encode_document(preview.version, format).unwrap()).unwrap();
        assert_eq!(reopened.nested_cell_char_overlaps(saved, &address).unwrap(), [(at, circle.clone())], "{format:?}");
        assert_eq!(reopened.nested_cell_text(saved, &address), Ok("앞X"), "{format:?}");
    }
    let path = preview.active_cell_view().map(|focus| focus.path.clone()).expect("the nested view");
    preview.restore_history(false);
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞"));
    // The caret right after the overlap again.
    use jueony_editor_native::view_preferences::{CellCoordinate, CellViewLocation};
    let location = CellViewLocation::Caret { cell: CellCoordinate { row: 0, column: 0 }, paragraph: 0, byte: at as u32 };
    preview.cell_view = None;
    preview.set_cell_view(path, location).unwrap();
    assert!(preview.nested_cell_char_overlap().is_some());
    preview.change_table_char_overlap(Some(("가", 3, -3, false))).unwrap();
    assert_eq!(preview.editor.nested_cell_char_overlaps(preview.version, &address).unwrap()[0].1,
        ModifyData::CharOverlap { chars: "가".into(), shape: 3, size: -3, inside: false });
    preview.change_table_char_overlap(None).unwrap();
    assert!(preview.editor.nested_cell_char_overlaps(preview.version, &address).unwrap().is_empty());
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞"));
}

/// 12-17: in a cell of a table inside a table cell the caret has a place on each side of a 글자
/// 겹치기, as in the body (Hangul 2024 measured 12-16 in the body and the same caret positions in
/// a nested cell 12-17): ← and → stop in front of it and after it, text typed in front goes in
/// front and the caret stays there, Backspace there takes the letter before it, Delete there (and
/// Backspace after it) meets the 글자 겹치기 itself, and each typing is one undo step.
#[test]
fn the_nested_cell_caret_stands_on_each_side_of_a_char_overlap() {
    use jueony_editor_native::ModifyData;
    use jueony_editor_native::view_preferences::CellViewLocation;
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    preview.insert_table_in_cell(1, 2).unwrap();
    assert_eq!(preview.type_in_nested_cell("앞"), Some(true));
    preview.insert_char_overlap("12", 1, -3, false).unwrap();
    assert_eq!(preview.type_in_nested_cell("뒤"), Some(true));
    let circle = ModifyData::CharOverlap { chars: "12".into(), shape: 1, size: -3, inside: false };
    let (address, _) = super::body_style_selection::nested_text_position(
        &preview.active_cell_view().unwrap().path, preview.active_cell_view().unwrap().location).unwrap();
    let at = "앞".len();
    let byte = |preview: &Preview| match preview.active_cell_view().unwrap().location {
        CellViewLocation::Caret { byte, .. } => byte as usize,
        CellViewLocation::Block { .. } => panic!("a caret"),
    };
    // ← from after 뒤: to the overlap's back side, then its front side at the same byte, then on.
    preview.move_cell_view(-1, 0);
    assert_eq!((byte(&preview), preview.nested_overlap_side()), (at, Some(true)));
    let after = preview.active_cell_view().unwrap().caret.unwrap();
    preview.move_cell_view(-1, 0);
    assert_eq!((byte(&preview), preview.nested_overlap_side()), (at, Some(false)));
    let before = preview.active_cell_view().unwrap().caret.unwrap();
    assert!(before.x < after.x - 5.0, "{before:?} {after:?}");
    preview.move_cell_view(-1, 0);
    assert_eq!((byte(&preview), preview.nested_overlap_side()), (0, None));
    // → arrives in front of it, then steps to after it.
    preview.move_cell_view(1, 0);
    assert_eq!((byte(&preview), preview.nested_overlap_side()), (at, Some(false)));
    assert!(!preview.nested_char_overlap_to_delete(true) && preview.nested_char_overlap_to_delete(false));
    // Typed in front of it, the text goes in front and the caret stays in front.
    assert_eq!(preview.type_in_nested_cell("X"), Some(true));
    let behind = "앞X".len();
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞X뒤"));
    assert_eq!(preview.editor.nested_cell_char_overlaps(preview.version, &address).unwrap(), [(behind, circle.clone())]);
    assert_eq!((byte(&preview), preview.nested_overlap_side()), (behind, Some(false)));
    // Backspace in front of it takes X; the caret stays in front of it.
    assert!(preview.backspace());
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞뒤"));
    assert_eq!((byte(&preview), preview.nested_overlap_side()), (at, Some(false)));
    preview.move_cell_view(1, 0);
    assert_eq!(preview.nested_overlap_side(), Some(true));
    assert!(preview.nested_char_overlap_to_delete(true) && !preview.nested_char_overlap_to_delete(false));
    // Delete after it takes 뒤 and the caret stays after it.
    preview.delete();
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞"));
    assert_eq!((byte(&preview), preview.nested_overlap_side()), (at, Some(true)));
    assert_eq!(preview.editor.nested_cell_char_overlaps(preview.version, &address).unwrap(), [(at, circle.clone())]);
    // Undo brings back 뒤, then X (typed in front), one step each.
    preview.restore_history(false);
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞뒤"));
    preview.restore_history(false);
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞X뒤"));
    preview.restore_history(false);
    assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("앞뒤"));
}

/// Hangul 2024 (12-17, a private COM instance): in a cell of three paragraphs, 가나다 / 라마바사 /
/// 아자, 마바 becomes a 덧말 of the middle paragraph and is edited there; Enter on the 덧말's
/// front side takes it into the new paragraph (the caret before it), on its back side leaves it,
/// and BackSpace at the new paragraph's start brings it back, each one undo step.
#[test]
fn a_ruby_in_a_cell_of_several_paragraphs_is_put_edited_and_carried_like_hangul() {
    use jueony_editor_native::{CellParagraph, CellTextPosition};
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
    for (index, text) in ["가나다", "라마바사", "아자"].into_iter().enumerate() {
        if index > 0 {
            assert!(preview.committed_unit(13));
        }
        for unit in text.encode_utf16() {
            preview.committed_unit(unit);
        }
    }
    let first = preview.cell_focus.unwrap().caret.paragraph;
    let cell = |paragraph| CellParagraph { paragraph, ..first };
    let texts = |preview: &Preview| (0..5).map_while(|index| preview.editor.cell_paragraph(preview.version, cell(index)).ok().map(str::to_owned)).collect::<Vec<_>>();
    let rubies = |preview: &Preview| (0..texts(preview).len())
        .map(|index| preview.editor.cell_rubies(preview.version, cell(index)).unwrap().into_iter().map(|(at, _)| at.byte).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let ka = "가".len();
    assert!(preview.set_cell_selection(CellTextPosition { paragraph: cell(1), byte: 3 * ka }, ka).is_some());
    preview.insert_ruby(&ruby("마바", "ma", false)).unwrap();
    let here = CellTextPosition { paragraph: cell(1), byte: ka };
    assert_eq!(texts(&preview), ["가나다", "라사", "아자"]);
    assert_eq!(preview.editor.cell_rubies(preview.version, cell(1)).unwrap(), [(here, ruby("마바", "ma", false))]);
    assert_eq!(preview.cell_focus.unwrap().caret, here);
    // 두 번 누르기 opens it from its 본말 line only, not from the 덧말 text over it or the lines
    // of the paragraphs above and below.
    let (before, after) = preview.editor.cell_ruby_caret_sides(preview.version, here).unwrap().expect("both sides");
    let middle = (before.x + after.x) / 2.0;
    assert_eq!(preview.cell_ruby_at_point(middle, before.y + before.height / 2.0), Some(here));
    assert_eq!(preview.cell_ruby_at_point(middle, before.y - 2.0), None, "on the 덧말 text");
    for paragraph in [0, 2] {
        let line = preview.editor.cell_caret_rect(preview.version, CellTextPosition { paragraph: cell(paragraph), byte: 0 }).unwrap();
        assert_eq!(preview.cell_ruby_at_point(middle, line.y + line.height / 2.0), None, "on paragraph {paragraph}");
    }
    // 덧말 고치기 at it.
    assert_eq!(preview.ruby_at_caret(), Some(ruby("마바", "ma", false)));
    preview.change_ruby(Some(&ruby("마바", "mb", true))).unwrap();
    assert_eq!(preview.editor.cell_rubies(preview.version, cell(1)).unwrap()[0].1, ruby("마바", "mb", true));
    // Enter on its back side leaves it.
    assert!(preview.place_cell_caret_beside_ruby(here, true));
    assert!(preview.committed_unit(13));
    assert_eq!((texts(&preview), rubies(&preview)), (vec!["가나다".to_owned(), "라".into(), "사".into(), "아자".into()], vec![vec![], vec![ka], vec![], vec![]]));
    preview.restore_history(false);
    assert_eq!((texts(&preview), rubies(&preview)), (vec!["가나다".to_owned(), "라사".into(), "아자".into()], vec![vec![], vec![ka], vec![]]));
    // Enter on its front side takes it down, the caret before it.
    assert!(preview.place_cell_caret_beside_ruby(here, false));
    assert!(preview.committed_unit(13));
    assert_eq!((texts(&preview), rubies(&preview)), (vec!["가나다".to_owned(), "라".into(), "사".into(), "아자".into()], vec![vec![], vec![], vec![0], vec![]]));
    let moved = CellTextPosition { paragraph: cell(2), byte: 0 };
    assert_eq!((preview.cell_focus.unwrap().caret, preview.caret_ruby_side()), (moved, Some(false)));
    // BackSpace there joins the paragraphs again with the 덧말 in place.
    assert!(preview.committed_unit(8));
    assert_eq!((texts(&preview), rubies(&preview)), (vec!["가나다".to_owned(), "라사".into(), "아자".into()], vec![vec![], vec![ka], vec![]]));
    assert_eq!((preview.cell_focus.unwrap().caret, preview.caret_ruby_side()), (here, Some(false)));
}

/// The text of each paragraph of a 숨은 설명 screen, a line each.
fn screen_text(screen: &Preview) -> String {
    let mut lines = Vec::new();
    for index in 0.. {
        match screen.editor.paragraph(screen.version, jueony_editor_native::Paragraph { section: 0, index }) {
            Ok(text) => lines.push(text.to_owned()),
            Err(_) => break,
        }
    }
    lines.join("\n")
}

/// 12-17 (Hangul 2024 puts a 숨은 설명 in a table cell, the caret going into it, and `CloseEx`
/// puts the caret back in the cell right after it): 입력 > 주석 > 숨은 설명 with the cell caret
/// puts one there as one undo step; its screen edits it and closing puts what was typed into it
/// as another; the cell keeps taking typing after it; 고치기 finds it at the caret and Delete
/// takes it away.
#[test]
fn a_hidden_comment_goes_into_a_table_cell_and_closes_back_there() {
    use jueony_editor_native::{CellTextPosition, CommentParagraph, DocumentFormat, StoryParagraph};
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    let cell = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "칸".encode_utf16() {
        preview.committed_unit(unit);
    }
    let at = "칸".len();
    let comment = preview.insert_hidden_comment_here().unwrap();
    assert_eq!((comment.paragraph.clone(), comment.byte), (CommentParagraph::Story(StoryParagraph::Cell(cell)), at));
    assert_eq!(preview.cell_focus.map(|focus| focus.caret), Some(CellTextPosition { paragraph: cell, byte: at }), "the caret stays in the cell");
    assert_eq!(preview.hidden_comment_at_caret(), Some(comment.clone()));
    let mut screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&comment).unwrap()).unwrap();
    assert_eq!(screen_text(&screen), "");
    for unit in "설명".encode_utf16() {
        assert!(screen.committed_unit(unit));
    }
    let edited = screen.hidden_comment_screen_story().unwrap().expect("what was typed");
    preview.set_hidden_comment_story_of(&comment, &edited).unwrap();
    assert_eq!(preview.cell_focus.map(|focus| focus.caret), Some(CellTextPosition { paragraph: cell, byte: at }), "back right after it");
    let reread = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&comment).unwrap()).unwrap();
    assert_eq!(screen_text(&reread), "설명");
    // Typing goes on after the comment.
    for unit in "뒤".encode_utf16() {
        assert!(preview.committed_unit(unit));
    }
    let story = StoryParagraph::Cell(cell);
    assert_eq!(preview.editor.story_paragraph_text(preview.version, story).unwrap(), "칸뒤");
    assert_eq!(preview.editor.hidden_comments_in(preview.version, &comment.paragraph).unwrap(), [(at, comment.control)]);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut reopened = jueony_editor_native::open();
        let saved = reopened.open_document(&preview.editor.encode_document(preview.version, format).unwrap()).unwrap();
        assert_eq!(reopened.hidden_comments_in(saved, &comment.paragraph).unwrap(), [(at, comment.control)], "{format:?}");
        assert_eq!(reopened.story_paragraph_text(saved, story).unwrap(), "칸뒤", "{format:?}");
    }
    // Delete takes it away with what it holds, as one undo step.
    assert!(preview.set_cell_selection(CellTextPosition { paragraph: cell, byte: at }, at).is_some());
    let found = preview.hidden_comment_at_caret().expect("고치기 and Delete find it at the caret");
    preview.delete_hidden_comment_of(&found).unwrap();
    assert!(preview.editor.hidden_comments_in(preview.version, &comment.paragraph).unwrap().is_empty());
    assert_eq!(preview.editor.story_paragraph_text(preview.version, story).unwrap(), "칸뒤");
    preview.restore_history(false);
    assert_eq!(preview.editor.hidden_comments_in(preview.version, &comment.paragraph).unwrap().len(), 1);
}

/// 12-17: a 숨은 설명 also goes in at the caret of a cell of a table inside a table cell and at
/// the end of a chosen merged cell, each found again for 고치기 there.
#[test]
fn a_hidden_comment_goes_into_a_nested_cell_and_a_merged_cell() {
    use jueony_editor_native::{CellParagraph, CommentParagraph, StoryParagraph, TableSpanEdit};
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    preview.insert_table_in_cell(1, 2).unwrap();
    assert_eq!(preview.type_in_nested_cell("안"), Some(true));
    let nested = preview.insert_hidden_comment_here().unwrap();
    assert!(matches!(nested.paragraph, CommentParagraph::NestedCell(_)), "{nested:?}");
    assert_eq!(nested.byte, "안".len());
    assert_eq!(preview.editor.hidden_comments_in(preview.version, &nested.paragraph).unwrap(), [(nested.byte, nested.control)]);
    assert!(preview.hidden_comment_story_of(&nested).is_ok());

    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 3 }, None).unwrap();
    let first = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "합친".encode_utf16() {
        preview.committed_unit(unit);
    }
    let version = preview.editor.edit_table_span(preview.version, first.table, TableSpanEdit::Merge { start: (0, 0), end: (0, 1) }).unwrap();
    preview.refresh_story_page(version);
    preview.cell_focus = None;
    preview.merged_cell = Some((version, CellParagraph { paragraph: 0, ..first }));
    let merged = preview.insert_hidden_comment_here().unwrap();
    assert_eq!((merged.paragraph.clone(), merged.byte), (CommentParagraph::Story(StoryParagraph::Cell(CellParagraph { paragraph: 0, ..first })), "합친".len()));
    assert_eq!(preview.selected_merged_cell(), Some(CellParagraph { paragraph: 0, ..first }), "the cell stays chosen");
    assert_eq!(preview.hidden_comment_at_caret(), Some(merged.clone()));
    // Backspace on the chosen cell meets it, as it meets a 글자 겹치기 at its end (12-18).
    assert_eq!(preview.merged_cell_hidden_comment(), Some(merged));
    preview.merged_cell = None;
    assert_eq!(preview.merged_cell_hidden_comment(), None, "only a chosen merged cell");
}

/// 12-17 (Hangul 2024 runs `Comment` in a 머리말, 꼬리말, 각주 and 미주 being edited and in a 숨은
/// 설명's own screen): 숨은 설명 from a header box goes in at the box's caret; the box then shows
/// it as ⓘ and keeps it while text is typed around it; a 각주 box does the same past its number;
/// and on a comment's screen a new comment goes into that comment, its own screen putting what was
/// typed into it.
#[test]
fn hidden_comments_go_into_header_and_note_boxes_and_into_a_comment_screen() {
    use crate::edit_box_conversion::{box_comment_target, BoxComment};
    use jueony_editor_native::note_editing::BodyNoteKind;
    use jueony_editor_native::{CommentParagraph, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, StoryParagraph, HIDDEN_COMMENT_MARK};
    let mut preview = Preview::new().unwrap();
    let target = preview.header_footer_target();
    preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
    let (version, owner, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
    assert_eq!(preview.apply_header_footer_text(version, owner, &original, "머리"), Ok(true));
    // The box's caret after `머리` asks for a new comment there.
    let Some(BoxComment::Insert(byte)) = box_comment_target("머리", (2, 2)) else { panic!("a new comment at the caret") };
    let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
    let comment = preview.insert_hidden_comment_in_story(CommentParagraph::Story(story), byte).unwrap();
    let mut screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&comment).unwrap()).unwrap();
    for unit in "설명".encode_utf16() {
        assert!(screen.committed_unit(unit));
    }
    preview.set_hidden_comment_story_of(&comment, &screen.hidden_comment_screen_story().unwrap().unwrap()).unwrap();
    // The header box now shows the comment as its mark; typing around it keeps it.
    let (version, address, marked) = preview.overlap_header_footer_for_edit(HeaderFooterKind::Header).expect("the box opens with the mark");
    assert_eq!(marked, format!("머리{HIDDEN_COMMENT_MARK}"));
    assert_eq!(box_comment_target(&marked, (2, 3)), Some(BoxComment::Open(0)), "its mark chosen opens it");
    let edited = format!("앞머리{HIDDEN_COMMENT_MARK}뒤");
    assert_eq!(preview.apply_overlap_header_footer_text(version, address, &marked, &edited), Ok(true));
    let [(_, control)] = preview.hidden_comments_of(&comment.paragraph)[..] else { panic!("one comment in the header") };
    let kept = jueony_editor_native::HiddenCommentAddress { control, ..comment.clone() };
    assert_eq!(screen_text(&Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&kept).unwrap()).unwrap()), "설명");
    preview.restore_history(false);
    assert_eq!(preview.overlap_header_footer_for_edit(HeaderFooterKind::Header).map(|(_, _, text)| text), Some(marked), "one undo step");

    // A 각주 box: its number stays first and the comment's mark comes after its text.
    let mut preview = Preview::new().unwrap();
    for unit in "본문".encode_utf16() {
        preview.committed_unit(unit);
    }
    preview.add_note(BodyNoteKind::Footnote).unwrap();
    let (version, address, prefix) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
    let typed = format!("{prefix}주");
    assert_eq!(preview.apply_body_note_text(version, address, &prefix, &typed), Ok(true));
    assert!(preview.marked_note_for_edit(BodyNoteKind::Footnote).is_none(), "a plain note keeps the plain box");
    let (_, address, text) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
    let units = text.encode_utf16().count();
    let Some(BoxComment::Insert(byte)) = box_comment_target(&text, (units, units)) else { panic!("a new comment at the end") };
    preview.insert_hidden_comment_in_story(CommentParagraph::Story(StoryParagraph::Note(address)), byte).unwrap();
    let (version, address, marked) = preview.marked_note_for_edit(BodyNoteKind::Footnote).expect("the note box opens with the mark");
    assert_eq!(marked, format!("{typed}{HIDDEN_COMMENT_MARK}"));
    assert!(preview.apply_marked_note_text(version, address, &marked, &format!("X{marked}")).is_err(), "nothing before the number");
    let edited = format!("{marked}끝");
    assert_eq!(preview.apply_marked_note_text(version, address, &marked, &edited), Ok(true));
    assert_eq!(preview.marked_note_for_edit(BodyNoteKind::Footnote).map(|(_, _, text)| text), Some(edited));

    // On a comment's screen, a new comment goes into that comment.
    let mut preview = Preview::new().unwrap();
    for unit in "본문".encode_utf16() {
        preview.committed_unit(unit);
    }
    let outer = preview.insert_hidden_comment_here().unwrap();
    let mut screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&outer).unwrap()).unwrap();
    for unit in "바깥".encode_utf16() {
        assert!(screen.committed_unit(unit));
    }
    let inner = screen.insert_hidden_comment_here().unwrap();
    assert!(matches!(inner.paragraph, CommentParagraph::Body(_)), "{inner:?}");
    assert_eq!(inner.byte, "바깥".len());
    let mut inner_screen = Preview::new_hidden_comment_screen(&screen.hidden_comment_story_of(&inner).unwrap()).unwrap();
    for unit in "안".encode_utf16() {
        assert!(inner_screen.committed_unit(unit));
    }
    screen.set_hidden_comment_story_of(&inner, &inner_screen.hidden_comment_screen_story().unwrap().unwrap()).unwrap();
    preview.set_hidden_comment_story_of(&outer, &screen.hidden_comment_screen_story().unwrap().unwrap()).unwrap();
    let reread = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&outer).unwrap()).unwrap();
    assert_eq!(screen_text(&reread), "바깥");
    let [(at, control)] = reread.hidden_comments_of(&inner.paragraph)[..] else { panic!("the comment inside the comment") };
    let nested = jueony_editor_native::HiddenCommentAddress { paragraph: inner.paragraph.clone(), control, byte: at };
    assert_eq!(screen_text(&Preview::new_hidden_comment_screen(&reread.hidden_comment_story_of(&nested).unwrap()).unwrap()), "안");
}

/// 12-18: a 머리말 of two paragraphs holding a 숨은 설명 (Hangul saved `첫째` and `둘` + 설명 + `끝`)
/// opens in its box a line a paragraph with the comment's mark. The mark chosen on the second
/// line opens that comment, its screen's text goes back in, and the box's caret comes back right
/// after the mark (Hangul's caret after `CloseEx`: para 1, pos 9). Text typed on both lines is one
/// undo step; Enter splits a paragraph as Hangul does (12-18).
#[test]
fn a_header_of_two_paragraphs_opens_its_hidden_comment_from_its_box() {
    use crate::edit_box_conversion::{box_caret_after_comment, box_comment_target, box_line, BoxComment};
    use jueony_editor_native::{CommentParagraph, DocumentFormat, HeaderFooterKind, StoryParagraph, HIDDEN_COMMENT_MARK as COMMENT};
    const HWPX: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment-header2.hwpx");
    const HWP: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment-header2.hwp");
    for bytes in [HWPX, HWP] {
        let mut preview = Preview::new().unwrap();
        let version = preview.editor.open_document(bytes).unwrap();
        preview.refresh_story_page(version);
        let header = HeaderFooterKind::Header;
        let (version, owner, marked) = preview.overlap_header_footer_for_edit(header).expect("the box opens with the mark");
        assert_eq!(marked, format!("첫째\n둘{COMMENT}끝"));
        // In the box the lines are joined by CRLF: the mark is the second unit of line two.
        let mark = "첫째".encode_utf16().count() + 2 + 1;
        let (line, text, units) = box_line(&marked, (mark, mark + 1)).expect("one line");
        assert_eq!((line, text, units), (1, format!("둘{COMMENT}끝").as_str(), (1, 2)));
        assert_eq!(box_comment_target(text, units), Some(BoxComment::Open(0)));
        assert_eq!(box_line(&marked, (1, mark)), None, "a block over two lines");
        let paragraph = CommentParagraph::Story(StoryParagraph::HeaderFooter { owner, paragraph: line });
        let [(byte, control)] = preview.hidden_comments_of(&paragraph)[..] else { panic!("one comment in line two") };
        let comment = jueony_editor_native::HiddenCommentAddress { paragraph, control, byte };
        let mut screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&comment).unwrap()).unwrap();
        assert_eq!(screen_text(&screen), "설명");
        for unit in "새".encode_utf16() {
            assert!(screen.committed_unit(unit));
        }
        preview.set_hidden_comment_story_of(&comment, &screen.hidden_comment_screen_story().unwrap().unwrap()).unwrap();
        let (_, _, shown) = preview.overlap_header_footer_for_edit(header).unwrap();
        assert_eq!(shown, marked, "the box shows the same lines");
        assert_eq!(box_caret_after_comment(&shown, line, Some(0), byte), Some(format!("첫째\n둘{COMMENT}").len()));
        let reread = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&comment).unwrap()).unwrap();
        assert_eq!(screen_text(&reread), "새설명");
        // Typing on both lines is one step; Enter makes a line more, as Hangul splits a
        // paragraph there (12-18), and its undo is one step too.
        let (version_now, _, _) = preview.overlap_header_footer_for_edit(header).unwrap();
        assert_ne!(version_now, version);
        let edited = format!("첫째A\nB둘{COMMENT}끝");
        let split = format!("첫째\n둘{COMMENT}\n끝");
        assert_eq!(preview.apply_overlap_header_footer_text(version_now, owner, &marked, &split), Ok(true));
        assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(split));
        preview.restore_history(false);
        let (version_now, _, shown) = preview.overlap_header_footer_for_edit(header).unwrap();
        assert_eq!(shown, marked, "one undo step");
        assert_eq!(preview.apply_overlap_header_footer_text(version_now, owner, &marked, &edited), Ok(true));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut reopened = Preview::new().unwrap();
            let saved = reopened.editor.open_document(&preview.editor.encode_document(preview.version, format).unwrap()).unwrap();
            reopened.refresh_story_page(saved);
            assert_eq!(reopened.overlap_header_footer_for_edit(header).unwrap().2, edited, "{format:?}");
        }
        preview.restore_history(false);
        assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(marked.clone()), "one undo step");
    }
}

/// 12-18 (Hangul 2024 puts a 숨은 설명 in a text box and `CloseEx` leaves the caret in the box
/// right after it, where `끝` then goes): a comment in a chosen box keeps the box chosen with its
/// caret right after the comment; typing there goes after it; Backspace and Delete at it find it
/// to ask about, and yes takes it away as one undo step.
#[test]
fn a_hidden_comment_in_a_text_box_takes_typing_and_asks_before_delete() {
    use jueony_editor_native::{BodyObjectStory, CommentParagraph, StoryParagraph};
    let mut preview = Preview::new().unwrap();
    preview.insert_drawn_text_box((120.0, 160.0), (320.0, 240.0)).unwrap();
    let owner = preview.visible_selected_text_box().expect("the new box is chosen");
    for (acp, letter) in [(0, '상'), (1, '자')] {
        assert!(preview.insert_at_selected_text_box_caret(owner, acp, letter).unwrap());
    }
    let comment = preview.insert_hidden_comment_here().unwrap();
    assert_eq!((comment.paragraph.clone(), comment.byte), (CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph: 0 }), "상자".len()));
    let mut screen = Preview::new_hidden_comment_screen(&preview.hidden_comment_story_of(&comment).unwrap()).unwrap();
    for unit in "설명".encode_utf16() {
        assert!(screen.committed_unit(unit));
    }
    preview.set_hidden_comment_story_of(&comment, &screen.hidden_comment_screen_story().unwrap().unwrap()).unwrap();
    // Closed: the box is still chosen, its caret right after the comment.
    assert_eq!(preview.visible_selected_text_box(), Some(owner), "the box stays chosen");
    assert_eq!(preview.text_box_caret_acp_for(owner), Some(2), "the caret right after the comment");
    let item = preview.page().unwrap().text_boxes.iter().find(|item| item.owner == owner).copied().unwrap();
    assert!(item.restorable_selection && item.story_runs.is_some(), "{item:?}");
    assert_eq!(preview.text_box_comment_at(owner, 2), Some(comment.clone()));
    assert_eq!(preview.text_box_comment_at(owner, 1), None);
    // `끝` typed there goes after it.
    assert!(preview.insert_at_selected_text_box_caret(owner, 2, '끝').unwrap());
    assert_eq!(preview.editor.body_object_text(preview.version, owner, BodyObjectStory::TextBox, 0).unwrap(), "상자끝");
    assert_eq!(preview.editor.hidden_comments_in(preview.version, &comment.paragraph).unwrap(), [(comment.byte, comment.control)]);
    assert_eq!(preview.text_box_comment_at(owner, 3), None);
    // Yes to the question takes it away with what it holds, the box staying chosen.
    let found = preview.text_box_comment_at(owner, 2).expect("Backspace and Delete at it ask");
    preview.delete_hidden_comment_of(&found).unwrap();
    assert!(preview.editor.hidden_comments_in(preview.version, &comment.paragraph).unwrap().is_empty());
    assert_eq!(preview.editor.body_object_text(preview.version, owner, BodyObjectStory::TextBox, 0).unwrap(), "상자끝");
    assert_eq!(preview.visible_selected_text_box(), Some(owner));
    preview.restore_history(false);
    assert_eq!(preview.editor.hidden_comments_in(preview.version, &comment.paragraph).unwrap().len(), 1, "one undo step");
}

/// 12-19: a 머리말 holding Hangul's 날짜 코드 (saved 12-13) and a 숨은 설명 opens in its box with ▣ where the date code begins and ends and ⓘ for the comment: text typed on either side of each
/// stays there, as one undo step, and ▣ cannot be taken out.
#[test]
fn a_header_with_a_date_code_and_a_hidden_comment_opens_in_its_box() {
    use jueony_editor_native::{CommentParagraph, HeaderFooterKind, StoryParagraph, HIDDEN_COMMENT_MARK as COMMENT};
    const FIXED: char = '\u{25A3}';
    const HWPX: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-date-code-places.hwpx");
    let mut preview = Preview::new().unwrap();
    let version = preview.editor.open_document(HWPX).unwrap();
    preview.refresh_story_page(version);
    let header = HeaderFooterKind::Header;
    assert!(preview.overlap_header_footer_for_edit(header).is_none(), "a date code alone keeps its own box");
    let owner = preview.editor.page_header_footer(preview.version, 0, header).unwrap().expect("the page's 머리말");
    let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
    let end = preview.editor.story_paragraph_text(preview.version, story).unwrap().len();
    preview.insert_hidden_comment_in_story(CommentParagraph::Story(story), end).unwrap();
    let (version, address, marked) = preview.overlap_header_footer_for_edit(header).expect("the box opens with both marks");
    assert_eq!((marked.matches(FIXED).count(), marked.ends_with(COMMENT)), (2, true), "{marked:?}");
    let edited = marked.replacen(FIXED, &format!("앞{FIXED}"), 1).replacen(COMMENT, &format!("{COMMENT}뒤"), 1);
    assert!(preview.apply_overlap_header_footer_text(version, address, &marked, &marked.replacen(FIXED, "", 1)).is_err());
    assert_eq!(preview.apply_overlap_header_footer_text(version, address, &marked, &edited), Ok(true));
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(edited));
    preview.restore_history(false);
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(marked), "one undo step");
}

/// 12-19: a 머리말 Hangul saved as `쪽 ` and a 쪽 번호 (nothing after the number) opens in its box with
/// ▣ for the number once a 숨은 설명 is put after it, and Enter right after the number splits the
/// paragraph there, the number staying in the first, as one undo step.
#[test]
fn a_header_ending_with_a_page_number_splits_beside_it_in_its_box() {
    use jueony_editor_native::{CommentParagraph, HeaderFooterKind, StoryParagraph, HIDDEN_COMMENT_MARK as COMMENT};
    const FIXED: char = '\u{25A3}';
    const HWPX: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-header-page-number-blank.hwpx");
    let mut preview = Preview::new().unwrap();
    let version = preview.editor.open_document(HWPX).unwrap();
    preview.refresh_story_page(version);
    let header = HeaderFooterKind::Header;
    let owner = preview.editor.page_header_footer(preview.version, 0, header).unwrap().expect("the page's 머리말");
    let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
    let end = preview.editor.story_paragraph_text(preview.version, story).unwrap().len();
    preview.insert_hidden_comment_in_story(CommentParagraph::Story(story), end).unwrap();
    let (version, address, marked) = preview.overlap_header_footer_for_edit(header).expect("the box opens with the number");
    assert_eq!(marked, format!("쪽 {FIXED}{COMMENT}"));
    let units = "쪽 ▣".encode_utf16().count();
    let (split, caret) = crate::inplace_editor::split_text_at(&marked, units, units);
    assert_eq!((split.as_str(), caret), (format!("쪽 {FIXED}\n{COMMENT}").as_str(), units + 1));
    assert_eq!(preview.apply_overlap_header_footer_text(version, address, &marked, &split), Ok(true));
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(split));
    preview.restore_history(false);
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(marked), "one undo step");
}

/// 12-19: Enter in the one-line box of a 머리말 holding a 숨은 설명 (Hangul saved `머리` + 설명)
/// splits the paragraph at the caret, as Hangul 2024 splits there (12-18); the box of a line a
/// paragraph goes on after the break. One undo step.
#[test]
fn enter_in_the_one_line_box_of_a_header_holding_a_comment_splits_it() {
    use jueony_editor_native::{HeaderFooterKind, HIDDEN_COMMENT_MARK as COMMENT};
    const HWPX: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment-header.hwpx");
    let mut preview = Preview::new().unwrap();
    let version = preview.editor.open_document(HWPX).unwrap();
    preview.refresh_story_page(version);
    let header = HeaderFooterKind::Header;
    let (version, owner, marked) = preview.overlap_header_footer_for_edit(header).expect("the box opens with the mark");
    assert_eq!(marked, format!("머리{COMMENT}"));
    // Enter with the caret after the mark, as the box on the page gives it back.
    let units = marked.encode_utf16().count();
    let (split, caret) = crate::inplace_editor::split_text_at(&marked, units, units);
    assert_eq!((split.as_str(), caret), (format!("머리{COMMENT}\n").as_str(), units + 1));
    assert_eq!(preview.apply_overlap_header_footer_text(version, owner, &marked, &split), Ok(true));
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(split.clone()));
    // The box then opens a line a paragraph, the caret after the break; `뒤` goes in there.
    let (version, owner, lines) = preview.overlap_header_footer_for_edit(header).unwrap();
    let typed = format!("{lines}뒤");
    assert_eq!(preview.apply_overlap_header_footer_text(version, owner, &lines, &typed), Ok(true));
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(typed));
    preview.restore_history(false);
    preview.restore_history(false);
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(marked), "a step each");
}

/// 12-19: Enter inside a 날짜 코드's field in the box of a 머리말 holding a 숨은 설명 splits the
/// paragraph and the field goes on into the next, as Hangul 2024 splits a 누름틀 with Enter (engine
/// patch `-zzzzzj`); one undo step. A text box holding a comment splits in its box as well.
#[test]
fn enter_inside_a_field_or_in_a_text_box_box_splits_the_paragraph() {
    use jueony_editor_native::{CommentParagraph, HeaderFooterKind, StoryParagraph, HIDDEN_COMMENT_MARK as COMMENT};
    const DATE: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-date-code-places.hwp");
    let mut preview = Preview::new().unwrap();
    let version = preview.editor.open_document(DATE).unwrap();
    preview.refresh_story_page(version);
    let header = HeaderFooterKind::Header;
    let owner = preview.editor.page_header_footer(preview.version, 0, header).unwrap().expect("the page's 머리말");
    let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
    let end = preview.editor.story_paragraph_text(preview.version, story).unwrap().len();
    preview.insert_hidden_comment_in_story(CommentParagraph::Story(story), end).unwrap();
    let (version, address, marked) = preview.overlap_header_footer_for_edit(header).expect("the box opens");
    let inside = marked.replacen("12월", "12월\n", 1);
    assert_ne!(inside, marked);
    assert_eq!(preview.apply_overlap_header_footer_text(version, address, &marked, &inside), Ok(true));
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(inside));
    preview.restore_history(false);
    assert_eq!(preview.overlap_header_footer_for_edit(header).map(|(_, _, text)| text), Some(marked), "one undo step");

    const BOX: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-hidden-comment-textbox.hwpx");
    let mut preview = Preview::new().unwrap();
    let version = preview.editor.open_document(BOX).unwrap();
    preview.refresh_story_page(version);
    let owner = preview.page().unwrap().text_boxes.first().map(|item| item.owner).expect("the text box");
    let story = StoryParagraph::TextBox { owner, paragraph: 0 };
    let marked = preview.editor.story_overlap_text(preview.version, story).unwrap();
    assert_eq!(marked, format!("상자{COMMENT}끝"));
    let split = format!("상자{COMMENT}\n끝");
    let updated = preview.editor.replace_story_overlap_text(preview.version, story, &marked, &split).unwrap();
    assert_eq!(preview.editor.story_overlap_text(updated, story).unwrap(), split);
    assert_eq!(preview.editor.story_paragraph_text(updated, StoryParagraph::TextBox { owner, paragraph: 1 }), Ok("끝".to_owned()));
}
