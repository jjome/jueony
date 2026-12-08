//! Hangul 2024's 개인 정보 바꾸기 dialog: which personal details to look for, the mask to put in
//! their place, and 찾기 / 바꾸기 / 모두 바꾸기 acting on the document while it stays open.

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field, off};
use crate::privacy::Kind as Detail;

const CLOSE: u16 = IDCANCEL.0 as u16;
const FIND: u16 = 2300;
const REPLACE: u16 = 2301;
const REPLACE_ALL: u16 = 2302;
const OTHER_CHECK: u16 = 2320;
const CUSTOM_CHECK: u16 = 2319;
const CUSTOM_SET: u16 = 2322;
const OTHER_TEXT: u16 = 2321;
const MASK_FIRST: u16 = 2330;
const MASK_CUSTOM: u16 = 2333;
const MASK_TEXT: u16 = 2334;
const STATUS: u16 = 2340;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// The check box ID of each detail kind.
const DETAIL_IDS: [(u16, Detail); 9] = [
    (2318, Detail::Address),
    (2310, Detail::Phone), (2311, Detail::Email), (2312, Detail::Ip), (2313, Detail::Birth),
    (2314, Detail::Resident), (2315, Detail::Foreigner), (2316, Detail::Card), (2317, Detail::Account),
];

static LAYOUT: Layout = Layout { width: 488, height: 418, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 27] = [
    c(FIND, Kind::DefaultButton, [384, 14, 92, 26], "찾기(&F)"),
    c(REPLACE, Kind::Button, [384, 46, 92, 26], "바꾸기(&R)"),
    c(REPLACE_ALL, Kind::Button, [384, 78, 92, 26], "모두 바꾸기(&A)"),
    c(CLOSE, Kind::Button, [384, 110, 92, 26], "닫기"),
    c(0, Kind::Section, [16, 14, 356, 16], "개인 정보 선택 사항"),
    c(2310, Kind::Check, [28, 40, 116, 20], "전화번호"),
    c(2311, Kind::Check, [28, 64, 116, 20], "전자 우편"),
    c(2312, Kind::Check, [28, 88, 116, 20], "IP 주소"),
    c(2313, Kind::Check, [28, 112, 116, 20], "생년월일"),
    c(2314, Kind::Check, [28, 136, 116, 20], "주민등록번호"),
    c(2315, Kind::Check, [28, 160, 116, 20], "외국인등록번호"),
    c(2316, Kind::Check, [160, 40, 120, 20], "신용카드 번호"),
    c(2318, Kind::Check, [160, 64, 120, 20], "주소"),
    c(2317, Kind::Check, [160, 88, 120, 20], "계좌 번호"),
    c(CUSTOM_CHECK, Kind::Check, [160, 112, 120, 20], "사용자 정의"),
    c(OTHER_CHECK, Kind::Check, [160, 136, 56, 20], "기타"),
    field(OTHER_TEXT, [222, 137, 146, 18], ""),
    c(CUSTOM_SET, Kind::Button, [28, 192, 120, 24], "사용자 정의 설정..."),
    off(0, Kind::Button, [156, 192, 120, 24], "표시 형식 선택..."),
    c(0, Kind::Section, [16, 230, 356, 16], "바꿀 문자 선택"),
    c(MASK_FIRST, Kind::Radio, [28, 254, 120, 20], "******"),
    c(MASK_FIRST + 1, Kind::Radio, [28, 278, 120, 20], "~~~~~~"),
    c(MASK_FIRST + 2, Kind::Radio, [28, 302, 120, 20], "XXXXXX"),
    c(MASK_CUSTOM, Kind::Radio, [28, 326, 130, 20], "사용자 정의 문자"),
    field(MASK_TEXT, [164, 327, 36, 18], ""),
    c(STATUS, Kind::Status, [210, 326, 266, 20], ""),
    c(0, Kind::Status, [16, 360, 460, 40],
        "[개인 정보 바꾸기]를 이용하여 다른 문자로 바꾼 정보는 문서를 저장하거나 닫으면 원래의 정보로 되돌릴 수 없습니다."),
];

static PROTECT_LAYOUT: Layout = Layout { width: 488, height: 418, controls: &PROTECT_CONTROLS, decor: &[] };

static PROTECT_CONTROLS: [Control; 27] = [
    c(FIND, Kind::DefaultButton, [384, 14, 92, 26], "찾기(&F)"),
    c(REPLACE, Kind::Button, [384, 46, 92, 26], "보호하기(&H)"),
    c(REPLACE_ALL, Kind::Button, [384, 78, 92, 26], "모두 보호(&A)"),
    c(CLOSE, Kind::Button, [384, 110, 92, 26], "닫기"),
    c(0, Kind::Section, [16, 14, 356, 16], "개인 정보 선택 사항"),
    c(2310, Kind::Check, [28, 40, 116, 20], "전화번호"),
    c(2311, Kind::Check, [28, 64, 116, 20], "전자 우편"),
    c(2312, Kind::Check, [28, 88, 116, 20], "IP 주소"),
    c(2313, Kind::Check, [28, 112, 116, 20], "생년월일"),
    c(2314, Kind::Check, [28, 136, 116, 20], "주민등록번호"),
    c(2315, Kind::Check, [28, 160, 116, 20], "외국인등록번호"),
    c(2316, Kind::Check, [160, 40, 120, 20], "신용카드 번호"),
    c(2318, Kind::Check, [160, 64, 120, 20], "주소"),
    c(2317, Kind::Check, [160, 88, 120, 20], "계좌 번호"),
    c(CUSTOM_CHECK, Kind::Check, [160, 112, 120, 20], "사용자 정의"),
    c(OTHER_CHECK, Kind::Check, [160, 136, 56, 20], "기타"),
    field(OTHER_TEXT, [222, 137, 146, 18], ""),
    c(CUSTOM_SET, Kind::Button, [28, 192, 120, 24], "사용자 정의 설정..."),
    off(0, Kind::Button, [156, 192, 120, 24], "표시 형식 선택..."),
    c(0, Kind::Section, [16, 230, 356, 16], "보호 문자 선택"),
    c(MASK_FIRST, Kind::Radio, [28, 254, 120, 20], "******"),
    c(MASK_FIRST + 1, Kind::Radio, [28, 278, 120, 20], "~~~~~~"),
    c(MASK_FIRST + 2, Kind::Radio, [28, 302, 120, 20], "XXXXXX"),
    c(MASK_CUSTOM, Kind::Radio, [28, 326, 130, 20], "사용자 정의 문자"),
    field(MASK_TEXT, [164, 327, 36, 18], ""),
    c(STATUS, Kind::Status, [210, 326, 266, 20], ""),
    c(0, Kind::Status, [16, 360, 460, 40],
        "보호한 정보는 이 문서를 연 동안 [개인 정보 보호 해제]로 되돌릴 수 있으며, 문서를 저장하고 닫으면 되돌릴 수 없습니다."),
];

/// What a button asks the document to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Find,
    Replace,
    ReplaceAll,
}

/// The dialog's settings when a button is pressed.
pub(crate) struct Request {
    pub(crate) action: Action,
    pub(crate) kinds: Vec<Detail>,
    pub(crate) other: Option<String>,
    pub(crate) mask: char,
    /// The dialog, as the owner of any prompt the action needs.
    pub(crate) window: HWND,
}

struct State<'a> {
    act: &'a dyn Fn(&Request) -> String,
    layout: &'static Layout,
}

/// Shows 개인 정보 바꾸기, or 개인 정보 보호하기 when `protect`; `act` carries out each button and
/// returns the line to show.
pub(crate) fn run_privacy(owner: HWND, protect: bool, act: &dyn Fn(&Request) -> String) {
    let layout: &'static Layout = if protect { &PROTECT_LAYOUT } else { &LAYOUT };
    let state = State { act, layout };
    let template = hd::template(if protect { "개인 정보 보호하기" } else { "개인 정보 바꾸기" }, layout);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State<'_>) as isize),
        )
    };
}

fn state(window: HWND) -> Option<&'static State<'static>> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State<'static>).as_ref() }
}

fn checked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_status(window: HWND, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(STATUS)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn request(window: HWND, action: Action) -> Result<Request, &'static str> {
    let kinds: Vec<Detail> = DETAIL_IDS.iter().filter(|(id, _)| checked(window, *id)).map(|(_, kind)| *kind).collect();
    let other = checked(window, OTHER_CHECK).then(|| text(window, OTHER_TEXT)).filter(|other| !other.trim().is_empty());
    let custom = checked(window, CUSTOM_CHECK);
    if custom && crate::privacy::custom_words().is_empty() {
        return Err("사용자 정의 설정에서 찾을 낱말을 먼저 적으세요.");
    }
    crate::privacy::use_custom_words(custom);
    if kinds.is_empty() && other.is_none() && !custom {
        return Err("찾을 개인 정보를 하나 이상 고르세요.");
    }
    let mask = match (MASK_FIRST..=MASK_CUSTOM).position(|id| checked(window, id)) {
        Some(1) => '~',
        Some(2) => 'X',
        Some(3) => text(window, MASK_TEXT).chars().next().ok_or("사용자 정의 문자를 적으세요.")?,
        _ => '*',
    };
    Ok(Request { action, kinds, other, mask, window })
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        let layout = unsafe { (parameter.0 as *const State<'static>).as_ref() }.map_or(&LAYOUT, |state| state.layout);
        hd::place(window, owner, layout);
        let _ = unsafe { CheckRadioButton(window, i32::from(MASK_FIRST), i32::from(MASK_CUSTOM), i32::from(MASK_FIRST)) };
        // Hangul starts with 기타 checked and its box ready for text.
        let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(OTHER_CHECK), BST_CHECKED) };
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CLOSE as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let action = match (word.0 as u16, (word.0 >> 16) as u16) {
        (CLOSE, 0) => {
            let _ = unsafe { EndDialog(window, CLOSE as isize) };
            return 1;
        }
        (CUSTOM_SET, 0) => {
            let current = crate::privacy::custom_words().join(", ");
            let label = "찾을 낱말을 쉼표로 구분해 적으세요. 이 낱말은 프로그램을 닫으면 지워집니다.";
            if let Ok(Some(list)) = crate::story_dialog::edit_single_line(window, "사용자 정의 설정", label, &current) {
                crate::privacy::set_custom_words(&list);
                let count = crate::privacy::custom_words().len();
                let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(CUSTOM_CHECK), if count > 0 { BST_CHECKED } else { Default::default() }) };
                set_status(window, &format!("사용자 정의 낱말 {count}개를 정했습니다."));
            }
            return 1;
        }
        (FIND, 0) => Action::Find,
        (REPLACE, 0) => Action::Replace,
        (REPLACE_ALL, 0) => Action::ReplaceAll,
        _ => return 0,
    };
    match request(window, action) {
        Ok(request) => set_status(window, &(state.act)(&request)),
        Err(message) => set_status(window, message),
    }
    1
}
