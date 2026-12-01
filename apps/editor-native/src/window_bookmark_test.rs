use super::*;
use jueony_editor_native::{DocumentFormat, DocumentSourceLocation, Paragraph, ReplaceText, TextRange};
use windows::Win32::UI::WindowsAndMessaging::{
    GetDlgItem, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER, IDCANCEL, IDOK, SendMessageW,
};

const ORIGINAL: &str = "처음";
const REPLACEMENT: &str = "고친 이름";

thread_local! {
    static DRIVER: Cell<Option<(bool, Instant)>> = const { Cell::new(None) };
    static OBSERVED: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[test]
fn native_point_bookmark_navigation_and_history_isolate_tabs() {
    super::window_tabs_test::on_worker_desktop("native_point_bookmark_navigation_and_history_isolate_tabs", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(hwnd).unwrap();
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let first = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: "가".len() };
        let second = TextPosition { paragraph: Paragraph { section: 1, index: 0 }, byte: "나".len() };
        let blank = editor.create_document().unwrap();
        let body = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: first.paragraph, bytes: 0..0 }, replacement: "가😀나다끝",
        }).unwrap();
        let split = editor.insert_section_break(body, TextPosition { paragraph: first.paragraph, byte: "가😀".len() }).unwrap();
        let marked = editor.add_body_bookmark(split.version, first, ORIGINAL).unwrap();
        let marked = editor.add_body_bookmark(marked.version, second, REPLACEMENT).unwrap();
        let command = |menu: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None)
        };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("navigate.{extension}"));
            let original = editor.encode_document(marked.version, format).unwrap();
            let source = editor.open_document(&original).unwrap();
            let owners = editor.body_bookmarks(source).unwrap();
            assert_eq!(owners.iter().map(|item| item.position).collect::<Vec<_>>(), [first, second]);
            assert!(editor.caret_rect(source, first).unwrap().page_index < editor.caret_rect(source, second).unwrap().page_index);
            std::fs::write(&path, &original).unwrap();
            state.open_document_path(hwnd, path.clone());
            let tab = state.active_document_tab().unwrap();
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            let version = state.preview.borrow().body_insertion().unwrap().0;
            let check = |index: usize, expected_version| {
                let preview = state.preview.borrow();
                assert_eq!(preview.body_bookmark_at_caret().unwrap(), Some((expected_version, owners[index].clone())));
                assert_eq!(preview.page().unwrap().index, editor.caret_rect(source, owners[index].position).unwrap().page_index);
                assert_eq!(unsafe { GetFocus() }, hwnd);
            };
            command(MenuCommand::NextBodyBookmark);
            check(0, version);
            for apply in [false, true] {
                DRIVER.set(Some((apply, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x355, 25, Some(drive_modal)) }, 0);
                command(MenuCommand::FindBodyBookmark);
                unsafe { let _ = KillTimer(Some(hwnd), 0x355); }
                assert!(DRIVER.take().is_none());
                assert_eq!(OBSERVED.take().as_deref(), Some(""));
                check(usize::from(apply), version);
            }
            command(MenuCommand::NextBodyBookmark);
            check(1, version);
            command(MenuCommand::BackBodyBookmark);
            check(0, version);
            let owner = state.preview.borrow().bookmark_navigation_owner();
            command(MenuCommand::NewTab);
            assert_ne!(state.active_document_tab(), Some(tab));
            assert_eq!(state.preview.borrow_mut().navigate_to_named_bookmark(owner, ORIGINAL), Err(jueony_editor_native::DocumentError::StaleVersion));
            command(MenuCommand::ForwardBodyBookmark);
            window_tabs_test::shortcut(state, hwnd, VK_TAB.0, true, true);
            assert_eq!(state.active_document_tab(), Some(tab));
            check(0, version);
            command(MenuCommand::ForwardBodyBookmark);
            check(1, version);
            command(MenuCommand::PreviousBodyBookmark);
            check(0, version);

            DRIVER.set(Some((true, Instant::now() + std::time::Duration::from_secs(4))));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x355, 25, Some(drive_modal)) }, 0);
            command(MenuCommand::RenameBodyBookmark);
            assert_eq!(OBSERVED.take().as_deref(), Some(ORIGINAL));
            assert!(DRIVER.take().is_none());
            check(0, version);

            DRIVER.set(Some((true, Instant::now() + std::time::Duration::from_secs(4))));
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x355, 25, Some(drive_delete_confirmation)) }, 0);
            command(MenuCommand::DeleteBodyBookmark);
            assert!(DRIVER.take().is_none());
            let deleted = state.preview.borrow().body_insertion().unwrap().0;
            assert_eq!(deleted.revision, version.revision + 1);
            command(MenuCommand::BackBodyBookmark);
            assert!(state.preview.borrow().body_bookmark_at_caret().unwrap().is_none());
            let owner = state.preview.borrow().bookmark_navigation_owner();
            assert_eq!(state.preview.borrow_mut().navigate_to_named_bookmark(owner, ORIGINAL), Ok(false));
            command(MenuCommand::NextBodyBookmark);
            check(1, deleted);
            command(MenuCommand::Undo);
            let restored = state.preview.borrow().body_insertion().unwrap().0;
            assert_eq!(restored.revision, deleted.revision + 1);
            let owner = state.preview.borrow().bookmark_navigation_owner();
            assert_eq!(state.preview.borrow_mut().navigate_to_named_bookmark(owner, ORIGINAL), Ok(true));
            check(0, restored);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            state.preview.borrow_mut().save_file().unwrap();
            let reopened = editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(editor.body_bookmarks(reopened).unwrap(), owners);
            window_tabs_test::shortcut(state, hwnd, VK_TAB.0, true, false);
            assert_ne!(state.active_document_tab(), Some(tab));
            command(MenuCommand::CloseTab);
            assert_eq!(state.active_document_tab(), Some(tab));
        }
    });
}

#[test]
fn native_point_bookmark_rename_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("native_point_bookmark_rename_roundtrips_both_formats", || verify_bookmark_edit(false));
}

#[test]
fn native_point_bookmark_edits_reject_stale_tab_selection_and_document_end() {
    use jueony_editor_native::DocumentError::{InvalidRange, StaleVersion};

    window_tabs_test::on_worker_desktop("native_point_bookmark_edits_reject_stale_tab_selection_and_document_end", || {
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let anchor = Paragraph { section: 0, index: 0 };
        let body = "가😀나다";
        let point = TextPosition { paragraph: anchor, byte: "가😀".len() };
        let blank = editor.create_document().unwrap();
        let text = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: anchor, bytes: 0..0 }, replacement: body,
        }).unwrap();
        let unmarked = [DocumentFormat::Hwp, DocumentFormat::Hwpx]
            .map(|format| editor.encode_document(text, format).unwrap());
        let marked = editor.add_body_bookmark(text, point, ORIGINAL).unwrap();
        for ((format, extension), plain) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")].into_iter().zip(unmarked) {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            state.enable_document_tabs(hwnd).unwrap();
            unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
            let command = |menu: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None)
            };
            let original = editor.encode_document(marked.version, format).unwrap();
            let left = scratch.path().join(format!("left.{extension}"));
            let right = scratch.path().join(format!("right.{extension}"));
            for path in [&left, &right] {
                std::fs::write(path, &original).unwrap();
            }
            state.open_document_path(hwnd, left.clone());
            let first_tab = state.active_document_tab().unwrap();
            let edit_owner = state.preview.borrow().bookmark_navigation_owner();
            let start = state.preview.borrow().body_insertion().unwrap().1;
            command(MenuCommand::NextBodyBookmark);
            let bookmark = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1;
            assert_eq!(bookmark.position, point);
            window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, true);
            {
                let mut preview = state.preview.borrow_mut();
                assert!(preview.text_snapshot().unwrap().anchor.is_some());
                assert_eq!(preview.rename_body_bookmark(edit_owner.clone(), bookmark.clone(), REPLACEMENT), Err(StaleVersion));
                assert_eq!(preview.delete_body_bookmark(edit_owner.clone(), bookmark.clone()), Err(StaleVersion));
            }
            command(MenuCommand::NewTab);
            let second_tab = state.active_document_tab().unwrap();
            assert_ne!(first_tab, second_tab);
            state.open_document_path(hwnd, right.clone());
            // Document IDs come from one process-wide counter, so the other tab's document has
            // its own version; the captured owner must still be refused there.
            let version = {
                let mut preview = state.preview.borrow_mut();
                let (version, position) = preview.body_insertion().unwrap();
                assert_eq!(position, start);
                assert_ne!(version, edit_owner.1);
                assert_eq!(preview.add_body_bookmark(edit_owner.clone(), start, "다른 탭"), Err(StaleVersion));
                version
            };
            command(MenuCommand::NextBodyBookmark);
            {
                let mut preview = state.preview.borrow_mut();
                assert_eq!(preview.body_bookmark_at_caret().unwrap(), Some((version, bookmark.clone())));
                assert_eq!(preview.rename_body_bookmark(edit_owner.clone(), bookmark.clone(), REPLACEMENT), Err(StaleVersion));
                assert_eq!(preview.delete_body_bookmark(edit_owner, bookmark.clone()), Err(StaleVersion));
            }
            assert!(!state.preview.borrow().has_unsaved_changes());
            let end_path = scratch.path().join(format!("end.{extension}"));
            std::fs::write(&end_path, &plain).unwrap();
            state.open_document_path(hwnd, end_path.clone());
            for _ in body.chars() {
                window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            {
                let mut preview = state.preview.borrow_mut();
                let owner = preview.bookmark_navigation_owner();
                let (_, end) = preview.body_insertion().unwrap();
                assert_eq!(end.byte, body.len());
                assert_eq!(preview.add_body_bookmark(owner, end, "문서 끝"), Err(InvalidRange));
                assert!(!preview.has_unsaved_changes());
            }
            assert_eq!(std::fs::read(end_path).unwrap(), plain);
            command(MenuCommand::CloseTab);
            assert_eq!(state.active_document_tab(), Some(first_tab));
            assert!(state.preview.borrow().text_snapshot().unwrap().anchor.is_some());
            assert_eq!(std::fs::read(left).unwrap(), original);
            assert_eq!(std::fs::read(right).unwrap(), original);
        }
    });
}

#[test]
fn native_point_bookmark_delete_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("native_point_bookmark_delete_roundtrips_both_formats", || verify_bookmark_edit(true));
}

#[test]
fn native_point_bookmark_add_roundtrips_both_formats() {
    window_tabs_test::on_worker_desktop("native_point_bookmark_add_roundtrips_both_formats", || {
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let mut editor = jueony_editor_native::open();
        let anchor = Paragraph { section: 0, index: 0 };
        let position = TextPosition { paragraph: anchor, byte: "가😀".len() };
        let body = "가😀나다";
        let blank = editor.create_document().unwrap();
        let source = editor.replace_text(ReplaceText {
            version: blank, range: TextRange { paragraph: anchor, bytes: 0..0 }, replacement: body,
        }).unwrap();
        let command = |menu: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None)
        };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let original = editor.encode_document(source, format).unwrap();
            let path = scratch.path().join(format!("bookmark-add.{extension}"));
            std::fs::write(&path, &original).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe {
                let _ = SetActiveWindow(hwnd);
                let _ = SetFocus(Some(hwnd));
            }
            for _ in 0..2 {
                window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            let before = state.preview.borrow().body_insertion().unwrap();
            let original_owner = state.preview.borrow().bookmark_navigation_owner();
            assert_eq!(before.1, position);
            for apply in [false, true] {
                DRIVER.set(Some((apply, Instant::now() + std::time::Duration::from_secs(4))));
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x355, 25, Some(drive_modal)) }, 0);
                command(MenuCommand::AddBodyBookmark);
                unsafe { let _ = KillTimer(Some(hwnd), 0x355); }
                assert!(DRIVER.take().is_none());
                assert_eq!(OBSERVED.take().as_deref(), Some(""));
                assert_eq!(unsafe { GetFocus() }, hwnd);
                let preview = state.preview.borrow();
                let (updated, caret) = preview.body_insertion().unwrap();
                assert_eq!((updated.revision, caret), (before.0.revision + u64::from(apply), position));
                let target = preview.body_bookmark_at_caret().unwrap();
                assert_eq!(target.as_ref().map(|(_, bookmark)| bookmark.name.as_str()), apply.then_some(REPLACEMENT));
                assert_eq!(std::fs::read(&path).unwrap(), original);
            }
            assert_eq!(state.preview.borrow_mut().add_body_bookmark(original_owner, position, "오래된 확인"),
                Err(jueony_editor_native::DocumentError::StaleVersion));
            let address = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap().1.address;
            for (action, present) in [(None, true), (Some(MenuCommand::Undo), false), (Some(MenuCommand::Redo), true)] {
                if let Some(action) = action { command(action); }
                state.preview.borrow_mut().save_file().unwrap();
                let mut reopened = jueony_editor_native::open();
                let version = reopened.open_document(&std::fs::read(&path).unwrap()).unwrap();
                assert_eq!(reopened.paragraph(version, anchor).unwrap(), body);
                let bookmarks = reopened.body_bookmarks(version).unwrap();
                assert_eq!(bookmarks.len(), usize::from(present));
                if let Some(bookmark) = bookmarks.first() {
                    assert_eq!((bookmark.name.as_str(), bookmark.position, bookmark.address), (REPLACEMENT, position, address));
                }
            }
        }
    });
}

fn verify_bookmark_edit(delete: bool) {
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
    let scratch = tempfile::tempdir().unwrap();
    let mut editor = jueony_editor_native::open();
    let anchor = Paragraph { section: 0, index: 0 };
    let position = TextPosition { paragraph: anchor, byte: "가😀".len() };
    let body = "가😀나다";
    let blank = editor.create_document().unwrap();
    let source = editor.replace_text(ReplaceText {
        version: blank, range: TextRange { paragraph: anchor, bytes: 0..0 }, replacement: "가😀나다이웃 본문",
    }).unwrap();
    let split = editor.split_paragraph(source, TextPosition { paragraph: anchor, byte: body.len() }).unwrap();
    let first = editor.add_body_bookmark(split.version, position, ORIGINAL).unwrap();
    let second = editor.add_body_bookmark(
        first.version, TextPosition { paragraph: split.caret.paragraph, byte: "이".len() }, "인접",
    ).unwrap();
    let command = |menu: MenuCommand| unsafe {
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None)
    };
    for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let original = editor.encode_document(second.version, format).unwrap();
        let path = scratch.path().join(format!("bookmark.{extension}"));
        std::fs::write(&path, &original).unwrap();
        state.open_document_path(hwnd, path.clone());
        unsafe {
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        assert!(state.preview.borrow().body_bookmark_at_caret().unwrap().is_none());
        for _ in 0..2 {
            window_tabs_test::shortcut(state, hwnd, VK_RIGHT.0, false, false);
        }
        let (version, bookmark) = state.preview.borrow().body_bookmark_at_caret().unwrap().unwrap();
        let original_owner = state.preview.borrow().bookmark_navigation_owner();
        assert_eq!((bookmark.name.as_str(), bookmark.position), (ORIGINAL, position));
        for apply in [false, true] {
            DRIVER.set(Some((apply, Instant::now() + std::time::Duration::from_secs(4))));
            let (menu, driver): (_, unsafe extern "system" fn(HWND, u32, usize, u32)) = if delete {
                (MenuCommand::DeleteBodyBookmark, drive_delete_confirmation)
            } else {
                (MenuCommand::RenameBodyBookmark, drive_modal)
            };
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x355, 25, Some(driver)) }, 0);
            command(menu);
            unsafe { let _ = KillTimer(Some(hwnd), 0x355); }
            assert!(DRIVER.take().is_none(), "bookmarked edit dialog did not open");
            if !delete {
                assert_eq!(OBSERVED.take().as_deref(), Some(ORIGINAL));
            }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            let preview = state.preview.borrow();
            let snapshot = preview.text_snapshot().unwrap();
            assert_eq!((snapshot.paragraph, snapshot.caret, snapshot.anchor),
                (DocumentSourceLocation::Body(anchor), position.byte, None));
            assert_eq!(snapshot.version.revision, version.revision + u64::from(apply));
            assert_eq!(std::fs::read(&path).unwrap(), original);
        }
        {
            let mut preview = state.preview.borrow_mut();
            assert_eq!(preview.rename_body_bookmark(original_owner.clone(), bookmark.clone(), ORIGINAL),
                Err(jueony_editor_native::DocumentError::StaleVersion));
            assert_eq!(preview.delete_body_bookmark(original_owner, bookmark.clone()),
                Err(jueony_editor_native::DocumentError::StaleVersion));
        }
        let mut reopened_editor = jueony_editor_native::open();
        let baseline = reopened_editor.open_document(&original).unwrap();
        let neighbor = reopened_editor.body_bookmarks(baseline).unwrap().pop().unwrap();
        assert_eq!(neighbor.name, "인접");
        for (action, applied) in [(None, true), (Some(MenuCommand::Undo), false), (Some(MenuCommand::Redo), true)] {
            if let Some(action) = action { command(action); }
            state.preview.borrow_mut().save_file().unwrap();
            let reopened = reopened_editor.open_document(&std::fs::read(&path).unwrap()).unwrap();
            let bookmarks = reopened_editor.body_bookmarks(reopened).unwrap();
            assert_eq!(bookmarks.last(), Some(&neighbor));
            if delete && applied {
                assert_eq!(bookmarks.len(), 1);
                assert_eq!(bookmarks[0].name, "인접");
            } else {
                assert_eq!(bookmarks.len(), 2);
                let expected = if applied { REPLACEMENT } else { ORIGINAL };
                assert_eq!((bookmarks[0].address, bookmarks[0].position, bookmarks[0].name.as_str()),
                    (bookmark.address, position, expected));
                assert_eq!(bookmarks[1].name, "인접");
            }
            assert_eq!(reopened_editor.paragraph(reopened, anchor).unwrap(), body);
        }
    }
}

unsafe extern "system" fn drive_delete_confirmation(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some((apply, deadline)) = DRIVER.get() else { return };
    if Instant::now() >= deadline {
        unsafe { PostQuitMessage(1); }
        return;
    }
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    let button = if apply { IDYES } else { IDNO };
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
    let Some((apply, deadline)) = DRIVER.get() else { return };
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
    let len = unsafe { GetWindowTextW(field, &mut text) } as usize;
    OBSERVED.set(Some(String::from_utf16_lossy(&text[..len])));
    DRIVER.set(None);
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        // Type through the real edit control even when the user cancels.
        SendMessageW(field, 0x00b1, Some(WPARAM(0)), Some(LPARAM(-1))); // EM_SETSEL
        for unit in REPLACEMENT.encode_utf16() {
            SendMessageW(field, WM_CHAR, Some(WPARAM(unit.into())), None);
        }
        let button = if apply { IDOK } else { IDCANCEL };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None);
    }
}
