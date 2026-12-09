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
        if let Ok(mut preview) = self.preview.try_borrow_mut() {
            preview.clear_wrapped_line_end();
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
        if !second_click(at, time) || self.tsf_is_composing() {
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
