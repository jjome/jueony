//! Keeps the saved documents open in this window's tabs for the active
//! workspace and reopens them on request (업무 → 이전에 열었던 문서 다시 열기).
//!
//! Only documents opened from a file under the active workspace are listed.
//! Unsaved changes are kept by automatic recovery, so reopening reads each
//! file as it is on disk.

use std::{cell::Cell, path::Path};

use super::{HWND, ProfileArea, WindowState};
use crate::document_tabs::DocumentTabId;
use jueony_editor_native::workspaces::{MAX_OPEN_TABS, OpenTabList, OpenTabStore, WorkspaceId};

thread_local! {
    /// Tab changes made while reopening are recorded once, at the end.
    static REOPENING: Cell<bool> = const { Cell::new(false) };
}

impl WindowState {
    fn open_tabs_store(&self) -> Option<(OpenTabStore, WorkspaceId)> {
        let profile = self.view_profile.try_borrow().ok()?.clone()?;
        let directory = profile.with_area(ProfileArea::Workspaces).existing().ok().flatten()?;
        let workspace = crate::workspace_session::WorkspaceSession::store_at(&directory).ok()?.state().active_workspace()?;
        Some((crate::workspace_session::WorkspaceSession::open_tab_store_at(&directory, workspace).ok()?, workspace))
    }

    /// Saved documents of `workspace` in tab order, and the active one.
    fn open_tab_list(&self, workspace: WorkspaceId) -> Option<OpenTabList> {
        let tabs = self.tabs.try_borrow().ok()?;
        let tabs = tabs.as_ref()?;
        let active_binding = self.document_view.try_borrow().ok()?;
        let active = tabs.session.active();
        let mut list = OpenTabList::default();
        for entry in tabs.session.entries() {
            let binding = if entry.id == active {
                active_binding.as_ref()
            } else {
                tabs.session.parked_document(entry.id).and_then(|document| document.document_view.as_ref())
            };
            let Some(path) = binding.and_then(|binding| binding.tab_entry(workspace)) else { continue };
            if list.documents.len() == MAX_OPEN_TABS || list.documents.iter().any(|known| known == path) {
                continue;
            }
            if entry.id == active {
                list.active = Some(list.documents.len());
            }
            list.documents.push(path.to_path_buf());
        }
        Some(list)
    }

    fn tab_for_document(&self, workspace: WorkspaceId, path: &Path) -> Option<DocumentTabId> {
        let tabs = self.tabs.try_borrow().ok()?;
        let tabs = tabs.as_ref()?;
        let active_binding = self.document_view.try_borrow().ok()?;
        let active = tabs.session.active();
        tabs.session.entries().iter().find(|entry| {
            let binding = if entry.id == active {
                active_binding.as_ref()
            } else {
                tabs.session.parked_document(entry.id).and_then(|document| document.document_view.as_ref())
            };
            binding.and_then(|binding| binding.tab_entry(workspace)) == Some(path)
        }).map(|entry| entry.id)
    }

    /// Records the current tabs of the active workspace. Failures are silent:
    /// the list is a convenience and never blocks a tab change.
    pub(super) fn persist_open_tabs(&self) {
        if REOPENING.get() {
            return;
        }
        let Some((store, workspace)) = self.open_tabs_store() else { return };
        let Some(list) = self.open_tab_list(workspace) else { return };
        let _ = store.save(&list);
    }

    pub(super) fn reopen_previous_tabs(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let Some((store, workspace)) = self.open_tabs_store() else {
            return self.set_notice(hwnd, "업무를 선택한 뒤 이전에 열었던 문서를 다시 여세요.");
        };
        let list = match store.load() {
            Ok(Some(list)) if !list.documents.is_empty() => list,
            Ok(_) => return self.set_notice(hwnd, "이 업무에는 다시 열 문서 기록이 없습니다."),
            Err(error) => return self.set_notice(hwnd, error.to_string()),
        };
        let already_open = self.open_tab_list(workspace).unwrap_or_default();
        REOPENING.set(true);
        let (mut opened, mut skipped) = (0usize, 0usize);
        for path in &list.documents {
            if already_open.documents.contains(path) {
                continue;
            }
            if path.is_file() && self.create_document_tab(hwnd, Some(path.clone())) {
                opened += 1;
            } else {
                skipped += 1;
            }
        }
        let active = list.active.and_then(|index| list.documents.get(index))
            .and_then(|path| self.tab_for_document(workspace, path));
        if let Some(id) = active {
            let _ = self.activate_document_tab(hwnd, id);
        }
        REOPENING.set(false);
        self.persist_open_tabs();
        self.set_notice(hwnd, if skipped == 0 {
            format!("이전에 열었던 문서 {opened}개를 다시 열었습니다.")
        } else {
            format!("이전에 열었던 문서 {opened}개를 다시 열었습니다. 찾을 수 없거나 열 수 없는 문서 {skipped}개는 건너뛰었습니다.")
        });
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod win32_tests {
    use super::*;
    use crate::document_menu::MenuCommand;
    use crate::profile_directory::ProfileDirectory;
    use crate::window::{Window, window_tabs_test::on_worker_desktop};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use std::path::PathBuf;
    use windows::Win32::{
        Foundation::WPARAM,
        UI::WindowsAndMessaging::{IsWindow, SW_SHOW, SendMessageW, ShowWindow, WM_CLOSE, WM_COMMAND},
    };

    const ROOT: &str = "JUEONY_R14_OPEN_TABS_ROOT";
    const PREFIX: &str = "r14-open-tabs-";
    const PROBE: &str = "window::window_open_tabs::win32_tests::r14_open_tabs_restart_probe";

    fn workspace_directory(root: &Path) -> PathBuf {
        ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap()
            .with_area(ProfileArea::Workspaces).ensure().unwrap()
    }

    fn workspaces(root: &Path) -> (WorkspaceId, WorkspaceId) {
        let store = WorkspaceStore::open(&workspace_directory(root)).unwrap();
        let mut ids = store.state().workspaces().iter().map(|workspace| workspace.id());
        (ids.next().unwrap(), ids.next().unwrap())
    }

    fn documents(root: &Path) -> [PathBuf; 2] {
        [root.join("첫 문서.hwp"), root.join("둘째 문서.hwpx")]
    }

    /// The saved documents of one workspace's tabs are recorded as tabs
    /// change, reopen in a new process with the same active tab, and stay out
    /// of another workspace, which has nothing to reopen.
    #[test]
    fn r14_open_tabs_are_recorded_per_workspace_and_reopen_in_a_new_process() {
        on_worker_desktop("r14_open_tabs_are_recorded_per_workspace_and_reopen_in_a_new_process", || {
            let root = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
            let directory = workspace_directory(root.path());
            let mut store = WorkspaceStore::open(&directory).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "탭 기록 업무" }).unwrap();
            let first = store.state().active_workspace().unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
            let other = store.state().active_workspace().unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
            drop(store);
            assert_eq!(workspaces(root.path()), (first, other));
            let [one, two] = documents(root.path());
            std::fs::write(&one, include_bytes!("../tests/fixtures/win32-body-footnote.hwp")).unwrap();
            std::fs::write(&two, include_bytes!("../tests/fixtures/win32-body-footnote.hwpx")).unwrap();

            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap());
            unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
            state.open_document_path(hwnd, one.clone());
            assert!(state.create_document_tab(hwnd, Some(two.clone())));
            let tab = state.tab_for_document(first, &one).unwrap();
            assert!(state.activate_document_tab(hwnd, tab).is_ok());
            let expected = OpenTabList { documents: vec![one.clone(), two.clone()], active: Some(0) };
            assert_eq!(state.open_tab_list(first), Some(expected.clone()));
            let record = OpenTabStore::open(&directory, first).unwrap();
            assert_eq!(record.load().unwrap(), Some(expected.clone()), "tab changes are recorded");
            assert_eq!(OpenTabStore::open(&directory, other).unwrap().load().unwrap(), None);
            unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
            assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
            drop(window);

            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", PROBE, "--nocapture"]).env(ROOT, root.path()).output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            let stderr = String::from_utf8_lossy(&child.stderr);
            assert!(child.status.success() && stdout.contains("1 passed")
                && stderr.contains("reopened 2 documents; the other workspace had none"), "{stdout} {stderr}");
            assert_eq!(record.load().unwrap(), Some(expected));
            assert_eq!(OpenTabStore::open(&directory, other).unwrap().load().unwrap(), None);
            assert_eq!(std::fs::read(&one).unwrap(), include_bytes!("../tests/fixtures/win32-body-footnote.hwp"));
        });
    }

    #[test]
    fn r14_open_tabs_restart_probe() {
        if std::env::var_os(ROOT).is_none() { return }
        // The worker desktop takes a plain function, so the closure reads the root itself.
        on_worker_desktop(PROBE, || {
            let root = PathBuf::from(std::env::var_os(ROOT).unwrap()).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(PREFIX));
            let (first, other) = workspaces(&root);
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(ProfileDirectory::from_local_app_data(&root, ProfileArea::ViewPreferences).unwrap());
            unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
            let reopen = || unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::ReopenPreviousTabs as usize)), None);
            };
            assert_eq!(state.open_tab_list(first).map(|list| list.documents.len()), Some(0));
            reopen();
            let saved = OpenTabStore::open(&workspace_directory(&root), first).unwrap().load().unwrap().unwrap();
            assert_eq!(state.open_tab_list(first), Some(saved.clone()), "the same documents and active tab");
            assert_eq!(saved.documents.len(), 2);

            // Another workspace keeps its own, empty record: nothing more opens.
            WorkspaceStore::open(&workspace_directory(&root)).unwrap()
                .apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
            reopen();
            assert_eq!(state.open_tab_list(first), Some(saved));
            assert_eq!(state.open_tab_list(other).map(|list| list.documents.len()), Some(0));
            eprintln!("reopened 2 documents; the other workspace had none");
            unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
            assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
        });
    }
}
