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
fn native_point_memo_modal_roundtrips_both_formats() {
    on_test_desktop("PointMemo", |desktop| {
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
        assert!(unsafe { SetThreadDesktop(HANDLE(desktop as *mut _)) }.as_bool());
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let hwp = include_bytes!("../tests/fixtures/win32-point-memo.hwp");
        let hwpx = include_bytes!("../tests/fixtures/win32-point-memo.hwpx");
        let command = |menu: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None)
        };
        for (extension, bytes) in [("hwp", hwp.as_slice()), ("hwpx", hwpx.as_slice())] {
            let path = scratch.path().join(format!("memo.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            assert!(state.preview.borrow().body_memo_at_caret().unwrap().is_none());
            for _ in 0..2 {
                window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            let (before, memo) = state.preview.borrow().body_memo_at_caret().unwrap().unwrap();
            let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "가😀".len() };
            assert_eq!(memo.position.byte, at.byte);
            assert_eq!(memo.author, "작성자");
            assert_eq!(memo.text, "원래 메모");
            for (text, accept, changed) in [("취소", false, false), ("", true, false), ("새 메모🙂", true, true)] {
                DRIVER.set(Some((text, accept, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(drive_modal)) }, 0);
                command(MenuCommand::EditBodyMemo);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert!(DRIVER.take().is_none());
                assert_eq!(ORIGINAL.take().as_deref(), Some("원래 메모"));
                assert_eq!(unsafe { GetFocus() }, hwnd);
                let preview = state.preview.borrow();
                let (version, current) = preview.body_memo_at_caret().unwrap().unwrap();
                assert_eq!(preview.body_insertion().unwrap().1, at);
                assert_eq!(version.revision, before.revision + u64::from(changed));
                assert_eq!(current.address, memo.address);
                assert_eq!(current.text, if changed { "새 메모🙂" } else { "원래 메모" });
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            }
            for (undo, value, body) in [(false, "새 메모🙂", "가😀나다"), (true, "원래 메모", "가😀나다")] {
                if undo { command(MenuCommand::Undo); }
                state.preview.borrow_mut().save_file().unwrap();
                let mut editor = jueony_editor_native::open();
                let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                let memos = editor.body_memos(reopened).unwrap();
                assert_eq!(memos.len(), 2);
                assert_eq!((memos[1].text.as_str(), memos[1].author.as_str()), ("다른 메모", "다른 작성자"));
                let restored = &memos[0];
                assert_eq!((restored.address, restored.position, restored.author.as_str()), (memo.address, at, "작성자"));
                assert_eq!(restored.text, value);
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
