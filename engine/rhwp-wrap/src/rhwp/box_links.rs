//! 글상자 연결: the text of one box goes on in the next. Two boxes can be linked when they stand in
//! the same paragraph list: the body of a section, one table cell, one 글상자, or one 머리말/꼬리말 or
//! 바탕쪽 (edited as a body of its own on its screen); a box inside a group counts as standing where
//! the group stands. The pages they are on do not matter.
//!
//! The numbers a box keeps (its own and the next one's) are given once for the whole document.

use std::collections::{BTreeMap, BTreeSet};

use ::rhwp::document_core::{story_lists, story_lists_mut};
use ::rhwp::model::control::Control;
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::{ShapeObject, TextBox};

use super::object_arrange::relayout;
use super::page_objects::{held_paragraphs, path_control};
use super::text_box_screen::{box_in, first_box, forget_records, shape, shape_mut};
use super::{DocumentCore, EngineDocument};
use crate::{AppliedEdit, BodyObjectAddress, EditDocumentError, ObjectPath, TextBoxPlace};

/// A box's own number and the next box's; 0 is none.
type Link = (u32, u32);

/// The most boxes a chain of linked ones is followed through.
const MAX_CHAIN: usize = 256;

/// The paragraphs the object at `path` stands among.
fn list_of<'a>(model: &'a Model, path: &ObjectPath) -> Option<&'a Vec<Paragraph>> {
    let body = &model.sections.get(path.section)?.paragraphs;
    let Some((last, outer)) = path.steps.split_last() else { return Some(body) };
    let mut host = body.get(path.paragraph)?;
    for step in outer {
        host = held_paragraphs(host.controls.get(step.control)?, step.cell)?.get(step.paragraph)?;
    }
    held_paragraphs(host.controls.get(last.control)?, last.cell)
}

/// Whether two objects stand in the same paragraph list.
pub(super) fn same_list(a: &ObjectPath, b: &ObjectPath) -> bool {
    if a.section != b.section || a.steps.len() != b.steps.len() {
        return false;
    }
    match (a.steps.split_last(), b.steps.split_last()) {
        (Some((a_last, a_outer)), Some((b_last, b_outer))) => a.paragraph == b.paragraph && a_outer == b_outer
            && (a_last.control, a_last.cell) == (b_last.control, b_last.cell),
        _ => true,
    }
}

fn boxes_in(shape: &ShapeObject, children: &mut Vec<usize>, meet: &mut dyn FnMut(&[usize], &TextBox)) {
    if let ShapeObject::Group(group) = shape {
        for (index, child) in group.children.iter().enumerate() {
            children.push(index);
            boxes_in(child, children, meet);
            children.pop();
        }
    } else if let Some(text_box) = box_in(shape) {
        meet(children, text_box);
    }
}

/// The linked boxes of the list `place` stands in, in order.
fn linked_beside(model: &Model, place: &TextBoxPlace) -> Vec<(TextBoxPlace, Link)> {
    let path = place.path();
    let Some(list) = list_of(model, &path) else { return Vec::new() };
    let mut found = Vec::new();
    for (index, host) in list.iter().enumerate() {
        for (control, item) in host.controls.iter().enumerate() {
            let Control::Shape(item) = item else { continue };
            let mut at = path.clone();
            at.control = control;
            match at.steps.last_mut() {
                Some(step) => step.paragraph = index,
                None => at.paragraph = index,
            }
            boxes_in(item, &mut Vec::new(), &mut |children, text_box| {
                if text_box.link() != (0, 0) {
                    found.extend(TextBoxPlace::new(&at, children).map(|place| (place, text_box.link())));
                }
            });
        }
    }
    found
}

fn link_at(model: &Model, place: &TextBoxPlace) -> Link {
    // The caption of a linked box is no part of the chain.
    shape(model, place).filter(|_| !place.is_caption()).and_then(box_in).map_or((0, 0), TextBox::link)
}

fn before(boxes: &[(TextBoxPlace, Link)], own: u32) -> Option<(TextBoxPlace, Link)> {
    boxes.iter().find(|(_, link)| own != 0 && link.1 == own).copied()
}

fn after(boxes: &[(TextBoxPlace, Link)], next: u32) -> Option<(TextBoxPlace, Link)> {
    boxes.iter().find(|(_, link)| next != 0 && link.0 == next).copied()
}

/// The first box of the chain `place` is linked into, which holds its text; itself when it is in
/// none.
pub(super) fn chain_head(model: &Model, place: TextBoxPlace) -> TextBoxPlace {
    let (mut own, _) = link_at(model, &place);
    if own == 0 {
        return place;
    }
    let boxes = linked_beside(model, &place);
    let mut head = place;
    for _ in 0..MAX_CHAIN {
        match before(&boxes, own) {
            Some((earlier, link)) if earlier != place => (head, own) = (earlier, link.0),
            _ => break,
        }
    }
    head
}

/// The last box of the chain `place` is linked into: the one a new link starts from.
fn chain_tail(model: &Model, place: TextBoxPlace) -> TextBoxPlace {
    let (_, mut next) = link_at(model, &place);
    if next == 0 {
        return place;
    }
    let boxes = linked_beside(model, &place);
    let mut tail = place;
    for _ in 0..MAX_CHAIN {
        match after(&boxes, next) {
            Some((later, link)) if later != place => (tail, next) = (later, link.1),
            _ => break,
        }
    }
    tail
}

fn boxes_mut(shape: &mut ShapeObject, change: &mut dyn FnMut(&mut TextBox)) {
    if let ShapeObject::Group(group) = shape {
        for child in &mut group.children {
            boxes_mut(child, change);
        }
    } else if let Some(text_box) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
        change(text_box);
    }
}

/// Every box under `paragraphs`, however deep.
fn every_box_mut(paragraphs: &mut [Paragraph], change: &mut dyn FnMut(&mut TextBox)) {
    for control in paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
        if let Control::Shape(shape) = control {
            boxes_mut(shape, change);
        }
        for list in story_lists_mut(control) {
            every_box_mut(list, change);
        }
    }
}

fn numbers_in(paragraphs: &[Paragraph], used: &mut BTreeSet<u32>) {
    for control in paragraphs.iter().flat_map(|paragraph| &paragraph.controls) {
        if let Control::Shape(shape) = control {
            boxes_in(shape, &mut Vec::new(), &mut |_, text_box| {
                let (own, next) = text_box.link();
                used.extend([own, next]);
            });
        }
        for list in story_lists(control) {
            numbers_in(list, used);
        }
    }
}

/// The link numbers of the whole document, 0 among them.
fn used_numbers(model: &Model) -> BTreeSet<u32> {
    let mut used = BTreeSet::from([0]);
    for section in &model.sections {
        numbers_in(&section.paragraphs, &mut used);
        for master in &section.section_def.master_pages {
            numbers_in(&master.paragraphs, &mut used);
        }
    }
    used
}

/// `paragraphs` come into `model` from a screen that counted its links by itself: those whose number
/// the document has already take new ones, together.
pub(super) fn keep_apart(model: &Model, paragraphs: &mut [Paragraph]) {
    let mut own = BTreeSet::new();
    numbers_in(paragraphs, &mut own);
    own.remove(&0);
    if own.is_empty() {
        return;
    }
    let used = used_numbers(model);
    let mut last = used.union(&own).max().copied().unwrap_or(0);
    let mut new = BTreeMap::new();
    for number in own.intersection(&used) {
        let Some(free) = last.checked_add(1) else { return };
        last = free;
        new.insert(*number, free);
    }
    if new.is_empty() {
        return;
    }
    every_box_mut(paragraphs, &mut |text_box| {
        let (own, next) = text_box.link();
        let now = |number: u32| new.get(&number).copied().unwrap_or(number);
        text_box.set_link(now(own), now(next));
    });
}

/// A box with no text in it yet.
fn is_empty(text_box: &TextBox) -> bool {
    text_box.paragraphs.iter().all(|paragraph| paragraph.text.is_empty() && paragraph.controls.is_empty())
}

fn set_link(core: &mut DocumentCore, place: &TextBoxPlace, (own, next): Link) -> Result<(), EditDocumentError> {
    let model = core.document_mut();
    shape_mut(model, place).and_then(|shape| shape.drawing_mut()?.text_box.as_mut()).ok_or(EditDocumentError::EditFailed)?.set_link(own, next);
    forget_records(model.sections.get_mut(place.anchor.section).ok_or(EditDocumentError::EditFailed)?);
    Ok(())
}

fn edited(place: &TextBoxPlace, changed: bool) -> AppliedEdit {
    AppliedEdit { changed, affected_from: place.anchor, insertion_end: None }
}

impl EngineDocument {
    /// The box that is `object`, or the first one in that group.
    fn box_place(&self, object: BodyObjectAddress) -> Option<TextBoxPlace> {
        let path = object.path();
        let Control::Shape(shape) = path_control(&self.core, &path)? else { return None };
        let mut children = Vec::new();
        first_box(shape, &mut children).then(|| TextBoxPlace::new(&path, &children)).flatten()
    }

    pub(crate) fn link_text_boxes(&mut self, from: BodyObjectAddress, to: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        let place = |object| self.box_place(object).ok_or(EditDocumentError::InvalidRange);
        let (from, to) = (place(from)?, place(to)?);
        self.link_text_box_places(from, to)
    }

    /// 글상자 연결: the text of the chain `from` is in goes on in `to`, an empty text box of the same
    /// list that is linked to nothing yet.
    pub(crate) fn link_text_box_places(&mut self, from: TextBoxPlace, to: TextBoxPlace) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let model = self.core.document();
        let from = chain_tail(model, from);
        let target = shape(model, &to).and_then(box_in).ok_or(InvalidRange)?;
        let source = shape(model, &from).and_then(box_in).ok_or(InvalidRange)?;
        // A chain that goes on somewhere no box is found has no end to link.
        if from == to || !same_list(&from.path(), &to.path()) || !is_empty(target) || target.link() != (0, 0) || source.link().1 != 0 {
            return Err(UnsupportedContent);
        }
        let last = used_numbers(model).last().copied().unwrap_or(0);
        let own = match source.link().0 {
            0 => last.checked_add(1).ok_or(EditFailed)?,
            own => own,
        };
        let next = last.max(own).checked_add(1).ok_or(EditFailed)?;
        self.atomic_edit(|core| {
            set_link(core, &from, (own, next))?;
            set_link(core, &to, (next, 0))?;
            relayout(core, from.path().address(), false)
        })?;
        Ok(edited(&from, true))
    }

    /// 글상자 연결 끊기: the text of `object` no longer goes on in the next box.
    pub(crate) fn unlink_text_box(&mut self, object: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        let place = self.box_place(object).ok_or(EditDocumentError::InvalidRange)?;
        let (own, next) = link_at(self.core.document(), &place);
        if next == 0 {
            return Ok(edited(&place, false));
        }
        let boxes = linked_beside(self.core.document(), &place);
        self.atomic_edit(|core| {
            let linked_before = before(&boxes, own).is_some();
            set_link(core, &place, (if linked_before { own } else { 0 }, 0))?;
            if let Some((other, link)) = after(&boxes, next) {
                set_link(core, &other, (if link.1 == 0 { 0 } else { link.0 }, link.1))?;
            }
            relayout(core, object, false)
        })?;
        Ok(edited(&place, true))
    }

    /// The 이전 글상자 and 다음 글상자 the box at `object` is linked to; for a group, those its boxes
    /// are linked to outside it.
    pub(crate) fn linked_text_boxes(&self, object: BodyObjectAddress) -> (Option<BodyObjectAddress>, Option<BodyObjectAddress>) {
        let Some(place) = self.box_place(object) else { return (None, None) };
        let boxes = linked_beside(self.core.document(), &place);
        let path = place.path();
        let own: Vec<Link> = boxes.iter().filter(|(at, _)| at.path() == path).map(|(_, link)| *link).collect();
        let outside = |found: Option<(TextBoxPlace, Link)>| found.map(|(at, _)| at.path()).filter(|at| *at != path).map(|at| at.address());
        (
            own.iter().find_map(|link| outside(before(&boxes, link.0))),
            own.iter().find_map(|link| outside(after(&boxes, link.1))),
        )
    }
}

/// Takes the box at `object` out of its chain: the box before it goes on in the box after it.
pub(super) fn unlink(core: &mut DocumentCore, object: BodyObjectAddress) -> Result<(), EditDocumentError> {
    let Some(place) = TextBoxPlace::new(&object.path(), &[]) else { return Ok(()) };
    let (own, next) = link_at(core.document(), &place);
    let earlier = before(&linked_beside(core.document(), &place), own);
    match earlier {
        Some((earlier, (first, _))) => set_link(core, &earlier, (first, next)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, ObjectStep};
    use ::rhwp::model::shape::{DrawingObjAttr, GroupShape, RectangleShape};

    fn text_box(link: Link) -> ShapeObject {
        let mut text_box = TextBox { paragraphs: vec![Paragraph::new_empty()], ..TextBox::default() };
        text_box.set_link(link.0, link.1);
        ShapeObject::Rectangle(RectangleShape {
            drawing: DrawingObjAttr { text_box: Some(text_box), ..DrawingObjAttr::default() }, ..RectangleShape::default()
        })
    }

    fn holding(shapes: Vec<ShapeObject>) -> Paragraph {
        let mut paragraph = Paragraph::new_empty();
        paragraph.controls = shapes.into_iter().map(|shape| Control::Shape(Box::new(shape))).collect();
        paragraph
    }

    fn model(paragraphs: Vec<Paragraph>) -> Model {
        let mut section = ::rhwp::model::document::Section::default();
        section.paragraphs = paragraphs;
        let mut model = Model::default();
        model.sections = vec![section];
        model
    }

    fn at(paragraph: usize, steps: Vec<ObjectStep>, control: usize) -> ObjectPath {
        ObjectPath { section: 0, paragraph, steps, control }
    }

    #[test]
    fn a_chain_is_followed_across_paragraphs_and_into_a_group() {
        let group = ShapeObject::Group(GroupShape { children: vec![text_box((0, 0)), text_box((2, 3))], ..GroupShape::default() });
        let model = model(vec![holding(vec![text_box((1, 2))]), holding(vec![group]), holding(vec![text_box((3, 0))])]);
        let head = TextBoxPlace::new(&at(0, Vec::new(), 0), &[]).unwrap();
        let middle = TextBoxPlace::new(&at(1, Vec::new(), 0), &[1]).unwrap();
        let tail = TextBoxPlace::new(&at(2, Vec::new(), 0), &[]).unwrap();
        assert_eq!(chain_head(&model, tail), head);
        assert_eq!(chain_head(&model, middle), head);
        assert_eq!(chain_tail(&model, head), tail);
        let alone = TextBoxPlace::new(&at(1, Vec::new(), 0), &[0]).unwrap();
        assert_eq!((chain_head(&model, alone), chain_tail(&model, alone)), (alone, alone));
    }

    #[test]
    fn a_ring_of_links_ends() {
        let model = model(vec![holding(vec![text_box((1, 2)), text_box((2, 1))])]);
        let first = TextBoxPlace::new(&at(0, Vec::new(), 0), &[]).unwrap();
        assert_eq!(chain_head(&model, first).anchor, BodyParagraph { section: 0, paragraph: 0 });
        assert_eq!(chain_tail(&model, first).anchor, BodyParagraph { section: 0, paragraph: 0 });
    }

    #[test]
    fn only_one_cell_or_one_body_is_one_list() {
        let step = |cell: usize, paragraph: usize| ObjectStep { control: 0, cell, paragraph };
        assert!(same_list(&at(0, Vec::new(), 0), &at(5, Vec::new(), 1)));
        assert!(same_list(&at(0, vec![step(1, 0)], 0), &at(0, vec![step(1, 3)], 2)));
        assert!(!same_list(&at(0, vec![step(1, 0)], 0), &at(0, vec![step(2, 0)], 0)));
        assert!(!same_list(&at(0, vec![step(1, 0)], 0), &at(1, vec![step(1, 0)], 0)));
        assert!(!same_list(&at(0, vec![step(1, 0)], 0), &at(0, Vec::new(), 0)));
    }

    #[test]
    fn links_made_on_a_screen_do_not_take_the_documents_numbers() {
        let model = model(vec![holding(vec![text_box((1, 2)), text_box((2, 0))])]);
        let mut story = vec![holding(vec![text_box((1, 2)), text_box((2, 7)), text_box((7, 0))])];
        keep_apart(&model, &mut story);
        let links: Vec<Link> = story[0].controls.iter().map(|control| {
            let Control::Shape(shape) = control else { panic!("a box") };
            box_in(shape).unwrap().link()
        }).collect();
        assert_eq!(links, vec![(8, 9), (9, 7), (7, 0)]);
        let kept = format!("{links:?}");
        keep_apart(&model, &mut story);
        let again: Vec<Link> = story[0].controls.iter().map(|control| {
            let Control::Shape(shape) = control else { panic!("a box") };
            box_in(shape).unwrap().link()
        }).collect();
        assert_eq!(format!("{again:?}"), kept, "numbers of its own stay");
    }
}
