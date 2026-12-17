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

/// Ctrl+N,N with the caret between 가 and 나 of a plain or merged cell puts a footnote there; the
/// caret stays in front of the mark and → crosses it, X typed there goes in front of it, Delete
/// there meets it, 지움 takes it away and one undo brings it back.
#[test]
fn a_footnote_goes_into_a_cell_at_its_caret() {
    for end in [(0, 0), (0, 1), (1, 0)] {
        let (mut preview, cell) = cell_with_caret(end);
        preview.move_horizontal(Direction::Left, false);
        let ka = "가".len();
        preview.add_note(BodyNoteKind::Footnote).unwrap();
        let notes = |preview: &Preview| preview.editor.cell_notes(preview.version, cell).unwrap();
        assert_eq!(notes(&preview), [(ka, BodyNoteKind::Footnote)], "{end:?}");
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가나"), "{end:?}");
        assert_eq!(preview.cell_focus.unwrap().caret.byte, ka, "{end:?}");
        assert_eq!(preview.cell_note_to_delete(), Some(BodyNoteKind::Footnote), "{end:?}");
        // An endnote is not put in a cell yet.
        assert!(preview.add_note(BodyNoteKind::Endnote).is_err(), "{end:?}");
        preview.committed_unit(u16::from(b'X'));
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가X나"), "{end:?}");
        assert_eq!(notes(&preview), [(ka + 1, BodyNoteKind::Footnote)], "{end:?}");
        assert_eq!(preview.cell_note_to_delete(), Some(BodyNoteKind::Footnote), "{end:?}");
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(preview.cell_focus.unwrap().caret.byte, "가X나".len(), "{end:?}");
        assert_eq!(preview.cell_note_to_delete(), None, "{end:?}");
        preview.move_horizontal(Direction::Left, false);
        preview.delete_cell_note_at_caret().unwrap();
        assert!(notes(&preview).is_empty(), "{end:?}");
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("가X나"), "{end:?}");
        assert_eq!(preview.cell_focus.unwrap().caret.paragraph, cell, "{end:?}");
        preview.restore_history(false);
        assert_eq!(notes(&preview), [(ka + 1, BodyNoteKind::Footnote)], "{end:?}");
    }
}
