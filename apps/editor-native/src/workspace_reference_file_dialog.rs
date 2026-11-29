use super::*;
use jueony_editor_native::workspaces::LinkedFileId;

const FILES: u16 = 350;
const DISPLAY_NAME: u16 = 351;
const NAME_LABEL: u16 = 352;
const ORIGINAL: u16 = 353;
const ATTACH: u16 = 354;
const DETACH: u16 = 355;
const CHECK: u16 = 356;
const NOTICE: u16 = 357;
const RELINK: u16 = 358;
const RENAME_DISPLAY: u16 = 360;

type PickFile<'a> = dyn Fn(HWND) -> Result<Option<PathBuf>, crate::file_dialog::FileDialogError> + 'a;

struct State<'a> {
    store: RefCell<&'a mut WorkspaceStore>,
    workspace: WorkspaceId,
    pick: &'a PickFile<'a>,
    ids: RefCell<Vec<LinkedFileId>>,
    initial: Cell<Option<LinkedFileId>>,
    busy: Cell<bool>,
    failure: RefCell<Option<Error>>,
}

pub(super) fn show(owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId) -> windows::core::Result<()> {
    show_selected_file(owner, store, workspace, None)
}

pub(super) fn show_selected_file(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, initial: Option<LinkedFileId>,
) -> windows::core::Result<()> {
    let title = store.state().workspace(workspace).ok_or_else(|| Error::from(E_FAIL))?.name();
    let template = native_template(&format!("{title}의 연결 참고 파일"), 194, &CONTROLS);
    let state = State {
        store: RefCell::new(store), workspace, pick: &crate::file_dialog::open_linked_reference,
        ids: RefCell::new(Vec::new()), busy: Cell::new(false), failure: RefCell::new(None),
        initial: Cell::new(initial),
    };
    let result = unsafe { run_native_dialog(owner, &template, Some(dialog_proc), &state)? };
    finish_result(result, state.failure.into_inner())
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, param: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(param.0 as *const State<'_>) };
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, param.0) };
        if let Err(error) = control(window, DISPLAY_NAME).and_then(|edit| {
            unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_NAME_UNITS)), None) };
            refresh(window, state, "원래 위치의 파일을 읽기 전용으로 연결합니다.")
        }) {
            fail(window, state, error);
        }
        return 1;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) } as *const State<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    let id = word.0 as u16;
    if message == WM_CLOSE || (message == WM_COMMAND && id == CLOSE) {
        if !state.busy.get() { let _ = unsafe { EndDialog(window, CLOSE as isize) }; }
        return 1;
    }
    let notification = ((word.0 >> 16) & 0xffff) as u32;
    if message != WM_COMMAND || !((id == FILES && notification == LBN_SELCHANGE)
        || (notification == 0 && matches!(id, ATTACH | DETACH | CHECK | RELINK | RENAME_DISPLAY)))
        || !control(window, id).is_ok_and(|item| item.0 as isize == param.0)
    {
        return 0;
    }
    if state.busy.replace(true) { return 1; }
    let result = command(window, state, id);
    state.busy.set(false);
    if let Err(error) = result { fail(window, state, error); }
    1
}

fn fail(window: HWND, state: &State<'_>, error: Error) {
    state.failure.replace(Some(error));
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn refresh(window: HWND, state: &State<'_>, notice: &str) -> windows::core::Result<()> {
    let mut store = state.store.borrow_mut();
    if let Err(error) = store.refresh() {
        state.ids.borrow_mut().clear();
        replace_rows::<LinkedFileId>(window, FILES, &[], None)?;
        set_text(window, ORIGINAL, "")?;
        for button in [DETACH, CHECK, RELINK, RENAME_DISPLAY] {
            let _ = unsafe { EnableWindow(control(window, button)?, false) };
        }
        return set_text(window, NOTICE, &error.to_string());
    }
    let files = store.state().active_workspace().filter(|id| *id == state.workspace)
        .and_then(|id| store.state().workspace(id)).map_or(&[][..], |workspace| workspace.linked_reference_files());
    let rows: Vec<_> = files.iter().map(|file| (file.id(), file.display_name().to_owned())).collect();
    let initial = state.initial.take();
    if initial.is_some_and(|id| !rows.iter().any(|row| row.0 == id)) {
        return Err(Error::new(E_FAIL, "선택한 참고 파일 연결이 변경됐습니다."));
    }
    let selected = initial.or(selected(window, state)?).filter(|id| rows.iter().any(|row| row.0 == *id))
        .or_else(|| rows.first().map(|row| row.0));
    state.ids.replace(rows.iter().map(|row| row.0).collect());
    replace_rows(window, FILES, &rows, selected)?;
    drop(store);
    show_selected(window, state, notice)
}

fn selected(window: HWND, state: &State<'_>) -> windows::core::Result<Option<LinkedFileId>> {
    Ok(selected_row(window, FILES)?.and_then(|row| state.ids.borrow().get(row).copied()))
}

fn show_selected(window: HWND, state: &State<'_>, notice: &str) -> windows::core::Result<()> {
    let id = selected(window, state)?;
    for button in [DETACH, CHECK, RELINK, RENAME_DISPLAY] {
        let _ = unsafe { EnableWindow(control(window, button)?, id.is_some()) };
    }
    let mut store = state.store.borrow_mut();
    let Some(file) = store.state().workspace(state.workspace).and_then(|workspace| {
        workspace.linked_reference_files().iter().find(|file| Some(file.id()) == id)
    }) else {
        set_text(window, ORIGINAL, "")?;
        return set_text(window, NOTICE, notice);
    };
    let id = file.id();
    set_text(window, ORIGINAL, &format!("원본 위치: {}", file.path().display()))?;
    let status = if store.read_reference_file(state.workspace, id).is_ok() {
        "연결됨 · 원본 읽기 전용"
    } else {
        "원본이 이동·교체되었거나 읽을 수 없습니다."
    };
    set_text(window, NOTICE, status)
}

fn command(window: HWND, state: &State<'_>, id: u16) -> windows::core::Result<()> {
    match id {
        ATTACH => {
            let name = read_name(window, DISPLAY_NAME)?.unwrap_or_default();
            let revision = state.store.borrow().state().revision();
            let path = match (state.pick)(window) {
                Ok(Some(path)) => path,
                Ok(None) => return set_text(window, NOTICE, "파일 선택을 취소했습니다."),
                Err(error) => return set_text(window, NOTICE, &error.to_string()),
            };
            let name = if name.trim().is_empty() { path.file_name().and_then(|name| name.to_str()).unwrap_or("") }
                else { &name };
            let result = state.store.borrow_mut().attach_reference_file_at_revision(state.workspace, revision, &path, name);
            match result {
                Ok(_) => {
                    set_text(window, DISPLAY_NAME, "")?;
                    refresh(window, state, "원래 위치의 파일을 연결했습니다.")
                }
                Err(error) => {
                    refresh(window, state, "")?;
                    set_text(window, NOTICE, &error.to_string())
                }
            }
        }
        DETACH => {
            let Some(id) = selected(window, state)? else { return Ok(()) };
            let result = state.store.borrow_mut().detach_reference_file(state.workspace, id);
            match result {
                Ok(()) => refresh(window, state, "연결을 해제했습니다. 원본 파일은 그대로 있습니다."),
                Err(error) => set_text(window, NOTICE, &error.to_string()),
            }
        }
        RENAME_DISPLAY => {
            let Some(id) = selected(window, state)? else { return Ok(()) };
            let (revision, current) = {
                let store = state.store.borrow();
                let Some(file) = store.state().workspace(state.workspace).and_then(|scope|
                    scope.linked_reference_files().iter().find(|file| file.id() == id))
                else { return set_text(window, NOTICE, "선택한 참고 파일을 다시 선택하세요.") };
                (store.state().revision(), file.display_name().to_owned())
            };
            let name = match crate::story_dialog::edit_single_line(
                window, "참고 파일 표시 이름 변경", "업무 목록에 표시할 이름", &current,
            ) {
                Ok(Some(name)) => name,
                Ok(None) => return Ok(()),
                Err(error) => return set_text(window, NOTICE, &error.to_string()),
            };
            let updated = state.store.borrow_mut().rename_reference_file(state.workspace, revision, id, &name);
            match updated {
                Ok(true) => {
                    refresh(window, state, "")?;
                    set_text(window, NOTICE, "표시 이름을 변경했습니다. 원본 파일은 그대로 있습니다.")
                }
                Ok(false) => Ok(()),
                Err(error) => {
                    refresh(window, state, "")?;
                    set_text(window, NOTICE, &error.to_string())
                }
            }
        }
        RELINK => {
            let Some(id) = selected(window, state)? else { return Ok(()) };
            let revision = state.store.borrow().state().revision();
            let path = match (state.pick)(window) {
                Ok(Some(path)) => path,
                Ok(None) => return set_text(window, NOTICE, "다시 연결할 파일 선택을 취소했습니다."),
                Err(error) => return set_text(window, NOTICE, &error.to_string()),
            };
            let result = state.store.borrow_mut().relink_reference_file(state.workspace, revision, id, &path);
            match result {
                Ok(()) => refresh(window, state, "새 원본에 다시 연결했습니다."),
                Err(error) => {
                    refresh(window, state, "")?;
                    set_text(window, NOTICE, &error.to_string())
                }
            }
        }
        CHECK => refresh(window, state, "연결된 참고 파일을 선택하세요."),
        FILES => show_selected(window, state, "연결된 참고 파일을 선택하세요."),
        _ => Ok(()),
    }
}

const CONTROLS: [ControlSpec; 11] = [
    (FILES, LIST, [12, 12, 368, 64], LIST_STYLE, ""),
    (NAME_LABEL, STATIC, [12, 84, 60, 12], 0, "표시 이름"),
    (DISPLAY_NAME, EDIT, [76, 81, 304, 16], WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32, ""),
    (ORIGINAL, STATIC, [12, 104, 368, 20], 0, ""),
    (NOTICE, STATIC, [12, 128, 368, 20], 0, ""),
    (ATTACH, BUTTON, [12, 158, 65, 16], BUTTON_STYLE, "파일 연결…"),
    (RELINK, BUTTON, [83, 158, 74, 16], BUTTON_STYLE, "다시 연결…"),
    (DETACH, BUTTON, [163, 158, 62, 16], BUTTON_STYLE, "연결 해제"),
    (CHECK, BUTTON, [231, 158, 82, 16], BUTTON_STYLE, "상태 새로 고침"),
    (CLOSE, BUTTON, [319, 158, 61, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "닫기"),
    (RENAME_DISPLAY, BUTTON, [12, 176, 107, 16], BUTTON_STYLE, "표시 이름 변경…"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::workspaces::WorkspaceChange;
    use windows::Win32::UI::WindowsAndMessaging::{CreateDialogIndirectParamW, DestroyWindow};

    #[test]
    fn reference_file_dialog_selects_cancels_checks_replacement_and_detaches() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let external = scratch.path().join("external");
        std::fs::create_dir(&profile).unwrap();
        std::fs::create_dir(&external).unwrap();
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 참고 파일 업무" }).unwrap()
        else { panic!("workspace") };
        let WorkspaceChange::WorkspaceCreated(other) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).unwrap()
        else { panic!("workspace") };
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let path = external.join("selected.hwpx");
        let bytes = include_bytes!("../tests/fixtures/narrow-table.hwpx");
        std::fs::write(&path, bytes).unwrap();
        let answer = RefCell::new(None);
        let picks = Cell::new(0);
        let switch_during_pick = Cell::new(false);
        let pick = |owner: HWND| {
            assert_ne!(owner, HWND::default());
            picks.set(picks.get() + 1);
            if switch_during_pick.get() {
                let mut peer = WorkspaceStore::open(&profile).unwrap();
                peer.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                peer.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            }
            Ok(answer.take())
        };
        let state = State { store: RefCell::new(&mut store), workspace, pick: &pick,
            ids: RefCell::new(Vec::new()), busy: Cell::new(false), failure: RefCell::new(None), initial: Cell::new(None) };
        let template = native_template("합성 연결 참고 파일", 194, &CONTROLS);
        let instance = unsafe { GetModuleHandleW(None) }.unwrap();
        let window = unsafe {
            CreateDialogIndirectParamW(Some(HINSTANCE(instance.0)), template.as_ptr().cast(), None,
                Some(dialog_proc), LPARAM((&state as *const State<'_>) as isize))
        }.unwrap();
        let click = |id: u16| {
            let button = control(window, id).unwrap();
            unsafe { SendMessageW(window, WM_COMMAND, Some(WPARAM(usize::from(id))), Some(LPARAM(button.0 as isize))) };
        };
        click(ATTACH);
        assert_eq!(picks.get(), 1);
        assert!(state.ids.borrow().is_empty());
        set_text(window, DISPLAY_NAME, "검토 자료").unwrap();
        answer.replace(Some(path.clone()));
        click(ATTACH);
        assert_eq!(picks.get(), 2);
        assert_eq!(state.ids.borrow().len(), 1, "{:?}", read_name(window, NOTICE).unwrap());
        assert_eq!(state.store.borrow().state().workspace(workspace).unwrap().linked_reference_files()[0].display_name(), "검토 자료");
        assert_eq!(read_name(window, NOTICE).unwrap().as_deref(), Some("연결됨 · 원본 읽기 전용"));
        let parked = external.join("original.hwpx");
        std::fs::rename(&path, &parked).unwrap();
        std::fs::write(&path, bytes).unwrap();
        click(CHECK);
        assert!(read_name(window, NOTICE).unwrap().unwrap().contains("이동·교체"));
        let id = state.ids.borrow()[0];
        let revision = state.store.borrow().state().revision();
        click(RELINK);
        assert_eq!(state.store.borrow().state().revision(), revision);
        assert!(read_name(window, NOTICE).unwrap().unwrap().contains("취소"));
        let new_path = external.join("new.hwpx");
        std::fs::write(&new_path, bytes).unwrap();
        answer.replace(Some(new_path.clone()));
        switch_during_pick.set(true);
        click(RELINK);
        switch_during_pick.set(false);
        assert!(state.store.borrow_mut().read_reference_file(workspace, id).is_err());
        answer.replace(Some(new_path.clone()));
        click(RELINK);
        assert_eq!(state.ids.borrow().as_slice(), &[id]);
        {
            let store = state.store.borrow();
            let [file] = store.state().workspace(workspace).unwrap().linked_reference_files()
                else { panic!("one linked reference file") };
            assert_eq!(file.display_name(), "검토 자료");
            assert_eq!(file.path(), std::fs::canonicalize(&new_path).unwrap());
            assert!(store.state().revision() > revision);
        }
        assert_eq!(state.store.borrow_mut().read_reference_file(workspace, id).unwrap().0, bytes);
        click(DETACH);
        assert!(state.ids.borrow().is_empty());
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        assert_eq!(std::fs::read(parked).unwrap(), bytes);
        assert_eq!(std::fs::read(new_path).unwrap(), bytes);
        assert!(state.failure.borrow().is_none());
        unsafe { DestroyWindow(window) }.unwrap();
    }
}
