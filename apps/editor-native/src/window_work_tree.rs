use super::*;

use crate::work_document_tree::WorkTreeEvent;
use jueony_editor_native::workspaces::{OpenedWorkspaceFile, WorkspaceMutations, WorkTreeProtection};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Controls::{NM_DBLCLK, NM_RCLICK, NM_RETURN, NMHDR, TVN_ITEMEXPANDINGW, TVN_SELCHANGEDW};
use windows::Win32::UI::WindowsAndMessaging::GetMessagePos;

#[path = "window_work_tree_popup.rs"]
mod protection_popup;

const WORK_TREE_ID: u16 = 1705;

impl WindowState {
    pub(super) fn create_work_document_tree(&self, owner: HWND) {
        match WorkDocumentTree::create(owner, WORK_TREE_ID) {
            Ok(tree) => self.chat_pane.work_tree.replace(Some(tree)),
            Err(error) => {
                self.set_notice(owner, error.to_string());
                None
            }
        };
    }

    pub(super) fn remove_work_document_tree(&self, owner: HWND) {
        let tree = self.chat_pane.work_tree.take();
        if tree.as_ref().is_some_and(|tree| tree.hwnd() == unsafe { GetFocus() }) {
            let _ = unsafe { SetFocus(Some(owner)) };
        }
        drop(tree);
    }

    fn work_tree_protection_menu(&self, owner: HWND, point: POINT) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let session = || WorkspaceSession::existing(workspace_session_fixture());
        let Some(current) = session()? else { return Ok(()) };
        let store = current.store();
        let Some(workspace) = store.state().active_workspace().and_then(|id| store.state().workspace(id))
            else { return Ok(()) };
        let Some(root) = workspace.work_root() else { return Ok(()) };
        let row = {
            let tree = self.chat_pane.work_tree.borrow();
            let Some(tree) = tree.as_ref() else { return Ok(()) };
            if !tree.select_context_row(point) { return Ok(()) }
            tree.protection_row(store)?
        };
        let Some((token, path, kind, held)) = row else { return Ok(()) };
        let service = WorkspaceMutations::for_workspace(root, store.directory(), workspace.id())?;
        let selected = service.select_protection_item(path, kind)?;
        drop(held);
        let status = service.item_protection(&selected)?;
        let action = protection_popup::show(owner, point, status.directly_locked, status.protected_ancestor.as_deref())?;
        let Some(protect) = action else { return Ok(()) };
        if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()) }
        let fresh = session()?.ok_or("업무가 바뀌었습니다.")?;
        let store = fresh.store();
        let tree = self.chat_pane.work_tree.borrow();
        let (_, _, _, _held) = tree.as_ref().ok_or("작업 트리가 닫혔습니다.")?
            .protection_row(store)?.filter(|(current, ..)| *current == token)
            .ok_or("선택한 작업 항목이 바뀌었습니다.")?;
        let status = service.set_item_protection(&selected, protect)?;
        drop(_held);
        drop(tree);
        self.update_tab_name();
        self.set_notice(owner, protection_label(&status));
        Ok(())
    }

    pub(super) fn reload_work_document_tree(&self, session: Option<&WorkspaceSession>) {
        let tree = self.chat_pane.work_tree.borrow();
        let Some(tree) = tree.as_ref() else { return };
        if let Some(session) = session {
            let _ = tree.reload(session.store());
        } else {
            tree.clear();
        }
    }

    pub(super) fn layout_work_document_tree(&self, owner: HWND, width: i32, top: i32, height: i32) {
        let tree = self.chat_pane.work_tree.borrow();
        let Some(tree) = tree.as_ref() else { return };
        let visible = width > 0 && height > top;
        if !visible && unsafe { GetFocus() } == tree.hwnd() {
            let _ = unsafe { SetFocus(Some(owner)) };
        }
        if visible {
            let _ = tree.layout(0, top, width, height - top);
        }
        let _ = unsafe { ShowWindow(tree.hwnd(), if visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }

    /// Route only notifications from our TreeView; nonzero cancels failed expansion.
    pub(in crate::window) unsafe fn workspace_tree_notification(
        &self, owner: HWND, parameter: LPARAM,
    ) -> Option<LRESULT> {
        let header = unsafe { (parameter.0 as *const NMHDR).as_ref() }?;
        {
            let tree = self.chat_pane.work_tree.try_borrow().ok()?;
            if tree.as_ref()?.hwnd() != header.hwndFrom {
                return None;
            }
        }
        if header.code == NM_RCLICK {
            let position = unsafe { GetMessagePos() };
            let point = POINT { x: i32::from(position as i16), y: i32::from((position >> 16) as i16) };
            if !self.file_prompt.replace(true) {
                let result = self.work_tree_protection_menu(owner, point);
                self.file_prompt.set(false);
                if let Err(error) = result {
                    self.set_notice(owner, format!("수정 금지 상태를 확인하거나 변경할 수 없습니다. {error}"));
                }
            }
            return Some(LRESULT(1));
        }
        if !matches!(header.code, TVN_ITEMEXPANDINGW | TVN_SELCHANGEDW | NM_DBLCLK | NM_RETURN) {
            return Some(LRESULT(0));
        }
        let session = match WorkspaceSession::existing(workspace_session_fixture()) {
            Ok(Some(session)) => session,
            _ => return Some(LRESULT(1)),
        };
        let result = {
            let tree = self.chat_pane.work_tree.borrow();
            let tree = tree.as_ref()?;
            unsafe { tree.notify(header, session.store()) }
        };
        match result {
            Ok(WorkTreeEvent::Open(file)) => {
                self.open_work_tree_document(owner, file);
                Some(LRESULT(1))
            }
            Ok(WorkTreeEvent::Selected(relative)) => {
                // The native control retains its selection; no document is opened here.
                drop(relative);
                Some(LRESULT(0))
            }
            Ok(_) => Some(LRESULT(0)),
            Err(error) => {
                self.set_notice(owner, error.to_string());
                Some(LRESULT(1))
            }
        }
    }

    fn open_work_tree_document(&self, owner: HWND, selection: OpenedWorkspaceFile) {
        let path = selection.path().to_owned();
        let identity = selection.identity();
        // An unsaved-document prompt can itself save this file. Do not pin the old handle across it.
        drop(selection);
        let Ok(identity) = identity else { return };
        if self.file_prompt.replace(true) {
            return;
        }
        self.cancel_text_drag(owner);
        let tab = self.active_document_tab();
        if self.close_find_dialog() && self.drain_tsf(owner, true)
            && self.confirm_document_change(owner) && self.active_document_tab() == tab
        {
            let checked = WorkspaceSession::existing(workspace_session_fixture()).ok().flatten()
                .and_then(|session| self.chat_pane.work_tree.borrow().as_ref()?.activate(session.store()).ok());
            match checked {
                Some(WorkTreeEvent::Open(file)) if file.path() == path
                    && file.identity().is_ok_and(|current| current == identity) =>
                {
                    let _ = unsafe { SetFocus(Some(owner)) };
                    // Ordinary file binding applies the same workspace edit policy as File > Open.
                    self.open_document_path(owner, path);
                    drop(file);
                }
                _ => self.set_notice(owner, "작업 문서 목록이 변경되었습니다. 목록을 새로 고치세요."),
            }
        }
        self.file_prompt.set(false);
        if unsafe { IsWindow(Some(owner)).as_bool() } {
            self.tsf_update(owner);
        }
    }
}

fn protection_label(status: &WorkTreeProtection) -> String {
    if let Some(path) = &status.protected_ancestor {
        format!("상위 폴더 수정 금지: {}", path.display())
    } else if status.directly_locked {
        "수정 금지".to_owned()
    } else {
        "수정 금지 해제됨".to_owned()
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, open};
    use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations};
    use windows::Win32::UI::Controls::{TVE_EXPAND, TVGN_CARET, TVGN_CHILD, TVGN_ROOT, TVM_EXPAND,
        TVM_GETNEXTITEM, TVM_SELECTITEM};

    #[test]
    fn workspace_work_tree_opens_protected_hwp_hwpx_and_rejects_old_rows() {
        window_tabs_test::on_worker_desktop("workspace_work_tree_opens_protected_hwp_hwpx_and_rejects_old_rows", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            let working = |store: &mut WorkspaceStore, name| {
                let path = scratch.path().join(name);
                std::fs::create_dir(&path).unwrap();
                store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap();
                let id = store.state().active_workspace().unwrap();
                store.set_work_root(id, Some(&path)).unwrap();
                (id, path)
            };
            let (first, alpha) = working(&mut store, "업무 하나");
            let (second, beta) = working(&mut store, "업무 둘");
            let paragraph = Paragraph { section: 0, index: 0 };
            let mut editor = open();
            let create = |editor: &mut jueony_editor_native::Jueony, path: PathBuf, format, token| {
                let blank = editor.create_document().unwrap();
                let edited = editor.replace_text(ReplaceText {
                    version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: token,
                }).unwrap();
                std::fs::write(&path, editor.encode_document(edited, format).unwrap()).unwrap();
                path.canonicalize().unwrap()
            };
            let protected = FolderRelativePath::parse(Path::new("수정 금지")).unwrap();
            for (workspace, root) in [(first, &alpha), (second, &beta)] {
                std::fs::create_dir(root.join(protected.as_path())).unwrap();
                let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
                WorkspaceMutations::for_workspace(configured, &profile, workspace).unwrap()
                    .protect_directory(&protected, true).unwrap();
            }
            let first_path = create(&mut editor, alpha.join(protected.as_path()).join("첫 문서.hwp"), DocumentFormat::Hwp, "첫 문서");
            let second_path = create(&mut editor, beta.join(protected.as_path()).join("둘째 문서.hwpx"), DocumentFormat::Hwpx, "둘째 문서");
            let sources = [std::fs::read(&first_path).unwrap(), std::fs::read(&second_path).unwrap()];
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();

            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.enable_document_tabs(owner).unwrap();
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.toggle_workspace_pane(owner);
            let control = state.chat_pane.work_tree.borrow().as_ref().unwrap().hwnd();
            let message = |msg, word, arg| unsafe { SendMessageW(control, msg, Some(WPARAM(word)), Some(LPARAM(arg))).0 };
            let select_first_document = || {
                let root = message(TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
                assert_ne!(message(TVM_EXPAND, TVE_EXPAND.0 as usize, root), 0);
                let folder = message(TVM_GETNEXTITEM, TVGN_CHILD as usize, root);
                assert_ne!(message(TVM_EXPAND, TVE_EXPAND.0 as usize, folder), 0);
                let row = message(TVM_GETNEXTITEM, TVGN_CHILD as usize, folder);
                assert_ne!(message(TVM_SELECTITEM, TVGN_CARET as usize, row), 0);
            };
            let press_enter = || message(WM_KEYDOWN, VK_RETURN.0 as usize, 1);
            let check = |path: &Path, token: &str| {
                let preview = state.preview.borrow();
                assert_eq!(preview.file_path(), Some(path));
                assert_eq!(preview.text_snapshot().unwrap().text, token);
            };
            let check_protection = |token: &str| {
                let version = state.preview.borrow().text_snapshot().unwrap().version;
                unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM('X' as usize)), Some(LPARAM(1))); }
                let preview = state.preview.borrow();
                let current = preview.text_snapshot().unwrap();
                assert_eq!(current.version, version);
                assert_eq!(current.text, token);
                assert!(!preview.has_unsaved_changes());
                assert!(preview.notice().is_some_and(|notice| notice.contains("수정 금지")));
            };
            select_first_document();
            press_enter();
            check(&first_path, "첫 문서");
            check_protection("첫 문서");
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
            press_enter();
            check(&first_path, "첫 문서");
            check_protection("첫 문서");
            state.refresh_workspace_pane_label();
            select_first_document();
            press_enter();
            check(&second_path, "둘째 문서");
            check_protection("둘째 문서");
            assert_eq!(std::fs::read(&first_path).unwrap(), sources[0]);
            assert_eq!(std::fs::read(&second_path).unwrap(), sources[1]);
            unsafe { SendMessageW(owner, WM_CLOSE, None, None); }
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        });
    }
}
