//! 크기, 회전, 대칭, 기울이기 of a body object on the engine's model: its frame, its own size, its
//! points and the rendering matrix Hangul draws it by.
//!
//! An object turned or slanted is drawn from its own box (`current_*`) inside the frame that holds
//! it (`common`), about the middle both share; the matrix of `renderingInfo` carries the same turn.
//! A straight line keeps the turn in its end points, and a group gives it to every object in it.

use ::rhwp::model::control::Control;
use ::rhwp::model::image::Picture;
use ::rhwp::model::shape::{CommonObjAttr, ShapeComponentAttr, ShapeObject};
use ::rhwp::model::{Padding, Point};

use super::object_look::{ObjectKind, ObjectLook};
use crate::EditDocumentError;

/// 회전각, 좌우·상하 대칭 and 기울이기.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Turn {
    pub rotation: i16,
    pub flip: [bool; 2],
    pub skew: [i16; 2],
}

/// An affine map: (x, y) → (a·x + b·y + tx, c·x + d·y + ty), in the engine's matrix order.
type Matrix = [f64; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn compose(m: &Matrix, n: &Matrix) -> Matrix {
    [
        m[0] * n[0] + m[1] * n[3], m[0] * n[1] + m[1] * n[4], m[0] * n[2] + m[1] * n[5] + m[2],
        m[3] * n[0] + m[4] * n[3], m[3] * n[1] + m[4] * n[4], m[3] * n[2] + m[4] * n[5] + m[5],
    ]
}

fn invert(m: &Matrix) -> Option<Matrix> {
    let det = m[0] * m[4] - m[1] * m[3];
    if det.abs() < 1e-9 || !det.is_finite() {
        return None;
    }
    let (a, b, c, d) = (m[4] / det, -m[1] / det, -m[3] / det, m[0] / det);
    Some([a, b, -(a * m[2] + b * m[5]), c, d, -(c * m[2] + d * m[5])])
}

fn map(m: &Matrix, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5])
}

impl Turn {
    fn is_plain(&self) -> bool {
        self.rotation.rem_euclid(360) == 0 && self.flip == [false; 2] && self.skew == [0; 2]
    }

    /// Takes a box of `width`×`height` at the origin to its turned place, whose frame again starts
    /// at the origin; with the frame's size. Same order as the engine's `ShapeTransform`: slanted,
    /// turned, then mirrored (an object mirrored once turns the other way).
    fn matrix(&self, width: f64, height: f64) -> (Matrix, f64, f64) {
        let mirrored = self.flip[0] ^ self.flip[1];
        let angle = f64::from(if mirrored { -self.rotation } else { self.rotation }).to_radians();
        let (sin, cos) = angle.sin_cos();
        // 기울이기 as Hangul 2024 counts it (12-23): 가로 10° writes -tan 10° beside the 1.
        let [kx, ky] = self.skew.map(|angle| -f64::from(angle).to_radians().tan());
        let sx = if self.flip[0] { -1.0 } else { 1.0 };
        let sy = if self.flip[1] { -1.0 } else { 1.0 };
        let (a, b) = ((cos - sin * ky) * sx, (cos * kx - sin) * sx);
        let (c, d) = ((sin + cos * ky) * sy, (sin * kx + cos) * sy);
        let corners = [(0.0, 0.0), (width, 0.0), (0.0, height), (width, height)].map(|(x, y): (f64, f64)| (a * x + b * y, c * x + d * y));
        let low = corners.iter().fold((f64::MAX, f64::MAX), |low, at| (low.0.min(at.0), low.1.min(at.1)));
        let high = corners.iter().fold((f64::MIN, f64::MIN), |high, at| (high.0.max(at.0), high.1.max(at.1)));
        ([a, b, -low.0, c, d, -low.1], high.0 - low.0, high.1 - low.1)
    }
}

/// The turn an object's attributes hold.
pub(super) fn turn_of(kind: ObjectKind, attr: &ShapeComponentAttr) -> Turn {
    if kind == ObjectKind::Line {
        return Turn::default();
    }
    let skew = ::rhwp::renderer::layout::shape_skew(attr);
    Turn {
        rotation: attr.rotation_angle.rem_euclid(360),
        flip: [attr.horz_flip, attr.vert_flip],
        skew: [-skew.0.round() as i16, -skew.1.round() as i16],
    }
}

/// An object's own size: the frame, or the box inside it when it is turned.
pub(super) fn own_size(common: &CommonObjAttr, attr: &ShapeComponentAttr, turn: &Turn, margin: Option<&Padding>) -> (u32, u32) {
    if turn.is_plain() || attr.current_width == 0 || attr.current_height == 0 {
        (common.width, common.height)
    } else {
        // 그림 여백 stands around the picture inside its own box.
        let (across, down) = margin.map_or((0, 0), margin_sides);
        (attr.current_width + across, attr.current_height + down)
    }
}

/// What 그림 여백 takes across and down.
fn margin_sides(margin: &Padding) -> (u32, u32) {
    let side = |a: i16, b: i16| (i32::from(a.max(0)) + i32::from(b.max(0))) as u32;
    (side(margin.left, margin.right), side(margin.top, margin.bottom))
}

/// `renderingInfo` bytes: the translation, then for each level a scale and a rotation matrix.
fn rendering_bytes(moved: &Matrix, pairs: &[(Matrix, Matrix)]) -> Vec<u8> {
    let mut bytes = (pairs.len() as u16).to_le_bytes().to_vec();
    let matrices = std::iter::once(moved).chain(pairs.iter().flat_map(|(scale, turn)| [scale, turn]));
    for value in matrices.flatten() {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

/// Stores `turn × scale` as an object's rendering matrix.
fn set_rendering(attr: &mut ShapeComponentAttr, scale: Matrix, turn: Matrix) {
    set_rendering_from(attr, scale, turn, (0, 0));
}

/// `turn` about the middle of a box of `own` size, with six decimals of the turn as Hangul keeps.
fn about_middle(turn: &Matrix, own: (u32, u32)) -> Matrix {
    let six = |value: f64| (value * 1e6).round() / 1e6;
    let (a, b, c, d) = (six(turn[0]), six(turn[1]), six(turn[3]), six(turn[4]));
    let (cx, cy) = (f64::from(own.0) / 2.0, f64::from(own.1) / 2.0);
    [a, b, cx - a * cx - b * cy, c, d, cy - c * cx - d * cy]
}

/// [`set_rendering`] with the shape's offset: Hangul 2024 (12-23) writes half of what a turned
/// shape's frame grew by there (15000 x 10500 turned 90° gives -2250, 2250), moves by it in the
/// translation matrix and takes it out of the turn, so the whole transform stays the same.
fn set_rendering_from(attr: &mut ShapeComponentAttr, scale: Matrix, turn: Matrix, offset: (i32, i32)) {
    // A right-angle turn is written with 0 and ±1, not 6.1e-17.
    let snap = |value: f64| if value.abs() < 1e-12 { 0.0 } else if (value.abs() - 1.0).abs() < 1e-12 { value.signum() } else { value };
    let turn = [snap(turn[0]), snap(turn[1]), turn[2], snap(turn[3]), snap(turn[4]), turn[5]];
    let (across, down) = (f64::from(offset.0), f64::from(offset.1));
    let moved = [1.0, 0.0, across, 0.0, 1.0, down];
    let mut apart = [turn[0], turn[1], turn[2] - across, turn[3], turn[4], turn[5] - down];
    if offset != (0, 0) {
        // Hangul 2024 (12-23) keeps six decimals of the turn and turns about the middle of the
        // shape's own box: 15000 x 10500 at 30° gives 0.866025, -0.5, 3629.8125, 0.5, 0.866025,
        // -3046.63125.
        apart = about_middle(&turn, (attr.current_width, attr.current_height));
    }
    (attr.offset_x, attr.offset_y) = offset;
    let mut pairs = vec![(scale, apart)];
    pairs.resize(usize::from(attr.group_level) + 1, (IDENTITY, IDENTITY));
    attr.raw_rendering = rendering_bytes(&moved, &pairs);
    let mut whole = compose(&turn, &scale);
    if turn == IDENTITY {
        // A slant alone: the move is not part of the turn.
        whole[2] += across;
        whole[5] += down;
    }
    [attr.render_sx, attr.render_b, attr.render_tx, attr.render_c, attr.render_sy, attr.render_ty] = whole;
}

/// What an object inside a group is drawn by now.
fn rendering(attr: &ShapeComponentAttr) -> Matrix {
    [attr.render_sx, attr.render_b, attr.render_tx, attr.render_c, attr.render_sy, attr.render_ty]
}

/// Gives every object in a group `change`, in the group's coordinates.
fn change_children(children: &mut [ShapeObject], change: &Matrix) {
    for child in children {
        let attr = child.shape_attr_mut();
        let now = rendering(attr);
        set_rendering(attr, now, *change);
        if let ShapeObject::Group(group) = child {
            change_children(&mut group.children, change);
        }
    }
}

/// An object's points stretched by (x, y), so its own coordinates are its size again.
fn stretch(shape: &mut ShapeObject, (x, y): (f64, f64), size: (u32, u32)) {
    let scale = |point: &mut Point| {
        point.x = (f64::from(point.x) * x).round() as i32;
        point.y = (f64::from(point.y) * y).round() as i32;
    };
    match shape {
        ShapeObject::Rectangle(rectangle) => {
            let (width, height) = (size.0 as i32, size.1 as i32);
            rectangle.x_coords = [0, width, width, 0];
            rectangle.y_coords = [0, 0, height, height];
        }
        ShapeObject::Line(line) => {
            scale(&mut line.start);
            scale(&mut line.end);
            for point in line.connector.iter_mut().flat_map(|connector| &mut connector.control_points) {
                point.x = (f64::from(point.x) * x).round() as i32;
                point.y = (f64::from(point.y) * y).round() as i32;
            }
        }
        ShapeObject::Ellipse(ellipse) => {
            for point in [
                &mut ellipse.center, &mut ellipse.axis1, &mut ellipse.axis2, &mut ellipse.start1,
                &mut ellipse.end1, &mut ellipse.start2, &mut ellipse.end2,
            ] {
                scale(point);
            }
        }
        ShapeObject::Arc(arc) => [&mut arc.center, &mut arc.axis1, &mut arc.axis2].into_iter().for_each(scale),
        ShapeObject::Polygon(polygon) => polygon.points.iter_mut().for_each(scale),
        ShapeObject::Curve(curve) => curve.points.iter_mut().for_each(scale),
        ShapeObject::Ole(ole) => {
            ole.extent_x = size.0 as i32;
            ole.extent_y = size.1 as i32;
        }
        ShapeObject::Group(_) | ShapeObject::Picture(_) | ShapeObject::Chart(_) => {}
    }
}

/// A straight or connecting line takes the turn in its points; its new size.
fn turn_line(shape: &mut ShapeObject, turn: &Turn, size: (u32, u32)) -> (u32, u32) {
    let ShapeObject::Line(line) = shape else { return size };
    let (matrix, _, _) = turn.matrix(f64::from(size.0), f64::from(size.1));
    let at = |x: i32, y: i32| {
        let (x, y) = map(&matrix, f64::from(x), f64::from(y));
        (x.round() as i32, y.round() as i32)
    };
    (line.start.x, line.start.y) = at(line.start.x, line.start.y);
    (line.end.x, line.end.y) = at(line.end.x, line.end.y);
    for point in line.connector.iter_mut().flat_map(|connector| &mut connector.control_points) {
        (point.x, point.y) = at(point.x, point.y);
    }
    // The frame closes on the line itself, not on the old frame's turned corners.
    let mut xs = vec![line.start.x, line.end.x];
    let mut ys = vec![line.start.y, line.end.y];
    for point in line.connector.iter().flat_map(|connector| &connector.control_points) {
        xs.push(point.x);
        ys.push(point.y);
    }
    let (left, right) = (xs.iter().copied().min().unwrap_or(0), xs.iter().copied().max().unwrap_or(0));
    let (top, bottom) = (ys.iter().copied().min().unwrap_or(0), ys.iter().copied().max().unwrap_or(0));
    line.start = Point { x: line.start.x - left, y: line.start.y - top };
    line.end = Point { x: line.end.x - left, y: line.end.y - top };
    for point in line.connector.iter_mut().flat_map(|connector| &mut connector.control_points) {
        point.x -= left;
        point.y -= top;
    }
    ((right - left).max(1) as u32, (bottom - top).max(1) as u32)
}

/// Sets an object's size, place and turn from `old` to `look`. A turn keeps the middle where it was.
pub(super) fn place(control: &mut Control, old: &ObjectLook, look: &ObjectLook) -> Result<(), EditDocumentError> {
    let turn = Turn { rotation: look.rotation.rem_euclid(360), flip: look.flip, skew: look.skew };
    let was = Turn { rotation: old.rotation.rem_euclid(360), flip: old.flip, skew: old.skew };
    let resized = (old.width, old.height, old.width_basis, old.height_basis) != (look.width, look.height, look.width_basis, look.height_basis);
    let same_shape = turn == was && !resized;
    let set_offsets = |common: &mut CommonObjAttr, shift: (i32, i32)| {
        common.horizontal_offset = look.horz_offset.saturating_add(shift.0) as u32;
        common.vertical_offset = look.vert_offset.saturating_add(shift.1) as u32;
    };
    if let Control::Equation(equation) = control {
        if turn != was {
            return Err(EditDocumentError::UnsupportedContent);
        }
        equation.common.width = look.width;
        equation.common.height = look.height;
        set_offsets(&mut equation.common, (0, 0));
        return Ok(());
    }
    // A relative size says how much of the paper or the page it takes; the own size then keeps.
    let relative = look.width_basis != 4 || look.height_basis != 4;
    let (kind, frame) = {
        let parts = super::object_look::parts(control).ok_or(EditDocumentError::UnsupportedContent)?;
        (parts.kind, (parts.common.width, parts.common.height))
    };
    if matches!(kind, ObjectKind::Ole | ObjectKind::Chart) && turn != was {
        return Err(EditDocumentError::UnsupportedContent);
    }
    // A turn moves the offset so the middle stays; a centred or inline object needs no move.
    let keep_middle = |new: (u32, u32)| {
        if look.treat_as_char || turn == was {
            return (0, 0);
        }
        let half = |old: u32, new: u32, centred: bool| if centred { 0 } else { (old as i32 - new as i32) / 2 };
        (half(frame.0, new.0, look.horz_align == 1), half(frame.1, new.1, look.vert_align == 1))
    };
    let picture = match control {
        Control::Picture(picture) => Some(picture.as_mut()),
        Control::Shape(shape) => match shape.as_mut() {
            ShapeObject::Picture(picture) => Some(picture.as_mut()),
            _ => None,
        },
        _ => None,
    };
    if let Some(picture) = picture {
        if relative && !same_shape {
            picture.common.width = look.width;
            picture.common.height = look.height;
        } else if !same_shape {
            place_picture(picture, (look.width, look.height), &turn);
        }
        let new = (picture.common.width, picture.common.height);
        set_offsets(&mut picture.common, keep_middle(new));
        return Ok(());
    }
    let Control::Shape(shape) = control else { return Err(EditDocumentError::UnsupportedContent) };
    if same_shape || relative {
        let common = shape.common_mut();
        if !same_shape {
            common.width = look.width;
            common.height = look.height;
        }
        set_offsets(common, (0, 0));
        return Ok(());
    }
    let size = (look.width, look.height);
    if let ShapeObject::Group(group) = shape.as_mut() {
        let own = (f64::from(old.width.max(1)), f64::from(old.height.max(1)));
        let (before, _, _) = was.matrix(own.0, own.1);
        let (after, width, height) = turn.matrix(f64::from(size.0), f64::from(size.1));
        let stretched = [f64::from(size.0) / own.0, 0.0, 0.0, 0.0, f64::from(size.1) / own.1, 0.0];
        let change = compose(&compose(&after, &stretched), &invert(&before).ok_or(EditDocumentError::EditFailed)?);
        change_children(&mut group.children, &change);
        let attr = &mut group.shape_attr;
        write_turn(attr, &turn);
        attr.current_width = size.0;
        attr.current_height = size.1;
        let frame = (width.round().max(1.0) as u32, height.round().max(1.0) as u32);
        let scale = [
            f64::from(size.0) / f64::from(attr.original_width.max(1)), 0.0, 0.0, 0.0,
            f64::from(size.1) / f64::from(attr.original_height.max(1)), 0.0,
        ];
        set_rendering(attr, scale, after);
        attr.rotation_center = Point { x: (frame.0 / 2) as i32, y: (frame.1 / 2) as i32 };
        group.common.width = frame.0;
        group.common.height = frame.1;
        set_offsets(&mut group.common, keep_middle(frame));
        return Ok(());
    }
    let attr = shape.shape_attr();
    let original = (attr.original_width.max(1), attr.original_height.max(1));
    let ratio = (f64::from(size.0) / f64::from(original.0), f64::from(size.1) / f64::from(original.1));
    stretch(shape, ratio, size);
    let mut own = size;
    let mut frame = size;
    let mut matrix = IDENTITY;
    // The turned frame before rounding: Hangul 2024 (12-23) rounds its half, not half of the
    // rounded frame (15000 x 10500 turned 30° gives the offset 1620, 3047).
    let mut exact: Option<(f64, f64)> = None;
    if kind == ObjectKind::Line {
        if !turn.is_plain() {
            own = turn_line(shape, &turn, size);
            frame = own;
        }
    } else {
        write_turn(shape.shape_attr_mut(), &turn);
        if !turn.is_plain() {
            let (turned, width, height) = turn.matrix(f64::from(size.0), f64::from(size.1));
            matrix = turned;
            frame = (width.round().max(1.0) as u32, height.round().max(1.0) as u32);
            exact = Some((width, height));
        }
    }
    let attr = shape.shape_attr_mut();
    attr.original_width = own.0;
    attr.original_height = own.1;
    attr.current_width = own.0;
    attr.current_height = own.1;
    attr.original_width_was_zero = false;
    attr.original_height_was_zero = false;
    attr.current_width_was_zero = false;
    attr.current_height_was_zero = false;
    let (wide, high) = exact.unwrap_or((f64::from(frame.0), f64::from(frame.1)));
    attr.rotation_center = Point { x: (frame.0 / 2) as i32, y: (frame.1 / 2) as i32 };
    let mut offset = (0, 0);
    if kind != ObjectKind::Line && attr.group_level == 0 && turn.rotation != 0 {
        if turn.skew == [0; 2] {
            // Hangul 2024 (12-23): the corners of the shape's own box, turned about its middle with
            // six decimals, are rounded one by one; the frame closes on them and the offset is
            // how far the first of them lies before the box (200° gives 17686 x 14998, not the
            // rounded 17686.6 x 14997.1).
            let about = about_middle(&matrix, own);
            let corners = [(0.0, 0.0), (f64::from(own.0), 0.0), (0.0, f64::from(own.1)), (f64::from(own.0), f64::from(own.1))]
                .map(|(x, y)| map(&about, x, y));
            let low = corners.iter().fold((f64::MAX, f64::MAX), |low, at| (low.0.min(at.0), low.1.min(at.1)));
            let high = corners.iter().fold((f64::MIN, f64::MIN), |high, at| (high.0.max(at.0), high.1.max(at.1)));
            let (low, high) = ((low.0.round() as i32, low.1.round() as i32), (high.0.round() as i32, high.1.round() as i32));
            offset = (-low.0, -low.1);
            frame = ((high.0 - low.0).max(1) as u32, (high.1 - low.1).max(1) as u32);
            attr.rotation_center = Point { x: (own.0 / 2) as i32 + offset.0, y: (own.1 / 2) as i32 + offset.1 };
        } else {
            offset = (((wide - f64::from(own.0)) / 2.0).round() as i32, ((high - f64::from(own.1)) / 2.0).round() as i32);
        }
    }
    let mut scale = IDENTITY;
    let slanted_only = kind != ObjectKind::Line && attr.group_level == 0 && turn.rotation == 0 && turn.flip == [false; 2] && turn.skew != [0; 2];
    if slanted_only {
        // Hangul 2024 (12-23) keeps a slant alone in the scale matrix with six decimals, closes the
        // frame on the rounded corners, moves by how far the first lies before the box and leaves
        // the object's place as it was (15000 x 10500 slanted 10° across: -0.176327, 1851, 16851).
        let six = |value: f64| (value * 1e6).round() / 1e6;
        let shear = [1.0, six(matrix[1]), 0.0, six(matrix[3]), 1.0, 0.0];
        let corners = [(0.0, 0.0), (f64::from(own.0), 0.0), (0.0, f64::from(own.1)), (f64::from(own.0), f64::from(own.1))]
            .map(|(x, y)| map(&shear, x, y));
        let low = corners.iter().fold((f64::MAX, f64::MAX), |low, at| (low.0.min(at.0), low.1.min(at.1)));
        let high = corners.iter().fold((f64::MIN, f64::MIN), |high, at| (high.0.max(at.0), high.1.max(at.1)));
        let (low, high) = ((low.0.round() as i32, low.1.round() as i32), (high.0.round() as i32, high.1.round() as i32));
        offset = (-low.0, -low.1);
        frame = ((high.0 - low.0).max(1) as u32, (high.1 - low.1).max(1) as u32);
        attr.rotation_center = Point { x: (frame.0 / 2) as i32, y: (frame.1 / 2) as i32 };
        scale = shear;
        matrix = IDENTITY;
    }
    // A turn and a slant together, as Hangul 2024 writes them (12-23): the slant in the scale matrix,
    // the turn about the middle of the shape's own box in the rotation matrix, the frame closed on the
    // rounded corners of both, and the place moved as for the turn alone (15000 x 10500 at 30° and
    // 10°: offset 3224, 3047, frame 19844 x 15668).
    let mut middle_frame = None;
    if kind != ObjectKind::Line && attr.group_level == 0 && turn.rotation != 0 && turn.flip == [false; 2] && turn.skew != [0; 2] {
        let six = |value: f64| (value * 1e6).round() / 1e6;
        let (wide, high) = (f64::from(own.0), f64::from(own.1));
        let plain = Turn { rotation: turn.rotation, flip: [false; 2], skew: [0; 2] }.matrix(wide, high).0;
        let slant = Turn { rotation: 0, flip: [false; 2], skew: turn.skew }.matrix(wide, high).0;
        let shear = [1.0, six(slant[1]), 0.0, six(slant[3]), 1.0, 0.0];
        let about = about_middle(&plain, own);
        let rounded = |by: &Matrix| {
            let corners = [(0.0, 0.0), (wide, 0.0), (0.0, high), (wide, high)].map(|(x, y)| map(by, x, y));
            let low = corners.iter().fold((f64::MAX, f64::MAX), |low, at| (low.0.min(at.0), low.1.min(at.1)));
            let top = corners.iter().fold((f64::MIN, f64::MIN), |top, at| (top.0.max(at.0), top.1.max(at.1)));
            ((low.0.round() as i32, low.1.round() as i32), (top.0.round() as i32, top.1.round() as i32))
        };
        let (low, top) = rounded(&compose(&about, &shear));
        offset = (-low.0, -low.1);
        frame = ((top.0 - low.0).max(1) as u32, (top.1 - low.1).max(1) as u32);
        attr.rotation_center = Point { x: (frame.0 / 2) as i32, y: (frame.1 / 2) as i32 };
        let (turned_low, turned_top) = rounded(&about);
        middle_frame = Some(((turned_top.0 - turned_low.0).max(1) as u32, (turned_top.1 - turned_low.1).max(1) as u32));
        scale = shear;
        matrix = [about[0], about[1], about[2] + f64::from(offset.0), about[3], about[4], about[5] + f64::from(offset.1)];
    }
    set_rendering_from(attr, scale, matrix, offset);
    if let Some(text_box) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
        text_box.max_width = own.0;
    }
    let common = shape.common_mut();
    common.width = frame.0;
    common.height = frame.1;
    set_offsets(common, if slanted_only { (0, 0) } else { keep_middle(middle_frame.unwrap_or(frame)) });
    Ok(())
}

fn write_turn(attr: &mut ShapeComponentAttr, turn: &Turn) {
    attr.rotation_angle = turn.rotation;
    [attr.horz_flip, attr.vert_flip] = turn.flip;
    attr.flip = (attr.flip & !3) | u32::from(turn.flip[0]) | u32::from(turn.flip[1]) << 1;
}

/// A picture keeps its original size; its frame closes on the turned picture.
fn place_picture(picture: &mut Picture, size: (u32, u32), turn: &Turn) {
    let outer = size;
    let (across, down) = margin_sides(&picture.padding);
    let size = (size.0.saturating_sub(across).max(1), size.1.saturating_sub(down).max(1));
    let attr = &mut picture.shape_attr;
    write_turn(attr, turn);
    attr.current_width = size.0;
    attr.current_height = size.1;
    attr.current_width_was_zero = false;
    attr.current_height_was_zero = false;
    let (matrix, width, height) = if turn.is_plain() {
        (IDENTITY, f64::from(outer.0), f64::from(outer.1))
    } else {
        turn.matrix(f64::from(size.0), f64::from(size.1))
    };
    let ratio = |current: u32, original: u32| if original > 0 { f64::from(current) / f64::from(original) } else { 1.0 };
    let scale = [ratio(size.0, attr.original_width), 0.0, 0.0, 0.0, ratio(size.1, attr.original_height), 0.0];
    set_rendering(attr, scale, matrix);
    let frame = (width.round().max(1.0) as u32, height.round().max(1.0) as u32);
    attr.rotation_center = Point { x: (frame.0 / 2) as i32, y: (frame.1 / 2) as i32 };
    picture.common.width = frame.0;
    picture.common.height = frame.1;
}
