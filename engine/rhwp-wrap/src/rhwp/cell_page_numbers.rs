//! 쪽 번호 and 전체 쪽수 in table cells, cells of tables inside cells and text boxes: put in at the
//! caret, and the text beside them typed, erased, split and joined. Each number is one blank of
//! the paragraph's text, so the caret steps over it as over a letter, and it goes when its blank
//! is erased. The paragraphs are rewritten through [`Flow`], which keeps every other control and
//! field where it stands.

use ::rhwp::document_core::StoryPlace;
use ::rhwp::model::control::{AutoNumber, AutoNumberType, Control};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::DocumentCore;

use super::story_change::{paragraph_at, sibling};
use super::story_edit::byte_scalar;
use super::story_flow::{Flow, Item, Slot};
use super::story_hidden_comment::{keep_records, locate};
use super::{body_table, caret_cell, EngineDocument, PageNumberText};
use crate::{CellParagraph, CommentParagraph, EditDocumentError};

pub(super) fn is_page_number(control: &Control) -> bool {
    matches!(control, Control::AutoNumber(number) if matches!(number.number_type, AutoNumberType::Page | AutoNumberType::TotalPage))
}

pub(super) fn holds(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().any(is_page_number)
}

/// A cell's paragraph as the story edits name it.
pub(super) fn cell_place(core: &DocumentCore, at: CellParagraph) -> Result<StoryPlace, EditDocumentError> {
    let table = body_table(core, at.table).ok_or(EditDocumentError::ParagraphNotFound)?;
    let (cell, _) = caret_cell(table, at.row, at.column)?;
    Ok(StoryPlace {
        section: at.table.anchor.section, master: None, root: at.table.anchor.paragraph, steps: vec![(at.table.control, cell, at.paragraph)],
    })
}

fn flow_at(core: &DocumentCore, place: &StoryPlace) -> Result<Flow, EditDocumentError> {
    let paragraph = paragraph_at(core, place).ok_or(EditDocumentError::ParagraphNotFound)?;
    Flow::read(paragraph).ok_or(EditDocumentError::UnsupportedContent)
}

fn list_mut<'a>(core: &'a mut DocumentCore, place: &StoryPlace) -> Result<(&'a mut Vec<Paragraph>, usize), EditDocumentError> {
    let index = place.steps.last().map_or(place.root, |step| step.2);
    let list = core.story_list_mut(place).ok_or(EditDocumentError::EditFailed)?;
    if index < list.len() { Ok((list, index)) } else { Err(EditDocumentError::EditFailed) }
}

/// Whether every field of the row begins and ends in it.
fn whole_fields(flow: &Flow) -> bool {
    let ids = |begin: bool| flow.slots.iter().filter_map(move |slot| match &slot.item {
        Item::Control { id, item, .. } if begin && matches!(item.as_ref(), Control::Field(_)) => Some(*id),
        Item::End { id, .. } if !begin => Some(*id),
        _ => None,
    });
    ids(false).all(|end| ids(true).any(|begin| begin == end))
}

/// The characters `start..end` of the paragraph at `place`, numbers among them, become `text`.
pub(super) fn replace(core: &mut DocumentCore, place: &StoryPlace, (start, end): (usize, usize), text: &str) -> Result<(), EditDocumentError> {
    if text.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n') {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let mut flow = flow_at(core, place)?;
    let gone = flow.take_numbers(start, end);
    if !flow.replace_text(start, end - gone, text) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let (list, index) = list_mut(core, place)?;
    flow.write(&mut list[index]);
    core.relayout_story_places_native(std::slice::from_ref(place), false);
    Ok(())
}

/// Enter at character `at`: what follows it goes into a paragraph of its own after this one.
pub(super) fn split(core: &mut DocumentCore, place: &StoryPlace, at: usize) -> Result<StoryPlace, EditDocumentError> {
    let mut head = flow_at(core, place)?;
    let cut = head.insertion_slot(at);
    let tail = head.split_off(cut);
    if !whole_fields(&head) || !whole_fields(&tail) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let (list, index) = list_mut(core, place)?;
    let source = &mut list[index];
    let mut second = Paragraph::new_empty_like(source);
    second.tab_extended = source.tab_extended.clone();
    second.line_segs = source.line_segs.iter().take(1).cloned().collect();
    head.write(source);
    tail.write(&mut second);
    list.insert(index + 1, second);
    let next = sibling(place, index + 1);
    core.relayout_story_places_native(&[place.clone(), next.clone()], true);
    Ok(next)
}

/// What lies between character `from` of the paragraph at `place` and character `to` of paragraph
/// `last` of the same list becomes `text`, the paragraphs joined into the first.
pub(super) fn join(
    core: &mut DocumentCore, place: &StoryPlace, from: usize, last: usize, to: usize, text: &str,
) -> Result<(), EditDocumentError> {
    let index = place.steps.last().map_or(place.root, |step| step.2);
    if last <= index {
        return Err(EditDocumentError::InvalidRange);
    }
    let mut head = flow_at(core, place)?;
    let cut = head.insertion_slot(from);
    head.split_off(cut);
    let mut end = flow_at(core, &sibling(place, last))?;
    let cut = if to == 0 { 0 } else { end.insertion_slot(to) };
    let tail = end.split_off(cut);
    if !whole_fields(&head) || !whole_fields(&tail) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let length = head.slots.iter().filter(|slot| slot.is_text()).count();
    head.append(tail);
    if !text.is_empty() && !head.replace_text(length, length, text) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let (list, index) = list_mut(core, place)?;
    if last >= list.len() {
        return Err(EditDocumentError::EditFailed);
    }
    head.write(&mut list[index]);
    list.drain(index + 1..=last);
    core.relayout_story_places_native(std::slice::from_ref(place), true);
    Ok(())
}

impl EngineDocument {
    /// 쪽 번호 넣기 at byte `byte` of the paragraph `place` (a cell's, a nested cell's, a text box's
    /// or the body's), as one edit. `format` is the number shape. Gives the byte after it.
    pub(crate) fn insert_page_number_in(
        &mut self, place: &CommentParagraph, byte: usize, what: PageNumberText, format: u8,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        if format > 16 {
            return Err(InvalidRange);
        }
        let (located, paragraph) = locate(&self.core, place)?;
        let at = StoryPlace { section: located.section, master: None, root: located.parent, steps: located.steps.clone() };
        let mut scalar = byte_scalar(&paragraph.text, byte).ok_or(InvalidRange)?;
        let mut flow = flow_at(&self.core, &at)?;
        let parts: &[Option<AutoNumberType>] = match what {
            PageNumberText::Current => &[Some(AutoNumberType::Page)],
            PageNumberText::Total => &[Some(AutoNumberType::TotalPage)],
            PageNumberText::CurrentOfTotal => &[Some(AutoNumberType::Page), None, Some(AutoNumberType::TotalPage)],
        };
        for part in parts {
            match part {
                Some(kind) => {
                    let slot = flow.insertion_slot(scalar);
                    let shape = flow.shape_near(slot);
                    let id = flow.fresh_id();
                    let number = AutoNumber { number_type: *kind, format, number: 1, assigned_number: 1, ..Default::default() };
                    flow.slots.insert(slot, Slot { item: Item::Control { id, item: Box::new(Control::AutoNumber(number)), data: None, blank: true }, shape });
                }
                None => {
                    if !flow.replace_text(scalar, scalar, "/") {
                        return Err(EditFailed);
                    }
                }
            }
            scalar += 1;
        }
        let kept = super::modify_data::stored_before(&self.core, at.section)?;
        self.atomic_edit(|core| {
            let (list, index) = list_mut(core, &at)?;
            flow.write(&mut list[index]);
            core.relayout_story_places_native(std::slice::from_ref(&at), false);
            keep_records(core, at.section, kept.as_ref());
            let placed = paragraph_at(core, &at).ok_or(EditFailed)?;
            (placed.controls.iter().filter(|control| is_page_number(control)).count() >= parts.iter().flatten().count())
                .then_some(()).ok_or(EditFailed)
        })?;
        Ok(byte + parts.len())
    }
}
