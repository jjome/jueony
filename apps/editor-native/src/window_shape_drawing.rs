//! 끌어서 그리기: 직선·직사각형·타원·호·다각형·곡선·자유선·세로 글상자·연결선·도형 모음·그림.
//! Shift는 정사각형·원·45도 선, Ctrl은 가운데에서부터, 연속해서 그리기는 도구를 계속 잡아 둔다.

use super::*;
use super::window_object_mouse::{box_of, far, straight, units};
use crate::object_grid::{self, Pull};
use crate::render::object_overlay;
use jueony_editor_native::object_geometry::{ConnectorEnd, DrawnKind, DrawnShape, ObjectEdit};
use std::cell::{Cell, RefCell};

type Place = (f64, f64);

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tool {
    Line,
    Rectangle { round: u8 },
    Ellipse,
    Arc,
    VerticalTextBox,
    /// A shape of 그리기 개체 넣기.
    Named(&'static str),
    /// 연결선 by its stored kind (0 to 8).
    Connector(u8),
    Polygon,
    Curve,
    Free,
    /// A picture file waiting for its box; its height for each unit of width.
    Picture(std::rc::Rc<Vec<u8>>, f64),
}

#[derive(Clone, Debug, Default)]
struct Stroke {
    /// The button is down.
    down: bool,
    page: u32,
    points: Vec<Place>,
    start_on: Option<ConnectorEnd>,
    /// When and where the last click of a click tool was.
    last_click: Option<(u32, Place)>,
}

thread_local! {
    static TOOL: RefCell<Option<Tool>> = const { RefCell::new(None) };
    static STROKE: RefCell<Stroke> = RefCell::new(Stroke::default());
    static CONTINUOUS: Cell<bool> = const { Cell::new(false) };
}

/// Whether a drawing tool waits for the mouse.
pub(super) fn drawing() -> bool {
    TOOL.with_borrow(Option::is_some)
}

/// Whether 연속해서 그리기 is on.
pub(super) fn drawing_continuously() -> bool {
    CONTINUOUS.get()
}

fn by_clicks(tool: &Tool) -> bool {
    matches!(tool, Tool::Polygon | Tool::Curve)
}

/// The other corner after Shift (equal sides) and the first one after Ctrl (from the middle).
fn framed(from: Place, to: Place, equal: bool, middle: bool) -> (Place, Place) {
    let mut to = to;
    if equal {
        let side = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        to = (from.0 + side.copysign(to.0 - from.0), from.1 + side.copysign(to.1 - from.1));
    }
    if middle { ((2.0 * from.0 - to.0, 2.0 * from.1 - to.1), to) } else { (from, to) }
}

/// The outline shown while the tool is dragged from `from` to `to`.
fn outline(tool: &Tool, from: Place, to: Place) -> (Vec<Place>, bool) {
    match tool {
        Tool::Line | Tool::Connector(_) => (vec![from, to], false),
        Tool::Ellipse => (crate::object_shapes::placed("연결자", from, to), true),
        Tool::Named(name) => (crate::object_shapes::placed(name, from, to), true),
        Tool::Arc => {
            // The quarter leaves level and arrives upright.
            let points = (0..=24).map(|step| {
                let (sin, cos) = (f64::from(step) * 90.0 / 24.0).to_radians().sin_cos();
                (from.0 + (to.0 - from.0) * sin, to.1 + (from.1 - to.1) * cos)
            }).collect();
            (points, false)
        }
        _ => (vec![from, (to.0, from.1), to, (from.0, to.1)], true),
    }
}

impl WindowState {
    /// Takes a drawing tool; the same command again lets it go.
    pub(super) fn begin_drawing_tool(&self, hwnd: HWND, tool: Tool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서에는 도형을 그릴 수 없습니다.");
        }
        if TOOL.with_borrow(|known| known.as_ref() == Some(&tool)) {
            self.cancel_shape_drawing(hwnd);
            return;
        }
        self.cancel_text_box_draw(hwnd);
        self.cancel_object_mouse(hwnd);
        self.clear_rectangle_caret();
        let clicks = by_clicks(&tool);
        TOOL.set(Some(tool));
        STROKE.set(Stroke::default());
        object_overlay::end_drag();
        self.set_notice(hwnd, if clicks {
            "쪽 위를 차례로 눌러 점을 찍고, 두 번 누르거나 첫 점을 누르면 끝납니다. Esc를 누르면 그만둡니다."
        } else {
            "쪽 위를 끌어 그리세요. Shift는 정사각형·원·45도 선입니다. Esc를 누르면 그만둡니다."
        });
        invalidate(hwnd);
    }

    /// 연속해서 그리기: whether a tool stays after a shape is drawn.
    fn toggle_continuous_drawing(&self, hwnd: HWND) {
        let on = !CONTINUOUS.get();
        CONTINUOUS.set(on);
        if !on && STROKE.with_borrow(|stroke| stroke.points.is_empty()) {
            self.cancel_shape_drawing(hwnd);
        }
        self.set_notice(hwnd, if on {
            "연속해서 그리기를 켰습니다. 도형을 그린 뒤에도 같은 도구가 남고 Esc로 끝냅니다."
        } else {
            "연속해서 그리기를 껐습니다."
        });
    }

    /// 그림 넣기 with 마우스로 크기 지정: a file is picked, then its box is drawn.
    fn begin_picture_drawing(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let setup = self.preview.borrow().current_page_setup();
        let Ok((_, _, setup)) = setup else { return self.set_notice(hwnd, "본문에 캐럿을 놓고 그림을 넣으세요.") };
        self.file_prompt.set(true);
        let path = crate::image_file_dialog::open_picture(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let path = match path {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let read = crate::picture_input::read_png(&path)
            .and_then(|bytes| crate::picture_input::picture_dimensions(&bytes, setup).map(|size| (bytes, size)));
        match read {
            Ok((bytes, (width, height))) =>
                self.begin_drawing_tool(hwnd, Tool::Picture(std::rc::Rc::new(bytes), f64::from(height.0) / f64::from(width.0.max(1)))),
            Err(_) => self.set_notice(hwnd, "PNG·JPEG·BMP·TIFF 그림 파일을 읽을 수 없습니다. 그림은 16MB 이하여야 합니다."),
        }
    }

    /// 그리기 개체 넣기: picks a shape from the palette, then it is drawn by dragging.
    fn open_shape_palette(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::object_shape_dialog::choose_shape(hwnd);
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        if let Some(name) = chosen {
            self.begin_drawing_tool(hwnd, Tool::Named(name));
        }
    }

    /// Esc, or the window losing the keyboard: the tool is let go. True when there was one.
    pub(super) fn cancel_shape_drawing(&self, hwnd: HWND) -> bool {
        if TOOL.take().is_none() {
            return false;
        }
        let stroke = STROKE.take();
        object_overlay::end_drag();
        if stroke.down && unsafe { GetCapture() } == hwnd {
            let _ = unsafe { ReleaseCapture() };
        }
        self.set_notice(hwnd, "그리기를 끝냈습니다.");
        invalidate(hwnd);
        true
    }

    /// The pointer pulled to the grid, the guides and, for a connector, an object's side.
    fn drawing_point(&self, hwnd: HWND, tool: &Tool, at: Place) -> (Place, Option<ConnectorEnd>) {
        let zoom = self.page_zoom(hwnd);
        let Ok(preview) = self.preview.try_borrow() else { return (at, None) };
        if matches!(tool, Tool::Connector(_)) {
            let joints = self.joints(&preview, None);
            let near = joints.iter().filter(|(_, place)| far(*place, at) * zoom <= 10.0)
                .min_by(|a, b| far(a.1, at).total_cmp(&far(b.1, at))).copied();
            object_overlay::change(|overlay| overlay.joints = joints.into_iter().map(|(_, place)| place).collect());
            if let Some((joint, place)) = near {
                return (place, Some(joint));
            }
        }
        if matches!(tool, Tool::Free) || pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0) {
            return (at, None);
        }
        let others: Vec<_> = preview.page_object_places().into_iter().map(|(_, bounds)| box_of(bounds)).collect();
        let Pull { dx, dy, lines } = object_grid::pull(&[at.0], &[at.1], self.grid_sheet(&preview), &others, zoom);
        object_overlay::change(|overlay| overlay.lines = lines);
        ((at.0 + dx, at.1 + dy), None)
    }

    pub(super) fn begin_shape_drawing(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) -> bool {
        let Some(tool) = TOOL.with_borrow(Clone::clone) else { return false };
        // A click off the page lets the tool go and stays an ordinary click.
        let Some(at) = self.page_point(hwnd, lparam) else {
            self.cancel_shape_drawing(hwnd);
            return false;
        };
        let page = self.preview.try_borrow().ok().and_then(|preview| preview.page().map(|page| page.index));
        let Some(page) = page else { return true };
        unsafe {
            if GetFocus() != hwnd {
                let _ = SetFocus(Some(hwnd));
            }
        }
        let (place, on) = self.drawing_point(hwnd, &tool, at);
        if by_clicks(&tool) {
            match self.add_click(hwnd, page, at, place, input.0 & MK_SHIFT != 0) {
                Some(closed) => self.finish_clicked_drawing(hwnd, closed),
                None => self.show_clicked_drawing(hwnd, None),
            }
            return true;
        }
        STROKE.set(Stroke { down: true, page, points: vec![place], start_on: on, last_click: None });
        let _ = unsafe { SetCapture(hwnd) };
        true
    }

    /// One click of 다각형 or 곡선: a new point, or (Some) the end, closed on the first point.
    fn add_click(&self, hwnd: HWND, page: u32, at: Place, place: Place, level: bool) -> Option<bool> {
        let time = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMessageTime() } as u32;
        let limit = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
        let zoom = self.page_zoom(hwnd);
        STROKE.with_borrow_mut(|stroke| {
            if stroke.last_click.is_some_and(|(then, before)| time.wrapping_sub(then) <= limit && far(before, at) * zoom <= 4.0) {
                return Some(false);
            }
            if stroke.points.len() >= 3 && stroke.points.first().is_some_and(|first| far(*first, at) * zoom <= 6.0) {
                return Some(true);
            }
            let place = match stroke.points.last() {
                Some(last) if level => straight(*last, place),
                Some(_) => place,
                None => {
                    stroke.page = page;
                    place
                }
            };
            stroke.last_click = Some((time, at));
            stroke.points.push(place);
            None
        })
    }

    fn show_clicked_drawing(&self, hwnd: HWND, next: Option<Place>) {
        let curved = TOOL.with_borrow(|tool| tool == &Some(Tool::Curve));
        let mut points = STROKE.with_borrow(|stroke| stroke.points.clone());
        if points.is_empty() {
            return;
        }
        let dots = points.clone();
        points.extend(next);
        let line = if curved { crate::object_shapes::smooth(&points, false) } else { points };
        object_overlay::change(|overlay| {
            overlay.ghosts = vec![(line, false)];
            overlay.joints = dots;
        });
        invalidate(hwnd);
    }

    pub(super) fn move_shape_drawing(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) -> bool {
        let Some(tool) = TOOL.with_borrow(Clone::clone) else { return false };
        let Some(at) = self.loose_page_point(hwnd, lparam) else { return true };
        let (mut place, _) = self.drawing_point(hwnd, &tool, self.on_paper(at));
        if by_clicks(&tool) {
            let last = STROKE.with_borrow(|stroke| stroke.points.last().copied());
            if let Some(last) = last.filter(|_| input.0 & MK_SHIFT != 0) {
                place = straight(last, place);
            }
            self.show_clicked_drawing(hwnd, Some(place));
            return true;
        }
        invalidate(hwnd);
        if !STROKE.with_borrow(|stroke| stroke.down) {
            return true;
        }
        if tool == Tool::Free {
            let points = STROKE.with_borrow_mut(|stroke| {
                if stroke.points.last().is_none_or(|last| far(*last, place) >= 0.8) {
                    stroke.points.push(place);
                }
                stroke.points.clone()
            });
            object_overlay::change(|overlay| overlay.ghosts = vec![(points, false)]);
        } else if let Some((from, to)) = self.drawn_ends(&tool, place, input) {
            object_overlay::change(|overlay| overlay.ghosts = vec![outline(&tool, from, to)]);
        }
        true
    }

    fn on_paper(&self, at: Place) -> Place {
        let Ok(preview) = self.preview.try_borrow() else { return at };
        let sheet = preview.sheet();
        (at.0.clamp(0.0, f64::from(sheet.width)), at.1.clamp(0.0, f64::from(sheet.height)))
    }

    fn drawn_ends(&self, tool: &Tool, to: Place, input: WPARAM) -> Option<(Place, Place)> {
        let from = STROKE.with_borrow(|stroke| stroke.points.first().copied())?;
        let (shift, control) = (input.0 & MK_SHIFT != 0, input.0 & MK_CONTROL != 0);
        Some(match tool {
            Tool::Line | Tool::Connector(_) => (from, if shift { straight(from, to) } else { to }),
            Tool::Picture(_, ratio) if shift => {
                let width = (to.0 - from.0).abs().max((to.1 - from.1).abs() / ratio.max(0.001));
                let (dx, dy) = (width.copysign(to.0 - from.0), (width * ratio).copysign(to.1 - from.1));
                (from, (from.0 + dx, from.1 + dy))
            }
            _ => framed(from, to, shift, control),
        })
    }

    pub(super) fn end_shape_drawing(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) -> bool {
        let Some(tool) = TOOL.with_borrow(Clone::clone) else { return false };
        if by_clicks(&tool) || !STROKE.with_borrow(|stroke| stroke.down) {
            return true;
        }
        let last = STROKE.with_borrow(|stroke| stroke.points.last().copied());
        let at = self.loose_page_point(hwnd, lparam).or(last).unwrap_or_default();
        let (place, end_on) = self.drawing_point(hwnd, &tool, self.on_paper(at));
        let ends = self.drawn_ends(&tool, place, input);
        let stroke = STROKE.take();
        if unsafe { GetCapture() } == hwnd {
            let _ = unsafe { ReleaseCapture() };
        }
        object_overlay::end_drag();
        let Some((mut from, mut to)) = ends else { return true };
        // 1 mm or less both ways is a click: the shape takes its usual size there.
        let click = (from.0 - to.0).abs() < 283.0 / 75.0 && (from.1 - to.1).abs() < 283.0 / 75.0;
        if click && tool != Tool::Free {
            let millimetres = |across: f64, down: f64| (across * 96.0 / 25.4, down * 96.0 / 25.4);
            let size = match &tool {
                Tool::Line | Tool::Connector(_) => millimetres(40.0, 0.0),
                Tool::VerticalTextBox => millimetres(20.0, 60.0),
                Tool::Picture(_, ratio) => millimetres(60.0, 60.0 * ratio),
                _ => millimetres(30.0, 30.0),
            };
            to = self.on_paper((from.0 + size.0, from.1 + size.1));
            from = (to.0 - size.0, to.1 - size.1);
        }
        let shape = |kind: DrawnKind, points: Vec<Place>| ObjectEdit::Draw(DrawnShape {
            kind, page: stroke.page, points: points.into_iter().map(units).collect(),
        });
        let edit = match &tool {
            Tool::Line => shape(DrawnKind::Line, vec![from, to]),
            Tool::Rectangle { round } => shape(DrawnKind::Rectangle { round: *round }, vec![from, to]),
            Tool::Ellipse => shape(DrawnKind::Ellipse, vec![from, to]),
            Tool::Arc => shape(DrawnKind::Arc, vec![from, to]),
            Tool::VerticalTextBox => shape(DrawnKind::TextBox { vertical: true }, vec![from, to]),
            Tool::Named(name) => shape(DrawnKind::Polygon { closed: true }, crate::object_shapes::placed(name, from, to)),
            Tool::Connector(link) => {
                let end = end_on.filter(|_| !click && input.0 & MK_SHIFT == 0);
                shape(DrawnKind::Connector { link: *link, start: stroke.start_on.filter(|_| !click), end }, vec![from, to])
            }
            Tool::Free => {
                let points = crate::object_shapes::smooth(&crate::object_shapes::simplify(&stroke.points, 0.4), false);
                if points.len() < 2 {
                    invalidate(hwnd);
                    return true;
                }
                shape(DrawnKind::Curve, points)
            }
            Tool::Picture(bytes, _) => {
                let (a, b) = (units((from.0.min(to.0), from.1.min(to.1))), units((from.0.max(to.0), from.1.max(to.1))));
                ObjectEdit::Picture {
                    page: stroke.page, left: a.0, top: a.1, width: (b.0 - a.0).max(283) as u32, height: (b.1 - a.1).max(283) as u32,
                    bytes: bytes.to_vec(),
                }
            }
            Tool::Polygon | Tool::Curve => return true,
        };
        self.draw_shape(hwnd, &edit, stroke.page);
        if tool == Tool::VerticalTextBox && !drawing() {
            self.enter_chosen_text_box(hwnd);
        }
        true
    }

    /// The clicked points become a 다각형 or 곡선.
    fn finish_clicked_drawing(&self, hwnd: HWND, closed: bool) {
        let curved = TOOL.with_borrow(|tool| tool == &Some(Tool::Curve));
        let stroke = STROKE.take();
        object_overlay::end_drag();
        if stroke.points.len() < 2 {
            return self.set_notice(hwnd, "점을 둘 이상 찍어야 합니다.");
        }
        let (kind, points) = if curved {
            (DrawnKind::Curve, crate::object_shapes::smooth(&stroke.points, closed))
        } else {
            (DrawnKind::Polygon { closed }, stroke.points)
        };
        let edit = ObjectEdit::Draw(DrawnShape { kind, page: stroke.page, points: points.into_iter().map(units).collect() });
        self.draw_shape(hwnd, &edit, stroke.page);
    }

    fn draw_shape(&self, hwnd: HWND, edit: &ObjectEdit, page: u32) {
        if !CONTINUOUS.get() {
            TOOL.set(None);
        }
        self.run_object_edit(hwnd, edit, Some(page), "이 위치에는 도형을 넣을 수 없습니다.");
    }

    pub(super) fn shape_drawing_key(&self, hwnd: HWND, key: u16) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
        let Some(tool) = TOOL.with_borrow(Clone::clone) else { return false };
        if key == VK_ESCAPE.0 {
            return self.cancel_shape_drawing(hwnd);
        }
        if !by_clicks(&tool) || STROKE.with_borrow(|stroke| stroke.points.is_empty()) {
            return false;
        }
        if key == VK_RETURN.0 {
            self.finish_clicked_drawing(hwnd, false);
        } else if key == VK_BACK.0 {
            STROKE.with_borrow_mut(|stroke| stroke.points.pop());
            object_overlay::end_drag();
            self.show_clicked_drawing(hwnd, None);
            invalidate(hwnd);
        } else {
            return false;
        }
        true
    }

    /// The mouse was taken away in the middle of a stroke: it is dropped and the tool stays.
    pub(super) fn drop_stroke(&self, hwnd: HWND) {
        if STROKE.with_borrow(|stroke| stroke.down) {
            STROKE.set(Stroke::default());
            object_overlay::end_drag();
            invalidate(hwnd);
        }
    }

    /// Runs one of the object drawing and guide commands; false when `command` is none of them.
    pub(super) fn object_tool_command(&self, hwnd: HWND, command: MenuCommand) -> bool {
        use MenuCommand as M;
        let tool = match command {
            M::ShapeLine => Tool::Line,
            M::ShapeRectangle => Tool::Rectangle { round: 0 },
            M::ShapeRoundRectangle => Tool::Rectangle { round: 20 },
            M::ShapeEllipse => Tool::Ellipse,
            M::ShapeArc => Tool::Arc,
            M::ShapePolygon => Tool::Polygon,
            M::ShapeCurve => Tool::Curve,
            M::ShapeFreeLine => Tool::Free,
            M::ShapeVerticalTextBox => Tool::VerticalTextBox,
            M::ConnectorStraight => Tool::Connector(0),
            M::ConnectorStraightArrow => Tool::Connector(1),
            M::ConnectorStraightBoth => Tool::Connector(2),
            M::ConnectorBent => Tool::Connector(3),
            M::ConnectorBentArrow => Tool::Connector(4),
            M::ConnectorBentBoth => Tool::Connector(5),
            M::ConnectorCurved => Tool::Connector(6),
            M::ConnectorCurvedArrow => Tool::Connector(7),
            M::ConnectorCurvedBoth => Tool::Connector(8),
            _ => return self.object_other_command(hwnd, command),
        };
        self.begin_drawing_tool(hwnd, tool);
        true
    }

    fn object_other_command(&self, hwnd: HWND, command: MenuCommand) -> bool {
        use MenuCommand as M;
        match command {
            M::ShapePalette => self.open_shape_palette(hwnd),
            M::DrawContinuously => self.toggle_continuous_drawing(hwnd),
            M::InsertPictureByDrag => self.begin_picture_drawing(hwnd),
            M::ConnectorToStraight => self.change_connector(hwnd, Some(0), None),
            M::ConnectorToBent => self.change_connector(hwnd, Some(1), None),
            M::ConnectorToCurved => self.change_connector(hwnd, Some(2), None),
            M::ConnectorNoArrow => self.change_connector(hwnd, None, Some(0)),
            M::ConnectorOneArrow => self.change_connector(hwnd, None, Some(1)),
            M::ConnectorTwoArrows => self.change_connector(hwnd, None, Some(2)),
            M::EditPolygonPoints => self.edit_polygon(hwnd),
            M::TogglePolygonClosed => self.toggle_polygon_closed(hwnd),
            M::NextObject => self.choose_next_object(hwnd, false),
            M::PreviousObject => self.choose_next_object(hwnd, true),
            M::GridSettings | M::ObjectGuideSettings => {
                if self.file_prompt.get() || self.tsf_is_composing() {
                    return true;
                }
                self.file_prompt.set(true);
                if command == M::GridSettings { object_grid::edit_grid(hwnd) } else { object_grid::edit_guides(hwnd) };
                self.file_prompt.set(false);
                let _ = unsafe { SetFocus(Some(hwnd)) };
                self.refresh_chrome();
                invalidate(hwnd);
            }
            M::ToggleDrawingGuides | M::ToggleObjectGuides => {
                crate::hangul_chrome::toggle_view_flag(if command == M::ToggleDrawingGuides { "그리기 안내선" } else { "개체 이동 안내선" });
                self.refresh_chrome();
                invalidate(hwnd);
            }
            _ => return false,
        }
        true
    }

    /// Whether a command that changes a chosen connector or polygon can run now; None for others.
    pub(super) fn object_tool_available(&self, command: MenuCommand) -> Option<bool> {
        use MenuCommand as M;
        Some(match command {
            M::ConnectorToStraight | M::ConnectorToBent | M::ConnectorToCurved | M::ConnectorNoArrow | M::ConnectorOneArrow
            | M::ConnectorTwoArrows => self.connector_target().is_some(),
            M::EditPolygonPoints | M::TogglePolygonClosed => self.polygon_target().is_some(),
            _ => return None,
        })
    }
}
