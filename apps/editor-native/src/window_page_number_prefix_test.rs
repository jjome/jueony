use super::{PAGE_NUMBER_PREFIX_TIMER, PrefixAction, tests::{fixture, hwpx_settings}};
use crate::profile_directory::{ProfileArea, ProfileDirectory};
use crate::window::{FileCommand, MenuCommand, NUpMode, Window, WindowState, file_shortcut,
    window_tabs_test::{drive_single_line_dialog, drive_single_line_dialog_with, on_worker_desktop,
        new_table_flow::drive_table_dialog, on_ignored_worker_desktop}};
use jueony_editor_native::{PageNumberLocation, TextPosition};
use rhwp_wrap::DocumentFormat;
use std::{cell::Cell, path::Path, time::{Duration, Instant}};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyboardState, SetActiveWindow, SetFocus, SetKeyboardState, VK_CONTROL, VK_ESCAPE,
    VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_MENU, VK_N, VK_P, VK_RCONTROL, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_SHIFT, VK_T,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_OWNER, GWLP_USERDATA, GetWindow, GetWindowLongPtrW, KillTimer, MSG, PM_REMOVE, PeekMessageW,
    SW_SHOWNOACTIVATE, SendMessageW, SetTimer, ShowWindow, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_KEYDOWN, WM_KEYUP,
    WM_SYSKEYDOWN, WM_TIMER,
};
use windows::core::w;

#[path = "window_page_number_accessibility_probe.rs"]
mod accessibility_probe;

const TITLE: &str = "쪽 번호 위치";
const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;
const REPEAT: isize = 1 << 30;
const KEY_UP: isize = REPEAT | ((1u32 << 31) as isize);
const FORMAT_CASES: [(DocumentFormat, &str, bool); 2] = [
    (DocumentFormat::Hwp, "hwp", false), (DocumentFormat::Hwpx, "hwpx", true),
];

thread_local! {
    static RELEASING: Cell<bool> = const { Cell::new(false) };
    static DIALOG_ON_RELEASE: Cell<Option<bool>> = const { Cell::new(None) };
    static UNEXPECTED: Cell<bool> = const { Cell::new(false) };
    static MOVE_DURING_MODAL: Cell<Option<TextPosition>> = const { Cell::new(None) };
}

fn dispatch(window: &Window, message: u32, key: u16, modifiers: u8, flags: isize) {
    dispatch_at(window, message, key, modifiers, flags, 0);
}

fn dispatch_at(window: &Window, message: u32, key: u16, modifiers: u8, flags: isize, time: u32) {
    struct Keyboard([u8; 256]);
    impl Drop for Keyboard {
        fn drop(&mut self) { let _ = unsafe { SetKeyboardState(&self.0) }; }
    }
    let mut snapshot = Keyboard([0; 256]);
    unsafe { GetKeyboardState(&mut snapshot.0).unwrap(); }
    let mut keys = snapshot.0;
    for (flag, primary, left, right) in [
        (CTRL, VK_CONTROL, VK_LCONTROL, VK_RCONTROL),
        (SHIFT, VK_SHIFT, VK_LSHIFT, VK_RSHIFT),
        (ALT, VK_MENU, VK_LMENU, VK_RMENU),
    ] {
        let down = if modifiers & flag == 0 { 0 } else { 0x80 };
        keys[usize::from(primary.0)] = down;
        keys[usize::from(left.0)] = down;
        keys[usize::from(right.0)] = 0;
    }
    unsafe { SetKeyboardState(&keys).unwrap(); }
    window.dispatch_message(&MSG {
        hwnd: window.hwnd, message, wParam: WPARAM(usize::from(key)),
        lParam: LPARAM(1 | flags | if modifiers & ALT != 0 { 1 << 29 } else { 0 }),
        time,
        ..MSG::default()
    });
}

fn focus(window: &Window) {
    unsafe {
        let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE);
        let _ = SetActiveWindow(window.hwnd);
        let _ = SetFocus(Some(window.hwnd));
    }
    assert_eq!(unsafe { GetFocus() }, window.hwnd, "isolated native editor has real keyboard focus");
}

fn arm(window: &Window) {
    arm_at(window, 0);
}

fn arm_at(window: &Window, time: u32) {
    press_prefix_n(window, time);
    dispatch(window, WM_KEYUP, VK_N.0, CTRL, KEY_UP);
    dispatch(window, WM_KEYUP, VK_CONTROL.0, 0, KEY_UP);
    assert!(!window.state.page_number_prefix_key_held.get());
    assert!(window.state.page_number_prefix.borrow().is_some());
}

fn press_prefix_n(window: &Window, time: u32) {
    let before = window.state.preview.borrow().document_version();
    let tab = window.state.active_document_tab();
    dispatch_at(window, WM_KEYDOWN, VK_N.0, CTRL, 0, time);
    assert!(window.state.page_number_prefix_key_held.get());
    assert!(window.state.page_number_prefix.borrow().as_ref().is_some_and(|p| p.action.is_none()));
    assert_eq!(window.state.active_document_tab(), tab);
    assert_eq!(window.state.preview.borrow().document_version(), before, "arming does not open a document");
    assert_eq!(take_chars(window.hwnd), 0);
}

fn take_chars(hwnd: HWND) -> usize {
    let mut count = 0;
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, Some(hwnd), WM_CHAR, WM_CHAR, PM_REMOVE) }.as_bool() {
        count += 1;
    }
    count
}

fn dispatch_pending_chars(window: &Window) {
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, Some(window.hwnd), WM_CHAR, WM_CHAR, PM_REMOVE) }.as_bool() {
        window.dispatch_message(&message);
    }
}

fn expire(state: &WindowState) {
    state.page_number_prefix.borrow_mut().as_mut().unwrap().deadline = Instant::now() - Duration::from_millis(1);
}

fn expect_no_page_dialog(window: &Window, trigger: impl FnOnce()) {
    const WATCHDOG: usize = 18_190;
    unsafe extern "system" fn close_unexpected(owner: HWND, _: u32, _: usize, _: u32) {
        if let Ok(dialog) = unsafe { FindWindowExW(None, None, w!("#32770"), w!("쪽 번호 위치")) }
            && unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner)
        {
            UNEXPECTED.set(true);
            unsafe { SendMessageW(dialog, WM_CLOSE, None, None); }
        }
    }
    UNEXPECTED.set(false);
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), WATCHDOG, 10, Some(close_unexpected)) }, 0);
    trigger();
    let _ = unsafe { KillTimer(Some(window.hwnd), WATCHDOG) };
    assert!(!UNEXPECTED.replace(false), "an unexpected page-number modal was opened");
}

fn mark_release(owner: HWND) {
    DIALOG_ON_RELEASE.set(Some(RELEASING.get()));
    move_caret_during_modal(owner);
}

fn move_caret_during_modal(owner: HWND) {
    if let Some(caret) = MOVE_DURING_MODAL.take() {
        let state = unsafe { &*(GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState) };
        state.preview.borrow_mut().return_from_story(caret);
    }
}

fn open_case(window: &Window, scratch: &Path, format: DocumentFormat, ext: &str, numbered: bool, stem: &str) -> (std::path::PathBuf, Vec<u8>) {
    let path = scratch.join(format!("{stem}.{ext}"));
    let bytes = fixture(format, numbered);
    std::fs::write(&path, &bytes).unwrap();
    assert!(window.state.create_document_tab(window.hwnd, Some(path.clone())));
    focus(window);
    window.draw_initial_frame().unwrap();
    (path, bytes)
}

fn keyup_p(window: &Window) {
    dispatch(window, WM_KEYUP, VK_P.0, 0, KEY_UP);
}

fn apply_prefix(window: &Window, hold_past_deadline: bool, queued_times: Option<(u32, u32)>) {
    DIALOG_ON_RELEASE.set(None);
    RELEASING.set(false);
    drive_single_line_dialog_with(window, TITLE, Some("2"), Some(mark_release), || {
        let (n_time, p_time) = queued_times.unwrap_or((0, 0));
        arm_at(window, n_time);
        if queued_times.is_some() { expire(&window.state); }
        dispatch_at(window, WM_KEYDOWN, VK_P.0, 0, 0, p_time);
        assert!(window.state.page_number_prefix.borrow().as_ref().is_some_and(|p| p.action == Some(PrefixAction::PageNumber)));
        if hold_past_deadline { expire(&window.state); }
        for _ in 0..2 { dispatch(window, WM_KEYDOWN, VK_P.0, 0, REPEAT); }
        assert!(window.state.page_number_prefix.borrow().as_ref().is_some_and(|p| p.action == Some(PrefixAction::PageNumber)));
        assert_eq!(take_chars(window.hwnd), 0, "P and its repeats never become WM_CHAR");
        RELEASING.set(true);
        keyup_p(window);
        RELEASING.set(false);
    });
    assert_eq!(DIALOG_ON_RELEASE.take(), Some(true), "the native modal opens on release");
    assert!(window.state.page_number_prefix.borrow().is_none());
    expect_no_page_dialog(window, || keyup_p(window));
}

fn press_table_prefix(window: &Window) {
    arm(window);
    dispatch(window, WM_KEYDOWN, VK_T.0, 0, 0);
    assert!(window.state.page_number_prefix.borrow().as_ref().is_some_and(|prefix| {
        prefix.action == Some(PrefixAction::InsertTable)
    }));
    expire(&window.state);
    dispatch(window, WM_KEYDOWN, VK_T.0, 0, REPEAT);
    assert_eq!(take_chars(window.hwnd), 0, "T and its repeat must stay in the prefix");
}

#[test]
fn n021_page_number_prefix_native_dispatch_applies_once_in_both_formats() {
    on_worker_desktop("n021_page_number_prefix_native_dispatch_applies_once_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        // A dialog or menu nothing answers for 20 s is closed and fails the test instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N021 page number prefix steps".to_owned());
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(window.hwnd).unwrap();
        for (format, ext, numbered) in FORMAT_CASES {
            let (path, bytes) = open_case(&window, scratch.path(), format, ext, numbered, "prefix");
            let before = state.preview.borrow().current_page_number_placement().unwrap();
            let original_text = state.preview.borrow().text_snapshot().unwrap().text.to_owned();
            // Both P messages were queued strictly inside the threshold, even
            // though the UI sees them after its Instant deadline. The HWPX case
            // crosses the Win32 32-bit message clock wrap without using zero.
            let n_time = if format == DocumentFormat::Hwp { 1000_u32 } else { u32::MAX - 200 };
            apply_prefix(&window, true, Some((n_time, n_time.wrapping_add(499))));
            let after = state.preview.borrow().current_page_number_placement().unwrap();
            assert_eq!(after.0.revision, before.0.revision + 1);
            assert_eq!(after.2.unwrap().location, PageNumberLocation::BottomCenter);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, original_text);
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(state.preview.borrow().current_page_number_placement().unwrap().2, before.2);

            let tab = state.active_document_tab();
            let end = TextPosition { byte: original_text.len(), ..before.1 };
            state.preview.borrow_mut().return_from_story(end);
            let table_before = state.preview.borrow().body_insertion().unwrap();
            let start = TextPosition { byte: 0, ..end };
            assert!(!drive_table_dialog(&window, false, None, || {
                press_table_prefix(&window);
                state.preview.borrow_mut().return_from_story(start);
                dispatch(&window, WM_KEYUP, VK_T.0, 0, KEY_UP);
            }), "{ext}: stale caret must block the owned table dialog");
            assert!(state.page_number_prefix.borrow().is_none());
            state.preview.borrow_mut().return_from_story(end);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), table_before);
            assert!(drive_table_dialog(&window, false, None, || {
                press_table_prefix(&window);
                dispatch(&window, WM_KEYUP, VK_T.0, 0, KEY_UP);
            }), "{ext}: Ctrl+N,T must open the table dialog");
            assert_eq!(unsafe { GetFocus() }, window.hwnd);
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), table_before);
            MOVE_DURING_MODAL.set(Some(start));
            assert!(drive_table_dialog(&window, true, Some(move_caret_during_modal), || {
                press_table_prefix(&window);
                dispatch(&window, WM_KEYUP, VK_T.0, 0, KEY_UP);
            }));
            assert!(MOVE_DURING_MODAL.take().is_none());
            assert_eq!(state.preview.borrow().body_insertion().unwrap(), (table_before.0, start));
            assert!(state.preview.borrow().page().unwrap().table_cells.is_empty());
            state.preview.borrow_mut().return_from_story(end);
            assert!(drive_table_dialog(&window, true, None, || {
                press_table_prefix(&window);
                dispatch(&window, WM_KEYUP, VK_T.0, 0, KEY_UP);
            }), "{ext}: the table dialog must accept the scoped insertion");
            assert!(state.page_number_prefix.borrow().is_none());
            assert_eq!(state.active_document_tab(), tab);
            let inserted = state.preview.borrow().document_version();
            assert_eq!(inserted.document, table_before.0.document);
            assert_eq!(inserted.revision, table_before.0.revision + 1);
            assert_eq!(state.preview.borrow().page().unwrap().table_cells.len(), 6);
            let copy = scratch.path().join(format!("prefix-table.{ext}"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let mut reader = jueony_editor_native::open();
            let reopened = reader.open_file(copy).unwrap();
            assert_eq!(reader.paragraph(reopened, end.paragraph), Ok(original_text.as_str()));
            assert_eq!(reader.page_layout(reopened, 0..1).unwrap().pages[0].table_cells.len(), 6);
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert!(state.preview.borrow().page().unwrap().table_cells.is_empty());
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            eprintln!("{ext}: scoped P and T opened their own modals and applied once; stale T and table cancellation left the original intact");
        }
    });
}

#[test]
fn n021_page_number_prefix_native_dispatch_rejects_stale_and_cancelled_owners() {
    on_worker_desktop("n021_page_number_prefix_native_dispatch_rejects_stale_and_cancelled_owners", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        // A dialog or menu nothing answers for 20 s is closed and fails the test instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N021 page number prefix steps".to_owned());
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(window.hwnd).unwrap();
        assert!(matches!(file_shortcut(VK_P.0, true, false), Some(FileCommand::Print(NUpMode::One))));
        for (format, ext, numbered) in FORMAT_CASES {
            let (path, bytes) = open_case(&window, scratch.path(), format, ext, numbered, "negative");
            let initial = state.preview.borrow().current_page_number_placement().unwrap();
            let text_len = state.preview.borrow().text_snapshot().unwrap().text.len();
            assert!(text_len > 0);
            let start = TextPosition { byte: 0, ..initial.1 };
            let end = TextPosition { byte: text_len, ..initial.1 };
            expect_no_page_dialog(&window, || {
                for (message, key, modifiers, flags) in [
                    (WM_KEYDOWN, VK_ESCAPE.0, 0, 0),
                    (WM_KEYDOWN, VK_P.0, SHIFT, 0),
                    // Alt+P has opened native printing since 64b6563e7, and the prefix lets a
                    // system key through after cancelling itself. Like Ctrl+P below, a repeated
                    // Alt+P still cancels the prefix but never opens the modal print dialog.
                    (WM_SYSKEYDOWN, VK_P.0, ALT, REPEAT),
                    // A repeated Print shortcut exercises prefix routing without opening a printer.
                    (WM_KEYDOWN, VK_P.0, CTRL, REPEAT),
                ] {
                    arm(&window);
                    dispatch(&window, message, key, modifiers, flags);
                    assert!(state.page_number_prefix.borrow().is_none());
                    keyup_p(&window);
                    take_chars(window.hwnd);
                    focus(&window);
                }

                state.preview.borrow_mut().return_from_story(start);
                arm(&window);
                dispatch(&window, WM_KEYDOWN, VK_RIGHT.0, 0, 0);
                assert!(state.page_number_prefix.borrow().is_none());
                assert!(state.preview.borrow().current_page_number_placement().unwrap().1.byte > 0, "original navigation key reached the editor");

                arm(&window);
                dispatch(&window, WM_KEYDOWN, VK_P.0, 0, 0);
                state.preview.borrow_mut().return_from_story(end);
                keyup_p(&window);
                assert!(state.page_number_prefix.borrow().is_none());
                assert_eq!(state.preview.borrow().current_page_number_placement().unwrap().1, end);

                arm(&window);
                dispatch(&window, WM_KEYDOWN, VK_P.0, 0, 0);
                state.preview.borrow_mut().insert_character('Z');
                assert_ne!(state.preview.borrow().document_version(), initial.0);
                keyup_p(&window);
                assert!(state.page_number_prefix.borrow().is_none());
                unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }

                arm(&window);
                dispatch(&window, WM_KEYDOWN, VK_P.0, 0, 0);
                assert!(state.tsf.borrow().as_ref().expect("real TSF session").set_test_composition(true));
                assert!(state.tsf_is_composing());
                keyup_p(&window);
                assert!(state.page_number_prefix.borrow().is_none());
                assert!(state.tsf_is_composing(), "page number guard must leave the composition active");
                let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
                assert!(!state.tsf_is_composing());

                press_prefix_n(&window, 0);
                dispatch(&window, WM_KEYUP, VK_CONTROL.0, 0, KEY_UP);
                assert!(state.page_number_prefix_key_held.get());
                unsafe { let _ = SetFocus(None); }
                assert!(state.page_number_prefix.borrow().is_none());
                assert!(!state.page_number_prefix_key_held.get());
                focus(&window);
                dispatch(&window, WM_KEYUP, VK_N.0, 0, KEY_UP);
                keyup_p(&window);

                let original_tab = state.active_document_tab();
                arm(&window);
                dispatch(&window, WM_KEYDOWN, VK_P.0, 0, 0);
                let (sibling, sibling_bytes) = open_case(&window, scratch.path(), format, ext, numbered, "sibling");
                assert_ne!(state.active_document_tab(), original_tab);
                keyup_p(&window);
                assert!(state.page_number_prefix.borrow().is_none());
                assert_eq!(state.preview.borrow().current_page_number_placement().unwrap().2, initial.2);
                assert_eq!(std::fs::read(sibling).unwrap(), sibling_bytes);
                state.cycle_document_tab(window.hwnd, true);
                assert_eq!(state.active_document_tab(), original_tab);
                focus(&window);
            });

            state.preview.borrow_mut().return_from_story(start);
            let before = state.preview.borrow().current_page_number_placement().unwrap();
            MOVE_DURING_MODAL.set(Some(end));
            apply_prefix(&window, false, None);
            assert!(MOVE_DURING_MODAL.take().is_none());
            assert_eq!(state.preview.borrow().current_page_number_placement().unwrap(), (before.0, end, before.2));
            drive_single_line_dialog(&window, MenuCommand::PageNumberPlacement, TITLE, Some("2"), None);
            assert_eq!(state.preview.borrow().current_page_number_placement().unwrap().2.unwrap().location, PageNumberLocation::BottomCenter);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            eprintln!("{ext}: modifiers, Escape, caret/revision, IME, focus, tab and modal owner rejected");
        }
    });
}

#[test]
fn n021_page_number_prefix_timeout_and_unsupported_hwpx_retain_new_document_shortcut() {
    on_worker_desktop("n021_page_number_prefix_timeout_and_unsupported_hwpx_retain_new_document_shortcut", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        // A dialog or menu nothing answers for 20 s is closed and fails the test instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N021 page number prefix steps".to_owned());
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(window.hwnd).unwrap();
        let (path, bytes) = open_case(&window, scratch.path(), DocumentFormat::Hwpx, "hwpx", false, "unsupported");
        assert!(state.preview.borrow().current_page_number_placement().is_err());
        assert!(state.preview.borrow().body_insertion().is_ok());
        let before = state.preview.borrow().document_version();
        let tab = state.active_document_tab();
        // A real keyboard showed Ctrl+N,T opening a new document here: the first page number
        // cannot go into this HWPX, and that alone must not take the other Ctrl+N inserts away.
        assert!(drive_table_dialog(&window, false, None, || {
            press_table_prefix(&window);
            dispatch(&window, WM_KEYUP, VK_T.0, 0, KEY_UP);
        }), "Ctrl+N,T opens the table dialog where only the first page number is unsupported");
        assert!(state.page_number_prefix.borrow().is_none());
        assert_eq!(state.active_document_tab(), tab);
        assert_eq!(state.preview.borrow().document_version(), before, "a cancelled table leaves the document");
        expect_no_page_dialog(&window, || {
            arm(&window);
            dispatch(&window, WM_KEYDOWN, VK_P.0, 0, 0);
            keyup_p(&window);
        });
        assert!(state.page_number_prefix.borrow().is_none());
        assert_eq!(state.preview.borrow().document_version(), before, "an unsupported page number only explains itself");
        assert_eq!(take_chars(window.hwnd), 0);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        for (format, ext, numbered) in FORMAT_CASES {
            let (path, bytes) = open_case(&window, scratch.path(), format, ext, numbered, "timeout");
            let before = state.preview.borrow().document_version();
            expect_no_page_dialog(&window, || {
                press_prefix_n(&window, 0);
                dispatch(&window, WM_KEYDOWN, VK_N.0, CTRL, REPEAT);
                dispatch(&window, WM_KEYUP, VK_CONTROL.0, 0, KEY_UP);
                dispatch(&window, WM_KEYDOWN, VK_N.0, 0, REPEAT);
                assert!(state.page_number_prefix.borrow().is_some());
                assert!(state.page_number_prefix_key_held.get());
                assert_eq!(state.preview.borrow().document_version(), before);
                assert_eq!(take_chars(window.hwnd), 0, "releasing Ctrl must not let the held N reach text input");

                expire(state);
                dispatch(&window, WM_KEYDOWN, VK_N.0, 0, REPEAT);
                assert!(state.page_number_prefix.borrow().is_some());
                assert_eq!(state.preview.borrow().document_version(), before);
                assert_eq!(take_chars(window.hwnd), 0);
                window.dispatch_message(&MSG { hwnd: window.hwnd, message: WM_TIMER,
                    wParam: WPARAM(PAGE_NUMBER_PREFIX_TIMER), ..MSG::default() });
                assert!(state.page_number_prefix.borrow().is_none());
                let blank = state.preview.borrow().document_version();
                assert_ne!(blank, before);
                assert!(state.page_number_prefix_key_held.get());
                dispatch(&window, WM_KEYDOWN, VK_N.0, 0, REPEAT);
                assert_eq!(state.preview.borrow().document_version(), blank, "held N cannot cause another New");
                assert_eq!(take_chars(window.hwnd), 0, "held N after timeout is not translated into text");
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
                dispatch(&window, WM_KEYUP, VK_N.0, 0, KEY_UP);
                assert!(!state.page_number_prefix_key_held.get());
                dispatch(&window, WM_KEYDOWN, VK_P.0, 0, 0);
                keyup_p(&window);
                assert!(state.page_number_prefix.borrow().is_none());
                take_chars(window.hwnd);
                // The untitled body still takes the insert prefix after the old N release,
                // and the fresh chord reaches New when nothing follows it.
                assert!(state.preview.borrow().current_page_number_placement().is_err());
                dispatch(&window, WM_KEYDOWN, VK_N.0, CTRL, 0);
                dispatch(&window, WM_KEYUP, VK_N.0, CTRL, KEY_UP);
                dispatch(&window, WM_KEYUP, VK_CONTROL.0, 0, KEY_UP);
                assert!(state.page_number_prefix.borrow().is_some());
                assert_eq!(state.preview.borrow().document_version(), blank);
                expire(state);
                window.dispatch_message(&MSG { hwnd: window.hwnd, message: WM_TIMER,
                    wParam: WPARAM(PAGE_NUMBER_PREFIX_TIMER), ..MSG::default() });
                dispatch_pending_chars(&window);
                assert_ne!(state.preview.borrow().document_version(), blank);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
                assert!(state.page_number_prefix.borrow().is_none());
            });
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            eprintln!("{ext}: held N stayed suppressed before and after timeout until keyup; a fresh chord reached New");
        }
    });
}


#[test]
#[ignore = "requires the disposable unmarked blank HWPX used in the N021 wrapper preflight"]
fn n021_page_number_prefix_creates_first_number_in_blank_native_hwpx() {
    on_ignored_worker_desktop("n021_page_number_prefix_creates_first_number_in_blank_native_hwpx", || {
        let fixture = std::env::var_os("JUEONY_N021_BLANK_HWPX_FIXTURE").unwrap();
        let original = std::fs::read(fixture).unwrap();
        let original_settings = hwpx_settings(&original);
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("unnumbered.hwpx");
        std::fs::write(&path, &original).unwrap();
        let window = Window::create().unwrap();
        // A dialog or menu nothing answers for 20 s is closed and fails the test instead of hanging the binary.
        let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "N021 page number prefix steps".to_owned());
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(window.hwnd).unwrap();
        assert!(state.create_document_tab(window.hwnd, Some(path.clone())));
        focus(&window);
        window.draw_initial_frame().unwrap();
        let active = state.active_document_tab();
        let before = state.preview.borrow().current_page_number_placement().unwrap();
        assert!(before.2.is_none());
        assert!(state.preview.borrow().text_snapshot().unwrap().text.is_empty());
        let initial_page = state.preview.borrow().page().unwrap().clone();

        apply_prefix(&window, true, Some((1000, 1499)));
        let after = state.preview.borrow().current_page_number_placement().unwrap();
        assert_eq!(state.active_document_tab(), active);
        assert_eq!(after.0.revision, before.0.revision + 1, "{:?}", state.preview.borrow().notice());
        assert_eq!(after.1, before.1);
        let expected = Some(jueony_editor_native::PageNumberPlacement {
            owner: before.1.paragraph, location: PageNumberLocation::BottomCenter,
        });
        assert_eq!(after.2, expected);

        for (label, action, placement) in [
            ("applied", None, expected),
            ("undo", Some(MenuCommand::Undo), None),
            ("redo", Some(MenuCommand::Redo), expected),
        ] {
            if let Some(action) = action {
                unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(action as usize)), None); }
            }
            let output = scratch.path().join(format!("blank-{label}.hwpx"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let bytes = std::fs::read(output).unwrap();
            assert_eq!(hwpx_settings(&bytes), original_settings);
            let mut reader = jueony_editor_native::open();
            let reopened = reader.open_document(&bytes).unwrap();
            assert_eq!(reader.page_number_placement(reopened), Ok(placement));
            assert_eq!(reader.paragraph(reopened, before.1.paragraph), Ok(""));
            let mut layout = reader.page_layout(reopened, 0..1).unwrap();
            let page = &mut layout.pages[0];
            let number = page.text.iter().position(|run| run.text == "- 1 -");
            assert_eq!(number.is_some(), placement.is_some());
            if let Some(index) = number {
                assert!(page.text.remove(index).bounds.y > page.size.height * 0.75);
            }
            assert_eq!(*page, initial_page);
        }
        assert_eq!(std::fs::read(path).unwrap(), original);
    });
}
