//! 각주/미주 in a cell of a table inside a table cell (Hangul 2024, 12-18: `InsertFootnote` with
//! the caret in an inner cell puts the note in that inner cell paragraph and takes the caret into
//! it); Jueony's nested cell caret works around its mark as a table cell's does.

use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::view_preferences::CellViewLocation;

use super::Preview;

/// A 1×2 table whose first cell holds a 1×2 table, the caret in its first cell after `가나`.
fn nested_caret() -> Preview {
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
    preview.insert_table_in_cell(1, 2).unwrap();
    assert!(preview.cell_view_active());
    assert_eq!(preview.type_in_nested_cell("가나"), Some(true));
    preview
}

fn byte(preview: &Preview) -> usize {
    match preview.active_cell_view().unwrap().location {
        CellViewLocation::Caret { byte, .. } => byte as usize,
        CellViewLocation::Block { .. } => panic!("a caret"),
    }
}

/// Ctrl+N,N or Ctrl+N,E between 가 and 나 of a nested cell puts the note there with the caret in
/// front of it; ← and → stop on each side of the mark, X typed in front goes in front and Y typed
/// after goes after, BackSpace after and Delete in front meet the note, 지움 takes it away and one
/// undo brings it back; the note box's text goes in as one undo step with the caret after the mark.
#[test]
fn a_note_goes_into_a_nested_cell_with_a_caret_place_on_each_side() {
    for kind in [BodyNoteKind::Footnote, BodyNoteKind::Endnote] {
        let mut preview = nested_caret();
        preview.move_cell_view(-1, 0);
        let ka = "가".len();
        preview.add_note(kind).unwrap();
        let (address, _) = preview.nested_overlap_caret().expect("the nested caret");
        let notes = |preview: &Preview| preview.editor.nested_cell_notes(preview.version, &address).unwrap();
        assert_eq!(notes(&preview), [(ka, kind)], "{kind:?}");
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가나"), "{kind:?}");
        assert_eq!((byte(&preview), preview.nested_note_side()), (ka, Some(false)), "{kind:?}: in front of the new mark");
        assert_eq!((preview.nested_note_to_delete(false), preview.nested_note_to_delete(true)), (Some(kind), None), "{kind:?}");
        // The note box: its text goes in as one undo step and the caret ends after the mark.
        let (version, found, place, at, original) = preview.nested_cell_note_for_edit().expect("the new note is at the caret");
        assert_eq!((found, at), (kind, ka), "{kind:?}");
        let edited = format!("{original}안쪽");
        assert_eq!(preview.apply_nested_cell_note_text(version, &place, at, &original, &edited), Ok(true), "{kind:?}");
        assert_eq!(preview.editor.nested_cell_note_text(preview.version, &address, ka).unwrap(), edited, "{kind:?}");
        assert_eq!((byte(&preview), preview.nested_note_side()), (ka, Some(true)), "{kind:?}: after the mark");
        assert!(preview.apply_nested_cell_note_text(version, &place, at, &original, "x").is_err(), "{kind:?}: stale");
        // ← goes in front of the mark without moving, and the caret is drawn left of it.
        let behind = preview.active_cell_view().unwrap().caret.unwrap();
        preview.move_cell_view(-1, 0);
        assert_eq!((byte(&preview), preview.nested_note_side()), (ka, Some(false)), "{kind:?}");
        let in_front = preview.active_cell_view().unwrap().caret.unwrap();
        assert!(behind.x > in_front.x, "{kind:?}: {in_front:?} {behind:?}");
        // X typed in front of the mark goes in front of it and the caret stays in front.
        assert_eq!(preview.type_in_nested_cell("X"), Some(true));
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가X나"), "{kind:?}");
        assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?}");
        assert_eq!((byte(&preview), preview.nested_note_side()), (ka + 1, Some(false)), "{kind:?}");
        // → goes behind the mark, then Y typed there goes after it.
        preview.move_cell_view(1, 0);
        assert_eq!((byte(&preview), preview.nested_note_side()), (ka + 1, Some(true)), "{kind:?}");
        assert_eq!((preview.nested_note_to_delete(false), preview.nested_note_to_delete(true)), (None, Some(kind)), "{kind:?}");
        // BackSpace right after the mark is left to the window's question.
        assert!(preview.backspace());
        assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?}");
        assert_eq!(preview.type_in_nested_cell("Y"), Some(true));
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가XY나"), "{kind:?}");
        assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?}");
        // BackSpace takes Y and leaves the caret after the mark; the mark stays.
        assert!(preview.backspace());
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가X나"), "{kind:?}");
        assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?}");
        assert_eq!((byte(&preview), preview.nested_note_side()), (ka + 1, Some(true)), "{kind:?}");
        // Delete after the mark takes 나 and keeps the mark.
        preview.delete();
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가X"), "{kind:?}");
        assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?}");
        assert_eq!((byte(&preview), preview.nested_note_side()), (ka + 1, Some(true)), "{kind:?}");
        // 지움 takes the note away; one undo brings it back.
        preview.delete_nested_note_at_caret().unwrap();
        assert!(notes(&preview).is_empty(), "{kind:?}");
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가X"), "{kind:?}");
        preview.restore_history(false);
        assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?}");
    }
}

/// Enter in front of a nested cell's note mark takes the mark into the new paragraph and leaves
/// the caret at its start, in front of the mark; Enter after the mark leaves it in the first
/// paragraph (as Hangul 2024 does in a table cell, 12-17).
#[test]
fn enter_at_a_nested_cell_note_mark_splits_on_the_caret_side() {
    for after in [false, true] {
        let mut preview = nested_caret();
        preview.move_cell_view(-1, 0);
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        let (address, _) = preview.nested_overlap_caret().unwrap();
        if after {
            preview.move_cell_view(1, 0);
            assert_eq!(preview.nested_note_side(), Some(true));
        }
        assert!(preview.committed_unit(13));
        let mut next = address.clone();
        next.path.last_mut().unwrap().paragraph = 1;
        let notes = |preview: &Preview, address| preview.editor.nested_cell_notes(preview.version, address).unwrap();
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가"), "{after}");
        assert_eq!(preview.editor.nested_cell_text(preview.version, &next), Ok("나"), "{after}");
        let ka = "가".len();
        if after {
            assert_eq!((notes(&preview, &address), notes(&preview, &next)), (vec![(ka, BodyNoteKind::Footnote)], vec![]));
        } else {
            assert_eq!((notes(&preview, &address), notes(&preview, &next)), (vec![], vec![(0, BodyNoteKind::Footnote)]));
        }
        assert_eq!(preview.nested_overlap_caret(), Some((next.clone(), 0)), "{after}");
        assert_eq!(preview.nested_note_side(), (!after).then_some(false), "{after}");
        preview.restore_history(false);
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가나"), "{after}");
    }
}

/// In a table cell `가[각주]나`, BackSpace after 나 and Delete on the mark's back side take 나 and
/// leave the note, as Hangul 2024 kept it when a block from the mark's back side over 나 went
/// (12-18); the caret stays after the mark.
#[test]
fn the_letter_after_a_cell_note_mark_erased_leaves_the_mark() {
    use crate::selection::Direction;
    for back in [true, false] {
        let mut preview = Preview::new().unwrap();
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        for unit in "가나".encode_utf16() {
            preview.committed_unit(unit);
        }
        let cell = preview.cell_focus.unwrap().caret.paragraph;
        preview.move_horizontal(Direction::Left, false);
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        let ka = "가".len();
        if back {
            preview.move_horizontal(Direction::Right, false);
            preview.move_horizontal(Direction::Right, false);
            assert_eq!(preview.cell_focus.unwrap().caret.byte, "가나".len());
            assert!(preview.committed_unit(8));
        } else {
            preview.move_horizontal(Direction::Right, false);
            assert_eq!(preview.caret_ruby_side(), Some(true));
            preview.delete();
        }
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가"), "{back}");
        assert_eq!(preview.editor.cell_notes(preview.version, cell).unwrap(), [(ka, BodyNoteKind::Footnote)], "{back}");
        assert_eq!((preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side()), (ka, Some(true)), "{back}");
        preview.restore_history(false);
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가나"), "{back}");
    }
}

/// Hangul 2024 (12-18, a nested cell's `가[각주]나`): a block begun on the mark's back side over 나
/// goes without the note, and one begun in front of the mark takes the note with it.
#[test]
fn a_nested_block_begun_behind_a_mark_leaves_it() {
    let ka = "가".len();
    for (behind, typed) in [(true, None), (true, Some("Q")), (false, None)] {
        let mut preview = nested_caret();
        preview.move_cell_view(-1, 0);
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        let (address, _) = preview.nested_overlap_caret().unwrap();
        if behind {
            preview.move_cell_view(1, 0);
            assert_eq!(preview.nested_note_side(), Some(true));
        }
        preview.extend_cell_view(1, 0);
        match typed {
            None => assert!(preview.backspace()),
            Some(text) => assert_eq!(preview.type_in_nested_cell(text), Some(true)),
        }
        let left = format!("가{}", typed.unwrap_or(""));
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok(left.as_str()), "{behind} {typed:?}");
        let notes = preview.editor.nested_cell_notes(preview.version, &address).unwrap();
        if behind {
            assert_eq!(notes, [(ka, BodyNoteKind::Footnote)], "{typed:?}: the text typed goes after the mark");
        } else {
            assert!(notes.is_empty());
        }
    }
}

/// Enter over a block in a nested cell takes the block away and splits there, as Hangul types a
/// paragraph break over a block (it was refused); a block begun behind the mark leaves it.
#[test]
fn enter_over_a_nested_block_takes_it_away_and_splits() {
    let ka = "가".len();
    for behind in [true, false] {
        let mut preview = nested_caret();
        preview.move_cell_view(-1, 0);
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        let (address, _) = preview.nested_overlap_caret().unwrap();
        if behind {
            preview.move_cell_view(1, 0);
        }
        preview.extend_cell_view(1, 0);
        assert!(preview.committed_unit(13));
        let mut next = address.clone();
        next.path.last_mut().unwrap().paragraph = 1;
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가"), "{behind}");
        assert_eq!(preview.editor.nested_cell_text(preview.version, &next), Ok(""), "{behind}");
        let notes = preview.editor.nested_cell_notes(preview.version, &address).unwrap();
        assert_eq!(notes, if behind { vec![(ka, BodyNoteKind::Footnote)] } else { vec![] }, "{behind}");
        assert_eq!(preview.nested_overlap_caret(), Some((next, 0)), "{behind}");
        preview.restore_history(false);
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가나"), "{behind}");
    }
}

/// 표 셀 각주 보기 on a page holding a nested cell's footnote puts the nested cell caret right
/// after its mark, where the note's box opens.
#[test]
fn the_page_nested_cell_footnote_is_gone_to() {
    let mut preview = nested_caret();
    preview.move_cell_view(-1, 0);
    preview.add_note(BodyNoteKind::Footnote).unwrap();
    let (address, _) = preview.nested_overlap_caret().unwrap();
    preview.move_cell_view(-1, 0);
    assert_eq!(byte(&preview), 0);
    assert!(preview.go_to_page_nested_cell_footnote(false));
    assert_eq!(preview.nested_overlap_caret(), Some((address.clone(), "가".len())));
    assert_eq!(preview.nested_note_side(), Some(true));
    let (_, kind, place, at, _) = preview.nested_cell_note_for_edit().expect("the note's box opens there");
    assert_eq!((kind, place, at), (BodyNoteKind::Footnote, address, "가".len()));
}

/// Ctrl+N,N beside a 글자 겹치기 in a nested cell (`가[겹]나`) puts the note there from either side
/// of it, as Hangul 2024 does (12-19); it was refused. One undo takes it away.
#[test]
fn a_note_goes_in_beside_a_nested_char_overlap() {
    for front in [false, true] {
        let mut preview = nested_caret();
        preview.move_cell_view(-1, 0);
        let ka = "가".len();
        preview.insert_char_overlap("12", 1, -3, false).unwrap();
        assert_eq!(preview.nested_overlap_side(), Some(true), "{front}: the caret is after the 글자 겹치기");
        if front {
            preview.move_cell_view(-1, 0);
            assert_eq!(preview.nested_overlap_side(), Some(false), "in front of it");
        }
        let (address, _) = preview.nested_overlap_caret().expect("the nested caret");
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        assert_eq!(preview.editor.nested_cell_notes(preview.version, &address).unwrap(), [(ka, BodyNoteKind::Footnote)], "{front}");
        assert_eq!(preview.editor.nested_cell_char_overlaps(preview.version, &address).unwrap().len(), 1, "{front}");
        assert_eq!(preview.editor.nested_cell_text(preview.version, &address), Ok("가나"), "{front}");
        preview.restore_history(false);
        assert!(preview.editor.nested_cell_notes(preview.version, &address).unwrap().is_empty(), "{front}");
        assert_eq!(preview.editor.nested_cell_char_overlaps(preview.version, &address).unwrap().len(), 1, "{front}");
    }
}
