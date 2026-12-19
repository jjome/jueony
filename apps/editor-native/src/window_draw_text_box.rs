//! 글상자 (Ctrl+N,B) as in Hangul 2024: the pointer turns into a cross, a drag on the page draws
//! a 가로 글상자 of that size, and Esc gives up.

use super::*;
use crate::preview::drawn_text_box;

thread_local! {
    /// Ctrl+N,B is waiting for a box to be drawn.
    static DRAW_MODE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Where the current drag started, in page DIPs.
    static DRAW_START: std::cell::Cell<Option<(f64, f64)>> = const { std::cell::Cell::new(None) };
}

/// Whether Ctrl+N,B is waiting for a box.
pub(super) fn text_box_draw_mode() -> bool {
    DRAW_MODE.get()
}

impl WindowState {
    /// Ctrl+N,B: waits for a box to be drawn on the page.
    pub(super) fn begin_text_box_draw_mode(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if self.preview.try_borrow().map_or(true, |preview| preview.body_insertion().is_err()) {
            return self.set_notice(hwnd, "이 위치에는 도형을 넣을 수 없습니다.");
        }
        window_pictures::forget_pending_object();
        DRAW_MODE.set(true);
        DRAW_START.set(None);
        drawn_text_box::set_drawing_outline(None);
        self.set_notice(hwnd, "쪽 위를 끌어 글상자를 그리세요. Esc를 누르면 그만둡니다.");
        refresh_pointer();
    }

    /// Esc, or anything that takes the window away, gives up the box; true when one was awaited.
    pub(super) fn cancel_text_box_draw(&self, hwnd: HWND) -> bool {
        if !DRAW_MODE.replace(false) {
            return false;
        }
        if DRAW_START.take().is_some() {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture() };
        }
        drawn_text_box::set_drawing_outline(None);
        window_pictures::forget_pending_object();
        self.set_notice(hwnd, "글상자 그리기를 그만두었습니다.");
        refresh_pointer();
        invalidate(hwnd);
        true
    }

    /// The button goes down on the page: the box starts there.
    pub(super) fn begin_drawn_text_box(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        if !DRAW_MODE.get() {
            return false;
        }
        // A click off the page gives the box up and goes on as an ordinary click.
        let Some(start) = self.page_point(hwnd, lparam) else {
            self.cancel_text_box_draw(hwnd);
            return false;
        };
        DRAW_START.set(Some(start));
        drawn_text_box::set_drawing_outline(Some(drawn_text_box::drag_rect(start, start)));
        let _ = unsafe { SetCapture(hwnd) };
        true
    }

    /// The mouse moves with the button down: the box follows it.
    pub(super) fn extend_drawn_text_box(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some(start) = DRAW_START.get() else { return false };
        if let Some(end) = self.page_point(hwnd, lparam) {
            drawn_text_box::set_drawing_outline(Some(drawn_text_box::drag_rect(start, end)));
            invalidate(hwnd);
        }
        true
    }

    /// The button comes up: the box goes in at the size drawn and is selected.
    pub(super) fn end_drawn_text_box(&self, hwnd: HWND, lparam: LPARAM) -> bool {
        let Some(start) = DRAW_START.take() else { return DRAW_MODE.get() };
        DRAW_MODE.set(false);
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture() };
        let end = drawn_text_box::drawing_outline().map(|rect| {
            // The last outline is the place the pointer last was on the page.
            let x = if rect.x < start.0 { rect.x } else { rect.x + rect.width };
            let y = if rect.y < start.1 { rect.y } else { rect.y + rect.height };
            (x, y)
        });
        let end = self.page_point(hwnd, lparam).or(end).unwrap_or(start);
        drawn_text_box::set_drawing_outline(None);
        refresh_pointer();
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            invalidate(hwnd);
            return true;
        }
        if self.finish_object_drag(hwnd, start, end) {
            invalidate(hwnd);
            return true;
        }
        let result = self.preview.borrow_mut().insert_drawn_text_box(start, end);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                // Hangul types into the new box at once.
                if self.open_chosen_text_box(hwnd) {
                    invalidate(hwnd);
                    return true;
                }
                if let Some(target) = self.rectangle_caret_target(hwnd) {
                    self.enter_rectangle_caret(hwnd, target, 0);
                }
            }
            Err(_) => self.set_notice(hwnd, "이 위치에는 도형을 넣을 수 없습니다."),
        }
        invalidate(hwnd);
        true
    }

    /// The cross pointer while a box is awaited; true when it was set.
    pub(super) fn text_box_draw_cursor(&self, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        const HTCLIENT: u16 = 1;
        if !DRAW_MODE.get() || wparam.0 != hwnd.0 as usize || lparam.0 as u16 != HTCLIENT {
            return false;
        }
        set_cross_pointer(true)
    }
}

fn set_cross_pointer(cross: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDC_CROSS, SetCursor};
    let cursor = unsafe { LoadCursorW(None, if cross { IDC_CROSS } else { IDC_ARROW }) };
    let Ok(cursor) = cursor else { return false };
    unsafe { SetCursor(Some(cursor)) };
    true
}

/// Shows the pointer for the current mode at once, without waiting for the mouse to move.
fn refresh_pointer() {
    set_cross_pointer(DRAW_MODE.get());
}
