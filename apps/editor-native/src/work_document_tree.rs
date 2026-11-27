use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fmt,
    path::Path,
};

use jueony_editor_native::workspaces::{
    FolderEntryKind, FolderRelativePath, LinkedFileIdentity, OpenedWorkspaceFile, WorkspaceRootError,
    WorkspaceId, WorkspaceStore,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::ScreenToClient,
        UI::{
            Controls::{
                HTREEITEM, ICC_TREEVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, NM_DBLCLK,
                NM_RETURN, NMHDR, NMTREEVIEWW, TVE_EXPAND, TVGN_CARET, TVI_LAST, TVI_ROOT, TVIF_CHILDREN,
                TVIF_PARAM, TVIF_TEXT, TVINSERTSTRUCTW, TVINSERTSTRUCTW_0, TVITEMEXW_CHILDREN, TVITEMW,
                TVHITTESTINFO, TVHT_ONITEM, TVM_DELETEITEM, TVM_GETITEMW, TVM_GETNEXTITEM, TVM_HITTEST,
                TVM_INSERTITEMW, TVM_SETITEMW, TVN_ITEMEXPANDINGW,
                TVN_SELCHANGEDW, TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT, WC_TREEVIEWW,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetMessagePos, HMENU, MoveWindow, SendMessageW, WS_BORDER, WS_CHILD,
                WS_TABSTOP, WS_VISIBLE, WINDOW_EX_STYLE,
            },
        },
    },
    core::{Error, PWSTR, w},
};
use jueony_editor_native::workspaces::WorkTreeItemKind;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Scope {
    workspace: WorkspaceId,
    revision: u64,
}

impl Scope {
    fn current(store: &WorkspaceStore) -> Option<Self> {
        let state = store.state();
        let workspace = state.active_workspace()?;
        state.workspace(workspace)?.work_root()?;
        Some(Self { workspace, revision: state.revision() })
    }
}

#[derive(Clone)]
struct Row {
    path: FolderRelativePath,
    kind: FolderEntryKind,
    expanded: bool,
}

struct SelectedFile {
    token: isize,
    identity: LinkedFileIdentity,
}

#[derive(Default)]
struct Rows {
    scope: Option<Scope>,
    items: HashMap<isize, Row>,
    selected_file: Option<SelectedFile>,
}

pub(crate) enum WorkTreeEvent {
    Ignored,
    Handled,
    Selected(Option<FolderRelativePath>),
    Open(OpenedWorkspaceFile),
}

#[derive(Debug)]
pub(crate) enum WorkTreeError {
    Windows(Error),
    Storage(WorkspaceRootError),
    StaleItem,
}

impl From<WorkspaceRootError> for WorkTreeError {
    fn from(error: WorkspaceRootError) -> Self {
        Self::Storage(error)
    }
}

impl fmt::Display for WorkTreeError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Windows(_) => output.write_str("작업 문서 트리를 표시할 수 없습니다."),
            Self::Storage(error) => error.fmt(output),
            Self::StaleItem => output.write_str("작업 문서 목록이 변경되었습니다. 목록을 새로 고치세요."),
        }
    }
}

impl std::error::Error for WorkTreeError {}

/// One owner-thread TreeView. The parent owns profile lookup and document opening.
pub(crate) struct WorkDocumentTree {
    window: HWND,
    rows: RefCell<Rows>,
    next_token: Cell<isize>,
    mutating: Cell<bool>,
}

impl WorkDocumentTree {
    pub(crate) fn create(parent: HWND, id: u16) -> Result<Self, WorkTreeError> {
        let classes = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TREEVIEW_CLASSES,
        };
        if !unsafe { InitCommonControlsEx(&classes) }.as_bool() {
            return Err(WorkTreeError::Windows(Error::from_thread()));
        }
        let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER
            | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT);
        let window = unsafe { CreateWindowExW(
            WINDOW_EX_STYLE::default(), WC_TREEVIEWW, w!("작업 문서"), style,
            0, 0, 0, 0, Some(parent), Some(HMENU(usize::from(id) as *mut _)), None, None,
        ) }.map_err(WorkTreeError::Windows)?;
        Ok(Self {
            window, rows: RefCell::new(Rows::default()), next_token: Cell::new(1),
            mutating: Cell::new(false),
        })
    }

    pub(crate) fn hwnd(&self) -> HWND { self.window }

    pub(crate) fn layout(&self, x: i32, y: i32, width: i32, height: i32) -> Result<(), WorkTreeError> {
        unsafe { MoveWindow(self.window, x, y, width.max(0), height.max(0), true) }
            .map_err(WorkTreeError::Windows)
    }

    /// Reload on a workspace or root change and on explicit refresh.
    pub(crate) fn reload(&self, store: &WorkspaceStore) -> Result<(), WorkTreeError> {
        self.clear();
        self.mutating.set(true);
        let result = self.reload_items(store);
        self.mutating.set(false);
        result
    }

    pub(crate) fn clear(&self) {
        self.rows.replace(Rows::default());
        self.mutating.set(true);
        self.send(TVM_DELETEITEM, WPARAM(0), LPARAM(TVI_ROOT.0));
        self.mutating.set(false);
    }

    fn reload_items(&self, store: &WorkspaceStore) -> Result<(), WorkTreeError> {
        let Some(scope) = Scope::current(store) else { return Ok(()) };
        let root_path = FolderRelativePath::root();
        let directory = store.resolve_work_root_directory(scope.workspace, &root_path)?;
        let path = directory.path();
        let title = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
        self.insert(TVI_ROOT, &title, root_path, FolderEntryKind::Directory)?;
        self.rows.borrow_mut().scope = Some(scope);
        Ok(())
    }

    /// Route WM_NOTIFY from this HWND. Return a nonzero owner result if expansion returns an error.
    ///
    /// The caller supplies a fresh store and a notification pointer valid for this message.
    pub(crate) unsafe fn notify(
        &self, notification: *const NMHDR, store: &WorkspaceStore,
    ) -> Result<WorkTreeEvent, WorkTreeError> {
        let Some(header) = (unsafe { notification.as_ref() }) else { return Ok(WorkTreeEvent::Ignored) };
        if header.hwndFrom != self.window || self.mutating.get() {
            return Ok(WorkTreeEvent::Ignored);
        }
        match header.code {
            TVN_ITEMEXPANDINGW => {
                // This notification carries an NMTREEVIEWW payload.
                let data = unsafe { &*notification.cast::<NMTREEVIEWW>() };
                if data.action != TVE_EXPAND {
                    return Ok(WorkTreeEvent::Ignored);
                }
                self.expand(store, data.itemNew.hItem, data.itemNew.lParam.0)?;
                Ok(WorkTreeEvent::Handled)
            }
            TVN_SELCHANGEDW => {
                let data = unsafe { &*notification.cast::<NMTREEVIEWW>() };
                self.select(store, data.itemNew.lParam.0)
            }
            NM_DBLCLK if self.double_click_on_caret() => self.activate(store),
            NM_RETURN => self.activate(store),
            _ => Ok(WorkTreeEvent::Ignored),
        }
    }

    fn scope(&self, store: &WorkspaceStore) -> Result<Scope, WorkTreeError> {
        self.rows.borrow().scope.filter(|scope| Some(*scope) == Scope::current(store))
            .ok_or(WorkTreeError::StaleItem)
    }

    fn row(&self, token: isize) -> Result<Row, WorkTreeError> {
        self.rows.borrow().items.get(&token).cloned().ok_or(WorkTreeError::StaleItem)
    }

    fn expand(&self, store: &WorkspaceStore, parent: HTREEITEM, token: isize) -> Result<(), WorkTreeError> {
        let scope = self.scope(store)?;
        let row = self.row(token)?;
        if row.kind != FolderEntryKind::Directory || row.expanded {
            return Ok(());
        }
        let listed = store.list_work_root(scope.workspace, &row.path)?;
        if listed.entries.is_empty() {
            let item = TVITEMW { mask: TVIF_CHILDREN, hItem: parent, cChildren: TVITEMEXW_CHILDREN(0), ..Default::default() };
            self.send(TVM_SETITEMW, WPARAM(0), LPARAM((&item as *const TVITEMW) as isize));
        }
        for entry in listed.entries {
            let title = entry.path.as_path().file_name().ok_or(WorkTreeError::StaleItem)?.to_string_lossy().into_owned();
            self.insert(parent, &title, entry.path, entry.kind)?;
        }
        if let Some(row) = self.rows.borrow_mut().items.get_mut(&token) {
            row.expanded = true;
        }
        Ok(())
    }

    fn select(&self, store: &WorkspaceStore, token: isize) -> Result<WorkTreeEvent, WorkTreeError> {
        self.rows.borrow_mut().selected_file = None;
        if token == 0 {
            return Ok(WorkTreeEvent::Selected(None));
        }
        let scope = self.scope(store)?;
        let row = self.row(token)?;
        if row.kind != FolderEntryKind::File {
            return Ok(WorkTreeEvent::Selected(None));
        }
        let file = store.open_work_root_file(scope.workspace, &row.path)?;
        let identity = file.identity()?;
        self.rows.borrow_mut().selected_file = Some(SelectedFile { token, identity });
        Ok(WorkTreeEvent::Selected(Some(row.path)))
    }

    fn double_click_on_caret(&self) -> bool {
        let position = unsafe { GetMessagePos() };
        let point = POINT { x: i32::from(position as i16), y: i32::from((position >> 16) as i16) };
        self.hit_item(point).is_some_and(|item| item == self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CARET as usize), LPARAM(0)))
    }

    fn hit_item(&self, point: POINT) -> Option<isize> {
        let mut hit = TVHITTESTINFO {
            pt: point,
            ..Default::default()
        };
        if !unsafe { ScreenToClient(self.window, &mut hit.pt) }.as_bool() {
            return None;
        }
        let item = self.send(TVM_HITTEST, WPARAM(0), LPARAM((&mut hit as *mut TVHITTESTINFO) as isize));
        (item != 0 && hit.flags.0 & TVHT_ONITEM.0 != 0).then_some(item)
    }

    pub(crate) fn select_context_row(&self, store: &WorkspaceStore, point: POINT) -> Result<bool, WorkTreeError> {
        self.scope(store)?;
        if !unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.window) }.as_bool() {
            return Ok(false);
        }
        let Some(item) = self.hit_item(point) else { return Ok(false) };
        if item != self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CARET as usize), LPARAM(0)) {
            self.send(windows::Win32::UI::Controls::TVM_SELECTITEM, WPARAM(TVGN_CARET as usize), LPARAM(item));
        }
        self.scope(store)?;
        Ok(self.hit_item(point) == Some(item)
            && self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CARET as usize), LPARAM(0)) == item)
    }

    pub(crate) fn protection_row(
        &self, store: &WorkspaceStore,
    ) -> Result<Option<(isize, FolderRelativePath, WorkTreeItemKind, Option<OpenedWorkspaceFile>)>, WorkTreeError> {
        self.scope(store)?;
        let item = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CARET as usize), LPARAM(0));
        if item == 0 { return Ok(None) }
        let mut info = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(item), ..Default::default() };
        if self.send(TVM_GETITEMW, WPARAM(0), LPARAM((&mut info as *mut TVITEMW) as isize)) == 0 {
            return Err(WorkTreeError::StaleItem);
        }
        let token = info.lParam.0;
        let row = self.row(token)?;

        let (kind, held) = if row.kind == FolderEntryKind::File {
            // Check the file identity captured when the TreeView selected this row.
            let WorkTreeEvent::Open(file) = self.activate(store)? else { return Err(WorkTreeError::StaleItem) };
            (WorkTreeItemKind::Document, Some(file))
        } else {
            (WorkTreeItemKind::Folder, None)
        };
        Ok(Some((token, row.path, kind, held)))
    }

    pub(crate) fn publish_added_row(
        &self, store: &WorkspaceStore, token: isize, destination: FolderRelativePath, kind: FolderEntryKind,
    ) -> Result<(), WorkTreeError> {
        use windows::Win32::UI::Controls::{TVGN_CHILD, TVGN_NEXT, TVM_EXPAND, TVM_SELECTITEM};
        let parent = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CARET as usize), LPARAM(0));
        let row = self.row(token)?;
        let row_token = |item| {
            let mut info = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(item), ..Default::default() };
            (self.send(TVM_GETITEMW, WPARAM(0), LPARAM((&mut info as *mut TVITEMW) as isize)) != 0)
                .then_some(info.lParam.0)
        };
        if parent == 0 || row_token(parent) != Some(token) || row.kind != FolderEntryKind::Directory {
            return Err(WorkTreeError::StaleItem);
        }
        let child = if row.expanded {
            let title = destination.as_path().file_name().ok_or(WorkTreeError::StaleItem)?.to_string_lossy().into_owned();
            self.insert(HTREEITEM(parent), &title, destination, kind)?
        } else {
            self.expand(store, HTREEITEM(parent), token)?;
            let mut child = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CHILD as usize), LPARAM(parent));
            while child != 0 {
                if row_token(child).and_then(|token| self.row(token).ok()).is_some_and(|row| row.path == destination && row.kind == kind) {
                    break;
                }
                child = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_NEXT as usize), LPARAM(child));
            }
            child
        };
        let indicator = TVITEMW { mask: TVIF_CHILDREN, hItem: HTREEITEM(parent),
            cChildren: TVITEMEXW_CHILDREN(1), ..Default::default() };
        self.send(TVM_SETITEMW, WPARAM(0), LPARAM((&indicator as *const TVITEMW) as isize));
        self.send(TVM_EXPAND, WPARAM(TVE_EXPAND.0 as usize), LPARAM(parent));
        if child == 0 || self.send(TVM_SELECTITEM, WPARAM(TVGN_CARET as usize), LPARAM(child)) == 0 {
            return Err(WorkTreeError::StaleItem);
        }
        Ok(())
    }

    pub(crate) fn reload_select_file(
        &self, store: &WorkspaceStore, destination: &FolderRelativePath,
    ) -> Result<(), WorkTreeError> {
        use windows::Win32::UI::Controls::{TVGN_CHILD, TVGN_NEXT, TVGN_ROOT, TVM_EXPAND, TVM_SELECTITEM};
        self.reload(store)?;
        let token_at = |item| {
            let mut info = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(item), ..Default::default() };
            (self.send(TVM_GETITEMW, WPARAM(0), LPARAM((&mut info as *mut TVITEMW) as isize)) != 0)
                .then_some(info.lParam.0).ok_or(WorkTreeError::StaleItem)
        };
        let mut item = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_ROOT as usize), LPARAM(0));
        let mut prefix = std::path::PathBuf::new();
        for component in destination.as_path().components() {
            let parent = item;
            self.expand(store, HTREEITEM(parent), token_at(parent)?)?;
            self.send(TVM_EXPAND, WPARAM(TVE_EXPAND.0 as usize), LPARAM(parent));
            prefix.push(component.as_os_str());
            item = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CHILD as usize), LPARAM(parent));
            while item != 0 && self.row(token_at(item)?)?.path.as_path() != prefix {
                item = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_NEXT as usize), LPARAM(item));
            }
            if item == 0 { return Err(WorkTreeError::StaleItem) }
        }
        if self.row(token_at(item)?)?.kind != FolderEntryKind::File
            || self.send(TVM_SELECTITEM, WPARAM(TVGN_CARET as usize), LPARAM(item)) == 0
        {
            return Err(WorkTreeError::StaleItem);
        }
        Ok(())
    }

    pub(crate) fn publish_renamed_row(
        &self, token: isize, destination: FolderRelativePath,
    ) -> Result<(), WorkTreeError> {
        let row = self.row(token)?;
        if row.kind != FolderEntryKind::File || self.rows.borrow().selected_file.as_ref()
            .is_none_or(|selected| selected.token != token)
        {
            return Err(WorkTreeError::StaleItem);
        }
        let item = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CARET as usize), LPARAM(0));
        let mut info = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(item), ..Default::default() };
        if item == 0 || self.send(TVM_GETITEMW, WPARAM(0), LPARAM((&mut info as *mut TVITEMW) as isize)) == 0
            || info.lParam.0 != token
        {
            return Err(WorkTreeError::StaleItem);
        }
        let name = destination.as_path().file_name().and_then(|name| name.to_str()).ok_or(WorkTreeError::StaleItem)?;
        let mut text: Vec<_> = name.encode_utf16().chain([0]).collect();
        info.mask = TVIF_TEXT;
        info.pszText = PWSTR(text.as_mut_ptr());
        if self.send(TVM_SETITEMW, WPARAM(0), LPARAM((&info as *const TVITEMW) as isize)) == 0 {
            return Err(WorkTreeError::StaleItem);
        }
        self.rows.borrow_mut().items.get_mut(&token).ok_or(WorkTreeError::StaleItem)?.path = destination;
        Ok(())
    }

    pub(crate) fn activate(&self, store: &WorkspaceStore) -> Result<WorkTreeEvent, WorkTreeError> {
        let scope = self.scope(store)?;
        let item = self.send(TVM_GETNEXTITEM, WPARAM(TVGN_CARET as usize), LPARAM(0));
        if item == 0 {
            return Ok(WorkTreeEvent::Handled);
        }
        let mut item = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(item), ..Default::default() };
        if self.send(TVM_GETITEMW, WPARAM(0), LPARAM((&mut item as *mut TVITEMW) as isize)) == 0 {
            return Err(WorkTreeError::StaleItem);
        }
        let token = item.lParam.0;
        let row = self.row(token)?;
        if row.kind != FolderEntryKind::File {
            return Ok(WorkTreeEvent::Handled);
        }
        let identity = self.rows.borrow().selected_file.as_ref()
            .filter(|file| file.token == token).map(|file| file.identity).ok_or(WorkTreeError::StaleItem)?;
        let file = store.open_work_root_file(scope.workspace, &row.path)?;
        if file.identity()? != identity {
            return Err(WorkTreeError::StaleItem);
        }
        Ok(WorkTreeEvent::Open(file))
    }

    fn insert(
        &self, parent: HTREEITEM, title: &str, path: FolderRelativePath, kind: FolderEntryKind,
    ) -> Result<isize, WorkTreeError> {
        let token = self.next_token.get();
        self.next_token.set(token.checked_add(1).ok_or(WorkTreeError::StaleItem)?);
        let mut text: Vec<_> = title.encode_utf16().chain([0]).collect();
        let item = TVITEMW {
            mask: TVIF_TEXT | TVIF_PARAM | TVIF_CHILDREN,
            pszText: PWSTR(text.as_mut_ptr()),
            lParam: LPARAM(token),
            cChildren: TVITEMEXW_CHILDREN(i32::from(kind == FolderEntryKind::Directory)),
            ..Default::default()
        };
        let insert = TVINSERTSTRUCTW { hParent: parent, hInsertAfter: TVI_LAST, Anonymous: TVINSERTSTRUCTW_0 { item } };
        let handle = self.send(TVM_INSERTITEMW, WPARAM(0), LPARAM((&insert as *const TVINSERTSTRUCTW) as isize));
        if handle == 0 {
            return Err(WorkTreeError::Windows(Error::from_thread()));
        }
        self.rows.borrow_mut().items.insert(token, Row { path, kind, expanded: false });
        Ok(handle)
    }

    fn send(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
        unsafe { SendMessageW(self.window, message, Some(wparam), Some(lparam)).0 }
    }
}

impl Drop for WorkDocumentTree {
    fn drop(&mut self) {
        self.mutating.set(true);
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::workspaces::WorkspaceCommand;
    use std::{ffi::c_void, fs, io::Read};
    use windows::{
        Win32::{
            Foundation::{HANDLE, LRESULT},
            UI::{
                Controls::{TVGN_CHILD, TVGN_ROOT, TVM_EXPAND, TVM_SELECTITEM},
                Input::KeyboardAndMouse::VK_RETURN,
                Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
                WindowsAndMessaging::{WM_KEYDOWN, WM_NOTIFY, WS_POPUP},
            },
        },
        core::{BOOL, PCWSTR},
    };

    struct State<'a> {
        tree: &'a WorkDocumentTree,
        store: RefCell<WorkspaceStore>,
        events: RefCell<Vec<String>>,
    }

    unsafe extern "system" fn owner_proc(
        owner: HWND, message: u32, word: WPARAM, parameter: LPARAM, _: usize, data: usize,
    ) -> LRESULT {
        if message == WM_NOTIFY {
            let state = unsafe { &*(data as *const State<'_>) };
            match unsafe { state.tree.notify(parameter.0 as *const NMHDR, &state.store.borrow()) } {
                Ok(WorkTreeEvent::Selected(Some(path))) => {
                    state.events.borrow_mut().push(format!("selected:{}", path.as_path().display()));
                }
                Ok(WorkTreeEvent::Open(file)) => {
                    let mut contents = String::new();
                    if file.file().read_to_string(&mut contents).is_ok() {
                        state.events.borrow_mut().push(format!("open:{contents}"));
                    }
                }
                Err(error) => {
                    state.events.borrow_mut().push(format!("reject:{error}"));
                    return LRESULT(1);
                }
                _ => {}
            }
        }
        unsafe { DefSubclassProc(owner, message, word, parameter) }
    }

    fn activate(tree: &WorkDocumentTree) {
        tree.send(WM_KEYDOWN, WPARAM(VK_RETURN.0 as usize), LPARAM(1));
    }

    fn root(tree: &WorkDocumentTree) -> isize {
        tree.send(TVM_GETNEXTITEM, WPARAM(TVGN_ROOT as usize), LPARAM(0))
    }

    fn child(tree: &WorkDocumentTree, parent: isize) -> isize {
        tree.send(TVM_GETNEXTITEM, WPARAM(TVGN_CHILD as usize), LPARAM(parent))
    }

    fn expand(tree: &WorkDocumentTree, item: isize) {
        assert_ne!(tree.send(TVM_EXPAND, WPARAM(TVE_EXPAND.0 as usize), LPARAM(item)), 0);
    }

    fn select(tree: &WorkDocumentTree, item: isize) {
        assert_ne!(tree.send(TVM_SELECTITEM, WPARAM(TVGN_CARET as usize), LPARAM(item)), 0);
    }

    fn title(tree: &WorkDocumentTree, handle: isize) -> String {
        let mut text = [0u16; 256];
        let mut item = TVITEMW { mask: TVIF_TEXT, hItem: HTREEITEM(handle), pszText: PWSTR(text.as_mut_ptr()),
            cchTextMax: text.len() as i32, ..Default::default() };
        assert_ne!(tree.send(TVM_GETITEMW, WPARAM(0), LPARAM((&mut item as *mut TVITEMW) as isize)), 0);
        String::from_utf16_lossy(&text[..text.iter().position(|&unit| unit == 0).unwrap()])
    }

    fn make_workspace(store: &mut WorkspaceStore, directory: &Path) -> WorkspaceId {
        store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
        let workspace = store.state().active_workspace().unwrap();
        store.set_work_root(workspace, Some(directory)).unwrap();
        workspace
    }

    #[test]
    fn native_tree_expands_selects_and_rejects_obsolete_items() {
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
            mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        let prior = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        let name: Vec<_> = format!("Jueony-WorkTree-{}", std::process::id()).encode_utf16().chain([0]).collect();
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), std::ptr::null(), 0, 0x0087, std::ptr::null()) };
        assert!(!desktop.is_invalid() && unsafe { SetThreadDesktop(desktop) }.as_bool());
        let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("작업 트리 검증"),
            WS_POPUP, 0, 0, 360, 220, None, None, None, None) }.unwrap();
        let tree = WorkDocumentTree::create(owner, 401).unwrap();
        tree.layout(5, 5, 350, 210).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let alpha = scratch.path().join("첫 루트");
        let beta = scratch.path().join("둘째 루트");
        let sub = alpha.join("하위");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir(&beta).unwrap();
        let original = sub.join("계획.HWP");
        fs::write(&original, b"first").unwrap();
        fs::write(beta.join("보고서.hwpx"), b"second").unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let first = make_workspace(&mut store, &alpha);
        let second = make_workspace(&mut store, &beta);
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
        let state = State { tree: &tree, store: RefCell::new(store), events: RefCell::new(Vec::new()) };
        assert!(unsafe { SetWindowSubclass(owner, Some(owner_proc), 1, &state as *const State<'_> as usize) }.as_bool());
        tree.reload(&state.store.borrow()).unwrap();
        let initial = root(&tree);
        assert_eq!(title(&tree, initial), "첫 루트");
        assert_eq!(child(&tree, initial), 0);
        expand(&tree, initial);
        let folder = child(&tree, initial);
        assert_eq!(title(&tree, folder), "하위");
        expand(&tree, folder);
        let document = child(&tree, folder);
        assert_eq!(title(&tree, document), "계획.HWP");
        select(&tree, document);
        activate(&tree);
        assert_eq!(state.events.borrow().last().unwrap(), "open:first");

        fs::rename(&original, sub.join("원래.HWP")).unwrap();
        fs::write(&original, b"replacement").unwrap();
        activate(&tree);
        assert!(state.events.borrow().last().unwrap().starts_with("reject:"));

        state.store.borrow_mut().apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
        activate(&tree);
        assert!(state.events.borrow().last().unwrap().starts_with("reject:"));
        tree.reload(&state.store.borrow()).unwrap();
        let current = root(&tree);
        assert_eq!(title(&tree, current), "둘째 루트");
        expand(&tree, current);
        let document = child(&tree, current);
        assert_eq!(title(&tree, document), "보고서.hwpx");
        select(&tree, document);
        activate(&tree);
        assert_eq!(state.events.borrow().last().unwrap(), "open:second");
        fs::rename(&beta, scratch.path().join("이동")).unwrap();
        activate(&tree);
        assert!(state.events.borrow().last().unwrap().starts_with("reject:"));
        assert!(tree.reload(&state.store.borrow()).is_err());
        assert_eq!(root(&tree), 0);
        assert_eq!(fs::read(sub.join("원래.HWP")).unwrap(), b"first");

        let _ = unsafe { RemoveWindowSubclass(owner, Some(owner_proc), 1) };
        drop(state);
        drop(tree);
        unsafe {
            DestroyWindow(owner).unwrap();
            if !SetThreadDesktop(prior).as_bool() || !CloseDesktop(desktop).as_bool() {
                assert_eq!(Error::from_thread().code().0 as u32, 0x8007_00AA);
            }
        }
    }
}
