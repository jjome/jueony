use super::{click_table_cell, on_ignored_worker_desktop, on_worker_desktop};
use super::super::Window;
use crate::{document_menu::MenuCommand, profile_directory::MACRO_TEST_PROFILE, text_store::LocatedPendingEdit};
use jueony_editor_native::{CellParagraph, DocumentFormat, DocumentSourceLocation, Paragraph, open};
use std::{cell::Cell, fs, time::{Duration, Instant}};
use windows::{
    Win32::{Foundation::{HWND, LPARAM, WPARAM}, UI::{
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetActiveWindow, SetFocus},
        WindowsAndMessaging::{
            GW_ENABLEDPOPUP, GW_OWNER, GetWindow, GetWindowTextW, IDCANCEL, IDOK, IsChild,
            KillTimer, PostQuitMessage, SW_SHOW, SW_SHOWNOACTIVATE, SendMessageW, SetDlgItemTextW,
            SetTimer, ShowWindow, WM_CHAR, WM_CLOSE, WM_COMMAND,
        },
    }},
    core::PCWSTR,
};

#[derive(Clone, Copy)]
enum TableDecision {
    Accept { rows: &'static str, columns: &'static str, width: &'static str },
    Cancel,
    Close,
}

thread_local! {
    static TABLE_DIALOG: Cell<Option<(TableDecision, Instant)>> = const { Cell::new(None) };
    static TABLE_DIALOG_OWNERSHIP: Cell<Option<(bool, bool, bool)>> = const { Cell::new(None) };
    static TABLE_DIALOG_BEFORE_DECISION: Cell<Option<fn(HWND)>> = const { Cell::new(None) };
}

unsafe extern "system" fn choose_table(owner: HWND, _: u32, _: usize, _: u32) {
    let Some((decision, deadline)) = TABLE_DIALOG.get() else { return };
    if Instant::now() > deadline {
        unsafe { PostQuitMessage(1) };
        return;
    }
    let Some(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }).filter(|popup| *popup != owner) else { return };
    let mut name = [0; 24];
    let length = unsafe { GetWindowTextW(dialog, &mut name) }.max(0) as usize;
    if String::from_utf16_lossy(&name[..length]) != "표 만들기" { return; }
    let _ = TABLE_DIALOG.take();
    let owned = unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner);
    let disabled = !unsafe { IsWindowEnabled(owner) }.as_bool();
    let dialog_focused = unsafe { IsChild(dialog, GetFocus()) }.as_bool();
    TABLE_DIALOG_OWNERSHIP.set(Some((owned, disabled, dialog_focused)));
    if let Some(before_decision) = TABLE_DIALOG_BEFORE_DECISION.take() {
        before_decision(owner);
    }
    if matches!(decision, TableDecision::Close) {
        let _ = unsafe { SendMessageW(dialog, WM_CLOSE, None, None) };
        return;
    }
    let action = if let TableDecision::Accept { rows, columns, width } = decision {
        for (control, text) in [(580, rows), (581, columns), (583, width)] {
            let wide = text.encode_utf16().chain([0]).collect::<Vec<_>>();
            unsafe { SetDlgItemTextW(dialog, control, PCWSTR(wide.as_ptr())) }.unwrap();
        }
        IDOK
    } else {
        IDCANCEL
    };
    let _ = unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(action.0 as usize)), None) };
}

pub(in crate::window) fn drive_table_dialog(
    window: &Window, accepted: bool, before_decision: Option<fn(HWND)>, trigger: impl FnOnce(),
) -> bool {
    let decision = if accepted {
        TableDecision::Accept { rows: "2", columns: "3", width: "80" }
    } else {
        TableDecision::Cancel
    };
    drive_table_dialog_choice(window, decision, before_decision, trigger)
}

pub(in crate::window) fn drive_default_width_table_dialog(
    window: &Window, rows: &'static str, columns: &'static str, trigger: impl FnOnce(),
) -> bool {
    drive_table_dialog_choice(window, TableDecision::Accept { rows, columns, width: "" }, None, trigger)
}

fn drive_table_dialog_choice(
    window: &Window, decision: TableDecision, before_decision: Option<fn(HWND)>, trigger: impl FnOnce(),
) -> bool {
    let hwnd = window.hwnd;
    TABLE_DIALOG_OWNERSHIP.set(None);
    TABLE_DIALOG_BEFORE_DECISION.set(before_decision);
    TABLE_DIALOG.set(Some((decision, Instant::now() + Duration::from_secs(12))));
    let timer = unsafe { SetTimer(Some(hwnd), 781, 20, Some(choose_table)) };
    assert_ne!(timer, 0);
    trigger();
    unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
    let received = TABLE_DIALOG.take().is_none();
    let observer_pending = TABLE_DIALOG_BEFORE_DECISION.take().is_some();
    if received {
        assert!(!observer_pending, "the owned table modal did not run its configured observation");
        assert_eq!(TABLE_DIALOG_OWNERSHIP.take(), Some((true, true, true)),
            "the table modal must own keyboard focus and disable its editor owner");
    }
    received
}

#[test]
fn a031_a032_new_table_and_cell_roundtrip_from_the_win32_menu() {
    on_worker_desktop("a031_a032_new_table_and_cell_roundtrip_from_the_win32_menu", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let seed = scratch.path().join(format!("new.{extension}"));
            {
                let mut preview = state.preview.borrow_mut();
                preview.new_document().unwrap();
                preview.save_new_file(seed.clone()).unwrap();
                preview.open_file(seed.clone()).unwrap();
                assert_eq!(preview.preferred_format(), format);
                state.sync_active_tsf(&mut preview);
            }
            let blank = fs::read(&seed).unwrap();
            let key = |unit: u16| unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(unit))), Some(LPARAM(1))) };
            let command = |menu: MenuCommand| unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(menu as usize)), None) };
            let insert = |accepted| assert!(drive_table_dialog(&window, accepted, None, || { command(MenuCommand::InsertTable); }),
                "the table dialog did not receive a decision");

            for unit in "본문 기준".encode_utf16() { key(unit); }
            // Reach the first line after a natural page boundary.
            for _ in 0..90 {
                key(13);
                if state.preview.borrow().page().unwrap().index == 1 { break; }
                for unit in "다음 줄".encode_utf16() { key(unit); }
            }
            assert_eq!(state.preview.borrow().page().unwrap().index, 1);
            let before = state.preview.borrow().document_version();
            insert(false);
            assert_eq!(state.preview.borrow().document_version(), before);
            assert!(state.preview.borrow().page().unwrap().tables.is_empty());
            insert(true);
            let inserted = state.preview.borrow().document_version();
            assert_eq!(inserted.revision, before.revision + 1);
            let table = {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert_eq!(page.index, 1);
                assert_eq!(page.tables.len(), 1);
                assert_eq!(page.table_cells.len(), 6);
                page.table_cells[0].table
            };
            let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            click_table_cell(&window, 0, 1, false);
            for unit in "이웃".encode_utf16() { key(unit); }
            click_table_cell(&window, 0, 0, false);
            for unit in "셀😀끝".encode_utf16() { key(unit); }
            let current = {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(cell));
                assert_eq!(snapshot.text, "셀😀끝");
                snapshot.version
            };
            let (staged, _) = state.tsf.borrow().as_ref().unwrap().staging_view();
            assert_eq!(String::from_utf16(&staged).unwrap(), "셀😀끝");
            let baseline = scratch.path().join(format!("before.{extension}"));
            state.preview.borrow_mut().save_new_file(baseline.clone()).unwrap();
            let original = fs::read(&baseline).unwrap();
            let replace = |expected, target, bytes| {
                state.preview.borrow_mut().apply_tsf_edit(LocatedPendingEdit {
                    expected, paragraph: DocumentSourceLocation::Cell(target), bytes,
                    replacement: "한".into(), caret: 6, restored_anchor: None,
                });
            };
            replace(inserted, cell, 3..7);
            replace(current, CellParagraph { column: 1, ..cell }, 3..6);
            replace(current, cell, 4..7);
            assert_eq!(state.preview.borrow().document_version(), current);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "셀😀끝");
            replace(current, cell, 3..7);
            let changed = state.preview.borrow().document_version();
            assert_eq!(changed.revision, current.revision + 1);
            {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.text, "셀한끝");
                assert_eq!(snapshot.caret, 6);
                assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(cell));
            }

            let mut reader = open();
            for (menu, phase, expected) in [(MenuCommand::Undo, "undo", "셀😀끝"), (MenuCommand::Redo, "redo", "셀한끝")] {
                command(menu);
                let output = scratch.path().join(format!("{phase}.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let saved = reader.open_file(output).unwrap();
                let layout = reader.page_layout(saved, 0..2).unwrap();
                assert_eq!(layout.total_pages, 2);
                assert!(layout.pages[0].tables.is_empty());
                let page = &layout.pages[1];
                assert_eq!(page.tables.len(), 1);
                assert_eq!(reader.tables(saved, table.anchor).unwrap(), [table]);
                assert_eq!(page.table_cells.len(), 6);
                for row in 0..2 {
                    for column in 0..3 {
                        assert!(page.table_cells.iter().any(|item| item.table == table && item.row == row && item.column == column));
                        let text = match (row, column) { (0, 0) => expected, (0, 1) => "이웃", _ => "" };
                        assert_eq!(reader.cell_paragraph(saved, CellParagraph { row, column, ..cell }).unwrap(), text);
                    }
                }
                assert_eq!(reader.paragraph(saved, Paragraph { section: 0, index: 0 }).unwrap(), "본문 기준");
            }
            assert_eq!(fs::read(baseline).unwrap(), original);
            assert_eq!(fs::read(seed).unwrap(), blank);
            println!("{extension}: modal cancel and 2×3 insert, exact cell replacement, Undo/Redo and page-2 readback");
        }
        MACRO_TEST_PROFILE.take();
    });
}

const MODAL_RETURN_CASE: &str = "n020_insert_table_modal_cancel_and_close_restore_editor_tab_and_caret";

#[test]
#[ignore = "requires an isolated Windows desktop"]
fn n020_insert_table_modal_cancel_and_close_restore_editor_tab_and_caret() {
    on_ignored_worker_desktop(MODAL_RETURN_CASE, || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
        window.draw_initial_frame().unwrap();

        let first = state.active_document_tab().unwrap();
        assert!(state.create_document_tab(hwnd, None));
        let active = state.active_document_tab().unwrap();
        assert_ne!(active, first);
        let _ = unsafe { SetActiveWindow(hwnd) };
        let _ = unsafe { SetFocus(Some(hwnd)) };
        assert_eq!(unsafe { GetFocus() }, hwnd);
        for unit in "합성 기준".encode_utf16() {
            unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(unit))), Some(LPARAM(1))) };
        }
        let snapshot = || {
            let preview = state.preview.borrow();
            let (version, caret) = preview.body_insertion().unwrap();
            let text = preview.text_snapshot().unwrap();
            (version, caret, text.text.to_owned(), text.anchor, preview.has_unsaved_changes())
        };
        let before = snapshot();
        assert_eq!(before.1.byte, "합성 기준".len());
        assert_eq!(before.2, "합성 기준");

        for decision in [TableDecision::Cancel, TableDecision::Close] {
            TABLE_DIALOG_OWNERSHIP.set(None);
            TABLE_DIALOG.set(Some((decision, Instant::now() + Duration::from_secs(12))));
            let timer = unsafe { SetTimer(Some(hwnd), 781, 20, Some(choose_table)) };
            assert_ne!(timer, 0);
            super::command(hwnd, MenuCommand::InsertTable);
            unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
            assert!(TABLE_DIALOG.take().is_none(), "the table modal did not receive a decision");
            assert_eq!(TABLE_DIALOG_OWNERSHIP.take(), Some((true, true, true)),
                "the modal must own keyboard focus and disable its editor owner");
            assert!(unsafe { IsWindowEnabled(hwnd) }.as_bool());
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(state.active_document_tab(), Some(active));
            assert_eq!(snapshot(), before);
            assert!(state.preview.borrow().page().unwrap().tables.is_empty());
        }
        MACRO_TEST_PROFILE.take();
    });
}
