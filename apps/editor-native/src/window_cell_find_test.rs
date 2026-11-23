use super::*;
use jueony_editor_native::{CellParagraph, CellTextPosition, CellTextRange, DocumentFormat, DocumentSourceLocation, ReplaceCellText, open};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::Controls::{edt1, edt2, psh1, psh2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, IDOK, SW_SHOWNOACTIVATE, SendMessageW, SetDlgItemTextW};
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
    key(VK_F.0);
    scope(FindScope::Body);
    unsafe { SetDlgItemTextW(dialog(), edt1 as i32, w!("본문한📝")).unwrap() };
    command(IDOK.0 as u32);
    assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().anchor, Some(0));
    assert!(window.state.close_find_dialog());
    window.state.open_document_path(window.hwnd, file.clone());
    let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
    let page = window.state.view.get().page(width, height, window.state.preview.borrow().sheet());
    let scale = f64::from(dpi(window.hwnd)) / 96.0;
    let x = ((f64::from(page.left) + (direct_caret.x + 1.0) * f64::from(page.zoom)) * scale).round() as u16;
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

    key(VK_F.0);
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
    key(VK_Y.0);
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
