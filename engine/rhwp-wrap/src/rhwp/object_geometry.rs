//! 마우스와 키보드로 본문 개체를 다루는 편집: 옮기기, 크기 바꾸기, 돌리기, 끌어서 그리기,
//! 다각형 점 고치기, 연결선. 모든 길이는 HWPUNIT, 자리는 종이 왼쪽 위에서 잰다.
//!
//! 엔진 패치 `…-zzzzzzi`의 `geometry.rs`가 개체를 다른 문단으로 옮기고 복사하며 다시 조판한다.

use std::collections::BTreeSet;

use ::rhwp::document_core::story_lists;
use ::rhwp::model::{
    control::Control,
    paragraph::Paragraph,
    raw_provenance::record_digest,
    shape::{
        CommonObjAttr, ConnectorControlPoint, CurveShape, HorzAlign, HorzRelTo, LineShape, LinkLineType, ShapeComponentAttr, ShapeObject, TextWrap,
        VertAlign, VertRelTo,
    },
    style::FillType,
    Point,
};
use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use ::rhwp::DocumentCore;

use super::box_links::same_list;
use super::inner_address::{object_control, object_control_mut, relayout_inner, steps_of};
use super::page_objects::{held_paragraphs, leaf_of, leaf_of_mut, listed_with_leaves};
use super::{body_paragraph, EngineDocument};
use crate::{BodyObjectAddress, BodyParagraph, CommentParagraph, EditDocumentError, ObjectPath, ObjectStep, Rect};

const UNITS_PER_PIXEL: f64 = 75.0;
/// 선이 아닌 개체의 가장 짧은 변, 1 mm.
const MIN_SIDE: u32 = 283;

/// What a body object is, as far as the pointer needs to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectKind {
    Table, Picture, Equation, Line, Connector, Rectangle, TextBox, Ellipse, Arc, Polygon, Curve, Group, Chart, Ole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectGeometry {
    pub kind: ObjectKind,
    pub width: u32,
    pub height: u32,
    /// 글자처럼 취급.
    pub inline: bool,
    /// 개체 보호하기.
    pub locked: bool,
    /// 크기 고정.
    pub size_protected: bool,
    pub rotation: i16,
    /// 글 앞으로.
    pub over_text: bool,
    /// 연결선의 종류 (0 to 8: 직선, 꺾인, 곡선 × 화살표 없음, 한쪽, 양쪽).
    pub link: Option<u8>,
}

/// A shape to draw. `points` are where the pointer went, on the paper: two ends or opposite
/// corners, or every point of a polygon, curve or free line.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnShape {
    pub kind: DrawnKind,
    pub page: u32,
    pub points: Vec<(i32, i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawnKind {
    Line,
    /// 모서리 곡률 in percent (0 a plain corner, 50 a half circle's).
    Rectangle { round: u8 },
    Ellipse,
    Arc,
    Polygon { closed: bool },
    /// 곡선 and 자유선: points close enough together to be joined by straight pieces.
    Curve,
    TextBox { vertical: bool },
    /// 연결선 (the kind as `ObjectGeometry::link`), each end on a side of an object when it has one.
    Connector { link: u8, start: Option<ConnectorEnd>, end: Option<ConnectorEnd> },
}

/// One end of a connector: the object and its side (0 위, 1 오른쪽, 2 아래, 3 왼쪽).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectorEnd {
    pub object: BodyObjectAddress,
    /// A drawing object in the group `object`, by its number as `Document::group_leaf_places`
    /// gives it.
    pub leaf: Option<usize>,
    pub side: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ObjectEdit {
    /// Moves (or with `copy` copies) the objects by the same distance to `page`. Objects that
    /// are 글자처럼 취급 go to the text place `at` instead, a byte of a paragraph anywhere.
    Move { objects: Vec<BodyObjectAddress>, dx: i32, dy: i32, page: Option<u32>, at: Option<(CommentParagraph, usize)>, copy: bool },
    /// The left and top edges move by `dx` and `dy` and the object takes a new size.
    Resize { object: BodyObjectAddress, dx: i32, dy: i32, width: u32, height: u32 },
    /// 회전각 in degrees clockwise.
    Rotate { object: BodyObjectAddress, angle: i16 },
    /// The ends of a line or connector, and what the connector's ends are fixed to.
    LineEnds { object: BodyObjectAddress, start: (i32, i32), end: (i32, i32), start_on: Option<ConnectorEnd>, end_on: Option<ConnectorEnd> },
    /// 연결선 종류 바꾸기.
    ConnectorKind { object: BodyObjectAddress, link: u8 },
    /// The points of a 다각형 or 곡선 after 다각형 편집.
    Points { object: BodyObjectAddress, points: Vec<(i32, i32)>, closed: bool },
    Draw(DrawnShape),
    /// A picture file put in a box on the paper (그림 넣기 with 마우스로 크기 지정).
    Picture { page: u32, left: i32, top: i32, width: u32, height: u32, bytes: Vec<u8> },
}

type Failure = EditDocumentError;

fn units(pixels: f64) -> i32 {
    (pixels * UNITS_PER_PIXEL).round() as i32
}

fn common_of(control: &Control) -> Option<&CommonObjAttr> {
    match control {
        Control::Table(table) => Some(&table.common),
        Control::Picture(picture) => Some(&picture.common),
        Control::Shape(shape) => Some(shape.common()),
        Control::Equation(equation) => Some(&equation.common),
        _ => None,
    }
}

fn control_at(core: &DocumentCore, object: BodyObjectAddress) -> Option<&Control> {
    object_control(core, object)
}

fn shape_mut(core: &mut DocumentCore, object: BodyObjectAddress) -> Result<&mut ShapeObject, Failure> {
    match object_control_mut(core, object) {
        Some(Control::Shape(shape)) => Ok(shape.as_mut()),
        _ => Err(Failure::UnsupportedContent),
    }
}

/// The body object a laid-out node stands for, tables, equations and OLE objects included.
fn node_object(node: &RenderNode) -> Option<BodyObjectAddress> {
    let (section, paragraph, control) = match &node.node_type {
        RenderNodeType::Table(item) if item.cell_context.is_none() => (item.section_index, item.para_index, item.control_index),
        RenderNodeType::Equation(item) if item.cell_index.is_none() && item.note_ref.is_none() =>
            (item.section_index, item.para_index, item.control_index),
        RenderNodeType::RawSvg(item) if item.cell_context.is_none() => {
            let owner = item.control_ref.as_ref()?;
            (Some(owner.section_index), Some(owner.para_index), Some(owner.control_index))
        }
        RenderNodeType::Rectangle(item) if item.cell_index.is_none() => (item.section_index, item.para_index, item.control_index),
        RenderNodeType::Ellipse(item) if item.cell_index.is_none() => (item.section_index, item.para_index, item.control_index),
        RenderNodeType::Line(item) if item.cell_index.is_none() => (item.section_index, item.para_index, item.control_index),
        RenderNodeType::Path(item) if item.cell_index.is_none() => (item.section_index, item.para_index, item.control_index),
        RenderNodeType::Image(item) if item.cell_index.is_none() => (item.section_index, item.para_index, item.control_index),
        RenderNodeType::Group(item) => (item.section_index, item.para_index, item.control_index),
        _ => return None,
    };
    Some(BodyObjectAddress { anchor: BodyParagraph { section: section?, paragraph: paragraph? }, control: control? })
}

fn collect_places(node: &RenderNode, page: u32, found: &mut Vec<(BodyObjectAddress, u32, Rect)>) {
    if matches!(node.node_type, RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage | RenderNodeType::FootnoteArea) {
        return;
    }
    if let Some(object) = node_object(node) {
        if !found.iter().any(|(known, _, _)| *known == object) {
            found.push((object, page, Rect { x: node.bbox.x, y: node.bbox.y, width: node.bbox.width, height: node.bbox.height }));
        }
        return;
    }
    for child in &node.children {
        collect_places(child, page, found);
    }
}

/// Where `object` is first laid out: its page and box.
fn place_of(core: &DocumentCore, object: BodyObjectAddress) -> Option<(u32, Rect)> {
    (0..core.page_count()).find_map(|page| {
        let tree = core.build_page_render_tree(page).ok()?;
        if object.is_inner() {
            return super::page_objects::listed(core, &tree.root).into_iter().find(|known| known.owner == object)
                .map(|known| (page, known.bounds));
        }
        let mut found = Vec::new();
        collect_places(&tree.root, page, &mut found);
        found.into_iter().find(|(known, _, _)| *known == object).map(|(_, page, place)| (page, place))
    })
}

fn body_lines(node: &RenderNode, found: &mut Vec<(f64, BodyParagraph)>) {
    if matches!(node.node_type, RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage
        | RenderNodeType::FootnoteArea | RenderNodeType::Table(_) | RenderNodeType::TextBox | RenderNodeType::Group(_))
    {
        return;
    }
    if let RenderNodeType::TextLine(line) = &node.node_type {
        if let (Some(section), Some(paragraph), None) = (line.section_index, line.para_index, &line.caption_owner) {
            found.push((node.bbox.y, BodyParagraph { section, paragraph }));
        }
        return;
    }
    for child in &node.children {
        body_lines(child, found);
    }
}

/// The body paragraph whose text line is at `y` on `page`, or the nearest one above it.
fn anchor_on_page(core: &DocumentCore, page: u32, y: f64) -> Option<BodyParagraph> {
    let tree = core.build_page_render_tree(page).ok()?;
    let mut found = Vec::new();
    body_lines(&tree.root, &mut found);
    found.retain(|(_, paragraph)| body_paragraph(core, *paragraph).is_some());
    found.iter().filter(|(top, _)| *top <= y).max_by(|a, b| a.0.total_cmp(&b.0))
        .or_else(|| found.iter().min_by(|a, b| a.0.total_cmp(&b.0)))
        .map(|(_, paragraph)| *paragraph)
        .or_else(|| {
            // A page that holds only a table or object: the paragraph holding it.
            let mut objects = Vec::new();
            collect_places(&tree.root, page, &mut objects);
            objects.first().map(|(object, _, _)| object.anchor)
        })
}

fn kind_of(control: &Control) -> Option<ObjectKind> {
    Some(match control {
        Control::Table(_) => ObjectKind::Table,
        Control::Picture(_) => ObjectKind::Picture,
        Control::Equation(_) => ObjectKind::Equation,
        Control::Shape(shape) => match shape.as_ref() {
            ShapeObject::Line(line) if line.connector.is_some() => ObjectKind::Connector,
            ShapeObject::Line(_) => ObjectKind::Line,
            ShapeObject::Rectangle(rectangle) if rectangle.drawing.text_box.is_some() => ObjectKind::TextBox,
            ShapeObject::Rectangle(_) => ObjectKind::Rectangle,
            ShapeObject::Ellipse(_) => ObjectKind::Ellipse,
            ShapeObject::Arc(_) => ObjectKind::Arc,
            ShapeObject::Polygon(_) => ObjectKind::Polygon,
            ShapeObject::Curve(_) => ObjectKind::Curve,
            ShapeObject::Group(_) => ObjectKind::Group,
            ShapeObject::Picture(_) => ObjectKind::Picture,
            ShapeObject::Chart(_) => ObjectKind::Chart,
            ShapeObject::Ole(_) => ObjectKind::Ole,
        },
        _ => return None,
    })
}

fn identity_matrix(attr: &mut ShapeComponentAttr) {
    attr.raw_rendering = Vec::new();
    (attr.render_tx, attr.render_ty) = (0.0, 0.0);
    (attr.render_sx, attr.render_sy) = (1.0, 1.0);
    (attr.render_b, attr.render_c) = (0.0, 0.0);
}

/// Gives the shape's own drawing the size it is shown at, with no scale left in its matrix.
fn own_size(attr: &mut ShapeComponentAttr, width: u32, height: u32) {
    (attr.original_width, attr.original_height) = (width, height);
    (attr.current_width, attr.current_height) = (width, height);
    attr.original_width_was_zero = false;
    attr.original_height_was_zero = false;
    attr.current_width_was_zero = false;
    attr.current_height_was_zero = false;
    attr.rotation_center = Point { x: width as i32 / 2, y: height as i32 / 2 };
    identity_matrix(attr);
}

/// The offset after the object's start edge moves by `delta` and its extent grows by `growth`.
fn horizontal_offset(common: &CommonObjAttr, delta: i32, growth: i32) -> i32 {
    let offset = common.horizontal_offset as i32;
    match common.horz_align {
        HorzAlign::Left | HorzAlign::Inside => offset + delta,
        HorzAlign::Right | HorzAlign::Outside => offset - delta - growth,
        HorzAlign::Center => offset + delta + growth / 2,
    }
}

fn vertical_offset(common: &CommonObjAttr, delta: i32, growth: i32) -> i32 {
    let offset = common.vertical_offset as i32;
    match common.vert_align {
        VertAlign::Top | VertAlign::Inside => offset + delta,
        VertAlign::Bottom | VertAlign::Outside => offset - delta - growth,
        VertAlign::Center => offset + delta + growth / 2,
    }
}

/// The paper's width when the object hangs in the body of a vertical section: there 세로 위치 runs
/// from the paper's right edge to the left and 가로 위치 down the column (Hangul 2024, 12-21).
fn vertical_paper(core: &DocumentCore, object: BodyObjectAddress) -> Option<i32> {
    if object.is_inner() {
        return None;
    }
    let page = &core.document().sections.get(object.anchor.section)?.section_def.page_def;
    let width = if page.landscape { page.height } else { page.width };
    (page.writing != 0).then_some(width as i32)
}

/// The offsets from the paper's corner of an object `width` wide that stands at (`left`, `top`).
fn paper_offsets(paper: Option<i32>, (left, top): (i32, i32), width: u32) -> (i32, i32) {
    match paper {
        Some(paper) => (top, paper - left - width as i32),
        None => (left, top),
    }
}

/// The offsets after the object's upper left corner moves by `delta` on the page and its size
/// grows by `grown`.
fn moved_offsets(vertical: bool, common: &CommonObjAttr, delta: (i32, i32), grown: (i32, i32)) -> (i32, i32) {
    if vertical {
        (horizontal_offset(common, delta.1, grown.1), vertical_offset(common, -delta.0 - grown.0, grown.0))
    } else {
        (horizontal_offset(common, delta.0, grown.0), vertical_offset(common, delta.1, grown.1))
    }
}

/// Every point of the shape's own drawing, scaled; afterwards its own size is `width` × `height`.
fn bake_size(shape: &mut ShapeObject, width: u32, height: u32) {
    let (original, current) = {
        let attr = shape.shape_attr();
        ((attr.original_width, attr.original_height), (attr.current_width, attr.current_height))
    };
    let base = |original: u32, current: u32| if original > 0 { original } else { current };
    let ratio = |wanted: u32, from: u32| if from > 0 { f64::from(wanted) / f64::from(from) } else { 1.0 };
    let (sx, sy) = (ratio(width, base(original.0, current.0)), ratio(height, base(original.1, current.1)));
    let scale = |point: &mut Point| {
        point.x = (f64::from(point.x) * sx).round() as i32;
        point.y = (f64::from(point.y) * sy).round() as i32;
    };
    match shape {
        ShapeObject::Line(line) => {
            scale(&mut line.start);
            scale(&mut line.end);
            if let Some(connector) = &mut line.connector {
                for point in &mut connector.control_points {
                    point.x = (f64::from(point.x) * sx).round() as i32;
                    point.y = (f64::from(point.y) * sy).round() as i32;
                }
            }
        }
        ShapeObject::Rectangle(rectangle) => {
            let (w, h) = (width as i32, height as i32);
            rectangle.x_coords = [0, w, w, 0];
            rectangle.y_coords = [0, 0, h, h];
        }
        ShapeObject::Ellipse(ellipse) => {
            for point in [&mut ellipse.center, &mut ellipse.axis1, &mut ellipse.axis2, &mut ellipse.start1,
                &mut ellipse.end1, &mut ellipse.start2, &mut ellipse.end2]
            {
                scale(point);
            }
        }
        ShapeObject::Arc(arc) => {
            for point in [&mut arc.center, &mut arc.axis1, &mut arc.axis2] {
                scale(point);
            }
        }
        ShapeObject::Polygon(polygon) => polygon.points.iter_mut().for_each(scale),
        ShapeObject::Curve(curve) => curve.points.iter_mut().for_each(scale),
        _ => {}
    }
    if let Some(text_box) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
        text_box.max_width = width;
    }
    own_size(shape.shape_attr_mut(), width, height);
}

/// An unturned shape made `height` high, its upper edge staying where it is.
pub(super) fn grow_height(shape: &mut ShapeObject, height: u32) {
    let attr = shape.shape_attr();
    let width = if attr.current_width > 0 { attr.current_width } else { shape.common().width };
    let growth = height as i32 - shape.common().height as i32;
    let offset = vertical_offset(shape.common(), 0, growth);
    bake_size(shape, width, height);
    let common = shape.common_mut();
    common.height = height;
    if !common.treat_as_char {
        common.vertical_offset = offset as u32;
    }
}

/// The box around a `width` × `height` object turned by `angle` degrees.
fn turned_box(width: u32, height: u32, angle: i16) -> (u32, u32) {
    if angle.rem_euclid(360) == 0 {
        return (width, height);
    }
    let (sin, cos) = f64::from(angle).to_radians().sin_cos();
    let (w, h) = (f64::from(width), f64::from(height));
    (((w * cos.abs() + h * sin.abs()).round() as u32).max(1), ((w * sin.abs() + h * cos.abs()).round() as u32).max(1))
}

/// Puts a drawing straight on the paper at (`left`, `top`).
fn place_on_paper(common: &mut CommonObjAttr, left: i32, top: i32) {
    common.horz_rel_to = HorzRelTo::Paper;
    common.vert_rel_to = VertRelTo::Paper;
    common.horz_align = HorzAlign::Left;
    common.vert_align = VertAlign::Top;
    common.horizontal_offset = left as u32;
    common.vertical_offset = top as u32;
    // The stored flags: 세로 기준 in bits 3-4, 세로 정렬 in 5-7, 가로 기준 in 8-9, 가로 정렬 in 10-12.
    common.attr &= !((0x03 << 3) | (0x07 << 5) | (0x03 << 8) | (0x07 << 10));
}

fn bounds_of(points: &[(i32, i32)]) -> Option<(i32, i32, i32, i32)> {
    let left = points.iter().map(|point| point.0).min()?;
    let top = points.iter().map(|point| point.1).min()?;
    Some((left, top, points.iter().map(|point| point.0).max()?, points.iter().map(|point| point.1).max()?))
}

/// The side an unfixed connector end leaves by: along the longer way between the ends.
fn natural_side(from: (i32, i32), to: (i32, i32)) -> u8 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if dx.abs() >= dy.abs() {
        if dx >= 0 { 1 } else { 3 }
    } else if dy >= 0 {
        2
    } else {
        0
    }
}

/// The middle of `side` of `place`, on the paper.
fn side_point(place: Rect, side: u8) -> (i32, i32) {
    let (x, y) = match side {
        0 => (place.x + place.width / 2.0, place.y),
        1 => (place.x + place.width, place.y + place.height / 2.0),
        2 => (place.x + place.width / 2.0, place.y + place.height),
        _ => (place.x, place.y + place.height / 2.0),
    };
    (units(x), units(y))
}

/// The object's own number (0 when it has none) and the one of its frame.
fn numbers_of(shape: &ShapeObject) -> (u32, u32) {
    let own = match shape {
        ShapeObject::Picture(picture) => picture.instance_id,
        _ => shape.drawing().map_or(0, |drawing| drawing.inst_id),
    };
    (own, shape.common().instance_id)
}

fn known_number(core: &DocumentCore, object: BodyObjectAddress, leaf: Option<usize>) -> Option<u32> {
    let (own, frame) = match control_at(core, object)? {
        Control::Shape(shape) => numbers_of(match leaf {
            Some(leaf) => leaf_of(shape, leaf)?,
            None => shape,
        }),
        Control::Picture(picture) if leaf.is_none() => (picture.instance_id, picture.common.instance_id),
        _ => return None,
    };
    Some(own).filter(|id| *id != 0).or_else(|| (frame != 0).then_some((frame & 0x3FFF_FFFF) + 1))
}

/// Every number objects under `paragraphs` go by: the largest of their frames', and their own.
fn used_numbers(paragraphs: &[Paragraph], frames: &mut u32, own: &mut BTreeSet<u32>) {
    fn in_shape(shape: &ShapeObject, frames: &mut u32, own: &mut BTreeSet<u32>) {
        let (number, frame) = numbers_of(shape);
        own.extend([number, frame]);
        *frames = (*frames).max(frame & 0x3FFF_FFFF);
        if let ShapeObject::Group(group) = shape {
            for child in &group.children {
                in_shape(child, frames, own);
            }
        }
    }
    for control in paragraphs.iter().flat_map(|paragraph| &paragraph.controls) {
        match control {
            Control::Shape(shape) => in_shape(shape, frames, own),
            Control::Picture(picture) => {
                own.extend([picture.instance_id, picture.common.instance_id]);
                *frames = (*frames).max(picture.common.instance_id & 0x3FFF_FFFF);
            }
            _ => *frames = (*frames).max(common_of(control).map_or(0, |common| common.instance_id & 0x3FFF_FFFF)),
        }
        for list in story_lists(control) {
            used_numbers(list, frames, own);
        }
    }
}

/// How many objects of the document go by `number` in a connector.
fn number_users(core: &DocumentCore, number: u32) -> usize {
    fn in_shape(shape: &ShapeObject, number: u32) -> usize {
        let (own, frame) = numbers_of(shape);
        let here = usize::from(!matches!(shape, ShapeObject::Line(_))
            && (own == number || (frame != 0 && (frame & 0x3FFF_FFFF) + 1 == number)));
        here + match shape {
            ShapeObject::Group(group) => group.children.iter().map(|child| in_shape(child, number)).sum(),
            _ => 0,
        }
    }
    fn in_list(paragraphs: &[Paragraph], number: u32) -> usize {
        paragraphs.iter().flat_map(|paragraph| &paragraph.controls).map(|control| {
            let here = match control {
                Control::Shape(shape) => in_shape(shape, number),
                Control::Picture(picture) => usize::from(picture.instance_id == number
                    || (picture.common.instance_id != 0 && (picture.common.instance_id & 0x3FFF_FFFF) + 1 == number)),
                _ => 0,
            };
            here + story_lists(control).into_iter().map(|list| in_list(list, number)).sum::<usize>()
        }).sum()
    }
    core.document().sections.iter().map(|section| {
        in_list(&section.paragraphs, number) + section.section_def.master_pages.iter().map(|master| in_list(&master.paragraphs, number)).sum::<usize>()
    }).sum()
}

/// The number a 연결선 names this object by; a shape without one gets a new one.
fn subject_number(core: &mut DocumentCore, end: ConnectorEnd) -> Option<u32> {
    // A number another object also goes by (shapes put into a cell can share one) is no name.
    if let Some(id) = known_number(core, end.object, end.leaf).filter(|id| number_users(core, *id) <= 1) {
        return Some(id);
    }
    let (mut frames, mut own) = (0, BTreeSet::new());
    for section in &core.document().sections {
        used_numbers(&section.paragraphs, &mut frames, &mut own);
        for master in &section.section_def.master_pages {
            used_numbers(&master.paragraphs, &mut frames, &mut own);
        }
    }
    let mut used = frames + 1;
    while own.contains(&(used + 1)) {
        used += 1;
    }
    let mut shape = shape_mut(core, end.object).ok()?;
    if let Some(leaf) = end.leaf {
        shape = leaf_of_mut(shape, leaf)?;
    }
    shape.common_mut().instance_id = 0x4000_0000 | used;
    if let Some(drawing) = shape.drawing_mut() {
        drawing.inst_id = used + 1;
    }
    known_number(core, end.object, end.leaf)
}

/// How well the object, or drawing object `leaf` of the group it is, answers to `number` in a
/// connector: 2 by its own number or the one its frame's stands for, 1 by its frame's number
/// itself (an older way of naming it), 0 not at all. Frames numbered one after another make the
/// second rule name the next object too, so the first one wins.
fn answers_to(control: &Control, leaf: Option<usize>, number: u32) -> u8 {
    let (own, frame) = match control {
        Control::Shape(shape) => {
            let Some(shape) = leaf.map_or(Some(shape.as_ref()), |leaf| leaf_of(shape, leaf)) else { return 0 };
            if matches!(shape, ShapeObject::Line(_)) {
                return 0;
            }
            numbers_of(shape)
        }
        Control::Picture(picture) if leaf.is_none() => (picture.instance_id, picture.common.instance_id),
        _ => return 0,
    };
    if number == 0 {
        0
    } else if own == number || (frame != 0 && (frame & 0x3FFF_FFFF) + 1 == number) {
        2
    } else {
        u8::from(frame == number)
    }
}

/// Routes a bent or curved connector between its ends, which it leaves by sides `from` and `to`
/// (0 위, 1 오른쪽, 2 아래, 3 왼쪽); a straight one has no points of its own. The points are the ones
/// the engine's own routing gives a connector of the body.
fn route(line: &mut LineShape, from: u32, to: u32) {
    let (start, end) = ((line.start.x, line.start.y), (line.end.x, line.end.y));
    let Some(connector) = line.connector.as_mut() else { return };
    if !connector.link_type.is_stroke() && !connector.link_type.is_arc() {
        connector.control_points.clear();
        return;
    }
    let middle = ((start.0 + end.0) / 2, (start.1 + end.1) / 2);
    let level = |side: u32| side == 1 || side == 3;
    let turns = match (level(from), level(to)) {
        (true, true) => vec![(middle.0, start.1), (middle.0, end.1)],
        (true, false) if connector.link_type.is_arc() => vec![(middle.0, start.1), (end.0, middle.1)],
        (false, true) if connector.link_type.is_arc() => vec![(start.0, middle.1), (middle.0, end.1)],
        (true, false) => vec![(end.0, start.1)],
        (false, true) => vec![(start.0, end.1)],
        // Out by the same side, a bent line turns as between two sides.
        (false, false) if connector.link_type.is_stroke() && from == to => vec![(middle.0, start.1), (middle.0, end.1)],
        (false, false) => vec![(start.0, middle.1), (end.0, middle.1)],
    };
    let point = |(x, y): (i32, i32), point_type: u16| ConnectorControlPoint { x, y, point_type };
    connector.control_points = std::iter::once(point(start, 3)).chain(turns.into_iter().map(|turn| point(turn, 2)))
        .chain(std::iter::once(point(end, 26))).collect();
}

/// Lays a line or connector between two points on the paper and routes a bent one.
fn set_line(core: &mut DocumentCore, object: BodyObjectAddress, start: (i32, i32), end: (i32, i32)) -> Result<(), Failure> {
    let paper = vertical_paper(core, object);
    let sides = {
        let ShapeObject::Line(line) = shape_mut(core, object)? else { return Err(Failure::UnsupportedContent) };
        let (left, top) = (start.0.min(end.0), start.1.min(end.1));
        let flat = u32::from(line.connector.is_some());
        let width = ((start.0 - end.0).unsigned_abs()).max(flat);
        let height = ((start.1 - end.1).unsigned_abs()).max(flat);
        let (across, down) = paper_offsets(paper, (left, top), width);
        place_on_paper(&mut line.common, across, down);
        (line.common.width, line.common.height) = (width, height);
        line.start = Point { x: start.0 - left, y: start.1 - top };
        line.end = Point { x: end.0 - left, y: end.1 - top };
        let attr = &mut line.drawing.shape_attr;
        own_size(attr, width, height);
        attr.rotation_angle = 0;
        attr.flip &= !3;
        (attr.horz_flip, attr.vert_flip) = (false, false);
        line.connector.as_ref().map(|connector| (
            if connector.start_subject_id != 0 { connector.start_subject_index } else { u32::from(natural_side(start, end)) },
            if connector.end_subject_id != 0 { connector.end_subject_index } else { u32::from(natural_side(end, start)) },
        ))
    };
    if let (Some((from, to)), ShapeObject::Line(line)) = (sides, shape_mut(core, object)?) {
        route(line, from, to);
    }
    Ok(())
}

/// Moves the control at `from` into the paragraph `to` and keeps every address in `known` right.
fn reanchor(
    core: &mut DocumentCore, from: BodyObjectAddress, to: BodyParagraph, char_offset: usize, known: &mut [BodyObjectAddress],
) -> Result<BodyObjectAddress, Failure> {
    let index = core.move_body_object_native(
        (from.anchor.section, from.anchor.paragraph, from.control), (to.section, to.paragraph, char_offset),
    ).map_err(|_| Failure::EditFailed)?;
    let moved = BodyObjectAddress { anchor: to, control: index };
    for address in known.iter_mut() {
        if *address == from {
            *address = moved;
            continue;
        }
        // An object inside another is found through the body's control that holds it.
        let anchor = address.anchor;
        let mut path = address.path();
        let outer = match path.steps.first_mut() {
            Some(step) => &mut step.control,
            None => &mut path.control,
        };
        if anchor == from.anchor && *outer > from.control {
            *outer -= 1;
        }
        if anchor == to && *outer >= index {
            *outer += 1;
        }
        *address = path.address();
    }
    Ok(moved)
}

/// Writes a floating object's offsets by the engine's own setter for its kind.
fn set_offsets(core: &mut DocumentCore, object: BodyObjectAddress, horizontal: i32, vertical: i32, more: &str) -> Result<(), Failure> {
    let BodyParagraph { section, paragraph } = object.anchor;
    let kind = kind_of(control_at(core, object).ok_or(Failure::InvalidRange)?).ok_or(Failure::UnsupportedContent)?;
    let picture = matches!(control_at(core, object), Some(Control::Picture(_)));
    let signed = format!(r#"{{"horzOffset":{horizontal},"vertOffset":{vertical}{more}}}"#);
    let unsigned = format!(r#"{{"horzOffset":{},"vertOffset":{}{more}}}"#, horizontal as u32, vertical as u32);
    let reply = match kind {
        _ if picture => core.set_picture_properties_native(section, paragraph, object.control, &signed),
        ObjectKind::Equation => core.set_equation_properties_native(section, paragraph, object.control, None, None, &unsigned),
        ObjectKind::Table => core.set_table_properties_native(section, paragraph, object.control, &signed),
        _ => core.set_shape_properties_native(section, paragraph, object.control, &unsigned),
    };
    reply.map_err(|_| Failure::EditFailed)?;
    if kind == ObjectKind::Table {
        if let Some(Control::Table(table)) = core.document_mut().sections[section].paragraphs[paragraph].controls.get_mut(object.control) {
            if table.raw_ctrl_seal.is_some() {
                table.raw_ctrl_seal = Some(record_digest(&table.common));
            }
        }
    }
    Ok(())
}

/// Moves a floating object by a distance.
fn shift(core: &mut DocumentCore, object: BodyObjectAddress, dx: i32, dy: i32) -> Result<(), Failure> {
    let common = control_at(core, object).and_then(common_of).ok_or(Failure::InvalidRange)?;
    let (horizontal, vertical) = moved_offsets(vertical_paper(core, object).is_some(), common, (dx, dy), (0, 0));
    set_offsets(core, object, horizontal, vertical, "")
}

fn is_fixed(control: &Control) -> bool {
    let Control::Shape(shape) = control else { return false };
    let ShapeObject::Line(line) = shape.as_ref() else { return false };
    line.connector.as_ref().is_some_and(|connector| connector.start_subject_id != 0 || connector.end_subject_id != 0)
}

/// The connectors with an end on an object among `paragraphs` and in the cells, text boxes and
/// notes there; `path` is the way to the list. 머리말/꼬리말 and 바탕쪽 are bodies of their own while
/// they are edited.
fn connectors_in(paragraphs: &[Paragraph], path: &mut ObjectPath, found: &mut Vec<BodyObjectAddress>) {
    for (index, host) in paragraphs.iter().enumerate() {
        match path.steps.last_mut() {
            Some(step) => step.paragraph = index,
            None => path.paragraph = index,
        }
        for (control, item) in host.controls.iter().enumerate() {
            if is_fixed(item) {
                found.push(ObjectPath { control, ..path.clone() }.address());
            }
            let lists = match item {
                Control::Table(table) => table.cells.len(),
                Control::Shape(_) | Control::Footnote(_) | Control::Endnote(_) => 1,
                _ => 0,
            };
            for cell in 0..lists {
                let Some(list) = held_paragraphs(item, cell) else { continue };
                path.steps.push(ObjectStep { control, cell, paragraph: 0 });
                connectors_in(list, path, found);
                path.steps.pop();
            }
        }
    }
}

fn fixed_connectors(core: &DocumentCore) -> Vec<BodyObjectAddress> {
    let mut connectors = Vec::new();
    for (section, body) in core.document().sections.iter().enumerate() {
        let mut path = ObjectPath { section, paragraph: 0, steps: Vec::new(), control: 0 };
        connectors_in(&body.paragraphs, &mut path, &mut connectors);
    }
    connectors
}

/// An object, or a drawing object in a group, where it is laid out.
struct Laid {
    object: BodyObjectAddress,
    leaf: Option<usize>,
    page: u32,
    place: Rect,
}

/// Where every object a connector can be fixed to is laid out, page by page.
fn laid_objects(core: &DocumentCore) -> Vec<Laid> {
    let mut all = Vec::new();
    for page in 0..core.page_count() {
        let Ok(tree) = core.build_page_render_tree(page) else { continue };
        let mut body = Vec::new();
        collect_places(&tree.root, page, &mut body);
        all.extend(body.into_iter().map(|(object, page, place)| Laid { object, leaf: None, page, place }));
        let (objects, leaves) = listed_with_leaves(core, &tree.root);
        all.extend(objects.into_iter().filter(|item| item.owner.is_inner()).map(|item| Laid { object: item.owner, leaf: None, page, place: item.bounds }));
        all.extend(leaves.into_iter().map(|(object, leaf, place)| Laid { object, leaf: Some(leaf), page, place }));
    }
    all
}

/// 연결선 follow the objects their ends are on. `chosen` keeps naming the same objects. Without
/// `may_reanchor` a connector of the body stays on its page, so that no address changes.
pub(super) fn follow_connectors(core: &mut DocumentCore, chosen: &mut [BodyObjectAddress], may_reanchor: bool) -> Result<(), Failure> {
    let mut connectors = fixed_connectors(core);
    if connectors.is_empty() {
        return Ok(());
    }
    let mut places = laid_objects(core);
    let mut changed = false;
    for index in 0..connectors.len() {
        let object = connectors[index];
        // A line laid out again may have moved what stands in the text around it.
        if std::mem::take(&mut changed) {
            places = laid_objects(core);
        }
        let Some((own_page, own)) = places.iter().find(|laid| laid.object == object && laid.leaf.is_none()).map(|laid| (laid.page, laid.place))
        else { continue };
        let (page, from, to, anchor) = {
            let Some(Control::Shape(shape)) = control_at(core, object) else { continue };
            let ShapeObject::Line(line) = shape.as_ref() else { continue };
            let Some(connector) = line.connector.as_ref() else { continue };
            let here = |point: Point| (units(own.x) + point.x, units(own.y) + point.y);
            let subject = |number: u32, side: u32| places.iter()
                .map(|laid| (laid, control_at(core, laid.object).map_or(0, |control| answers_to(control, laid.leaf, number))))
                .filter(|(_, rank)| *rank > 0).min_by_key(|(_, rank)| std::cmp::Reverse(*rank))
                .map(|(laid, _)| (laid.page, side_point(laid.place, side.min(3) as u8), laid.object.anchor));
            let start = subject(connector.start_subject_id, connector.start_subject_index);
            let end = subject(connector.end_subject_id, connector.end_subject_index);
            // Ends on two pages cannot be joined; the connector waits as it is.
            if start.zip(end).is_some_and(|(a, b)| a.0 != b.0) {
                continue;
            }
            let Some((page, _, anchor)) = start.or(end) else { continue };
            let (old_from, old_to) = (here(line.start), here(line.end));
            let from = start.map_or(old_from, |found| found.1);
            let to = end.map_or(old_to, |found| found.1);
            if page == own_page && from == old_from && to == old_to {
                continue;
            }
            (page, from, to, anchor)
        };
        let mut object = object;
        if page != own_page && (object.is_inner() || !may_reanchor) {
            continue;
        }
        changed = true;
        if object.is_inner() {
            inner_line(core, object, from, to)?;
            continue;
        }
        if page != own_page {
            let offset = body_paragraph(core, anchor).map_or(0, |paragraph| paragraph.text.chars().count());
            let count = connectors.len();
            let mut known: Vec<BodyObjectAddress> = connectors.iter().chain(chosen.iter()).copied().collect();
            object = reanchor(core, object, anchor, offset, &mut known)?;
            connectors.copy_from_slice(&known[..count]);
            chosen.copy_from_slice(&known[count..]);
        }
        set_line(core, object, from, to)?;
        core.relayout_objects_native(&[(object.anchor.section, object.anchor.paragraph)], false);
    }
    Ok(())
}

/// The numbers and sides a connector stores for its two ends.
fn end_numbers(core: &mut DocumentCore, ends: [Option<ConnectorEnd>; 2]) -> Result<[(u32, u32); 2], Failure> {
    let mut numbers = [(0, 0); 2];
    for (slot, fixed) in numbers.iter_mut().zip(ends) {
        if let Some(fixed) = fixed {
            *slot = (subject_number(core, fixed).ok_or(Failure::UnsupportedContent)?, u32::from(fixed.side.min(3)));
        }
    }
    Ok(numbers)
}

/// The object beside which a new connector between `ends` belongs: in their own cell, 글상자 or
/// note when all of them stand there. None for the body, also for ends in two different places.
fn connector_host(ends: [Option<ConnectorEnd>; 2]) -> Option<ObjectPath> {
    let mut paths = ends.into_iter().flatten().map(|end| end.object.path());
    let first = paths.next().filter(|path| !path.steps.is_empty())?;
    paths.all(|path| same_list(&path, &first)).then_some(first)
}

/// Takes the connector at `object` in the body into the paragraph that holds `host`, its ends
/// staying where they are on the paper.
fn put_beside(
    core: &mut DocumentCore, object: BodyObjectAddress, host: &ObjectPath, start: (i32, i32), end: (i32, i32),
) -> Result<BodyObjectAddress, Failure> {
    let BodyParagraph { section, paragraph } = object.anchor;
    let (item, record) = core.take_object_native(section, paragraph, &[], object.control).map_err(|_| Failure::EditFailed)?;
    core.relayout_objects_native(&[(section, paragraph)], false);
    let holder = super::page_objects::path_paragraph(core, host).ok_or(Failure::InvalidRange)?;
    let offset = holder.control_text_positions().get(host.control).copied().unwrap_or(0);
    let control = core.put_object_native(host.section, host.paragraph, &steps_of(host), offset, item, record).map_err(|_| Failure::EditFailed)?;
    let object = ObjectPath { control, ..host.clone() }.address();
    // From its paragraph's corner first, so that what is drawn says how far it has to go.
    let common = shape_mut(core, object)?.common_mut();
    place_on_paper(common, 0, 0);
    (common.horz_rel_to, common.vert_rel_to) = (HorzRelTo::Para, VertRelTo::Para);
    relayout_inner(core, object, true)?;
    inner_line(core, object, start, end)?;
    Ok(object)
}

/// The paper points of a polygon, curve or line from its own drawing, when it is not turned.
fn own_points(shape: &ShapeObject, place: Rect) -> Option<(Vec<(i32, i32)>, bool)> {
    let attr = shape.shape_attr();
    if attr.rotation_angle.rem_euclid(360) != 0 || attr.horz_flip || attr.vert_flip {
        return None;
    }
    let ratio = |extent: f64, original: u32| if original > 0 { extent * UNITS_PER_PIXEL / f64::from(original) } else { 1.0 };
    let (sx, sy) = (ratio(place.width, attr.original_width), ratio(place.height, attr.original_height));
    let at = |point: &Point| {
        ((place.x * UNITS_PER_PIXEL + f64::from(point.x) * sx).round() as i32, (place.y * UNITS_PER_PIXEL + f64::from(point.y) * sy).round() as i32)
    };
    let closing = |mut points: Vec<(i32, i32)>| {
        let closed = points.len() >= 4 && points.first() == points.last();
        if closed {
            points.pop();
        }
        (points, closed)
    };
    match shape {
        ShapeObject::Line(line) => Some((vec![at(&line.start), at(&line.end)], false)),
        ShapeObject::Polygon(polygon) => Some(closing(polygon.points.iter().map(at).collect())),
        ShapeObject::Curve(curve) => {
            let points: Vec<(i32, i32)> = curve.points.iter().map(at).collect();
            let mut flat: Vec<(i32, i32)> = points.first().copied().into_iter().collect();
            let (mut next, mut segment) = (1, 0);
            while next < points.len() {
                if curve.segment_types.get(segment).copied().unwrap_or(0) == 1 && next + 2 < points.len() {
                    let (a, b, c, d) = (points[next - 1], points[next], points[next + 1], points[next + 2]);
                    for step in 1..=8 {
                        let t = f64::from(step) / 8.0;
                        let u = 1.0 - t;
                        let mix = |a: i32, b: i32, c: i32, d: i32| (u * u * u * f64::from(a) + 3.0 * u * u * t * f64::from(b)
                            + 3.0 * u * t * t * f64::from(c) + t * t * t * f64::from(d)).round() as i32;
                        flat.push((mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1)));
                    }
                    next += 3;
                } else {
                    flat.push(points[next]);
                    next += 1;
                }
                segment += 1;
            }
            Some(closing(flat))
        }
        _ => None,
    }
}

impl EngineDocument {
    pub(crate) fn object_geometry(&self, object: BodyObjectAddress) -> Option<ObjectGeometry> {
        let control = control_at(&self.core, object)?;
        let common = common_of(control)?;
        let (rotation, link) = match control {
            Control::Picture(picture) => (picture.shape_attr.rotation_angle, None),
            Control::Shape(shape) => (shape.shape_attr().rotation_angle, match shape.as_ref() {
                ShapeObject::Line(line) => line.connector.as_ref().map(|connector| connector.link_type as u8),
                _ => None,
            }),
            _ => (0, None),
        };
        Some(ObjectGeometry {
            kind: kind_of(control)?, width: common.width, height: common.height, inline: common.treat_as_char,
            locked: common.locked, size_protected: common.size_protect, rotation,
            over_text: common.text_wrap == TextWrap::InFrontOfText, link,
        })
    }

    /// The points of a line, connector, 다각형 or 곡선 on the paper, and whether the figure is
    /// closed. None for other objects and for turned or mirrored ones.
    pub(crate) fn object_points(&self, object: BodyObjectAddress) -> Option<(Vec<(i32, i32)>, bool)> {
        let Control::Shape(shape) = control_at(&self.core, object)? else { return None };
        if !matches!(shape.as_ref(), ShapeObject::Line(_) | ShapeObject::Polygon(_) | ShapeObject::Curve(_)) {
            return None;
        }
        own_points(shape, place_of(&self.core, object)?.1)
    }

    /// One pointer or key edit of body objects, as one change. Returns the objects to choose.
    pub(crate) fn edit_object_geometry(&mut self, edit: &ObjectEdit) -> Result<Vec<BodyObjectAddress>, Failure> {
        let checked = |object: BodyObjectAddress, size: bool| -> Result<(), Failure> {
            let common = control_at(&self.core, object).and_then(common_of).ok_or(Failure::InvalidRange)?;
            if common.locked || (size && common.size_protect) { Err(Failure::UnsupportedContent) } else { Ok(()) }
        };
        match edit {
            ObjectEdit::Move { objects, copy, .. } => {
                if objects.is_empty() {
                    return Err(Failure::InvalidRange);
                }
                for object in objects {
                    if *copy {
                        control_at(&self.core, *object).and_then(common_of).ok_or(Failure::InvalidRange)?;
                    } else {
                        checked(*object, false)?;
                    }
                }
            }
            ObjectEdit::Resize { object, .. } => checked(*object, true)?,
            ObjectEdit::Rotate { object, .. } | ObjectEdit::LineEnds { object, .. } | ObjectEdit::ConnectorKind { object, .. }
            | ObjectEdit::Points { object, .. } => checked(*object, false)?,
            ObjectEdit::Draw(_) | ObjectEdit::Picture { .. } => {}
        }
        self.atomic_edit(|core| {
            let mut chosen = match edit {
                ObjectEdit::Move { objects, dx, dy, page, at, copy } => move_objects(core, objects, (*dx, *dy), *page, at.as_ref(), *copy)?,
                ObjectEdit::Resize { object, dx, dy, width, height } => {
                    resize(core, *object, (*dx, *dy), (*width, *height))?;
                    vec![*object]
                }
                ObjectEdit::Rotate { object, angle } => {
                    rotate(core, *object, *angle)?;
                    vec![*object]
                }
                ObjectEdit::LineEnds { object, start, end, start_on, end_on } => {
                    if matches!(control_at(core, *object).and_then(kind_of), Some(ObjectKind::Connector)) {
                        let named = end_numbers(core, [*start_on, *end_on])?;
                        fix_ends(shape_mut(core, *object)?, named)?;
                    }
                    if object.is_inner() {
                        inner_line(core, *object, *start, *end)?;
                    } else {
                        set_line(core, *object, *start, *end)?;
                        core.relayout_objects_native(&[(object.anchor.section, object.anchor.paragraph)], false);
                    }
                    vec![*object]
                }
                ObjectEdit::ConnectorKind { object, link } => {
                    change_connector(core, *object, *link)?;
                    vec![*object]
                }
                ObjectEdit::Points { object, points, closed } => {
                    set_points(core, *object, points, *closed)?;
                    vec![*object]
                }
                ObjectEdit::Draw(shape) => vec![draw(core, shape)?],
                ObjectEdit::Picture { page, left, top, width, height, bytes } =>
                    vec![put_picture(core, *page, (*left, *top), (*width, *height), bytes)?],
            };
            follow_connectors(core, &mut chosen, true)?;
            Ok(chosen)
        })
    }
}

fn move_objects(
    core: &mut DocumentCore, objects: &[BodyObjectAddress], (dx, dy): (i32, i32), page: Option<u32>, at: Option<&(CommentParagraph, usize)>, copy: bool,
) -> Result<Vec<BodyObjectAddress>, Failure> {
    let inline = |core: &DocumentCore, object: BodyObjectAddress| control_at(core, object).and_then(common_of).map(|common| common.treat_as_char);
    let away = at.is_some_and(|(place, _)| !matches!(place, CommentParagraph::Body(_)));
    if objects.iter().any(|object| object.is_inner()) || (away && objects.iter().any(|object| inline(core, *object) == Some(true))) {
        return move_inner(core, objects, (dx, dy), at, copy);
    }
    let mut chosen: Vec<BodyObjectAddress> = if copy {
        let sources: Vec<(usize, usize, usize)> = objects.iter()
            .map(|object| (object.anchor.section, object.anchor.paragraph, object.control)).collect();
        core.copy_body_objects_native(&sources).map_err(|_| Failure::EditFailed)?.into_iter()
            .map(|(section, paragraph, control)| BodyObjectAddress { anchor: BodyParagraph { section, paragraph }, control }).collect()
    } else {
        objects.to_vec()
    };
    for index in 0..chosen.len() {
        let object = chosen[index];
        let inline = control_at(core, object).and_then(common_of).ok_or(Failure::InvalidRange)?.treat_as_char;
        if inline {
            let Some(at) = at else {
                // A copy with no place in the text stays beside its source.
                if copy {
                    continue;
                }
                return Err(Failure::InvalidRange);
            };
            let (CommentParagraph::Body(paragraph), byte) = at else { return Err(Failure::InvalidRange) };
            let text = &body_paragraph(core, *paragraph).ok_or(Failure::ParagraphNotFound)?.text;
            let offset = text.get(..*byte).ok_or(Failure::InvalidRange)?.chars().count();
            reanchor(core, object, *paragraph, offset, &mut chosen)?;
            continue;
        }
        let elsewhere = match place_of(core, object) {
            Some((from_page, place)) => page.filter(|page| *page != from_page).map(|page| (page, place)),
            None => None,
        };
        let Some((page, place)) = elsewhere else {
            shift(core, object, dx, dy)?;
            continue;
        };
        // Another page: the object hangs on a paragraph there and is then put where it was dropped.
        let wanted = (place.x + f64::from(dx) / UNITS_PER_PIXEL, place.y + f64::from(dy) / UNITS_PER_PIXEL);
        let anchor = anchor_on_page(core, page, wanted.1).ok_or(Failure::UnsupportedContent)?;
        let end = body_paragraph(core, anchor).map_or(0, |paragraph| paragraph.text.chars().count());
        let moved = reanchor(core, object, anchor, end, &mut chosen)?;
        if let Some((_, now)) = place_of(core, moved) {
            shift(core, moved, units(wanted.0 - now.x), units(wanted.1 - now.y))?;
        }
    }
    Ok(chosen)
}

/// Objects in cells, text boxes and notes, or going into one: a floating one moves by the distance
/// where it hangs; one 글자처럼 취급 goes to the text place `at`.
fn move_inner(
    core: &mut DocumentCore, objects: &[BodyObjectAddress], (dx, dy): (i32, i32), at: Option<&(CommentParagraph, usize)>, copy: bool,
) -> Result<Vec<BodyObjectAddress>, Failure> {
    // Later ones first, so taking one out leaves the numbers of those still to go.
    let mut order: Vec<ObjectPath> = objects.iter().map(|object| object.path()).collect();
    order.sort_by_key(|path| (path.section, path.paragraph, steps_of(path), path.control));
    let mut chosen: Vec<ObjectPath> = Vec::with_capacity(order.len());
    let beside = |a: &ObjectPath, b: &ObjectPath| a.section == b.section && a.paragraph == b.paragraph && a.steps == b.steps;
    let mut touched: Vec<ObjectPath> = Vec::new();
    for path in order.iter().rev() {
        let control = super::page_objects::path_control(core, path).ok_or(Failure::InvalidRange)?;
        let inline = common_of(control).ok_or(Failure::UnsupportedContent)?.treat_as_char;
        let steps = steps_of(path);
        if !inline && !copy {
            let vertical = vertical_paper(core, path.address()).is_some();
            let common = match super::inner_address::object_control_mut(core, path.address()).ok_or(Failure::InvalidRange)? {
                Control::Table(table) => &mut table.common,
                Control::Picture(picture) => &mut picture.common,
                Control::Shape(shape) => shape.common_mut(),
                Control::Equation(equation) => &mut equation.common,
                _ => return Err(Failure::UnsupportedContent),
            };
            let offsets = moved_offsets(vertical, common, (dx, dy), (0, 0));
            (common.horizontal_offset, common.vertical_offset) = (offsets.0 as u32, offsets.1 as u32);
            seal_offsets(core, path.address())?;
            touched.push(path.clone());
            chosen.push(path.clone());
            continue;
        }
        // Where it goes: the text place for one in the line, beside its source for a floating copy.
        let (mut target, offset) = match at.filter(|_| inline) {
            Some((place, byte)) => {
                let (located, paragraph) = super::story_hidden_comment::locate(core, place)?;
                let offset = paragraph.text.get(..*byte).ok_or(Failure::InvalidRange)?.chars().count();
                (ObjectPath {
                    section: located.section, paragraph: located.parent,
                    steps: located.steps.iter().map(|&(control, cell, paragraph)| ObjectStep { control, cell, paragraph }).collect(), control: 0,
                }, offset)
            }
            None if !copy => return Err(Failure::InvalidRange),
            None => {
                let host = super::page_objects::path_paragraph(core, path).ok_or(Failure::InvalidRange)?;
                (path.clone(), host.control_text_positions().get(path.control).copied().unwrap_or(0))
            }
        };
        // An object never goes into itself.
        if target.section == path.section && target.paragraph == path.paragraph && target.steps.len() > path.steps.len()
            && target.steps[..path.steps.len()] == path.steps[..] && target.steps[path.steps.len()].control == path.control
        {
            return Err(Failure::InvalidRange);
        }
        let (item, record) = if copy {
            let item = core.renumber_copied_object_native(super::page_objects::path_control(core, path).ok_or(Failure::InvalidRange)?.clone())
                .map_err(|_| Failure::EditFailed)?;
            (item, None)
        } else {
            let taken = core.take_object_native(path.section, path.paragraph, &steps, path.control).map_err(|_| Failure::EditFailed)?;
            // The place goes through the paragraph the object left: a later control there moved up.
            let depth = path.steps.len();
            if (target.section, target.paragraph) == (path.section, path.paragraph) && target.steps.len() > depth && target.steps[..depth] == path.steps[..]
                && target.steps[depth].control > path.control
            {
                target.steps[depth].control -= 1;
            }
            for earlier in chosen.iter_mut().filter(|earlier| beside(earlier, path) && earlier.control > path.control) {
                earlier.control -= 1;
            }
            touched.push(path.clone());
            taken
        };
        target.control = core.put_object_native(target.section, target.paragraph, &steps_of(&target), offset, item, record)
            .map_err(|_| Failure::EditFailed)?;
        for earlier in chosen.iter_mut().filter(|earlier| beside(earlier, &target) && earlier.control >= target.control) {
            earlier.control += 1;
        }
        if !inline {
            move_inner(core, &[target.address()], (dx, dy), None, false)?;
        }
        touched.push(target.clone());
        chosen.push(target);
    }
    for path in &touched {
        if path.steps.is_empty() {
            core.relayout_objects_native(&[(path.section, path.paragraph)], true);
        } else {
            core.relayout_inner_paragraph_native(path.section, path.paragraph, &steps_of(path)).map_err(|_| Failure::EditFailed)?;
        }
    }
    Ok(chosen.iter().rev().map(ObjectPath::address).collect())
}

/// A table's and an equation's stored header follows its new offsets and size.
fn seal_offsets(core: &mut DocumentCore, object: BodyObjectAddress) -> Result<(), Failure> {
    let seal = |common: &CommonObjAttr, raw: &mut Vec<u8>| {
        // 세로 오프셋, 가로 오프셋, 너비 and 높이 stand from byte 4 on.
        for (at, value) in [(4, common.vertical_offset), (8, common.horizontal_offset), (12, common.width), (16, common.height)] {
            if let Some(stored) = raw.get_mut(at..at + 4) {
                stored.copy_from_slice(&value.to_le_bytes());
            }
        }
    };
    match object_control_mut(core, object).ok_or(Failure::InvalidRange)? {
        Control::Table(table) => {
            seal(&table.common, &mut table.raw_ctrl_data);
            if table.raw_ctrl_seal.is_some() {
                table.raw_ctrl_seal = Some(record_digest(&table.common));
            }
        }
        Control::Equation(equation) => {
            seal(&equation.common, &mut equation.raw_ctrl_data);
            if equation.raw_ctrl_seal.is_some() {
                equation.raw_ctrl_seal = Some(record_digest(&equation.common));
            }
        }
        _ => {}
    }
    Ok(())
}

/// A new size, place or turn for an object inside a cell, box or note, by its 개체 속성.
fn resize_inner(
    core: &mut DocumentCore, object: BodyObjectAddress, (dx, dy): (i32, i32), (width, height): (u32, u32),
) -> Result<(), Failure> {
    let control = control_at(core, object).ok_or(Failure::InvalidRange)?;
    let kind = kind_of(control).ok_or(Failure::UnsupportedContent)?;
    let common = common_of(control).ok_or(Failure::UnsupportedContent)?;
    let (old_width, old_height, inline) = (common.width, common.height, common.treat_as_char);
    let (width, height) = if matches!(kind, ObjectKind::Line | ObjectKind::Connector) { (width, height) } else { (width.max(MIN_SIDE), height.max(MIN_SIDE)) };
    let growth = (width as i32 - old_width as i32, height as i32 - old_height as i32);
    let (horizontal, vertical) = if inline {
        (common.horizontal_offset as i32, common.vertical_offset as i32)
    } else {
        (horizontal_offset(common, dx, growth.0), vertical_offset(common, dy, growth.1))
    };
    let path = object.path();
    match kind {
        ObjectKind::Table => {
            core.scale_inner_table_native(path.section, path.paragraph, &steps_of(&path), path.control, width, height)
                .map_err(|_| Failure::EditFailed)?;
            if let Some(Control::Table(table)) = object_control_mut(core, object) {
                (table.common.horizontal_offset, table.common.vertical_offset) = (horizontal as u32, vertical as u32);
            }
            seal_offsets(core, object)?;
        }
        ObjectKind::Equation => {
            // An equation's box follows its letters: the letters take the new size.
            let Control::Equation(equation) = control else { return Err(Failure::UnsupportedContent) };
            let ratio = if growth.1 != 0 { f64::from(height) / f64::from(old_height.max(1)) } else { f64::from(width) / f64::from(old_width.max(1)) };
            let font = ((f64::from(equation.font_size) * ratio / 10.0).round() as u32 * 10).clamp(100, 40_000);
            let wanted = format!(r#"{{"horzOffset":{},"vertOffset":{},"fontSize":{font}}}"#, horizontal as u32, vertical as u32);
            core.set_equation_by_path_native(path.section, path.paragraph, &steps_of(&path), path.control, &wanted).map_err(|_| Failure::EditFailed)?;
        }
        _ => {
            let old = super::object_look::look_of(core, control).ok_or(Failure::UnsupportedContent)?;
            let mut look = old.clone();
            (look.horz_offset, look.vert_offset) = (horizontal, vertical);
            // A turned object grows with the box around it, its sides swapped when it lies across.
            let scales = (f64::from(width) / f64::from(old_width.max(1)), f64::from(height) / f64::from(old_height.max(1)));
            let (sin, cos) = f64::from(old.rotation).to_radians().sin_cos();
            let (across, down) = if sin.abs() > cos.abs() { (scales.1, scales.0) } else { scales };
            if old.rotation.rem_euclid(360) == 0 && matches!(kind, ObjectKind::Line | ObjectKind::Connector) {
                (look.width, look.height) = (width, height);
            } else {
                look.width = ((f64::from(old.width) * across).round() as u32).max(1);
                look.height = ((f64::from(old.height) * down).round() as u32).max(1);
            }
            (look.width_basis, look.height_basis) = (4, 4);
            super::object_look::give_look(core, object, &old, &look)?;
            return Ok(());
        }
    }
    relayout_inner(core, object, true)
}

/// The ends of a line in a cell, box or note: its offsets move by as much as its corner does.
fn inner_line(core: &mut DocumentCore, object: BodyObjectAddress, start: (i32, i32), end: (i32, i32)) -> Result<(), Failure> {
    let (_, place) = place_of(core, object).ok_or(Failure::UnsupportedContent)?;
    let common = control_at(core, object).and_then(common_of).ok_or(Failure::InvalidRange)?.clone();
    let (left, top) = (start.0.min(end.0), start.1.min(end.1));
    set_line(core, object, start, end)?;
    keep_place(core, object, &common, (left - units(place.x), top - units(place.y)))?;
    relayout_inner(core, object, true)
}

/// Gives an inner object the placement `common` had, its corner moved by `delta` and its new size
/// counted in, in place of the paper placement a body object takes.
fn keep_place(core: &mut DocumentCore, object: BodyObjectAddress, common: &CommonObjAttr, delta: (i32, i32)) -> Result<(), Failure> {
    let now = shape_mut(core, object)?.common_mut();
    let grown = (now.width as i32 - common.width as i32, now.height as i32 - common.height as i32);
    (now.horz_rel_to, now.vert_rel_to, now.horz_align, now.vert_align) = (common.horz_rel_to, common.vert_rel_to, common.horz_align, common.vert_align);
    let offsets = if common.treat_as_char {
        (common.horizontal_offset as i32, common.vertical_offset as i32)
    } else {
        (horizontal_offset(common, delta.0, grown.0), vertical_offset(common, delta.1, grown.1))
    };
    (now.horizontal_offset, now.vertical_offset) = (offsets.0 as u32, offsets.1 as u32);
    now.attr = common.attr;
    Ok(())
}

fn resize(core: &mut DocumentCore, object: BodyObjectAddress, (dx, dy): (i32, i32), (width, height): (u32, u32)) -> Result<(), Failure> {
    if object.is_inner() {
        return resize_inner(core, object, (dx, dy), (width, height));
    }
    let BodyParagraph { section, paragraph } = object.anchor;
    let control = control_at(core, object).ok_or(Failure::InvalidRange)?;
    let kind = kind_of(control).ok_or(Failure::UnsupportedContent)?;
    let common = common_of(control).ok_or(Failure::UnsupportedContent)?;
    let inline = common.treat_as_char;
    let (old_width, old_height) = (common.width, common.height);
    let thin = matches!(kind, ObjectKind::Line | ObjectKind::Connector);
    let (width, height) = if thin { (width, height) } else { (width.max(MIN_SIDE), height.max(MIN_SIDE)) };
    let growth = (width as i32 - old_width as i32, height as i32 - old_height as i32);
    let (horizontal, vertical) = moved_offsets(vertical_paper(core, object).is_some(), common, (dx, dy), growth);
    let size = format!(r#","width":{width},"height":{height}"#);
    match kind {
        ObjectKind::Table => {
            core.scale_table_native(section, paragraph, object.control, width, height).map_err(|_| Failure::EditFailed)?;
            // The offsets are written even when unchanged, so the stored header follows the new size.
            set_offsets(core, object, if inline { 0 } else { horizontal }, if inline { 0 } else { vertical }, "")?;
        }
        ObjectKind::Equation => {
            // An equation's box follows its letters: the letters take the new size.
            let Control::Equation(equation) = control else { return Err(Failure::UnsupportedContent) };
            let ratio = if growth.1 != 0 {
                f64::from(height) / f64::from(old_height.max(1))
            } else {
                f64::from(width) / f64::from(old_width.max(1))
            };
            let font = ((f64::from(equation.font_size) * ratio / 10.0).round() as u32 * 10).clamp(100, 40_000);
            set_offsets(core, object, horizontal, vertical, &format!(r#","fontSize":{font}"#))?;
        }
        ObjectKind::Picture | ObjectKind::Group | ObjectKind::Chart | ObjectKind::Ole => {
            set_offsets(core, object, horizontal, vertical, &size)?;
            if matches!(kind, ObjectKind::Chart | ObjectKind::Ole) {
                identity_matrix(shape_mut(core, object)?.shape_attr_mut());
            }
        }
        _ => {
            let shape = shape_mut(core, object)?;
            let angle = shape.shape_attr().rotation_angle;
            let own = if angle.rem_euclid(360) == 0 {
                (width, height)
            } else {
                // A turned shape grows with the box around it, its sides swapped when it lies across.
                let attr = shape.shape_attr();
                let scales = (f64::from(width) / f64::from(old_width.max(1)), f64::from(height) / f64::from(old_height.max(1)));
                let (sin, cos) = f64::from(angle).to_radians().sin_cos();
                let (sx, sy) = if sin.abs() > cos.abs() { (scales.1, scales.0) } else { scales };
                (((f64::from(attr.current_width) * sx).round() as u32).max(1), ((f64::from(attr.current_height) * sy).round() as u32).max(1))
            };
            bake_size(shape, own.0, own.1);
            let common = shape.common_mut();
            (common.width, common.height) = turned_box(own.0, own.1, angle);
            (common.horizontal_offset, common.vertical_offset) = (horizontal as u32, vertical as u32);
            if kind == ObjectKind::TextBox {
                core.reflow_text_box_native(section, paragraph, object.control);
            }
        }
    }
    core.relayout_objects_native(&[(section, paragraph)], inline);
    Ok(())
}

fn rotate(core: &mut DocumentCore, object: BodyObjectAddress, angle: i16) -> Result<(), Failure> {
    let angle = angle.rem_euclid(360);
    let BodyParagraph { section, paragraph } = object.anchor;
    let control = control_at(core, object).ok_or(Failure::InvalidRange)?;
    let inline = common_of(control).is_some_and(|common| common.treat_as_char);
    if object.is_inner() && kind_of(control) != Some(ObjectKind::Line) {
        let old = super::object_look::look_of(core, control).ok_or(Failure::UnsupportedContent)?;
        let look = super::object_look::ObjectLook { rotation: angle, ..old.clone() };
        return super::object_look::give_look(core, object, &old, &look);
    }
    match kind_of(control) {
        Some(ObjectKind::Picture) if matches!(control, Control::Picture(_)) => {
            core.set_picture_properties_native(section, paragraph, object.control, &format!(r#"{{"rotationAngle":{angle}}}"#))
                .map_err(|_| Failure::EditFailed)?;
        }
        Some(ObjectKind::Line) => {
            // A line turns by its ends.
            let (_, place) = place_of(core, object).ok_or(Failure::UnsupportedContent)?;
            let Control::Shape(shape) = control else { return Err(Failure::UnsupportedContent) };
            let (points, _) = own_points(shape, place).ok_or(Failure::UnsupportedContent)?;
            let (a, b) = (points[0], points[1]);
            let (cx, cy) = (f64::from(a.0 + b.0) / 2.0, f64::from(a.1 + b.1) / 2.0);
            let (sin, cos) = f64::from(angle).to_radians().sin_cos();
            let turn = |p: (i32, i32)| {
                let (x, y) = (f64::from(p.0) - cx, f64::from(p.1) - cy);
                ((cx + x * cos - y * sin).round() as i32, (cy + x * sin + y * cos).round() as i32)
            };
            if object.is_inner() {
                return inner_line(core, object, turn(a), turn(b));
            }
            set_line(core, object, turn(a), turn(b))?;
        }
        Some(ObjectKind::Rectangle | ObjectKind::TextBox | ObjectKind::Ellipse | ObjectKind::Arc | ObjectKind::Polygon | ObjectKind::Curve) => {
            let vertical = vertical_paper(core, object).is_some();
            let shape = shape_mut(core, object)?;
            let own = {
                let (attr, common) = (shape.shape_attr(), shape.common());
                (if attr.current_width > 0 { attr.current_width } else { common.width },
                    if attr.current_height > 0 { attr.current_height } else { common.height })
            };
            let (width, height) = turned_box(own.0, own.1, angle);
            let common = shape.common_mut();
            let grown = (width as i32 - common.width as i32, height as i32 - common.height as i32);
            let offsets = moved_offsets(vertical, common, (-grown.0 / 2, -grown.1 / 2), grown);
            (common.width, common.height) = (width, height);
            (common.horizontal_offset, common.vertical_offset) = (offsets.0 as u32, offsets.1 as u32);
            // The points take their shown size first, so the turn is all the matrix holds.
            bake_size(shape, own.0, own.1);
            let attr = shape.shape_attr_mut();
            attr.rotation_angle = angle;
            attr.rotation_center = Point { x: width as i32 / 2, y: height as i32 / 2 };
        }
        _ => return Err(Failure::UnsupportedContent),
    }
    core.relayout_objects_native(&[(section, paragraph)], inline);
    Ok(())
}

fn change_connector(core: &mut DocumentCore, object: BodyObjectAddress, link: u8) -> Result<(), Failure> {
    if link > 8 {
        return Err(Failure::InvalidRange);
    }
    let (_, place) = place_of(core, object).ok_or(Failure::UnsupportedContent)?;
    let origin = (units(place.x), units(place.y));
    let (start, end) = {
        let ShapeObject::Line(line) = shape_mut(core, object)? else { return Err(Failure::UnsupportedContent) };
        let Some(connector) = line.connector.as_mut() else { return Err(Failure::UnsupportedContent) };
        connector.link_type = LinkLineType::from_u32(u32::from(link));
        ((origin.0 + line.start.x, origin.1 + line.start.y), (origin.0 + line.end.x, origin.1 + line.end.y))
    };
    if object.is_inner() {
        return inner_line(core, object, start, end);
    }
    set_line(core, object, start, end)?;
    core.relayout_objects_native(&[(object.anchor.section, object.anchor.paragraph)], false);
    Ok(())
}

/// `points` from the paper as the shape's own points, closed by repeating the first one.
fn local_points(points: &[(i32, i32)], closed: bool) -> Result<(Vec<Point>, (i32, i32, i32, i32)), Failure> {
    if points.len() < 2 || points.len() > 4000 {
        return Err(Failure::InvalidRange);
    }
    let bounds = bounds_of(points).ok_or(Failure::InvalidRange)?;
    let mut local: Vec<Point> = points.iter().map(|point| Point { x: point.0 - bounds.0, y: point.1 - bounds.1 }).collect();
    if closed && points.len() >= 3 && points.first() != points.last() {
        let first = Point { x: local[0].x, y: local[0].y };
        local.push(first);
    }
    Ok((local, bounds))
}

fn set_points(core: &mut DocumentCore, object: BodyObjectAddress, points: &[(i32, i32)], closed: bool) -> Result<(), Failure> {
    let (_, place) = place_of(core, object).ok_or(Failure::UnsupportedContent)?;
    let (local, (left, top, right, bottom)) = local_points(points, closed)?;
    let (width, height) = (((right - left) as u32).max(1), ((bottom - top) as u32).max(1));
    let vertical = vertical_paper(core, object).is_some();
    let shape = shape_mut(core, object)?;
    if shape.shape_attr().rotation_angle.rem_euclid(360) != 0 {
        return Err(Failure::UnsupportedContent);
    }
    match shape {
        ShapeObject::Polygon(polygon) => polygon.points = local,
        ShapeObject::Curve(curve) => {
            curve.segment_types = vec![0; local.len().saturating_sub(1)];
            curve.points = local;
        }
        _ => return Err(Failure::UnsupportedContent),
    }
    let common = shape.common_mut();
    let grown = (width as i32 - common.width as i32, height as i32 - common.height as i32);
    let offsets = moved_offsets(vertical, common, (left - units(place.x), top - units(place.y)), grown);
    (common.width, common.height) = (width, height);
    (common.horizontal_offset, common.vertical_offset) = (offsets.0 as u32, offsets.1 as u32);
    let inline = common.treat_as_char;
    own_size(shape.shape_attr_mut(), width, height);
    if object.is_inner() {
        return relayout_inner(core, object, false);
    }
    core.relayout_objects_native(&[(object.anchor.section, object.anchor.paragraph)], inline);
    Ok(())
}

fn no_fill(fill: &mut ::rhwp::model::style::Fill) {
    fill.fill_type = FillType::None;
    fill.solid = None;
}

fn draw(core: &mut DocumentCore, shape: &DrawnShape) -> Result<BodyObjectAddress, Failure> {
    if shape.points.len() < 2 {
        return Err(Failure::InvalidRange);
    }
    let (left, top, right, bottom) = bounds_of(&shape.points).ok_or(Failure::InvalidRange)?;
    let (first, last) = (shape.points[0], shape.points[shape.points.len() - 1]);
    let line = matches!(shape.kind, DrawnKind::Line | DrawnKind::Connector { .. });
    let least = match shape.kind {
        DrawnKind::Line | DrawnKind::Connector { .. } => 0,
        DrawnKind::Polygon { .. } | DrawnKind::Curve => 1,
        _ => MIN_SIDE,
    };
    let (width, height) = (((right - left) as u32).max(least), ((bottom - top) as u32).max(least));
    if width == 0 && height == 0 {
        return Err(Failure::InvalidRange);
    }
    let name = match shape.kind {
        DrawnKind::Line => "line",
        DrawnKind::Rectangle { .. } => "rectangle",
        DrawnKind::Ellipse => "ellipse",
        DrawnKind::Arc => "arc",
        DrawnKind::Polygon { .. } | DrawnKind::Curve => "polygon",
        DrawnKind::TextBox { .. } => "textbox",
        DrawnKind::Connector { .. } => "connector-straight",
    };
    let local = match shape.kind {
        DrawnKind::Polygon { closed } => local_points(&shape.points, closed)?.0,
        DrawnKind::Curve => local_points(&shape.points, false)?.0,
        _ => Vec::new(),
    };
    let anchor = anchor_on_page(core, shape.page, f64::from(top) / UNITS_PER_PIXEL).ok_or(Failure::UnsupportedContent)?;
    let links = super::control_codes::field_ids(core, anchor);
    // The ends are named before the new shape can move the objects' numbers in their paragraph.
    let named = match shape.kind {
        DrawnKind::Connector { start, end, .. } => end_numbers(core, [start, end])?,
        _ => [(0, 0); 2],
    };
    let host = match shape.kind {
        DrawnKind::Connector { start, end, .. } => connector_host([start, end]),
        _ => None,
    };
    let reply = core.create_shape_control_native(
        anchor.section, anchor.paragraph, 0, width, height, left.max(0) as u32, top.max(0) as u32, false, "InFrontOfText", name, false, false, &local,
    ).map_err(|_| Failure::EditFailed)?;
    let control = control_index(&reply).ok_or(Failure::EditFailed)?;
    super::control_codes::repoint_field_ranges(core, anchor, &links)?;
    let object = BodyObjectAddress { anchor, control };
    finish_drawing(shape_mut(core, object)?, shape.kind, (width as i32, height as i32), first, last, named)?;
    if let Some(host) = host {
        return put_beside(core, object, &host, first, last);
    }
    if line {
        set_line(core, object, first, last)?;
    } else {
        let paper = vertical_paper(core, object);
        let common = shape_mut(core, object)?.common_mut();
        let (across, down) = paper_offsets(paper, (left, top), common.width);
        (common.horizontal_offset, common.vertical_offset) = (across as u32, down as u32);
    }
    core.relayout_objects_native(&[(anchor.section, anchor.paragraph)], false);
    Ok(object)
}

/// Fixes the ends of a connector on the objects and sides `named`.
fn fix_ends(shape: &mut ShapeObject, named: [(u32, u32); 2]) -> Result<(), Failure> {
    let ShapeObject::Line(line) = shape else { return Err(Failure::UnsupportedContent) };
    let connector = line.connector.as_mut().ok_or(Failure::UnsupportedContent)?;
    (connector.start_subject_id, connector.start_subject_index) = named[0];
    (connector.end_subject_id, connector.end_subject_index) = named[1];
    Ok(())
}

/// What the engine's own new shape does not know: corners, direction, quarter, fill and ends.
fn finish_drawing(
    made: &mut ShapeObject, kind: DrawnKind, (w, h): (i32, i32), from: (i32, i32), to: (i32, i32), named: [(u32, u32); 2],
) -> Result<(), Failure> {
    if kind == DrawnKind::Curve {
        let ShapeObject::Polygon(polygon) = &*made else { return Err(Failure::EditFailed) };
        let (mut common, mut drawing, points) = (polygon.common.clone(), polygon.drawing.clone(), polygon.points.clone());
        // '$cur', Hangul's id for a curve.
        common.ctrl_id = 0x2463_7572;
        common.description = "곡선입니다.".to_string();
        drawing.shape_attr.ctrl_id = 0x2463_7572;
        let closed = points.first().zip(points.last()).is_some_and(|(a, b)| (a.x, a.y) == (b.x, b.y));
        if points.len() < 4 || !closed {
            no_fill(&mut drawing.fill);
        }
        let segment_types = vec![0; points.len().saturating_sub(1)];
        *made = ShapeObject::Curve(CurveShape { common, drawing, points, segment_types });
        return Ok(());
    }
    match (kind, made) {
        (DrawnKind::Rectangle { round }, ShapeObject::Rectangle(rectangle)) => rectangle.round_rate = round.min(50),
        (DrawnKind::TextBox { vertical: true }, ShapeObject::Rectangle(rectangle)) => {
            let text_box = rectangle.drawing.text_box.as_mut().ok_or(Failure::EditFailed)?;
            text_box.list_attr = (text_box.list_attr & !7) | 1;
        }
        (DrawnKind::Arc, ShapeObject::Arc(arc)) => {
            // A quarter of an ellipse from where the drag began to where it ended.
            let p = |x: i32, y: i32| Point { x, y };
            (arc.center, arc.axis1, arc.axis2) = match (to.0 >= from.0, to.1 >= from.1) {
                (true, true) => (p(0, h), p(w, h), p(0, 0)),
                (false, true) => (p(w, h), p(w, 0), p(0, h)),
                (true, false) => (p(0, 0), p(0, h), p(w, 0)),
                (false, false) => (p(w, 0), p(0, 0), p(w, h)),
            };
            no_fill(&mut arc.drawing.fill);
        }
        (DrawnKind::Polygon { closed: false }, ShapeObject::Polygon(polygon)) => no_fill(&mut polygon.drawing.fill),
        (DrawnKind::Connector { link, .. }, ShapeObject::Line(line)) => {
            let connector = line.connector.as_mut().ok_or(Failure::EditFailed)?;
            connector.link_type = LinkLineType::from_u32(u32::from(link.min(8)));
            (connector.start_subject_id, connector.start_subject_index) = named[0];
            (connector.end_subject_id, connector.end_subject_index) = named[1];
        }
        _ => {}
    }
    Ok(())
}

fn put_picture(
    core: &mut DocumentCore, page: u32, (left, top): (i32, i32), (width, height): (u32, u32), bytes: &[u8],
) -> Result<BodyObjectAddress, Failure> {
    let (format, natural_width, natural_height) = crate::PictureImageFormat::measure(bytes).map_err(|_| Failure::UnsupportedContent)?;
    let anchor = anchor_on_page(core, page, f64::from(top) / UNITS_PER_PIXEL).ok_or(Failure::UnsupportedContent)?;
    let links = super::control_codes::field_ids(core, anchor);
    let reply = core.insert_picture_native(
        anchor.section, anchor.paragraph, 0, &[], bytes, width.max(MIN_SIDE), height.max(MIN_SIDE), natural_width, natural_height,
        format.extension(), "", Some(left.max(0)), Some(top.max(0)),
    ).map_err(|_| Failure::EditFailed)?;
    let control = control_index(&reply).ok_or(Failure::EditFailed)?;
    super::control_codes::repoint_field_ranges(core, anchor, &links)?;
    let top_order = core.document().sections[anchor.section].paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
        .filter_map(common_of).map(|common| common.z_order).max().unwrap_or(0);
    let paper = vertical_paper(core, BodyObjectAddress { anchor, control });
    if let Some(Control::Picture(picture)) = core.document_mut().sections[anchor.section].paragraphs[anchor.paragraph].controls.get_mut(control) {
        if paper.is_some() {
            let (across, down) = paper_offsets(paper, (left.max(0), top.max(0)), picture.common.width);
            (picture.common.horizontal_offset, picture.common.vertical_offset) = (across as u32, down as u32);
        }
        picture.common.z_order = top_order + 1;
        // Hangul numbers a new picture as a picture, so its 캡션 넣기 reads 그림 n.
        picture.common.numbering_type = ::rhwp::model::shape::ObjectNumberingType::Picture;
        picture.common.attr = (picture.common.attr & !(0x7 << 26)) | (1 << 26);
    }
    core.relayout_objects_native(&[(anchor.section, anchor.paragraph)], false);
    Ok(BodyObjectAddress { anchor, control })
}

/// The control number an engine insertion reports.
fn control_index(reply: &str) -> Option<usize> {
    let (_, rest) = reply.split_once("\"controlIdx\":")?;
    rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

#[cfg(test)]
mod vertical_tests {
    use super::{moved_offsets, paper_offsets};
    use ::rhwp::model::shape::{CommonObjAttr, HorzAlign};

    /// Hangul 2024 (12-21): on a page 59528 wide, 가로 10000 and 세로 20000 put a 15000 wide
    /// rectangle 10000 below the top with its right side 20000 from the right edge.
    #[test]
    fn an_object_of_a_vertical_section_is_placed_from_the_right_edge() {
        assert_eq!(paper_offsets(Some(59_528), (24_528, 10_000), 15_000), (10_000, 20_000));
        assert_eq!(paper_offsets(None, (24_528, 10_000), 15_000), (24_528, 10_000));
        let mut common = CommonObjAttr { horizontal_offset: 10_000, vertical_offset: 20_000, ..Default::default() };
        common.horz_align = HorzAlign::Left;
        // Moved 300 to the right and 200 down.
        assert_eq!(moved_offsets(true, &common, (300, 200), (0, 0)), (10_200, 19_700));
        assert_eq!(moved_offsets(false, &common, (300, 200), (0, 0)), (10_300, 20_200));
        // Its left side pulled 500 to the left: the right side stays.
        assert_eq!(moved_offsets(true, &common, (-500, 0), (500, 0)), (10_000, 20_000));
        common.horz_align = HorzAlign::Right;
        assert_eq!(moved_offsets(true, &common, (0, 200), (0, 100)), (9_700, 20_000));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::model::shape::{DrawingObjAttr, RectangleShape};

    fn shape(frame: u32, own: u32) -> Control {
        let mut rectangle = RectangleShape { drawing: DrawingObjAttr { inst_id: own, ..DrawingObjAttr::default() }, ..RectangleShape::default() };
        rectangle.common.instance_id = frame;
        Control::Shape(Box::new(ShapeObject::Rectangle(rectangle)))
    }

    #[test]
    fn an_object_answers_first_to_the_number_its_frame_stands_for() {
        // Frames 7 and 8: the number 8 names the first one, whose frame says 7 + 1.
        let (first, second) = (shape(7, 0), shape(8, 0));
        assert_eq!((answers_to(&first, None, 8), answers_to(&second, None, 8)), (2, 1));
        assert_eq!(answers_to(&second, None, 9), 2);
        assert_eq!(answers_to(&shape(0, 5), None, 5), 2);
        assert_eq!(answers_to(&shape(7, 0), None, 0), 0);
    }
}
