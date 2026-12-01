use jueony_editor_native::view_preferences::AutoRecoverySchedule;
use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::EM_SETLIMITTEXT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, PCWSTR, Result, w};

pub(super) const TITLE: &str = "자동 복구 저장 설정";
pub(super) const ENABLED: i32 = 610;
pub(super) const ENABLED_LABEL: &str = "자동 복구본 저장 사용";
pub(super) const PERIODIC: i32 = 611;
pub(super) const MINUTES: i32 = 612;
pub(super) const IDLE: i32 = 613;
pub(super) const SECONDS: i32 = 614;
pub(super) const STATUS: i32 = 615;
pub(super) const RESET: i32 = 616;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const FAILED: isize = 3;

struct DialogState {
    schedule: AutoRecoverySchedule,
    needs_repair: bool,
}

pub(super) fn choose(owner: HWND, current: AutoRecoverySchedule, needs_repair: bool) -> Result<Option<AutoRecoverySchedule>> {
    let mut state = DialogState { schedule: current, needs_repair };
    let template = template();
    let module = unsafe { GetModuleHandleW(None)? };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog_proc), LPARAM((&mut state as *mut DialogState) as isize))
    };
    match result {
        response if response == IDOK.0 as isize => Ok(Some(state.schedule)),
        response if response == IDCANCEL.0 as isize => Ok(None),
        FAILED => Err(Error::from_hresult(E_FAIL)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(hwnd, STATE, data.0) };
        if !unsafe { (data.0 as *const DialogState).as_ref() }
            .is_some_and(|state| {
                initialize(hwnd, state.schedule).is_ok()
                    && (!state.needs_repair || unsafe {
                        SetDlgItemTextW(hwnd, STATUS, w!("잘못된 설정을 발견했습니다. 확인하면 이 값으로 바꿉니다."))
                    }.is_ok())
            })
        {
            let _ = unsafe { EndDialog(hwnd, FAILED) };
        }
        return 1;
    }
    if message == WM_CLOSE || (message == WM_COMMAND && word.0 == IDCANCEL.0 as usize) {
        let _ = unsafe { EndDialog(hwnd, IDCANCEL.0 as isize) };
        return 1;
    }
    if message == WM_COMMAND && word.0 == RESET as usize {
        if initialize(hwnd, AutoRecoverySchedule::DEFAULT).is_err()
            || unsafe { SetDlgItemTextW(hwnd, STATUS, w!("확인하면 기본값인 유휴 3초 자동 저장을 적용합니다.")) }.is_err()
        {
            let _ = unsafe { EndDialog(hwnd, FAILED) };
        }
        return 1;
    }
    if message != WM_COMMAND || word.0 != IDOK.0 as usize {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, STATE) } as *mut DialogState;
    let Some(state) = (unsafe { pointer.as_mut() }) else {
        let _ = unsafe { EndDialog(hwnd, FAILED) };
        return 1;
    };
    if let Some(selected) = read_schedule(hwnd) {
        state.schedule = selected;
        let _ = unsafe { EndDialog(hwnd, IDOK.0 as isize) };
    } else {
        let _ = unsafe { SetDlgItemTextW(hwnd, STATUS, w!("저장 방식 하나 이상을 선택하세요. 주기는 1~120분, 유휴 시간은 3초 또는 5~600초입니다.")) };
    }
    1
}

fn initialize(window: HWND, schedule: AutoRecoverySchedule) -> Result<()> {
    for (id, checked) in [(ENABLED, schedule.enabled()), (PERIODIC, schedule.periodic_minutes().is_some()),
        (IDLE, schedule.idle_seconds().is_some())]
    {
        let button = unsafe { GetDlgItem(Some(window), id)? };
        unsafe { SendMessageW(button, BM_SETCHECK, Some(WPARAM(usize::from(checked))), None) };
    }
    for (id, value) in [(MINUTES, schedule.periodic_minutes().unwrap_or(10)), (SECONDS, schedule.idle_seconds().unwrap_or(10))] {
        let edit = unsafe { GetDlgItem(Some(window), id)? };
        let units: Vec<_> = value.to_string().encode_utf16().chain([0]).collect();
        unsafe {
            SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(3)), None);
            SetDlgItemTextW(window, id, PCWSTR(units.as_ptr()))?;
        }
    }
    Ok(())
}

fn read_schedule(window: HWND) -> Option<AutoRecoverySchedule> {
    let checked = |id| match unsafe { SendMessageW(GetDlgItem(Some(window), id).ok()?, BM_GETCHECK, None, None) }.0 {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let number = |checking, field| {
        if !checked(checking)? { return Some(None); }
        let edit = unsafe { GetDlgItem(Some(window), field) }.ok()?;
        // Read one extra character so a programmatic edit cannot turn a longer value into a valid prefix.
        let mut units = [0u16; 5];
        let length = usize::try_from(unsafe { GetWindowTextW(edit, &mut units) }).ok()?;
        if length > 3 { return None; }
        let value = String::from_utf16(units.get(..length)?).ok()?.parse().ok()?;
        Some(Some(value))
    };
    AutoRecoverySchedule::new(checked(ENABLED)?, number(PERIODIC, MINUTES)?, number(IDLE, SECONDS)?)
}

fn template() -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const EDIT: u16 = 0x81;
    const STATIC: u16 = 0x82;
    const CHECK: u32 = WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32;
    const NUMBER: u32 = WS_TABSTOP.0 | WS_BORDER.0 | (ES_NUMBER | ES_AUTOHSCROLL) as u32;
    let fields = [
        (ENABLED as u16, BUTTON, [10, 10, 220, 15], CHECK, ENABLED_LABEL),
        (PERIODIC as u16, BUTTON, [10, 35, 151, 15], CHECK, "일정 간격으로 초안 저장"),
        (MINUTES as u16, EDIT, [169, 35, 49, 15], NUMBER, ""),
        (u16::MAX, STATIC, [225, 37, 20, 12], 0, "분"),
        (IDLE as u16, BUTTON, [10, 55, 151, 15], CHECK, "입력이 없을 때 초안 저장"),
        (SECONDS as u16, EDIT, [169, 55, 49, 15], NUMBER, ""),
        (u16::MAX, STATIC, [225, 57, 20, 12], 0, "초"),
        (STATUS as u16, STATIC, [10, 79, 235, 26], 0, "이 창과 이후 실행에 적용됩니다."),
        (RESET as u16, BUTTON, [10, 110, 87, 16], WS_TABSTOP.0, "기본값 복원"),
        (IDOK.0 as u16, BUTTON, [127, 110, 53, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "확인"),
        (IDCANCEL.0 as u16, BUTTON, [188, 110, 53, 16], WS_TABSTOP.0, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 255, 136, 0, 0];
    units.extend(TITLE.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in fields {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}
