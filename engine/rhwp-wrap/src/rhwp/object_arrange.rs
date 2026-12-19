//! 순서, 맞춤, 간격 동일 and the text box side of 도형: putting text in a shape, taking it out
//! again, and 글상자 연결.

use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::{CharShapeRef, Paragraph};
use ::rhwp::model::shape::{DrawingObjAttr, TextBox};
use ::rhwp::model::table::VerticalAlign;

use super::object_look::{parts, ObjectKind, ObjectLook};
use super::inner_address::{object_control, object_control_mut, relayout_inner};
use super::page_objects::{listed, path_paragraph};
use super::{DocumentCore, EngineDocument};
use crate::{AppliedEdit, BodyObjectAddress, EditDocumentError, ObjectOrder, Rect};

/// HWPUNIT in one layout pixel.
const UNITS_PER_PIXEL: f64 = 75.0;
/// The flag that tells Hangul a drawing object holds text.
const TEXT_BOX_FLAG: u32 = 0x0100_0000;

/// 맞춤 and 간격 동일 of several objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectAlignment {
    Top,
    Middle,
    Bottom,
    Left,
    Center,
    Right,
    /// 가로 간격을 동일하게, 세로 간격을 동일하게.
    SpreadAcross,
    SpreadDown,
}

fn drawing_at(core: &DocumentCore, object: BodyObjectAddress) -> Option<&DrawingObjAttr> {
    match object_control(core, object)? {
        Control::Shape(shape) => shape.drawing(),
        _ => None,
    }
}

fn drawing_at_mut(core: &mut DocumentCore, object: BodyObjectAddress) -> Option<&mut DrawingObjAttr> {
    match object_control_mut(core, object)? {
        Control::Shape(shape) => shape.drawing_mut(),
        _ => None,
    }
}

fn edited(object: BodyObjectAddress, changed: bool) -> AppliedEdit {
    AppliedEdit { changed, affected_from: object.anchor, insertion_end: None }
}

fn relayout(core: &mut DocumentCore, object: BodyObjectAddress, resized: bool) -> Result<(), EditDocumentError> {
    if object.is_inner() {
        return relayout_inner(core, object, resized);
    }
    let place = (object.anchor.section, object.anchor.paragraph, object.control, false);
    core.relayout_changed_objects_native(&[place], false, resized).map_err(|_| EditDocumentError::EditFailed)
}

/// A box with no text in it yet.
fn is_empty(text_box: &TextBox) -> bool {
    text_box.paragraphs.iter().all(|paragraph| paragraph.text.is_empty() && paragraph.controls.is_empty())
}

/// Moves the chosen items of `stack` as `order` says, the others keeping theirs.
fn arrange<Item>(stack: &mut [Item], order: ObjectOrder, chosen: &dyn Fn(&Item) -> bool) {
    match order {
        ObjectOrder::Front => stack.sort_by_key(|item| chosen(item)),
        ObjectOrder::Back => stack.sort_by_key(|item| !chosen(item)),
        ObjectOrder::Forward => for at in (1..stack.len()).rev() {
            if chosen(&stack[at - 1]) && !chosen(&stack[at]) {
                stack.swap(at - 1, at);
            }
        },
        ObjectOrder::Backward => for at in 1..stack.len() {
            if chosen(&stack[at]) && !chosen(&stack[at - 1]) {
                stack.swap(at - 1, at);
            }
        },
    }
}

/// The places keep their numbers; equal ones spread out so the order shows.
fn spread_numbers(numbers: impl Iterator<Item = i32>) -> Result<Vec<i32>, EditDocumentError> {
    let mut numbers: Vec<i32> = numbers.collect();
    for at in 1..numbers.len() {
        if numbers[at] <= numbers[at - 1] {
            numbers[at] = numbers[at - 1].checked_add(1).ok_or(EditDocumentError::EditFailed)?;
        }
    }
    Ok(numbers)
}

fn set_number(control: &mut Control, number: i32) {
    match control {
        Control::Shape(shape) => shape.common_mut().z_order = number,
        Control::Picture(picture) => picture.common.z_order = number,
        Control::Equation(equation) => equation.common.z_order = number,
        Control::Table(table) if table.common.z_order != number => {
            table.common.z_order = number;
            // The stored header holds the number too (bytes 20 to 24).
            if let Some(stored) = table.raw_ctrl_data.get_mut(20..24) {
                stored.copy_from_slice(&number.to_le_bytes());
            }
            if table.raw_ctrl_seal.is_some() {
                table.raw_ctrl_seal = Some(::rhwp::model::raw_provenance::record_digest(&table.common));
            }
        }
        _ => {}
    }
}

impl EngineDocument {
    /// The same for objects in one cell, text box or note, among the objects there.
    fn reorder_inner_objects(&mut self, objects: &[BodyObjectAddress], order: ObjectOrder) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let first = *objects.first().ok_or(InvalidRange)?;
        let mut path = first.path();
        let mut stack: Vec<(i32, BodyObjectAddress)> = Vec::new();
        for index in 0.. {
            path.steps.last_mut().ok_or(UnsupportedContent)?.paragraph = index;
            let Some(host) = path_paragraph(&self.core, &path) else { break };
            for (control, item) in host.controls.iter().enumerate() {
                let z_order = match item {
                    Control::Table(table) => table.common.z_order,
                    _ => match parts(item) {
                        Some(parts) => parts.common.z_order,
                        None => continue,
                    },
                };
                path.control = control;
                stack.push((z_order, path.address()));
            }
        }
        stack.sort_by_key(|item| item.0);
        let chosen = |item: &(i32, BodyObjectAddress)| objects.contains(&item.1);
        if stack.iter().filter(|item| chosen(item)).count() != objects.len() {
            return Err(UnsupportedContent);
        }
        let mut wanted = stack.clone();
        arrange(&mut wanted, order, &chosen);
        if wanted == stack {
            return Ok(edited(first, false));
        }
        let numbers = spread_numbers(stack.iter().map(|item| item.0))?;
        self.atomic_edit(|core| {
            for ((_, object), number) in wanted.iter().zip(numbers) {
                set_number(object_control_mut(core, *object).ok_or(EditFailed)?, number);
            }
            relayout_inner(core, first, false)
        })?;
        Ok(edited(first, true))
    }

    /// 앞으로, 뒤로, 맨 앞으로, 맨 뒤로 for the chosen body objects together, keeping their own order.
    /// Not changed when they already stand at that end.
    pub(crate) fn reorder_objects(&mut self, objects: &[BodyObjectAddress], order: ObjectOrder) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let first = *objects.first().ok_or(InvalidRange)?;
        if objects.iter().any(|object| object.is_inner()) {
            return self.reorder_inner_objects(objects, order);
        }
        let section = first.anchor.section;
        if objects.iter().any(|object| object.anchor.section != section) {
            return Err(UnsupportedContent);
        }
        let host = self.core.document().sections.get(section).ok_or(InvalidRange)?;
        // Every object of the section in the order it is drawn.
        let mut stack: Vec<(i32, usize, usize)> = host.paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
            host.controls.iter().enumerate().filter_map(move |(control, item)| {
                let z_order = match item {
                    Control::Table(table) => table.common.z_order,
                    _ => parts(item)?.common.z_order,
                };
                Some((z_order, paragraph, control))
            })
        }).collect();
        stack.sort();
        let chosen = |item: &(i32, usize, usize)| objects.iter().any(|object| (object.anchor.paragraph, object.control) == (item.1, item.2));
        if stack.iter().filter(|item| chosen(item)).count() != objects.len() {
            return Err(InvalidRange);
        }
        let mut wanted = stack.clone();
        arrange(&mut wanted, order, &chosen);
        if wanted == stack {
            return Ok(edited(first, false));
        }
        let numbers = spread_numbers(stack.iter().map(|item| item.0))?;
        self.atomic_edit(|core| {
            let host = core.document_mut().sections.get_mut(section).ok_or(EditFailed)?;
            for ((_, paragraph, control), number) in wanted.iter().zip(numbers) {
                set_number(host.paragraphs.get_mut(*paragraph).and_then(|host| host.controls.get_mut(*control)).ok_or(EditFailed)?, number);
            }
            host.raw_stream = None;
            relayout(core, first, false)
        })?;
        Ok(edited(first, true))
    }

    /// The object drawn in front of all others in a section: the one just inserted.
    pub(crate) fn front_object(&self, section: usize) -> Option<BodyObjectAddress> {
        let host = self.core.document().sections.get(section)?;
        host.paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
            host.controls.iter().enumerate().filter_map(move |(control, item)| {
                Some((parts(item)?.common.z_order, BodyObjectAddress { anchor: crate::BodyParagraph { section, paragraph }, control }))
            })
        }).max_by_key(|(z_order, _)| *z_order).map(|(_, object)| object)
    }

    /// The picture a shape is filled with.
    pub(crate) fn object_fill_picture(&self, object: BodyObjectAddress) -> Option<Vec<u8>> {
        let image = drawing_at(&self.core, object)?.fill.image.as_ref()?;
        let asset = self.core.document().bin_data_content.get(usize::from(image.bin_data_id.checked_sub(1)?))?;
        asset.data.load_limited(10 * 1024 * 1024)
    }

    /// 맞춤 and 간격 동일 for body objects laid out on `page`: each moves by its offset, the rest of
    /// its placement as it was. Aligning goes by the box around them all, as Hangul does.
    pub(crate) fn align_objects(&mut self, page: u32, objects: &[BodyObjectAddress], how: ObjectAlignment) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let mut drawn = self.page_drawing_objects(page);
        if objects.iter().any(|object| object.is_inner()) {
            if let Ok(tree) = self.core.build_page_render_tree(page) {
                drawn.extend(listed(&self.core, &tree.root).into_iter().map(|object| (object.owner, object.bounds, false)));
            }
        }
        let mut items: Vec<(BodyObjectAddress, Rect, ObjectLook)> = Vec::with_capacity(objects.len());
        for object in objects {
            let look = self.object_look(*object).ok_or(UnsupportedContent)?;
            if look.treat_as_char {
                return Err(UnsupportedContent);
            }
            let bounds = drawn.iter().find(|(owner, _, _)| owner == object).map(|(_, bounds, _)| *bounds)
                .or_else(|| self.equation_bounds(page, *object)).ok_or(InvalidRange)?;
            // A turned object is drawn from its own box; its frame shares the middle.
            let frame = object_control(&self.core, *object).and_then(parts)
                .map(|parts| (f64::from(parts.common.width) / UNITS_PER_PIXEL, f64::from(parts.common.height) / UNITS_PER_PIXEL))
                .filter(|_| look.width_basis == 4 && look.height_basis == 4).unwrap_or((bounds.width, bounds.height));
            let bounds = Rect {
                x: bounds.x + (bounds.width - frame.0) / 2.0, y: bounds.y + (bounds.height - frame.1) / 2.0,
                width: frame.0, height: frame.1,
            };
            items.push((*object, bounds, look));
        }
        let spread = matches!(how, ObjectAlignment::SpreadAcross | ObjectAlignment::SpreadDown);
        if items.len() < if spread { 3 } else { 2 } {
            return Err(InvalidRange);
        }
        let left = items.iter().map(|item| item.1.x).fold(f64::MAX, f64::min);
        let top = items.iter().map(|item| item.1.y).fold(f64::MAX, f64::min);
        let right = items.iter().map(|item| item.1.x + item.1.width).fold(f64::MIN, f64::max);
        let bottom = items.iter().map(|item| item.1.y + item.1.height).fold(f64::MIN, f64::max);
        let mut moves = vec![(0.0_f64, 0.0_f64); items.len()];
        if spread {
            let across = how == ObjectAlignment::SpreadAcross;
            let start = |bounds: &Rect| if across { bounds.x } else { bounds.y };
            let length = |bounds: &Rect| if across { bounds.width } else { bounds.height };
            let mut order: Vec<usize> = (0..items.len()).collect();
            order.sort_by(|a, b| start(&items[*a].1).total_cmp(&start(&items[*b].1)));
            let whole = if across { right - left } else { bottom - top };
            let gap = (whole - items.iter().map(|item| length(&item.1)).sum::<f64>()) / (items.len() - 1) as f64;
            let mut at = if across { left } else { top };
            for index in order {
                let shift = at - start(&items[index].1);
                moves[index] = if across { (shift, 0.0) } else { (0.0, shift) };
                at += length(&items[index].1) + gap;
            }
        } else {
            for (shift, (_, bounds, _)) in moves.iter_mut().zip(&items) {
                *shift = match how {
                    ObjectAlignment::Left => (left - bounds.x, 0.0),
                    ObjectAlignment::Center => ((left + right - bounds.width) / 2.0 - bounds.x, 0.0),
                    ObjectAlignment::Right => (right - bounds.width - bounds.x, 0.0),
                    ObjectAlignment::Top => (0.0, top - bounds.y),
                    ObjectAlignment::Middle => (0.0, (top + bottom - bounds.height) / 2.0 - bounds.y),
                    _ => (0.0, bottom - bounds.height - bounds.y),
                };
            }
        }
        let looks: Vec<(BodyObjectAddress, ObjectLook)> = items.into_iter().zip(moves).map(|((object, _, mut look), (dx, dy))| {
            // An offset from the right or the bottom edge grows the other way.
            let units = |shift: f64, align: u8| (shift * UNITS_PER_PIXEL).round() as i32 * if matches!(align, 2 | 4) { -1 } else { 1 };
            look.horz_offset = look.horz_offset.saturating_add(units(dx, look.horz_align));
            look.vert_offset = look.vert_offset.saturating_add(units(dy, look.vert_align));
            (object, look)
        }).collect();
        self.set_object_looks(&looks)
    }

    fn equation_bounds(&self, page: u32, object: BodyObjectAddress) -> Option<Rect> {
        self.project_page(page, true).ok()?.equations.into_iter().find(|equation| equation.owner == object).map(|equation| equation.bounds)
    }

    /// 도형에 글자 넣기: the drawing object at `object` takes an empty text box, in the paragraph and
    /// character shape of its anchor.
    pub(crate) fn add_shape_text_box(&mut self, object: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let host = path_paragraph(&self.core, &object.path()).ok_or(InvalidRange)?;
        let kind = object_control(&self.core, object).and_then(parts).map(|parts| parts.kind).ok_or(InvalidRange)?;
        if !matches!(kind, ObjectKind::Rectangle | ObjectKind::Ellipse | ObjectKind::Polygon | ObjectKind::Curve | ObjectKind::Arc) {
            return Err(UnsupportedContent);
        }
        if drawing_at(&self.core, object).is_some_and(|drawing| drawing.text_box.is_some()) {
            return Ok(edited(object, false));
        }
        let mut line = Paragraph::new_empty();
        line.para_shape_id = host.para_shape_id;
        line.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: host.char_shapes.first().map_or(0, |shape| shape.char_shape_id) }];
        self.atomic_edit(|core| {
            let drawing = drawing_at_mut(core, object).ok_or(EditFailed)?;
            drawing.shape_attr.flip |= TEXT_BOX_FLAG;
            drawing.text_box = Some(TextBox {
                list_attr: 0x20,
                vertical_align: VerticalAlign::Center,
                margin_left: 283,
                margin_right: 283,
                margin_top: 283,
                margin_bottom: 283,
                max_width: drawing.shape_attr.current_width,
                raw_list_header_extra: vec![0; 13],
                paragraphs: vec![line],
                ..TextBox::default()
            });
            relayout(core, object, true)
        })?;
        Ok(edited(object, true))
    }

    /// 글상자 속성 없애기: the box and its text go; the shape stays. Links to and from it go too.
    pub(crate) fn remove_shape_text_box(&mut self, object: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        if drawing_at(&self.core, object).ok_or(InvalidRange)?.text_box.is_none() {
            return Ok(edited(object, false));
        }
        self.atomic_edit(|core| {
            unlink(core, object);
            let drawing = drawing_at_mut(core, object).ok_or(EditFailed)?;
            drawing.text_box = None;
            drawing.shape_attr.flip &= !TEXT_BOX_FLAG;
            relayout(core, object, false)
        })?;
        Ok(edited(object, true))
    }

    /// 글상자 연결: the text of `from` goes on in `to`, an empty text box of the same section that is
    /// linked to nothing yet.
    pub(crate) fn link_text_boxes(&mut self, from: BodyObjectAddress, to: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let text_box = |object| drawing_at(&self.core, object).and_then(|drawing| drawing.text_box.as_ref()).ok_or(InvalidRange);
        let (source, target) = (text_box(from)?, text_box(to)?);
        // Hangul links boxes that stand in the body.
        if from.is_inner() || to.is_inner() || from == to || from.anchor.section != to.anchor.section || !is_empty(target) || target.link() != (0, 0) || source.link().1 != 0 {
            return Err(UnsupportedContent);
        }
        let used = linked_boxes(&self.core, from.anchor.section).iter().flat_map(|(_, (own, next))| [*own, *next]).max().unwrap_or(0);
        let own = match source.link().0 {
            0 => used.checked_add(1).ok_or(EditFailed)?,
            own => own,
        };
        let next = used.max(own).checked_add(1).ok_or(EditFailed)?;
        self.atomic_edit(|core| {
            for (object, link) in [(from, (own, next)), (to, (next, 0))] {
                drawing_at_mut(core, object).and_then(|drawing| drawing.text_box.as_mut()).ok_or(EditFailed)?.set_link(link.0, link.1);
            }
            relayout(core, from, false)
        })?;
        Ok(edited(from, true))
    }

    /// 글상자 연결 끊기: the text of `object` no longer goes on in the next box.
    pub(crate) fn unlink_text_box(&mut self, object: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let (own, next) = drawing_at(&self.core, object).and_then(|drawing| drawing.text_box.as_ref()).ok_or(InvalidRange)?.link();
        if next == 0 {
            return Ok(edited(object, false));
        }
        let boxes = linked_boxes(&self.core, object.anchor.section);
        self.atomic_edit(|core| {
            let mut set = |object, link: (u32, u32)| {
                drawing_at_mut(core, object).and_then(|drawing| drawing.text_box.as_mut()).map(|text_box| text_box.set_link(link.0, link.1)).ok_or(EditFailed)
            };
            let linked_before = boxes.iter().any(|(_, link)| link.1 == own && own != 0);
            set(object, (if linked_before { own } else { 0 }, 0))?;
            if let Some((other, link)) = boxes.iter().find(|(_, link)| link.0 == next) {
                set(*other, (if link.1 == 0 { 0 } else { link.0 }, link.1))?;
            }
            relayout(core, object, false)
        })?;
        Ok(edited(object, true))
    }

    /// The 이전 글상자 and 다음 글상자 the box at `object` is linked to.
    pub(crate) fn linked_text_boxes(&self, object: BodyObjectAddress) -> (Option<BodyObjectAddress>, Option<BodyObjectAddress>) {
        let Some((own, next)) = drawing_at(&self.core, object).and_then(|drawing| drawing.text_box.as_ref()).map(TextBox::link) else {
            return (None, None);
        };
        let boxes = linked_boxes(&self.core, object.anchor.section);
        let find = |matches: &dyn Fn((u32, u32)) -> bool| boxes.iter().find(|(other, link)| *other != object && matches(*link)).map(|(other, _)| *other);
        (
            if own == 0 { None } else { find(&|link| link.1 == own) },
            if next == 0 { None } else { find(&|link| link.0 == next) },
        )
    }
}

/// The linked text boxes directly in a section's paragraphs, with their own and next numbers.
fn linked_boxes(core: &DocumentCore, section: usize) -> Vec<(BodyObjectAddress, (u32, u32))> {
    let Some(host) = core.document().sections.get(section) else { return Vec::new() };
    let mut boxes = Vec::new();
    for (paragraph, host) in host.paragraphs.iter().enumerate() {
        for (control, item) in host.controls.iter().enumerate() {
            let Control::Shape(shape) = item else { continue };
            let link = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()).map_or((0, 0), TextBox::link);
            if link != (0, 0) {
                boxes.push((BodyObjectAddress { anchor: crate::BodyParagraph { section, paragraph }, control }, link));
            }
        }
    }
    boxes
}

/// Takes a box out of its chain: the box before it goes on in the box after it.
fn unlink(core: &mut DocumentCore, object: BodyObjectAddress) {
    let Some((own, next)) = drawing_at(core, object).and_then(|drawing| drawing.text_box.as_ref()).map(TextBox::link) else { return };
    if own == 0 {
        return;
    }
    let before = linked_boxes(core, object.anchor.section).into_iter().find(|(_, link)| link.1 == own);
    if let Some((before, (first, _))) = before {
        if let Some(text_box) = drawing_at_mut(core, before).and_then(|drawing| drawing.text_box.as_mut()) {
            text_box.set_link(first, next);
        }
    }
}
