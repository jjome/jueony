//! 한/영 자판 전환 (left Shift+SpaceBar), as in Hangul 2024. Hangul switches its own 1 and 2
//! 글자판; Jueony flips the Windows Korean input method between Korean and English for its own
//! input. Right Shift+SpaceBar (Hangul's 3, 4 글자판) types a space as before: Windows
//! offers no per-application way to switch the Korean method's layouts.

use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_SPACE};

/// Korean (0x0412) is the language of the active keyboard layout.
const LANG_KOREAN: u16 = 0x0412;

/// What a key press means here: true for 한/영 자판 전환.
pub(super) fn is_korean_english_switch(vk: u16, left_shift: bool, right_shift: bool, ctrl: bool, alt: bool, language: u16) -> bool {
    vk == VK_SPACE.0 && left_shift && !right_shift && !ctrl && !alt && language == LANG_KOREAN
}

impl WindowState {
    /// Takes left Shift+SpaceBar on the document window while a Korean input method is active,
    /// and flips its Korean/English mode. Everything else goes on as before.
    pub(super) fn route_shift_space(&self, hwnd: HWND, message: &MSG) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, GetKeyboardLayout, VK_CONTROL, VK_LSHIFT, VK_MENU, VK_RSHIFT};
        if message.hwnd != hwnd || message.message != WM_KEYDOWN || message.wParam.0 as u16 != VK_SPACE.0 {
            return false;
        }
        let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key.0)) } < 0;
        let language = (unsafe { GetKeyboardLayout(0) }.0 as usize & 0xFFFF) as u16;
        if !is_korean_english_switch(VK_SPACE.0, down(VK_LSHIFT), down(VK_RSHIFT), down(VK_CONTROL), down(VK_MENU), language) {
            return false;
        }
        if self.tsf_is_composing() {
            return false;
        }
        // The Korean input method switches on its own 한/영 key; pressing it for the user is what
        // Hangul's 1, 2 글자판 switch amounts to, and it changes no setting.
        send_hangul_key()
    }
}

/// Presses and releases the 한/영 key (VK_HANGUL) for the window in front, which is Jueony.
fn send_hangul_key() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_HANGUL,
    };
    let key = |up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_HANGUL, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } },
    };
    let inputs = [key(false), key(true)];
    (unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) }) == 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_left_shift_space_on_a_korean_layout_switches() {
        let space = VK_SPACE.0;
        assert!(is_korean_english_switch(space, true, false, false, false, 0x0412));
        assert!(!is_korean_english_switch(space, false, true, false, false, 0x0412), "right Shift+Space types a space");
        assert!(!is_korean_english_switch(space, true, false, false, false, 0x0409), "an English layout keeps Shift+Space");
        assert!(!is_korean_english_switch(space, true, false, true, false, 0x0412), "Ctrl+Shift+Space is another key");
        assert!(!is_korean_english_switch(space, true, false, false, true, 0x0412));
        assert!(!is_korean_english_switch(0x41, true, false, false, false, 0x0412));
    }
}
