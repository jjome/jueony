//! 편집 화면 나누기 and 쪽 배열 in the window. Every pane shows the same document with its own page,
//! scroll, zoom and caret. One pane is edited at a time: `document_client_size`, `document_client_left`
//! and `tab_height` describe that pane, so typing, the mouse, the input method and the rulers work in
//! it as in an unsplit window. A click, or Ctrl+W,N, makes another pane the edited one; what the old
//! one showed is put aside until then.

use super::*;
use crate::page_arrangement::{self, Arrangement};
use crate::preview::PagePlace;
use crate::render::page_tiles::{PageTile, TilePage, TileSet};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IDC_SIZEALL, IDC_SIZENS, IDC_SIZEWE, SetCursor};

/// The bar between two panes, in DIPs.
const DIVIDER: f32 = 4.0;
/// A bar dropped this close to an edge joins the panes again.
const JOIN_EDGE: f32 = 0.06;

struct ParkedPane {
    view: View,
    place: PagePlace,
}

type TileKey = (DocumentVersion, u32, [bool; 4]);

pub(super) struct SplitView {
    active: Cell<usize>,
    parked: RefCell<[Option<ParkedPane>; 4]>,
    /// Where the bars are, as parts of the width and the height.
    ratio: Cell<(f32, f32)>,
    /// The bars being dragged: the upright one and the level one.
    drag: Cell<Option<(bool, bool)>>,
    pages: RefCell<Vec<(TileKey, Rc<TilePage>)>>,
}

impl Default for SplitView {
    fn default() -> Self {
        Self {
            active: Cell::new(0), parked: RefCell::new([None, None, None, None]), ratio: Cell::new((0.5, 0.5)),
            drag: Cell::new(None), pages: RefCell::new(Vec::new()),
        }
    }
}

fn pixels(dip: f32, dpi: u32) -> i32 {
    (dip * dpi.max(1) as f32 / 96.0).round() as i32
}

fn contains(rect: &RECT, x: i32, y: i32) -> bool {
    (rect.left..rect.right).contains(&x) && (rect.top..rect.bottom).contains(&y)
}

fn point_of(lparam: LPARAM) -> (i32, i32) {
    ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32)
}

const fn pane_count(mode: u8) -> usize {
    match mode {
        1 | 2 => 2,
        3 => 4,
        _ => 1,
    }
}

/// The panes of `area` and the bars between them, for a split `mode` with its bars at (`x`, `y`).
fn split_area(area: RECT, mode: u8, (x, y): (i32, i32), bar: i32) -> (Vec<RECT>, Vec<RECT>) {
    let (half, rest) = (bar / 2, bar - bar / 2);
    let top = RECT { bottom: y - half, ..area };
    let bottom = RECT { top: y + rest, ..area };
    let left_of = |rect: RECT| RECT { right: x - half, ..rect };
    let right_of = |rect: RECT| RECT { left: x + rest, ..rect };
    let level = RECT { top: y - half, bottom: y + rest, ..area };
    let upright = RECT { left: x - half, right: x + rest, ..area };
    match mode {
        1 => (vec![top, bottom], vec![level]),
        2 => (vec![left_of(area), right_of(area)], vec![upright]),
        3 => (vec![left_of(top), right_of(top), left_of(bottom), right_of(bottom)], vec![level, upright]),
        _ => (vec![area], Vec::new()),
    }
}

/// A pane's size as `View` takes it, in DIPs: its height goes on under the bars below the document.
fn pane_size(rect: &RECT, dpi: u32) -> (f32, f32) {
    let scale = 96.0 / dpi.max(1) as f32;
    ((rect.right - rect.left) as f32 * scale, (rect.bottom - rect.top) as f32 * scale + crate::hangul_chrome::bottom_height())
}

impl WindowState {
    /// The whole document area under the rulers, in client pixels.
    fn document_area(&self, hwnd: HWND) -> Option<RECT> {
        let size = self.whole_document_size(hwnd)?;
        let left = self.whole_document_left(hwnd);
        let bottom = size.height as i32 - pixels(crate::hangul_chrome::bottom_height(), dpi(hwnd));
        let top = self.chrome_top_px(hwnd) as i32;
        (bottom > top).then_some(RECT { left, top, right: left + size.width as i32, bottom })
    }

    fn split_mode(&self) -> u8 {
        if self.chrome_attached() { crate::render::split().mode } else { 0 }
    }

    fn split_layout(&self, hwnd: HWND) -> Option<(Vec<RECT>, Vec<RECT>)> {
        let area = self.document_area(hwnd)?;
        let (across, down) = self.split_view.ratio.get();
        let at = (
            area.left + ((area.right - area.left) as f32 * across) as i32,
            area.top + ((area.bottom - area.top) as f32 * down) as i32,
        );
        Some(split_area(area, self.split_mode(), at, pixels(DIVIDER, dpi(hwnd)).max(3)))
    }

    /// The edited pane while the view is split, in client pixels.
    fn active_pane_rect(&self, hwnd: HWND) -> Option<RECT> {
        if self.split_mode() == 0 {
            return None;
        }
        self.split_layout(hwnd)?.0.get(self.split_view.active.get()).copied()
    }

    /// The edited pane's width and its height down through the bars under the document, or the
    /// whole document's `size`.
    pub(super) fn pane_client_size(&self, hwnd: HWND, size: D2D_SIZE_U) -> D2D_SIZE_U {
        self.active_pane_rect(hwnd).map_or(size, |pane| D2D_SIZE_U {
            width: (pane.right - pane.left).max(0) as u32,
            height: (pane.bottom + pixels(crate::hangul_chrome::bottom_height(), dpi(hwnd))).max(0) as u32,
        })
    }

    pub(super) fn pane_client_left(&self, hwnd: HWND, left: i32) -> i32 {
        self.active_pane_rect(hwnd).map_or(left, |pane| pane.left)
    }

    /// Where the edited pane starts under the rulers, in client pixels: what `tab_height` holds.
    pub(super) fn pane_top(&self, hwnd: HWND, top: i32) -> u32 {
        self.active_pane_rect(hwnd).map_or(top, |pane| pane.top).max(0) as u32
    }

    /// How far the edited pane is from the document area's corner, in DIPs, for the rulers.
    pub(super) fn pane_offset(&self, hwnd: HWND) -> (f32, f32) {
        let scale = 96.0 / dpi(hwnd).max(1) as f32;
        self.active_pane_rect(hwnd).zip(self.document_area(hwnd)).map_or((0.0, 0.0), |(pane, area)| {
            ((pane.left - area.left) as f32 * scale, (pane.top - area.top) as f32 * scale)
        })
    }

    /// Hangul's 편집 화면 나누기 menu: 0 나누지 않음, 1 가로로, 2 세로로, 3 가로 세로. New panes start
    /// where the edited one is; joining keeps the edited one.
    pub(super) fn set_edit_split(&self, hwnd: HWND, mode: u8) {
        if !self.chrome_attached() || self.tsf_is_composing() {
            return;
        }
        self.cancel_text_drag(hwnd);
        if mode != crate::render::split().mode {
            self.split_view.parked.replace([None, None, None, None]);
            self.split_view.active.set(0);
            self.split_view.ratio.set((0.5, 0.5));
        }
        crate::render::set_split_mode(mode);
        self.layout_chat_pane(hwnd);
        self.refresh_chrome();
        invalidate(hwnd);
    }

    /// Makes pane `index` the edited one.
    fn activate_pane(&self, hwnd: HWND, index: usize) {
        let active = self.split_view.active.get();
        if index == active || index >= pane_count(self.split_mode()) || self.file_prompt.get()
            || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) || self.tsf_is_composing()
        {
            return;
        }
        self.cancel_text_drag(hwnd);
        self.clear_group_text_highlight();
        self.clear_rectangle_caret();
        {
            let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
            let mut parked = self.split_view.parked.borrow_mut();
            let next = parked[index].take();
            parked[active] = Some(ParkedPane { view: self.view.get(), place: preview.page_place() });
            self.split_view.active.set(index);
            if let Some(next) = next.filter(|next| next.place.version.document == preview.document_version().document) {
                preview.restore_page_place(&next.place);
                self.view.set(next.view);
            }
            page_arrangement::set_current_page(preview.page().map_or(0, |page| page.index));
            preview.record_painted_object_owners(None);
            self.sync_active_tsf(&mut preview);
        }
        let top = self.chrome_top_px(hwnd) as i32;
        self.tab_height.set(self.pane_top(hwnd, top));
        self.refresh_chrome();
        invalidate(hwnd);
    }

    /// 나눈 화면 이동 (Ctrl+W,N): the next pane, around.
    pub(super) fn next_split_pane(&self, hwnd: HWND) {
        let count = pane_count(self.split_mode());
        if count < 2 {
            return self.set_notice(hwnd, "편집 화면을 나눈 뒤에 다른 화면으로 옮길 수 있습니다.");
        }
        self.activate_pane(hwnd, (self.split_view.active.get() + 1) % count);
    }

    fn pane_at(&self, hwnd: HWND, x: i32, y: i32) -> Option<usize> {
        if self.split_mode() == 0 {
            return None;
        }
        self.split_layout(hwnd)?.0.iter().position(|pane| contains(pane, x, y))
    }

    /// The page a client point is on when it is not the edited one, in the edited pane.
    fn other_page_at(&self, hwnd: HWND, x: i32, y: i32) -> Option<u32> {
        if page_arrangement::arrangement() == Arrangement::Single {
            return None;
        }
        let (width, height) = self.document_viewport(hwnd)?;
        let scale = 96.0 / dpi(hwnd).max(1) as f32;
        let x = (x - self.document_client_left(hwnd)) as f32 * scale;
        let y = (y - self.tab_height.get() as i32) as f32 * scale;
        if x < 0.0 || x >= width || y < 0.0 || y >= height - crate::hangul_chrome::bottom_height() {
            return None;
        }
        let preview = self.preview.try_borrow().ok()?;
        let sheet = preview.sheet();
        let (cells, _) = self.view.get().cells(width, height, sheet);
        let page = self.view.get().page(width, height, sheet);
        let step = (page.right - page.left + page_arrangement::GAP, page.bottom - page.top + page_arrangement::GAP);
        cells.others(preview.page_count().ok()?).into_iter().find_map(|(index, across, down)| {
            let (dx, dy) = (across as f32 * step.0, down as f32 * step.1);
            ((page.left + dx..page.right + dx).contains(&x) && (page.top + dy..page.bottom + dy).contains(&y)).then_some(index)
        })
    }

    /// Tells the page code which page is shown, so its place among the cells is right.
    pub(super) fn sync_shown_page(&self) {
        if let Some(index) = self.preview.try_borrow().ok().and_then(|preview| preview.page().map(|page| page.index)) {
            page_arrangement::set_current_page(index);
        }
    }

    /// Before a button press on the document: the pane and the page under it become the edited ones.
    pub(super) fn point_at_view(&self, hwnd: HWND, lparam: LPARAM) {
        self.sync_shown_page();
        let (x, y) = point_of(lparam);
        if let Some(pane) = self.pane_at(hwnd, x, y) {
            self.activate_pane(hwnd, pane);
        }
        let Some(index) = self.other_page_at(hwnd, x, y) else { return };
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            if preview.turn_to_page(index) {
                page_arrangement::set_current_page(index);
                preview.record_painted_object_owners(None);
                invalidate(hwnd);
            }
        }
    }

    /// Dragging the bars between panes; one dropped at the edge joins the panes it parted.
    pub(super) fn split_divider_input(&self, hwnd: HWND, message: u32, lparam: LPARAM) -> bool {
        match message {
            WM_LBUTTONDOWN if self.split_mode() != 0 => {
                let (x, y) = point_of(lparam);
                let hit = self.divider_at(hwnd, x, y);
                if hit == (false, false) {
                    return false;
                }
                unsafe { SetCapture(hwnd) };
                self.split_view.drag.set(Some(hit));
                true
            }
            WM_MOUSEMOVE => {
                let Some((upright, level)) = self.split_view.drag.get() else { return false };
                let Some(area) = self.document_area(hwnd) else { return false };
                let (x, y) = point_of(lparam);
                let (mut across, mut down) = self.split_view.ratio.get();
                if upright {
                    across = ((x - area.left) as f32 / (area.right - area.left).max(1) as f32).clamp(0.02, 0.98);
                }
                if level {
                    down = ((y - area.top) as f32 / (area.bottom - area.top).max(1) as f32).clamp(0.02, 0.98);
                }
                self.split_view.ratio.set((across, down));
                self.tab_height.set(self.pane_top(hwnd, area.top));
                invalidate(hwnd);
                true
            }
            WM_LBUTTONUP => {
                let Some((upright, level)) = self.split_view.drag.take() else { return false };
                let _ = unsafe { ReleaseCapture() };
                let (across, down) = self.split_view.ratio.get();
                let edge = |part: f32| !(JOIN_EDGE..=1.0 - JOIN_EDGE).contains(&part);
                let mode = self.split_mode();
                let left = match (mode, upright && edge(across), level && edge(down)) {
                    (_, true, true) | (1, _, true) | (2, true, _) => 0,
                    (3, true, false) => 1,
                    (3, false, true) => 2,
                    _ => mode,
                };
                if left == mode {
                    self.layout_chat_pane(hwnd);
                } else {
                    self.set_edit_split(hwnd, left);
                }
                true
            }
            WM_CAPTURECHANGED => {
                self.split_view.drag.set(None);
                false
            }
            _ => false,
        }
    }

    /// Which bars a client point is on: the upright one and the level one.
    fn divider_at(&self, hwnd: HWND, x: i32, y: i32) -> (bool, bool) {
        let Some((_, bars)) = self.split_layout(hwnd) else { return (false, false) };
        let hit = |index: usize| bars.get(index).is_some_and(|bar| contains(bar, x, y));
        match self.split_mode() {
            1 => (false, hit(0)),
            2 => (hit(0), false),
            3 => (hit(1), hit(0)),
            _ => (false, false),
        }
    }

    /// The sizing pointer over a bar between panes.
    pub(super) fn split_divider_cursor(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        if self.split_mode() == 0 || wparam.0 != hwnd.0 as usize || lparam.0 as u16 != 1 {
            return false;
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err()
            || !unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) }.as_bool()
        {
            return false;
        }
        let kind = match self.divider_at(hwnd, point.x, point.y) {
            (false, false) => return false,
            (true, true) => IDC_SIZEALL,
            (true, false) => IDC_SIZEWE,
            (false, true) => IDC_SIZENS,
        };
        let Ok(cursor) = (unsafe { LoadCursorW(None, kind) }) else { return false };
        unsafe { SetCursor(Some(cursor)) };
        true
    }

    /// The wheel: over another pane it scrolls that pane; 화면 잠금 keeps Ctrl+wheel from zooming; and
    /// with several pages shown, going past the end turns to the next ones.
    pub(super) fn wheel_split_pane(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        self.sync_shown_page();
        let control = wparam.0 & MK_CONTROL != 0;
        if control && crate::view_layout::zoom_locked() {
            return true;
        }
        let (x, y) = point_of(lparam);
        let mut point = POINT { x, y };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) };
        let notches = f32::from((wparam.0 >> 16) as u16 as i16) / 120.0;
        if let Some(pane) = self.pane_at(hwnd, point.x, point.y).filter(|pane| *pane != self.split_view.active.get()) {
            self.wheel_parked_pane(hwnd, pane, notches, wparam.0);
            return true;
        }
        if control || wparam.0 & MK_SHIFT != 0 || page_arrangement::arrangement() == Arrangement::Single {
            return false;
        }
        let Some((width, height)) = self.document_viewport(hwnd) else { return false };
        let turned = {
            let Ok(preview) = self.preview.try_borrow() else { return false };
            let view = self.view.get();
            if view.can_scroll_vertically(-notches, width, height, preview.sheet()) {
                return false;
            }
            let (cells, _) = view.cells(width, height, preview.sheet());
            let group = cells.columns * cells.rows;
            let shown = preview.page().map_or(0, |page| page.index);
            let last = preview.page_count().unwrap_or(1).saturating_sub(1);
            if notches < 0.0 { (shown + group).min(last) } else { shown.saturating_sub(group) }
        };
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return true;
        }
        let moved = self.preview.try_borrow_mut().is_ok_and(|mut preview| preview.turn_to_page(turned));
        if moved {
            page_arrangement::set_current_page(turned);
            let edge = if notches < 0.0 { PageDirection::Previous } else { PageDirection::Next };
            self.change_view(hwnd, |view, width, height, sheet| view.scroll_to_vertical_edge(edge, width, height, sheet));
            self.refresh_chrome();
        }
        true
    }

    fn wheel_parked_pane(&self, hwnd: HWND, pane: usize, notches: f32, keys: usize) {
        let Some(rect) = self.split_layout(hwnd).and_then(|(panes, _)| panes.get(pane).copied()) else { return };
        let Ok(preview) = self.preview.try_borrow() else { return };
        let mut parked = self.split_view.parked.borrow_mut();
        let state = parked[pane].get_or_insert_with(|| ParkedPane { view: self.view.get(), place: preview.page_place() });
        let (width, height) = pane_size(&rect, dpi(hwnd));
        page_arrangement::set_current_page(state.place.page);
        let sheet = preview.page_copy(state.place.page)
            .map_or(Sheet::A4, |page| Sheet { width: page.size.width as f32, height: page.size.height as f32 });
        if keys & MK_CONTROL != 0 {
            state.view.change_zoom(notches, width, height, sheet);
        } else if keys & MK_SHIFT != 0 {
            state.view.scroll(-notches, 0.0, width, height, sheet);
        } else if state.view.can_scroll_vertically(-notches, width, height, sheet) {
            state.view.scroll(0.0, -notches, width, height, sheet);
        } else {
            // Past the end of its page the pane goes on to the next one.
            let (cells, _) = state.view.cells(width, height, sheet);
            let group = cells.columns * cells.rows;
            let last = preview.page_count().unwrap_or(1).saturating_sub(1);
            let next = if notches < 0.0 { (state.place.page + group).min(last) } else { state.place.page.saturating_sub(group) };
            if next != state.place.page {
                state.place.page = next;
                page_arrangement::set_current_page(next);
                let edge = if notches < 0.0 { PageDirection::Previous } else { PageDirection::Next };
                state.view.scroll_to_vertical_edge(edge, width, height, sheet);
            }
        }
        page_arrangement::set_current_page(preview.page().map_or(0, |page| page.index));
        invalidate(hwnd);
    }

    /// Page `index` with its marks, kept until the document or what is shown changes.
    fn tile_page(&self, hwnd: HWND, preview: &mut Preview, index: u32) -> Option<Rc<TilePage>> {
        use crate::hangul_chrome::view_flag;
        let chrome = self.chrome_attached();
        let key = (preview.document_version(), index,
            [view_flag("조판 부호"), view_flag("메모"), view_flag("문단 부호"), self.tracking_changes()]);
        if let Some((_, kept)) = self.split_view.pages.borrow().iter().find(|(kept, _)| *kept == key) {
            return Some(Rc::clone(kept));
        }
        let document = preview.page_copy(index)?;
        let sheet = Sheet { width: document.size.width as f32, height: document.size.height as f32 };
        let dip = |length: jueony_editor_native::PageLength| (f64::from(length.0) * 96.0 / 7200.0) as f32;
        let setup = preview.page_setup_at(index).filter(|_| chrome);
        let body_margins = setup.as_ref().map(|(setup, _)| {
            let margins = setup.margins;
            [dip(margins.left), dip(margins.top) + dip(margins.header), dip(margins.right), dip(margins.bottom) + dip(margins.footer)]
        });
        let body_gutter = setup.as_ref().map_or((0.0, 0), |(setup, binding)| (dip(setup.margins.gutter), match binding {
            Some(jueony_editor_native::PageBinding::Facing) => 1,
            Some(jueony_editor_native::PageBinding::Top) => 2,
            _ => 0,
        }));
        let (document, mut page) = preview.with_page(document, |preview| TilePage {
            document: None, sheet, body_margins, body_gutter,
            paragraph_marks: if chrome && view_flag("문단 부호") { preview.paragraph_end_marks() } else { Vec::new() },
            quick_marks: self.quick_bookmark_marks(preview),
            field_guides: if chrome { preview.field_guide_marks() } else { Vec::new() },
            memos: if chrome { preview.annotation_marks(view_flag("메모"), view_flag("메모 안내선")) } else { Default::default() },
            form_marks: preview.form_marks(),
            control_marks: if chrome && view_flag("조판 부호") { preview.control_mark_positions() } else { Vec::new() },
            change_marks: if chrome { self.tracked_change_marks(hwnd, preview) } else { Default::default() },
            cell_edges: if chrome { preview.cell_edge_styles() } else { Vec::new() },
            table_colors: preview.table_line_colors(),
            table_lines: if chrome { preview.table_cell_lines() } else { Vec::new() },
        });
        page.document = Some(document);
        let page = Rc::new(page);
        self.split_view.pages.borrow_mut().push((key, Rc::clone(&page)));
        Some(page)
    }

    /// The pages to paint beside the edited one.
    pub(super) fn page_tiles(&self, hwnd: HWND) -> TileSet {
        let mode = self.split_mode();
        self.sync_shown_page();
        if mode == 0 && page_arrangement::arrangement() == Arrangement::Single {
            self.split_view.pages.borrow_mut().clear();
            return TileSet::default();
        }
        let Some(size) = self.document_client_size(hwnd) else { return TileSet::default() };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return TileSet::default() };
        let dpi = dpi(hwnd);
        let bars = pixels(crate::hangul_chrome::bottom_height(), dpi);
        let shown = preview.page().map_or(0, |page| page.index);
        let count = preview.page_count().unwrap_or(1).max(1);
        let active = self.split_view.active.get();
        let (panes, dividers) = if mode == 0 {
            let (left, top) = (self.document_client_left(hwnd), self.tab_height.get() as i32);
            (vec![RECT { left, top, right: left + size.width as i32, bottom: size.height as i32 - bars }], Vec::new())
        } else {
            self.split_layout(hwnd).unwrap_or_default()
        };
        let document = preview.document_version().document;
        let mut tiles = Vec::new();
        for (index, rect) in panes.iter().enumerate() {
            if rect.right <= rect.left || rect.bottom <= rect.top {
                continue;
            }
            let edited = mode == 0 || index == active;
            let (page, view) = if edited {
                (shown, self.view.get())
            } else {
                let mut parked = self.split_view.parked.borrow_mut();
                // A pane not used yet, or left by another tab's document, starts where the edited one is.
                if parked[index].as_ref().is_none_or(|pane| pane.place.version.document != document) {
                    parked[index] = Some(ParkedPane { view: self.view.get(), place: preview.page_place() });
                }
                parked[index].as_ref().map_or((shown, self.view.get()), |pane| (pane.place.page.min(count - 1), pane.view))
            };
            let own = if edited { None } else { self.tile_page(hwnd, &mut preview, page) };
            let cell_sheet = own.as_ref().map_or_else(|| preview.sheet(), |page| page.sheet);
            let (width, height) = pane_size(rect, dpi);
            page_arrangement::set_current_page(page);
            let (cells, _) = view.cells(width, height, cell_sheet);
            let mut pages: Vec<Rc<TilePage>> = own.into_iter().collect();
            for (page, _, _) in cells.others(count) {
                pages.extend(self.tile_page(hwnd, &mut preview, page));
            }
            tiles.extend(pages.into_iter().map(|page| PageTile {
                page, view, cell_sheet, left: rect.left, width: (rect.right - rect.left) as u32, top: rect.top as u32,
                height: (rect.bottom + bars) as u32,
            }));
        }
        page_arrangement::set_current_page(shown);
        self.split_view.pages.borrow_mut().retain(|(_, page)| tiles.iter().any(|tile: &PageTile| Rc::ptr_eq(&tile.page, page)));
        TileSet {
            tiles, pane_height: (mode != 0).then_some(size.height),
            dividers: dividers.into_iter().map(|bar: RECT| [bar.left, bar.top, bar.right, bar.bottom]).collect(),
        }
    }

    /// 쪽 배열: shows `arrangement` and keeps it for the next run.
    pub(super) fn set_page_arrangement(&self, hwnd: HWND, arrangement: Arrangement) {
        page_arrangement::set_arrangement(arrangement);
        crate::view_layout::set_value("page-arrangement", &arrangement.to_text());
        self.change_view(hwnd, |view, _, _, _| view.reset_scroll());
        self.refresh_chrome();
    }

    /// 화면 잠금: keeps the zoom as it is until it is turned off.
    pub(super) fn toggle_zoom_lock(&self, hwnd: HWND) {
        let locked = !crate::view_layout::zoom_locked();
        crate::view_layout::set_flag("zoom-locked", locked);
        if locked {
            // The zoom shown now stays, also when the window changes size.
            self.change_view(hwnd, |view, width, height, sheet| {
                let percent = (view.page(width, height, sheet).zoom * 100.0).round() as u16;
                if let Some(percent) = jueony_editor_native::view_preferences::ZoomPercent::new(percent) {
                    view.set_zoom_percent(percent, width, height, sheet);
                }
            });
        }
        self.set_notice(hwnd, if locked { "화면 확대 비율을 잠갔습니다." } else { "화면 잠금을 풀었습니다." });
        self.refresh_chrome();
    }

    /// 확대/축소: zoom, 쪽 배열 and 화면 잠금 in one dialog.
    pub(super) fn open_zoom_dialog(&self, hwnd: HWND) {
        use crate::zoom_dialog::{Choice, Zoom};
        use jueony_editor_native::view_preferences::{ViewPreferences, ZoomPercent};
        let Some((width, height)) = self.document_viewport(hwnd) else { return };
        if !self.begin_file_prompt(hwnd) { return; }
        let start = {
            let preview = self.preview.borrow();
            let zoom = self.view.get().page(width, height, preview.sheet()).zoom;
            let shown = (zoom * 100.0).round().clamp(15.0, 300.0) as u16;
            Choice {
                zoom: match self.view.get().preference() {
                    ViewPreferences::FitPage => Zoom::Page,
                    ViewPreferences::FitWidth => Zoom::Width,
                    _ => Zoom::Percent(shown),
                },
                shown, arrangement: page_arrangement::arrangement(), locked: crate::view_layout::zoom_locked(),
            }
        };
        let chosen = crate::zoom_dialog::show(hwnd, start);
        self.end_file_prompt(hwnd);
        let Some(choice) = chosen else { return };
        if choice.arrangement != start.arrangement {
            self.set_page_arrangement(hwnd, choice.arrangement);
        }
        // 설정 in this dialog sets the zoom even while it is locked.
        self.change_view(hwnd, |view, width, height, sheet| match choice.zoom {
            Zoom::Page => *view = View::from_preference(ViewPreferences::FitPage),
            Zoom::Width => *view = View::from_preference(ViewPreferences::FitWidth),
            Zoom::Percent(percent) => {
                if let Some(percent) = ZoomPercent::new(percent) {
                    view.set_zoom_percent(percent, width, height, sheet);
                }
            }
        });
        if choice.locked != start.locked {
            self.toggle_zoom_lock(hwnd);
        }
        self.refresh_chrome();
    }

    /// Brings `bounds` into view at the zoom that is shown, for 화면 잠금, several pages and split
    /// views. False where the plain view keeps its own way.
    pub(super) fn reveal_at_this_zoom(&self, hwnd: HWND, page_index: u32, bounds: &[BodyCaretRect; 2]) -> bool {
        if !crate::view_layout::zoom_locked() && page_arrangement::arrangement() == Arrangement::Single && self.split_mode() == 0 {
            return false;
        }
        self.change_view(hwnd, |view, width, height, sheet| {
            let page = view.page(width, height, sheet);
            let bottom = height - crate::hangul_chrome::bottom_height();
            let hidden = bounds.iter().filter(|bound| bound.page_index == page_index).find(|bound| {
                let x = page.left + bound.x as f32 * page.zoom;
                let top = page.top + bound.y as f32 * page.zoom;
                x < 0.0 || x >= width || top < 0.0 || top + bound.height as f32 * page.zoom > bottom
            });
            if let Some(bound) = hidden {
                view.reveal_page_point(bound.x as f32, (bound.y + bound.height / 2.0) as f32, width, height, sheet);
            }
        });
        true
    }

    /// Shows or hides one of the rulers or scroll bars.
    pub(super) fn toggle_view_bar(&self, hwnd: HWND, bar: crate::view_layout::Bar) {
        crate::view_layout::toggle(bar);
        self.layout_chat_pane(hwnd);
        self.refresh_chrome();
        invalidate(hwnd);
    }
}
