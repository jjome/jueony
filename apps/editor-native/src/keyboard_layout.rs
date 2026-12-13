//! 글자판 보기 (Alt+F1) and 글자판 바꾸기 (Alt+F2).
//!
//! Hangul has its own input method with its own layouts; Jueony types through the Windows input
//! methods. So 글자판 보기 draws the keys of the Windows layout Jueony is using now: for Korean the
//! standard 두벌식 (KS X 5002) jamo over the English letters, colouring consonants and vowels as
//! Hangul's 글쇠 속성 표시 does, and for any other layout the characters Windows reports for each
//! key. The window floats above the document and never takes the focus, so typing goes on.
//! As in Hangul's 화상 글자판, clicking a key types it: the view sends that key (with Shift when
//! its Shift key is down) to the document as the keyboard would, so the Windows input method
//! composes Hangul from the jamo through the same TSF composition typing uses. Shift stays down
//! until it is clicked again, and the keys then show the Shift layer.
//! 글자판 바꾸기 lists the layouts Windows already has and switches Jueony alone to one of them
//! (`ActivateKeyboardLayout` for this process); no Windows setting or registry value changes.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontIndirectW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_LEFT, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW, HDC, HFONT, HGDIOBJ,
    InvalidateRect, LOGFONTW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, PAINTSTRUCT, PS_SOLID, RoundRect,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayout, GetKeyboardLayoutList, KLF_SETFORPROCESS, MAPVK_VK_TO_VSC, MapVirtualKeyExW,
    ToUnicodeEx,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_PUSHBUTTON, CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DLGTEMPLATE, DefWindowProcW, DestroyWindow, DialogBoxIndirectParamW,
    EndDialog, GWLP_USERDATA, GetClientRect, GetWindowLongPtrW, HMENU, IDC_ARROW, IDCANCEL, IDOK, KillTimer, LoadCursorW,
    RegisterClassW, SW_SHOWNOACTIVATE, SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    WINDOW_LONG_PTR_INDEX, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_ERASEBKGND, WM_INITDIALOG, WM_LBUTTONDOWN, WM_MOUSEACTIVATE,
    WM_PAINT, WM_SETFONT, WM_TIMER, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU,
    WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};

const KOREAN: u16 = 0x0412;
const VIEW_CLASS: PCWSTR = w!("JueonyKeyboardView");
const CLOSE_BUTTON: usize = 0x2616;
const WATCH_TIMER: usize = 1;
/// One key's width and gap, in DIPs; the window's margin and its 닫기 column.
const KEY: f32 = 46.0;
const GAP: f32 = 4.0;
const MARGIN: f32 = 12.0;
const SIDE: f32 = 96.0;

/// The keys drawn, row by row: virtual-key code and the English (US) letter on the key.
const ROWS: [&[(u16, char)]; 4] = [
    &[(0xC0, '`'), (0x31, '1'), (0x32, '2'), (0x33, '3'), (0x34, '4'), (0x35, '5'), (0x36, '6'), (0x37, '7'),
        (0x38, '8'), (0x39, '9'), (0x30, '0'), (0xBD, '-'), (0xBB, '=')],
    &[(0x51, 'Q'), (0x57, 'W'), (0x45, 'E'), (0x52, 'R'), (0x54, 'T'), (0x59, 'Y'), (0x55, 'U'), (0x49, 'I'),
        (0x4F, 'O'), (0x50, 'P'), (0xDB, '['), (0xDD, ']'), (0xDC, '\\')],
    &[(0x41, 'A'), (0x53, 'S'), (0x44, 'D'), (0x46, 'F'), (0x47, 'G'), (0x48, 'H'), (0x4A, 'J'), (0x4B, 'K'),
        (0x4C, 'L'), (0xBA, ';'), (0xDE, '\'')],
    &[(0x5A, 'Z'), (0x58, 'X'), (0x43, 'C'), (0x56, 'V'), (0x42, 'B'), (0x4E, 'N'), (0x4D, 'M'), (0xBC, ','),
        (0xBE, '.'), (0xBF, '/')],
];
/// How far each row starts in, in keys, as on a keyboard.
const ROW_INDENT: [f32; 4] = [0.0, 0.5, 0.75, 1.25];
const VK_SHIFT: u16 = 0x10;
const VK_SPACE: u16 = 0x20;
/// The window's extra slot holding whether the view's Shift is down.
const SHIFT_SLOT: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(0);

/// A key of the view: one that types (its virtual-key code and the US letter on it), the space bar,
/// or Shift, which the view keeps down until it is clicked again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewKey {
    Type { vk: u16, letter: char },
    Space,
    Shift,
}

/// Every key's box in DIPs (left, top, right, bottom): the rows, then Shift left of Z and the space
/// bar under them.
fn key_boxes() -> Vec<(ViewKey, [f32; 4])> {
    let mut boxes = Vec::new();
    for (row_index, row) in ROWS.iter().enumerate() {
        let top = MARGIN + row_index as f32 * (KEY + GAP);
        for (index, &(vk, letter)) in row.iter().enumerate() {
            let left = MARGIN + (ROW_INDENT[row_index] + index as f32) * (KEY + GAP);
            boxes.push((ViewKey::Type { vk, letter }, [left, top, left + KEY, top + KEY]));
        }
    }
    let shift_top = MARGIN + 3.0 * (KEY + GAP);
    boxes.push((ViewKey::Shift, [MARGIN, shift_top, MARGIN + ROW_INDENT[3] * (KEY + GAP) - GAP, shift_top + KEY]));
    let bar_top = MARGIN + 4.0 * (KEY + GAP);
    boxes.push((ViewKey::Space, [MARGIN + 3.5 * (KEY + GAP), bar_top, MARGIN + 9.5 * (KEY + GAP), bar_top + KEY]));
    boxes
}

/// The key under a client point given in pixels at `dpi`.
fn key_at(x: i32, y: i32, dpi: u32) -> Option<ViewKey> {
    key_boxes().into_iter().find(|(_, [left, top, right, bottom])| {
        (scaled(*left, dpi)..scaled(*right, dpi)).contains(&x) && (scaled(*top, dpi)..scaled(*bottom, dpi)).contains(&y)
    }).map(|(key, _)| key)
}

/// One key event: virtual-key code, scan code and whether it is the release.
type KeyStroke = (u16, u16, bool);

/// The key events a click on `key` sends: the key pressed and released, inside Shift when the
/// view's Shift is down. The space bar goes without Shift (Shift+Space switches 한/영 in Jueony);
/// Shift itself sends nothing.
fn click_strokes(key: ViewKey, shift: bool, scan_of: impl Fn(u16) -> u16) -> Vec<KeyStroke> {
    let (vk, shifted) = match key {
        ViewKey::Type { vk, .. } => (vk, shift),
        ViewKey::Space => (VK_SPACE, false),
        ViewKey::Shift => return Vec::new(),
    };
    let mut strokes = Vec::with_capacity(4);
    if shifted {
        strokes.push((VK_SHIFT, scan_of(VK_SHIFT), false));
    }
    strokes.push((vk, scan_of(vk), false));
    strokes.push((vk, scan_of(vk), true));
    if shifted {
        strokes.push((VK_SHIFT, scan_of(VK_SHIFT), true));
    }
    strokes
}

/// Types `key` into the document: its strokes go to `send`, which returns how many it delivered.
fn press(key: ViewKey, shift: bool, scan_of: impl Fn(u16) -> u16, send: impl FnOnce(&[KeyStroke]) -> usize) -> bool {
    let strokes = click_strokes(key, shift, scan_of);
    !strokes.is_empty() && send(&strokes) == strokes.len()
}

/// Sends key strokes to the window in front, as the keyboard would.
fn send_strokes(strokes: &[KeyStroke]) -> usize {
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY};
    let inputs: Vec<INPUT> = strokes.iter().map(|&(vk, scan, released)| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT {
            wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: if released { KEYEVENTF_KEYUP } else { Default::default() }, time: 0, dwExtraInfo: 0,
        } },
    }).collect();
    if inputs.is_empty() {
        return 0;
    }
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize }
}

/// A click on the view: Shift toggles; any other key goes to the document, which is brought to the
/// front first when another program is in front, so the key never reaches that program.
fn click(view: HWND, x: i32, y: i32) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetForegroundWindow, GetWindow, SetForegroundWindow};
    let dpi = match unsafe { GetDpiForWindow(view) } { 0 => 96, dpi => dpi };
    let Some(key) = key_at(x, y, dpi) else { return };
    let shift = unsafe { GetWindowLongPtrW(view, SHIFT_SLOT) } != 0;
    if key == ViewKey::Shift {
        unsafe { SetWindowLongPtrW(view, SHIFT_SLOT, isize::from(!shift)) };
        let _ = unsafe { InvalidateRect(Some(view), None, true) };
        return;
    }
    let Ok(owner) = (unsafe { GetWindow(view, GW_OWNER) }) else { return };
    if unsafe { GetForegroundWindow() } != owner && !(unsafe { SetForegroundWindow(owner) }.as_bool() && unsafe { GetForegroundWindow() } == owner) {
        return;
    }
    let hkl = HKL(unsafe { GetWindowLongPtrW(view, GWLP_USERDATA) } as *mut _);
    let scan_of = |vk: u16| unsafe { MapVirtualKeyExW(u32::from(vk), MAPVK_VK_TO_VSC, Some(hkl)) } as u16;
    press(key, shift, scan_of, send_strokes);
}

/// The 두벌식 (KS X 5002) jamo on a letter key, and the one Shift gives when it differs.
pub(crate) fn dubeolsik(letter: char) -> Option<(char, Option<char>)> {
    Some(match letter.to_ascii_uppercase() {
        'Q' => ('ㅂ', Some('ㅃ')), 'W' => ('ㅈ', Some('ㅉ')), 'E' => ('ㄷ', Some('ㄸ')), 'R' => ('ㄱ', Some('ㄲ')),
        'T' => ('ㅅ', Some('ㅆ')), 'Y' => ('ㅛ', None), 'U' => ('ㅕ', None), 'I' => ('ㅑ', None),
        'O' => ('ㅐ', Some('ㅒ')), 'P' => ('ㅔ', Some('ㅖ')),
        'A' => ('ㅁ', None), 'S' => ('ㄴ', None), 'D' => ('ㅇ', None), 'F' => ('ㄹ', None), 'G' => ('ㅎ', None),
        'H' => ('ㅗ', None), 'J' => ('ㅓ', None), 'K' => ('ㅏ', None), 'L' => ('ㅣ', None),
        'Z' => ('ㅋ', None), 'X' => ('ㅌ', None), 'C' => ('ㅊ', None), 'V' => ('ㅍ', None),
        'B' => ('ㅠ', None), 'N' => ('ㅜ', None), 'M' => ('ㅡ', None),
        _ => return None,
    })
}

/// Whether a compatibility jamo is a vowel (ㅏ–ㅣ).
pub(crate) fn is_vowel(jamo: char) -> bool {
    ('ㅏ'..='ㅣ').contains(&jamo)
}

/// A Korean name for a layout's language, as Hangul's 언어 list names them.
pub(crate) fn language_name(language: u16) -> String {
    match language {
        0x0412 => "한국어".into(),
        0x0409 => "영어(미국)".into(),
        0x0809 => "영어(영국)".into(),
        0x0411 => "일본어".into(),
        0x0804 => "중국어(간체)".into(),
        0x0404 => "중국어(번체)".into(),
        0x0407 => "독일어".into(),
        0x040C => "프랑스어".into(),
        0x0410 => "이탈리아어".into(),
        0x0C0A | 0x040A => "스페인어".into(),
        0x0419 => "러시아어".into(),
        0x0408 => "그리스어".into(),
        0x040D => "히브리어".into(),
        0x0401 => "아랍어".into(),
        0x041E => "태국어".into(),
        0x042A => "베트남어".into(),
        other => format!("언어 {other:04X}"),
    }
}

/// The name of one input layout: its language, and for Korean the 두벌식 drawn here.
pub(crate) fn layout_name(hkl: isize) -> String {
    let language = (hkl & 0xffff) as u16;
    let device = ((hkl >> 16) & 0xffff) as u16;
    let mut name = language_name(language);
    if language == KOREAN {
        name.push_str(" - Microsoft 입력기");
    } else if device != language {
        name.push_str(&format!(" ({device:04X})"));
    }
    name
}

fn current_layout() -> HKL {
    unsafe { GetKeyboardLayout(0) }
}

/// What one key shows: the plain and Shift characters, and for Korean the jamo.
struct Cap {
    plain: String,
    shifted: String,
    jamo: Option<(char, Option<char>)>,
}

impl Cap {
    /// The character a click types with the view's Shift state, drawn large on the key: on a
    /// Korean letter key the 두벌식 jamo (Shift gives ㅃ ㅉ ㄸ ㄲ ㅆ ㅒ ㅖ, and the plain jamo on the
    /// other letters, as the Microsoft input method does), else the layout's own character.
    fn face(&self, shift: bool) -> String {
        match self.jamo {
            Some((jamo, shifted)) => if shift { shifted.unwrap_or(jamo) } else { jamo }.to_string(),
            None if shift && !self.shifted.is_empty() => self.shifted.clone(),
            None => self.plain.clone(),
        }
    }

    /// The other layer's character, drawn small in the corner, when it differs from the face.
    fn other_layer(&self, shift: bool) -> Option<String> {
        let other = match self.jamo {
            Some((jamo, shifted)) => shifted.map(|shifted| if shift { jamo } else { shifted }.to_string()),
            None => Some(if shift { self.plain.clone() } else { self.shifted.clone() }),
        }?;
        (!other.is_empty() && other != self.face(shift)).then_some(other)
    }
}

fn key_text(vk: u16, shift: bool, hkl: HKL) -> String {
    let mut state = [0_u8; 256];
    if shift {
        state[0x10] = 0x80;
    }
    let scan = unsafe { MapVirtualKeyExW(u32::from(vk), MAPVK_VK_TO_VSC, Some(hkl)) };
    let mut buffer = [0_u16; 8];
    // 4: leave the keyboard's dead-key state alone (Windows 10 1607 and later).
    let written = unsafe { ToUnicodeEx(u32::from(vk), scan, &state, &mut buffer, 4, Some(hkl)) };
    let length = written.unsigned_abs() as usize;
    String::from_utf16_lossy(&buffer[..length.min(buffer.len())]).chars().filter(|ch| !ch.is_control()).collect()
}

fn caps(hkl: HKL) -> Vec<Vec<Cap>> {
    let korean = (hkl.0 as isize & 0xffff) as u16 == KOREAN;
    ROWS.iter().map(|row| row.iter().map(|(vk, letter)| {
        if korean {
            let us = |shift| if letter.is_ascii_alphabetic() { letter.to_string() } else { key_text(*vk, shift, hkl) };
            Cap { plain: us(false), shifted: us(true), jamo: dubeolsik(*letter) }
        } else {
            Cap { plain: key_text(*vk, false, hkl), shifted: key_text(*vk, true, hkl), jamo: None }
        }
    }).collect()).collect()
}

fn scaled(dip: f32, dpi: u32) -> i32 {
    (dip * dpi.max(1) as f32 / 96.0).round() as i32
}

fn font(dpi: u32, points: f32, bold: bool) -> HFONT {
    let mut face = LOGFONTW {
        lfHeight: -((points * dpi as f32 / 72.0).round() as i32), lfCharSet: DEFAULT_CHARSET,
        lfWeight: if bold { 700 } else { 400 }, ..Default::default()
    };
    for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    unsafe { CreateFontIndirectW(&face) }
}

fn register() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(view_proc),
            cbWndExtra: size_of::<isize>() as i32,
            hInstance: HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: VIEW_CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

fn view_title(hkl: HKL) -> String {
    let language = (hkl.0 as isize & 0xffff) as u16;
    if language == KOREAN {
        "글자판 보기 - 한국어 두벌식".to_owned()
    } else {
        format!("글자판 보기 - {}", layout_name(hkl.0 as isize))
    }
}

/// Opens 글자판 보기 above `owner`'s lower edge without taking the focus.
pub(crate) fn open_view(owner: HWND) -> Option<HWND> {
    if !register() {
        return None;
    }
    let dpi = match unsafe { GetDpiForWindow(owner) } { 0 => 96, dpi => dpi };
    let width = scaled(2.0 * MARGIN + 13.0 * KEY + 12.0 * GAP + 1.25 * KEY + SIDE, dpi);
    let height = scaled(2.0 * MARGIN + 5.0 * KEY + 4.0 * GAP + 30.0, dpi);
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let work = if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() { info.rcWork } else { RECT { left: 0, top: 0, right: 1280, bottom: 800 } };
    let left = work.left + ((work.right - work.left) - width).max(0) / 2;
    let top = work.bottom - height - scaled(48.0, dpi);
    let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| HINSTANCE(module.0));
    let hkl = current_layout();
    let title: Vec<u16> = view_title(hkl).encode_utf16().chain([0]).collect();
    let view = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, VIEW_CLASS, PCWSTR(title.as_ptr()), WS_POPUP | WS_CAPTION | WS_SYSMENU,
            left, top, width, height, Some(owner), None, instance, None,
        )
    }.ok()?;
    unsafe { SetWindowLongPtrW(view, GWLP_USERDATA, hkl.0 as isize) };
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(view, &mut client) };
    let button = unsafe {
        CreateWindowExW(
            Default::default(), w!("BUTTON"), w!("닫기"), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            client.right - scaled(MARGIN + 80.0, dpi), scaled(MARGIN, dpi), scaled(80.0, dpi), scaled(28.0, dpi),
            Some(view), Some(HMENU(CLOSE_BUTTON as *mut _)), instance, None,
        )
    };
    if let Ok(button) = button {
        let face = font(dpi, 9.0, false);
        unsafe { SendMessageW(button, WM_SETFONT, Some(WPARAM(face.0 as usize)), Some(LPARAM(1))) };
        BUTTON_FONT.with(|slot| slot.set(face.0 as isize));
    }
    unsafe {
        SetTimer(Some(view), WATCH_TIMER, 300, None);
        let _ = ShowWindow(view, SW_SHOWNOACTIVATE);
    }
    Some(view)
}

thread_local! {
    static BUTTON_FONT: Cell<isize> = const { Cell::new(0) };
}

fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    COLORREF(u32::from(red) | (u32::from(green) << 8) | (u32::from(blue) << 16))
}

fn draw_text(dc: HDC, rect: RECT, value: &str, format: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT, face: HFONT, colour: COLORREF) {
    if value.is_empty() {
        return;
    }
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    let mut rect = rect;
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(face.0));
        SetTextColor(dc, colour);
        DrawTextW(dc, &mut wide, &mut rect, format | DT_SINGLELINE);
        SelectObject(dc, old);
    }
}

fn paint_view(view: HWND) {
    let hkl = HKL(unsafe { GetWindowLongPtrW(view, GWLP_USERDATA) } as *mut _);
    let dpi = match unsafe { GetDpiForWindow(view) } { 0 => 96, dpi => dpi };
    let mut paint = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(view, &mut paint) };
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(view, &mut client) };
    let background = unsafe { CreateSolidBrush(rgb(240, 242, 245)) };
    unsafe { FillRect(dc, &client, background) };
    let _ = unsafe { DeleteObject(HGDIOBJ(background.0)) };
    let small = font(dpi, 7.5, false);
    let large = font(dpi, 13.0, true);
    let label = font(dpi, 9.0, false);
    let key_brush = unsafe { CreateSolidBrush(rgb(255, 255, 255)) };
    let edge = unsafe { CreatePen(PS_SOLID, 1, rgb(178, 184, 194)) };
    unsafe {
        SetBkMode(dc, TRANSPARENT);
        SelectObject(dc, HGDIOBJ(key_brush.0));
        SelectObject(dc, HGDIOBJ(edge.0));
    }
    let s = |dip: f32| scaled(dip, dpi);
    let korean = (hkl.0 as isize & 0xffff) as u16 == KOREAN;
    let shift = unsafe { GetWindowLongPtrW(view, SHIFT_SLOT) } != 0;
    let down_brush = unsafe { CreateSolidBrush(rgb(204, 228, 247)) };
    let caps = caps(hkl);
    let mut caps_in_order = caps.iter().flatten();
    let grey = rgb(110, 116, 126);
    for (key, [left, top, right, bottom]) in key_boxes() {
        let rect = RECT { left: s(left), top: s(top), right: s(right), bottom: s(bottom) };
        // A Shift that is down is drawn pressed.
        let brush = if key == ViewKey::Shift && shift { down_brush } else { key_brush };
        unsafe {
            SelectObject(dc, HGDIOBJ(brush.0));
            let _ = RoundRect(dc, rect.left, rect.top, rect.right, rect.bottom, s(6.0), s(6.0));
        }
        let inner = RECT { left: rect.left + s(5.0), top: rect.top + s(3.0), right: rect.right - s(5.0), bottom: rect.bottom - s(3.0) };
        let lower = RECT { top: inner.top + s(10.0), ..inner };
        if key == ViewKey::Shift {
            draw_text(dc, inner, "Shift", DT_CENTER | DT_VCENTER, label, rgb(40, 44, 52));
            continue;
        }
        let ViewKey::Type { .. } = key else { continue };
        let Some(cap) = caps_in_order.next() else { continue };
        if let Some((jamo, _)) = cap.jamo {
            // Consonants green, vowels blue, as 글쇠 속성 표시 colours them.
            let colour = if is_vowel(jamo) { rgb(30, 90, 200) } else { rgb(20, 140, 70) };
            draw_text(dc, inner, &cap.plain, DT_LEFT, small, grey);
            if let Some(other) = cap.other_layer(shift) {
                draw_text(dc, inner, &other, DT_RIGHT, small, colour);
            }
            draw_text(dc, lower, &cap.face(shift), DT_CENTER | DT_VCENTER, large, colour);
        } else {
            if let Some(other) = cap.other_layer(shift) {
                draw_text(dc, inner, &other, DT_LEFT, small, grey);
            }
            draw_text(dc, lower, &cap.face(shift), DT_CENTER | DT_VCENTER, large, rgb(40, 44, 52));
        }
    }
    unsafe { SelectObject(dc, HGDIOBJ(key_brush.0)) };
    let _ = unsafe { DeleteObject(HGDIOBJ(down_brush.0)) };
    // The layout's name under the keys.
    let bar_top = MARGIN + 4.0 * (KEY + GAP);
    let note = if korean {
        "글쇠를 누르면 입력합니다. 한/영 키로 한글과 영문을 바꿉니다. 초록은 자음, 파랑은 모음입니다."
    } else {
        "Windows 입력기의 글쇠 배열입니다. 글쇠를 누르면 입력합니다."
    };
    let name_line = RECT { left: s(MARGIN), top: s(bar_top + KEY + 4.0), right: client.right - s(MARGIN), bottom: s(bar_top + KEY + 26.0) };
    draw_text(dc, name_line, &format!("{}  ·  {note}", layout_name(hkl.0 as isize)), DT_LEFT | DT_VCENTER, label, rgb(70, 76, 86));
    unsafe {
        let _ = DeleteObject(HGDIOBJ(small.0));
        let _ = DeleteObject(HGDIOBJ(large.0));
        let _ = DeleteObject(HGDIOBJ(label.0));
        let _ = DeleteObject(HGDIOBJ(key_brush.0));
        let _ = DeleteObject(HGDIOBJ(edge.0));
        let _ = EndPaint(view, &paint);
    }
}

unsafe extern "system" fn view_proc(view: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => paint_view(view),
        WM_ERASEBKGND => return LRESULT(1),
        // MA_NOACTIVATE: clicks never take the focus from the document.
        WM_MOUSEACTIVATE => return LRESULT(3),
        WM_LBUTTONDOWN => click(view, (parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32),
        WM_TIMER if word.0 == WATCH_TIMER => {
            let now = current_layout();
            if unsafe { GetWindowLongPtrW(view, GWLP_USERDATA) } != now.0 as isize {
                unsafe { SetWindowLongPtrW(view, GWLP_USERDATA, now.0 as isize) };
                let title: Vec<u16> = view_title(now).encode_utf16().chain([0]).collect();
                let _ = unsafe { SetWindowTextW(view, PCWSTR(title.as_ptr())) };
                let _ = unsafe { InvalidateRect(Some(view), None, true) };
            }
        }
        WM_COMMAND if word.0 & 0xffff == CLOSE_BUTTON => {
            let _ = unsafe { DestroyWindow(view) };
        }
        WM_CLOSE => {
            let _ = unsafe { DestroyWindow(view) };
        }
        WM_DESTROY => {
            let _ = unsafe { KillTimer(Some(view), WATCH_TIMER) };
            let face = BUTTON_FONT.with(|slot| slot.replace(0));
            if face != 0 {
                let _ = unsafe { DeleteObject(HGDIOBJ(face as *mut _)) };
            }
        }
        _ => return unsafe { DefWindowProcW(view, message, word, parameter) },
    }
    LRESULT(0)
}

const LIST: u16 = 2990;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

static LAYOUT: Layout = Layout { width: 430, height: 176, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 6] = [
    c(IDOK.0 as u16, Kind::DefaultButton, [334, 12, 84, 26], "확인"),
    c(IDCANCEL.0 as u16, Kind::Button, [334, 44, 84, 26], "취소"),
    c(0, Kind::Section, [16, 14, 304, 16], "현재 글자판"),
    c(0, Kind::LabelRight, [16, 44, 60, 23], "글자판:"),
    c(LIST, Kind::Combo, [84, 44, 236, 23], ""),
    c(0, Kind::Status, [16, 84, 402, 80],
        "Windows에 설치된 입력기 가운데서 고릅니다. Jueony에만 적용하며 Windows 입력기 설정은 바꾸지 않습니다. 다른 입력기를 쓰려면 Windows 설정의 언어 및 지역에서 더하세요."),
];

struct Choose {
    layouts: Vec<isize>,
    current: usize,
    chosen: Cell<Option<usize>>,
}

/// The input layouts Windows has for this session.
fn installed_layouts() -> Vec<isize> {
    let count = unsafe { GetKeyboardLayoutList(None) }.max(0) as usize;
    let mut list = vec![HKL::default(); count];
    let read = unsafe { GetKeyboardLayoutList(Some(&mut list)) }.max(0) as usize;
    list.truncate(read);
    list.into_iter().map(|hkl| hkl.0 as isize).collect()
}

/// 글자판 바꾸기: switches Jueony to the chosen installed layout and returns its name, or None
/// when nothing changed.
pub(crate) fn choose(owner: HWND) -> Option<String> {
    let layouts = installed_layouts();
    if layouts.is_empty() {
        return None;
    }
    let now = current_layout().0 as isize;
    let current = layouts.iter().position(|hkl| *hkl == now).unwrap_or(0);
    let state = Choose { layouts, current, chosen: Cell::new(None) };
    let template = hd::template("글자판 바꾸기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(choose_proc), LPARAM((&state as *const Choose) as isize),
        )
    };
    let chosen = state.chosen.get().filter(|index| *index != state.current)?;
    let hkl = *state.layouts.get(chosen)?;
    unsafe { ActivateKeyboardLayout(HKL(hkl as *mut _), KLF_SETFORPROCESS) }.ok()?;
    Some(layout_name(hkl))
}

unsafe extern "system" fn choose_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = unsafe { (parameter.0 as *const Choose).as_ref() } {
            let names: Vec<String> = state.layouts.iter().map(|hkl| layout_name(*hkl)).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            hd::fill_combo(window, LIST, &names, state.current);
        }
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const Choose).as_ref() }) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, IDCANCEL.0 as isize) };
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 & 0xffff) as i32 {
        id if id == IDOK.0 => {
            state.chosen.set(hd::combo_selection(window, LIST));
            let _ = unsafe { EndDialog(window, IDOK.0 as isize) };
        }
        id if id == IDCANCEL.0 && (word.0 >> 16) == 0 => {
            let _ = unsafe { EndDialog(window, IDCANCEL.0 as isize) };
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{Cap, KEY, MARGIN, ViewKey, click_strokes, dubeolsik, is_vowel, key_at, key_boxes, language_name, layout_name, press};

    fn korean_cap(letter: char) -> Cap {
        Cap { plain: letter.to_string(), shifted: letter.to_string(), jamo: dubeolsik(letter) }
    }

    #[test]
    fn a_key_types_the_character_its_shift_layer_shows() {
        // Korean letter keys type the 두벌식 jamo; Shift gives the doubled consonants and ㅒ ㅖ, and
        // the plain jamo where the key has no Shift jamo, as the Microsoft input method does.
        assert_eq!(korean_cap('Q').face(false), "ㅂ");
        assert_eq!(korean_cap('Q').face(true), "ㅃ");
        assert_eq!(korean_cap('O').face(true), "ㅒ");
        assert_eq!(korean_cap('K').face(false), "ㅏ");
        assert_eq!(korean_cap('K').face(true), "ㅏ");
        // The corner shows the other layer only where it differs.
        assert_eq!(korean_cap('R').other_layer(false).as_deref(), Some("ㄲ"));
        assert_eq!(korean_cap('R').other_layer(true).as_deref(), Some("ㄱ"));
        assert_eq!(korean_cap('K').other_layer(true), None);
        // Other keys type the layout's own characters.
        let digit = Cap { plain: "1".into(), shifted: "!".into(), jamo: None };
        assert_eq!((digit.face(false).as_str(), digit.face(true).as_str()), ("1", "!"));
        assert_eq!(digit.other_layer(true).as_deref(), Some("1"));
        let dead = Cap { plain: String::new(), shifted: String::new(), jamo: None };
        assert_eq!((dead.face(true).as_str(), dead.other_layer(false)), ("", None));
    }

    #[test]
    fn clicks_find_the_key_under_the_pointer() {
        let boxes = key_boxes();
        // 47 typing keys, Shift and the space bar, none overlapping.
        assert_eq!(boxes.iter().filter(|(key, _)| matches!(key, ViewKey::Type { .. })).count(), 47);
        for (index, (_, a)) in boxes.iter().enumerate() {
            for (_, b) in &boxes[index + 1..] {
                assert!(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1], "{a:?} overlaps {b:?}");
            }
        }
        let centre = |key: ViewKey, dpi: u32| {
            let [left, top, right, bottom] = boxes.iter().find(|(found, _)| *found == key).unwrap().1;
            (super::scaled((left + right) / 2.0, dpi), super::scaled((top + bottom) / 2.0, dpi))
        };
        for dpi in [96, 144] {
            for key in [ViewKey::Type { vk: 0x51, letter: 'Q' }, ViewKey::Type { vk: 0x4D, letter: 'M' }, ViewKey::Shift, ViewKey::Space] {
                let (x, y) = centre(key, dpi);
                assert_eq!(key_at(x, y, dpi), Some(key));
            }
        }
        // The gap between keys and the margin type nothing.
        assert_eq!(key_at(super::scaled(MARGIN + KEY + 1.0, 96), super::scaled(MARGIN + 10.0, 96), 96), None);
        assert_eq!(key_at(2, 2, 96), None);
    }

    #[test]
    fn a_click_sends_the_key_inside_the_shown_shift() {
        let scan = |vk: u16| vk + 0x100;
        let q = ViewKey::Type { vk: 0x51, letter: 'Q' };
        assert_eq!(click_strokes(q, false, scan), [(0x51, 0x151, false), (0x51, 0x151, true)]);
        assert_eq!(click_strokes(q, true, scan), [(0x10, 0x110, false), (0x51, 0x151, false), (0x51, 0x151, true), (0x10, 0x110, true)]);
        // The space bar never carries Shift (Shift+Space switches 한/영); Shift itself types nothing.
        assert_eq!(click_strokes(ViewKey::Space, true, scan), [(0x20, 0x120, false), (0x20, 0x120, true)]);
        assert!(click_strokes(ViewKey::Shift, true, scan).is_empty());
        // press hands the strokes to the sender once and reports whether all of them went.
        let mut sent = Vec::new();
        assert!(press(q, true, scan, |strokes| { sent.extend_from_slice(strokes); strokes.len() }));
        assert_eq!(sent, click_strokes(q, true, scan));
        assert!(!press(q, false, scan, |_| 1));
        assert!(!press(ViewKey::Shift, false, scan, |_| unreachable!("Shift sends nothing")));
    }

    #[test]
    fn dubeolsik_follows_the_standard_layout() {
        assert_eq!(dubeolsik('q'), Some(('ㅂ', Some('ㅃ'))));
        assert_eq!(dubeolsik('R'), Some(('ㄱ', Some('ㄲ'))));
        assert_eq!(dubeolsik('P'), Some(('ㅔ', Some('ㅖ'))));
        assert_eq!(dubeolsik('k'), Some(('ㅏ', None)));
        assert_eq!(dubeolsik('M'), Some(('ㅡ', None)));
        assert_eq!(dubeolsik('1'), None);
        // Every letter has a jamo; 14 consonants and 12 vowels on the plain layer, each once.
        let plain: Vec<char> = ('A'..='Z').filter_map(dubeolsik).map(|(jamo, _)| jamo).collect();
        assert_eq!(plain.len(), 26);
        assert_eq!(plain.iter().filter(|jamo| is_vowel(**jamo)).count(), 12);
        let mut unique = plain.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 26);
    }

    #[test]
    fn layouts_are_named_by_language() {
        assert_eq!(language_name(0x0412), "한국어");
        assert_eq!(language_name(0x0409), "영어(미국)");
        assert_eq!(language_name(0x1234), "언어 1234");
        assert_eq!(layout_name(0x0412_0412), "한국어 - Microsoft 입력기");
        assert_eq!(layout_name(0x0409_0409), "영어(미국)");
        assert_eq!(layout_name(0xF002_0409_u32 as i32 as isize), "영어(미국) (F002)");
    }
}
