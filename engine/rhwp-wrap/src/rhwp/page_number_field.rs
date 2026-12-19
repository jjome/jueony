//! 쪽 번호 넣기 (상용구의 현재 쪽 번호, 전체 쪽수, 현재 쪽/전체 쪽수): number controls in body text.
//! Each is an `atno` control of the page or total-page kind whose eight slots hold one blank in
//! the paragraph's text; the pages are laid out with the number in its place.
use ::rhwp::model::control::{AutoNumber, AutoNumberType, Control};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::DocumentCore;

use super::{EngineDocument, body_paragraph};
use crate::{BodyParagraph, EditDocumentError, TextPosition};

/// What 쪽 번호 넣기 puts at the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNumberText {
    Current,
    Total,
    /// 현재 쪽/전체 쪽수
    CurrentOfTotal,
}

/// The slots one number takes in the paragraph's stream, and what its blank counts for alone.
const SLOTS: u32 = 8;

/// The number controls of `paragraph` with the text place of their blanks.
fn number_slots(paragraph: &Paragraph) -> Vec<(usize, usize)> {
    let positions = paragraph.control_text_positions();
    paragraph.controls.iter().enumerate()
        .filter(|(_, control)| matches!(control, Control::AutoNumber(_)))
        .filter_map(|(index, _)| Some((index, *positions.get(index)?))).collect()
}

pub(super) fn holds_numbers(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().any(|control| matches!(control, Control::AutoNumber(_)))
}

/// A body paragraph whose only extra content is number controls, notes and bookmarks: each
/// number counts as the one blank it has in the text, so the caret's places are the text's.
pub(super) fn supports_body_caret(paragraph: &Paragraph) -> bool {
    paragraph.field_ranges.is_empty() && holds_numbers(paragraph) && paragraph.controls.iter().all(|control| {
        matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::AutoNumber(_) | Control::Bookmark(_)
            | Control::Footnote(_) | Control::Endnote(_))
    })
}

/// The numbers an edit of the text scalars `start..end` takes away.
pub(super) fn numbers_in(paragraph: &Paragraph, start: usize, end: usize) -> Vec<usize> {
    number_slots(paragraph).into_iter().filter(|(_, place)| (start..end).contains(place)).map(|(index, _)| index).collect()
}

/// Moves everything in the stream from text place `from` on by `by` slots.
fn shift(paragraph: &mut Paragraph, from: usize, by: i64) {
    let Some(&edge) = paragraph.char_offsets.get(from) else { return };
    let moved = |at: u32| u32::try_from(i64::from(at) + by).unwrap_or(at);
    for offset in &mut paragraph.char_offsets[from..] {
        *offset = moved(*offset);
    }
    for run in paragraph.char_shapes.iter_mut().filter(|run| run.start_pos >= edge && run.start_pos > 0) {
        run.start_pos = moved(run.start_pos);
    }
    for line in paragraph.line_segs.iter_mut().filter(|line| line.text_start >= edge && line.text_start > 0) {
        line.text_start = moved(line.text_start);
    }
    for tag in &mut paragraph.range_tags {
        tag.start = if tag.start >= edge { moved(tag.start) } else { tag.start };
        tag.end = if tag.end >= edge { moved(tag.end) } else { tag.end };
    }
}

/// After the core edited the text of a paragraph holding numbers: takes away the numbers whose
/// blank went (`gone`, their control places before the edit), gives the number right before
/// text place `tail` its slots when text now follows it, and counts the stream again.
pub(super) fn settle(core: &mut DocumentCore, at: BodyParagraph, gone: &[usize], start: usize, tail: Option<usize>) -> bool {
    let Some(paragraph) = core.document_mut().sections.get_mut(at.section).and_then(|section| section.paragraphs.get_mut(at.paragraph)) else {
        return false;
    };
    if gone.is_empty() && !holds_numbers(paragraph) {
        return false;
    }
    let mut changed = !gone.is_empty();
    for index in gone.iter().rev() {
        if *index < paragraph.controls.len() {
            paragraph.controls.remove(*index);
            if *index < paragraph.ctrl_data_records.len() {
                paragraph.ctrl_data_records.remove(*index);
            }
            for range in &mut paragraph.field_ranges {
                range.control_idx -= usize::from(range.control_idx > *index);
            }
        }
    }
    if !gone.is_empty() {
        // The core counted each blank as one unit.
        shift(paragraph, start, -(gone.len() as i64) * i64::from(SLOTS - 1));
    }
    if let Some(tail) = tail.filter(|tail| *tail > 0 && *tail < paragraph.char_offsets.len()) {
        let width = paragraph.char_offsets[tail] - paragraph.char_offsets[tail - 1];
        // A plain blank stays as it is: only a number that lost its slots gets them back.
        let letters: Vec<char> = paragraph.text.chars().collect();
        let whole = |place: usize| letters.get(place) == Some(&' ')
            && paragraph.char_offsets.get(place + 1).is_none_or(|next| next - paragraph.char_offsets[place] >= SLOTS);
        let lost = number_slots(paragraph).iter().any(|(_, place)| !whole(*place));
        if lost && letters[tail - 1] == ' ' && width < SLOTS {
            shift(paragraph, tail, i64::from(SLOTS - width));
            changed = true;
        }
    }
    changed |= count_again(paragraph);
    changed
}

/// The paragraph's stream length: a number's blank is part of its eight slots.
fn count_again(paragraph: &mut Paragraph) -> bool {
    if !paragraph.orphan_field_ends.is_empty() {
        return false;
    }
    let numbers = paragraph.controls.iter().filter(|control| matches!(control, Control::AutoNumber(_))).count() as u32;
    let text: u32 = paragraph.text.chars().map(|ch| if ch == '\t' { SLOTS } else { ch.len_utf16() as u32 }).sum();
    let controls = paragraph.controls.iter().filter(|control| control.occupies_ctrl_char_slot()).count() as u32;
    let marks = (paragraph.title_marks.len() + paragraph.field_ranges.len()) as u32;
    let count = text.saturating_sub(numbers) + (controls + marks) * SLOTS + 1;
    let changed = paragraph.char_count != count;
    paragraph.char_count = count;
    changed
}

impl EngineDocument {
    /// 쪽 번호 넣기 at a body caret. `format` is the number shape (0: 1, 1: ①, 2: I, 3: i, 4: A,
    /// 5: a …). Returns the caret after what went in.
    pub(crate) fn insert_page_number_text(&mut self, at: TextPosition, what: PageNumberText, format: u8) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, UnsupportedContent};
        if format > 16 {
            return Err(InvalidRange);
        }
        let target = at.paragraph;
        let owner = body_paragraph(&self.core, target).ok_or(ParagraphNotFound)?;
        let mut scalar = owner.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        if owner.char_offsets.len() != owner.text.chars().count()
            || owner.field_ranges.iter().any(|range| range.start_char_idx < scalar && scalar < range.end_char_idx)
        {
            return Err(UnsupportedContent);
        }
        let parts: &[Option<AutoNumberType>] = match what {
            PageNumberText::Current => &[Some(AutoNumberType::Page)],
            PageNumberText::Total => &[Some(AutoNumberType::TotalPage)],
            PageNumberText::CurrentOfTotal => &[Some(AutoNumberType::Page), None, Some(AutoNumberType::TotalPage)],
        };
        let byte = at.byte + parts.len();
        self.atomic_edit(|core| {
            for part in parts {
                let paragraph = core.document_mut().sections.get_mut(target.section)
                    .and_then(|section| section.paragraphs.get_mut(target.paragraph)).ok_or(ParagraphNotFound)?;
                let before = number_slots(paragraph);
                // A number that ended the paragraph gets its slots once something follows it.
                let follows = before.iter().any(|(_, place)| place + 1 == scalar);
                let positions = paragraph.control_text_positions();
                let index = positions.iter().take_while(|place| **place <= scalar).count()
                    .max(before.iter().filter(|(_, place)| *place < scalar).map(|(index, _)| index + 1).max().unwrap_or(0));
                paragraph.insert_text_at(scalar, if part.is_some() { " " } else { "/" });
                if follows {
                    let width = paragraph.char_offsets[scalar] - paragraph.char_offsets[scalar - 1];
                    if width < SLOTS {
                        shift(paragraph, scalar, i64::from(SLOTS - width));
                    }
                }
                if let Some(kind) = part {
                    paragraph.align_ctrl_data_records();
                    paragraph.controls.insert(index, Control::AutoNumber(AutoNumber {
                        number_type: *kind, format, number: 1, assigned_number: 1, ..Default::default()
                    }));
                    paragraph.ctrl_data_records.insert(index, None);
                    for range in &mut paragraph.field_ranges {
                        range.control_idx += usize::from(range.control_idx >= index);
                    }
                    shift(paragraph, scalar + 1, i64::from(SLOTS - 1));
                }
                paragraph.has_para_text = true;
                count_again(paragraph);
                scalar += 1;
            }
            core.relayout_section_body_native(target.section);
            let placed = body_paragraph(core, target).ok_or(EditFailed)?;
            (number_slots(placed).iter().filter(|(_, place)| (scalar - parts.len()..scalar).contains(place)).count()
                == parts.iter().flatten().count()).then_some(()).ok_or(EditFailed)
        })?;
        Ok(TextPosition { paragraph: target, byte })
    }
}
