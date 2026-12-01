use super::super::super::{Window, window_tabs_test::on_worker_desktop};
use crate::{profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory},
    workspace_dialog::document_history::{OPEN_VERSION_COPY, RESTORE_VERSION}};
use jueony_editor_native::{
    DocumentFormat, Paragraph, ReplaceText, TextRange, document_history::WorkspaceHistory,
    workspaces::{FolderRelativePath, WorkspaceChange, WorkspaceCommand, WorkspaceId, WorkspaceMutations, WorkspaceStore},
};
use std::{cell::RefCell, fs, path::{Path, PathBuf}, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetDlgItemTextW, GetWindow, GetWindowTextW, IDCANCEL, IDOK,
        KillTimer, LB_SETCURSEL, PostQuitMessage, SW_SHOWNOACTIVATE, SendDlgItemMessageW,
        SendMessageW, SetTimer, ShowWindow, WM_COMMAND,
    },
};

#[derive(Clone, Copy)]
enum Action { OpenCopy, Cancel, Lock, Restore }

struct Driver {
    profile: PathBuf,
    workspace: WorkspaceId,
    relative: FolderRelativePath,
    action: Action,
    stage: u8,
    deadline: Instant,
}

thread_local! { static DRIVER: RefCell<Option<Driver>> = const { RefCell::new(None) }; }

unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
    if DRIVER.with_borrow(|driver| driver.as_ref().is_some_and(|driver| Instant::now() > driver.deadline)) {
        unsafe { PostQuitMessage(1) };
        return;
    }
    let Some(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }).filter(|popup| *popup != owner) else { return };
    let mut title = [0; 128];
    let count = unsafe { GetWindowTextW(popup, &mut title) }.max(0) as usize;
    let title = String::from_utf16_lossy(&title[..count]);
    // Release the driver borrow before sending a command that can process messages.
    let command = DRIVER.with_borrow_mut(|driver| {
        let driver = driver.as_mut()?;
        match (driver.stage, title.as_str()) {
            (0, "현재 문서의 버전 이력") => {
                // Row 1 is the earlier of the two seeded saves.
                let row = unsafe { SendDlgItemMessageW(popup, 100, LB_SETCURSEL, WPARAM(1), LPARAM(0)) };
                if row.0 != 1 { return None; }
                if matches!(driver.action, Action::OpenCopy) {
                    driver.stage = 2;
                    Some(i32::from(OPEN_VERSION_COPY))
                } else if matches!(driver.action, Action::Lock | Action::Restore) {
                    driver.stage = 3;
                    Some(IDOK.0)
                } else {
                    driver.stage = 1;
                    Some(i32::from(RESTORE_VERSION))
                }
            }
            (3, "문서 본문·일반 표 비교") => {
                let mut after = [0u16; 1024];
                let size = unsafe { GetDlgItemTextW(popup, 109, &mut after) } as usize;
                let after = String::from_utf16_lossy(&after[..size]);
                if !after.starts_with("복원 대상") || !after.contains("과거🙂") {
                    return None;
                }
                if unsafe { GetDlgItem(Some(popup), 1605) }.is_err() {
                    return None;
                }
                driver.stage = 1;
                Some(1605)
            }
            (1, "저장본 복원") => {
                if matches!(driver.action, Action::Lock) {
                    let locked = WorkspaceStore::open(&driver.profile).ok().is_some_and(|store| {
                        store.state().workspace(driver.workspace).and_then(|workspace| workspace.work_root())
                            .and_then(|root| WorkspaceMutations::for_workspace(root, store.directory(), driver.workspace).ok())
                            .is_some_and(|policy| policy.protect_file(&driver.relative, true).is_ok())
                    });
                    if !locked { return None; }
                }
                driver.stage = 2;
                Some(if matches!(driver.action, Action::Cancel) { IDCANCEL.0 } else { IDOK.0 })
            }
            _ => None,
        }
    });
    if let Some(id) = command {
        if let Ok(button) = unsafe { GetDlgItem(Some(popup), id) } {
            let _ = unsafe { SendMessageW(button, BM_CLICK, None, None) };
        } else {
            let _ = unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(id as usize)), None) };
        }
    }
}

#[test]
fn history_picker_restores_both_formats_and_rechecks_late_protection() {
    on_worker_desktop("history_picker_restores_both_formats_and_rechecks_late_protection", || {
        let scratch = tempfile::tempdir().unwrap();
        MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let root = scratch.path().join("work");
        fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "복원" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(&root)).unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        state.toggle_workspace_pane(hwnd);
        let history_button = unsafe { GetDlgItem(Some(hwnd), 1706) }.unwrap();
        let paragraph = Paragraph { section: 0, index: 0 };

        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let filename = format!("source.{extension}");
            let path = root.join(&filename);
            let relative = FolderRelativePath::parse(Path::new(&filename)).unwrap();
            let mut seed = jueony_editor_native::open();
            let blank = seed.create_document().unwrap();
            let old = seed.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "과거🙂",
            }).unwrap();
            seed.save_document_with_automatic_history(old, Some(path.clone()), &mut store, workspace).unwrap().1.unwrap();
            let original = fs::read(&path).unwrap();
            let newer = seed.replace_text(ReplaceText {
                version: old, range: TextRange { paragraph, bytes: 0.."과거🙂".len() }, replacement: "현재",
            }).unwrap();
            // Ensure distinct history timestamps for the picker order.
            std::thread::sleep(Duration::from_millis(20));
            seed.save_document_with_automatic_history(newer, None, &mut store, workspace).unwrap().1.unwrap();
            let current = fs::read(&path).unwrap();
            let document = seed.workspace_history_document_id(newer, &mut store, workspace).unwrap().unwrap();
            let history = WorkspaceHistory::open_existing(&mut store, workspace).unwrap().unwrap();
            let versions = history.versions(&document, format).unwrap();
            history.label_version(&document, format, &versions[1].id, "복원 대상").unwrap();
            assert!(state.create_document_tab(hwnd, Some(path.clone())));
            let tab = state.active_document_tab();
            assert!(state.preview.borrow_mut().committed_unit(u16::from(b'X')));
            let active = state.preview.borrow().document_version();

            for action in [Action::OpenCopy, Action::Cancel, Action::Lock, Action::Restore] {
                DRIVER.set(Some(Driver { profile: profile.clone(), workspace, relative: relative.clone(),
                    action, stage: 0, deadline: Instant::now() + Duration::from_secs(12) }));
                let timer = unsafe { SetTimer(Some(hwnd), 771, 30, Some(drive)) };
                assert_ne!(timer, 0);
                let _ = unsafe { SendMessageW(history_button, BM_CLICK, None, None) };
                let _ = unsafe { KillTimer(Some(hwnd), timer) };
                assert_eq!(DRIVER.take().unwrap().stage, 2);
                if matches!(action, Action::OpenCopy) {
                    assert_ne!(state.active_document_tab(), tab);
                    {
                        let copy = state.preview.borrow();
                        assert_eq!(copy.text_snapshot().unwrap().text, "과거🙂");
                        assert_eq!(copy.preferred_format(), format);
                        assert!(copy.file_path().is_none());
                        assert!(copy.dirty_version().is_some());
                    }
                    state.cycle_document_tab(hwnd, true);
                }
                assert_eq!(state.active_document_tab(), tab);
                if matches!(action, Action::Restore) { break; }
                assert_eq!(state.preview.borrow().document_version(), active);
                assert!(state.preview.borrow().dirty_version().is_some());
                assert_eq!(fs::read(&path).unwrap(), current);
                assert_eq!(history.versions(&document, format).unwrap().len(), 2);
                if matches!(action, Action::Lock) {
                    let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
                    WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap()
                        .protect_file(&relative, false).unwrap();
                }
            }
            let preview = state.preview.borrow();
            assert_ne!(preview.document_version(), active);
            assert!(preview.dirty_version().is_none());
            assert_eq!(preview.text_snapshot().unwrap().caret, 0);
            assert_eq!(fs::read(&path).unwrap(), original);
            let versions = history.versions(&document, format).unwrap();
            assert_eq!(versions.len(), 3);
            let restored = versions.iter().find(|version| version.name.starts_with("restore-")).unwrap();
            assert_eq!(history.read_version(&document, format, &restored.id).unwrap().unwrap(), original);
            println!("{format:?}: actual picker, confirmation cancel, current comparison, late lock, same-tab restore and history");
        }
        MACRO_TEST_PROFILE.take();
    });
}
