use super::*;
use crate::keyboard_macro::{self, MacroKey, MacroSlot, PLAYBACK_MARK};
use windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN;
use crate::key_macro_dialog::{self, MacroChoice};

impl WindowState {
    /// Hangul's macro keys, and the keys a macro being defined records. Runs before every other
    /// route, so a recorded key still goes on to do what it does.
    pub(super) fn route_macro_key(&self, hwnd: HWND, message: &MSG) -> bool {
        if !matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) || message.hwnd != hwnd {
            return false;
        }
        // A key a macro is playing back is neither recorded again nor taken as a macro key.
        if unsafe { windows::Win32::UI::WindowsAndMessaging::GetMessageExtraInfo() }.0 as usize == PLAYBACK_MARK {
            return false;
        }
        let vk = message.wParam.0 as u16;
        let ctrl = pressed(VK_CONTROL.0);
        let alt = pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0);
        let shift = pressed(VK_SHIFT.0);
        let first = message.lParam.0 & (1 << 30) == 0;
        if alt && !ctrl {
            let command = match vk {
                0x58 if shift => Some(MenuCommand::StopKeyMacro),
                0x48 if shift => Some(MenuCommand::DefineKeyMacro),
                0x4C if shift => Some(MenuCommand::RunKeyMacro),
                _ => None,
            };
            if let Some(command) = command {
                if first {
                    self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
                }
                return true;
            }
            if let Some(slot) = keyboard_macro::slot_for_key(vk, shift) {
                if first {
                    self.play_key_macro(hwnd, slot, 1);
                }
                return true;
            }
        }
        if !keyboard_macro::is_modifier(vk) {
            if let Ok(mut recording) = self.key_macro.try_borrow_mut() {
                if let Some((_, slot)) = recording.as_mut() {
                    let key = MacroKey {
                        vk,
                        scan: ((message.lParam.0 >> 16) & 0xFF) as u16,
                        extended: message.lParam.0 & (1 << 24) != 0,
                        ctrl, alt, shift,
                    };
                    if !keyboard_macro::record(&mut slot.keys, key) {
                        drop(recording);
                        self.set_notice(hwnd, "매크로에 담을 수 있는 키 수를 넘었습니다. Alt+Shift+X로 정의를 끝내세요.");
                    }
                }
            }
        }
        false
    }

    /// 스크립트 매크로 정의 (Alt+Shift+H): pick a slot, then the keys pressed are recorded until
    /// Alt+Shift+X.
    pub(super) fn define_key_macro(&self, hwnd: HWND) {
        if self.key_macro.borrow().is_some() {
            return self.set_notice(hwnd, "매크로를 정의하는 중입니다. 끝내려면 Alt+Shift+X를 누르세요.");
        }
        if self.file_prompt.get() {
            return;
        }
        self.file_prompt.set(true);
        let chosen = key_macro_dialog::define(hwnd, keyboard_macro::load());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        let Some(MacroChoice::Define { slot, name, description }) = chosen else { return };
        *self.key_macro.borrow_mut() = Some((slot, MacroSlot { name, description, keys: Vec::new() }));
        self.set_notice(hwnd, &format!("매크로 정의를 시작했습니다({}). 끝낼 때는 Alt+Shift+X를 누르세요.", keyboard_macro::slot_shortcut(slot)));
    }

    /// 스크립트 매크로 중지 (Alt+Shift+X): ends a definition and keeps it in its slot.
    pub(super) fn stop_key_macro(&self, hwnd: HWND) {
        let Some((index, slot)) = self.key_macro.borrow_mut().take() else {
            return self.set_notice(hwnd, "정의 중인 매크로가 없습니다.");
        };
        let mut slots = keyboard_macro::load();
        let shortcut = keyboard_macro::slot_shortcut(index);
        let (name, count) = (slot.name.clone(), slot.keys.len());
        slots[index] = slot;
        match keyboard_macro::save(&slots) {
            Ok(()) => self.set_notice(hwnd, &format!("매크로 ‘{name}’({shortcut})에 키 {count}개를 기록했습니다.")),
            Err(_) => self.set_notice(hwnd, "매크로를 저장하지 못했습니다."),
        }
    }

    /// 매크로 실행 (Alt+Shift+L): pick a slot and how many times, or empty a slot.
    pub(super) fn run_key_macro(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        self.file_prompt.set(true);
        let chosen = key_macro_dialog::run(hwnd, keyboard_macro::load());
        self.file_prompt.set(false);
        let _ = unsafe { SetFocus(Some(hwnd)) };
        match chosen {
            Some(MacroChoice::Run { slot, times }) => self.play_key_macro(hwnd, slot, times),
            Some(MacroChoice::Delete { slot }) => {
                let mut slots = keyboard_macro::load();
                slots[slot] = MacroSlot::default();
                if keyboard_macro::save(&slots).is_err() {
                    self.set_notice(hwnd, "매크로를 지우지 못했습니다.");
                }
            }
            _ => {}
        }
    }

    /// Plays slot `slot` back `times` times through Windows' input queue.
    pub(super) fn play_key_macro(&self, hwnd: HWND, slot: usize, times: u32) {
        if self.key_macro.borrow().is_some() {
            return self.set_notice(hwnd, "매크로를 정의하는 동안에는 다른 매크로를 실행할 수 없습니다.");
        }
        let slots = keyboard_macro::load();
        let Some(chosen) = slots.get(slot).filter(|chosen| !chosen.is_empty()) else {
            return self.set_notice(hwnd, &format!("{}에 정의된 매크로가 없습니다.", keyboard_macro::slot_shortcut(slot)));
        };
        let held = [pressed(VK_CONTROL.0), pressed(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0), pressed(VK_SHIFT.0)];
        let events = keyboard_macro::playback(&chosen.keys, times, held);
        if keyboard_macro::send(&events) != events.len() {
            self.set_notice(hwnd, "매크로를 끝까지 실행하지 못했습니다.");
        }
    }
}
