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
    on_test_desktop("PointMemo", |desktop| verify_memo_modal(desktop, false));
}

#[test]
fn native_point_memo_delete_roundtrips_both_formats() {
    on_test_desktop("DeletePointMemo", |desktop| verify_memo_modal(desktop, true));
}

#[test]
fn native_point_memo_search_and_navigation_preserve_both_formats() {
    on_test_desktop("NavigatePointMemo", |desktop| {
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
            let path = scratch.path().join(format!("navigate.{extension}"));
            std::fs::write(&path, bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let version = state.preview.borrow().body_insertion().unwrap().0;
            let mut editor = jueony_editor_native::open();
            let source = editor.open_document(bytes).unwrap();
            let memos = editor.body_memos(source).unwrap();
            assert_eq!(memos.len(), 2);
            let verify = |index: usize| {
                let preview = state.preview.borrow();
                let memo = &memos[index];
                assert_eq!(preview.body_memo_at_caret().unwrap(), Some((version, memo.clone())));
                let page = editor.caret_rect(source, memo.position).unwrap().page_index;
                assert_eq!(preview.page().unwrap().index, page);
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert!(!preview.has_unsaved_changes());
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
            };
            assert!(editor.caret_rect(source, memos[0].position).unwrap().page_index
                < editor.caret_rect(source, memos[1].position).unwrap().page_index);
            command(MenuCommand::NextBodyMemo);
            verify(0);
            for (query, accept, expected) in [
                ("다른 작성자", false, 0), ("없는 메모", true, 0),
                ("다른 작성자", true, 1), ("원래 메모", true, 0),
            ] {
                DRIVER.set(Some((query, accept, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(drive_modal)) }, 0);
                command(MenuCommand::FindBodyMemo);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert!(DRIVER.take().is_none());
                assert_eq!(ORIGINAL.take().as_deref(), Some(""));
                verify(expected);
            }
            for (menu, expected) in [
                (MenuCommand::PreviousBodyMemo, 0),
                (MenuCommand::NextBodyMemo, 1),
                (MenuCommand::NextBodyMemo, 1),
                (MenuCommand::PreviousBodyMemo, 0),
                (MenuCommand::Undo, 0),
            ] {
                command(menu);
                verify(expected);
            }
            state.open_document_path(hwnd, path.clone());
            command(MenuCommand::NextBodyMemo);
            assert_eq!(state.preview.borrow().body_memo_at_caret().unwrap().unwrap().1, memos[0]);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);

            for (menu, text, driver) in [
                (MenuCommand::EditBodyMemo, "검색 뒤 편집🙂", drive_modal as unsafe extern "system" fn(HWND, u32, usize, u32)),
                (MenuCommand::DeleteBodyMemo, "", drive_confirmation),
            ] {
                DRIVER.set(Some(("다른 작성자", true, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(drive_modal)) }, 0);
                command(MenuCommand::FindBodyMemo);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert!(DRIVER.take().is_none());
                assert_eq!(ORIGINAL.take().as_deref(), Some(""));
                let before = {
                    let preview = state.preview.borrow();
                    let (version, selected) = preview.body_memo_at_caret().unwrap().unwrap();
                    assert_eq!(selected, memos[1]);
                    assert_eq!(preview.page().unwrap().index, editor.caret_rect(source, selected.position).unwrap().page_index);
                    version
                };
                DRIVER.set(Some((text, true, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(driver)) }, 0);
                command(menu);
                unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
                assert!(DRIVER.take().is_none());
                if menu == MenuCommand::EditBodyMemo {
                    assert_eq!(ORIGINAL.take().as_deref(), Some(memos[1].text.as_str()));
                }
                assert_eq!(unsafe { GetFocus() }, hwnd);
                let (updated, caret) = state.preview.borrow().body_insertion().unwrap();
                assert_eq!((updated.revision, caret), (before.revision + 1, memos[1].position));
                state.preview.borrow_mut().save_file().unwrap();
                let changed = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                let mut expected = memos.clone();
                if menu == MenuCommand::DeleteBodyMemo { expected.pop(); } else { expected[1].text = text.into(); }
                assert_eq!(editor.body_memos(changed).unwrap(), expected);
                command(MenuCommand::Undo);
                state.preview.borrow_mut().save_file().unwrap();
                let restored = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
                assert_eq!(editor.body_memos(restored).unwrap(), memos);
                for memo in &memos {
                    assert_eq!(editor.paragraph(restored, memo.position.paragraph).unwrap(),
                        editor.paragraph(source, memo.position.paragraph).unwrap());
                }
                state.open_document_path(hwnd, path.clone());
            }
        }
    });
}

fn verify_memo_modal(desktop: usize, delete: bool) {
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
        let cases: &[(&str, bool, bool)] = if delete {
            &[("", false, false), ("", true, true)]
        } else {
            &[("취소", false, false), ("", true, false), ("새 메모🙂", true, true)]
        };
        let (menu, driver): (_, unsafe extern "system" fn(HWND, u32, usize, u32)) = if delete {
            (MenuCommand::DeleteBodyMemo, drive_confirmation)
        } else {
            (MenuCommand::EditBodyMemo, drive_modal)
        };
        for &(text, accept, changed) in cases {
            DRIVER.set(Some((text, accept, Instant::now() + std::time::Duration::from_secs(4))));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x356, 25, Some(driver)) }, 0);
            command(menu);
            unsafe { let _ = KillTimer(Some(hwnd), 0x356); }
            assert!(DRIVER.take().is_none());
            if !delete {
                assert_eq!(ORIGINAL.take().as_deref(), Some("원래 메모"));
            }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            let preview = state.preview.borrow();
            let current = preview.body_memo_at_caret().unwrap();
            let (version, caret) = preview.body_insertion().unwrap();
            assert_eq!(caret, at);
            assert_eq!(version.revision, before.revision + u64::from(changed));
            if delete && changed {
                assert!(current.is_none());
            } else {
                let (_, current) = current.unwrap();
                assert_eq!(current.address, memo.address);
                assert_eq!(current.text, if changed { "새 메모🙂" } else { "원래 메모" });
            }
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        for (undo, value, body) in [(false, "새 메모🙂", "가😀나다"), (true, "원래 메모", "가😀나다")] {
            if undo { command(MenuCommand::Undo); }
            state.preview.borrow_mut().save_file().unwrap();
            let mut editor = jueony_editor_native::open();
            let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
            let memos = editor.body_memos(reopened).unwrap();
            let removed = delete && !undo;
            assert_eq!(memos.len(), if removed { 1 } else { 2 });
            let neighbor = memos.last().unwrap();
            assert_eq!((neighbor.text.as_str(), neighbor.author.as_str()), ("다른 메모", "다른 작성자"));
            if !removed {
                let restored = &memos[0];
                assert_eq!((restored.address, restored.position, restored.author.as_str()), (memo.address, at, "작성자"));
                assert_eq!(restored.text, value);
            }
            assert_eq!(editor.paragraph(reopened, at.paragraph).unwrap(), body);
        }
    }
}

unsafe extern "system" fn drive_confirmation(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((_, accept, deadline)) = DRIVER.get() else { return };
    if Instant::now() >= deadline {
        unsafe { PostQuitMessage(1); }
        return;
    }
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    let button = if accept { IDYES } else { IDNO };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner)
        || unsafe { GetDlgItem(Some(dialog), button.0) }.is_err()
    {
        return;
    }
    DRIVER.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
    }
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
