use super::*;

#[derive(Clone, Copy)]
pub(super) struct BlockSelection {
    version: DocumentVersion,
    origin: DocumentSourceLocation,
    byte: usize,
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

fn sentence_at(text: &str, byte: usize) -> Option<Range<usize>> {
    const STOPS: [char; 6] = ['.', '?', '!', '。', '？', '！'];
    let prefix = text.get(..byte)?;
    let start = prefix.rmatch_indices(STOPS).next().map_or(0, |(at, stop)| at + stop.len());
    let start = byte - text[start..byte].trim_start_matches([' ', '\t']).len();
    let end = text[byte..].match_indices(STOPS).next().map_or(text.len(), |(offset, stop)| byte + offset + stop.len());
    Some(start..end)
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
            || self.rectangle_focus.is_some() || self.picture_focus.is_some()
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

    pub(crate) fn extend_body_line_edge(&mut self, end: bool) {
        if let Some((target, anchor)) = self.body_line_edge(end) {
            if self.set_body_selection(target, anchor, false).is_some() {
                self.block_selection = None;
            }
        }
    }

    fn body_line_edge(&self, end: bool) -> Option<(TextPosition, TextPosition)> {
        if self.cell_focus.is_some() || self.cell_view.is_some() || self.merged_cell.is_some()
            || self.rectangle_focus.is_some() || self.rectangle_pair_focus.is_some()
            || self.picture_focus.is_some() || self.equation_focus.is_some() || self.text_box_focus.is_some()
        {
            return None;
        }
        let caret = self.caret;
        let anchor = self.selection.anchor().unwrap_or(caret);
        if anchor.paragraph != caret.paragraph {
            return None;
        }
        let page = self.page()?.index;
        let range = self.editor.body_line_range(self.version, page, caret)?;
        if caret != anchor && self.editor.caret_rect(self.version, anchor).ok()?.page_index != page {
            return None;
        }
        let byte = if end { range.end } else { range.start };
        Some((TextPosition { byte, ..caret }, anchor))
    }

    pub(crate) fn expand_block_selection(&mut self) {
        if self.cell_view_active() || self.merged_cell.is_some() || self.picture_focus.is_some()
            || self.equation_focus.is_some() || self.text_box_focus.is_some()
        {
            return;
        }
        let Ok(snapshot) = self.text_snapshot() else { return };
        let current = BlockSelection { version: snapshot.version, origin: snapshot.paragraph, byte: snapshot.caret };
        let previous = self.block_selection.filter(|block| block.version == current.version && block.origin == current.origin);
        let range = match previous {
            Some(block) => sentence_at(snapshot.text, block.byte),
            None => word_at(snapshot.text, current.byte),
        };
        let Some(range) = range else { return };
        let applied = match current.origin {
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
