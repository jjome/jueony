//! Controls beside the body caret, as Hangul 2024 treats them (12-14, a private COM instance).
//!
//! A 덧말 has one text position for both of its sides, so the caret keeps which side it is on:
//! → from before it goes to after it without moving, ← back again, and arriving with ← or →
//! puts the caret on the side it came from. Backspace right after or Delete right before it asks
//! "[덧말] 을 지울까요?" (지움/취소) in Hangul and 지움 removes the 덧말 with its 본말. A table
//! cell's caret keeps its side the same way (12-15). Delete right
//! before a 차례 표식 inside a paragraph asks "[제목 차례] 를 지울까요?" and removes the mark.
//! 고치기 (Ctrl+N,K) edits the control at the caret or else the nearest one before it.

use super::*;
use crate::selection::Direction;
use jueony_editor_native::StoryParagraph;

/// Whether two places are in one text box of a cell.
fn same_box(a: &jueony_editor_native::CommentParagraph, b: &jueony_editor_native::CommentParagraph) -> bool {
    use jueony_editor_native::CommentParagraph::InnerBox;
    matches!((a, b), (InnerBox { holder: a, control: first, .. }, InnerBox { holder: b, control: second, .. }) if a == b && first == second)
}

/// The caret a 덧말 side was chosen for: the body caret or a table cell's caret (12-15: the
/// cell caret keeps its side of a 덧말 as the body caret does).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RubyCaret {
    Body(TextPosition),
    Cell(CellTextPosition),
}

/// Which side of the 덧말 at `caret` the caret is on, for the version it was set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RubySide {
    version: DocumentVersion,
    caret: RubyCaret,
    after: bool,
}

/// Whether 두 번 누르기 at (x, y) opens 덧말 고치기 for the 덧말 whose 본말 box runs from `before`
/// to `after`. Hangul 2024 (12-16, posted clicks in a private instance, 20pt 본말 of two and of
/// three character widths): it opens from a quarter of a character left of the box to five
/// eighths of a character short of its right end; further right, and on the text around, the
/// word is selected instead. Only the 본말 line opens it, not the 덧말 text over or under it; the
/// caret drawn beside a 덧말 spans just that line, so in a cell of several paragraphs the lines of
/// the paragraphs above and below do not open it either (12-17).
fn double_click_opens_ruby(main: &str, before: BodyCaretRect, after: BodyCaretRect, x: f64, y: f64) -> bool {
    let character = (after.x - before.x) / main.chars().count().max(1) as f64;
    x >= before.x - character / 4.0 && x < after.x - character * 5.0 / 8.0
        && y >= before.y && y <= before.y + before.height
}

impl Preview {
    /// A body caret outside cells and objects, with no block running across paragraphs.
    fn body_caret_beside_controls(&self) -> bool {
        self.cell_focus.is_none() && self.active_cell_view().is_none() && self.merged_cell.is_none()
            && !self.has_picture_focus() && self.equation_focus.is_none() && self.text_box_focus.is_none()
            && !self.has_rectangle_focus() && !self.has_body_span() && !self.has_ordered_object_selection()
    }

    fn ruby_caret(&self) -> RubyCaret {
        match self.cell_focus {
            Some(cell) => RubyCaret::Cell(cell.caret),
            None => RubyCaret::Body(self.caret),
        }
    }

    /// A plain body or cell caret with nothing selected sitting where a 덧말 or a 글자 겹치기 is:
    /// Hangul 2024 has a caret position on each side of either (12-16, a private COM instance:
    /// in 앞⑫뒤 → stops in front of ⑫ and after it, and X typed in front of it gives 앞X⑫뒤
    /// with the caret still in front of it).
    fn ruby_beside_caret(&self) -> bool {
        // A cell's 각주/미주 mark too (12-17: the caret walks 0, 1, 9, 10 over `가[각주]나`).
        self.ruby_here() || self.overlap_here() || self.note_here() || self.table_here()
    }

    /// A plain body caret at the start of a paragraph that begins with a table, where Hangul
    /// 2024 has a caret place before the table and one after it (12-22: 문서의 처음 of a document
    /// that begins with a table is before it, and text typed there goes above the table).
    pub(super) fn table_here(&self) -> bool {
        self.body_caret_beside_controls() && self.caret.byte == 0
            && self.selected_bytes().ok().flatten().is_none_or(|bytes| bytes.is_empty())
            && self.editor.paragraph_starts_with_table(self.version, self.caret.paragraph)
    }

    /// The caret drawn before the table that begins the caret's paragraph (at the table's top
    /// left) and after it (where the engine draws the caret).
    fn table_caret_sides(&self) -> Option<(BodyCaretRect, BodyCaretRect)> {
        let after = self.editor.caret_rect(self.version, self.caret).ok()?;
        let page = self.page()?;
        let cells = page.table_cells.iter().filter(|region| region.table.anchor == self.caret.paragraph);
        let (x, y) = cells.fold(None, |found: Option<(f64, f64)>, region| {
            Some(found.map_or((region.bounds.x, region.bounds.y), |(x, y)| (x.min(region.bounds.x), y.min(region.bounds.y))))
        })?;
        Some((BodyCaretRect { page_index: page.index, x, y, height: after.height, turned: false }, after))
    }

    /// A plain body or cell caret with nothing selected right where a 글자 겹치기 is.
    fn overlap_here(&self) -> bool {
        if let Some(cell) = self.cell_focus {
            return cell.anchor.is_none_or(|anchor| anchor == cell.caret.byte)
                && self.active_cell_view().is_none() && self.merged_cell.is_none() && !self.has_ordered_object_selection()
                && self.editor.story_char_overlaps(self.version, StoryParagraph::Cell(cell.caret.paragraph))
                    .is_ok_and(|overlaps| overlaps.iter().any(|(byte, _)| *byte == cell.caret.byte));
        }
        self.body_caret_beside_controls()
            && self.selected_bytes().ok().flatten().is_none_or(|bytes| bytes.is_empty())
            && self.editor.body_char_overlaps(self.version, self.caret.paragraph).is_ok_and(|overlaps| overlaps.contains(&self.caret))
    }

    /// A plain body or cell caret with nothing selected sitting where a 덧말 is.
    fn ruby_here(&self) -> bool {
        if let Some(cell) = self.cell_focus {
            return cell.anchor.is_none_or(|anchor| anchor == cell.caret.byte)
                && self.active_cell_view().is_none() && self.merged_cell.is_none() && !self.has_ordered_object_selection()
                && self.editor.cell_rubies(self.version, cell.caret.paragraph).is_ok_and(|rubies| rubies.iter().any(|(at, _)| *at == cell.caret));
        }
        self.body_caret_beside_controls()
            && self.selected_bytes().ok().flatten().is_none_or(|bytes| bytes.is_empty())
            && self.editor.body_rubies(self.version, self.caret.paragraph).is_ok_and(|rubies| rubies.iter().any(|(at, _)| *at == self.caret))
    }

    fn current_ruby_side(&self) -> Option<bool> {
        let caret = self.ruby_caret();
        self.ruby_side.filter(|side| side.version == self.version && side.caret == caret).map(|side| side.after)
    }

    /// The caret drawn on each side of the 덧말 at the caret.
    fn ruby_sides(&self) -> Option<(BodyCaretRect, BodyCaretRect)> {
        if !self.ruby_here() && !self.overlap_here() && !self.note_here() && self.table_here() {
            return self.table_caret_sides();
        }
        if !self.ruby_here() && self.note_here() {
            return self.cell_note_sides();
        }
        if !self.ruby_here() {
            // A 글자 겹치기: the engine draws the caret at its position after it.
            let drawn = match self.cell_focus {
                Some(cell) => self.editor.cell_caret_rect(self.version, cell.caret).ok()?,
                None => self.editor.caret_rect(self.version, self.caret).ok()?,
            };
            return self.editor.char_overlap_caret_sides(self.version, drawn).ok().flatten();
        }
        match self.cell_focus {
            Some(cell) => self.editor.cell_ruby_caret_sides(self.version, cell.caret).ok().flatten(),
            None => self.editor.ruby_caret_sides(self.version, self.caret).ok().flatten(),
        }
    }

    /// Whether the caret sits beside a 덧말 (where the quick menu offers its 고치기 and 지우기).
    pub(crate) fn caret_beside_ruby(&self) -> bool {
        self.ruby_here()
    }

    /// Whether the caret is right after (`true`) or right before (`false`) the 덧말 or 글자
    /// 겹치기 at its position; `None` when neither is there.
    pub(crate) fn caret_ruby_side(&self) -> Option<bool> {
        if !self.ruby_beside_caret() {
            return None;
        }
        if let Some(after) = self.current_ruby_side() {
            return Some(after);
        }
        // Not chosen yet: the side the engine draws the caret on.
        let (before, after) = self.ruby_sides()?;
        let drawn = match self.cell_focus {
            Some(cell) => self.editor.cell_caret_rect(self.version, cell.caret).ok()?,
            None => self.editor.caret_rect(self.version, self.caret).ok()?,
        };
        Some((drawn.x - after.x).abs() < (drawn.x - before.x).abs())
    }

    pub(super) fn set_ruby_side(&mut self, after: bool) {
        self.ruby_side = Some(RubySide { version: self.version, caret: self.ruby_caret(), after });
    }

    /// The caret drawn at `byte` when it was put on a side of a 덧말; `None` leaves the engine's.
    pub(crate) fn ruby_side_caret(&self, byte: usize) -> Option<BodyCaretRect> {
        let at = self.cell_focus.map_or(self.caret.byte, |cell| cell.caret.byte);
        let after = self.current_ruby_side().filter(|_| byte == at)?;
        if !self.ruby_beside_caret() {
            return None;
        }
        let (before, behind) = self.ruby_sides()?;
        Some(if after { behind } else { before })
    }

    /// ← and → cross a 덧말 in two steps, as in Hangul: from before it to after it at the same
    /// text position, then on. True when the key only changed sides.
    pub(super) fn step_across_ruby(&mut self, direction: Direction) -> bool {
        match (direction, self.caret_ruby_side()) {
            (Direction::Right, Some(false)) => self.set_ruby_side(true),
            (Direction::Left, Some(true)) => self.set_ruby_side(false),
            _ => return false,
        }
        self.notice = None;
        true
    }

    /// After BackSpace or Delete took text on the other side, the caret stays on its side of
    /// the 덧말 it was beside.
    pub(super) fn keep_ruby_side(&mut self, side: Option<bool>) {
        if let Some(after) = side.filter(|_| self.ruby_beside_caret()) {
            self.set_ruby_side(after);
        }
    }

    /// A click that put the caret where a 덧말 is leaves it on the side clicked: left of the
    /// middle of the 본말 box before it, right of it (or on the text after) after it.
    pub(super) fn click_beside_ruby(&mut self, x: f64) {
        if !self.ruby_beside_caret() {
            return;
        }
        if let Some((before, after)) = self.ruby_sides() {
            self.set_ruby_side(x >= (before.x + after.x) / 2.0);
        }
    }

    /// Text typed at the cell caret right before a 덧말 goes in front of it, as in the body;
    /// false when the caret is not there or the edit cannot be made.
    pub(super) fn type_before_cell_ruby(&mut self, bytes: &std::ops::Range<usize>, text: &str) -> bool {
        let Some(cell) = self.cell_focus else { return false };
        // After a cell's 각주/미주 mark the text goes after it; in front of one plain typing puts it
        // in front (12-17).
        if self.type_after_cell_note(bytes, text) {
            return true;
        }
        if self.note_here() && !self.ruby_here() && !self.overlap_here() {
            return false;
        }
        if !bytes.is_empty() || bytes.start != cell.caret.byte || text.is_empty() || self.caret_ruby_side() != Some(false) {
            return false;
        }
        let typed = if self.ruby_here() {
            self.editor.type_before_cell_ruby(self.version, cell.caret, text)
        } else {
            // In front of a 글자 겹치기, as in the body (12-16).
            let paragraph = cell.caret.paragraph;
            self.editor.type_before_story_char_overlap(self.version, StoryParagraph::Cell(paragraph), cell.caret.byte, text)
                .map(|(version, byte)| (version, CellTextPosition { paragraph, byte }))
        };
        let Ok((version, caret)) = typed else { return false };
        self.publish_cell_caret(version, caret);
        self.set_ruby_side(false);
        true
    }

    /// Text typed at the body caret right before a 덧말 goes in front of it, as in Hangul (12-14,
    /// a private COM instance: X typed there in 앞漢字뒤 gives 앞X漢字뒤 and the caret stays
    /// before the 덧말). False when the caret is not there or the edit cannot be made, so the
    /// caller types as usual.
    pub(super) fn type_before_ruby(&mut self, bytes: &std::ops::Range<usize>, text: &str) -> bool {
        if !bytes.is_empty() || bytes.start != self.caret.byte || text.is_empty() || self.caret_ruby_side() != Some(false) {
            return false;
        }
        let caret = self.caret;
        // In front of a 글자 겹치기 the same (12-16: X typed there in 앞⑫뒤 gives 앞X⑫뒤).
        let typed = if self.ruby_here() {
            self.editor.type_before_ruby(self.version, caret, text)
        } else if !self.overlap_here() && self.table_here() {
            self.editor.type_before_table(self.version, caret.paragraph, text)
        } else {
            self.editor.type_before_char_overlap(self.version, caret, text)
        };
        let Ok(version) = typed else { return false };
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: caret.paragraph, byte: caret.byte + text.len() } }));
        self.set_ruby_side(false);
        true
    }

    /// Whether the body caret sits right before a 덧말, where 수정 types in front of it instead
    /// of over the text after it.
    pub(super) fn caret_before_ruby(&self) -> bool {
        self.caret_ruby_side() == Some(false)
    }

    /// After ← or → lands where a 덧말 is, the caret is on the side it came from.
    pub(super) fn arrive_beside_ruby(&mut self, direction: Direction) {
        if self.ruby_beside_caret() {
            self.set_ruby_side(direction == Direction::Left);
        }
    }

    /// Where Backspace (`back`) or Delete would remove a 덧말 (Hangul asks first): the caret is
    /// right after it for Backspace, right before it for Delete.
    pub(crate) fn ruby_to_delete(&self, back: bool) -> Option<TextPosition> {
        if self.cell_focus.is_some() || !self.ruby_here() {
            return None;
        }
        (self.caret_ruby_side()? == back).then_some(self.caret)
    }

    /// [`Self::ruby_to_delete`] for the cell caret, which asks the same question (12-15).
    pub(crate) fn cell_ruby_to_delete(&self, back: bool) -> Option<CellTextPosition> {
        let cell = self.cell_focus?;
        if !self.ruby_here() {
            return None;
        }
        (self.caret_ruby_side()? == back).then_some(cell.caret)
    }

    /// 덧말을 지움: the 덧말 at the caret and its 본말 go as one undo step; the caret stays.
    pub(crate) fn delete_ruby_at_caret(&mut self) -> Result<(), DocumentError> {
        if !self.ruby_beside_caret() {
            return Err(DocumentError::InvalidRange);
        }
        if let Some(cell) = self.cell_focus {
            let version = self.editor.delete_cell_ruby(self.version, cell.caret)?;
            self.cancel_pending_input();
            self.publish_cell_caret(version, cell.caret);
            return Ok(());
        }
        let version = self.text_snapshot()?.version;
        let caret = self.caret;
        let updated = self.editor.delete_ruby(version, caret)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    /// 글자 겹치기's 넣기 (Hangul 2024): a 글자 겹치기 control in place of the body selection, or at
    /// the body caret, as one undo step; the caret ends right after it.
    pub(crate) fn insert_char_overlap(&mut self, chars: &str, shape: u8, size: i8, inside: bool) -> Result<(), DocumentError> {
        if let Some(result) = self.insert_table_char_overlap(chars, shape, size, inside) {
            return result;
        }
        if self.cell_focus.is_some() || self.text_box_focus.is_some() {
            return self.insert_story_char_overlap(chars, shape, size, inside);
        }
        if !self.body_caret_beside_controls() {
            return Err(DocumentError::Unsupported);
        }
        let version = self.text_snapshot()?.version;
        let paragraph = self.caret.paragraph;
        let bytes = self.selected_bytes()?.unwrap_or(self.caret.byte..self.caret.byte);
        let updated = self.editor.insert_char_overlap(version, TextRange { paragraph, bytes: bytes.clone() }, chars, shape, size, inside)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: TextPosition { paragraph, byte: bytes.start } }));
        Ok(())
    }

    /// 글자 겹치기's 넣기 in a table cell or the selected text box (Hangul 2024, 12-16: it goes
    /// into a cell's or text box's paragraph as a control, stored and drawn as in the body). In a
    /// cell it takes the selection's place and the caret ends right after it; in a text box it goes
    /// at the caret left by the last edit there, or else at the end of its last paragraph.
    fn insert_story_char_overlap(&mut self, chars: &str, shape: u8, size: i8, inside: bool) -> Result<(), DocumentError> {
        if let Some(cell) = self.cell_focus {
            if self.active_cell_view().is_some() || self.merged_cell.is_some() || self.has_ordered_object_selection() {
                return Err(DocumentError::Unsupported);
            }
            let anchor = cell.anchor.unwrap_or(cell.caret.byte);
            let bytes = anchor.min(cell.caret.byte)..anchor.max(cell.caret.byte);
            let paragraph = cell.caret.paragraph;
            let (version, byte) = self.editor.insert_story_char_overlap(
                self.version, StoryParagraph::Cell(paragraph), bytes, chars, shape, size, inside,
            )?;
            self.cancel_pending_input();
            self.publish_cell_caret(version, CellTextPosition { paragraph, byte });
            return Ok(());
        }
        let owner = self.visible_selected_text_box().ok_or(DocumentError::Unsupported)?;
        let capture = self.selected_text_box_for_edit()?;
        let at = self.draft_text_box_range(&capture).filter(|(anchor, focus)| anchor == focus && capture.paragraph == 0)
            .map_or(capture.original.len(), |(_, focus)| focus);
        let story = StoryParagraph::TextBox { owner, paragraph: capture.paragraph };
        let (version, byte) = self.editor.insert_story_char_overlap(capture.version, story, at..at, chars, shape, size, inside)?;
        self.cancel_pending_input();
        self.refresh_story_page(version);
        self.text_box_focus = self.page().filter(|page| page.text_boxes.iter().any(|item| item.owner == owner))
            .map(|page| (version, page.index, owner));
        if capture.paragraph == 0 {
            self.remember_draft_text_box(owner, (byte, byte));
        }
        Ok(())
    }

    /// The shown page's 머리말/꼬리말 of `kind` when it is one paragraph holding 글자 겹치기 and no
    /// other control, as its edit box shows it: the text with [`jueony_editor_native::OVERLAP_MARK`]
    /// where each one stands (Hangul 2024 edits such a header on the page, 12-17); a 숨은 설명 there
    /// shows as [`jueony_editor_native::HIDDEN_COMMENT_MARK`] the same way.
    pub(crate) fn overlap_header_footer_for_edit(
        &self, kind: HeaderFooterKind,
    ) -> Option<(DocumentVersion, HeaderFooterAddress, String)> {
        let page = self.page()?.index;
        let owner = self.editor.page_header_footer(self.version, page, kind).ok().flatten()?;
        let text = self.editor.story_overlap_text(self.version, StoryParagraph::HeaderFooter { owner, paragraph: 0 }).ok()?;
        Some((self.version, owner, text))
    }

    /// Applies the box's text for [`Self::overlap_header_footer_for_edit`] as one undo step: the
    /// text typed around the marks goes in and each mark taken out takes its 글자 겹치기 away.
    /// False when nothing changed.
    pub(crate) fn apply_overlap_header_footer_text(
        &mut self, version: DocumentVersion, address: HeaderFooterAddress, original: &str, edited: &str,
    ) -> Result<bool, DocumentError> {
        let page = self.page().ok_or(DocumentError::InvalidPageRange)?;
        if self.version != version || self.editor.page_header_footer(version, page.index, address.kind)? != Some(address) {
            return Err(DocumentError::StaleVersion);
        }
        let story = StoryParagraph::HeaderFooter { owner: address, paragraph: 0 };
        let updated = self.editor.replace_story_overlap_text(version, story, original, edited)?;
        if updated != version {
            self.cancel_pending_input();
            self.refresh_story_page(updated);
        }
        Ok(updated != version)
    }

    /// The 각주/미주 of `kind` at the body caret when its one paragraph holds 글자 겹치기 or 숨은
    /// 설명 past its number, as its edit box shows it: the text with
    /// [`jueony_editor_native::OVERLAP_MARK`] and [`jueony_editor_native::HIDDEN_COMMENT_MARK`]
    /// where each one stands (Hangul 2024 edits such a note with the caret beside each, 12-17).
    pub(crate) fn marked_note_for_edit(
        &self, kind: jueony_editor_native::note_editing::BodyNoteKind,
    ) -> Option<(DocumentVersion, jueony_editor_native::note_editing::BodyNoteAddress, String)> {
        let (version, address, _) = self.body_note_for_edit(kind).ok().flatten()?;
        let text = self.editor.story_overlap_text(version, StoryParagraph::Note(address)).ok()?;
        Some((version, address, text))
    }

    /// Applies the box's text for [`Self::marked_note_for_edit`] as one undo step: the text typed
    /// around the marks goes in and each mark taken out takes its control away; the caret goes
    /// back to the note's place in the body. False when nothing changed.
    pub(crate) fn apply_marked_note_text(
        &mut self, version: DocumentVersion, address: jueony_editor_native::note_editing::BodyNoteAddress, original: &str, edited: &str,
    ) -> Result<bool, DocumentError> {
        if self.marked_note_for_edit(address.kind) != Some((version, address, original.to_owned())) {
            return Err(DocumentError::StaleVersion);
        }
        let updated = self.editor.replace_story_overlap_text(version, StoryParagraph::Note(address), original, edited)?;
        if updated == version {
            return Ok(false);
        }
        let caret = self.editor.body_note_return_position(updated, address)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(true)
    }

    /// Each 숨은 설명 of the paragraph `paragraph`, in order: the byte right after it and its
    /// control index.
    pub(crate) fn hidden_comments_of(&self, paragraph: &jueony_editor_native::CommentParagraph) -> Vec<(usize, usize)> {
        self.editor.hidden_comments_in(self.version, paragraph).unwrap_or_default()
    }

    /// Each 글자 겹치기 of a story paragraph, in order: the byte right after it and its values.
    pub(crate) fn story_overlaps(&self, story: StoryParagraph) -> Vec<(usize, jueony_editor_native::ModifyData)> {
        self.editor.story_char_overlaps(self.version, story).unwrap_or_default()
    }

    /// 고치기 (`Some`) or removal (`None`) of the 글자 겹치기 right before byte `at` of a story
    /// paragraph (a 머리말/꼬리말 edited in its box, or a merged cell), as one undo step.
    pub(crate) fn change_char_overlap_in_story(
        &mut self, story: StoryParagraph, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), DocumentError> {
        let version = self.editor.change_story_char_overlap(self.version, story, at, change)?;
        self.cancel_pending_input();
        self.refresh_story_page(version);
        Ok(())
    }

    /// The last paragraph of the merged cell chosen as a whole (its content takes no caret, so
    /// 글자 겹치기 goes at its end, as in a text box) and that paragraph's text length.
    fn merged_cell_end(&self) -> Option<(StoryParagraph, usize)> {
        let first = self.chosen_merged_cell()?;
        let mut last = None;
        for paragraph in 0.. {
            let story = StoryParagraph::Cell(CellParagraph { paragraph, ..first });
            match self.editor.story_paragraph_text(self.version, story) {
                Ok(text) => last = Some((story, text.len())),
                Err(_) => break,
            }
        }
        last
    }

    /// The 글자 겹치기 at the end of the selected merged cell, which 고치기 and Backspace take
    /// (12-17): its paragraph, the byte after it and its values.
    pub(crate) fn merged_cell_char_overlap(&self) -> Option<(StoryParagraph, usize, jueony_editor_native::ModifyData)> {
        let (story, end) = self.merged_cell_end()?;
        let (at, data) = self.editor.story_char_overlaps(self.version, story).ok()?.into_iter().rev().find(|(at, _)| *at == end)?;
        Some((story, at, data))
    }

    /// The nested table cell paragraph of the caret, with the caret byte, when nothing is selected.
    pub(super) fn nested_overlap_caret(&self) -> Option<(jueony_editor_native::NestedCellAddress, usize)> {
        let focus = self.active_cell_view()?;
        if focus.path.owners().is_empty() {
            return None;
        }
        let (address, byte) = super::body_style_selection::nested_text_position(&focus.path, focus.location)?;
        (!focus.text_anchor.is_some_and(|anchor| anchor as usize != byte)).then_some((address, byte))
    }

    /// The 글자 겹치기 right before the caret in a cell of a table inside a table cell, which
    /// Backspace and 고치기 meet (12-17): the caret stands after one there, as in the body cells
    /// before the two sides came.
    pub(crate) fn nested_cell_char_overlap(&self) -> Option<(jueony_editor_native::NestedCellAddress, usize, jueony_editor_native::ModifyData)> {
        let (address, byte) = self.nested_overlap_caret()?;
        let (at, data) = self.editor.nested_cell_char_overlaps(self.version, &address).ok()?.into_iter().rev().find(|(at, _)| *at == byte)?;
        Some((address, at, data))
    }

    /// The caret drawn on each side of the 글자 겹치기 right before the caret in a cell of a table
    /// inside a table cell: Hangul 2024 has a caret position on each side of one there as in the
    /// body (12-17). `None` when none stands at the caret.
    fn nested_overlap_sides(&self) -> Option<(BodyCaretRect, BodyCaretRect)> {
        let (address, byte) = self.nested_overlap_caret()?;
        if !self.editor.nested_cell_char_overlaps(self.version, &address).ok()?.iter().any(|(at, _)| *at == byte) {
            return None;
        }
        let focus = self.active_cell_view()?;
        let drawn = self.editor.cell_view_resolver(self.version).ok()?.caret(&focus.path, focus.location)?;
        self.editor.char_overlap_caret_sides(self.version, drawn).ok().flatten()
    }

    /// Whether the caret in a nested table's cell is right after (`true`) or in front of (`false`)
    /// the 글자 겹치기 at its position: the side its drawn caret is on.
    pub(crate) fn nested_overlap_side(&self) -> Option<bool> {
        let (before, after) = self.nested_overlap_sides()?;
        let drawn = self.active_cell_view()?.caret?;
        Some((drawn.x - after.x).abs() <= (drawn.x - before.x).abs())
    }

    /// Puts the nested cell caret on one side of the 글자 겹치기 at its position; false when none
    /// is there.
    pub(super) fn set_nested_overlap_side(&mut self, after: bool) -> bool {
        let Some((before, behind)) = self.nested_overlap_sides() else { return false };
        let version = self.version;
        let Some(focus) = self.cell_view.as_mut().filter(|focus| focus.version == version) else { return false };
        focus.caret = Some(if after { behind } else { before });
        true
    }

    /// ← and → cross a 글자 겹치기 in a nested table's cell in two steps, as in the body: from
    /// in front of it to after it at the same text position, then on. True when the key only
    /// changed sides.
    pub(super) fn step_across_nested_overlap(&mut self, right: bool) -> bool {
        match (right, self.nested_overlap_side()) {
            (true, Some(false)) => self.set_nested_overlap_side(true),
            (false, Some(true)) => self.set_nested_overlap_side(false),
            _ => false,
        }
    }

    /// A click that put the nested cell caret where a 글자 겹치기 is leaves it on the side clicked:
    /// left of the middle of its box in front of it, right of it after it.
    pub(super) fn click_beside_nested_overlap(&mut self, x: f64) {
        if let Some((before, after)) = self.nested_overlap_sides() {
            self.set_nested_overlap_side(x >= (before.x + after.x) / 2.0);
        }
    }

    /// Text typed with the nested cell caret in front of a 글자 겹치기 goes in front of it and the
    /// caret stays there (12-17, as in the body: X typed in front of ⑫ in 앞⑫뒤 gives 앞X⑫뒤).
    /// `None` when the caret is not there.
    pub(super) fn type_before_nested_overlap(&mut self, text: &str) -> Option<Result<(), DocumentError>> {
        if text.is_empty() || self.nested_overlap_side() != Some(false) {
            return None;
        }
        let (address, byte) = self.nested_overlap_caret()?;
        let focus = self.active_cell_view()?;
        let CellViewLocation::Caret { cell, paragraph, .. } = focus.location else { return None };
        let path = focus.path.clone();
        Some(self.editor.type_before_nested_cell_char_overlap(self.version, &address, byte, text).and_then(|(version, byte)| {
            self.cancel_pending_input();
            self.version = version;
            self.cell_view = None;
            let location = CellViewLocation::Caret { cell, paragraph, byte: u32::try_from(byte).map_err(|_| DocumentError::InvalidRange)? };
            if self.set_cell_view(path, location).is_none() {
                self.refresh_story_page(version);
                return Ok(());
            }
            self.set_nested_overlap_side(false);
            Ok(())
        }))
    }

    /// Whether Backspace (`back`) or Delete meets a 글자 겹치기 in a nested table's cell, where
    /// Hangul asks "[글자 겹치기] 를 지울까요?": the caret right after one for Backspace, right in
    /// front of it for Delete.
    pub(crate) fn nested_char_overlap_to_delete(&self, back: bool) -> bool {
        self.nested_cell_char_overlap().is_some() && self.nested_overlap_side() == Some(back)
    }

    /// Backspace (`back`) or Delete of the character before or after the nested cell caret, or of
    /// the text selected there, as one undo step. `None` when the caret is not in a nested
    /// table's cell. The caret stays on its side of a 글자 겹치기 it was beside.
    pub(super) fn erase_in_nested_cell(&mut self, back: bool) -> Option<bool> {
        let (address, caret) = {
            let focus = self.active_cell_view()?;
            if focus.path.owners().is_empty() {
                return None;
            }
            super::body_style_selection::nested_text_position(&focus.path, focus.location)?
        };
        let focus = self.active_cell_view()?;
        let CellViewLocation::Caret { cell, paragraph, .. } = focus.location else { return None };
        let (path, anchor) = (focus.path.clone(), focus.text_anchor.map(|anchor| anchor as usize));
        let side = self.nested_overlap_side();
        // BackSpace right after a 각주/미주 mark or Delete right in front of it is left to the
        // window's question (12-18, as in a table cell).
        let note_side = self.nested_note_side();
        if anchor.is_none_or(|anchor| anchor == caret) && self.nested_note_to_delete(back).is_some() {
            return Some(true);
        }
        let text = self.editor.nested_cell_text(self.version, &address).ok()?;
        let block = anchor.filter(|&anchor| anchor != caret);
        let bytes = match block {
            Some(anchor) => anchor.min(caret)..anchor.max(caret),
            None if back => text.get(..caret)?.char_indices().next_back().map(|(at, _)| at..caret)?,
            None => text.get(caret..)?.chars().next().map(|next| caret..caret + next.len_utf8())?,
        };
        let start = bytes.start;
        // One character erased beside a mark leaves the mark; a block over one takes it (12-18).
        let erased = if block.is_some_and(|anchor| !self.nested_block_keeps_mark(anchor, start)) {
            self.editor.type_nested_cell_text(self.version, &address, bytes, "")
        } else {
            self.editor.type_nested_cell_text_after_marks(self.version, &address, bytes, "")
        };
        match erased {
            Ok((version, _)) => {
                self.cancel_pending_input();
                self.version = version;
                self.cell_view = None;
                let location = CellViewLocation::Caret { cell, paragraph, byte: u32::try_from(start).ok()? };
                if self.set_cell_view(path, location).is_none() {
                    self.show_notice("지웠지만 캐럿 위치를 갱신하지 못했습니다.");
                } else if let Some(after) = side {
                    // The caret stays on its side of the 글자 겹치기 it was beside.
                    self.set_nested_overlap_side(after);
                } else if block.is_none() {
                    // Beside a 각주/미주 mark the caret is after it when the character after the
                    // mark went, and in front of it when the mark was right after the caret.
                    let after = if back { note_side != Some(false) } else { note_side == Some(true) };
                    self.set_nested_note_side(after);
                }
            }
            Err(_) => self.show_notice("현재 셀의 내용을 지울 수 없습니다."),
        }
        Some(true)
    }

    /// 고치기 (`Some`) or removal (`None`, Backspace) of the 글자 겹치기 [`Self::nested_cell_char_overlap`]
    /// or [`Self::merged_cell_char_overlap`] finds, as one undo step; the caret stays.
    pub(crate) fn change_table_char_overlap(&mut self, change: Option<(&str, u8, i8, bool)>) -> Result<(), DocumentError> {
        if let Some((address, at, _)) = self.nested_cell_char_overlap() {
            let (path, location) = self.active_cell_view().map(|focus| (focus.path.clone(), focus.location)).ok_or(DocumentError::InvalidRange)?;
            let side = self.nested_overlap_side();
            let version = self.editor.change_nested_cell_char_overlap(self.version, &address, at, change)?;
            self.cancel_pending_input();
            self.version = version;
            self.cell_view = None;
            if self.set_cell_view(path, location).is_none() {
                self.refresh_story_page(version);
            } else if let Some(after) = side {
                self.set_nested_overlap_side(after);
            }
            return Ok(());
        }
        let (story, at, _) = self.merged_cell_char_overlap().ok_or(DocumentError::InvalidRange)?;
        let cell = self.chosen_merged_cell();
        self.change_char_overlap_in_story(story, at, change)?;
        self.merged_cell = cell.map(|cell| (self.version, cell));
        Ok(())
    }

    /// 글자 겹치기's 넣기 in a place of a table the cell caret does not reach (12-17): at the
    /// caret or over the selection in a cell of a table inside a table cell, or at the end of the
    /// merged cell chosen as a whole. `None` when neither is chosen.
    fn insert_table_char_overlap(&mut self, chars: &str, shape: u8, size: i8, inside: bool) -> Option<Result<(), DocumentError>> {
        if let Some((path, location, text_anchor)) = self.active_cell_view().filter(|focus| !focus.path.owners().is_empty())
            .map(|focus| (focus.path.clone(), focus.location, focus.text_anchor))
        {
            let Some((address, caret)) = super::body_style_selection::nested_text_position(&path, location) else {
                return Some(Err(DocumentError::Unsupported));
            };
            let anchor = text_anchor.map_or(caret, |anchor| anchor as usize);
            let bytes = anchor.min(caret)..anchor.max(caret);
            let CellViewLocation::Caret { cell, paragraph, .. } = location else { return Some(Err(DocumentError::Unsupported)) };
            return Some(self.editor.insert_nested_cell_char_overlap(self.version, &address, bytes, chars, shape, size, inside).map(|(version, byte)| {
                self.cancel_pending_input();
                self.version = version;
                self.cell_view = None;
                let location = CellViewLocation::Caret { cell, paragraph, byte: u32::try_from(byte).unwrap_or(u32::MAX) };
                if self.set_cell_view(path, location).is_none() {
                    self.refresh_story_page(version);
                } else {
                    // The caret ends right after it.
                    self.set_nested_overlap_side(true);
                }
            }));
        }
        let first = self.chosen_merged_cell()?;
        let Some((story, end)) = self.merged_cell_end() else { return Some(Err(DocumentError::Unsupported)) };
        Some(self.editor.insert_story_char_overlap(self.version, story, end..end, chars, shape, size, inside).map(|(version, _)| {
            self.cancel_pending_input();
            self.refresh_story_page(version);
            self.merged_cell = Some((version, first));
        }))
    }

    /// 글자 겹치기's 넣기 in a 머리말/꼬리말 or 각주/미주 paragraph (asked for from its edit box) in
    /// place of `bytes`, as one undo step; the shown page follows.
    pub(crate) fn insert_char_overlap_in_story(
        &mut self, story: StoryParagraph, bytes: std::ops::Range<usize>, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<(), DocumentError> {
        let (version, _) = self.editor.insert_story_char_overlap(self.version, story, bytes, chars, shape, size, inside)?;
        self.cancel_pending_input();
        self.refresh_story_page(version);
        Ok(())
    }

    /// Whether Backspace (`back`) or Delete meets a 글자 겹치기 (Hangul 2024, 12-16, a private COM
    /// instance: both ask "[글자 겹치기] 를 지울까요?" (지움/취소)): the caret is on its back side
    /// for Backspace, on its front side for Delete. Backspace on the front side takes the text
    /// before it, Delete on the back side the text after it.
    fn char_overlap_side_meets(&self, back: bool) -> bool {
        self.overlap_here() && !self.ruby_here() && self.caret_ruby_side() == Some(back)
    }

    /// Where Backspace (`back`) or Delete would remove a 글자 겹치기 in a table cell: the cell
    /// caret on the side of one the key goes toward.
    pub(crate) fn cell_char_overlap_to_delete(&self, back: bool) -> Option<CellTextPosition> {
        let cell = self.cell_focus?;
        self.char_overlap_side_meets(back).then_some(cell.caret)
    }

    /// Where Backspace (`back`) or Delete would remove a 글자 겹치기: the plain body caret, with
    /// nothing selected, on the side of one the key goes toward.
    pub(crate) fn char_overlap_to_delete(&self, back: bool) -> Option<TextPosition> {
        (self.cell_focus.is_none() && self.char_overlap_side_meets(back)).then_some(self.caret)
    }

    /// 지움 for the 글자 겹치기 beside the caret (Backspace after it or Delete in front of it): it
    /// goes as one undo step; the text and caret stay.
    pub(crate) fn delete_char_overlap_at_caret(&mut self) -> Result<(), DocumentError> {
        if !self.overlap_here() {
            return Err(DocumentError::InvalidRange);
        }
        if let Some(cell) = self.cell_focus {
            let caret = cell.caret;
            let version = self.editor.change_story_char_overlap(self.version, StoryParagraph::Cell(caret.paragraph), caret.byte, None)?;
            self.cancel_pending_input();
            self.publish_cell_caret(version, caret);
            return Ok(());
        }
        let caret = self.caret;
        let version = self.text_snapshot()?.version;
        let updated = self.editor.delete_char_overlap(version, caret)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    /// The 차례 표식 Delete would meet right after the caret inside its paragraph (Hangul asks
    /// first): `true` for 제목 차례 표시, `false` for 차례 숨기기.
    pub(crate) fn contents_mark_to_delete(&self) -> Option<bool> {
        if !self.body_caret_beside_controls() || self.selected_bytes().ok().flatten().is_some_and(|bytes| !bytes.is_empty()) {
            return None;
        }
        self.editor.contents_mark_at(self.version, self.caret).ok().flatten()
    }

    /// Removes the 차례 표식 right after the caret as one undo step; the text and caret stay.
    pub(crate) fn remove_contents_mark_at_caret(&mut self) -> Result<(), DocumentError> {
        if self.contents_mark_to_delete().is_none() {
            return Err(DocumentError::InvalidRange);
        }
        let version = self.text_snapshot()?.version;
        let caret = self.caret;
        let updated = self.editor.remove_contents_mark(version, caret)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(())
    }

    /// 고치기's target from the body caret: the control right at it, or else the nearest one
    /// before it through earlier paragraphs.
    pub(crate) fn modify_target(&self) -> Option<jueony_editor_native::ModifyTarget> {
        if !self.body_caret_beside_controls() {
            return None;
        }
        self.editor.modify_target(self.version, self.caret).ok().flatten()
    }

    /// What 고치기's dialog shows for `target` (하이퍼링크, 누름틀, 글자 겹치기, 색인 표시, 숨은 설명).
    pub(crate) fn modify_data(&self, target: jueony_editor_native::ModifyTarget) -> Option<jueony_editor_native::ModifyData> {
        self.editor.modify_data(self.version, target.object).ok().flatten()
    }

    /// 고치기's 고치기 for `target`, as one undo step; false when nothing changed. A link whose
    /// text changed leaves the caret at its start.
    pub(crate) fn set_modify_data(
        &mut self, target: jueony_editor_native::ModifyTarget, data: &jueony_editor_native::ModifyData,
    ) -> Result<bool, DocumentError> {
        let version = self.version;
        let updated = self.editor.set_modify_data(version, target.object, data)?;
        if updated == version {
            return Ok(false);
        }
        use jueony_editor_native::ModifyData as Data;
        // A field whose text changed may now end before the caret: it goes to the field's start.
        let caret = match data {
            Data::Hyperlink { .. } | Data::Field { .. } | Data::MailMerge { .. } | Data::CrossReference { .. } => target.at,
            // The date stays as text; the caret goes after it, as after typing it.
            Data::DateText { text } => TextPosition { byte: target.at.byte + text.len(), ..target.at },
            _ => self.caret,
        };
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret }));
        Ok(true)
    }

    /// The 색인 표시 or 숨은 설명 Delete would meet right after the plain body caret (Hangul 2024
    /// asks "[색인 표시] 를 지울까요?" or "[숨은 설명] 을 지울까요?" first, 12-17).
    pub(crate) fn marked_control_to_delete(&self) -> Option<jueony_editor_native::ModifyTarget> {
        use jueony_editor_native::ModifyKind as Kind;
        if self.selected_bytes().ok().flatten().is_some_and(|bytes| !bytes.is_empty()) {
            return None;
        }
        self.modify_target().filter(|target| target.at == self.caret && matches!(target.kind, Kind::IndexMark | Kind::HiddenComment))
    }

    /// Takes the 색인 표시 or 숨은 설명 `target` away, its text staying, as one undo step (Delete
    /// on it, or 숨은 설명 지우기); the caret goes where the control was.
    pub(crate) fn delete_marked_control(&mut self, target: jueony_editor_native::ModifyTarget) -> Result<(), DocumentError> {
        let version = self.text_snapshot()?.version;
        let updated = self.editor.delete_marked_control(version, target.object)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: target.at }));
        Ok(())
    }

    /// 숨은 설명's editing screen for `target`: its paragraphs as a document of their own, encoded.
    pub(crate) fn hidden_comment_story(&self, target: jueony_editor_native::ModifyTarget) -> Result<Vec<u8>, DocumentError> {
        if target.kind != jueony_editor_native::ModifyKind::HiddenComment {
            return Err(DocumentError::InvalidRange);
        }
        self.editor.hidden_comment_story(self.version, target.object)
    }

    /// The editing screen of a 숨은 설명: `story` (from [`Self::hidden_comment_story`]) shown as a
    /// document with nothing to save yet, the caret before its first letter, as Hangul 2024
    /// opens it.
    pub(crate) fn new_hidden_comment_screen(story: &[u8]) -> Result<Self, DocumentError> {
        let format = if story.starts_with(b"PK") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        let mut preview = Self::new_with_defaults(Default::default())?;
        let version = preview.editor.open_document(story)?;
        preview.activate_document(version)?;
        preview.saved_version = Some(version);
        preview.recovered_format = Some(format);
        preview.story_opened = Some(preview.history_place().0);
        Ok(preview)
    }

    /// Which step of the document's history it stands at, and the one 다시 실행 would do.
    pub(crate) fn history_place(&self) -> (u64, Option<u64>) {
        self.editor.history_place(self.version).unwrap_or_default()
    }

    /// What the editing screen of a 숨은 설명 holds now, to put back into the comment; none when
    /// nothing was changed there, or every change was undone (the screen opens with no history).
    pub(crate) fn hidden_comment_screen_story(&self) -> Result<Option<Vec<u8>>, DocumentError> {
        // Changes whose steps no longer fit in the history are changes too.
        if self.story_opened.is_none_or(|opened| opened == self.history_place().0) {
            return Ok(None);
        }
        let format = self.recovered_format.ok_or(DocumentError::Unsupported)?;
        self.editor.encode_document(self.version, format).map(Some)
    }

    /// Whether anything was changed on this editing screen since it opened.
    pub(crate) fn story_screen_changed(&self) -> bool {
        self.story_opened.is_some_and(|opened| opened != self.history_place().0)
    }

    /// What this editing screen holds with `typed` (an inner screen or a box open on it) put in; none
    /// when nothing changed. For the recovery copies: the screen stays as it is.
    pub(crate) fn story_screen_with(&self, typed: &[jueony_editor_native::TypedStory]) -> Result<Option<Vec<u8>>, DocumentError> {
        if typed.is_empty() {
            return self.hidden_comment_screen_story();
        }
        let format = self.recovered_format.ok_or(DocumentError::Unsupported)?;
        match self.editor.encode_typed_draft(self.version, format, typed) {
            Ok(story) => Ok(Some(story)),
            Err(_) => self.hidden_comment_screen_story(),
        }
    }

    /// Closing 숨은 설명's editing screen: the comment `target` takes the paragraphs of `story`, as
    /// one undo step; the caret stands where the comment is.
    pub(crate) fn set_hidden_comment_story(&mut self, target: jueony_editor_native::ModifyTarget, story: &[u8]) -> Result<(), DocumentError> {
        if self.modify_data(target).is_none_or(|data| !matches!(data, jueony_editor_native::ModifyData::HiddenComment { .. })) {
            return Err(DocumentError::InvalidRange);
        }
        let updated = self.editor.set_hidden_comment_story(self.version, target.object, story)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: target.at }));
        Ok(())
    }

    /// 입력 > 주석 > 숨은 설명 (Hangul 2024's `Comment`): a new, empty 숨은 설명 at the plain body
    /// caret, as one undo step; the caret stays where the comment is. Gives the comment, for its
    /// editing screen.
    pub(crate) fn insert_hidden_comment(&mut self) -> Result<jueony_editor_native::ModifyTarget, DocumentError> {
        if !self.body_caret_beside_controls() {
            return Err(DocumentError::InvalidRange);
        }
        let version = self.text_snapshot()?.version;
        let (updated, target) = self.editor.insert_hidden_comment(version, self.caret)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: target.at }));
        Ok(target)
    }

    /// Where 입력 > 주석 > 숨은 설명 puts a new comment outside the plain body caret (Hangul 2024,
    /// 12-17: in a table cell, a merged cell, a cell of a table inside a table cell, and in text
    /// boxes, 머리말/꼬리말 and notes): the paragraph and the caret byte there. The cell caret with
    /// nothing selected, the caret in a nested cell, the end of the chosen merged cell (Jueony gives
    /// it no caret), or the chosen text box at the caret its last edit left or else at its end.
    /// `None` in the body; `Some(Err)` where nothing can go.
    pub(crate) fn hidden_comment_place(&self) -> Option<Result<(jueony_editor_native::CommentParagraph, usize), DocumentError>> {
        use jueony_editor_native::CommentParagraph;
        if self.active_cell_view().is_some_and(|focus| !focus.path.owners().is_empty()) {
            return Some(self.nested_overlap_caret().map(|(address, byte)| (CommentParagraph::NestedCell(address), byte)).ok_or(DocumentError::Unsupported));
        }
        if self.selected_merged_cell().is_some() {
            return Some(self.merged_cell_end().map(|(story, end)| (CommentParagraph::Story(story), end)).ok_or(DocumentError::Unsupported));
        }
        if let Some(cell) = self.cell_focus {
            if self.active_cell_view().is_some() || self.has_ordered_object_selection() || cell.anchor.is_some_and(|anchor| anchor != cell.caret.byte) {
                return Some(Err(DocumentError::Unsupported));
            }
            return Some(Ok((CommentParagraph::Story(StoryParagraph::Cell(cell.caret.paragraph)), cell.caret.byte)));
        }
        if self.text_box_focus.is_some() {
            let Some(owner) = self.visible_selected_text_box() else { return Some(Err(DocumentError::Unsupported)) };
            let Ok(capture) = self.selected_text_box_for_edit() else { return Some(Err(DocumentError::Unsupported)) };
            let at = self.draft_text_box_range(&capture).filter(|(anchor, focus)| anchor == focus && capture.paragraph == 0)
                .map_or(capture.original.len(), |(_, focus)| focus);
            return Some(Ok((CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph: capture.paragraph }), at)));
        }
        None
    }

    /// 입력 > 주석 > 숨은 설명 wherever the caret or choice is (the body, a table cell, a merged
    /// cell, a nested cell or a text box), as one undo step; the caret or choice stays where the
    /// comment is. Gives the comment, for its editing screen.
    pub(crate) fn insert_hidden_comment_here(&mut self) -> Result<jueony_editor_native::HiddenCommentAddress, DocumentError> {
        let Some(place) = self.hidden_comment_place() else {
            return self.insert_hidden_comment().map(|target| jueony_editor_native::HiddenCommentAddress::of_body(&target));
        };
        let (paragraph, byte) = place?;
        self.insert_hidden_comment_in_story(paragraph, byte)
    }

    /// A new 숨은 설명 at `byte` of the story or nested cell `paragraph`, as one undo step; the shown
    /// page follows and the caret or choice stays.
    pub(crate) fn insert_hidden_comment_in_story(
        &mut self, paragraph: jueony_editor_native::CommentParagraph, byte: usize,
    ) -> Result<jueony_editor_native::HiddenCommentAddress, DocumentError> {
        let (version, control) = self.editor.insert_hidden_comment_in(self.version, &paragraph, byte)?;
        let comment = jueony_editor_native::HiddenCommentAddress { paragraph, control, byte };
        self.cancel_pending_input();
        self.return_to_hidden_comment(&comment, version);
        Ok(comment)
    }

    /// The 숨은 설명 right at the caret outside the plain body (12-17: Hangul's caret steps over
    /// one; Jueony's has one place for both sides): at the cell caret or the nested cell caret,
    /// at the end of the chosen merged cell, or where [`Self::hidden_comment_place`] puts one in
    /// the chosen text box. The last of several there. 고치기 opens it and Delete asks to take it.
    pub(crate) fn hidden_comment_at_caret(&self) -> Option<jueony_editor_native::HiddenCommentAddress> {
        let (paragraph, byte) = self.hidden_comment_place()?.ok()?;
        let (_, control) = self.editor.hidden_comments_in(self.version, &paragraph).ok()?.into_iter().rev().find(|(at, _)| *at == byte)?;
        Some(jueony_editor_native::HiddenCommentAddress { paragraph, control, byte })
    }

    /// The 숨은 설명 right at the caret `acp` (UTF-16 units) of the chosen one-paragraph text box
    /// `owner`, the last of several there: Backspace and Delete there ask before taking it, as in a
    /// cell (Hangul 2024, 12-18: the caret after 닫기 stands in the box right after it).
    pub(crate) fn text_box_comment_at(&self, owner: BodyObjectAddress, acp: u32) -> Option<jueony_editor_native::HiddenCommentAddress> {
        use jueony_editor_native::CommentParagraph;
        let capture = self.selected_text_box_for_edit().ok()?;
        if capture.owner != owner || capture.paragraph != 0 {
            return None;
        }
        let byte = super::text_box_caret_byte(&capture.original, acp)?;
        let paragraph = CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph: 0 });
        let (_, control) = self.editor.hidden_comments_in(self.version, &paragraph).ok()?.into_iter().rev().find(|(at, _)| *at == byte)?;
        Some(jueony_editor_native::HiddenCommentAddress { paragraph, control, byte })
    }

    /// The 숨은 설명 at the end of the chosen merged cell, which Backspace meets as it meets a 글자
    /// 겹치기 there (Hangul 2024 asks before Backspace right after a comment, 12-17).
    pub(crate) fn merged_cell_hidden_comment(&self) -> Option<jueony_editor_native::HiddenCommentAddress> {
        self.selected_merged_cell()?;
        self.hidden_comment_at_caret()
    }

    /// Whether the 숨은 설명 `comment` is there.
    pub(crate) fn hidden_comment_exists(&self, comment: &jueony_editor_native::HiddenCommentAddress) -> bool {
        self.editor.hidden_comments_in(self.version, &comment.paragraph).is_ok_and(|found| found.iter().any(|(_, control)| *control == comment.control))
    }

    /// 숨은 설명's editing screen for a comment anywhere: its paragraphs as a document, encoded.
    pub(crate) fn hidden_comment_story_of(&self, comment: &jueony_editor_native::HiddenCommentAddress) -> Result<Vec<u8>, DocumentError> {
        self.editor.hidden_comment_story_in(self.version, comment)
    }

    /// Closing the editing screen of a comment anywhere: it takes the paragraphs of `story`, as
    /// one undo step; the caret goes back to the comment.
    pub(crate) fn set_hidden_comment_story_of(&mut self, comment: &jueony_editor_native::HiddenCommentAddress, story: &[u8]) -> Result<(), DocumentError> {
        if !self.hidden_comment_exists(comment) {
            return Err(DocumentError::InvalidRange);
        }
        let version = if matches!(comment.paragraph, jueony_editor_native::CommentParagraph::Body(_)) { self.text_snapshot()?.version } else { self.version };
        let updated = self.editor.set_hidden_comment_story_in(version, comment, story)?;
        self.cancel_pending_input();
        self.return_to_hidden_comment(comment, updated);
        Ok(())
    }

    /// A comment anywhere taken away with what it holds, as one undo step (Delete on it, 숨은
    /// 설명 지우기); the caret goes where it was.
    pub(crate) fn delete_hidden_comment_of(&mut self, comment: &jueony_editor_native::HiddenCommentAddress) -> Result<(), DocumentError> {
        let version = if matches!(comment.paragraph, jueony_editor_native::CommentParagraph::Body(_)) { self.text_snapshot()?.version } else { self.version };
        let updated = self.editor.delete_hidden_comment_in(version, comment)?;
        self.cancel_pending_input();
        self.return_to_hidden_comment(comment, updated);
        Ok(())
    }

    /// The caret back at the comment after `version` changed it (Hangul's caret after 닫기 stands
    /// right after it): the body or cell caret there; a merged cell or text box stays chosen; a
    /// nested cell, 머리말/꼬리말 or note shows its page.
    pub(crate) fn return_to_hidden_comment(&mut self, comment: &jueony_editor_native::HiddenCommentAddress, version: DocumentVersion) {
        use jueony_editor_native::CommentParagraph;
        match &comment.paragraph {
            CommentParagraph::Body(paragraph) => {
                let caret = TextPosition { paragraph: *paragraph, byte: comment.byte };
                if version == self.version {
                    self.place_body_caret(caret);
                } else {
                    self.apply_edit(Ok(EditReceipt { version, caret }));
                }
            }
            CommentParagraph::Story(StoryParagraph::Cell(cell)) if self.selected_merged_cell().is_none() => {
                self.cell_view = None;
                self.publish_cell_caret(version, CellTextPosition { paragraph: *cell, byte: comment.byte });
            }
            CommentParagraph::Story(StoryParagraph::Cell(_)) => {
                let cell = self.selected_merged_cell();
                self.refresh_story_page(version);
                self.merged_cell = cell.map(|cell| (version, cell));
            }
            CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph }) => {
                let owner = *owner;
                self.refresh_story_page(version);
                self.text_box_focus = self.page().filter(|page| page.text_boxes.iter().any(|item| item.owner == owner))
                    .map(|page| (version, page.index, owner));
                if *paragraph == 0 && self.text_box_focus.is_some() {
                    self.remember_draft_text_box(owner, (comment.byte, comment.byte));
                }
            }
            CommentParagraph::NestedCell(_) => {
                let focus = self.active_cell_view().map(|focus| (focus.path.clone(), focus.location));
                self.version = version;
                self.cell_view = None;
                if focus.and_then(|(path, location)| self.set_cell_view(path, location)).is_none() {
                    self.refresh_story_page(version);
                }
            }
            CommentParagraph::Whole(jueony_editor_native::EditedStory::TextBox(place)) => {
                self.refresh_story_page(version);
                self.choose_text_box_place(place);
            }
            CommentParagraph::InnerBox { .. } => {
                self.refresh_story_page(version);
                // The box's own number among its cell's objects finds it on the page again.
                let place = &comment.paragraph;
                let boxes: Vec<_> = self.page().map(|page| page.cell_text_boxes.iter().map(|item| (page.index, item.owner)).collect()).unwrap_or_default();
                for (index, owner) in boxes {
                    self.cell_text_box_focus = Some((version, index, owner));
                    if self.chosen_cell_box_place().is_some_and(|(found, _)| same_box(&found, place)) {
                        return;
                    }
                }
                self.cell_text_box_focus = None;
            }
            // Beside the note's mark, where the caret stands after it.
            CommentParagraph::Note(holder) => {
                let mark = jueony_editor_native::HiddenCommentAddress { paragraph: (**holder).clone(), control: comment.control, byte: comment.byte };
                self.return_to_hidden_comment(&mark, version);
                match mark.paragraph {
                    CommentParagraph::Story(StoryParagraph::Cell(_)) => self.leave_cell_note(),
                    CommentParagraph::NestedCell(_) => self.leave_nested_cell_note(),
                    _ => {}
                }
            }
            CommentParagraph::Story(_) | CommentParagraph::Whole(_) => self.refresh_story_page(version),
        }
    }

    /// The 덧말 whose 본말 is drawn under the page point (x, y) of the shown page.
    pub(crate) fn ruby_at_point(&self, x: f64, y: f64) -> Option<TextPosition> {
        let page = self.page()?.index;
        let hit = self.editor.hit_test_body(self.version, page, x, y).ok()??;
        let rubies = self.editor.body_rubies(self.version, hit.paragraph).ok()?;
        rubies.into_iter().find(|(at, ruby)| {
            self.editor.ruby_caret_sides(self.version, *at).ok().flatten()
                .is_some_and(|(before, after)| before.page_index == page && double_click_opens_ruby(&ruby.main, before, after, x, y))
        }).map(|(at, _)| at)
    }

    /// Puts the caret at `at` on the given side of the 덧말 there.
    pub(crate) fn place_caret_beside_ruby(&mut self, at: TextPosition, after: bool) -> bool {
        if !self.place_body_caret(at) {
            return false;
        }
        self.set_ruby_side(after);
        true
    }

    /// The 덧말 of a table cell whose 본말 is drawn under the page point (x, y) of the shown
    /// page, as [`Self::ruby_at_point`] finds one in the body.
    pub(crate) fn cell_ruby_at_point(&self, x: f64, y: f64) -> Option<CellTextPosition> {
        let page = self.page()?.index;
        let hit = self.cell_hit(x, y)?;
        let rubies = self.editor.cell_rubies(self.version, hit.paragraph).ok()?;
        rubies.into_iter().find(|(at, ruby)| {
            self.editor.cell_ruby_caret_sides(self.version, *at).ok().flatten()
                .is_some_and(|(before, after)| before.page_index == page && double_click_opens_ruby(&ruby.main, before, after, x, y))
        }).map(|(at, _)| at)
    }

    /// Puts the cell caret at `at` on the given side of the 덧말 there.
    pub(crate) fn place_cell_caret_beside_ruby(&mut self, at: CellTextPosition, after: bool) -> bool {
        if self.set_cell_selection(at, at.byte).is_none() {
            return false;
        }
        self.set_ruby_side(after);
        true
    }

    /// Puts the body caret at `at`, showing its page (for what 고치기 found).
    pub(crate) fn place_body_caret(&mut self, at: TextPosition) -> bool {
        self.set_body_selection(at, at, true).is_some()
    }

    /// Chooses the body object 고치기 found, as a click would, showing its page; true when its
    /// properties can now open.
    pub(crate) fn choose_object_for_modify(&mut self, target: jueony_editor_native::ModifyTarget) -> bool {
        use jueony_editor_native::ModifyKind;
        let owner = target.object;
        let shows = |page: &DocumentPage| match target.kind {
            ModifyKind::Picture => page.pictures.iter().any(|picture| picture.owner == Some(owner)),
            ModifyKind::Equation => page.equations.iter().any(|equation| equation.owner == owner),
            ModifyKind::Table => page.table_cells.iter().any(|cell| cell.table.anchor == owner.anchor && cell.table.control == owner.control),
            _ => super::object_box::page_box_objects(page).iter().any(|(object, _)| *object == owner),
        };
        if !self.page().is_some_and(shows) {
            let Ok(count) = self.page_count() else { return false };
            let Some(page) = (0..count).find_map(|index| document_page(&self.editor, self.version, index).ok().filter(|page| shows(page))) else {
                return false;
            };
            self.page = Some(page);
        }
        let Some(index) = self.page().map(|page| page.index) else { return false };
        match target.kind {
            ModifyKind::Picture => {
                self.picture_focus = Some((self.version, index, owner));
                true
            }
            ModifyKind::Equation => {
                self.equation_focus = Some((self.version, index, owner));
                true
            }
            _ => {
                let Some(found) = self.page().and_then(|page| super::object_box::page_box_objects(page).into_iter().find(|(object, _)| *object == owner))
                    .or_else(|| (target.kind == ModifyKind::Table).then(|| {
                        let page = self.page()?;
                        let bounds = page.table_cells.iter().filter(|cell| cell.table.anchor == owner.anchor && cell.table.control == owner.control)
                            .map(|cell| cell.bounds).reduce(|a, b| {
                                let (left, top) = (a.x.min(b.x), a.y.min(b.y));
                                let (right, bottom) = ((a.x + a.width).max(b.x + b.width), (a.y + a.height).max(b.y + b.height));
                                PageRect { x: left, y: top, width: right - left, height: bottom - top }
                            })?;
                        Some((owner, bounds))
                    }).flatten())
                else {
                    return false;
                };
                self.box_selection = Some((self.version, index, vec![found]));
                true
            }
        }
    }
}
