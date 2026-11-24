use super::*;
use jueony_editor_native::Paragraph;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::WindowsAndMessaging::{
    GetDlgItem, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK, SendMessageW,
};

thread_local! {
    static DRIVER: Cell<Option<(&'static str, bool, Instant)>> = const { Cell::new(None) };
    static ORIGINAL: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[test]
fn native_body_input_field_modal_roundtrips_both_formats() {
    on_test_desktop("BodyInputField", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let hwp = include_bytes!("../tests/fixtures/win32-input-field.hwp");
        let hwpx = include_bytes!("../tests/fixtures/win32-input-field.hwpx");
        let command = |menu: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None)
        };
        for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", hwpx.as_slice())] {
            let path = scratch.path().join(format!("field.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            assert!(state.preview.borrow().input_field_at_caret().unwrap().is_none());
            for _ in 0..2 {
                window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            let (before, field) = state.preview.borrow().input_field_at_caret().unwrap().unwrap();
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "가😀".len() };
            assert_eq!(field.range.bytes.start, at.byte);
            assert_eq!(field.name.as_deref(), Some("신청자"));
            assert_eq!(field.value, "기존");
            for (text, accept, changed) in [("취소", false, false), ("\u{fffc}", true, false), ("새🙂", true, true)] {
                DRIVER.set(Some((text, accept, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(drive_modal)) }, 0);
                command(MenuCommand::EditBodyInputField);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert!(DRIVER.take().is_none());
                assert_eq!(ORIGINAL.take().as_deref(), Some("기존"));
                assert_eq!(unsafe { GetFocus() }, hwnd);
                let preview = state.preview.borrow();
                let (version, current) = preview.input_field_at_caret().unwrap().unwrap();
                assert_eq!(preview.body_insertion().unwrap().1, at);
                assert_eq!(version.revision, before.revision + u64::from(changed));
                assert_eq!(current.address, field.address);
                assert_eq!(current.value, if changed { "새🙂" } else { "기존" });
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
            for (undo, value, body) in [(false, "새🙂", "가😀새🙂나다"), (true, "기존", "가😀기존나다")] {
                if undo { command(MenuCommand::Undo); }
                state.preview.borrow_mut().save_file().unwrap();
                let mut editor = jueony_editor_native::open();
                let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                let restored = editor.body_fields(reopened).unwrap().pop().unwrap();
                assert_eq!((restored.address, restored.name), (field.address, field.name.clone()));
                assert_eq!(restored.value, value);
                assert_eq!(editor.paragraph(reopened, at.paragraph).unwrap(), body);
            }
        }
    });
}

unsafe extern "system" fn drive_modal(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((value, accept, deadline)) = DRIVER.get() else { return };
    if Instant::now() >= deadline {
        unsafe { PostQuitMessage(1); }
        return;
    }
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) {
        return;
    }
    let Ok(field) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
    let mut text = [0u16; 64];
    let length = unsafe { GetWindowTextW(field, &mut text) } as usize;
    ORIGINAL.set(Some(String::from_utf16_lossy(&text[..length])));
    DRIVER.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(field, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        for unit in value.encode_utf16() {
            SendMessageW(field, WM_CHAR, Some(WPARAM(unit.into())), None);
        }
        let button = if accept { IDOK } else { IDCANCEL };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
    }
}
