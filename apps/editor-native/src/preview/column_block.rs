//! 칸 단위 블록 (F4), as Hangul 2024 sets it: a rectangle from the caret across the following
//! one-line paragraphs. ←→ widen it and ↑↓ take more lines; 지우기 and 복사한 모양 붙이기 act on
//! each line's part of the rectangle only.

use super::Preview;
use jueony_editor_native::{
    BodyCaretRect, DocumentError, DocumentVersion, EditReceipt, PageRect, Paragraph, ReplaceText, TextPosition, TextRange,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ColumnBlock {
    version: DocumentVersion,
    anchor: TextPosition,
    focus: TextPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColumnMove {
    Left,
    Right,
    Up,
    Down,
}

/// The part of one line between the rectangle's left and right edges: hit positions at its two
/// x edges, in order. None when the line has nothing between them.
pub(crate) fn line_part(left: usize, right: usize) -> Option<std::ops::Range<usize>> {
    let (start, end) = (left.min(right), left.max(right));
    (start < end).then_some(start..end)
}

impl Preview {
    /// F4: starts a 칸 단위 블록 at the body caret. False where the caret is not in plain body text.
    pub(crate) fn start_column_block(&mut self) -> bool {
        if self.cell_has_focus() || self.cell_view_active() || self.merged_cell.is_some() || self.has_picture_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some()
            || self.editor.caret_rect(self.version, self.caret).is_err()
        {
            return false;
        }
        self.block_selection = None;
        self.set_body_selection(self.caret, self.caret, false);
        self.column_block = Some(ColumnBlock { version: self.version, anchor: self.caret, focus: self.caret });
        true
    }

    pub(crate) fn column_block_active(&self) -> bool {
        self.column_block.is_some_and(|block| block.version == self.version)
    }

    pub(crate) fn cancel_column_block(&mut self) {
        if let Some(block) = self.column_block.take() {
            if block.version == self.version {
                self.set_body_selection(block.focus, block.focus, false);
            }
        }
    }

    /// Moves the block's far corner one character sideways or one paragraph up or down.
    pub(crate) fn move_column_block(&mut self, step: ColumnMove) -> bool {
        let Some(mut block) = self.column_block.filter(|block| block.version == self.version) else { return false };
        let Ok(text) = self.editor.paragraph(self.version, block.focus.paragraph) else { return false };
        let next = match step {
            ColumnMove::Left => text[..block.focus.byte].char_indices().next_back()
                .map(|(byte, _)| TextPosition { byte, ..block.focus }),
            ColumnMove::Right => text[block.focus.byte..].chars().next()
                .map(|ch| TextPosition { byte: block.focus.byte + ch.len_utf8(), ..block.focus }),
            ColumnMove::Up | ColumnMove::Down => {
                let index = if step == ColumnMove::Up { block.focus.paragraph.index.checked_sub(1) } else { block.focus.paragraph.index.checked_add(1) };
                index.and_then(|index| {
                    let paragraph = Paragraph { index, ..block.focus.paragraph };
                    let x = self.editor.caret_rect(self.version, block.focus).ok()?.x;
                    self.position_at_x(paragraph, x)
                })
            }
        };
        let Some(next) = next else { return false };
        block.focus = next;
        self.column_block = Some(block);
        self.caret = next;
        true
    }

    /// The body position in `paragraph`'s first line nearest to page x.
    fn position_at_x(&self, paragraph: Paragraph, x: f64) -> Option<TextPosition> {
        let start = TextPosition { paragraph, byte: 0 };
        let line = self.editor.caret_rect(self.version, start).ok()?;
        let hit = self.editor.hit_test_body(self.version, line.page_index, x, line.y + line.height / 2.0).ok().flatten()?;
        (hit.paragraph == paragraph).then_some(hit)
    }

    fn column_edges(&self, block: ColumnBlock) -> Option<(BodyCaretRect, BodyCaretRect)> {
        Some((self.editor.caret_rect(self.version, block.anchor).ok()?, self.editor.caret_rect(self.version, block.focus).ok()?))
    }

    /// Each line's part of the block, top to bottom.
    pub(crate) fn column_block_ranges(&self) -> Vec<TextRange> {
        let Some(block) = self.column_block.filter(|block| block.version == self.version) else { return Vec::new() };
        let Some((anchor, focus)) = self.column_edges(block) else { return Vec::new() };
        let (left, right) = (anchor.x.min(focus.x), anchor.x.max(focus.x));
        let section = block.anchor.paragraph.section;
        if block.focus.paragraph.section != section {
            return Vec::new();
        }
        let (first, last) = (block.anchor.paragraph.index.min(block.focus.paragraph.index), block.anchor.paragraph.index.max(block.focus.paragraph.index));
        (first..=last).filter_map(|index| {
            let paragraph = Paragraph { section, index };
            let start = self.position_at_x(paragraph, left)?;
            let end = self.position_at_x(paragraph, right)?;
            line_part(start.byte, end.byte).map(|bytes| TextRange { paragraph, bytes })
        }).collect()
    }

    /// The rectangle to shade, in page DIPs, when the whole block is on the shown page.
    pub(crate) fn column_block_rect(&self) -> Option<PageRect> {
        let block = self.column_block.filter(|block| block.version == self.version)?;
        let (anchor, focus) = self.column_edges(block)?;
        let page = self.page()?.index;
        if anchor.page_index != page || focus.page_index != page {
            return None;
        }
        let (top, bottom) = (anchor.y.min(focus.y), (anchor.y + anchor.height).max(focus.y + focus.height));
        let (left, right) = (anchor.x.min(focus.x), anchor.x.max(focus.x));
        Some(PageRect { x: left, y: top, width: (right - left).max(1.0), height: bottom - top })
    }

    /// 지우기 on the block: each line's part goes, as one undoable edit.
    pub(crate) fn delete_column_block(&mut self) -> Result<bool, DocumentError> {
        let ranges = self.column_block_ranges();
        if ranges.is_empty() {
            self.cancel_column_block();
            return Ok(false);
        }
        let caret = TextPosition { paragraph: ranges[0].paragraph, byte: ranges[0].bytes.start };
        let requests = ranges.into_iter().map(|range| ReplaceText { version: self.version, range, replacement: "" }).collect();
        let updated = self.editor.replace_text_batch(self.version, requests)?;
        self.column_block = None;
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(true)
    }

    /// 복사한 모양 붙이기 (Alt+C) on the block.
    pub(crate) fn apply_format_copy_to_column_block(&mut self) -> Result<bool, DocumentError> {
        let ranges = self.column_block_ranges();
        let block = self.column_block.take();
        let applied = self.apply_format_copy_to_ranges(&ranges);
        if applied.is_err() {
            self.column_block = block;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_part_is_ordered_and_empty_parts_are_left_out() {
        assert_eq!(line_part(3, 7), Some(3..7));
        assert_eq!(line_part(7, 3), Some(3..7));
        assert_eq!(line_part(4, 4), None);
    }

    #[test]
    fn f4_takes_the_same_columns_of_each_line_and_deletes_only_them() {
        let mut preview = Preview::new().unwrap();
        for character in "가나\t다라\t마바".chars() {
            assert!(preview.insert_character(character));
        }
        assert!(preview.committed_unit(13), "Enter");
        for character in "사아\t자차\t카타".chars() {
            assert!(preview.insert_character(character));
        }
        // The caret to the start of the first line's second column.
        let first = Paragraph { section: 0, index: 0 };
        let second_column = "가나\t".len();
        assert!(preview.set_body_selection(TextPosition { paragraph: first, byte: second_column }, TextPosition { paragraph: first, byte: second_column }, false).is_some());
        assert!(preview.start_column_block());
        assert!(preview.column_block_active());
        for step in [ColumnMove::Right, ColumnMove::Right, ColumnMove::Down] {
            assert!(preview.move_column_block(step), "{step:?}");
        }
        let ranges = preview.column_block_ranges();
        let texts: Vec<String> = ranges.iter().map(|range| preview.editor.paragraph(preview.version, range.paragraph).unwrap()[range.bytes.clone()].to_owned()).collect();
        assert_eq!(texts, ["다라", "자차"], "the same two columns of both lines");
        assert!(preview.column_block_rect().is_some());
        assert_eq!(preview.delete_column_block(), Ok(true));
        let text = |index| preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).unwrap().to_owned();
        assert_eq!((text(0), text(1)), ("가나\t\t마바".to_owned(), "사아\t\t카타".to_owned()));
        assert!(!preview.column_block_active());
    }

    #[test]
    fn alt_c_puts_the_copied_shape_on_each_line_of_the_block() {
        use jueony_editor_native::{CharacterFormat, FontWeight, FormatBodyText};
        let mut preview = Preview::new().unwrap();
        for character in "굵게 가나 다라".chars() {
            assert!(preview.insert_character(character));
        }
        assert!(preview.committed_unit(13), "Enter");
        for character in "보통 마바 사아".chars() {
            assert!(preview.insert_character(character));
        }
        let first = Paragraph { section: 0, index: 0 };
        let bold = CharacterFormat { weight: Some(FontWeight::Bold), ..CharacterFormat::default() };
        let updated = preview.editor.set_body_character_format(FormatBodyText { version: preview.version, range: TextRange { paragraph: first, bytes: 0.."굵게".len() }, format: bold }).unwrap();
        preview.refresh_formatted_body(updated);
        let at = |paragraph, byte| TextPosition { paragraph, byte };
        // Alt+C without a block copies the shape at the caret: the bold word.
        assert!(preview.set_body_selection(at(first, 0), at(first, 0), false).is_some());
        preview.capture_format_copy().unwrap();
        // F4 on "가나" of the first line, two characters right and one line down.
        let column = "굵게 ".len();
        assert!(preview.set_body_selection(at(first, column), at(first, column), false).is_some());
        assert!(preview.start_column_block());
        for step in [ColumnMove::Right, ColumnMove::Right, ColumnMove::Down] {
            assert!(preview.move_column_block(step));
        }
        assert_eq!(preview.apply_format_copy_to_column_block(), Ok(true));
        let weight = |paragraph, byte| preview.editor.body_character_format_at(preview.version, at(paragraph, byte)).unwrap().weight;
        let second = Paragraph { section: 0, index: 1 };
        assert_eq!(weight(first, column), FontWeight::Bold, "가 took the bold shape");
        assert_eq!(weight(second, column), FontWeight::Bold, "마 took it too");
        assert_eq!(weight(first, "굵게 가나 ".len()), FontWeight::Regular, "다 is outside the block");
        assert_eq!(weight(second, 0), FontWeight::Regular, "보 is left of the block");
    }
}

#[cfg(test)]
mod cell_block_format_tests {
    use super::super::Preview;
    use jueony_editor_native::{CellParagraph, CharacterFormat, FontWeight, FormatBodyText, Paragraph, TextPosition, TextRange};

    #[test]
    fn f5_then_alt_c_puts_the_copied_body_shape_on_every_cell_of_the_block() {
        let mut preview = Preview::new().unwrap();
        for character in "굵게".chars() {
            assert!(preview.insert_character(character));
        }
        assert!(preview.committed_unit(13), "Enter");
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        for character in "칸".chars() {
            assert!(preview.insert_character(character));
        }
        preview.move_table_cell(false);
        for character in "칸".chars() {
            assert!(preview.insert_character(character));
        }
        let table = preview.cell_view_location().map(|(path, _)| path.root())
            .or_else(|| preview.cell_focus.map(|cell| cell.caret.paragraph.table)).expect("in the table");
        assert!(preview.leave_table());
        let first = Paragraph { section: 0, index: 0 };
        let bold = CharacterFormat { weight: Some(FontWeight::Bold), ..CharacterFormat::default() };
        let updated = preview.editor.set_body_character_format(FormatBodyText { version: preview.version, range: TextRange { paragraph: first, bytes: 0.."굵게".len() }, format: bold }).unwrap();
        preview.refresh_formatted_body(updated);
        let at = TextPosition { paragraph: first, byte: 0 };
        assert!(preview.set_body_selection(at, at, false).is_some());
        preview.capture_format_copy().unwrap();
        // Back into the first cell, F5 for a block, and one cell to the right.
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        assert!(preview.set_cell_selection(jueony_editor_native::CellTextPosition { paragraph: cell(0), byte: 0 }, 0).is_some());
        assert!(preview.toggle_cell_block());
        preview.extend_cell_view(1, 0);
        assert_eq!(preview.cell_block_paragraphs().map(|cells| cells.len()), Some(2));
        assert_eq!(preview.apply_format_copy_to_cell_block(), Ok(true));
        for column in 0..2 {
            assert_eq!(preview.editor.cell_bold(preview.version, cell(column)), Ok(true), "cell {column}");
        }
    }
}
