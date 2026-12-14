//! N006: local menus 1937/1933 (and 1932/1843) add and delete a nested table caption on one table,
//! and 1834/1826 change the text of a caption two tables deep.

use super::*;
use super::tests::WORKSPACE;
use crate::window::{Window, dpi, window_tabs_test::on_worker_desktop};
use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
use std::cell::Cell;
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{FindWindowExW, GW_ENABLEDPOPUP, GW_OWNER, GetWindow, GetWindowTextW, IDCANCEL, KillTimer,
        SW_SHOWNOACTIVATE, SendMessageW, SetTimer, SetWindowTextW, ShowWindow, WM_COMMAND, WM_LBUTTONDOWN, WM_LBUTTONUP},
};

// One plain run, as in the existing nested caption fixtures.
const CAPTION: &str = "Nested note";

thread_local! {
    static INPUT: Cell<&'static str> = const { Cell::new("") };
    static APPROVE: Cell<bool> = const { Cell::new(false) };
    static EXPECTED: Cell<&'static str> = const { Cell::new("") };
    static INPUT_SHOWN: Cell<bool> = const { Cell::new(false) };
    static CONFIRMED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let mut title = [0; 64];
    let length = unsafe { GetWindowTextW(dialog, &mut title) };
    let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
    let button = match title.as_str() {
        "중첩 표 위쪽 캡션 추가" | "중첩 표 아래쪽 캡션 추가" => {
            let Ok(edit) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return };
            let text: Vec<_> = INPUT.get().encode_utf16().chain([0]).collect();
            if unsafe { SetWindowTextW(edit, PCWSTR(text.as_ptr())) }.is_err() { return; }
            INPUT_SHOWN.set(true);
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
            return;
        }
        "중첩 표 캡션 추가 확인" | "중첩 표 위쪽 캡션 삭제 확인" | "중첩 표 아래쪽 캡션 삭제 확인" => {
            let mut child = None;
            while let Ok(item) = unsafe { FindWindowExW(Some(dialog), child, w!("Static"), PCWSTR::null()) } {
                let mut text = [0; 1024];
                let size = unsafe { GetWindowTextW(item, &mut text) };
                let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
                if text.contains("부모 셀") && text.contains(EXPECTED.get()) { CONFIRMED.set(true); }
                child = Some(item);
            }
            if APPROVE.get() { IDOK } else { IDCANCEL }
        }
        _ => return,
    };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

#[test]
fn native_n006_creates_and_deletes_bottom_caption_on_one_nested_table() {
    on_worker_desktop("native_n006_creates_and_deletes_bottom_caption_on_one_nested_table", || {
        exercise(NestedVerticalCaption::Bottom, false);
    });
}

#[test]
fn native_n006_creates_and_deletes_top_caption_on_one_nested_table() {
    on_worker_desktop("native_n006_creates_and_deletes_top_caption_on_one_nested_table", || {
        exercise(NestedVerticalCaption::Top, false);
    });
}

#[test]
fn native_n006_creates_and_deletes_bottom_caption_two_tables_deep() {
    on_worker_desktop("native_n006_creates_and_deletes_bottom_caption_two_tables_deep", || {
        exercise(NestedVerticalCaption::Bottom, true);
    });
}

#[test]
fn native_n006_creates_and_deletes_top_caption_two_tables_deep() {
    on_worker_desktop("native_n006_creates_and_deletes_top_caption_two_tables_deep", || {
        exercise(NestedVerticalCaption::Top, true);
    });
}

/// `deep` selects the copy two tables deep in the two-level fixture instead of the depth-one cell.
fn exercise(direction: NestedVerticalCaption, deep: bool) {
    mod fixture {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
    }
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use crate::window::MenuCommand;
    use jueony_editor_native::DocumentFormat;

    let (label, other, create, remove, adding, deleting) = match direction {
        NestedVerticalCaption::Top => ("위쪽", NestedVerticalCaption::Bottom, MenuCommand::CreateNestedTopCaption,
            MenuCommand::DeleteNestedTopCaption, "추가할 위쪽 캡션: Nested note", "삭제할 위쪽 캡션: Nested note"),
        NestedVerticalCaption::Bottom => ("아래쪽", NestedVerticalCaption::Top, MenuCommand::CreateNestedBottomCaption,
            MenuCommand::DeleteNestedBottomCaption, "추가할 아래쪽 캡션: Nested note", "삭제할 아래쪽 캡션: Nested note"),
    };
    assert_eq!((MenuCommand::CreateNestedBottomCaption as u32, MenuCommand::DeleteNestedBottomCaption as u32), (1937, 1933));
    assert_eq!((MenuCommand::CreateNestedTopCaption as u32, MenuCommand::DeleteNestedTopCaption as u32), (1932, 1843));

    let temp = tempfile::tempdir().unwrap();
    let profile = ProfileDirectory::from_local_app_data(temp.path(), ProfileArea::ViewPreferences).unwrap();
    let work = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
    let sources = temp.path().join("sources");
    std::fs::create_dir(&sources).unwrap();
    let mut store = WorkspaceStore::open(&work).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap();
    let owner = store.state().active_workspace().unwrap();
    store.set_work_root(owner, Some(&sources)).unwrap();
    WORKSPACE.set(Some(work.clone()));
    let mut reader = jueony_editor_native::open();
    let window = Window::create().unwrap();
    window.state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
    window.draw_initial_frame().unwrap();

    let select = || {
        let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
        let point = {
            let preview = window.state.preview.borrow();
            // The deep cell is clicked at its start through the resolver's painted caret, as the
            // deep target tests do; the depth-one cell is clicked at the middle of its word.
            let (px, py) = if deep {
                preview.deep_cell_start_point("왼쪽").expect("the copy two tables deep must be painted")
            } else {
                let rect = preview.page().unwrap().text.iter().filter(|run| run.text == "왼쪽")
                    .min_by(|left, right| left.bounds.x.total_cmp(&right.bounds.x)).unwrap().bounds;
                (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
            };
            let view = window.state.view.get().page(width, height, preview.sheet());
            let pixels = f64::from(dpi(window.hwnd)) / 96.0;
            let x = (f64::from(view.left) + px * f64::from(view.zoom)) * pixels
                + f64::from(window.state.document_client_left(window.hwnd));
            let y = (f64::from(view.top) + py * f64::from(view.zoom)) * pixels;
            LPARAM(((y.round() as isize + window.state.tab_height.get() as isize) << 16) | x.round() as isize)
        };
        unsafe {
            SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
            SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
        }
    };
    let stamp = || window.state.preview.borrow().page_with_version().unwrap().0;
    let notice = || window.state.preview.borrow().notice().map(str::to_owned);
    // Sends one menu command while the timer answers the input and confirmation windows.
    let run = |command: MenuCommand, input: &'static str, approve: bool, expected: &'static str| {
        INPUT.set(input);
        APPROVE.set(approve);
        EXPECTED.set(expected);
        INPUT_SHOWN.set(false);
        CONFIRMED.set(false);
        window.state.set_notice(window.hwnd, "이전 작업 안내");
        unsafe {
            assert_ne!(SetTimer(Some(window.hwnd), 6401, 15, Some(drive)), 0);
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
            let _ = KillTimer(Some(window.hwnd), 6401);
        }
        (INPUT_SHOWN.get(), CONFIRMED.get())
    };
    let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };
    let redo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Redo as usize)), None); };

    let seed = reader.open_document(&if deep { fixture::isolated_two_level_nested_table() } else { fixture::isolated_captionless_nested_table() }).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = reader.encode_document(seed, format).unwrap();
        let file = sources.join(format!("captionless-{direction:?}.{ext}"));
        std::fs::write(&file, &bytes).unwrap();
        window.state.open_document_path(window.hwnd, file.clone());
        select();
        let (workspace, thread) = WORKSPACE.with_borrow(|path| {
            let session = WorkspaceSession::existing(path.clone()).unwrap().unwrap();
            let (workspace, thread) = session.active_chat().unwrap();
            (workspace.id(), thread)
        });
        let address = window.state.preview.borrow().capture_nested_caption_target(workspace, thread)
            .unwrap().selected_address().clone();
        let before = stamp();
        let initial = reader.open_document(&bytes).unwrap();
        let initial = reader.page_layout(initial, 0..1).unwrap();
        // Check one saved copy: the caption, the selected cell, and every neighbor run and cell.
        let mut verify = |step: &str, present: bool| {
            let output = temp.path().join(format!("{step}-{direction:?}.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = reader.open_file(output).unwrap();
            let layout = reader.page_layout(reopened, 0..1).unwrap();
            assert_eq!(layout.total_pages, 1, "{step}/{ext}");
            let page = &layout.pages[0];
            assert_eq!(page.text.iter().any(|run| run.text == CAPTION), present, "{step}/{ext}");
            assert_eq!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, direction).ok().as_deref(),
                present.then_some(CAPTION), "{step}/{ext}");
            assert!(reader.inspect_nested_vertical_caption_removal(reopened, 0, &address, other).is_err(), "{step}/{ext}");
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"), "{step}/{ext}");
            let words = |page: &jueony_editor_native::DocumentPage| {
                let mut words: Vec<_> = page.text.iter().map(|run| run.text.clone())
                    .filter(|text| !text.is_empty() && text != CAPTION).collect();
                words.sort();
                words
            };
            let cells = |page: &jueony_editor_native::DocumentPage| {
                page.table_cells.iter().map(|cell| (cell.table, cell.row, cell.column)).collect::<Vec<_>>()
            };
            assert_eq!(words(page), words(&initial.pages[0]), "{step}/{ext}: neighbor text");
            assert_eq!(cells(page), cells(&initial.pages[0]), "{step}/{ext}: neighbor cells");
        };

        // Nothing to delete yet, and an invalid line is refused before the confirmation.
        assert_eq!(run(remove, "", true, deleting), (false, false));
        assert_eq!(notice().as_deref(), Some(format!("저장된 문서에서 삭제할 수 있는 {label} 캡션이 있는 중첩 표의 셀을 선택하세요.").as_str()));
        assert_eq!(run(create, " 앞 공백", true, adding), (true, false));
        assert_eq!(notice().as_deref(), Some("앞뒤 공백 없이 160자 이내 한 줄을 입력하세요."));
        assert_eq!(stamp(), before);

        // Cancel leaves no history. Approval adds one revision.
        assert_eq!(run(create, CAPTION, false, adding), (true, true), "{ext}: add confirmation");
        assert_eq!(stamp(), before);
        undo();
        assert_eq!(stamp(), before, "{ext}: cancelled creation created history");
        assert_eq!(run(create, CAPTION, true, adding), (true, true));
        assert_eq!(notice().as_deref(), Some(format!("중첩 표 {label} 캡션을 추가했습니다. 저장하면 파일에 반영됩니다.").as_str()), "{ext}");
        assert_eq!(stamp().revision, before.revision + 1);
        verify("created", true);
        undo();
        assert_eq!(stamp().revision, before.revision + 2);
        verify("undo-created", false);
        redo();
        assert_eq!(stamp().revision, before.revision + 3);
        verify("redo-created", true);
        assert_eq!(std::fs::read(&file).unwrap(), bytes);

        // The saved copy is reopened in the window, and the same table loses the caption again.
        let created = sources.join(format!("with-caption-{direction:?}.{ext}"));
        window.state.preview.borrow_mut().save_new_file(created.clone()).unwrap();
        let created_bytes = std::fs::read(&created).unwrap();
        window.state.open_document_path(window.hwnd, created.clone());
        select();
        let with_caption = stamp();
        assert_eq!(run(create, CAPTION, true, adding), (false, false), "{ext}: second caption");
        assert_eq!(notice().as_deref(), Some(format!("저장된 문서에서 {label} 캡션을 추가할 중첩 표의 셀을 선택하세요.").as_str()));
        assert_eq!(run(remove, "", false, deleting), (false, true), "{ext}: delete confirmation");
        assert_eq!(stamp(), with_caption);
        undo();
        assert_eq!(stamp(), with_caption, "{ext}: cancelled deletion created history");
        assert_eq!(run(remove, "", true, deleting), (false, true));
        assert_eq!(notice().as_deref(), Some(format!("중첩 표 {label} 캡션을 삭제했습니다.").as_str()), "{ext}");
        assert_eq!(stamp().revision, with_caption.revision + 1);
        verify("deleted", false);
        undo();
        assert_eq!(stamp().revision, with_caption.revision + 2);
        verify("undo-deleted", true);
        assert_eq!(std::fs::read(&created).unwrap(), created_bytes);
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        println!("N006 {direction:?}/{ext}: create, cancel, save, reopen, delete and undo verified");
    }

    let hwnd = window.hwnd;
    drop(window);
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, MSG, PM_NOREMOVE, PeekMessageW, WM_QUIT};
    assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    let mut quit = MSG::default();
    assert!(!unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_NOREMOVE) }.as_bool());
    WORKSPACE.take();
}

unsafe extern "system" fn drive_text(owner: HWND, _: u32, _: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let mut title = [0; 64];
    let length = unsafe { GetWindowTextW(dialog, &mut title) };
    let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
    let button = match title.as_str() {
        "중첩 표 위쪽 캡션 바꾸기" | "중첩 표 아래쪽 캡션 바꾸기" => {
            let Ok(edit) = (unsafe { FindWindowExW(Some(dialog), None, w!("Edit"), PCWSTR::null()) }) else { return };
            let text: Vec<_> = INPUT.get().encode_utf16().chain([0]).collect();
            if unsafe { SetWindowTextW(edit, PCWSTR(text.as_ptr())) }.is_err() { return; }
            INPUT_SHOWN.set(true);
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None); }
            return;
        }
        "중첩 표 캡션 편집 승인" => {
            let mut child = None;
            while let Ok(item) = unsafe { FindWindowExW(Some(dialog), child, w!("Static"), PCWSTR::null()) } {
                let mut text = [0; 1024];
                let size = unsafe { GetWindowTextW(item, &mut text) };
                let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
                // The confirmation names the depth and every owner cell of the deep table.
                if text.contains("중첩 깊이 2") && text.contains("2단계 중첩 표") && text.contains(EXPECTED.get()) {
                    CONFIRMED.set(true);
                }
                child = Some(item);
            }
            if APPROVE.get() { IDOK } else { IDCANCEL }
        }
        _ => return,
    };
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
}

#[test]
fn native_n006_changes_bottom_caption_end_two_tables_deep() {
    on_worker_desktop("native_n006_changes_bottom_caption_end_two_tables_deep", || {
        exercise_text(NestedVerticalCaption::Bottom);
    });
}

#[test]
fn native_n006_replaces_top_caption_two_tables_deep() {
    on_worker_desktop("native_n006_replaces_top_caption_two_tables_deep", || {
        exercise_text(NestedVerticalCaption::Top);
    });
}

/// Menus 1834 and 1826 on a caption stored on the copy two tables deep: the lower caption gains
/// an end letter, and the upper one is replaced by the same letters in another order.
fn exercise_text(direction: NestedVerticalCaption) {
    mod fixture {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/nested_caption_audit_fixture.rs"));
    }
    use crate::profile_directory::{ProfileArea, ProfileDirectory};
    use crate::window::MenuCommand;
    use jueony_editor_native::DocumentFormat;

    const SOURCE: &str = "Nested proof";
    let (label, command, side, replacement, expected) = match direction {
        NestedVerticalCaption::Bottom => ("아래쪽", MenuCommand::ReplaceNestedBottomCaption, "BOTTOM",
            "Nested proofx", "새 캡션: Nested proofx"),
        NestedVerticalCaption::Top => ("위쪽", MenuCommand::ReplaceNestedTopCaption, "TOP",
            "Nested porof", "새 캡션: Nested porof"),
    };
    assert_eq!((MenuCommand::ReplaceNestedTopCaption as u32, MenuCommand::ReplaceNestedBottomCaption as u32), (1826, 1834));

    let temp = tempfile::tempdir().unwrap();
    let profile = ProfileDirectory::from_local_app_data(temp.path(), ProfileArea::ViewPreferences).unwrap();
    let work = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
    let sources = temp.path().join("sources");
    std::fs::create_dir(&sources).unwrap();
    let mut store = WorkspaceStore::open(&work).unwrap();
    store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무".into() }).unwrap();
    let owner = store.state().active_workspace().unwrap();
    store.set_work_root(owner, Some(&sources)).unwrap();
    WORKSPACE.set(Some(work.clone()));
    let mut reader = jueony_editor_native::open();
    let window = Window::create().unwrap();
    window.state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
    window.draw_initial_frame().unwrap();

    // Clicks the start of the "왼쪽" cell of the copy two tables deep, through the resolver's caret.
    let select = || {
        let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
        let point = {
            let preview = window.state.preview.borrow();
            let (px, py) = preview.deep_cell_start_point("왼쪽").expect("the copy two tables deep must be painted");
            let view = window.state.view.get().page(width, height, preview.sheet());
            let pixels = f64::from(dpi(window.hwnd)) / 96.0;
            let x = (f64::from(view.left) + px * f64::from(view.zoom)) * pixels
                + f64::from(window.state.document_client_left(window.hwnd));
            let y = (f64::from(view.top) + py * f64::from(view.zoom)) * pixels;
            LPARAM(((y.round() as isize + window.state.tab_height.get() as isize) << 16) | x.round() as isize)
        };
        unsafe {
            SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
            SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
        }
    };
    let stamp = || window.state.preview.borrow().page_with_version().unwrap().0;
    let notice = || window.state.preview.borrow().notice().map(str::to_owned);
    let run = |input: &'static str, approve: bool| {
        INPUT.set(input);
        APPROVE.set(approve);
        EXPECTED.set(expected);
        INPUT_SHOWN.set(false);
        CONFIRMED.set(false);
        window.state.set_notice(window.hwnd, "이전 작업 안내");
        unsafe {
            assert_ne!(SetTimer(Some(window.hwnd), 6402, 15, Some(drive_text)), 0);
            SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
            let _ = KillTimer(Some(window.hwnd), 6402);
        }
        (INPUT_SHOWN.get(), CONFIRMED.get())
    };
    let undo = || unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); };

    let seed = reader.open_document(&fixture::isolated_two_level_nested_caption(side, SOURCE)).unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let bytes = reader.encode_document(seed, format).unwrap();
        let file = sources.join(format!("deep-caption-{direction:?}.{ext}"));
        std::fs::write(&file, &bytes).unwrap();
        window.state.open_document_path(window.hwnd, file.clone());
        select();
        assert!(window.state.preview.borrow().has_deep_nested_selection(), "{ext}: the click must reach the copy two tables deep");
        let (workspace, thread) = WORKSPACE.with_borrow(|path| {
            let session = WorkspaceSession::existing(path.clone()).unwrap().unwrap();
            let (workspace, thread) = session.active_chat().unwrap();
            (workspace.id(), thread)
        });
        let address = window.state.preview.borrow().capture_nested_caption_target(workspace, thread)
            .unwrap().selected_address().clone();
        assert_eq!(address.path.len(), 3, "{ext}");
        let before = stamp();
        let read = |reader: &jueony_editor_native::Jueony, version| reader
            .read_positioned_nested_caption(version, 0, &address, NestedCaptionDirection::Vertical(direction))
            .map(str::to_owned);
        let mut verify = |step: &str, caption: &str| {
            let output = temp.path().join(format!("text-{step}-{direction:?}.{ext}"));
            window.state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let reopened = reader.open_file(output).unwrap();
            assert_eq!(read(&reader, reopened), Ok(caption.to_owned()), "{step}/{ext}");
            assert_eq!(reader.nested_cell_text(reopened, &address), Ok("왼쪽"), "{step}/{ext}");
        };

        // A declined confirmation leaves no history.
        assert_eq!(run(replacement, false), (true, true), "{ext}: confirmation");
        assert_eq!(notice().as_deref(), Some("캡션 바꾸기를 취소했습니다."), "{ext}");
        assert_eq!(stamp(), before);
        undo();
        assert_eq!(stamp(), before, "{ext}: a declined replacement created history");

        // Approval changes only the deep caption, in one revision that one undo reverts.
        assert_eq!(run(replacement, true), (true, true), "{ext}: approval");
        assert_eq!(notice().as_deref(), Some(format!("중첩 표 {label} 캡션을 바꿨습니다.").as_str()), "{ext}");
        assert_eq!(stamp().revision, before.revision + 1);
        verify("replaced", replacement);
        undo();
        assert_eq!(stamp().revision, before.revision + 2);
        verify("undo-replaced", SOURCE);
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        println!("N006 deep {direction:?}/{ext}: decline, approve, save, reopen and undo verified");
    }

    let hwnd = window.hwnd;
    drop(window);
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, MSG, PM_NOREMOVE, PeekMessageW, WM_QUIT};
    assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    let mut quit = MSG::default();
    assert!(!unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_NOREMOVE) }.as_bool());
    WORKSPACE.take();
}
