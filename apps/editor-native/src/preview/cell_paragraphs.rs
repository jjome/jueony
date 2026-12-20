//! The caret in a table cell that holds more than one paragraph, as Hangul 2024 moves and edits it
//! (measured 12-16 in a private Hangul with GetPos after each action): → at a paragraph's end and
//! Ctrl+→ go to the next paragraph's start, ← and Ctrl+← back to the previous one's end, and → at
//! the cell's end goes on to the next cell; ↑/↓ go through the cell's lines, Shift+↑/↓ select
//! across its paragraphs and stop at its first or last line; Enter splits the paragraph, BackSpace
//! at its start, Delete at its end and a block across paragraphs join them.

use super::*;

/// A block across the paragraphs of the focused cell: where it began, and the caret it was made
/// with. It ends as soon as the caret is put anywhere else.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct CellSpan {
    version: DocumentVersion,
    anchor: CellTextPosition,
    caret: CellTextPosition,
}

fn ordered(left: CellTextPosition, right: CellTextPosition) -> (CellTextPosition, CellTextPosition) {
    if (left.paragraph.paragraph, left.byte) <= (right.paragraph.paragraph, right.byte) { (left, right) } else { (right, left) }
}

fn same_cell(left: CellParagraph, right: CellParagraph) -> bool {
    left.table == right.table && left.row == right.row && left.column == right.column
}

impl Preview {
    pub(super) fn cell_span_anchor(&self) -> Option<CellTextPosition> {
        let span = self.cell_span?;
        let focus = self.cell_focus?;
        (span.version == self.version && focus.caret == span.caret && focus.anchor.is_none()).then_some(span.anchor)
    }

    /// The ordered ends of a block that crosses the paragraphs of the focused cell.
    pub(crate) fn cell_span(&self) -> Option<(CellTextPosition, CellTextPosition)> {
        let anchor = self.cell_span_anchor()?;
        Some(ordered(anchor, self.cell_focus?.caret))
    }

    /// Puts the cell caret at `caret` with a block from `anchor` in the same cell.
    pub(super) fn set_cell_span(&mut self, caret: CellTextPosition, anchor: CellTextPosition) -> Option<()> {
        if anchor.paragraph == caret.paragraph || !same_cell(anchor.paragraph, caret.paragraph) {
            self.set_cell_selection(caret, anchor.byte)?;
            return Some(());
        }
        self.editor.cell_paragraph(self.version, anchor.paragraph).ok()
            .filter(|text| text.is_char_boundary(anchor.byte))?;
        self.set_cell_selection(caret, caret.byte)?;
        self.cell_span = Some(CellSpan { version: self.version, anchor, caret });
        Some(())
    }

    /// Where a block starts: the span's anchor, the same-paragraph anchor, or the caret.
    fn cell_block_anchor(&self) -> Option<CellTextPosition> {
        let focus = self.cell_focus?;
        Some(self.cell_span_anchor().unwrap_or(CellTextPosition { byte: focus.anchor.unwrap_or(focus.caret.byte), ..focus.caret }))
    }

    /// The paragraph before or after `at` in its cell, when it takes the caret.
    fn neighbouring_cell_paragraph(&self, at: CellParagraph, forward: bool) -> Option<(CellParagraph, usize)> {
        let index = if forward { at.paragraph.checked_add(1)? } else { at.paragraph.checked_sub(1)? };
        let paragraph = CellParagraph { paragraph: index, ..at };
        let length = self.editor.cell_paragraph(self.version, paragraph).ok()?.len();
        self.editor.cell_caret_rect(self.version, CellTextPosition { paragraph, byte: 0 }).ok()?;
        Some((paragraph, length))
    }

    /// The first or last caret position of the next or previous cell on the page, for → at a
    /// cell's end and ← at its start.
    fn neighbouring_cell_edge(&self, from: CellParagraph, forward: bool) -> Option<CellTextPosition> {
        let page = self.page.as_ref()?;
        let current = (from.row, from.column);
        let cells = page.table_cells.iter().chain(&page.merged_cells).filter(|cell| cell.table == from.table);
        let target = if forward {
            cells.filter(|cell| (cell.row, cell.column) > current).min_by_key(|cell| (cell.row, cell.column))
        } else {
            cells.filter(|cell| (cell.row, cell.column) < current).max_by_key(|cell| (cell.row, cell.column))
        }?;
        let first = CellParagraph { row: target.row, column: target.column, paragraph: 0, ..from };
        let caret = if forward {
            CellTextPosition { paragraph: first, byte: 0 }
        } else {
            let last = (0..4096).map(|paragraph| CellParagraph { paragraph, ..first })
                .take_while(|paragraph| self.editor.cell_paragraph(self.version, *paragraph).is_ok()).last()?;
            CellTextPosition { paragraph: last, byte: self.editor.cell_paragraph(self.version, last).ok()?.len() }
        };
        self.editor.cell_caret_rect(self.version, caret).is_ok_and(|rect| rect.page_index == page.index).then_some(caret)
    }

    /// ←/→ (and with Shift) where the cell's paragraphs matter: over a block across paragraphs, at a
    /// paragraph's edge, and at the cell's edge. False leaves the key to the one-paragraph move.
    pub(super) fn move_cell_across_paragraphs(&mut self, direction: Direction, extend: bool) -> bool {
        let Some(focus) = self.cell_focus else { return false };
        let forward = direction == Direction::Right;
        let span = self.cell_span();
        if let Some((start, end)) = span.filter(|_| !extend) {
            let at = if forward { end } else { start };
            return self.set_cell_selection(at, at.byte).is_some();
        }
        let caret = focus.caret;
        let Ok(text) = self.editor.cell_paragraph(self.version, caret.paragraph) else { return false };
        let at_edge = if forward { caret.byte == text.len() } else { caret.byte == 0 };
        let Some(anchor) = self.cell_block_anchor() else { return false };
        if !at_edge {
            if span.is_none() {
                return false;
            }
            // Shift+←/→ inside a paragraph keeps the block's anchor in the other paragraph.
            let byte = if forward {
                text[caret.byte..].chars().next().map_or(caret.byte, |next| caret.byte + next.len_utf8())
            } else {
                text[..caret.byte].char_indices().next_back().map_or(caret.byte, |(byte, _)| byte)
            };
            return self.set_cell_span(CellTextPosition { byte, ..caret }, anchor).is_some();
        }
        if !extend && focus.anchor.is_some() {
            return false;
        }
        let target = match self.neighbouring_cell_paragraph(caret.paragraph, forward) {
            Some((paragraph, length)) => CellTextPosition { paragraph, byte: if forward { 0 } else { length } },
            // A block stops at the cell's edge; the caret goes on to the next or previous cell.
            None if extend => return span.is_some(),
            None => match self.neighbouring_cell_edge(caret.paragraph, forward) {
                Some(target) => target,
                None => return false,
            },
        };
        let moved = if extend { self.set_cell_span(target, anchor) } else { self.set_cell_selection(target, target.byte).map(|_| ()) };
        moved.is_some()
    }

    /// The caret position on the line above or below the cell caret, in the same cell.
    pub(super) fn cell_line_neighbour(&self, from: CellTextPosition, down: bool) -> Option<CellTextPosition> {
        let rect = self.editor.cell_caret_rect(self.version, from).ok()?;
        let page = self.page.as_ref()?;
        let bounds = page.table_cells.iter().chain(&page.merged_cells).find(|region| {
            region.table == from.paragraph.table && region.row == from.paragraph.row && region.column == from.paragraph.column
        })?.bounds;
        let height = if rect.height.is_finite() && rect.height > 0.0 { rect.height } else { 10.0 };
        // Half-line steps cross wider line and paragraph spacing too.
        for step in 1..=8 {
            let offset = height * (0.5 + f64::from(step) * 0.5);
            let (x, y) = rect.point(rect.along(), if down { rect.line() + offset } else { rect.line() + height - offset });
            if if rect.turned { x <= bounds.x || x >= bounds.x + bounds.width } else { y <= bounds.y || y >= bounds.y + bounds.height } {
                break;
            }
            let found = self.cell_hit(x, y).filter(|next| {
                same_cell(next.paragraph, from.paragraph)
                    && self.editor.cell_caret_rect(self.version, *next).is_ok_and(|line| (line.line() - rect.line()).abs() > height / 2.0)
            });
            if let Some(found) = found {
                // A probe in the gap between paragraphs finds the right line but not the right
                // column; ask again through the middle of that line, as the body move does.
                let line = self.editor.cell_caret_rect(self.version, found).ok()?;
                let (x, y) = rect.point(rect.along(), line.line() + line.height / 2.0);
                let settled = self.cell_hit(x, y)
                    .filter(|settled| settled.paragraph == found.paragraph);
                return Some(settled.unwrap_or(found));
            }
        }
        None
    }

    /// Shift+↑/↓ in a cell: the block runs on to the line above or below, across the cell's
    /// paragraphs; at its first or last line the caret stays, as in Hangul.
    pub(crate) fn extend_cell_vertical(&mut self, down: bool) -> Option<BodyCaretRect> {
        let focus = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none())?;
        let anchor = self.cell_block_anchor()?;
        if let Some(next) = self.cell_line_neighbour(focus.caret, down) {
            self.set_cell_span(next, anchor)?;
        }
        let caret = self.cell_focus?.caret;
        let rect = self.editor.cell_caret_rect(self.version, caret).ok()?;
        Some(BodyCaretRect { page_index: rect.page_index, x: rect.x, y: rect.y, height: rect.height, turned: rect.turned })
    }

    /// PageUp/PageDown in a cell: Hangul's `MovePageUp`·`MovePageDown` take the caret out of the
    /// table into the body text (12-16, 12-17: from every cell and paragraph it landed where the
    /// same key from the body around the table lands). The caret goes up or down through the
    /// table's lines and out of it, then on through the body for what is left of `lines`.
    pub(crate) fn page_out_of_cell(&mut self, down: bool, lines: usize) -> Option<BodyCaretRect> {
        self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none())?;
        let mut moved = None;
        let mut steps = 0usize;
        while self.cell_focus.is_some() && steps < 100_000 {
            let Some(rect) = self.move_vertical_through_table(down) else { break };
            moved = Some(rect);
            steps += 1;
        }
        if self.cell_focus.is_none() && steps < lines {
            if let Some(rect) = self.move_body_visual_lines(down, false, lines - steps) {
                moved = Some(rect);
            }
        }
        moved
    }

    /// Shift+PageUp/PageDown in a cell: the block runs to the cell's start or end and the caret
    /// stays in the cell (Hangul's `MoveSelPageUp`·`MoveSelPageDown`, 12-17).
    pub(crate) fn extend_cell_to_edge(&mut self, down: bool) -> Option<BodyCaretRect> {
        let focus = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none())?;
        let anchor = self.cell_block_anchor()?;
        let mut target = CellTextPosition { paragraph: CellParagraph { paragraph: 0, ..focus.caret.paragraph }, byte: 0 };
        if down {
            target = focus.caret;
            while let Some((paragraph, length)) = self.neighbouring_cell_paragraph(target.paragraph, true) {
                target = CellTextPosition { paragraph, byte: length };
            }
            target.byte = self.editor.cell_paragraph(self.version, target.paragraph).ok()?.len();
        }
        self.set_cell_span(target, anchor)?;
        let rect = self.editor.cell_caret_rect(self.version, target).ok()?;
        Some(BodyCaretRect { page_index: rect.page_index, x: rect.x, y: rect.y, height: rect.height, turned: rect.turned })
    }

    /// Home/End (and with Shift) in a cell: the start or end of the caret's line.
    pub(crate) fn move_cell_line_edge(&mut self, end: bool, extend: bool) -> bool {
        let Some(focus) = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none()) else { return false };
        let Some(anchor) = self.cell_block_anchor() else { return false };
        let caret = focus.caret;
        let target = (|| {
            let rect = self.editor.cell_caret_rect(self.version, caret).ok()?;
            let page = self.page.as_ref()?;
            let bounds = page.table_cells.iter().chain(&page.merged_cells).find(|region| {
                region.table == caret.paragraph.table && region.row == caret.paragraph.row && region.column == caret.paragraph.column
            })?.bounds;
            let (start, length) = if rect.turned { (bounds.y, bounds.height) } else { (bounds.x, bounds.width) };
            let along = if end { start + length - 0.5 } else { start + 0.5 };
            let (x, y) = rect.point(along, rect.line() + rect.height / 2.0);
            self.cell_hit(x, y).filter(|hit| hit.paragraph == caret.paragraph)
        })().or_else(|| {
            let text = self.editor.cell_paragraph(self.version, caret.paragraph).ok()?;
            Some(CellTextPosition { byte: if end { text.len() } else { 0 }, ..caret })
        });
        let Some(target) = target else { return false };
        let moved = if extend { self.set_cell_span(target, anchor) } else { self.set_cell_selection(target, target.byte).map(|_| ()) };
        moved.is_some()
    }

    /// Ctrl+←/→ (and with Shift) in a cell: a word left or right, and over a paragraph break to the
    /// next paragraph's start or the previous one's end; at the cell's ends it stays.
    pub(crate) fn move_cell_word(&mut self, forward: bool, extend: bool) -> Option<BodyCaretRect> {
        let focus = self.cell_focus.filter(|_| !self.cell_view_active() && self.merged_cell.is_none())?;
        let anchor = self.cell_block_anchor()?;
        let caret = focus.caret;
        let text = self.editor.cell_paragraph(self.version, caret.paragraph).ok()?;
        let direction = if forward { Direction::Right } else { Direction::Left };
        let target = match super::word_delete::word_range(text, caret.byte, direction) {
            Some(range) => {
                let byte = self.out_of_cell_field(caret.paragraph, if forward { range.end } else { range.start }, forward);
                CellTextPosition { byte, ..caret }
            }
            None => match self.neighbouring_cell_paragraph(caret.paragraph, forward) {
                Some((paragraph, length)) => CellTextPosition { paragraph, byte: if forward { 0 } else { length } },
                None => caret,
            },
        };
        if extend {
            self.set_cell_span(target, anchor)?;
        } else {
            self.set_cell_selection(target, target.byte)?;
        }
        let rect = self.editor.cell_caret_rect(self.version, target).ok()?;
        Some(BodyCaretRect { page_index: rect.page_index, x: rect.x, y: rect.y, height: rect.height, turned: rect.turned })
    }

    /// Deletes a block across the cell's paragraphs; false when there is none.
    pub(super) fn delete_cell_span(&mut self) -> bool {
        let Some((start, end)) = self.cell_span() else { return false };
        self.cancel_pending_input();
        let result = self.editor.replace_cell_span(self.version, start, end, "");
        self.apply_cell_edit(result, None);
        true
    }

    /// BackSpace at a cell paragraph's start joins it to the one before; false at the first.
    pub(super) fn join_cell_paragraph_backward(&mut self) -> bool {
        let Some(focus) = self.cell_focus.filter(|focus| focus.caret.byte == 0 && focus.anchor.is_none()) else { return false };
        let Some((previous, length)) = self.neighbouring_cell_paragraph(focus.caret.paragraph, false) else { return false };
        let carried = self.ruby_at_paragraph_start(focus.caret.paragraph);
        let result = self.editor.replace_cell_span(self.version, CellTextPosition { paragraph: previous, byte: length }, focus.caret, "");
        self.apply_cell_edit(result, None);
        self.keep_ruby_side(Some(!carried));
        true
    }

    /// Whether a 덧말 stands at the start of `paragraph`. A join leaves the caret on the front
    /// side of a 덧말 it brought along and behind one that ended the paragraph before, as Hangul
    /// leaves it (12-17).
    /// A 각주/미주 mark there counts too: Hangul 2024 (12-18) left the caret in front of a mark that
    /// started the joined paragraph and after one that ended the paragraph before.
    fn ruby_at_paragraph_start(&self, paragraph: CellParagraph) -> bool {
        self.editor.cell_rubies(self.version, paragraph).is_ok_and(|rubies| rubies.iter().any(|(at, _)| at.byte == 0))
            || self.editor.cell_notes(self.version, paragraph).is_ok_and(|notes| notes.iter().any(|(byte, _)| *byte == 0))
    }

    /// Delete at a cell paragraph's end joins the next one to it; false at the last.
    pub(super) fn join_cell_paragraph_forward(&mut self) -> bool {
        let Some(focus) = self.cell_focus.filter(|focus| focus.anchor.is_none() && self.cell_span().is_none()) else { return false };
        let at_end = self.editor.cell_paragraph(self.version, focus.caret.paragraph).is_ok_and(|text| text.len() == focus.caret.byte);
        let Some((next, _)) = self.neighbouring_cell_paragraph(focus.caret.paragraph, true).filter(|_| at_end) else { return false };
        self.cancel_pending_input();
        let carried = self.ruby_at_paragraph_start(next);
        let result = self.editor.replace_cell_span(self.version, focus.caret, CellTextPosition { paragraph: next, byte: 0 }, "");
        self.apply_cell_edit(result, None);
        self.keep_ruby_side(Some(!carried));
        true
    }

    /// Enter in a cell: what is selected goes, then the paragraph splits at the caret and the caret
    /// goes to the new paragraph's start, all one undo step as in Hangul (12-17). A 덧말 at the
    /// caret goes down with it from its front side and stays from its back side.
    pub(super) fn split_focused_cell_paragraph(&mut self) {
        let Some(focus) = self.cell_focus else { return };
        let caret = focus.caret;
        let block = self.cell_span().or_else(|| focus.anchor.filter(|anchor| *anchor != caret.byte).map(|anchor| {
            ordered(CellTextPosition { byte: anchor, ..caret }, caret)
        }));
        let (start, end) = block.unwrap_or((caret, caret));
        let after_ruby = match block {
            None => self.caret_ruby_side() == Some(true),
            // A block begun on a note mark's back side leaves the mark (12-19).
            Some(_) => self.cell_block_begun_behind_note(start, end),
        };
        match self.editor.split_cell_paragraph(self.version, start, end, after_ruby) {
            Ok(receipt) => {
                self.cell_block_after_mark = None;
                self.publish_cell_caret(receipt.version, receipt.caret);
                // The caret starts the new paragraph, before a 덧말 that went along.
                self.keep_ruby_side(Some(false));
            }
            Err(_) if block.is_some() => self.show_notice("현재 셀의 입력을 적용할 수 없습니다."),
            Err(_) => self.show_notice("이 셀에서는 문단을 나눌 수 없습니다."),
        }
    }

    /// Typing (or a committed composition) over a block across the cell's paragraphs replaces it.
    pub(super) fn type_over_cell_span(&mut self, replacement: &str) -> bool {
        let Some((start, end)) = self.cell_span() else { return false };
        let result = self.editor.replace_cell_span(self.version, start, end, replacement);
        self.apply_cell_edit(result, None);
        true
    }

    /// The block's text with a line break between paragraphs, for 복사하기 and 오려 두기.
    pub(super) fn cell_span_text(&self) -> Option<String> {
        let (start, end) = self.cell_span()?;
        let mut text = String::new();
        for index in start.paragraph.paragraph..=end.paragraph.paragraph {
            let paragraph = CellParagraph { paragraph: index, ..start.paragraph };
            let source = self.editor.cell_paragraph(self.version, paragraph).ok()?;
            let from = if index == start.paragraph.paragraph { start.byte } else { 0 };
            let to = if index == end.paragraph.paragraph { end.byte } else { source.len() };
            if index != start.paragraph.paragraph {
                text.push_str("\r\n");
            }
            text.push_str(source.get(from..to)?);
        }
        Some(text)
    }

    /// The fields of the cell caret's paragraph: bytes, whether the caret steps over it whole,
    /// and Hangul's name for it.
    fn caret_cell_fields(&self) -> Vec<(std::ops::Range<usize>, bool, &'static str)> {
        let Some(focus) = self.cell_focus else { return Vec::new() };
        self.editor.cell_fields(self.version, focus.caret.paragraph).unwrap_or_default()
    }

    /// ←/→ (and with Shift) on the edge of a 상호 참조 or another field the caret steps over:
    /// the caret goes to its other edge in one step, as in Hangul 2024 (12-17: GetPos 1 → 20 over
    /// 가[갈피1]나). False when no such field is there.
    pub(super) fn step_over_cell_field(&mut self, direction: Direction, extend: bool) -> bool {
        let Some(focus) = self.cell_focus else { return false };
        if !extend && focus.anchor.is_some_and(|anchor| anchor != focus.caret.byte) {
            return false;
        }
        let caret = focus.caret;
        let target = self.caret_cell_fields().into_iter().filter(|(_, whole, _)| *whole).find_map(|(bytes, _, _)| match direction {
            Direction::Right if bytes.start == caret.byte => Some(bytes.end),
            Direction::Left if bytes.end == caret.byte => Some(bytes.start),
            _ => None,
        });
        let Some(byte) = target else { return false };
        let anchor = extend.then(|| focus.anchor.unwrap_or(caret.byte));
        self.cell_focus = Some(CellFocus { caret: CellTextPosition { byte, ..caret }, anchor });
        self.notice = None;
        true
    }

    /// `byte` of the cell caret's paragraph, out of a field the caret steps over: to its end going
    /// forward, to its start going back.
    pub(super) fn out_of_cell_field(&self, paragraph: CellParagraph, byte: usize, forward: bool) -> usize {
        self.editor.cell_fields(self.version, paragraph).unwrap_or_default().into_iter()
            .find(|(bytes, whole, _)| *whole && bytes.start < byte && byte < bytes.end)
            .map_or(byte, |(bytes, _, _)| if forward { bytes.end } else { bytes.start })
    }

    /// The field BackSpace (`back`) or Delete would meet at the plain cell caret, by Hangul's name
    /// for it: Hangul 2024 asks "[상호 참조] 를 지울까요?" there and 지움 takes the field away
    /// (12-17; also "[하이퍼링크] 를"·"[누름틀] 을" on a link's or 누름틀's outer edge).
    pub(crate) fn cell_field_to_delete(&self, back: bool) -> Option<&'static str> {
        let focus = self.cell_focus.filter(|focus| focus.anchor.is_none_or(|anchor| anchor == focus.caret.byte))?;
        if self.cell_span().is_some() || self.cell_view_active() || self.merged_cell.is_some() {
            return None;
        }
        let byte = focus.caret.byte;
        // Inside a 누름틀's or link's edge Hangul asks for BackSpace at its start and Delete at its
        // end (12-17); the other key there takes one of its characters.
        let inside = self.cell_caret_inside_field();
        self.caret_cell_fields().into_iter()
            .find(|(bytes, whole, _)| match (back, inside) {
                (true, Some(true)) => !whole && bytes.start == byte,
                (false, Some(false)) => !whole && bytes.end == byte,
                (_, Some(_)) => false,
                (true, None) => bytes.end == byte,
                (false, None) => bytes.start == byte,
            })
            .map(|(_, _, label)| label)
    }

    /// 지움 for the field [`Self::cell_field_to_delete`] finds: it goes with its text as one undo
    /// step and the caret stays where it began.
    pub(crate) fn delete_cell_field_at_caret(&mut self, back: bool) -> Result<(), DocumentError> {
        if self.cell_field_to_delete(back).is_none() {
            return Err(DocumentError::InvalidRange);
        }
        let caret = self.cell_focus.ok_or(DocumentError::InvalidRange)?.caret;
        // The engine finds the field by the edge it ends at (`back`) or starts at.
        let ends_here = match self.cell_caret_inside_field() {
            Some(at_start) => !at_start,
            None => back,
        };
        let (version, at) = self.editor.delete_cell_field(self.version, caret, ends_here)?;
        self.cancel_pending_input();
        self.publish_cell_caret(version, at);
        self.cell_field_side = None;
        Ok(())
    }

    /// The edge of a 누름틀 or link the plain cell caret stands inside of: `Some(true)` the start
    /// of the field beginning there, `Some(false)` the end of the one ending there; `None` where
    /// the caret is outside, as it is wherever it was put by other means.
    pub(crate) fn cell_caret_inside_field(&self) -> Option<bool> {
        let focus = self.cell_focus.filter(|focus| focus.anchor.is_none_or(|anchor| anchor == focus.caret.byte))?;
        let (version, caret, at_start) = self.cell_field_side?;
        (version == self.version && caret == focus.caret).then_some(at_start)
    }

    fn set_cell_field_side(&mut self, at_start: Option<bool>) {
        self.cell_field_side = match (self.cell_focus, at_start) {
            (Some(focus), Some(at_start)) => Some((self.version, focus.caret, at_start)),
            _ => None,
        };
    }

    /// ←/→ on the edge of a 누름틀 or link changes sides without moving: Hangul 2024 stops inside
    /// each edge as well as outside it (12-17: GetPos 1 → 9 going into 가[링크]나 and 11 → 19
    /// coming out). False when there is no such edge to cross.
    pub(super) fn step_through_cell_field_edge(&mut self, direction: Direction) -> bool {
        let Some(focus) = self.cell_focus else { return false };
        if focus.anchor.is_some_and(|anchor| anchor != focus.caret.byte) {
            return false;
        }
        let byte = focus.caret.byte;
        let fields = self.caret_cell_fields();
        let enterable = |start: bool| fields.iter().any(|(bytes, whole, _)| !whole && if start { bytes.start == byte } else { bytes.end == byte });
        let side = match (direction, self.cell_caret_inside_field()) {
            (Direction::Right, Some(false)) | (Direction::Left, Some(true)) => None,
            (Direction::Right, None) if enterable(true) => Some(true),
            (Direction::Left, None) if enterable(false) => Some(false),
            _ => return false,
        };
        self.set_cell_field_side(side);
        self.notice = None;
        true
    }

    /// After ← or → took the cell caret from within a 누름틀 or link (`from`, inside the edge
    /// `was_inside` there) onto its edge, it stands inside that edge.
    pub(super) fn arrive_at_cell_field_edge(&mut self, direction: Direction, from: usize, was_inside: Option<bool>) {
        let Some(focus) = self.cell_focus else { return };
        let byte = focus.caret.byte;
        let within = |bytes: &std::ops::Range<usize>| {
            (bytes.start < from && from < bytes.end) || (from == bytes.start && was_inside == Some(true))
                || (from == bytes.end && was_inside == Some(false))
        };
        let side = self.caret_cell_fields().into_iter().filter(|(bytes, whole, _)| !whole && within(bytes)).find_map(|(bytes, _, _)| match direction {
            Direction::Right if bytes.end == byte => Some(false),
            Direction::Left if bytes.start == byte => Some(true),
            _ => None,
        });
        self.set_cell_field_side(side);
    }

    /// Whether the plain cell caret is within a 누름틀 or link: in its text or inside an edge.
    pub(super) fn cell_caret_in_field(&self) -> bool {
        let Some(focus) = self.cell_focus else { return false };
        let byte = focus.caret.byte;
        self.cell_caret_inside_field().is_some()
            || self.caret_cell_fields().iter().any(|(bytes, whole, _)| !whole && bytes.start < byte && byte < bytes.end)
    }

    /// After BackSpace or Delete within such a field (`was_inside`), a caret left on its edge
    /// stays inside it.
    pub(super) fn keep_inside_cell_field(&mut self, was_inside: bool) {
        let Some(focus) = self.cell_focus.filter(|_| was_inside) else { return };
        let byte = focus.caret.byte;
        let side = self.caret_cell_fields().into_iter().filter(|(_, whole, _)| !whole)
            .find_map(|(bytes, _, _)| if bytes.start == byte { Some(true) } else if bytes.end == byte { Some(false) } else { None });
        if side.is_some() {
            self.set_cell_field_side(side);
        }
    }

    /// Text typed with the cell caret inside the edge of a 누름틀 or link goes into the field, as
    /// in Hangul 2024; false when the caret is not there or the edit cannot be made.
    pub(super) fn type_into_cell_field_edge(&mut self, bytes: &std::ops::Range<usize>, text: &str) -> bool {
        let Some(focus) = self.cell_focus else { return false };
        // An empty 누름틀 at the caret takes the text, and the caret stays in it.
        if bytes.is_empty() && bytes.start == focus.caret.byte && !text.is_empty()
            && self.editor.empty_cell_field_guides(self.version).is_ok_and(|guides| guides.iter().any(|(at, _)| *at == focus.caret))
        {
            let request = ReplaceCellText {
                version: self.version, range: CellTextRange { paragraph: focus.caret.paragraph, bytes: bytes.clone() }, replacement: text,
            };
            let Ok(receipt) = self.editor.replace_cell_text(request) else { return false };
            self.publish_cell_caret(receipt.version, receipt.caret);
            self.set_cell_field_side(Some(false));
            return true;
        }
        let Some(at_start) = self.cell_caret_inside_field() else { return false };
        if !bytes.is_empty() || bytes.start != focus.caret.byte || text.is_empty() {
            return false;
        }
        let Ok((version, caret)) = self.editor.type_into_cell_field(self.version, focus.caret, at_start, text) else { return false };
        self.publish_cell_caret(version, caret);
        // Typed at its end the caret is still inside that edge; from its start it is in its text.
        self.set_cell_field_side((!at_start).then_some(false));
        true
    }

    /// The marks that show a block across the cell's paragraphs.
    pub(crate) fn cell_span_fragments(&self) -> Vec<jueony_editor_native::CellSearchFragment> {
        let Some((start, end)) = self.cell_span() else { return Vec::new() };
        let mut fragments = Vec::new();
        for index in start.paragraph.paragraph..=end.paragraph.paragraph {
            let paragraph = CellParagraph { paragraph: index, ..start.paragraph };
            let Ok(text) = self.editor.cell_paragraph(self.version, paragraph) else { break };
            let from = if index == start.paragraph.paragraph { start.byte } else { 0 };
            let to = if index == end.paragraph.paragraph { end.byte } else { text.len() };
            if from < to {
                if let Ok(found) = self.editor.cell_search_fragments(
                    self.version, jueony_editor_native::CellSearchLocation::Direct(paragraph), from..to,
                ) {
                    fragments.extend(found);
                }
            }
        }
        fragments
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2×2 table after a body paragraph, its first cell typed as in Hangul's measurement:
    /// 가나다 Enter 라마바사 Enter 아자.
    fn three_paragraph_cell() -> Preview {
        typed_cell(["가나다", "라마바사", "아자"])
    }

    /// A 2×2 table after a body paragraph, its first cell typed with Enter between `lines`.
    fn typed_cell<const N: usize>(lines: [&str; N]) -> Preview {
        let mut preview = Preview::new().unwrap();
        assert!(preview.insert_character('앞'));
        assert!(preview.committed_unit(13));
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 2, columns: 2 }, None).unwrap();
        for (index, text) in lines.into_iter().enumerate() {
            if index > 0 {
                assert!(preview.committed_unit(13), "Enter splits the cell paragraph");
            }
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
        }
        preview
    }

    fn texts(preview: &Preview) -> Vec<String> {
        let table = preview.cell_focus.unwrap().caret.paragraph.table;
        (0..8).map_while(|paragraph| {
            preview.editor.cell_paragraph(preview.version, CellParagraph { table, row: 0, column: 0, paragraph }).ok().map(str::to_owned)
        }).collect()
    }

    fn at(preview: &Preview) -> (u16, u16, usize, usize) {
        let caret = preview.cell_focus.unwrap().caret;
        (caret.paragraph.row, caret.paragraph.column, caret.paragraph.paragraph, caret.byte)
    }

    fn put(preview: &mut Preview, paragraph: usize, byte: usize) {
        let mut caret = preview.cell_focus.unwrap().caret;
        caret.paragraph = CellParagraph { row: 0, column: 0, paragraph, ..caret.paragraph };
        caret.byte = byte;
        preview.set_cell_selection(caret, byte).unwrap();
    }

    const KA: usize = "가".len();

    #[test]
    fn enter_in_a_cell_splits_its_paragraph_and_the_caret_follows_like_hangul() {
        let mut preview = three_paragraph_cell();
        assert_eq!(texts(&preview), ["가나다", "라마바사", "아자"]);
        assert_eq!(at(&preview), (0, 0, 2, 2 * KA));
        // Enter in the middle of 라마|바사 leaves 라마 / 바사 with the caret at the new start.
        put(&mut preview, 1, 2 * KA);
        assert!(preview.committed_unit(13));
        assert_eq!(texts(&preview), ["가나다", "라마", "바사", "아자"]);
        assert_eq!(at(&preview), (0, 0, 2, 0));
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가나다", "라마바사", "아자"], "one undo puts it back");
    }

    /// Hangul 2024 (12-17): Enter over 나다 / 라 leaves 가 / 마바사 / 아자, and one 되돌리기 brings
    /// back the three paragraphs as they were.
    #[test]
    fn enter_over_a_block_across_cell_paragraphs_is_one_undo_step_like_hangul() {
        let mut preview = three_paragraph_cell();
        put(&mut preview, 0, KA);
        assert!(preview.extend_cell_vertical(true).is_some());
        assert!(preview.committed_unit(13));
        assert_eq!(texts(&preview), ["가", "마바사", "아자"]);
        assert_eq!(at(&preview), (0, 0, 1, 0));
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가나다", "라마바사", "아자"], "one undo puts it back");
        // A block inside one paragraph too.
        put(&mut preview, 1, KA);
        preview.move_horizontal(Direction::Right, true);
        assert!(preview.committed_unit(13));
        assert_eq!(texts(&preview), ["가나다", "라", "바사", "아자"]);
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가나다", "라마바사", "아자"]);
    }

    /// Hangul 2024 (12-16, 12-17): PageUp and PageDown take the caret out of the table into the
    /// body, and Shift+PageUp/PageDown select to the cell's start or end and stay in it.
    #[test]
    fn page_keys_in_a_cell_go_out_of_the_table_like_hangul() {
        let mut preview = three_paragraph_cell();
        let anchor = preview.cell_focus.unwrap().caret.paragraph.table.anchor;
        put(&mut preview, 1, KA);
        assert!(preview.page_out_of_cell(false, 10).is_some());
        assert!(preview.cell_focus.is_none(), "out of the table");
        assert_eq!(preview.caret, TextPosition { paragraph: Paragraph { index: anchor.index - 1, ..anchor }, byte: 0 });
        let mut preview = three_paragraph_cell();
        put(&mut preview, 0, KA);
        assert!(preview.page_out_of_cell(true, 10).is_some());
        assert!(preview.cell_focus.is_none(), "out of the table");
        assert!(preview.caret.paragraph.index > anchor.index, "{:?}", preview.caret);
        // Shift+PageDown and Shift+PageUp.
        let mut preview = three_paragraph_cell();
        put(&mut preview, 0, KA);
        assert!(preview.extend_cell_to_edge(true).is_some());
        assert_eq!(at(&preview), (0, 0, 2, 2 * KA));
        assert_eq!(preview.cell_span_text().as_deref(), Some("나다\r\n라마바사\r\n아자"));
        put(&mut preview, 2, KA);
        assert!(preview.extend_cell_to_edge(false).is_some());
        assert_eq!(at(&preview), (0, 0, 0, 0));
        assert_eq!(preview.cell_span_text().as_deref(), Some("가나다\r\n라마바사\r\n아"));
    }

    #[test]
    fn arrows_cross_the_paragraphs_of_a_cell_like_hangul() {
        let mut preview = three_paragraph_cell();
        // → at 가나다's end goes to 라마바사's start, ← comes back.
        put(&mut preview, 0, 3 * KA);
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(at(&preview), (0, 0, 1, 0));
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(at(&preview), (0, 0, 0, 3 * KA));
        // ← at the cell's start stays; → at its end goes to the next cell's start.
        put(&mut preview, 0, 0);
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(at(&preview), (0, 0, 0, 0));
        put(&mut preview, 2, 2 * KA);
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(at(&preview), (0, 1, 0, 0));
        // ↓ from 가|나다 goes to 라|마바사 and 아|자, then to the cell below; ↑ comes back.
        put(&mut preview, 0, KA);
        assert!(preview.move_vertical_through_table(true).is_some());
        assert_eq!(at(&preview), (0, 0, 1, KA));
        assert!(preview.move_vertical_through_table(true).is_some());
        assert_eq!(at(&preview), (0, 0, 2, KA));
        assert!(preview.move_vertical_through_table(true).is_some());
        assert_eq!((at(&preview).0, at(&preview).2), (1, 0));
        put(&mut preview, 1, KA);
        assert!(preview.move_vertical_through_table(false).is_some());
        assert_eq!(at(&preview), (0, 0, 0, KA));
        // Ctrl+→ from 가|나다 goes to its end, then to 라마바사's start; Ctrl+← goes back.
        put(&mut preview, 0, KA);
        assert!(preview.move_cell_word(true, false).is_some());
        assert_eq!(at(&preview), (0, 0, 0, 3 * KA));
        assert!(preview.move_cell_word(true, false).is_some());
        assert_eq!(at(&preview), (0, 0, 1, 0));
        assert!(preview.move_cell_word(false, false).is_some());
        assert_eq!(at(&preview), (0, 0, 0, 3 * KA));
        // At the cell's last character Ctrl+→ stays.
        put(&mut preview, 2, 2 * KA);
        assert!(preview.move_cell_word(true, false).is_some());
        assert_eq!(at(&preview), (0, 0, 2, 2 * KA));
        // Home and End go to the line's ends.
        put(&mut preview, 1, 2 * KA);
        assert!(preview.move_cell_line_edge(false, false));
        assert_eq!(at(&preview), (0, 0, 1, 0));
        assert!(preview.move_cell_line_edge(true, false));
        assert_eq!(at(&preview), (0, 0, 1, 4 * KA));
    }

    #[test]
    fn backspace_and_delete_join_cell_paragraphs_like_hangul() {
        let mut preview = three_paragraph_cell();
        put(&mut preview, 1, 0);
        assert!(preview.committed_unit(8), "BackSpace at 라마바사's start");
        assert_eq!(texts(&preview), ["가나다라마바사", "아자"]);
        assert_eq!(at(&preview), (0, 0, 0, 3 * KA));
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가나다", "라마바사", "아자"]);
        put(&mut preview, 0, 3 * KA);
        preview.delete();
        assert_eq!(texts(&preview), ["가나다라마바사", "아자"], "Delete at 가나다's end");
        assert_eq!(at(&preview), (0, 0, 0, 3 * KA));
        // Delete at the cell's last end and BackSpace at its start change nothing.
        let version = preview.version;
        put(&mut preview, 1, 2 * KA);
        preview.delete();
        put(&mut preview, 0, 0);
        preview.committed_unit(8);
        assert_eq!(preview.version, version);
        // Ctrl+BackSpace at a paragraph's start joins too.
        put(&mut preview, 1, 0);
        preview.delete_word(Direction::Left);
        assert_eq!(texts(&preview), ["가나다라마바사아자"]);
    }

    /// The table's own 상호 참조 (its number), shown as `shown`, at the cell caret.
    fn insert_table_reference(preview: &mut Preview, shown: &str) {
        let table = preview.reference_targets()[0].first().expect("the table is listed").clone();
        let reference = crate::cross_reference_dialog::Reference { kind: 0, content: 1, target: table.target, shown: shown.into(), link: false, open: 0 };
        preview.insert_cross_reference(&reference).unwrap();
    }

    /// A 1×2 table after a body paragraph whose first cell holds 가[12]나: a 상호 참조 put in with
    /// the caret after 가, as Ctrl+K,R does there.
    fn referenced_cell() -> Preview {
        let mut preview = Preview::new().unwrap();
        assert!(preview.insert_character('앞'));
        assert!(preview.committed_unit(13));
        let base = preview.body_insertion().unwrap();
        preview.insert_table(base, jueony_editor_native::TableDimensions { rows: 1, columns: 2 }, None).unwrap();
        for character in "가나".chars() {
            assert!(preview.insert_character(character));
        }
        put(&mut preview, 0, KA);
        insert_table_reference(&mut preview, "12");
        assert_eq!(at(&preview), (0, 0, 0, KA + 2), "the caret follows the reference");
        preview
    }

    /// Batch 17 left a cell that took no typing once a 상호 참조 was in it. Hangul 2024 (12-17,
    /// GetPos after each action in 가[갈피1]나): the caret goes on typing after the reference,
    /// steps over it in one step each way, and text typed on its edges goes outside it.
    #[test]
    fn a_cell_with_a_cross_reference_takes_typing_and_the_caret_steps_over_it_like_hangul() {
        let mut preview = referenced_cell();
        assert!(preview.insert_character('다'), "typing right after the reference");
        assert_eq!(texts(&preview), ["가12다나"]);
        assert_eq!(at(&preview), (0, 0, 0, 2 * KA + 2));
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가12나"]);
        // → from in front of it goes behind it, ← comes back; Shift+→ selects it whole.
        put(&mut preview, 0, KA);
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(at(&preview), (0, 0, 0, KA + 2));
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(at(&preview), (0, 0, 0, 2 * KA + 2));
        preview.move_horizontal(Direction::Left, false);
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(at(&preview), (0, 0, 0, KA));
        preview.move_horizontal(Direction::Right, true);
        assert_eq!(preview.cell_focus.unwrap().anchor, Some(KA));
        assert_eq!(at(&preview), (0, 0, 0, KA + 2));
        // Ctrl+→ never stops inside it.
        put(&mut preview, 0, 0);
        assert!(preview.move_cell_word(true, false).is_some());
        assert!(at(&preview).3 == KA || at(&preview).3 >= KA + 2, "{:?}", at(&preview));
        // Typed in front of it the text stays outside it.
        put(&mut preview, 0, KA);
        assert!(preview.insert_character('X'));
        assert_eq!(texts(&preview), ["가X12나"]);
        let table = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!(preview.editor.cell_fields(preview.version, table).unwrap()[0].0, KA + 1..KA + 3);
    }

    /// Hangul 2024 (12-17): BackSpace right after a 상호 참조 and Delete right in front of it ask
    /// "[상호 참조] 를 지울까요?"; 지움 takes it and its text away as one undo step. The keys alone
    /// leave it (the window asks first).
    #[test]
    fn backspace_and_delete_beside_a_cross_reference_in_a_cell_take_it_away_whole() {
        let mut preview = referenced_cell();
        assert_eq!(preview.cell_field_to_delete(true), Some("상호 참조"));
        assert_eq!(preview.cell_field_to_delete(false), None);
        assert!(preview.committed_unit(8));
        assert_eq!(texts(&preview), ["가12나"], "BackSpace alone leaves it");
        preview.delete_cell_field_at_caret(true).unwrap();
        assert_eq!(texts(&preview), ["가나"]);
        assert_eq!(at(&preview), (0, 0, 0, KA));
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가12나"], "one undo brings it back");
        put(&mut preview, 0, KA);
        assert_eq!(preview.cell_field_to_delete(false), Some("상호 참조"));
        preview.delete();
        assert_eq!(texts(&preview), ["가12나"], "Delete alone leaves it");
        preview.delete_cell_field_at_caret(false).unwrap();
        assert_eq!(texts(&preview), ["가나"]);
        // BackSpace on the character in front of it is plain.
        let mut preview = referenced_cell();
        put(&mut preview, 0, KA);
        assert!(preview.committed_unit(8));
        assert_eq!(texts(&preview), ["12나"]);
    }

    /// Hangul 2024 (12-17): Enter in front of a 상호 참조 takes it to the new paragraph, behind it
    /// leaves it; in a cell of several paragraphs a reference goes into any of them and the caret
    /// and typing go on there.
    #[test]
    fn enter_beside_a_cross_reference_and_references_in_a_cell_of_several_paragraphs() {
        let mut preview = referenced_cell();
        assert!(preview.committed_unit(13));
        assert_eq!(texts(&preview), ["가12", "나"]);
        assert_eq!(at(&preview), (0, 0, 1, 0));
        preview.restore_history(false);
        put(&mut preview, 0, KA);
        assert!(preview.committed_unit(13));
        assert_eq!(texts(&preview), ["가", "12나"]);
        // → at 가's end goes to the next paragraph's start, then over the reference.
        put(&mut preview, 0, KA);
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(at(&preview), (0, 0, 1, 0));
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(at(&preview), (0, 0, 1, 2));
        // A second reference at the end of the second paragraph; typing goes on after it.
        put(&mut preview, 1, 2 + KA);
        insert_table_reference(&mut preview, "1");
        assert!(preview.insert_character('끝'));
        assert_eq!(texts(&preview), ["가", "12나1끝"]);
        // ↑ goes to the first paragraph; BackSpace at the second's start joins them with both.
        assert!(preview.move_vertical_through_table(false).is_some());
        assert_eq!(at(&preview).2, 0);
        put(&mut preview, 1, 0);
        assert!(preview.committed_unit(8));
        assert_eq!(texts(&preview), ["가12나1끝"]);
        let paragraph = preview.cell_focus.unwrap().caret.paragraph;
        assert_eq!(preview.editor.cell_fields(preview.version, paragraph).unwrap().len(), 2);
    }

    #[test]
    fn a_block_across_cell_paragraphs_is_selected_deleted_and_typed_over_like_hangul() {
        let mut preview = three_paragraph_cell();
        // Shift+↓ from 가|나다 selects 나다 / 라, and Shift+→ one more character.
        put(&mut preview, 0, KA);
        assert!(preview.extend_cell_vertical(true).is_some());
        assert_eq!(at(&preview), (0, 0, 1, KA));
        let start = CellTextPosition { byte: KA, paragraph: CellParagraph { paragraph: 0, ..preview.cell_focus.unwrap().caret.paragraph } };
        assert_eq!(preview.cell_span().map(|(from, _)| from), Some(start));
        preview.move_horizontal(Direction::Right, true);
        assert_eq!(at(&preview), (0, 0, 1, 2 * KA));
        assert_eq!(preview.cell_span_text().as_deref(), Some("나다\r\n라마"));
        assert!(!preview.cell_span_fragments().is_empty(), "the block is drawn");
        // Shift+↓ twice more stops at the cell's last line.
        assert!(preview.extend_cell_vertical(true).is_some());
        assert!(preview.extend_cell_vertical(true).is_some());
        assert_eq!(at(&preview).2, 2);
        assert!(preview.cell_span().is_some());
        // Typing over it replaces the whole block in one edit.
        put(&mut preview, 0, KA);
        assert!(preview.extend_cell_vertical(true).is_some());
        assert!(preview.insert_character('X'));
        assert_eq!(texts(&preview), ["가X마바사", "아자"]);
        assert_eq!(at(&preview), (0, 0, 0, KA + 1));
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가나다", "라마바사", "아자"]);
        // Delete takes it away; ← over a block goes to its start.
        put(&mut preview, 0, KA);
        assert!(preview.extend_cell_vertical(true).is_some());
        preview.delete();
        assert_eq!(texts(&preview), ["가마바사", "아자"]);
        assert_eq!(at(&preview), (0, 0, 0, KA));
        put(&mut preview, 0, KA);
        assert!(preview.move_cell_word(true, true).is_some());
        assert!(preview.move_cell_word(true, true).is_some());
        assert_eq!(at(&preview), (0, 0, 1, 0));
        preview.move_horizontal(Direction::Left, false);
        assert_eq!(at(&preview), (0, 0, 0, KA));
        assert!(preview.cell_span().is_none());
    }

    /// Hangul 2024 converts a block across the paragraphs of a cell (12-14) and one 되돌리기 brings
    /// all of it back (12-17). 글자 바꾸기 and 한글로 바꾸기 change just the block's part of each
    /// paragraph, one undo step each, and the block stays over the result in its direction.
    #[test]
    fn a_block_across_cell_paragraphs_converts_in_one_undo_step_like_hangul() {
        let mut preview = typed_cell(["가韓國ab", "cd大學나", "아자"]);
        let original = texts(&preview);
        let cell = CellParagraph { paragraph: 0, ..preview.cell_focus.unwrap().caret.paragraph };
        let position = |paragraph, byte| CellTextPosition { paragraph: CellParagraph { paragraph, ..cell }, byte };
        let (start, end) = (position(0, KA), position(1, "cd大學".len()));
        preview.set_cell_span(end, start).unwrap();
        assert_eq!(preview.cell_conversion_span(), Some(jueony_editor_native::CellConversionSpan::Paragraphs { start, end }));
        assert!(preview.has_character_conversion_block());
        // 대문자로: the block keeps its ends.
        assert_eq!(preview.convert_selected_characters(jueony_editor_native::CharacterConversion::Case(0)), Ok(true));
        assert_eq!(texts(&preview), ["가韓國AB", "CD大學나", "아자"]);
        assert_eq!(preview.cell_span(), Some((start, end)));
        // 한글로 바꾸기 with 漢字(한글): the brackets go in each paragraph and the block's end moves.
        let mut never = |_: char, _: &[char]| -> Option<char> { panic!("one reading each") };
        let options = crate::hangul_conversion::Options { bracket: true, ..crate::hangul_conversion::Options::DEFAULT };
        assert_eq!(preview.convert_selected_to_hangul(options, &mut never), Ok(true));
        assert_eq!(texts(&preview), ["가韓國(한국)AB", "CD大學(대학)나", "아자"]);
        assert_eq!(preview.cell_span(), Some((start, position(1, "CD大學(대학)".len()))));
        assert_eq!(at(&preview), (0, 0, 1, "CD大學(대학)".len()), "the caret stays at the block's end");
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가韓國AB", "CD大學나", "아자"], "one undo step");
        preview.restore_history(false);
        assert_eq!(texts(&preview), original, "one undo step");
        // A block made backwards keeps its caret at the start, 표시 방식 한글.
        preview.set_cell_span(start, end).unwrap();
        assert_eq!(preview.convert_selected_to_hangul(crate::hangul_conversion::Options::DEFAULT, &mut never), Ok(true));
        assert_eq!(texts(&preview), ["가한국ab", "cd대학나", "아자"]);
        assert_eq!(preview.cell_span(), Some((start, position(1, "cd대학".len()))));
        assert_eq!(at(&preview), (0, 0, 0, KA));
        preview.restore_history(false);
        assert_eq!(texts(&preview), original);
    }

    /// Hangul 2024's own file (12-17: a 누름틀 holding 링크 between 가 and 나 in a cell). Its
    /// edges each have a caret place outside and inside (GetPos 0, 1, 9, 10, 11, 19, 20 for →),
    /// text typed at an inside place goes into it, BackSpace and Delete inside take its letters
    /// and leave the caret inside, and only BackSpace inside its start or Delete inside its end
    /// (or the outside places' keys toward it) ask to take it away.
    #[test]
    fn the_caret_stops_inside_and_outside_a_click_here_field_s_edges_like_hangul() {
        let fixture: &[u8] = include_bytes!("../../../../engine/rhwp-wrap/tests/fixtures/hangul-click-here-cell.hwpx");
        let scratch = tempfile::tempdir().unwrap();
        let source = scratch.path().join("click.hwpx");
        std::fs::write(&source, fixture).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(source).unwrap();
        let table = preview.editor.source_locations(preview.version).unwrap().find_map(|location| match location {
            DocumentSourceLocation::Cell(cell) => Some(cell.table),
            _ => None,
        }).expect("the table");
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        preview.set_cell_selection(CellTextPosition { paragraph: cell, byte: 0 }, 0).unwrap();
        assert_eq!(texts(&preview), ["가링크나"]);
        let stop = |preview: &Preview| (at(preview).3, preview.cell_caret_inside_field());
        let mut stops = Vec::new();
        for _ in 0..6 {
            preview.move_horizontal(Direction::Right, false);
            stops.push(stop(&preview));
        }
        assert_eq!(stops, [(KA, None), (KA, Some(true)), (2 * KA, None), (3 * KA, Some(false)), (3 * KA, None), (4 * KA, None)]);
        let mut stops = Vec::new();
        for _ in 0..6 {
            preview.move_horizontal(Direction::Left, false);
            stops.push(stop(&preview));
        }
        assert_eq!(stops, [(3 * KA, None), (3 * KA, Some(false)), (2 * KA, None), (KA, Some(true)), (KA, None), (0, None)]);
        // Inside its start X goes into it (Hangul: X링크, caret 10).
        preview.move_horizontal(Direction::Right, false);
        preview.move_horizontal(Direction::Right, false);
        assert!(preview.insert_character('X'));
        assert_eq!(texts(&preview), ["가X링크나"]);
        assert_eq!(stop(&preview), (KA + 1, None));
        assert_eq!(preview.editor.cell_fields(preview.version, cell).unwrap()[0].0, KA..3 * KA + 1);
        // Inside its end Y goes into it and the caret stays inside (Hangul: X링크Y, caret 13).
        preview.move_horizontal(Direction::Right, false);
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(stop(&preview), (3 * KA + 1, Some(false)));
        assert!(preview.insert_character('Y'));
        assert_eq!(texts(&preview), ["가X링크Y나"]);
        assert_eq!(stop(&preview), (3 * KA + 2, Some(false)));
        // BackSpace there takes Y and the caret stays inside (Hangul: X링크, caret 12).
        assert_eq!(preview.cell_field_to_delete(true), None);
        assert_eq!(preview.cell_field_to_delete(false), Some("누름틀"));
        assert!(preview.committed_unit(8));
        assert_eq!(texts(&preview), ["가X링크나"]);
        assert_eq!(stop(&preview), (3 * KA + 1, Some(false)));
        preview.delete();
        assert_eq!(texts(&preview), ["가X링크나"], "Delete inside its end asks first");
        // Typed at the outside places the text stays outside it.
        preview.move_horizontal(Direction::Right, false);
        assert!(preview.insert_character('Z'));
        assert_eq!(texts(&preview), ["가X링크Z나"]);
        assert_eq!(preview.editor.cell_fields(preview.version, cell).unwrap()[0].0, KA..3 * KA + 1);
        put(&mut preview, 0, KA);
        assert_eq!(preview.cell_field_to_delete(false), Some("누름틀"));
        assert_eq!(preview.cell_field_to_delete(true), None);
        // Inside its start BackSpace asks, and 지움 takes it away as one undo step.
        preview.move_horizontal(Direction::Right, false);
        assert_eq!(preview.cell_field_to_delete(true), Some("누름틀"));
        preview.delete_cell_field_at_caret(true).unwrap();
        assert_eq!(texts(&preview), ["가Z나"]);
        assert_eq!(stop(&preview), (KA, None));
        preview.restore_history(false);
        assert_eq!(texts(&preview), ["가X링크Z나"]);
    }
}
