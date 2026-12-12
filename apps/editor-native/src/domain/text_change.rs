//! Text changes as the 이전·다음 커서 위치 history (Ctrl+= / Ctrl+Shift+=) follows them.
//!
//! Measured in Hangul 2024 with real keys (12-13): a recorded position after an edit moves with
//! the text, one inside or at the end of a deleted range goes to the range's start, one exactly
//! where text is typed stays before the new text, and one where a paragraph is split goes to the
//! start of the new paragraph. Undo moves them back.

use crate::{CellParagraph, DocumentSourceLocation, Paragraph, TableAddress};

/// A UTF-8 position in a body paragraph or a table cell's paragraph.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryPosition {
    pub paragraph: DocumentSourceLocation,
    pub byte: usize,
}

/// One edit: the text from `start` to `removed_end` became the text from `start` to
/// `inserted_end`, all three in one story (a body section or one cell). The flags say whether
/// the removed or the inserted text starts with a paragraph break.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextChange {
    pub start: StoryPosition,
    pub removed_end: StoryPosition,
    pub inserted_end: StoryPosition,
    pub removed_breaks_first: bool,
    pub inserted_breaks_first: bool,
}

/// A run of paragraphs that edits renumber together: a body section or one cell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Story {
    Body(usize),
    Cell(TableAddress, u16, u16),
}

fn story(location: DocumentSourceLocation) -> (Story, usize) {
    match location {
        DocumentSourceLocation::Body(paragraph) => (Story::Body(paragraph.section), paragraph.index),
        DocumentSourceLocation::Cell(cell) => (Story::Cell(cell.table, cell.row, cell.column), cell.paragraph),
    }
}

fn located(story: Story, index: usize) -> DocumentSourceLocation {
    match story {
        Story::Body(section) => DocumentSourceLocation::Body(Paragraph { section, index }),
        Story::Cell(table, row, column) => DocumentSourceLocation::Cell(CellParagraph { table, row, column, paragraph: index }),
    }
}

impl TextChange {
    /// The same text typed or deleted at one body position, without paragraph breaks.
    pub fn in_paragraph(paragraph: DocumentSourceLocation, bytes: std::ops::Range<usize>, inserted: usize) -> Self {
        let at = |byte| StoryPosition { paragraph, byte };
        Self {
            start: at(bytes.start), removed_end: at(bytes.end), inserted_end: at(bytes.start + inserted),
            removed_breaks_first: false, inserted_breaks_first: false,
        }
    }

    /// The change that undoes this one.
    pub fn inverse(self) -> Self {
        Self {
            start: self.start,
            removed_end: self.inserted_end,
            inserted_end: self.removed_end,
            removed_breaks_first: self.inserted_breaks_first,
            inserted_breaks_first: self.removed_breaks_first,
        }
    }

    /// Where a position recorded before this change is after it.
    pub fn map(&self, position: StoryPosition) -> StoryPosition {
        let (changed, first) = story(self.start.paragraph);
        let (removed_story, last) = story(self.removed_end.paragraph);
        let (inserted_story, inserted) = story(self.inserted_end.paragraph);
        if removed_story != changed || inserted_story != changed {
            return position;
        }
        // A body edit renumbers the tables anchored in later paragraphs, and their cells with them.
        if let (DocumentSourceLocation::Cell(cell), Story::Body(section)) = (position.paragraph, changed) {
            let anchor = cell.table.anchor;
            if anchor.section != section || anchor.index <= last {
                return position;
            }
            let table = TableAddress { anchor: Paragraph { section, index: anchor.index - last + inserted }, ..cell.table };
            return StoryPosition { paragraph: DocumentSourceLocation::Cell(CellParagraph { table, ..cell }), ..position };
        }
        let (owner, index) = story(position.paragraph);
        if owner != changed {
            return position;
        }
        let at = (index, position.byte);
        let start = (first, self.start.byte);
        let removed_end = (last, self.removed_end.byte);
        if at < start || (at == start && start == removed_end && !self.inserted_breaks_first) {
            return position;
        }
        if at <= removed_end {
            return if self.inserted_breaks_first {
                StoryPosition { paragraph: located(changed, first + 1), byte: 0 }
            } else {
                self.start
            };
        }
        if index == last {
            StoryPosition { paragraph: self.inserted_end.paragraph, byte: self.inserted_end.byte + position.byte - self.removed_end.byte }
        } else {
            StoryPosition { paragraph: located(changed, index - last + inserted), byte: position.byte }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(index: usize, byte: usize) -> StoryPosition {
        StoryPosition { paragraph: DocumentSourceLocation::Body(Paragraph { section: 0, index }), byte }
    }

    fn table(anchor: usize) -> TableAddress {
        TableAddress { anchor: Paragraph { section: 0, index: anchor }, control: 0 }
    }

    fn cell(anchor: usize, paragraph: usize, byte: usize) -> StoryPosition {
        let paragraph = CellParagraph { table: table(anchor), row: 0, column: 1, paragraph };
        StoryPosition { paragraph: DocumentSourceLocation::Cell(paragraph), byte }
    }

    fn split(index: usize, byte: usize) -> TextChange {
        TextChange {
            start: body(index, byte), removed_end: body(index, byte), inserted_end: body(index + 1, 0),
            removed_breaks_first: false, inserted_breaks_first: true,
        }
    }

    fn join(index: usize, length: usize) -> TextChange {
        TextChange {
            start: body(index, length), removed_end: body(index + 1, 0), inserted_end: body(index, length),
            removed_breaks_first: true, inserted_breaks_first: false,
        }
    }

    fn map(change: TextChange, positions: &[StoryPosition]) -> Vec<StoryPosition> {
        positions.iter().map(|&position| change.map(position)).collect()
    }

    #[test]
    fn typing_moves_later_positions_and_leaves_the_typing_point() {
        // 한글 2024: 1,8을 기록하고 1,0에서 두 글자를 치면 1,10으로, 1,5를 기록하고 1,5에서 치면 1,5에 남는다.
        let typed = TextChange::in_paragraph(body(1, 0).paragraph, 0..0, 2);
        assert_eq!(map(typed, &[body(1, 8), body(1, 0), body(0, 3), body(2, 4)]), [body(1, 10), body(1, 0), body(0, 3), body(2, 4)]);
        let typed = TextChange::in_paragraph(body(1, 0).paragraph, 5..5, 1);
        assert_eq!(typed.map(body(1, 5)), body(1, 5));
    }

    #[test]
    fn deleting_moves_later_positions_back_and_collapses_deleted_ones() {
        // 한글 2024: 1,0에서 Delete 한 번이면 1,8이 1,7로, 다섯 번이면 1,2가 1,0으로 간다. Backspace로 지운
        // 글자의 끝(1,9)도 지운 자리(1,8)로 간다.
        let deleted = TextChange::in_paragraph(body(1, 0).paragraph, 0..5, 0);
        assert_eq!(map(deleted, &[body(1, 8), body(1, 2), body(1, 5), body(1, 0), body(2, 3)]), [body(1, 3), body(1, 0), body(1, 0), body(1, 0), body(2, 3)]);
        let backspace = TextChange::in_paragraph(body(1, 0).paragraph, 8..9, 0);
        assert_eq!(map(backspace, &[body(1, 9), body(1, 10), body(1, 5)]), [body(1, 8), body(1, 9), body(1, 5)]);
    }

    #[test]
    fn splitting_moves_the_rest_of_the_paragraph_and_later_paragraphs() {
        // 한글 2024: 1,4에서 Enter를 치면 1,8은 2,4로, 3,5는 4,5로 가고, 1,4 자체는 새 문단 처음(2,0)이다.
        let enter = split(1, 4);
        assert_eq!(map(enter, &[body(1, 8), body(3, 5), body(1, 4), body(1, 3), body(0, 2)]), [body(2, 4), body(4, 5), body(2, 0), body(1, 3), body(0, 2)]);
    }

    #[test]
    fn joining_moves_the_next_paragraph_onto_the_first() {
        // 한글 2024: 2,0에서 Backspace로 붙이면 2,10은 1,20으로, 2,0은 1,10으로, 3,5는 2,5로 간다.
        let backspace = join(1, 10);
        assert_eq!(map(backspace, &[body(2, 10), body(2, 0), body(1, 10), body(1, 8), body(3, 5)]), [body(1, 20), body(1, 10), body(1, 10), body(1, 8), body(2, 5)]);
    }

    #[test]
    fn a_block_across_paragraphs_collapses_and_pulls_the_rest_up() {
        // 한글 2024: 1,3부터 2,3까지 지우면 3,5는 2,5로, 2,7은 1,7로 간다.
        let block = TextChange {
            start: body(1, 3), removed_end: body(2, 3), inserted_end: body(1, 3),
            removed_breaks_first: false, inserted_breaks_first: false,
        };
        assert_eq!(map(block, &[body(3, 5), body(2, 7), body(2, 0), body(1, 9), body(1, 1)]), [body(2, 5), body(1, 7), body(1, 3), body(1, 3), body(1, 1)]);
        // 블록을 글자 하나로 바꾸면 블록 끝 뒤는 그 글자 뒤로 간다.
        let typed = TextChange { inserted_end: body(1, 4), ..block };
        assert_eq!(typed.map(body(2, 7)), body(1, 8));
    }

    #[test]
    fn undo_puts_positions_back() {
        // 한글 2024: 1,0에서 두 글자를 친 뒤 되돌리면 1,10이 1,8로 돌아온다.
        let typed = TextChange::in_paragraph(body(1, 0).paragraph, 0..0, 2);
        assert_eq!(typed.inverse().map(body(1, 10)), body(1, 8));
        assert_eq!(typed.inverse().map(body(1, 1)), body(1, 0));
        let enter = split(1, 4);
        assert_eq!(enter.inverse(), join(1, 4));
        assert_eq!(enter.inverse().map(body(2, 4)), body(1, 8));
        assert_eq!(join(1, 10).inverse().map(body(1, 20)), body(2, 10));
    }

    #[test]
    fn cells_follow_their_own_edits_and_their_table_anchor() {
        let typed = TextChange::in_paragraph(cell(2, 0, 0).paragraph, 1..1, 3);
        assert_eq!(map(typed, &[cell(2, 0, 4), cell(2, 0, 1), cell(2, 1, 4), body(2, 4)]), [cell(2, 0, 7), cell(2, 0, 1), cell(2, 1, 4), body(2, 4)]);
        let other = cell(2, 0, 4);
        let DocumentSourceLocation::Cell(mut moved) = other.paragraph else { unreachable!() };
        moved.column = 0;
        let elsewhere = StoryPosition { paragraph: DocumentSourceLocation::Cell(moved), byte: 4 };
        assert_eq!(typed.map(elsewhere), elsewhere, "another cell of the table");
        // Enter in an earlier body paragraph moves the table to the next paragraph.
        assert_eq!(split(0, 2).map(cell(2, 0, 4)), cell(3, 0, 4));
        assert_eq!(join(0, 2).map(cell(2, 0, 4)), cell(1, 0, 4));
        assert_eq!(split(2, 0).map(cell(2, 0, 4)), cell(2, 0, 4), "an edit in the anchor paragraph leaves it");
        assert_eq!(TextChange::in_paragraph(body(1, 0).paragraph, 0..3, 0).map(cell(2, 0, 4)), cell(2, 0, 4));
    }
}
