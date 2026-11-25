use super::*;
use super::super::{MenuCommand, Window, on_test_desktop, window_body_font::tests::send_command};
use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState},
    WindowsAndMessaging::{GetDlgItemTextW, GetLastActivePopup, IDCANCEL, IDOK, KillTimer, MSG, SW_SHOWNOACTIVATE,
        SendMessageW, SetTimer, ShowWindow, WM_COMMAND},
};

const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const NEXT: Paragraph = Paragraph { index: 1, ..BODY };
const TEXT: &str = "앞한🙂끝";
const PASTE: &str = "새📝";
const MULTILINE: &str = "새📝\r\n줄";

thread_local! {
    static RESPONSE: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
    static SOURCE: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
    static ACTIVE: std::cell::Cell<Option<*const WindowState>> = const { std::cell::Cell::new(None) };
}

unsafe extern "system" fn choose(owner: HWND, _: u32, timer: usize, _: u32) {
    let dialog = unsafe { GetLastActivePopup(owner) };
    if dialog == owner || dialog.0.is_null() { return; }
    unsafe { let _ = KillTimer(Some(owner), timer); }
    let mut units = [0u16; 64];
    let count = unsafe { GetDlgItemTextW(dialog, 610, &mut units) } as usize;
    let response = RESPONSE.take();
    assert_eq!(String::from_utf16(&units[..count]).unwrap(), if response == "multiline" { MULTILINE } else { PASTE });
    if response == "stale-source" {
        std::fs::write(SOURCE.take().unwrap(), b"external change").unwrap();
    }
    if response == "stale-selection" {
        let active = ACTIVE.get().unwrap();
        unsafe { &*active }.preview.borrow_mut().move_horizontal(super::super::Direction::Left, false);
    }
    if response == "stale-tab" {
        let active = ACTIVE.get().unwrap();
        unsafe { &*active }.change_tab_during_test_prompt(owner);
    }
    let button = if response == "cancel" { IDCANCEL } else { IDOK };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

fn chord(window: &Window, alt: bool, altgr: bool, repeat: bool) {
    let mut saved = [0; 256];
    unsafe { GetKeyboardState(&mut saved).unwrap() };
    let mut keys = saved;
    for (key, down) in [(VK_CONTROL, true), (VK_MENU, alt), (VK_RMENU, altgr), (VK_SHIFT, false)] {
        keys[usize::from(key.0)] = if down { 0x80 } else { 0 };
    }
    let message = MSG {
        hwnd: window.hwnd,
        message: if alt && !altgr { WM_SYSKEYDOWN } else { WM_KEYDOWN },
        wParam: WPARAM(VK_V.0.into()),
        lParam: LPARAM(1 | (isize::from(alt) << 29) | (isize::from(repeat) << 30)),
        ..Default::default()
    };
    unsafe { SetKeyboardState(&keys).unwrap() };
    window.dispatch_message(&message);
    unsafe { SetKeyboardState(&saved).unwrap() };
}

#[test]
fn g110_paste_choice_uses_only_synthetic_unicode_and_revalidates_target() {
    on_test_desktop("G110PasteChoice", |_| {
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
        window.draw_initial_frame().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: BODY, byte: 0 };
        let source = seed.paste_body(blank, at, at, &format!("{TEXT}\n이웃")).unwrap().version;
        let version = || state.preview.borrow().text_snapshot().unwrap().version;
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = seed.encode_document(source, format).unwrap();
            for case in ["cancel", "stale-selection", "stale-tab", "stale-source", "altgr", "ime", "locked", "repeat", "apply", "multiline", "ordinary"] {
                let input = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&input, &bytes).unwrap();
                assert!(state.create_document_tab(hwnd, Some(input.clone())));
                {
                    let mut preview = state.preview.borrow_mut();
                    preview.find_body("한🙂", crate::find_dialog::FindDirection::Backward).unwrap();
                    state.sync_active_tsf(&mut preview);
                }
                let before = version();
                let tab = state.active_document_tab();
                let selection = || state.preview.borrow().text_snapshot().map(|snapshot| (snapshot.caret, snapshot.anchor)).unwrap();
                let reverse = selection();
                assert_eq!(reverse, ("앞".len(), Some("앞한🙂".len())));
                let content = if case == "multiline" { MULTILINE } else { PASTE };
                SYNTHETIC_PASTE_CHOICE.set(Some(Ok(Some(content.into()))));
                state.scripted_paste.set(Some("일반"));
                match case {
                    "altgr" => chord(&window, true, true, false),
                    "repeat" => chord(&window, true, false, true),
                    "ime" => {
                        let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
                        assert!(service.start().unwrap());
                        chord(&window, true, false, false);
                        assert!(state.tsf_is_composing());
                        service.end().unwrap();
                        state.tsf_update(hwnd);
                    }
                    "locked" => {
                        state.file_prompt.set(true);
                        chord(&window, true, false, false);
                        state.file_prompt.set(false);
                    }
                    "ordinary" => chord(&window, false, false, false),
                    _ => {
                        RESPONSE.set(case);
                        SOURCE.replace(Some(input.clone()));
                        ACTIVE.set(Some(&**state as *const WindowState));
                        let timer = unsafe { SetTimer(Some(hwnd), 158, 25, Some(choose)) };
                        assert_ne!(timer, 0);
                        chord(&window, true, false, false);
                        unsafe { let _ = KillTimer(Some(hwnd), timer); }
                        ACTIVE.set(None);
                        SOURCE.take();
                        assert_eq!(RESPONSE.take(), "");
                    }
                }
                state.scripted_paste.set(None);
                let synthetic = SYNTHETIC_PASTE_CHOICE.take();
                if matches!(case, "altgr" | "repeat" | "ime" | "locked" | "ordinary") {
                    assert_eq!(synthetic, Some(Ok(Some(PASTE.into()))));
                } else {
                    assert!(synthetic.is_none());
                }
                if matches!(case, "apply" | "ordinary" | "multiline") {
                    assert_eq!(version().revision, before.revision + 1);
                    let expected = match case {
                        "apply" => "앞새📝끝",
                        "multiline" => "앞새📝",
                        _ => "앞일반끝",
                    };
                    for (label, body) in [("saved", expected), ("undo", TEXT)] {
                        if label == "undo" { send_command(hwnd, MenuCommand::Undo); }
                        let output = scratch.path().join(format!("{case}-{label}.{ext}"));
                        state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                        let mut reopened = open();
                        let saved = reopened.open_file(output).unwrap();
                        assert_eq!(reopened.paragraph(saved, BODY), Ok(body));
                        if case == "multiline" && label == "saved" {
                            assert_eq!(reopened.paragraph(saved, NEXT), Ok("줄끝"));
                            assert_eq!(reopened.paragraph(saved, Paragraph { index: 2, ..BODY }), Ok("이웃"));
                        } else {
                            assert_eq!(reopened.paragraph(saved, NEXT), Ok("이웃"));
                        }
                    }
                    assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                } else if case != "stale-tab" {
                    assert_eq!(version(), before);
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, TEXT);
                    if case != "stale-selection" { assert_eq!(selection(), reverse); }
                } else {
                    assert_ne!(state.active_document_tab(), tab);
                    assert_eq!(version().revision, 0);
                }
                if case == "stale-source" {
                    assert_eq!(std::fs::read(input).unwrap(), b"external change");
                } else {
                    assert_eq!(std::fs::read(input).unwrap(), bytes);
                }
                println!("{ext} {case}: verified");
            }
        }
    });
}
