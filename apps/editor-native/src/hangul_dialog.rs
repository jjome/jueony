//! Hangul 2024 style dialogs built on Win32 dialog templates.
//!
//! A dialog lists its controls with pixel rectangles measured from Hangul at 100% scale. The
//! template only creates the controls; `open` places them in pixels, applies Hangul's font and
//! white background, and paints section rules, field boxes and tab headers. Controls keep their
//! numeric IDs, so callers and tests drive them exactly like ordinary dialog controls.

use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontIndirectW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, EndPaint, FillRect, GetStockObject, HBRUSH, HDC, HFONT, HGDIOBJ, LOGFONTW, LineTo,
    MoveToEx, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, Rectangle, RoundRect, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, NMHDR, ODS_DISABLED, ODS_SELECTED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetDlgItem, GetWindowLongW, GetWindowRect,
    MoveWindow, SWP_NOSIZE, SWP_NOZORDER, SendMessageW, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT,
};
use windows::core::PCWSTR;

use crate::hangul_chrome::{ChromePainter, icons::Icon};

/// A spin button's ID is its field's ID plus this.
pub(crate) const SPIN: u16 = 100;
pub(crate) const BUTTON: u16 = 0x0080;
pub(crate) const EDIT: u16 = 0x0081;
pub(crate) const STATIC: u16 = 0x0082;
pub(crate) const COMBO: u16 = 0x0085;

const WS_CHILD: u32 = 0x4000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_DISABLED: u32 = 0x0800_0000;
const WS_TABSTOP: u32 = 0x0001_0000;
const WS_GROUP: u32 = 0x0002_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const ES_AUTOHSCROLL: u32 = 0x0080;
const SS_RIGHT: u32 = 0x0002;
const SS_CENTER: u32 = 0x0001;
const SS_CENTERIMAGE: u32 = 0x0200;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const BS_AUTORADIOBUTTON: u32 = 0x0009;
const BS_OWNERDRAW: u32 = 0x000B;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const UDS_ARROWKEYS: u32 = 0x0020;

/// What a control is. Positions are pixels at 96 DPI in client coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    Label,
    /// Right-aligned label, as Hangul puts captions before fields.
    LabelRight,
    /// Centred caption under an icon button.
    Caption,
    /// Bold section heading followed by a rule to `rule_end` (the control's width).
    Section,
    /// A numeric or text field without its own border; the box is painted around it.
    Field,
    /// A multi-line text field with a vertical scroll bar, boxed like `Field` (문서 요약's 키워드).
    TextArea,
    /// A spin button that steps the field `id - SPIN`.
    Spin,
    Button,
    DefaultButton,
    Check,
    Radio,
    /// A radio that heads a group of options: bold text followed by a rule to the control's
    /// right edge, as 문자열을 표로's 분리 방법 지정.
    SectionRadio,
    /// Radio that holds state for an icon button; it is never shown.
    HiddenRadio,
    Combo,
    /// A dropdown whose box also takes typed text (CBS_DROPDOWN | CBS_AUTOHSCROLL), as 글자
    /// 겹치기's 글자 크기 조절.
    EditCombo,
    /// Square icon toggle button drawn with a ribbon icon.
    IconButton(Icon),
    /// A status line for validation messages.
    Status,
    /// A button the dialog draws itself (for example a colour swatch).
    OwnerButton,
    /// An area the dialog draws itself (for example a live preview). It reports clicks (STN_CLICKED).
    OwnerStatic,
    /// A list box inside a painted light frame.
    List,
    /// A `List` where a click turns a row's selection on or off (LBS_MULTIPLESEL), as
    /// 프레젠테이션 범위's 구역 list.
    MultiList,
    /// A `List` laid out as one row of 36 × 33 tiles (LBS_MULTICOLUMN) inset 4 and 8 pixels in
    /// its frame, as 한글 선택하여 바꾸기's 한글 목록 (Hangul's ListImpl, measured 12-16).
    TileList,
}

/// [`Kind::TileList`]'s tile size and inset in its frame.
pub(crate) const TILE: (i32, i32) = (36, 33);
pub(crate) const TILE_INSET: (i32, i32) = (4, 8);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Control {
    pub(crate) id: u16,
    pub(crate) kind: Kind,
    pub(crate) rect: [i32; 4],
    pub(crate) text: &'static str,
    pub(crate) enabled: bool,
    /// Width of the unit text painted inside a field box (0 for none).
    pub(crate) unit: &'static str,
}

pub(crate) const fn c(id: u16, kind: Kind, rect: [i32; 4], text: &'static str) -> Control {
    Control { id, kind, rect, text, enabled: true, unit: "" }
}

pub(crate) const fn off(id: u16, kind: Kind, rect: [i32; 4], text: &'static str) -> Control {
    Control { id, kind, rect, text, enabled: false, unit: "" }
}

/// A field with a unit painted inside its box. Its spin button uses ID `id + SPIN`.
thread_local! {
    /// Whether the open dialog shows its mm and pt fields in 단위 표시's unit.
    static LENGTH_UNITS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Held while a dialog that converts its lengths to 단위 표시's unit is open.
pub(crate) struct LengthUnits(bool);

impl LengthUnits {
    pub(crate) fn enter() -> Self {
        Self(LENGTH_UNITS.replace(true))
    }
}

impl Drop for LengthUnits {
    fn drop(&mut self) {
        LENGTH_UNITS.set(self.0);
    }
}

pub(crate) const fn field(id: u16, rect: [i32; 4], unit: &'static str) -> Control {
    Control { id, kind: Kind::Field, rect, text: "", enabled: true, unit }
}

/// Painted decoration other than fields: tab headers and plain frames.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Decor {
    /// Tab labels starting at (x, y); the first is active and underlined in blue.
    Tabs { x: i32, y: i32, labels: &'static [&'static str] },
    /// Light grey rectangle border.
    Frame([i32; 4]),
    /// Filled light grey rectangle.
    Panel([i32; 4]),
    /// A light horizontal rule (x, y, width).
    Rule([i32; 3]),
    /// A page drawing with text lines inside a grey panel, as in 편집 용지.
    PagePreview([i32; 4]),
}

pub(crate) struct Layout {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) controls: &'static [Control],
    pub(crate) decor: &'static [Decor],
}

/// Labels without an ID get IDs from here so every control can be found and placed.
const AUTO_ID: u16 = 0x7400;

fn control_id(index: usize, control: &Control) -> u16 {
    if control.id == 0 { AUTO_ID + index as u16 } else { control.id }
}

/// Builds an in-memory dialog template for `layout`. Controls start at zero size; `place`
/// gives them their Hangul positions when the dialog opens.
pub(crate) fn template(title: &str, layout: &Layout) -> Vec<u32> {
    // WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME | DS_SETFONT
    let style: u32 = 0x8000_0000 | 0x00C0_0000 | 0x0008_0000 | 0x80 | 0x40;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, layout.controls.len() as u16, 0, 0, 0, 0, 0, 0];
    units.extend(title.encode_utf16().chain([0, 9]));
    units.extend("맑은 고딕".encode_utf16().chain([0]));
    for (index, control) in layout.controls.iter().enumerate() {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let (class, mut style): (Option<u16>, u32) = match control.kind {
            Kind::Label | Kind::Section => (Some(STATIC), SS_CENTERIMAGE),
            Kind::LabelRight => (Some(STATIC), SS_RIGHT | SS_CENTERIMAGE),
            Kind::Caption => (Some(STATIC), SS_CENTER | SS_CENTERIMAGE),
            Kind::Status => (Some(STATIC), 0),
            Kind::Field => (Some(EDIT), WS_TABSTOP | ES_AUTOHSCROLL),
            // ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN
            Kind::TextArea => (Some(EDIT), WS_TABSTOP | WS_VSCROLL | 0x0004 | 0x0040 | 0x1000),
            Kind::Spin => (None, UDS_ARROWKEYS),
            Kind::Button => (Some(BUTTON), WS_TABSTOP),
            Kind::DefaultButton => (Some(BUTTON), WS_TABSTOP | BS_DEFPUSHBUTTON),
            Kind::Check => (Some(BUTTON), WS_TABSTOP | BS_AUTOCHECKBOX),
            Kind::Radio | Kind::SectionRadio => (Some(BUTTON), WS_TABSTOP | BS_AUTORADIOBUTTON),
            Kind::HiddenRadio => (Some(BUTTON), BS_AUTORADIOBUTTON),
            Kind::Combo => (Some(COMBO), WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST),
            Kind::EditCombo => (Some(COMBO), WS_TABSTOP | WS_VSCROLL | 0x0002 | 0x0040),
            Kind::IconButton(_) | Kind::OwnerButton => (Some(BUTTON), WS_TABSTOP | BS_OWNERDRAW),
            Kind::OwnerStatic => (Some(STATIC), 0x000D | 0x0100),
            // LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT
            Kind::List => (Some(0x0083), WS_TABSTOP | WS_VSCROLL | 0x0001 | 0x0010 | 0x0040 | 0x0100),
            // The same with LBS_MULTIPLESEL.
            Kind::MultiList => (Some(0x0083), WS_TABSTOP | WS_VSCROLL | 0x0001 | 0x0008 | 0x0010 | 0x0040 | 0x0100),
            // `List`'s styles with LBS_MULTICOLUMN and a horizontal scroll bar for a long row.
            Kind::TileList => (Some(0x0083), WS_TABSTOP | 0x0010_0000 | 0x0001 | 0x0010 | 0x0040 | 0x0100 | 0x0200),
        };
        if !matches!(control.kind, Kind::HiddenRadio) {
            style |= WS_VISIBLE;
        }
        if !control.enabled {
            style |= WS_DISABLED;
        }
        if matches!(control.kind, Kind::Radio | Kind::HiddenRadio | Kind::SectionRadio) && index > 0
            && !matches!(layout.controls[index - 1].kind, Kind::Radio | Kind::HiddenRadio | Kind::SectionRadio)
        {
            style |= WS_GROUP;
        }
        let style = style | WS_CHILD;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        // Zero-sized; `place` positions everything in pixels.
        units.extend([0, 0, 0, 0]);
        units.push(control_id(index, control));
        match class {
            Some(atom) => units.extend([0xffff, atom]),
            None => units.extend("msctls_updown32".encode_utf16().chain([0])),
        }
        units.extend(control.text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

/// Per-dialog drawing resources, stored in a thread-local map by dialog handle.
struct Resources {
    dialog: HWND,
    layout: &'static Layout,
    font: HFONT,
    bold: HFONT,
    painter: Option<ChromePainter>,
    /// The highlighted label of a `Decor::Tabs` strip.
    active_tab: usize,
    /// Decor entries from this index on belong to the first tab page only.
    first_page_decor: usize,
}

/// The width a heading's bold text takes, at 13 pixels a Hangul and 7 an ASCII character.
fn label_width(text: &str) -> i32 {
    text.chars().map(|ch| if ch.is_ascii() { 7 } else { 13 }).sum()
}

fn tab_label_width(label: &str) -> i32 {
    label.chars().map(|ch| if ch.is_ascii() { 7 } else { 13 }).sum::<i32>()
}

/// The tab label under a client point (in device pixels), for dialogs whose tabs switch content.
pub(crate) fn tab_at(dialog: HWND, point_x: i32, point_y: i32) -> Option<usize> {
    let dpi = unsafe { GetDpiForWindow(dialog) }.max(96);
    let (px, py) = (point_x * 96 / dpi as i32, point_y * 96 / dpi as i32);
    with_resources(dialog, |resources| {
        resources.layout.decor.iter().find_map(|decor| {
            let Decor::Tabs { x, y, labels } = *decor else { return None };
            if !(y - 4..=y + 24).contains(&py) {
                return None;
            }
            let mut cursor = x;
            for (index, label) in labels.iter().enumerate() {
                let width = tab_label_width(label);
                if (cursor - 10..cursor + width + 10).contains(&px) {
                    return Some(index);
                }
                cursor += width + 21;
            }
            None
        })
    }).flatten()
}

/// Draws the decor entries from `from` on only while the first tab is active.
pub(crate) fn set_first_page_decor(dialog: HWND, from: usize) {
    with_resources(dialog, |resources| resources.first_page_decor = from);
}

/// Highlights tab `index` and repaints the strip.
pub(crate) fn set_active_tab(dialog: HWND, index: usize) {
    with_resources(dialog, |resources| resources.active_tab = index);
    let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(dialog), None, true) };
}

thread_local! {
    static OPEN: RefCell<Vec<Resources>> = const { RefCell::new(Vec::new()) };
}

fn scale(value: i32, dpi: u32) -> i32 {
    (i64::from(value) * i64::from(dpi.max(96)) / 96) as i32
}

/// The top-left corner that keeps `frame` inside `area`, moving it as little as possible. A frame
/// larger than the area starts at the area's top-left corner.
fn place_in_area(frame: RECT, area: RECT) -> (i32, i32) {
    let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
    let x = frame.left.min(area.right - width).max(area.left);
    let y = frame.top.min(area.bottom - height).max(area.top);
    (x, y)
}

#[cfg(test)]
mod placement_tests {
    use super::*;

    #[test]
    fn dialogs_centred_near_an_edge_stay_in_the_work_area() {
        let area = RECT { left: 0, top: 0, right: 2560, bottom: 1392 };
        let frame = |left, top| RECT { left, top, right: left + 801, bottom: top + 606 };
        // The N023 case: centred over a narrow window docked at the right edge.
        assert_eq!(place_in_area(frame(1835, 775), area), (1759, 775));
        assert_eq!(place_in_area(frame(-40, 900), area), (0, 786));
        assert_eq!(place_in_area(frame(300, 200), area), (300, 200));
        // Larger than the area: the top-left corner, where screen_fit's scrolling takes over.
        let big = RECT { left: 500, top: 500, right: 3500, bottom: 2500 };
        assert_eq!(place_in_area(big, area), (0, 0));
        let offset = RECT { left: -1920, top: 0, right: 0, bottom: 1040 };
        assert_eq!(place_in_area(frame(-500, 600), offset), (-801, 434));
    }
}

fn make_font(dpi: u32, bold: bool) -> HFONT {
    let mut font = LOGFONTW {
        lfHeight: -scale(12, dpi),
        lfWeight: if bold { 700 } else { 400 },
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    for (out, unit) in font.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
        *out = unit;
    }
    unsafe { CreateFontIndirectW(&font) }
}

/// How much of its width a one-line caption may take, in percent: a caption wider than its
/// control is set in narrower letters, down to 75%, instead of being cut off.
fn caption_percent(control: &Control, width: i32, font: HFONT, dpi: u32) -> i32 {
    let beside = match control.kind {
        Kind::Label | Kind::LabelRight | Kind::Caption => 0,
        Kind::Check | Kind::Radio => 18,
        Kind::Button | Kind::DefaultButton => 8,
        _ => return 100,
    };
    let room = scale(width - beside, dpi);
    let text: Vec<u16> = control.text.replace('&', "").encode_utf16().collect();
    let mut size = windows::Win32::Foundation::SIZE::default();
    unsafe {
        let dc = windows::Win32::Graphics::Gdi::CreateCompatibleDC(None);
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let _ = windows::Win32::Graphics::Gdi::GetTextExtentPoint32W(dc, &text, &mut size);
        SelectObject(dc, old);
        let _ = windows::Win32::Graphics::Gdi::DeleteDC(dc);
    }
    let needed = size.cx;
    if control.rect[3] >= 34 || needed <= room || room <= 0 { 100 } else { (room * 100 / needed).clamp(75, 99) }
}

/// The dialog font with letters `percent` as wide; one for each width used, kept for the process.
fn narrow_font(dpi: u32, percent: i32) -> HFONT {
    thread_local!(static FONTS: std::cell::RefCell<Vec<(u32, i32, HFONT)>> = const { std::cell::RefCell::new(Vec::new()) });
    let percent = percent / 5 * 5;
    FONTS.with_borrow_mut(|fonts| {
        if let Some((.., font)) = fonts.iter().find(|(at, width, _)| (*at, *width) == (dpi, percent)) {
            return *font;
        }
        let base = make_font(dpi, false);
        let mut font = LOGFONTW::default();
        let mut metrics = windows::Win32::Graphics::Gdi::TEXTMETRICW::default();
        unsafe {
            windows::Win32::Graphics::Gdi::GetObjectW(HGDIOBJ(base.0), size_of::<LOGFONTW>() as i32, Some((&raw mut font).cast()));
            let dc = windows::Win32::Graphics::Gdi::CreateCompatibleDC(None);
            let old = SelectObject(dc, HGDIOBJ(base.0));
            let _ = windows::Win32::Graphics::Gdi::GetTextMetricsW(dc, &mut metrics);
            SelectObject(dc, old);
            let _ = windows::Win32::Graphics::Gdi::DeleteDC(dc);
            let _ = DeleteObject(HGDIOBJ(base.0));
        }
        font.lfWidth = (metrics.tmAveCharWidth * percent / 100).max(1);
        let made = unsafe { CreateFontIndirectW(&font) };
        fonts.push((dpi, percent, made));
        made
    })
}

/// Call from WM_INITDIALOG: sizes and centres the dialog over its owner, places every control in
/// pixels and applies Hangul's font.
pub(crate) fn place(dialog: HWND, owner: Option<HWND>, layout: &'static Layout) {
    let dpi = unsafe { GetDpiForWindow(dialog) }.max(96);
    let font = make_font(dpi, false);
    let bold = make_font(dpi, true);
    for (index, control) in layout.controls.iter().enumerate() {
        let Ok(child) = (unsafe { GetDlgItem(Some(dialog), i32::from(control_id(index, control))) }) else { continue };
        let [x, y, w, h] = control.rect;
        let h = if matches!(control.kind, Kind::Combo | Kind::EditCombo) { h + 200 } else { h };
        // A section heading only covers its text so the painted rule after it stays visible.
        let w = match control.kind {
            Kind::Section => label_width(control.text) + 4,
            // A heading radio covers its circle and text; the rule follows it.
            Kind::SectionRadio => label_width(control.text) + 8,
            _ => w,
        };
        // The tiles start inside the painted frame.
        let [x, y, w, h] = match control.kind {
            Kind::TileList => [x + TILE_INSET.0, y + TILE_INSET.1, w - 2 * TILE_INSET.0, h - TILE_INSET.1],
            _ => [x, y, w, h],
        };
        let _ = unsafe { MoveWindow(child, scale(x, dpi), scale(y, dpi), scale(w, dpi), scale(h, dpi), false) };
        let chosen = if matches!(control.kind, Kind::Section | Kind::SectionRadio) { bold } else {
            match caption_percent(control, w, font, dpi) {
                100 => font,
                percent => narrow_font(dpi, percent),
            }
        };
        unsafe { SendMessageW(child, WM_SETFONT, Some(WPARAM(chosen.0 as usize)), Some(LPARAM(0))) };
        if matches!(control.kind, Kind::List | Kind::MultiList) {
            // LB_SETITEMHEIGHT: Hangul's list rows are 24 pixels.
            unsafe { SendMessageW(child, 0x01A0, Some(WPARAM(0)), Some(LPARAM(scale(24, dpi) as isize))) };
        }
        if matches!(control.kind, Kind::TileList) {
            // LB_SETITEMHEIGHT and LB_SETCOLUMNWIDTH: one row of Hangul's tiles.
            unsafe { SendMessageW(child, 0x01A0, Some(WPARAM(0)), Some(LPARAM(scale(TILE.1, dpi) as isize))) };
            unsafe { SendMessageW(child, 0x0195, Some(WPARAM(scale(TILE.0, dpi) as usize)), None) };
        }
        if matches!(control.kind, Kind::Spin) {
            // UDM_SETRANGE32 0..1000 so the up arrow reports a positive delta.
            unsafe { SendMessageW(child, 0x046F, Some(WPARAM(0)), Some(LPARAM(1000))) };
            unsafe { SendMessageW(child, 0x0467, Some(WPARAM(0)), Some(LPARAM(500))) };
            let _ = unsafe { windows::Win32::UI::Shell::SetWindowSubclass(child, Some(spin_proc), 1, 0) };
            // The button is the right end of its field's box, so it takes the box's height.
            if let Some(field) = paired_field(layout, control) {
                let _ = unsafe { MoveWindow(child, scale(x, dpi), scale(field.rect[1] - 3, dpi), scale(w, dpi), scale(field.rect[3] + 6, dpi), false) };
            }
        }
    }
    // Hangul opens with the first enabled input focused and selected; the templates list the
    // buttons first, so the dialog manager would otherwise focus the default button.
    let first_input = layout.controls.iter().enumerate()
        .find(|(_, control)| control.enabled && matches!(control.kind, Kind::Field | Kind::Combo | Kind::EditCombo));
    if let Some((index, control)) = first_input {
        if let Ok(child) = unsafe { GetDlgItem(Some(dialog), i32::from(control_id(index, control))) } {
            const WM_NEXTDLGCTL: u32 = 0x0028;
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(dialog), WM_NEXTDLGCTL, WPARAM(child.0 as usize), LPARAM(1))
            };
        }
    }
    // Hangul's dialogs have a pale blue title bar inside a blue edge (Windows 11 attributes).
    for (attribute, colour) in [(34u32, rgb(123, 164, 255)), (35, rgb(233, 240, 255))] {
        let _ = unsafe { DwmSetWindowAttribute(dialog, attribute, (&raw const colour.0).cast(), 4) };
    }
    // Client size and centring over the owner.
    let style = WINDOW_STYLE(unsafe { GetWindowLongW(dialog, GWL_STYLE) } as u32);
    let ex_style = WINDOW_EX_STYLE(unsafe { GetWindowLongW(dialog, GWL_EXSTYLE) } as u32);
    let mut frame = RECT { left: 0, top: 0, right: scale(layout.width, dpi), bottom: scale(layout.height, dpi) };
    let _ = unsafe { AdjustWindowRectEx(&mut frame, style, false, ex_style) };
    let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
    let mut anchor = RECT::default();
    let center = owner.and_then(|owner| unsafe { GetWindowRect(owner, &mut anchor) }.ok().map(|_| anchor));
    let (x, y) = center.map_or((100, 100), |r| ((r.left + r.right - width) / 2, (r.top + r.bottom - height) / 2));
    // Centred over an owner near a screen edge, the dialog would hang off the monitor (N023);
    // keep it inside the owner's work area. A dialog larger than the area scrolls (screen_fit).
    let (x, y) = crate::screen_fit::work_area(owner.unwrap_or(dialog))
        .map(|area| place_in_area(RECT { left: x, top: y, right: x + width, bottom: y + height }, area))
        .unwrap_or((x.max(0), y.max(0)));
    let _ = unsafe { SetWindowPos(dialog, None, x, y, width, height, SWP_NOZORDER) };
    let _ = SWP_NOSIZE;
    OPEN.with_borrow_mut(|open| {
        open.retain(|resources| resources.dialog != dialog);
        open.push(Resources { dialog, layout, font, bold, painter: ChromePainter::new().ok(), active_tab: 0, first_page_decor: usize::MAX });
    });
}

/// Call from WM_DESTROY (or after the modal loop) to free the dialog's fonts.
pub(crate) fn release(dialog: HWND) {
    OPEN.with_borrow_mut(|open| {
        open.retain(|resources| {
            if resources.dialog != dialog {
                return true;
            }
            unsafe {
                let _ = DeleteObject(HGDIOBJ(resources.font.0));
                let _ = DeleteObject(HGDIOBJ(resources.bold.0));
            }
            false
        });
    });
}

/// The field a spin button belongs to: the one with its ID less `SPIN`, on the same row.
fn paired_field<'a>(layout: &'a Layout, spin: &Control) -> Option<&'a Control> {
    layout.controls.iter().find(|field| {
        matches!(field.kind, Kind::Field) && field.id != 0 && field.id.wrapping_add(SPIN) == spin.id
            && (field.rect[1] - 3 - spin.rect[1]).abs() <= 3 && spin.rect[0] > field.rect[0]
    })
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(window: HWND, attribute: u32, value: *const core::ffi::c_void, size: u32) -> i32;
}

/// Paints a spin button as Hangul does: the right end of its field's box, holding two grey
/// chevrons. The control keeps its own mouse and keyboard handling.
unsafe extern "system" fn spin_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM, _id: usize, _data: usize) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    const WM_PAINT: u32 = 0x000F;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_NCDESTROY: u32 = 0x0082;
    match message {
        WM_ERASEBKGND => windows::Win32::Foundation::LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(window, &mut paint) };
            let mut area = RECT::default();
            let _ = unsafe { GetClientRect(window, &mut area) };
            let (width, height) = (area.right, area.bottom);
            let dpi = unsafe { GetDpiForWindow(window) }.max(96);
            let bottom = height - 1;
            let enabled = unsafe { GetWindowLongW(window, GWL_STYLE) } as u32 & WS_DISABLED == 0;
            unsafe {
                FillRect(hdc, &area, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                let edge = CreatePen(PS_SOLID, 1, rgb(201, 201, 201));
                let mark = CreatePen(PS_SOLID, 1, if enabled { rgb(134, 134, 134) } else { rgb(200, 200, 200) });
                let old = SelectObject(hdc, HGDIOBJ(edge.0));
                for (from, to) in [((0, 0), (width - 1, 0)), ((0, bottom), (width - 1, bottom)), ((width - 1, 1), (width - 1, bottom)), ((0, 0), (0, bottom + 1))] {
                    let _ = MoveToEx(hdc, from.0, from.1, None);
                    let _ = LineTo(hdc, to.0, to.1);
                }
                SelectObject(hdc, HGDIOBJ(mark.0));
                let (middle, reach) = (width / 2, scale(3, dpi));
                for (tip, away) in [(bottom / 4 - reach / 2 + 1, 1), (bottom * 3 / 4 + reach / 2, -1)] {
                    let _ = MoveToEx(hdc, middle - reach, tip + away * reach, None);
                    let _ = LineTo(hdc, middle, tip);
                    let _ = LineTo(hdc, middle + reach + 1, tip + away * (reach + 1));
                }
                SelectObject(hdc, old);
                let _ = DeleteObject(HGDIOBJ(edge.0));
                let _ = DeleteObject(HGDIOBJ(mark.0));
            }
            let _ = unsafe { EndPaint(window, &paint) };
            windows::Win32::Foundation::LRESULT(0)
        }
        WM_NCDESTROY => {
            let _ = unsafe { RemoveWindowSubclass(window, Some(spin_proc), 1) };
            unsafe { DefSubclassProc(window, message, word, parameter) }
        }
        _ => unsafe { DefSubclassProc(window, message, word, parameter) },
    }
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

/// Handles the messages that give the dialog Hangul's look. Returns Some(result) when handled.
pub(crate) fn handle(dialog: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> Option<isize> {
    const WM_PAINT: u32 = 0x000F;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CTLCOLORDLG: u32 = 0x0136;
    const WM_CTLCOLORSTATIC: u32 = 0x0138;
    const WM_CTLCOLORBTN: u32 = 0x0135;
    const WM_DRAWITEM: u32 = 0x002B;
    const WM_NOTIFY: u32 = 0x004E;
    match message {
        WM_CTLCOLORDLG | WM_CTLCOLORBTN => Some(unsafe { GetStockObject(WHITE_BRUSH) }.0 as isize),
        WM_CTLCOLORSTATIC => {
            let hdc = HDC(word.0 as *mut _);
            unsafe {
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, rgb(34, 34, 34));
            }
            Some(unsafe { GetStockObject(WHITE_BRUSH) }.0 as isize)
        }
        WM_PAINT => {
            paint(dialog);
            Some(0)
        }
        WM_DRAWITEM => {
            let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
            // ODT_LISTBOX
            if item.CtlType.0 == 2 {
                draw_list_item(dialog, item);
            } else {
                draw_icon_button(dialog, item);
            }
            Some(1)
        }
        WM_NOTIFY => {
            let header = unsafe { &*(parameter.0 as *const NMHDR) };
            // UDN_DELTAPOS
            if header.code == 0xFFFF_FD2E {
                #[repr(C)]
                struct NmUpDown { hdr: NMHDR, pos: i32, delta: i32 }
                let notice = unsafe { &*(parameter.0 as *const NmUpDown) };
                step_field(dialog, header.idFrom as u16, notice.delta);
                return Some(1);
            }
            None
        }
        WM_DESTROY => {
            release(dialog);
            None
        }
        _ => None,
    }
}

fn with_resources<T>(dialog: HWND, action: impl FnOnce(&mut Resources) -> T) -> Option<T> {
    OPEN.with_borrow_mut(|open| open.iter_mut().find(|resources| resources.dialog == dialog).map(action))
}

fn paint(dialog: HWND) {
    let mut paint = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(dialog, &mut paint) };
    let dpi = unsafe { GetDpiForWindow(dialog) }.max(96);
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(dialog, &mut client) };
    unsafe { FillRect(hdc, &client, HBRUSH(GetStockObject(WHITE_BRUSH).0)) };
    with_resources(dialog, |resources| {
        let s = |value: i32| scale(value, dpi);
        let edge = unsafe { CreatePen(PS_SOLID, 1, rgb(217, 217, 217)) };
        let field_edge = unsafe { CreatePen(PS_SOLID, 1, rgb(201, 201, 201)) };
        let rule = unsafe { CreatePen(PS_SOLID, 1, rgb(224, 224, 224)) };
        let accent = unsafe { CreatePen(PS_SOLID, s(2).max(2), rgb(20, 147, 234)) };
        let panel = unsafe { CreateSolidBrush(rgb(235, 235, 235)) };
        let old_pen = unsafe { SelectObject(hdc, HGDIOBJ(edge.0)) };
        let old_brush = unsafe { SelectObject(hdc, GetStockObject(NULL_BRUSH)) };
        for (index, decor) in resources.layout.decor.iter().enumerate() {
            if index >= resources.first_page_decor && resources.active_tab != 0 {
                continue;
            }
            match *decor {
                Decor::Frame([x, y, w, h]) => unsafe {
                    SelectObject(hdc, HGDIOBJ(edge.0));
                    let _ = Rectangle(hdc, s(x), s(y), s(x + w), s(y + h));
                },
                Decor::Panel([x, y, w, h]) => unsafe {
                    FillRect(hdc, &RECT { left: s(x), top: s(y), right: s(x + w), bottom: s(y + h) }, panel);
                },
                Decor::Rule([x, y, w]) => unsafe {
                    SelectObject(hdc, HGDIOBJ(rule.0));
                    let _ = MoveToEx(hdc, s(x), s(y), None);
                    let _ = LineTo(hdc, s(x + w), s(y));
                },
                Decor::PagePreview([x, y, w, h]) => unsafe {
                    FillRect(hdc, &RECT { left: s(x), top: s(y), right: s(x + w), bottom: s(y + h) }, panel);
                    // A portrait page with body lines, centred in the panel.
                    let (pw, ph) = (s(84), s(118));
                    let (px, py) = (s(x) + (s(w) - pw) / 2, s(y) + (s(h) - ph) / 2);
                    let ink = CreatePen(PS_SOLID, 1, rgb(60, 60, 60));
                    SelectObject(hdc, HGDIOBJ(ink.0));
                    SelectObject(hdc, GetStockObject(WHITE_BRUSH));
                    let _ = Rectangle(hdc, px, py, px + pw, py + ph);
                    SelectObject(hdc, GetStockObject(NULL_BRUSH));
                    for row in 0..18 {
                        let line_y = py + s(14) + row * s(5);
                        let right = if row % 4 == 3 { px + pw - s(36) } else { px + pw - s(14) };
                        let _ = MoveToEx(hdc, px + s(14), line_y, None);
                        let _ = LineTo(hdc, right, line_y);
                    }
                    SelectObject(hdc, HGDIOBJ(edge.0));
                    let _ = DeleteObject(HGDIOBJ(ink.0));
                },
                Decor::Tabs { x, y, labels } => unsafe {
                    SelectObject(hdc, HGDIOBJ(resources.font.0));
                    SetBkMode(hdc, TRANSPARENT);
                    let mut cursor = x;
                    let active = resources.active_tab;
                    for (index, label) in labels.iter().enumerate() {
                        let mut text: Vec<u16> = label.encode_utf16().collect();
                        let width = tab_label_width(label);
                        SetTextColor(hdc, if index == active { rgb(20, 147, 234) } else { rgb(34, 34, 34) });
                        let mut area = RECT { left: s(cursor), top: s(y), right: s(cursor + width + 4), bottom: s(y + 20) };
                        DrawTextW(hdc, &mut text, &mut area, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                        if index == active {
                            SelectObject(hdc, HGDIOBJ(accent.0));
                            let _ = MoveToEx(hdc, s(cursor - 10), s(y + 22), None);
                            let _ = LineTo(hdc, s(cursor + width + 10), s(y + 22));
                        }
                        if index + 1 < labels.len() {
                            SelectObject(hdc, HGDIOBJ(rule.0));
                            let _ = MoveToEx(hdc, s(cursor + width + 10), s(y + 5), None);
                            let _ = LineTo(hdc, s(cursor + width + 10), s(y + 16));
                        }
                        cursor += width + 21;
                    }
                },
            }
        }
        for (index, control) in resources.layout.controls.iter().enumerate() {
            let [x, y, w, h] = control.rect;
            // Controls on a hidden tab page get no box or rule.
            let shown = unsafe { GetDlgItem(Some(resources.dialog), i32::from(control_id(index, control))) }
                .is_ok_and(|child| unsafe { GetWindowLongW(child, GWL_STYLE) } as u32 & WS_VISIBLE != 0);
            if !shown && !matches!(control.kind, Kind::HiddenRadio) {
                continue;
            }
            match control.kind {
                Kind::Section => unsafe {
                    // The rule starts after the heading text and runs to the control's right edge.
                    let text_width = control.text.chars().map(|ch| if ch.is_ascii() { 7 } else { 13 }).sum::<i32>();
                    // A heading no wider than its text has no rule, as 프린터 선택 in 인쇄.
                    if w > text_width + 8 {
                        SelectObject(hdc, HGDIOBJ(rule.0));
                        let _ = MoveToEx(hdc, s(x + text_width + 8), s(y + h / 2), None);
                        let _ = LineTo(hdc, s(x + w), s(y + h / 2));
                    }
                },
                Kind::SectionRadio => unsafe {
                    // Hangul's rule starts ten pixels after the radio's circle and text.
                    SelectObject(hdc, HGDIOBJ(rule.0));
                    let _ = MoveToEx(hdc, s(x + label_width(control.text) + 18), s(y + h / 2), None);
                    let _ = LineTo(hdc, s(x + w), s(y + h / 2));
                },
                Kind::List | Kind::MultiList | Kind::TileList => unsafe {
                    SelectObject(hdc, HGDIOBJ(edge.0));
                    let _ = Rectangle(hdc, s(x - 1), s(y - 1), s(x + w + 1), s(y + h + 1));
                },
                Kind::TextArea => unsafe {
                    SelectObject(hdc, HGDIOBJ(field_edge.0));
                    let _ = RoundRect(hdc, s(x - 4), s(y - 3), s(x + w + 4), s(y + h + 3), s(4), s(4));
                },
                Kind::Field => unsafe {
                    SelectObject(hdc, HGDIOBJ(field_edge.0));
                    let unit_width = if control.unit.is_empty() { 0 } else { 24 };
                    // A field with a spin button shares one box with it.
                    let spin = resources.layout.controls.iter()
                        .find(|other| matches!(other.kind, Kind::Spin) && paired_field(resources.layout, other).is_some_and(|field| std::ptr::eq(field, control)));
                    let right = spin.map_or(x + w + unit_width + 4, |spin| spin.rect[0] + spin.rect[2]);
                    let _ = RoundRect(hdc, s(x - 4), s(y - 3), s(right), s(y + h + 3), s(4), s(4));
                    if !control.unit.is_empty() {
                        SelectObject(hdc, HGDIOBJ(resources.font.0));
                        SetBkMode(hdc, TRANSPARENT);
                        SetTextColor(hdc, rgb(34, 34, 34));
                        // 단위 표시: a dialog that converts lengths shows the chosen unit.
                        let unit = if LENGTH_UNITS.get() && matches!(control.unit, "mm" | "pt") {
                            crate::phrases::length_unit(control.unit).0
                        } else {
                            control.unit
                        };
                        let mut text: Vec<u16> = unit.encode_utf16().collect();
                        let mut area = RECT { left: s(x + w + 2), top: s(y), right: s(x + w + unit_width + 2), bottom: s(y + h) };
                        DrawTextW(hdc, &mut text, &mut area, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                    }
                },
                _ => {}
            }
            let _ = index;
        }
        unsafe {
            SelectObject(hdc, old_pen);
            SelectObject(hdc, old_brush);
            let _ = DeleteObject(HGDIOBJ(edge.0));
            let _ = DeleteObject(HGDIOBJ(field_edge.0));
            let _ = DeleteObject(HGDIOBJ(rule.0));
            let _ = DeleteObject(HGDIOBJ(accent.0));
            let _ = DeleteObject(HGDIOBJ(panel.0));
        }
    });
    let _ = unsafe { EndPaint(dialog, &paint) };
}

/// The icon toggle buttons hold their state in a "pressed" window property set by the caller.
/// A list row as Hangul draws it: dark text with a light grey band for the selection.
fn draw_list_item(dialog: HWND, item: &DRAWITEMSTRUCT) {
    let rect = item.rcItem;
    let hdc = item.hDC;
    let selected = (item.itemState.0 & ODS_SELECTED.0) != 0;
    let dpi = unsafe { GetDpiForWindow(dialog) }.max(96);
    unsafe {
        let band = CreateSolidBrush(if selected { rgb(229, 229, 229) } else { rgb(255, 255, 255) });
        FillRect(hdc, &rect, band);
        let _ = DeleteObject(HGDIOBJ(band.0));
    }
    if item.itemID == u32::MAX {
        return;
    }
    // LB_GETTEXTLEN / LB_GETTEXT
    let length = unsafe { SendMessageW(item.hwndItem, 0x018A, Some(WPARAM(item.itemID as usize)), None) }.0;
    if length <= 0 {
        return;
    }
    let mut text = vec![0_u16; length as usize + 1];
    let read = unsafe {
        SendMessageW(item.hwndItem, 0x0189, Some(WPARAM(item.itemID as usize)), Some(LPARAM(text.as_mut_ptr() as isize)))
    }.0.max(0) as usize;
    text.truncate(read);
    let font = with_resources(dialog, |resources| resources.font);
    // A disabled list (프레젠테이션 범위 under 문서 전체) greys its rows' text.
    let enabled = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(item.hwndItem) }.as_bool();
    // A tile list (LBS_MULTICOLUMN) centres each tile's text.
    let tiles = unsafe { GetWindowLongW(item.hwndItem, GWL_STYLE) } as u32 & 0x0200 != 0;
    if tiles {
        let mut text = text;
        let mut area = rect;
        unsafe {
            let old = font.map(|font| SelectObject(hdc, HGDIOBJ(font.0)));
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, if enabled { rgb(34, 34, 34) } else { rgb(160, 160, 160) });
            DrawTextW(hdc, &mut text, &mut area, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            if let Some(old) = old {
                SelectObject(hdc, old);
            }
        }
        return;
    }
    unsafe {
        let old = font.map(|font| SelectObject(hdc, HGDIOBJ(font.0)));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, if enabled { rgb(34, 34, 34) } else { rgb(160, 160, 160) });
        // Text after a tab goes in a second column at 65% of the row, as 스타일's 단축키; with two
        // tabs the columns start at 48% and 71%, as 매크로's 이름, 종류 and 단축키.
        let columns: Vec<Vec<u16>> = text.split(|&unit| unit == 9).map(<[u16]>::to_vec).collect();
        let starts: &[i32] = if columns.len() > 2 { &[0, 48, 71] } else { &[0, 65] };
        for (index, (column, start)) in columns.into_iter().zip(starts).enumerate() {
            // DrawTextW reads an empty column's dangling buffer; there is nothing to draw anyway.
            if column.is_empty() {
                continue;
            }
            let mut column = column;
            let left = if index == 0 { rect.left + scale(10, dpi) } else { rect.left + (rect.right - rect.left) * start / 100 };
            let mut area = RECT { left, ..rect };
            DrawTextW(hdc, &mut column, &mut area, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        }
        if let Some(old) = old {
            SelectObject(hdc, old);
        }
    }
}

fn draw_icon_button(dialog: HWND, item: &DRAWITEMSTRUCT) {
    let id = item.CtlID as u16;
    let pressed = is_pressed(item.hwndItem) || (item.itemState.0 & ODS_SELECTED.0) != 0;
    let disabled = (item.itemState.0 & ODS_DISABLED.0) != 0;
    let dpi = unsafe { GetDpiForWindow(dialog) }.max(96);
    let rect = item.rcItem;
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    with_resources(dialog, |resources| {
        let icon = resources.layout.controls.iter().find_map(|control| match control.kind {
            Kind::IconButton(icon) if control.id == id => Some(icon),
            _ => None,
        });
        let Some(icon) = icon else { return };
        let Some(painter) = resources.painter.as_mut() else { return };
        let _ = painter.paint(item.hDC, width, height, dpi, |canvas| {
            use crate::hangul_chrome::{Rect, rgb as color};
            canvas.clear(color(255, 255, 255));
            let frame = Rect::new(0.0, 0.0, canvas.width, canvas.height);
            if pressed {
                canvas.fill(frame, color(224, 223, 223));
                canvas.outline(frame, color(170, 170, 170), 1.0);
            } else {
                canvas.outline(frame, color(204, 204, 204), 1.0);
            }
            let size = 24.0;
            crate::hangul_chrome::icons::draw(canvas, icon, (canvas.width - size) / 2.0, (canvas.height - size) / 2.0, size, !disabled);
        });
    });
}

const PRESSED: PCWSTR = windows::core::w!("JueonyPressed");

/// Whether the icon button `id` shows pressed (see `set_pressed`).
pub(crate) fn pressed(dialog: HWND, id: u16) -> bool {
    unsafe { GetDlgItem(Some(dialog), i32::from(id)) }.is_ok_and(is_pressed)
}

fn is_pressed(button: HWND) -> bool {
    !unsafe { windows::Win32::UI::WindowsAndMessaging::GetPropW(button, PRESSED) }.0.is_null()
}

/// Marks an icon button as pressed (selected) or not and repaints it.
pub(crate) fn set_pressed(dialog: HWND, id: u16, pressed: bool) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{RemovePropW, SetPropW};
    let Ok(button) = (unsafe { GetDlgItem(Some(dialog), i32::from(id)) }) else { return };
    unsafe {
        if pressed {
            let _ = SetPropW(button, PRESSED, Some(HANDLE(1 as *mut _)));
        } else {
            let _ = RemovePropW(button, PRESSED);
        }
        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(button), None, true);
    }
}

/// Steps the numeric field before a spin button: by 1 for whole numbers, by 0.5 otherwise.
fn step_field(dialog: HWND, spin: u16, delta: i32) {
    let field = spin.wrapping_sub(SPIN);
    let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), i32::from(field)) }) else { return };
    let mut buffer = [0_u16; 64];
    let length = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(edit, &mut buffer) } as usize;
    let text = String::from_utf16_lossy(&buffer[..length]);
    let Ok(value) = text.trim().parse::<f64>() else { return };
    let decimals = text.trim().split_once('.').map_or(0, |(_, fraction)| fraction.len());
    let step = if decimals == 0 { 1.0 } else { 0.5 };
    let next = (value + f64::from(delta.signum()) * step).max(0.0);
    let formatted = if decimals == 0 { format!("{next:.0}") } else { format!("{next:.decimals$}") };
    let wide: Vec<u16> = formatted.encode_utf16().chain([0]).collect();
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(edit, PCWSTR(wide.as_ptr())) };
}

/// Fills a dropdown list and selects one entry.
pub(crate) fn fill_combo(dialog: HWND, id: u16, entries: &[&str], selected: usize) {
    const CB_ADDSTRING: u32 = 0x0143;
    const CB_SETCURSEL: u32 = 0x014E;
    let Ok(combo) = (unsafe { GetDlgItem(Some(dialog), i32::from(id)) }) else { return };
    for entry in entries {
        let wide: Vec<u16> = entry.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(selected)), None) };
}

/// The selected index of a dropdown list.
pub(crate) fn combo_selection(dialog: HWND, id: u16) -> Option<usize> {
    const CB_GETCURSEL: u32 = 0x0147;
    let combo = unsafe { GetDlgItem(Some(dialog), i32::from(id)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(combo, CB_GETCURSEL, None, None) }.0).ok()
}

/// The standard bottom row of every Hangul dialog: 대화 상자 설정 and 구성….
pub(crate) const fn settings_row(y: i32, width: i32) -> [Control; 3] {
    [
        c(0, Kind::Label, [16, y, 76, 23], "대화 상자 설정"),
        c(0x73F0, Kind::Combo, [95, y, width - 155, 23], ""),
        off(0x73F1, Kind::Button, [width - 52, y, 46, 23], "구성..."),
    ]
}

pub(crate) fn fill_settings_row(dialog: HWND) {
    fill_combo(dialog, 0x73F0, &["사용자 지정"], 0);
}
