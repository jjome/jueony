use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::{HWND, MenuCommand, POINT, WindowState};

impl WindowState {
    pub(super) fn choose_body_font(&self, hwnd: HWND, command: MenuCommand) {
        let Some(language) = command.font_language() else { return };
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_body_font_menu(language);
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "글꼴을 바꿀 한 문단의 본문 범위를 확인하세요.");
        };
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return self.set_notice(hwnd, "글꼴 메뉴 위치를 확인할 수 없습니다.");
        }
        self.file_prompt.set(true);
        let choice = captured.choose(hwnd, point.x, point.y);
        self.file_prompt.set(false);
        match choice {
            Ok(Some(id)) => self.run_edit_key(hwnd, |preview| {
                if preview.apply_body_font_menu(captured, id).is_err() {
                    preview.show_notice("현재 선택 범위에 글꼴을 적용할 수 없습니다.");
                }
            }),
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "글꼴 메뉴를 열 수 없습니다."),
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) mod tests {
    use std::cell::Cell;

    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP},
            WindowsAndMessaging::{
                EndMenu, GetMenu, GetMenuItemCount, GetMenuItemID, GetSubMenu, KillTimer, PostMessageW,
                SW_SHOWNOACTIVATE, SendMessageW, SetTimer, ShowWindow, WM_CHAR, WM_COMMAND, WM_KEYDOWN,
            },
        },
    };

    use super::*;
    use crate::window::{Window, on_test_desktop, window_tabs_test::shortcut};

    const TIMER: usize = 871;
    #[derive(Clone, Copy)]
    enum PopupInput {
        Mnemonic(u8),
        Last,
    }

    thread_local! {
        static ACTION: Cell<u8> = const { Cell::new(0) };
        static INPUT: Cell<Option<PopupInput>> = const { Cell::new(None) };
        static BEFORE_KEY: Cell<Option<fn(HWND)>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn drive_popup(hwnd: HWND, _: u32, timer: usize, _: u32) {
        match ACTION.with(|action| action.replace(action.get() + 1)) {
            1 => {
                if let Some(callback) = BEFORE_KEY.with(Cell::take) {
                    callback(hwnd);
                }
                match INPUT.with(Cell::get) {
                    Some(PopupInput::Mnemonic(key)) => unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_CHAR, WPARAM(usize::from(key)), LPARAM(1));
                    },
                    Some(PopupInput::Last) => unsafe {
                        for key in [VK_UP, VK_RETURN] {
                            let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(usize::from(key.0)), LPARAM(1));
                        }
                    },
                    None => {}
                }
            }
            _ => unsafe {
                let _ = KillTimer(Some(hwnd), timer);
                let _ = EndMenu();
            },
        }
    }

    pub(in crate::window) fn send_command(hwnd: HWND, command: MenuCommand) {
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
    }

    pub(in crate::window) fn operate_popup(hwnd: HWND, command: MenuCommand, key: Option<u8>) {
        operate_popup_with(hwnd, command, key, None);
    }

    pub(in crate::window) fn operate_popup_with(
        hwnd: HWND, command: MenuCommand, key: Option<u8>, before_key: Option<fn(HWND)>,
    ) {
        drive_popup_with(hwnd, command, key.map(PopupInput::Mnemonic), before_key);
    }

    pub(in crate::window) fn choose_last_popup_entry(
        hwnd: HWND, command: MenuCommand, before_key: Option<fn(HWND)>,
    ) {
        drive_popup_with(hwnd, command, Some(PopupInput::Last), before_key);
    }

    fn drive_popup_with(
        hwnd: HWND, command: MenuCommand, input: Option<PopupInput>, before_key: Option<fn(HWND)>,
    ) {
        INPUT.with(|value| value.set(input));
        BEFORE_KEY.with(|callback| callback.set(before_key));
        let start = if input.is_some() { 1 } else { 3 };
        ACTION.with(|action| action.set(start));
        assert_ne!(unsafe { SetTimer(Some(hwnd), TIMER, 100, Some(drive_popup)) }, 0);
        send_command(hwnd, command);
        let _ = unsafe { KillTimer(Some(hwnd), TIMER) };
        BEFORE_KEY.with(Cell::take);
        assert!(ACTION.with(Cell::get) > start, "popup timer ran");
    }

    #[test]
    fn font_menu_command_applies_and_cancels_through_win32() {
        on_test_desktop("FontMenu", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let edit = unsafe { GetSubMenu(GetMenu(hwnd), 1) };
            let fonts = unsafe { GetSubMenu(edit, GetMenuItemCount(Some(edit)) - 1) };
            assert_eq!(unsafe { GetMenuItemCount(Some(fonts)) }, 7);
            for language in 0..7 {
                let id = unsafe { GetMenuItemID(fonts, language) };
                assert_eq!(id, 1501 + language as u32);
                let command = MenuCommand::from_window_message(WPARAM(id as usize), LPARAM(0)).unwrap();
                assert_eq!(command.font_language(), Some(language as usize));
            }

            let scratch = tempfile::tempdir().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let source = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
            }).unwrap();
            let at = |byte| TextPosition { paragraph, byte };
            let original = editor.body_font_ids_at(source, at(3)).unwrap();
            let language = 1;
            let chosen = editor.font_declarations(source, language).unwrap().first().unwrap().0;
            assert_ne!(chosen, original[language]);
            let mut expected = original;
            expected[language] = chosen;
            let input = scratch.path().join("source.hwp");
            std::fs::write(&input, editor.encode_document(source, DocumentFormat::Hwp).unwrap()).unwrap();
            state.open_document_path(hwnd, input);
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            send_command(hwnd, MenuCommand::FontLatin);
            assert_eq!(revision(), before);
            assert!(state.preview.borrow().notice().unwrap().contains("본문 범위"));
            for _ in 0..3 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            for _ in 0..2 {
                shortcut(state, hwnd, VK_LEFT.0, false, true);
            }
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 4));
            operate_popup(hwnd, MenuCommand::FontLatin, None);
            assert_eq!(revision(), before);
            assert_eq!(selection(), selected);
            operate_popup(hwnd, MenuCommand::FontLatin, Some(b'1'));
            assert_eq!(revision().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            for extension in ["hwp", "hwpx"] {
                let output = scratch.path().join(format!("edited.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞한📝끝"));
                for (byte, wanted) in [(0, original), (3, expected), (6, expected), (10, original)] {
                    assert_eq!(editor.body_font_ids_at(reopened, at(byte)), Ok(wanted));
                }
            }
        });
    }
}
