use super::*;

impl WindowState {
    pub(super) fn begin_text_drag(&self, hwnd: HWND, input: WPARAM, lparam: LPARAM) -> bool {
        let dismissed_group = self.group_text_highlight.borrow().is_some();
        self.clear_group_text_highlight();
        let request = self.cell_endnote_read.borrow_mut().take();
        if let Some(request) = request
            && self.read_cell_endnote_at(hwnd, lparam, request)
        {
            return true;
        }
        self.cancel_text_drag(hwnd);
        // Shift+클릭 adds a drawing object or picture to the chosen ones (Hangul's 개체 선택).
        if input.0 & (MK_CONTROL | MK_SHIFT) == MK_SHIFT && self.toggle_boxed_object(hwnd, lparam) {
            return true;
        }
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            preview.clear_wrapped_line_end();
            // A click on the page lets 개체 선택's box go.
            preview.clear_box_selection();
        }
        // A click on a link (or a 하이퍼링크로 연결 상호 참조) follows it, and Ctrl+클릭 puts the
        // caret in it instead, as Hangul 2024 does (12-19).
        if follows_link_on_click(input.0) && self.follow_link(hwnd, lparam) {
            FOLLOWED_LINK.set(true);
            return true;
        }
        // Ctrl+클릭 on a picture or drawing object that carries a link follows it (Hangul 2024,
        // 12-19); a plain click chooses the object.
        if follows_object_link_on_click(input.0)
            && self.page_point(hwnd, lparam).is_some_and(|(x, y)| self.follow_object_link(hwnd, x, y))
        {
            FOLLOWED_LINK.set(true);
            return true;
        }
        let extend = input.0 & MK_CONTROL != 0;
        let picture_pair = input.0 & (MK_CONTROL | MK_SHIFT) == (MK_CONTROL | MK_SHIFT);
        enum PointerSelection {
            GroupHighlight,
            Drag(TextDrag),
        }
        let Some(selection) = self.with_pointer(hwnd, lparam, |preview, x, y| {
            if input.0 & (MK_CONTROL | MK_SHIFT) == 0
                && let Some(mut hit) = self.group_hit_in_painted_frame(hwnd, preview, x, y)
            {
                if pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0)
                    && let GroupTextHit::Direct(direct) = &hit.hit
                    && direct.root_bounds.is_some_and(|bounds| hit.frame.keeps_direct_group_visible(hit.frame, preview, bounds))
                {
                    hit.root_selected = true;
                    preview.show_notice("그룹 전체를 선택했습니다. Esc로 선택을 해제할 수 있습니다.");
                }
                preview.clear_pointer_object_focus();
                *self.group_text_highlight.borrow_mut() = Some(hit);
                self.story_writes_suspended.set(true);
                self.clear_tsf_viewport();
                return Some(PointerSelection::GroupHighlight);
            }
            let drag = if picture_pair && unsafe { GetFocus() } == hwnd
                && let Some(drag) = preview.begin_direct_object_triple_drag(x, y, |preview| {
                    let (tab, workspace, source) = self.mixed_restore_frame_scope(preview)?;
                    Some((tab, workspace, source.generation))
                })
            {
                Some(drag)
            } else {
                let mixed = picture_pair && unsafe { GetFocus() } == hwnd
                    && !self.file_prompt.get() && !self.tsf_is_composing()
                    && self.document_view.try_borrow().is_ok_and(|binding| {
                        self.picture_pair_binding_is_current(preview, binding.as_ref())
                    });
                mixed.then(|| preview.begin_mixed_object_drag(x, y)).flatten()
                    .or_else(|| preview.begin_picture_pair_drag(x, y, picture_pair))
                    .or_else(|| preview.begin_group_child_order_drag(x, y, extend && !picture_pair))
                    .or_else(|| preview.begin_rectangle_object_mix_drag(x, y, extend && !picture_pair))
                    .or_else(|| preview.begin_rectangle_triple_drag(x, y, extend))
                    .or_else(|| preview.begin_rectangle_set_drag(x, y, extend))
                    .or_else(|| preview.begin_rectangle_pair_drag(x, y, extend))
                    .or_else(|| preview.begin_text_drag(x, y))
            }?;
            self.sync_active_tsf(preview);
            Some(PointerSelection::Drag(drag))
        }) else {
            if let Ok(mut preview) = self.preview.try_borrow_mut() {
                preview.clear_rectangle_focus();
                preview.clear_picture_pair_focus();
                preview.clear_cell_input_field_focus();
            }
            if dismissed_group && !self.file_prompt.get() && !self.tsf_is_composing() {
                self.remember_direct_group_focus(None);
            }
            invalidate(hwnd);
            return false;
        };
        let PointerSelection::Drag(drag) = selection else {
            let selected = self.group_text_highlight.borrow().clone();
            self.remember_direct_group_focus(selected.as_ref());
            invalidate(hwnd);
            return true;
        };
        self.remember_direct_group_focus(None);
        unsafe {
            if GetFocus() != hwnd {
                let _ = SetFocus(Some(hwnd));
            }
            let _ = SetCapture(hwnd);
            if GetCapture() == hwnd {
                self.text_drag.set(Some(drag));
            }
        }
        // A following close or tab switch can save the view before a queued
        // WM_PAINT runs. Obtain the current owner's real draw receipt now.
        if self.preview.try_borrow().is_ok_and(|preview| preview.has_unpainted_inline_picture_selection()) {
            invalidate(hwnd);
            let _ = unsafe { UpdateWindow(hwnd) };
        }
        true
    }

    pub(super) fn extend_text_drag(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some(drag) = self.text_drag.get() else { return false };
        self.update_pointer(hwnd, lparam, |preview, x, y| {
            preview.extend_text_drag(drag, x, y).then_some(())
        });
        true
    }

    pub(super) fn update_pointer<T>(
        &self, hwnd: HWND, lparam: LPARAM,
        select: impl FnOnce(&mut Preview, f64, f64) -> Option<T>,
    ) -> Option<T> {
        self.with_pointer(hwnd, lparam, |preview, x, y| {
            let selected = select(preview, x, y)?;
            self.sync_active_tsf(preview);
            Some(selected)
        })
    }

    pub(super) fn with_pointer<T>(
        &self, hwnd: HWND, lparam: LPARAM,
        select: impl FnOnce(&mut Preview, f64, f64) -> Option<T>,
    ) -> Option<T> {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false)
            || self.tsf_is_composing()
        {
            return None;
        }
        let size = self.document_client_size(hwnd)?;
        let mut preview = self.preview.try_borrow_mut().ok()?;
        let mut point = ClientPoint::from_mouse_parameter(lparam.0);
        point.x -= self.document_client_left(hwnd);
        let (x, y) = point
            .on_page_below((size.width, size.height), dpi(hwnd), self.view.get(), preview.sheet(), self.tab_height.get())?;
        let (x, y) = preview.unturned_point((x, y));
        let selected = select(&mut preview, x, y)?;
        invalidate(hwnd);
        Some(selected)
    }

    pub(super) fn body_drag_edge_target(
        &self, hwnd: HWND, lparam: LPARAM, sheet: Sheet,
    ) -> Option<(PageDirection, (f32, f32), f32)> {
        let point = ClientPoint::from_mouse_parameter(lparam.0);
        let dip = 96.0 / dpi(hwnd) as f32;
        let (width, height) = self.document_viewport(hwnd)?;
        let x = (point.x - self.document_client_left(hwnd)) as f32 * dip;
        let y = (point.y as f32 - self.tab_height.get() as f32) * dip;
        let page = self.view.get().page(width, height, sheet);
        let bottom = height - crate::hangul_chrome::bottom_height();
        if !(0.0..width).contains(&x) || !(page.left..page.right).contains(&x)
            || !(0.0..bottom).contains(&y)
        {
            return None;
        }
        let inset = BODY_DRAG_EDGE_INSET.min(bottom / 4.0);
        let direction = if y < inset {
            PageDirection::Previous
        } else if y >= bottom - inset {
            PageDirection::Next
        } else {
            return None;
        };
        Some((direction, (width, height), x))
    }

    pub(super) fn body_drag_edge_input_ready(&self, hwnd: HWND) -> bool {
        (unsafe { GetCapture() == hwnd && GetFocus() == hwnd })
            && !self.file_prompt.get() && self.document_read_input_ready()
    }

    pub(super) fn update_body_drag_edge(&self, hwnd: HWND, lparam: LPARAM) {
        let armed = self.text_drag.get().is_some_and(TextDrag::is_body)
            && self.body_drag_edge_input_ready(hwnd)
            && self.preview.try_borrow().is_ok_and(|preview|
                self.body_drag_edge_target(hwnd, lparam, preview.sheet()).is_some());
        if !armed {
            self.stop_body_drag_edge(hwnd);
        } else if self.body_drag_edge.get().is_some()
            || unsafe { SetTimer(Some(hwnd), BODY_DRAG_EDGE_TIMER, BODY_DRAG_EDGE_INTERVAL_MS, None) } != 0
        {
            self.body_drag_edge.set(Some(lparam));
        }
    }

    pub(super) fn scroll_body_drag_edge(&self, hwnd: HWND) {
        let Some(lparam) = self.body_drag_edge.get() else { return };
        let Some(drag) = self.text_drag.get().filter(|_| self.body_drag_edge_input_ready(hwnd)) else {
            self.stop_body_drag_edge(hwnd);
            return;
        };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let Some((direction, viewport, x)) = self.body_drag_edge_target(hwnd, lparam, preview.sheet()) else {
            self.stop_body_drag_edge(hwnd);
            return;
        };
        let mut view = self.view.get();
        if !preview.scroll_body_drag_edge(drag, direction, &mut view, viewport, x) {
            self.stop_body_drag_edge(hwnd);
            return;
        }
        self.view.set(view);
        preview.record_painted_object_owners(None);
        self.sync_active_tsf(&mut preview);
        invalidate(hwnd);
    }

    pub(super) fn stop_body_drag_edge(&self, hwnd: HWND) {
        if self.body_drag_edge.take().is_some() {
            let _ = unsafe { KillTimer(Some(hwnd), BODY_DRAG_EDGE_TIMER) };
        }
    }

    pub(super) fn cancel_text_drag(&self, hwnd: HWND) {
        self.stop_body_drag_edge(hwnd);
        if self.text_drag.take().is_some() && unsafe { GetCapture() } == hwnd {
            let _ = unsafe { ReleaseCapture() };
        }
    }
}

thread_local! {
    /// The last left click in the page: when (ms) and where (client pixels).
    static LAST_CLICK: std::cell::Cell<Option<(u32, i32, i32)>> = const { std::cell::Cell::new(None) };
    /// The click just handled followed a link: it starts no double click.
    static FOLLOWED_LINK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a left click with the keys in `keys` (the message's `wParam`) follows the link under
/// it. Hangul 2024 (12-19) follows a link or a 하이퍼링크로 연결 상호 참조 on a plain click and
/// only puts the caret in it on Ctrl+클릭; Shift+클릭 extends the block.
pub(super) fn follows_link_on_click(keys: usize) -> bool {
    keys & (MK_CONTROL | MK_SHIFT) == 0
}

/// Whether a left click with `keys` follows the link of a picture or drawing object under it:
/// Ctrl+클릭, as Hangul 2024's help says and it did (12-19).
pub(super) fn follows_object_link_on_click(keys: usize) -> bool {
    keys & (MK_CONTROL | MK_SHIFT) == MK_CONTROL
}

/// The pointer over a link: a hand, as Hangul's help describes it, where a click with `keys`
/// would follow the link (text links with no key held, object links with Ctrl held).
pub(super) fn link_pointer_wanted(keys: usize, on_text_link: impl FnOnce() -> bool, on_object_link: impl FnOnce() -> bool) -> bool {
    (follows_link_on_click(keys) && on_text_link()) || (follows_object_link_on_click(keys) && on_object_link())
}

impl WindowState {
    /// WM_SETCURSOR in the page: a hand over a link a click would follow. True when it was set.
    pub(super) fn link_cursor(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::ScreenToClient;
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, IDC_HAND, SetCursor};
        const HTCLIENT: u16 = 1;
        if wparam.0 != hwnd.0 as usize || lparam.0 as u16 != HTCLIENT || self.file_prompt.get() || self.text_drag.get().is_some() {
            return false;
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() || !unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
            return false;
        }
        let client = LPARAM(((point.y as u16 as isize) << 16) | point.x as u16 as isize);
        let Some((x, y)) = self.page_point(hwnd, crate::render::split_translate(client)) else { return false };
        let keys = (if pressed(VK_CONTROL.0) { MK_CONTROL } else { 0 }) | (if pressed(VK_SHIFT.0) { MK_SHIFT } else { 0 });
        let Ok(preview) = self.preview.try_borrow() else { return false };
        if !link_pointer_wanted(keys, || preview.link_under_pointer(x, y), || preview.object_link_at(x, y).is_some()) {
            return false;
        }
        match unsafe { LoadCursorW(None, IDC_HAND) } {
            Ok(hand) => {
                unsafe { SetCursor(Some(hand)) };
                true
            }
            Err(_) => false,
        }
    }

    /// Ctrl or Shift pressed or let go: the pointer changes at once over an object's link (a
    /// hand while Ctrl is held) without waiting for the mouse to move. Never takes the key.
    pub(super) fn refresh_link_pointer(&self, hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SendMessageW, WM_MOUSEMOVE, WM_SETCURSOR, WindowFromPoint};
        if !refreshes_link_pointer(message, wparam.0, lparam.0) || self.file_prompt.get() {
            return false;
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() || unsafe { WindowFromPoint(point) } != hwnd {
            return false;
        }
        const HTCLIENT: isize = 1;
        let _ = unsafe { SendMessageW(hwnd, WM_SETCURSOR, Some(WPARAM(hwnd.0 as usize)), Some(LPARAM(HTCLIENT | ((WM_MOUSEMOVE as isize) << 16)))) };
        false
    }
}

/// Whether key `message` for virtual key `key` changes which pointer a link wants: Ctrl or Shift
/// going down (not its auto-repeat, bit 30 of `lparam`) or up.
pub(super) fn refreshes_link_pointer(message: u32, key: usize, lparam: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::WM_KEYUP;
    let modifier = key == usize::from(VK_CONTROL.0) || key == usize::from(VK_SHIFT.0);
    modifier && (message == WM_KEYUP || (message == WM_KEYDOWN && lparam & (1 << 30) == 0))
}

/// Whether a click at `at` and `time` is the second of a double click, as Windows counts them.
fn second_click(at: (i32, i32), time: u32) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXDOUBLECLK, SM_CYDOUBLECLK};
    let previous = LAST_CLICK.replace(Some((time, at.0, at.1)));
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXDOUBLECLK) / 2, GetSystemMetrics(SM_CYDOUBLECLK) / 2) };
    let double = previous.is_some_and(|(then, x, y)| {
        time.wrapping_sub(then) <= unsafe { GetDoubleClickTime() } && (at.0 - x).abs() <= width && (at.1 - y).abs() <= height
    });
    if double {
        // A third click starts counting again.
        LAST_CLICK.set(None);
    }
    double
}

impl WindowState {
    /// 두 번 누르기 in body text selects the word under the pointer, as Hangul does.
    pub(super) fn double_click_word(&self, hwnd: HWND, lparam: LPARAM) {
        let at = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
        let time = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMessageTime() } as u32;
        if FOLLOWED_LINK.replace(false) {
            LAST_CLICK.set(None);
            return;
        }
        if !second_click(at, time) || self.tsf_is_composing() {
            return;
        }
        // 두 번 누르기 on an OLE object opens it in its program, as in Hangul.
        if self.double_click_video(hwnd) {
            return;
        }
        if self.double_click_ole_object(hwnd) || self.double_click_equation(hwnd) {
            return;
        }
        // 두 번 누르기 puts the caret in a text box, also one in a group.
        if self.double_click_text_box(hwnd, lparam) {
            return;
        }
        // 두 번 누르기 enters a text box and starts 다각형 편집.
        if self.double_click_object(hwnd) {
            return;
        }
        // On any other object it opens 개체 속성.
        if self.double_click_object_properties(hwnd) {
            return;
        }
        // 두 번 누르기 on a 덧말 opens 덧말 고치기, as in Hangul.
        if self.double_click_ruby(hwnd, lparam) {
            return;
        }
        self.cancel_text_drag(hwnd);
        if crate::phrases::preference(crate::phrases::CLICK_TYPE)
            && self.with_pointer(hwnd, lparam, |preview, _, y| preview.add_lines_down_to(y).then_some(())).is_some()
        {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            invalidate(hwnd);
            return;
        }
        let selected = self.preview.try_borrow_mut().is_ok_and(|mut preview| preview.select_word_at_caret());
        if selected {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            invalidate(hwnd);
        }
    }
}

thread_local! {
    /// The page's hover tip and the text it shows.
    static DOCUMENT_TIP: std::cell::RefCell<Option<(HWND, String)>> = const { std::cell::RefCell::new(None) };
}

impl WindowState {
    /// 편집 영역에서 마우스로 가리키면 설명 표시: a link's address in a tip while the pointer rests on it.
    pub(super) fn hover_document(&self, hwnd: HWND, lparam: LPARAM) {
        let wanted = crate::phrases::preference(crate::phrases::POINTER_TIPS) && !self.file_prompt.get() && !self.tsf_is_composing();
        let link = wanted.then(|| {
            let size = self.document_client_size(hwnd)?;
            let preview = self.preview.try_borrow().ok()?;
            let mut point = ClientPoint::from_mouse_parameter(lparam.0);
            point.x -= self.document_client_left(hwnd);
            let (x, y) = point.on_page_below((size.width, size.height), dpi(hwnd), self.view.get(), preview.sheet(), self.tab_height.get())?;
            preview.hyperlink_at(x, y).or_else(|| {
                crate::phrases::preference(crate::phrases::OBJECT_TIPS).then(|| preview.object_description_at(x, y)).flatten()
            })
        }).flatten();
        show_document_tip(hwnd, link, lparam);
    }
}

fn show_document_tip(owner: HWND, text: Option<String>, lparam: LPARAM) {
    // The tool record without `lpReserved`, which every common controls version accepts.
    const TIP_INFO_SIZE: u32 = (size_of::<windows::Win32::UI::Controls::TTTOOLINFOW>() - size_of::<*mut core::ffi::c_void>()) as u32;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Controls::{
        TOOLTIPS_CLASS, TTF_ABSOLUTE, TTF_TRACK, TTM_ADDTOOLW, TTM_TRACKACTIVATE, TTM_TRACKPOSITION, TTM_UPDATETIPTEXTW, TTTOOLINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, SendMessageW, WINDOW_STYLE, WS_EX_TOPMOST, WS_POPUP};
    let shown = DOCUMENT_TIP.with_borrow(|tip| tip.as_ref().map(|(_, text)| text.clone()));
    if shown == text && text.is_none() {
        return;
    }
    let tip = DOCUMENT_TIP.with_borrow(|tip| tip.as_ref().map(|(tip, _)| *tip)).or_else(|| {
        // TTS_ALWAYSTIP | TTS_NOPREFIX
        let tip = unsafe {
            CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASS, None, WS_POPUP | WINDOW_STYLE(0x01 | 0x02), 0, 0, 0, 0, Some(owner), None, None, None)
        }.ok()?;
        let mut tool = TTTOOLINFOW { cbSize: TIP_INFO_SIZE, uFlags: TTF_TRACK | TTF_ABSOLUTE, hwnd: owner, uId: 2, ..Default::default() };
        unsafe { SendMessageW(tip, TTM_ADDTOOLW, None, Some(LPARAM(&mut tool as *mut _ as isize))) };
        Some(tip)
    });
    let Some(tip) = tip else { return };
    let mut tool = TTTOOLINFOW { cbSize: TIP_INFO_SIZE, hwnd: owner, uId: 2, ..Default::default() };
    let Some(text) = text else {
        unsafe { SendMessageW(tip, TTM_TRACKACTIVATE, Some(WPARAM(0)), Some(LPARAM(&mut tool as *mut _ as isize))) };
        DOCUMENT_TIP.set(Some((tip, String::new())));
        return;
    };
    if shown.as_deref() != Some(text.as_str()) {
        let mut wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        tool.lpszText = windows::core::PWSTR(wide.as_mut_ptr());
        unsafe { SendMessageW(tip, TTM_UPDATETIPTEXTW, None, Some(LPARAM(&mut tool as *mut _ as isize))) };
    }
    // Hear when the pointer leaves the window, to take the tip down.
    let mut leave = windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT {
        cbSize: size_of::<windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT>() as u32,
        dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::TME_LEAVE, hwndTrack: owner, dwHoverTime: 0,
    };
    let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::TrackMouseEvent(&mut leave) };
    let mut at = POINT { x: (lparam.0 & 0xFFFF) as i16 as i32 + 16, y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32 + 20 };
    let _ = unsafe { ClientToScreen(owner, &mut at) };
    let position = (at.x as u32 & 0xFFFF) | ((at.y as u32 & 0xFFFF) << 16);
    unsafe {
        SendMessageW(tip, TTM_TRACKPOSITION, None, Some(LPARAM(position as isize)));
        SendMessageW(tip, TTM_TRACKACTIVATE, Some(WPARAM(1)), Some(LPARAM(&mut tool as *mut _ as isize)));
    }
    DOCUMENT_TIP.set(Some((tip, text)));
}

/// Takes the page's hover tip down, as when the pointer leaves the window.
pub(super) fn hide_document_tip(owner: HWND) {
    show_document_tip(owner, None, LPARAM(0));
}

thread_local! {
    /// 개체 선택: dragging on the page draws a box that chooses the objects in it.
    static OBJECT_BOX_MODE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Where the current box drag started, in page DIPs.
    static OBJECT_BOX_START: std::cell::Cell<Option<(f64, f64)>> = const { std::cell::Cell::new(None) };
}

/// Whether 개체 선택 is on, and where its box began.
pub(super) fn object_box_mode() -> bool {
    OBJECT_BOX_MODE.get()
}

pub(super) fn object_box_start() -> Option<(f64, f64)> {
    OBJECT_BOX_START.get()
}

impl WindowState {
    /// A mouse position as a point on the shown page, in page DIPs; on the text of a turned text
    /// box being edited, where it was before it was turned.
    pub(super) fn page_point(&self, hwnd: HWND, lparam: LPARAM) -> Option<(f64, f64)> {
        let at = self.seen_page_point(hwnd, lparam)?;
        Some(self.preview.try_borrow().ok()?.unturned_point(at))
    }

    /// A mouse position as a point on the shown page as it is seen, in page DIPs.
    pub(super) fn seen_page_point(&self, hwnd: HWND, lparam: LPARAM) -> Option<(f64, f64)> {
        let size = self.document_client_size(hwnd)?;
        let preview = self.preview.try_borrow().ok()?;
        let mut point = ClientPoint::from_mouse_parameter(lparam.0);
        point.x -= self.document_client_left(hwnd);
        point.on_page_below((size.width, size.height), dpi(hwnd), self.view.get(), preview.sheet(), self.tab_height.get())
    }

    /// 개체 선택: switches the box-drag mode on or off.
    pub(super) fn toggle_object_box_mode(&self, hwnd: HWND) {
        let on = !OBJECT_BOX_MODE.get();
        OBJECT_BOX_MODE.set(on);
        OBJECT_BOX_START.set(None);
        self.set_notice(hwnd, if on {
            "개체 선택: 쪽 위를 끌어 사각형 안의 개체를 고르세요. Esc나 개체 선택을 다시 누르면 끝냅니다."
        } else {
            "개체 선택을 끝냈습니다."
        });
    }

    /// Esc ends 개체 선택; true when it was on.
    pub(super) fn end_object_box_mode(&self, hwnd: HWND) -> bool {
        if !OBJECT_BOX_MODE.get() {
            return false;
        }
        OBJECT_BOX_MODE.set(false);
        OBJECT_BOX_START.set(None);
        self.set_notice(hwnd, "개체 선택을 끝냈습니다.");
        true
    }

    /// Starts a box in 개체 선택; false outside the mode or off the page.
    pub(super) fn begin_object_box(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        if !OBJECT_BOX_MODE.get() || self.file_prompt.get() || self.tsf_is_composing() {
            return false;
        }
        let Some(start) = self.page_point(hwnd, lparam) else { return false };
        OBJECT_BOX_START.set(Some(start));
        let _ = unsafe { SetCapture(hwnd) };
        true
    }

    /// Ends a box: chooses the objects in it as 일부분 선택만으로 개체 전체 선택 says.
    pub(super) fn end_object_box(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some(start) = OBJECT_BOX_START.take() else { return false };
        crate::render::object_overlay::end_drag();
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture() };
        let Some(end) = self.page_point(hwnd, lparam) else { return true };
        let partial = crate::phrases::preference(crate::phrases::PARTIAL_OBJECT_SELECT);
        let chosen = self.preview.try_borrow_mut().map_or(0, |mut preview| preview.select_objects_in_box(start, end, partial));
        if chosen == 0 {
            self.set_notice(hwnd, if partial { "사각형에 걸친 개체가 없습니다." } else { "사각형 안에 다 들어온 개체가 없습니다." });
        }
        invalidate(hwnd);
        true
    }

    /// A click on a link: the link takes 열어 본 링크's look; its web or mail address opens, and
    /// a bookmark here or in another HWP document is gone to (`follow_hyperlink`); false when no
    /// link is under the pointer.
    pub(super) fn follow_link(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some((x, y)) = self.page_point(hwnd, lparam) else { return false };
        self.follow_hyperlink(hwnd, x, y)
    }

    /// 개체 묶기 (G, `group`) or 개체 풀기 (U) on 개체 선택's box; false when nothing is boxed.
    pub(super) fn group_boxed_objects(&self, hwnd: HWND, group: bool) -> bool {
        if !self.preview.try_borrow().is_ok_and(|preview| preview.has_box_selection()) {
            return false;
        }
        if !self.active_document_allows_cell_edit() || self.tsf_is_composing() {
            self.set_notice(hwnd, "현재 문서의 개체를 묶거나 풀 수 없습니다.");
            return true;
        }
        let result = {
            let mut preview = self.preview.borrow_mut();
            if group { preview.group_boxed_objects().map(|_| ()) } else { preview.ungroup_boxed_object().map(|_| ()) }
        };
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) if group => self.set_notice(hwnd, "고른 개체를 묶을 수 없습니다. 같은 쪽에 떠 있는 그리기 개체·그림을 둘 이상 고르세요(표·수식·글자처럼 취급한 개체는 묶지 않습니다)."),
            Err(_) => self.set_notice(hwnd, "풀 수 있는 묶음 개체를 하나만 고르세요."),
        }
        invalidate(hwnd);
        true
    }

    /// Shift+클릭 on a drawing object or picture while objects are chosen: it joins them (or
    /// leaves them); false when the click is not that.
    pub(super) fn toggle_boxed_object(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return false;
        }
        let Some((x, y)) = self.page_point(hwnd, lparam) else { return false };
        let toggled = self.preview.try_borrow_mut().is_ok_and(|mut preview| preview.toggle_boxed_object_at(x, y));
        if toggled {
            invalidate(hwnd);
        }
        toggled
    }

    /// Delete on 개체 선택's box: the chosen objects go together; false when nothing is boxed.
    pub(super) fn delete_boxed_objects(&self, hwnd: HWND) -> bool {
        if !self.preview.try_borrow().is_ok_and(|preview| preview.has_box_selection()) {
            return false;
        }
        if !self.active_document_allows_cell_edit() || self.tsf_is_composing() {
            self.set_notice(hwnd, "현재 문서의 개체를 지울 수 없습니다.");
            return true;
        }
        let result = self.preview.borrow_mut().delete_box_objects();
        match result {
            Ok(_) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "고른 개체를 지울 수 없습니다. 하이퍼링크 같은 필드가 함께 있는 문단의 개체는 하나씩 지우세요."),
        }
        invalidate(hwnd);
        true
    }
}
