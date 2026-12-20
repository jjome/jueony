//! The text of a 글상자 edited on a screen of its own: the box's paragraphs as a document whose body
//! stands where they stand in the box, as the 바탕쪽 and 머리말/꼬리말 screens are (`story_screens`).
//! That holds for boxes in table cells, in other boxes and in groups, for turned and vertical ones,
//! and for linked ones, whose text all belongs to the first of them.
//!
//! Hangul 2024's help (그리기 › 글상자): a box written across grows downwards with its text unless
//! 크기 고정 is on; one written down keeps its width and hides what goes past it.

use ::rhwp::model::control::Control;
use ::rhwp::model::document::{Document as Model, Section};
use ::rhwp::model::page::{BindingMethod, PageDef};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::{ShapeObject, TextBox, TextWrap};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

use super::box_links::chain_head;
use super::caption_screen;
use super::object_geometry::grow_height;
use super::page_objects::{held_paragraphs, path_control, text_boxes, DrawnTextBox};
use super::EngineDocument;
use crate::{ObjectPath, PageObjectKind, Rect, TextBoxPlace};

impl TextBoxPlace {
    pub(super) fn path(&self) -> ObjectPath {
        ObjectPath { section: self.anchor.section, paragraph: self.anchor.paragraph, steps: self.steps().to_vec(), control: self.control }
    }
}

pub(super) fn shape<'a>(model: &'a Model, place: &TextBoxPlace) -> Option<&'a ShapeObject> {
    let mut paragraph = model.sections.get(place.anchor.section)?.paragraphs.get(place.anchor.paragraph)?;
    for step in place.steps() {
        paragraph = held_paragraphs(paragraph.controls.get(step.control)?, step.cell)?.get(step.paragraph)?;
    }
    let Control::Shape(shape) = paragraph.controls.get(place.control)? else { return None };
    let mut shape = shape.as_ref();
    for &child in place.children() {
        let ShapeObject::Group(group) = shape else { return None };
        shape = group.children.get(child)?;
    }
    Some(shape)
}

fn held_paragraphs_mut(control: &mut Control, cell: usize) -> Option<&mut Vec<Paragraph>> {
    match control {
        Control::Table(table) => Some(&mut table.cells.get_mut(cell)?.paragraphs),
        Control::Shape(shape) => Some(&mut shape.drawing_mut()?.text_box.as_mut()?.paragraphs),
        Control::Footnote(note) => Some(&mut note.paragraphs),
        Control::Endnote(note) => Some(&mut note.paragraphs),
        Control::Header(story) => Some(&mut story.paragraphs),
        Control::Footer(story) => Some(&mut story.paragraphs),
        _ => None,
    }
}

pub(super) fn shape_mut<'a>(model: &'a mut Model, place: &TextBoxPlace) -> Option<&'a mut ShapeObject> {
    let mut paragraph = model.sections.get_mut(place.anchor.section)?.paragraphs.get_mut(place.anchor.paragraph)?;
    for step in place.steps() {
        paragraph = held_paragraphs_mut(paragraph.controls.get_mut(step.control)?, step.cell)?.get_mut(step.paragraph)?;
    }
    let Control::Shape(shape) = paragraph.controls.get_mut(place.control)? else { return None };
    let mut shape = shape.as_mut();
    for &child in place.children() {
        let ShapeObject::Group(group) = shape else { return None };
        shape = group.children.get_mut(child)?;
    }
    Some(shape)
}

pub(super) fn box_in(shape: &ShapeObject) -> Option<&TextBox> {
    shape.drawing()?.text_box.as_ref()
}

/// Goes down to the first box of a group, its children's numbers in `children`; a box is its own.
pub(super) fn first_box(shape: &ShapeObject, children: &mut Vec<usize>) -> bool {
    if let ShapeObject::Group(group) = shape {
        return group.children.iter().enumerate().any(|(index, child)| {
            children.push(index);
            let found = first_box(child, children);
            if !found {
                children.pop();
            }
            found
        });
    }
    box_in(shape).is_some()
}

pub(super) fn paragraphs<'a>(model: &'a Model, place: &TextBoxPlace) -> Option<&'a Vec<Paragraph>> {
    if place.is_caption() {
        return caption_screen::paragraphs(model, place);
    }
    box_in(shape(model, &chain_head(model, *place))?).map(|text_box| &text_box.paragraphs)
}

pub(super) fn paragraphs_mut<'a>(model: &'a mut Model, place: &TextBoxPlace) -> Option<&'a mut Vec<Paragraph>> {
    if place.is_caption() {
        return caption_screen::paragraphs_mut(model, place);
    }
    let head = chain_head(model, *place);
    shape_mut(model, &head)?.drawing_mut()?.text_box.as_mut().map(|text_box| &mut text_box.paragraphs)
}

/// The box's 글자 방향: 0 가로쓰기, 1 영문 눕힘, 2 영문 세움.
fn direction(text_box: &TextBox) -> u8 {
    match text_box.list_attr & 0x07 {
        0 => 0,
        1 if text_box.vertical_all => 2,
        1 => 1,
        _ => 2,
    }
}

/// Where a drawn box stands on its page, for its screen.
pub(super) struct BoxArea {
    pub(super) area: [u32; 4],
    pub(super) frame: [i32; 4],
    pub(super) turn: i32,
}

pub(super) fn units(pixels: f64) -> i32 {
    (pixels * 75.0).round() as i32
}

fn over_body_text(node: &RenderNode, x: f64, y: f64) -> bool {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        let bounds = node.bbox;
        return run.cell_context.is_none() && !run.text.trim().is_empty() && x >= bounds.x && x < bounds.x + bounds.width
            && y >= bounds.y && y < bounds.y + bounds.height;
    }
    node.children.iter().any(|child| over_body_text(child, x, y))
}

impl EngineDocument {
    pub(super) fn drawn_text_boxes(&self, page: u32) -> Vec<DrawnTextBox> {
        if page >= self.core.page_count() {
            return Vec::new();
        }
        self.core.build_page_render_tree(page).map(|tree| text_boxes(&self.core, &tree.root)).unwrap_or_default()
    }

    /// The box at `place` drawn on page `page`.
    fn drawn_text_box(&self, place: &TextBoxPlace, page: u32) -> Option<DrawnTextBox> {
        let path = place.path();
        self.drawn_text_boxes(page).into_iter().find(|item| item.path == path && item.children == place.children())
    }

    pub(super) fn text_box_on_page(&self, place: TextBoxPlace, page: u32) -> bool {
        if place.is_caption() {
            return self.captioned_object(&place, page).is_some();
        }
        self.drawn_text_box(&chain_head(self.core.document(), place), page).is_some()
    }

    pub(crate) fn text_box_at(&self, page: u32, x: f64, y: f64) -> Option<TextBoxPlace> {
        let inside = |item: &DrawnTextBox| {
            let Rect { x: left, y: top, width, height } = item.frame;
            let (dx, dy) = (x - left - width / 2.0, y - top - height / 2.0);
            let (sin, cos) = item.turn.to_radians().sin_cos();
            (dx * cos + dy * sin).abs() <= width / 2.0 && (dy * cos - dx * sin).abs() <= height / 2.0
        };
        if page >= self.core.page_count() {
            return None;
        }
        let tree = self.core.build_page_render_tree(page).ok()?;
        // Text written over a box behind it keeps the click.
        let behind = |item: &DrawnTextBox| {
            matches!(path_control(&self.core, &item.path), Some(Control::Shape(shape)) if shape.common().text_wrap == TextWrap::BehindText)
        };
        let covered = over_body_text(&tree.root, x, y);
        let found = text_boxes(&self.core, &tree.root).into_iter().rev().find(|item| inside(item) && !(covered && behind(item)))?;
        let place = TextBoxPlace::new(&found.path, &found.children)?;
        Some(chain_head(self.core.document(), place))
    }

    pub(crate) fn text_box_of(&self, path: &ObjectPath) -> Option<TextBoxPlace> {
        if !matches!(self.object_kind(path), Some(PageObjectKind::TextBox | PageObjectKind::Group)) {
            return None;
        }
        let Control::Shape(shape) = path_control(&self.core, path)? else { return None };
        let mut children = Vec::new();
        if !first_box(shape, &mut children) {
            return None;
        }
        TextBoxPlace::new(path, &children).map(|place| chain_head(self.core.document(), place))
    }

    /// Whether the box may be edited: 개체 보호하기 keeps the text of an object, and of a group
    /// around it, as it is.
    pub(super) fn text_box_locked(&self, place: TextBoxPlace) -> bool {
        let place = chain_head(self.core.document(), place);
        let path = place.path();
        (0..=path.steps.len()).any(|depth| {
            let outer = match path.steps.get(depth) {
                Some(step) => ObjectPath { steps: path.steps[..depth].to_vec(), control: step.control, ..path.clone() },
                None => path.clone(),
            };
            match path_control(&self.core, &outer) {
                Some(Control::Shape(shape)) => shape.common().locked,
                Some(Control::Table(table)) => table.common.locked,
                Some(Control::Picture(picture)) => picture.common.locked,
                Some(Control::Equation(equation)) => equation.common.locked,
                _ => false,
            }
        })
    }

    /// Where the lines of the box at `place` run on page `page`, and its turned frame.
    pub(super) fn text_box_area(&self, place: TextBoxPlace, page: u32, (paper_width, paper_height): (u32, u32)) -> Option<BoxArea> {
        if place.is_caption() {
            return self.caption_area(&place, page, (paper_width, paper_height));
        }
        let place = chain_head(self.core.document(), place);
        let drawn = self.drawn_text_box(&place, page)?;
        let text_box = box_in(shape(self.core.document(), &place)?)?;
        let frame = [
            units(drawn.frame.x), units(drawn.frame.y), units(drawn.frame.x + drawn.frame.width), units(drawn.frame.y + drawn.frame.height),
        ];
        let mut area = [
            frame[0] + i32::from(text_box.margin_left), frame[1] + i32::from(text_box.margin_top),
            frame[2] - i32::from(text_box.margin_right), frame[3] - i32::from(text_box.margin_bottom),
        ];
        // 세로 정렬: the lines start where they stand now.
        if let Some(lines) = drawn.lines {
            if direction(text_box) == 0 {
                area[1] = area[1].max(units(lines.y));
            } else {
                area[2] = area[2].min(units(lines.x + lines.width)).max(area[0] + 1);
            }
        }
        // A box partly off the paper is edited beside its edge.
        let (paper_width, paper_height) = (paper_width as i32, paper_height as i32);
        let width = (area[2] - area[0]).clamp(1, paper_width);
        let height = (area[3] - area[1]).clamp(1, paper_height);
        let left = area[0].clamp(0, paper_width - width);
        let top = area[1].clamp(0, paper_height - height);
        Some(BoxArea {
            area: [left, top, left + width, top + height].map(|value| value as u32), frame, turn: (drawn.turn * 100.0).round() as i32,
        })
    }

    /// Makes `page` the paper of the box's screen: its body is `area`, open downwards (leftwards
    /// for vertical lines) to the paper's end. Gives the 글자 방향 of the section.
    pub(super) fn text_box_paper(&self, place: TextBoxPlace, page: &mut PageDef, area: [u32; 4], (width, height): (u32, u32)) -> u8 {
        let place = chain_head(self.core.document(), place);
        let direction = shape(self.core.document(), &place).filter(|_| !place.is_caption()).and_then(box_in).map_or(0, direction);
        let [left, top, right, bottom] = area;
        if direction == 0 {
            (page.margin_left, page.margin_top) = (left, top);
            (page.margin_right, page.margin_bottom) = (width.saturating_sub(right), 0);
        } else {
            // The margins of a vertical section follow its lines: 왼쪽 여백 is where they begin, at
            // the top, and 위쪽 여백 is beside the first line, at the right.
            (page.margin_left, page.margin_right) = (top, height.saturating_sub(bottom));
            (page.margin_top, page.margin_bottom) = (width.saturating_sub(right), 0);
        }
        page.writing = direction;
        page.margin_header = 0;
        page.margin_footer = 0;
        page.margin_gutter = 0;
        page.binding = BindingMethod::SingleSided;
        page.attr &= !0x6;
        direction
    }
}

/// After the box at `place` took its paragraphs: a box written across grows with them. Gives
/// the body paragraph to lay out again and whether the box stands in its line.
pub(super) fn grow_to_text(model: &mut Model, place: TextBoxPlace) -> Option<(usize, usize, bool)> {
    if place.is_caption() {
        return None;
    }
    let place = chain_head(model, place);
    let body = place.steps().is_empty();
    let shape = shape_mut(model, &place)?;
    let (common, attr) = (shape.common(), shape.shape_attr());
    if !place.children().is_empty() || common.size_protect || attr.rotation_angle.rem_euclid(360) != 0 {
        return None;
    }
    let text_box = box_in(shape)?;
    if direction(text_box) != 0 || text_box.link() != (0, 0) {
        return None;
    }
    let end = text_box.paragraphs.iter().flat_map(|paragraph| &paragraph.line_segs)
        .map(|line| line.vertical_pos.saturating_add(line.line_height.max(line.text_height))).max()?;
    let wanted = end.saturating_add(i32::from(text_box.margin_top)).saturating_add(i32::from(text_box.margin_bottom));
    let height = if attr.current_height > 0 { attr.current_height } else { common.height };
    let wanted = u32::try_from(wanted).ok().filter(|wanted| *wanted > height)?;
    let inline = common.treat_as_char;
    grow_height(shape, wanted);
    body.then_some((place.anchor.section, place.anchor.paragraph, inline))
}

/// The size of the object whose text the screen of `place` edits.
pub(super) fn size_of(model: &Model, place: TextBoxPlace) -> Option<(u32, u32)> {
    let common = shape(model, &chain_head(model, place))?.common();
    Some((common.width, common.height))
}

/// Takes the stored records of the section a box was edited in away.
pub(super) fn forget_records(section: &mut Section) {
    section.raw_stream = None;
}
