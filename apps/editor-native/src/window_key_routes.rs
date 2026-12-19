use super::*;

impl WindowState {
    pub(super) fn route_text_box_enter(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_RETURN};

        if message.message != WM_KEYDOWN || message.wParam.0 != usize::from(VK_RETURN.0)
            || message.hwnd != hwnd || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0)
            || pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0
            || self.file_prompt.get() || !self.canvas_context_ready(hwnd)
            || !self.document_read_input_ready() || self.paint_error.get().is_some()
            || !self.preview.try_borrow().is_ok_and(|preview| {
                preview.selected_text_box_for_edit().is_ok() || preview.chosen_text_box_place().is_some()
            })
        {
            return false;
        }
        if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
            self.menu_command(hwnd, WPARAM(MenuCommand::EditTextBox as usize), LPARAM(0));
        }
        true
    }

    pub(super) fn route_object_properties_key(&self, hwnd: HWND, message: &MSG) -> bool {
        if self.rectangle_caret.get().is_some()
            || message.hwnd != hwnd || message.message != WM_KEYDOWN || message.wParam.0 != usize::from(VK_P.0)
            || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0)
            || message.lParam.0 & (1 << 29) != 0 || self.file_prompt.get() || self.tsf_is_composing()
            || unsafe { GetFocus() } != hwnd
        {
            return false;
        }
        let Some(command) = self.object_properties_command(hwnd) else { return false };
        if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
            self.run_file_command(hwnd, command);
        }
        true
    }

    /// 개체 속성 for the selected 그림, 수식, 글상자 or 사각형; `None` when no single object is selected.
    pub(super) fn object_properties_command(&self, hwnd: HWND) -> Option<FileCommand> {
        self.preview.try_borrow().ok().and_then(|preview| {
            if preview.has_body_span() {
                return None;
            }
            if preview.selected_ole_object().is_some() {
                return Some(FileCommand::OleObjectProperties);
            }
            if preview.has_chosen_object() {
                return Some(FileCommand::ObjectProperties);
            }
            match (
                preview.picture_selection_bounds().is_some(),
                preview.selected_equation().is_some(),
                preview.selected_text_box_for_edit().is_ok(),
            ) {
                (true, false, false) => Some(FileCommand::ResizePicture),
                (false, true, false) => Some(FileCommand::InspectEquation),
                (false, false, true) => Some(FileCommand::EditTextBox),
                (false, false, false) => self.visible_selected_rectangle(hwnd, &preview)
                    .map(|_| FileCommand::InspectRectangle),
                _ => None,
            }
        })
    }

    pub(super) fn route_cell_block_edit_key(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_MENU, VK_RETURN};

        if message.hwnd != hwnd || message.wParam.0 != usize::from(VK_RETURN.0) {
            return false;
        }
        if message.message == windows::Win32::UI::WindowsAndMessaging::WM_KEYUP {
            return self.cell_block_enter_held.replace(false);
        }
        if message.message != WM_KEYDOWN {
            return false;
        }
        if message.lParam.0 & PREVIOUS_KEY_STATE != 0 {
            return self.cell_block_enter_held.get() && unsafe { GetFocus() } == hwnd;
        }
        self.cell_block_enter_held.set(false);
        if unsafe { GetFocus() } != hwnd || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0) || pressed(VK_MENU.0)
            || message.lParam.0 & (1 << 29) != 0
            || !self.preview.try_borrow().is_ok_and(|preview| preview.direct_cell_block_for_size_shortcut())
        {
            return false;
        }
        self.cell_block_enter_held.set(true);
        if self.paint_error.get().is_none() {
            self.menu_command(hwnd, WPARAM(MenuCommand::EditCellBlockFocus as usize), LPARAM(0));
        }
        true
    }

    pub(super) fn route_table_equal_size_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU;

        if message.message != WM_KEYDOWN || message.hwnd != hwnd
            || pressed(VK_CONTROL.0) || pressed(VK_SHIFT.0) || pressed(VK_MENU.0)
            || message.lParam.0 & (1 << 29) != 0 || self.file_prompt.get()
            || !self.canvas_context_ready(hwnd) || !self.document_read_input_ready()
            || self.paint_error.get().is_some()
        {
            return false;
        }
        let command = match message.wParam.0 as u16 {
            key if key == VK_H.0 => MenuCommand::EqualTableRows,
            key if key == VK_W.0 => MenuCommand::EqualTableColumns,
            _ => return false,
        };
        if !self.preview.try_borrow().is_ok_and(|preview| preview.direct_cell_block_for_size_shortcut()) {
            return false;
        }
        if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
        }
        true
    }

    pub(super) fn route_clipboard_alias_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_INSERT, VK_MENU};

        if message.message != WM_KEYDOWN || message.hwnd != hwnd || unsafe { GetFocus() } != hwnd || pressed(VK_MENU.0)
            || message.lParam.0 & (1 << 29) != 0
        {
            return false;
        }
        let key = message.wParam.0 as u16;
        let menu = match (pressed(VK_CONTROL.0), pressed(VK_SHIFT.0)) {
            (true, false) if key == VK_INSERT.0 => MenuCommand::Copy,
            (false, true) if key == VK_INSERT.0 => MenuCommand::Paste,
            (false, true) if key == VK_DELETE.0 => MenuCommand::Cut,
            _ => return false,
        };
        if message.lParam.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing()
            && self.document_read_input_ready() && self.rectangle_caret.get().is_none()
            && self.paint_error.get().is_none() && !self.file_prompt.get()
        {
            self.menu_command(hwnd, WPARAM(menu as usize), LPARAM(0));
        }
        true
    }
}
