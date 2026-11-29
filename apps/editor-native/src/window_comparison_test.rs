use super::*;
use crate::profile_directory::MACRO_TEST_PROFILE;
use jueony_editor_native::{
    CellParagraph, CellTextRange, DocumentFormat, DocumentSourceLocation, Paragraph, ReplaceCellText,
    TextPosition,
};
use std::{cell::Cell, time::Duration};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_ENABLEDPOPUP, GetDlgItem, GetDlgItemTextW, GetWindow, IDCANCEL, IDOK, KillTimer, LB_GETCOUNT,
    LB_SETCURSEL, PostQuitMessage, SW_SHOWNOACTIVATE, SendDlgItemMessageW, SendMessageW,
    SetTimer, ShowWindow,
};

#[derive(Clone, Copy, Debug)]
enum Decision { Cancel, Jump, JumpSharedText, Stale }

thread_local! {
    pub(super) static PICKER_RESULT: Cell<Option<Option<PathBuf>>> = const { Cell::new(None) };
    static DRIVE: Cell<Option<(Decision, Instant)>> = const { Cell::new(None) };
    static REVIEW: Cell<Option<bool>> = const { Cell::new(None) };
}

unsafe extern "system" fn drive_comparison(owner: HWND, _: u32, _: usize, _: u32) {
    let Some((decision, deadline)) = DRIVE.get() else { return };
    let popup = unsafe {
        GetWindow(owner, GW_ENABLEDPOPUP).ok()
            .filter(|popup| *popup != owner && GetDlgItem(Some(*popup), 108).is_ok())
    };
    let Some(popup) = popup else {
        if Instant::now() >= deadline {
            DRIVE.set(None);
            unsafe { PostQuitMessage(1) };
        }
        return;
    };
    DRIVE.set(None);
    let read = |id| {
        let mut units = [0; 256];
        let len = unsafe { GetDlgItemTextW(popup, id, &mut units) } as usize;
        String::from_utf16_lossy(&units[..len])
    };
    let count = unsafe { SendDlgItemMessageW(popup, 110, LB_GETCOUNT, WPARAM(0), LPARAM(0)) }.0;
    let before = read(108);
    let after = read(109);
    REVIEW.set(Some(count == 1 && before.contains("2행 1열") && after.contains("1,450만 원")
        && (!matches!(decision, Decision::JumpSharedText) || before.contains("1,200만 원"))));
    if matches!(decision, Decision::Stale)
        && let Some(state) = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }
    {
        state.change_tab_during_test_prompt(owner);
    }
    let button = if matches!(decision, Decision::Cancel) { IDCANCEL } else {
        unsafe { SendDlgItemMessageW(popup, 110, LB_SETCURSEL, WPARAM(0), LPARAM(0)) };
        IDOK
    };
    unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(button.0 as usize)), None) };
}

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn compare_body_menu_selects_cell_in_both_formats() {
    // Closing each editor posts WM_QUIT. Use separate modal message queues.
    on_test_desktop("CompareHwp", |_| exercise_comparison(DocumentFormat::Hwp, "hwp", false));
    on_test_desktop("CompareHwpx", |_| exercise_comparison(DocumentFormat::Hwpx, "hwpx", false));
}

#[test]
#[ignore = "requires an isolated Win32 desktop"]
fn compare_body_menu_keeps_shared_text_in_the_changed_cell_owner() {
    on_test_desktop("CompareSharedCellHwp", |_| exercise_comparison(DocumentFormat::Hwp, "hwp", true));
    on_test_desktop("CompareSharedCellHwpx", |_| exercise_comparison(DocumentFormat::Hwpx, "hwpx", true));
}

fn exercise_comparison(format: DocumentFormat, extension: &str, shared_body_text: bool) {
    let scratch = tempfile::tempdir().unwrap();
    MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
    let [before, after] = ["before", "after"].map(|stem| scratch.path().join(stem).with_extension(extension));
    let mut editor = jueony_editor_native::open();
    let blank = editor.create_document().unwrap();
    let first = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
    let (blank, at) = if shared_body_text {
        let with_body = editor.paste_body(blank, first, first, "1,200만 원\n표 위치").unwrap().version;
        (with_body, TextPosition { paragraph: Paragraph { index: 1, ..first.paragraph }, ..first })
    } else {
        (blank, first)
    };
    let original = editor.insert_table(blank, at, 2, 2).unwrap();
    let table = editor.tables(original, at.paragraph).unwrap()[0];
    let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
    let (original, old_cell_text) = if shared_body_text {
        let old_cell_text = "1,200만 원";
        let original = editor.replace_cell_text(ReplaceCellText {
            version: original, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: old_cell_text,
        }).unwrap().version;
        (original, old_cell_text)
    } else {
        (original, "")
    };
    let original_bytes = editor.encode_document(original, format).unwrap();
    let revised = editor.replace_cell_text(ReplaceCellText {
        version: original, range: CellTextRange { paragraph: cell, bytes: 0..old_cell_text.len() }, replacement: "1,450만 원",
    }).unwrap().version;
    if shared_body_text {
        assert_eq!(editor.paragraph(revised, first.paragraph).unwrap(), old_cell_text);
    }
    let revised = editor.encode_document(revised, format).unwrap();
    std::fs::write(&before, &original_bytes).unwrap();
    std::fs::write(&after, &revised).unwrap();

    let window = Window::create().unwrap();
    window.state.enable_document_tabs(window.hwnd).unwrap();
    let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
    let blank_tab = window.state.active_document_tab();
    assert!(window.state.create_document_tab(window.hwnd, Some(before.clone())));
    let source_tab = window.state.active_document_tab();
    let snapshot = || {
        let preview = window.state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        (snapshot.version, snapshot.paragraph, snapshot.caret)
    };
    let base = snapshot();
    let command = |cancel_picker: bool, decision: Option<Decision>| {
        PICKER_RESULT.set(Some((!cancel_picker).then(|| after.clone())));
        DRIVE.set(decision.map(|decision| (decision, Instant::now() + Duration::from_secs(12))));
        REVIEW.set(None);
        let timer = unsafe { SetTimer(Some(window.hwnd), 0x431, 20, Some(drive_comparison)) };
        assert_ne!(timer, 0);
        window.state.run_file_command(window.hwnd, FileCommand::CompareBody);
        unsafe { KillTimer(Some(window.hwnd), timer) }.unwrap();
        assert!(PICKER_RESULT.take().is_none(), "file picker was not reached");
        let notice = window.state.preview.borrow().notice().map(str::to_owned);
        assert_eq!(REVIEW.take(), decision.map(|_| true), "{extension} comparison dialog for {decision:?}, notice: {notice:?}");
        assert!(!window.state.file_prompt.get());
    };
    command(true, None);
    assert_eq!(snapshot(), base);
    command(false, Some(Decision::Cancel));
    assert_eq!(snapshot(), base);
    command(false, Some(if shared_body_text { Decision::JumpSharedText } else { Decision::Jump }));
    assert_eq!(snapshot(), (base.0, DocumentSourceLocation::Cell(cell), 0));
    assert_eq!(window.state.active_document_tab(), source_tab);
    if shared_body_text {
        assert_eq!(window.state.preview.borrow().text_snapshot().unwrap().text, old_cell_text);
        assert_eq!(window.state.preview.borrow_mut().test_read_loop_undo(),
            Err(jueony_editor_native::DocumentError::HistoryUnavailable));
    }
    command(false, Some(Decision::Stale));
    assert_eq!(window.state.active_document_tab(), blank_tab);
    assert!(matches!(snapshot().1, DocumentSourceLocation::Body(_)));
    assert_eq!(std::fs::read(before).unwrap(), original_bytes);
    assert_eq!(std::fs::read(after).unwrap(), revised);
}

thread_local! {
    // The first popup chooses the Git row. The second chooses the current-document destination.
    static HISTORY_DRIVE: Cell<Option<(bool, usize, Instant)>> = const { Cell::new(None) };
    static HISTORY_REVIEW: Cell<Option<isize>> = const { Cell::new(None) };
}

unsafe extern "system" fn drive_history_comparison(owner: HWND, _: u32, _: usize, _: u32) {
    let Some((in_comparison, target, deadline)) = HISTORY_DRIVE.get() else { return };
    let list = if in_comparison { 110 } else { 100 };
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }
        .filter(|popup| *popup != owner && unsafe { GetDlgItem(Some(*popup), list) }.is_ok());
    let Some(popup) = popup else {
        if Instant::now() >= deadline {
            HISTORY_DRIVE.set(None);
            unsafe { PostQuitMessage(1) };
        }
        return;
    };
    let count = unsafe { SendDlgItemMessageW(popup, list, LB_GETCOUNT, WPARAM(0), LPARAM(0)) }.0;
    let index = if in_comparison { target } else { 0 };
    if in_comparison {
        HISTORY_REVIEW.set(Some(count));
        HISTORY_DRIVE.set(None);
    } else {
        HISTORY_DRIVE.set(Some((true, target, deadline)));
    }
    let command = if count > index as isize {
        unsafe { SendDlgItemMessageW(popup, list, LB_SETCURSEL, WPARAM(index), LPARAM(0)) };
        IDOK
    } else { IDCANCEL };
    unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
}

#[test]
fn workspace_history_comparison_jumps_without_editing_or_consuming_undo() {
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore};

    window_tabs_test::on_worker_desktop("workspace_history_comparison_jumps_without_editing_or_consuming_undo", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace {
            name: "비교 업무",
        }).unwrap() else { panic!("workspace") };
        store.set_work_root(workspace, Some(&root)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        for extension in ["hwp", "hwpx"] {
            let format = if extension == "hwp" { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
            let path = root.join("source").with_extension(extension);
            let blank = editor.create_document().unwrap();
            let first = TextPosition { paragraph, byte: 0 };
            let original = editor.paste_body(blank, first, first, "original\n서식 대상 문단").unwrap().version;
            let original = editor.insert_table(original, TextPosition { paragraph, byte: 8 }, 2, 2).unwrap();
            let formatting = editor.source_locations(original).unwrap().find_map(|location| match location {
                DocumentSourceLocation::Body(at) if editor.paragraph(original, at) == Ok("서식 대상 문단") => Some(at),
                _ => None,
            }).expect("separate body location for formatting-only comparison");
            let table = [paragraph, Paragraph { index: 1, ..paragraph }].into_iter()
                .find_map(|anchor| editor.tables(original, anchor).ok()?.first().copied())
                .expect("one table after the body text");
            let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
            editor.save_new_file(original, path.clone()).unwrap();
            editor.save_workspace_document(original, &mut store, workspace, "test-doc", "earlier").unwrap().history.unwrap();
            let historic = std::fs::read(&path).unwrap();
            let revised = editor.replace_cell_text(ReplaceCellText {
                version: original, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "new cell",
            }).unwrap().version;
            let mut geometry = editor.paragraph_geometry(revised, formatting).unwrap();
            geometry.spacing_after = 1200;
            geometry.margin_left = 200;
            geometry.indent = -100;
            let revised = editor.set_paragraph_geometry(revised, formatting, geometry).unwrap();
            editor.save_document(revised).unwrap();
            let source = std::fs::read(&path).unwrap();
            assert_ne!(historic, source);
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab().unwrap();
            let snapshot = || {
                let preview = state.preview.borrow();
                let current = preview.text_snapshot().unwrap();
                (current.version, current.paragraph, current.text.to_owned())
            };
            let initial = snapshot();
            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
            let edited = snapshot();
            assert_ne!(edited.0, initial.0);
            for (index, expected) in [
                (2, DocumentSourceLocation::Body(formatting)),
                (3, DocumentSourceLocation::Body(formatting)),
                (1, DocumentSourceLocation::Cell(cell)),
                (0, DocumentSourceLocation::Body(paragraph)),
            ] {
                HISTORY_DRIVE.set(Some((false, index, Instant::now() + Duration::from_secs(12))));
                HISTORY_REVIEW.set(None);
                let timer = unsafe { SetTimer(Some(hwnd), 0x432, 20, Some(drive_history_comparison)) };
                assert_ne!(timer, 0);
                state.compare_workspace_version(hwnd, &mut store, tab, workspace, "test-doc", format);
                unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
                assert_eq!(HISTORY_REVIEW.take(), Some(4), "{extension}: {:?}", state.preview.borrow().notice());
                assert_eq!(snapshot().0, edited.0);
                assert_eq!(snapshot().1, expected);
                assert_eq!(state.active_document_tab(), Some(tab));
                assert!(state.preview.borrow().has_unsaved_changes());
                assert!(!state.file_prompt.get());
            }
            state.preview.borrow_mut().restore_history(false);
            assert_eq!(snapshot().2, initial.2);
            state.preview.borrow_mut().restore_history(true);
            assert_eq!(snapshot().2, edited.2);
            assert_eq!(std::fs::read(&path).unwrap(), source);
            let history = jueony_editor_native::document_history::WorkspaceHistory::open_existing(&mut store, workspace)
                .unwrap().unwrap();
            assert_eq!(history.read("test-doc", format, "earlier").unwrap().unwrap(), historic);
        }
    });
}

#[test]
fn workspace_pane_opens_history_after_normal_save_in_both_formats() {
    use jueony_editor_native::{CellTextPosition, ReplaceText, TextRange, workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore}};
    use windows::Win32::UI::WindowsAndMessaging::{
        BM_CLICK, GetWindowTextW, IsWindowVisible, SetWindowPos, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOZORDER, WM_TIMER,
    };

    window_tabs_test::on_worker_desktop("workspace_pane_opens_history_after_normal_save_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspace_dir).unwrap();
        let mut add_workspace = |name| {
            let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap()
                else { panic!("workspace") };
            workspace
        };
        let workspace = add_workspace("이력 업무");
        let neighbor = add_workspace("별도 업무");
        let root = scratch.path().join("work");
        let other = scratch.path().join("other");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&other).unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        store.set_work_root(neighbor, Some(&other)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        unsafe { SetWindowPos(hwnd, None, 0, 0, 1400, 900, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER) }.unwrap();
        state.toggle_workspace_pane(hwnd);
        state.toggle_chat_pane(hwnd);
        let transcript = state.chat_pane.transcript_window().expect("chat transcript");
        let read = |window| {
            let mut units = [0; 1024];
            let count = unsafe { GetWindowTextW(window, &mut units) } as usize;
            String::from_utf16_lossy(&units[..count])
        };
        let transcript_text = read(transcript);
        assert!(transcript_text.contains("이력 업무"), "{transcript_text:?}");
        let button = unsafe { GetDlgItem(Some(hwnd), 1706) }.unwrap();
        assert!(unsafe { IsWindowVisible(button) }.as_bool());
        let click = || unsafe { SendMessageW(button, BM_CLICK, None, None) };
        let notice = || state.preview.borrow().notice().unwrap_or_default().to_owned();
        click();
        assert!(notice().contains("문서를 저장한 뒤"));

        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let path = root.join("current").with_extension(extension);
            let blank = editor.create_document().unwrap();
            let body = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "original",
            }).unwrap();
            let source = editor.insert_table(body, TextPosition { paragraph, byte: 8 }, 2, 2).unwrap();
            let table = [paragraph, Paragraph { index: 1, ..paragraph }].into_iter()
                .find_map(|anchor| editor.tables(source, anchor).ok()?.first().copied())
                .expect("one table after the body text");
            let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
            std::fs::write(&path, editor.encode_document(source, format).unwrap()).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab();
            click();
            assert!(notice().contains("저장된 버전 이력이 없습니다"));
            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
            assert!(state.preview.borrow().has_unsaved_changes(), "body edit before save: {}", notice());
            state.run_file_command(hwnd, FileCommand::Save);
            assert!(!state.preview.borrow().has_unsaved_changes(), "ordinary save: {}", notice());
            let saved = std::fs::read(&path).unwrap();
            let id = state.preview.borrow().workspace_history_document_id(&mut store, workspace).unwrap()
                .unwrap_or_else(|| panic!("{extension}: no ID after normal save. Status: {}", notice()));
            let history = jueony_editor_native::document_history::WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
            let versions = history.versions(&id, format).unwrap();
            assert_eq!(versions.len(), 1);
            assert_eq!(history.read_version(&id, format, &versions[0].id).unwrap().unwrap(), saved);

            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: neighbor }).unwrap();
            click();
            assert!(notice().contains("활성 업무의 작업 폴더에 속하지 않습니다"));
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();

            let reopened = editor.open_document(&saved).unwrap();
            let caret = editor.cell_caret_rect(reopened, CellTextPosition { paragraph: cell, byte: 0 }).unwrap();
            let body_caret = editor.caret_rect(reopened, TextPosition { paragraph, byte: 0 }).unwrap();
            {
                let mut preview = state.preview.borrow_mut();
                let _ = preview.begin_text_drag(caret.x, caret.y + caret.height / 2.0);
                assert_eq!(preview.text_snapshot().unwrap().paragraph, DocumentSourceLocation::Cell(cell));
                assert!(preview.committed_unit(u16::from(b'Y')));
                let _ = preview.begin_text_drag(body_caret.x, body_caret.y + body_caret.height / 2.0);
                assert_eq!(preview.text_snapshot().unwrap().paragraph, DocumentSourceLocation::Body(paragraph));
                assert!(preview.committed_unit(u16::from(b'Q')));
            }
            let revision = state.preview.borrow().document_version();
            HISTORY_DRIVE.set(Some((false, 1, Instant::now() + Duration::from_secs(12))));
            HISTORY_REVIEW.set(None);
            let timer = unsafe { SetTimer(Some(hwnd), 0x432, 20, Some(drive_history_comparison)) };
            assert_ne!(timer, 0);
            click();
            unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
            assert_eq!(HISTORY_REVIEW.take(), Some(2), "{extension}: {}", notice());
            let preview = state.preview.borrow();
            let current = preview.text_snapshot().unwrap();
            assert_eq!((current.version, current.paragraph, current.caret), (revision, DocumentSourceLocation::Cell(cell), 0));
            assert!(preview.has_unsaved_changes());
            assert_eq!(state.active_document_tab(), tab);
            assert!(!state.file_prompt.get());
            assert_eq!(std::fs::read(&path).unwrap(), saved);
            drop(preview);

            let summary = unsafe { GetDlgItem(Some(hwnd), 1730) }.unwrap();
            let text = read(summary);
            assert!(unsafe { IsWindowVisible(summary) }.as_bool());
            assert!(text.contains("현재본") && text.contains(&versions[0].name)
                && text.contains("대표 본문 변경") && text.contains("2행 1열"), "{text}");
            assert_eq!(read(transcript), transcript_text);
            let jump = unsafe { GetDlgItem(Some(hwnd), 1731) }.unwrap();
            unsafe { SendMessageW(jump, BM_CLICK, None, None) };
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().paragraph, DocumentSourceLocation::Body(paragraph));
            let jump = unsafe { GetDlgItem(Some(hwnd), 1732) }.unwrap();
            unsafe { SendMessageW(jump, BM_CLICK, None, None) };
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().paragraph, DocumentSourceLocation::Cell(cell));
            if extension == "hwp" {
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace: neighbor }).unwrap();
                unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(super::window_history_summary::SUMMARY_TIMER)), None) };
                assert!(unsafe { GetDlgItem(Some(hwnd), 1730) }.is_err());
                store.refresh().unwrap();
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            } else {
                unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(b'Z' as usize)), Some(LPARAM(1))) };
                assert_ne!(state.preview.borrow().document_version(), revision);
                assert!(unsafe { GetDlgItem(Some(hwnd), 1730) }.is_err());
            }
            assert_eq!(read(transcript), transcript_text);
            assert_eq!(std::fs::read(&path).unwrap(), saved);
        }
    });
}

#[test]
fn history_comparison_highlights_merged_cells_and_keeps_ambiguous_addresses_read_only() {
    use jueony_editor_native::{ReplaceText, TableSpanEdit, TextRange,
        document_history::WorkspaceHistory, workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore}};
    use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GetWindowTextW, SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER};

    window_tabs_test::on_worker_desktop("history_comparison_highlights_merged_cells_and_keeps_ambiguous_addresses_read_only", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace {
            name: "병합 비교",
        }).unwrap() else { panic!("workspace") };
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        store.set_work_root(workspace, Some(&root)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        unsafe { SetWindowPos(hwnd, None, 0, 0, 1400, 900, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER) }.unwrap();
        state.toggle_workspace_pane(hwnd);
        let history_button = unsafe { GetDlgItem(Some(hwnd), 1706) }.unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };
        let mut editor = jueony_editor_native::open();

        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (case, end, multi_page) in [("horizontal", (0, 1), false), ("vertical", (1, 0), false), ("multi", (0, 1), true)] {
                let mut fixture = |text, baseline| {
                    let blank = editor.create_document().unwrap();
                    let prefix = if baseline && !multi_page { "X본문" } else { "본문" };
                    let body = editor.replace_text(ReplaceText {
                        version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: prefix,
                    }).unwrap();
                    let split = editor.split_paragraph(body, TextPosition { paragraph, byte: prefix.len() }).unwrap();
                    let version = editor.insert_table(split.version, split.caret, 2, 2).unwrap();
                    let table = editor.tables(version, split.caret.paragraph).unwrap()[0];
                    let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
                    let version = editor.replace_cell_text(ReplaceCellText {
                        version, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: text,
                    }).unwrap().version;
                    let version = editor.edit_table_span(version, table, TableSpanEdit::Merge { start: (0, 0), end }).unwrap();
                    if multi_page {
                        editor.insert_page_break(version, TextPosition { paragraph, byte: 0 }).unwrap().version
                    } else { version }
                };
                let current = fixture("현재 한글 🙂", false);
                let past = fixture("과거 한글 🙂", true);
                let bytes = editor.encode_document(current, format).unwrap();
                let past_bytes = editor.encode_document(past, format).unwrap();
                let path = root.join(case).with_extension(extension);
                std::fs::write(&path, &bytes).unwrap();
                assert!(state.create_document_tab(hwnd, Some(path.clone())));
                let initial = state.preview.borrow().serialize_for_page_approval_test(format);
                assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
                state.run_file_command(hwnd, FileCommand::Save);
                let saved = std::fs::read(&path).unwrap();
                let document = state.preview.borrow().workspace_history_document_id(&mut store, workspace).unwrap().unwrap();
                let git = WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
                assert_eq!(git.versions(&document, format).unwrap().len(), 1);
                // An exact second Git row. Its timestamp is queried rather than assuming list order.
                let repo = jueony_document_history_gix::WorkspaceHistory::open(
                    (store.directory(), workspace.get().try_into().unwrap())).unwrap();
                let git_format = if extension == "hwp" { jueony_document_history_gix::Format::Hwp }
                    else { jueony_document_history_gix::Format::Hwpx };
                repo.record(&document, git_format, "비교 과거", &past_bytes).unwrap();
                let rows = git.versions(&document, format).unwrap();
                let index = rows.iter().position(|row| row.name == "비교 과거").unwrap();
                MERGED_HISTORY_DRIVE.set(Some((index, !multi_page, false, Instant::now() + Duration::from_secs(12))));
                MERGED_HISTORY_REVIEW.set(false);
                let timer = unsafe { SetTimer(Some(hwnd), 0x438, 20, Some(drive_merged_history)) };
                let version = state.preview.borrow().document_version();
                unsafe { SendMessageW(history_button, BM_CLICK, None, None) };
                unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
                assert!(MERGED_HISTORY_REVIEW.take(), "{extension}/{case}: {:?}", state.preview.borrow().notice());
                assert_eq!(state.preview.borrow().page_count().unwrap() > 1, multi_page, "{extension}/{case}");
                let summary = unsafe { GetDlgItem(Some(hwnd), 1730) }.unwrap();
                let mut units = [0; 1024];
                let count = unsafe { GetWindowTextW(summary, &mut units) } as usize;
                let summary = String::from_utf16_lossy(&units[..count]);
                assert!(summary.contains("1행 1열 시작") && summary.contains("비교 과거"), "{summary}");
                if multi_page {
                    assert!(summary.contains("주소만 표시"));
                    assert!(unsafe { GetDlgItem(Some(hwnd), 1732) }.is_err());
                    assert!(state.preview.borrow().cell_view_overlay().1.is_empty());
                } else {
                    let jump = unsafe { GetDlgItem(Some(hwnd), 1732) }.unwrap();
                    unsafe { SendMessageW(jump, BM_CLICK, None, None) };
                    let preview = state.preview.borrow();
                    let rendered = preview.page().unwrap().merged_cells.iter()
                        .find(|region| (region.row, region.column) == (0, 0)).unwrap();
                    let (caret, block) = preview.cell_view_overlay();
                    assert!(caret.is_none() && block == [rendered.bounds], "{extension}/{case}");
                    assert!(!preview.cell_has_focus());
                    drop(preview);
                    unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(b'Z' as usize)), Some(LPARAM(1))) };
                }
                assert_eq!(state.preview.borrow().document_version(), version);
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert_eq!(std::fs::read(&path).unwrap(), saved);
                state.preview.borrow_mut().restore_history(false);
                let undone = state.preview.borrow().document_version();
                assert_eq!(state.preview.borrow().serialize_for_page_approval_test(format), initial, "{extension}/{case}: Undo");
                state.preview.borrow_mut().restore_history(false);
                assert_eq!(state.preview.borrow().document_version(), undone);
                assert_eq!(std::fs::read(&path).unwrap(), saved);
            }
        }
    });
}

thread_local! {
    static MERGED_HISTORY_DRIVE: Cell<Option<(usize, bool, bool, Instant)>> = const { Cell::new(None) };
    static MERGED_HISTORY_REVIEW: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn drive_merged_history(owner: HWND, _: u32, _: usize, _: u32) {
    let Some((index, movable, review, deadline)) = MERGED_HISTORY_DRIVE.get() else { return };
    let control = if review { 108 } else { 100 };
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }
        .filter(|popup| *popup != owner && unsafe { GetDlgItem(Some(*popup), control) }.is_ok());
    let Some(popup) = popup else {
        if Instant::now() >= deadline { unsafe { PostQuitMessage(1) }; }
        return;
    };
    let command = if review {
        let mut text = [0; 1024];
        let length = unsafe { GetDlgItemTextW(popup, 108, &mut text) } as usize;
        let text = String::from_utf16_lossy(&text[..length]);
        MERGED_HISTORY_REVIEW.set(text.contains("1행 1열 시작") && (movable || text.contains("주소만 표시")));
        MERGED_HISTORY_DRIVE.set(None);
        IDCANCEL
    } else {
        unsafe { SendDlgItemMessageW(popup, 100, LB_SETCURSEL, WPARAM(index), LPARAM(0)) };
        MERGED_HISTORY_DRIVE.set(Some((index, movable, true, deadline)));
        IDOK
    };
    unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
}
