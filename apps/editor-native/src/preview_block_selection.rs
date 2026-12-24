use super::*;

#[derive(Clone, Copy)]
pub(super) struct BlockSelection {
    version: DocumentVersion,
    origin: DocumentSourceLocation,
    byte: usize,
}

pub(super) struct ReadOnlyBodySpan {
    version: DocumentVersion,
    anchor: TextPosition,
    caret: TextPosition,
    page: u32,
    pub(super) text: String,
    pub(super) fragments: Vec<jueony_editor_native::CellSearchFragment>,
}

pub(super) struct ResponseReturnSelection {
    editor: Arc<()>,
    version: DocumentVersion,
    caret: TextPosition,
    anchor: TextPosition,
    page: u32,
}

#[derive(Clone, Copy)]
pub(super) struct WrappedLineEnd {
    version: DocumentVersion,
    caret: TextPosition,
    anchor: Option<TextPosition>,
    start_byte: usize,
    rect: BodyCaretRect,
}


#[cfg(test)]
thread_local! {
    static TRACE_WRAPPED_END: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn word_character(ch: char) -> bool {
    matches!(ch, '0'..='9' | 'A'..='Z' | 'a'..='z' | '\u{ac00}'..='\u{d7af}' | '\u{3131}'..='\u{318e}')
}

fn word_at(text: &str, byte: usize) -> Option<Range<usize>> {
    let Some(ch) = text.get(byte..)?.chars().next() else { return Some(byte..byte) };
    let word = word_character(ch);
    let start = text[..byte].trim_end_matches(|ch| word_character(ch) == word).len();
    let end = text.len() - text[byte..].trim_start_matches(|ch| word_character(ch) == word).len();
    Some(start..end)
}

/// 낱말 블록 (F3 twice), as Hangul takes it: the word under the caret with the spaces after it.
fn word_block_at(text: &str, byte: usize) -> Option<Range<usize>> {
    let word = word_at(text, byte)?;
    if !text[word.clone()].chars().next().is_some_and(word_character) {
        return Some(word);
    }
    let end = text.len() - text[word.end..].trim_start_matches(' ').len();
    Some(word.start..end)
}

impl Preview {
    pub(crate) fn block_selection_active(&self) -> bool {
        self.block_selection.is_some_and(|block| block.version == self.version)
    }

    pub(crate) fn extend_block_visual_line(&mut self, down: bool) {
        if let Some((target, anchor)) = self.adjacent_block_line(down) {
            self.set_body_selection(target, anchor, false);
        }
    }

    fn adjacent_block_line(&self, down: bool) -> Option<(TextPosition, TextPosition)> {
        let block = self.block_selection.filter(|block| block.version == self.version)?;
        if block.origin != DocumentSourceLocation::Body(self.caret.paragraph)
            || self.cell_focus.is_some() || self.cell_view.is_some() || self.merged_cell.is_some()
            || self.rectangle_focus.is_some() || self.has_picture_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some()
        {
            return None;
        }
        let caret = self.caret;
        let anchor = self.selection.anchor().unwrap_or(caret);
        if anchor.paragraph != caret.paragraph {
            return None;
        }
        let page = self.page()?;
        self.editor.check_body_format_source(self.version, caret).ok()?;
        if self.editor.section_columns(self.version, caret.paragraph.section).ok()?.0 != 1 {
            return None;
        }
        let text = self.editor.paragraph(self.version, caret.paragraph).ok()?;
        let rect_at = |position| {
            self.editor.caret_rect(self.version, position).ok().filter(|rect| {
                rect.page_index == page.index && rect.x.is_finite() && rect.y.is_finite()
                    && rect.height.is_finite() && rect.height > 0.0
            })
        };
        let origin = rect_at(caret)?;
        rect_at(anchor)?;
        // Verify the displayed page against the same revision used for caret and hit testing.
        if document_page(&self.editor, self.version, page.index).ok().as_ref() != Some(page) {
            return None;
        }
        let mut byte = caret.byte;
        for _ in 0..1024 {
            byte = if down {
                byte + text.get(byte..)?.chars().next()?.len_utf8()
            } else {
                text.get(..byte)?.char_indices().next_back()?.0
            };
            let probe = rect_at(TextPosition { byte, ..caret })?;
            if probe.y == origin.y {
                continue;
            }
            // Overlapping or nonmonotonic geometry does not prove a new visual line.
            if (down && probe.y < origin.y + origin.height)
                || (!down && probe.y + probe.height > origin.y)
            {
                return None;
            }
            let target = self.editor.hit_test_body(
                self.version, page.index, origin.x, probe.y + probe.height / 2.0,
            ).ok()??;
            return (target.paragraph == caret.paragraph
                && (if down { target.byte > caret.byte } else { target.byte < caret.byte })
                && text.is_char_boundary(target.byte)
                && rect_at(target)?.y == probe.y).then_some((target, anchor));
        }
        None
    }

    #[cfg_attr(test, track_caller)]
    pub(crate) fn clear_wrapped_line_end(&mut self) {
        #[cfg(test)]
        if TRACE_WRAPPED_END.get() && self.wrapped_line_end.is_some() {
            eprintln!("affinity clear caller={}", std::panic::Location::caller());
        }
        self.wrapped_line_end = None;
    }

    fn current_wrapped_line_end(&self) -> Option<WrappedLineEnd> {
        self.wrapped_line_end.filter(|hint| {
            hint.version == self.version && hint.caret == self.caret
                && self.selection.anchor() == hint.anchor
                && self.page().is_some_and(|page| page.index == hint.rect.page_index)
                && self.cell_focus.is_none() && self.cell_view.is_none() && self.merged_cell.is_none()
                && !self.has_rectangle_focus()
                && !self.has_picture_focus() && self.equation_focus.is_none() && self.text_box_focus.is_none()
        })
    }

    #[cfg(test)]
    pub(crate) fn test_trace_wrapped_line_end(enabled: bool) {
        TRACE_WRAPPED_END.set(enabled);
    }

    #[cfg(test)]
    pub(crate) fn test_log_wrapped_line_end(&self, phase: &str) {
        if !TRACE_WRAPPED_END.get() { return; }
        let hint = self.wrapped_line_end.map(|hint| {
            (hint.version, hint.caret, hint.anchor, hint.start_byte, hint.rect)
        });
        eprintln!("affinity {phase}: hint={hint:?}, valid={}, version={:?}, caret={:?}, anchor={:?}, page={:?}",
            self.current_wrapped_line_end().is_some(), self.version, self.caret,
            self.selection.anchor(), self.page().map(|page| page.index));
    }

    #[cfg(test)]
    pub(crate) fn test_has_wrapped_line_end(&self) -> bool {
        self.current_wrapped_line_end().is_some()
    }

    pub(crate) fn displayed_caret_at(&self, byte: usize, allow_line_hint: bool) -> Result<BodyCaretRect, DocumentError> {
        if allow_line_hint {
            if let Some(hint) = self.current_wrapped_line_end().filter(|hint| hint.caret.byte == byte) {
                return Ok(hint.rect);
            }
        }
        // Beside a 덧말 the caret is drawn on the side ← or → put it.
        if let Some(rect) = self.ruby_side_caret(byte) {
            return Ok(rect);
        }
        self.active_caret_at(byte)
    }

    pub(crate) fn extend_body_line_edge(&mut self, end: bool) {
        if let Some((target, anchor, hint)) = self.body_line_edge(end) {
            if self.set_body_selection(target, anchor, false).is_some() {
                self.wrapped_line_end = hint;
                self.block_selection = None;
            }
        }
    }

    pub(crate) fn allows_body_line_caret_move(&self) -> bool {
        self.body_edge_has_focus() && !self.has_read_only_body_span() && !self.block_selection_active()
            && self.selection.anchor().is_none_or(|anchor| anchor.paragraph == self.caret.paragraph)
    }

    pub(crate) fn allows_body_word_extension(&self) -> bool {
        self.body_edge_has_focus() && !self.has_read_only_body_span() && !self.block_selection_active()
            && !self.has_ordered_object_selection()
    }

    pub(crate) fn has_save_canvas_focus(&self) -> bool {
        // A cell block (F5) holds no unfinished input, so Alt+S and Alt+V save from it as in Hangul.
        ((self.body_edge_has_focus() || self.cell_focus.is_some()) && self.text_snapshot().is_ok()) || self.cell_view_active()
    }

    pub(crate) fn move_body_line_edge(&mut self, end: bool) {
        if !self.allows_body_line_caret_move() {
            return;
        }
        if let Some((target, _, hint)) = self.body_line_edge(end) {
            if self.set_body_selection(target, target, false).is_some() {
                self.wrapped_line_end = hint.map(|hint| WrappedLineEnd { anchor: None, ..hint });
            }
        }
    }

    pub(crate) fn move_body_viewport_edge(&mut self, viewport: [f64; 4], end: bool) -> Option<()> {
        if !self.allows_body_line_caret_move() || self.has_ordered_object_selection() {
            return None;
        }
        let page = self.page()?.index;
        let (edge, start_byte, affinity) = self.editor.viewport_body_line(self.version, page, viewport, end)?;
        // Hangul's 화면 첫 줄·끝 줄로 keep the caret's column on that line.
        let column = self.editor.caret_rect(self.version, self.caret).ok().map(|rect| rect.x);
        let line = self.editor.caret_rect(self.version, edge).ok();
        let same_column = column.zip(line).and_then(|(x, line)| {
            let at = self.editor.hit_test_body(self.version, line.page_index, x, line.y + line.height / 2.0).ok()??;
            let found = self.editor.caret_rect(self.version, at).ok()?;
            ((found.y - line.y).abs() < line.height / 2.0).then_some(at)
        });
        let target = same_column.unwrap_or(edge);
        let affinity = if target == edge { affinity } else { None };
        self.set_body_selection(target, target, false)?;
        self.wrapped_line_end = affinity.map(|rect| WrappedLineEnd {
            version: self.version, caret: target, anchor: None, start_byte, rect,
        });
        Some(())
    }

    pub(crate) fn move_body_paragraph_edge(&mut self, end: bool) -> Option<BodyCaretRect> {
        if !self.allows_body_line_caret_move() || self.has_ordered_object_selection() {
            return None;
        }
        let paragraph = self.caret.paragraph;
        let caret = self.displayed_caret_at(self.caret.byte, true).ok()?;
        if caret.page_index != self.page()?.index
            || !self.editor.source_locations(self.version).ok()?
                .any(|source| source == DocumentSourceLocation::Body(paragraph))
        {
            return None;
        }
        let byte = if end {
            self.editor.paragraph(self.version, paragraph).ok()?.len()
        } else {
            0
        };
        let target = TextPosition { paragraph, byte };
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        self.set_body_selection(target, target, true)?;
        self.clear_wrapped_line_end();
        Some(destination)
    }

    pub(crate) fn move_body_adjacent_paragraph(&mut self, down: bool) -> Option<BodyCaretRect> {
        if !self.allows_body_line_caret_move() || self.has_ordered_object_selection()
            || self.displayed_caret_at(self.caret.byte, true).ok()?.page_index != self.page()?.index
        {
            return None;
        }
        // Inside a paragraph, Ctrl+↑ first goes to that paragraph's start, as in Hangul.
        let paragraph = if !down && self.caret.byte > 0 { self.caret.paragraph } else { self.adjacent_editable_body_paragraph(down)? };
        let target = TextPosition { paragraph, byte: 0 };
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        self.set_body_selection(target, target, true)?;
        self.clear_wrapped_line_end();
        Some(destination)
    }

    /// 다음·이전 문단 처음까지 블록 설정 (Ctrl+Shift+↓/↑): the block reaches to where Ctrl+↓/↑
    /// would take the caret, as in Hangul 2024 (12-22: from inside a paragraph Ctrl+Shift+↑ takes
    /// back to its start, Ctrl+Shift+↓ on to the next paragraph's start).
    pub(crate) fn extend_body_adjacent_paragraph(&mut self, down: bool) -> Option<BodyCaretRect> {
        if !self.allows_body_word_extension() || self.has_ordered_object_selection() {
            return None;
        }
        let paragraph = if !down && self.caret.byte > 0 { self.caret.paragraph } else { self.adjacent_editable_body_paragraph(down)? };
        let target = TextPosition { paragraph, byte: 0 };
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        let anchor = self.selection.anchor().unwrap_or(self.caret);
        self.set_body_selection(target, anchor, true)?;
        self.clear_wrapped_line_end();
        Some(destination)
    }

    /// Alt+Shift+Home/End: selects from the caret to its paragraph's start or end (Hangul 2024 MoveSelParaBegin/End, 12-25).
    pub(crate) fn extend_body_paragraph_edge(&mut self, end: bool) -> Option<BodyCaretRect> {
        if !self.allows_body_word_extension() || self.has_ordered_object_selection() {
            return None;
        }
        let paragraph = self.caret.paragraph;
        let byte = if end { self.editor.paragraph(self.version, paragraph).ok()?.len() } else { 0 };
        let target = TextPosition { paragraph, byte };
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        let anchor = self.selection.anchor().unwrap_or(self.caret);
        self.set_body_selection(target, anchor, true)?;
        self.clear_wrapped_line_end();
        Some(destination)
    }

    pub(super) fn adjacent_editable_body_paragraph(&self, down: bool) -> Option<Paragraph> {
        let current = self.caret.paragraph;
        let index = if down { current.index.checked_add(1)? } else { current.index.checked_sub(1)? };
        let paragraph = Paragraph { index, ..current };
        let mut addresses = self.editor.editable_body_addresses_in_section(self.version, current.section).ok()?;
        if !addresses.any(|address| address == if down { current } else { paragraph })
            || addresses.next() != Some(if down { paragraph } else { current })
        {
            return None;
        }
        Some(paragraph)
    }

    fn select_all_body_edges(&self) -> Option<(TextPosition, TextPosition)> {
        if !self.body_edge_has_focus() || self.has_ordered_object_selection() {
            return None;
        }
        let start = self.editor.body_document_edge(self.version, false)?;
        let end = self.editor.body_document_edge(self.version, true)?;
        (start != end).then_some((start, end))
    }

    pub(crate) fn can_select_all_body(&self) -> bool {
        self.select_all_body_edges().is_some() || self.cell_focus.is_some() || self.whole_body().is_some()
    }

    pub(crate) fn select_all_body(&mut self) -> bool {
        let Some((start, end)) = self.select_all_body_edges() else { return self.select_everything(); };
        if start.paragraph.section != end.paragraph.section {
            self.select_read_only_body_span(end, start);
            return self.current_read_only_body_span().is_some_and(|span| span.anchor == start && span.caret == end);
        }
        if self.set_body_selection(end, start, true).is_none() {
            return self.select_everything();
        }
        self.block_selection = None;
        true
    }

    pub(crate) fn extend_body_document_edge(&mut self, end: bool) {
        if self.cell_view.is_some() {
            let Some(focus) = self.active_cell_view() else { return };
            if focus.path.owners().len() != 1 || focus.input_field.is_some() {
                return;
            }
            let CellViewLocation::Caret { cell, paragraph, byte } = focus.location else { return };
            let path = focus.path.clone();
            let anchor = focus.text_anchor.unwrap_or(byte);
            let Some((address, _)) = super::body_style_selection::nested_text_position(&path, focus.location) else { return };
            let Ok(text) = self.editor.nested_cell_text(self.version, &address) else { return };
            if !text.is_char_boundary(byte as usize) || !text.is_char_boundary(anchor as usize) {
                return;
            }
            let Ok(boundary) = u32::try_from(if end { text.len() } else { 0 }) else { return };
            self.set_nested_text_selection(path, CellViewLocation::Caret { cell, paragraph, byte: boundary }, anchor);
            return;
        }
        // A direct text cell owns this chord while its paragraph has focus.
        if let Some(cell) = self.cell_focus {
            if self.merged_cell.is_some() {
                return;
            }
            let Ok(text) = self.editor.cell_paragraph(self.version, cell.caret.paragraph) else { return };
            let anchor = cell.anchor.unwrap_or(cell.caret.byte);
            if !text.is_char_boundary(anchor) || !text.is_char_boundary(cell.caret.byte) {
                return;
            }
            let byte = if end { text.len() } else { 0 };
            self.set_cell_selection(CellTextPosition { byte, ..cell.caret }, anchor);
            return;
        }
        if !self.body_edge_has_focus() {
            return;
        }
        let Some(target) = self.editor.body_document_edge(self.version, end) else { return };
        let anchor = self.selection.anchor().unwrap_or(self.caret);
        if target.paragraph.section != anchor.paragraph.section {
            self.select_read_only_body_span(target, anchor);
            return;
        }
        if self.set_body_selection(target, anchor, true).is_some() {
            self.block_selection = None;
        }
    }

    pub(super) fn select_read_only_body_span(&mut self, caret: TextPosition, anchor: TextPosition) {
        if self.current_read_only_body_span().is_some_and(|span| span.caret == caret && span.anchor == anchor) {
            return;
        }
        let Ok(rect) = self.editor.caret_rect(self.version, caret) else { return };
        let (start, end) = ordered_sections(caret, anchor);
        let page = rect.page_index;
        let Ok((text, fragments)) = self.editor.read_body_section_projection(self.version, page, start, end)
            else { return };
        if self.page().map(|page| page.index) != Some(page) {
            let Ok(document) = document_page(&self.editor, self.version, page) else { return };
            self.page = Some(document);
        }
        self.caret = caret;
        self.selection = BodySelection::read_only_section(anchor);
        self.read_only_body_span = Some(ReadOnlyBodySpan { version: self.version, anchor, caret, page, text, fragments });
        self.body_span_overlay = None;
        self.block_selection = None;
        self.notice = None;
        self.cancel_pending_input();
    }

    pub(crate) fn has_read_only_body_span(&self) -> bool {
        self.selection.is_read_only()
    }

    pub(super) fn current_read_only_body_span(&self) -> Option<&ReadOnlyBodySpan> {
        self.read_only_body_span.as_ref().filter(|span| {
            span.version == self.version && span.caret == self.caret
                && Some(span.anchor) == self.selection.anchor() && Some(span.page) == self.page().map(|page| page.index)
        })
    }

    pub(super) fn read_only_body_endpoints(&self) -> Option<(TextPosition, TextPosition)> {
        let span = self.current_read_only_body_span()?;
        Some(ordered_sections(span.caret, span.anchor))
    }

    pub(crate) fn cancel_read_only_body_span(&mut self) {
        if self.has_read_only_body_span() {
            self.selection.clear();
        }
        self.read_only_body_span = None;
    }

    pub(crate) fn remember_response_return_selection(&mut self) {
        self.response_return_selection = self.current_read_only_body_span().map(|span| ResponseReturnSelection {
            editor: self.editor.review_identity(), version: self.version,
            caret: span.caret, anchor: span.anchor, page: span.page,
        });
    }

    pub(crate) fn restore_response_return_selection(&mut self) {
        let Some(saved) = self.response_return_selection.take() else { return };
        if self.version == saved.version && Arc::ptr_eq(&self.editor.review_identity(), &saved.editor)
            && self.caret == saved.caret && self.page().map(|page| page.index) == Some(saved.page)
            && self.body_edge_has_focus() && self.selection.anchor().is_none()
        {
            self.select_read_only_body_span(saved.caret, saved.anchor);
        }
    }

    fn body_edge_has_focus(&self) -> bool {
        !(self.cell_focus.is_some() || self.cell_view.is_some() || self.merged_cell.is_some()
            || self.has_rectangle_focus()
            || self.has_picture_focus() || self.equation_focus.is_some() || self.text_box_focus.is_some())
    }

    fn body_line_edge(&self, end: bool) -> Option<(TextPosition, TextPosition, Option<WrappedLineEnd>)> {
        if !self.body_edge_has_focus() {
            return None;
        }
        let caret = self.caret;
        let anchor = self.selection.anchor().unwrap_or(caret);
        if anchor.paragraph != caret.paragraph {
            return None;
        }
        if let Some(hint) = self.current_wrapped_line_end() {
            let target = if end { caret } else { TextPosition { byte: hint.start_byte, ..caret } };
            return Some((target, anchor, end.then_some(WrappedLineEnd {
                anchor: (target != anchor).then_some(anchor), ..hint
            })));
        }
        let page = self.page()?.index;
        let (range, wrapped_end) = self.editor.visible_body_line_end(self.version, page, caret)?;
        #[cfg(test)]
        if TRACE_WRAPPED_END.get() {
            eprintln!("affinity projection: range={range:?}, verified_end={wrapped_end:?}, page={page}");
        }
        if caret != anchor && self.editor.caret_rect(self.version, anchor).ok()?.page_index != page {
            return None;
        }
        let byte = if end { range.end } else { range.start };
        let target = TextPosition { byte, ..caret };
        let hint = wrapped_end.filter(|_| end && anchor != target).map(|rect| WrappedLineEnd {
            version: self.version, caret: target, anchor: Some(anchor), start_byte: range.start, rect,
        });
        Some((target, anchor, hint))
    }

    pub(crate) fn expand_block_selection(&mut self) {
        if self.cell_view_active() || self.merged_cell.is_some() || self.has_picture_focus()
            || self.equation_focus.is_some() || self.text_box_focus.is_some()
        {
            return;
        }
        let Ok(snapshot) = self.text_snapshot() else { return };
        let current = BlockSelection { version: snapshot.version, origin: snapshot.paragraph, byte: snapshot.caret };
        // After the third press the block runs from the paragraph where it began to the next
        // paragraph's start, where the caret now is: the fourth press takes the whole document.
        if let Some(BlockSelection { origin: DocumentSourceLocation::Body(paragraph), version, .. }) = self.block_selection {
            let next = Paragraph { index: paragraph.index + 1, ..paragraph };
            if version == current.version && self.selection.anchor() == Some(TextPosition { paragraph, byte: 0 })
                && self.caret == (TextPosition { paragraph: next, byte: 0 })
            {
                self.select_all_body();
                return;
            }
        }
        let previous = self.block_selection.filter(|block| block.version == current.version && block.origin == current.origin);
        // Hangul's F3: the first press starts a block at the caret, the second takes the word,
        // the third the paragraph and the fourth the whole document.
        let Some(block) = previous else {
            let applied = match current.origin {
                DocumentSourceLocation::Body(paragraph) => {
                    let at = TextPosition { paragraph, byte: current.byte };
                    self.set_body_selection(at, at, true)
                }
                DocumentSourceLocation::Cell(paragraph) => {
                    self.set_cell_selection(CellTextPosition { paragraph, byte: current.byte }, current.byte)
                }
            };
            if applied.is_some() {
                self.block_selection = Some(current);
            }
            return;
        };
        let selected = snapshot.anchor.filter(|anchor| *anchor != snapshot.caret)
            .map(|anchor| anchor.min(snapshot.caret)..anchor.max(snapshot.caret));
        let whole = 0..snapshot.text.len();
        let word = word_block_at(snapshot.text, block.byte);
        let range = match selected {
            None => word.or(Some(whole.clone())),
            Some(range) if range == whole => {
                // The fourth press: the whole document, in the body.
                if matches!(current.origin, DocumentSourceLocation::Body(_)) {
                    self.select_all_body();
                }
                return;
            }
            Some(_) => Some(whole.clone()),
        };
        let Some(range) = range else { return };
        let applied = match current.origin {
            // 한 문단 블록 (the third press) takes the paragraph's end too, as in Hangul: the block
            // runs to the next paragraph's start, so typing over it joins the two.
            DocumentSourceLocation::Body(paragraph)
                if selected.is_some() && range == whole
                    && self.editor.paragraph(self.version, Paragraph { index: paragraph.index + 1, ..paragraph }).is_ok() =>
            {
                let next = Paragraph { index: paragraph.index + 1, ..paragraph };
                self.set_body_selection(TextPosition { paragraph: next, byte: 0 }, TextPosition { paragraph, byte: 0 }, true)
            }
            DocumentSourceLocation::Body(paragraph) => self.set_body_selection(
                TextPosition { paragraph, byte: range.end },
                TextPosition { paragraph, byte: range.start }, true,
            ),
            DocumentSourceLocation::Cell(paragraph) => self.set_cell_selection(
                CellTextPosition { paragraph, byte: range.end }, range.start,
            ),
        };
        if applied.is_some() {
            self.block_selection = Some(previous.unwrap_or(current));
        }
    }

    pub(crate) fn cancel_block_selection(&mut self) {
        self.block_selection = None;
        if let Some(cell) = self.cell_focus {
            self.set_cell_selection(cell.caret, cell.caret.byte);
        } else {
            self.set_body_selection(self.caret, self.caret, false);
        }
    }

    pub(super) fn exit_empty_block_selection(&mut self) -> bool {
        if !self.block_selection_active() || self.has_body_span() || !matches!(self.active_selection(), Ok(None)) {
            return false;
        }
        self.block_selection = None;
        true
    }
}

fn ordered_sections(first: TextPosition, second: TextPosition) -> (TextPosition, TextPosition) {
    if first.paragraph.section < second.paragraph.section { (first, second) } else { (second, first) }
}
