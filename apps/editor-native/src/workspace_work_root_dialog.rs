use super::*;
use crate::folder_picker::pick_work_root;
use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceMutations, WorkspaceRoot};
use windows::Win32::UI::WindowsAndMessaging::ES_READONLY;

pub(super) const CURRENT_ROOT: u16 = 342;
pub(super) const SELECT_ROOT: u16 = 343;
pub(super) const CLEAR_ROOT: u16 = 344;
pub(super) const ROOT_STATUS: u16 = 345;
const ROOT_PROTECTION: u16 = 346;
const PROTECT_ROOT: u16 = 347;
const UNPROTECT_ROOT: u16 = 348;

const ROOT_CONTROLS: [ControlSpec; 9] = [
    (LABEL, STATIC, [12, 12, 368, 11], 0, "현재 작업 폴더"),
    (CURRENT_ROOT, EDIT, [12, 26, 368, 15], EDIT_STYLE | ES_READONLY as u32, ""),
    (ROOT_STATUS, STATIC, [12, 48, 368, 22], 0, ""),
    (SELECT_ROOT, BUTTON, [12, 76, 82, 16], BUTTON_STYLE, "폴더 선택..."),
    (CLEAR_ROOT, BUTTON, [100, 76, 82, 16], BUTTON_STYLE, "연결 해제"),
    (ROOT_PROTECTION, STATIC, [12, 102, 368, 18], 0, ""),
    (PROTECT_ROOT, BUTTON, [12, 124, 82, 16], BUTTON_STYLE, "수정 금지"),
    (UNPROTECT_ROOT, BUTTON, [100, 124, 82, 16], BUTTON_STYLE, "수정 금지 해제"),
    (CLOSE, BUTTON, [306, 124, 74, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "닫기"),
];

struct RootDialog<'a> {
    store: RefCell<&'a mut WorkspaceStore>,
    workspace: WorkspaceId,
    pick: PickRoot<'a>,
    confirm: ConfirmDetach<'a>,
    busy: Cell<bool>,
    failure: RefCell<Option<Error>>,
    displayed_root: RefCell<Option<WorkspaceRoot>>,
}

pub(super) fn show(owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId) -> windows::core::Result<()> {
    show_with_prompts(owner, store, workspace, &pick_work_root, &confirm_detach)
}

pub(super) fn show_with_prompts(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, pick: PickRoot<'_>, confirm: ConfirmDetach<'_>,
) -> windows::core::Result<()> {
    let name = store.state().workspace(workspace)
        .ok_or_else(|| Error::new(E_FAIL, "작업 폴더를 표시할 업무를 찾을 수 없습니다."))?.name();
    let template = native_template(&format!("{name}의 작업 폴더"), 150, &ROOT_CONTROLS);
    let state = RootDialog {
        store: RefCell::new(store), workspace, pick, confirm,
        busy: Cell::new(false), failure: RefCell::new(None),
        displayed_root: RefCell::new(None),
    };
    let result = unsafe { run_native_dialog(owner, &template, Some(dialog_proc), &state)? };
    finish_result(result, state.failure.into_inner())
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    let state = if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0); }
        parameter.0
    } else {
        unsafe { GetWindowLongPtrW(window, DIALOG_STATE) }
    };
    let Some(state) = (unsafe { (state as *const RootDialog<'_>).as_ref() }) else { return 0 };
    if message == WM_INITDIALOG {
        return finish_message(window, state, display(window, state));
    }
    let command = word.0 as u16;
    if message == WM_CLOSE || message == WM_COMMAND && command == CLOSE {
        if !state.busy.get() {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
        }
        return 1;
    }
    if message != WM_COMMAND || word.0 >> 16 != 0
        || !matches!(command, SELECT_ROOT | CLEAR_ROOT | PROTECT_ROOT | UNPROTECT_ROOT) {
        return 0;
    }
    if state.busy.replace(true) {
        return 1;
    }
    let result = match command {
        PROTECT_ROOT | UNPROTECT_ROOT => change_protection(window, state, command == PROTECT_ROOT),
        _ => change_root(window, state, command),
    };
    state.busy.set(false);
    finish_message(window, state, result)
}

fn finish_message(window: HWND, state: &RootDialog<'_>, result: windows::core::Result<()>) -> isize {
    if let Err(error) = result {
        state.failure.replace(Some(error));
        let _ = unsafe { EndDialog(window, FAILED) };
    }
    1
}

fn display(window: HWND, state: &RootDialog<'_>) -> windows::core::Result<()> {
    let store = state.store.borrow();
    let root = store.state().workspace(state.workspace).and_then(|workspace| workspace.work_root());
    let path = root.map_or_else(|| "연결되지 않음".to_owned(), |root| display_path(root.directory()));
    set_text(window, CURRENT_ROOT, &path)?;
    let _ = unsafe { EnableWindow(control(window, CLEAR_ROOT)?, root.is_some()) };
    state.displayed_root.replace(root.cloned());
    let status = root.map(|root| {
        WorkspaceMutations::for_workspace(root, store.directory(), state.workspace)?
            .directory_is_protected(&FolderRelativePath::root())
    }).transpose();
    let label = match status {
        Ok(Some(true)) => "작업 폴더와 모든 하위 항목: 수정 금지",
        Ok(Some(false)) => "작업 폴더: 수정 금지 해제됨",
        Ok(None) => "연결된 작업 폴더가 없습니다.",
        Err(_) => "작업 폴더의 수정 금지 상태를 확인할 수 없습니다.",
    };
    let _ = unsafe { EnableWindow(control(window, PROTECT_ROOT)?, matches!(status, Ok(Some(false)))) };
    let _ = unsafe { EnableWindow(control(window, UNPROTECT_ROOT)?, matches!(status, Ok(Some(true)))) };
    set_text(window, ROOT_PROTECTION, label)
}

fn change_protection(window: HWND, state: &RootDialog<'_>, protect: bool) -> windows::core::Result<()> {
    let change = || -> Result<(), Box<dyn std::error::Error>> {
        let mut store = state.store.borrow_mut();
        store.refresh()?;
        let root = store.state().workspace(state.workspace).and_then(|workspace| workspace.work_root())
            .filter(|root| Some(*root) == state.displayed_root.borrow().as_ref())
            .ok_or("표시된 작업 폴더가 변경됐습니다.")?;
        WorkspaceMutations::for_workspace(root, store.directory(), state.workspace)?
            .protect_directory(&FolderRelativePath::root(), protect)?;
        Ok(())
    };
    let result = change();
    display(window, state)?;
    match result {
        Ok(()) => set_text(window, ROOT_STATUS, ""),
        Err(error) => set_text(window, ROOT_STATUS, &format!("수정 금지를 변경하지 못했습니다. {error}")),
    }
}

fn change_root(window: HWND, state: &RootDialog<'_>, command: u16) -> windows::core::Result<()> {
    let (directory, notice) = if command == SELECT_ROOT {
        match (state.pick)(window) {
            Ok(Some(path)) => (Some(path), "업무 작업 폴더를 저장했습니다."),
            Ok(None) => return Ok(()),
            Err(error) => return set_text(window, ROOT_STATUS, &error.to_string()),
        }
    } else {
        let root = state.store.borrow().state().workspace(state.workspace)
            .and_then(|workspace| workspace.work_root()).map(|root| root.directory().to_owned());
        let Some(path) = root else { return Ok(()) };
        if !(state.confirm)(window, &path)? {
            return Ok(());
        }
        (None, "업무 작업 폴더 연결을 해제했습니다.")
    };
    let result = state.store.borrow_mut().set_work_root(state.workspace, directory.as_deref());
    match result {
        Ok(_) => {
            display(window, state)?;
            set_text(window, ROOT_STATUS, notice)
        }
        Err(WorkspaceStoreError::Command(WorkspaceError::OverlappingWorkRoot)) => {
            set_text(window, ROOT_STATUS, "다른 업무의 작업 폴더와 겹칩니다.")
        }
        Err(error) => set_text(window, ROOT_STATUS, &error.to_string()),
    }
}
