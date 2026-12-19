//! What the pointer tools draw over the page: handles and the turning knob of chosen objects,
//! the live outline of a drag, 다각형 편집's points, guide lines and the 격자.

use std::cell::RefCell;

use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D_RECT_F},
    D2D1_ELLIPSE, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows_numerics::Vector2;

use super::{Page, rgb};
use crate::object_grid;

/// Half a handle's side, and how far above the object its turning knob stands, on the screen.
pub(crate) const HANDLE: f64 = 3.5;
pub(crate) const KNOB: f64 = 22.0;

/// A box as left, top, right and bottom in page DIPs.
pub(crate) type Box4 = (f64, f64, f64, f64);

#[derive(Clone, Debug, Default)]
pub(crate) struct Overlay {
    /// Chosen objects that take the eight handles.
    pub(crate) frames: Vec<Box4>,
    /// Chosen objects that may only be looked at or moved (개체 보호, 크기 고정): an outline.
    pub(crate) fixed: Vec<Box4>,
    /// Whether the one framed object can be turned.
    pub(crate) knob: bool,
    /// Line ends and polygon points, as round handles.
    pub(crate) points: Vec<(f64, f64)>,
    /// The picked polygon point, filled.
    pub(crate) picked: Option<(f64, f64)>,
    /// Live outlines: their points and whether each closes.
    pub(crate) ghosts: Vec<(Vec<(f64, f64)>, bool)>,
    /// Guide lines shown while dragging: (upright, place, from, to).
    pub(crate) lines: Vec<(bool, f64, f64, f64)>,
    /// Where a connector can be fixed.
    pub(crate) joints: Vec<(f64, f64)>,
}

thread_local! {
    static OVERLAY: RefCell<Overlay> = RefCell::new(Overlay::default());
}

/// Changes what is drawn over the page at the next paint.
pub(crate) fn change(edit: impl FnOnce(&mut Overlay)) {
    OVERLAY.with_borrow_mut(edit);
}

/// Takes the live outline and the guide lines of a drag away.
pub(crate) fn end_drag() {
    change(|overlay| {
        overlay.ghosts.clear();
        overlay.lines.clear();
        overlay.joints.clear();
    });
}

/// The eight handle places of a box: corners, then the middles of top, bottom, left and right.
pub(crate) fn handle_places((left, top, right, bottom): Box4) -> [(f64, f64); 8] {
    let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    [(left, top), (right, top), (left, bottom), (right, bottom), (x, top), (x, bottom), (left, y), (right, y)]
}

struct Pen<'a> {
    target: &'a ID2D1HwndRenderTarget,
    brush: &'a ID2D1SolidColorBrush,
    page: &'a Page,
}

impl Pen<'_> {
    fn at(&self, (x, y): (f64, f64)) -> Vector2 {
        Vector2 { X: self.page.left + x as f32 * self.page.zoom, Y: self.page.top + y as f32 * self.page.zoom }
    }

    fn colour(&self, [red, green, blue]: [u8; 3]) {
        unsafe { self.brush.SetColor(&rgb(red, green, blue)) };
    }

    fn line(&self, from: (f64, f64), to: (f64, f64), width: f32) {
        unsafe { self.target.DrawLine(self.at(from), self.at(to), self.brush, width, None::<&ID2D1StrokeStyle>) };
    }

    fn dashed(&self, from: (f64, f64), to: (f64, f64), colour: [u8; 3]) {
        self.colour(colour);
        let (a, b) = (self.at(from), self.at(to));
        let length = ((b.X - a.X).powi(2) + (b.Y - a.Y).powi(2)).sqrt();
        if !(length > 0.0 && length < 100_000.0) {
            return;
        }
        let place = |along: f32| Vector2 { X: a.X + (b.X - a.X) * along / length, Y: a.Y + (b.Y - a.Y) * along / length };
        let mut along = 0.0;
        while along < length {
            unsafe { self.target.DrawLine(place(along), place((along + 4.0).min(length)), self.brush, 1.0, None::<&ID2D1StrokeStyle>) };
            along += 7.0;
        }
    }

    fn square(&self, place: (f64, f64)) {
        let Vector2 { X: x, Y: y } = self.at(place);
        let half = HANDLE as f32;
        let rect = D2D_RECT_F { left: x - half, top: y - half, right: x + half, bottom: y + half };
        unsafe {
            self.colour([255, 255, 255]);
            self.target.FillRectangle(&rect, self.brush);
            self.colour([0, 90, 180]);
            self.target.DrawRectangle(&rect, self.brush, 1.0, None::<&ID2D1StrokeStyle>);
        }
    }

    fn dot(&self, centre: Vector2, radius: f32, inside: [u8; 3]) {
        let ellipse = D2D1_ELLIPSE { point: centre, radiusX: radius, radiusY: radius };
        unsafe {
            self.colour(inside);
            self.target.FillEllipse(&ellipse, self.brush);
            self.colour([0, 90, 180]);
            self.target.DrawEllipse(&ellipse, self.brush, 1.0, None::<&ID2D1StrokeStyle>);
        }
    }

    fn frame(&self, (left, top, right, bottom): Box4) {
        self.colour([0, 90, 180]);
        for (from, to) in [((left, top), (right, top)), ((right, top), (right, bottom)), ((right, bottom), (left, bottom)), ((left, bottom), (left, top))] {
            self.line(from, to, 1.0);
        }
    }
}

/// The 격자 of 격자 설정 and, over the text, the 그리기 안내선.
pub(super) fn draw_grid(
    target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, page: &Page, body: Option<[f32; 4]>, over_text: bool,
) {
    let settings = object_grid::settings();
    let paper = (f64::from((page.right - page.left) / page.zoom), f64::from((page.bottom - page.top) / page.zoom));
    let body = body.map(|[left, top, right, bottom]| (f64::from(left), f64::from(top), paper.0 - f64::from(right), paper.1 - f64::from(bottom)));
    let sheet = object_grid::Sheet { paper, body };
    let pen = Pen { target, brush, page };
    if crate::hangul_chrome::view_flag("격자") && body.is_some() && settings.over_text == over_text {
        let (origin, step) = object_grid::grid_steps(&settings, sheet);
        let whole = (0.0, 0.0, paper.0, paper.1);
        let (left, top, right, bottom) = if settings.from_paper { whole } else { body.unwrap_or(whole) };
        let places = |from: f64, to: f64, step: f64| (0..2000).map(move |index| from + f64::from(index) * step).take_while(move |place| *place <= to);
        if settings.look == 0 {
            pen.colour([150, 150, 150]);
            for y in places(origin.1, bottom, step.1) {
                for x in places(origin.0, right, step.0) {
                    let dot = pen.at((x, y));
                    let dot = D2D_RECT_F { left: dot.X.round(), top: dot.Y.round(), right: dot.X.round() + 1.0, bottom: dot.Y.round() + 1.0 };
                    unsafe { target.FillRectangle(&dot, brush) };
                }
            }
        } else {
            pen.colour([210, 210, 210]);
            if settings.look != 2 {
                places(origin.0, right, step.0).for_each(|x| pen.line((x, top), (x, bottom), 1.0));
            }
            if settings.look != 3 {
                places(origin.1, bottom, step.1).for_each(|y| pen.line((left, y), (right, y), 1.0));
            }
        }
    }
    if over_text && crate::hangul_chrome::view_flag("그리기 안내선") {
        for line in &settings.lines {
            let (upright, place) = object_grid::guide_place(*line, sheet);
            if upright {
                pen.dashed((place, 0.0), (place, paper.1), [120, 140, 170]);
            } else {
                pen.dashed((0.0, place), (paper.0, place), [120, 140, 170]);
            }
        }
    }
    unsafe { brush.SetColor(&rgb(255, 255, 255)) };
}

/// Handles, live outlines and guide lines, over everything on the page.
pub(super) fn draw(target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, page: &Page) {
    let overlay = OVERLAY.with_borrow(Clone::clone);
    let pen = Pen { target, brush, page };
    for (upright, place, from, to) in overlay.lines {
        if upright {
            pen.dashed((place, from), (place, to), [230, 80, 60]);
        } else {
            pen.dashed((from, place), (to, place), [230, 80, 60]);
        }
    }
    for (points, closed) in &overlay.ghosts {
        pen.colour([0, 90, 180]);
        for pair in points.windows(2) {
            pen.line(pair[0], pair[1], 1.0);
        }
        if let (true, Some(first), Some(last)) = (*closed, points.first(), points.last()) {
            pen.line(*last, *first, 1.0);
        }
    }
    for frame in &overlay.fixed {
        pen.frame(*frame);
    }
    for frame in &overlay.frames {
        pen.frame(*frame);
        for place in handle_places(*frame) {
            pen.square(place);
        }
    }
    if let (true, [frame]) = (overlay.knob, overlay.frames.as_slice()) {
        let top = pen.at(((frame.0 + frame.2) / 2.0, frame.1));
        let knob = Vector2 { X: top.X, Y: top.Y - KNOB as f32 };
        pen.colour([0, 90, 180]);
        unsafe { target.DrawLine(Vector2 { X: top.X, Y: top.Y - HANDLE as f32 }, knob, brush, 1.0, None::<&ID2D1StrokeStyle>) };
        pen.dot(knob, 4.0, [120, 200, 120]);
    }
    for joint in &overlay.joints {
        pen.dot(pen.at(*joint), 3.5, [230, 90, 70]);
    }
    for point in &overlay.points {
        pen.dot(pen.at(*point), 3.5, if overlay.picked == Some(*point) { [0, 90, 180] } else { [255, 255, 255] });
    }
    unsafe { brush.SetColor(&rgb(255, 255, 255)) };
}

/// Paints the inside of a closed figure (a 다각형, a turned or rounded rectangle) in one colour.
pub(super) fn fill_figure(
    factory: &ID2D1Factory, target: &ID2D1HwndRenderTarget, brush: &ID2D1SolidColorBrush, page: &Page, points: &[(f64, f64)], colour: [u8; 3],
) -> windows::core::Result<()> {
    let Some((first, rest)) = points.split_first() else { return Ok(()) };
    let pen = Pen { target, brush, page };
    unsafe {
        let geometry = factory.CreatePathGeometry()?;
        let sink = geometry.Open()?;
        sink.BeginFigure(pen.at(*first), D2D1_FIGURE_BEGIN_FILLED);
        for point in rest {
            sink.AddLine(pen.at(*point));
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        pen.colour(colour);
        target.FillGeometry(&geometry, brush, None);
    }
    Ok(())
}
