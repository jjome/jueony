use super::*;

use crate::work_document_tree::WorkTreeEvent;
use jueony_editor_native::workspaces::{FolderEntryKind, FolderRelativePath, LinkedFileIdentity, OpenedWorkspaceFile, WorkTreeItemKind, WorkspaceId, WorkspaceMutations, WorkTreeProtection};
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
            if !tree.select_context_row(store, point)? { return Ok(()) }
            tree.protection_row(store)?
        };
        let Some((token, path, kind, held)) = row else { return Ok(()) };
        let service = WorkspaceMutations::for_workspace(root, store.directory(), workspace.id())?;
        let selected = service.select_protection_item(path.clone(), kind)?;
        let identity = held.as_ref().map(OpenedWorkspaceFile::identity).transpose()?;
        let directory = if matches!(kind, WorkTreeItemKind::Folder) {
            Some(store.resolve_work_root_directory(workspace.id(), &path)?.identity()?)
        } else { None };
        drop(held);
        let status = service.item_protection(&selected)?;
        let action = protection_popup::show(owner, point, status.directly_locked, status.protected_ancestor.as_deref(),
            matches!(kind, WorkTreeItemKind::Document), !path.as_path().as_os_str().is_empty())?;
        let Some(action) = action else { return Ok(()) };
        if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()) }
        let protect = match action {
            protection_popup::Action::Protect(protect) => protect,
            protection_popup::Action::ImportCopy => {
                let identity = directory.ok_or("사본을 반입할 작업 폴더를 선택하세요.")?;
                return self.import_work_tree_copy(owner, token, workspace.id(), store.state().revision(), path, identity);
            }
            protection_popup::Action::CreateFolder => {
                let identity = directory.ok_or("새 폴더를 만들 위치를 선택하세요.")?;
                return self.create_work_tree_folder(owner, token, workspace.id(), store.state().revision(), path, identity);
            }
            protection_popup::Action::Rename => {
                let identity = identity.ok_or("이름을 바꿀 작업 문서를 선택하세요.")?;
                return self.rename_work_tree_document(owner, token, workspace.id(), store.state().revision(), path, identity);
            }
            protection_popup::Action::OpenNewTab => {
                let identity = identity.ok_or("새 탭에서 열 작업 문서를 선택하세요.")?;
                let fresh = session()?.ok_or("업무가 바뀌었습니다.")?;
                let current = fresh.store();
                if current.state().active_workspace() != Some(workspace.id())
                    || current.state().revision() != store.state().revision()
                {
                    return Err("업무가 바뀌었습니다.".into());
                }
                let file = self.selected_work_document(current, token, &path, identity)?;
                if self.active_document_tab().is_none() {
                    return Err("문서 탭을 사용할 수 없습니다.".into());
                }
                self.create_document_tab(owner, Some(file.path().to_owned()));
                return Ok(());
            }
            action @ (protection_popup::Action::Duplicate | protection_popup::Action::CopyToFolder) => {
                let identity = identity.ok_or("사본을 만들 작업 문서를 선택하세요.")?;
                let choose_folder = matches!(action, protection_popup::Action::CopyToFolder);
                return self.duplicate_work_tree_document(owner, token, workspace.id(), store.state().revision(), path, identity, choose_folder);
            }
            protection_popup::Action::Move => {
                let identity = identity.ok_or("이동할 작업 문서를 선택하세요.")?;
                return self.move_work_tree_document(owner, token, workspace.id(), store.state().revision(), path, identity);
            }
        };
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

    fn import_work_tree_copy(
        &self, owner: HWND, token: isize, workspace: WorkspaceId, revision: u64,
        parent: FolderRelativePath, identity: LinkedFileIdentity,
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let Some(source) = crate::file_dialog::open_work_import(owner).map_err(|error| error.to_string())? else { return Ok(()) };
        if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()) }
        let mut session = WorkspaceSession::existing(workspace_session_fixture())?.ok_or("업무가 바뀌었습니다.")?;
        let store = session.store_mut();
        let tree = self.chat_pane.work_tree.borrow();
        let tree = tree.as_ref().ok_or("작업 트리가 닫혔습니다.")?;
        tree.protection_row(store)?.filter(|(current, path, kind, _)| {
            *current == token && *path == parent && matches!(kind, WorkTreeItemKind::Folder)
        }).ok_or("선택한 작업 폴더가 바뀌었습니다.")?;
        let child = store.import_work_document_copy(workspace, revision, &parent, identity, &source)?;
        if tree.publish_added_row(store, token, child, FolderEntryKind::File).is_err() {
            let _ = tree.reload(store);
            self.set_notice(owner, "사본은 반입했지만 선택을 갱신하지 못했습니다. 작업 목록을 새로 고치세요.");
        } else {
            self.set_notice(owner, "작업 폴더에 문서 사본을 반입했습니다.");
        }
        Ok(())
    }

    fn create_work_tree_folder(
        &self, owner: HWND, token: isize, workspace: WorkspaceId, revision: u64,
        parent: FolderRelativePath, identity: LinkedFileIdentity,
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let Some(name) = crate::story_dialog::edit_single_line(owner, "새 작업 폴더", "새 폴더 이름", "")?
            else { return Ok(()) };
        if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()) }
        let mut fresh = WorkspaceSession::existing(workspace_session_fixture())?.ok_or("업무가 바뀌었습니다.")?;
        let store = fresh.store_mut();
        let tree = self.chat_pane.work_tree.borrow();
        let tree = tree.as_ref().ok_or("작업 트리가 닫혔습니다.")?;
        tree.protection_row(store)?.filter(|(current, path, kind, _)| {
            *current == token && *path == parent && matches!(kind, WorkTreeItemKind::Folder)
        }).ok_or("선택한 작업 폴더가 바뀌었습니다.")?;
        let child = store.create_work_subfolder(workspace, revision, &parent, identity, &name)?;
        if tree.publish_added_row(store, token, child, FolderEntryKind::Directory).is_err() {
            let _ = tree.reload(store);
            self.set_notice(owner, "폴더는 만들었지만 선택을 갱신하지 못했습니다. 작업 목록을 새로 고치세요.");
        } else {
            self.set_notice(owner, "작업 폴더를 만들었습니다.");
        }
        Ok(())
    }

    fn move_work_tree_document(
        &self, owner: HWND, token: isize, workspace: WorkspaceId, revision: u64,
        path: FolderRelativePath, identity: LinkedFileIdentity,
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let Some(target) = crate::folder_picker::pick_work_destination(owner, windows::core::w!("작업 문서를 이동할 폴더 선택"))? else { return Ok(()) };
        if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()) }
        let mut session = WorkspaceSession::existing(workspace_session_fixture())?.ok_or("업무가 바뀌었습니다.")?;
        let store = session.store_mut();
        if store.state().active_workspace() != Some(workspace) || store.state().revision() != revision {
            return Err("업무가 바뀌었습니다.".into());
        }
        let held = self.selected_work_document(store, token, &path, identity)?;
        let source = held.path().to_owned();
        let root = store.resolve_work_root_directory(workspace, &FolderRelativePath::root())?;
        let target = store.resolve_work_root_save_parent(workspace, &target)
            .map_err(|_| "현재 업무 작업 폴더 안의 실제 폴더를 선택하세요.")?;
        let parent = FolderRelativePath::parse(target.path().strip_prefix(root.path())?)?;
        let destination = FolderRelativePath::parse(&parent.as_path().join(path.as_path().file_name().ok_or("파일 이름이 없습니다.")?))?;
        let prepared = store.prepare_document_move(workspace, path, &parent)?;
        if store.state().revision() != revision { return Err("업무가 바뀌었습니다.".into()) }
        drop(held);
        self.rename_work_document_binding(store, prepared.into(), &source)?;
        let updated = self.chat_pane.work_tree.borrow().as_ref()
            .is_some_and(|tree| tree.reload_select_file(store, &destination).is_ok());
        self.refresh_file_view(owner);
        self.set_notice(owner, if updated { "작업 문서를 이동했습니다." }
            else { "이동은 완료했지만 목록 선택을 복원하지 못했습니다. 작업 문서 목록을 새로 고치세요." });
        Ok(())
    }

    fn selected_work_document(
        &self, store: &WorkspaceStore, token: isize, path: &FolderRelativePath, identity: LinkedFileIdentity,
    ) -> std::result::Result<OpenedWorkspaceFile, Box<dyn std::error::Error>> {
        let tree = self.chat_pane.work_tree.borrow();
        let (_, _, _, file) = tree.as_ref().ok_or("작업 트리가 닫혔습니다.")?.protection_row(store)?
            .filter(|(current, relative, ..)| *current == token && relative == path)
            .ok_or("선택한 작업 항목이 바뀌었습니다.")?;
        let held = file.ok_or("선택한 작업 문서가 바뀌었습니다.")?;
        if held.identity()? != identity { return Err("선택한 작업 문서가 바뀌었습니다.".into()) }
        Ok(held)
    }

    fn duplicate_work_tree_document(
        &self, owner: HWND, token: isize, workspace: WorkspaceId, revision: u64,
        path: FolderRelativePath, identity: LinkedFileIdentity, choose_folder: bool,
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let destination = if choose_folder {
            let Some(directory) = crate::folder_picker::pick_work_destination(owner, windows::core::w!("저장본 사본을 만들 작업 폴더 선택"))?
                else { return Ok(()) };
            if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()) }
            let session = WorkspaceSession::existing(workspace_session_fixture())?.ok_or("업무가 바뀌었습니다.")?;
            let store = session.store();
            if store.state().active_workspace() != Some(workspace) || store.state().revision() != revision {
                return Err("업무가 바뀌었습니다.".into());
            }
            Some(store.resolve_work_root_save_parent(workspace, &directory)
                .map_err(|_| "현재 업무 작업 폴더 안의 실제 폴더를 선택하세요.")?)
        } else {
            None
        };
        let name = path.as_path().file_name().and_then(|name| name.to_str()).ok_or("문서 이름을 읽을 수 없습니다.")?;
        let Some(new_name) = crate::story_dialog::edit_single_line(
            owner, "작업 문서 저장본 사본 만들기", "사본 이름 (확장자 포함)", name,
        )? else { return Ok(()) };
        if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()); }
        let mut fresh = WorkspaceSession::existing(workspace_session_fixture())?.ok_or("업무가 바뀌었습니다.")?;
        let store = fresh.store_mut();
        let held = self.selected_work_document(store, token, &path, identity)?;
        let target = store.duplicate_work_document_to(workspace, revision, &path, &held, &new_name, destination.as_ref())?;
        drop(held);
        let selected = self.chat_pane.work_tree.borrow().as_ref()
            .is_some_and(|tree| tree.reload_select_file(store, &target).is_ok());
        self.set_notice(owner, if selected { "저장본 사본을 만들었습니다." }
            else { "저장본 사본을 만들었습니다. 작업 목록을 새로 고치세요." });
        Ok(())
    }

    fn rename_work_tree_document(
        &self, owner: HWND, token: isize, workspace: WorkspaceId, revision: u64,
        path: FolderRelativePath, identity: LinkedFileIdentity,
    ) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let name = path.as_path().file_name().and_then(|name| name.to_str()).ok_or("문서 이름을 읽을 수 없습니다.")?;
        let Some(new_name) = crate::story_dialog::edit_single_line(owner, "작업 문서 이름 변경", "확장자를 포함한 새 이름", name)?
            else { return Ok(()) };
        if !unsafe { IsWindow(Some(owner)).as_bool() } { return Ok(()) }
        let mut fresh = WorkspaceSession::existing(workspace_session_fixture())?.ok_or("업무가 바뀌었습니다.")?;
        let store = fresh.store_mut();
        if store.state().active_workspace() != Some(workspace) || store.state().revision() != revision {
            return Err("업무가 바뀌었습니다.".into());
        }
        let held = self.selected_work_document(store, token, &path, identity)?;
        let source = held.path().to_owned();
        let prepared = store.prepare_document_rename(workspace, path.clone(), &new_name)?;
        if store.state().revision() != revision { return Err("업무가 바뀌었습니다.".into()) }
        let destination = FolderRelativePath::parse(&path.as_path().parent().ok_or("상위 폴더가 없습니다.")?.join(new_name))?;
        drop(held);
        self.rename_work_document_binding(store, prepared, &source)?;
        let tree = self.chat_pane.work_tree.borrow();
        let updated = tree.as_ref().is_some_and(|tree| {
            if tree.publish_renamed_row(token, destination).is_ok() { return true; }
            let _ = tree.reload(store);
            false
        });
        drop(tree);
        self.refresh_file_view(owner);
        self.set_notice(owner, if updated { "작업 문서 이름을 변경했습니다." }
            else { "이름은 변경됐지만 목록 선택을 복원하지 못했습니다. 작업 문서 목록을 새로 고치세요." });
        Ok(())
    }

    fn rename_work_document_binding(
        &self, store: &mut WorkspaceStore, prepared: jueony_editor_native::workspaces::PreparedDocumentRename,
        source: &Path,
    ) -> std::io::Result<()> {
        let matches = |preview: &Preview| preview.file_path().is_some_and(|path| {
            path == source || path.canonicalize().is_ok_and(|canonical| canonical == source)
        });
        let mut active = self.preview.borrow_mut();
        let active_matches = matches(&active);
        let mut tabs = self.tabs.borrow_mut();
        let mut parked = tabs.as_mut().and_then(|tabs| {
            let session = &mut tabs.session;
            let mut ids = session.entries().iter().map(|entry| entry.id)
                .filter(|id| session.parked_preview(*id).is_some_and(matches));
            let first = ids.next()?;
            Some((first, ids.next().is_some()))
        });
        if parked.is_some_and(|(_, multiple)| multiple || active_matches) {
            return Err(std::io::Error::other("같은 파일을 연 탭이 여러 개입니다. 중복 탭을 닫은 뒤 다시 시도하세요."));
        }
        if active_matches {
            active.rename_workspace_binding(store, prepared)?;
            self.document_view.take();
        } else if let Some((id, _)) = parked.take() {
            let document = tabs.as_mut().and_then(|tabs| tabs.session.parked_document_mut(id))
                .ok_or_else(|| std::io::Error::other("선택한 문서 탭이 바뀌었습니다."))?;
            document.preview.rename_workspace_binding(store, prepared)?;
            document.document_view.take();
        } else {
            store.commit_document_rename(prepared)?;
        }
        Ok(())
    }

    pub(in crate::window) fn refresh_work_tree_from_menu(&self, owner: HWND) {
        if !self.begin_file_prompt(owner) { return; }
        let result = (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
            let tree = self.chat_pane.work_tree.borrow();
            let tree = tree.as_ref().ok_or("업무 패널을 먼저 여세요.")?;
            match WorkspaceSession::existing(workspace_session_fixture()) {
                Ok(Some(session)) => tree.reload(session.store())?,
                Ok(None) => tree.clear(),
                Err(error) => {
                    tree.clear();
                    return Err(error);
                }
            }
            Ok(())
        })();
        self.end_file_prompt(owner);
        match result {
            Ok(()) => self.set_notice(owner, "작업 문서 목록을 새로 고쳤습니다."),
            Err(error) => self.set_notice(owner, error.to_string()),
        }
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
                if unsafe { IsWindow(Some(owner)).as_bool() } { self.tsf_update(owner); }
                if let Err(error) = result {
                    self.set_notice(owner, format!("작업 문서 명령을 완료할 수 없습니다. {error}"));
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
    use jueony_editor_native::workspaces::WorkspaceCommand;
    use windows::Win32::UI::Controls::{TVE_EXPAND, TVGN_CARET, TVGN_CHILD, TVGN_ROOT, TVM_EXPAND,
        TVM_ENSUREVISIBLE, TVM_GETITEMRECT, TVM_GETNEXTITEM, TVM_SELECTITEM};

    #[test]
    fn workspace_work_tree_opens_protected_hwp_hwpx_and_rejects_old_rows() {
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            EndMenu, EnumThreadWindows, GetClassNameW, GetWindowRect, GetWindowThreadProcessId,
            IsWindowVisible,
        };

        thread_local! {
            static MENU_RECT: Cell<Option<RECT>> = const { Cell::new(None) };
        }

        unsafe extern "system" fn find_popup(hwnd: HWND, _: LPARAM) -> windows::core::BOOL {
            let mut class = [0u16; 24];
            let length = unsafe { GetClassNameW(hwnd, &mut class) };
            if length > 0 && String::from_utf16_lossy(&class[..length as usize]) == "#32768"
                && unsafe { IsWindowVisible(hwnd) }.as_bool()
            {
                let mut rect = RECT::default();
                if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
                    MENU_RECT.set(Some(rect));
                    return false.into();
                }
            }
            true.into()
        }

        unsafe extern "system" fn observe_then_cancel(owner: HWND, _: u32, timer: usize, _: u32) {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                let thread = GetWindowThreadProcessId(owner, None);
                let _ = EnumThreadWindows(thread, Some(find_popup), LPARAM(0));
                let _ = EndMenu();
            }
        }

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
            let context_point = || {
                assert!(unsafe { IsWindowVisible(control) }.as_bool(), "work tree is hidden");
                let row = message(TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
                assert_ne!(row, 0);
                message(TVM_ENSUREVISIBLE, 0, row);
                // TVM_GETITEMRECT reads the item handle from the start of the RECT.
                let mut storage = [0isize; 4];
                storage[0] = row;
                assert_ne!(message(TVM_GETITEMRECT, 1, storage.as_mut_ptr() as isize), 0);
                let rect = unsafe { *storage.as_ptr().cast::<RECT>() };
                let mut client = RECT::default();
                unsafe { GetClientRect(control, &mut client).unwrap(); }
                let left = rect.left.max(client.left);
                let top = rect.top.max(client.top);
                let right = rect.right.min(client.right);
                let bottom = rect.bottom.min(client.bottom);
                assert!(left < right && top < bottom, "row {rect:?} is outside tree {client:?}");
                let mut point = POINT { x: left + (right - left) / 2, y: top + (bottom - top) / 2 };
                assert!(unsafe { ClientToScreen(control, &mut point) }.as_bool());
                point
            };
            let select_context = |store: &WorkspaceStore, point| {
                state.chat_pane.work_tree.borrow().as_ref().unwrap().select_context_row(store, point)
            };
            let work_area = |point| {
                let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONULL) };
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                assert!(unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool());
                info.rcWork
            };
            let check_popup = |point| {
                let work = work_area(point);
                assert!(MENU_RECT.take().is_none());
                let timer = unsafe { SetTimer(Some(owner), 0x936, 100, Some(observe_then_cancel)) };
                assert_ne!(timer, 0);
                let result = state.work_tree_protection_menu(owner, point);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                result.unwrap();
                let popup = MENU_RECT.take().expect("native work-tree popup was not observed");
                assert!(popup.left < popup.right && popup.top < popup.bottom);
                assert!(popup.left >= work.left && popup.top >= work.top
                    && popup.right <= work.right && popup.bottom <= work.bottom,
                    "popup {popup:?} exceeds work area {work:?}");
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
            let mut frame = RECT::default();
            unsafe { GetWindowRect(owner, &mut frame).unwrap(); }
            let initial_frame = frame;
            let work = work_area(context_point());
            // The tree folds below 560 client DIPs. Keep the narrower frames above that
            // threshold after scaling and accounting for the non-client frame.
            for (dpi, width_dip) in [(96, 760), (144, 620), (192, 590), (96, 760)] {
                let width = width_dip * dpi as i32 / 96;
                frame.right = work.right - 4;
                frame.bottom = work.bottom - 4;
                frame.left = frame.right - width.min(work.right - work.left - 8);
                frame.top = frame.bottom - 420.min(work.bottom - work.top - 8);
                TEST_WINDOW_DPI.set(Some((owner, dpi)));
                unsafe {
                    SendMessageW(owner, WM_DPICHANGED, Some(WPARAM((dpi | dpi << 16) as usize)),
                        Some(LPARAM(&frame as *const RECT as isize)));
                }
                let point = context_point();
                assert!(select_context(&store, point).unwrap(), "context row at {dpi} DPI");
                check_popup(point);
            }
            // The former 760px test frame at 144 DPI is intentionally too narrow.
            let last_visible_point = context_point();
            frame.left = frame.right - 760.min(work.right - work.left - 8);
            TEST_WINDOW_DPI.set(Some((owner, 144)));
            unsafe {
                SendMessageW(owner, WM_DPICHANGED, Some(WPARAM((144 | 144 << 16) as usize)),
                    Some(LPARAM(&frame as *const RECT as isize)));
            }
            assert!(!unsafe { IsWindowVisible(control) }.as_bool());
            assert!(!select_context(&store, last_visible_point).unwrap());
            TEST_WINDOW_DPI.take();
            unsafe {
                SetWindowPos(owner, None, initial_frame.left, initial_frame.top,
                    initial_frame.right - initial_frame.left, initial_frame.bottom - initial_frame.top,
                    SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
            }
            let first_point = context_point();
            assert!(select_context(&store, first_point).unwrap());
            press_enter();
            check(&first_path, "첫 문서");
            check_protection("첫 문서");
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
            assert!(select_context(&store, first_point).is_err());
            press_enter();
            check(&first_path, "첫 문서");
            check_protection("첫 문서");
            state.refresh_workspace_pane_label();
            select_first_document();
            let second_point = context_point();
            assert!(select_context(&store, second_point).unwrap());
            check_popup(second_point);
            press_enter();
            check(&second_path, "둘째 문서");
            check_protection("둘째 문서");
            assert_eq!(std::fs::read(&first_path).unwrap(), sources[0]);
            assert_eq!(std::fs::read(&second_path).unwrap(), sources[1]);
            unsafe { SendMessageW(owner, WM_CLOSE, None, None); }
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        });
    }
    struct RenameReply {
        name: String,
        protect: Option<(PathBuf, WorkspaceId, FolderRelativePath)>,
        cancel: bool,
        attempts: u32,
    }

    thread_local! {
        static RENAME_REPLY: Cell<Option<RenameReply>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn answer_rename(owner: HWND, _: u32, timer: usize, _: u32) {
        use windows::Win32::UI::WindowsAndMessaging::{
            GW_ENABLEDPOPUP, GetDlgItem, GetWindow, IDCANCEL, IDOK, PostQuitMessage, SetDlgItemTextW,
        };
        let Some(mut reply) = RENAME_REPLY.take() else { return };
        let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok()
            .filter(|&dialog| dialog != owner && unsafe { GetDlgItem(Some(dialog), 610) }.is_ok());
        let Some(dialog) = dialog else {
            reply.attempts += 1;
            if reply.attempts < 120 { RENAME_REPLY.set(Some(reply)); }
            else { unsafe { let _ = KillTimer(Some(owner), timer); PostQuitMessage(1); } }
            return;
        };
        if let Some((profile, workspace, relative)) = reply.protect {
            let store = WorkspaceStore::open(&profile).unwrap();
            let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
            let mutations = WorkspaceMutations::for_workspace(root, &profile, workspace).unwrap();
            if relative.as_path().as_os_str().is_empty() {
                mutations.protect_directory(&relative, true).unwrap();
            } else {
                mutations.protect_file(&relative, true).unwrap();
            }
        }
        let value: Vec<_> = reply.name.encode_utf16().chain([0]).collect();
        let command = if reply.cancel { IDCANCEL } else { IDOK };
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            SetDlgItemTextW(dialog, 610, PCWSTR(value.as_ptr())).unwrap();
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
        }
    }

    #[test]
    fn nr24_copy_saved_document_to_folder_preserves_dirty_source() {
        window_tabs_test::on_worker_desktop("nr24_copy_saved_document_to_folder", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            let root = scratch.path().join("work");
            let dest = root.join("사본");
            std::fs::create_dir_all(&dest).unwrap();
            store.set_work_root(workspace, Some(&root)).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.enable_document_tabs(owner).unwrap();
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.toggle_workspace_pane(owner);
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            for (ext, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                let name = format!("원본.{ext}");
                let copy_name = format!("배포본.{ext}");
                let source = FolderRelativePath::parse(Path::new(&name)).unwrap();
                let prior = root.join(&name);
                let published = dest.join(&copy_name);
                let bytes = editor.encode_document(blank, format).unwrap();
                std::fs::write(&prior, &bytes).unwrap();
                assert!(state.create_document_tab(owner, Some(prior.clone())));
                state.preview.borrow_mut().committed_unit('한' as u16);
                let dirty_version = state.preview.borrow().text_snapshot().unwrap().version;
                let select = || state.chat_pane.work_tree.borrow().as_ref().unwrap().protection_row(&store).unwrap().unwrap();
                state.chat_pane.work_tree.borrow().as_ref().unwrap().reload_select_file(&store, &source).unwrap();
                let run = |folder: &Path, cancel_picker: bool, name_reply: Option<bool>| {
                    let (token, path, _, held) = select();
                    let identity = held.unwrap().identity().unwrap();
                    let timer = name_reply.map(|cancel| {
                        RENAME_REPLY.set(Some(RenameReply { name: copy_name.clone(), protect: None, cancel, attempts: 0 }));
                        let timer = unsafe { SetTimer(Some(owner), 177, 25, Some(answer_rename)) };
                        assert_ne!(timer, 0);
                        timer
                    });
                    crate::folder_picker::MOVE_DESTINATION.set(Some((folder.to_owned(), cancel_picker)));
                    let result = state.duplicate_work_tree_document(owner, token, workspace, store.state().revision(), path, identity, true);
                    if let Some(timer) = timer {
                        unsafe { let _ = KillTimer(Some(owner), timer); }
                        assert!(RENAME_REPLY.take().is_none(), "{result:?}");
                    }
                    assert!(crate::folder_picker::MOVE_DESTINATION.take().is_none());
                    result
                };
                if format == DocumentFormat::Hwp {
                    run(&dest, true, None).unwrap();
                    assert!(run(scratch.path(), false, None).is_err());
                    run(&dest, false, Some(true)).unwrap();
                    assert!(!published.exists());
                    std::fs::write(&published, b"occupied").unwrap();
                    assert!(run(&dest, false, Some(false)).is_err());
                    assert_eq!(std::fs::read(&published).unwrap(), b"occupied");
                    std::fs::remove_file(&published).unwrap();
                    let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
                    let policy = WorkspaceMutations::for_workspace(configured, &profile, workspace).unwrap();
                    let folder = FolderRelativePath::parse(Path::new("사본")).unwrap();
                    policy.protect_directory(&folder, true).unwrap();
                    assert!(run(&dest, false, Some(false)).is_err());
                    assert!(!published.exists());
                    policy.protect_directory(&folder, false).unwrap();
                }
                run(&dest, false, Some(false)).unwrap();
                assert_eq!(select().1.as_path(), Path::new("사본").join(&copy_name));
                assert_eq!(std::fs::read(&published).unwrap(), bytes);
                assert_eq!(std::fs::read(&prior).unwrap(), bytes);
                let preview = state.preview.borrow();
                assert!(preview.has_unsaved_changes());
                let bound_source = preview.file_path().expect("the dirty tab must stay bound to its source");
                assert_eq!(bound_source.canonicalize().unwrap(), prior.canonicalize().unwrap());
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!(snapshot.version, dirty_version);
                assert_eq!(snapshot.text, "한");
            }
            drop(window);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        });
    }

    #[test]
    fn nr24_move_work_tree_picker_preserves_dirty_document_and_selects_moved_row() {
        window_tabs_test::on_worker_desktop("nr24_move_work_tree_picker", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            let root = scratch.path().join("work");
            let nested = root.join("folder").join("nested");
            std::fs::create_dir_all(&nested).unwrap();
            store.set_work_root(workspace, Some(&root)).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.enable_document_tabs(owner).unwrap();
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.toggle_workspace_pane(owner);
            for ext in ["hwp", "hwpx"] {
                let name = format!("문서.{ext}");
                let prior = root.join(&name);
                let published = nested.join(&name);
                let source = FolderRelativePath::parse(Path::new(&name)).unwrap();
                let mut editor = open();
                let blank = editor.create_document().unwrap();
                let (_, history) = editor.save_document_with_automatic_history(blank, Some(prior.clone()), &mut store, workspace).unwrap();
                history.unwrap();
                let git_id = editor.workspace_history_document_id(blank, &mut store, workspace).unwrap().unwrap();
                let bytes = std::fs::read(&prior).unwrap();
                assert!(state.create_document_tab(owner, Some(prior.clone())));
                let active = state.active_document_tab().unwrap();
                state.preview.borrow_mut().committed_unit('한' as u16);
                let snapshot = || {
                    let preview = state.preview.borrow();
                    let s = preview.text_snapshot().unwrap();
                    (s.version, s.text.to_owned(), s.caret, s.anchor)
                };
                let dirty = snapshot();
                state.chat_pane.work_tree.borrow().as_ref().unwrap().reload_select_file(&store, &source).unwrap();
                let selection = || state.chat_pane.work_tree.borrow().as_ref().unwrap().protection_row(&store).unwrap().unwrap();
                let run = |target: &Path, cancel| {
                    let (token, path, _, held) = selection();
                    let identity = held.unwrap().identity().unwrap();
                    crate::folder_picker::MOVE_DESTINATION.set(Some((target.to_owned(), cancel)));
                    let result = state.move_work_tree_document(owner, token, workspace, store.state().revision(), path, identity);
                    assert!(crate::folder_picker::MOVE_DESTINATION.take().is_none());
                    result
                };
                run(&nested, true).unwrap();
                assert!(run(scratch.path(), false).is_err());
                std::fs::write(&published, b"occupied").unwrap();
                assert!(run(&nested, false).is_err());
                assert_eq!(std::fs::read(&published).unwrap(), b"occupied");
                std::fs::remove_file(&published).unwrap();
                let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
                let locks = WorkspaceMutations::for_workspace(configured, &profile, workspace).unwrap();
                let parent = FolderRelativePath::parse(Path::new("folder")).unwrap();
                locks.protect_directory(&parent, true).unwrap();
                assert!(run(&nested, false).is_err());
                locks.protect_directory(&parent, false).unwrap();
                assert!(state.create_document_tab(owner, Some(prior.clone())));
                let duplicate = run(&nested, false).unwrap_err();
                assert!(duplicate.to_string().contains("중복 탭"));
                state.close_active_tab(owner);
                assert_eq!(state.active_document_tab(), Some(active));
                assert_eq!(std::fs::read(&prior).unwrap(), bytes);
                assert_eq!(snapshot(), dirty);
                assert!(!published.exists());
                run(&nested, false).unwrap();
                assert_eq!(snapshot(), dirty);
                assert!(!prior.exists());
                assert_eq!(std::fs::read(&published).unwrap(), bytes);
                assert_eq!(selection().1.as_path(), Path::new("folder").join("nested").join(&name));
                assert!(state.create_document_tab(owner, None));
                run(&root, false).unwrap();
                assert_eq!(selection().1, source);
                assert!(!published.exists());
                state.cycle_document_tab(owner, true);
                assert_eq!(state.active_document_tab(), Some(active));
                assert_eq!(snapshot(), dirty);
                assert!(state.preview.borrow().has_unsaved_changes());
                assert_eq!(state.preview.borrow().file_path(), Some(prior.canonicalize().unwrap().as_path()));
                state.preview.borrow_mut().restore_history(false);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
                state.preview.borrow_mut().restore_history(true);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "한");
                state.preview.borrow_mut().save_workspace_file(None, &profile, workspace).unwrap();
                assert_eq!(state.preview.borrow().workspace_history_document_id(&mut store, workspace).unwrap(), Some(git_id));
                let saved = editor.open_file(prior).unwrap();
                assert_eq!(editor.paragraph(saved, Paragraph { section: 0, index: 0 }).unwrap(), "한");
            }
            drop(window);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        });
    }

    #[test]
    fn nr24_rename_work_tree_dialog_owns_selection_and_preserves_open_tabs() {
        window_tabs_test::on_worker_desktop("nr24_rename_work_tree_dialog", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            let root = scratch.path().join("work");
            std::fs::create_dir(&root).unwrap();
            store.set_work_root(workspace, Some(&root)).unwrap();
            for ext in ["hwp", "hwpx"] {
                let name = format!("문서.{ext}");
                let renamed = format!("변경.{ext}");
                let occupied = format!("기존.{ext}");
                let prior = root.join(&name);
                let published = root.join(&renamed);
                let mut editor = open();
                let blank = editor.create_document().unwrap();
                let (_, history) = editor.save_document_with_automatic_history(blank, Some(prior.clone()), &mut store, workspace).unwrap();
                history.unwrap();
                let git_id = editor.workspace_history_document_id(blank, &mut store, workspace).unwrap().unwrap();
                let bytes = std::fs::read(&prior).unwrap();
                std::fs::write(root.join(&occupied), &bytes).unwrap();

                let window = Window::create().unwrap();
                let state = &window.state;
                let owner = window.hwnd;
                state.enable_document_tabs(owner).unwrap();
                let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
                window.draw_initial_frame().unwrap();
                state.toggle_workspace_pane(owner);
                let control = state.chat_pane.work_tree.borrow().as_ref().unwrap().hwnd();
                let message = |msg, word, arg| unsafe { SendMessageW(control, msg, Some(WPARAM(word)), Some(LPARAM(arg))).0 };
                let top = message(TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
                assert_ne!(message(TVM_EXPAND, TVE_EXPAND.0 as usize, top), 0);
                let first = message(TVM_GETNEXTITEM, TVGN_CHILD as usize, top);
                let row = message(TVM_GETNEXTITEM, windows::Win32::UI::Controls::TVGN_NEXT as usize, first);
                assert_ne!(message(TVM_SELECTITEM, TVGN_CARET as usize, row), 0);
                let run = |new_name: &str, cancel: bool, late_protection: bool| {
                    let (token, path, _, held) = state.chat_pane.work_tree.borrow().as_ref().unwrap()
                        .protection_row(&store).unwrap().unwrap();
                    let held = held.unwrap();
                    let identity = held.identity().unwrap();
                    drop(held);
                    let protect = late_protection.then(|| (profile.clone(), workspace, path.clone()));
                    RENAME_REPLY.set(Some(RenameReply { name: new_name.into(), protect, cancel, attempts: 0 }));
                    let timer = unsafe { SetTimer(Some(owner), 177, 25, Some(answer_rename)) };
                    assert_ne!(timer, 0);
                    let result = state.rename_work_tree_document(owner, token, workspace, store.state().revision(), path, identity);
                    unsafe { let _ = KillTimer(Some(owner), timer); }
                    assert!(RENAME_REPLY.take().is_none(), "{new_name}, cancel={cancel}, late={late_protection}: {result:?}");
                    result
                };
                run(&renamed, true, false).unwrap();
                assert!(run(&occupied, false, false).is_err());
                assert!(run(&renamed, false, true).is_err());
                assert_eq!(std::fs::read(&prior).unwrap(), bytes);
                assert_eq!(std::fs::read(root.join(&occupied)).unwrap(), bytes);
                assert!(!published.exists());

                let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
                let relative = FolderRelativePath::parse(Path::new(&name)).unwrap();
                WorkspaceMutations::for_workspace(configured, &profile, workspace).unwrap()
                    .protect_file(&relative, false).unwrap();
                run(&renamed, false, false).unwrap();
                assert!(!prior.exists());
                assert_eq!(std::fs::read(&published).unwrap(), bytes);
                assert_eq!(message(TVM_GETNEXTITEM, TVGN_CARET as usize, 0), row);

                let WorkTreeEvent::Open(selected) = state.chat_pane.work_tree.borrow().as_ref().unwrap()
                    .activate(&store).unwrap() else { panic!("renamed row was not activated") };
                assert_eq!(selected.path(), published.canonicalize().unwrap());
                drop(selected);
                assert!(state.create_document_tab(owner, Some(published.clone())));
                let current_path = |name: &str| root.join(name).canonicalize().unwrap();
                let clean = format!("정리.{ext}");
                run(&clean, false, false).unwrap();
                assert_eq!(state.preview.borrow().file_path(), Some(current_path(&clean).as_path()));
                assert!(!state.preview.borrow().has_unsaved_changes());
                assert!(!published.exists());
                let active = state.active_document_tab().unwrap();
                assert!(state.create_document_tab(owner, None));
                let parked_clean = format!("보관.{ext}");
                run(&parked_clean, false, false).unwrap();
                state.cycle_document_tab(owner, true);
                assert_eq!(state.active_document_tab(), Some(active));
                assert_eq!(state.preview.borrow().file_path(), Some(current_path(&parked_clean).as_path()));
                assert!(!state.preview.borrow().has_unsaved_changes());
                state.preview.borrow_mut().committed_unit('A' as u16);
                let snapshot = || {
                    let preview = state.preview.borrow();
                    let s = preview.text_snapshot().unwrap();
                    (s.version, s.text.to_owned(), s.caret, s.anchor)
                };
                let dirty = snapshot();
                let active_dirty = format!("편집중.{ext}");
                run(&active_dirty, false, false).unwrap();
                assert_eq!(snapshot(), dirty);
                let next = format!("재변경.{ext}");
                state.change_tab_during_test_prompt(owner);
                run(&next, false, false).unwrap();
                assert!(state.preview.borrow().file_path().is_none());
                assert_eq!(std::fs::read(root.join(&next)).unwrap(), bytes);
                assert!(!root.join(&clean).exists());
                assert!(!root.join(&parked_clean).exists());
                assert!(!root.join(&active_dirty).exists());
                state.cycle_document_tab(owner, true);
                assert_eq!(state.active_document_tab(), Some(active));
                assert_eq!(snapshot(), dirty);
                assert!(state.preview.borrow().has_unsaved_changes());
                assert_eq!(state.preview.borrow().file_path(), Some(current_path(&next).as_path()));
                state.preview.borrow_mut().restore_history(false);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "");
                state.preview.borrow_mut().restore_history(true);
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, "A");
                assert_eq!(state.preview.borrow().workspace_history_document_id(&mut store, workspace).unwrap(), Some(git_id.clone()));
                state.preview.borrow_mut().save_workspace_file(None, &profile, workspace).unwrap();
                assert_eq!(state.preview.borrow().workspace_history_document_id(&mut store, workspace).unwrap(), Some(git_id));
                assert!(!state.preview.borrow().has_unsaved_changes());
                let mut reader = open();
                let saved = reader.open_file(root.join(&next)).unwrap();
                assert_eq!(reader.paragraph(saved, Paragraph { section: 0, index: 0 }).unwrap(), "A");
                drop(window);
                // The owner posts WM_QUIT on destruction; isolate the next fixture's modal loop.
                use windows::Win32::UI::WindowsAndMessaging::{PM_REMOVE, PeekMessageW, WM_QUIT};
                let mut message = MSG::default();
                unsafe { let _ = PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE); }
                std::fs::remove_file(root.join(occupied)).unwrap();
                std::fs::remove_file(root.join(next)).unwrap();
            }
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        });
    }
    #[test]
    fn nr24_create_folder_uses_native_dialog_and_selects_child() {
        window_tabs_test::on_worker_desktop("nr24_create_folder_uses_native_dialog_and_selects_child", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            let root = scratch.path().join("work");
            std::fs::create_dir(&root).unwrap();
            store.set_work_root(workspace, Some(&root)).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.toggle_workspace_pane(owner);
            let control = state.chat_pane.work_tree.borrow().as_ref().unwrap().hwnd();
            let send = |message, word, param| unsafe { SendMessageW(control, message, Some(WPARAM(word)), Some(LPARAM(param))).0 };
            let root_row = send(TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
            assert_ne!(send(TVM_SELECTITEM, TVGN_CARET as usize, root_row), 0);
            let selected = || state.chat_pane.work_tree.borrow().as_ref().unwrap().protection_row(&store).unwrap().unwrap();
            let (token, parent, _, _) = selected();
            let identity = store.resolve_work_root_directory(workspace, &parent).unwrap().identity().unwrap();
            let run = |name: &str, cancel, late: bool| {
                let protect = late.then(|| (profile.clone(), workspace, parent.clone()));
                RENAME_REPLY.set(Some(RenameReply { name: name.into(), cancel, protect, attempts: 0 }));
                let timer = unsafe { SetTimer(Some(owner), 177, 25, Some(answer_rename)) };
                assert_ne!(timer, 0);
                let result = state.create_work_tree_folder(owner, token, workspace, store.state().revision(), parent.clone(), identity);
                unsafe { let _ = KillTimer(Some(owner), timer); }
                assert!(RENAME_REPLY.take().is_none());
                result
            };
            run("취소", true, false).unwrap();
            assert!(!root.join("취소").exists());
            run("새 폴더", false, false).unwrap();
            assert!(root.join("새 폴더").is_dir());
            assert_eq!(selected().1.as_path(), Path::new("새 폴더"));
            assert_ne!(send(TVM_SELECTITEM, TVGN_CARET as usize, root_row), 0);
            assert!(run("새 폴더", false, false).is_err());
            assert!(root.join("새 폴더").is_dir());
            assert!(run("보호 중", false, true).is_err());
            assert!(!root.join("보호 중").exists());
            let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
            WorkspaceMutations::for_workspace(configured, &profile, workspace).unwrap()
                .protect_directory(&parent, false).unwrap();
            run("둘째", false, false).unwrap();
            assert_eq!(selected().1.as_path(), Path::new("둘째"));
            drop(window);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        });
    }
    #[test]
    fn nr24_import_copy_uses_native_picker_and_selects_copy() {
        window_tabs_test::on_worker_desktop("nr24_import_copy_uses_native_picker_and_selects_copy", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            let root = scratch.path().join("work");
            std::fs::create_dir(&root).unwrap();
            store.set_work_root(workspace, Some(&root)).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            let _ = unsafe { ShowWindow(owner, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.toggle_workspace_pane(owner);
            let control = state.chat_pane.work_tree.borrow().as_ref().unwrap().hwnd();
            let send = |message, word, param| unsafe { SendMessageW(control, message, Some(WPARAM(word)), Some(LPARAM(param))).0 };
            let root_row = send(TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
            let selected = || state.chat_pane.work_tree.borrow().as_ref().unwrap().protection_row(&store).unwrap().unwrap();
            let mut editor = open();
            let blank = editor.create_document().unwrap();
            for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                let name = format!("source.{extension}");
                let source = scratch.path().join(&name);
                let destination = root.join(&name);
                let bytes = editor.encode_document(blank, format).unwrap();
                std::fs::write(&source, &bytes).unwrap();
                assert_ne!(send(TVM_SELECTITEM, TVGN_CARET as usize, root_row), 0);
                let (token, parent, _, _) = selected();
                let identity = store.resolve_work_root_directory(workspace, &parent).unwrap().identity().unwrap();
                let run = |cancel| {
                    crate::file_dialog::modal_test::WORK_IMPORT_REQUEST.set(Some((source.clone(), cancel)));
                    let result = state.import_work_tree_copy(owner, token, workspace, store.state().revision(), parent.clone(), identity);
                    assert!(crate::file_dialog::modal_test::WORK_IMPORT_REQUEST.take().is_none());
                    result
                };
                run(true).unwrap();
                assert!(!destination.exists());
                let configured = store.state().workspace(workspace).unwrap().work_root().unwrap();
                let protection = WorkspaceMutations::for_workspace(configured, &profile, workspace).unwrap();
                assert!(!protection.directory_is_protected(&parent).unwrap());
                // The same selected row and revision were captured before the folder was locked.
                protection.protect_directory(&parent, true).unwrap();
                let denied = run(false).unwrap_err();
                assert_eq!(denied.downcast_ref::<std::io::Error>().map(std::io::Error::kind),
                    Some(std::io::ErrorKind::PermissionDenied));
                assert_eq!(selected().0, token);
                assert!(!destination.exists());
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
                protection.protect_directory(&parent, false).unwrap();
                run(false).unwrap();
                assert_eq!(selected().1.as_path(), Path::new(&name));
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
                assert_eq!(std::fs::read(&destination).unwrap(), bytes);
                assert_ne!(send(TVM_SELECTITEM, TVGN_CARET as usize, root_row), 0);
                assert!(run(false).is_err());
                assert_eq!(std::fs::read(&destination).unwrap(), bytes);
            }
            drop(window);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        });
    }
}
