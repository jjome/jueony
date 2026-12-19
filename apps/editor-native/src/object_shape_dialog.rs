//! 그리기 개체 넣기: the shapes of `object_shapes` by group, each drawn on its own button.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect, FrameRect,
    HGDIOBJ, InvalidateRect, PS_SOLID, Polygon, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, IDCANCEL, IDOK, SW_HIDE, SW_SHOWNA, ShowWindow, WM_CLOSE, WM_COMMAND,
    WM_DRAWITEM, WM_INITDIALOG,
};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c};
use crate::object_shapes::{GROUPS, outline};

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const GROUP: u16 = 3800;
const SHAPE: u16 = 3810;
const SHAPES: u16 = 18;

const fn shape(index: u16) -> Control {
    let (column, row) = ((index % 6) as i32, (index / 6) as i32);
    c(SHAPE + index, Kind::OwnerButton, [16 + column * 86, 52 + row * 92, 82, 88], "")
}

static LAYOUT: Layout = Layout { width: 630, height: 340, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 22] = [
    c(OK, Kind::DefaultButton, [540, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [540, 45, 80, 28], "취소"),
    c(0, Kind::Label, [16, 18, 60, 20], "꾸러미"),
    c(GROUP, Kind::Combo, [80, 15, 200, 24], ""),
    shape(0), shape(1), shape(2), shape(3), shape(4), shape(5), shape(6), shape(7), shape(8), shape(9), shape(10), shape(11),
    shape(12), shape(13), shape(14), shape(15), shape(16), shape(17),
];

thread_local! {
    static CHOICE: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static RESULT: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// Shows the palette; the chosen shape's name for 넣기.
pub(crate) fn choose_shape(owner: HWND) -> Option<&'static str> {
    RESULT.set(None);
    let template = hd::template("그리기 개체 넣기", &LAYOUT);
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(1),
            )
        };
    }
    RESULT.take()
}

fn show_group(window: HWND) {
    let (group, _) = CHOICE.get();
    for index in 0..SHAPES {
        let Ok(button) = (unsafe { GetDlgItem(Some(window), i32::from(SHAPE + index)) }) else { continue };
        let shown = usize::from(index) < GROUPS[group].1.len();
        unsafe {
            let _ = ShowWindow(button, if shown { SW_SHOWNA } else { SW_HIDE });
            let _ = InvalidateRect(Some(button), None, true);
        }
    }
}

fn draw(item: &DRAWITEMSTRUCT) {
    let index = usize::from((item.CtlID as u16).wrapping_sub(SHAPE));
    let (group, chosen) = CHOICE.get();
    let Some(name) = GROUPS[group].1.get(index) else { return };
    let area = item.rcItem;
    unsafe {
        let ground = CreateSolidBrush(COLORREF(if index == chosen { 0x00FF_EFE0 } else { 0x00FF_FFFF }));
        FillRect(item.hDC, &area, ground);
        let edge = CreateSolidBrush(COLORREF(if index == chosen { 0x00D7_7800 } else { 0x00D0_D0D0 }));
        FrameRect(item.hDC, &area, edge);
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let side = f64::from((width - 24).min(height - 34).max(8));
        let (left, top) = (area.left + (width - side as i32) / 2, area.top + 8);
        let points: Vec<POINT> = outline(name).into_iter()
            .map(|(x, y)| POINT { x: left + (x * side / 1000.0).round() as i32, y: top + (y * side / 1000.0).round() as i32 }).collect();
        let pen = CreatePen(PS_SOLID, 1, COLORREF(0x0060_6060));
        let inside = CreateSolidBrush(COLORREF(0x00F4_E6DC));
        let (old_pen, old_brush) = (SelectObject(item.hDC, HGDIOBJ(pen.0)), SelectObject(item.hDC, HGDIOBJ(inside.0)));
        let _ = Polygon(item.hDC, &points);
        SelectObject(item.hDC, old_pen);
        SelectObject(item.hDC, old_brush);
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, COLORREF(0x0030_3030));
        let mut label: Vec<u16> = name.encode_utf16().collect();
        let mut place = RECT { left: area.left + 2, top: area.bottom - 22, right: area.right - 2, bottom: area.bottom - 3 };
        DrawTextW(item.hDC, &mut label, &mut place, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        for object in [HGDIOBJ(ground.0), HGDIOBJ(edge.0), HGDIOBJ(pen.0), HGDIOBJ(inside.0)] {
            let _ = DeleteObject(object);
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        hd::fill_combo(window, GROUP, &GROUPS.map(|(name, _)| name), CHOICE.get().0);
        show_group(window);
        return 1;
    }
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if (SHAPE..SHAPE + SHAPES).contains(&(item.CtlID as u16)) {
            draw(item);
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    let end = |id: u16| {
        let _ = unsafe { EndDialog(window, id as isize) };
        1
    };
    if message == WM_CLOSE {
        return end(CANCEL);
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => end(CANCEL),
        (OK, 0) => {
            let (group, shape) = CHOICE.get();
            RESULT.set(GROUPS[group].1.get(shape).copied());
            end(OK)
        }
        // CBN_SELCHANGE
        (GROUP, 1) => {
            CHOICE.set((hd::combo_selection(window, GROUP).unwrap_or(0).min(GROUPS.len() - 1), 0));
            show_group(window);
            1
        }
        (id, 0) if (SHAPE..SHAPE + SHAPES).contains(&id) => {
            CHOICE.set((CHOICE.get().0, usize::from(id - SHAPE)));
            show_group(window);
            1
        }
        _ => 0,
    }
}
