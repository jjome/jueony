use std::path::PathBuf;

use jueony_editor_native::workspaces::{FolderId, LinkedFileId, WorkspaceId, WorkspaceStore};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND, LPARAM},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetParent, HMENU, LBS_NOINTEGRALHEIGHT, LBS_NOSEL,
            LB_ADDSTRING, LB_RESETCONTENT, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
            SendMessageW, SetWindowPos, ShowWindow, WS_BORDER, WS_CHILD, WS_VSCROLL,
        },
    },
    core::{Error, w},
};

const TITLE_ID: usize = 1707;
const LIST_ID: usize = 1708;

#[derive(Debug, Eq, PartialEq)]
enum ReferenceId { Folder(FolderId), File(LinkedFileId) }

#[derive(Debug, Eq, PartialEq)]
struct ReferenceRow {
    id: ReferenceId,
    name: Option<String>,
    path: PathBuf,
}

impl ReferenceRow {
    fn text(&self) -> String {
        let kind = match self.id { ReferenceId::Folder(_) => "폴더", ReferenceId::File(_) => "파일" };
        let path = self.path.display().to_string();
        let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
        match self.name.as_deref() {
            Some(name) if name != path => format!("{kind} · {name}  ({path})"),
            _ => format!("{kind} · {path}"),
        }
    }
}

#[derive(Debug, Default, Eq, PartialEq)]
struct Snapshot {
    workspace: Option<WorkspaceId>,
    rows: Vec<ReferenceRow>,
}

impl Snapshot {
    fn from_store(store: &WorkspaceStore) -> Self {
        let state = store.state();
        let Some(workspace) = state.active_workspace().and_then(|id| state.workspace(id)) else {
            return Self::default();
        };
        let rows = workspace.linked_folders().iter().map(|folder| ReferenceRow {
            id: ReferenceId::Folder(folder.id()), path: folder.directory().into(),
            name: folder.directory().file_name().map(|name| name.to_string_lossy().into_owned()),
        }).chain(workspace.linked_reference_files().iter().map(|file| ReferenceRow {
            id: ReferenceId::File(file.id()), path: file.path().into(), name: Some(file.display_name().into()),
        })).collect();
        Self { workspace: Some(workspace.id()), rows }
    }
}

pub(super) struct ReferencePane {
    title: HWND,
    list: HWND,
    snapshot: Option<Snapshot>,
}

impl ReferencePane {
    pub(super) fn create(owner: HWND) -> windows::core::Result<Self> {
        let title = unsafe { CreateWindowExW(Default::default(), w!("STATIC"), w!("참고 자료 · 읽기 전용"),
            WS_CHILD, 0, 0, 0, 0, Some(owner), Some(HMENU(TITLE_ID as *mut _)), None, None)? };
        let list = unsafe { CreateWindowExW(Default::default(), w!("LISTBOX"), w!(""),
            WS_CHILD | WS_BORDER | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                (LBS_NOSEL | LBS_NOINTEGRALHEIGHT) as u32),
            0, 0, 0, 0, Some(owner), Some(HMENU(LIST_ID as *mut _)), None, None) };
        match list {
            Ok(list) => Ok(Self { title, list, snapshot: None }),
            Err(error) => {
                let _ = unsafe { DestroyWindow(title) };
                Err(error)
            }
        }
    }

    pub(super) fn reload(&mut self, store: Option<&WorkspaceStore>) -> windows::core::Result<()> {
        let next = store.map(Snapshot::from_store).unwrap_or_default();
        if self.snapshot.as_ref() == Some(&next) {
            return Ok(());
        }
        self.snapshot = None;
        unsafe { SendMessageW(self.list, LB_RESETCONTENT, None, None) };
        let rows: Vec<_> = if next.rows.is_empty() { vec!["연결된 참고 자료가 없습니다.".into()] }
            else { next.rows.iter().map(ReferenceRow::text).collect() };
        for row in rows {
            let text: Vec<_> = row.encode_utf16().chain([0]).collect();
            if unsafe { SendMessageW(self.list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize))) }.0 < 0 {
                unsafe { SendMessageW(self.list, LB_RESETCONTENT, None, None) };
                return Err(Error::new(E_FAIL, "참고 자료 목록을 표시할 수 없습니다."));
            }
        }
        self.snapshot = Some(next);
        Ok(())
    }

    pub(super) fn layout(&self, width: i32, top: i32, height: i32, heading: i32) {
        let visible = width > 0 && height > heading;
        for (control, y, h) in [(self.title, top, heading), (self.list, top + heading, height - heading)] {
            if visible {
                let _ = unsafe { SetWindowPos(control, None, 0, y, width, h, SWP_NOACTIVATE | SWP_NOZORDER) };
            }
            let _ = unsafe { ShowWindow(control, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
    }
}

impl Drop for ReferencePane {
    fn drop(&mut self) {
        for child in [self.list, self.title] {
            if unsafe { GetParent(child) }.is_ok() {
                let _ = unsafe { DestroyWindow(child) };
            }
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use super::super::super::{Window, window_tabs_test};
    use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
    use jueony_editor_native::workspaces::{WorkspaceChange, WorkspaceCommand};
    use std::fs;
    use windows::Win32::{
        Foundation::{RECT, WPARAM},
        UI::WindowsAndMessaging::{GetDlgItem, GetWindowRect, IsWindowVisible, LB_GETCOUNT, LB_GETTEXT, LB_GETTEXTLEN},
    };

    #[test]
    fn reference_pane_reloads_scoped_ids_and_stays_separate_from_work_tree() {
        window_tabs_test::on_worker_desktop("reference_pane_reloads_scoped_ids_and_stays_separate_from_work_tree", || {
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            let mut add = |name| match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
                WorkspaceChange::WorkspaceCreated(id) => id,
                change => panic!("{change:?}"),
            };
            let a = add("업무 A");
            let b = add("업무 B");
            let [work, linked_a, linked_b] = ["작업 원본", "연결 폴더 A", "연결 폴더 B"]
                .map(|name| scratch.path().join(name));
            for dir in [&work, &linked_a, &linked_b] { fs::create_dir(dir).unwrap(); }
            let work_file = work.join("작업 문서.hwp");
            let nested = linked_a.join("열거하지 않을 하위 파일.hwpx");
            let external = scratch.path().join("원본.pdf");
            for (path, bytes) in [(&work_file, b"work" as &[u8]), (&nested, b"nested"), (&external, b"opaque reference")] {
                fs::write(path, bytes).unwrap();
            }
            store.set_work_root(a, Some(&work)).unwrap();
            let folder_a = store.attach_folder(a, &linked_a).unwrap();
            let folder_b = store.attach_folder(b, &linked_b).unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: a }).unwrap();
            let file_a = store.attach_reference_file(a, &external, "결재 참고").unwrap();

            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            state.toggle_workspace_pane(hwnd);
            let tree = unsafe { GetDlgItem(Some(hwnd), 1705) }.unwrap();
            let list = unsafe { GetDlgItem(Some(hwnd), LIST_ID as i32) }.unwrap();
            let title = unsafe { GetDlgItem(Some(hwnd), TITLE_ID as i32) }.unwrap();
            assert_ne!(tree, list);
            assert!(unsafe { IsWindowVisible(tree) }.as_bool());
            assert!(unsafe { IsWindowVisible(list) }.as_bool());
            let rect = |control| {
                let mut rect = RECT::default();
                unsafe { GetWindowRect(control, &mut rect) }.unwrap();
                rect
            };
            assert!(rect(tree).bottom <= rect(title).top);
            assert!(rect(title).bottom <= rect(list).top);
            let rows = || {
                let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0;
                assert!(count >= 0);
                (0..count as usize).map(|index| {
                    let len = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(index)), None) }.0;
                    assert!(len >= 0);
                    let mut units = vec![0u16; len as usize + 1];
                    let read = unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(index)),
                        Some(LPARAM(units.as_mut_ptr() as isize))) }.0;
                    assert_eq!(read, len);
                    String::from_utf16(&units[..len as usize]).unwrap()
                }).collect::<Vec<_>>()
            };
            let ids = |workspace| {
                let candidate = state.chat_pane.reference_pane.borrow();
                let snapshot = candidate.as_ref().unwrap().snapshot.as_ref().unwrap();
                assert_eq!(snapshot.workspace, Some(workspace));
                snapshot.rows.iter().map(|row| match row.id {
                    ReferenceId::Folder(id) => ReferenceId::Folder(id),
                    ReferenceId::File(id) => ReferenceId::File(id),
                }).collect::<Vec<_>>()
            };
            assert_eq!(ids(a), [ReferenceId::Folder(folder_a), ReferenceId::File(file_a)]);
            let shown = rows();
            assert_eq!(shown.len(), 2);
            assert!(shown[0].starts_with("폴더 · 연결 폴더 A"));
            assert!(shown[1].starts_with("파일 · 결재 참고"));
            assert!(shown.iter().all(|row| !row.contains("하위 파일") && !row.contains("작업 문서")));

            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: b }).unwrap();
            state.refresh_workspace_pane_label();
            assert_eq!(ids(b), [ReferenceId::Folder(folder_b)]);
            assert_eq!(rows().len(), 1);
            assert!(rows()[0].starts_with("폴더 · 연결 폴더 B"));
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: a }).unwrap();
            store.detach_reference_file(a, file_a).unwrap();
            state.refresh_workspace_pane_label();
            assert_eq!(ids(a), [ReferenceId::Folder(folder_a)]);
            assert_eq!(rows().len(), 1);
            assert!(state.preview.borrow().file_path().is_none());
            assert_eq!(fs::read(external).unwrap(), b"opaque reference");
            assert_eq!(fs::read(nested).unwrap(), b"nested");
            assert_eq!(fs::read(work_file).unwrap(), b"work");
            state.toggle_workspace_pane(hwnd);
            assert!(unsafe { GetDlgItem(Some(hwnd), LIST_ID as i32) }.is_err());
        });
    }
}
