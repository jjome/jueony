use super::*;

impl WindowState {
    pub(super) fn plain_body_line_key(&self, hwnd: HWND, key: u16, control: bool, shift: bool) -> Option<bool> {
        let end = body_selection_edge_key(key, true)?;
        if control || shift || self.file_prompt.get() || self.tsf_is_composing()
            || self.paint_error.get().is_some() || unsafe { GetFocus() } != hwnd
            || !self.preview.try_borrow().is_ok_and(|preview| preview.allows_body_line_caret_move())
        {
            return None;
        }
        Some(end)
    }

    pub(super) fn route_canvas_page_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::VK_MENU,
            WindowsAndMessaging::WM_SYSKEYDOWN,
        };

        if message.message != WM_SYSKEYDOWN || message.hwnd != hwnd || unsafe { GetFocus() } != hwnd
            || !(pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0)
            || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0)
        {
            return false;
        }
        let direction = match message.wParam.0 as u16 {
            key if key == VK_PRIOR.0 => PageDirection::Previous,
            key if key == VK_NEXT.0 => PageDirection::Next,
            _ => return false,
        };
        if self.paint_error.get().is_none() && self.rectangle_caret.get().is_none() {
            // 한 쪽 앞·뒤로: the caret goes to that page's start; where it cannot, the pages turn.
            let mut moved = None;
            if !self.tsf_is_composing() {
                self.run_edit_key(hwnd, |preview| moved = preview.move_body_page(direction == PageDirection::Next));
            }
            match moved {
                Some(rect) => self.reveal_search_match(hwnd, rect.page_index, [rect; 2]),
                None => self.navigate_document_page(hwnd, direction),
            }
        }
        true
    }

    pub(super) fn route_body_viewport_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU;

        if message.message != WM_KEYDOWN || message.hwnd != hwnd || unsafe { GetFocus() } != hwnd
            || !pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0) || pressed(VK_MENU.0)
            || message.lParam.0 & (1 << 29) != 0
        {
            return false;
        }
        let end = match message.wParam.0 as u16 {
            key if key == VK_HOME.0 => false,
            key if key == VK_END.0 => true,
            _ => return false,
        };
        if self.file_prompt.get() || self.tsf_is_composing() || self.rectangle_caret.get().is_some()
            || self.paint_error.get().is_some() || !self.document_read_input_ready()
        {
            return true;
        }
        let Some((width, height)) = self.document_viewport(hwnd) else { return true; };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return true; };
        let page = self.view.get().page(width, height, preview.sheet());
        let scale = f64::from(page.zoom);
        if scale > 0.0 && preview.move_body_viewport_edge([
            -f64::from(page.left) / scale, -f64::from(page.top) / scale,
            f64::from(width) / scale, f64::from(height - crate::hangul_chrome::bottom_height()) / scale,
        ], end).is_some() {
            self.sync_active_tsf(&mut preview);
            invalidate(hwnd);
        }
        true
    }

    pub(super) fn route_body_navigation_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::VK_MENU,
            WindowsAndMessaging::WM_SYSKEYDOWN,
        };

        if message.hwnd != hwnd || unsafe { GetFocus() } != hwnd {
            return false;
        }
        let alt = pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0;
        let control = pressed(VK_CONTROL.0);
        let key = message.wParam.0 as u16;
        // Ctrl+←/→ (Shift: to extend) in a table cell go a word, over its paragraph breaks (12-16).
        if message.message == WM_KEYDOWN && !alt && control && [VK_LEFT.0, VK_RIGHT.0].contains(&key)
            && self.cell_has_focus() && !self.cell_view_active()
        {
            if !self.file_prompt.get() && self.paint_error.get().is_none() && !self.tsf_is_composing() {
                let (forward, extend) = (key == VK_RIGHT.0, pressed(VK_SHIFT.0));
                self.run_edit_key(hwnd, |preview| { preview.move_cell_word(forward, extend); });
            }
            return true;
        }
        let extend_word = (!alt && control && pressed(VK_SHIFT.0) && [VK_LEFT.0, VK_RIGHT.0, VK_UP.0, VK_DOWN.0].contains(&key))
            || (alt && !control && pressed(VK_SHIFT.0) && [VK_HOME.0, VK_END.0].contains(&key));
        type Move = fn(&mut Preview, bool) -> Option<BodyCaretRect>;
        let (move_caret, forward): (Move, bool) = match (message.message, alt, control, pressed(VK_SHIFT.0), key) {
            (WM_SYSKEYDOWN, true, false, false, key) if key == VK_HOME.0 => (Preview::move_body_paragraph_edge, false),
            (WM_SYSKEYDOWN, true, false, false, key) if key == VK_END.0 => (Preview::move_body_paragraph_edge, true),
            (WM_SYSKEYDOWN, true, false, true, key) if key == VK_HOME.0 => (Preview::extend_body_paragraph_edge, false),
            (WM_SYSKEYDOWN, true, false, true, key) if key == VK_END.0 => (Preview::extend_body_paragraph_edge, true),
            (WM_KEYDOWN, false, true, false, key) if key == VK_UP.0 => (Preview::move_body_adjacent_paragraph, false),
            (WM_KEYDOWN, false, true, false, key) if key == VK_DOWN.0 => (Preview::move_body_adjacent_paragraph, true),
            (WM_SYSKEYDOWN, true, false, true, key) if key == VK_LEFT.0 => (Preview::move_body_word_across, false),
            (WM_SYSKEYDOWN, true, false, true, key) if key == VK_RIGHT.0 => (Preview::move_body_word_across, true),
            (WM_KEYDOWN, false, true, false, key) if key == VK_LEFT.0 => (Preview::move_body_word, false),
            (WM_KEYDOWN, false, true, false, key) if key == VK_RIGHT.0 => (Preview::move_body_word, true),
            (WM_KEYDOWN, false, true, true, key) if key == VK_UP.0 => (Preview::extend_body_adjacent_paragraph, false),
            (WM_KEYDOWN, false, true, true, key) if key == VK_DOWN.0 => (Preview::extend_body_adjacent_paragraph, true),
            (WM_KEYDOWN, false, true, true, key) if key == VK_LEFT.0 => (Preview::extend_body_word, false),
            (WM_KEYDOWN, false, true, true, key) if key == VK_RIGHT.0 => (Preview::extend_body_word, true),
            _ => return false,
        };
        if self.rectangle_caret.get().is_some()
            || !self.preview.try_borrow().is_ok_and(|preview| {
                if extend_word { preview.allows_body_word_extension() } else { preview.allows_body_line_caret_move() }
            })
        {
            return false;
        }
        if message.lParam.0 & PREVIOUS_KEY_STATE != 0 || self.file_prompt.get() || self.paint_error.get().is_some()
            || self.tsf_is_composing() || !self.document_read_input_ready()
        {
            return true;
        }
        let destination = {
            let Ok(mut preview) = self.preview.try_borrow_mut() else { return false };
            let Some(destination) = move_caret(&mut preview, forward) else { return control };
            self.sync_active_tsf(&mut preview);
            destination
        };
        self.change_view(hwnd, |view, width, height, sheet| {
            let page = view.page(width, height, sheet);
            let x = destination.x as f32;
            let y = (destination.y + destination.height / 2.0) as f32;
            if !(0.0..width).contains(&(page.left + x * page.zoom))
                || !(0.0..height - crate::hangul_chrome::bottom_height()).contains(&(page.top + y * page.zoom))
            {
                view.reveal_page_point(x, y, width, height, sheet);
            }
        });
        true
    }
}
