use super::*;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_MENU, VK_SPACE},
    WindowsAndMessaging::WM_SYSKEYDOWN,
};

pub(super) fn special_character(message: u32, input: WPARAM) -> Option<char> {
    if message != WM_KEYDOWN && message != WM_SYSKEYDOWN {
        return None;
    }
    match (input.0 as u16, pressed(VK_CONTROL.0), pressed(VK_MENU.0), pressed(VK_SHIFT.0)) {
        (key, false, true, false) if key == VK_SPACE.0 => Some('\u{2007}'),
        (key, true, true, false) if key == VK_SPACE.0 => Some('\u{00a0}'),
        (key, true, false, true) if key == VK_OEM_MINUS.0 => Some('\u{00ad}'),
        _ => None,
    }
}

impl WindowState {
    pub(super) fn handle_special_input(&self, hwnd: HWND, message: u32, input: WPARAM, state: LPARAM) -> bool {
        let Some(character) = special_character(message, input) else { return false };
        if state.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
            self.cancel_text_drag(hwnd);
            self.run_edit_key(hwnd, |preview| preview.insert_special_input(character));
        }
        true
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::{CellTextRange, DocumentFormat, DocumentSourceLocation, ReplaceCellText, open};
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState},
        WindowsAndMessaging::{SendMessageW, SW_SHOWNOACTIVATE},
    };

    fn chord(hwnd: HWND, key: u16, control: bool, alt: bool, shift: bool, repeat: bool) {
        let mut prior = [0; 256];
        unsafe { GetKeyboardState(&mut prior).unwrap() };
        let mut state = prior;
        for (key, active) in [(VK_CONTROL.0, control), (VK_MENU.0, alt), (VK_SHIFT.0, shift)] {
            state[usize::from(key)] = if active { 0x80 } else { 0 };
        }
        let message = if alt { WM_SYSKEYDOWN } else { WM_KEYDOWN };
        let flags = 1 | (isize::from(alt) << 29) | (isize::from(repeat) << 30);
        unsafe {
            SetKeyboardState(&state).unwrap();
            SendMessageW(hwnd, message, Some(WPARAM(usize::from(key))), Some(LPARAM(flags)));
            SetKeyboardState(&prior).unwrap();
        }
    }

    #[test]
    fn native_special_spaces_and_hyphen_roundtrip_body_and_cell() {
        on_test_desktop("SpecialTextInput", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            let scratch = tempfile::tempdir().unwrap();
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let body = jueony_editor_native::Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph: body, byte: 0 };
            let version = editor.paste_body(blank, at, at, "한🙂글").unwrap().version;
            let table = editor.open_document(include_bytes!("../tests/fixtures/nested-cell-search.hwpx")).unwrap();
            let cell = editor.source_locations(table).unwrap().find_map(|item| match item {
                DocumentSourceLocation::Cell(cell) if cell.column == 2 => Some(cell),
                _ => None,
            }).unwrap();
            let table = editor.replace_cell_text(ReplaceCellText {
                version: table, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한🙂글",
            }).unwrap().version;
            let cases = [
                (VK_SPACE.0, false, true, false, '\u{2007}'),
                (VK_SPACE.0, true, true, false, '\u{00a0}'),
                (VK_OEM_MINUS.0, true, false, true, '\u{00ad}'),
            ];
            for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                for in_cell in [false, true] {
                    let path = scratch.path().join(format!("special-{in_cell}.{ext}"));
                    let source = editor.encode_document(if in_cell { table } else { version }, format).unwrap();
                    for (key, control, alt, shift, inserted) in cases {
                        std::fs::write(&path, &source).unwrap();
                        state.open_document_path(hwnd, path.clone());
                        let _ = unsafe { SetFocus(Some(hwnd)) };
                        window.draw_initial_frame().unwrap();
                        if in_cell {
                            window_tabs_test::click_table_cell(&window, cell.row, cell.column, false);
                            // The cell pointer can hit the middle of a short string.
                            for _ in 0..4 {
                                window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, false);
                            }
                        }
                        for _ in 0..2 {
                            window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
                        }
                        window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, true);
                        let current = || {
                            let preview = state.preview.borrow();
                            let snap = preview.text_snapshot().unwrap();
                            (snap.paragraph, snap.text.to_owned(), snap.caret, snap.anchor, snap.version)
                        };
                        let before = current();
                        assert_eq!(before.0, if in_cell { DocumentSourceLocation::Cell(cell) } else { DocumentSourceLocation::Body(body) });
                        assert_eq!((&*before.1, before.2, before.3), ("한🙂글", 3, Some(7)));
                        chord(hwnd, key, control, alt, shift, true);
                        assert_eq!(current(), before, "autorepeat should not edit");
                        let service = state.tsf.borrow().as_ref().and_then(|s| s.scripted_composition().ok());
                        if let Some(service) = service {
                            assert!(service.start().unwrap());
                            chord(hwnd, key, control, alt, shift, false);
                            assert_eq!(current(), before, "active composition should not edit");
                            service.end().unwrap();
                            state.tsf_update(hwnd);
                            assert_eq!(current(), before, "composition cancellation should keep the selection");
                        } else {
                            panic!("isolated window did not initialize TSF");
                        }
                        chord(hwnd, key, control, alt, shift, false);
                        let after = current();
                        assert_eq!(after.1, format!("한{inserted}글"));
                        assert_eq!(after.4.revision, before.4.revision + 1);
                        let save = |editor: &mut jueony_editor_native::Jueony| {
                            unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Save as usize)), None) };
                            let saved = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                            if in_cell { editor.cell_paragraph(saved, cell).unwrap().to_owned() }
                            else { editor.paragraph(saved, body).unwrap().to_owned() }
                        };
                        assert_eq!(save(&mut editor), after.1);
                        window_tabs_test::shortcut(state, hwnd, VK_Z.0, true, false);
                        assert_eq!(save(&mut editor), "한🙂글");
                        for _ in 0..4 {
                            window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, false);
                        }
                        window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
                        assert_eq!((current().2, current().3), (3, None));
                        chord(hwnd, key, control, alt, shift, false);
                        assert_eq!(save(&mut editor), format!("한{inserted}🙂글"));
                        window_tabs_test::shortcut(state, hwnd, VK_Z.0, true, false);
                        assert_eq!(save(&mut editor), "한🙂글");
                    }
                }
                println!("{ext}: three raw Win32 chords, insertion and reverse selection replacement in body and direct cell, composition cancellation, one Undo and reopen");
            }
        });
    }
}
