//! 양식 개체 속성: every value of a chosen form object, for one or several of them at once. What
//! the kind of object does not have stays greyed. Also 양식 글자 모양's font chooser.

use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::LOGFONTW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    CC_FULLOPEN, CC_RGBINIT, CF_EFFECTS, CF_INITTOLOGFONTSTRUCT, CF_SCREENFONTS, CHOOSECOLORW, CHOOSEFONTW, ChooseColorW, ChooseFontW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowTextLengthW, GetWindowTextW, IDCANCEL,
    IDOK, SendMessageW, SetWindowTextW, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};
use jueony_editor_native::annotations::{FormData, FormFont};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const NAMES: [&str; 7] = ["명령 단추", "선택 상자", "콤보 상자", "라디오 단추", "입력 상자", "목록 상자", "스크롤 막대"];

const TEXT: u16 = 4010;
const COLOUR: u16 = 4040;
const CHECK: u16 = 4050;
const COMBO: u16 = 4070;
const ITEMS: u16 = 4080;

/// A typed value: its label, the HWP name it is kept under (or a field of [`FormData`] in
/// lower case) and the kinds of object it belongs to.
const TEXTS: [(&str, &str, &[u8]); 18] = [
    ("이름", "name", &[0, 1, 2, 3, 4, 5, 6]), ("캡션", "caption", &[0, 1, 3]), ("글", "text", &[2, 4, 5]),
    ("그룹 이름", "GroupName", &[0, 1, 2, 3, 4, 5, 6]), ("라디오 그룹", "RadioGroupName", &[3]),
    ("너비", "width", &[0, 1, 2, 3, 4, 5, 6]), ("높이", "height", &[0, 1, 2, 3, 4, 5, 6]), ("탭 순서", "TabOrder", &[0, 1, 2, 3, 4, 5, 6]),
    ("보이는 줄 수", "ListBoxRows", &[2]), ("목록 너비", "ListBoxWidth", &[2]), ("암호 문자", "PasswordChar", &[4]),
    ("최대 글자 수", "MaxLength", &[4]), ("최솟값", "Min", &[6]), ("최댓값", "Max", &[6]), ("작은 이동", "SmallChange", &[6]),
    ("큰 이동", "LargeChange", &[6]), ("쪽 크기", "Page", &[6]), ("값", "value", &[6]),
];

const CHECKS: [(&str, &str, i32, &[u8]); 11] = [
    ("사용함", "enabled", 1, &[0, 1, 2, 3, 4, 5, 6]), ("인쇄함", "Printable", 1, &[0, 1, 2, 3, 4, 5, 6]),
    ("탭으로 이동", "TabStop", 1, &[0, 1, 2, 3, 4, 5, 6]), ("편집 가능", "Editable", 1, &[0, 1, 2, 3, 4, 5, 6]),
    ("테두리 그리기", "DrawFrame", 1, &[0, 1, 2, 3, 4, 5, 6]), ("세 가지 상태", "TriState", 0, &[1, 3]),
    ("배경 투명", "Transparent", 0, &[1, 3]), ("직접 입력 허용", "EditEnable", 1, &[2]), ("여러 줄", "MultiLine", 0, &[4]),
    ("읽기 전용", "ReadOnly", 0, &[4]), ("숫자만 입력", "Number", 0, &[4]),
];

const COMBOS: [(&str, &str, &[&str], &[u8]); 4] = [
    ("상태", "value", &["해제", "선택", "중간"], &[1, 3]), ("글자 정렬", "AlignText", &["왼쪽", "가운데", "오른쪽"], &[4]),
    ("스크롤 막대", "ScrollBars", &["없음", "세로", "가로", "모두"], &[4]), ("방향", "Type", &["세로", "가로"], &[6]),
];

static LAYOUT: Layout = Layout { width: 640, height: 516, controls: &CONTROLS, decor: &[] };

const fn rows() -> [Control; 79] {
    let mut all = [c(0, Kind::Label, [0, 0, 0, 0], ""); 79];
    all[0] = c(SET, Kind::DefaultButton, [548, 11, 80, 28], "설정(&D)");
    all[1] = c(CANCEL, Kind::Button, [548, 45, 80, 28], "취소");
    all[2] = c(0, Kind::Section, [16, 14, 250, 16], "값");
    let mut at = 3;
    let mut index = 0;
    while index < TEXTS.len() {
        let top = 38 + index as i32 * 26;
        all[at] = c(0, Kind::Label, [24, top, 84, 20], TEXTS[index].0);
        all[at + 1] = field(TEXT + index as u16, [112, top + 1, 144, 18], if index == 5 || index == 6 { "mm" } else { "" });
        at += 2;
        index += 1;
    }
    all[at] = c(0, Kind::Section, [280, 14, 250, 16], "모양과 동작");
    at += 1;
    index = 0;
    while index < 2 {
        let top = 38 + index as i32 * 26;
        all[at] = c(0, Kind::Label, [288, top, 84, 20], if index == 0 { "글자 색" } else { "배경 색" });
        all[at + 1] = field(COLOUR + index as u16, [376, top + 1, 84, 18], "");
        all[at + 2] = c(COLOUR + 2 + index as u16, Kind::Button, [468, top - 1, 56, 23], "고르기");
        at += 3;
        index += 1;
    }
    index = 0;
    while index < COMBOS.len() {
        let top = 92 + index as i32 * 27;
        all[at] = c(0, Kind::Label, [288, top + 2, 84, 20], COMBOS[index].0);
        all[at + 1] = c(COMBO + index as u16, Kind::Combo, [376, top, 148, 23], "");
        at += 2;
        index += 1;
    }
    index = 0;
    while index < CHECKS.len() {
        let left = 288 + (index as i32 % 2) * 122;
        all[at] = c(CHECK + index as u16, Kind::Check, [left, 204 + (index as i32 / 2) * 24, 118, 20], CHECKS[index].0);
        at += 1;
        index += 1;
    }
    all[at] = c(0, Kind::Section, [280, 354, 250, 16], "목록 항목 (한 줄에 하나)");
    all[at + 1] = c(ITEMS, Kind::TextArea, [288, 378, 236, 124], "");
    all
}

static CONTROLS: [Control; 79] = rows();

thread_local! {
    static SHOWN: RefCell<Option<FormData>> = const { RefCell::new(None) };
    static CHANGED: RefCell<Option<FormData>> = const { RefCell::new(None) };
}

/// 양식 개체 속성 opened on `form`; what 설정 took, or none.
pub(crate) fn edit(owner: HWND, form: &FormData) -> Option<FormData> {
    SHOWN.set(Some(form.clone()));
    CHANGED.set(None);
    let template = hd::template(&format!("양식 개체 속성 - {}", NAMES[usize::from(form.kind.min(6))]), &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(0),
        )
    };
    CHANGED.take()
}

/// `one` with the changes from `before` to `after`, for the other objects chosen with it: their
/// names, texts and values stay.
pub(crate) fn with_same_changes(one: &FormData, before: &FormData, after: &FormData) -> FormData {
    let mut form = one.clone();
    macro_rules! carry { ($($name:ident),*) => { $(if before.$name != after.$name { form.$name.clone_from(&after.$name); })* } }
    carry!(width, height, fore, back, enabled);
    if one.kind == before.kind {
        carry!(caption, items);
    }
    for (key, value) in &after.properties {
        if key != "TabOrder" && before.property(key) != Some(value) {
            form.set_property(key, value);
        }
    }
    form
}

fn item(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = item(window, id) {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn text_of(window: HWND, id: u16) -> String {
    let Some(control) = item(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn colour_text(value: u32) -> String {
    format!("#{:02X}{:02X}{:02X}", value & 0xff, value >> 8 & 0xff, value >> 16 & 0xff)
}

fn colour_of(text: &str) -> Option<u32> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some((value & 0xff) << 16 | (value & 0xff00) | value >> 16)
}

fn fill(window: HWND, form: &FormData) {
    let enable = |id: u16, on: bool| {
        if let Some(control) = item(window, id) {
            let _ = unsafe { EnableWindow(control, on) };
        }
    };
    for (index, (_, key, kinds)) in TEXTS.iter().enumerate() {
        let id = TEXT + index as u16;
        let mm = |length: u32| format!("{:.2}", f64::from(length) * 25.4 / 7200.0);
        let text = match *key {
            "name" => form.name.clone(),
            "caption" => form.caption.clone(),
            "text" => form.text.replace('\n', "\r\n"),
            "width" => mm(form.width),
            "height" => mm(form.height),
            "value" => form.value.to_string(),
            key => form.property(key).unwrap_or_default().to_owned(),
        };
        enable(id, kinds.contains(&form.kind));
        set_text(window, id, if kinds.contains(&form.kind) { &text } else { "" });
    }
    set_text(window, COLOUR, &colour_text(form.fore));
    set_text(window, COLOUR + 1, &colour_text(form.back));
    for (index, (_, key, default, kinds)) in CHECKS.iter().enumerate() {
        let id = CHECK + index as u16;
        let on = match *key {
            "enabled" => form.enabled,
            // BackStyle is 1 for 불투명.
            "Transparent" => form.number("BackStyle", 1) == 0,
            key => form.number(key, *default) != 0,
        };
        enable(id, kinds.contains(&form.kind));
        if let Some(control) = item(window, id) {
            unsafe { SendMessageW(control, BM_SETCHECK, Some(WPARAM(usize::from(on && kinds.contains(&form.kind)))), Some(LPARAM(0))) };
        }
    }
    for (index, (_, key, choices, kinds)) in COMBOS.iter().enumerate() {
        let id = COMBO + index as u16;
        let chosen = match *key {
            "value" => form.value,
            "ScrollBars" => match form.property(key) {
                Some("VERTICAL") => 1,
                Some("HORIZONTAL") => 2,
                Some("BOTH") => 3,
                _ => form.number(key, 0),
            },
            key => form.number(key, 0),
        };
        hd::fill_combo(window, id, choices, usize::try_from(chosen).unwrap_or(0).min(choices.len() - 1));
        enable(id, kinds.contains(&form.kind));
    }
    let list = matches!(form.kind, 2 | 5);
    enable(ITEMS, list);
    let lines: Vec<String> = form.items.iter().filter(|(value, shown)| !value.is_empty() || !shown.is_empty())
        .map(|(value, shown)| if shown.is_empty() || shown == value { value.clone() } else { format!("{shown}={value}") }).collect();
    set_text(window, ITEMS, &if list { lines.join("\r\n") } else { String::new() });
}

fn read(window: HWND, form: &mut FormData) -> Result<(), &'static str> {
    for (index, (_, key, kinds)) in TEXTS.iter().enumerate() {
        if !kinds.contains(&form.kind) {
            continue;
        }
        let text = text_of(window, TEXT + index as u16);
        let length = || text.trim().parse::<f64>().ok().filter(|mm| mm.is_finite() && (1.0..=1000.0).contains(mm))
            .map(|mm| (mm * 7200.0 / 25.4).round() as u32).ok_or("너비와 높이는 1mm에서 1000mm 사이로 입력하세요.");
        match *key {
            "name" if text.trim().is_empty() => return Err("이름을 입력하세요."),
            "name" => text.trim().clone_into(&mut form.name),
            "caption" => form.caption = text,
            "text" => form.text = text.replace("\r\n", "\n"),
            "width" => {
                // The shown two decimals keep the stored length when nothing was typed.
                if text != format!("{:.2}", f64::from(form.width) * 25.4 / 7200.0) { form.width = length()?; }
            }
            "height" => {
                if text != format!("{:.2}", f64::from(form.height) * 25.4 / 7200.0) { form.height = length()?; }
            }
            "value" => form.value = text.trim().parse().map_err(|_| "값은 정수로 입력하세요.")?,
            "GroupName" | "RadioGroupName" | "PasswordChar" => form.set_property(key, &text),
            key if text.trim().is_empty() && form.property(key).is_none() => {}
            key => {
                let number: i64 = text.trim().parse().map_err(|_| "숫자 칸에는 정수를 입력하세요.")?;
                form.set_property(key, &number.clamp(i64::from(i32::MIN), i64::from(i32::MAX)).to_string());
            }
        }
    }
    form.fore = colour_of(&text_of(window, COLOUR)).ok_or("색은 #RRGGBB로 입력하세요.")?;
    form.back = colour_of(&text_of(window, COLOUR + 1)).ok_or("색은 #RRGGBB로 입력하세요.")?;
    for (index, (_, key, default, kinds)) in CHECKS.iter().enumerate() {
        if !kinds.contains(&form.kind) {
            continue;
        }
        let on = item(window, CHECK + index as u16).is_some_and(|control| unsafe { SendMessageW(control, BM_GETCHECK, None, None) }.0 == 1);
        match *key {
            "enabled" => form.enabled = on,
            "Transparent" => {
                if (form.number("BackStyle", 1) == 0) != on { form.set_property("BackStyle", if on { "0" } else { "1" }); }
            }
            key => {
                if (form.number(key, *default) != 0) != on { form.set_property(key, if on { "1" } else { "0" }); }
            }
        }
    }
    for (index, (_, key, _, kinds)) in COMBOS.iter().enumerate() {
        if !kinds.contains(&form.kind) {
            continue;
        }
        let Some(chosen) = hd::combo_selection(window, COMBO + index as u16) else { continue };
        match *key {
            "value" => form.value = chosen as i32,
            key => form.set_property(key, &chosen.to_string()),
        }
    }
    if matches!(form.kind, 2 | 5) {
        form.items = text_of(window, ITEMS).lines().map(str::trim).filter(|line| !line.is_empty()).map(|line| {
            line.split_once('=').map_or((line.to_owned(), String::new()), |(shown, value)| (value.trim().to_owned(), shown.trim().to_owned()))
        }).collect();
    }
    Ok(())
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        SHOWN.with_borrow(|form| if let Some(form) = form { fill(window, form) });
        return 1;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND || (word.0 >> 16) as u16 != 0 {
        return 0;
    }
    let id = word.0 as u16;
    if id == COLOUR + 2 || id == COLOUR + 3 {
        let mut custom = [COLORREF(0x00FF_FFFF); 16];
        let mut choose = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as u32, hwndOwner: window, lpCustColors: custom.as_mut_ptr(),
            rgbResult: COLORREF(colour_of(&text_of(window, id - 2)).unwrap_or(0)), Flags: CC_FULLOPEN | CC_RGBINIT, ..Default::default()
        };
        if unsafe { ChooseColorW(&mut choose) }.as_bool() {
            set_text(window, id - 2, &colour_text(choose.rgbResult.0));
        }
        return 1;
    }
    if id == SET {
        let Some(mut form) = SHOWN.with_borrow(Clone::clone) else { return 1 };
        if let Err(problem) = read(window, &mut form) {
            let text: Vec<u16> = problem.encode_utf16().chain([0]).collect();
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::MessageBoxW(Some(window), PCWSTR(text.as_ptr()), windows::core::w!("양식 개체 속성"),
                    windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING)
            };
            return 1;
        }
        CHANGED.set(Some(form));
    }
    if matches!(id, SET | CANCEL) {
        let _ = unsafe { EndDialog(window, id as isize) };
        return 1;
    }
    0
}

/// 양식 글자 모양: Windows' font chooser on the object's font and colour.
pub(crate) fn choose_font(owner: HWND, (name, size, bold, italic): &FormFont, colour: u32) -> Option<(FormFont, u32)> {
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(owner) }.max(96) as i32;
    let mut face = LOGFONTW {
        lfHeight: -(size * dpi / 7200), lfWeight: if *bold { 700 } else { 400 }, lfItalic: u8::from(*italic),
        lfCharSet: windows::Win32::Graphics::Gdi::DEFAULT_CHARSET, ..Default::default()
    };
    for (out, unit) in face.lfFaceName.iter_mut().take(31).zip(name.encode_utf16()) {
        *out = unit;
    }
    let mut choose = CHOOSEFONTW {
        lStructSize: size_of::<CHOOSEFONTW>() as u32, hwndOwner: owner, lpLogFont: &mut face,
        Flags: CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT | CF_EFFECTS, rgbColors: COLORREF(colour), ..Default::default()
    };
    if !unsafe { ChooseFontW(&mut choose) }.as_bool() {
        return None;
    }
    let length = face.lfFaceName.iter().position(|unit| *unit == 0).unwrap_or(face.lfFaceName.len());
    let name = String::from_utf16_lossy(&face.lfFaceName[..length]);
    // iPointSize counts tenths of a point.
    Some(((name, choose.iPointSize * 10, face.lfWeight >= 600, face.lfItalic != 0), choose.rgbColors.0))
}
