use super::{BUTTON, BUTTON_STYLE, ControlSpec, DIALOG_STATE, LIST, LIST_STYLE, STATIC,
    control, native_template, run_native_dialog};
use std::{cell::Cell, fmt};
use jueony_editor_native::{
    DocumentFormat,
    document_history::{HistoryError, HistoryVersionCompareError, HistoryVersionComparison, VersionId,
        WorkspaceHistory, compare_workspace_versions},
    workspaces::{WorkspaceId, WorkspaceStore},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, FILETIME, HWND, LPARAM, SYSTEMTIME, WPARAM},
        UI::WindowsAndMessaging::{
            BS_DEFPUSHBUTTON, EndDialog, GetWindowLongPtrW, GetWindowThreadProcessId, IDCANCEL,
            IDOK, LB_ADDSTRING, LB_GETCURSEL, SendMessageW, SetWindowLongPtrW, SetDlgItemTextW,
            WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
        },
    },
    core::Error,
};

#[path = "document_history_label_dialog.rs"]
mod label_dialog;

const ROWS: u16 = 100;
const STATUS: u16 = 101;
const CURRENT_FILE: u16 = 109;
const CHOOSE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FAILED: isize = 3;
const PAIR: u16 = 102;
const LABEL_VERSION: u16 = 103;
pub(crate) const RESTORE_VERSION: u16 = 104;
pub(crate) const OPEN_VERSION_COPY: u16 = 105;
pub(crate) const TOGGLE_NAMED_VERSIONS: u16 = 106;
const REMOVE_NAME: u16 = 107;
const TOGGLE_VERSION_ORDER: u16 = 108;
const SEARCH_VERSION: u16 = 110;
const CONTROLS: [ControlSpec; 4] = [
    (ROWS, LIST, [12, 12, 368, 113], LIST_STYLE, ""),
    (STATUS, STATIC, [12, 130, 368, 16], 0, ""),
    (CHOOSE, BUTTON, [230, 151, 72, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "버전 선택"),
    (CANCEL, BUTTON, [308, 151, 72, 16], BUTTON_STYLE, "취소"),
];
const REMOVE_NAME_CONTROLS: [ControlSpec; 4] = [
    CONTROLS[0],
    CONTROLS[1],
    (CHOOSE, BUTTON, [230, 151, 72, 16], BUTTON_STYLE, "이름 지우기"),
    (CANCEL, BUTTON, [308, 151, 72, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "취소"),
];
const COMPARE_CONTROLS: [ControlSpec; 13] = [
    (CURRENT_FILE, STATIC, [12, 12, 368, 12], 0, ""),
    (ROWS, LIST, [12, 29, 368, 96], LIST_STYLE, ""),
    CONTROLS[1],
    (LABEL_VERSION, BUTTON, [12, 151, 64, 16], BUTTON_STYLE, "이름 붙이기"),
    (CHOOSE, BUTTON, [81, 151, 83, 16], BUTTON_STYLE | BS_DEFPUSHBUTTON as u32, "현재본과 비교"),
    (PAIR, BUTTON, [169, 151, 83, 16], BUTTON_STYLE, "두 저장본 비교"),
    (RESTORE_VERSION, BUTTON, [257, 151, 57, 16], BUTTON_STYLE, "복원"),
    (OPEN_VERSION_COPY, BUTTON, [12, 173, 100, 16], BUTTON_STYLE, "새 탭에서 열기"),
    (TOGGLE_NAMED_VERSIONS, BUTTON, [118, 173, 110, 16], BUTTON_STYLE, "이름 있는 저장본만"),
    (REMOVE_NAME, BUTTON, [234, 173, 80, 16], BUTTON_STYLE, "이름 지우기"),
    (TOGGLE_VERSION_ORDER, BUTTON, [12, 195, 106, 16], BUTTON_STYLE, "오래된 저장본부터"),
    (SEARCH_VERSION, BUTTON, [124, 195, 106, 16], BUTTON_STYLE, "저장본 이름 찾기"),
    (CANCEL, BUTTON, [319, 151, 61, 16], BUTTON_STYLE, "취소"),
];

pub(crate) struct VersionRow<Id> {
    pub id: Id,
    pub name: String,
    pub saved_at_ms: Option<u64>,
}

#[derive(Debug)]
pub(crate) enum ChooseError<E> {
    Windows(Error),
    /// The displayed document scope or exact version is no longer current.
    Stale,
    Read(E),
}

impl<E: fmt::Display> fmt::Display for ChooseError<E> {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Windows(_) => output.write_str("문서 버전 이력 창을 열 수 없습니다."),
            Self::Stale => output.write_str("문서 또는 버전이 변경됐습니다. 이력을 다시 열어 주세요."),
            Self::Read(error) => write!(output, "문서 버전을 읽을 수 없습니다. {error}"),
        }
    }
}

/// Browses the caller's current document. The callback rechecks the tab's document ID and
/// format after the modal closes. The store independently rechecks the active workspace.
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) fn choose_workspace_version(
    owner: HWND,
    store: &mut WorkspaceStore,
    workspace: WorkspaceId,
    document: &str,
    format: DocumentFormat,
    document_is_current: impl FnOnce() -> bool,
) -> Result<Option<Vec<u8>>, ChooseError<HistoryError>> {
    let history = WorkspaceHistory::open_existing(store, workspace).map_err(ChooseError::Read)?;
    if store.state().active_workspace() != Some(workspace) {
        return Err(ChooseError::Stale);
    }
    let versions = history.as_ref().map(|history| history.versions(document, format))
        .transpose().map_err(ChooseError::Read)?.unwrap_or_default();
    let rows: Vec<_> = versions.into_iter().map(|version| VersionRow {
        id: version.id, name: version.name, saved_at_ms: version.saved_at_ms,
    }).collect();
    choose_version(owner, &rows, |id| {
        if !document_is_current() {
            return Ok(None);
        }
        let history = match WorkspaceHistory::open_existing(store, workspace) {
            Err(HistoryError::MissingWorkspace) => return Ok(None),
            result => result?,
        };
        if store.state().active_workspace() != Some(workspace) {
            return Ok(None);
        }
        let Some(history) = history else { return Ok(None) };
        history.read_version(document, format, id)
    })
}

/// Rows are the current document's ordered history snapshot. On confirmation, `read_current`
/// must recheck the active workspace/document/format and read the exact captured ID.
/// Return `Ok(None)` for a changed scope or missing/replaced version. Cancel never calls it.
pub(crate) fn choose_version<Id, T, E>(
    owner: HWND,
    rows: &[VersionRow<Id>],
    read_current: impl FnOnce(&Id) -> Result<Option<T>, E>,
) -> Result<Option<T>, ChooseError<E>> {
    let Some(choice) = choose_rows(owner, rows, "현재 문서의 버전 이력", Picker::Version, false, false, None)? else { return Ok(None) };
    read_selection(rows, choice.index, read_current).map(Some)
}

pub(crate) enum HistoryComparison {
    Current { name: String, bytes: Vec<u8>, id: VersionId },
    Saved { before: String, after: String, comparison: Box<HistoryVersionComparison> },
    Restore { name: String, id: VersionId },
    OpenCopy { bytes: Vec<u8> },
}

pub(crate) fn choose_workspace_comparison(
    owner: HWND, store: &mut WorkspaceStore, workspace: WorkspaceId, document: &str,
    format: DocumentFormat, file_name: &str, document_is_current: impl Fn() -> bool,
    binding_is_current: impl Fn(&mut WorkspaceStore) -> bool,
) -> Result<Option<HistoryComparison>, ChooseError<HistoryVersionCompareError>> {
    let history_error = |error| ChooseError::Read(HistoryVersionCompareError::History(error));
    store.refresh().map_err(|error| history_error(HistoryError::Workspace(error)))?;
    if store.state().active_workspace() != Some(workspace) {
        return Err(ChooseError::Stale);
    }
    let generation = store.state().revision();
    let current = |store: &mut WorkspaceStore| {
        document_is_current() && store.refresh().is_ok() && store.state().revision() == generation
            && store.state().active_workspace() == Some(workspace)
    };
    let mut notice = None;
    let mut named_only = false;
    let mut oldest_first = false;
    let mut search = String::new();
    let (mut rows, choice, index) = loop {
        let history = WorkspaceHistory::open_existing(store, workspace).map_err(history_error)?;
        let mut rows = history.as_ref().map(|history| display_rows(history, document, format, named_only))
            .transpose().map_err(history_error)?.unwrap_or_default();
        if oldest_first {
            rows.sort_by_key(|row| (row.saved_at_ms.is_none(), row.saved_at_ms));
        }
        let search_status = if search.is_empty() {
            None
        } else {
            let folded = search.to_lowercase();
            rows.retain(|row| row.name.to_lowercase().contains(&folded));
            let visible_search = crate::model_dialog::display_single_line(&search.chars().take(40).collect::<String>());
            Some(format!("이름 검색 ‘{visible_search}’ · {}개", rows.len()))
        };
        let Some(choice) = choose_rows(owner, &rows, "현재 문서의 버전 이력", Picker::Comparison(file_name),
            named_only, oldest_first, notice.or(search_status.as_deref()))? else { return Ok(None) };
        if !current(store) {
            return Err(ChooseError::Stale);
        }
        if choice.command == SEARCH_VERSION {
            let answer = crate::story_dialog::edit_single_line(
                owner, "저장본 이름 찾기", "이름의 일부를 입력하세요. 비우면 검색을 해제합니다.", &search,
            ).map_err(|_| ChooseError::Windows(Error::new(E_FAIL, "저장본 이름 찾기 창을 열 수 없습니다.")))?;
            if !current(store) {
                return Err(ChooseError::Stale);
            }
            if let Some(answer) = answer {
                search = answer.trim().to_owned();
            }
            notice = None;
            continue;
        }
        if choice.command == TOGGLE_VERSION_ORDER {
            oldest_first = !oldest_first;
            notice = None;
            continue;
        }
        if choice.command == TOGGLE_NAMED_VERSIONS {
            named_only = !named_only;
            notice = None;
            continue;
        }
        let index = choice.index.ok_or(ChooseError::Stale)?;
        let remove = choice.command == REMOVE_NAME;
        if !remove && choice.command != LABEL_VERSION {
            break (rows, choice, index);
        }
        let id = &rows[index].id;
        let label = if remove {
            let history = WorkspaceHistory::open_existing(store, workspace).map_err(history_error)?
                .ok_or(ChooseError::Stale)?;
            let names: Vec<_> = history.labeled_versions(document, format).map_err(history_error)?
                .into_iter().filter(|entry| &entry.version.id == id)
                .map(|entry| VersionRow { id: (), name: entry.label, saved_at_ms: None }).collect();
            if names.is_empty() {
                notice = Some("선택한 저장본에 지울 이름이 없습니다.");
                continue;
            }
            choose_rows(owner, &names, "저장본에서 지울 이름 선택", Picker::RemoveName, false, false,
                Some("지울 이름을 선택하세요. 저장본은 유지됩니다."))?
                .and_then(|selection| selection.index)
                .and_then(|index| names.into_iter().nth(index).map(|row| row.name))
        } else {
            label_dialog::prompt(owner).map_err(ChooseError::Windows)?
        };
        let Some(label) = label else {
            notice = None;
            if !current(store) { return Err(ChooseError::Stale); }
            continue;
        };
        let _activation = store.guard_workspace_activation(workspace.get(), generation).map_err(|error| {
            if matches!(error, jueony_editor_native::workspaces::WorkspaceStoreError::StaleState) {
                ChooseError::Stale
            } else {
                history_error(HistoryError::Workspace(error))
            }
        })?;
        if !document_is_current() || !binding_is_current(store) {
            return Err(ChooseError::Stale);
        }
        let history = WorkspaceHistory::open_existing(store, workspace).map_err(history_error)?
            .ok_or(ChooseError::Stale)?;
        let changed = if remove {
            history.remove_label(document, format, id, &label)
        } else {
            history.label_version(document, format, id, &label)
        };
        notice = Some(match changed {
            Ok(()) if remove => "선택한 저장본의 이름을 지웠습니다.",
            Ok(()) => "선택한 저장본에 이름을 붙였습니다.",
            Err(HistoryError::Backend(jueony_document_history_gix::Error::LabelExists)) => "다른 저장본에서 이미 사용하는 이름입니다.",
            Err(HistoryError::Backend(jueony_document_history_gix::Error::InvalidVersion)) => return Err(ChooseError::Stale),
            Err(error) => return Err(history_error(error)),
        });
    };
    if !current(store) {
        return Err(ChooseError::Stale);
    }
    let before: VersionRow<VersionId> = rows.remove(index);
    if choice.command == RESTORE_VERSION {
        if !binding_is_current(store) || !current(store) {
            return Err(ChooseError::Stale);
        }
        return Ok(Some(HistoryComparison::Restore { name: before.name, id: before.id }));
    }
    if choice.command == OPEN_VERSION_COPY {
        let activation = store.guard_workspace_activation(workspace.get(), generation).map_err(|error| {
            if matches!(error, jueony_editor_native::workspaces::WorkspaceStoreError::StaleState) {
                ChooseError::Stale
            } else {
                history_error(HistoryError::Workspace(error))
            }
        })?;
        if !document_is_current() || !binding_is_current(store) {
            return Err(ChooseError::Stale);
        }
        let bytes = WorkspaceHistory::open_existing(store, workspace).map_err(history_error)?
            .ok_or(ChooseError::Stale)?.read_version(document, format, &before.id)
            .map_err(history_error)?.ok_or(ChooseError::Stale)?;
        drop(activation);
        return Ok(Some(HistoryComparison::OpenCopy { bytes }));
    }
    if choice.command != PAIR {
        let history = WorkspaceHistory::open_existing(store, workspace).map_err(history_error)?
            .ok_or(ChooseError::Stale)?;
        if !current(store) {
            return Err(ChooseError::Stale);
        }
        let bytes = history.read_version(document, format, &before.id)
            .map_err(history_error)?.ok_or(ChooseError::Stale)?;
        return Ok(Some(HistoryComparison::Current { name: before.name, bytes, id: before.id }));
    }
    let Some(choice) = choose_rows(owner, &rows, "비교 저장본 선택", Picker::Version, false, false, None)? else { return Ok(None) };
    if !current(store) {
        return Err(ChooseError::Stale);
    }
    let after = rows.remove(choice.index.ok_or(ChooseError::Stale)?);
    let comparison = compare_workspace_versions(store, workspace, document, format, &before.id, &after.id)
        .map_err(ChooseError::Read)?;
    if !current(store) {
        return Err(ChooseError::Stale);
    }
    Ok(Some(HistoryComparison::Saved { before: before.name, after: after.name, comparison: Box::new(comparison) }))
}

fn display_rows(
    history: &WorkspaceHistory, document: &str, format: DocumentFormat, named_only: bool,
) -> Result<Vec<VersionRow<VersionId>>, HistoryError> {
    let labels = history.labeled_versions(document, format)?;
    Ok(history.versions(document, format)?.into_iter().filter_map(|version| {
        let names: Vec<_> = labels.iter().filter(|entry| entry.version.id == version.id)
            .map(|entry| entry.label.as_str()).collect();
        if named_only && names.is_empty() {
            return None;
        }
        let name = if names.is_empty() { version.name } else { names.join(" · ") };
        Some(VersionRow { id: version.id, name, saved_at_ms: version.saved_at_ms })
    }).collect())
}

#[derive(Clone, Copy)]
struct Selection { index: Option<usize>, command: u16 }

#[derive(Clone, Copy)]
enum Picker<'a> { Version, Comparison(&'a str), RemoveName }

fn choose_rows<Id, E>(
    owner: HWND, rows: &[VersionRow<Id>], title: &str, picker: Picker<'_>, named_only: bool, oldest_first: bool, notice: Option<&str>,
) -> Result<Option<Selection>, ChooseError<E>> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    if unsafe { GetWindowThreadProcessId(owner, None) } != unsafe { GetCurrentThreadId() } {
        return Err(ChooseError::Windows(Error::new(E_FAIL, "이력 창 소유자가 올바르지 않습니다.")));
    }
    let labels: Vec<_> = rows.iter().map(|row| match picker {
        Picker::RemoveName => row.name.encode_utf16().chain([0]).collect(),
        _ => row_label(&row.name, row.saved_at_ms),
    }).collect();
    let file_name = match picker { Picker::Comparison(name) => Some(name), _ => None };
    let comparison = file_name.is_some();
    let state = Dialog { labels: &labels, selected: Cell::new(None), comparison, file_name, named_only, oldest_first, notice };
    let controls: &[ControlSpec] = match picker {
        Picker::Version => &CONTROLS,
        Picker::Comparison(_) => &COMPARE_CONTROLS,
        Picker::RemoveName => &REMOVE_NAME_CONTROLS,
    };
    let template = native_template(title, if comparison { 223 } else { 179 }, controls);
    let result = unsafe { run_native_dialog(owner, &template, Some(dialog_proc), &state) }
        .map_err(ChooseError::Windows)?;
    match result {
        result if result == CANCEL as isize => Ok(None),
        result if matches!(result as u16, CHOOSE | PAIR | LABEL_VERSION | RESTORE_VERSION | OPEN_VERSION_COPY | TOGGLE_NAMED_VERSIONS | REMOVE_NAME | TOGGLE_VERSION_ORDER | SEARCH_VERSION) => state.selected.get().map(Some).ok_or(ChooseError::Stale),
        -1 => Err(ChooseError::Windows(Error::from_thread())),
        _ => Err(ChooseError::Windows(Error::new(E_FAIL, "이력 행을 표시하지 못했습니다."))),
    }
}

fn read_selection<Id, T, E>(
    rows: &[VersionRow<Id>], index: Option<usize>,
    read_current: impl FnOnce(&Id) -> Result<Option<T>, E>,
) -> Result<T, ChooseError<E>> {
    let row = index.and_then(|index| rows.get(index)).ok_or(ChooseError::Stale)?;
    read_current(&row.id).map_err(ChooseError::Read)?.ok_or(ChooseError::Stale)
}

struct Dialog<'a> {
    labels: &'a [Vec<u16>],
    selected: Cell<Option<Selection>>,
    comparison: bool,
    file_name: Option<&'a str>,
    named_only: bool,
    oldest_first: bool,
    notice: Option<&'a str>,
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, DIALOG_STATE, parameter.0) };
        let state = unsafe { &*(parameter.0 as *const Dialog<'_>) };
        if populate(window, state).is_err() {
            let _ = unsafe { EndDialog(window, FAILED) };
        }
        return 1;
    }
    if message == WM_CLOSE || message == WM_COMMAND && word.0 == CANCEL as usize {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || !matches!(word.0 as u16, CHOOSE | PAIR | LABEL_VERSION | RESTORE_VERSION | OPEN_VERSION_COPY | TOGGLE_NAMED_VERSIONS | REMOVE_NAME | TOGGLE_VERSION_ORDER | SEARCH_VERSION) || word.0 >> 16 != 0 {
        return 0;
    }
    let state = unsafe { GetWindowLongPtrW(window, DIALOG_STATE) };
    let Some(state) = (unsafe { (state as *const Dialog<'_>).as_ref() }) else { return 0 };
    let command = word.0 as u16;
    if (command != CHOOSE && !state.comparison) || (command == PAIR && state.labels.len() < 2) {
        return 1;
    }
    if matches!(command, TOGGLE_NAMED_VERSIONS | TOGGLE_VERSION_ORDER | SEARCH_VERSION) {
        state.selected.set(Some(Selection { index: None, command }));
        let _ = unsafe { EndDialog(window, word.0 as isize) };
        return 1;
    }
    let index = control(window, ROWS).ok().and_then(|list| {
        let result = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) };
        usize::try_from(result.0).ok().filter(|index| *index < state.labels.len())
    });
    if let Some(index) = index {
        state.selected.set(Some(Selection { index: Some(index), command }));
        let _ = unsafe { EndDialog(window, word.0 as isize) };
    } else if !state.labels.is_empty() {
        let _ = unsafe { SetDlgItemTextW(window, STATUS as i32, windows::core::w!("버전을 선택하세요.")) };
    }
    1
}

fn populate(window: HWND, state: &Dialog<'_>) -> windows::core::Result<()> {
    if let Some(name) = state.file_name {
        let name = crate::model_dialog::display_single_line(name);
        super::set_text(window, CURRENT_FILE, &format!("현재 파일 · {name}"))?;
    }
    let list = control(window, ROWS)?;
    for (index, label) in state.labels.iter().enumerate() {
        let row = unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) };
        if usize::try_from(row.0) != Ok(index) {
            return Err(Error::new(E_FAIL, "이력 목록에 행을 추가하지 못했습니다."));
        }
    }
    if state.oldest_first {
        super::set_text(window, TOGGLE_VERSION_ORDER, "최신 저장본부터")?;
    }
    if state.named_only {
        super::set_text(window, TOGGLE_NAMED_VERSIONS, "전체 저장본 보기")?;
    }
    if let Some(notice) = state.notice {
        super::set_text(window, STATUS, notice)?;
    } else if state.named_only {
        let text = if state.labels.is_empty() {
            "이름을 붙인 저장본이 없습니다.".to_owned()
        } else {
            format!("이름을 붙인 저장본 {}개 · {}", state.labels.len(), if state.oldest_first { "오래된순" } else { "최신순" })
        };
        super::set_text(window, STATUS, &text)?;
    } else if state.labels.is_empty() {
        unsafe { SetDlgItemTextW(window, STATUS as i32, windows::core::w!("저장된 버전이 없습니다."))? };
    } else if state.comparison {
        unsafe { SetDlgItemTextW(window, STATUS as i32,
            windows::core::w!("두 저장본을 비교하려면 먼저 기준 저장본을 선택하세요."))? };
    }
    if state.comparison && state.labels.len() < 2 {
        use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
        let _ = unsafe { EnableWindow(control(window, PAIR)?, false) };
        if state.labels.is_empty() {
            let _ = unsafe { EnableWindow(control(window, LABEL_VERSION)?, false) };
            let _ = unsafe { EnableWindow(control(window, RESTORE_VERSION)?, false) };
            let _ = unsafe { EnableWindow(control(window, OPEN_VERSION_COPY)?, false) };
            let _ = unsafe { EnableWindow(control(window, REMOVE_NAME)?, false) };
        }
    }
    Ok(())
}

fn row_label(name: &str, saved_at_ms: Option<u64>) -> Vec<u16> {
    let date = saved_at_ms.map_or_else(|| "저장 시각 없음".into(), |millis| {
        format_utc(millis).unwrap_or_else(|| "저장 시각을 표시할 수 없음".into())
    });
    let name: String = name.chars().map(|ch| if ch.is_control() { '\u{fffd}' } else { ch }).collect();
    format!("{date}    {name}").encode_utf16().chain([0]).collect()
}

fn format_utc(millis: u64) -> Option<String> {
    windows::core::link!("kernel32.dll" "system" fn FileTimeToSystemTime(
        file_time: *const FILETIME, system_time: *mut SYSTEMTIME
    ) -> windows::core::BOOL);
    let ticks = millis.checked_mul(10_000)?.checked_add(116_444_736_000_000_000)?;
    let file_time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut date = SYSTEMTIME::default();
    if !unsafe { FileTimeToSystemTime(&file_time, &mut date) }.as_bool() {
        return None;
    }
    Some(format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} UTC",
        date.wYear, date.wMonth, date.wDay, date.wHour, date.wMinute, date.wSecond, date.wMilliseconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_labels_keep_exact_format_and_reject_stale_scope() {
        let rows = [
            VersionRow { id: ("alpha", "HWP", 7), name: "저장".into(), saved_at_ms: Some(0) },
            VersionRow { id: ("alpha", "HWPX", 8), name: "저장".into(), saved_at_ms: Some(0) },
        ];
        for (index, row) in rows.iter().enumerate() {
            let current = |id: &_| Ok::<_, ()>((*id == row.id).then_some(row.id.1));
            assert_eq!(read_selection(&rows, Some(index), current).unwrap(), row.id.1);
            assert!(matches!(read_selection(&rows, Some(1 - index), current), Err(ChooseError::Stale)));
            assert!(matches!(read_selection(&rows, Some(index), |_| Ok::<_, ()>(None::<()>)), Err(ChooseError::Stale)));
        }
        assert!(matches!(read_selection(&rows, Some(2), |_| -> Result<Option<()>, ()> {
            panic!("unknown row must never reach the reader")
        }), Err(ChooseError::Stale)));
        assert!(matches!(read_selection(&rows, Some(0), |_| Err::<Option<()>, _>("I/O")), Err(ChooseError::Read("I/O"))));
    }

    #[test]
    fn labels_show_utc_or_legacy_unknown_time() {
        assert_eq!(format_utc(123).as_deref(), Some("1970-01-01 00:00:00.123 UTC"));
        assert_eq!(format_utc(u64::MAX), None);
        let label = row_label("버전\0이름", None);
        assert_eq!(String::from_utf16_lossy(&label[..label.len() - 1]), "저장 시각 없음    버전�이름");
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "document_history_dialog_test.rs"]
mod git_hwnd_test;
