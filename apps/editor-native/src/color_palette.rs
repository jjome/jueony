//! The colour palette Hangul drops down from 글자 색: a strip of three tabs and a picker, ten
//! theme colours, five rows of their lighter and darker shades, and ten standard colours.
//! Picking a swatch returns it; the second and third tabs and the arrow open Windows' full
//! colour chooser, standing in for Hangul's spectrum and picture tabs.
//!
//! The same palette also shows as an owner-drawn entry inside a popup submenu (프레젠테이션's 펜 색,
//! as Hangul 2024 shows it inside its quick menu): `MENU_WIDTH`, `MENU_HEIGHT`, `draw_at` and
//! `menu_pick`, where the pen nib is 색 골라내기.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect, FrameRect, GetStockObject, HBRUSH, HDC, HGDIOBJ,
    InvalidateRect, LineTo, MoveToEx, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, Rectangle, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GWLP_USERDATA, GetWindowLongPtrW, IDCANCEL, SWP_NOZORDER,
    SetWindowLongPtrW, SetWindowPos, WM_ACTIVATE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT,
};

/// Theme colours along the top row, as Hangul 2024's default theme shows them.
const THEME: [[u8; 3]; 10] = [
    [255, 255, 255], [0, 0, 0], [238, 236, 225], [31, 56, 100], [68, 114, 196],
    [237, 125, 49], [165, 165, 165], [255, 192, 0], [46, 158, 107], [155, 89, 182],
];
/// The standard colours along the bottom row.
const STANDARD: [[u8; 3]; 10] = [
    [0, 0, 0], [255, 0, 0], [255, 102, 0], [255, 255, 0], [204, 255, 0],
    [0, 128, 0], [51, 204, 255], [0, 0, 255], [0, 32, 96], [128, 0, 128],
];

const WIDTH: i32 = 236;
const HEIGHT: i32 = 180;
const LEFT: i32 = 14;
const STEP: i32 = 19;
const SWATCH: i32 = 13;
const THEME_TOP: i32 = 42;
const SHADES_TOP: i32 = 64;
const STANDARD_TOP: i32 = 152;

/// Shade `row` (0..5) of a theme colour: lighter tints first, darker shades after; white and
/// black step the other way, as in Hangul.
fn shade(base: [u8; 3], row: usize) -> [u8; 3] {
    let mix = |toward: f32, amount: f32| base.map(|channel| (f32::from(channel) + (toward - f32::from(channel)) * amount).round() as u8);
    match base {
        [255, 255, 255] => mix(0.0, [0.05, 0.15, 0.25, 0.35, 0.5][row]),
        [0, 0, 0] => mix(255.0, [0.5, 0.35, 0.25, 0.15, 0.05][row]),
        _ => match row {
            0 => mix(255.0, 0.8),
            1 => mix(255.0, 0.6),
            2 => mix(255.0, 0.4),
            3 => mix(0.0, 0.25),
            _ => mix(0.0, 0.5),
        },
    }
}

/// What a point in the palette (96-DPI pixels) picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    Colour([u8; 3]),
    /// The 팔레트 and 스펙트럼 tabs and the arrow: Windows' colour chooser.
    More,
    /// The pen nib at the right of the tabs: 색 골라내기.
    Picker,
}

/// The palette's size in 96-DPI pixels, for a menu entry that shows it.
pub(crate) const MENU_WIDTH: i32 = WIDTH;
pub(crate) const MENU_HEIGHT: i32 = HEIGHT;

/// What a click at (`x`, `y`) pixels from the top-left of a palette drawn at `dpi` picks.
pub(crate) fn menu_pick(x: i32, y: i32, dpi: u32) -> Option<Pick> {
    let dpi = dpi.max(96) as i32;
    pick_at(x * 96 / dpi, y * 96 / dpi)
}

/// Asks Windows' colour chooser, as the 팔레트 and 스펙트럼 tabs do.
pub(crate) fn more_colours(owner: HWND) -> Option<[u8; 3]> {
    choose_more(owner)
}

fn swatches() -> Vec<(RECT, [u8; 3])> {
    let mut all = Vec::new();
    let cell = |column: i32, top: i32| RECT { left: LEFT + column * STEP, top, right: LEFT + column * STEP + SWATCH, bottom: top + SWATCH };
    for (column, base) in THEME.into_iter().enumerate() {
        all.push((cell(column as i32, THEME_TOP), base));
        for row in 0..5 {
            let top = SHADES_TOP + row as i32 * (SWATCH + 2);
            all.push((cell(column as i32, top), shade(base, row)));
        }
    }
    for (column, colour) in STANDARD.into_iter().enumerate() {
        all.push((cell(column as i32, STANDARD_TOP), colour));
    }
    all
}

fn pick_at(x: i32, y: i32) -> Option<Pick> {
    let inside = |r: &RECT| (r.left - 2..r.right + 2).contains(&x) && (r.top - 1..r.bottom + 1).contains(&y);
    if let Some((_, colour)) = swatches().into_iter().find(|(r, _)| inside(r)) {
        return Some(Pick::Colour(colour));
    }
    // The spectrum and picture tabs, and the arrow after the theme row.
    let more_tabs = (6..30).contains(&y) && (76..190).contains(&x);
    let arrow = (THEME_TOP - 2..THEME_TOP + SWATCH + 2).contains(&y) && (LEFT + 10 * STEP..LEFT + 10 * STEP + 14).contains(&x);
    if more_tabs || arrow {
        return Some(Pick::More);
    }
    ((6..30).contains(&y) && (200..230).contains(&x)).then_some(Pick::Picker)
}

struct State {
    anchor: POINT,
    hover: Cell<Option<(i32, i32)>>,
    picked: Cell<Option<Pick>>,
}

/// Shows the palette with its top-left corner at `anchor` (screen pixels). Returns the chosen
/// colour, asking Windows' colour chooser when a "more colours" area is clicked.
pub(crate) fn pick_colour(owner: HWND, anchor: POINT) -> Option<[u8; 3]> {
    let state = State { anchor, hover: Cell::new(None), picked: Cell::new(None) };
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let template = template();
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    match state.picked.get()? {
        Pick::Colour(colour) => Some(colour),
        Pick::More => choose_more(owner),
        Pick::Picker => None,
    }
}

fn choose_more(owner: HWND) -> Option<[u8; 3]> {
    use windows::Win32::UI::Controls::Dialogs::{CC_FULLOPEN, CHOOSECOLORW, ChooseColorW};
    let mut custom = [COLORREF(0x00FF_FFFF); 16];
    let mut choose = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_FULLOPEN,
        ..Default::default()
    };
    if !unsafe { ChooseColorW(&mut choose) }.as_bool() {
        return None;
    }
    let value = choose.rgbResult.0;
    Some([value as u8, (value >> 8) as u8, (value >> 16) as u8])
}

fn template() -> Vec<u32> {
    // WS_POPUP | WS_BORDER | DS_SETFONT, no controls.
    let style: u32 = 0x8000_0000 | 0x0080_0000 | 0x40;
    let mut units: Vec<u16> = vec![style as u16, (style >> 16) as u16, 0, 0, 0, 0, 0, 100, 80, 0, 0];
    units.extend([0, 9]);
    units.extend("맑은 고딕".encode_utf16().chain([0]));
    if units.len() % 2 != 0 {
        units.push(0);
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const State).as_ref() }
}

fn colorref([r, g, b]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

fn paint(window: HWND, state: &State) {
    let dpi = unsafe { GetDpiForWindow(window) };
    let mut paint = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(window, &mut paint) };
    draw_at(hdc, POINT::default(), dpi, state.hover.get());
    let _ = unsafe { EndPaint(window, &paint) };
}

/// Draws the palette with its top-left corner at `origin` of `hdc`, at `dpi`, framing the swatch
/// under `hover` (96-DPI pixels from the palette's corner).
pub(crate) fn draw_at(hdc: HDC, origin: POINT, dpi: u32, hover: Option<(i32, i32)>) {
    let dpi = dpi.max(96) as i32;
    let s = |value: i32| value * dpi / 96;
    let scaled = |r: RECT| RECT {
        left: origin.x + s(r.left), top: origin.y + s(r.top), right: origin.x + s(r.right), bottom: origin.y + s(r.bottom),
    };
    let at = |x: i32, y: i32| (origin.x + s(x), origin.y + s(y));
    unsafe {
        let white = CreateSolidBrush(colorref([255, 255, 255]));
        FillRect(hdc, &scaled(RECT { left: 0, top: 0, right: WIDTH, bottom: HEIGHT }), white);
        // The tab strip: the theme tab is selected.
        let tab_fill = CreateSolidBrush(colorref([224, 224, 224]));
        let edge = CreateSolidBrush(colorref([200, 200, 200]));
        FillRect(hdc, &scaled(RECT { left: 8, top: 6, right: 68, bottom: 28 }), tab_fill);
        FrameRect(hdc, &scaled(RECT { left: 8, top: 6, right: 196, bottom: 28 }), edge);
        for x in [68, 132] {
            FillRect(hdc, &scaled(RECT { left: x, top: 6, right: x + 1, bottom: 28 }), edge);
        }
        // Tab icons: a four-square grid, a spectrum square and a picture.
        for (index, colour) in [[230, 60, 60], [60, 160, 60], [60, 110, 220], [250, 190, 40]].into_iter().enumerate() {
            let (dx, dy) = ((index % 2) as i32 * 6, (index / 2) as i32 * 6);
            let brush = CreateSolidBrush(colorref(colour));
            FillRect(hdc, &scaled(RECT { left: 32 + dx, top: 11 + dy, right: 37 + dx, bottom: 16 + dy }), brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
        for (index, colour) in [[255, 60, 60], [255, 200, 0], [60, 200, 90], [60, 120, 255]].into_iter().enumerate() {
            let brush = CreateSolidBrush(colorref(colour));
            let left = 94 + index as i32 * 3;
            FillRect(hdc, &scaled(RECT { left, top: 11, right: left + 3, bottom: 23 }), brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
        let sky = CreateSolidBrush(colorref([110, 160, 230]));
        FillRect(hdc, &scaled(RECT { left: 156, top: 11, right: 170, bottom: 23 }), sky);
        FrameRect(hdc, &scaled(RECT { left: 156, top: 11, right: 170, bottom: 23 }), edge);
        // The picker: a pen nib at the right.
        let pen = CreatePen(PS_SOLID, s(2), colorref([90, 90, 90]));
        let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
        let (x, y) = at(208, 24);
        let _ = MoveToEx(hdc, x, y, None);
        let (x, y) = at(220, 10);
        let _ = LineTo(hdc, x, y);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(HGDIOBJ(pen.0));
        // Swatches with a light outline, the hovered one framed darker.
        let outline = CreatePen(PS_SOLID, 1, colorref([190, 190, 190]));
        let strong = CreatePen(PS_SOLID, s(2), colorref([60, 60, 60]));
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        for (rect, colour) in swatches() {
            let fill = CreateSolidBrush(colorref(colour));
            let area = scaled(rect);
            FillRect(hdc, &area, fill);
            let _ = DeleteObject(HGDIOBJ(fill.0));
            let hovered = hover.is_some_and(|(x, y)| pick_at(x, y) == Some(Pick::Colour(colour))
                && (rect.left - 2..rect.right + 2).contains(&x) && (rect.top - 1..rect.bottom + 1).contains(&y));
            SelectObject(hdc, HGDIOBJ(if hovered { strong.0 } else { outline.0 }));
            let _ = Rectangle(hdc, area.left, area.top, area.right, area.bottom);
        }
        // The arrow after the theme row, and the rule above the standard colours.
        SelectObject(hdc, HGDIOBJ(outline.0));
        let arrow = scaled(RECT { left: LEFT + 10 * STEP, top: THEME_TOP, right: LEFT + 10 * STEP + 12, bottom: THEME_TOP + SWATCH });
        let _ = Rectangle(hdc, arrow.left, arrow.top, arrow.right, arrow.bottom);
        let _ = MoveToEx(hdc, arrow.left + s(4), arrow.top + s(3), None);
        let _ = LineTo(hdc, arrow.left + s(8), arrow.top + s(6));
        let _ = LineTo(hdc, arrow.left + s(4), arrow.top + s(10));
        let (x, y) = at(LEFT, STANDARD_TOP - 8);
        let _ = MoveToEx(hdc, x, y, None);
        let (x, y) = at(WIDTH - LEFT, STANDARD_TOP - 8);
        let _ = LineTo(hdc, x, y);
        SelectObject(hdc, old_brush);
        let _ = DeleteObject(HGDIOBJ(outline.0));
        let _ = DeleteObject(HGDIOBJ(strong.0));
        for brush in [white, tab_fill, edge, sky] {
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    let point = |dpi: i32| {
        let x = (parameter.0 & 0xFFFF) as i16 as i32;
        let y = ((parameter.0 >> 16) & 0xFFFF) as i16 as i32;
        (x * 96 / dpi, y * 96 / dpi)
    };
    match message {
        WM_INITDIALOG => {
            unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, parameter.0) };
            let Some(state) = state(window) else { return 1 };
            let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
            let _ = unsafe {
                SetWindowPos(window, None, state.anchor.x, state.anchor.y, WIDTH * dpi / 96 + 2, HEIGHT * dpi / 96 + 2, SWP_NOZORDER)
            };
            1
        }
        WM_PAINT => {
            if let Some(state) = state(window) {
                paint(window, state);
            }
            1
        }
        WM_MOUSEMOVE => {
            let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
            if let Some(state) = state(window) {
                state.hover.set(Some(point(dpi)));
                let _ = unsafe { InvalidateRect(Some(window), None, false) };
            }
            1
        }
        WM_LBUTTONDOWN => {
            let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
            let (x, y) = point(dpi);
            // The nib (색 골라내기) only works where the palette sits in a menu.
            if let (Some(state), Some(pick)) = (state(window), pick_at(x, y).filter(|pick| *pick != Pick::Picker)) {
                state.picked.set(Some(pick));
                let _ = unsafe { EndDialog(window, 1) };
            }
            1
        }
        // Esc, or clicking anywhere else, closes it without a choice.
        WM_COMMAND if word.0 & 0xFFFF == IDCANCEL.0 as usize => {
            let _ = unsafe { EndDialog(window, 0) };
            1
        }
        WM_ACTIVATE if word.0 & 0xFFFF == 0 => {
            let _ = unsafe { EndDialog(window, 0) };
            0
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{Pick, STANDARD, THEME, menu_pick, pick_at, shade, swatches};

    /// The palette inside 프레젠테이션's quick menu: points in the menu entry, scaled by its DPI,
    /// pick swatches, the 팔레트/스펙트럼 tabs, or the nib (색 골라내기).
    #[test]
    fn a_palette_in_a_menu_picks_by_the_entry_s_dpi() {
        let (rect, colour) = swatches()[7];
        assert_eq!(menu_pick(rect.left + 3, rect.top + 3, 96), Some(Pick::Colour(colour)));
        assert_eq!(menu_pick((rect.left + 3) * 2, (rect.top + 3) * 2, 192), Some(Pick::Colour(colour)));
        assert_eq!(menu_pick(150, 15, 96), Some(Pick::More));
        assert_eq!(menu_pick(214, 17, 96), Some(Pick::Picker));
        assert_eq!(menu_pick(428, 34, 192), Some(Pick::Picker));
        assert_eq!(menu_pick(2, 2, 96), None);
    }

    #[test]
    fn the_grid_holds_seventy_swatches_and_points_pick_them() {
        assert_eq!(swatches().len(), 70);
        let (rect, colour) = swatches()[0];
        assert_eq!(colour, THEME[0]);
        assert_eq!(pick_at(rect.left + 3, rect.top + 3), Some(Pick::Colour(THEME[0])));
        let (last, colour) = *swatches().last().unwrap();
        assert_eq!(colour, STANDARD[9]);
        assert_eq!(pick_at(last.left + 3, last.top + 3), Some(Pick::Colour(STANDARD[9])));
        assert_eq!(pick_at(100, 15), Some(Pick::More));
        assert_eq!(pick_at(2, 2), None);
    }

    #[test]
    fn shades_lighten_then_darken_and_white_and_black_step_inward() {
        assert_eq!(shade([68, 114, 196], 0), [218, 227, 243]);
        assert_eq!(shade([68, 114, 196], 4), [34, 57, 98]);
        assert_eq!(shade([255, 255, 255], 4), [128, 128, 128]);
        assert_eq!(shade([0, 0, 0], 0), [128, 128, 128]);
    }
}
