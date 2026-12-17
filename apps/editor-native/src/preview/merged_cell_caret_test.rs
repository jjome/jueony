//! The caret in a merged table cell (12-17): Hangul 2024 gives a merged cell the caret as any
//! cell, so a click there puts the caret on its text and the inline controls work around it.

use jueony_editor_native::{BodyRuby, CellParagraph, StoryParagraph, TableSpanEdit};

use super::Preview;
use crate::selection::Direction;

/// A 2×3 table whose first cell holds `text`, merged from (0, 0) through `end`, with nothing
/// chosen; gives the merged cell's first paragraph.
fn merged_cell(text: &str, end: (u16, u16)) -> (Preview, CellParagraph) {
    let mut preview = Preview::new().unwrap();
    let base = preview.body_insertion().unwrap();
    preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 3 }, None).unwrap();
    let first = preview.cell_focus.expect("the caret is in the first cell").caret.paragraph;
    for unit in text.encode_utf16() {
        preview.committed_unit(unit);
    }
    let version = preview.editor.edit_table_span(preview.version, first.table, TableSpanEdit::Merge { start: (0, 0), end }).unwrap();
    preview.refresh_story_page(version);
    preview.cell_focus = None;
    preview.merged_cell = None;
    (preview, CellParagraph { paragraph: 0, ..first })
}

fn click_end_of(preview: &mut Preview, cell: CellParagraph) {
    let region = preview.page().unwrap().merged_cells.iter()
        .find(|region| (region.table, region.row, region.column) == (cell.table, cell.row, cell.column))
        .expect("the merged cell is drawn").bounds;
    let line = preview.editor.cell_caret_rect(preview.version, jueony_editor_native::CellTextPosition { paragraph: cell, byte: 0 }).unwrap();
    assert!(preview.begin_text_drag(region.x + region.width - 2.0, line.y + line.height / 2.0).is_some());
}

/// A click in a merged cell (over columns and over rows) puts the caret at the end of its text,
/// the cell's commands still find it, and Home/End, → into the next cell and Tab work from it.
#[test]
fn a_click_puts_the_caret_in_a_merged_cell() {
    for end in [(0, 1), (1, 0)] {
        let (mut preview, cell) = merged_cell("합친", end);
        click_end_of(&mut preview, cell);
        let focus = preview.cell_focus.expect("the caret is in the merged cell");
        assert_eq!(focus.caret, jueony_editor_native::CellTextPosition { paragraph: cell, byte: "합친".len() }, "{end:?}");
        assert_eq!((preview.chosen_merged_cell(), preview.selected_merged_cell()), (None, Some(cell)), "{end:?}");
        assert!(preview.move_cell_line_edge(false, false));
        assert_eq!(preview.cell_focus.unwrap().caret.byte, 0, "Home, {end:?}");
        assert!(preview.move_cell_line_edge(true, false));
        assert_eq!(preview.cell_focus.unwrap().caret.byte, "합친".len(), "End, {end:?}");
        preview.committed_unit(u16::from(b'X'));
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("합친X"), "{end:?}");
        // → at the cell's end goes on into the next cell the merged cell does not cover.
        preview.move_horizontal(Direction::Right, false);
        let next = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!((next.row, next.column), if end == (0, 1) { (0, 2) } else { (0, 1) }, "{end:?}");
        // ← comes back to its end; Tab backwards from the next cell comes back too.
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(preview.cell_focus.unwrap().caret, jueony_editor_native::CellTextPosition { paragraph: cell, byte: "합친X".len() }, "{end:?}");
        preview.move_table_cell(false);
        preview.move_table_cell(true);
        assert_eq!(preview.cell_focus.unwrap().caret.paragraph, cell, "{end:?}");
        // One undo takes X back.
        preview.restore_history(false);
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("합친"), "{end:?}");
    }
}

/// 글자 겹치기 in a merged cell: it goes in at the caret, ← and → cross it in two steps with the
/// caret drawn on each side, X typed in front of it goes in front, and Backspace and Delete beside
/// it meet it as in any cell.
#[test]
fn the_merged_cell_caret_crosses_a_char_overlap_in_two_steps() {
    for end in [(0, 1), (1, 0)] {
        let (mut preview, cell) = merged_cell("앞뒤", end);
        click_end_of(&mut preview, cell);
        preview.move_horizontal(Direction::Left, false);
        let at = "앞".len();
        preview.insert_char_overlap("12", 1, -3, false).unwrap();
        let story = StoryParagraph::Cell(cell);
        let overlaps = |preview: &Preview| preview.editor.story_char_overlaps(preview.version, story).unwrap()
            .into_iter().map(|(byte, _)| byte).collect::<Vec<_>>();
        assert_eq!(overlaps(&preview), [at], "{end:?}");
        assert_eq!(preview.chosen_merged_cell(), None, "the caret stays, {end:?}");
        let state = |preview: &Preview| (preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side());
        assert_eq!(state(&preview), (at, Some(true)), "{end:?}");
        let after = preview.displayed_caret_at(at, false).unwrap();
        assert_eq!(preview.cell_char_overlap_to_delete(true).map(|at| at.byte), Some(at), "{end:?}");
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(state(&preview), (at, Some(false)), "{end:?}");
        let before = preview.displayed_caret_at(at, false).unwrap();
        assert!(after.x - before.x > 5.0, "{end:?}: {before:?} {after:?}");
        assert_eq!(preview.cell_char_overlap_to_delete(false).map(|at| at.byte), Some(at), "{end:?}");
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(state(&preview), (0, None), "{end:?}");
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(state(&preview), (at, Some(false)), "{end:?}");
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(state(&preview), (at, Some(true)), "{end:?}");
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(state(&preview), (at + "뒤".len(), None), "{end:?}");
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(state(&preview), (at, Some(true)), "arriving from after it, {end:?}");
        // A click on its left half puts the caret in front of it, on its right half after it.
        preview.begin_text_drag(before.x + 1.0, before.y + before.height / 2.0).unwrap();
        assert_eq!(state(&preview), (at, Some(false)), "{end:?}");
        preview.begin_text_drag(after.x - 1.0, after.y + after.height / 2.0).unwrap();
        assert_eq!(state(&preview), (at, Some(true)), "{end:?}");
        // In front of it X goes in front and the caret stays in front.
        preview.move_horizontal(Direction::Left, false);
        preview.committed_unit(u16::from(b'X'));
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞X뒤"), "{end:?}");
        assert_eq!(overlaps(&preview), ["앞X".len()], "{end:?}");
        assert_eq!(state(&preview), ("앞X".len(), Some(false)), "{end:?}");
        // Backspace in front of it takes X back, the caret staying in front.
        preview.committed_unit(8);
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞뒤"), "{end:?}");
        assert_eq!(state(&preview), (at, Some(false)), "{end:?}");
        // 지움 from the caret in front of it takes it away and leaves the text.
        preview.delete_char_overlap_at_caret().unwrap();
        assert!(overlaps(&preview).is_empty(), "{end:?}");
        assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞뒤"), "{end:?}");
        preview.restore_history(false);
        assert_eq!(overlaps(&preview), [at], "{end:?}");
    }
}

/// A 덧말 in a merged cell keeps its two caret sides as in any cell.
#[test]
fn the_merged_cell_caret_crosses_a_ruby_in_two_steps() {
    let (mut preview, cell) = merged_cell("앞뒤", (1, 1));
    click_end_of(&mut preview, cell);
    preview.move_horizontal(Direction::Left, false);
    let ruby = BodyRuby { main: "漢字".into(), ruby: "한자".into(), below: false, style: 0 };
    preview.insert_ruby(&ruby).unwrap();
    let at = "앞".len();
    assert_eq!(preview.editor.cell_rubies(preview.version, cell).unwrap().len(), 1);
    let state = |preview: &Preview| (preview.cell_focus.unwrap().caret.byte, preview.caret_ruby_side());
    assert_eq!(state(&preview), (at, Some(true)));
    let after = preview.displayed_caret_at(at, false).unwrap();
    preview.move_horizontal(Direction::Left, false);
    assert_eq!(state(&preview), (at, Some(false)));
    let before = preview.displayed_caret_at(at, false).unwrap();
    assert!(after.x > before.x + 20.0, "{before:?} {after:?}");
    assert_eq!((preview.cell_ruby_to_delete(true), preview.cell_ruby_to_delete(false).map(|at| at.byte)), (None, Some(at)));
    preview.committed_unit(u16::from(b'Y'));
    assert_eq!(preview.editor.cell_paragraph(preview.version, cell), Ok("앞Y뒤"));
    assert_eq!(preview.editor.cell_rubies(preview.version, cell).unwrap()[0].0.byte, "앞Y".len());
    assert_eq!(state(&preview), ("앞Y".len(), Some(false)));
}
