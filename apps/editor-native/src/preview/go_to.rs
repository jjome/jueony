//! 찾아가기 (Alt+G): moves the caret to the start of a page or a section and shows that page.

use super::*;

impl Preview {
    /// How many sections the body has.
    pub(crate) fn body_section_count(&self) -> usize {
        (0..4096).take_while(|section| self.editor.paragraph(self.version, Paragraph { section: *section, index: 0 }).is_ok()).count()
    }

    /// The first body position of page `index` (0-based): the first body text the page shows,
    /// or the start of the first section for a page without body text.
    pub(crate) fn page_start_position(&self, index: u32) -> Result<TextPosition, DocumentError> {
        let page = document_page(&self.editor, self.version, index)?;
        let mut runs: Vec<_> = page.text.iter().filter(|run| !run.text.is_empty()).collect();
        runs.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y).then(a.bounds.x.total_cmp(&b.bounds.x)));
        for run in runs {
            let (x, y) = (run.bounds.x + run.bounds.width.min(0.5) / 2.0, run.bounds.y + run.bounds.height / 2.0);
            if let Ok(Some(at)) = self.editor.hit_test_body(self.version, index, x, y) {
                let start = TextPosition { paragraph: at.paragraph, byte: 0 };
                // A paragraph that began on an earlier page keeps the caret where this page starts.
                let on_page = self.editor.caret_rect(self.version, start).is_ok_and(|rect| rect.page_index == index);
                return Ok(if on_page { start } else { at });
            }
        }
        if index == 0 {
            return Ok(TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 });
        }
        Err(DocumentError::InvalidPageRange)
    }

    /// The start of section `section` (0-based).
    pub(crate) fn section_start_position(&self, section: usize) -> Result<TextPosition, DocumentError> {
        let paragraph = Paragraph { section, index: 0 };
        self.editor.paragraph(self.version, paragraph)?;
        Ok(TextPosition { paragraph, byte: 0 })
    }

    /// 줄 간격 넓게·좁게 (Alt+Shift+Z / Alt+Shift+A): `delta` percent on the caret's paragraph, or
    /// on each paragraph of a selection, kept between 0% and 500% as in Hangul. Returns whether one changed.
    pub(crate) fn step_body_line_spacing(&mut self, delta: i32) -> Result<bool, DocumentError> {
        if self.cell_focus.is_some() || self.cell_view_active() || self.has_picture_focus() || self.has_rectangle_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some() || self.has_read_only_body_span()
        {
            return Err(DocumentError::Unsupported);
        }
        let (caret, anchor) = (self.caret, self.selection.anchor().unwrap_or(self.caret));
        let (first, last) = match self.selection.span(self.caret) {
            Ok(Some(span)) if span.start.paragraph.section == span.end.paragraph.section => (span.start.paragraph, span.end.paragraph),
            _ => (caret.paragraph, caret.paragraph),
        };
        let mut version = self.version;
        for index in first.index..=last.index {
            let paragraph = Paragraph { section: first.section, index };
            let current = self.editor.body_percent_line_spacing(version, paragraph)?;
            let next = (current + delta).clamp(0, 500);
            if next != current {
                version = self.editor.set_body_percent_line_spacing(version, paragraph, next)?;
            }
        }
        if version == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(version);
        self.set_body_selection(caret, anchor, true);
        Ok(true)
    }

    /// The height of the caret's line, in page units.
    pub(crate) fn caret_line_height(&self) -> Option<f64> {
        self.editor.caret_rect(self.version, self.caret).ok().map(|rect| rect.height)
    }

    fn plain_body_caret(&self) -> bool {
        self.cell_focus.is_none() && !self.cell_view_active() && self.merged_cell.is_none() && !self.has_picture_focus()
            && !self.has_rectangle_focus() && self.equation_focus.is_none() && self.text_box_focus.is_none()
            && !self.has_read_only_body_span() && !self.block_selection_active() && self.pending_high_surrogate.is_none()
    }

    /// The body position one visual line above or below `from`, at about the same x, crossing
    /// paragraphs and pages as Hangul's ↑ and ↓ do. None at the first or last line.
    fn body_line_neighbour(&self, from: TextPosition, x: f64, down: bool) -> Option<TextPosition> {
        let rect = self.editor.caret_rect(self.version, from).ok()?;
        let height = if rect.height.is_finite() && rect.height > 0.0 { rect.height } else { 10.0 };
        let different_line = |at: TextPosition| {
            self.editor.caret_rect(self.version, at).ok().is_some_and(|probe| {
                probe.page_index != rect.page_index || if down { probe.y > rect.y + height / 2.0 } else { probe.y < rect.y - height / 2.0 }
            })
        };
        // Probe below or above the line in half-line steps, so wider line spacing is crossed too.
        for step in 1..=12 {
            let offset = height * (0.5 + f64::from(step) * 0.5);
            let y = if down { rect.y + offset } else { rect.y + height - offset };
            if y < 0.0 {
                break;
            }
            if let Ok(Some(at)) = self.editor.hit_test_body(self.version, rect.page_index, x, y) {
                if different_line(at) {
                    // A probe in the gap between lines can land beside the column; ask again
                    // through the middle of the line it found.
                    let line = self.editor.caret_rect(self.version, at).ok()?;
                    let middle = line.y + line.height / 2.0;
                    let settled = self.editor.hit_test_body(self.version, line.page_index, x, middle).ok().flatten();
                    return Some(settled.filter(|settled| different_line(*settled)).unwrap_or(at));
                }
            }
        }
        // Then the nearest line of the next or previous page.
        let count = self.page_count().ok()?;
        let page_index = if down { rect.page_index.checked_add(1).filter(|page| *page < count)? } else { rect.page_index.checked_sub(1)? };
        let page = document_page(&self.editor, self.version, page_index).ok()?;
        let mut runs: Vec<_> = page.text.iter().filter(|run| !run.text.is_empty()).collect();
        runs.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y));
        if !down {
            runs.reverse();
        }
        runs.into_iter().find_map(|run| {
            self.editor.hit_test_body(self.version, page_index, x, run.bounds.y + run.bounds.height / 2.0).ok().flatten()
        })
    }

    /// 한 줄 위·아래로 (↑/↓), or `lines` of them for 한 화면 앞·뒤로 (PageUp/PageDown). Shift keeps
    /// the anchor and extends the block. Returns where the caret went, or None when it stays.
    pub(crate) fn move_body_visual_lines(&mut self, down: bool, extend: bool, lines: usize) -> Option<BodyCaretRect> {
        if !self.plain_body_caret() || self.has_ordered_object_selection() {
            return None;
        }
        let anchor = if extend { self.selection.anchor().unwrap_or(self.caret) } else { self.caret };
        // A hair left of the caret, so a column exactly on a character edge keeps the left side
        // of that edge as Hangul does.
        let x = self.editor.caret_rect(self.version, self.caret).ok()?.x - 0.25;
        let mut target = self.caret;
        for _ in 0..lines.max(1) {
            match self.body_line_neighbour(target, x, down) {
                Some(next) => target = next,
                None => break,
            }
        }
        if target == self.caret {
            // At the first or last line Hangul goes to the line's start or end.
            let edge = if down {
                let text = self.editor.paragraph(self.version, target.paragraph).ok()?;
                TextPosition { byte: text.len(), ..target }
            } else {
                TextPosition { byte: 0, ..target }
            };
            if lines > 1 && edge != target {
                target = edge;
            } else {
                return None;
            }
        }
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        let page = document_page(&self.editor, self.version, destination.page_index).ok()?;
        self.set_body_selection(target, if extend { anchor } else { target }, true)?;
        self.clear_wrapped_line_end();
        self.page = Some(page);
        Some(destination)
    }

    /// 한 단어 왼쪽·오른쪽으로, 문단 나눔 포함 (Alt+Shift+← / Alt+Shift+→): Ctrl+←/→ that also steps
    /// over a paragraph break to the next paragraph's start or the previous one's end.
    pub(crate) fn move_body_word_across(&mut self, forward: bool) -> Option<BodyCaretRect> {
        let before = self.caret;
        if let Some(rect) = self.move_body_word(forward) {
            if self.caret != before {
                return Some(rect);
            }
        }
        if !self.allows_body_line_caret_move() {
            return None;
        }
        let paragraph = self.adjacent_editable_body_paragraph(forward)?;
        let byte = if forward { 0 } else { self.editor.paragraph(self.version, paragraph).ok()?.len() };
        let target = TextPosition { paragraph, byte };
        let rect = self.editor.caret_rect(self.version, target).ok()?;
        self.set_body_selection(target, target, true)?;
        self.clear_wrapped_line_end();
        Some(rect)
    }

    /// 문단 위·아래로 이동 (Alt+Shift+↑ / Alt+Shift+↓): the caret's paragraph trades its text with the
    /// one above or below, as 정렬 trades texts, and is left selected in its new place as Hangul
    /// leaves it. Returns false at the first or last paragraph.
    pub(crate) fn move_body_paragraph_text(&mut self, down: bool) -> Result<bool, DocumentError> {
        if !self.plain_body_caret() || self.has_body_span() || self.has_ordered_object_selection() {
            return Err(DocumentError::Unsupported);
        }
        let current = self.caret.paragraph;
        let Some(other) = self.adjacent_editable_body_paragraph(down) else { return Ok(false) };
        let moving = self.editor.paragraph(self.version, current)?.to_owned();
        let staying = self.editor.paragraph(self.version, other)?.to_owned();
        let mut version = self.version;
        version = self.editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: current, bytes: 0..moving.len() }, replacement: &staying,
        })?;
        version = self.editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: other, bytes: 0..staying.len() }, replacement: &moving,
        })?;
        self.cancel_pending_input();
        let start = TextPosition { paragraph: other, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret: start }));
        self.set_body_selection(TextPosition { paragraph: other, byte: moving.len() }, start, true);
        Ok(true)
    }

    /// 문서의 처음·끝으로 (Ctrl+PageUp / Ctrl+PageDown).
    pub(crate) fn move_body_document_edge(&mut self, end: bool) -> Option<BodyCaretRect> {
        if !self.plain_body_caret() {
            return None;
        }
        let target = if end {
            let section = self.body_section_count().checked_sub(1)?;
            let last = (0..1_000_000)
                .take_while(|index| self.editor.paragraph(self.version, Paragraph { section, index: *index }).is_ok())
                .last()?;
            let paragraph = Paragraph { section, index: last };
            TextPosition { paragraph, byte: self.editor.paragraph(self.version, paragraph).ok()?.len() }
        } else {
            TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 }
        };
        self.go_to_body_position(target).ok()?;
        self.editor.caret_rect(self.version, target).ok()
    }

    /// 한 쪽 앞·뒤로 (Alt+PageUp / Alt+PageDown): the start of the previous or next page, or of
    /// this one when there is no other.
    pub(crate) fn move_body_page(&mut self, down: bool) -> Option<BodyCaretRect> {
        if !self.plain_body_caret() {
            return None;
        }
        let current = self.editor.caret_rect(self.version, self.caret).ok()?.page_index;
        let count = self.page_count().ok()?;
        let page = if down { (current + 1).min(count.saturating_sub(1)) } else { current.saturating_sub(1) };
        let target = self.page_start_position(page).ok()?;
        self.go_to_body_position(target).ok()?;
        self.editor.caret_rect(self.version, target).ok()
    }

    /// Puts the caret at `caret` and shows the page it is on.
    pub(crate) fn go_to_body_position(&mut self, caret: TextPosition) -> Result<(), DocumentError> {
        // A block, even one across paragraphs, gives way to the new caret as in Hangul.
        if !self.plain_body_caret() {
            return Err(DocumentError::Unsupported);
        }
        let index = self.editor.caret_rect(self.version, caret)?.page_index;
        let page = document_page(&self.editor, self.version, index)?;
        self.set_pointer_selection(caret, caret).ok_or(DocumentError::InvalidRange)?;
        self.clear_rectangle_focus();
        self.clear_picture_pair_focus();
        self.page = Some(page);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go_to_finds_page_and_section_starts_in_a_blank_document() {
        let mut preview = Preview::new().unwrap();
        assert_eq!(preview.body_section_count(), 1);
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        assert_eq!(preview.page_start_position(0), Ok(start));
        assert_eq!(preview.section_start_position(0), Ok(start));
        assert!(preview.section_start_position(1).is_err());
        assert!(preview.page_start_position(5).is_err());
        assert_eq!(preview.go_to_body_position(start), Ok(()));
        assert_eq!(preview.page().map(|page| page.index), Some(0));
    }

    #[test]
    fn line_spacing_keys_move_ten_percent_within_hangul_limits() {
        let mut preview = Preview::new().unwrap();
        assert!(preview.insert_character('가'));
        let paragraph = preview.caret.paragraph;
        let spacing = |preview: &Preview| preview.editor.body_percent_line_spacing(preview.version, paragraph).unwrap();
        let start = spacing(&preview);
        assert_eq!(preview.step_body_line_spacing(10), Ok(true));
        assert_eq!(spacing(&preview), start + 10);
        assert_eq!(preview.step_body_line_spacing(-10), Ok(true));
        assert_eq!(spacing(&preview), start);
        // Hangul's range is 0–500%; both ends still lay the page out.
        while preview.step_body_line_spacing(-10) == Ok(true) {}
        assert_eq!(spacing(&preview), 0);
        assert_eq!(preview.step_body_line_spacing(-10), Ok(false));
        assert!(preview.editor.caret_rect(preview.version, preview.caret).is_ok());
        while preview.step_body_line_spacing(10) == Ok(true) {}
        assert_eq!(spacing(&preview), 500);
        assert!(preview.editor.caret_rect(preview.version, preview.caret).is_ok());
        assert!(preview.page_count().is_ok_and(|count| count >= 1));
    }

    fn three_paragraphs() -> Preview {
        let mut preview = Preview::new().unwrap();
        for (index, text) in ["가나다 라마바", "사아자 차카타", "파하"].iter().enumerate() {
            if index > 0 {
                assert!(preview.committed_unit(13));
            }
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
        }
        preview
    }

    fn at(section_index: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: Paragraph { section: 0, index: section_index }, byte }
    }

    #[test]
    fn arrow_and_page_keys_move_the_caret_like_hangul() {
        let mut preview = three_paragraphs();
        // Ctrl+PageUp and Ctrl+PageDown: the document's start and end.
        assert!(preview.move_body_document_edge(false).is_some());
        assert_eq!(preview.caret, at(0, 0));
        assert!(preview.move_body_document_edge(true).is_some());
        assert_eq!(preview.caret, at(2, "파하".len()));
        // ↑ from the last line reaches the line above; ↓ comes back down.
        assert!(preview.move_body_visual_lines(false, false, 1).is_some());
        assert_eq!(preview.caret.paragraph.index, 1);
        assert!(preview.move_body_visual_lines(true, false, 1).is_some());
        assert_eq!(preview.caret.paragraph.index, 2);
        // Shift+↑ keeps the anchor and extends the block across paragraphs.
        assert!(preview.move_body_visual_lines(false, true, 1).is_some());
        assert_eq!(preview.selection.anchor().map(|anchor| anchor.paragraph.index), Some(2));
        assert_eq!(preview.caret.paragraph.index, 1);
        // PageUp from the first line goes to its start.
        assert!(preview.move_body_document_edge(false).is_some());
        assert!(preview.go_to_body_position(at(0, "가나".len())).is_ok());
        assert!(preview.move_body_visual_lines(false, false, 20).is_some());
        assert_eq!(preview.caret, at(0, 0));
        // Alt+PageDown on a one-page document goes to this page's start.
        assert!(preview.move_body_page(true).is_some());
        assert_eq!(preview.caret, at(0, 0));
    }

    #[test]
    fn f3_starts_a_block_then_takes_word_paragraph_and_document_like_hangul() {
        let mut preview = three_paragraphs();
        assert!(preview.go_to_body_position(at(0, "가".len())).is_ok());
        let selection = |preview: &Preview| (preview.selection.anchor(), preview.caret);
        preview.expand_block_selection();
        assert!(preview.block_selection_active());
        assert_eq!(selection(&preview).1, at(0, "가".len()));
        assert!(selection(&preview).0.is_none_or(|anchor| anchor == preview.caret), "the first press selects nothing");
        preview.expand_block_selection();
        assert_eq!(selection(&preview), (Some(at(0, 0)), at(0, "가나다".len())));
        preview.expand_block_selection();
        assert_eq!(selection(&preview), (Some(at(0, 0)), at(0, "가나다 라마바".len())));
        preview.expand_block_selection();
        assert!(preview.has_body_span(), "the fourth press takes the whole document");
    }

    #[test]
    fn alt_shift_words_cross_paragraphs_and_paragraphs_move_selected() {
        let mut preview = three_paragraphs();
        // From the end of the first paragraph, Alt+Shift+→ goes on into the second.
        assert!(preview.go_to_body_position(at(0, "가나다 라마바".len())).is_ok());
        assert!(preview.move_body_word_across(true).is_some());
        assert_eq!(preview.caret, at(1, 0));
        assert!(preview.move_body_word_across(false).is_some());
        assert_eq!(preview.caret, at(0, "가나다 라마바".len()));
        // Alt+Shift+↓ moves the first paragraph below the second and leaves it selected.
        assert_eq!(preview.move_body_paragraph_text(true), Ok(true));
        let text = |preview: &Preview, index| preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).unwrap().to_owned();
        assert_eq!((text(&preview, 0), text(&preview, 1)), ("사아자 차카타".to_owned(), "가나다 라마바".to_owned()));
        assert_eq!(preview.selection.anchor(), Some(at(1, 0)));
        assert_eq!(preview.caret, at(1, "가나다 라마바".len()));
        // At the last paragraph there is nowhere to go.
        assert!(preview.go_to_body_position(at(2, 0)).is_ok());
        assert_eq!(preview.move_body_paragraph_text(true), Ok(false));
    }

    #[test]
    fn alt_y_deletes_to_the_line_end_and_typing_replaces_a_select_all() {
        let mut preview = three_paragraphs();
        assert!(preview.go_to_body_position(at(0, "가나다 ".len())).is_ok());
        preview.delete_to_line_end();
        assert_eq!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 0 }), Ok("가나다 "));
        assert_eq!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 1 }), Ok("사아자 차카타"));
        assert!(preview.select_all_body());
        assert!(preview.committed_unit(u16::from(b'X')));
        assert_eq!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 0 }), Ok("X"));
        assert!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 1 }).is_err());
    }

    #[test]
    fn shift_enter_breaks_the_line_inside_one_paragraph() {
        let mut preview = Preview::new().unwrap();
        for character in "가나".chars() {
            assert!(preview.insert_character(character));
        }
        assert!(preview.insert_line_break());
        assert!(preview.insert_character('다'));
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "가나\n다");
        assert_eq!(preview.body_section_count(), 1);
        assert!(preview.editor.paragraph(preview.version, Paragraph { section: 0, index: 1 }).is_err(), "still one paragraph");
    }
}
