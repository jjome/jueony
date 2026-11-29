use std::path::PathBuf;

use jueony_editor_native::workspaces::{FolderId, LinkedFileId, WorkspaceId, WorkspaceStore};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_ESCAPE, VK_RETURN},
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetParent, HMENU, IsWindowVisible, LBN_DBLCLK,
                LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT,
                LB_SETCURSEL, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
                SendMessageW, SetWindowPos, ShowWindow, WM_COMMAND, WM_KEYDOWN, WS_BORDER, WS_CHILD,
                WS_TABSTOP, WS_VSCROLL,
            },
        },
    },
    core::{Error, w},
};

const TITLE_ID: usize = 1707;
const LIST_ID: usize = 1708;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ReferenceId { Folder(FolderId), File(LinkedFileId) }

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
    revision: u64,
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
            name: folder.display_name().map(str::to_owned)
                .or_else(|| folder.directory().file_name().map(|name| name.to_string_lossy().into_owned())),
        }).chain(workspace.linked_reference_files().iter().map(|file| ReferenceRow {
            id: ReferenceId::File(file.id()), path: file.path().into(), name: Some(file.display_name().into()),
        })).collect();
        Self { workspace: Some(workspace.id()), revision: state.revision(), rows }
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
            WS_CHILD | WS_BORDER | WS_TABSTOP | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32),
            0, 0, 0, 0, Some(owner), Some(HMENU(LIST_ID as *mut _)), None, None) };
        match list {
            Ok(list) => {
                let pane = Self { title, list, snapshot: None };
                if unsafe { SetWindowSubclass(list, Some(reference_key), LIST_ID, 0) }.as_bool() {
                    Ok(pane)
                } else {
                    Err(Error::from_thread())
                }
            }
            Err(error) => {
                let _ = unsafe { DestroyWindow(title) };
                Err(error)
            }
        }
    }

    pub(super) fn handles_activation(&self, word: WPARAM, parameter: LPARAM) -> bool {
        word.0 == (LIST_ID | ((LBN_DBLCLK as usize) << 16)) && parameter.0 == self.list.0 as isize
    }

    pub(super) fn selected_target(&self) -> Option<(WorkspaceId, u64, ReferenceId)> {
        let snapshot = self.snapshot.as_ref()?;
        let index = usize::try_from(unsafe { SendMessageW(self.list, LB_GETCURSEL, None, None) }.0).ok()?;
        Some((snapshot.workspace?, snapshot.revision, snapshot.rows.get(index)?.id))
    }

    pub(super) fn focus(&self) -> bool {
        if !self.is_visible() {
            return false;
        }
        if self.selected_target().is_none() && self.snapshot.as_ref().is_some_and(|snapshot| !snapshot.rows.is_empty()) {
            unsafe { SendMessageW(self.list, LB_SETCURSEL, Some(WPARAM(0)), None) };
        }
        let _ = unsafe { SetFocus(Some(self.list)) };
        unsafe { GetFocus() == self.list }
    }

    pub(super) fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.list) }.as_bool()
    }

    pub(super) fn reload(&mut self, store: Option<&WorkspaceStore>) -> windows::core::Result<()> {
        let next = store.map(Snapshot::from_store).unwrap_or_default();
        if self.snapshot.as_ref() == Some(&next) {
            return Ok(());
        }
        let restore = self.snapshot.as_ref()
            .filter(|previous| previous.workspace == next.workspace)
            .and_then(|previous| {
                let selected = unsafe { SendMessageW(self.list, LB_GETCURSEL, None, None) }.0;
                let row = previous.rows.get(usize::try_from(selected).ok()?)?;
                next.rows.iter().position(|candidate| candidate == row)
            });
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
        if let Some(index) = restore {
            unsafe { SendMessageW(self.list, LB_SETCURSEL, Some(WPARAM(index)), None) };
        }
        Ok(())
    }

    pub(super) fn layout(&self, width: i32, top: i32, height: i32, heading: i32) {
        let visible = width > 0 && height > heading;
        if !visible {
            self.release_focus();
        }
        for (control, y, h) in [(self.title, top, heading), (self.list, top + heading, height - heading)] {
            if visible {
                let _ = unsafe { SetWindowPos(control, None, 0, y, width, h, SWP_NOACTIVATE | SWP_NOZORDER) };
            }
            let _ = unsafe { ShowWindow(control, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
    }

    fn release_focus(&self) {
        if unsafe { GetFocus() } == self.list && let Ok(owner) = unsafe { GetParent(self.list) } {
            let _ = unsafe { SetFocus(Some(owner)) };
        }
    }
}

impl Drop for ReferencePane {
    fn drop(&mut self) {
        self.release_focus();
        for child in [self.list, self.title] {
            if unsafe { GetParent(child) }.is_ok() {
                let _ = unsafe { DestroyWindow(child) };
            }
        }
    }
}

unsafe extern "system" fn reference_key(
    list: HWND, message: u32, word: WPARAM, parameter: LPARAM, _: usize, _: usize,
) -> LRESULT {
    if message == WM_KEYDOWN && let Ok(owner) = unsafe { GetParent(list) } {
        match word.0 as u16 {
            key if key == VK_RETURN.0 => {
                if parameter.0 & (1 << 30) == 0 {
                    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(LIST_ID | ((LBN_DBLCLK as usize) << 16))),
                        Some(LPARAM(list.0 as isize))) };
                }
                return LRESULT(0);
            }
            key if key == VK_ESCAPE.0 => {
                let _ = unsafe { SetFocus(Some(owner)) };
                return LRESULT(0);
            }
            _ => {}
        }
    }
    unsafe { DefSubclassProc(list, message, word, parameter) }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use super::super::super::{Window, window_tabs_test};
    use crate::profile_directory::{MACRO_TEST_PROFILE, ProfileArea, ProfileDirectory};
    use jueony_editor_native::{DocumentSourceLocation, Paragraph,
        workspaces::{FolderRelativePath, LinkedOriginal, WorkspaceChange, WorkspaceCommand}};
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::{cell::Cell, time::{Duration, Instant}};
    use windows::Win32::{
        Foundation::{RECT, WPARAM},
        UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, GetDlgItem, GetDlgItemTextW, GetWindow, GetWindowRect,
            IDCANCEL, IsWindowVisible, KillTimer, LB_GETCOUNT, LB_GETTEXT, LB_GETTEXTLEN, PostQuitMessage, SetTimer},
    };

    fn dispatch_chord(window: &Window, key: u16, shift: bool) {
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_SHIFT},
            WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW, PostMessageW},
        };
        let mut original = [0; 256];
        unsafe { GetKeyboardState(&mut original) }.unwrap();
        let mut keys = original;
        keys[VK_CONTROL.0 as usize] = 0x80;
        keys[VK_SHIFT.0 as usize] = if shift { 0x80 } else { 0 };
        let mut message = MSG::default();
        unsafe {
            PostMessageW(Some(window.hwnd), WM_KEYDOWN, WPARAM(key.into()), LPARAM(1)).unwrap();
            assert!(PeekMessageW(&mut message, Some(window.hwnd), WM_KEYDOWN, WM_KEYDOWN, PM_REMOVE).as_bool());
            assert_eq!(message.wParam.0, usize::from(key));
            SetKeyboardState(&keys).unwrap();
            assert!(super::super::super::pressed(VK_CONTROL.0));
            window.dispatch_message(&message);
            SetKeyboardState(&original).unwrap();
        }
    }

    thread_local! {
        static DRIVE: Cell<Option<(bool, bool, Instant)>> = const { Cell::new(None) };
        static VERIFIED: Cell<bool> = const { Cell::new(false) };
        static RELINK: Cell<bool> = const { Cell::new(false) };
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, _: usize, _: u32) {
        let Some((folder, detach, deadline)) = DRIVE.get() else { return };
        let control = if folder { 320 } else { 350 };
        let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP).ok() }
            .filter(|dialog| *dialog != owner && unsafe { GetDlgItem(Some(*dialog), control) }.is_ok());
        let Some(dialog) = dialog else {
            if Instant::now() >= deadline { unsafe { PostQuitMessage(1) }; }
            return;
        };
        DRIVE.set(None);
        let list = unsafe { GetDlgItem(Some(dialog), control) }.unwrap();
        let selected = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
        let mut original = [0u16; 512];
        let read = unsafe { GetDlgItemTextW(dialog, 353, &mut original) } as usize;
        VERIFIED.set(if folder { selected == 0 }
            else { selected == 1 && String::from_utf16_lossy(&original[..read]).contains("원본.") });
        if RELINK.replace(false) && VERIFIED.get() {
            let command = if folder { 359 } else { 358 };
            if let Ok(button) = unsafe { GetDlgItem(Some(dialog), command) } {
                unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(button.0 as isize))) };
            }
        }
        if detach && VERIFIED.get() && let Ok(button) = unsafe { GetDlgItem(Some(dialog), 355) } {
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(355)), Some(LPARAM(button.0 as isize))) };
        }
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None) };
    }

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
            let external = scratch.path().join("원본.hwp");
            let replacement = scratch.path().join("새 원본.hwpx");
            let replacement_folder = scratch.path().join("새 연결 폴더");
            fs::create_dir(&replacement_folder).unwrap();
            let hwp = include_bytes!("../tests/fixtures/g071-following-two.hwp");
            let hwpx = include_bytes!("../tests/fixtures/narrow-table.hwpx");
            let new_nested = replacement_folder.join(nested.file_name().unwrap());
            let new_nested_bytes = include_bytes!("../tests/fixtures/basic-rectangle.hwpx");
            let first_external = scratch.path().join("먼저.pdf");
            for (path, bytes) in [(&work_file, b"work" as &[u8]), (&nested, hwpx), (&external, hwp), (&replacement, hwpx)] {
                fs::write(path, bytes).unwrap();
            }
            fs::write(&new_nested, new_nested_bytes).unwrap();
            store.set_work_root(a, Some(&work)).unwrap();
            let folder_a = store.attach_folder(a, &linked_a).unwrap();
            let folder_b = store.attach_folder(b, &linked_b).unwrap();
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: a }).unwrap();
            fs::write(&first_external, b"first reference").unwrap();
            let first_id = store.attach_reference_file(a, &first_external, "먼저 연결").unwrap();
            let file_a = store.attach_reference_file(a, &external, "결재 참고").unwrap();
            let relative = FolderRelativePath::parse(std::path::Path::new(nested.file_name().unwrap())).unwrap();

            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            state.enable_document_tabs(hwnd).unwrap();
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
            assert_eq!(ids(a), [ReferenceId::Folder(folder_a), ReferenceId::File(first_id), ReferenceId::File(file_a)]);
            let shown = rows();
            assert_eq!(shown.len(), 3);
            assert!(shown[0].starts_with("폴더 · 연결 폴더 A"));
            assert!(shown[2].starts_with("파일 · 결재 참고"));
            assert!(shown.iter().all(|row| !row.contains("하위 파일") && !row.contains("작업 문서")));

            let enter = || unsafe { SendMessageW(list, WM_KEYDOWN, Some(WPARAM(VK_RETURN.0 as usize)), None) };
            let select = |row| unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
            select(2);
            let added = scratch.path().join("new-reference-folder");
            fs::create_dir(&added).unwrap();
            let added_id = store.attach_folder(a, &added).unwrap();
            state.refresh_workspace_pane_label();
            let selected_after_refresh = || state.chat_pane.reference_pane.borrow()
                .as_ref().unwrap().selected_target();
            assert_eq!(selected_after_refresh(), Some((a, store.state().revision(), ReferenceId::File(file_a))));
            store.detach_folder(a, added_id).unwrap();
            state.refresh_workspace_pane_label();
            assert_eq!(selected_after_refresh(), Some((a, store.state().revision(), ReferenceId::File(file_a))));
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(usize::MAX)), None) };
            let _ = unsafe { SetFocus(Some(hwnd)) };
            use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F6, VK_F7, VK_TAB};
            let service = state.tsf.borrow().as_ref().unwrap().scripted_composition().unwrap();
            assert!(service.start().unwrap());
            service.set_text(0, 0, "한").unwrap();
            assert!(state.tsf_is_composing());
            dispatch_chord(&window, VK_F7.0, true);
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert!(state.tsf_is_composing());
            service.end().unwrap();
            unsafe { SendMessageW(hwnd, super::super::super::TSF_UPDATE_MESSAGE, None, None); }
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "한");
            assert!(state.reference_pane_focus_available());
            let indent = || {
                let bytes = state.preview.borrow().serialize_for_page_approval_test(jueony_editor_native::DocumentFormat::Hwpx);
                let mut engine = jueony_editor_native::open();
                let version = engine.open_document(&bytes).unwrap();
                engine.paragraph_geometry(version, Paragraph { section: 0, index: 0 }).unwrap().indent
            };
            let before = indent();
            dispatch_chord(&window, VK_F6.0, false);
            assert_eq!(unsafe { GetFocus() }, hwnd);
            assert_eq!(indent(), before + 200);
            dispatch_chord(&window, VK_F7.0, true);
            assert_eq!(unsafe { GetFocus() }, list);
            unsafe { SendMessageW(list, WM_KEYDOWN, Some(WPARAM(VK_ESCAPE.0.into())), None); }
            assert_eq!(unsafe { GetFocus() }, hwnd);
            let first_tab = state.active_document_tab();
            assert!(state.create_document_tab(hwnd, None));
            assert_ne!(state.active_document_tab(), first_tab);
            dispatch_chord(&window, VK_TAB.0, false);
            assert_eq!(state.active_document_tab(), first_tab);
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "한");
            let manage = |row, folder, detach| {
                select(row);
                VERIFIED.set(false);
                DRIVE.set(Some((folder, detach, Instant::now() + Duration::from_secs(12))));
                let timer = unsafe { SetTimer(Some(hwnd), 0x461, 20, Some(drive)) };
                assert_ne!(timer, 0);
                enter();
                unsafe { KillTimer(Some(hwnd), timer) }.unwrap();
                assert!(VERIFIED.get(), "{:?}", state.preview.borrow().notice());
            };
            manage(0, true, false);
            manage(2, false, false);
            assert_eq!(store.read_reference_file(a, file_a).unwrap().0, hwp);
            let relink = |folder, cancel| {
                if folder {
                    crate::folder_picker::LINKED_FOLDER_REQUEST.set(Some((replacement_folder.clone(), cancel)));
                } else {
                    crate::file_dialog::LINKED_REFERENCE_REQUEST.set(Some((replacement.clone(), cancel)));
                }
                RELINK.set(true);
                manage(if folder { 0 } else { 2 }, folder, false);
                assert!(!RELINK.get());
                assert!(crate::folder_picker::LINKED_FOLDER_REQUEST.take().is_none());
                assert!(crate::file_dialog::LINKED_REFERENCE_REQUEST.take().is_none());
            };
            for folder in [false, true] {
                relink(folder, true);
                let peer_path = profile.clone();
                crate::file_dialog::REFERENCE_PICKER_OPENED.set(Some(Box::new(move || {
                    let mut peer = WorkspaceStore::open(&peer_path).unwrap();
                    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: b }).unwrap();
                    peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: a }).unwrap();
                })));
                relink(folder, false);
                assert!(crate::file_dialog::REFERENCE_PICKER_OPENED.take().is_none());
                assert_eq!(store.read_reference_file(a, file_a).unwrap().0, hwp);
                assert_eq!(store.state().linked_folder(a, folder_a).unwrap().directory(), linked_a.canonicalize().unwrap());
            }
            relink(false, false);
            store.refresh().unwrap();
            let revision = store.state().revision();
            let old_cite = LinkedOriginal::bind(&mut store, a, revision, folder_a, relative.clone(),
                Sha256::digest(hwpx).into(), DocumentSourceLocation::Body(Paragraph { section: 0, index: 0 })).unwrap();
            assert_eq!(old_cite.open(&mut store).unwrap().bytes, hwpx);
            relink(true, false);
            assert_eq!(ids(a), [ReferenceId::Folder(folder_a), ReferenceId::File(first_id), ReferenceId::File(file_a)]);
            assert_eq!(store.read_reference_file(a, file_a).unwrap().0, hwpx);
            assert_eq!(store.state().linked_folder(a, folder_a).unwrap().directory(), replacement_folder.canonicalize().unwrap());
            assert!(old_cite.open(&mut store).is_err());
            assert_eq!(store.read_linked_document(a, folder_a, &relative).unwrap(), new_nested_bytes);
            select(2);
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: b }).unwrap();
            enter();
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경됐습니다"));
            assert_eq!(ids(b), [ReferenceId::Folder(folder_b)]);
            assert_eq!(rows().len(), 1);
            assert!(rows()[0].starts_with("폴더 · 연결 폴더 B"));
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: a }).unwrap();
            state.refresh_workspace_pane_label();
            manage(2, false, true);
            store.refresh().unwrap();
            assert!(store.read_reference_file(a, file_a).is_err());
            assert_eq!(store.read_reference_file(a, first_id).unwrap().0, b"first reference");
            assert_eq!(ids(a), [ReferenceId::Folder(folder_a), ReferenceId::File(first_id)]);
            assert_eq!(rows().len(), 2);
            assert!(state.preview.borrow().file_path().is_none());
            assert_eq!(fs::read(external).unwrap(), hwp);
            assert_eq!(fs::read(replacement).unwrap(), hwpx);
            assert_eq!(fs::read(nested).unwrap(), hwpx);
            assert_eq!(fs::read(new_nested).unwrap(), new_nested_bytes);
            assert_eq!(fs::read(work_file).unwrap(), b"work");
            select(1);
            store.detach_reference_file(a, first_id).unwrap();
            enter();
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("변경됐습니다"));
            assert_eq!(ids(a), [ReferenceId::Folder(folder_a)]);
            assert_eq!(fs::read(first_external).unwrap(), b"first reference");
            state.toggle_workspace_pane(hwnd);
            assert!(unsafe { GetDlgItem(Some(hwnd), LIST_ID as i32) }.is_err());
        });
    }
}
