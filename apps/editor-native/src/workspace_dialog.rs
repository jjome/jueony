use std::cell::{Cell, RefCell};
use std::fmt;
use std::path::{Path, PathBuf};

use jueony_editor_native::workspaces::{
    FolderEntry, FolderEntryKind, FolderId, FolderRelativePath, LinkedFolderError, ThreadId,
    WorkspaceCommand, WorkspaceError, WorkspaceId, WorkspaceStore, WorkspaceStoreError,
};
use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGPROC, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    ES_AUTOHSCROLL, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, IDOK, LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, MB_DEFBUTTON2, MB_OKCANCEL,
    MessageBoxW, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
    MINMAXINFO, PostMessageW, WM_DPICHANGED, WM_GETMINMAXINFO, WM_SIZE,
};
use windows::core::{Error, PCWSTR, w};

use crate::folder_picker::{FolderPickerError, pick_folder};

#[path = "workspace_folder_split.rs"]
mod folder_split;
use folder_split::{FolderSplit, RELAYOUT};

#[path = "workspace_work_root_dialog.rs"]
mod work_root_dialog;
#[path = "workspace_reference_file_dialog.rs"]
mod reference_file_dialog;
#[path = "document_history_dialog.rs"]
pub(crate) mod document_history;

const WORKSPACES: u16 = 300;
const THREADS: u16 = 301;
const WORKSPACE_NAME: u16 = 302;
const THREAD_NAME: u16 = 303;
const ADD_WORKSPACE: u16 = 304;
const RENAME_WORKSPACE: u16 = 305;
const SWITCH_WORKSPACE: u16 = 306;
const ADD_THREAD: u16 = 307;
const RENAME_THREAD: u16 = 308;
const SWITCH_THREAD: u16 = 309;
const REFRESH: u16 = 310;
const STATUS: u16 = 311;
const THREAD_HEADING: u16 = 312;
const MANAGE_FOLDERS: u16 = 313;
const IMPORT_WORKSPACES: u16 = 314;
const FOLDER_SPLITTER: u16 = 315;
const INLINE_FOLDERS: u16 = 316;
const TOGGLE_INLINE_FOLDER: u16 = 340;
const MANAGE_WORK_ROOT: u16 = 341;
const MANAGE_REFERENCE_FILES: u16 = 346;
const FOLDER_HEADING: u16 = 317;
const WORKSPACE_NAME_LABEL: u16 = 318;
const THREAD_NAME_LABEL: u16 = 319;
const CLOSE: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const MAX_NAME_UNITS: usize = 512;
const DIALOG_STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

#[derive(Debug)]
pub(crate) enum WorkspaceDialogError {
    InvalidOwner,
    Storage(WorkspaceStoreError),
    Windows(Error),
}

impl fmt::Display for WorkspaceDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOwner | Self::Windows(_) => output.write_str("업무·채팅 대화상자를 열 수 없습니다."),
            Self::Storage(error) => write!(output, "{error}"),
        }
    }
}

impl std::error::Error for WorkspaceDialogError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            Self::Windows(error) => Some(error),
            Self::InvalidOwner => None,
        }
    }
}

/// Shows the owner-modal browser. Each explicit change is saved before it appears in the list.
pub(crate) fn show_workspace_dialog(owner: HWND, store: &mut WorkspaceStore) -> Result<(), WorkspaceDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(WorkspaceDialogError::InvalidOwner);
    }
    store.refresh().map_err(WorkspaceDialogError::Storage)?;
    let split = FolderSplit::new(store.workspace_dialog_split());
    let initial_share = split.confirmed_share();
    let state = DialogState {
        store: RefCell::new(store),
        rows: RefCell::new(Rows::default()),
        busy: Cell::new(false),
        split,
        failure: RefCell::new(None),
    };
    let template = native_template_with_style("업무 및 채팅", 309, &CONTROLS, WS_THICKFRAME.0);
    // The modal call ends before its borrowed state and template go out of scope.
    let result = unsafe { run_native_dialog(owner, &template, Some(dialog_proc), &state) }
        .map_err(WorkspaceDialogError::Windows)?;
    finish_result(result, state.failure.into_inner()).map_err(WorkspaceDialogError::Windows)?;
    let confirmed_share = state.split.confirmed_share();
    if confirmed_share != initial_share {
        state.store.into_inner().save_workspace_dialog_split(confirmed_share).map_err(WorkspaceDialogError::Storage)?;
    }
    Ok(())
}

/// The state and template must outlive all messages processed by the given modal procedure.
unsafe fn run_native_dialog<T>(owner: HWND, template: &[u32], procedure: DLGPROC, state: &T) -> windows::core::Result<isize> {
    let instance = unsafe { GetModuleHandleW(None)? };
    Ok(unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)),
            template.as_ptr().cast::<DLGTEMPLATE>(),
            Some(owner),
            procedure,
            LPARAM((state as *const T) as isize),
        )
    })
}

fn finish_result(result: isize, failure: Option<Error>) -> windows::core::Result<()> {
    if let Some(error) = failure {
        return Err(error);
    }
    if result != CLOSE as isize {
        return Err(Error::from_thread());
    }
    Ok(())
}

struct DialogState<'a> {
    store: RefCell<&'a mut WorkspaceStore>,
    rows: RefCell<Rows>,
    busy: Cell<bool>,
    split: FolderSplit,
    failure: RefCell<Option<Error>>,
}

#[derive(Default)]
struct Rows {
    workspaces: Vec<WorkspaceId>,
    threads: Vec<ThreadId>,
    inline_folders: Vec<Option<FolderId>>,
    expanded_folder: Option<FolderId>,
}

#[derive(Default)]
struct Selection {
    workspace: Option<WorkspaceId>,
    thread: Option<ThreadId>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        // The owner-modal call supplied a live pointer.
        let state = unsafe { &*(parameter.0 as *const DialogState<'_>) };
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0) };
        if let Err(error) = initialize(window, state) {
            fail(window, state, error);
        }
        return 1;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    match message {
        WM_SIZE => {
            let _ = state.split.layout(window);
            return 1;
        }
        WM_GETMINMAXINFO => {
            let Some(info) = (unsafe { (parameter.0 as *mut MINMAXINFO).as_mut() }) else { return 0 };
            return isize::from(FolderSplit::limit_window(window, info).is_ok());
        }
        RELAYOUT => {
            let _ = state.split.finish_dpi_layout(window);
            return 1;
        }
        WM_DPICHANGED => {
            state.split.capture_dpi_scroll(window);
            // Run after the dialog manager has applied the new font and scale.
            let _ = unsafe { PostMessageW(Some(window), RELAYOUT, WPARAM(0), LPARAM(0)) };
            return 0;
        }
        _ => {}
    }
    let command = word.0 as u16;
    if message == WM_CLOSE || message == WM_COMMAND && command == CLOSE {
        if !state.busy.get() {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        return 1;
    }
    if message != WM_COMMAND || word.0 >> 16 != 0
        || !matches!(command, ADD_WORKSPACE | RENAME_WORKSPACE | SWITCH_WORKSPACE
            | ADD_THREAD | RENAME_THREAD | SWITCH_THREAD | REFRESH | MANAGE_FOLDERS | IMPORT_WORKSPACES | TOGGLE_INLINE_FOLDER | MANAGE_WORK_ROOT | MANAGE_REFERENCE_FILES)
    {
        return 0;
    }
    if state.busy.replace(true) {
        return 1;
    }
    let result = run_command(window, state, command);
    state.busy.set(false);
    if let Err(error) = result {
        fail(window, state, error);
    }
    1
}

fn initialize(window: HWND, state: &DialogState<'_>) -> windows::core::Result<()> {
    state.split.install(window)?;
    for id in [WORKSPACE_NAME, THREAD_NAME] {
        let edit = control(window, id)?;
        unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_NAME_UNITS)), None) };
    }
    populate(window, state, Selection::default())?;
    if state.rows.borrow().workspaces.is_empty() {
        set_text(window, STATUS, "업무를 만들어 시작하세요.")?;
    }
    Ok(())
}

fn fail(window: HWND, state: &DialogState<'_>, error: Error) {
    *state.failure.borrow_mut() = Some(error);
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn run_command(window: HWND, state: &DialogState<'_>, command: u16) -> windows::core::Result<()> {
    if command == IMPORT_WORKSPACES {
        let source = match crate::file_dialog::open_workspace_export(window) {
            Ok(Some(source)) => source,
            Ok(None) => return Ok(()),
            Err(error) => return set_text(window, STATUS, &error.to_string()),
        };
        let result = review_workspace_import(window, &mut state.store.borrow_mut(), &source);
        return match result {
            Ok(true) => {
                populate(window, state, Selection::default())?;
                set_text(window, STATUS, "이전 업무와 채팅을 가져왔습니다.")
            }
            Ok(false) => set_text(window, STATUS, "가져오기를 취소했습니다."),
            Err(error) => set_text(window, STATUS, &error.to_string()),
        };
    }
    if command == TOGGLE_INLINE_FOLDER {
        return toggle_inline_folder(window, state, &state.store.borrow());
    }
    if command == MANAGE_REFERENCE_FILES {
        let mut store = state.store.borrow_mut();
        let Some(workspace) = store.state().active_workspace() else {
            return set_text(window, STATUS, "업무를 먼저 만들어 주세요.");
        };
        return match reference_file_dialog::show(window, &mut store, workspace) {
            Ok(()) => Ok(()),
            Err(_) => set_text(window, STATUS, "연결 참고 파일 창을 표시할 수 없습니다."),
        };
    }
    if command == MANAGE_WORK_ROOT {
        let mut store = state.store.borrow_mut();
        let Some(workspace) = store.state().active_workspace() else {
            return set_text(window, STATUS, "업무를 먼저 만들어 주세요.");
        };
        return match work_root_dialog::show(window, &mut store, workspace) {
            Ok(()) => Ok(()),
            Err(_) => set_text(window, STATUS, "업무 작업 폴더 창을 표시할 수 없습니다."),
        };
    }
    if command == MANAGE_FOLDERS {
        let mut store = state.store.borrow_mut();
        let Some(workspace) = store.state().active_workspace() else {
            return set_text(window, STATUS, "업무를 먼저 만들어 주세요.");
        };
        return match show_folder_dialog(window, &mut store, workspace, FolderPrompts::native()) {
            Ok(()) => populate_inline_folders(window, state, &store, None, None),
            Err(error) => {
                drop(store);
                populate(window, state, Selection::default())?;
                set_text(window, STATUS, &error.to_string())
            }
        };
    }
    if command == REFRESH {
        let restored = state.store.borrow_mut().refresh();
        return match restored {
            Ok(()) => {
                populate(window, state, Selection::default())?;
                set_text(window, STATUS, "저장한 업무와 채팅을 불러왔습니다.")
            }
            Err(error) => set_text(window, STATUS, &error.to_string()),
        };
    }
    let (workspace_row, thread_row) = (selected_row(window, WORKSPACES)?, selected_row(window, THREADS)?);
    let rows = state.rows.borrow();
    let highlighted = workspace_row.and_then(|index| rows.workspaces.get(index).copied());
    let thread = thread_row.and_then(|index| rows.threads.get(index).copied());
    drop(rows);
    let active = state.store.borrow().state().active_workspace();

    let name_field = match command {
        ADD_WORKSPACE | RENAME_WORKSPACE => Some(WORKSPACE_NAME),
        ADD_THREAD | RENAME_THREAD => Some(THREAD_NAME),
        _ => None,
    };
    let mut name = String::new();
    if let Some(field) = name_field {
        let Some(input) = read_name(window, field)? else {
            return set_text(window, STATUS, "이름이 너무 길거나 입력할 수 없는 문자가 있습니다.");
        };
        name = input;
    }
    let (request, selection, notice) = match command {
        ADD_WORKSPACE => (WorkspaceCommand::CreateWorkspace { name: &name }, Selection::default(), "새 업무를 만들었습니다."),
        RENAME_WORKSPACE => {
            let Some(workspace) = highlighted else { return set_text(window, STATUS, "이름을 변경할 업무를 선택하세요.") };
            (WorkspaceCommand::RenameWorkspace { workspace, name: &name },
                Selection { workspace: highlighted, thread }, "업무 이름을 저장했습니다.")
        }
        SWITCH_WORKSPACE => {
            let Some(workspace) = highlighted else { return set_text(window, STATUS, "전환할 업무를 선택하세요.") };
            (WorkspaceCommand::SwitchWorkspace { workspace }, Selection::default(), "선택한 업무를 열었습니다.")
        }
        _ => {
            let Some(workspace) = active else { return set_text(window, STATUS, "업무를 먼저 만들어 주세요.") };
            match command {
                ADD_THREAD => (WorkspaceCommand::CreateThread { workspace, title: &name },
                    Selection { workspace: highlighted, thread: None }, "새 채팅을 만들었습니다."),
                RENAME_THREAD => {
                    let Some(id) = thread else { return set_text(window, STATUS, "이름을 변경할 채팅을 선택하세요.") };
                    (WorkspaceCommand::RenameThread { workspace, thread: id, title: &name },
                        Selection { workspace: highlighted, thread }, "채팅 이름을 저장했습니다.")
                }
                SWITCH_THREAD => {
                    let Some(id) = thread else { return set_text(window, STATUS, "전환할 채팅을 선택하세요.") };
                    (WorkspaceCommand::SwitchThread { workspace, thread: id },
                        Selection { workspace: highlighted, thread }, "선택한 채팅을 열었습니다.")
                }
                _ => return Ok(()),
            }
        }
    };
    let changed = state.store.borrow_mut().apply(request);
    match changed {
        Ok(_) => {
            populate(window, state, selection)?;
            if let Some(field) = name_field {
                set_text(window, field, "")?;
            }
            set_text(window, STATUS, notice)
        }
        Err(WorkspaceStoreError::Command(WorkspaceError::InvalidLabel)) => {
            set_text(window, STATUS, "이름을 입력하고 사용할 수 없는 문자가 있는지 확인하세요.")
        }
        Err(error) => set_text(window, STATUS, &error.to_string()),
    }
}

fn populate(window: HWND, dialog: &DialogState<'_>, selection: Selection) -> windows::core::Result<()> {
    let store = dialog.store.borrow();
    let state = store.state();
    let active = state.active_workspace().and_then(|id| state.workspace(id));
    let workspaces: Vec<_> = state.workspaces().iter().map(|workspace| {
        (workspace.id(), row_label(workspace.name(), state.active_workspace() == Some(workspace.id())))
    }).collect();
    let threads: Vec<_> = active.map_or_else(Vec::new, |workspace| workspace.threads().iter().map(|thread| {
        (thread.id(), row_label(thread.title(), workspace.active_thread() == thread.id()))
    }).collect());
    let active_is_present = active.is_some();
    let selected_workspace = selection.workspace.or(state.active_workspace());
    let selected_thread = selection.thread.or_else(|| active.map(|workspace| workspace.active_thread()));
    let heading = active.map_or_else(|| "채팅".to_owned(), |workspace| format!("{}의 채팅", workspace.name()));
    populate_inline_folders(window, dialog, &store, None, None)?;
    drop(store);

    replace_rows(window, WORKSPACES, &workspaces, selected_workspace)?;
    replace_rows(window, THREADS, &threads, selected_thread)?;
    set_text(window, THREAD_HEADING, &heading)?;
    for id in [RENAME_WORKSPACE, SWITCH_WORKSPACE] {
        let _ = unsafe { EnableWindow(control(window, id)?, !workspaces.is_empty()) };
    }
    for id in [THREADS, THREAD_NAME, ADD_THREAD, RENAME_THREAD, SWITCH_THREAD] {
        let _ = unsafe { EnableWindow(control(window, id)?, !threads.is_empty()) };
    }
    let _ = unsafe { EnableWindow(control(window, MANAGE_FOLDERS)?, selected_workspace.is_some()) };
    let _ = unsafe { EnableWindow(control(window, MANAGE_WORK_ROOT)?, active_is_present) };
    let _ = unsafe { EnableWindow(control(window, MANAGE_REFERENCE_FILES)?, active_is_present) };
    let mut rows = dialog.rows.borrow_mut();
    rows.workspaces = workspaces.into_iter().map(|(id, _)| id).collect();
    rows.threads = threads.into_iter().map(|(id, _)| id).collect();
    Ok(())
}

fn toggle_inline_folder(window: HWND, dialog: &DialogState<'_>, store: &WorkspaceStore) -> windows::core::Result<()> {
    let selected = selected_row(window, INLINE_FOLDERS)?;
    let rows = dialog.rows.borrow();
    let Some(root) = selected.and_then(|row| rows.inline_folders.get(row).copied().flatten()) else {
        return set_text(window, STATUS, "펼치거나 접을 연결 루트를 선택하세요.");
    };
    let expanded = (rows.expanded_folder != Some(root)).then_some(root);
    drop(rows);
    populate_inline_folders(window, dialog, store, expanded, Some(root))
}

fn populate_inline_folders(
    window: HWND,
    dialog: &DialogState<'_>,
    store: &WorkspaceStore,
    expanded: Option<FolderId>,
    selected: Option<FolderId>,
) -> windows::core::Result<()> {
    let state = store.state();
    let mut rows = Vec::new();
    let mut opened = None;
    if let Some(workspace) = state.active_workspace().and_then(|id| state.workspace(id)) {
        for folder in workspace.linked_folders() {
            let root = folder.id();
            let path = display_path(folder.directory());
            if expanded != Some(root) {
                rows.push((Some(root), path));
                continue;
            }
            match store.list_folder(workspace.id(), root, &FolderRelativePath::root()) {
                Ok(listing) => {
                    opened = Some(root);
                    rows.push((Some(root), format!("▾ {path}")));
                    rows.extend(listing.entries.into_iter().filter(|entry| entry.kind == FolderEntryKind::Directory)
                        .map(|entry| (None, format!("    {}", display_path(entry.path.as_path())))));
                }
                Err(error) => {
                    rows.push((Some(root), path));
                    set_text(window, STATUS, &folder_error_notice(error))?;
                }
            }
        }
    }
    replace_rows(window, INLINE_FOLDERS, &rows, selected.map(Some))?;
    let mut state_rows = dialog.rows.borrow_mut();
    state_rows.inline_folders = rows.into_iter().map(|(root, _)| root).collect();
    state_rows.expanded_folder = opened;
    Ok(())
}

fn row_label(name: &str, active: bool) -> String {
    if active { format!("{name} · 현재") } else { name.to_owned() }
}

fn replace_rows<T: Copy + Eq>(window: HWND, id: u16, rows: &[(T, String)], selected: Option<T>) -> windows::core::Result<()> {
    let list = control(window, id)?;
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    for (index, (identity, name)) in rows.iter().enumerate() {
        let text: Vec<_> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let row = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize))) };
        if row.0 != index as isize {
            return Err(Error::new(E_FAIL, "업무 목록을 표시할 수 없습니다."));
        }
        if selected == Some(*identity) {
            let changed = unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None) };
            if changed.0 < 0 {
                return Err(Error::new(E_FAIL, "업무 목록의 선택을 표시할 수 없습니다."));
            }
        }
    }
    Ok(())
}

fn selected_row(window: HWND, id: u16) -> windows::core::Result<Option<usize>> {
    let list = control(window, id)?;
    let row = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) };
    Ok(usize::try_from(row.0).ok())
}

fn control(window: HWND, id: u16) -> windows::core::Result<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }
}

fn read_name(window: HWND, id: u16) -> windows::core::Result<Option<String>> {
    let edit = control(window, id)?;
    let length = unsafe { GetWindowTextLengthW(edit) } as usize;
    if length > MAX_NAME_UNITS {
        return Ok(None);
    }
    let mut text = vec![0; length + 1];
    let read = unsafe { GetWindowTextW(edit, &mut text) } as usize;
    Ok((read == length).then(|| String::from_utf16(&text[..length]).ok()).flatten())
}

fn set_text(window: HWND, id: u16, text: &str) -> windows::core::Result<()> {
    let terminated: Vec<_> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SetDlgItemTextW(window, i32::from(id), PCWSTR(terminated.as_ptr())) }
}

const ROOTS: u16 = 320;
const FOLDER_ENTRIES: u16 = 321;
const CURRENT_PATH: u16 = 322;
const FOLDER_STATUS: u16 = 323;
const ATTACH_ROOT: u16 = 324;
const DETACH_ROOT: u16 = 325;
const RELINK_ROOT: u16 = 359;
const RENAME_FOLDER_DISPLAY: u16 = 361;
const OPEN_CHILD: u16 = 326;
const PARENT_FOLDER: u16 = 327;
const ROOT_FOLDER: u16 = 328;
const REFRESH_FOLDER: u16 = 329;

type PickRoot<'a> = &'a dyn Fn(HWND) -> Result<Option<PathBuf>, FolderPickerError>;
type ConfirmDetach<'a> = &'a dyn Fn(HWND, &Path) -> windows::core::Result<bool>;

struct FolderPrompts<'a> {
    pick: PickRoot<'a>,
    confirm: ConfirmDetach<'a>,
}

impl FolderPrompts<'static> {
    fn native() -> Self {
        Self { pick: &pick_folder, confirm: &confirm_detach }
    }
}

struct FolderBrowser<'a> {
    store: RefCell<&'a mut WorkspaceStore>,
    workspace: WorkspaceId,
    prompts: FolderPrompts<'a>,
    roots: RefCell<Vec<FolderId>>,
    cursor: RefCell<Option<FolderCursor>>,
    busy: Cell<bool>,
    failure: RefCell<Option<Error>>,
    initial: Option<FolderId>,
}

struct FolderCursor {
    root: FolderId,
    relative: FolderRelativePath,
    entries: Vec<FolderEntry>,
}

fn show_folder_dialog(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, prompts: FolderPrompts<'_>,
) -> windows::core::Result<()> {
    show_folder_dialog_with_selection(owner, store, workspace, prompts, None)
}

pub(crate) fn manage_reference_file(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, file: jueony_editor_native::workspaces::LinkedFileId,
) -> windows::core::Result<()> {
    reference_file_dialog::show_selected_file(owner, store, workspace, Some(file))
}

pub(crate) fn manage_reference_folder(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, folder: FolderId,
) -> windows::core::Result<()> {
    show_folder_dialog_with_selection(owner, store, workspace, FolderPrompts::native(), Some(folder))
}

fn show_folder_dialog_with_selection(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, prompts: FolderPrompts<'_>,
    initial: Option<FolderId>,
) -> windows::core::Result<()> {
    store.refresh().map_err(|error| Error::new(E_FAIL, error.to_string()))?;
    if store.state().active_workspace() != Some(workspace) {
        return Err(Error::new(E_FAIL, "활성 업무가 변경됐습니다. 연결 폴더를 다시 여세요."));
    }
    if initial.is_some_and(|folder| store.state().linked_folder(workspace, folder).is_none()) {
        return Err(Error::new(E_FAIL, "선택한 참고 폴더 연결이 변경됐습니다."));
    }
    let name = store.state().workspace(workspace)
        .ok_or_else(|| Error::new(E_FAIL, "폴더를 표시할 업무를 찾을 수 없습니다."))?.name();
    let template = native_template(&format!("{name}의 연결 폴더"), 237, &FOLDER_CONTROLS);
    let state = FolderBrowser {
        store: RefCell::new(store),
        workspace,
        prompts,
        roots: RefCell::new(Vec::new()),
        cursor: RefCell::new(None),
        busy: Cell::new(false),
        failure: RefCell::new(None),
        initial,
    };
    // The nested picker and message box finish before the folder browser returns.
    let result = unsafe { run_native_dialog(owner, &template, Some(folder_proc), &state)? };
    finish_result(result, state.failure.into_inner())
}

unsafe extern "system" fn folder_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const FolderBrowser<'_>) };
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0) };
        if let Err(error) = refresh_roots(window, state, state.initial, "") {
            folder_failure(window, state, error);
        }
        return 1;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const FolderBrowser<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    let id = word.0 as u16;
    if message == WM_CLOSE || message == WM_COMMAND && id == CLOSE {
        if !state.busy.get() {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let notification = ((word.0 >> 16) & 0xffff) as u32;
    let root_selected = id == ROOTS && notification == LBN_SELCHANGE;
    let button = notification == 0
        && matches!(id, ATTACH_ROOT | DETACH_ROOT | RELINK_ROOT | RENAME_FOLDER_DISPLAY | OPEN_CHILD | PARENT_FOLDER | ROOT_FOLDER | REFRESH_FOLDER);
    if !root_selected && !button {
        return 0;
    }
    if state.busy.replace(true) {
        return 1;
    }
    let result = run_folder_command(window, state, id);
    state.busy.set(false);
    if let Err(error) = result {
        folder_failure(window, state, error);
    }
    1
}

fn folder_failure(window: HWND, state: &FolderBrowser<'_>, error: Error) {
    *state.failure.borrow_mut() = Some(error);
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn run_folder_command(window: HWND, state: &FolderBrowser<'_>, command: u16) -> windows::core::Result<()> {
    match command {
        ATTACH_ROOT => attach_root(window, state),
        DETACH_ROOT => detach_root(window, state),
        RELINK_ROOT => relink_root(window, state),
        RENAME_FOLDER_DISPLAY => rename_folder_display(window, state),
        ROOTS => {
            let row = selected_row(window, ROOTS)?;
            let root = row.and_then(|index| state.roots.borrow().get(index).copied());
            show_folder(window, state, root, FolderRelativePath::root(), "")
        }
        _ => browse_folder(window, state, command),
    }
}

fn rename_folder_display(window: HWND, state: &FolderBrowser<'_>) -> windows::core::Result<()> {
    let Some(root) = selected_row(window, ROOTS)?.and_then(|row| state.roots.borrow().get(row).copied())
        else { return Ok(()) };
    let (revision, name) = {
        let store = state.store.borrow();
        let Some(folder) = store.state().linked_folder(state.workspace, root) else { return Ok(()) };
        (store.state().revision(), folder.display_name().unwrap_or("").to_owned())
    };
    let name = match crate::story_dialog::edit_single_line(
        window, "참고 폴더 표시 이름 변경", "업무 목록 표시 이름 (비우면 원래 경로 표시)", &name,
    ) {
        Ok(Some(name)) => name,
        Ok(None) => return Ok(()),
        Err(error) => return set_text(window, FOLDER_STATUS, &error.to_string()),
    };
    let updated = state.store.borrow_mut().rename_folder_display(state.workspace, revision, root, &name);
    match updated {
        Ok(true) => refresh_roots(window, state, Some(root), "표시 이름을 변경했습니다."),
        Ok(false) => Ok(()),
        Err(error) => set_text(window, FOLDER_STATUS, &error.to_string()),
    }
}

fn relink_root(window: HWND, state: &FolderBrowser<'_>) -> windows::core::Result<()> {
    let Some(root) = selected_row(window, ROOTS)?.and_then(|row| state.roots.borrow().get(row).copied()) else {
        return set_text(window, FOLDER_STATUS, "다시 연결할 폴더를 선택하세요.");
    };
    let revision = state.store.borrow().state().revision();
    let directory = match (state.prompts.pick)(window) {
        Ok(Some(path)) => path,
        Ok(None) => return set_text(window, FOLDER_STATUS, "폴더 선택을 취소했습니다."),
        Err(error) => return set_text(window, FOLDER_STATUS, &error.to_string()),
    };
    let changed = state.store.borrow_mut().relink_folder(state.workspace, revision, root, &directory);
    match changed {
        Ok(()) => refresh_roots(window, state, Some(root), "새 위치에 폴더를 다시 연결했습니다."),
        Err(error) => set_text(window, FOLDER_STATUS, &error.to_string()),
    }
}

fn attach_root(window: HWND, state: &FolderBrowser<'_>) -> windows::core::Result<()> {
    let path = match (state.prompts.pick)(window) {
        Ok(Some(path)) => path,
        Ok(None) => return set_text(window, FOLDER_STATUS, "폴더 선택을 취소했습니다."),
        Err(error) => return set_text(window, FOLDER_STATUS, &error.to_string()),
    };
    let added = state.store.borrow_mut().attach_folder(state.workspace, &path);
    match added {
        Ok(root) => refresh_roots(window, state, Some(root), "폴더를 연결했습니다."),
        Err(WorkspaceStoreError::Command(WorkspaceError::DuplicateFolder)) => {
            set_text(window, FOLDER_STATUS, "이 업무에 이미 연결된 폴더입니다.")
        }
        Err(error) => set_text(window, FOLDER_STATUS, &error.to_string()),
    }
}

fn detach_root(window: HWND, state: &FolderBrowser<'_>) -> windows::core::Result<()> {
    let row = selected_row(window, ROOTS)?;
    let root = row.and_then(|index| state.roots.borrow().get(index).copied());
    let Some(root) = root else {
        return set_text(window, FOLDER_STATUS, "연결을 해제할 폴더를 선택하세요.");
    };
    let path = state.store.borrow().state().linked_folder(state.workspace, root)
        .map(|folder| folder.directory().to_owned());
    let Some(path) = path else {
        return set_text(window, FOLDER_STATUS, "이 업무에 연결된 폴더를 찾을 수 없습니다.");
    };
    if !(state.prompts.confirm)(window, &path)? {
        return set_text(window, FOLDER_STATUS, "폴더 연결을 유지했습니다.");
    }
    let removed = state.store.borrow_mut().detach_folder(state.workspace, root);
    match removed {
        Ok(()) => refresh_roots(window, state, None, "폴더 연결을 해제했습니다."),
        Err(error) => set_text(window, FOLDER_STATUS, &error.to_string()),
    }
}

fn confirm_detach(window: HWND, path: &Path) -> windows::core::Result<bool> {
    let prompt = format!("이 업무에서 아래 폴더의 연결을 해제하시겠습니까?\n\n{}\n\n원본 폴더와 파일은 유지됩니다.", display_path(path));
    let text: Vec<_> = prompt.encode_utf16().chain([0]).collect();
    match unsafe { MessageBoxW(Some(window), PCWSTR(text.as_ptr()), w!("폴더 연결 해제"), MB_OKCANCEL | MB_DEFBUTTON2) } {
        result if result == IDOK => Ok(true),
        result if result == IDCANCEL => Ok(false),
        _ => Err(Error::from_thread()),
    }
}

fn refresh_roots(
    window: HWND, state: &FolderBrowser<'_>, preferred: Option<FolderId>, notice: &str,
) -> windows::core::Result<()> {
    let store = state.store.borrow();
    let roots: Vec<_> = store.state().workspace(state.workspace).into_iter()
        .flat_map(|workspace| workspace.linked_folders()).map(|folder| {
            let path = display_path(folder.directory());
            let label = folder.display_name().map_or_else(|| path.clone(), |name| format!("{name} · {path}"));
            (folder.id(), label)
        })
        .collect();
    drop(store);
    let selected = preferred.filter(|id| roots.iter().any(|(folder, _)| folder == id))
        .or_else(|| roots.first().map(|(id, _)| *id));
    replace_rows(window, ROOTS, &roots, selected)?;
    *state.roots.borrow_mut() = roots.into_iter().map(|(id, _)| id).collect();
    show_folder(window, state, selected, FolderRelativePath::root(), notice)
}

fn browse_folder(window: HWND, state: &FolderBrowser<'_>, command: u16) -> windows::core::Result<()> {
    let current = state.cursor.borrow();
    let Some(cursor) = current.as_ref() else { return Ok(()) };
    let root = cursor.root;
    let relative = match command {
        ROOT_FOLDER => FolderRelativePath::root(),
        PARENT_FOLDER => {
            let parent = cursor.relative.as_path().parent().unwrap_or(Path::new(""));
            match FolderRelativePath::parse(parent) {
                Ok(parent) => parent,
                Err(error) => return set_text(window, FOLDER_STATUS, &error.to_string()),
            }
        }
        OPEN_CHILD => {
            let entry = selected_row(window, FOLDER_ENTRIES)?.and_then(|index| cursor.entries.get(index));
            let Some(folder) = entry.filter(|entry| entry.kind == FolderEntryKind::Directory) else {
                return set_text(window, FOLDER_STATUS, "목록에서 하위 폴더를 선택하세요.");
            };
            folder.path.clone()
        }
        REFRESH_FOLDER => cursor.relative.clone(),
        _ => return Ok(()),
    };
    drop(current);
    show_folder(window, state, Some(root), relative, "")
}

fn show_folder(
    window: HWND, state: &FolderBrowser<'_>, root: Option<FolderId>,
    relative: FolderRelativePath, notice: &str,
) -> windows::core::Result<()> {
    let (entries, status) = match root {
        Some(root) => match state.store.borrow().list_folder(state.workspace, root, &relative) {
            Ok(listing) if listing.skipped != 0 => {
                (listing.entries, format!("표시할 수 없는 항목 {}개를 건너뛰었습니다.", listing.skipped))
            }
            Ok(listing) if listing.entries.is_empty() => (listing.entries, "표시할 항목이 없습니다.".to_owned()),
            Ok(listing) => (listing.entries, String::new()),
            Err(error) => (Vec::new(), folder_error_notice(error)),
        },
        None => (Vec::new(), "폴더를 연결하면 목록을 볼 수 있습니다.".to_owned()),
    };
    let rows: Vec<_> = entries.iter().enumerate().map(|(index, entry)| {
        let name = entry.path.as_path().file_name().unwrap_or_default().to_string_lossy();
        let label = if entry.kind == FolderEntryKind::Directory { format!("폴더 · {name}") } else { name.into_owned() };
        (index, label)
    }).collect();
    replace_rows(window, FOLDER_ENTRIES, &rows, (!rows.is_empty()).then_some(0))?;
    let at_root = relative.as_path().as_os_str().is_empty();
    let heading = match (root, at_root) {
        (None, _) => "연결 폴더 안의 항목".to_owned(),
        (Some(_), true) => "루트 폴더".to_owned(),
        (Some(_), false) => display_path(relative.as_path()),
    };
    set_text(window, CURRENT_PATH, &heading)?;
    for (id, enabled) in [
        (DETACH_ROOT, root.is_some()),
        (RELINK_ROOT, root.is_some()),
        (RENAME_FOLDER_DISPLAY, root.is_some()),
        (OPEN_CHILD, entries.iter().any(|entry| entry.kind == FolderEntryKind::Directory)),
        (PARENT_FOLDER, root.is_some() && !at_root),
        (ROOT_FOLDER, root.is_some() && !at_root),
        (REFRESH_FOLDER, root.is_some()),
    ] {
        let _ = unsafe { EnableWindow(control(window, id)?, enabled) };
    }
    *state.cursor.borrow_mut() = root.map(|root| FolderCursor { root, relative, entries });
    let message = [notice, &status].into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\r\n");
    set_text(window, FOLDER_STATUS, &message)
}

fn folder_error_notice(error: LinkedFolderError) -> String {
    match error {
        LinkedFolderError::Io(error) if error.kind() == std::io::ErrorKind::NotFound => {
            "연결된 폴더 또는 하위 폴더가 이동되었거나 없어졌습니다.".to_owned()
        }
        LinkedFolderError::Io(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            "이 폴더를 읽을 권한을 확인하세요.".to_owned()
        }
        error => error.to_string(),
    }
}

fn display_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

fn review_workspace_import(
    owner: HWND, store: &mut WorkspaceStore, source: &Path,
) -> Result<bool, WorkspaceDialogError> {
    use WorkspaceDialogError::{Storage, Windows};

    let preview = crate::workspace_session::WorkspaceSession::preview_legacy_profile(source).map_err(Storage)?;
    let open_documents = crate::workspace_session::WorkspaceSession::preview_legacy_documents(source).map_err(Storage)?;
    let add_copies = store.has_workspace_snapshot();
    let chats: usize = preview.workspaces.iter().map(|workspace| workspace.chats).sum();
    let messages: usize = preview.workspaces.iter().map(|workspace| workspace.messages).sum();
    let mut body = format!("업무 {}개 · 채팅 {chats}개 · 메시지 {messages}개\n", preview.workspaces.len());
    for workspace in preview.workspaces.iter().take(6) {
        let label: String = workspace.name.chars().take(40).collect();
        body.push_str(&format!("\n{label} · 채팅 {}개{}", workspace.chats, if workspace.active { " (활성)" } else { "" }));
    }
    if preview.workspaces.len() > 6 {
        body.push_str(&format!("\n외 {}개 업무", preview.workspaces.len() - 6));
    }
    body.push_str(if add_copies {
        "\n\n위 목록을 별도 업무와 채팅으로 추가합니다. 현재 업무와 채팅의 선택을 유지합니다."
    } else {
        "\n\n이 프로필에 이전 업무를 가져옵니다."
    });
    if open_documents > 0 {
        body.push_str(&format!(
            "\n열려 있던 문서 {open_documents}개는 각 업무의 저장하지 않은 복구 문서로 가져옵니다. 원래 파일 위치는 이전 편집기에 기록되어 있지 않아 저장할 때 위치를 고릅니다.",
        ));
    }
    let body: Vec<_> = body.encode_utf16().chain([0]).collect();
    let result = unsafe {
        MessageBoxW(Some(owner), PCWSTR(body.as_ptr()), w!("이전 업무 가져오기 미리 보기"),
            MB_OKCANCEL | MB_DEFBUTTON2)
    };
    if result.0 == 0 {
        return Err(Windows(Error::from_thread()));
    }
    if result != IDOK {
        return Ok(false);
    }
    let (added, opened) = store.import_previewed_legacy_with_documents(source, &preview.sha256).map_err(Storage)?;
    if !opened.is_empty() {
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        let receipt = ProfileDirectory::for_current_user(ProfileArea::Recovery).ok()
            .map(|profile| crate::legacy_documents::publish_legacy_drafts(&profile, &opened));
        let expected: usize = opened.iter().map(|workspace| workspace.documents.len()).sum();
        let failed = receipt.map_or(expected, |receipt| receipt.failed);
        if failed > 0 {
            let notice: Vec<_> = format!("열려 있던 문서 {failed}개를 복구 문서로 옮기지 못했습니다. 업무와 채팅은 가져왔습니다.")
                .encode_utf16().chain([0]).collect();
            unsafe {
                MessageBoxW(Some(owner), PCWSTR(notice.as_ptr()), w!("이전 업무 가져오기"),
                    windows::Win32::UI::WindowsAndMessaging::MB_OK)
            };
        }
    }
    Ok(added || !add_copies)
}

const LABEL: u16 = u16::MAX;
const STATIC: u16 = 0x0082;
const LIST: u16 = 0x0083;
const EDIT: u16 = 0x0081;
const BUTTON: u16 = 0x0080;
const LIST_STYLE: u32 = WS_TABSTOP.0 | WS_BORDER.0 | WS_VSCROLL.0 | LBS_NOINTEGRALHEIGHT as u32;
const EDIT_STYLE: u32 = WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
const BUTTON_STYLE: u32 = WS_TABSTOP.0;

type ControlSpec = (u16, u16, [u16; 4], u32, &'static str);

const CONTROLS: [ControlSpec; 25] = [
    (LABEL, STATIC, [12, 14, 178, 11], 0, "업무"),
    (WORKSPACES, LIST, [12, 28, 178, 104], LIST_STYLE, ""),
    (THREAD_HEADING, STATIC, [202, 14, 178, 11], 0, "채팅"),
    (THREADS, LIST, [202, 28, 178, 104], LIST_STYLE, ""),
    (FOLDER_SPLITTER, BUTTON, [202, 132, 178, 8], BUTTON_STYLE, "↕"),
    (FOLDER_HEADING, STATIC, [202, 140, 178, 14], 0, "연결 폴더"),
    (INLINE_FOLDERS, LIST, [202, 154, 178, 40], LIST_STYLE, ""),
    (WORKSPACE_NAME_LABEL, STATIC, [12, 200, 178, 10], 0, "업무 이름"),
    (WORKSPACE_NAME, EDIT, [12, 212, 178, 14], EDIT_STYLE, ""),
    (THREAD_NAME_LABEL, STATIC, [202, 200, 178, 10], 0, "채팅 이름"),
    (THREAD_NAME, EDIT, [202, 212, 178, 14], EDIT_STYLE, ""),
    (ADD_WORKSPACE, BUTTON, [12, 234, 52, 15], BUTTON_STYLE, "새 업무"),
    (RENAME_WORKSPACE, BUTTON, [69, 234, 56, 15], BUTTON_STYLE, "이름 변경"),
    (SWITCH_WORKSPACE, BUTTON, [130, 234, 60, 15], BUTTON_STYLE, "업무 전환"),
    (ADD_THREAD, BUTTON, [202, 234, 52, 15], BUTTON_STYLE, "새 채팅"),
    (RENAME_THREAD, BUTTON, [259, 234, 56, 15], BUTTON_STYLE, "이름 변경"),
    (SWITCH_THREAD, BUTTON, [320, 234, 60, 15], BUTTON_STYLE, "채팅 전환"),
    (STATUS, STATIC, [12, 257, 272, 18], 0, ""),
    (TOGGLE_INLINE_FOLDER, BUTTON, [294, 255, 86, 16], BUTTON_STYLE, "폴더 펼치기/접기"),
    (REFRESH, BUTTON, [12, 282, 50, 16], BUTTON_STYLE, "새로 고침"),
    (MANAGE_FOLDERS, BUTTON, [67, 282, 50, 16], BUTTON_STYLE, "연결 폴더"),
    (MANAGE_REFERENCE_FILES, BUTTON, [122, 282, 65, 16], BUTTON_STYLE, "참고 파일"),
    (IMPORT_WORKSPACES, BUTTON, [192, 282, 80, 16], BUTTON_STYLE, "이전 업무 가져오기"),
    (MANAGE_WORK_ROOT, BUTTON, [277, 282, 54, 16], BUTTON_STYLE, "작업 폴더"),
    (CLOSE, BUTTON, [336, 282, 44, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "닫기"),
];

const FOLDER_CONTROLS: [ControlSpec; 14] = [
    (LABEL, STATIC, [12, 14, 178, 11], 0, "업무에 연결한 폴더"),
    (ROOTS, LIST, [12, 28, 178, 128], LIST_STYLE | LBS_NOTIFY as u32, ""),
    (CURRENT_PATH, STATIC, [202, 14, 178, 11], 0, ""),
    (FOLDER_ENTRIES, LIST, [202, 28, 178, 128], LIST_STYLE, ""),
    (ATTACH_ROOT, BUTTON, [12, 162, 85, 15], BUTTON_STYLE, "폴더 연결"),
    (DETACH_ROOT, BUTTON, [105, 162, 85, 15], BUTTON_STYLE, "연결 해제"),
    (OPEN_CHILD, BUTTON, [202, 162, 56, 15], BUTTON_STYLE, "하위 열기"),
    (PARENT_FOLDER, BUTTON, [263, 162, 56, 15], BUTTON_STYLE, "위로"),
    (ROOT_FOLDER, BUTTON, [324, 162, 56, 15], BUTTON_STYLE, "루트 보기"),
    (FOLDER_STATUS, STATIC, [12, 182, 368, 24], 0, ""),
    (REFRESH_FOLDER, BUTTON, [12, 211, 85, 16], BUTTON_STYLE, "목록 새로 고침"),
    (RELINK_ROOT, BUTTON, [105, 211, 85, 16], BUTTON_STYLE, "다시 연결…"),
    (RENAME_FOLDER_DISPLAY, BUTTON, [196, 211, 104, 16], BUTTON_STYLE, "표시 이름 변경…"),
    (CLOSE, BUTTON, [306, 211, 74, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "닫기"),
];

fn native_template(title: &str, height: u16, controls: &[ControlSpec]) -> Vec<u32> {
    native_template_with_style(title, height, controls, 0)
}

fn native_template_with_style(title: &str, height: u16, controls: &[ControlSpec], extra_style: u32) -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32 | extra_style;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 392, height, 0, 0];
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for &(id, class, geometry, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(geometry);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    // The Win32 template and each control start at a DWORD boundary.
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_manager_rejects_a_workspace_deactivated_by_another_store() {
        let profile = tempfile::tempdir().unwrap();
        let first_root = tempfile::tempdir().unwrap();
        let second_root = tempfile::tempdir().unwrap();
        let mut stale = WorkspaceStore::open(profile.path()).unwrap();
        let second = add_workspace(&mut stale, "같은 이름");
        let second_folder = stale.attach_folder(second, second_root.path()).unwrap();
        let first = add_workspace(&mut stale, "같은 이름");
        let first_folder = stale.attach_folder(first, first_root.path()).unwrap();
        assert_eq!(stale.state().active_workspace(), Some(first));

        let mut peer = WorkspaceStore::open(profile.path()).unwrap();
        peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
        let WorkspaceChange::ThreadCreated(thread) = peer.apply(WorkspaceCommand::CreateThread {
            workspace: second, title: "새 활성 채팅",
        }).unwrap() else { panic!("expected thread creation") };
        let path = profile.path().join("workspaces.json");
        let bytes = std::fs::read(&path).unwrap();
        let error = show_folder_dialog(HWND(-1isize as *mut _), &mut stale, first, FolderPrompts::native())
            .unwrap_err();
        assert!(error.to_string().contains("활성 업무가 변경됐습니다"));
        assert_eq!(stale.state().active_workspace(), Some(second));
        assert_eq!(stale.state().workspace(second).unwrap().active_thread(), thread);
        assert!(stale.state().linked_folder(first, first_folder).is_some());
        assert!(stale.state().linked_folder(second, second_folder).is_some());
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn linked_folder_relink_preserves_root_and_rejects_old_citation() {
        use jueony_editor_native::{DocumentSourceLocation, Paragraph, workspaces::{LinkedOriginal, WorkspaceChange}};
        use sha2::{Digest, Sha256};
        use windows::Win32::UI::WindowsAndMessaging::{CreateDialogIndirectParamW, DestroyWindow};

        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let old = scratch.path().join("old");
        let new = scratch.path().join("new");
        let neighbor = scratch.path().join("neighbor");
        for path in [&profile, &old, &neighbor] { std::fs::create_dir(path).unwrap(); }
        let bytes = include_bytes!("../tests/fixtures/narrow-table.hwpx");
        std::fs::write(old.join("source.hwpx"), bytes).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let make = |store: &mut WorkspaceStore, name| match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(id) => id,
            _ => panic!("workspace"),
        };
        std::fs::write(neighbor.join("source.hwpx"), bytes).unwrap();
        let other = make(&mut store, "다른 업무");
        let foreign = store.attach_folder(other, &neighbor).unwrap();
        let owner = make(&mut store, "선택 업무");
        let root = store.attach_folder(owner, &old).unwrap();
        let adjacent = store.attach_folder(owner, &neighbor).unwrap();
        let path = FolderRelativePath::parse(Path::new("source.hwpx")).unwrap();
        let revision = store.state().revision();
        let citation = LinkedOriginal::bind(&mut store, owner, revision, root, path.clone(), Sha256::digest(bytes).into(),
            DocumentSourceLocation::Body(Paragraph { section: 0, index: 0 })).unwrap();
        let answer = RefCell::new(None);
        let switch = Cell::new(false);
        let confirm_detach = Cell::new(false);
        let confirmed_path = RefCell::new(None);
        let pick = |_| {
            if switch.get() {
                let mut peer = WorkspaceStore::open(&profile).unwrap();
                peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner }).unwrap();
            }
            Ok(answer.take())
        };
        let state = FolderBrowser { store: RefCell::new(&mut store), workspace: owner,
            prompts: FolderPrompts { pick: &pick, confirm: &|_, path| {
                confirmed_path.replace(Some(path.to_owned()));
                Ok(confirm_detach.get())
            }},
            roots: RefCell::new(Vec::new()), cursor: RefCell::new(None), busy: Cell::new(false), failure: RefCell::new(None), initial: None };
        let template = native_template("합성 연결 폴더", 237, &FOLDER_CONTROLS);
        let instance = unsafe { GetModuleHandleW(None) }.unwrap();
        let window = unsafe { CreateDialogIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast(), None,
            Some(folder_proc), LPARAM((&state as *const FolderBrowser<'_>) as isize)) }.unwrap();
        let click = || unsafe { SendMessageW(window, WM_COMMAND, Some(WPARAM(RELINK_ROOT.into())), None) };
        click();
        assert_eq!(state.store.borrow().state().revision(), revision);
        assert_eq!(citation.open(&mut state.store.borrow_mut()).unwrap().bytes, bytes);
        answer.replace(Some(old.clone()));
        switch.set(true);
        click();
        switch.set(false);
        assert!(read_name(window, FOLDER_STATUS).unwrap().unwrap().contains("바뀌었습니다"));
        let mut store = state.store.borrow_mut();
        let revision = store.state().revision();
        let citation = LinkedOriginal::bind(&mut store, owner, revision, root, path.clone(), Sha256::digest(bytes).into(),
            DocumentSourceLocation::Body(Paragraph { section: 0, index: 0 })).unwrap();
        drop(store);
        std::fs::rename(&old, &new).unwrap();
        assert!(state.store.borrow().read_linked_document(owner, root, &path).is_err());
        answer.replace(Some(new.clone()));
        click();
        let mut store = state.store.borrow_mut();
        assert_eq!(store.state().linked_folder(owner, root).unwrap().directory(), std::fs::canonicalize(&new).unwrap());
        assert_eq!(store.state().linked_folder(owner, adjacent).unwrap().directory(), std::fs::canonicalize(&neighbor).unwrap());
        assert_eq!(store.state().linked_folder(other, foreign).unwrap().directory(), std::fs::canonicalize(&neighbor).unwrap());
        assert_eq!(store.read_linked_document(owner, root, &path).unwrap(), bytes);
        assert!(citation.open(&mut store).is_err());
        assert_eq!(std::fs::read(new.join("source.hwpx")).unwrap(), bytes);
        let revision_after_relink = store.state().revision();
        let fresh = LinkedOriginal::bind(&mut store, owner, revision_after_relink, root, path.clone(),
            Sha256::digest(bytes).into(), DocumentSourceLocation::Body(Paragraph { section: 0, index: 0 })).unwrap();
        assert_eq!(fresh.open(&mut store).unwrap().bytes, bytes);
        assert!(store.read_linked_document(owner, foreign, &path).is_err());
        drop(store);

        let detach = || unsafe { SendMessageW(window, WM_COMMAND, Some(WPARAM(DETACH_ROOT.into())), None) };
        detach();
        assert!(state.store.borrow().state().linked_folder(owner, root).is_some());
        confirm_detach.set(true);
        detach();
        assert_eq!(confirmed_path.take(), Some(std::fs::canonicalize(&new).unwrap()));
        assert!(fresh.open(&mut state.store.borrow_mut()).is_err());

        let mut reopened = WorkspaceStore::open(&profile).unwrap();
        assert!(reopened.state().linked_folder(owner, root).is_none());
        assert!(reopened.state().linked_folder(owner, adjacent).is_some());
        assert!(reopened.read_linked_document(owner, root, &path).is_err());
        reopened.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
        assert_eq!(reopened.read_linked_document(other, foreign, &path).unwrap(), bytes);
        assert!(reopened.read_linked_document(other, adjacent, &path).is_err());
        for directory in [&new, &neighbor] {
            assert_eq!(std::fs::read(directory.join("source.hwpx")).unwrap(), bytes);
        }
        assert!(state.failure.borrow().is_none());
        unsafe { DestroyWindow(window) }.unwrap();
    }
    use jueony_editor_native::workspaces::WorkspaceChange;
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DM_GETDEFID, DestroyWindow, GW_ENABLEDPOPUP, GWLP_USERDATA, GetDlgItemTextW, GetWindow, KillTimer,
        LB_GETCOUNT, LB_GETTEXT, LB_GETTEXTLEN, PostQuitMessage, SetTimer, WINDOW_EX_STYLE,
        WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    #[test]
    #[ignore = "requires a Windows desktop"]
    fn legacy_import_native_preview_cancel_approve_and_conflict() {
        thread_local! { static CHOICE: Cell<usize> = const { Cell::new(0) }; }
        unsafe extern "system" fn reply(owner: HWND, _: u32, _: usize, _: u32) {
            if let Ok(popup) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) } {
                if popup != owner {
                    let choice = CHOICE.get();
                    unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(choice)), None) };
                }
            }
        }
        let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("합성 업무 검사"),
            WS_POPUP, 0, 0, 300, 200, None, None, None, None) }.unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let source = scratch.path().join("synthetic.json");
        let data = r#"{"format":"jueony-webview-workspace-export","exportVersion":1,"state":{"version":1,"activeWorkspaceId":"a","workspaces":[{"id":"a","name":"합성 A","activeChatId":"a1"},{"id":"b","name":"합성 B","activeChatId":"b1"}],"chats":[{"id":"a1","workspaceId":"a","title":"채팅 A","messages":[]},{"id":"b1","workspaceId":"b","title":"채팅 B","messages":[]}]}}"#;
        std::fs::write(&source, data).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let run = |store: &mut WorkspaceStore, choice| {
            CHOICE.set(choice);
            let timer = unsafe { SetTimer(Some(owner), 2, 20, Some(reply)) };
            assert_ne!(timer, 0);
            let result = review_workspace_import(owner, store, &source);
            unsafe { let _ = KillTimer(Some(owner), timer); }
            result
        };
        let target = scratch.path().join("workspaces.json");
        assert!(!run(&mut store, IDCANCEL.0 as usize).unwrap());
        assert!(!target.exists());
        assert!(run(&mut store, IDOK.0 as usize).unwrap());
        let active = store.state().active_workspace().unwrap();
        let active_thread = store.state().workspace(active).unwrap().active_thread();
        let mut peer = WorkspaceStore::open(scratch.path()).unwrap();
        peer.apply(WorkspaceCommand::CreateWorkspace { name: "다른 창에서 추가" }).unwrap();
        peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: active }).unwrap();
        let bytes = std::fs::read(&target).unwrap();
        assert!(matches!(run(&mut store, IDOK.0 as usize),
            Err(WorkspaceDialogError::Storage(WorkspaceStoreError::StaleState))));
        assert_eq!(std::fs::read(&target).unwrap(), bytes);
        assert!(!run(&mut peer, IDCANCEL.0 as usize).unwrap());
        assert_eq!(std::fs::read(&target).unwrap(), bytes);
        assert!(run(&mut peer, IDOK.0 as usize).unwrap());
        assert_eq!(std::fs::read(&source).unwrap(), data.as_bytes());
        let reopened = WorkspaceStore::open(scratch.path()).unwrap();
        let [a, b, added_by_peer, copy_a, copy_b] = reopened.state().workspaces() else {
            panic!("expected three existing and two imported workspaces");
        };
        assert_eq!(reopened.state().active_workspace(), Some(active));
        assert_eq!((a.id(), a.active_thread()), (active, active_thread));
        assert_eq!(added_by_peer.name(), "다른 창에서 추가");
        assert_eq!(copy_a.name(), a.name());
        assert_eq!(copy_b.name(), b.name());
        assert_ne!(copy_a.id(), a.id());
        assert_ne!(copy_a.active_thread(), active_thread);
        assert!(reopened.state().thread(a.id(), b.active_thread()).is_none());
        assert!(reopened.state().thread(a.id(), copy_a.active_thread()).is_none());
        assert!(WorkspaceStore::open(other.path()).unwrap().state().workspaces().is_empty());
        unsafe { DestroyWindow(owner).unwrap() };
    }

    #[test]
    fn rejects_a_missing_owner() {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        assert!(matches!(show_workspace_dialog(HWND::default(), &mut store), Err(WorkspaceDialogError::InvalidOwner)));
    }

    #[test]
    #[cfg(feature = "native-isolated-desktop-tests")]
    fn modal_commands_restore_and_edit_exact_workspace_and_thread_ids() {
        run_workspace_desktop_probe("modal_commands_restore_and_edit_exact_workspace_and_thread_ids", verify_chat_isolation);
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn verify_chat_isolation() {
        const REOPEN: &str = "JUEONY_G006_REOPEN";
        let show = |store: &mut WorkspaceStore, exercise| {
            let driver = Driver { exercise, attempts: Cell::new(0), result: RefCell::new(None) };
            let owner = Owner::new(&driver).unwrap();
            assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
            show_workspace_dialog(owner.0, store).unwrap();
            driver.result.borrow_mut().take().unwrap().unwrap();
            assert!(unsafe { IsWindowEnabled(owner.0) }.as_bool());
        };
        if let Some(profile) = std::env::var_os(REOPEN) {
            let profile = Path::new(&profile);
            let snapshot = profile.join("workspaces.json");
            let before = std::fs::read(&snapshot).unwrap();
            let mut store = WorkspaceStore::open(profile).unwrap();
            let [first, second] = store.state().workspaces() else { panic!("expected two workspaces") };
            assert_eq!(store.state().active_workspace(), Some(first.id()));
            assert_eq!(first.active_thread(), first.threads()[0].id());
            assert_eq!(second.active_thread(), second.threads()[1].id());
            for (workspace, prefix) in [(first, "A"), (second, "B")] {
                for (index, thread) in workspace.threads()[..2].iter().enumerate() {
                    let messages: Vec<_> = thread.messages().iter().map(|message| message.text()).collect();
                    let mut expected = vec![format!("{prefix}{index} question"), format!("{prefix}{index} answer")];
                    if prefix == "A" && index == 0 {
                        expected.extend(["new question".to_owned(), "new answer".to_owned()]);
                    }
                    assert_eq!(messages, expected);
                }
            }
            assert_eq!(first.threads()[1].title(), "검토 📝");
            assert!(first.threads()[2].messages().is_empty());
            assert_eq!(second.threads()[1].title(), "같은 채팅");
            show(&mut store, drive_cancel_chat_rename);
            assert_eq!(std::fs::read(snapshot).unwrap(), before);
            return;
        }

        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        for prefix in ["A", "B"] {
            let workspace = add_workspace(&mut store, "같은 업무");
            for index in 0..2 {
                if index == 1 {
                    store.apply(WorkspaceCommand::CreateThread { workspace, title: "같은 채팅" }).unwrap();
                }
                let thread = store.state().workspace(workspace).unwrap().active_thread();
                store.append_exchange(workspace, thread, store.state().revision(),
                    &format!("{prefix}{index} question"), &format!("{prefix}{index} answer")).unwrap();
            }
        }

        show(&mut store, drive_dialog);
        let stale = store.state().clone();
        STALE_CHAT_PROFILE.set(scratch.path().to_owned());
        show(&mut store, drive_stale_chat_rename);
        let before = STALE_CHAT_BYTES.take();
        assert_eq!(store.state(), &stale);
        assert_eq!(std::fs::read(scratch.path().join("workspaces.json")).unwrap(), before);
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "workspace_dialog::tests::modal_commands_restore_and_edit_exact_workspace_and_thread_ids"])
            .env(REOPEN, scratch.path()).output().unwrap();
        assert!(child.status.success(), "{}{}", String::from_utf8_lossy(&child.stdout),
            String::from_utf8_lossy(&child.stderr));
        assert_eq!(std::fs::read(scratch.path().join("workspaces.json")).unwrap(), before);
    }

    #[test]
    #[cfg(feature = "native-isolated-desktop-tests")]
    fn modal_folder_browser_attaches_browses_and_confirms_detach_by_root_id() {
        run_workspace_desktop_probe("modal_folder_browser_attaches_browses_and_confirms_detach_by_root_id", verify_folder_browser);
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn verify_folder_browser() {
        use std::fs;
        const REOPEN: &str = "JUEONY_G007_REOPEN";
        if let Some(profile) = std::env::var_os(REOPEN) {
            let mut store = WorkspaceStore::open(Path::new(&profile)).unwrap();
            let active = store.state().active_workspace().unwrap();
            let separate = store.state().workspaces().iter().find(|workspace| workspace.id() != active).unwrap().id();
            for (workspace, roots) in [(active, 2), (separate, 1)] {
                store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
                let driver = Driver {
                    exercise: if roots == 2 { drive_two_inline_roots } else { drive_one_inline_root },
                    attempts: Cell::new(0), result: RefCell::new(None),
                };
                let owner = Owner::new(&driver).unwrap();
                assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
                show_workspace_dialog(owner.0, &mut store).unwrap();
                driver.result.borrow_mut().take().unwrap().unwrap();
            }
            return;
        }

        let scratch = tempfile::tempdir().unwrap();
        let alpha = scratch.path().join("원본 한");
        let beta = scratch.path().join("원본 둘");
        let missing = scratch.path().join("이동 전");
        let moved = scratch.path().join("이동 후");
        let other = scratch.path().join("다른 업무");
        let session = scratch.path().join("업무 상태");
        fs::create_dir_all(alpha.join("하위")).unwrap();
        for path in [&beta, &missing, &other, &session] {
            fs::create_dir(path).unwrap();
        }
        fs::write(alpha.join("하위/한글.txt"), b"nested contents").unwrap();
        fs::create_dir_all(beta.join("하위/깊이")).unwrap();
        fs::create_dir(beta.join("형제")).unwrap();
        fs::write(beta.join("하위/깊이/한글.txt"), b"second source").unwrap();
        fs::write(beta.join("형제/한글.txt"), b"sibling source").unwrap();
        fs::write(missing.join("이동.txt"), b"moved source").unwrap();
        fs::write(other.join("다른.txt"), b"separate source").unwrap();

        let mut store = WorkspaceStore::open(&session).unwrap();
        let separate = add_workspace(&mut store, "다른 업무");
        store.attach_folder(separate, &other).unwrap();
        let active = add_workspace(&mut store, "현재 업무");
        let first = store.attach_folder(active, &alpha).unwrap();
        let second = store.attach_folder(active, &missing).unwrap();
        let revision = store.state().revision();
        fs::rename(&missing, &moved).unwrap();

        let picks = Cell::new(0);
        let pick = |_parent| {
            let index = picks.get();
            picks.set(index + 1);
            Ok(match index {
                0 => None,
                1 => Some(alpha.clone()),
                _ => Some(beta.clone()),
            })
        };
        let checked = RefCell::new(Vec::new());
        let confirm = |_parent, folder: &Path| {
            let mut checked = checked.borrow_mut();
            checked.push(folder.to_owned());
            Ok(checked.len() == 2)
        };
        let driver = Driver { exercise: drive_folders, attempts: Cell::new(0), result: RefCell::new(None) };
        let owner = Owner::new(&driver).unwrap();
        assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
        show_folder_dialog(owner.0, &mut store, active, FolderPrompts { pick: &pick, confirm: &confirm }).unwrap();
        driver.result.borrow_mut().take().expect("received native folder commands").unwrap();
        assert_eq!(picks.get(), 3);
        assert_eq!(checked.into_inner(), vec![fs::canonicalize(&beta).unwrap(); 2]);

        let reopened = WorkspaceStore::open(&session).unwrap();
        assert_eq!(reopened.state().revision(), revision + 2);
        let active_roots = reopened.state().workspace(active).unwrap().linked_folders();
        assert_eq!(active_roots.iter().map(|folder| folder.id()).collect::<Vec<_>>(), [first, second]);
        assert_eq!(reopened.state().workspace(separate).unwrap().linked_folders().len(), 1);
        let restarted = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "workspace_dialog::tests::modal_folder_browser_attaches_browses_and_confirms_detach_by_root_id"])
            .env(REOPEN, &session).output().unwrap();
        assert!(restarted.status.success(), "{}{}", String::from_utf8_lossy(&restarted.stdout),
            String::from_utf8_lossy(&restarted.stderr));
        assert_eq!(fs::read(alpha.join("하위/한글.txt")).unwrap(), b"nested contents");
        assert_eq!(fs::read(beta.join("하위/깊이/한글.txt")).unwrap(), b"second source");
        assert_eq!(fs::read(beta.join("형제/한글.txt")).unwrap(), b"sibling source");
        assert_eq!(fs::read(moved.join("이동.txt")).unwrap(), b"moved source");
        assert_eq!(fs::read(other.join("다른.txt")).unwrap(), b"separate source");
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_detach_confirmation_defaults_to_cancel() {
        let scratch = tempfile::tempdir().unwrap();
        let driver = Driver {
            exercise: |popup| {
                let window_default = unsafe { SendMessageW(popup, DM_GETDEFID, None, None) };
                (window_default.0 as u16 == CLOSE).then_some(())
                    .ok_or_else(|| format!("Cancel was not the default button: {window_default:?}"))
            },
            attempts: Cell::new(0),
            result: RefCell::new(None),
        };
        let owner = Owner::new(&driver).unwrap();
        assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
        assert!(!confirm_detach(owner.0, scratch.path()).unwrap());
        driver.result.borrow_mut().take().expect("inspected the actual confirmation").unwrap();
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn workspace_folder_split_preserves_native_lists_and_sources() {
        run_workspace_desktop_probe("workspace_folder_split_preserves_native_lists_and_sources", verify_folder_split);
    }

    /// G014: the separator between the chat list and the linked folder list is the next Tab stop
    /// after the chat list, takes the arrow keys, moves with Down, Up and Home alone, and the
    /// keyboard result is saved when the window closes and read back by a reopened store.
    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn g014_workspace_split_is_reached_moved_and_saved_from_the_keyboard() {
        run_workspace_desktop_probe("g014_workspace_split_is_reached_moved_and_saved_from_the_keyboard", verify_keyboard_split);
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn verify_keyboard_split() {
        use crate::file_dialog::modal_test::{ModalWatchdog, take_hook_failure};
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        add_workspace(&mut store, "키보드 업무");
        assert_eq!(store.workspace_dialog_split(), None);
        let revision = store.state().revision();
        let driver = Driver { exercise: drive_keyboard_split, attempts: Cell::new(0), result: RefCell::new(None) };
        let owner = Owner::new(&driver).unwrap();
        assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
        take_hook_failure();
        {
            // A dialog nothing answers for 20 s is cancelled and reported instead of hanging the run.
            let _watchdog = ModalWatchdog::start(owner.0, || "G014 keyboard split steps".to_owned());
            show_workspace_dialog(owner.0, &mut store).unwrap();
        }
        assert_eq!(take_hook_failure(), None);
        driver.result.borrow_mut().take().expect("received keyboard split commands").unwrap();
        // Home moved the separator to the chat list minimum, which is stored as share 0.
        assert_eq!(store.workspace_dialog_split(), Some(0));
        assert_eq!(store.state().revision(), revision);
        assert_eq!(WorkspaceStore::open(scratch.path()).unwrap().workspace_dialog_split(), Some(0));
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_keyboard_split(dialog: HWND) -> Result<(), String> {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::{
            Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_DOWN, VK_HOME, VK_UP},
            WindowsAndMessaging::{DLGC_WANTARROWS, GetClientRect, GetNextDlgTabItem, WM_GETDLGCODE, WM_KEYDOWN},
        };
        let child = |id| control(dialog, id).map_err(|error| error.to_string());
        let threads = child(THREADS)?;
        let grip = child(FOLDER_SPLITTER)?;
        let send = |window, msg, word, data| unsafe {
            SendMessageW(window, msg, Some(WPARAM(word)), Some(LPARAM(data))).0
        };
        let height = |window| {
            let mut rect = RECT::default();
            unsafe { GetClientRect(window, &mut rect) }.map_err(|error| error.to_string())?;
            Ok::<_, String>(rect.bottom)
        };
        let expect = |correct: bool, label: &str| correct.then_some(()).ok_or_else(|| label.to_owned());
        let (name, role, _) = crate::accessibility::accessible_client(grip).map_err(|error| error.to_string())?;
        expect(name == "채팅 및 연결 폴더 목록 높이 조절"
            && role == windows::Win32::UI::Accessibility::ROLE_SYSTEM_PUSHBUTTON as i32,
            "the separator does not expose its accessible name and button role")?;
        expect(unsafe { GetNextDlgTabItem(dialog, Some(threads), false) }.ok() == Some(grip),
            "Tab from the chat list does not reach the separator")?;
        expect(send(grip, WM_GETDLGCODE, 0, 0) & DLGC_WANTARROWS as isize != 0,
            "the separator leaves the arrow keys to dialog navigation")?;
        unsafe { let _ = SetFocus(Some(grip)); }
        expect(unsafe { GetFocus() } == grip, "the separator does not take the keyboard focus")?;
        let upper = height(threads)?;
        send(grip, WM_KEYDOWN, usize::from(VK_DOWN.0), 0);
        expect(height(threads)? > upper, "Down did not grow the chat list")?;
        send(grip, WM_KEYDOWN, usize::from(VK_UP.0), 0);
        expect(height(threads)? == upper, "Up did not return the chat list to its height")?;
        send(grip, WM_KEYDOWN, usize::from(VK_HOME.0), 0);
        expect(height(threads)? < upper && height(threads)? > 0, "Home did not move to the chat list minimum")?;
        expect(unsafe { GetFocus() } == grip, "the separator lost the focus while moving")?;
        check_narrow_workspace(dialog)
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn check_narrow_workspace(dialog: HWND) -> Result<(), String> {
        use crate::screen_fit::{self, TEST_WORK_AREA};
        use windows::Win32::{
            Foundation::{POINT, RECT}, Graphics::Gdi::ClientToScreen,
            UI::{Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::{
                GetClientRect, GetWindowRect, GWL_STYLE, GW_OWNER, MapDialogRect, MoveWindow, SPI_SETWORKAREA, WS_HSCROLL,
                WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_MOVING, WM_NEXTDLGCTL, WM_SETTINGCHANGE, WM_SIZING, WM_TIMER,
                WMSZ_BOTTOMRIGHT, WMSZ_RIGHT,
            }},
        };
        let rect = |window| {
            let mut bounds = RECT::default();
            unsafe { GetWindowRect(window, &mut bounds) }.map_err(|error| error.to_string())?;
            Ok::<_, String>(bounds)
        };
        let contains = |outer: RECT, inner: RECT| inner.left >= outer.left && inner.top >= outer.top
            && inner.right <= outer.right && inner.bottom <= outer.bottom && inner.right > inner.left && inner.bottom > inner.top;
        let size = |rect: RECT| (rect.right - rect.left, rect.bottom - rect.top);
        let user_drag = |edge: Option<u32>, mut proposed: RECT| {
            unsafe {
                SendMessageW(dialog, WM_ENTERSIZEMOVE, None, None);
                SendMessageW(dialog, if edge.is_some() { WM_SIZING } else { WM_MOVING },
                    Some(WPARAM(edge.unwrap_or(0) as usize)), Some(LPARAM((&mut proposed as *mut RECT) as isize)));
                let (width, height) = size(proposed);
                let moved = MoveWindow(dialog, proposed.left, proposed.top, width, height, true);
                SendMessageW(dialog, WM_EXITSIZEMOVE, None, None);
                moved.map_err(|error| error.to_string())
            }
        };
        let timer = || unsafe { SendMessageW(dialog, WM_TIMER, Some(WPARAM(screen_fit::FOCUS_TIMER)), None) };
        let display = || unsafe { SendMessageW(dialog, WM_SETTINGCHANGE, Some(WPARAM(SPI_SETWORKAREA.0 as usize)), None) };
        let owner = unsafe { GetWindow(dialog, GW_OWNER) }.map_err(|error| error.to_string())?;
        let initial = rect(dialog)?;
        let mut narrow = RECT { right: 284, bottom: 205, ..RECT::default() };
        unsafe { MapDialogRect(dialog, &mut narrow) }.map_err(|error| error.to_string())?;
        let area = RECT { left: initial.left, top: initial.top, right: initial.left + narrow.right,
            bottom: initial.top + narrow.bottom };
        let prior = TEST_WORK_AREA.replace(Some(area));
        let result = (|| {
            // This probe's owner is a stock test window; deliver the same owner hook as the editor.
            screen_fit::route_owner_message(owner, WM_SETTINGCHANGE, WPARAM(SPI_SETWORKAREA.0 as usize), LPARAM(0));
            if !contains(area, rect(dialog)?) { return Err("the workspace frame exceeds the narrow work area".into()); }
            let folders = control(dialog, INLINE_FOLDERS).map_err(|error| error.to_string())?;
            let close = control(dialog, CLOSE).map_err(|error| error.to_string())?;
            let mut saw_folders = false;
            let mut saw_close = false;
            for _ in 0..CONTROLS.len() {
                unsafe { SendMessageW(dialog, WM_NEXTDLGCTL, None, None); }
                timer();
                let focus = unsafe { GetFocus() };
                if focus != folders && focus != close { continue; }
                let mut client = RECT::default();
                let mut origin = POINT::default();
                unsafe { GetClientRect(dialog, &mut client) }.map_err(|error| error.to_string())?;
                if !unsafe { ClientToScreen(dialog, &mut origin) }.as_bool() { return Err("missing client origin".into()); }
                let visible = RECT { left: origin.x, top: origin.y, right: origin.x + client.right, bottom: origin.y + client.bottom };
                if !contains(visible, rect(focus)?) || !contains(area, rect(focus)?) {
                    return Err("the focused folder list or Close button is clipped".into());
                }
                saw_folders |= focus == folders;
                saw_close |= focus == close;
                if saw_folders && saw_close { break; }
            }
            if !saw_folders || !saw_close || screen_fit::dialog_scroll_offset(dialog).x == 0 {
                return Err("Tab did not reach both right-hand controls using horizontal scroll".into());
            }

            let clipped = rect(dialog)?;
            user_drag(None, RECT { left: clipped.left + 4, top: clipped.top + 3,
                right: clipped.right + 4, bottom: clipped.bottom + 3 })?;
            let large = RECT { left: initial.left - 30, top: initial.top - 30,
                right: initial.right + 150, bottom: initial.bottom + 150 };
            TEST_WORK_AREA.set(Some(large));
            display();
            timer();
            if size(rect(dialog)?) != size(initial) || screen_fit::dialog_scroll_offset(dialog) != POINT::default() {
                return Err("moving the constrained dialog lost its original size or content origin".into());
            }
            let (width, height) = size(initial);
            let mut client = RECT::default();
            unsafe { GetClientRect(dialog, &mut client) }.map_err(|error| error.to_string())?;
            let mut minimum = MINMAXINFO::default();
            unsafe { SendMessageW(dialog, WM_GETMINMAXINFO, None, Some(LPARAM((&mut minimum as *mut MINMAXINFO) as isize))); }
            let minimum_client_width = minimum.ptMinTrackSize.x - (width - client.right);
            let height_limit = size(clipped).1.min(minimum.ptMinTrackSize.y - 1).min(height - 1);
            if minimum_client_width <= 0 || height_limit <= 0 {
                return Err(format!("invalid workspace minimum: frame={initial:?}, client={client:?}, min={:?}, clipped={clipped:?}",
                    minimum.ptMinTrackSize));
            }
            let short_area = RECT { bottom: large.top + height_limit, ..large };
            TEST_WORK_AREA.set(Some(short_area));
            display();
            timer();
            let short = rect(dialog)?;
            let mut short_client = RECT::default();
            unsafe { GetClientRect(dialog, &mut short_client) }.map_err(|error| error.to_string())?;
            let style = unsafe { GetWindowLongPtrW(dialog, GWL_STYLE) } as u32;
            // The vertical bar needs non-client space. When there is room the outer frame grows
            // just enough to preserve the dialog's minimum client width.
            let fitted_width = width.max(minimum_client_width + size(short).0 - short_client.right);
            if !contains(short_area, short) || size(short) != (fitted_width, height_limit)
                || style & (WS_HSCROLL | WS_VSCROLL).0 != WS_VSCROLL.0 {
                return Err(format!("height-only fit: initial={initial:?}, minimum={:?}, area={short_area:?}, frame={short:?}, client={short_client:?}, expected={}x{height_limit}, style={style:#x}",
                    minimum.ptMinTrackSize, fitted_width));
            }
            let wider = RECT { right: short.right + 24, ..short };
            user_drag(Some(WMSZ_RIGHT), wider)?;
            TEST_WORK_AREA.set(Some(large));
            display();
            timer();
            let restored = rect(dialog)?;
            if size(restored) != (size(wider).0, height) || !contains(large, restored) {
                return Err(format!("width-only resize: initial={initial:?}, proposed={wider:?}, area={large:?}, restored={restored:?}"));
            }
            let corner = RECT { right: restored.right + 12, bottom: restored.bottom + 20, ..restored };
            user_drag(Some(WMSZ_BOTTOMRIGHT), corner)?;
            display();
            timer();
            let actual = rect(dialog)?;
            if size(actual) != size(corner) || !contains(large, actual) {
                return Err(format!("corner resize after display change: proposed={corner:?}, area={large:?}, actual={actual:?}"));
            }
            Ok(())
        })();
        TEST_WORK_AREA.set(prior);
        result
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn run_workspace_desktop_probe(test: &str, verify: fn()) {
        use windows::{Win32::Foundation::HANDLE, core::BOOL};
        use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
        use std::ffi::c_void;

        const CHILD: &str = "JUEONY_WORKSPACE_DESKTOP_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", &format!("workspace_dialog::tests::{test}")])
                .env(CHILD, "1")
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(output.status.success() && stdout.lines().any(|line| line.starts_with("test result: ok. 1 passed; 0 failed;")),
                "{stdout}{}", String::from_utf8_lossy(&output.stderr));
            return;
        }

        windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
            mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);

        let original = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        assert!(!original.is_invalid());
        let name: Vec<_> = format!("Jueony-WorkspaceSplit-{}", std::process::id())
            .encode_utf16().chain([0]).collect();
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(),
            std::ptr::null(), 0, 0x0087, std::ptr::null()) };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        assert!(unsafe { SetThreadDesktop(desktop) }.as_bool(), "{}", Error::from_thread());
        let dpi = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let outcome = std::panic::catch_unwind(verify);
        unsafe { SetThreadDpiAwarenessContext(dpi) };
        // User32 can retain the desktop until this dedicated test process exits.
        if !unsafe { SetThreadDesktop(original) }.as_bool()
            || !unsafe { CloseDesktop(desktop) }.as_bool()
        {
            let error = Error::from_thread();
            assert_eq!(error.code().0 as u32, 0x8007_00AA, "{error}");
        }
        outcome.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn verify_folder_split() {
        use std::fs;
        let scratch = tempfile::tempdir().unwrap();
        let session = scratch.path().join("profile");
        fs::create_dir(&session).unwrap();
        let mut store = WorkspaceStore::open(&session).unwrap();
        let separate = add_workspace(&mut store, "다른 업무");
        store.attach_folder(separate, scratch.path()).unwrap();
        let active = add_workspace(&mut store, "합성 업무");
        for index in 0..24 {
            let root = scratch.path().join(format!("합성 {index:02}"));
            fs::create_dir(&root).unwrap();
            fs::create_dir(root.join(format!("하위 {index:02}"))).unwrap();
            fs::write(root.join("원본.txt"), index.to_string()).unwrap();
            store.attach_folder(active, &root).unwrap();
            store.apply(WorkspaceCommand::CreateThread { workspace: active, title: &format!("채팅 {index:02}") }).unwrap();
        }
        let snapshot = session.join("workspaces.json");
        let before = fs::read(&snapshot).unwrap();
        let revision = store.state().revision();
        assert_eq!(store.workspace_dialog_split(), None);
        for (exercise, share, unchanged) in [
            (drive_split as fn(HWND) -> Result<(), String>, 0, false),
            (commit_reopened_split, 1000, false),
            (cancel_reopened_split, 1000, true),
        ] {
            let driver = Driver { exercise, attempts: Cell::new(0), result: RefCell::new(None) };
            let owner = Owner::new(&driver).unwrap();
            assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
            let mut reopened = WorkspaceStore::open(&session).unwrap();
            let previous = fs::read(&snapshot).unwrap();
            show_workspace_dialog(owner.0, &mut reopened).unwrap();
            driver.result.borrow_mut().take().expect("received split commands").unwrap();
            assert_eq!(reopened.workspace_dialog_split(), Some(share));
            assert_eq!(reopened.state().revision(), revision);
            if unchanged {
                assert_eq!(fs::read(&snapshot).unwrap(), previous);
            }
        }
        let mut observed: serde_json::Value = serde_json::from_slice(&fs::read(snapshot).unwrap()).unwrap();
        observed["state"].as_object_mut().unwrap().remove("workspace_dialog_split");
        assert_eq!(observed, serde_json::from_slice::<serde_json::Value>(&before).unwrap());

        let sparse = scratch.path().join("sparse");
        fs::create_dir(&sparse).unwrap();
        let mut sparse_store = WorkspaceStore::open(&sparse).unwrap();
        add_workspace(&mut sparse_store, "빈 연결 폴더");
        let driver = Driver { exercise: drive_split, attempts: Cell::new(0), result: RefCell::new(None) };
        let owner = Owner::new(&driver).unwrap();
        assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
        show_workspace_dialog(owner.0, &mut sparse_store).unwrap();
        driver.result.borrow_mut().take().expect("received sparse split commands").unwrap();

        for index in 0..24 {
            let root = scratch.path().join(format!("합성 {index:02}"));
            assert_eq!(fs::read(root.join("원본.txt")).unwrap(), index.to_string().as_bytes());
        }
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn commit_reopened_split(dialog: HWND) -> Result<(), String> {
        reopen_split(dialog, true)
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn cancel_reopened_split(dialog: HWND) -> Result<(), String> {
        reopen_split(dialog, false)
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn reopen_split(dialog: HWND, commit: bool) -> Result<(), String> {
        use windows::Win32::{Foundation::RECT, UI::{
            Input::KeyboardAndMouse::VK_ESCAPE,
            WindowsAndMessaging::{GetClientRect, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE},
        }};
        let height = |id| -> Result<i32, String> {
            let mut rect = RECT::default();
            let list = control(dialog, id).map_err(|error| error.to_string())?;
            unsafe { GetClientRect(list, &mut rect) }.map_err(|error| error.to_string())?;
            Ok(rect.bottom)
        };
        let before = [height(THREADS)?, height(INLINE_FOLDERS)?];
        if (commit && before[0] >= before[1]) || (!commit && before[0] <= before[1]) {
            return Err(format!("persisted split was not restored: {before:?}"));
        }
        let grip = control(dialog, FOLDER_SPLITTER).map_err(|error| error.to_string())?;
        let send = |msg, word, data| unsafe { SendMessageW(grip, msg, Some(WPARAM(word)), Some(LPARAM(data))) };
        send(WM_LBUTTONDOWN, 0, 0);
        let y = if commit { 32000isize } else { -32000isize };
        send(WM_MOUSEMOVE, 0, y << 16);
        if commit {
            send(WM_LBUTTONUP, 0, y << 16);
        } else {
            send(WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
            if [height(THREADS)?, height(INLINE_FOLDERS)?] != before {
                return Err("Escape changed the reopened split".into());
            }
        }
        Ok(())
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_split(dialog: HWND) -> Result<(), String> {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetCapture, GetFocus, ReleaseCapture, SetCapture, SetFocus, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_UP},
            WindowsAndMessaging::{
                DLGC_WANTMESSAGE, GetClientRect, GetWindowRect, LB_GETTOPINDEX, LB_SETTOPINDEX,
                MoveWindow, WM_GETDLGCODE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
            },
        };
        let child = |id| control(dialog, id).map_err(|error| error.to_string());
        let threads = child(THREADS)?;
        let folders = child(INLINE_FOLDERS)?;
        let grip = child(FOLDER_SPLITTER)?;
        let send = |window, msg, word, data| unsafe {
            SendMessageW(window, msg, Some(WPARAM(word)), Some(LPARAM(data))).0
        };
        let height = |window| {
            let mut rect = RECT::default();
            unsafe { GetClientRect(window, &mut rect) }.map_err(|error| error.to_string())?;
            Ok::<_, String>(rect.bottom)
        };
        let expect = |correct: bool, label: &str| correct.then_some(()).ok_or_else(|| label.to_owned());
        let chat_count = send(threads, LB_GETCOUNT, 0, 0);
        if chat_count == 1 {
            expect(send(folders, LB_GETCOUNT, 0, 0) == 0, "empty folder list contains a root")?;
            let lower = height(folders)?;
            send(grip, WM_KEYDOWN, usize::from(VK_HOME.0), 0);
            return expect(height(threads)? > 0 && height(folders)? > lower, "sparse lists did not resize");
        }
        expect(chat_count == 25, "chat rows changed")?;
        expect(send(folders, LB_GETCOUNT, 0, 0) == 24, "folder roots leaked across workspaces")?;
        for list in [threads, folders] {
            send(list, LB_SETCURSEL, 4, 0);
            send(list, LB_SETTOPINDEX, 2, 0);
        }
        let check_scroll = |phase| {
            for (name, list) in [("chat", threads), ("folder", folders)] {
                let top = send(list, LB_GETTOPINDEX, 0, 0);
                expect(top == 2, &format!("{phase}: {name} list scroll changed to {top}, list height {}", height(list)?))?;
            }
            Ok::<_, String>(())
        };
        check_scroll("before drag")?;
        let upper = height(threads)?;
        let lower = height(folders)?;
        expect(upper > lower, "default split was not restored on open")?;
        send(grip, WM_LBUTTONDOWN, 0, 4 << 16);
        send(grip, WM_MOUSEMOVE, 0, 4 << 16);
        expect(height(threads)? == upper && height(folders)? == lower, "drag jumped at its grab point")?;
        send(grip, WM_MOUSEMOVE, 0, 32000 << 16);
        expect(height(threads)? > upper, "drag did not change the split")?;
        expect(send(grip, WM_GETDLGCODE, usize::from(VK_ESCAPE.0), 0) & DLGC_WANTMESSAGE as isize != 0,
            "dialog would consume Escape during the drag")?;
        send(grip, WM_KEYDOWN, usize::from(VK_ESCAPE.0), 0);
        expect(height(threads)? == upper && height(folders)? == lower, "Escape did not restore the split")?;
        expect(unsafe { GetCapture() } != grip, "Escape retained mouse capture")?;
        send(grip, WM_LBUTTONDOWN, 0, 4 << 16);
        send(grip, WM_MOUSEMOVE, 0, 32000 << 16);
        unsafe { SetCapture(threads); }
        expect(height(threads)? == upper && height(folders)? == lower, "capture loss did not restore the split")?;
        unsafe { let _ = ReleaseCapture(); }
        send(grip, WM_LBUTTONDOWN, 0, 0);
        send(grip, WM_MOUSEMOVE, 0, 32000 << 16);
        send(grip, WM_LBUTTONUP, 0, 32000 << 16);
        expect(height(threads)? > upper && height(folders)? < lower && height(folders)? > 0, "drag did not clamp lower list")?;
        expect(unsafe { GetFocus() } == grip, "separator lost focus during drag")?;
        unsafe { let _ = SetFocus(Some(grip)); }
        send(grip, WM_KEYDOWN, usize::from(VK_HOME.0), 0);
        expect(height(threads)? < upper && height(threads)? > 0 && height(folders)? > lower, "Home did not clamp upper list")?;

        check_scroll("after drag and Home")?;
        let home_heights = [height(threads)?, height(folders)?];
        let mut frame = RECT::default();
        unsafe { GetWindowRect(dialog, &mut frame) }.map_err(|error| error.to_string())?;
        let dpi = unsafe { GetDpiForWindow(dialog) };
        expect(dpi > 0, "missing dialog DPI")?;
        let min = &mut MINMAXINFO::default();
        send(dialog, WM_GETMINMAXINFO, 0, min as *mut MINMAXINFO as isize);
        expect(min.ptMinTrackSize.y > 0 && min.ptMinTrackSize.y < frame.bottom - frame.top, "invalid minimum frame")?;
        unsafe { MoveWindow(dialog, frame.left, frame.top, min.ptMinTrackSize.x, min.ptMinTrackSize.y, true) }
            .map_err(|error| error.to_string())?;
        expect(height(threads)? > 0 && height(folders)? > 0, "minimum frame hid a list")?;
        let min_upper = height(threads)?;
        let max_lower = height(folders)?;
        send(grip, WM_KEYDOWN, usize::from(VK_DOWN.0), 0);
        expect(height(threads)? > min_upper, "Down did not grow the chat list")?;
        send(grip, WM_KEYDOWN, usize::from(VK_UP.0), 0);
        expect(height(threads)? == min_upper, "Up did not return to the minimum")?;
        send(grip, WM_KEYDOWN, usize::from(VK_END.0), 0);
        expect(height(folders)? == min_upper && height(threads)? == max_lower, "End did not preserve the folder minimum")?;
        send(grip, WM_KEYDOWN, usize::from(VK_HOME.0), 0);
        expect(height(threads)? == min_upper && height(folders)? == max_lower, "Home did not preserve the chat minimum")?;
        check_scroll("after minimum resize")?;
        unsafe { MoveWindow(dialog, frame.left, frame.top, frame.right - frame.left, frame.bottom - frame.top, true) }
            .map_err(|error| error.to_string())?;
        send(dialog, RELAYOUT, 0, 0);
        expect(unsafe { GetDpiForWindow(dialog) } == dpi, "unexpected OS DPI change during resize")?;
        expect([height(threads)?, height(folders)?] == home_heights, "original frame did not restore the split")?;
        for list in [threads, folders] {
            expect(send(list, LB_GETCURSEL, 0, 0) == 4, "list selection changed")?;

        }
        check_scroll("after original-size relayout")?;
        expect(unsafe { GetFocus() } == grip, "separator lost focus during resize")?;
        let toggle = child(TOGGLE_INLINE_FOLDER)?;
        unsafe { let _ = SetFocus(Some(toggle)); }
        send(folders, LB_SETCURSEL, 0, 0);
        send(dialog, WM_COMMAND, usize::from(TOGGLE_INLINE_FOLDER), toggle.0 as isize);
        expect(unsafe { GetFocus() } == toggle, "toggle lost focus")?;
        send(folders, LB_SETCURSEL, 1, 0);
        check_list(dialog, INLINE_FOLDERS, 1, 25, "    하위 00")?;
        send(folders, LB_SETCURSEL, 0, 0);
        send(dialog, WM_COMMAND, usize::from(TOGGLE_INLINE_FOLDER), toggle.0 as isize);
        expect(send(folders, LB_GETCOUNT, 0, 0) == 24, "collapse retained a child")?;
        send(folders, LB_SETCURSEL, 1, 0);
        send(dialog, WM_COMMAND, usize::from(TOGGLE_INLINE_FOLDER), toggle.0 as isize);
        send(folders, LB_SETCURSEL, 2, 0);
        check_list(dialog, INLINE_FOLDERS, 2, 25, "    하위 01")?;
        Ok(())
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn moved_folder_detach_retries_after_busy_settings() {
        run_workspace_desktop_probe("moved_folder_detach_retries_after_busy_settings", verify_detach_retry);
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn verify_detach_retry() {
        use std::fs;
        const PROFILE: &str = "JUEONY_G008_PROFILE";
        if let Some(profile) = std::env::var_os(PROFILE) {
            let store = WorkspaceStore::open(Path::new(&profile)).unwrap();
            let [neighbor, active] = store.state().workspaces() else { panic!("expected two workspaces") };
            assert_eq!(neighbor.linked_folders().len(), 1);
            assert!(active.linked_folders().is_empty());
            return;
        }

        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let original = scratch.path().join("original");
        let moved = scratch.path().join("moved");
        let neighbor_source = scratch.path().join("neighbor");
        for directory in [&profile, &original, &neighbor_source] {
            fs::create_dir(directory).unwrap();
        }
        fs::write(original.join("source.txt"), b"original").unwrap();
        fs::write(neighbor_source.join("source.txt"), b"neighbor").unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let neighbor = add_workspace(&mut store, "이웃 업무");
        let neighbor_id = store.attach_folder(neighbor, &neighbor_source).unwrap();
        let active = add_workspace(&mut store, "현재 업무");
        let root = store.attach_folder(active, &original).unwrap();
        fs::rename(&original, &moved).unwrap();
        let snapshot = profile.join("workspaces.json");
        let before = fs::read(&snapshot).unwrap();
        let lock = fs::OpenOptions::new().read(true).write(true).open(profile.join("workspaces.lock")).unwrap();
        lock.try_lock().unwrap();
        let lock = RefCell::new(Some(lock));
        let attempts = Cell::new(0);
        let preserved = Cell::new(false);
        let confirm = |_, _: &Path| {
            let attempt = attempts.get();
            attempts.set(attempt + 1);
            if attempt == 1 {
                preserved.set(fs::read(&snapshot).is_ok_and(|bytes| bytes == before));
                lock.borrow_mut().take();
            }
            Ok(true)
        };
        let driver = Driver { exercise: drive_detach_retry, attempts: Cell::new(0), result: RefCell::new(None) };
        let owner = Owner::new(&driver).unwrap();
        assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
        show_folder_dialog(owner.0, &mut store, active, FolderPrompts { pick: &|_| Ok(None), confirm: &confirm }).unwrap();
        driver.result.borrow_mut().take().unwrap().unwrap();
        assert_eq!(attempts.get(), 2);
        assert!(preserved.get());
        assert!(store.state().linked_folder(active, root).is_none());
        assert!(store.state().linked_folder(neighbor, neighbor_id).is_some());
        assert_eq!(fs::read(moved.join("source.txt")).unwrap(), b"original");
        assert_eq!(fs::read(neighbor_source.join("source.txt")).unwrap(), b"neighbor");
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "workspace_dialog::tests::moved_folder_detach_retries_after_busy_settings"])
            .env(PROFILE, &profile).output().unwrap();
        assert!(child.status.success(), "{}", String::from_utf8_lossy(&child.stdout));
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_detach_retry(dialog: HWND) -> Result<(), String> {
        let roots = control(dialog, ROOTS).map_err(|error| error.to_string())?;
        let entries = control(dialog, FOLDER_ENTRIES).map_err(|error| error.to_string())?;
        let count = |list| unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0;
        let detach = || unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(DETACH_ROOT.into())), None) };
        if count(roots) != 1 || count(entries) != 0 {
            return Err("moved root should remain linked with no entries".to_owned());
        }
        detach();
        if count(roots) != 1 {
            return Err("a failed save removed the visible root".to_owned());
        }
        detach();
        (count(roots) == 0).then_some(()).ok_or_else(|| "retry did not remove the root".to_owned())
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn work_root_modal_selects_displays_and_detaches_real_folder() {
        run_workspace_desktop_probe("work_root_modal_selects_displays_and_detaches_real_folder", verify_work_root_modal);
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn verify_work_root_modal() {
        let scratch = tempfile::tempdir().unwrap();
        let current = scratch.path().join("작업 원본 📝");
        let other = scratch.path().join("이웃 원본");
        std::fs::create_dir(&current).unwrap();
        std::fs::create_dir(&other).unwrap();
        std::fs::write(current.join("source.hwpx"), b"source").unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let neighbor = add_workspace(&mut store, "이웃");
        store.set_work_root(neighbor, Some(&other)).unwrap();
        let active = add_workspace(&mut store, "현재");
        let linked = store.attach_folder(active, &other).unwrap();
        let pick_count = Cell::new(0);
        let pick = |window| {
            let n = pick_count.get();
            pick_count.set(n + 1);
            let path = if n == 2 { &other } else { &current };
            crate::folder_picker::tests::drive_owned_picker(window, path, n == 0)
        };
        let confirm_count = Cell::new(0);
        let confirm = |_window, _path: &Path| {
            let prior = confirm_count.get();
            confirm_count.set(prior + 1);
            Ok(prior > 0)
        };
        let driver = Driver { exercise: drive_work_root, attempts: Cell::new(0), result: RefCell::new(None) };
        let owner = Owner::new(&driver).unwrap();
        assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
        work_root_dialog::show_with_prompts(owner.0, &mut store, active, &pick, &confirm).unwrap();
        driver.result.borrow_mut().take().unwrap().unwrap();
        assert_eq!((pick_count.get(), confirm_count.get()), (3, 2));

        let reopened = WorkspaceStore::open(scratch.path()).unwrap();
        assert!(reopened.state().workspace(active).unwrap().work_root().is_none());
        assert!(reopened.state().linked_folder(active, linked).is_some());
        let saved = reopened.state().workspace(neighbor).unwrap().work_root().unwrap();
        assert_eq!(saved.directory(), std::fs::canonicalize(other).unwrap());
        assert_eq!(std::fs::read(current.join("source.hwpx")).unwrap(), b"source");
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_work_root(dialog: HWND) -> Result<(), String> {
        use work_root_dialog::{CLEAR_ROOT, CURRENT_ROOT, ROOT_STATUS, SELECT_ROOT};
        let command = |id| unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(id))), None) };
        let text = |id| {
            let mut utf16 = [0u16; 1024];
            let count = unsafe { GetDlgItemTextW(dialog, i32::from(id), &mut utf16) } as usize;
            String::from_utf16_lossy(&utf16[..count])
        };
        if text(CURRENT_ROOT) != "연결되지 않음" { return Err("expected empty root before picking".into()); }
        command(SELECT_ROOT);
        if text(CURRENT_ROOT) != "연결되지 않음" { return Err("picker cancel changed the root".into()); }
        command(SELECT_ROOT);
        let selected = text(CURRENT_ROOT);
        if !selected.ends_with("작업 원본 📝") { return Err(format!("unexpected selected root {selected}")); }
        command(SELECT_ROOT);
        if text(CURRENT_ROOT) != selected || !text(ROOT_STATUS).contains("겹칩니다") {
            return Err("foreign root must not replace the active root".into());
        }
        command(CLEAR_ROOT);
        if text(CURRENT_ROOT) != selected { return Err("cancelled removal changed the root".into()); }
        command(CLEAR_ROOT);
        if text(CURRENT_ROOT) != "연결되지 않음" { return Err("confirmed removal did not clear the root".into()); }
        Ok(())
    }

    fn add_workspace(store: &mut WorkspaceStore, name: &str) -> WorkspaceId {
        match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(id) => id,
            unexpected => panic!("unexpected result: {unexpected:?}"),
        }
    }

    struct Driver {
        exercise: fn(HWND) -> Result<(), String>,
        attempts: Cell<u32>,
        result: RefCell<Option<Result<(), String>>>,
    }

    struct Owner(HWND);

    impl Owner {
        fn new(driver: &Driver) -> windows::core::Result<Self> {
            let instance = unsafe { GetModuleHandleW(None)? };
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Workspace dialog probe"),
                    WS_OVERLAPPEDWINDOW, 20, 20, 500, 340, None, None, Some(HINSTANCE(instance.0)), None,
                )?
            };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, driver as *const Driver as isize) };
            Ok(Self(hwnd))
        }
    }

    impl Drop for Owner {
        fn drop(&mut self) {
            unsafe {
                let _ = KillTimer(Some(self.0), 1);
                let _ = DestroyWindow(self.0);
            }
        }
    }

    unsafe extern "system" fn drive(owner: HWND, _message: u32, timer: usize, _tick: u32) {
        let driver = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const Driver).as_ref() };
        let Some(driver) = driver else { return };
        let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| popup != owner);
        if let Some(popup) = popup {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            let result = if unsafe { IsWindowEnabled(owner) }.as_bool() {
                Err("The modal dialog did not disable its owner.".to_owned())
            } else {
                (driver.exercise)(popup)
            };
            *driver.result.borrow_mut() = Some(result);
            unsafe { SendMessageW(popup, WM_COMMAND, Some(WPARAM(usize::from(CLOSE))), None) };
        } else if driver.attempts.get() >= 40 {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            *driver.result.borrow_mut() = Some(Err("The native workspace dialog was not visible.".to_owned()));
            unsafe { PostQuitMessage(1) };
        } else {
            driver.attempts.set(driver.attempts.get() + 1);
        }
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_dialog(dialog: HWND) -> Result<(), String> {
        let send = |id| {
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(id))), None) };
        };
        let choose = |list, row| -> Result<(), String> {
            let control = control(dialog, list).map_err(|error| error.to_string())?;
            let result = unsafe { SendMessageW(control, LB_SETCURSEL, Some(WPARAM(row)), None) };
            (result.0 == row as isize).then_some(()).ok_or_else(|| format!("Failed to select row {row}."))
        };
        let name = |field, text| set_text(dialog, field, text).map_err(|error| error.to_string());
        let expect = |list, selected, count, text| check_list(dialog, list, selected, count, text);

        expect(WORKSPACES, 1, 2, "같은 업무 · 현재")?;
        expect(THREADS, 1, 2, "같은 채팅 · 현재")?;
        choose(WORKSPACES, 0)?;
        send(SWITCH_WORKSPACE);
        expect(THREADS, 1, 2, "같은 채팅 · 현재")?;
        name(THREAD_NAME, "새 대화")?;
        send(ADD_THREAD);
        expect(THREADS, 2, 3, "새 대화 · 현재")?;
        choose(THREADS, 0)?;
        send(SWITCH_THREAD);
        choose(THREADS, 1)?;
        name(THREAD_NAME, "검토 📝")?;
        send(RENAME_THREAD);
        expect(THREADS, 1, 3, "검토 📝")?;
        choose(WORKSPACES, 1)?;
        send(SWITCH_WORKSPACE);
        expect(THREADS, 1, 2, "같은 채팅 · 현재")?;
        choose(WORKSPACES, 0)?;
        send(SWITCH_WORKSPACE);
        expect(THREADS, 0, 3, "첫 채팅 · 현재")
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    thread_local! {
        static STALE_CHAT_PROFILE: Cell<PathBuf> = const { Cell::new(PathBuf::new()) };
        static STALE_CHAT_BYTES: Cell<Vec<u8>> = const { Cell::new(Vec::new()) };
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_stale_chat_rename(dialog: HWND) -> Result<(), String> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
        check_list(dialog, THREADS, 0, 3, "첫 채팅 · 현재")?;
        let list = control(dialog, THREADS).map_err(|error| error.to_string())?;
        let rename = control(dialog, RENAME_THREAD).map_err(|error| error.to_string())?;
        unsafe {
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(1)), None);
            let _ = SetFocus(Some(rename));
        }
        let profile = STALE_CHAT_PROFILE.take();
        let mut writer = WorkspaceStore::open(&profile).map_err(|error| error.to_string())?;
        let workspace = writer.state().active_workspace().ok_or("missing test workspace")?;
        let thread = writer.state().workspace(workspace).ok_or("missing active workspace")?.active_thread();
        writer.append_exchange(workspace, thread, writer.state().revision(), "new question", "new answer")
            .map_err(|error| error.to_string())?;
        STALE_CHAT_BYTES.set(std::fs::read(profile.join("workspaces.json")).map_err(|error| error.to_string())?);
        set_text(dialog, THREAD_NAME, "오래된 요청").map_err(|error| error.to_string())?;
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(RENAME_THREAD.into())), None); }
        check_list(dialog, THREADS, 1, 3, "검토 📝")?;
        let mut buffer = [0; 128];
        let units = unsafe { GetDlgItemTextW(dialog, i32::from(STATUS), &mut buffer) } as usize;
        if String::from_utf16_lossy(&buffer[..units]) != WorkspaceStoreError::StaleState.to_string() {
            return Err("rename did not report stale workspace state".to_owned());
        }
        if unsafe { GetFocus() } != rename {
            return Err("rejected rename moved focus".to_owned());
        }
        Ok(())
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_cancel_chat_rename(dialog: HWND) -> Result<(), String> {
        check_list(dialog, THREADS, 0, 3, "첫 채팅 · 현재")?;
        let send = |id| unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(id))), None) };
        set_text(dialog, THREAD_NAME, "   ").map_err(|error| error.to_string())?;
        send(RENAME_THREAD);
        check_list(dialog, THREADS, 0, 3, "첫 채팅 · 현재")?;
        set_text(dialog, THREAD_NAME, "저장하지 않은 이름").map_err(|error| error.to_string())?;
        // Driver closes the modal without submitting the edited field.
        Ok(())
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_two_inline_roots(dialog: HWND) -> Result<(), String> {
        expect_inline_roots(dialog, 2)
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_one_inline_root(dialog: HWND) -> Result<(), String> {
        expect_inline_roots(dialog, 1)
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn expect_inline_roots(dialog: HWND, expected: isize) -> Result<(), String> {
        let folders = control(dialog, INLINE_FOLDERS).map_err(|error| error.to_string())?;
        let count = unsafe { SendMessageW(folders, LB_GETCOUNT, None, None) }.0;
        (count == expected).then_some(()).ok_or_else(|| format!("Expected {expected} linked roots, found {count}."))
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn drive_folders(dialog: HWND) -> Result<(), String> {
        let command = |id, code: u32| {
            let word = usize::from(id) | ((code as usize) << 16);
            unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(word)), None) };
        };
        let root_select = |row| -> Result<(), String> {
            let roots = control(dialog, ROOTS).map_err(|error| error.to_string())?;
            let actual = unsafe { SendMessageW(roots, LB_SETCURSEL, Some(WPARAM(row)), None) };
            if actual.0 != row as isize {
                return Err(format!("Failed to select root row {row}."));
            }
            command(ROOTS, LBN_SELCHANGE);
            Ok(())
        };
        let expect_count = |id, total| -> Result<(), String> {
            let list = control(dialog, id).map_err(|error| error.to_string())?;
            let size = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0;
            (size == total).then_some(()).ok_or_else(|| format!("Control {id} has {size} items, expected {total}."))
        };
        let expect_status = |expected: &str| -> Result<(), String> {
            let mut text = [0; 512];
            let read = unsafe { GetDlgItemTextW(dialog, i32::from(FOLDER_STATUS), &mut text) } as usize;
            let status = String::from_utf16_lossy(&text[..read]);
            status.contains(expected).then_some(()).ok_or_else(|| format!("Status was {status:?}, expected {expected:?}."))
        };

        expect_count(ROOTS, 2)?;
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "폴더 · 하위")?;
        command(OPEN_CHILD, 0);
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "한글.txt")?;
        command(PARENT_FOLDER, 0);
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "폴더 · 하위")?;
        command(OPEN_CHILD, 0);
        command(ROOT_FOLDER, 0);
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "폴더 · 하위")?;
        root_select(1)?;
        expect_count(FOLDER_ENTRIES, 0)?;
        expect_status("이동되었거나 없어졌습니다.")?;
        root_select(0)?;
        command(ATTACH_ROOT, 0);
        expect_status("취소했습니다.")?;
        expect_count(ROOTS, 2)?;
        command(ATTACH_ROOT, 0);
        expect_status("이미 연결된 폴더")?;
        expect_count(ROOTS, 2)?;
        command(ATTACH_ROOT, 0);
        expect_status("폴더를 연결했습니다.")?;
        expect_count(ROOTS, 3)?;
        check_list(dialog, FOLDER_ENTRIES, 0, 2, "폴더 · 하위")?;
        command(OPEN_CHILD, 0);
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "폴더 · 깊이")?;
        command(OPEN_CHILD, 0);
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "한글.txt")?;
        command(ROOT_FOLDER, 0);
        let entries = control(dialog, FOLDER_ENTRIES).map_err(|error| error.to_string())?;
        unsafe { SendMessageW(entries, LB_SETCURSEL, Some(WPARAM(1)), None) };
        check_list(dialog, FOLDER_ENTRIES, 1, 2, "폴더 · 형제")?;
        command(OPEN_CHILD, 0);
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "한글.txt")?;
        root_select(0)?;
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "폴더 · 하위")?;
        root_select(2)?;
        command(DETACH_ROOT, 0);
        expect_status("유지했습니다.")?;
        expect_count(ROOTS, 3)?;
        command(DETACH_ROOT, 0);
        expect_status("해제했습니다.")?;
        expect_count(ROOTS, 2)?;
        check_list(dialog, FOLDER_ENTRIES, 0, 1, "폴더 · 하위")
    }

    fn check_list(dialog: HWND, id: u16, row: usize, count: usize, expected: &str) -> Result<(), String> {
        let list = control(dialog, id).map_err(|error| error.to_string())?;
        let size = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) };
        let selected = selected_row(dialog, id).map_err(|error| error.to_string())?;
        if selected != Some(row) || size.0 != count as isize {
            return Err(format!("Unexpected row selector for control {id}, row {selected:?}, count {size:?}."));
        }
        let length = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(row)), None) };
        let length = usize::try_from(length.0).map_err(|_| format!("No text for row {row}."))?;
        let mut buffer = vec![0_u16; length + 1];
        let native = unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(row)), Some(LPARAM(buffer.as_mut_ptr() as isize))) };
        if native.0 != length as isize {
            return Err(format!("Unexpected text length for row {row}."));
        }
        let actual = String::from_utf16(&buffer[..length]).map_err(|error| error.to_string())?;
        (actual == expected).then_some(()).ok_or_else(|| format!("Row {row} had label {actual:?}, expected {expected:?}."))
    }
}
