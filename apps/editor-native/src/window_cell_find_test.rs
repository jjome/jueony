use super::*;
use jueony_editor_native::{CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, DocumentSourceLocation, ReplaceCellText, open};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::Controls::{edt1, edt2, psh1, psh2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, IDOK, IsWindowVisible, SW_SHOWNOACTIVATE, SendMessageW, SetDlgItemTextW};
use windows::core::{BOOL, PCWSTR};

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop and native HWNDs"]
fn scoped_cell_find_on_native_desktop() {
    windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
        mode: *const std::ffi::c_void, flags: u32, access: u32, attributes: *const std::ffi::c_void) -> HANDLE);
    windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);
    let (address, result) = std::thread::spawn(|| {
        let name: Vec<_> = format!("Jueony-Scoped-Find-{}", std::process::id()).encode_utf16().chain([0]).collect();
        let desktop = unsafe {
            CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), std::ptr::null(), 0, 0x0087, std::ptr::null())
        };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        let result = std::panic::catch_unwind(|| {
            exercise_scoped_find(DocumentFormat::Hwp, "hwp");
            exercise_scoped_find(DocumentFormat::Hwpx, "hwpx");
        });
        (desktop.0.addr(), result)
    }).join().unwrap();
    assert!(unsafe { CloseDesktop(HANDLE(address as *mut _)) }.as_bool(), "{}", Error::from_thread());
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}


#[test]
#[ignore = "opens an owned find/replace dialog on a private Windows desktop"]
fn native_find_chords_repeat_the_last_search_in_either_direction() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_L, VK_Q, VK_MENU};
    use windows::Win32::UI::WindowsAndMessaging::WM_KEYUP;

    window_tabs_test::on_test_desktop("FindChords", |_| {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let focus = || unsafe {
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
            assert_eq!(GetFocus(), hwnd);
        };
        focus();
        for unit in "가🙂 가🙂 가🙂".encode_utf16() {
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
        }
        let send = |message, key: u16, ctrl, previous, time| {
            let mut saved = [0; 256];
            unsafe { GetKeyboardState(&mut saved).unwrap() };
            let mut keys = saved;
            keys[VK_CONTROL.0 as usize] = if ctrl { 0x80 } else { 0 };
            keys[VK_SHIFT.0 as usize] = 0;
            keys[VK_MENU.0 as usize] = 0;
            unsafe { SetKeyboardState(&keys).unwrap() };
            let flags = if previous { PREVIOUS_KEY_STATE } else { 0 };
            window.dispatch_message(&MSG { hwnd, message, wParam: WPARAM(usize::from(key)),
                lParam: LPARAM(1 | flags), time, ..MSG::default() });
            unsafe { SetKeyboardState(&saved).unwrap() };
        };
        let chord = |suffix, t| {
            send(WM_KEYDOWN, VK_Q.0, true, false, t);
            send(WM_KEYUP, VK_Q.0, true, true, t + 1);
            send(WM_KEYUP, VK_CONTROL.0, false, true, t + 2);
            send(WM_KEYDOWN, suffix, false, false, t + 3);
            send(WM_KEYDOWN, suffix, false, true, t + 4);
            send(WM_KEYUP, suffix, false, true, t + 5);
        };
        let dialog = || state.find_dialog.borrow().as_ref().and_then(FindDialog::window);
        let selection = || {
            let preview = state.preview.borrow();
            let snap = preview.paragraph_snapshot().unwrap();
            let anchor = snap.anchor.unwrap();
            let selected = snap.caret.min(anchor)..snap.caret.max(anchor);
            assert_eq!(snap.text.get(selected.clone()), Some("가🙂"));
            selected.start
        };
        let before = state.preview.borrow().document_version();
        chord(VK_F.0, 10);
        let find = dialog().expect("Ctrl+Q,F opens the Find dialog");
        assert!(unsafe { IsWindowVisible(find) }.as_bool(), "the first Ctrl+Q,F shows the dialog");
        assert!(state.find_dialog_is_open());
        assert_eq!(state.find_dialog.borrow().as_ref().unwrap().mode(), FindDialogMode::Find);
        unsafe {
            SetDlgItemTextW(find, edt1 as i32, w!("가🙂")).unwrap();
            let button = GetDlgItem(Some(find), IDOK.0).unwrap();
            SendMessageW(find, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), Some(LPARAM(button.0 as isize)));
        }
        assert_eq!(selection(), 0);
        assert!(state.close_find_dialog());
        // The closed dialog keeps its slot; prefix gates such as Ctrl+N and Ctrl+K must not see it as open.
        assert!(state.find_dialog.borrow().is_some());
        assert!(!state.find_dialog_is_open());
        focus();
        let stride = "가🙂 ".len();
        send(WM_KEYDOWN, VK_L.0, true, false, 20);
        assert_eq!(selection(), stride);
        chord(VK_L.0, 30);
        assert_eq!(selection(), 0);
        send(WM_KEYDOWN, VK_L.0, true, false, 40);
        assert_eq!(selection(), stride * 2);
        chord(VK_L.0, 50);
        assert_eq!(selection(), 0);
        assert!(dialog().is_none());
        assert_eq!(state.preview.borrow().document_version(), before);
        chord(VK_A.0, 60);
        let replace = dialog().expect("Ctrl+Q,A opens the Replace dialog");
        assert_eq!(state.find_dialog.borrow().as_ref().unwrap().mode(), FindDialogMode::Replace);
        let query = unsafe { GetDlgItem(Some(replace), edt1 as i32).unwrap() };
        let wrong_window = MSG { hwnd: query, message: WM_KEYDOWN, wParam: WPARAM(usize::from(VK_Q.0)), ..MSG::default() };
        assert!(!state.route_find_shortcut(hwnd, &wrong_window));
        assert!(state.close_find_dialog());
        focus();
        send(WM_KEYDOWN, VK_Q.0, true, false, 100);
        let expired = MSG { hwnd, message: WM_KEYDOWN, wParam: WPARAM(usize::from(VK_F.0)),
            lParam: LPARAM(1), time: 700, ..MSG::default() };
        assert!(!state.route_find_shortcut(hwnd, &expired));
        assert!(state.find_prefix.get().is_none());
        assert!(dialog().is_none());
        assert_eq!(state.preview.borrow().document_version(), before);
    });
}

/// G109: body, direct-cell and nested-cell find with next and previous, a single replacement,
/// replace-all, the protected cell refusal and Undo/Redo, through the native find dialog in
/// both formats, with the source file unchanged.
#[test]
#[ignore = "opens an owned find/replace dialog on a private Windows desktop"]
fn g109_scoped_find_and_replace_in_body_and_cells_with_undo_redo_in_both_formats() {
    window_tabs_test::on_test_desktop("G109ScopedFind", g109_scoped_find);
}

fn g109_scoped_find(_: usize) {
    exercise_scoped_find(DocumentFormat::Hwp, "hwp");
    exercise_scoped_find(DocumentFormat::Hwpx, "hwpx");
}

fn exercise_scoped_find(format: DocumentFormat, extension: &str) {
    let scratch = tempfile::tempdir().unwrap();
    let file = scratch.path().join("scoped-search").with_extension(extension);
    let mut editor = open();
    let version = editor.open_document(include_bytes!("../tests/fixtures/nested-cell-search.hwpx")).unwrap();
    let direct = editor.source_locations(version).unwrap().find_map(|source| match source {
        DocumentSourceLocation::Cell(cell @ CellParagraph { column: 2, .. }) => Some(cell),
        _ => None,
    }).unwrap();
    let version = editor.replace_cell_text(ReplaceCellText {
        version, range: CellTextRange { paragraph: direct, bytes: 0..0 }, replacement: "직접한📝",
    }).unwrap().version;
    let direct_caret = editor.cell_caret_rect(version, CellTextPosition { paragraph: direct, byte: 0 }).unwrap();
    let original = editor.encode_document(version, format).unwrap();
    std::fs::write(&file, &original).unwrap();

    let window = Window::create().unwrap();
    let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(window.hwnd, || "G109 scoped find steps".to_owned());
    window.state.enable_document_tabs(window.hwnd).unwrap();
    let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    let key = |key: u16| {
        let mut saved = [0; 256];
        unsafe { GetKeyboardState(&mut saved).unwrap() };
        let mut control = saved;
        control[VK_SHIFT.0 as usize] = 0;
        control[VK_CONTROL.0 as usize] = 0x80;
        unsafe {
            SetKeyboardState(&control).unwrap();
            SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(key.into())), Some(LPARAM(1)));
            SetKeyboardState(&saved).unwrap();
        }
    };
    // Ctrl+F opens the 탐색 pane as in Hangul 2024 (12-06); 찾기 is the Ctrl+Q,F dialog.
    let find = || window.state.open_find_dialog(window.hwnd, FindDialogMode::Find);
    let dialog = || window.state.find_dialog.borrow().as_ref().unwrap().window().unwrap();
    let scope = |scope| {
        let slot = window.state.find_dialog.borrow();
        let dialog = slot.as_ref().unwrap();
        dialog.set_scope(scope);
        assert_eq!(dialog.scope(), scope);
    };
    let command = |control: u32| {
        let hwnd = dialog();
        let button = unsafe { GetDlgItem(Some(hwnd), control as i32) }.unwrap();
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(control as usize)), Some(LPARAM(button.0 as isize))) };
    };
    let highlight = || {
        window.state.paint(window.hwnd);
        let preview = window.state.preview.borrow();
        let fragment = &preview.cell_search_fragments()[0];
        assert_eq!(preview.page().unwrap().index, fragment.page_index);
        assert!(window.state.renderer.borrow().search_highlight_count() > 0);
        (fragment.run, fragment.utf16.clone())
    };
    let text = || window.state.preview.borrow().page().unwrap().text.iter()
        .map(|run| run.text.as_str()).collect::<String>();
    let revision = || window.state.preview.borrow().paragraph_snapshot().unwrap().version;

    for unit in "본문한📝".encode_utf16() {
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
    }
    find();
    scope(FindScope::Body);
    unsafe { SetDlgItemTextW(dialog(), edt1 as i32, w!("본문한📝")).unwrap() };
    command(IDOK.0 as u32);
    assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().anchor, Some(0));
    assert!(window.state.close_find_dialog());
    window.state.open_document_path(window.hwnd, file.clone());
    let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
    let page = window.state.view.get().page(width, height, window.state.preview.borrow().sheet());
    let scale = f64::from(dpi(window.hwnd)) / 96.0;
    let x = ((f64::from(page.left) + (direct_caret.x + 1.0) * f64::from(page.zoom)) * scale).round() as u16
        + window.state.document_client_left(window.hwnd) as u16;
    let y = ((f64::from(page.top) + (direct_caret.y + direct_caret.height / 2.0) * f64::from(page.zoom)) * scale)
        .round() as u16 + window.state.tab_height.get() as u16;
    let point = LPARAM(((y as isize) << 16) | x as isize);
    unsafe {
        SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
        SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
        SendMessageW(window.hwnd, WM_KEYDOWN, Some(WPARAM(VK_F5.0.into())), Some(LPARAM(1)));
    }
    let block = window.state.preview.borrow().cell_view_overlay().1.to_vec();
    assert_eq!(block.len(), 1);

    find();
    scope(FindScope::DirectCells);
    unsafe { SetDlgItemTextW(dialog(), edt1 as i32, w!("직접한📝")).unwrap() };
    command(IDOK.0 as u32);
    assert_eq!(highlight().1, 0..5);
    assert_eq!(window.state.preview.borrow().cell_view_overlay().1, block);
    scope(FindScope::NestedCells);
    unsafe { SetDlgItemTextW(dialog(), edt1 as i32, w!("한")).unwrap() };
    command(IDOK.0 as u32);
    let first = highlight();
    command(IDOK.0 as u32);
    assert_ne!(highlight(), first);
    assert_eq!(window.state.preview.borrow().cell_view_overlay().1, block);

    key(VK_H.0);
    scope(FindScope::NestedCells);
    unsafe {
        SetDlgItemTextW(dialog(), edt1 as i32, w!("한")).unwrap();
        SetDlgItemTextW(dialog(), edt2 as i32, w!("가")).unwrap();
    }
    command(IDOK.0 as u32);
    highlight();
    command(psh1);
    assert!(text().contains("가📝한"), "single replace at the first nested match: {}", text());
    assert!(window.state.preview.borrow().cell_view_overlay().1.is_empty());
    command(psh2);
    assert!(text().contains("가📝가"));
    assert!(text().contains("직접한📝"));
    let before = revision();
    unsafe { SetDlgItemTextW(dialog(), edt1 as i32, w!("보호")).unwrap() };
    command(psh2);
    assert_eq!(revision(), before);
    assert!(text().contains("보호 한"));
    assert!(window.state.close_find_dialog());
    key(VK_Z.0);
    assert!(text().contains("가📝한"));
    window_tabs_test::shortcut(&window.state, window.hwnd, VK_Z.0, true, true);
    assert!(text().contains("가📝가"));

    key(VK_H.0);
    scope(FindScope::DirectCells);
    unsafe {
        SetDlgItemTextW(dialog(), edt1 as i32, w!("직접한📝")).unwrap();
        SetDlgItemTextW(dialog(), edt2 as i32, w!("직접가")).unwrap();
    }
    command(psh2);
    assert!(text().contains("직접가"));
    assert!(text().contains("가📝가"));
    assert_eq!(std::fs::read(file).unwrap(), original);
    println!("{extension}: Ctrl+F/H, native scope selection, exact match draw calls, nested navigation, F5 block coexistence, replacements, protected cell, Undo/Redo");
}
