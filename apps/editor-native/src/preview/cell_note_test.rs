//! 각주 in a table cell and a merged cell (12-17): Hangul 2024 puts a footnote at the cell caret,
//! a merged cell's too, and Jueony's cell caret works around its mark.

use jueony_editor_native::note_editing::BodyNoteKind;
use jueony_editor_native::{CellParagraph, CellTextPosition, TableSpanEdit};

use super::Preview;
use crate::selection::Direction;

/// A 2×3 table whose first cell holds `가나`, merged through `end` (none for (0, 0)), with the
/// caret at the end of that text.
fn cell_with_caret(end: (u16, u16)) -> (Preview, CellParagraph) {
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 3 }, None).unwrap();
    let first = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in "가나".encode_utf16() {
        preview.committed_unit(unit);
    }
    let cell = CellParagraph { paragraph: 0, ..first };
    if end != (0, 0) {
        let version = preview.editor.edit_table_span(preview.version, first.table, TableSpanEdit::Merge { start: (0, 0), end }).unwrap();
        preview.refresh_story_page(version);
        preview.cell_focus = None;
        preview.merged_cell = None;
        let region = preview.page().unwrap().merged_cells.iter()
            .find(|region| (region.table, region.row, region.column) == (cell.table, cell.row, cell.column))
            .expect("the merged cell is drawn").bounds;
        let line = preview.editor.cell_caret_rect(preview.version, CellTextPosition { paragraph: cell, byte: 0 }).unwrap();
        assert!(preview.begin_text_drag(region.x + region.width - 2.0, line.y + line.height / 2.0).is_some());
    }
    assert_eq!(preview.cell_focus.unwrap().caret, CellTextPosition { paragraph: cell, byte: "가나".len() });
    (preview, cell)
}

/// Ctrl+N,N or Ctrl+N,E with the caret between 가 and 나 of a plain or merged cell puts the note
/// there; the caret walks 0, 1, 9, 10 over the mark as in Hangul 2024 (12-17): → stops in front of
/// the mark and after it, X typed in front goes in front and Y typed after goes after, Delete in
/// front and BackSpace after meet the note, 지움 takes it away and one undo brings it back.
#[test]
fn a_note_goes_into_a_cell_at_its_caret_with_a_caret_place_on_each_side() {
    for kind in [BodyNoteKind::Footnote, BodyNoteKind::Endnote] {
        for end in [(0, 0), (0, 1), (1, 0)] {
            let (mut preview, cell) = cell_with_caret(end);
            preview.move_horizontal(Direction::Left, false);
            let ka = "가".len();
            preview.add_note(kind).unwrap();
            let notes = |preview: &Preview| preview.editor.cell_notes(preview.version, cell).unwrap();
            let state = |preview: &Preview| (preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side());
            assert_eq!(notes(&preview), [(ka, kind)], "{kind:?} {end:?}");
            assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가나"), "{kind:?} {end:?}");
            assert_eq!(state(&preview), (ka, Some(false)), "{kind:?} {end:?}: the caret in front of the new mark");
            assert_eq!((preview.cell_note_to_delete(false), preview.cell_note_to_delete(true)), (Some(kind), None), "{kind:?} {end:?}");
            // X typed in front of the mark goes in front of it and the caret stays in front.
            preview.committed_unit(u16::from(b'X'));
            assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가X나"), "{kind:?} {end:?}");
            assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?} {end:?}");
            assert_eq!(state(&preview), (ka + 1, Some(false)), "{kind:?} {end:?}");
            // → goes behind the mark without moving, and the caret is drawn right of it.
            let in_front = preview.displayed_caret_at(ka + 1, false).unwrap();
            preview.move_horizontal(Direction::Right, false);
            assert_eq!(state(&preview), (ka + 1, Some(true)), "{kind:?} {end:?}");
            let behind = preview.displayed_caret_at(ka + 1, false).unwrap();
            assert!(behind.x > in_front.x, "{kind:?} {end:?}: {in_front:?} {behind:?}");
            assert_eq!((preview.cell_note_to_delete(false), preview.cell_note_to_delete(true)), (None, Some(kind)), "{kind:?} {end:?}");
            // BackSpace right after the mark is left to the window's question.
            assert!(preview.committed_unit(8));
            assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?} {end:?}");
            // Y typed after the mark goes after it.
            preview.committed_unit(u16::from(b'Y'));
            assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가XY나"), "{kind:?} {end:?}");
            assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?} {end:?}");
            assert_eq!(state(&preview), (ka + 2, None), "{kind:?} {end:?}");
            // ← comes back behind the mark, then in front of it, then on.
            preview.move_horizontal(Direction::Left, false);
            assert_eq!(state(&preview), (ka + 1, Some(true)), "{kind:?} {end:?}");
            preview.move_horizontal(Direction::Left, false);
            assert_eq!(state(&preview), (ka + 1, Some(false)), "{kind:?} {end:?}");
            preview.delete_cell_note_at_caret().unwrap();
            assert!(notes(&preview).is_empty(), "{kind:?} {end:?}");
            assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가XY나"), "{kind:?} {end:?}");
            assert_eq!(preview.cell_focus.unwrap().caret.paragraph, cell, "{kind:?} {end:?}");
            preview.restore_history(false);
            assert_eq!(notes(&preview), [(ka + 1, kind)], "{kind:?} {end:?}");
        }
    }
}

/// Enter in front of a cell's note mark takes the mark into the new paragraph and leaves the caret
/// in front of it; Enter after the mark leaves it in the first paragraph (Hangul 2024, 12-17).
#[test]
fn enter_at_a_cell_note_mark_splits_on_the_caret_side() {
    for after in [false, true] {
        let (mut preview, cell) = cell_with_caret((0, 0));
        preview.move_horizontal(Direction::Left, false);
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        if after {
            preview.move_horizontal(Direction::Right, false);
        }
        assert!(preview.committed_unit(13));
        let next = CellParagraph { paragraph: 1, ..cell };
        let notes = |preview: &Preview, paragraph| preview.editor.cell_notes(preview.version, paragraph).unwrap();
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가"), "{after}");
        assert_eq!(preview.editor.cell_paragraph(preview.version, next), Ok("나"), "{after}");
        let ka = "가".len();
        if after {
            assert_eq!((notes(&preview, cell), notes(&preview, next)), (vec![(ka, BodyNoteKind::Footnote)], vec![]));
        } else {
            assert_eq!((notes(&preview, cell), notes(&preview, next)), (vec![], vec![(0, BodyNoteKind::Footnote)]));
        }
        let caret = preview.cell_focus.unwrap().caret;
        assert_eq!(caret, CellTextPosition { paragraph: next, byte: 0 }, "{after}");
        assert_eq!(preview.caret_ruby_side(), (!after).then_some(false), "{after}");
    }
}
