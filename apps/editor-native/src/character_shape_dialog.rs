//! Hangul 2024's 글자 모양 (character shape) dialog, 기본 tab.

use std::cell::RefCell;

use jueony_editor_native::BodyScript;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateSolidBrush, DEFAULT_CHARSET, DT_BOTTOM, DT_LEFT, DT_SINGLELINE, DeleteObject,
    DrawTextW, FillRect, FrameRect, GetStockObject, HGDIOBJ, LOGFONTW, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::Controls::Dialogs::{CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetParent, GetWindowLongPtrW, GetWindowTextW,
    IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_chrome::icons::Icon;
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field, off};
use crate::preview::{CharacterShape, CharacterShapeTarget};

const APPLY: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const SIZE: u16 = 900;
const LANGUAGE: u16 = 902;
const FONT: u16 = 903;
const RELATIVE: u16 = 904;
const WIDTH: u16 = 905;
const POSITION: u16 = 906;
const SPACING: u16 = 907;
const BOLD: u16 = 910;
const ITALIC: u16 = 911;
const UNDERLINE: u16 = 912;
const STRIKE: u16 = 913;
const OUTLINE: u16 = 914;
const SHADOW: u16 = 915;
const EMBOSS: u16 = 916;
const ENGRAVE: u16 = 917;
const SUPER: u16 = 918;
const SUB: u16 = 919;
const PLAIN: u16 = 920;
const COLOR: u16 = 921;
const SHADE: u16 = 922;
const PREVIEW: u16 = 923;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

const LANGUAGES: [&str; 8] = ["대표", "한글", "영문", "한자", "일어", "외국어", "기호", "사용자"];

static LAYOUT: Layout = Layout { width: 693, height: 528, controls: &CONTROLS, decor: &[
    Decor::Tabs { x: 26, y: 11, labels: &["기본", "확장", "테두리/배경"] },
    Decor::Frame([16, 40, 574, 444]),
    Decor::Frame([33, 333, 540, 134]),
] };

static CONTROLS: [Control; 42] = {
    let [settings_label, settings_combo, settings_button] = hd::settings_row(494, 598);
    [
        c(APPLY, Kind::DefaultButton, [602, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [602, 46, 80, 28], "취소"),
        c(0, Kind::Label, [32, 58, 52, 23], "기준 크기"),
        field(SIZE, [91, 61, 44, 18], "pt"),
        c(SIZE + SPIN, Kind::Spin, [174, 57, 15, 25], ""),
        c(0, Kind::Section, [32, 88, 541, 16], "언어별 설정"),
        c(0, Kind::Label, [44, 109, 40, 23], "언어"),
        c(LANGUAGE, Kind::Combo, [97, 109, 92, 23], ""),
        c(0, Kind::Label, [208, 109, 28, 23], "글꼴"),
        c(FONT, Kind::Combo, [237, 109, 324, 23], ""),
        c(0, Kind::Label, [44, 140, 52, 23], "상대크기"),
        field(RELATIVE, [102, 143, 46, 18], "%"),
        c(RELATIVE + SPIN, Kind::Spin, [173, 139, 15, 25], ""),
        c(0, Kind::Label, [208, 140, 28, 23], "장평"),
        field(WIDTH, [242, 143, 46, 18], "%"),
        c(WIDTH + SPIN, Kind::Spin, [313, 139, 15, 25], ""),
        c(0, Kind::Label, [44, 170, 52, 23], "글자 위치"),
        field(POSITION, [102, 173, 46, 18], "%"),
        c(POSITION + SPIN, Kind::Spin, [173, 169, 15, 25], ""),
        c(0, Kind::Label, [208, 170, 28, 23], "자간"),
        field(SPACING, [242, 173, 46, 18], "%"),
        c(SPACING + SPIN, Kind::Spin, [313, 169, 15, 25], ""),
        c(0, Kind::Section, [32, 202, 541, 16], "속성"),
        c(BOLD, Kind::IconButton(Icon::Bold), [46, 225, 39, 39], "진하게"),
        c(ITALIC, Kind::IconButton(Icon::Italic), [91, 225, 39, 39], "기울임"),
        c(UNDERLINE, Kind::IconButton(Icon::Underline), [137, 225, 39, 39], "밑줄"),
        c(STRIKE, Kind::IconButton(Icon::Strike), [183, 225, 39, 39], "취소선"),
        off(OUTLINE, Kind::IconButton(Icon::OutlineGlyph), [229, 225, 39, 39], "외곽선"),
        off(SHADOW, Kind::IconButton(Icon::ShadowGlyph), [275, 225, 39, 39], "그림자"),
        off(EMBOSS, Kind::IconButton(Icon::EmbossGlyph), [321, 225, 39, 39], "양각"),
        off(ENGRAVE, Kind::IconButton(Icon::EngraveGlyph), [367, 225, 39, 39], "음각"),
        c(SUPER, Kind::IconButton(Icon::SuperBox), [417, 225, 39, 39], "위 첨자"),
        c(SUB, Kind::IconButton(Icon::SubBox), [463, 225, 39, 39], "아래 첨자"),
        c(PLAIN, Kind::IconButton(Icon::PlainGlyph), [513, 225, 39, 39], "보통 모양"),
        c(0, Kind::Label, [32, 270, 52, 23], "글자 색"),
        c(COLOR, Kind::OwnerButton, [89, 270, 88, 23], "글자 색"),
        c(0, Kind::Label, [32, 302, 52, 23], "음영 색"),
        off(SHADE, Kind::OwnerButton, [89, 302, 88, 23], "음영 색"),
        c(PREVIEW, Kind::OwnerStatic, [34, 334, 538, 132], ""),
        settings_label,
        settings_combo,
        settings_button,
    ]
};

struct State {
    target: CharacterShapeTarget,
    shape: RefCell<CharacterShape>,
    result: RefCell<Option<CharacterShape>>,
    /// The 언어 entry whose metrics the four fields show.
    shown: std::cell::Cell<usize>,
}

/// Shows the dialog and returns the edited shape on 설정, or None on 취소.
pub(crate) fn edit_character_shape(owner: HWND, target: CharacterShapeTarget) -> Option<CharacterShape> {
    let state = State { shape: RefCell::new(target.shape.clone()), target, result: RefCell::new(None), shown: std::cell::Cell::new(0) };
    let template = hd::template("글자 모양", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn get_text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 64];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn font_names(target: &CharacterShapeTarget, language: usize) -> Vec<String> {
    target.fonts.get(language).map(|fonts| fonts.iter().map(|(_, name)| name.clone()).collect()).unwrap_or_default()
}

/// Shows the 상대크기, 장평, 글자 위치 and 자간 of the 언어 entry; 대표 shows the Hangul slot.
fn show_metrics(window: HWND, state: &State, entry: usize) {
    let metrics = state.shape.borrow().metrics;
    let language = slot(entry);
    set_text(window, RELATIVE, &metrics.relative_sizes[language].to_string());
    set_text(window, WIDTH, &metrics.ratios[language].to_string());
    set_text(window, POSITION, &metrics.offsets[language].to_string());
    set_text(window, SPACING, &metrics.spacings[language].to_string());
    state.shown.set(entry);
}

/// Stores the four fields into the shown 언어 entry; 대표 sets every language, as in Hangul.
fn store_metrics(window: HWND, state: &State) -> Result<(), &'static str> {
    let read = |id: u16, range: std::ops::RangeInclusive<i32>, message: &'static str| {
        get_text(window, id).trim().parse::<i32>().ok().filter(|value| range.contains(value)).ok_or(message)
    };
    let relative = read(RELATIVE, 10..=250, "상대크기에 10~250 사이의 수를 입력하세요.")?;
    let width = read(WIDTH, 50..=200, "장평에 50~200 사이의 수를 입력하세요.")?;
    let position = read(POSITION, -100..=100, "글자 위치에 -100~100 사이의 수를 입력하세요.")?;
    let spacing = read(SPACING, -50..=50, "자간에 -50~50 사이의 수를 입력하세요.")?;
    let entry = state.shown.get();
    let mut shape = state.shape.borrow_mut();
    let shown = slot(entry);
    let unchanged = i32::from(shape.metrics.relative_sizes[shown]) == relative && i32::from(shape.metrics.ratios[shown]) == width
        && i32::from(shape.metrics.offsets[shown]) == position && i32::from(shape.metrics.spacings[shown]) == spacing;
    if unchanged {
        // Fields left as shown change nothing, so other languages keep their own values under 대표.
        return Ok(());
    }
    let slots: Vec<usize> = if entry == 0 { (0..7).collect() } else { vec![slot(entry)] };
    for language in slots {
        shape.metrics.relative_sizes[language] = relative as u8;
        shape.metrics.ratios[language] = width as u8;
        shape.metrics.offsets[language] = position as i8;
        shape.metrics.spacings[language] = spacing as i8;
    }
    Ok(())
}

/// The language slot shown for a 언어 entry: 대표 shows the Hangul slot.
fn slot(language_entry: usize) -> usize {
    language_entry.saturating_sub(1)
}

fn fill_fonts(window: HWND, state: &State) {
    const CB_RESETCONTENT: u32 = 0x014B;
    let entry = hd::combo_selection(window, LANGUAGE).unwrap_or(0);
    let language = slot(entry);
    let names = font_names(&state.target, language);
    let current = state.shape.borrow().fonts[language];
    let selected = state.target.fonts.get(language)
        .and_then(|fonts| fonts.iter().position(|(id, _)| *id == current)).unwrap_or(0);
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(FONT)) } {
        unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    hd::fill_combo(window, FONT, &names, selected);
}

fn show_toggles(window: HWND, shape: &CharacterShape) {
    hd::set_pressed(window, BOLD, shape.bold);
    hd::set_pressed(window, ITALIC, shape.italic);
    hd::set_pressed(window, UNDERLINE, shape.underline);
    hd::set_pressed(window, STRIKE, shape.strike);
    hd::set_pressed(window, SUPER, shape.script == BodyScript::Superscript);
    hd::set_pressed(window, SUB, shape.script == BodyScript::Subscript);
    for id in [COLOR, PREVIEW] {
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
        }
    }
}

fn initialize(window: HWND, state: &State) {
    let owner = unsafe { GetParent(window) }.ok();
    hd::place(window, owner, &LAYOUT);
    hd::fill_settings_row(window);
    hd::fill_combo(window, LANGUAGE, &LANGUAGES, 0);
    let shape = state.shape.borrow().clone();
    set_text(window, SIZE, &format!("{:.1}", f64::from(shape.size) / 100.0));
    show_metrics(window, state, 0);
    fill_fonts(window, state);
    show_toggles(window, &shape);
}

/// Reads the size and font fields into the edited shape. Returns an error message when invalid.
fn read_fields(window: HWND, state: &State) -> Result<(), &'static str> {
    let size = get_text(window, SIZE).trim().parse::<f64>().map_err(|_| "기준 크기에 1~200 사이의 수를 입력하세요.")?;
    if !(1.0..=200.0).contains(&size) {
        return Err("기준 크기에 1~200 사이의 수를 입력하세요.");
    }
    store_metrics(window, state)?;
    let mut shape = state.shape.borrow_mut();
    shape.size = (size * 100.0).round() as i32;
    let entry = hd::combo_selection(window, LANGUAGE).unwrap_or(0);
    if let Some(index) = hd::combo_selection(window, FONT) {
        let language = slot(entry);
        if let Some((_, name)) = state.target.fonts.get(language).and_then(|fonts| fonts.get(index)) {
            if entry == 0 {
                // 대표 applies the font to every language slot that declares the same name.
                for (slot, fonts) in state.target.fonts.iter().enumerate().take(7) {
                    if let Some((id, _)) = fonts.iter().find(|(_, candidate)| candidate == name) {
                        shape.fonts[slot] = *id;
                    }
                }
            } else if let Some((id, _)) = state.target.fonts[language].get(index) {
                shape.fonts[language] = *id;
            }
        }
    }
    Ok(())
}

fn pick_color(window: HWND, state: &State) {
    let [r, g, b] = state.shape.borrow().color;
    let mut custom = [COLORREF(0x00FF_FFFF); 16];
    let mut choose = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: window,
        rgbResult: COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    if unsafe { ChooseColorW(&mut choose) }.as_bool() {
        let value = choose.rgbResult.0;
        state.shape.borrow_mut().color = [value as u8, (value >> 8) as u8, (value >> 16) as u8];
        show_toggles(window, &state.shape.borrow());
    }
}

fn draw_owner(window: HWND, item: &DRAWITEMSTRUCT, state: &State) -> bool {
    let id = item.CtlID as u16;
    let rect = item.rcItem;
    let hdc = item.hDC;
    let shape = state.shape.borrow();
    let [r, g, b] = shape.color;
    let colour = COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16));
    match id {
        COLOR | SHADE => unsafe {
            FillRect(hdc, &rect, windows::Win32::Graphics::Gdi::HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let edge = CreateSolidBrush(COLORREF(0x00C9_C9C9));
            FrameRect(hdc, &rect, edge);
            if id == COLOR {
                let swatch = CreateSolidBrush(colour);
                let inner = RECT { left: rect.left + 3, top: rect.top + 3, right: rect.right - 20, bottom: rect.bottom - 3 };
                FillRect(hdc, &inner, swatch);
                let _ = DeleteObject(HGDIOBJ(swatch.0));
            } else {
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLORREF(0x00AA_AAAA));
                let mut text: Vec<u16> = "음영 색".encode_utf16().collect();
                let mut inner = RECT { left: rect.left + 18, ..rect };
                DrawTextW(hdc, &mut text, &mut inner, DT_LEFT | DT_SINGLELINE | windows::Win32::Graphics::Gdi::DT_VCENTER);
            }
            let _ = DeleteObject(HGDIOBJ(edge.0));
            true
        },
        PREVIEW => unsafe {
            FillRect(hdc, &rect, windows::Win32::Graphics::Gdi::HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let dpi = GetDpiForWindow(window).max(96);
            let points = f64::from(shape.size) / 100.0;
            let mut font = LOGFONTW {
                lfHeight: -((points * f64::from(dpi) / 72.0).round() as i32).clamp(6, 60),
                lfWeight: if shape.bold { 700 } else { 400 },
                lfItalic: u8::from(shape.italic),
                lfUnderline: u8::from(shape.underline),
                lfStrikeOut: u8::from(shape.strike),
                lfCharSet: DEFAULT_CHARSET,
                ..Default::default()
            };
            let name = state.target.fonts.first()
                .and_then(|fonts| fonts.iter().find(|(id, _)| *id == shape.fonts[0]))
                .map_or("함초롬바탕".to_owned(), |(_, name)| name.clone());
            for (out, unit) in font.lfFaceName.iter_mut().zip(name.encode_utf16().take(31)) {
                *out = unit;
            }
            let handle = CreateFontIndirectW(&font);
            let old = SelectObject(hdc, HGDIOBJ(handle.0));
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, colour);
            let mut text: Vec<u16> = "한글Eng123漢字あいう※⊙".encode_utf16().collect();
            let mut inner = RECT { left: rect.left + 2, top: rect.top + 2, right: rect.right - 2, bottom: rect.bottom - 6 };
            DrawTextW(hdc, &mut text, &mut inner, DT_LEFT | DT_SINGLELINE | DT_BOTTOM);
            SelectObject(hdc, old);
            let _ = DeleteObject(HGDIOBJ(handle.0));
            true
        },
        _ => false,
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        if let Some(state) = state(window) {
            initialize(window, state);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if draw_owner(window, item, state) {
            return 1;
        }
    }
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
    let id = word.0 as u16;
    let code = (word.0 >> 16) as u16;
    match id {
        CANCEL => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        APPLY => match read_fields(window, state) {
            Ok(()) => {
                *state.result.borrow_mut() = Some(state.shape.borrow().clone());
                let _ = unsafe { EndDialog(window, APPLY as isize) };
            }
            Err(message) => {
                let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        Some(window), PCWSTR(wide.as_ptr()), windows::core::w!("글자 모양"),
                        windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
                    )
                };
            }
        },
        LANGUAGE if code == 1 => {
            // Keep what was typed for the language shown, then show the chosen one.
            if store_metrics(window, state).is_ok() {
                show_metrics(window, state, hd::combo_selection(window, LANGUAGE).unwrap_or(0));
            }
            fill_fonts(window, state);
        }
        SIZE if code == 0x0300 => {
            // EN_CHANGE: follow the typed size in the preview.
            if let Ok(size) = get_text(window, SIZE).trim().parse::<f64>() {
                if (1.0..=200.0).contains(&size) {
                    state.shape.borrow_mut().size = (size * 100.0).round() as i32;
                    show_toggles(window, &state.shape.borrow());
                }
            }
        }
        BOLD | ITALIC | UNDERLINE | STRIKE | SUPER | SUB | PLAIN => {
            {
                let mut shape = state.shape.borrow_mut();
                match id {
                    BOLD => shape.bold = !shape.bold,
                    ITALIC => shape.italic = !shape.italic,
                    UNDERLINE => shape.underline = !shape.underline,
                    STRIKE => shape.strike = !shape.strike,
                    SUPER => shape.script = if shape.script == BodyScript::Superscript { BodyScript::Normal } else { BodyScript::Superscript },
                    SUB => shape.script = if shape.script == BodyScript::Subscript { BodyScript::Normal } else { BodyScript::Subscript },
                    _ => {
                        shape.bold = false;
                        shape.italic = false;
                        shape.underline = false;
                        shape.strike = false;
                        shape.script = BodyScript::Normal;
                    }
                }
            }
            show_toggles(window, &state.shape.borrow());
        }
        COLOR => pick_color(window, state),
        _ => return 0,
    }
    1
}
