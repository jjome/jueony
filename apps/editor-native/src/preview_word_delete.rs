use super::*;
use jueony_editor_native::{CellPathStep, NestedCellAddress};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Class { Space, Hangul, Latin, Digit, Punctuation }

fn class(ch: char) -> Class {
    match ch {
        ' ' | '\t' | '\r' | '\n' | '\u{a0}' => Class::Space,
        '\u{ac00}'..='\u{d7af}' | '\u{3131}'..='\u{318e}' | '\u{1100}'..='\u{11ff}' => Class::Hangul,
        'A'..='Z' | 'a'..='z' => Class::Latin,
        '0'..='9' => Class::Digit,
        _ => Class::Punctuation,
    }
}

/// The word a double click at `byte` picks: the run of the same kind of character around it
/// (Hangul, Latin, digits or punctuation); none on a space or an empty paragraph.
pub(crate) fn word_at(text: &str, byte: usize) -> Option<Range<usize>> {
    let after = text.get(byte..)?.chars().next();
    let before = text.get(..byte)?.chars().next_back();
    // At a word's end the click belongs to the word before it.
    let kind = after.map(class).filter(|kind| *kind != Class::Space).or_else(|| before.map(class))?;
    if kind == Class::Space {
        return None;
    }
    let start = text[..byte].trim_end_matches(|ch| class(ch) == kind).len();
    let end = byte + text[byte..].len() - text[byte..].trim_start_matches(|ch| class(ch) == kind).len();
    (start < end).then_some(start..end)
}

impl Preview {
    /// 마우스로 두 번 누르기 한 곳에 입력 가능: a double click at `y` (page DIPs) below the end of the
    /// body adds empty paragraphs down to that line and leaves the caret there. False when the caret
    /// is not at the end of the last body paragraph or the click is on or above its line.
    pub(crate) fn add_lines_down_to(&mut self, y: f64) -> bool {
        let (caret, below, height) = {
            let Ok(snapshot) = self.text_snapshot() else { return false };
            let jueony_editor_native::DocumentSourceLocation::Body(paragraph) = snapshot.paragraph else { return false };
            let last = self.editor.paragraph(self.version, Paragraph { index: paragraph.index + 1, ..paragraph }).is_err()
                && self.editor.paragraph(self.version, Paragraph { section: paragraph.section + 1, index: 0 }).is_err();
            if !last || snapshot.caret != snapshot.text.len() {
                return false;
            }
            let Ok(rect) = self.active_caret_at(snapshot.caret) else { return false };
            (snapshot.caret, y - (rect.y + rect.height), rect.height)
        };
        if height <= 0.0 || below < height / 2.0 || caret != self.caret.byte {
            return false;
        }
        let lines = (below / height).ceil().min(200.0) as usize;
        for _ in 0..lines {
            self.committed_unit(13);
        }
        true
    }

    /// 두 번 누르기: selects the body word at the caret; false where there is none.
    pub(crate) fn select_word_at_caret(&mut self) -> bool {
        let Ok(snapshot) = self.text_snapshot() else { return false };
        let jueony_editor_native::DocumentSourceLocation::Body(paragraph) = snapshot.paragraph else { return false };
        let Some(bytes) = word_at(snapshot.text, snapshot.caret) else { return false };
        self.select_found_range(&TextRange { paragraph, bytes }).is_some()
    }
}

pub(super) fn word_range(text: &str, byte: usize, direction: Direction) -> Option<Range<usize>> {
    let range = match direction {
        Direction::Left => {
            let prefix = text.get(..byte)?;
            let word_end = prefix.trim_end_matches(|ch| class(ch) == Class::Space).len();
            let word = &prefix[..word_end];
            let start = word.chars().next_back().map_or(0, |last| {
                word.trim_end_matches(|ch| class(ch) == class(last)).len()
            });
            start..byte
        }
        Direction::Right => {
            let tail = text.get(byte..)?;
            let first = class(tail.chars().next()?);
            let rest = tail.trim_start_matches(|ch| class(ch) == first);
            let rest = if first == Class::Space { rest } else { rest.trim_start_matches(|ch| class(ch) == Class::Space) };
            byte..text.len() - rest.len()
        }
    };
    (!range.is_empty()).then_some(range)
}

fn cell_address(path: &CellTablePath, cell: CellCoordinate, paragraph: usize) -> NestedCellAddress {
    let root = path.root();
    let mut control = root.control;
    let mut steps = Vec::with_capacity(path.owners().len() + 1);
    for owner in path.owners() {
        steps.push(CellPathStep { control, row: owner.cell.row, column: owner.cell.column, paragraph: owner.paragraph as usize });
        control = owner.control as usize;
    }
    steps.push(CellPathStep { control, row: cell.row, column: cell.column, paragraph });
    NestedCellAddress { anchor: root.anchor, path: steps }
}

impl Preview {
    pub(crate) fn move_body_word(&mut self, forward: bool) -> Option<BodyCaretRect> {
        self.change_body_word_selection(forward, false)
    }

    pub(crate) fn extend_body_word(&mut self, forward: bool) -> Option<BodyCaretRect> {
        self.change_body_word_selection(forward, true)
    }

    fn change_body_word_selection(&mut self, forward: bool, extend: bool) -> Option<BodyCaretRect> {
        let allowed = if extend { self.allows_body_word_extension() } else { self.allows_body_line_caret_move() };
        if !allowed || self.has_ordered_object_selection()
            || self.displayed_caret_at(self.caret.byte, true).ok()?.page_index != self.page()?.index
        {
            return None;
        }
        let direction = if forward { Direction::Right } else { Direction::Left };
        let text = self.editor.paragraph(self.version, self.caret.paragraph).ok()?;
        if !text.is_char_boundary(self.caret.byte) {
            return None;
        }
        let target = match word_range(text, self.caret.byte, direction) {
            Some(range) => TextPosition {
                byte: if forward { range.end } else { range.start },
                ..self.caret
            },
            None => {
                let paragraph = self.adjacent_editable_body_paragraph(forward)?;
                let byte = if forward { 0 } else { self.editor.paragraph(self.version, paragraph).ok()?.len() };
                TextPosition { paragraph, byte }
            }
        };
        let destination = self.editor.caret_rect(self.version, target).ok()?;
        let anchor = if extend { self.selection.anchor().unwrap_or(self.caret) } else { target };
        if extend && target.paragraph != anchor.paragraph {
            if target.paragraph.section != anchor.paragraph.section
                || target.paragraph.index.abs_diff(anchor.paragraph.index) != 1
                || self.editor.caret_rect(self.version, anchor).ok()?.page_index != destination.page_index
            {
                return None;
            }
            let (start, end) = if target.paragraph.index < anchor.paragraph.index {
                (target, anchor)
            } else {
                (anchor, target)
            };
            self.editor.body_span_cut_text(self.version, start, end).ok()?;
        }
        self.set_body_selection(target, anchor, true)?;
        self.clear_wrapped_line_end();
        Some(destination)
    }

    fn delete_following_body_boundary(&mut self) {
        let Ok((version, at)) = self.body_insertion() else { return };
        let first = at.paragraph;
        let next = Paragraph { index: first.index + 1, ..first };
        let result = if self.editor.paragraph(version, next).is_ok() {
            self.editor.join_paragraphs(version, first)
        } else {
            let right = first.section + 1;
            let Ok(left_setup) = self.editor.section_page_setup(version, first.section) else { return };
            if self.editor.section_page_setup(version, right) != Ok(left_setup)
                // A026 can merge a right-hand section with a direct table after explicit review.
                || self.editor.tables(version, Paragraph { section: right, index: 1 })
                    .is_ok_and(|tables| !tables.is_empty())
                || ![first.section, right].into_iter().all(|section| {
                    self.editor.section_columns(version, section).is_ok_and(|(count, _)| count == 1)
                        && self.editor.section_master_line(version, section) == Ok(None)
                })
            {
                return;
            }
            self.editor.merge_section_boundary(version, right)
        };
        if result.is_ok() {
            self.apply_edit(result);
        }
    }

    pub(crate) fn delete_word(&mut self, direction: Direction) {
        self.cancel_pending_input();
        if self.exit_empty_block_selection() {
            return;
        }
        if let Some(focus) = self.active_cell_view() {
            if let CellViewLocation::Caret { cell, paragraph, byte } = focus.location {
                let path = focus.path.clone();
                let address = cell_address(&path, cell, paragraph as usize);
                let text = if path.owners().is_empty() {
                    self.editor.cell_paragraph(self.version, CellParagraph {
                        table: path.root(), row: cell.row, column: cell.column, paragraph: paragraph as usize,
                    })
                } else {
                    self.editor.nested_cell_text(self.version, &address)
                };
                let Ok(text) = text else { return };
                let bytes = if let Some(anchor) = focus.text_anchor {
                    let Ok(Some(range)) = text_span(byte as usize, Some(anchor as usize), text) else { return };
                    Some(range)
                } else {
                    word_range(text, byte as usize, direction)
                };
                let edit = self.editor.delete_cell_word(self.version, &address, bytes, direction == Direction::Right);
                if let Ok(Some((version, byte))) = edit {
                    self.version = version;
                    if self.set_cell_view(path, CellViewLocation::Caret { cell, paragraph, byte: byte as u32 }).is_none() {
                        self.apply_edit(Ok(EditReceipt { version, caret: self.caret }));
                    }
                }
            }
            return;
        }
        if self.delete_body_selection() || self.delete_cell_span() {
            return;
        }
        // Ctrl+BackSpace at a cell paragraph's start joins it to the one before (12-16).
        if direction == Direction::Left && self.join_cell_paragraph_backward() {
            return;
        }
        let Ok(snapshot) = self.text_snapshot() else { return };
        let Ok(selected) = text_span(snapshot.caret, snapshot.anchor, snapshot.text) else { return };
        if let Some(bytes) = selected.or_else(|| word_range(snapshot.text, snapshot.caret, direction)) {
            self.replace(bytes, "");
            return;
        }
        if direction == Direction::Right && snapshot.caret == snapshot.text.len() {
            if let Some(cell) = self.cell_focus {
                let p = cell.caret.paragraph;
                let address = NestedCellAddress { anchor: p.table.anchor, path: vec![CellPathStep {
                    control: p.table.control, row: p.row, column: p.column, paragraph: p.paragraph,
                }] };
                if let Ok(Some((version, byte))) = self.editor.delete_cell_word(self.version, &address, None, true) {
                    self.publish_cell_caret(version, CellTextPosition { byte, ..cell.caret });
                }
            } else {
                self.delete_following_body_boundary();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_picks_the_run_of_one_kind_of_character() {
        let text = "한글 word123, 끝";
        assert_eq!(word_at(text, 3), Some(0.."한글".len()), "inside 한글");
        assert_eq!(word_at(text, "한글".len()), Some(0.."한글".len()), "just after a word");
        let word = "한글 ".len();
        assert_eq!(word_at(text, word + 2), Some(word..word + 4), "Latin stops at the digits");
        assert_eq!(word_at(text, word + 5), Some(word + 4..word + 7), "digits");
        assert_eq!(word_at("  ", 1), None);
        assert_eq!(word_at("", 0), None);
        assert_eq!(word_at(text, 1), None, "not a character boundary");
    }

    #[test]
    fn a_double_click_below_the_text_adds_lines_down_to_it() {
        let mut preview = Preview::new().unwrap();
        for unit in "끝".encode_utf16() {
            preview.committed_unit(unit);
        }
        let rect = preview.active_caret_at(preview.caret.byte).unwrap();
        preview.move_horizontal(Direction::Left, false);
        assert!(!preview.add_lines_down_to(rect.y + rect.height * 9.0), "only from the end of the text");
        preview.move_horizontal(Direction::Right, false);
        assert!(!preview.add_lines_down_to(rect.y + rect.height * 0.8), "on the last line");
        assert!(preview.add_lines_down_to(rect.y + rect.height * 3.5));
        assert_eq!(preview.caret.paragraph.index, 3, "three new lines");
    }

    #[test]
    fn double_click_selects_the_word_at_the_caret() {
        let mut preview = Preview::new().unwrap();
        for unit in "첫 낱말".encode_utf16() {
            preview.committed_unit(unit);
        }
        preview.move_horizontal(Direction::Left, false);
        assert!(preview.select_word_at_caret());
        assert!(preview.insert_character('X'));
        assert_eq!(preview.paragraph_snapshot().unwrap().text, "첫 X");
    }

    #[test]
    fn legacy_word_classes_use_complete_unicode_scalars_and_unbounded_runs() {
        let text = format!("한🙂{} 12", "x".repeat(80));
        let latin = "한🙂".len();
        let digits = latin + 81;
        assert_eq!(word_range(&text, latin, Direction::Right), Some(latin..digits));
        assert_eq!(word_range(&text, digits, Direction::Left), Some(latin..digits));
        assert_eq!(word_range(&text, latin, Direction::Left), Some("한".len()..latin));
        assert_eq!(word_range(&text, "한".len() + 1, Direction::Right), None);
    }

    /// G115: Ctrl+Backspace (left) and Ctrl+Delete (right) take whole Unicode-scalar runs with
    /// no fifty-character cut, split the context where the character class changes, carry the
    /// spaces after a word with it, and do nothing at the text ends or inside a character.
    #[test]
    fn g115_word_ranges_follow_unicode_scalar_classes_past_fifty_characters() {
        let hangul = "가".repeat(80);
        let text = format!("{hangul}🙂🙂abc  123");
        let emoji = hangul.len();
        let latin = emoji + "🙂🙂".len();
        let spaces = latin + "abc".len();
        let digits = spaces + 2;
        assert_eq!(text.len(), digits + 3);
        // Eighty Hangul syllables are one word in either direction.
        assert_eq!(word_range(&text, 0, Direction::Right), Some(0..emoji));
        assert_eq!(word_range(&text, emoji, Direction::Left), Some(0..emoji));
        // The supplementary-plane characters are their own run on both sides.
        assert_eq!(word_range(&text, emoji, Direction::Right), Some(emoji..latin));
        assert_eq!(word_range(&text, latin, Direction::Left), Some(emoji..latin));
        // A Latin word takes the spaces after it, and the left word skips them back to the word.
        assert_eq!(word_range(&text, latin, Direction::Right), Some(latin..digits));
        assert_eq!(word_range(&text, digits, Direction::Left), Some(latin..digits));
        assert_eq!(word_range(&text, text.len(), Direction::Left), Some(digits..text.len()));
        // Nothing at the ends, and nothing from inside a four-byte character.
        assert_eq!(word_range(&text, text.len(), Direction::Right), None);
        assert_eq!(word_range(&text, 0, Direction::Left), None);
        assert_eq!(word_range(&text, emoji + 2, Direction::Right), None);
        assert_eq!(word_range(&text, emoji + 2, Direction::Left), None);
    }
}
