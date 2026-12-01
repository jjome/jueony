use std::cell::{Cell, RefCell};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, TryRecvError}};
use std::thread;

use jueony_editor_native::{DocumentFormat, DraftDiscardApproval, DraftId, DraftRecovery, DraftRecoveryError};
use crate::recovery_prompt::ClaimedRecoveryDraft;
use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW,
    EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowThreadProcessId, IDCANCEL, KillTimer,
    LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT,
    LB_SETCURSEL, SendMessageW, SetDlgItemTextW, SetTimer, SetWindowLongPtrW, WINDOW_LONG_PTR_INDEX,
    WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_INITDIALOG, WM_TIMER, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{Error, PCWSTR, Result as WinResult};

use crate::recovery_prompt::{RecoveryPromptError, confirm_discard};

const DRAFTS: u16 = 530;
const STATUS: u16 = 531;
const RESTORE: u16 = 532;
const RESTORE_NEW_TAB: u16 = 535;
const DISCARD: u16 = 533;
const REFRESH: u16 = 534;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const CHECK_TIMER: usize = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

#[derive(Debug)]
pub(crate) enum RecoveryManagerError {
    InvalidOwner,
    Windows(Error),
    Storage(DraftRecoveryError),
}

impl fmt::Display for RecoveryManagerError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOwner | Self::Windows(_) => out.write_str("자동 복구 목록을 열 수 없습니다."),
            Self::Storage(error) => write!(out, "{error}"),
        }
    }
}

impl std::error::Error for RecoveryManagerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidOwner => None,
            Self::Windows(error) => Some(error),
            Self::Storage(error) => Some(error),
        }
    }
}

pub(crate) enum RecoverySelection {
    Replace(ClaimedRecoveryDraft),
    NewTab(ClaimedRecoveryDraft),
}

/// Opens an owner-modal catalog of snapshots from an existing dedicated recovery directory.
pub(crate) fn show_recovery_manager(
    owner: HWND, directory: &Path,
) -> Result<Option<RecoverySelection>, RecoveryManagerError> {
    show_manager(owner, directory, &confirm_discard)
}

type ConfirmDiscard<'a> = &'a dyn Fn(HWND) -> Result<bool, RecoveryPromptError>;

fn show_manager(
    owner: HWND, directory: &Path, confirm: ConfirmDiscard<'_>,
) -> Result<Option<RecoverySelection>, RecoveryManagerError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(RecoveryManagerError::InvalidOwner);
    }
    let store = DraftRecovery::open(directory).map_err(RecoveryManagerError::Storage)?;
    let state = Manager {
        store: Arc::new(store), confirm, rows: RefCell::new(Vec::new()), scan: RefCell::new(None),
        snapshot: RefCell::new(None), native_error: RefCell::new(None), busy: Cell::new(false),
    };
    let instance = unsafe { GetModuleHandleW(None) }.map_err(RecoveryManagerError::Windows)?;
    let template = native_template();
    // The synchronous modal call ends before any of the borrowed state or the template is dropped.
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const Manager<'_>) as isize),
        )
    };
    if let Some(error) = state.native_error.into_inner() {
        return Err(RecoveryManagerError::Windows(error));
    }
    match result {
        result if result == RESTORE as isize => Ok(state.snapshot.into_inner().map(RecoverySelection::Replace)),
        result if result == RESTORE_NEW_TAB as isize => Ok(state.snapshot.into_inner().map(RecoverySelection::NewTab)),
        result if result == CANCEL as isize => Ok(None),
        _ => Err(RecoveryManagerError::Windows(Error::from_thread())),
    }
}

struct Manager<'a> {
    store: Arc<DraftRecovery>,
    confirm: ConfirmDiscard<'a>,
    rows: RefCell<Vec<DraftRow>>,
    scan: RefCell<Option<CatalogScan>>,
    snapshot: RefCell<Option<ClaimedRecoveryDraft>>,
    native_error: RefCell<Option<Error>>,
    busy: Cell<bool>,
}

#[derive(Clone)]
struct DraftRow {
    id: DraftId,
    number: usize,
    format: Option<DocumentFormat>,
    discard: Option<DraftDiscardApproval>,
}

type CatalogResult = Result<Vec<DraftRow>, DraftRecoveryError>;

struct CatalogScan {
    finished: Receiver<CatalogResult>,
    cancelled: Arc<AtomicBool>,
}

impl CatalogScan {
    fn start(store: Arc<DraftRecovery>) -> std::io::Result<Self> {
        let (done, finished) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancelled);
        thread::Builder::new().name("jueony-recovery-list".into()).spawn(move || {
            let result = scan_catalog(&store, &stop);
            let _ = done.send(result);
        })?;
        Ok(Self { finished, cancelled })
    }
}

impl Drop for CatalogScan {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

fn scan_catalog(store: &DraftRecovery, cancelled: &AtomicBool) -> CatalogResult {
    let mut rows = Vec::new();
    for id in store.drafts()? {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let (format, discard) = match store.inspect_for_discard(&id) {
            Ok(Some((format, approval))) => (format, Some(approval)),
            Ok(None) => continue,
            Err(_) => (None, None),
        };
        rows.push(DraftRow { id, number: rows.len() + 1, format, discard });
    }
    Ok(rows)
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let state = unsafe { &*(parameter.0 as *const Manager<'_>) };
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let installed = unsafe { SetTimer(Some(window), CHECK_TIMER, 65, None) };
        if installed == 0 {
            fail(window, state, Error::from_thread());
        } else if let Err(error) = start_check(window, state) {
            fail(window, state, error);
        }
        return 1;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, STATE) } as *const Manager<'_>;
    let Some(state) = (unsafe { pointer.as_ref() }) else { return 0 };
    if message == WM_DESTROY {
        let _ = unsafe { KillTimer(Some(window), CHECK_TIMER) };
        drop(state.scan.borrow_mut().take());
        return 0;
    }
    let id = word.0 as u16;
    if message == WM_CLOSE || message == WM_COMMAND && id == CANCEL {
        if !state.busy.get() {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        return 1;
    }
    if message == WM_TIMER && word.0 == CHECK_TIMER {
        if !state.busy.get() {
            if let Err(error) = finish_check(window, state) {
                fail(window, state, error);
            }
        }
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let notice = ((word.0 >> 16) & 0xffff) as u32;
    if id == DRAFTS && notice == LBN_SELCHANGE {
        if !state.busy.get() {
            if let Err(error) = update_buttons(window, state) {
                fail(window, state, error);
            }
        }
        return 1;
    }
    if notice != 0 || !matches!(id, RESTORE | RESTORE_NEW_TAB | DISCARD | REFRESH) {
        return 0;
    }
    if state.scan.borrow().is_some() || state.busy.replace(true) {
        return 1;
    }
    let result = match id {
        RESTORE | RESTORE_NEW_TAB => restore_selected(window, state, id),
        DISCARD => discard_selected(window, state),
        _ => start_check(window, state),
    };
    state.busy.set(false);
    if let Err(error) = result {
        fail(window, state, error);
    }
    1
}

fn fail(window: HWND, state: &Manager<'_>, error: Error) {
    *state.native_error.borrow_mut() = Some(error);
    let _ = unsafe { EndDialog(window, FAILED) };
}

fn start_check(window: HWND, state: &Manager<'_>) -> WinResult<()> {
    let status = match CatalogScan::start(Arc::clone(&state.store)) {
        Ok(scan) => {
            *state.scan.borrow_mut() = Some(scan);
            "복구 항목을 확인하고 있습니다."
        }
        Err(_) => "복구 목록 확인을 시작하지 못했습니다. 새로 고침을 눌러 다시 확인하세요.",
    };
    update_buttons(window, state)?;
    set_status(window, status)
}

fn finish_check(window: HWND, state: &Manager<'_>) -> WinResult<()> {
    let received = state.scan.borrow().as_ref().map(|scan| scan.finished.try_recv());
    let Some(received) = received else { return Ok(()) };
    if matches!(received, Err(TryRecvError::Empty)) {
        return Ok(());
    }
    drop(state.scan.borrow_mut().take());
    match received {
        Ok(Ok(rows)) => {
            let preferred = selected(window, state)?.map(|row| row.id);
            *state.rows.borrow_mut() = rows;
            render_rows(window, state, preferred.as_ref())?;
            if state.rows.borrow().is_empty() {
                set_status(window, "저장된 복구 초안이 없습니다.")
            } else {
                set_status(window, "열거나 폐기할 초안을 선택하세요.")
            }
        }
        _ => {
            update_buttons(window, state)?;
            set_status(window, "복구 목록을 확인하지 못했습니다. 새로 고침을 눌러 다시 확인하세요.")
        }
    }
}

fn restore_selected(window: HWND, state: &Manager<'_>, command: u16) -> WinResult<()> {
    let Some(row) = selected(window, state)?.filter(|row| row.format.is_some()) else {
        return set_status(window, "열 수 있는 초안을 선택하세요.");
    };
    let claim = match state.store.try_claim_restore(&row.id) {
        Ok(Some(claim)) => claim,
        Ok(None) => return set_status(window, "다른 창에서 이 초안을 열고 있습니다."),
        Err(_) => return set_status(window, "초안의 복구 소유권을 확인하지 못했습니다."),
    };
    match state.store.read(&row.id) {
        Ok(Some(snapshot)) if Some(snapshot.format()) == row.format => {
            *state.snapshot.borrow_mut() = Some(ClaimedRecoveryDraft { snapshot, claim });
            unsafe { EndDialog(window, command as isize) }
        }
        Ok(Some(snapshot)) => {
            change_format(window, state, &row.id, Some(snapshot.format()))?;
            set_status(window, "초안 형식이 변경되었습니다. 현재 항목을 다시 확인해 주세요.")
        }
        Ok(None) => {
            remove_row(window, state, &row.id)?;
            set_status(window, "선택한 초안이 더 이상 없습니다.")
        }
        Err(_) => {
            change_format(window, state, &row.id, None)?;
            set_status(window, "초안을 다시 검증하지 못했습니다. 복구 항목은 보존했습니다.")
        }
    }
}

fn discard_selected(window: HWND, state: &Manager<'_>) -> WinResult<()> {
    let Some(row) = selected(window, state)? else {
        return set_status(window, "폐기할 복구 초안을 선택하세요.");
    };
    let Some(approval) = row.discard else {
        return set_status(window, "새로 고침을 눌러 폐기할 복구 초안을 다시 확인하세요.");
    };
    // Keep restore and interactive discard mutually exclusive through confirmation and removal.
    let _claim = match state.store.try_claim_restore(&row.id) {
        Ok(Some(claim)) => claim,
        Ok(None) => return set_status(window, "다른 창에서 이 초안을 사용 중입니다. 복구 항목은 보존했습니다."),
        Err(_) => return set_status(window, "초안의 복구 소유권을 확인하지 못했습니다. 복구 항목은 보존했습니다."),
    };
    match state.store.check_discard(&approval) {
        Ok(true) => {}
        Ok(false) => {
            remove_row(window, state, &row.id)?;
            return set_status(window, "선택한 초안이 더 이상 없습니다.");
        }
        Err(error) if error.is_discard_changed() => return expire_discard(window, state, &row.id),
        Err(_) => return set_status(window, "선택한 복구 초안을 폐기하지 못했습니다. 복구 항목은 보존했습니다."),
    }
    match (state.confirm)(window) {
        Ok(true) => {}
        Ok(false) => return set_status(window, "복구 초안을 유지했습니다."),
        Err(_) => return set_status(window, "복구 초안 폐기를 확인하지 못했습니다."),
    }
    match state.store.discard_approved(approval) {
        Ok(removed) => {
            remove_row(window, state, &row.id)?;
            set_status(window, if removed { "선택한 복구 초안을 폐기했습니다." } else { "선택한 초안이 더 이상 없습니다." })
        }
        Err(error) if error.is_discard_changed() => expire_discard(window, state, &row.id),
        Err(_) => set_status(window, "선택한 복구 초안을 폐기하지 못했습니다. 복구 항목은 보존했습니다."),
    }
}

fn expire_discard(window: HWND, state: &Manager<'_>, id: &DraftId) -> WinResult<()> {
    if let Some(row) = state.rows.borrow_mut().iter_mut().find(|row| &row.id == id) {
        row.discard = None;
    }
    render_rows(window, state, None)?;
    set_status(window, "복구 초안이 갱신되어 폐기 확인이 만료됐습니다. 새로 고침을 눌러 다시 선택하세요.")
}

fn change_format(window: HWND, state: &Manager<'_>, id: &DraftId, format: Option<DocumentFormat>) -> WinResult<()> {
    if let Some(row) = state.rows.borrow_mut().iter_mut().find(|row| &row.id == id) {
        row.format = format;
    }
    render_rows(window, state, Some(id))
}

fn remove_row(window: HWND, state: &Manager<'_>, id: &DraftId) -> WinResult<()> {
    state.rows.borrow_mut().retain(|row| &row.id != id);
    render_rows(window, state, None)
}

fn selected(window: HWND, state: &Manager<'_>) -> WinResult<Option<DraftRow>> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(DRAFTS))? };
    let index = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) };
    Ok(usize::try_from(index.0).ok().and_then(|index| state.rows.borrow().get(index).cloned()))
}

fn render_rows(window: HWND, state: &Manager<'_>, preferred: Option<&DraftId>) -> WinResult<()> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(DRAFTS))? };
    unsafe { SendMessageW(list, LB_RESETCONTENT, None, None) };
    let rows = state.rows.borrow();
    for (index, row) in rows.iter().enumerate() {
        let format = match row.format {
            Some(DocumentFormat::Hwp) => "검증됨 · HWP",
            Some(DocumentFormat::Hwpx) => "검증됨 · HWPX",
            None => "읽을 수 없음",
        };
        let label = format!("초안 {} · {format}", row.number);
        let text: Vec<_> = label.encode_utf16().chain([0]).collect();
        let appended = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize))) };
        if appended.0 != index as isize {
            return Err(Error::new(E_FAIL, "복구 목록을 표시하지 못했습니다."));
        }
    }
    if let Some(row) = preferred.and_then(|id| rows.iter().position(|row| &row.id == id)) {
        let result = unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
        if result.0 != row as isize {
            return Err(Error::new(E_FAIL, "선택한 복구 항목을 표시하지 못했습니다."));
        }
    }
    drop(rows);
    update_buttons(window, state)
}

fn update_buttons(window: HWND, state: &Manager<'_>) -> WinResult<()> {
    let pending = state.scan.borrow().is_some();
    let selected = selected(window, state)?;
    let can_restore = !pending && selected.as_ref().is_some_and(|row| row.format.is_some());
    for (id, enabled) in [
        (RESTORE, can_restore),
        (RESTORE_NEW_TAB, can_restore),
        (DISCARD, !pending && selected.as_ref().is_some_and(|row| row.discard.is_some())),
        (REFRESH, !pending),
    ] {
        let button = unsafe { GetDlgItem(Some(window), i32::from(id))? };
        let _ = unsafe { EnableWindow(button, enabled) };
    }
    Ok(())
}

fn set_status(window: HWND, text: &str) -> WinResult<()> {
    let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(window, i32::from(STATUS), PCWSTR(wide.as_ptr())) }
}

fn native_template() -> Vec<u32> {
    const STATIC: u16 = 0x0082;
    const LIST: u16 = 0x0083;
    const BUTTON: u16 = 0x0080;
    const TAB: u32 = WS_TABSTOP.0;
    const LIST_STYLE: u32 = TAB | WS_BORDER.0 | WS_VSCROLL.0 | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32;
    let controls = [
        (u16::MAX, STATIC, [12, 12, 326, 12], 0, "복구 초안"),
        (DRAFTS, LIST, [12, 27, 326, 103], LIST_STYLE, ""),
        (STATUS, STATIC, [12, 137, 326, 23], 0, ""),
        (REFRESH, BUTTON, [12, 169, 66, 17], TAB, "새로 고침"),
        (DISCARD, BUTTON, [84, 169, 64, 17], TAB, "선택 폐기"),
        (RESTORE, BUTTON, [154, 169, 88, 17], TAB, "현재 탭에서 복원"),
        (RESTORE_NEW_TAB, BUTTON, [248, 169, 90, 17], TAB, "새 탭에서 복원"),
        (CANCEL, BUTTON, [266, 192, 72, 17], TAB | BS_DEFPUSHBUTTON as u32, "닫기"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 350, 220, 0, 0];
    units.extend("자동 복구 관리".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::DraftSnapshot;
    use jueony_editor_native::{FileError, Paragraph, ReplaceText, TextRange, open};
    use std::collections::BTreeSet;
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::PathBuf;
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DM_GETDEFID, DestroyWindow, GW_ENABLEDPOPUP, GWLP_USERDATA, GetDlgItemTextW,
        GetWindow, IDNO, LB_GETCOUNT, LB_GETTEXT, LB_GETTEXTLEN, PostQuitMessage, WINDOW_EX_STYLE,
        WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    const BODY: Paragraph = Paragraph { section: 0, index: 0 };
    const PRIVATE_TEXT: &str = "확인용 비공개 한글 📝";

    #[test]
    fn rejects_missing_owner_before_opening_a_recovery_location() {
        assert!(matches!(
            show_recovery_manager(HWND::default(), Path::new("relative")),
            Err(RecoveryManagerError::InvalidOwner)
        ));
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn modal_restores_exact_verified_format_and_keeps_unrelated_drafts() {
        let scratch = tempfile::tempdir().unwrap();
        let storage = DraftRecovery::open(scratch.path()).unwrap();
        let (hwp, hwp_file) = publish(&storage, scratch.path(), DocumentFormat::Hwp);
        let (hwpx, hwpx_file) = publish(&storage, scratch.path(), DocumentFormat::Hwpx);
        let (bad, bad_file) = publish(&storage, scratch.path(), DocumentFormat::Hwpx);
        fs::write(&bad_file, b"synthetic invalid recovery entry").unwrap();
        let hwp_bytes = fs::read(&hwp_file).unwrap();
        let hwpx_bytes = fs::read(&hwpx_file).unwrap();
        let original = storage.drafts().unwrap();

        let cancel = Driver::new(Some(3), CANCEL, |_| Ok(()));
        let owner = Owner::new(&cancel).unwrap();
        assert!(show_recovery_manager(owner.hwnd, scratch.path()).unwrap().is_none());
        cancel.check();
        drop(owner);
        assert_eq!(storage.drafts().unwrap(), original);

        // A Windows read-only share permits verification but prevents removal of this file.
        let locked = RefCell::new(Some(OpenOptions::new().read(true).share_mode(1).open(&bad_file).unwrap()));
        let attempts = Cell::new(0);
        let preserved = Cell::new(false);
        let confirm = |_| {
            let next = attempts.get() + 1;
            attempts.set(next);
            if next == 3 {
                preserved.set(fs::read(&bad_file).is_ok_and(|bytes| bytes == b"synthetic invalid recovery entry"));
                drop(locked.borrow_mut().take());
            }
            Ok(next > 1)
        };
        let commands = Driver::new(Some(3), 0, exercise_manager);
        let owner = Owner::new(&commands).unwrap();
        let Some(RecoverySelection::NewTab(restored)) = show_manager(owner.hwnd, scratch.path(), &confirm).unwrap() else {
            panic!("expected a recovery selection for a new tab");
        };
        commands.check();
        assert_eq!(attempts.get(), 3);
        assert!(preserved.get(), "cancel and blocked discard must preserve the damaged bytes");
        assert_eq!(restored.format(), DocumentFormat::Hwpx);
        let mut editor = open();
        let opened = restored.restore(&mut editor).unwrap();
        assert_eq!(editor.paragraph(opened, BODY).unwrap(), PRIVATE_TEXT);
        assert!(matches!(editor.save_document(opened), Err(FileError::NoFileBinding)));
        drop(owner);
        let saved = tempfile::tempdir().unwrap();
        crate::window::verify_recovered_tab_first_save(restored, &saved.path().join("recovered.hwpx"), PRIVATE_TEXT);
        assert!(storage.read(&hwp).unwrap().is_some());
        assert!(storage.read(&hwpx).unwrap().is_some());
        assert!(storage.read(&bad).unwrap().is_none());
        assert_eq!(fs::read(hwp_file).unwrap(), hwp_bytes);
        assert_eq!(fs::read(hwpx_file).unwrap(), hwpx_bytes);
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_discard_leaves_claimed_recovery_draft_untouched() {
        let scratch = tempfile::tempdir().unwrap();
        let storage = DraftRecovery::open(scratch.path()).unwrap();
        let (draft, path) = publish(&storage, scratch.path(), DocumentFormat::Hwpx);
        let bytes = fs::read(&path).unwrap();
        let claim = storage.try_claim_restore(&draft).unwrap().unwrap();
        let commands = Driver::new(Some(1), CANCEL, |dialog| {
            choose(dialog, 0)?;
            send(dialog, DISCARD, 0);
            status_contains(dialog, "복구 항목은 보존했습니다")?;
            if count_rows(dialog)? != 1 {
                return Err("discard removed the claimed row".to_owned());
            }
            Ok(())
        });
        let owner = Owner::new(&commands).unwrap();
        let confirms = Cell::new(0);
        let confirm = |_| {
            confirms.set(confirms.get() + 1);
            Ok(true)
        };
        assert!(show_manager(owner.hwnd, scratch.path(), &confirm).unwrap().is_none());
        commands.check();
        assert_eq!(confirms.get(), 0);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        drop(claim);
        assert!(storage.try_claim_restore(&draft).unwrap().is_some());
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_discard_confirmation_defaults_to_no() {
        let driver = Driver::new(None, IDNO.0 as u16, |dialog| {
            let default = unsafe { SendMessageW(dialog, DM_GETDEFID, None, None) };
            if default.0 as u16 == IDNO.0 as u16 { Ok(()) }
            else { Err(format!("unexpected default confirmation button {default:?}")) }
        });
        let owner = Owner::new(&driver).unwrap();
        assert!(!confirm_discard(owner.hwnd).unwrap());
        driver.check();
    }

    fn publish(store: &DraftRecovery, directory: &Path, format: DocumentFormat) -> (DraftId, PathBuf) {
        let before: BTreeSet<_> = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().path()).collect();
        let mut editor = open();
        let version = editor.create_document().unwrap();
        let version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: PRIVATE_TEXT,
        }).unwrap();
        let snapshot = DraftSnapshot::capture(&editor, version, format).unwrap();
        let id = store.publish(None, &snapshot).unwrap();
        let path = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().path())
            .find(|path| !before.contains(path)).unwrap();
        (id, path)
    }

    struct Driver {
        ready_rows: Option<isize>,
        close: u16,
        exercise: fn(HWND) -> Result<(), String>,
        attempts: Cell<u32>,
        result: RefCell<Option<Result<(), String>>>,
    }

    impl Driver {
        fn new(ready_rows: Option<isize>, close: u16, exercise: fn(HWND) -> Result<(), String>) -> Self {
            Self { ready_rows, close, exercise, attempts: Cell::new(0), result: RefCell::new(None) }
        }

        fn check(&self) {
            self.result.borrow_mut().take().expect("received native fixture events").unwrap();
        }
    }

    struct Owner<'a> {
        hwnd: HWND,
        _driver: &'a Driver,
    }

    impl<'a> Owner<'a> {
        fn new(driver: &'a Driver) -> WinResult<Self> {
            let instance = unsafe { GetModuleHandleW(None)? };
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Recovery manager fixture owner"),
                    WS_OVERLAPPEDWINDOW, 20, 20, 430, 310, None, None, Some(HINSTANCE(instance.0)), None,
                )?
            };
            let owner = Self { hwnd, _driver: driver };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, driver as *const Driver as isize) };
            if unsafe { SetTimer(Some(hwnd), 2, 30, Some(drive)) } == 0 {
                return Err(Error::from_thread());
            }
            Ok(owner)
        }
    }

    impl Drop for Owner<'_> {
        fn drop(&mut self) {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), 2);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }

    unsafe extern "system" fn drive(owner: HWND, _message: u32, timer: usize, _tick: u32) {
        let driver = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const Driver).as_ref() };
        let Some(driver) = driver else { return };
        let popup = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&popup| popup != owner);
        if let Some(dialog) = popup.filter(|&dialog| {
            driver.ready_rows.is_none_or(|count| count_rows(dialog).ok() == Some(count))
        }) {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            let result = if unsafe { IsWindowEnabled(owner) }.as_bool() {
                Err("the dialog did not disable its owner".to_owned())
            } else {
                (driver.exercise)(dialog)
            };
            let close = if driver.close == 0 && result.is_err() { CANCEL } else { driver.close };
            *driver.result.borrow_mut() = Some(result);
            if close != 0 {
                send(dialog, close, 0);
            }
        } else if driver.attempts.get() >= 100 {
            let _ = unsafe { KillTimer(Some(owner), timer) };
            *driver.result.borrow_mut() = Some(Err("the native recovery dialog did not become ready".to_owned()));
            if let Some(dialog) = popup {
                send(dialog, if driver.ready_rows.is_some() { CANCEL } else { IDNO.0 as u16 }, 0);
            } else {
                unsafe { PostQuitMessage(1) };
            }
        } else {
            driver.attempts.set(driver.attempts.get() + 1);
        }
    }

    fn exercise_manager(dialog: HWND) -> Result<(), String> {
        let labels = read_labels(dialog)?;
        let selected = |labels: &[String], expected: &str| {
            labels.iter().position(|label| label.ends_with(expected)).ok_or_else(|| format!("missing row for {expected}"))
        };
        if labels.iter().any(|label| label.contains(PRIVATE_TEXT) || label.contains(['\\', '/'])) {
            return Err("the catalog exposed draft contents or paths".to_owned());
        }
        let discard = unsafe { GetDlgItem(Some(dialog), i32::from(DISCARD)) }.map_err(|error| error.to_string())?;
        if unsafe { IsWindowEnabled(discard) }.as_bool() {
            return Err("discard was enabled before a row was chosen".to_owned());
        }
        choose(dialog, selected(&labels, "읽을 수 없음")?)?;
        let restore = unsafe { GetDlgItem(Some(dialog), i32::from(RESTORE)) }.map_err(|error| error.to_string())?;
        if unsafe { IsWindowEnabled(restore) }.as_bool() {
            return Err("restore was enabled for a damaged entry".to_owned());
        }
        send(dialog, RESTORE, 0);
        status_contains(dialog, "열 수 있는 초안을")?;
        send(dialog, DISCARD, 0);
        status_contains(dialog, "유지했습니다")?;
        if count_rows(dialog)? != 3 {
            return Err("a cancelled discard removed an entry".to_owned());
        }
        send(dialog, DISCARD, 0);
        status_contains(dialog, "복구 항목은 보존했습니다")?;
        if count_rows(dialog)? != 3 {
            return Err("a failed discard removed an entry".to_owned());
        }
        send(dialog, DISCARD, 0);
        status_contains(dialog, "폐기했습니다")?;
        let labels = read_labels(dialog)?;
        if labels.len() != 2 || labels.iter().any(|label| label.ends_with("읽을 수 없음")) {
            return Err("discard did not preserve both verified entries".to_owned());
        }
        if unsafe { IsWindowEnabled(discard) }.as_bool() {
            return Err("discard implicitly selected a second entry".to_owned());
        }
        choose(dialog, selected(&labels, "HWPX")?)?;
        if !unsafe { IsWindowEnabled(restore) }.as_bool() {
            return Err("restore was disabled for the selected verified entry".to_owned());
        }
        send(dialog, RESTORE_NEW_TAB, 0);
        Ok(())
    }

    fn send(dialog: HWND, command: u16, notice: u32) {
        let word = usize::from(command) | ((notice as usize) << 16);
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(word)), None) };
    }

    fn choose(dialog: HWND, row: usize) -> Result<(), String> {
        let list = unsafe { GetDlgItem(Some(dialog), i32::from(DRAFTS)) }.map_err(|error| error.to_string())?;
        let selected = unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
        if selected.0 != row as isize {
            return Err(format!("failed to select row {row}"));
        }
        send(dialog, DRAFTS, LBN_SELCHANGE);
        Ok(())
    }

    fn count_rows(dialog: HWND) -> Result<isize, String> {
        let list = unsafe { GetDlgItem(Some(dialog), i32::from(DRAFTS)) }.map_err(|error| error.to_string())?;
        Ok(unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0)
    }

    fn read_labels(dialog: HWND) -> Result<Vec<String>, String> {
        let list = unsafe { GetDlgItem(Some(dialog), i32::from(DRAFTS)) }.map_err(|error| error.to_string())?;
        let count = usize::try_from(count_rows(dialog)?).map_err(|error| error.to_string())?;
        let mut labels = Vec::with_capacity(count);
        for row in 0..count {
            let length = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(row)), None) }.0;
            let length = usize::try_from(length).map_err(|error| error.to_string())?;
            let mut label = vec![0_u16; length + 1];
            let actual = unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(row)), Some(LPARAM(label.as_mut_ptr() as isize))) }.0;
            if actual != length as isize {
                return Err(format!("failed reading label {row}"));
            }
            labels.push(String::from_utf16(&label[..length]).map_err(|error| error.to_string())?);
        }
        Ok(labels)
    }

    fn status_contains(dialog: HWND, expected: &str) -> Result<(), String> {
        let mut status = [0_u16; 256];
        let length = unsafe { GetDlgItemTextW(dialog, i32::from(STATUS), &mut status) } as usize;
        let text = String::from_utf16_lossy(&status[..length]);
        if text.contains(expected) { Ok(()) } else { Err(format!("unexpected status {text:?}")) }
    }
}
