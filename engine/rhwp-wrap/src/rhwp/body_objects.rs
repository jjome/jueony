//! Typing, Enter, Backspace and the caret in a body paragraph that holds objects of any kind
//! (그림, 도형, 표, 각주, 미주, 책갈피 …) beside its text.
//!
//! A text position counts letters only, so one place stands for both sides of an object. As in
//! Hangul after an object is put in, the caret there is after it; before all the text of a
//! paragraph it is before it.
use ::rhwp::model::{control::Control, paragraph::{ColumnBreakType, Paragraph}};

use super::{body_paragraph, has_unmapped_beside_field_ends, AppliedEdit, DocumentCore, EditDocumentError, EngineDocument, TextPosition, TextRange};
use crate::BodyParagraph;

/// Whether the caret at text scalar `scalar` is after the objects that stand there.
fn after_objects(paragraph: &Paragraph, scalar: usize) -> bool {
    scalar > 0 || paragraph.text.is_empty()
}

fn takes_room(control: &Control) -> bool {
    matches!(control, Control::Shape(_) | Control::Table(_) | Control::Picture(_) | Control::Equation(_) | Control::Footnote(_)
        | Control::Endnote(_) | Control::AutoNumber(_))
}

/// The objects up to the caret at `scalar`, of those `counted` says.
fn objects_before(paragraph: &Paragraph, scalar: usize, counted: impl Fn(&Control) -> bool) -> usize {
    let after = after_objects(paragraph, scalar);
    paragraph.controls.iter().zip(paragraph.control_text_positions())
        .filter(|(control, position)| counted(control) && (*position < scalar || (*position == scalar && after)))
        .count()
}

/// The core's caret place for text scalar `scalar`.
pub(super) fn caret_offset(paragraph: &Paragraph, scalar: usize) -> usize {
    scalar + objects_before(paragraph, scalar, Control::is_logical_inline) + super::char_overlap::overlaps_through(paragraph, scalar)
}

/// The core's splitting place for text scalar `scalar`.
pub(super) fn split_offset(paragraph: &Paragraph, scalar: usize) -> usize {
    scalar + objects_before(paragraph, scalar, |control| takes_room(control) || matches!(control, Control::CharOverlap(_)))
}

/// A paragraph the edits here may change: what it holds beside its text is all controls, and its
/// text is letters.
pub(super) fn with_objects(core: &DocumentCore, at: BodyParagraph) -> Result<&Paragraph, EditDocumentError> {
    let paragraph = body_paragraph(core, at).ok_or(EditDocumentError::ParagraphNotFound)?;
    let letters = !paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n');
    (letters && !has_unmapped_beside_field_ends(paragraph)).then_some(paragraph).ok_or(EditDocumentError::UnsupportedContent)
}

/// What an object goes in to: such a paragraph of a section whose stored stream the model can say
/// again. Typing is taken in any section; a new object is not worth losing what is unknown there.
fn rewritable(core: &DocumentCore, at: BodyParagraph) -> Result<&Paragraph, EditDocumentError> {
    use super::preservation::{copy_section_model, raw_section_can_rebuild};
    let paragraph = with_objects(core, at)?;
    let section = &core.document().sections[at.section];
    raw_section_can_rebuild(section, &copy_section_model(section)).then_some(paragraph).ok_or(EditDocumentError::UnsupportedContent)
}

/// The kinds of the controls and how many fields there are: what an edit of the text keeps.
pub(super) fn kept(paragraph: &Paragraph) -> (Vec<std::mem::Discriminant<Control>>, usize) {
    (paragraph.controls.iter().map(std::mem::discriminant).collect(), paragraph.field_ranges.len())
}

impl EngineDocument {
    pub(super) fn replace_beside_objects(
        &mut self, range: TextRange, replacement: &str, snapshot: Option<u32>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let target = range.paragraph;
        let paragraph = with_objects(&self.core, target)?;
        let before = paragraph.text.get(..range.bytes.start).ok_or(InvalidRange)?;
        let selected = paragraph.text.get(range.bytes.clone()).ok_or(InvalidRange)?;
        if replacement.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n') {
            return Err(UnsupportedContent);
        }
        let (start, count) = (before.chars().count(), selected.chars().count());
        let end = start + count;
        // What stands inside the range would lose its place; where a field ends decides on which
        // side of it new text is.
        let inside = paragraph.controls.iter().zip(paragraph.control_text_positions())
            .any(|(control, place)| !matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)) && start < place && place < end);
        let on_field = paragraph.field_ranges.iter().any(|field| if replacement.is_empty() {
            start < field.end_char_idx && end > field.start_char_idx
        } else if count > 1 {
            // New text goes in among the old, so only a field that ends or starts inside matters.
            [field.start_char_idx, field.end_char_idx].iter().any(|edge| start < *edge && *edge < end)
        } else if count == 0 && matches!(paragraph.controls.get(field.control_idx), Some(Control::Field(owner))
            if owner.field_type == ::rhwp::model::control::FieldType::ClickHere)
        {
            // At either end of one with text, the core puts new text outside.
            field.start_char_idx == field.end_char_idx && field.start_char_idx == start
                || field.start_char_idx < start && start < field.end_char_idx
        } else {
            start <= field.end_char_idx && end >= field.start_char_idx
        });
        if inside || on_field {
            return Err(UnsupportedContent);
        }
        let insertion_end = Some(TextPosition { paragraph: target, byte: range.bytes.start + replacement.len() });
        if selected == replacement {
            return Ok(AppliedEdit { changed: false, affected_from: target, insertion_end });
        }
        let after = after_objects(paragraph, start);
        let controls = kept(paragraph);
        // What stood before the old text stays before the new, and what stood after it after.
        let added = replacement.chars().count();
        let moved = move |place: usize| if place >= end && end > start { place + added - count } else { place };
        let places: Vec<usize> = paragraph.control_text_positions().into_iter().map(moved).collect();
        let fields: Vec<_> = paragraph.field_ranges.iter().map(|field| (moved(field.start_char_idx), moved(field.end_char_idx))).collect();
        let replaces = count > 0 && added > 0;
        let mut expected = paragraph.text.clone();
        expected.replace_range(range.bytes, replacement);
        let apply = |core: &mut DocumentCore| {
            if replaces {
                // First the new text, after the first old letter whose look it takes, then the old goes.
                let into = start + usize::from(count > 1);
                core.insert_text_at_caret_native(target.section, target.paragraph, into, true, replacement).map_err(|_| EditFailed)?;
                let (rest, first) = if count > 1 { (count - 1, 1) } else { (1, 0) };
                core.delete_text_native(target.section, target.paragraph, into + added, rest).map_err(|_| EditFailed)?;
                if first > 0 {
                    core.delete_text_native(target.section, target.paragraph, start, first).map_err(|_| EditFailed)?;
                }
                let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
                if paragraph.control_text_positions() != places
                    || !paragraph.field_ranges.iter().map(|field| (field.start_char_idx, field.end_char_idx)).eq(fields.iter().copied())
                {
                    return Err(EditFailed);
                }
            } else if count > 0 {
                core.delete_text_native(target.section, target.paragraph, start, count).map_err(|_| EditFailed)?;
            } else {
                core.insert_text_at_caret_native(target.section, target.paragraph, start, after, replacement).map_err(|_| EditFailed)?;
            }
            let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
            (paragraph.text == expected && kept(paragraph) == controls).then_some(()).ok_or(EditFailed)
        };
        match snapshot {
            Some(snapshot) => Self::apply_with_rollback(&mut self.core, snapshot, apply)?,
            None => self.atomic_edit(apply)?,
        }
        Ok(AppliedEdit { changed: true, affected_from: target, insertion_end })
    }

    /// Enter at a place beside objects.
    pub(super) fn split_beside_objects(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let first = at.paragraph;
        let original = with_objects(&self.core, first)?;
        let (prefix, suffix) = original.text.split_at_checked(at.byte).ok_or(InvalidRange)?;
        let (prefix, suffix) = (prefix.to_owned(), suffix.to_owned());
        let offset = split_offset(original, prefix.chars().count());
        let (controls, fields) = kept(original);
        let next = BodyParagraph { paragraph: first.paragraph + 1, ..first };
        let count = self.core.document().sections[first.section].paragraphs.len();
        let next_style = suffix.is_empty().then(|| self.next_body_style_shapes(original.style_id)).flatten();
        let meta = next_style.map(|(style, shape, _)| {
            let mut planned = original.clone().split_at(offset).capture_meta();
            (planned.style_id, planned.para_shape_id) = (style, shape);
            planned
        });
        self.atomic_edit(|core| {
            core.split_paragraph_native(first.section, first.paragraph, offset, meta).map_err(|_| EditFailed)?;
            if let Some((_, _, character)) = next_style {
                core.set_char_shape_id_native(next.section, next.paragraph, 0, 0, u32::from(character)).map_err(|_| EditFailed)?;
            }
            let paragraphs = &core.document().sections[first.section].paragraphs;
            let (a, b) = (&paragraphs[first.paragraph], paragraphs.get(next.paragraph).ok_or(EditFailed)?);
            let mut left = kept(a);
            let right = kept(b);
            left.0.extend(right.0);
            let whole = paragraphs.len() == count + 1 && a.text == prefix && b.text == suffix;
            (whole && left.0 == controls && left.1 + right.1 == fields).then_some(()).ok_or(EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: Some(TextPosition { paragraph: next, byte: 0 }) })
    }

    /// Whether 쪽·단·다단 나누기 can divide the paragraph at `at`, which holds objects.
    pub(super) fn can_break_beside_objects(&self, at: TextPosition) -> bool {
        super::structurally_editable_paragraph(&self.core, at.paragraph).is_err()
            && rewritable(&self.core, at.paragraph).is_ok_and(|paragraph| paragraph.text.is_char_boundary(at.byte))
            && self.section_page_setup(at.paragraph.section).is_ok_and(super::page_setup::valid_geometry)
    }

    /// 쪽·단·다단 나누기 at a place beside objects: `divide` does it in the core, given the section,
    /// the paragraph and the splitting place, and the new paragraph starts with `kind`.
    pub(super) fn break_beside_objects(
        &mut self, at: TextPosition, kind: ColumnBreakType,
        divide: impl FnOnce(&mut DocumentCore, usize, usize, usize) -> Result<String, ::rhwp::HwpError>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        if !self.can_break_beside_objects(at) {
            return Err(UnsupportedContent);
        }
        let first = at.paragraph;
        let original = rewritable(&self.core, first)?;
        let (prefix, suffix) = original.text.split_at_checked(at.byte).ok_or(InvalidRange)?;
        let (prefix, suffix) = (prefix.to_owned(), suffix.to_owned());
        let offset = split_offset(original, prefix.chars().count());
        // 다단 나누기 puts a column definition in the new paragraph.
        let objects = |paragraphs: &[&Paragraph]| -> (Vec<std::mem::Discriminant<Control>>, usize) {
            (paragraphs.iter().flat_map(|paragraph| &paragraph.controls).filter(|control| !matches!(control, Control::ColumnDef(_)))
                .map(std::mem::discriminant).collect(), paragraphs.iter().map(|paragraph| paragraph.field_ranges.len()).sum())
        };
        let before = objects(&[original]);
        let next = BodyParagraph { paragraph: first.paragraph + 1, ..first };
        let count = self.core.document().sections[first.section].paragraphs.len();
        self.atomic_edit(|core| {
            divide(core, first.section, first.paragraph, offset).map_err(|_| EditFailed)?;
            let paragraphs = &core.document().sections[first.section].paragraphs;
            let (a, b) = (&paragraphs[first.paragraph], paragraphs.get(next.paragraph).ok_or(EditFailed)?);
            (paragraphs.len() == count + 1 && a.text == prefix && b.text == suffix && b.column_type == kind && objects(&[a, b]) == before)
                .then_some(()).ok_or(EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: Some(TextPosition { paragraph: next, byte: 0 }) })
    }

    /// Backspace at the start of the paragraph after `first`, or Delete at the end of it.
    pub(super) fn join_beside_objects(&mut self, first: BodyParagraph) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let next = BodyParagraph { paragraph: first.paragraph + 1, ..first };
        let previous = with_objects(&self.core, first)?;
        let following = with_objects(&self.core, next)?;
        if following.column_type != ColumnBreakType::None || following.raw_break_type != 0 || following.numbering_restart.is_some()
            || following.style_id != previous.style_id || following.para_shape_id != previous.para_shape_id
            || following.controls.iter().any(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)))
        {
            return Err(UnsupportedContent);
        }
        let byte = previous.text.len();
        let expected = format!("{}{}", previous.text, following.text);
        let mut controls = kept(previous);
        let more = kept(following);
        controls.0.extend(more.0);
        controls.1 += more.1;
        let count = self.core.document().sections[first.section].paragraphs.len();
        self.atomic_edit(|core| {
            core.merge_paragraph_native(first.section, next.paragraph).map_err(|_| EditFailed)?;
            let paragraphs = &core.document().sections[first.section].paragraphs;
            let joined = &paragraphs[first.paragraph];
            (paragraphs.len() + 1 == count && joined.text == expected && kept(joined) == controls).then_some(()).ok_or(EditFailed)
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: Some(TextPosition { paragraph: first, byte }) })
    }
}

/// The text scalar for the core's caret place `offset` in a paragraph with objects, the reverse of
/// [`caret_offset`]; a place between objects goes with the text place they stand at.
pub(super) fn text_scalar(paragraph: &Paragraph, offset: usize) -> usize {
    let length = paragraph.text.chars().count();
    (0..=length).find(|&scalar| caret_offset(paragraph, scalar) >= offset).unwrap_or(length)
}

/// Where `after` holds one control more than `before`, at text place `scalar`, and the same others
/// in the same order.
fn added_control(before: &Paragraph, after: &Paragraph, scalar: usize) -> Option<usize> {
    let (old, new) = (kept(before).0, kept(after).0);
    if after.text != before.text || new.len() != old.len() + 1 {
        return None;
    }
    // In a paragraph without letters the places count the objects.
    let length = after.text.chars().count();
    let places: Vec<usize> = after.control_text_positions().into_iter().map(|place| place.min(length)).collect();
    (0..new.len()).rev().find(|&index| {
        places.get(index) == Some(&scalar) && new[..index] == old[..index] && new[index + 1..] == old[index..]
    })
}

impl EngineDocument {
    /// Puts one control in at `at`, in a paragraph that may hold others, and returns its index.
    fn add_control_beside(
        &mut self, at: TextPosition, put: impl FnOnce(&mut DocumentCore, usize) -> Result<(), EditDocumentError>,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let before = rewritable(&self.core, at.paragraph)?.clone();
        let scalar = before.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        self.atomic_edit(|core| {
            put(core, scalar)?;
            let after = body_paragraph(core, at.paragraph).ok_or(EditFailed)?;
            added_control(&before, after, scalar).ok_or(EditFailed)
        })
    }

    pub(super) fn add_note_beside_objects(&mut self, at: TextPosition, endnote: bool) -> Result<usize, EditDocumentError> {
        let BodyParagraph { section, paragraph } = at.paragraph;
        self.add_control_beside(at, |core, scalar| {
            if endnote { core.insert_endnote_native(section, paragraph, scalar) } else { core.insert_footnote_native(section, paragraph, scalar) }
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    /// 색인 표시 at a body position: Hangul 2024 keeps the mark as a control at the caret (12-22).
    pub(crate) fn add_body_index_mark(&mut self, at: TextPosition, first: &str, second: &str) -> Result<(), EditDocumentError> {
        if first.trim().is_empty() || first.chars().chain(second.chars()).any(char::is_control) {
            return Err(EditDocumentError::InvalidRange);
        }
        let BodyParagraph { section, paragraph } = at.paragraph;
        self.add_control_beside(at, |core, scalar| {
            core.document_mut().sections[section].paragraphs[paragraph].align_ctrl_data_records();
            match core.add_index_mark_native(section, paragraph, scalar, first, second) {
                Ok(reply) if reply == r#"{"ok":true}"# => {
                    core.relayout_inner_paragraph_native(section, paragraph, &[]).map_err(|_| EditDocumentError::EditFailed)
                }
                _ => Err(EditDocumentError::EditFailed),
            }
        }).map(|_| ())
    }

    /// Every 색인 표시 in the body, in document order: 첫 번째 낱말 and 두 번째 낱말.
    pub(crate) fn body_index_marks(&self) -> Vec<(String, String)> {
        self.core.document().sections.iter().flat_map(|section| &section.paragraphs)
            .flat_map(|paragraph| &paragraph.controls)
            .filter_map(|control| match control {
                Control::IndexMark(mark) => Some((mark.first_key.clone(), mark.second_key.clone())),
                _ => None,
            }).collect()
    }

    pub(super) fn add_bookmark_beside_objects(&mut self, at: TextPosition, name: &str) -> Result<usize, EditDocumentError> {
        let BodyParagraph { section, paragraph } = at.paragraph;
        self.add_control_beside(at, |core, scalar| {
            core.document_mut().sections[section].paragraphs[paragraph].align_ctrl_data_records();
            match core.add_bookmark_native(section, paragraph, scalar, name) {
                Ok(reply) if reply == r#"{"ok":true}"# => {
                    // The pages name their objects by control index, which the mark has moved.
                    core.relayout_inner_paragraph_native(section, paragraph, &[]).map_err(|_| EditDocumentError::EditFailed)
                }
                _ => Err(EditDocumentError::EditFailed),
            }
        })
    }

    /// Runs `make` in an empty paragraph of its own between the halves of the one at `at`.
    pub(super) fn between_halves<T, E: From<EditDocumentError>>(
        &mut self, at: TextPosition, make: impl FnOnce(&mut Self, TextPosition) -> Result<T, E>,
    ) -> Result<T, E> {
        use EditDocumentError::{EditFailed, RecoveryFailed};
        let own = TextPosition { paragraph: BodyParagraph { paragraph: at.paragraph.paragraph + 1, ..at.paragraph }, byte: 0 };
        rewritable(&self.core, at.paragraph)?;
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result: Result<T, E> = (|| {
            self.split_beside_objects(at)?;
            self.split_beside_objects(own)?;
            // Enter before all the text leaves what stands there below.
            let blank = with_objects(&self.core, own.paragraph)?;
            if !blank.text.is_empty() || !blank.controls.is_empty() {
                return Err(EditDocumentError::UnsupportedContent.into());
            }
            make(self, own)
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed.into());
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    /// Makes something in an empty paragraph after the section's last one and moves it into the
    /// paragraph at `at`, where it stands after the objects there. Returns its control index.
    pub(super) fn make_and_move_in(
        &mut self, at: TextPosition, make: impl FnOnce(&mut Self, TextPosition) -> Result<(), EditDocumentError>,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed};
        let section = at.paragraph.section;
        let before = rewritable(&self.core, at.paragraph)?.clone();
        let scalar = before.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let shape = before.char_shape_id_at(scalar.saturating_sub(1)).unwrap_or(0);
        let body = &self.core.document().sections[section].paragraphs;
        let (last, last_lines) = (body.len() - 1, body[body.len() - 1].line_segs.clone());
        let blank = TextPosition { paragraph: BodyParagraph { section, paragraph: last + 1 }, byte: 0 };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| {
            self.core.insert_paragraph_native(section, last + 1).map_err(|_| EditFailed)?;
            {
                let paragraph = &mut self.core.document_mut().sections[section].paragraphs[last + 1];
                (paragraph.para_shape_id, paragraph.style_id) = (0, 0);
                paragraph.set_single_char_shape(shape);
            }
            make(self, blank)?;
            let made = self.core.document().sections[section].paragraphs.get(last + 1).ok_or(EditFailed)?.clone();
            if made.controls.len() != 1 || !made.text.is_empty() {
                return Err(EditFailed);
            }
            self.core.delete_paragraph_native(section, last + 1).map_err(|_| EditFailed)?;
            let paragraphs = &mut self.core.document_mut().sections[section].paragraphs;
            paragraphs[last].line_segs = last_lines.clone();
            let paragraph = &mut paragraphs[at.paragraph.paragraph];
            paragraph.align_ctrl_data_records();
            let offset = split_offset(paragraph, scalar);
            let tail = paragraph.split_at(offset);
            paragraph.merge_from(&made);
            paragraph.merge_from(&tail);
            let control = added_control(&before, paragraph, scalar).ok_or(EditFailed)?;
            self.core.document_mut().sections[section].raw_stream = None;
            self.core.relayout_inner_paragraph_native(section, at.paragraph.paragraph, &[]).map_err(|_| EditFailed)?;
            Ok(control)
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}
