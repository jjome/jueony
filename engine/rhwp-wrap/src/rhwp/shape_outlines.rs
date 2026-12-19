//! 편집 화면에 빠진 그리기 개체: 글자 위에 겹치거나 본문 밖에 놓이거나 돌렸거나 모서리가 둥근
//! 도형과 연결선, 선 끝의 화살표. 끌어서 옮긴 도형이 어디에 놓여도 화면에서 사라지지 않게 한다.

use ::rhwp::renderer::{ArrowStyle, LineStyle, ShapeStyle};
use ::rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType, ShapeTransform};

use super::page_background;
use crate::{BodyObjectAddress, BodyParagraph, Page, PageSimpleShape};

type Corners = Vec<(f64, f64)>;

const MOST_SHAPES: usize = 1024;

fn solid(color: Option<u32>) -> Option<[u8; 3]> {
    color.filter(|color| color >> 24 == 0).map(page_background::rgb)
}

fn stroke(style: &ShapeStyle) -> Option<([u8; 3], f64)> {
    solid(style.stroke_color).filter(|_| style.stroke_width > 0.0).map(|color| (color, style.stroke_width))
}

/// The outline of a rectangle whose corners are round by `radius`.
fn round_rectangle(bounds: BoundingBox, radius: f64) -> Corners {
    let (left, top, right, bottom) = (bounds.x, bounds.y, bounds.x + bounds.width, bounds.y + bounds.height);
    let radius = radius.min(bounds.width / 2.0).min(bounds.height / 2.0).max(0.0);
    if radius < 0.5 {
        return vec![(left, top), (right, top), (right, bottom), (left, bottom)];
    }
    let mut points = Vec::with_capacity(36);
    for (cx, cy, from) in [
        (right - radius, top + radius, -90.0_f64), (right - radius, bottom - radius, 0.0),
        (left + radius, bottom - radius, 90.0), (left + radius, top + radius, 180.0),
    ] {
        for step in 0..=8 {
            let (sin, cos) = (from + f64::from(step) * 90.0 / 8.0).to_radians().sin_cos();
            points.push((cx + radius * cos, cy + radius * sin));
        }
    }
    points
}

fn ellipse(bounds: BoundingBox) -> Corners {
    let (cx, cy) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    (0..64).map(|step| {
        let (sin, cos) = (f64::from(step) * 360.0 / 64.0).to_radians().sin_cos();
        (cx + bounds.width / 2.0 * cos, cy + bounds.height / 2.0 * sin)
    }).collect()
}

/// The points mirrored and turned about the middle of `bounds` as the engine draws them.
fn turned(mut points: Corners, transform: ShapeTransform, bounds: BoundingBox) -> Corners {
    if !transform.has_transform() {
        return points;
    }
    let (cx, cy) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    let (sin, cos) = transform.rotation.to_radians().sin_cos();
    for point in &mut points {
        let x = (point.0 - cx) * if transform.horz_flip { -1.0 } else { 1.0 };
        let y = (point.1 - cy) * if transform.vert_flip { -1.0 } else { 1.0 };
        *point = (cx + x * cos - y * sin, cy + x * sin + y * cos);
    }
    points
}

/// A line end's mark at `tip`, coming from `from`: its closed outline and whether it is filled.
fn arrow_head(arrow: ArrowStyle, size: u8, width: f64, from: (f64, f64), tip: (f64, f64)) -> Option<(Corners, bool)> {
    let length = ((tip.0 - from.0).powi(2) + (tip.1 - from.1).powi(2)).sqrt();
    if arrow == ArrowStyle::None || length < 0.01 {
        return None;
    }
    // Sizes 0 to 8: 작은, 중간, 큰 across × the same along.
    let part = |level: u8| match level { 0 => 2.0, 1 => 3.0, _ => 5.0 };
    let half = (width * part(size / 3)).max(4.0) / 2.0;
    let along = (width * part(size % 3)).max(4.0).min(length);
    let (ux, uy) = ((tip.0 - from.0) / length, (tip.1 - from.1) / length);
    // `back` from the tip along the line and `side` across it.
    let at = |back: f64, side: f64| (tip.0 - ux * back - uy * side, tip.1 - uy * back + ux * side);
    Some(match arrow {
        ArrowStyle::None => return None,
        ArrowStyle::Arrow => (vec![at(0.0, 0.0), at(along, half), at(along, -half)], true),
        ArrowStyle::ConcaveArrow => (vec![at(0.0, 0.0), at(along, half), at(along * 0.7, 0.0), at(along, -half)], true),
        ArrowStyle::Diamond | ArrowStyle::OpenDiamond => (
            vec![at(-along / 2.0, 0.0), at(0.0, half), at(along / 2.0, 0.0), at(0.0, -half)], arrow == ArrowStyle::Diamond,
        ),
        ArrowStyle::Square | ArrowStyle::OpenSquare => (
            vec![at(-along / 2.0, half), at(along / 2.0, half), at(along / 2.0, -half), at(-along / 2.0, -half)], arrow == ArrowStyle::Square,
        ),
        ArrowStyle::Circle | ArrowStyle::OpenCircle => (
            (0..16).map(|step| {
                let (sin, cos) = (f64::from(step) * 22.5).to_radians().sin_cos();
                at(along / 2.0 * cos, half * sin)
            }).collect(),
            arrow == ArrowStyle::Circle,
        ),
    })
}

fn add_arrows(page: &mut Page, owner: BodyObjectAddress, style: &LineStyle, points: &[(f64, f64)]) {
    let Some(color) = solid(Some(style.color)) else { return };
    // The line's last stretch before each end, past points that stand on the end itself.
    let apart = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs() > 0.5;
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else { return };
    let ends = [
        (style.start_arrow, style.start_arrow_size, points.iter().copied().find(|point| apart(*point, first)), first),
        (style.end_arrow, style.end_arrow_size, points.iter().rev().copied().find(|point| apart(*point, last)), last),
    ];
    for (arrow, size, from, tip) in ends {
        let Some(from) = from else { continue };
        let Some((points, filled)) = arrow_head(arrow, size, style.width, from, tip) else { continue };
        page.simple_shape_owners.push(Some(owner));
        page.simple_shapes.push(PageSimpleShape::Path {
            points, closed: true, fill: Some(if filled { color } else { [255, 255, 255] }), stroke: Some((color, style.width.clamp(0.5, 1.5))),
        });
    }
}

fn shown_already(page: &Page, owner: BodyObjectAddress) -> bool {
    page.simple_shape_owners.contains(&Some(owner))
        || page.text_boxes.iter().any(|item| item.owner == owner)
        || page.rotated_text_boxes.iter().any(|item| item.owner == owner)
        || page.basic_rectangle.iter()
            .chain(page.basic_rectangle_pair.iter().flatten())
            .chain(page.basic_rectangle_triple.iter().flatten())
            .chain(&page.basic_rectangle_set)
            .any(|item| item.owner == owner)
}

fn add_shapes(node: &RenderNode, page: &mut Page, order: &mut Vec<BodyObjectAddress>) {
    if !node.visible || node.editor_only || page.simple_shapes.len() >= MOST_SHAPES {
        return;
    }
    let owner = |section: Option<usize>, paragraph: Option<usize>, control: Option<usize>, cell: Option<usize>| {
        if cell.is_some() {
            return None;
        }
        Some(BodyObjectAddress { anchor: BodyParagraph { section: section?, paragraph: paragraph? }, control: control? })
    };
    let (owner, points, closed, style, line) = match &node.node_type {
        RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage | RenderNodeType::FootnoteArea
        | RenderNodeType::Table(_) | RenderNodeType::TextBox | RenderNodeType::Group(_) => return,
        RenderNodeType::Rectangle(item) => (
            owner(item.section_index, item.para_index, item.control_index, item.cell_index),
            turned(round_rectangle(node.bbox, item.corner_radius), item.transform, node.bbox), true,
            Some((&item.style, item.gradient.as_ref())), None,
        ),
        RenderNodeType::Ellipse(item) => (
            owner(item.section_index, item.para_index, item.control_index, item.cell_index),
            turned(ellipse(node.bbox), item.transform, node.bbox), true, Some((&item.style, item.gradient.as_ref())), None,
        ),
        RenderNodeType::Line(item) => (
            owner(item.section_index, item.para_index, item.control_index, item.cell_index),
            turned(vec![(item.x1, item.y1), (item.x2, item.y2)], item.transform, node.bbox), false, None, Some(&item.style),
        ),
        RenderNodeType::Path(item) => {
            let (points, closed) = super::flatten_path(&item.commands);
            (
                owner(item.section_index, item.para_index, item.control_index, item.cell_index),
                turned(points, item.transform, node.bbox), closed, Some((&item.style, item.gradient.as_ref())), item.line_style.as_ref(),
            )
        }
        _ => {
            for child in &node.children {
                add_shapes(child, page, order);
            }
            return;
        }
    };
    let Some(owner) = owner else {
        for child in &node.children {
            add_shapes(child, page, order);
        }
        return;
    };
    order.push(owner);
    let finite = points.iter().all(|(x, y)| x.is_finite() && y.is_finite());
    if points.len() < 2 || points.len() > 8192 || !finite {
        return;
    }
    if !shown_already(page, owner) {
        let (fill, stroke) = match (style, line) {
            (Some((style, gradient)), _) => (
                solid(style.fill_color).or_else(|| gradient.and_then(|gradient| solid(gradient.colors.first().copied()))).filter(|_| closed),
                stroke(style),
            ),
            (None, Some(line)) => (None, solid(Some(line.color)).filter(|_| line.width > 0.0).map(|color| (color, line.width))),
            (None, None) => (None, None),
        };
        if fill.is_some() || stroke.is_some() {
            page.simple_shape_owners.push(Some(owner));
            page.simple_shapes.push(PageSimpleShape::Path { points: points.clone(), closed, fill, stroke });
        }
    }
    if let Some(line) = line {
        add_arrows(page, owner, line, &points);
    }
}

/// Adds the drawing objects `page` does not show yet, and every line end's mark, in the order
/// the engine paints the shapes.
pub(super) fn draw_remaining(core: &::rhwp::DocumentCore, root: &RenderNode, page: &mut Page) {
    if page.simple_shapes.len() != page.simple_shape_owners.len() {
        return;
    }
    let mut order = Vec::new();
    add_shapes(root, page, &mut order);
    let place = |owner: &Option<BodyObjectAddress>| owner.and_then(|owner| order.iter().position(|known| *known == owner));
    let mut together: Vec<_> = page.simple_shape_owners.drain(..).zip(page.simple_shapes.drain(..)).collect();
    together.sort_by_key(|(owner, _)| place(owner));
    for (owner, shape) in together {
        // 글 뒤로: painted under the text, as 글자 겹치기's shapes are.
        let shape = match shape {
            PageSimpleShape::Path { points, closed: true, fill, stroke } if owner.is_some_and(|owner| behind_text(core, owner)) =>
                PageSimpleShape::Mark { points, fill, stroke },
            shape => shape,
        };
        page.simple_shape_owners.push(owner);
        page.simple_shapes.push(shape);
    }
}

fn behind_text(core: &::rhwp::DocumentCore, owner: BodyObjectAddress) -> bool {
    use ::rhwp::model::{control::Control, shape::TextWrap};
    matches!(
        super::body_paragraph(core, owner.anchor).and_then(|paragraph| paragraph.controls.get(owner.control)),
        Some(Control::Shape(shape)) if shape.common().text_wrap == TextWrap::BehindText
    )
}
