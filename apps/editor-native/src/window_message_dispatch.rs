use super::*;

impl Window {
    pub(super) fn dispatch_message(&self, message: &MSG) {
        self.state.watch_input(self.hwnd, message);
        if self.state.route_ribbon_keys(self.hwnd, message) {
            return;
        }
        if self.state.route_customized_key(self.hwnd, message) || self.state.route_own_keyboard(self.hwnd, message) {
            return;
        }
        // In vertical text the arrow keys keep their places on the page.
        let turned = self.state.turned_arrow(self.hwnd, message);
        let message = turned.as_ref().unwrap_or(message);
        if self.state.route_shift_space(self.hwnd, message) {
            return;
        }
        if self.state.route_macro_key(self.hwnd, message) {
            return;
        }
        if self.state.route_hangul_shortcut(self.hwnd, message) {
            return;
        }
        if self.state.route_find_shortcut(self.hwnd, message) {
            self.state.cancel_page_number_prefix(self.hwnd);
            self.state.cancel_calendar_prefix();
            return;
        }
        if self.state.route_page_number_prefix(self.hwnd, message) {
            self.state.cancel_calendar_prefix();
            return;
        }
        if self.state.route_calendar_prefix(self.hwnd, message) {
            return;
        }
        if message.hwnd == self.hwnd && self.state.group_highlight_blocks_input(message.message) {
            unsafe { DispatchMessageW(message) };
            return;
        }
        if self.state.route_find_dialog(message) {
            return;
        }
        if self.state.route_table_block_key(self.hwnd, message)
            || self.state.route_canvas_file_shortcut(self.hwnd, message)
            || self.state.route_canvas_page_shortcut(self.hwnd, message)
            || self.state.route_body_viewport_shortcut(self.hwnd, message)
            || self.state.route_body_navigation_shortcut(self.hwnd, message)
        {
            return;
        }
        if message.hwnd == self.hwnd
            && ((message.message == WM_KEYDOWN && page_break_shortcut(message.wParam.0 as u16))
                || window_special_input::special_character(message.message, message.wParam).is_some()
                || window_body_style::default_style_shortcut(message.message, message.wParam).is_some()
                || window_paragraph_measure::measure_shortcut(message.message, message.wParam).is_some()
                || window_body_size::body_size_shortcut(message.message, message.wParam).is_some()
                || window_body_size::body_script_shortcut(message.message, message.wParam)
                || window_body_size::direct_body_format_shortcut(message.message, message.wParam).is_some()
                || window_paste_choice::paste_choice_shortcut(message.message, message.wParam))
        {
            unsafe { DispatchMessageW(message) };
            return;
        }
        if self.state.route_text_box_enter(self.hwnd, message)
            || self.state.route_cell_block_edit_key(self.hwnd, message)
            || self.state.route_table_equal_size_shortcut(self.hwnd, message)
            || self.state.route_cell_look_key(self.hwnd, message)
            || self.state.route_clipboard_alias_shortcut(self.hwnd, message)
            || self.state.route_tsf_key(message) || self.state.route_object_properties_key(self.hwnd, message)
        {
            return;
        }
        unsafe {
            if message.message != WM_KEYDOWN || word_delete_direction(message.wParam.0 as u16, pressed(VK_CONTROL.0), pressed(VK_SHIFT.0)).is_none() {
                let _ = TranslateMessage(message);
            }
            DispatchMessageW(message);
        }
    }
}
