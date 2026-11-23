use std::cell::{Cell, RefCell};
use std::fmt;

use jueony_editor_native::workspaces::{
    ThreadId, WorkspaceCommand, WorkspaceError, WorkspaceId, WorkspaceStore, WorkspaceStoreError,
};
use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    ES_AUTOHSCROLL, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IDCANCEL, LBS_NOINTEGRALHEIGHT, LB_ADDSTRING, LB_GETCURSEL,
    LB_RESETCONTENT, LB_SETCURSEL, SendMessageW, SetDlgItemTextW, SetWindowLongPtrW,
    WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{Error, PCWSTR};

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
    let state = DialogState {
        store: RefCell::new(store),
        rows: RefCell::new(Rows::default()),
        busy: Cell::new(false),
        failure: RefCell::new(None),
    };
    let instance = unsafe { GetModuleHandleW(None) }.map_err(WorkspaceDialogError::Windows)?;
    let template = native_template();
    // The template and state outlive the synchronous dialog, including its nested message loop.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)),
            template.as_ptr().cast::<DLGTEMPLATE>(),
            Some(owner),
            Some(dialog_proc),
            LPARAM((&state as *const DialogState<'_>) as isize),
        )
    };
    if let Some(error) = state.failure.into_inner() {
        return Err(WorkspaceDialogError::Windows(error));
    }
    if result != CLOSE as isize {
        return Err(WorkspaceDialogError::Windows(Error::from_thread()));
    }
    Ok(())
}

struct DialogState<'a> {
    store: RefCell<&'a mut WorkspaceStore>,
    rows: RefCell<Rows>,
    busy: Cell<bool>,
    failure: RefCell<Option<Error>>,
}

#[derive(Default)]
struct Rows {
    workspaces: Vec<WorkspaceId>,
    threads: Vec<ThreadId>,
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
    let command = word.0 as u16;
    if message == WM_CLOSE || message == WM_COMMAND && command == CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND || word.0 >> 16 != 0
        || !matches!(command, ADD_WORKSPACE | RENAME_WORKSPACE | SWITCH_WORKSPACE
            | ADD_THREAD | RENAME_THREAD | SWITCH_THREAD | REFRESH)
    {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const DialogState<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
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
    let selected_workspace = selection.workspace.or(state.active_workspace());
    let selected_thread = selection.thread.or_else(|| active.map(|workspace| workspace.active_thread()));
    let heading = active.map_or_else(|| "채팅".to_owned(), |workspace| format!("{}의 채팅", workspace.name()));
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
    *dialog.rows.borrow_mut() = Rows {
        workspaces: workspaces.into_iter().map(|(id, _)| id).collect(),
        threads: threads.into_iter().map(|(id, _)| id).collect(),
    };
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

const LABEL: u16 = u16::MAX;
const STATIC: u16 = 0x0082;
const LIST: u16 = 0x0083;
const EDIT: u16 = 0x0081;
const BUTTON: u16 = 0x0080;
const LIST_STYLE: u32 = WS_TABSTOP.0 | WS_BORDER.0 | WS_VSCROLL.0 | LBS_NOINTEGRALHEIGHT as u32;
const EDIT_STYLE: u32 = WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
const BUTTON_STYLE: u32 = WS_TABSTOP.0;

const CONTROLS: [(u16, u16, [u16; 4], u32, &str); 17] = [
    (LABEL, STATIC, [12, 14, 178, 11], 0, "업무"),
    (WORKSPACES, LIST, [12, 28, 178, 104], LIST_STYLE, ""),
    (THREAD_HEADING, STATIC, [202, 14, 178, 11], 0, "채팅"),
    (THREADS, LIST, [202, 28, 178, 104], LIST_STYLE, ""),
    (LABEL, STATIC, [12, 142, 178, 10], 0, "업무 이름"),
    (WORKSPACE_NAME, EDIT, [12, 154, 178, 14], EDIT_STYLE, ""),
    (LABEL, STATIC, [202, 142, 178, 10], 0, "채팅 이름"),
    (THREAD_NAME, EDIT, [202, 154, 178, 14], EDIT_STYLE, ""),
    (ADD_WORKSPACE, BUTTON, [12, 176, 52, 15], BUTTON_STYLE, "새 업무"),
    (RENAME_WORKSPACE, BUTTON, [69, 176, 56, 15], BUTTON_STYLE, "이름 변경"),
    (SWITCH_WORKSPACE, BUTTON, [130, 176, 60, 15], BUTTON_STYLE, "업무 전환"),
    (ADD_THREAD, BUTTON, [202, 176, 52, 15], BUTTON_STYLE, "새 채팅"),
    (RENAME_THREAD, BUTTON, [259, 176, 56, 15], BUTTON_STYLE, "이름 변경"),
    (SWITCH_THREAD, BUTTON, [320, 176, 60, 15], BUTTON_STYLE, "채팅 전환"),
    (STATUS, STATIC, [12, 199, 368, 18], 0, ""),
    (REFRESH, BUTTON, [12, 224, 74, 16], BUTTON_STYLE, "새로 고침"),
    (CLOSE, BUTTON, [306, 224, 74, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "닫기"),
];

fn native_template() -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, CONTROLS.len() as u16, 0, 0, 392, 251, 0, 0];
    units.extend("업무 및 채팅".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for &(id, class, geometry, style, text) in &CONTROLS {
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
    use jueony_editor_native::workspaces::WorkspaceChange;
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GWLP_USERDATA, GetWindow, KillTimer,
        LB_GETCOUNT, LB_GETTEXT, LB_GETTEXTLEN, PostQuitMessage, SetTimer, WINDOW_EX_STYLE,
        WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    #[test]
    fn rejects_a_missing_owner() {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        assert!(matches!(show_workspace_dialog(HWND::default(), &mut store), Err(WorkspaceDialogError::InvalidOwner)));
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn modal_commands_restore_and_edit_exact_workspace_and_thread_ids() {
        let scratch = tempfile::tempdir().unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let first = add_workspace(&mut store, "같은 업무");
        let second = add_workspace(&mut store, "같은 업무");
        let original_thread = store.state().workspace(first).unwrap().active_thread();
        let driver = Driver { attempts: Cell::new(0), result: RefCell::new(None) };
        let owner = Owner::new(&driver).unwrap();
        assert_ne!(unsafe { SetTimer(Some(owner.0), 1, 30, Some(drive)) }, 0);
        show_workspace_dialog(owner.0, &mut store).unwrap();
        driver.result.borrow_mut().take().expect("received native commands").unwrap();
        assert!(unsafe { IsWindowEnabled(owner.0) }.as_bool());

        let reopened = WorkspaceStore::open(scratch.path()).unwrap();
        assert_eq!(reopened.state(), store.state());
        assert_eq!(reopened.state().active_workspace(), Some(first));
        let renamed = reopened.state().workspace(first).unwrap();
        assert_eq!(renamed.name(), "회의 📝");
        assert_eq!(renamed.active_thread(), original_thread);
        assert_eq!(renamed.threads()[1].title(), "검토 📝");
        assert_eq!(reopened.state().workspace(second).unwrap().name(), "같은 업무");
        assert_eq!(reopened.state().workspace(second).unwrap().threads().len(), 1);
        assert_eq!(reopened.state().workspaces()[2].name(), "새 업무");
    }

    fn add_workspace(store: &mut WorkspaceStore, name: &str) -> WorkspaceId {
        match store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap() {
            WorkspaceChange::WorkspaceCreated(id) => id,
            unexpected => panic!("unexpected result: {unexpected:?}"),
        }
    }

    struct Driver {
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
                drive_dialog(popup)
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
        choose(WORKSPACES, 0)?;
        name(WORKSPACE_NAME, "회의 📝")?;
        send(RENAME_WORKSPACE);
        expect(WORKSPACES, 0, 2, "회의 📝")?;
        send(SWITCH_WORKSPACE);
        expect(WORKSPACES, 0, 2, "회의 📝 · 현재")?;
        expect(THREADS, 0, 1, "첫 채팅 · 현재")?;
        name(THREAD_NAME, "작업")?;
        send(ADD_THREAD);
        expect(THREADS, 1, 2, "작업 · 현재")?;
        name(THREAD_NAME, "검토 📝")?;
        send(RENAME_THREAD);
        expect(THREADS, 1, 2, "검토 📝 · 현재")?;
        choose(THREADS, 0)?;
        send(SWITCH_THREAD);
        expect(THREADS, 0, 2, "첫 채팅 · 현재")?;
        send(ADD_WORKSPACE);
        expect(WORKSPACES, 2, 3, "새 업무 · 현재")?;
        choose(WORKSPACES, 0)?;
        send(SWITCH_WORKSPACE);
        send(RENAME_WORKSPACE);
        send(REFRESH);
        expect(WORKSPACES, 0, 3, "회의 📝 · 현재")?;
        expect(THREADS, 0, 2, "첫 채팅 · 현재")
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
