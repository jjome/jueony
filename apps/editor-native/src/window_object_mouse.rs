//! 개체를 마우스와 키보드로 다루기: 고른 개체를 끌어 옮기고(Shift 한 방향, Ctrl 복사),
//! 손잡이로 크기를 바꾸고 돌리며, 선 끝과 다각형 점을 끌고, 그리기 안내선을 옮긴다.
//! 끌기 하나는 되돌리기 한 번이다.

use super::*;
use crate::object_grid::{self, Pull};
use crate::preview::object_mouse::ChosenObject;
use crate::render::object_overlay::{self, Box4, HANDLE, KNOB, handle_places};
use jueony_editor_native::BodyObjectAddress;
use jueony_editor_native::object_geometry::{ConnectorEnd, ObjectEdit, ObjectKind};

pub(super) const OBJECT_DRAG_TIMER: usize = 0x4A57_2A30;
const MK_CONTROL_SHIFT: usize = MK_CONTROL | MK_SHIFT;
/// 방향키 한 번: 1 mm, Ctrl과 함께면 0.1 mm.
const STEP: i32 = 283;
const FINE_STEP: i32 = 28;
/// The shortest side a drag leaves, 1 mm in page DIPs.
const LEAST: f64 = 283.0 / 75.0;

type Place = (f64, f64);

#[derive(Clone, Debug)]
enum Drag {
    Move { objects: Vec<ChosenObject>, others: Vec<Box4>, copy_click: bool },
    Resize { object: ChosenObject, handle: usize, others: Vec<Box4> },
    Rotate { object: ChosenObject },
    /// One end of a line or connector.
    End { owner: BodyObjectAddress, points: [Place; 2], end: usize, connector: bool },
    /// One point of a 다각형 or 곡선 in 다각형 편집.
    Point { owner: BodyObjectAddress, points: Vec<Place>, closed: bool, index: usize, added: bool },
    /// 그리기 안내선.
    Guide { index: usize, upright: bool },
}

#[derive(Clone, Debug)]
struct Held {
    drag: Drag,
    page: u32,
    start: Place,
    moved: bool,
}

thread_local! {
    static HELD: std::cell::RefCell<Option<Held>> = const { std::cell::RefCell::new(None) };
    /// 다각형 편집: the object and its picked point.
    static EDIT_POINTS: std::cell::Cell<Option<(BodyObjectAddress, Option<usize>)>> = const { std::cell::Cell::new(None) };
}

pub(super) fn units(place: Place) -> (i32, i32) {
    ((place.0 * 75.0).round() as i32, (place.1 * 75.0).round() as i32)
}

pub(super) fn box_of(bounds: jueony_editor_native::PageRect) -> Box4 {
    (bounds.x, bounds.y, bounds.x + bounds.width, bounds.y + bounds.height)
}

fn inside((left, top, right, bottom): Box4, (x, y): Place, more: f64) -> bool {
    x >= left - more && x <= right + more && y >= top - more && y <= bottom + more
}

pub(super) fn far(a: Place, b: Place) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn corners((left, top, right, bottom): Box4) -> Vec<Place> {
    vec![(left, top), (right, top), (right, bottom), (left, bottom)]
}

/// `to` moved onto the nearest direction in steps of 45 degrees from `from`.
pub(super) fn straight(from: Place, to: Place) -> Place {
    let length = far(from, to);
    let turn = ((to.1 - from.1).atan2(to.0 - from.0) / std::f64::consts::FRAC_PI_4).round() * std::f64::consts::FRAC_PI_4;
    (from.0 + length * turn.cos(), from.1 + length * turn.sin())
}

/// Which edges a handle moves: −1 left or top, 1 right or bottom, 0 none.
fn handle_sides(handle: usize) -> (i8, i8) {
    [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, -1), (0, 1), (-1, 0), (1, 0)][handle.min(7)]
}

/// Whether `point` is on the stretch from `a` to `b`.
fn on_stretch(point: Place, a: Place, b: Place, near: f64) -> bool {
    let length = far(a, b);
    if length < 1e-6 {
        return false;
    }
    let along = ((point.0 - a.0) * (b.0 - a.0) + (point.1 - a.1) * (b.1 - a.1)) / (length * length);
    let nearest = (a.0 + (b.0 - a.0) * along, a.1 + (b.1 - a.1) * along);
    (0.0..=1.0).contains(&along) && far(point, nearest) <= near
}

fn turnable(kind: ObjectKind) -> bool {
    matches!(kind, ObjectKind::Rectangle | ObjectKind::TextBox | ObjectKind::Ellipse | ObjectKind::Arc
        | ObjectKind::Polygon | ObjectKind::Curve | ObjectKind::Picture)
}

/// The box a resize drag gives: the edges the handle holds follow the pointer, Shift keeps the
/// shape and Ctrl the middle.
fn resized(from: Box4, sides: (i8, i8), (dx, dy): Place, keep_shape: bool, keep_middle: bool) -> Box4 {
    let (old_width, old_height) = (from.2 - from.0, from.3 - from.1);
    let part = if keep_middle { 2.0 } else { 1.0 };
    let mut width = (old_width + f64::from(sides.0) * dx * part).max(LEAST);
    let mut height = (old_height + f64::from(sides.1) * dy * part).max(LEAST);
    if keep_shape && old_width > 0.0 && old_height > 0.0 {
        let (across, down) = (width / old_width, height / old_height);
        let scale = match sides {
            (0, _) => down,
            (_, 0) => across,
            _ => across.max(down),
        }.max(LEAST / old_width.min(old_height).max(LEAST));
        (width, height) = (old_width * scale, old_height * scale);
    }
    let place = |low: f64, high: f64, extent: f64, side: i8| {
        if keep_middle || side == 0 {
            // A side handle that keeps the shape grows both ways across.
            if side == 0 && !keep_middle && !keep_shape { (low, high) } else { ((low + high - extent) / 2.0, (low + high + extent) / 2.0) }
        } else if side < 0 {
            (high - extent, high)
        } else {
            (low, low + extent)
        }
    };
    let (left, right) = place(from.0, from.2, width, sides.0);
    let (top, bottom) = place(from.1, from.3, height, sides.1);
    (left, top, right, bottom)
}

impl WindowState {
    /// A mouse position in page DIPs, also beside the page; None outside the document's view.
    pub(super) fn loose_page_point(&self, hwnd: HWND, lparam: LPARAM) -> Option<Place> {
        let point = crate::pointer::ClientPoint::from_mouse_parameter(lparam.0);
        let dip = 96.0 / dpi(hwnd) as f32;
        let (width, height) = self.document_viewport(hwnd)?;
        let x = (point.x - self.document_client_left(hwnd)) as f32 * dip;
        let y = point.y as f32 * dip - self.tab_height.get() as f32 * dip;
        let sheet = self.preview.try_borrow().ok()?.sheet();
        let page = self.view.get().page(width, height, sheet);
        let at = (f64::from((x - page.left) / page.zoom), f64::from((y - page.top) / page.zoom));
        Some(self.preview.try_borrow().ok()?.unturned_point(at))
    }

    fn in_document_view(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let point = crate::pointer::ClientPoint::from_mouse_parameter(lparam.0);
        let Some(size) = self.document_client_size(hwnd) else { return false };
        let x = point.x - self.document_client_left(hwnd);
        let foot = (crate::hangul_chrome::bottom_height() * dpi(hwnd) as f32 / 96.0) as i32;
        x >= 0 && x < size.width as i32 && point.y >= self.tab_height.get() as i32 && point.y < size.height as i32 - foot
    }

    pub(super) fn page_zoom(&self, hwnd: HWND) -> f64 {
        let Some((width, height)) = self.document_viewport(hwnd) else { return 1.0 };
        let Ok(preview) = self.preview.try_borrow() else { return 1.0 };
        f64::from(self.view.get().page(width, height, preview.sheet()).zoom).max(0.05)
    }

    pub(super) fn grid_sheet(&self, preview: &Preview) -> object_grid::Sheet {
        let sheet = preview.sheet();
        let paper = (f64::from(sheet.width), f64::from(sheet.height));
        let body = self.chrome_body_margins(preview).map(|[left, top, right, bottom]|
            (f64::from(left), f64::from(top), paper.0 - f64::from(right), paper.1 - f64::from(bottom)));
        object_grid::Sheet { paper, body }
    }

    /// Where a connector may be fixed: the middle of each side of the page's objects, in cells and
    /// boxes too, and of what its groups hold.
    pub(super) fn joints(&self, preview: &Preview, without: Option<BodyObjectAddress>) -> Vec<(ConnectorEnd, Place)> {
        let leaves = preview.page_group_leaves();
        preview.page_object_places().into_iter().filter(|(owner, _)| Some(*owner) != without && preview.object_geometry_of(*owner)
            .is_some_and(|geometry| !matches!(geometry.kind, ObjectKind::Line | ObjectKind::Connector | ObjectKind::Table | ObjectKind::Equation)))
            .map(|(object, bounds)| (object, None, bounds))
            .chain(leaves.into_iter().map(|(group, leaf, bounds)| (group, Some(leaf), bounds)))
            .flat_map(|(object, leaf, bounds)| {
                let (left, top, right, bottom) = box_of(bounds);
                let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
                [(x, top), (right, y), (x, bottom), (left, y)].into_iter().enumerate()
                    .map(move |(side, place)| (ConnectorEnd { object, leaf, side: side as u8 }, place))
            }).collect()
    }

    fn other_boxes(&self, preview: &Preview, without: &[BodyObjectAddress]) -> Vec<Box4> {
        preview.page_object_places().into_iter().filter(|(owner, _)| !without.contains(owner)).map(|(_, bounds)| box_of(bounds)).collect()
    }

    /// Runs one object edit; false with a notice when it was refused.
    pub(super) fn run_object_edit(&self, hwnd: HWND, edit: &ObjectEdit, page: Option<u32>, refused: &str) -> bool {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return false;
        }
        if !self.active_document_allows_cell_edit() {
            self.set_notice(hwnd, "보호된 문서의 개체는 바꿀 수 없습니다.");
            return false;
        }
        let result = self.preview.borrow_mut().apply_object_edit(edit, page);
        let done = result.is_ok();
        if done {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            self.refresh_file_view(hwnd);
        } else {
            self.set_notice(hwnd, refused);
        }
        invalidate(hwnd);
        done
    }

    fn hold(&self, hwnd: HWND, drag: Drag, start: Place) {
        let Some(page) = self.preview.try_borrow().ok().and_then(|preview| preview.page().map(|page| page.index)) else { return };
        HELD.set(Some(Held { drag, page, start, moved: false }));
        unsafe {
            if GetFocus() != hwnd {
                let _ = SetFocus(Some(hwnd));
            }
            if GetCapture() != hwnd {
                let _ = SetCapture(hwnd);
            }
        }
    }

    /// The button goes down: on a handle, a chosen object, a table's edge or a guide line a drag
    /// begins here; false leaves the click to the text.
    pub(super) fn begin_object_mouse(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) -> bool {
        HELD.set(None);
        if self.begin_shape_drawing(hwnd, input, lparam) {
            return true;
        }
        if self.file_prompt.get() || self.tsf_is_composing() || !self.in_document_view(hwnd, lparam) {
            return false;
        }
        let Some(at) = self.loose_page_point(hwnd, lparam) else { return false };
        let near = (HANDLE + 1.5) / self.page_zoom(hwnd);
        let keys = input.0 & MK_CONTROL_SHIFT;
        let chosen = match self.preview.try_borrow() {
            Ok(preview) => preview.chosen_objects(),
            Err(_) => return false,
        };
        if !chosen.is_empty() && self.active_document_allows_cell_edit() {
            if self.begin_point_drag(hwnd, &chosen, at, keys, near) {
                return true;
            }
            if let Some(drag) = self.handle_drag(&chosen, at, near, KNOB / self.page_zoom(hwnd)) {
                self.hold(hwnd, drag, at);
                return true;
            }
            let on = chosen.iter().any(|object| {
                let edge = box_of(object.bounds);
                // A chosen table is moved by its edge; a click inside goes to its cells.
                inside(edge, at, near) && (object.geometry.kind != ObjectKind::Table || !inside(edge, at, -near))
            });
            let copying = keys == MK_CONTROL;
            if on && (copying || (keys == 0 && (chosen.len() > 1 || chosen[0].geometry.kind == ObjectKind::Table))) {
                return self.arm_move(hwnd, at, copying);
            }
        }
        let boxing = super::window_pointer_drag::object_box_mode();
        let Some(point) = self.page_point(hwnd, lparam) else { return false };
        let target = self.preview.try_borrow().ok().and_then(|preview| {
            preview.table_frame_at(point.0, point.1, near).filter(|_| keys == 0)
                .or_else(|| preview.object_under_pointer(point.0, point.1).map(|(owner, _)| owner)
                    .filter(|_| (boxing && keys != MK_SHIFT) || (keys == MK_SHIFT && chosen.is_empty())))
        });
        if let Some(owner) = target {
            if !self.drain_tsf(hwnd, false) {
                return false;
            }
            self.clear_rectangle_caret();
            let picked = {
                let mut preview = self.preview.borrow_mut();
                let picked = preview.choose_owners(&[owner]);
                if picked {
                    self.sync_active_tsf(&mut preview);
                }
                picked
            };
            invalidate(hwnd);
            if picked {
                return self.arm_move(hwnd, at, false) || picked;
            }
        }
        chosen.is_empty() && keys & MK_SHIFT == 0 && self.begin_guide_drag(hwnd, at, keys == MK_CONTROL)
    }

    /// After an ordinary click chose an object: moving the pointer now moves the object.
    pub(super) fn arm_object_move(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) {
        if input.0 & MK_CONTROL_SHIFT != 0 || HELD.with_borrow(Option::is_some) || self.rectangle_caret.get().is_some() {
            return;
        }
        let Some(at) = self.loose_page_point(hwnd, lparam) else { return };
        self.arm_move(hwnd, at, false);
    }

    fn arm_move(&self, hwnd: HWND, at: Place, copy_click: bool) -> bool {
        let found = self.preview.try_borrow().ok().map(|preview| {
            let objects = preview.chosen_objects();
            let owners: Vec<BodyObjectAddress> = objects.iter().map(|object| object.owner).collect();
            let others = self.other_boxes(&preview, &owners);
            (objects, others)
        });
        let Some((objects, others)) = found.filter(|(objects, _)| !objects.is_empty()) else { return false };
        if !self.active_document_allows_cell_edit() || (!copy_click && objects.iter().any(|object| object.geometry.locked)) {
            return false;
        }
        self.hold(hwnd, Drag::Move { objects, others, copy_click }, at);
        true
    }

    fn handle_drag(&self, chosen: &[ChosenObject], at: Place, near: f64, knob: f64) -> Option<Drag> {
        let [object] = chosen else { return None };
        if object.geometry.locked {
            return None;
        }
        let preview = self.preview.try_borrow().ok()?;
        let kind = object.geometry.kind;
        if matches!(kind, ObjectKind::Line | ObjectKind::Connector) {
            let (points, _) = preview.object_points(object.owner)?;
            let points = [points[0], points[1]];
            let end = (0..2).find(|end| far(points[*end], at) <= near * 1.3)?;
            return Some(Drag::End { owner: object.owner, points, end, connector: kind == ObjectKind::Connector });
        }
        let frame = box_of(object.bounds);
        if turnable(kind) && far(((frame.0 + frame.2) / 2.0, frame.1 - knob), at) <= near * 1.4 {
            return Some(Drag::Rotate { object: *object });
        }
        if object.geometry.size_protected {
            return None;
        }
        let handle = handle_places(frame).iter().position(|place| (place.0 - at.0).abs() <= near && (place.1 - at.1).abs() <= near)?;
        Some(Drag::Resize { object: *object, handle, others: self.other_boxes(&preview, &[object.owner]) })
    }

    /// 다각형 편집: a press on a point picks it (Ctrl removes it), one on a side adds a point there.
    fn begin_point_drag(&self, hwnd: HWND, chosen: &[ChosenObject], at: Place, keys: usize, near: f64) -> bool {
        let Some((owner, _)) = EDIT_POINTS.get() else { return false };
        let [object] = chosen else { return false };
        if object.owner != owner {
            EDIT_POINTS.set(None);
            return false;
        }
        let Some((mut points, closed)) = self.preview.try_borrow().ok().and_then(|preview| preview.object_points(owner)) else { return false };
        if let Some(index) = points.iter().position(|point| far(*point, at) <= near * 1.3) {
            EDIT_POINTS.set(Some((owner, Some(index))));
            if keys == MK_CONTROL {
                self.remove_polygon_point(hwnd);
            } else {
                self.hold(hwnd, Drag::Point { owner, points, closed, index, added: false }, at);
            }
            invalidate(hwnd);
            return true;
        }
        let count = points.len();
        let sides = if closed { count } else { count.saturating_sub(1) };
        let Some(side) = (0..sides).find(|side| on_stretch(at, points[*side], points[(side + 1) % count], near)) else { return false };
        points.insert(side + 1, at);
        EDIT_POINTS.set(Some((owner, Some(side + 1))));
        self.hold(hwnd, Drag::Point { owner, points, closed, index: side + 1, added: true }, at);
        true
    }

    fn begin_guide_drag(&self, hwnd: HWND, at: Place, add: bool) -> bool {
        if !crate::hangul_chrome::view_flag("그리기 안내선") {
            return false;
        }
        let near = 3.0 / self.page_zoom(hwnd);
        let Some(sheet) = self.preview.try_borrow().ok().and_then(|preview| {
            // The text and the objects keep their own clicks.
            let busy = preview.page().is_none_or(|page| page.text.iter().any(|run| inside(box_of(run.bounds), at, 0.0)))
                || preview.object_under_pointer(at.0, at.1).is_some();
            (!busy).then(|| self.grid_sheet(&preview))
        }) else { return false };
        let mut settings = object_grid::settings();
        let Some(mut index) = settings.lines.iter().position(|line| {
            let (upright, place) = object_grid::guide_place(*line, sheet);
            (if upright { at.0 } else { at.1 } - place).abs() <= near
        }) else { return false };
        let line = settings.lines[index];
        if add && settings.lines.len() < 32 {
            settings.lines.push(line);
            index = settings.lines.len() - 1;
            object_grid::save(settings);
        }
        self.hold(hwnd, Drag::Guide { index, upright: line.0 }, at);
        true
    }

    /// The pointer moves: the live outline follows it. True while a tool or a drag uses the mouse.
    pub(super) fn move_object_mouse(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) -> bool {
        if self.move_shape_drawing(hwnd, input, lparam) {
            return true;
        }
        if input.0 & MK_LBUTTON != 0 {
            if let Some(start) = super::window_pointer_drag::object_box_start() {
                if let Some(end) = self.loose_page_point(hwnd, lparam) {
                    let ghost = corners((start.0.min(end.0), start.1.min(end.1), start.0.max(end.0), start.1.max(end.1)));
                    object_overlay::change(|overlay| overlay.ghosts = vec![(ghost, true)]);
                    invalidate(hwnd);
                }
                return true;
            }
        }
        if HELD.with_borrow(Option::is_none) {
            return false;
        }
        if input.0 & MK_LBUTTON == 0 {
            self.cancel_object_mouse(hwnd);
            return false;
        }
        self.drag_step(hwnd, lparam);
        true
    }

    /// Works out what the drag would do with the pointer at `lparam` and shows it.
    fn drag_step(&self, hwnd: HWND, lparam: LPARAM) -> Option<ObjectEdit> {
        let held = HELD.with_borrow(Clone::clone)?;
        let at = self.loose_page_point(hwnd, lparam)?;
        let zoom = self.page_zoom(hwnd);
        if !held.moved {
            if far(held.start, at) * zoom < 3.0 {
                return None;
            }
            HELD.with_borrow_mut(|held| if let Some(held) = held { held.moved = true });
            unsafe { SetTimer(Some(hwnd), OBJECT_DRAG_TIMER, 350, None) };
        }
        let (shift, control) = (pressed(VK_SHIFT.0), pressed(VK_CONTROL.0));
        let free = pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0);
        let preview = self.preview.try_borrow().ok()?;
        let page = preview.page()?.index;
        let sheet = self.grid_sheet(&preview);
        let pull = |xs: &[f64], ys: &[f64], others: &[Box4]| if free { Pull::default() } else { object_grid::pull(xs, ys, sheet, others, zoom) };
        let mut lines = Vec::new();
        let mut joints = Vec::new();
        let (ghosts, edit): (Vec<(Vec<Place>, bool)>, Option<ObjectEdit>) = match held.drag {
            Drag::Move { objects, others, .. } => {
                let (mut dx, mut dy) = (at.0 - held.start.0, at.1 - held.start.1);
                if shift {
                    if dx.abs() >= dy.abs() { dy = 0.0 } else { dx = 0.0 }
                }
                let whole = objects.iter().map(|object| box_of(object.bounds))
                    .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
                let floating = objects.iter().any(|object| !object.geometry.inline);
                if floating {
                    let others: &[Box4] = if page == held.page { &others } else { &[] };
                    let moved = (whole.0 + dx, whole.1 + dy, whole.2 + dx, whole.3 + dy);
                    let found = pull(&[moved.0, moved.2, (moved.0 + moved.2) / 2.0], &[moved.1, moved.3, (moved.1 + moved.3) / 2.0], others);
                    if !(shift && dx == 0.0) {
                        dx += found.dx;
                    }
                    if !(shift && dy == 0.0) {
                        dy += found.dy;
                    }
                    lines = found.lines;
                    // The objects stay on the paper.
                    dx = dx.max(-whole.0.max(0.0)).min((sheet.paper.0 - whole.2).max(0.0));
                    dy = dy.max(-whole.1.max(0.0)).min((sheet.paper.1 - whole.3).max(0.0));
                }
                let ghosts = objects.iter().map(|object| {
                    let (left, top, right, bottom) = box_of(object.bounds);
                    (corners((left + dx, top + dy, right + dx, bottom + dy)), true)
                }).collect();
                let (x, y) = units((dx, dy));
                let staying = !control && !floating && inside(whole, at, 0.0);
                let at = objects.iter().any(|object| object.geometry.inline).then(|| preview.text_place_at(at.0, at.1)).flatten();
                let still = (x, y) == (0, 0) && page == held.page && !control;
                let edit = (!still && !staying).then(|| ObjectEdit::Move {
                    objects: objects.iter().map(|object| object.owner).collect(), dx: x, dy: y,
                    page: (page != held.page).then_some(page), at, copy: control,
                });
                (ghosts, edit)
            }
            Drag::Resize { object, handle, others } => {
                let sides = handle_sides(handle);
                let from = box_of(object.bounds);
                let (mut dx, mut dy) = (at.0 - held.start.0, at.1 - held.start.1);
                let keep_shape = shift || object.geometry.kind == ObjectKind::Equation;
                if !keep_shape {
                    let xs = match sides.0 { 0 => vec![], side if side < 0 => vec![from.0 + dx], _ => vec![from.2 + dx] };
                    let ys = match sides.1 { 0 => vec![], side if side < 0 => vec![from.1 + dy], _ => vec![from.3 + dy] };
                    let found = pull(&xs, &ys, &others);
                    dx += found.dx;
                    dy += found.dy;
                    lines = found.lines;
                }
                let to = resized(from, sides, (dx, dy), keep_shape, control);
                let (x, y) = units((to.0 - from.0, to.1 - from.1));
                let grown = units((to.2 - to.0 - (from.2 - from.0), to.3 - to.1 - (from.3 - from.1)));
                let size = |old: u32, more: i32| (i64::from(old) + i64::from(more)).max(283) as u32;
                let edit = ((x, y) != (0, 0) || grown != (0, 0)).then(|| ObjectEdit::Resize {
                    object: object.owner, dx: x, dy: y, width: size(object.geometry.width, grown.0), height: size(object.geometry.height, grown.1),
                });
                (vec![(corners(to), true)], edit)
            }
            Drag::Rotate { object } => {
                let frame = box_of(object.bounds);
                let middle = ((frame.0 + frame.2) / 2.0, (frame.1 + frame.3) / 2.0);
                let direction = |place: Place| (place.1 - middle.1).atan2(place.0 - middle.0).to_degrees();
                let mut angle = f64::from(object.geometry.rotation) + direction(at) - direction(held.start);
                if shift {
                    angle = (angle / 15.0).round() * 15.0;
                }
                let angle = (angle.round() as i32).rem_euclid(360) as i16;
                let (sin, cos) = (f64::from(angle) - f64::from(object.geometry.rotation)).to_radians().sin_cos();
                let ghost = corners(frame).into_iter().map(|(x, y)| {
                    let (x, y) = (x - middle.0, y - middle.1);
                    (middle.0 + x * cos - y * sin, middle.1 + x * sin + y * cos)
                }).collect();
                let edit = (angle != object.geometry.rotation.rem_euclid(360)).then_some(ObjectEdit::Rotate { object: object.owner, angle });
                (vec![(ghost, true)], edit)
            }
            Drag::End { owner, points, end, connector } => {
                let other = points[1 - end];
                let mut to = if shift { straight(other, at) } else { at };
                let mut on = [None, None];
                if connector {
                    let all = self.joints(&preview, Some(owner));
                    // The end that stays is fixed where it stands on a side.
                    on[1 - end] = all.iter().find(|(_, place)| far(*place, other) <= 1.0).map(|(joint, _)| *joint);
                    if let Some((joint, place)) = all.iter().filter(|(_, place)| far(*place, at) * zoom <= 10.0)
                        .min_by(|a, b| far(a.1, at).total_cmp(&far(b.1, at)))
                    {
                        on[end] = Some(*joint);
                        to = *place;
                    }
                    joints = all.into_iter().map(|(_, place)| place).collect();
                } else if !shift {
                    let found = pull(&[to.0], &[to.1], &[]);
                    to = (to.0 + found.dx, to.1 + found.dy);
                    lines = found.lines;
                }
                let mut ends = points;
                ends[end] = to;
                let edit = ObjectEdit::LineEnds { object: owner, start: units(ends[0]), end: units(ends[1]), start_on: on[0], end_on: on[1] };
                (vec![(ends.to_vec(), false)], (units(ends[0]) != units(ends[1])).then_some(edit))
            }
            Drag::Point { owner, mut points, closed, index, .. } => {
                let mut to = at;
                if shift && points.len() > 1 {
                    to = straight(points[if index == 0 { 1 } else { index - 1 }], to);
                } else {
                    let found = pull(&[to.0], &[to.1], &[]);
                    to = (to.0 + found.dx, to.1 + found.dy);
                    lines = found.lines;
                }
                points[index] = to;
                let edit = ObjectEdit::Points { object: owner, points: points.iter().map(|point| units(*point)).collect(), closed };
                (vec![(points, closed)], Some(edit))
            }
            Drag::Guide { index, upright } => {
                drop(preview);
                let mut settings = object_grid::settings();
                if let Some(line) = settings.lines.get_mut(index) {
                    let (place, extent) = if upright { (at.0, sheet.paper.0) } else { (at.1, sheet.paper.1) };
                    line.1 = ((place - extent / 2.0) * 25.4 / 96.0 * 10.0).round() / 10.0;
                    object_grid::save(settings);
                }
                invalidate(hwnd);
                return None;
            }
        };
        drop(preview);
        object_overlay::change(|overlay| {
            overlay.ghosts = ghosts;
            overlay.lines = lines;
            overlay.joints = joints;
        });
        invalidate(hwnd);
        edit
    }

    /// The button comes up: the drag is done as one edit.
    pub(super) fn end_object_mouse(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) -> bool {
        if self.end_shape_drawing(hwnd, input, lparam) {
            return true;
        }
        if HELD.with_borrow(Option::is_none) {
            return false;
        }
        let edit = self.drag_step(hwnd, lparam);
        let held = HELD.take();
        self.finish_drag(hwnd);
        let Some(held) = held else { return true };
        let page = self.preview.try_borrow().ok().and_then(|preview| preview.page().map(|page| page.index));
        match held.drag {
            Drag::Guide { index, upright } => {
                // A guide dropped beside the paper is taken away.
                let place = self.loose_page_point(hwnd, lparam);
                let sheet = self.preview.try_borrow().ok().map(|preview| self.grid_sheet(&preview));
                if let (Some(place), Some(sheet)) = (place, sheet) {
                    let (at, extent) = if upright { (place.0, sheet.paper.0) } else { (place.1, sheet.paper.1) };
                    let mut settings = object_grid::settings();
                    if held.moved && !(0.0..=extent).contains(&at) && settings.lines.len() > 1 && index < settings.lines.len() {
                        settings.lines.remove(index);
                        object_grid::save(settings);
                    }
                }
            }
            Drag::Move { copy_click, objects, .. } if !held.moved => {
                // A plain Ctrl+클릭 on an object still follows its link.
                if copy_click {
                    if let Some((x, y)) = self.page_point(hwnd, lparam) {
                        self.follow_object_link(hwnd, x, y);
                    }
                } else if objects.len() > 1 {
                    // A click without a drag on one of several chosen objects chooses only that one.
                    if let Some(object) = objects.iter().rev().find(|object| inside(box_of(object.bounds), held.start, 0.0)) {
                        self.preview.borrow_mut().choose_owners(&[object.owner]);
                    }
                }
            }
            Drag::Move { .. } => {
                if let Some(edit) = edit {
                    let lost = matches!(&edit, ObjectEdit::Move { at: None, .. }) && self.only_inline_chosen(&edit);
                    if lost || !self.run_object_edit(hwnd, &edit, page, "이 자리로는 개체를 옮길 수 없습니다.") {
                        self.preview.borrow_mut().show_page_index(held.page);
                        if lost {
                            self.set_notice(hwnd, "글자처럼 취급한 개체는 본문이나 표 칸의 글자 사이로만 옮길 수 있습니다.");
                        }
                    }
                } else if page != Some(held.page) {
                    self.preview.borrow_mut().show_page_index(held.page);
                }
            }
            Drag::Point { owner, points, closed, added, .. } => {
                let edit = edit.or_else(|| added.then(|| ObjectEdit::Points {
                    object: owner, points: points.iter().map(|point| units(*point)).collect(), closed,
                }));
                if let Some(edit) = edit {
                    let picked = EDIT_POINTS.get();
                    if self.run_object_edit(hwnd, &edit, page, "다각형의 점을 옮길 수 없습니다.") {
                        EDIT_POINTS.set(picked);
                    }
                }
            }
            Drag::Resize { .. } | Drag::Rotate { .. } | Drag::End { .. } => {
                if let Some(edit) = edit {
                    self.run_object_edit(hwnd, &edit, page, "이 개체는 이렇게 바꿀 수 없습니다.");
                }
            }
        }
        invalidate(hwnd);
        true
    }

    fn only_inline_chosen(&self, edit: &ObjectEdit) -> bool {
        let ObjectEdit::Move { objects, copy: false, .. } = edit else { return false };
        self.preview.try_borrow().is_ok_and(|preview| objects.iter()
            .any(|owner| preview.object_geometry_of(*owner).is_some_and(|geometry| geometry.inline)))
    }

    fn finish_drag(&self, hwnd: HWND) {
        let _ = unsafe { KillTimer(Some(hwnd), OBJECT_DRAG_TIMER) };
        object_overlay::end_drag();
        self.cancel_text_drag(hwnd);
        if unsafe { GetCapture() } == hwnd {
            let _ = unsafe { ReleaseCapture() };
        }
        invalidate(hwnd);
    }

    /// Esc, or the mouse taken away: the drag leaves everything as it was. True when there was one.
    pub(super) fn cancel_object_mouse(&self, hwnd: HWND) -> bool {
        let Some(held) = HELD.take() else { return false };
        self.finish_drag(hwnd);
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            if preview.page().is_some_and(|page| page.index != held.page) {
                preview.show_page_index(held.page);
            }
        }
        true
    }

    /// While an object is held at the top or bottom of the view the page scrolls, then turns.
    pub(super) fn object_drag_timer(&self, hwnd: HWND) {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::ScreenToClient;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        if !HELD.with_borrow(|held| held.as_ref().is_some_and(|held| held.moved && matches!(held.drag, Drag::Move { .. }))) {
            let _ = unsafe { KillTimer(Some(hwnd), OBJECT_DRAG_TIMER) };
            return;
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() || !unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
            return;
        }
        let Some((width, height)) = self.document_viewport(hwnd) else { return };
        let y = (point.y as f32 - self.tab_height.get() as f32) * 96.0 / dpi(hwnd) as f32;
        let bottom = height - crate::hangul_chrome::bottom_height();
        let down = if y < 24.0 { false } else if y > bottom - 24.0 { true } else { return };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let before = self.view.get();
        let sheet = preview.sheet();
        let mut view = before;
        view.scroll(0.0, if down { 1.0 } else { -1.0 }, width, height, sheet);
        if view.page(width, height, sheet).top == before.page(width, height, sheet).top {
            let Some(index) = preview.page().map(|page| page.index) else { return };
            let next = if down { Some(index + 1) } else { index.checked_sub(1) };
            let count = preview.page_count().unwrap_or(0);
            let Some(next) = next.filter(|next| *next < count) else { return };
            if !preview.show_page_index(next) {
                return;
            }
            view.scroll(0.0, if down { -100_000.0 } else { 100_000.0 }, width, height, preview.sheet());
        }
        self.view.set(view);
        drop(preview);
        let place = LPARAM(((point.y as u16 as isize) << 16) | point.x as u16 as isize);
        self.drag_step(hwnd, place);
        invalidate(hwnd);
    }

    /// Puts the handles of the chosen objects into the next paint.
    pub(super) fn prepare_object_overlay(&self, preview: &Preview) {
        let chosen = if super::window_shape_drawing::drawing() || self.rectangle_caret.get().is_some() { Vec::new() } else { preview.chosen_objects() };
        let (mut frames, mut fixed, mut points, mut picked, mut knob) = (Vec::new(), Vec::new(), Vec::new(), None, false);
        let single = chosen.len() == 1;
        for object in &chosen {
            let kind = object.geometry.kind;
            let editing = EDIT_POINTS.get().filter(|(owner, _)| single && *owner == object.owner);
            let line = single && matches!(kind, ObjectKind::Line | ObjectKind::Connector);
            if let Some((found, _)) = (line || editing.is_some()).then(|| preview.object_points(object.owner)).flatten() {
                picked = editing.and_then(|(_, index)| index).and_then(|index| found.get(index).copied());
                points = found;
            } else if object.geometry.locked || object.geometry.size_protected {
                fixed.push(box_of(object.bounds));
                knob = false;
            } else {
                frames.push(box_of(object.bounds));
                knob = turnable(kind);
            }
        }
        object_overlay::change(|overlay| {
            overlay.frames = frames;
            overlay.fixed = fixed;
            overlay.points = points;
            overlay.picked = picked;
            overlay.knob = knob;
        });
    }

    /// The pointer over handles, chosen objects and objects a press would move.
    pub(super) fn object_cursor(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::ScreenToClient;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetCursorPos, IDC_CROSS, IDC_HAND, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, SetCursor,
        };
        if wparam.0 != hwnd.0 as usize || lparam.0 as u16 != 1 || self.file_prompt.get() {
            return false;
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() || !unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
            return false;
        }
        let client = crate::render::split_translate(LPARAM(((point.y as u16 as isize) << 16) | point.x as u16 as isize));
        if !self.in_document_view(hwnd, client) {
            return false;
        }
        let near = (HANDLE + 1.5) / self.page_zoom(hwnd);
        let Some(at) = self.loose_page_point(hwnd, client) else { return false };
        let shape = if super::window_shape_drawing::drawing() {
            Some(IDC_CROSS)
        } else {
            let Ok(chosen) = self.preview.try_borrow().map(|preview| preview.chosen_objects()) else { return false };
            let editing = EDIT_POINTS.get().is_some() && chosen.len() == 1;
            match self.handle_drag(&chosen, at, near, KNOB / self.page_zoom(hwnd)).filter(|_| !editing) {
                Some(Drag::Resize { handle, .. }) => Some([IDC_SIZENWSE, IDC_SIZENESW, IDC_SIZENESW, IDC_SIZENWSE, IDC_SIZENS, IDC_SIZENS, IDC_SIZEWE, IDC_SIZEWE][handle]),
                Some(Drag::Rotate { .. }) => Some(IDC_HAND),
                Some(_) => Some(IDC_CROSS),
                None => {
                    let on_chosen = chosen.iter().find(|object| {
                        let edge = box_of(object.bounds);
                        inside(edge, at, near) && (object.geometry.kind != ObjectKind::Table || !inside(edge, at, -near))
                    });
                    let movable = match on_chosen {
                        Some(object) => !object.geometry.locked && self.rectangle_caret.get().is_none(),
                        None => self.preview.try_borrow().is_ok_and(|preview| {
                            preview.object_under_pointer(at.0, at.1).is_some() || preview.table_frame_at(at.0, at.1, near).is_some()
                        }),
                    };
                    movable.then(|| if on_chosen.is_some() && pressed(VK_CONTROL.0) { PCWSTR::null() } else { IDC_SIZEALL })
                }
            }
        };
        let Some(shape) = shape else { return false };
        // Ctrl copies: the arrow with a plus that drag and drop shows, kept in ole32.
        let cursor = if shape.is_null() {
            unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(w!("ole32.dll")) }
                .and_then(|ole| unsafe { LoadCursorW(Some(windows::Win32::Foundation::HINSTANCE(ole.0)), PCWSTR(3 as *const u16)) })
                .or_else(|_| unsafe { LoadCursorW(None, IDC_SIZEALL) })
        } else {
            unsafe { LoadCursorW(None, shape) }
        };
        let Ok(cursor) = cursor else { return false };
        unsafe { SetCursor(Some(cursor)) };
        true
    }

    /// Keys while objects are chosen or a drag or tool is under way. True when the key was used.
    pub(super) fn object_key(&self, hwnd: HWND, input: WPARAM, state: LPARAM) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_MENU, VK_RETURN, VK_UP};
        let key = input.0 as u16;
        if unsafe { GetFocus() } != hwnd || self.file_prompt.get() || self.tsf_is_composing() || pressed(VK_MENU.0) {
            return false;
        }
        if self.shape_drawing_key(hwnd, key) {
            return true;
        }
        if key == VK_ESCAPE.0 && self.cancel_object_mouse(hwnd) {
            return true;
        }
        if self.rectangle_caret.get().is_some() || self.group_text_highlight.borrow().is_some() {
            return false;
        }
        let (control, shift) = (pressed(VK_CONTROL.0), pressed(VK_SHIFT.0));
        let Ok(chosen) = self.preview.try_borrow().map(|preview| preview.chosen_objects()) else { return false };
        if chosen.is_empty() {
            return false;
        }
        if let Some((owner, picked)) = EDIT_POINTS.get() {
            if chosen.len() != 1 || chosen[0].owner != owner {
                EDIT_POINTS.set(None);
            } else if key == VK_ESCAPE.0 {
                EDIT_POINTS.set(None);
                self.set_notice(hwnd, "다각형 편집을 끝냈습니다.");
                return true;
            } else if (key == VK_DELETE.0 || key == VK_BACK.0) && picked.is_some() && !control && !shift {
                self.remove_polygon_point(hwnd);
                return true;
            }
        }
        if key == VK_ESCAPE.0 && !control && !shift {
            self.run_edit_key(hwnd, Preview::leave_objects);
            return true;
        }
        if key == VK_TAB.0 && !control {
            self.choose_next_object(hwnd, shift);
            return true;
        }
        if key == VK_RETURN.0 && !control && !shift {
            return state.0 & PREVIOUS_KEY_STATE == 0 && chosen.len() == 1 && chosen[0].geometry.kind == ObjectKind::TextBox
                && self.enter_chosen_text_box(hwnd);
        }
        let (dx, dy) = match key {
            key if key == VK_LEFT.0 => (-1, 0),
            key if key == VK_RIGHT.0 => (1, 0),
            key if key == VK_UP.0 => (0, -1),
            key if key == VK_DOWN.0 => (0, 1),
            _ => return false,
        };
        if shift {
            return self.resize_by_key(hwnd, &chosen, (dx, dy), if control { FINE_STEP } else { STEP });
        }
        if chosen.iter().all(|object| object.geometry.inline) {
            return false;
        }
        let settings = object_grid::settings();
        let by_grid = !control && settings.movement == 2 && crate::hangul_chrome::view_flag("격자");
        let step = |length: f64| if control { FINE_STEP } else if by_grid { (length * 7200.0 / 25.4).round() as i32 } else { STEP };
        let edit = ObjectEdit::Move {
            objects: chosen.iter().filter(|object| !object.geometry.inline).map(|object| object.owner).collect(),
            dx: dx * step(settings.across), dy: dy * step(settings.down), page: None, at: None, copy: false,
        };
        self.run_object_edit(hwnd, &edit, None, "고른 개체를 옮길 수 없습니다.");
        true
    }

    fn resize_by_key(&self, hwnd: HWND, chosen: &[ChosenObject], (dx, dy): (i32, i32), step: i32) -> bool {
        let [object] = chosen else {
            self.set_notice(hwnd, "크기는 개체를 하나만 골라 바꾸세요.");
            return true;
        };
        let kind = object.geometry.kind;
        // An inline picture keeps its own key, which also keeps it inside the body.
        if object.geometry.inline && kind == ObjectKind::Picture && !object.owner.is_inner() {
            return false;
        }
        if matches!(kind, ObjectKind::Line | ObjectKind::Connector) {
            let Some((points, _)) = self.preview.try_borrow().ok().and_then(|preview| preview.object_points(object.owner)) else { return true };
            let (start, end) = (units(points[0]), units(points[1]));
            let on = self.preview.try_borrow().ok().and_then(|preview| self.joints(&preview, Some(object.owner)).into_iter()
                .find(|(_, place)| kind == ObjectKind::Connector && far(*place, points[0]) <= 1.0).map(|(joint, _)| joint));
            let edit = ObjectEdit::LineEnds { object: object.owner, start, end: (end.0 + dx * step, end.1 + dy * step), start_on: on, end_on: None };
            self.run_object_edit(hwnd, &edit, None, "선의 길이를 바꿀 수 없습니다.");
            return true;
        }
        let size = |old: u32, more: i32| (i64::from(old) + i64::from(more)).max(283) as u32;
        let edit = ObjectEdit::Resize {
            object: object.owner, dx: 0, dy: 0, width: size(object.geometry.width, dx * step), height: size(object.geometry.height, dy * step),
        };
        self.run_object_edit(hwnd, &edit, None, "고른 개체의 크기를 바꿀 수 없습니다.");
        true
    }

    /// 뒤 개체로 (Tab) and 앞 개체로 (Shift+Tab).
    pub(super) fn choose_next_object(&self, hwnd: HWND, back: bool) {
        let found = {
            let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
            let found = preview.choose_next_object(back);
            if found {
                self.sync_active_tsf(&mut preview);
            }
            found
        };
        if !found {
            self.set_notice(hwnd, "문서에 고를 개체가 없습니다.");
        }
        invalidate(hwnd);
    }

    /// Enter or 두 번 누르기 on a text box: the caret goes into it.
    pub(super) fn enter_chosen_text_box(&self, hwnd: HWND) -> bool {
        if self.open_chosen_text_box(hwnd) {
            return true;
        }
        if let Some(target) = self.rectangle_caret_target(hwnd) {
            self.enter_rectangle_caret(hwnd, target, 0);
            return true;
        }
        if self.preview.try_borrow().is_ok_and(|preview| preview.selected_text_box_for_edit().is_ok()) {
            return self.menu_command(hwnd, WPARAM(MenuCommand::EditTextBox as usize), LPARAM(0));
        }
        false
    }

    /// 두 번 누르기 on a chosen text box enters it; on a 다각형 or 곡선 it starts 다각형 편집.
    pub(super) fn double_click_object(&self, hwnd: HWND) -> bool {
        if self.double_click_drawn_content(hwnd) {
            HELD.set(None);
            self.finish_drag(hwnd);
            return true;
        }
        let Ok(chosen) = self.preview.try_borrow().map(|preview| preview.chosen_objects()) else { return false };
        let [object] = chosen.as_slice() else { return false };
        match object.geometry.kind {
            ObjectKind::TextBox => {
                HELD.set(None);
                self.finish_drag(hwnd);
                self.enter_chosen_text_box(hwnd)
            }
            ObjectKind::Polygon | ObjectKind::Curve => {
                HELD.set(None);
                self.finish_drag(hwnd);
                self.edit_polygon(hwnd);
                true
            }
            _ => false,
        }
    }

    /// 다각형 편집 on the chosen 다각형 or 곡선; again, or Esc, ends it.
    pub(super) fn edit_polygon(&self, hwnd: HWND) {
        let target = self.polygon_target();
        let Some(owner) = target else {
            return self.set_notice(hwnd, "점을 고칠 다각형이나 곡선을 하나 고르세요. 돌리거나 뒤집은 도형은 고칠 수 없습니다.");
        };
        if EDIT_POINTS.get().is_some_and(|(known, _)| known == owner) {
            EDIT_POINTS.set(None);
            return self.set_notice(hwnd, "다각형 편집을 끝냈습니다.");
        }
        EDIT_POINTS.set(Some((owner, None)));
        self.set_notice(hwnd, "점을 끌어 옮기고 변을 눌러 점을 더합니다. Delete나 Ctrl+클릭으로 점을 지우고 Esc로 끝냅니다.");
    }

    pub(super) fn polygon_target(&self) -> Option<BodyObjectAddress> {
        let preview = self.preview.try_borrow().ok()?;
        let chosen = preview.chosen_objects();
        let [object] = chosen.as_slice() else { return None };
        (matches!(object.geometry.kind, ObjectKind::Polygon | ObjectKind::Curve) && !object.geometry.locked
            && preview.object_points(object.owner).is_some()).then_some(object.owner)
    }

    /// 다각형 열기/닫기: the last side is taken away or drawn.
    pub(super) fn toggle_polygon_closed(&self, hwnd: HWND) {
        let found = self.polygon_target().and_then(|owner| {
            self.preview.try_borrow().ok().and_then(|preview| preview.object_points(owner)).map(|found| (owner, found))
        });
        let Some((owner, (points, closed))) = found else {
            return self.set_notice(hwnd, "열거나 닫을 다각형이나 곡선을 하나 고르세요.");
        };
        if !closed && points.len() < 3 {
            return self.set_notice(hwnd, "점이 셋보다 적은 도형은 닫을 수 없습니다.");
        }
        let edit = ObjectEdit::Points { object: owner, points: points.into_iter().map(units).collect(), closed: !closed };
        if self.run_object_edit(hwnd, &edit, None, "다각형을 열거나 닫을 수 없습니다.") {
            self.set_notice(hwnd, if closed { "다각형을 열었습니다." } else { "다각형을 닫았습니다." });
        }
    }

    fn remove_polygon_point(&self, hwnd: HWND) {
        let Some((owner, Some(index))) = EDIT_POINTS.get() else { return };
        let Some((mut points, closed)) = self.preview.try_borrow().ok().and_then(|preview| preview.object_points(owner)) else { return };
        if index >= points.len() || points.len() <= if closed { 3 } else { 2 } {
            return self.set_notice(hwnd, "점을 더 지울 수 없습니다.");
        }
        points.remove(index);
        let edit = ObjectEdit::Points { object: owner, points: points.into_iter().map(units).collect(), closed };
        if self.run_object_edit(hwnd, &edit, None, "다각형의 점을 지울 수 없습니다.") {
            EDIT_POINTS.set(Some((owner, None)));
        }
    }

    pub(super) fn connector_target(&self) -> Option<(BodyObjectAddress, u8)> {
        let chosen = self.preview.try_borrow().ok()?.chosen_objects();
        let [object] = chosen.as_slice() else { return None };
        Some((object.owner, object.geometry.link?))
    }

    /// 연결선 종류 바꾸기: `line` 0 직선, 1 꺾인, 2 곡선; `arrows` 0 없음, 1 끝, 2 양쪽.
    pub(super) fn change_connector(&self, hwnd: HWND, line: Option<u8>, arrows: Option<u8>) {
        let Some((object, link)) = self.connector_target() else {
            return self.set_notice(hwnd, "종류를 바꿀 연결선을 하나 고르세요.");
        };
        let link = line.unwrap_or(link / 3) * 3 + arrows.unwrap_or(link % 3);
        self.run_object_edit(hwnd, &ObjectEdit::ConnectorKind { object, link }, None, "연결선의 종류를 바꿀 수 없습니다.");
    }
}
