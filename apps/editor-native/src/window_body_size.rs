use super::{HWND, LPARAM, PREVIOUS_KEY_STATE, WPARAM, WindowState, WM_KEYDOWN, pressed};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_A, VK_CONTROL, VK_E, VK_F, VK_G, VK_MENU, VK_OEM_4, VK_OEM_6, VK_P, VK_R, VK_RMENU, VK_S, VK_SHIFT},
    WindowsAndMessaging::WM_SYSKEYDOWN,
};

pub(super) fn body_size_shortcut(message: u32, input: WPARAM) -> Option<i32> {
    if !matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return None;
    }
    let control = pressed(VK_CONTROL.0);
    let alt = pressed(VK_MENU.0);
    let shift = pressed(VK_SHIFT.0);
    match (message, control, alt, shift, input.0 as u16) {
        (WM_KEYDOWN, true, false, false, key) if key == VK_OEM_6.0 => Some(100),
        (WM_KEYDOWN, true, false, false, key) if key == VK_OEM_4.0 => Some(-100),
        (WM_SYSKEYDOWN, false, true, true, key) if key == VK_E.0 => Some(100),
        (WM_SYSKEYDOWN, false, true, true, key) if key == VK_R.0 => Some(-100),
        _ => None,
    }
}

pub(super) fn body_script_shortcut(message: u32, input: WPARAM) -> bool {
    matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN)
        && input.0 == usize::from(VK_A.0)
        && pressed(VK_CONTROL.0) && pressed(VK_MENU.0)
        && !pressed(VK_SHIFT.0) && !pressed(VK_RMENU.0)
}

pub(super) fn direct_body_format_shortcut(message: u32, input: WPARAM) -> Option<fn(&mut super::Preview)> {
    if message != WM_SYSKEYDOWN || pressed(VK_CONTROL.0) || !pressed(VK_MENU.0)
        || !pressed(VK_SHIFT.0) || pressed(VK_RMENU.0)
    {
        return None;
    }
    use jueony_editor_native::BodyScript;
    match input.0 as u16 {
        key if key == VK_P.0 => Some(|preview| preview.change_selected_body_script(Some(BodyScript::Superscript))),
        key if key == VK_S.0 => Some(|preview| preview.change_selected_body_script(Some(BodyScript::Subscript))),
        key if key == VK_F.0 => Some(|preview| preview.move_selected_body_font(true)),
        key if key == VK_G.0 => Some(|preview| preview.move_selected_body_font(false)),
        _ => None,
    }
}

impl WindowState {
    pub(super) fn handle_direct_body_format(&self, hwnd: HWND, message: u32, input: WPARAM, state: LPARAM) -> bool {
        let Some(edit) = direct_body_format_shortcut(message, input) else { return false };
        if state.0 & PREVIOUS_KEY_STATE == 0 {
            self.run_body_format_shortcut(hwnd, edit);
        }
        true
    }

    pub(super) fn handle_body_script(&self, hwnd: HWND, message: u32, input: WPARAM, state: LPARAM) -> bool {
        if !body_script_shortcut(message, input) {
            return false;
        }
        if state.0 & PREVIOUS_KEY_STATE == 0 {
            self.run_body_format_shortcut(hwnd, super::Preview::cycle_selected_body_script);
        }
        true
    }

    pub(super) fn handle_body_size(&self, hwnd: HWND, message: u32, input: WPARAM) -> bool {
        let Some(delta) = body_size_shortcut(message, input) else { return false };
        self.run_body_format_shortcut(hwnd, |preview| preview.adjust_selected_body_size(delta));
        true
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_body_size_test.rs"]
mod tests;
