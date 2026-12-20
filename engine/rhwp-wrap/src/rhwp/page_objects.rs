//! Every object on a page with its way down from the body, and what each drawing object paints.
//!
//! The editing view paints text, tables and plain pictures itself. All other drawing (equations,
//! charts, groups, text art, shapes with any line, fill, shadow or rotation, pictures in cells,
//! headers and master pages) comes from the engine's own drawing, as the print preview has it.
use std::sync::Arc;

use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::ShapeObject;
use ::rhwp::renderer::layout::CellContext;
use ::rhwp::renderer::object_ink;
use ::rhwp::renderer::render_tree::{ControlCode, RenderNode, RenderNodeType, ShapeTransform};

use super::{intersect_rects, page_rect, DocumentCore, EngineDocument};
use crate::{BodyObjectAddress, BodyParagraph, ObjectPath, ObjectStep, PageDrawing, PageObject, PageObjectKind, Rect};

const MAX_DRAWINGS: usize = 1024;

/// The paragraphs a control holds: a cell's, or a text box's or note's with `cell` 0.
pub(super) fn held_paragraphs(control: &Control, cell: usize) -> Option<&Vec<Paragraph>> {
    match control {
        Control::Table(table) => Some(&table.cells.get(cell)?.paragraphs),
        Control::Shape(shape) => Some(&shape.drawing()?.text_box.as_ref()?.paragraphs),
        Control::Footnote(note) => Some(&note.paragraphs),
        Control::Endnote(note) => Some(&note.paragraphs),
        Control::Header(story) => Some(&story.paragraphs),
        Control::Footer(story) => Some(&story.paragraphs),
        _ => None,
    }
}

/// The paragraph an object at `path` hangs from.
pub(super) fn path_paragraph<'a>(core: &'a DocumentCore, path: &ObjectPath) -> Option<&'a Paragraph> {
    let mut paragraph = core.document().sections.get(path.section)?.paragraphs.get(path.paragraph)?;
    for step in &path.steps {
        paragraph = held_paragraphs(paragraph.controls.get(step.control)?, step.cell)?.get(step.paragraph)?;
    }
    Some(paragraph)
}

pub(super) fn path_control<'a>(core: &'a DocumentCore, path: &ObjectPath) -> Option<&'a Control> {
    path_paragraph(core, path)?.controls.get(path.control)
}

fn holds_chart(core: &DocumentCore, ole: &::rhwp::model::shape::OleShape) -> bool {
    ole.chart_id_ref.is_some() || usize::try_from(ole.bin_data_id).ok().and_then(|id| id.checked_sub(1))
        .and_then(|index| core.document().bin_data_content.get(index))
        .and_then(|asset| asset.data.load_limited(32 * 1024 * 1024))
        .and_then(|bytes| ::rhwp::parser::ole_container::parse_ole_container(&bytes))
        .is_some_and(|container| container.has_ooxml_chart() || super::legacy_chart::holds_legacy_chart(&container))
}

fn kind_of(core: &DocumentCore, control: &Control) -> Option<PageObjectKind> {
    Some(match control {
        Control::Table(_) => PageObjectKind::Table,
        Control::Picture(_) => PageObjectKind::Picture,
        Control::Equation(_) => PageObjectKind::Equation,
        Control::Form(_) => PageObjectKind::Form,
        Control::Shape(shape) => match shape.as_ref() {
            ShapeObject::Group(_) => PageObjectKind::Group,
            ShapeObject::Chart(_) => PageObjectKind::Chart,
            ShapeObject::Ole(ole) if holds_chart(core, ole) => PageObjectKind::Chart,
            ShapeObject::Ole(_) => PageObjectKind::Ole,
            ShapeObject::Picture(_) => PageObjectKind::Picture,
            ShapeObject::Rectangle(rectangle) if rectangle.text_art.is_some() => PageObjectKind::TextArt,
            other if other.drawing().is_some_and(|drawing| drawing.text_box.is_some()) => PageObjectKind::TextBox,
            ShapeObject::Rectangle(_) => PageObjectKind::Rectangle,
            _ => PageObjectKind::Shape,
        },
        _ => return None,
    })
}

fn transform_of(node: &RenderNode) -> ShapeTransform {
    match &node.node_type {
        RenderNodeType::Rectangle(item) => item.transform,
        RenderNodeType::Ellipse(item) => item.transform,
        RenderNodeType::Path(item) => item.transform,
        RenderNodeType::Line(item) => item.transform,
        RenderNodeType::Image(item) => item.transform,
        _ => ShapeTransform::default(),
    }
}

/// Whether the node is painted as a drawing object here rather than by the page's own text,
/// table, border and background items.
fn is_drawing(node: &RenderNode) -> bool {
    match &node.node_type {
        RenderNodeType::Rectangle(item) => item.section_index.is_some() || node.layer.is_some()
            || matches!(node.control_code, ControlCode::Rectangle(_)) || item.corner_radius > 0.0
            || item.gradient.is_some() || item.transform.has_transform(),
        // Slanted lines without a control are the diagonals of cells.
        RenderNodeType::Line(item) => item.section_index.is_some() || node.layer.is_some()
            || item.transform.has_transform() || (item.x1 != item.x2 && item.y1 != item.y2),
        RenderNodeType::Image(image) => !image.bullet,
        RenderNodeType::Ellipse(_) | RenderNodeType::Path(_) | RenderNodeType::Group(_)
        | RenderNodeType::Equation(_) | RenderNodeType::RawSvg(_) | RenderNodeType::Placeholder(_) => true,
        _ => false,
    }
}

fn holds_text(node: &RenderNode) -> bool {
    matches!(node.node_type, RenderNodeType::TextRun(_)) || node.children.iter().any(holds_text)
}

/// Whether the drawing object at `node` paints its own text, because the text turns with it.
pub(super) fn paints_text(node: &RenderNode) -> bool {
    is_drawing(node) && turned_text(node)
}

fn turned_text(node: &RenderNode) -> bool {
    (transform_of(node).has_transform() && holds_text(node)) || node.children.iter().any(turned_text)
}

/// The box a turned shape takes on the page.
fn outer_bounds(node: &RenderNode) -> Rect {
    let frame = page_rect(node.bbox);
    if let RenderNodeType::Line(line) = &node.node_type {
        let (left, top) = (line.x1.min(line.x2), line.y1.min(line.y2));
        return Rect { x: left, y: top, width: (line.x1 - line.x2).abs().max(1.0), height: (line.y1 - line.y2).abs().max(1.0) };
    }
    let turn = transform_of(node).rotation;
    if turn.rem_euclid(360.0) == 0.0 {
        return frame;
    }
    let (sin, cos) = turn.to_radians().sin_cos();
    let width = frame.width * cos.abs() + frame.height * sin.abs();
    let height = frame.width * sin.abs() + frame.height * cos.abs();
    Rect {
        x: frame.x + (frame.width - width) / 2.0, y: frame.y + (frame.height - height) / 2.0, width, height,
    }
}

#[derive(Clone, Default)]
struct Place {
    /// The way down to the innermost table, text box or note, when the walk is inside one.
    path: Option<(usize, usize, Vec<ObjectStep>)>,
    clip: Option<Rect>,
    /// In a header, footer or master page: painted, but not an object of the page.
    fixed: bool,
    note: bool,
    /// Inside an object that is already painted whole.
    painted: bool,
}

struct Walk<'a> {
    core: &'a DocumentCore,
    size: (f64, f64),
    /// Body pictures the page paints itself, and OLE objects it has a picture of.
    pictures: Vec<BodyObjectAddress>,
    drawings: Vec<PageDrawing>,
    objects: Vec<PageObject>,
    /// Only the objects are wanted, not what they paint.
    list_only: bool,
    /// The text boxes met, when they are what is asked for: nothing is painted then.
    boxes: Option<Vec<DrawnTextBox>>,
    /// What the groups hold, when only objects are wanted.
    leaves: Vec<GroupLeaf>,
}

/// A drawing object in a group: the group, its number among the group's drawing objects counted
/// down through the groups in it ([`leaf_of`]), and its box.
pub(super) type GroupLeaf = (BodyObjectAddress, usize, Rect);

/// How many drawing objects that are no groups `shape` holds or is.
fn leaf_count(shape: &ShapeObject) -> usize {
    match shape {
        ShapeObject::Group(group) => group.children.iter().map(leaf_count).sum(),
        _ => 1,
    }
}

/// Drawing object `leaf` of the group `shape`.
pub(super) fn leaf_of(shape: &ShapeObject, leaf: usize) -> Option<&ShapeObject> {
    let ShapeObject::Group(group) = shape else { return (leaf == 0).then_some(shape) };
    let mut left = leaf;
    for child in &group.children {
        let count = leaf_count(child);
        if left < count {
            return leaf_of(child, left);
        }
        left -= count;
    }
    None
}

pub(super) fn leaf_of_mut(shape: &mut ShapeObject, leaf: usize) -> Option<&mut ShapeObject> {
    if !matches!(shape, ShapeObject::Group(_)) {
        return (leaf == 0).then_some(shape);
    }
    let ShapeObject::Group(group) = shape else { return None };
    let mut left = leaf;
    for child in &mut group.children {
        let count = leaf_count(child);
        if left < count {
            return leaf_of_mut(child, left);
        }
        left -= count;
    }
    None
}

/// Where the node of the group `shape` draws what it holds; lines are left out.
fn leaf_places(node: &RenderNode, shape: &ShapeObject, first: usize, found: &mut Vec<(usize, Rect)>) {
    let ShapeObject::Group(group) = shape else { return };
    for drawn in &node.children {
        let Some((index, child)) = drawn.group_child.and_then(|index| Some((index, group.children.get(index)?))) else { continue };
        let leaf = first + group.children[..index].iter().map(leaf_count).sum::<usize>();
        match child {
            ShapeObject::Group(_) => leaf_places(drawn, child, leaf, found),
            ShapeObject::Line(_) => {}
            _ => {
                let bounds = outer_bounds(drawn);
                match found.iter_mut().find(|(known, _)| *known == leaf) {
                    Some((_, known)) => *known = union(Some(*known), bounds),
                    None => found.push((leaf, bounds)),
                }
            }
        }
    }
}

/// A text box on a page: the way to it, the children down to it when it is in a group, its own
/// frame before it is turned, the turn in degrees and the box its lines take.
pub(super) struct DrawnTextBox {
    pub(super) path: ObjectPath,
    pub(super) children: Vec<usize>,
    pub(super) frame: Rect,
    pub(super) turn: f64,
    pub(super) lines: Option<Rect>,
}

fn union(a: Option<Rect>, b: Rect) -> Rect {
    let Some(a) = a else { return b };
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, width: (a.x + a.width).max(b.x + b.width) - x, height: (a.y + a.height).max(b.y + b.height) - y }
}

/// The text boxes the node of the object at `path` draws: its own, or those of a group's children.
fn collect_boxes(node: &RenderNode, path: &ObjectPath, children: &[usize], found: &mut Vec<DrawnTextBox>) {
    if matches!(node.node_type, RenderNodeType::Group(_)) {
        for child in &node.children {
            if let Some(index) = child.group_child {
                let mut children = children.to_vec();
                children.push(index);
                collect_boxes(child, path, &children, found);
            }
        }
        return;
    }
    let Some(text) = node.children.iter().find(|child| matches!(child.node_type, RenderNodeType::TextBox)) else { return };
    let lines = text.children.iter()
        .filter(|line| matches!(line.node_type, RenderNodeType::TextLine(_) | RenderNodeType::TextRun(_)))
        .fold(None, |all, line| Some(union(all, page_rect(line.bbox))));
    found.push(DrawnTextBox {
        path: path.clone(), children: children.to_vec(), frame: page_rect(node.bbox),
        turn: f64::from(transform_of(node).rotation), lines,
    });
}

fn steps_of(context: &CellContext) -> Vec<ObjectStep> {
    context.path.iter().map(|entry| ObjectStep {
        control: entry.control_index, cell: entry.cell_index, paragraph: entry.cell_para_index,
    }).collect()
}

impl Walk<'_> {
    fn children(&mut self, node: &RenderNode, place: &Place) {
        if object_ink::reorders_children(node) {
            let mut ordered: Vec<&RenderNode> = node.children.iter().collect();
            ordered.sort_by_key(|child| object_ink::paint_order(child));
            for child in ordered {
                self.node(child, place);
            }
        } else {
            for child in &node.children {
                self.node(child, place);
            }
        }
    }

    fn node(&mut self, node: &RenderNode, place: &Place) {
        if !node.visible || node.editor_only {
            return;
        }
        let mut inside = place.clone();
        match &node.node_type {
            RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage => inside.fixed = true,
            RenderNodeType::FootnoteArea => inside.note = true,
            RenderNodeType::Body { clip_rect: Some(clip) } => inside.clip = Some(page_rect(*clip)),
            RenderNodeType::Table(table) => {
                let outer = match (&table.cell_context, &place.path) {
                    (Some(context), _) => table.section_index.map(|section| (section, context.parent_para_index, steps_of(context))),
                    (None, Some(path)) => Some(path.clone()),
                    (None, None) => table.section_index.zip(table.para_index).map(|(section, paragraph)| (section, paragraph, Vec::new())),
                };
                if let (Some((section, paragraph, steps)), Some(control)) = (outer, table.control_index) {
                    let path = ObjectPath { section, paragraph, steps: steps.clone(), control };
                    if !place.fixed && matches!(path_control(self.core, &path), Some(Control::Table(_))) {
                        self.list(path, PageObjectKind::Table, page_rect(node.bbox));
                    }
                    let mut steps = steps;
                    steps.push(ObjectStep { control, cell: 0, paragraph: 0 });
                    inside.path = Some((section, paragraph, steps));
                }
            }
            RenderNodeType::TableCell(cell) => {
                if let Some((step, index)) = inside.path.as_mut().and_then(|(_, _, steps)| steps.last_mut()).zip(cell.model_cell_index) {
                    step.cell = index as usize;
                }
                if cell.clip {
                    let cell = page_rect(node.bbox);
                    inside.clip = Some(match place.clip {
                        Some(clip) => intersect_rects(clip, cell).unwrap_or(Rect { width: 0.0, height: 0.0, ..cell }),
                        None => cell,
                    });
                }
            }
            RenderNodeType::FormObject(form) => {
                let path = match form.cell_location {
                    Some((paragraph, control, cell, inner)) => ObjectPath {
                        section: form.section_index, paragraph,
                        steps: vec![ObjectStep { control, cell, paragraph: inner }], control: form.control_index,
                    },
                    None => ObjectPath {
                        section: form.section_index, paragraph: form.para_index, steps: Vec::new(), control: form.control_index,
                    },
                };
                if !place.fixed && matches!(path_control(self.core, &path), Some(Control::Form(_))) {
                    self.list(path, PageObjectKind::Form, page_rect(node.bbox));
                }
            }
            _ if is_drawing(node) => {
                let found = (!place.fixed).then(|| self.address(node, place)).flatten();
                if let (Some(boxes), Some((path, _))) = (self.boxes.as_mut(), found.as_ref()) {
                    collect_boxes(node, path, &[], boxes);
                    inside.painted = true;
                } else if !place.painted {
                    self.paint(node, place, found.as_ref().map(|(path, kind)| (path, *kind)));
                    inside.painted = true;
                }
                if let Some((path, kind)) = found {
                    // A group is one object: what it holds is not chosen apart from it.
                    if kind == PageObjectKind::Group {
                        if let Some(Control::Shape(shape)) = path_control(self.core, &path).filter(|_| self.list_only) {
                            let mut found = Vec::new();
                            leaf_places(node, shape, 0, &mut found);
                            self.leaves.extend(found.into_iter().map(|(leaf, bounds)| (path.address(), leaf, bounds)));
                        }
                        self.list(path, kind, outer_bounds(node));
                        return;
                    }
                    let mut steps = path.steps.clone();
                    steps.push(ObjectStep { control: path.control, cell: 0, paragraph: 0 });
                    inside.path = Some((path.section, path.paragraph, steps));
                    self.list(path, kind, outer_bounds(node));
                } else if matches!(node.node_type, RenderNodeType::Group(_)) {
                    return;
                }
            }
            _ => {}
        }
        self.children(node, &inside);
    }

    fn list(&mut self, path: ObjectPath, kind: PageObjectKind, bounds: Rect) {
        let room = self.objects.len() < MAX_DRAWINGS;
        match self.objects.iter_mut().find(|object| object.path == path) {
            Some(object) => {
                let known = object.bounds;
                let (x, y) = (known.x.min(bounds.x), known.y.min(bounds.y));
                object.bounds = Rect {
                    x, y,
                    width: (known.x + known.width).max(bounds.x + bounds.width) - x,
                    height: (known.y + known.height).max(bounds.y + bounds.height) - y,
                };
            }
            None if room => self.objects.push(PageObject { owner: path.address(), path, kind, bounds }),
            None => {}
        }
    }

    fn paint(&mut self, node: &RenderNode, place: &Place, object: Option<(&ObjectPath, PageObjectKind)>) {
        if self.list_only || self.drawings.len() >= MAX_DRAWINGS {
            return;
        }
        let owner = object.and_then(|(path, _)| path.body_owner());
        let native = matches!(node.node_type, RenderNodeType::Image(_))
            && owner.is_some_and(|owner| self.pictures.contains(&owner));
        let ink = if native {
            Arc::new(Vec::new())
        } else {
            match object_ink::object_ink(node, self.size, paints_text(node)) {
                Some(ink) => crate::ink::shared(&ink),
                None => return,
            }
        };
        self.drawings.push(PageDrawing {
            owner,
            plane: if place.fixed { 0 } else {
                match object_ink::paint_order(node).0 { 0..=2 => 0, 4.. => 2, _ => 1 }
            },
            clip: place.clip,
            bounds: outer_bounds(node),
            picture: matches!(node.node_type, RenderNodeType::Image(_)),
            native,
            ink,
        });
    }

    /// The drawing node's object and kind.
    fn address(&self, node: &RenderNode, place: &Place) -> Option<(ObjectPath, PageObjectKind)> {
        let (section, paragraph, control, inner, context) = match &node.node_type {
            RenderNodeType::Equation(item) => return self.equation(item, place),
            RenderNodeType::Image(item) => (item.section_index?, item.para_index?, item.control_index?, item.cell_para_index, item.cell_context.as_ref()),
            RenderNodeType::Rectangle(item) => (item.section_index?, item.para_index?, item.control_index?, item.cell_para_index, None),
            RenderNodeType::Ellipse(item) => (item.section_index?, item.para_index?, item.control_index?, item.cell_para_index, None),
            RenderNodeType::Path(item) => (item.section_index?, item.para_index?, item.control_index?, item.cell_para_index, None),
            RenderNodeType::Line(item) => (item.section_index?, item.para_index?, item.control_index?, item.cell_para_index, None),
            RenderNodeType::Group(item) => (item.section_index?, item.para_index?, item.control_index?, None, None),
            RenderNodeType::RawSvg(item) => {
                let at = item.control_ref.as_ref()?;
                (at.section_index, at.para_index, at.control_index, None, item.cell_context.as_ref())
            }
            RenderNodeType::Placeholder(item) => {
                let at = item.control_ref.as_ref()?;
                (at.section_index, at.para_index, at.control_index, None, item.cell_context.as_ref())
            }
            _ => return None,
        };
        let fits = |control: &Control| match &node.node_type {
            RenderNodeType::Image(_) => matches!(control, Control::Picture(_)),
            RenderNodeType::Placeholder(_) => matches!(control, Control::Picture(_) | Control::Shape(_)),
            RenderNodeType::Group(_) => matches!(control, Control::Shape(shape) if matches!(shape.as_ref(), ShapeObject::Group(_))),
            _ => matches!(control, Control::Shape(_)),
        };
        let mut tries = Vec::new();
        if let Some(context) = context {
            tries.push(ObjectPath { section, paragraph: context.parent_para_index, steps: steps_of(context), control });
        }
        if place.note && place.path.is_none() {
            // An object in a 각주/미주 says only its own paragraph and control there.
            for (section, body) in self.core.document().sections.iter().enumerate() {
                for (paragraph_index, host) in body.paragraphs.iter().enumerate() {
                    for (note, held) in host.controls.iter().enumerate() {
                        let lines = match held {
                            Control::Footnote(note) => note.paragraphs.len(),
                            Control::Endnote(note) => note.paragraphs.len(),
                            _ => continue,
                        };
                        for line in inner.into_iter().chain(std::iter::once(paragraph)).chain(0..lines).filter(|line| *line < lines) {
                            tries.push(ObjectPath {
                                section, paragraph: paragraph_index, steps: vec![ObjectStep { control: note, cell: 0, paragraph: line }], control,
                            });
                        }
                    }
                }
            }
        }
        match &place.path {
            None if place.note => {}
            None => tries.push(ObjectPath { section, paragraph, steps: Vec::new(), control }),
            Some((section, outer, steps)) => {
                // The innermost paragraph: as the node says, or the only one that fits.
                let paragraphs = ObjectPath { section: *section, paragraph: *outer, steps: steps.clone(), control }.holder(self.core)?;
                let order = inner.into_iter().chain(std::iter::once(paragraph)).chain(0..paragraphs.len());
                for index in order {
                    let mut steps = steps.clone();
                    if let Some(last) = steps.last_mut() {
                        last.paragraph = index;
                    }
                    tries.push(ObjectPath { section: *section, paragraph: *outer, steps, control });
                }
            }
        }
        let known = |path: &ObjectPath| path_control(self.core, path).is_some_and(&fits);
        let path = tries.iter().find(|path| known(path) && !self.objects.iter().any(|object| object.path == **path))
            .or_else(|| tries.iter().find(|path| known(path)))?.clone();
        let kind = kind_of(self.core, path_control(self.core, &path)?)?;
        Some((path, kind))
    }

    /// An equation in a cell, text box or note does not say its own control, so the first
    /// equation there with its script that no earlier one took is its object.
    fn equation(&self, item: &::rhwp::renderer::render_tree::EquationNode, place: &Place) -> Option<(ObjectPath, PageObjectKind)> {
        let free = |path: &ObjectPath| {
            matches!(path_control(self.core, path), Some(Control::Equation(equation)) if equation.script == item.script)
                && !self.objects.iter().any(|object| object.path == *path)
        };
        let found = |path: ObjectPath| Some((path, PageObjectKind::Equation));
        if let Some(note) = &item.note_ref {
            let path = ObjectPath {
                section: note.section_index, paragraph: note.para_index,
                steps: vec![ObjectStep { control: note.control_index, cell: 0, paragraph: note.note_para_index }],
                control: note.inner_control_index,
            };
            if free(&path) {
                return found(path);
            }
        }
        if place.note {
            for (section, body) in self.core.document().sections.iter().enumerate() {
                for (paragraph, host) in body.paragraphs.iter().enumerate() {
                    for (control, held) in host.controls.iter().enumerate() {
                        if !matches!(held, Control::Footnote(_) | Control::Endnote(_)) {
                            continue;
                        }
                        let steps = vec![ObjectStep { control, cell: 0, paragraph: 0 }];
                        if let Some(path) = self.equation_under((section, paragraph, steps), None, &free) {
                            return found(path);
                        }
                    }
                }
            }
            return None;
        }
        match &place.path {
            Some(path) => {
                let inner = item.cell_para_index.filter(|_| path.2.len() == 1);
                self.equation_under(path.clone(), inner, &free).and_then(found)
            }
            None => {
                let path = ObjectPath { section: item.section_index?, paragraph: item.para_index?, steps: Vec::new(), control: item.control_index? };
                matches!(path_control(self.core, &path), Some(Control::Equation(_))).then_some(path).and_then(found)
            }
        }
    }

    fn equation_under(
        &self, (section, paragraph, steps): (usize, usize, Vec<ObjectStep>), inner: Option<usize>, free: &dyn Fn(&ObjectPath) -> bool,
    ) -> Option<ObjectPath> {
        let base = ObjectPath { section, paragraph, steps, control: 0 };
        let count = base.holder(self.core)?.len();
        inner.into_iter().chain(0..count).find_map(|index| {
            let mut path = base.clone();
            path.steps.last_mut()?.paragraph = index;
            let controls = path_paragraph(self.core, &path)?.controls.len();
            (0..controls).find_map(|control| {
                path.control = control;
                free(&path).then(|| path.clone())
            })
        })
    }
}

impl ObjectPath {
    /// The paragraphs of the innermost cell, text box or note.
    fn holder<'a>(&self, core: &'a DocumentCore) -> Option<&'a Vec<Paragraph>> {
        let (last, outer) = self.steps.split_last()?;
        let host = ObjectPath { section: self.section, paragraph: self.paragraph, steps: outer.to_vec(), control: last.control };
        held_paragraphs(path_control(core, &host)?, last.cell)
    }

    /// The object's address when it is directly in the body.
    pub fn body_owner(&self) -> Option<BodyObjectAddress> {
        self.steps.is_empty().then_some(BodyObjectAddress {
            anchor: BodyParagraph { section: self.section, paragraph: self.paragraph }, control: self.control,
        })
    }
}

/// Fills `page.drawings` from the page's render tree; the rest of `page` is already there.
pub(super) fn collect(core: &DocumentCore, root: &RenderNode, page: &mut crate::Page) {
    let mut walk = Walk {
        core, size: (page.size.width, page.size.height),
        pictures: page.pictures.iter()
            .map(|picture| BodyObjectAddress { anchor: picture.address.anchor, control: picture.address.control }).collect(),
        drawings: Vec::new(), objects: Vec::new(), list_only: false, boxes: None, leaves: Vec::new(),
    };
    walk.node(root, &Place::default());
    page.drawings.items = walk.drawings;
    page.drawings.objects = walk.objects;
}

/// Every object of a page with its box.
pub(super) fn listed(core: &DocumentCore, root: &RenderNode) -> Vec<PageObject> {
    listed_with_leaves(core, root).0
}

/// The same, with what its groups hold.
pub(super) fn listed_with_leaves(core: &DocumentCore, root: &RenderNode) -> (Vec<PageObject>, Vec<GroupLeaf>) {
    let mut walk = Walk {
        core, size: (0.0, 0.0), pictures: Vec::new(), drawings: Vec::new(), objects: Vec::new(), list_only: true, boxes: None, leaves: Vec::new(),
    };
    walk.node(root, &Place::default());
    (walk.objects, walk.leaves)
}

/// Every text box drawn under `root`, one drawn over another after it.
pub(super) fn text_boxes(core: &DocumentCore, root: &RenderNode) -> Vec<DrawnTextBox> {
    let mut walk = Walk {
        core, size: (0.0, 0.0), pictures: Vec::new(), drawings: Vec::new(), objects: Vec::new(), list_only: false, boxes: Some(Vec::new()),
        leaves: Vec::new(),
    };
    walk.node(root, &Place::default());
    walk.boxes.unwrap_or_default()
}

impl EngineDocument {
    /// The drawing objects in the groups on page `page` and their boxes, as 연결선 ends name them.
    pub(crate) fn group_leaf_places(&self, page: u32) -> Vec<(BodyObjectAddress, usize, Rect)> {
        if page >= self.core.page_count() {
            return Vec::new();
        }
        self.core.build_page_render_tree(page).map(|tree| listed_with_leaves(&self.core, &tree.root).1).unwrap_or_default()
    }

    /// The kind of the object at `path`.
    pub(crate) fn object_kind(&self, path: &ObjectPath) -> Option<PageObjectKind> {
        kind_of(&self.core, path_control(&self.core, path)?)
    }
}
