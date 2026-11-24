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
