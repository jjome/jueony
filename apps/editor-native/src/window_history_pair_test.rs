use super::super::{
    FileCommand, Window, WindowState, window_tabs_test::on_worker_desktop,
};
use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
use jueony_editor_native::{
    CellParagraph, CellTextPosition, DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange,
    document_history::{VersionId, WorkspaceHistory},
    workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceStore},
};
use std::{cell::RefCell, collections::VecDeque, fs, path::PathBuf, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GWLP_USERDATA, GetDlgItem, GetDlgItemTextW, GetWindow,
        GetWindowLongPtrW, GetWindowTextW, IDCANCEL, IDOK, IsWindowVisible, KillTimer,
        LB_GETCOUNT, LB_GETTEXT, LB_SETCURSEL, PostQuitMessage, SW_SHOWNOACTIVATE,
        SendDlgItemMessageW, SendMessageW, SetDlgItemTextW, SetTimer, ShowWindow, WM_COMMAND,
    },
};

enum Step {
    First(Option<String>),
    Second(Option<String>, Option<Switch>),
    Result(String, String),
    Label(String, Option<&'static str>),
    Name(Option<&'static str>, Option<Switch>),
    Current(String),
    CurrentResult(&'static str),
    ListNotice(&'static str),
}

enum Switch {
    Workspace(PathBuf, WorkspaceId),
    Tab,
    LabelRace(PathBuf, WorkspaceId, String, DocumentFormat, VersionId),
}

struct Drive {
    steps: VecDeque<Step>,
    deadline: Instant,
    verified: bool,
}

thread_local! { static DRIVE: RefCell<Option<Drive>> = const { RefCell::new(None) }; }

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }.filter(|popup| *popup != owner);
    let item = DRIVE.with_borrow_mut(|slot| {
        let drive = slot.as_mut()?;
        let step = drive.steps.front()?;
        if let Some(popup) = popup {
            let mut title = [0; 128];
            let count = unsafe { GetWindowTextW(popup, &mut title) } as usize;
            let expected = match step {
                Step::First(_) => "현재 문서의 버전 이력",
                Step::Second(..) => "비교 저장본 선택",
                Step::Result(..) => "두 저장본 비교",
                Step::Label(..) | Step::Current(_) | Step::ListNotice(_) => "현재 문서의 버전 이력",
                Step::Name(..) => "저장 버전에 이름 붙이기",
                Step::CurrentResult(_) => "문서 본문·일반 표 비교",
            };
            if String::from_utf16_lossy(&title[..count]) == expected {
                return drive.steps.pop_front().map(|step| (popup, step));
            }
        }
        if Instant::now() >= drive.deadline {
            unsafe { PostQuitMessage(1) };
        }
        None
    });
    let Some((popup, step)) = item else { return };
    let text = |id| {
        let mut units = [0; 1024];
        let count = unsafe { GetDlgItemTextW(popup, id, &mut units) } as usize;
        String::from_utf16_lossy(&units[..count])
    };
    let select = |name: &str, expected_count: isize| {
        let list = |msg, word, param| unsafe { SendDlgItemMessageW(popup, 100, msg, word, param) }.0;
        let count = list(LB_GETCOUNT, WPARAM(0), LPARAM(0));
        count == expected_count && (0..count as usize).any(|row| {
            let mut units = [0u16; 256];
            let length = list(LB_GETTEXT, WPARAM(row), LPARAM(units.as_mut_ptr() as isize));
            length >= 0 && String::from_utf16_lossy(&units[..length as usize]).ends_with(&format!("    {name}"))
                && list(LB_SETCURSEL, WPARAM(row), LPARAM(0)) == row as isize
        })
    };
    let change = |action| match action {
        None => true,
        Some(Switch::Workspace(path, workspace)) => WorkspaceStore::open(&path).is_ok_and(|mut store| {
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).is_ok()
        }),
        Some(Switch::Tab) => {
            let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
            if let Some(state) = state { state.change_tab_during_test_prompt(owner); }
            state.is_some()
        }
        Some(Switch::LabelRace(path, workspace, document, format, id)) => WorkspaceStore::open(&path).ok()
            .and_then(|mut store| WorkspaceHistory::open_existing(&mut store, workspace).ok().flatten())
            .is_some_and(|history| history.label_version(&document, format, &id, "동시 이름").is_ok()),
    };
    let (command, verified) = match step {
        Step::First(Some(name)) => (102, select(&name, 2)),
        Step::Second(Some(name), action) => (IDOK.0 as usize, change(action) && select(&name, 1)),
        Step::Label(name, status) => (103, status.is_none_or(|status| text(101).contains(status)) && select(&name, 2)),
        Step::Name(Some(name), action) => {
            let units: Vec<_> = name.encode_utf16().chain([0]).collect();
            let entered = unsafe { SetDlgItemTextW(popup, 105, windows::core::PCWSTR(units.as_ptr())) }.is_ok();
            (IDOK.0 as usize, entered && change(action))
        }
        Step::Name(None, _) => (IDCANCEL.0 as usize, true),
        Step::Current(name) => (IDOK.0 as usize, select(&name, 2)),
        Step::CurrentResult(name) => (IDCANCEL.0 as usize, text(109).starts_with(name)),
        Step::ListNotice(notice) => (IDCANCEL.0 as usize, text(101).contains(notice)),
        Step::Result(before, after) => {
            let baseline = text(108);
            let candidate = text(109);
            (IDCANCEL.0 as usize, text(111).contains("기준 저장본") && text(112).contains("비교 저장본")
                && baseline.starts_with(&before) && candidate.starts_with(&after)
                && baseline.contains("2행 1열") && candidate.contains("2행 1열")
                && baseline.contains("빈 셀 텍스트") && candidate.contains("1,450만 원")
                && unsafe { GetDlgItem(Some(popup), 110) }.is_err()
                && unsafe { GetDlgItem(Some(popup), IDOK.0) }.is_err())
        }
        Step::First(None) | Step::Second(None, _) => (IDCANCEL.0 as usize, true),
    };
    DRIVE.with_borrow_mut(|slot| {
        if let Some(drive) = slot { drive.verified &= verified; }
    });
    let command = if verified { command } else { IDCANCEL.0 as usize };
    unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(command)), None) };
}

#[test]
fn history_pane_compares_two_saved_versions_in_both_formats() {
    on_worker_desktop("history_pane_compares_two_saved_versions_in_both_formats", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_path_buf()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
        let workspace_dir = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&workspace_dir).unwrap();
        let mut workspace = |name| match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(id) => id,
            change => panic!("{change:?}"),
        };
        let active = workspace("이력 비교");
        let neighbor = workspace("별도 업무");
        let root = scratch.path().join("work");
        fs::create_dir(&root).unwrap();
        store.set_work_root(active, Some(&root)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        state.toggle_workspace_pane(hwnd);
        let button = unsafe { GetDlgItem(Some(hwnd), 1706) }.unwrap();
        assert!(unsafe { IsWindowVisible(button) }.as_bool());
        let run = |steps| {
            DRIVE.replace(Some(Drive { steps, deadline: Instant::now() + Duration::from_secs(12), verified: true }));
            let timer = unsafe { SetTimer(Some(hwnd), 0x433, 20, Some(drive)) };
            assert_ne!(timer, 0);
            unsafe { SendMessageW(button, BM_CLICK, None, None) };
            unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
            let result = DRIVE.take().unwrap();
            assert!(result.verified && result.steps.is_empty(), "{:?}", state.preview.borrow().notice());
            assert!(!state.file_prompt.get());
        };

        let mut editor = jueony_editor_native::open();
        let paragraph = Paragraph { section: 0, index: 0 };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = root.join("budget").with_extension(extension);
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "예산",
            }).unwrap();
            let split = editor.split_paragraph(version, TextPosition { paragraph, byte: "예산".len() }).unwrap();
            let version = editor.insert_table(split.version, split.caret, 2, 2).unwrap();
            let table = editor.tables(version, split.caret.paragraph).unwrap()[0];
            let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
            fs::write(&path, editor.encode_document(version, format).unwrap()).unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab();
            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
            state.run_file_command(hwnd, FileCommand::Save);
            let saved_before = fs::read(&path).unwrap();
            let reopened = editor.open_document(&saved_before).unwrap();
            let caret = editor.cell_caret_rect(reopened, CellTextPosition { paragraph: cell, byte: 0 }).unwrap();
            let body = editor.caret_rect(reopened, TextPosition { paragraph, byte: 0 }).unwrap();
            {
                let mut preview = state.preview.borrow_mut();
                let _ = preview.begin_text_drag(caret.x, caret.y + caret.height / 2.0);
                for unit in "1,450만 원".encode_utf16() { assert!(preview.committed_unit(unit)); }
                let _ = preview.begin_text_drag(body.x, body.y + body.height / 2.0);
            }
            state.run_file_command(hwnd, FileCommand::Save);
            let saved_after = fs::read(&path).unwrap();
            let document = state.preview.borrow().workspace_history_document_id(&mut store, active).unwrap().unwrap();
            let history = WorkspaceHistory::open_existing(&mut store, active).unwrap().unwrap();
            let versions = history.versions(&document, format).unwrap();
            assert_eq!(versions.len(), 2);
            let name = |bytes| versions.iter().find(|row| history.read_version(&document, format, &row.id)
                .unwrap().as_deref() == Some(bytes)).unwrap().name.clone();
            let before = name(saved_before.as_slice());
            let after = name(saved_after.as_slice());
            let snapshot = || {
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                (snapshot.version, snapshot.paragraph, snapshot.caret)
            };
            let original = snapshot();
            run([Step::First(None)].into());
            assert_eq!(snapshot(), original);
            run([Step::First(Some(before.clone())), Step::Second(None, None)].into());
            assert_eq!(snapshot(), original);
            run([Step::First(Some(before.clone())), Step::Second(Some(after.clone()), None),
                Step::Result(before.clone(), after.clone())].into());
            assert_eq!(snapshot(), original);
            let summary = unsafe { GetDlgItem(Some(hwnd), 1730) }.unwrap();
            let mut summary_text = [0; 1024];
            let size = unsafe { GetWindowTextW(summary, &mut summary_text) } as usize;
            let summary_text = String::from_utf16_lossy(&summary_text[..size]);
            assert!(summary_text.contains(&format!("기준 저장본 · {before}")));
            assert!(summary_text.contains(&format!("비교 저장본 · {after}")));
            assert_eq!(summary_text.matches("2행 1열").count(), 2);
            assert!(unsafe { GetDlgItem(Some(hwnd), 1731) }.is_err());
            assert!(unsafe { GetDlgItem(Some(hwnd), 1732) }.is_err());
            let label = "결재 제출본";
            run([Step::Label(before.clone(), None), Step::Name(None, None), Step::First(None)].into());
            assert!(history.labeled_versions(&document, format).unwrap().is_empty());
            run([Step::Label(before.clone(), None),
                Step::Name(Some(label), Some(Switch::Workspace(workspace_dir.clone(), neighbor)))].into());
            assert!(history.labeled_versions(&document, format).unwrap().is_empty());
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            store.refresh().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
            run([Step::Label(before.clone(), None), Step::Name(Some(label), None),
                Step::Label(after.clone(), Some("이름을 붙였습니다")), Step::Name(Some(label), None),
                Step::Label(label.into(), Some("이미 사용하는 이름")), Step::Name(None, None),
                Step::First(Some(label.into())), Step::Second(Some(after.clone()), None),
                Step::Result(label.into(), after.clone())].into());
            assert_eq!(snapshot(), original);
            let labeled = history.labeled_versions(&document, format).unwrap();
            assert_eq!(labeled.len(), 1);
            assert_eq!(labeled[0].label, label);
            assert_eq!(labeled[0].version, *versions.iter().find(|row| row.name == before).unwrap());
            run([Step::Label(label.into(), None), Step::Name(Some(label), None),
                Step::First(None)].into());
            assert_eq!(history.labeled_versions(&document, format).unwrap().len(), 1);
            run([Step::Current(label.into()), Step::CurrentResult(label)].into());
            assert_eq!(snapshot(), original);
            run([Step::First(Some(label.into())), Step::Second(Some(after.clone()),
                Some(Switch::Workspace(workspace_dir.clone(), neighbor)))].into());
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            assert_eq!(snapshot(), original);
            store.refresh().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
            {
                let mut preview = state.preview.borrow_mut();
                preview.restore_history(false);
                let undone = preview.document_version();
                assert_ne!(undone, original.0);
                preview.restore_history(true);
                assert_ne!(preview.document_version(), undone);
            }
            run([Step::First(Some(label.into())), Step::Second(Some(after.clone()), Some(Switch::Tab))].into());
            assert_ne!(state.active_document_tab(), tab);
            assert!(unsafe { GetDlgItem(Some(hwnd), 1730) }.is_err());
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            state.cycle_document_tab(hwnd, true);
            assert_eq!(state.active_document_tab(), tab);
            let older = versions.iter().find(|row| row.name == before).unwrap();
            run([Step::Label(after.clone(), None), Step::Name(Some("동시 이름"), Some(Switch::LabelRace(
                workspace_dir.clone(), active, document.clone(), format, older.id.clone(),
            ))), Step::ListNotice("이미 사용하는 이름")].into());
            assert_eq!(&history.version_by_label(&document, format, "동시 이름").unwrap().unwrap(), older);
            run([Step::Label(after, None), Step::Name(Some("탭 변경"), Some(Switch::Tab))].into());
            assert_ne!(state.active_document_tab(), tab);
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경"));
            assert!(history.version_by_label(&document, format, "탭 변경").unwrap().is_none());
            assert_eq!(fs::read(&path).unwrap(), saved_after);
            assert_eq!(history.versions(&document, format).unwrap(), versions);
        }
    });
}
