//! 한글 2024의 문단 단축키 가운데 문단 목록과 줄을 다루는 것:
//! 한 줄 지우기 (Ctrl+Y), 문단 번호 적용/해제 (Ctrl+Shift+Insert), 글머리표 적용/해제
//! (Ctrl+Shift+Delete), 문단 번호 새 번호로 시작 (Alt+Shift+Insert), 문단 번호의 한 수준
//! 증가·감소 (Ctrl+Num- / Ctrl+Num+).

use super::*;
use jueony_editor_native::{BasicNumbering, BasicNumberingPattern, ParagraphNumbering};

/// The list a 적용/해제 key turns on or off.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BodyList {
    /// 문단 번호 (Ctrl+Shift+Insert).
    Numbering,
    /// 글머리표 (Ctrl+Shift+Delete).
    Bullet,
}

/// What a 적용/해제 key did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ListToggled {
    /// The paragraphs took the list.
    On,
    /// The paragraphs lost it.
    Off,
}

/// The bullet Hangul gives a paragraph when the document has none yet (a filled circle).
const DEFAULT_BULLET: char = '●';

impl Preview {
    /// 한 줄 지우기 (Ctrl+Y): removes the caret's line. The caret goes to the start of the line that
    /// moves up into its place; on the last line, the line's text goes and the empty line stays, as
    /// in Hangul.
    pub(crate) fn delete_line(&mut self) {
        if !self.allows_body_line_caret_move() || self.has_body_span() || self.has_ordered_object_selection() {
            return;
        }
        self.cancel_pending_input();
        let caret = self.caret;
        if self.selection.anchor().is_some_and(|anchor| anchor != caret) {
            self.set_body_selection(caret, caret, false);
        }
        self.move_body_line_edge(false);
        let start = self.caret;
        let next = self.editor.caret_rect(self.version, start).ok()
            .and_then(|rect| self.body_line_neighbour(start, rect.x, true))
            .filter(|next| next.paragraph.section == start.paragraph.section && *next != start);
        match next {
            Some(next) => {
                // The next line's start: the caret goes there first, so its line edge is read.
                if self.set_body_selection(next, next, true).is_none() {
                    return;
                }
                self.move_body_line_edge(false);
                let end = self.caret;
                if self.set_body_selection(end, start, true).is_none() {
                    return;
                }
            }
            None => self.extend_body_line_edge(true),
        }
        if self.caret != start {
            self.delete();
        }
    }

    /// The body paragraphs a list key acts on: the caret's, or each one a block spans. A block that
    /// ends at a paragraph's start leaves that paragraph alone.
    fn list_key_paragraphs(&self) -> Result<Vec<Paragraph>, DocumentError> {
        if !self.list_key_target() {
            return Err(DocumentError::Unsupported);
        }
        let caret = self.caret;
        let Some(anchor) = self.selection.anchor() else { return Ok(vec![caret.paragraph]) };
        if anchor.paragraph.section != caret.paragraph.section {
            return Err(DocumentError::Unsupported);
        }
        let (start, mut end) = if (anchor.paragraph.index, anchor.byte) <= (caret.paragraph.index, caret.byte) {
            (anchor, caret)
        } else {
            (caret, anchor)
        };
        if end.byte == 0 && end.paragraph.index > start.paragraph.index {
            end.paragraph.index -= 1;
        }
        Ok((start.paragraph.index..=end.paragraph.index)
            .map(|index| Paragraph { index, ..start.paragraph })
            .collect())
    }

    /// Whether the caret stands in plain body text, where Hangul's list keys act.
    fn list_key_target(&self) -> bool {
        self.cell_focus.is_none() && !self.cell_view_active() && self.merged_cell.is_none()
            && !self.has_picture_focus() && !self.has_rectangle_focus() && self.equation_focus.is_none()
            && self.text_box_focus.is_none() && !self.has_read_only_body_span() && !self.block_selection_active()
            && !self.has_ordered_object_selection()
    }

    /// A bare caret in body text, with nothing selected: where Ctrl+Insert is 개요 적용/해제. With a
    /// block or an object it copies, as Hangul's Ctrl+Insert does.
    pub(crate) fn list_key_bare_caret(&self) -> bool {
        self.list_key_target() && self.selection.anchor().is_none_or(|anchor| anchor == self.caret)
    }

    /// 문단 번호 or 글머리표 적용/해제: when the caret's paragraph has that list, every paragraph of
    /// the block loses it; otherwise each takes it, in place of any other list it had. A number
    /// continues the nearest numbered paragraph above; without one, a new 1. list starts. A bullet
    /// is the one above, or the document's filled circle.
    pub(crate) fn toggle_body_list(&mut self, list: BodyList) -> Result<ListToggled, DocumentError> {
        let paragraphs = self.list_key_paragraphs()?;
        let first = paragraphs[0];
        let has = |preview: &Self, paragraph| match list {
            BodyList::Numbering => preview.editor.paragraph_numbering(preview.version, paragraph).ok().flatten().is_some(),
            BodyList::Bullet => preview.editor.paragraph_bullet(preview.version, paragraph).ok().flatten().is_some(),
        };
        self.cancel_pending_input();
        let start = self.version;
        let mut version = start;
        let result = if has(self, first) {
            paragraphs.iter().try_for_each(|&paragraph| {
                version = match list {
                    BodyList::Numbering => self.editor.set_paragraph_numbering(version, paragraph, None)?,
                    BodyList::Bullet => self.editor.set_paragraph_bullet(version, paragraph, None)?,
                };
                Ok(())
            }).map(|()| ListToggled::Off)
        } else {
            self.apply_body_list(&mut version, list, &paragraphs, false).map(|()| ListToggled::On)
        };
        if version != start {
            self.refresh_formatted_body(version);
        }
        result
    }

    /// 문단 번호 새 번호로 시작 (Alt+Shift+Insert): the caret's paragraph starts a new list at 1,
    /// whose following paragraphs of the same list continue from it. Hangul copies the paragraph's
    /// numbering into a new definition; a paragraph without a number takes a new 1. list.
    pub(crate) fn restart_body_numbering(&mut self) -> Result<(), DocumentError> {
        let paragraph = *self.list_key_paragraphs()?.first().ok_or(DocumentError::Unsupported)?;
        self.cancel_pending_input();
        let start = self.version;
        let mut version = start;
        let result = self.apply_body_list(&mut version, BodyList::Numbering, &[paragraph], true);
        if version != start {
            self.refresh_formatted_body(version);
        }
        result
    }

    /// 한 수준 증가·감소 on a numbered paragraph: `step` -1 goes up a level (Ctrl+Num-), 1 down
    /// (Ctrl+Num+). `Ok(None)` when the paragraph has no number; `InvalidRange` past the first or
    /// seventh level.
    pub(crate) fn step_body_numbering_level(&mut self, step: i8) -> Result<Option<u8>, DocumentError> {
        let paragraph = *self.list_key_paragraphs()?.first().ok_or(DocumentError::Unsupported)?;
        let Some(current) = self.editor.paragraph_numbering(self.version, paragraph).ok().flatten() else {
            return Ok(None);
        };
        let level = u8::try_from(i16::from(current.level) + i16::from(step))
            .ok().filter(|level| *level <= 6).ok_or(DocumentError::InvalidRange)?;
        self.cancel_pending_input();
        let updated = self.editor.set_paragraph_numbering(self.version, paragraph, Some(ParagraphNumbering { level, ..current }))?;
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(Some(level))
    }

    /// Takes a number or bullet off `paragraph`, for a key that gives it 개요 or another list.
    pub(crate) fn clear_paragraph_list(&mut self, paragraph: Paragraph) -> Result<(), DocumentError> {
        let mut version = self.version;
        self.clear_list_at(&mut version, paragraph, None)?;
        if version != self.version {
            self.refresh_formatted_body(version);
        }
        Ok(())
    }

    /// Removes every list from `paragraph` but `keep`: Hangul's list keys replace one list kind by
    /// another, and the engine sets one only on a paragraph without the others.
    fn clear_list_at(
        &mut self, version: &mut DocumentVersion, paragraph: Paragraph, keep: Option<BodyList>,
    ) -> Result<(), DocumentError> {
        if keep != Some(BodyList::Numbering) && self.editor.paragraph_numbering(*version, paragraph).ok().flatten().is_some() {
            *version = self.editor.set_paragraph_numbering(*version, paragraph, None)?;
        }
        if keep != Some(BodyList::Bullet) && self.editor.paragraph_bullet(*version, paragraph).ok().flatten().is_some() {
            *version = self.editor.set_paragraph_bullet(*version, paragraph, None)?;
        }
        if self.editor.paragraph_outline(*version, paragraph).is_ok_and(|outline| outline.level.is_some()) {
            *version = self.editor.set_paragraph_outline(*version, paragraph, None)?;
        }
        Ok(())
    }

    /// Gives each of `paragraphs` the list. `restart` makes a new numbering for the first one
    /// whatever lies above it.
    fn apply_body_list(
        &mut self, version: &mut DocumentVersion, list: BodyList, paragraphs: &[Paragraph], restart: bool,
    ) -> Result<(), DocumentError> {
        let Some(&first) = paragraphs.first() else { return Ok(()) };
        match list {
            BodyList::Numbering => {
                let own = self.editor.paragraph_numbering(*version, first).ok().flatten();
                let above = if restart { None } else { self.numbering_above(*version, first) };
                for &paragraph in paragraphs {
                    self.clear_list_at(version, paragraph, None)?;
                }
                let numbering = match above {
                    Some(numbering) => numbering,
                    None => {
                        // A restarted number copies the paragraph's own numbering, as Hangul does.
                        let copied = own.and_then(|own| {
                            self.editor.clone_basic_numbering(*version, first, own.definition_id, own.level).ok()
                                .map(|(updated, id)| (updated, ParagraphNumbering { definition_id: id, level: own.level }))
                        });
                        let (updated, numbering) = match copied {
                            Some(copied) => copied,
                            None => {
                                let level = own.map_or(0, |own| own.level);
                                let plan = BasicNumbering { pattern: BasicNumberingPattern::Decimal, level, start: 1 };
                                let (updated, id) = self.editor.create_basic_numbering(*version, first, plan)?;
                                (updated, ParagraphNumbering { definition_id: id, level })
                            }
                        };
                        *version = updated;
                        numbering
                    }
                };
                for &paragraph in paragraphs {
                    if self.editor.paragraph_numbering(*version, paragraph).ok().flatten() != Some(numbering) {
                        *version = self.editor.set_paragraph_numbering(*version, paragraph, Some(numbering))?;
                    }
                }
            }
            BodyList::Bullet => {
                let above = self.bullet_above(*version, first);
                for &paragraph in paragraphs {
                    self.clear_list_at(version, paragraph, Some(BodyList::Bullet))?;
                }
                let declared = self.editor.paragraph_bullet_declarations(*version).unwrap_or_default();
                let id = match above.or_else(|| declared.iter().find(|(_, mark)| *mark == DEFAULT_BULLET).map(|(id, _)| *id)) {
                    Some(id) => id,
                    None => {
                        let new = self.editor.new_basic_bullet_characters(*version, first).unwrap_or_default();
                        match new.iter().copied().find(|mark| *mark == DEFAULT_BULLET).or_else(|| new.first().copied()) {
                            Some(mark) => {
                                let (updated, id) = self.editor.create_basic_bullet(*version, first, mark)?;
                                *version = updated;
                                id
                            }
                            None => declared.first().map(|(id, _)| *id).ok_or(DocumentError::Unsupported)?,
                        }
                    }
                };
                for &paragraph in paragraphs {
                    if self.editor.paragraph_bullet(*version, paragraph).ok().flatten() != Some(id) {
                        *version = self.editor.set_paragraph_bullet(*version, paragraph, Some(id))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The numbering of the nearest numbered paragraph above `paragraph` in its section.
    fn numbering_above(&self, version: DocumentVersion, paragraph: Paragraph) -> Option<ParagraphNumbering> {
        (0..paragraph.index).rev().find_map(|index| {
            self.editor.paragraph_numbering(version, Paragraph { index, ..paragraph }).ok().flatten()
        })
    }

    /// The bullet of the nearest bulleted paragraph above `paragraph` in its section.
    fn bullet_above(&self, version: DocumentVersion, paragraph: Paragraph) -> Option<u16> {
        (0..paragraph.index).rev().find_map(|index| {
            self.editor.paragraph_bullet(version, Paragraph { index, ..paragraph }).ok().flatten()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs(texts: &[&str]) -> Preview {
        let mut preview = Preview::new().unwrap();
        for (index, text) in texts.iter().enumerate() {
            if index > 0 {
                assert!(preview.committed_unit(13));
            }
            for character in text.chars() {
                assert!(preview.insert_character(character));
            }
        }
        preview
    }

    fn at(index: usize, byte: usize) -> TextPosition {
        TextPosition { paragraph: Paragraph { section: 0, index }, byte }
    }

    fn text(preview: &Preview, index: usize) -> Result<String, DocumentError> {
        preview.editor.paragraph(preview.version, Paragraph { section: 0, index }).map(str::to_owned)
    }

    fn numbering(preview: &Preview, index: usize) -> Option<ParagraphNumbering> {
        preview.editor.paragraph_numbering(preview.version, Paragraph { section: 0, index }).ok().flatten()
    }

    fn bullet(preview: &Preview, index: usize) -> Option<u16> {
        preview.editor.paragraph_bullet(preview.version, Paragraph { section: 0, index }).ok().flatten()
    }

    #[test]
    fn ctrl_y_deletes_the_caret_line_as_hangul_does() {
        // Hangul 2024 (DeleteLine): the middle line goes with its paragraph end and the caret
        // starts the line below; on the last line only the text goes.
        let mut preview = paragraphs(&["가나다 라마", "두 번째 문단", "세 번째 문단"]);
        assert!(preview.go_to_body_position(at(1, "두 번".len())).is_ok());
        preview.delete_line();
        assert_eq!(text(&preview, 0).as_deref(), Ok("가나다 라마"));
        assert_eq!(text(&preview, 1).as_deref(), Ok("세 번째 문단"));
        assert!(text(&preview, 2).is_err(), "the paragraph went with its line");
        assert_eq!(preview.caret, at(1, 0));
        preview.delete_line();
        assert_eq!(text(&preview, 1).as_deref(), Ok(""), "the last line keeps its empty paragraph");
        assert_eq!(text(&preview, 0).as_deref(), Ok("가나다 라마"));
        let version = preview.version;
        preview.restore_history(false);
        assert_ne!(preview.version, version, "one undo brings the line back");
        assert_eq!(text(&preview, 1).as_deref(), Ok("세 번째 문단"));
    }

    #[test]
    fn ctrl_shift_insert_toggles_one_numbering_shared_by_the_paragraphs() {
        let mut preview = paragraphs(&["가나다", "라마바", "사아자"]);
        assert!(preview.go_to_body_position(at(0, 0)).is_ok());
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        let first = numbering(&preview, 0).expect("a 1. list starts");
        assert_eq!(first.level, 0);
        // As in Hangul, the next paragraphs continue that list rather than start their own.
        assert!(preview.go_to_body_position(at(1, 0)).is_ok());
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        assert!(preview.go_to_body_position(at(2, "사".len())).is_ok());
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        assert_eq!(numbering(&preview, 1), Some(first));
        assert_eq!(numbering(&preview, 2), Some(first));
        // Pressed again it takes the number off that paragraph only.
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::Off));
        assert_eq!(numbering(&preview, 2), None);
        assert_eq!(numbering(&preview, 1), Some(first));
        assert_eq!(text(&preview, 2).as_deref(), Ok("사아자"), "the text stays");
    }

    #[test]
    fn a_block_numbers_or_bullets_each_paragraph_it_spans() {
        let mut preview = paragraphs(&["가나다", "라마바", "사아자"]);
        assert!(preview.select_all_body());
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        let list = numbering(&preview, 0);
        assert!(list.is_some());
        assert!((0..3).all(|index| numbering(&preview, index) == list));
        // 글머리표 replaces the numbers, as Hangul's Ctrl+Shift+Delete does.
        assert!(preview.select_all_body());
        assert_eq!(preview.toggle_body_list(BodyList::Bullet), Ok(ListToggled::On));
        let mark = bullet(&preview, 0);
        assert!(mark.is_some());
        assert!((0..3).all(|index| bullet(&preview, index) == mark && numbering(&preview, index).is_none()));
        let declared = preview.editor.paragraph_bullet_declarations(preview.version).unwrap();
        assert_eq!(declared.iter().find(|(id, _)| Some(*id) == mark).map(|(_, mark)| *mark), Some(DEFAULT_BULLET));
        assert!(preview.select_all_body());
        assert_eq!(preview.toggle_body_list(BodyList::Bullet), Ok(ListToggled::Off));
        assert!((0..3).all(|index| bullet(&preview, index).is_none()));
    }

    #[test]
    fn alt_shift_insert_starts_a_new_number_list_at_the_paragraph() {
        let mut preview = paragraphs(&["가나다", "라마바", "사아자"]);
        assert!(preview.select_all_body());
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        let list = numbering(&preview, 0).unwrap();
        assert!(preview.go_to_body_position(at(2, 0)).is_ok());
        assert_eq!(preview.restart_body_numbering(), Ok(()));
        let restarted = numbering(&preview, 2).expect("still numbered");
        assert_ne!(restarted.definition_id, list.definition_id, "a new list, as Hangul's copied numbering");
        assert_eq!(restarted.level, list.level);
        assert_eq!(numbering(&preview, 1), Some(list), "the paragraphs above keep their list");
        // A paragraph without a number starts a new 1. list too.
        let mut plain = paragraphs(&["가나다"]);
        assert_eq!(plain.restart_body_numbering(), Ok(()));
        assert_eq!(numbering(&plain, 0).map(|numbering| numbering.level), Some(0));
    }

    #[test]
    fn ctrl_num_plus_and_minus_step_a_numbered_paragraphs_level() {
        let mut preview = paragraphs(&["가나다"]);
        assert_eq!(preview.step_body_numbering_level(1), Ok(None), "no number, nothing to step");
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        // Ctrl+Num+ is 한 수준 감소: the number goes one level down (1. → 가.).
        assert_eq!(preview.step_body_numbering_level(1), Ok(Some(1)));
        assert_eq!(numbering(&preview, 0).map(|numbering| numbering.level), Some(1));
        assert_eq!(preview.step_body_numbering_level(-1), Ok(Some(0)));
        assert_eq!(preview.step_body_numbering_level(-1), Err(DocumentError::InvalidRange), "already at the first level");
        for _ in 0..6 {
            assert!(preview.step_body_numbering_level(1).is_ok());
        }
        assert_eq!(preview.step_body_numbering_level(1), Err(DocumentError::InvalidRange), "the seventh level is the last");
    }

    #[test]
    fn ctrl_insert_is_outline_only_on_a_bare_body_caret() {
        let mut preview = paragraphs(&["가나다 라마"]);
        assert!(preview.list_key_bare_caret());
        assert!(preview.select_all_body());
        assert!(!preview.list_key_bare_caret(), "with a block Ctrl+Insert copies");
    }
}
