//! 조판 부호 지우기: removes chosen kinds of control code from the selection or the whole body.

use ::rhwp::document_core::hyperlink::HyperlinkTarget;
use ::rhwp::model::control::{Control, FieldType};

use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

/// Kinds in the dialog's (가나다) order.
pub const CONTROL_CODE_KINDS: [&str; 6] = ["각주", "그림", "새 번호", "수식", "양식 개체", "하이퍼링크"];

fn kind_of(control: &Control) -> Option<u8> {
    Some(match control {
        Control::Footnote(_) => 0,
        Control::Picture(_) => 1,
        Control::NewNumber(_) => 2,
        Control::Equation(_) => 3,
        Control::Form(_) => 4,
        Control::Field(field) if field.field_type == FieldType::Hyperlink => 5,
        _ => return None,
    })
}

/// The field ID each field range of a paragraph points at, in range order.
pub(super) fn field_ids(core: &::rhwp::DocumentCore, at: BodyParagraph) -> Vec<Option<u32>> {
    let Some(paragraph) = super::body_paragraph(core, at) else { return Vec::new() };
    paragraph.field_ranges.iter().map(|range| match paragraph.controls.get(range.control_idx) {
        Some(Control::Field(field)) => Some(field.field_id),
        _ => None,
    }).collect()
}

/// After a control is deleted, points each field range back at its own field by ID; the
/// core's control delete shifts the controls but not the ranges' indices.
pub(super) fn repoint_field_ranges(core: &mut ::rhwp::DocumentCore, at: BodyParagraph, ids: &[Option<u32>]) -> Result<(), EditDocumentError> {
    let paragraph = core.document_mut().sections.get_mut(at.section)
        .and_then(|section| section.paragraphs.get_mut(at.paragraph))
        .ok_or(EditDocumentError::EditFailed)?;
    if paragraph.field_ranges.len() != ids.len() {
        return Err(EditDocumentError::EditFailed);
    }
    for (range, id) in paragraph.field_ranges.iter_mut().zip(ids) {
        let Some(id) = id else { continue };
        range.control_idx = paragraph.controls.iter()
            .position(|control| matches!(control, Control::Field(field) if field.field_id == *id))
            .ok_or(EditDocumentError::EditFailed)?;
    }
    Ok(())
}

/// One removal: where, which control, and the link's field ID when it is a link.
struct Removal {
    paragraph: BodyParagraph,
    control: usize,
    kind: u8,
    field_id: u32,
}

impl EngineDocument {
    /// Removes every control whose kind bit is set in `kinds` (bit n = `CONTROL_CODE_KINDS[n]`)
    /// between `start` and `end`, or in the whole body when no range is given.
    pub(super) fn remove_control_codes(
        &mut self, range: Option<(TextPosition, TextPosition)>, kinds: u8,
    ) -> Result<AppliedEdit, EditDocumentError> {
        let scalar = |paragraph: &::rhwp::model::paragraph::Paragraph, byte: usize| {
            paragraph.text.get(..byte).map(|prefix| prefix.chars().count()).ok_or(EditDocumentError::InvalidRange)
        };
        let mut removals = Vec::new();
        for (section_index, section) in self.core.document().sections.iter().enumerate() {
            for (paragraph_index, paragraph) in section.paragraphs.iter().enumerate() {
                let here = BodyParagraph { section: section_index, paragraph: paragraph_index };
                // The window of text scalars this paragraph contributes to the range.
                let window = match &range {
                    None => Some((0, usize::MAX)),
                    Some((start, end)) => {
                        let key = |p: BodyParagraph| (p.section, p.paragraph);
                        if key(here) < key(start.paragraph) || key(here) > key(end.paragraph) {
                            None
                        } else {
                            let lo = if here == start.paragraph { scalar(paragraph, start.byte)? } else { 0 };
                            let hi = if here == end.paragraph { scalar(paragraph, end.byte)? } else { usize::MAX };
                            Some((lo, hi))
                        }
                    }
                };
                let Some((lo, hi)) = window else { continue };
                // The core cannot keep field markers right when an object beside them is
                // deleted, nor edit a link beside an object: a paragraph mixing the two keeps both.
                let has_fields = !paragraph.field_ranges.is_empty();
                let has_objects = paragraph.controls.iter().any(|control| !matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Field(_)));
                if has_fields && has_objects {
                    continue;
                }
                let positions = paragraph.control_text_positions();
                for (control, (item, position)) in paragraph.controls.iter().zip(positions).enumerate() {
                    let Some(kind) = kind_of(item).filter(|kind| kinds & (1 << kind) != 0) else { continue };
                    let (from, to, field_id) = match item {
                        Control::Field(field) => {
                            let Some(range) = paragraph.field_ranges.iter().find(|range| range.control_idx == control) else { continue };
                            (range.start_char_idx, range.end_char_idx, field.field_id)
                        }
                        _ => (position, position, 0),
                    };
                    // A mark at either end of the selection is inside it, as in Hangul.
                    if from >= lo && to <= hi {
                        removals.push(Removal { paragraph: here, control, kind, field_id });
                    }
                }
            }
        }
        let Some(first) = removals.first().map(|removal| removal.paragraph) else {
            return Ok(AppliedEdit { changed: false, affected_from: range.map_or(BodyParagraph { section: 0, paragraph: 0 }, |(start, _)| start.paragraph), insertion_end: None });
        };
        let before = self.control_code_counts();
        self.atomic_edit(|core| {
            // Objects first, later controls before earlier ones so indices stay valid; links
            // last, since the core edits a link only once no object shares its paragraph.
            for removal in removals.iter().rev().filter(|removal| removal.kind != 5) {
                let BodyParagraph { section, paragraph } = removal.paragraph;
                let links = field_ids(core, removal.paragraph);
                let result = match removal.kind {
                    0 => core.delete_footnote_native(section, paragraph, removal.control).map(|_| ()),
                    1 => core.delete_picture_control_native(section, paragraph, removal.control).map(|_| ()),
                    3 => core.delete_equation_control_native(section, paragraph, removal.control).map(|_| ()),
                    _ => core.delete_control_native(section, paragraph, removal.control).map(|_| ()),
                };
                result.map_err(|_| EditDocumentError::EditFailed)?;
                repoint_field_ranges(core, removal.paragraph, &links)?;
            }
            for removal in removals.iter().filter(|removal| removal.kind == 5) {
                let BodyParagraph { section, paragraph } = removal.paragraph;
                // Paragraphs left with only fields here, so the core takes the link out.
                core.remove_hyperlink_native(&HyperlinkTarget::body(section, paragraph), removal.field_id)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            Ok(())
        })?;
        let changed = self.control_code_counts() != before;
        Ok(AppliedEdit { changed, affected_from: first, insertion_end: None })
    }

    /// How many controls of each kind the body holds, for the dialog.
    pub(crate) fn control_code_counts(&self) -> [usize; 6] {
        let mut counts = [0; 6];
        for section in &self.core.document().sections {
            for paragraph in &section.paragraphs {
                for control in &paragraph.controls {
                    if let Some(kind) = kind_of(control) {
                        counts[usize::from(kind)] += 1;
                    }
                }
            }
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn chosen_codes_go_from_the_selection_and_mixed_lines_keep_theirs() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let [first, second, third] = [0, 1, 2].map(|paragraph| BodyParagraph { section: 0, paragraph });
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가 나 다 라" }).unwrap();
        for (paragraph, text) in [(first, "가 나 다 라"), (second, "링크 줄")] {
            document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph, byte: text.len() } }).unwrap();
            let next = BodyParagraph { paragraph: paragraph.paragraph + 1, ..paragraph };
            let line = if next == second { "링크 줄" } else { "섞인 줄" };
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: next, bytes: 0..0 }, replacement: line }).unwrap();
        }
        let at = |paragraph, text: &str| TextPosition { paragraph, byte: text.len() };
        document.apply(DocumentEdit::InsertFormObject { at: at(first, "가"), kind: 0 }).unwrap();
        document.apply(DocumentEdit::InsertNewNumber { at: at(first, "가 나"), kind: 0, start: 3 }).unwrap();
        document.apply(DocumentEdit::InsertFormObject { at: at(first, "가 나 다 라"), kind: 1 }).unwrap();
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph: second, bytes: 0.."링크".len() }, uri: "https://example.com" }).unwrap();
        document.apply(DocumentEdit::InsertHyperlink { range: TextRange { paragraph: third, bytes: "섞인 ".len().."섞인 줄".len() }, uri: "https://example.com/b" }).unwrap();
        document.apply(DocumentEdit::InsertFormObject { at: at(third, ""), kind: 4 }).unwrap();
        assert_eq!(document.control_code_counts(), [0, 0, 1, 0, 3, 2]);
        // Forms between 가 and 다 in the first line only: the one after 라 stays.
        document.apply(DocumentEdit::RemoveControlCodes { range: Some((at(first, "가"), at(first, "가 나 다"))), kinds: 1 << 4 }).unwrap();
        assert_eq!(document.control_code_counts(), [0, 0, 1, 0, 2, 2]);
        // Everything, no selection: the mixed third line keeps its link and form.
        document.apply(DocumentEdit::RemoveControlCodes { range: None, kinds: 0b11_1111 }).unwrap();
        assert_eq!(document.control_code_counts(), [0, 0, 0, 0, 1, 1]);
        assert!(document.body_hyperlinks(second).is_empty());
        assert_eq!(document.body_hyperlinks(third).len(), 1);
        let unchanged = document.apply(DocumentEdit::RemoveControlCodes { range: None, kinds: 0b11_1111 }).unwrap();
        assert!(!unchanged.changed);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(first).unwrap(), "가 나 다 라", "{format:?}");
            assert_eq!(reopened.paragraph_text(second).unwrap(), "링크 줄", "{format:?}");
            assert_eq!(reopened.control_code_counts(), [0, 0, 0, 0, 1, 1], "{format:?}");
        }
    }
}

/// 개체 보호: the lock flag of a picture, drawing, equation or form object.
fn lock_of(control: &mut Control) -> Option<&mut bool> {
    Some(match control {
        Control::Picture(picture) => &mut picture.common.locked,
        Control::Shape(shape) => &mut shape.common_mut().locked,
        Control::Equation(equation) => &mut equation.common.locked,
        Control::Form(form) => &mut form.common.locked,
        _ => return None,
    })
}

/// A form object's HWP header writes its stored attribute word as is, so its lock bit (30)
/// follows the flag; a new form without one takes Hangul's usual word first.
fn sync_form_attr(control: &mut Control) {
    if let Control::Form(form) = control {
        if form.common.attr == 0 {
            form.common.attr = 0x002a_6211;
        }
        if form.common.locked {
            form.common.attr |= 1 << 30;
        } else {
            form.common.attr &= !(1 << 30);
        }
    }
}

impl EngineDocument {
    /// 개체 보호하기 on one object (`Some`), or 모든 보호 개체 해제하기 (`None`, `locked` false).
    pub(super) fn set_object_lock(
        &mut self, object: Option<(BodyParagraph, usize)>, locked: bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        if object.is_none() && locked {
            return Err(EditDocumentError::InvalidRange);
        }
        let first = object.map_or(BodyParagraph { section: 0, paragraph: 0 }, |(paragraph, _)| paragraph);
        let before = self.locked_object_count();
        self.atomic_edit(|core| {
            let document = core.document_mut();
            match object {
                Some((at, control)) => {
                    let section = document.sections.get_mut(at.section).ok_or(EditDocumentError::ParagraphNotFound)?;
                    let paragraph = section.paragraphs.get_mut(at.paragraph).ok_or(EditDocumentError::ParagraphNotFound)?;
                    let item = paragraph.controls.get_mut(control).ok_or(EditDocumentError::UnsupportedContent)?;
                    *lock_of(item).ok_or(EditDocumentError::UnsupportedContent)? = locked;
                    sync_form_attr(item);
                    // Write the section from the model rather than its stored bytes.
                    section.raw_stream = None;
                }
                None => {
                    for section in &mut document.sections {
                        let mut touched = false;
                        for paragraph in &mut section.paragraphs {
                            for item in &mut paragraph.controls {
                                if let Some(lock) = lock_of(item) {
                                    touched |= *lock;
                                    *lock = false;
                                    sync_form_attr(item);
                                }
                            }
                        }
                        if touched {
                            section.raw_stream = None;
                        }
                    }
                }
            }
            Ok(())
        })?;
        let changed = self.locked_object_count() != before;
        Ok(AppliedEdit { changed, affected_from: first, insertion_end: None })
    }

    /// How many body objects are 보호 (locked).
    pub(crate) fn locked_object_count(&self) -> usize {
        self.core.document().sections.iter()
            .flat_map(|section| &section.paragraphs)
            .flat_map(|paragraph| &paragraph.controls)
            .filter(|control| match control {
                Control::Picture(picture) => picture.common.locked,
                Control::Shape(shape) => shape.common().locked,
                Control::Equation(equation) => equation.common.locked,
                Control::Form(form) => form.common.locked,
                _ => false,
            })
            .count()
    }
}

#[cfg(test)]
mod lock_tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextPosition, TextRange};

    #[test]
    fn an_object_is_protected_kept_in_both_formats_and_released_with_the_rest() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let [first, second] = [0, 1].map(|paragraph| BodyParagraph { section: 0, paragraph });
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가나" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: first, byte: "가나".len() } }).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: second, bytes: 0..0 }, replacement: "다라" }).unwrap();
        // One equation in each line: one is protected, then both, then all are released.
        for paragraph in [first, second] {
            document.insert_clipboard_equation(TextPosition { paragraph, byte: "가나".len() }, DocumentFormat::Hwp, "1 over 2").unwrap();
        }
        let control = |document: &crate::Document, paragraph| (0..4).find(|&control| {
            let mut probe = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
            probe.apply(DocumentEdit::SetObjectLock { object: Some((paragraph, control)), locked: true }).is_ok()
        }).unwrap();
        let (one, two) = (control(&document, first), control(&document, second));
        document.apply(DocumentEdit::SetObjectLock { object: Some((first, one)), locked: true }).unwrap();
        assert_eq!(document.locked_object_count(), 1);
        assert!(document.apply(DocumentEdit::SetObjectLock { object: None, locked: true }).is_err());
        assert!(document.apply(DocumentEdit::SetObjectLock { object: Some((first, 99)), locked: true }).is_err());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.locked_object_count(), 1, "{format:?}");
        }
        document.apply(DocumentEdit::SetObjectLock { object: Some((second, two)), locked: true }).unwrap();
        assert_eq!(document.locked_object_count(), 2);
        assert!(document.apply(DocumentEdit::SetObjectLock { object: None, locked: false }).unwrap().changed);
        assert_eq!(document.locked_object_count(), 0);
    }
}

impl EngineDocument {
    /// 개체 선택's 지우기: removes the body objects at `objects` (pictures, drawings, text boxes,
    /// tables and equations) as one edit, later controls first so the others keep their places.
    /// A paragraph that also holds a field is refused, as the core cannot keep its range right.
    pub(crate) fn delete_body_objects(&mut self, objects: &[crate::BodyObjectAddress]) -> Result<AppliedEdit, EditDocumentError> {
        let (inner, objects): (Vec<_>, Vec<_>) = objects.iter().copied().partition(|object| object.is_inner());
        if let Some(first) = inner.first().map(|object| object.anchor) {
            // Objects in cells and boxes first: the way to them goes through the body ones.
            self.atomic_edit(|core| {
                let all: Vec<_> = inner.iter().chain(&objects).copied().collect();
                super::inner_address::remove_inner(core, &all)
            })?;
            return Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None });
        }
        let mut targets: Vec<(BodyParagraph, usize)> = objects.iter().map(|object| (object.anchor, object.control)).collect();
        targets.sort_by_key(|(at, control)| (at.section, at.paragraph, *control));
        targets.dedup();
        let Some(&(first, _)) = targets.first() else { return Err(EditDocumentError::InvalidRange) };
        for (at, control) in &targets {
            let paragraph = super::body_paragraph(&self.core, *at).ok_or(EditDocumentError::InvalidRange)?;
            let item = paragraph.controls.get(*control).ok_or(EditDocumentError::InvalidRange)?;
            let object = matches!(item, Control::Picture(_) | Control::Shape(_) | Control::Table(_) | Control::Equation(_));
            if !object || !paragraph.field_ranges.is_empty() {
                return Err(EditDocumentError::UnsupportedContent);
            }
        }
        self.atomic_edit(|core| {
            for (at, control) in targets.iter().rev() {
                let BodyParagraph { section, paragraph } = *at;
                let item = super::body_paragraph(core, *at).and_then(|found| found.controls.get(*control))
                    .ok_or(EditDocumentError::EditFailed)?;
                let result = match item {
                    Control::Picture(_) => core.delete_picture_control_native(section, paragraph, *control).map(|_| ()),
                    Control::Equation(_) => core.delete_equation_control_native(section, paragraph, *control).map(|_| ()),
                    _ => core.delete_control_native(section, paragraph, *control).map(|_| ()),
                };
                result.map_err(|_| EditDocumentError::EditFailed)?;
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

#[cfg(test)]
mod object_deletion_tests {
    use crate::{new_document, open_document, BodyObjectAddress, BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition, TextRange};

    #[test]
    fn chosen_objects_go_in_one_edit_and_the_text_stays() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "본문" }).unwrap();
        let end = TextPosition { paragraph: first, byte: "본문".len() };
        document.insert_table_with_width(end, 1, 1, PageLength(20_000)).unwrap();
        document.insert_table_with_width(end, 1, 1, PageLength(20_000)).unwrap();
        let tables = |document: &crate::Document| (0..12).flat_map(|paragraph| {
            document.tables_in_paragraph(BodyParagraph { section: 0, paragraph }).unwrap_or_default()
        }).collect::<Vec<_>>();
        let count = |document: &crate::Document| tables(document).len();
        let objects: Vec<BodyObjectAddress> = tables(&document).into_iter()
            .map(|table| BodyObjectAddress { anchor: table.anchor, control: table.control }).collect();
        assert_eq!(count(&document), 2);
        let missing = BodyObjectAddress { control: 40, ..objects[0] };
        assert_eq!(document.delete_body_objects(&[objects[0], missing]), Err(EditDocumentError::InvalidRange));
        assert_eq!(count(&document), 2, "a refused delete changes nothing");
        document.delete_body_objects(&objects).unwrap();
        assert_eq!(count(&document), 0);
        assert_eq!(document.paragraph_text(first).unwrap(), "본문");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(count(&reopened), 0, "{format:?}");
        }
        assert_eq!(document.delete_body_objects(&[]), Err(EditDocumentError::InvalidRange));
    }
}
