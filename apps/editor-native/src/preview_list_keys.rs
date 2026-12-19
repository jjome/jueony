//! 한글 2024의 문단 단축키 가운데 문단 목록과 줄을 다루는 것:
//! 한 줄 지우기 (Ctrl+Y), 문단 번호 적용/해제 (Ctrl+Shift+Insert), 글머리표 적용/해제
//! (Ctrl+Shift+Delete), 문단 번호 새 번호로 시작 (Alt+Shift+Insert), 문단 번호의 한 수준
//! 증가·감소 (Ctrl+Num- / Ctrl+Num+).

use super::*;
use jueony_editor_native::{BulletChoice, NumberingChoice, ParagraphListChange, ParagraphListEdit, ParagraphNumbering};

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

/// The bullet Hangul 2024 gives a paragraph when the document has none yet: Wingdings U+F06C, a
/// filled circle (measured 12-13 from the HWP and HWPX Hangul saved after 글머리표 적용).
const DEFAULT_BULLET: char = '\u{F06C}';

/// Hangul 2024's numbering has ten levels (0-based 9 is the tenth).
const LAST_NUMBERING_LEVEL: u8 = 9;

/// What 개요 적용/해제 (Ctrl+Insert, `step` 0) and 한 수준 증가·감소 (Ctrl+Num -, `step` -1, up a
/// level; Ctrl+Num +, `step` 1, down) do to a paragraph whose 개요 is `outline`: `Ok(None)` takes 개요
/// off, `Ok(Some(level))` gives that level, `Err` says why nothing changes. Hangul 2024 steps through
/// every level the section's 개요 stores: ten with its own default 개요 (levels 9 and 10 draw no
/// number, measured 12-13 with Ctrl+Num + nine times), seven with an older definition.
pub(crate) fn stepped_outline_level(outline: jueony_editor_native::ParagraphOutline, step: i8) -> Result<Option<u8>, &'static str> {
    match (step, outline.level) {
        (0, Some(_)) => Ok(None),
        (0, None) => (0..10).find(|&level| outline.supports_level(level)).map(Some)
            .ok_or("이 구역의 개요 정의에는 쓸 수 있는 수준이 없습니다."),
        (_, None) => Err("개요나 문단 번호가 있는 문단이 아닙니다. 개요 적용/해제를 먼저 고르세요."),
        (step, Some(level)) => match u8::try_from(i16::from(level) + i16::from(step)) {
            Ok(next) if outline.supports_level(next) => Ok(Some(next)),
            _ => Err("더 바꿀 개요 수준이 없습니다."),
        },
    }
}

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

    /// Whether a list command acts outside the body: in a cell, an F5 block or a text box.
    fn list_in_story(&self) -> bool {
        self.story_format_target().is_some_and(|target| {
            !matches!(target, jueony_editor_native::text_format::FormatTarget::Body { .. })
        })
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
    /// the block that has it loses it; otherwise each takes it, in place of any other list it had. A
    /// number continues the nearest numbered paragraph above; without one, Hangul's new list (1. 가.
    /// 1) …) starts. A bullet is the one above, or the document's filled circle. The whole block is
    /// one edit, undone in one step as in Hangul.
    pub(crate) fn toggle_body_list(&mut self, list: BodyList) -> Result<ListToggled, DocumentError> {
        if self.list_in_story() {
            return self.toggle_story_list(list);
        }
        let paragraphs = self.list_key_paragraphs()?;
        let first = paragraphs[0];
        let has = match list {
            BodyList::Numbering => self.editor.paragraph_numbering(self.version, first).ok().flatten().is_some(),
            BodyList::Bullet => self.editor.paragraph_bullet(self.version, first).ok().flatten().is_some(),
        };
        let (change, toggled) = if has {
            let numbering = list == BodyList::Numbering;
            (ParagraphListChange::Remove { numbering, bullet: !numbering, outline: false }, ListToggled::Off)
        } else {
            (self.body_list_change(list, first, false)?, ListToggled::On)
        };
        self.cancel_pending_input();
        self.apply_list_edit(ParagraphListEdit { paragraphs, list: change, style: None }).map(|()| toggled)
    }

    /// 문단 번호 새 번호로 시작 (Alt+Shift+Insert): the caret's paragraph starts a new list at 1,
    /// whose following paragraphs of the same list continue from it. Hangul copies the paragraph's
    /// numbering into a new definition; a paragraph without a number takes a new 1. list.
    pub(crate) fn restart_body_numbering(&mut self) -> Result<(), DocumentError> {
        if self.list_in_story() {
            return self.restart_story_numbering();
        }
        let paragraph = *self.list_key_paragraphs()?.first().ok_or(DocumentError::Unsupported)?;
        let change = self.body_list_change(BodyList::Numbering, paragraph, true)?;
        self.cancel_pending_input();
        self.apply_list_edit(ParagraphListEdit { paragraphs: vec![paragraph], list: change, style: None })
    }

    /// 한 수준 증가·감소 on a numbered paragraph: `step` -1 goes up a level (Ctrl+Num-), 1 down
    /// (Ctrl+Num+). `Ok(None)` when the paragraph has no number; `InvalidRange` past the first or
    /// last level: the tenth with Hangul 2024's ten-level numbering, the seventh with a definition
    /// that stores seven (HWP before 5.1), which the engine refuses.
    pub(crate) fn step_body_numbering_level(&mut self, step: i8) -> Result<Option<u8>, DocumentError> {
        if self.list_in_story() {
            return self.step_story_level(step);
        }
        let paragraph = *self.list_key_paragraphs()?.first().ok_or(DocumentError::Unsupported)?;
        let Some(current) = self.editor.paragraph_numbering(self.version, paragraph).ok().flatten() else {
            return Ok(None);
        };
        let level = u8::try_from(i16::from(current.level) + i16::from(step))
            .ok().filter(|level| *level <= LAST_NUMBERING_LEVEL).ok_or(DocumentError::InvalidRange)?;
        self.cancel_pending_input();
        let updated = self.editor.set_paragraph_numbering(self.version, paragraph, Some(ParagraphNumbering { level, ..current }))?;
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(Some(level))
    }

    /// 개요 적용/해제 and 개요 수준 (Ctrl+Insert, Ctrl+Num ±) as one edit: `level` None takes 개요
    /// off; a level replaces a number or bullet the paragraph had. With 개요 번호 삽입 문단에 개요
    /// 스타일 자동 적용 (`styled`, on in Hangul by default) the paragraph also takes the "개요 N" style
    /// of its level, or 바탕글 again when 개요 comes off a paragraph in an 개요 style.
    pub(crate) fn set_body_outline(&mut self, paragraph: Paragraph, level: Option<u8>, styled: bool) -> Result<(), DocumentError> {
        let style = if styled { self.outline_style(paragraph, level)? } else { None };
        let list = match level {
            Some(level) => ParagraphListChange::Outline(level),
            None => ParagraphListChange::Remove { numbering: false, bullet: false, outline: true },
        };
        self.cancel_pending_input();
        self.apply_list_edit(ParagraphListEdit { paragraphs: vec![paragraph], list, style })
    }

    fn apply_list_edit(&mut self, edit: ParagraphListEdit) -> Result<(), DocumentError> {
        let updated = self.editor.apply_paragraph_lists(self.version, &edit)?;
        if updated != self.version {
            self.refresh_formatted_body(updated);
        }
        Ok(())
    }

    /// The list `paragraph` (the first of a block) takes. `restart` makes a new numbering whatever
    /// lies above it, copying the paragraph's own as Hangul does.
    fn body_list_change(&self, list: BodyList, paragraph: Paragraph, restart: bool) -> Result<ParagraphListChange, DocumentError> {
        let version = self.version;
        Ok(match list {
            BodyList::Numbering => {
                let own = self.editor.paragraph_numbering(version, paragraph).ok().flatten();
                let above = if restart { None } else { self.numbering_above(version, paragraph) };
                ParagraphListChange::Numbering(match (above, own) {
                    (Some(numbering), _) => NumberingChoice::Existing(numbering),
                    (None, Some(own)) => NumberingChoice::Restart { source: own.definition_id, level: own.level },
                    (None, None) => NumberingChoice::New { level: 0 },
                })
            }
            BodyList::Bullet => {
                let declared = self.editor.paragraph_bullet_declarations(version).unwrap_or_default();
                let stored = self.bullet_above(version, paragraph)
                    .or_else(|| declared.iter().find(|(_, mark)| *mark == DEFAULT_BULLET).map(|(id, _)| *id));
                // Without a filled circle yet, the edit declares one; the paragraphs lose their
                // other lists first, as a new bullet needs.
                ParagraphListChange::Bullet(stored.map_or(BulletChoice::New(DEFAULT_BULLET), BulletChoice::Existing))
            }
        })
    }

    /// The style 개요 스타일 자동 적용 gives `paragraph` for 개요 `level`, if it changes.
    fn outline_style(&self, paragraph: Paragraph, level: Option<u8>) -> Result<Option<u8>, DocumentError> {
        let styles = self.editor.paragraph_style_declarations(self.version)?;
        let current = self.editor.paragraph_style(self.version, paragraph)?;
        let wanted = match level {
            Some(level) => {
                let name = format!("개요 {}", level + 1);
                styles.iter().find(|(_, style)| *style == name).map(|(id, _)| *id)
            }
            None => styles.iter().any(|(id, name)| *id == current && name.starts_with("개요 ")).then_some(0),
        };
        Ok(wanted.filter(|&style| style != current))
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
        // Hangul 2024 goes on past the seventh level to the tenth (HWPX `hp:switch`, level="9").
        for level in 1..=9 {
            assert_eq!(preview.step_body_numbering_level(1), Ok(Some(level)));
        }
        assert_eq!(numbering(&preview, 0).map(|numbering| numbering.level), Some(9));
        assert_eq!(preview.step_body_numbering_level(1), Err(DocumentError::InvalidRange), "the tenth level is the last");
        assert_eq!(preview.step_body_numbering_level(-1), Ok(Some(8)), "and back up from it");
    }

    #[test]
    fn a_seven_level_numbering_stops_at_its_seventh_level() {
        // A definition without levels 8 to 10 (HWP before 5.1, the basic numbering) keeps seven.
        let mut preview = paragraphs(&["가나다"]);
        let paragraph = preview.caret.paragraph;
        let basic = jueony_editor_native::BasicNumbering {
            pattern: jueony_editor_native::BasicNumberingPattern::Decimal, level: 0, start: 1,
        };
        assert_eq!(preview.create_basic_numbering(paragraph, basic), Ok(()));
        for level in 1..=6 {
            assert_eq!(preview.step_body_numbering_level(1), Ok(Some(level)));
        }
        assert_eq!(preview.step_body_numbering_level(1), Err(DocumentError::InvalidRange), "the seventh level is its last");
        assert_eq!(numbering(&preview, 0).map(|numbering| numbering.level), Some(6));
    }

    #[test]
    fn a_new_number_list_is_hangul_2024s_default() {
        // Hangul 2024 (PutParaNumber on a new document): 1. 가. 1) 가) (1) (가) ① ㉮, ten levels.
        let mut preview = paragraphs(&["가나다"]);
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        let list = numbering(&preview, 0).expect("numbered");
        let previews = preview.editor.paragraph_numbering_previews(preview.version).unwrap();
        assert_eq!(previews.iter().find(|(id, _)| *id == list.definition_id).map(|(_, text)| text.as_str()), Some("1. 가. 1)"));
        // Alt+Shift+Insert copies that list into a new one, as Hangul's 새 번호로 시작 does.
        assert_eq!(preview.restart_body_numbering(), Ok(()));
        let restarted = numbering(&preview, 0).unwrap();
        assert_ne!(restarted.definition_id, list.definition_id);
        let previews = preview.editor.paragraph_numbering_previews(preview.version).unwrap();
        assert_eq!(previews.iter().find(|(id, _)| *id == restarted.definition_id).map(|(_, text)| text.as_str()), Some("1. 가. 1)"));
    }

    #[test]
    fn a_block_takes_or_loses_its_list_in_one_undo_step() {
        let mut preview = paragraphs(&["가나다", "라마바", "사아자"]);
        let before = preview.version;
        assert!(preview.select_all_body());
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        assert_eq!(preview.version.revision, before.revision + 1, "one edit for the block");
        assert!((0..3).all(|index| numbering(&preview, index).is_some()));
        preview.restore_history(false);
        assert!((0..3).all(|index| numbering(&preview, index).is_none()), "one undo takes all three back");
        preview.restore_history(true);
        assert!((0..3).all(|index| numbering(&preview, index).is_some()));
        // Bullets replace the numbers in one step too, and come off in one.
        assert!(preview.select_all_body());
        let numbered = preview.version;
        assert_eq!(preview.toggle_body_list(BodyList::Bullet), Ok(ListToggled::On));
        assert_eq!(preview.version.revision, numbered.revision + 1);
        assert!(preview.select_all_body());
        assert_eq!(preview.toggle_body_list(BodyList::Bullet), Ok(ListToggled::Off));
        assert_eq!(preview.version.revision, numbered.revision + 2);
        assert!((0..3).all(|index| bullet(&preview, index).is_none() && numbering(&preview, index).is_none()));
        preview.restore_history(false);
        assert!((0..3).all(|index| bullet(&preview, index).is_some()));
    }

    #[test]
    fn ctrl_insert_applies_the_outline_style_in_the_same_step() {
        // 개요 번호 삽입 문단에 개요 스타일 자동 적용 is on in Hangul 2024's factory settings.
        assert!(crate::phrases::PREFERENCES.contains(&(crate::phrases::OUTLINE_STYLE, true)));
        let mut preview = paragraphs(&["가나다"]);
        let paragraph = preview.caret.paragraph;
        let styles = preview.editor.paragraph_style_declarations(preview.version).unwrap();
        let style_of = |name: &str| styles.iter().find(|(_, style)| style == name).map(|(id, _)| *id).unwrap();
        assert_eq!(preview.toggle_body_list(BodyList::Numbering), Ok(ListToggled::On));
        let before = preview.version;
        assert_eq!(preview.set_body_outline(paragraph, Some(0), true), Ok(()));
        assert_eq!(preview.version.revision, before.revision + 1, "style, 개요 and the number's removal are one edit");
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(style_of("개요 1")));
        assert_eq!(preview.editor.paragraph_outline(preview.version, paragraph).unwrap().level, Some(0));
        assert_eq!(numbering(&preview, 0), None, "개요 replaced the number");
        assert_eq!(preview.set_body_outline(paragraph, Some(1), true), Ok(()));
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(style_of("개요 2")));
        assert_eq!(preview.set_body_outline(paragraph, None, true), Ok(()));
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(0), "back to 바탕글");
        assert_eq!(preview.editor.paragraph_outline(preview.version, paragraph).unwrap().level, None);
        preview.restore_history(false);
        preview.restore_history(false);
        preview.restore_history(false);
        assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(0));
        assert!(numbering(&preview, 0).is_some(), "three undos return to the numbered paragraph");
        // With the option off only 개요 changes.
        let mut plain = paragraphs(&["가나다"]);
        assert_eq!(plain.set_body_outline(plain.caret.paragraph, Some(0), false), Ok(()));
        assert_eq!(plain.editor.paragraph_style(plain.version, plain.caret.paragraph), Ok(0));
        assert_eq!(plain.editor.paragraph_outline(plain.version, plain.caret.paragraph).unwrap().level, Some(0));
        assert_eq!(text(&plain, 0).as_deref(), Ok("가나다"));
    }

    #[test]
    fn ctrl_num_steps_an_outline_to_the_tenth_level_as_hangul_does() {
        // Hangul 2024: 개요 적용 then Ctrl+Num + nine times reaches 개요 10 (style "개요 10") and
        // stops there; levels 9 and 10 of its default 개요 draw no number.
        let mut preview = paragraphs(&["가나다"]);
        let paragraph = preview.caret.paragraph;
        let styles = preview.editor.paragraph_style_declarations(preview.version).unwrap();
        let style_of = |name: &str| styles.iter().find(|(_, style)| style == name).map(|(id, _)| *id).unwrap();
        let outline = |preview: &Preview| preview.editor.paragraph_outline(preview.version, paragraph).unwrap();
        assert_eq!(stepped_outline_level(outline(&preview), 1), Err("개요나 문단 번호가 있는 문단이 아닙니다. 개요 적용/해제를 먼저 고르세요."));
        let first = stepped_outline_level(outline(&preview), 0).unwrap();
        assert_eq!(first, Some(0));
        assert_eq!(preview.set_body_outline(paragraph, first, true), Ok(()));
        for expected in 1..=9 {
            let level = stepped_outline_level(outline(&preview), 1).unwrap();
            assert_eq!(level, Some(expected));
            assert_eq!(preview.set_body_outline(paragraph, level, true), Ok(()));
            assert_eq!(preview.editor.paragraph_style(preview.version, paragraph), Ok(style_of(&format!("개요 {}", expected + 1))));
        }
        assert_eq!(outline(&preview).level, Some(9));
        assert_eq!(stepped_outline_level(outline(&preview), 1), Err("더 바꿀 개요 수준이 없습니다."), "the tenth level is the last");
        assert_eq!(stepped_outline_level(outline(&preview), -1), Ok(Some(8)), "and back up from it");
        assert_eq!(stepped_outline_level(outline(&preview), 0), Ok(None), "Ctrl+Insert takes it off");
        // The 문단 개요 수준 prompt and 문단 모양 offer the ten levels too.
        assert!((0..10).all(|level| outline(&preview).supports_level(level)) && !outline(&preview).supports_level(10));
    }

    #[test]
    fn ctrl_insert_is_outline_only_on_a_bare_body_caret() {
        let mut preview = paragraphs(&["가나다 라마"]);
        assert!(preview.list_key_bare_caret());
        assert!(preview.select_all_body());
        assert!(!preview.list_key_bare_caret(), "with a block Ctrl+Insert copies");
    }
}
