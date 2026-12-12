//! Hangul 2024's 주소록 레코드 선택 and 필드 이름 연결, which 메일 머지 만들기 shows after 만들기.
//! 주소록 레코드 선택 is laid out from Hangul's own (read through UI Automation): the records under
//! 주소록 레코드 목록, one column per data field, every record selected at first and picked with
//! Ctrl and Shift; 선택 and 취소. 필드 이름 연결 follows Hangul's help: the document fields the
//! data does not name, and every data field, to connect each document field to one.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::UI::Controls::{
    ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVIF_STATE,
    LVIF_TEXT, LVIS_SELECTED, LVITEMW, LVM_GETNEXTITEM, LVM_GETSELECTEDCOUNT, LVM_INSERTCOLUMNW, LVM_INSERTITEMW,
    LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMSTATE, LVM_SETITEMTEXTW, LVN_ITEMCHANGED, LVNI_SELECTED,
    LVS_EX_FULLROWSELECT, LVS_NOSORTHEADER, LVS_REPORT, LVS_SHOWSELALWAYS, NMHDR, WC_LISTVIEWW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowRect, HMENU, IDCANCEL, IDOK, LB_ADDSTRING,
    LB_DELETESTRING, LB_GETCURSEL, LB_INSERTSTRING, LB_SETCURSEL, SW_HIDE, SendMessageW, SetWindowLongPtrW, ShowWindow,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_GETFONT, WM_INITDIALOG, WM_NOTIFY, WM_SETFONT, WS_BORDER,
    WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::PWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};
use crate::mail_merge_dialog::{STATE, enable, run};
use crate::mail_merge_records::FieldLinks;

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
/// LBN_SELCHANGE.
const LIST_CHANGED: u16 = 1;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

// 주소록 레코드 선택

/// Where `place` puts the record list; the list view goes over it.
const RECORD_FRAME: u16 = 2450;
const RECORD_VIEW: u16 = 2451;

static RECORD_LAYOUT: Layout = Layout { width: 643, height: 680, controls: &RECORD_CONTROLS, decor: &[] };

static RECORD_CONTROLS: [Control; 4] = [
    c(OK, Kind::DefaultButton, [550, 11, 80, 28], "선택(&D)"),
    c(CANCEL, Kind::Button, [550, 45, 80, 28], "취소"),
    c(0, Kind::Label, [30, 27, 120, 24], "주소록 레코드 목록(&L)"),
    c(RECORD_FRAME, Kind::Label, [27, 54, 500, 600], ""),
];

struct RecordState {
    fields: Vec<String>,
    rows: Vec<Vec<String>>,
    chosen: RefCell<Option<Vec<usize>>>,
}

/// 주소록 레코드 선택: the indexes of the records to merge, or `None` when cancelled. `fields`
/// head the columns; each row gives a record's values in that order.
pub(crate) fn choose_records(owner: HWND, fields: Vec<String>, rows: Vec<Vec<String>>) -> Option<Vec<usize>> {
    let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES };
    let _ = unsafe { InitCommonControlsEx(&classes) };
    let state = RecordState { fields, rows, chosen: RefCell::new(None) };
    run(owner, "주소록 레코드 선택", &RECORD_LAYOUT, &state, record_proc);
    state.chosen.take()
}

fn record_state(window: HWND) -> Option<&'static RecordState> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const RecordState).as_ref() }
}

/// A column's width: its longest text, in Hangul's 13-pixel letters, within 48 and 240 pixels.
pub(crate) fn column_width(header: &str, values: impl Iterator<Item = usize>) -> i32 {
    let letters = |text: &str| text.chars().map(|ch| if ch.is_ascii() { 7 } else { 13 }).sum::<i32>();
    let widest = values.map(|width| i32::try_from(width).unwrap_or(i32::MAX)).max().unwrap_or(0).max(letters(header));
    (widest + 20).clamp(48, 240)
}

fn fill_records(window: HWND, state: &RecordState) -> Option<HWND> {
    let frame = unsafe { GetDlgItem(Some(window), i32::from(RECORD_FRAME)) }.ok()?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(frame, &mut rect) }.ok()?;
    let mut corners = [POINT { x: rect.left, y: rect.top }, POINT { x: rect.right, y: rect.bottom }];
    unsafe { MapWindowPoints(None, Some(window), &mut corners) };
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WINDOW_STYLE(LVS_REPORT | LVS_SHOWSELALWAYS | LVS_NOSORTHEADER);
    let view = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(), WC_LISTVIEWW, None, style, corners[0].x, corners[0].y,
            corners[1].x - corners[0].x, corners[1].y - corners[0].y, Some(window),
            Some(HMENU(usize::from(RECORD_VIEW) as *mut core::ffi::c_void)), None, None,
        )
    }.ok()?;
    let _ = unsafe { ShowWindow(frame, SW_HIDE) };
    let font = unsafe { SendMessageW(frame, WM_GETFONT, None, None) };
    unsafe { SendMessageW(view, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0))) };
    unsafe { SendMessageW(view, LVM_SETEXTENDEDLISTVIEWSTYLE, Some(WPARAM(LVS_EX_FULLROWSELECT as usize)), Some(LPARAM(LVS_EX_FULLROWSELECT as isize))) };
    let dpi = i32::try_from(unsafe { GetDpiForWindow(window) }.max(96)).unwrap_or(96);
    for (index, field) in state.fields.iter().enumerate() {
        let widths = state.rows.iter().filter_map(|row| row.get(index)).map(|value| value.chars().map(|ch| if ch.is_ascii() { 7 } else { 13 }).sum::<usize>());
        let mut text = wide(field);
        let column = LVCOLUMNW {
            mask: LVCF_TEXT | LVCF_WIDTH,
            cx: column_width(field, widths) * dpi / 96,
            pszText: PWSTR(text.as_mut_ptr()),
            ..Default::default()
        };
        unsafe { SendMessageW(view, LVM_INSERTCOLUMNW, Some(WPARAM(index)), Some(LPARAM((&raw const column) as isize))) };
    }
    for (row_index, row) in state.rows.iter().enumerate() {
        let item = i32::try_from(row_index).unwrap_or(i32::MAX);
        for (column, value) in row.iter().enumerate().take(state.fields.len().max(1)) {
            let mut text = wide(value);
            let entry = LVITEMW {
                mask: LVIF_TEXT,
                iItem: item,
                iSubItem: i32::try_from(column).unwrap_or(0),
                pszText: PWSTR(text.as_mut_ptr()),
                ..Default::default()
            };
            let message = if column == 0 { LVM_INSERTITEMW } else { LVM_SETITEMTEXTW };
            unsafe { SendMessageW(view, message, Some(WPARAM(row_index)), Some(LPARAM((&raw const entry) as isize))) };
        }
    }
    // Hangul opens with every record selected (item -1 is every item).
    let all = LVITEMW { mask: LVIF_STATE, state: LVIS_SELECTED, stateMask: LVIS_SELECTED, ..Default::default() };
    unsafe { SendMessageW(view, LVM_SETITEMSTATE, Some(WPARAM(usize::MAX)), Some(LPARAM((&raw const all) as isize))) };
    Some(view)
}

fn selected_records(window: HWND) -> Vec<usize> {
    let Ok(view) = (unsafe { GetDlgItem(Some(window), i32::from(RECORD_VIEW)) }) else { return Vec::new() };
    let mut chosen = Vec::new();
    let mut from = usize::MAX;
    loop {
        let next = unsafe { SendMessageW(view, LVM_GETNEXTITEM, Some(WPARAM(from)), Some(LPARAM(LVNI_SELECTED as isize))) }.0;
        let Ok(index) = usize::try_from(next) else { break };
        if chosen.contains(&index) {
            break;
        }
        chosen.push(index);
        from = index;
    }
    chosen
}

unsafe extern "system" fn record_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &RECORD_LAYOUT);
        let view = record_state(window).and_then(|state| fill_records(window, state));
        enable(window, OK, view.is_some_and(|view| unsafe { SendMessageW(view, LVM_GETSELECTEDCOUNT, None, None) }.0 > 0));
        if let Some(view) = view {
            let _ = unsafe { SetFocus(Some(view)) };
            return 0;
        }
        return 1;
    }
    let Some(state) = record_state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_NOTIFY {
        let header = unsafe { &*(parameter.0 as *const NMHDR) };
        if header.idFrom == usize::from(RECORD_VIEW) && header.code == LVN_ITEMCHANGED {
            let count = unsafe { SendMessageW(header.hwndFrom, LVM_GETSELECTEDCOUNT, None, None) }.0;
            enable(window, OK, count > 0);
        }
        return 0;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (OK, 0) => {
            let chosen = selected_records(window);
            if !chosen.is_empty() {
                *state.chosen.borrow_mut() = Some(chosen);
                let _ = unsafe { EndDialog(window, OK as isize) };
            }
        }
        _ => return 0,
    }
    1
}

// 필드 이름 연결

const FORM_FIELDS: u16 = 2460;
const DATA_FIELDS: u16 = 2461;

static LINK_LAYOUT: Layout = Layout { width: 447, height: 300, controls: &LINK_CONTROLS, decor: &[] };

static LINK_CONTROLS: [Control; 6] = [
    c(OK, Kind::DefaultButton, [355, 11, 80, 28], "확인"),
    c(CANCEL, Kind::Button, [355, 45, 80, 28], "취소"),
    c(0, Kind::Label, [24, 16, 150, 24], "서식 파일 필드 이름"),
    c(FORM_FIELDS, Kind::List, [24, 43, 150, 240], ""),
    c(0, Kind::Label, [186, 16, 150, 24], "데이터 파일 필드 이름"),
    c(DATA_FIELDS, Kind::List, [186, 43, 150, 240], ""),
];

struct LinkState {
    fields: Vec<String>,
    data: Vec<String>,
    /// The data field (index into `data`) each document field is connected to.
    links: RefCell<Vec<Option<usize>>>,
    done: RefCell<Option<FieldLinks>>,
}

/// How 서식 파일 필드 이름 shows a document field and the data field connected to it.
pub(crate) fn link_label(field: &str, data: Option<&str>) -> String {
    match data {
        Some(data) => format!("{field} ← {data}"),
        None => field.to_owned(),
    }
}

/// 필드 이름 연결: the data field each of `fields` (document fields the data does not name) takes,
/// or `None` when cancelled. A field left unconnected merges empty.
pub(crate) fn link_fields(owner: HWND, fields: Vec<String>, data: Vec<String>) -> Option<FieldLinks> {
    let links = RefCell::new(vec![None; fields.len()]);
    let state = LinkState { fields, data, links, done: RefCell::new(None) };
    run(owner, "필드 이름 연결", &LINK_LAYOUT, &state, link_proc);
    state.done.take()
}

fn link_state(window: HWND) -> Option<&'static LinkState> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const LinkState).as_ref() }
}

fn list(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn current(window: HWND, id: u16) -> Option<usize> {
    usize::try_from(unsafe { SendMessageW(list(window, id)?, LB_GETCURSEL, None, None) }.0).ok()
}

fn select(window: HWND, id: u16, index: Option<usize>) {
    if let Some(list) = list(window, id) {
        unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index.unwrap_or(usize::MAX))), None) };
    }
}

/// Shows the selected document field's data field in 데이터 파일 필드 이름.
fn show_link(window: HWND, state: &LinkState) {
    let linked = current(window, FORM_FIELDS).and_then(|field| state.links.borrow().get(field).copied().flatten());
    select(window, DATA_FIELDS, linked);
}

unsafe extern "system" fn link_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LINK_LAYOUT);
        if let Some(state) = link_state(window) {
            for (id, names) in [(FORM_FIELDS, &state.fields), (DATA_FIELDS, &state.data)] {
                let Some(list) = list(window, id) else { continue };
                for name in names {
                    let text = wide(name);
                    unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize))) };
                }
            }
            select(window, FORM_FIELDS, Some(0));
            show_link(window, state);
        }
        return 1;
    }
    let Some(state) = link_state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (OK, 0) => {
            let links = state.links.borrow();
            let chosen: FieldLinks = state.fields.iter().zip(links.iter())
                .filter_map(|(field, data)| Some((field.clone(), state.data.get((*data)?)?.clone())))
                .collect();
            *state.done.borrow_mut() = Some(chosen);
            let _ = unsafe { EndDialog(window, OK as isize) };
        }
        (FORM_FIELDS, LIST_CHANGED) => show_link(window, state),
        (DATA_FIELDS, LIST_CHANGED) => {
            let (Some(field), Some(data)) = (current(window, FORM_FIELDS), current(window, DATA_FIELDS)) else { return 1 };
            if let Some(slot) = state.links.borrow_mut().get_mut(field) {
                *slot = Some(data);
            }
            // The document field's line names its data field.
            if let (Some(list), Some(name)) = (list(window, FORM_FIELDS), state.fields.get(field)) {
                let text = wide(&link_label(name, state.data.get(data).map(String::as_str)));
                unsafe { SendMessageW(list, LB_DELETESTRING, Some(WPARAM(field)), None) };
                unsafe { SendMessageW(list, LB_INSERTSTRING, Some(WPARAM(field)), Some(LPARAM(text.as_ptr() as isize))) };
                select(window, FORM_FIELDS, Some(field));
            }
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{column_width, link_label};

    #[test]
    fn columns_fit_their_text_and_links_show_both_names() {
        assert_eq!(column_width("NAME", [3 * 13].into_iter()), 59, "three Hangul letters");
        assert_eq!(column_width("A", std::iter::empty()), 48, "at least 48 pixels");
        assert_eq!(column_width("주소", [10_000].into_iter()), 240, "at most 240 pixels");
        assert_eq!(link_label("이름", Some("NAME")), "이름 ← NAME");
        assert_eq!(link_label("이름", None), "이름");
    }
}
