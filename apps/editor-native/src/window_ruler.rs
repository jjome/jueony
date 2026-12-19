//! Working on the rulers with the mouse: 첫 줄 시작 위치, 왼쪽·오른쪽 여백 and tab stops of the caret's
//! paragraph, and the paper margins. A drag changes the document once, when the button is let go.
//! A double click opens 편집 용지, or 탭 설정 over the body.

use super::*;
use crate::hangul_chrome::palette::{INK, RULER_BAND, RULER_BODY, WORKSPACE};
use crate::hangul_chrome::{Canvas, Rect as RulerRect, rgb};
use jueony_editor_native::{ParagraphGeometry, ParagraphTabStop, ParagraphTabs};

/// Paragraph distances (1/14400 inch) and HWPUNIT (1/7200 inch) in one page DIP.
const PARAGRAPH_UNITS: f32 = 150.0;
const HWP_UNITS: f32 = 75.0;
/// How near a marker a press takes it, in DIPs.
const NEAR: f32 = 5.0;
/// A tab stop dropped this far off the ruler goes away.
const OFF_RULER: f32 = 18.0;
/// The least body width or height a margin drag leaves, in HWPUNIT (10 mm).
const LEAST_BODY: i64 = 2835;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    FirstLine,
    RestLines,
    RightMargin,
    PageLeft,
    PageRight,
    PageTop,
    PageBottom,
    Tab(usize),
}

#[derive(Clone, Copy)]
struct Drag {
    grip: Grip,
    /// Where the marker was and is, along the ruler, and how far across it the pointer is.
    from: f32,
    at: f32,
    across: f32,
    /// Between the pointer and the marker when it was taken.
    offset: f32,
}

thread_local! {
    static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
    /// The kind a press on the ruler adds: 왼쪽, 오른쪽, 가운데 or 소수점.
    static TAB_KIND: Cell<u8> = const { Cell::new(0) };
    /// The last press: its time and place, and whether it added a tab stop.
    static LAST_PRESS: Cell<Option<(u32, f32, bool)>> = const { Cell::new(None) };
}

/// The horizontal ruler in its own DIPs.
#[derive(Clone, Copy)]
struct Scale {
    body_left: f32,
    body_right: f32,
    page_left: f32,
    page_right: f32,
    zoom: f32,
}

/// Where the first line and the other lines start, from the body's left edge: a hanging indent
/// (negative) moves the other lines in.
fn line_starts(geometry: ParagraphGeometry) -> (i32, i32) {
    (geometry.margin_left + geometry.indent.max(0), geometry.margin_left + (-geometry.indent).max(0))
}

/// The left margin and indent that start the first line at `first` and the others at `rest`.
fn indent_for(first: i32, rest: i32) -> (i32, i32) {
    (first.min(rest), first - rest)
}

impl WindowState {
    fn ruler_scale(&self, owner: HWND, corner: f32) -> Option<Scale> {
        let (page, setup) = self.document_page_geometry(owner)?;
        let margins = setup?.margins;
        let dip = |length: jueony_editor_native::PageLength| length.0 as f32 / HWP_UNITS * page.zoom;
        let start = corner + self.pane_offset(owner).0;
        Some(Scale {
            body_left: start + page.left + dip(margins.left), body_right: start + page.right - dip(margins.right),
            page_left: start + page.left, page_right: start + page.right, zoom: page.zoom,
        })
    }

    /// The caret paragraph's distances and tab stops, for a body paragraph.
    fn ruler_paragraph_marks(&self) -> Option<(ParagraphGeometry, ParagraphTabs)> {
        let preview = self.preview.try_borrow().ok()?;
        let geometry = preview.paragraph_shape_target().ok()?.shape.geometry;
        Some((geometry, preview.current_paragraph_tabs().map(|(_, _, tabs)| tabs).unwrap_or_default()))
    }

    /// Draws the markers of the caret's paragraph over the painted ruler.
    pub(super) fn paint_ruler_marks(&self, owner: HWND, canvas: &Canvas<'_>, corner: f32) {
        draw_tab_mark(canvas, corner - 11.0, 12.0, TAB_KIND.get());
        let Some(scale) = self.ruler_scale(owner, corner) else { return };
        let (top, bottom) = (9.0, canvas.height);
        let drag = DRAG.get();
        let moved = |grip: Grip, at: f32| drag.filter(|drag| drag.grip == grip).map_or(at, |drag| drag.at);
        canvas.clip(RulerRect::new(corner, 0.0, canvas.width, canvas.height), || {
            // The plain markers at the body's edges give way to the paragraph's own.
            for (edge, outside_left) in [(scale.body_left, true), (scale.body_right, false)] {
                let (left, right) = if outside_left { (RULER_BAND, RULER_BODY) } else { (RULER_BODY, RULER_BAND) };
                canvas.fill(RulerRect::new(edge - 5.0, top - 1.0, edge + 5.0, top), WORKSPACE);
                canvas.fill(RulerRect::new(edge - 5.0, top, edge, bottom), left);
                canvas.fill(RulerRect::new(edge, top, edge + 5.0, bottom), right);
            }
            for (grip, edge) in [(Grip::PageLeft, scale.body_left), (Grip::PageRight, scale.body_right)] {
                let at = moved(grip, edge);
                canvas.vline(at.round(), top, bottom, rgb(210, 210, 210));
            }
            let (geometry, tabs) = self.ruler_paragraph_marks().unwrap_or((
                ParagraphGeometry { margin_left: 0, margin_right: 0, indent: 0, spacing_before: 0, spacing_after: 0 }, ParagraphTabs::default(),
            ));
            let at = |units: i32| scale.body_left + units as f32 / PARAGRAPH_UNITS * scale.zoom;
            let (first, rest) = line_starts(geometry);
            let triangle = |x: f32, down: bool| {
                let points = if down {
                    [(x - 4.0, top - 1.0), (x + 4.0, top - 1.0), (x, top + 5.0)]
                } else {
                    [(x - 4.0, bottom), (x + 4.0, bottom), (x, bottom - 6.0)]
                };
                canvas.path(&points, RULER_BODY, true, true, 1.0);
                canvas.path(&points, INK, false, true, 1.0);
            };
            triangle(moved(Grip::FirstLine, at(first)), true);
            triangle(moved(Grip::RestLines, at(rest)), false);
            let right = scale.body_right - geometry.margin_right as f32 / PARAGRAPH_UNITS * scale.zoom;
            triangle(moved(Grip::RightMargin, right), false);
            for (index, stop) in tabs.stops.iter().enumerate() {
                let place = scale.body_left + stop.position as f32 / HWP_UNITS * scale.zoom;
                let off = drag.is_some_and(|drag| drag.grip == Grip::Tab(index) && drag.across > canvas.height + OFF_RULER);
                if !off {
                    draw_tab_mark(canvas, moved(Grip::Tab(index), place) - 3.0, bottom - 9.0, stop.alignment);
                }
            }
        });
    }

    /// A press on a ruler at (`x`, `y`) in its DIPs; `upright` for the vertical ruler.
    pub(super) fn ruler_press(&self, owner: HWND, ruler: HWND, upright: bool, x: f32, y: f32) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(owner, false) {
            return;
        }
        let (along, across) = if upright { (y, x) } else { (x, y) };
        let now = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMessageTime() } as u32;
        let limit = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() };
        let second = LAST_PRESS.take().filter(|(time, place, _)| now.wrapping_sub(*time) <= limit && (place - along).abs() <= 4.0);
        if let Some((_, _, added)) = second {
            if added {
                // The first press put a tab stop there.
                self.menu_command(owner, WPARAM(MenuCommand::Undo as usize), LPARAM(0));
            }
            let corner = crate::hangul_chrome::ruler_width();
            let in_body = !upright && self.ruler_scale(owner, corner)
                .is_some_and(|scale| (scale.body_left + NEAR..scale.body_right - NEAR).contains(&x));
            let command = if in_body { MenuCommand::ParagraphTabs } else { MenuCommand::PageSetup };
            self.menu_command(owner, WPARAM(command as usize), LPARAM(0));
            return self.refresh_chrome();
        }
        LAST_PRESS.set(Some((now, along, false)));
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(owner, "보호된 문서에서는 눈금자로 모양을 바꿀 수 없습니다.");
        }
        let taken = if upright { self.upright_grip(owner, y) } else { self.level_grip(owner, x, y) };
        if let Some((grip, from)) = taken {
            DRAG.set(Some(Drag { grip, from, at: from, across, offset: along - from }));
            unsafe { SetCapture(ruler) };
            self.refresh_chrome();
        }
    }

    /// What the horizontal ruler has at (`x`, `y`). The corner box changes the tab kind, and an
    /// empty place in the body takes a new tab stop.
    fn level_grip(&self, owner: HWND, x: f32, y: f32) -> Option<(Grip, f32)> {
        let corner = crate::hangul_chrome::ruler_width();
        if x < corner {
            TAB_KIND.set((TAB_KIND.get() + 1) % 4);
            LAST_PRESS.set(None);
            self.refresh_chrome();
            return None;
        }
        let scale = self.ruler_scale(owner, corner)?;
        let middle = (9.0 + crate::hangul_chrome::RULER) / 2.0;
        let near = |place: f32| (x - place).abs() <= NEAR;
        if let Some((geometry, tabs)) = self.ruler_paragraph_marks() {
            let at = |units: i32| scale.body_left + units as f32 / PARAGRAPH_UNITS * scale.zoom;
            let (first, rest) = line_starts(geometry);
            let right = scale.body_right - geometry.margin_right as f32 / PARAGRAPH_UNITS * scale.zoom;
            if y < middle && near(at(first)) {
                return Some((Grip::FirstLine, at(first)));
            }
            if y >= middle && near(at(rest)) {
                return Some((Grip::RestLines, at(rest)));
            }
            if y >= middle && near(right) {
                return Some((Grip::RightMargin, right));
            }
            let stop = tabs.stops.iter().position(|stop| near(scale.body_left + stop.position as f32 / HWP_UNITS * scale.zoom));
            if let Some(index) = stop.filter(|_| y >= middle) {
                return Some((Grip::Tab(index), scale.body_left + tabs.stops[index].position as f32 / HWP_UNITS * scale.zoom));
            }
        }
        // The edges between the grey margins and the white body.
        if near(scale.body_left) {
            return Some((Grip::PageLeft, scale.body_left));
        }
        if near(scale.body_right) {
            return Some((Grip::PageRight, scale.body_right));
        }
        if !(scale.body_left..scale.body_right).contains(&x) {
            return None;
        }
        let position = ((x - scale.body_left) / scale.zoom * HWP_UNITS).round().max(1.0) as u32;
        let index = self.change_ruler_tabs(owner, |tabs| {
            tabs.stops.push(ParagraphTabStop { position, alignment: TAB_KIND.get(), leader: 0 });
            tabs.stops.sort_by_key(|stop| stop.position);
            tabs.stops.iter().position(|stop| stop.position == position)
        })?;
        LAST_PRESS.set(LAST_PRESS.get().map(|(time, place, _)| (time, place, true)));
        Some((Grip::Tab(index), x))
    }

    fn upright_grip(&self, owner: HWND, y: f32) -> Option<(Grip, f32)> {
        let (top, bottom) = self.ruler_body_rows(owner)?;
        if (y - top).abs() <= NEAR {
            Some((Grip::PageTop, top))
        } else if (y - bottom).abs() <= NEAR {
            Some((Grip::PageBottom, bottom))
        } else {
            None
        }
    }

    /// The body's top and bottom on the vertical ruler.
    fn ruler_body_rows(&self, owner: HWND) -> Option<(f32, f32)> {
        let (page, setup) = self.document_page_geometry(owner)?;
        let margins = setup?.margins;
        let dip = |length: jueony_editor_native::PageLength| length.0 as f32 / HWP_UNITS * page.zoom;
        let start = self.pane_offset(owner).1;
        Some((start + page.top + dip(margins.top) + dip(margins.header), start + page.bottom - dip(margins.bottom) - dip(margins.footer)))
    }

    /// Where a dragged top or bottom margin is now, for the painted vertical ruler.
    pub(super) fn dragged_body_rows(&self) -> (Option<f32>, Option<f32>) {
        let at = |grip: Grip| DRAG.get().filter(|drag| drag.grip == grip).map(|drag| drag.at);
        (at(Grip::PageTop), at(Grip::PageBottom))
    }

    /// The pointer moved with a marker held; false when none is.
    pub(super) fn ruler_drag(&self, upright: bool, x: f32, y: f32) -> bool {
        let Some(mut drag) = DRAG.get() else { return false };
        let (along, across) = if upright { (y, x) } else { (x, y) };
        drag.at = along - drag.offset;
        drag.across = across;
        DRAG.set(Some(drag));
        self.refresh_chrome();
        true
    }

    /// The button was let go: the marker's move becomes one change of the document.
    pub(super) fn ruler_release(&self, owner: HWND) -> bool {
        let Some(drag) = DRAG.take() else { return false };
        let _ = unsafe { ReleaseCapture() };
        let moved = drag.at - drag.from;
        let gone = matches!(drag.grip, Grip::Tab(_)) && drag.across > crate::hangul_chrome::RULER + OFF_RULER;
        if moved.abs() >= 1.0 || gone {
            let zoom = self.document_page_geometry(owner).map_or(1.0, |(page, _)| page.zoom).max(0.01);
            match drag.grip {
                Grip::FirstLine | Grip::RestLines | Grip::RightMargin =>
                    self.move_paragraph_marker(owner, drag.grip, (moved / zoom * PARAGRAPH_UNITS).round() as i32),
                Grip::Tab(index) => {
                    let change = (moved / zoom * HWP_UNITS).round() as i64;
                    self.change_ruler_tabs(owner, |tabs| {
                        if gone {
                            if index < tabs.stops.len() {
                                tabs.stops.remove(index);
                            }
                        } else if let Some(stop) = tabs.stops.get_mut(index) {
                            stop.position = (i64::from(stop.position) + change).clamp(1, 999_900) as u32;
                            tabs.stops.sort_by_key(|stop| stop.position);
                            tabs.stops.dedup_by_key(|stop| stop.position);
                        }
                        Some(index)
                    });
                }
                _ => self.move_page_margin(owner, drag.grip, (moved / zoom * HWP_UNITS).round() as i64),
            }
        }
        self.refresh_chrome();
        true
    }

    pub(super) fn cancel_ruler_drag(&self) {
        if DRAG.take().is_some() {
            self.refresh_chrome();
        }
    }

    /// Changes the caret paragraph's tab stops; `None` when the paragraph takes none.
    fn change_ruler_tabs(&self, owner: HWND, change: impl FnOnce(&mut ParagraphTabs) -> Option<usize>) -> Option<usize> {
        let (version, paragraph, mut tabs) = self.preview.try_borrow().ok()?.current_paragraph_tabs().ok()?;
        let before = tabs.clone();
        let result = change(&mut tabs);
        if tabs == before {
            return result;
        }
        let mut applied = false;
        self.run_edit_key(owner, |preview| {
            applied = preview.apply_paragraph_tabs(version, paragraph, tabs).is_ok();
            if !applied {
                preview.show_notice("이 문단에는 눈금자로 탭을 놓을 수 없습니다.");
            }
        });
        result.filter(|_| applied)
    }

    fn move_paragraph_marker(&self, owner: HWND, grip: Grip, change: i32) {
        let Ok(Ok(target)) = self.preview.try_borrow().map(|preview| preview.paragraph_shape_target()) else { return };
        let mut shape = target.shape;
        let (first, rest) = line_starts(shape.geometry);
        match grip {
            Grip::FirstLine => (shape.geometry.margin_left, shape.geometry.indent) = indent_for(first + change, rest),
            Grip::RestLines => (shape.geometry.margin_left, shape.geometry.indent) = indent_for(first, rest + change),
            _ => shape.geometry.margin_right = (shape.geometry.margin_right - change).max(0),
        }
        self.run_edit_key(owner, |preview| preview.apply_paragraph_shape(&target, &shape));
    }

    fn move_page_margin(&self, owner: HWND, grip: Grip, change: i64) {
        let Ok(Ok((version, section, mut setup))) = self.preview.try_borrow().map(|preview| preview.current_page_setup()) else { return };
        let moved = |length: jueony_editor_native::PageLength, change: i64| (i64::from(length.0) + change).max(0);
        let margins = setup.margins;
        let (width, height) = if setup.orientation == jueony_editor_native::PageOrientation::Landscape {
            (setup.paper_height, setup.paper_width)
        } else {
            (setup.paper_width, setup.paper_height)
        };
        let across = i64::from(width.0) - i64::from(margins.gutter.0) - LEAST_BODY;
        let down = i64::from(height.0) - i64::from(margins.header.0) - i64::from(margins.footer.0) - i64::from(margins.gutter.0) - LEAST_BODY;
        let length = |value: i64, limit: i64| jueony_editor_native::PageLength(value.min(limit.max(0)) as u32);
        match grip {
            Grip::PageLeft => setup.margins.left = length(moved(margins.left, change), across - i64::from(margins.right.0)),
            Grip::PageRight => setup.margins.right = length(moved(margins.right, -change), across - i64::from(margins.left.0)),
            Grip::PageTop => setup.margins.top = length(moved(margins.top, change), down - i64::from(margins.bottom.0)),
            _ => setup.margins.bottom = length(moved(margins.bottom, -change), down - i64::from(margins.top.0)),
        }
        self.run_edit_key(owner, |preview| {
            if preview.apply_page_setup(version, section, setup).is_err() {
                preview.show_notice("이 구역의 용지 여백은 눈금자로 바꿀 수 없습니다.");
            }
        });
    }

    /// The sizing pointer over a marker of a ruler.
    pub(super) fn ruler_cursor(&self, owner: HWND, ruler: HWND, upright: bool) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IDC_SIZENS, IDC_SIZEWE, SetCursor};
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err()
            || !unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(ruler, &mut point) }.as_bool()
        {
            return false;
        }
        let dip = 96.0 / dpi(owner).max(1) as f32;
        let (x, y) = (point.x as f32 * dip, point.y as f32 * dip);
        let on_marker = if upright {
            self.upright_grip(owner, y).is_some()
        } else {
            self.ruler_scale(owner, crate::hangul_chrome::ruler_width())
                .is_some_and(|scale| (x - scale.body_left).abs() <= NEAR || (x - scale.body_right).abs() <= NEAR)
        };
        if !on_marker {
            return false;
        }
        let Ok(cursor) = (unsafe { LoadCursorW(None, if upright { IDC_SIZENS } else { IDC_SIZEWE }) }) else { return false };
        unsafe { SetCursor(Some(cursor)) };
        true
    }
}

/// A tab stop's mark in a 7 x 7 box: └ 왼쪽, ┘ 오른쪽, ┴ 가운데, ┴ with a dot 소수점.
fn draw_tab_mark(canvas: &Canvas<'_>, x: f32, y: f32, kind: u8) {
    let stem = match kind {
        0 => x + 1.0,
        1 => x + 6.0,
        _ => x + 3.0,
    }.round();
    let (left, right) = match kind {
        0 => (x + 1.0, x + 7.0),
        1 => (x, x + 7.0),
        _ => (x, x + 7.0),
    };
    canvas.fill(RulerRect::new(stem, y, stem + 1.5, y + 7.0), INK);
    canvas.fill(RulerRect::new(left, y + 5.5, right, y + 7.0), INK);
    if kind == 3 {
        canvas.fill(RulerRect::new(x + 5.5, y + 1.0, x + 7.0, y + 2.5), INK);
    }
}
