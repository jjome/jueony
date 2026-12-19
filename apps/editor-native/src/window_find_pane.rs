//! Hangul 2024's 탐색 task pane (Ctrl+F): a search box and the list of every body match, docked
//! at the right of the document. Choosing a result selects it in the body.

use super::*;
use crate::hangul_chrome::icons::{self, Icon};
use crate::hangul_chrome::{Align, ChromePainter, Font, Rect as PaneRect, rgb};
use crate::preview::SearchHit;
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DEFAULT_CHARSET, DeleteObject, HFONT, HGDIOBJ, LOGFONTW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetParent, GetWindowTextLengthW, GetWindowTextW, LB_ADDSTRING,
    LB_GETCURSEL, LB_RESETCONTENT, MF_STRING, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_TOPALIGN, TrackPopupMenu, WM_SETFONT,
    SendMessageW, WINDOW_STYLE, WS_CHILD, WS_CLIPCHILDREN, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const PANE_CLASS: PCWSTR = w!("JueonyFindPane");
/// The pane and Hangul's thin task-pane strip at its right, in DIPs.
pub(super) const PANE_DIP: i32 = 315;
const STRIP: f32 = 40.0;
const EDIT_ID: usize = 1;
const LIST_ID: usize = 2;
// Hit areas in DIPs: close, search, the search button's menu arrow.
const CLOSE: PaneRect = PaneRect { left: 248.0, top: 3.0, right: 274.0, bottom: 27.0 };
const SEARCH: PaneRect = PaneRect { left: 214.0, top: 57.0, right: 240.0, bottom: 81.0 };
const MORE: PaneRect = PaneRect { left: 240.0, top: 57.0, right: 256.0, bottom: 81.0 };
// The search box's history arrow, and the + under the 탐색 icon in the strip (from its left edge).
const HISTORY: PaneRect = PaneRect { left: 190.0, top: 57.0, right: 208.0, bottom: 81.0 };
const PLUS_TOP: f32 = 70.0;
const PLUS_BOTTOM: f32 = 92.0;

pub(super) struct FindPane {
    pub(super) hwnd: HWND,
    edit: HWND,
    list: HWND,
    hits: RefCell<Vec<SearchHit>>,
    summary: RefCell<String>,
    /// Recent queries, newest first, for the search box arrow.
    history: RefCell<Vec<String>>,
    painter: RefCell<Option<ChromePainter>>,
    font: HFONT,
}

impl Drop for FindPane {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
        let _ = unsafe { DeleteObject(HGDIOBJ(self.font.0)) };
    }
}

fn register_class() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            lpfnWndProc: Some(pane_proc),
            hInstance: HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PANE_CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

fn scaled(dip: f32, dpi: u32) -> i32 {
    (dip * dpi.max(96) as f32 / 96.0).round() as i32
}

fn contains(rect: PaneRect, x: f32, y: f32) -> bool {
    (rect.left..rect.right).contains(&x) && (rect.top..rect.bottom).contains(&y)
}

thread_local! {
    /// The text 모두 찾기 asked for and the 선택 사항 it was asked with.
    static ASKED: std::cell::RefCell<Option<(String, jueony_editor_native::search::SearchOptions)>> = const { std::cell::RefCell::new(None) };
}

impl WindowState {
    /// Ctrl+F: opens the 탐색 pane, or puts the cursor back in its search box.
    pub(super) fn show_find_pane(&self, owner: HWND) {
        // 모두 찾기 in the 찾기 dialog lists its text here.
        let asked = crate::find_dialog::take_find_all_query();
        if let Some(query) = &asked {
            // The list follows the dialog's 선택 사항 for as long as it shows this text.
            ASKED.with(|cell| *cell.borrow_mut() = Some((query.clone(), crate::find_dialog::last_options())));
            self.find_inputs.borrow_mut().query.clone_from(query);
        }
        let open = self.chat_pane.find_pane.borrow().as_ref().map(|pane| pane.edit);
        if let Some(edit) = open {
            if let Some(query) = asked {
                let wide: Vec<u16> = query.encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
                self.run_pane_search(owner);
            } else {
                let _ = unsafe { SetFocus(Some(edit)) };
            }
            return;
        }
        if !register_class() {
            return self.open_find_dialog(owner, FindDialogMode::Find);
        }
        let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| HINSTANCE(module.0));
        let Ok(hwnd) = (unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), PANE_CLASS, None, WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0, 0, 0, 0, Some(owner), None, instance, None)
        }) else {
            return self.open_find_dialog(owner, FindDialogMode::Find);
        };
        let child = |class: PCWSTR, style: WINDOW_STYLE, id: usize| unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), class, None, WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
                0, 0, 0, 0, Some(hwnd), Some(HMENU(std::ptr::without_provenance_mut(id))), instance, None)
        };
        // ES_AUTOHSCROLL; LBS_NOTIFY | LBS_NOINTEGRALHEIGHT.
        let edit = child(w!("EDIT"), WINDOW_STYLE(0x0080), EDIT_ID);
        let list = child(w!("LISTBOX"), WS_VSCROLL | WINDOW_STYLE(0x0001 | 0x0100), LIST_ID);
        let (Ok(edit), Ok(list)) = (edit, list) else {
            let _ = unsafe { DestroyWindow(hwnd) };
            return self.open_find_dialog(owner, FindDialogMode::Find);
        };
        let dpi = dpi(owner);
        let mut face = LOGFONTW { lfHeight: -scaled(12.0, dpi), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let font = unsafe { CreateFontIndirectW(&face) };
        for control in [edit, list] {
            unsafe { SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0))) };
        }
        // Start from the last query, as Hangul keeps it in the box.
        let query = self.find_inputs.borrow().query.clone();
        if !query.is_empty() {
            let wide: Vec<u16> = query.encode_utf16().chain([0]).collect();
            let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
        }
        *self.chat_pane.find_pane.borrow_mut() = Some(FindPane {
            hwnd, edit, list, hits: RefCell::new(Vec::new()), summary: RefCell::new(String::new()), history: RefCell::new(Vec::new()),
            painter: RefCell::new(ChromePainter::new().ok()), font,
        });
        self.layout_chat_pane(owner);
        self.run_pane_search(owner);
        let _ = unsafe { SetFocus(Some(edit)) };
        unsafe { SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))) };
    }

    pub(super) fn close_find_pane(&self, owner: HWND) {
        let Some(pane) = self.chat_pane.find_pane.borrow_mut().take() else { return };
        drop(pane);
        let _ = unsafe { SetFocus(Some(owner)) };
        self.layout_chat_pane(owner);
        self.enter_found_story(owner);
    }

    /// Places the pane right of the vertical scroll bar, from the ruler down to the window bottom.
    pub(super) fn layout_find_pane(&self, owner: HWND) {
        let Some(pane) = self.chat_pane.find_pane.borrow().as_ref().map(|pane| (pane.hwnd, pane.edit, pane.list)) else { return };
        let (hwnd, edit, list) = pane;
        let Some(size) = client_size(owner) else { return };
        let dpi = dpi(owner);
        let left = self.whole_document_left(owner) + self.whole_document_size(owner).map_or(0, |size| size.width as i32)
            + if self.chrome_attached() { scaled(crate::hangul_chrome::scroll_width(), dpi) } else { 0 };
        let top = self.chrome_band_px(owner);
        let width = scaled(PANE_DIP as f32, dpi);
        let height = size.height as i32 - top;
        unsafe {
            let _ = SetWindowPos(hwnd, None, left, top, width, height.max(0), SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = SetWindowPos(edit, None, scaled(21.0, dpi), scaled(61.0, dpi), scaled(166.0, dpi), scaled(17.0, dpi),
                SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = SetWindowPos(list, None, scaled(21.0, dpi), scaled(131.0, dpi),
                width - scaled(STRIP + 42.0, dpi), (height - scaled(143.0, dpi)).max(0), SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    /// Lists every body match of the search box text.
    fn run_pane_search(&self, owner: HWND) {
        let slot = self.chat_pane.find_pane.borrow();
        let Some(pane) = slot.as_ref() else { return };
        let length = unsafe { GetWindowTextLengthW(pane.edit) }.max(0) as usize;
        let mut buffer = vec![0_u16; length + 1];
        let read = unsafe { GetWindowTextW(pane.edit, &mut buffer) }.max(0) as usize;
        let query = String::from_utf16_lossy(&buffer[..read]);
        unsafe { SendMessageW(pane.list, LB_RESETCONTENT, None, None) };
        let (hits, summary) = if query.is_empty() {
            (Vec::new(), String::new())
        } else {
            let options = ASKED.with(|cell| cell.borrow().as_ref().filter(|(asked, _)| *asked == query).map(|(_, options)| *options))
                .unwrap_or(jueony_editor_native::search::SearchOptions::EXACT);
            let found = jueony_editor_native::search::with_search_options(options, || {
                self.preview.try_borrow().ok().and_then(|preview| preview.body_search_hits(&query))
            });
            match found {
                Some((hits, more)) if more => {
                    let summary = format!("{}개 이상", hits.len());
                    (hits, summary)
                }
                Some((hits, _)) => {
                    let summary = if hits.is_empty() { "찾는 내용이 없습니다.".to_owned() } else { format!("{}개", hits.len()) };
                    (hits, summary)
                }
                None => (Vec::new(), "본문을 검색할 수 없습니다.".to_owned()),
            }
        };
        for hit in &hits {
            let row: Vec<u16> = format!("{}쪽   {}", hit.page, hit.context).encode_utf16().chain([0]).collect();
            unsafe { SendMessageW(pane.list, LB_ADDSTRING, None, Some(LPARAM(row.as_ptr() as isize))) };
        }
        if !query.is_empty() {
            self.find_inputs.borrow_mut().query = query;
        }
        *pane.hits.borrow_mut() = hits;
        *pane.summary.borrow_mut() = summary;
        let _ = unsafe { InvalidateRect(Some(pane.hwnd), None, false) };
        let _ = owner;
    }

    fn pick_pane_hit(&self, owner: HWND) {
        let hit = {
            let slot = self.chat_pane.find_pane.borrow();
            let Some(pane) = slot.as_ref() else { return };
            let row = unsafe { SendMessageW(pane.list, LB_GETCURSEL, None, None) }.0;
            let Ok(row) = usize::try_from(row) else { return };
            let Some(hit) = pane.hits.borrow().get(row).cloned() else { return };
            hit
        };
        if !self.find_input_ready(owner) {
            return;
        }
        self.cancel_text_drag(owner);
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let bounds = preview.select_search_hit(&hit);
        self.remember_pane_query();
        self.finish_find(owner, preview, bounds);
    }

    fn find_pane_width(&self, hwnd: HWND) -> f32 {
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(hwnd, &mut client) };
        client.right as f32 * 96.0 / unsafe { GetDpiForWindow(hwnd) }.max(96) as f32
    }

    fn remember_pane_query(&self) {
        let query = self.find_inputs.borrow().query.clone();
        if query.is_empty() {
            return;
        }
        if let Some(pane) = self.chat_pane.find_pane.borrow().as_ref() {
            let mut history = pane.history.borrow_mut();
            history.retain(|past| *past != query);
            history.insert(0, query);
            history.truncate(10);
        }
    }

    /// Forgets the recent queries (환경 설정 › 검색 기록 지우기).
    pub(super) fn forget_pane_queries(&self) {
        if let Some(pane) = self.chat_pane.find_pane.borrow().as_ref() {
            pane.history.borrow_mut().clear();
        }
    }

    /// The search box arrow: recent queries; choosing one searches it again.
    fn pane_history(&self, owner: HWND, pane: HWND) {
        let (edit, history) = {
            let slot = self.chat_pane.find_pane.borrow();
            let Some(found) = slot.as_ref() else { return };
            (found.edit, found.history.borrow().clone())
        };
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        if history.is_empty() {
            unsafe { let _ = AppendMenuW(menu, MF_STRING | windows::Win32::UI::WindowsAndMessaging::MF_GRAYED, 0, w!("최근 찾은 내용 없음")); }
        }
        for (index, query) in history.iter().enumerate() {
            let wide: Vec<u16> = query.encode_utf16().chain([0]).collect();
            unsafe { let _ = AppendMenuW(menu, MF_STRING, index + 1, PCWSTR(wide.as_ptr())); }
        }
        let dpi = dpi(owner);
        let mut point = POINT { x: scaled(16.0, dpi), y: scaled(HISTORY.bottom, dpi) };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(pane, &mut point) };
        let choice = unsafe {
            TrackPopupMenu(menu, TPM_RETURNCMD | TPM_TOPALIGN, point.x, point.y, None, owner, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        if let Some(query) = usize::try_from(choice.0).ok().and_then(|index| index.checked_sub(1)).and_then(|index| history.get(index)) {
            let wide: Vec<u16> = query.encode_utf16().chain([0]).collect();
            // Setting the text sends EN_CHANGE, which lists the results.
            let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
            let _ = unsafe { SetFocus(Some(edit)) };
        }
    }

    /// The strip's +: the task panes this editor offers.
    fn pane_add_menu(&self, owner: HWND, pane: HWND, y: f32) {
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        unsafe {
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("탐색"));
            let _ = AppendMenuW(menu, MF_STRING, 2, w!("작업 창"));
        }
        let dpi = dpi(owner);
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(pane, &mut client) };
        let mut point = POINT { x: client.right, y: scaled(y, dpi) };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(pane, &mut point) };
        let choice = unsafe {
            TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_TOPALIGN, point.x, point.y, None, owner, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        match choice.0 {
            1 => self.show_find_pane(owner),
            2 => unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(owner), WM_COMMAND, WPARAM(MenuCommand::WorkspaceNavigationPane as usize), LPARAM(0));
            },
            _ => {}
        }
    }

    /// The search button's arrow: Hangul's 찾기 dialogs.
    fn pane_menu(&self, owner: HWND, pane: HWND) {
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        unsafe {
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("찾기..."));
            let _ = AppendMenuW(menu, MF_STRING, 2, w!("찾아 바꾸기..."));
            let _ = AppendMenuW(menu, MF_STRING, 3, w!("다시 찾기"));
        }
        let dpi = dpi(owner);
        let mut point = POINT { x: scaled(MORE.right, dpi), y: scaled(MORE.bottom, dpi) };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(pane, &mut point) };
        let choice = unsafe {
            TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_TOPALIGN, point.x, point.y, None, owner, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        match choice.0 {
            1 => self.open_find_dialog(owner, FindDialogMode::Find),
            2 => self.open_find_dialog(owner, FindDialogMode::Replace),
            3 => self.run_pane_search(owner),
            _ => {}
        }
    }

    fn paint_find_pane(&self, hwnd: HWND) {
        let mut paint = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(hwnd, &mut client) };
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        if let Some(pane) = self.chat_pane.find_pane.borrow().as_ref() {
            let summary = pane.summary.borrow().clone();
            if let Some(painter) = pane.painter.borrow_mut().as_mut() {
                let _ = painter.paint(hdc, client.right, client.bottom, dpi, |canvas| {
                    let (width, height) = (canvas.width, canvas.height);
                    let text = rgb(34, 34, 34);
                    let muted = rgb(110, 110, 110);
                    let edge = rgb(200, 200, 200);
                    canvas.clear(rgb(247, 247, 247));
                    canvas.vline(0.0, 0.0, height, rgb(218, 218, 218));
                    // Task-pane strip with the 탐색 icon selected.
                    let strip = PaneRect::new(width - STRIP, 0.0, width, height);
                    canvas.fill(strip, rgb(240, 240, 240));
                    canvas.vline(strip.left, 0.0, height, rgb(218, 218, 218));
                    icons::draw(canvas, Icon::Find, strip.left + 11.0, 28.0, 18.0, true);
                    canvas.line(strip.left + 14.0, 81.0, strip.left + 26.0, 81.0, muted, 1.0);
                    canvas.line(strip.left + 20.0, 75.0, strip.left + 20.0, 87.0, muted, 1.0);
                    // Title row: collapse arrows, title and close.
                    canvas.text("»", PaneRect::new(12.0, 4.0, 30.0, 24.0), Font::Label, Align::Left, muted);
                    canvas.line(CLOSE.left + 5.0, CLOSE.top + 4.0, CLOSE.right - 5.0, CLOSE.bottom - 4.0, muted, 1.2);
                    canvas.line(CLOSE.right - 5.0, CLOSE.top + 4.0, CLOSE.left + 5.0, CLOSE.bottom - 4.0, muted, 1.2);
                    canvas.text("탐색", PaneRect::new(16.0, 28.0, 120.0, 50.0), Font::Menu, Align::Left, text);
                    // Search box and the binoculars button with its arrow.
                    let field = PaneRect::new(16.0, 57.0, 208.0, 81.0);
                    canvas.fill(field, rgb(255, 255, 255));
                    canvas.outline(field, edge, 1.0);
                    canvas.chevron((HISTORY.left + HISTORY.right) / 2.0, (HISTORY.top + HISTORY.bottom) / 2.0, muted);
                    let button = PaneRect::new(SEARCH.left, SEARCH.top, MORE.right, MORE.bottom);
                    canvas.fill(button, rgb(255, 255, 255));
                    canvas.outline(button, edge, 1.0);
                    icons::draw(canvas, Icon::Find, SEARCH.left + 5.0, SEARCH.top + 4.0, 16.0, true);
                    canvas.chevron(MORE.left + 8.0, (MORE.top + MORE.bottom) / 2.0, muted);
                    // Results.
                    let heading = if summary.is_empty() { "결과".to_owned() } else { format!("결과  {summary}") };
                    canvas.text(&heading, PaneRect::new(16.0, 98.0, width - STRIP - 10.0, 120.0), Font::Label, Align::Left, text);
                    let results = PaneRect::new(20.0, 130.0, width - STRIP - 20.0, height - 12.0);
                    canvas.fill(results, rgb(255, 255, 255));
                    canvas.outline(results, edge, 1.0);
                });
            }
        }
        let _ = unsafe { EndPaint(hwnd, &paint) };
    }
}

unsafe extern "system" fn pane_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let owner = unsafe { GetParent(hwnd) }.unwrap_or_default();
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
    let Some(state) = state else { return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) } };
    match message {
        WM_PAINT => {
            state.paint_find_pane(hwnd);
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => {
            let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
            let x = (lparam.0 & 0xFFFF) as i16 as f32 / dpi;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / dpi;
            if contains(CLOSE, x, y) {
                state.close_find_pane(owner);
            } else if contains(SEARCH, x, y) {
                state.run_pane_search(owner);
                state.remember_pane_query();
            } else if contains(MORE, x, y) {
                state.pane_menu(owner, hwnd);
            } else if contains(HISTORY, x, y) {
                state.pane_history(owner, hwnd);
            } else if (PLUS_TOP..PLUS_BOTTOM).contains(&y) && x >= state.find_pane_width(hwnd) - STRIP {
                state.pane_add_menu(owner, hwnd, y);
            }
            return LRESULT(0);
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let code = (wparam.0 >> 16) & 0xFFFF;
            match (id, code) {
                // EN_CHANGE: Hangul lists the results as the query is typed.
                (EDIT_ID, 0x0300) => state.run_pane_search(owner),
                // LBN_SELCHANGE
                (LIST_ID, 1) => state.pick_pane_hit(owner),
                _ => {}
            }
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}
