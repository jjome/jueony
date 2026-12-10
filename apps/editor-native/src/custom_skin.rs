//! 스킨 설정's 사용자 정의 skins, as Hangul 2024's help describes them: each has a name, an
//! 편집 창 background and six colours for the 프로그램 제목/메뉴 영역. A user skin always sits
//! on the light skin. The 사용자 정의 스킨 dialog is laid out in Hangul's style.

use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, FrameRect, GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, RDW_ALLCHILDREN, RDW_ERASE,
    RDW_FRAME, RDW_INVALIDATE, RedrawWindow, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GA_ROOTOWNER, GetAncestor, GetDlgItem, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextW, IDCANCEL, IDOK, SetWindowLongPtrW, SetWindowTextW, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, field};

/// The colours of one skin, in the order Hangul's dialog lists them.
pub(crate) const PARTS: [&str; 7] = ["배경 색", "배경 색", "제목 글자 색", "메뉴 글자 색", "메뉴 구분선 색", "오른쪽 위 아이콘 색", "선택한 메뉴 테두리 색"];
pub(crate) const EDIT: usize = 0;
pub(crate) const BACK: usize = 1;
pub(crate) const TITLE_TEXT: usize = 2;
pub(crate) const MENU_TEXT: usize = 3;
pub(crate) const SEPARATOR: usize = 4;
pub(crate) const GLYPH: usize = 5;
pub(crate) const HOT_EDGE: usize = 6;

/// The light skin's own colours: where a new user skin starts.
const LIGHT: [[u8; 3]; 7] = [[245, 245, 245], [255, 255, 255], [170, 170, 170], [34, 34, 34], [229, 227, 226], [181, 181, 181], [199, 198, 198]];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CustomSkin {
    pub(crate) name: String,
    pub(crate) colours: [[u8; 3]; 7],
}

impl CustomSkin {
    fn new(name: String) -> Self {
        Self { name, colours: LIGHT }
    }
}

/// The user's skins and which one 사용자 정의 uses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CustomSkins {
    pub(crate) skins: Vec<CustomSkin>,
    pub(crate) selected: usize,
}

impl CustomSkins {
    pub(crate) fn chosen(&self) -> Option<&CustomSkin> {
        self.skins.get(self.selected)
    }
}

thread_local! {
    static SAVED: RefCell<Option<CustomSkins>> = const { RefCell::new(None) };
    static PREVIEW: RefCell<Option<CustomSkin>> = const { RefCell::new(None) };
    static EDITING: RefCell<Option<CustomSkin>> = const { RefCell::new(None) };
    static WORKING: RefCell<CustomSkins> = RefCell::new(CustomSkins::default());
}

const FILE: &str = "custom_skins.txt";

/// The saved user skins. Tests never read the user's file.
pub(crate) fn saved() -> CustomSkins {
    SAVED.with_borrow_mut(|saved| {
        saved
            .get_or_insert_with(|| {
                let text = if cfg!(test) { None } else { crate::phrases::named_file(FILE).and_then(|path| std::fs::read_to_string(path).ok()) };
                text.map(|text| parse(&text)).unwrap_or_default()
            })
            .clone()
    })
}

pub(crate) fn save(skins: &CustomSkins) -> bool {
    SAVED.set(Some(skins.clone()));
    crate::phrases::named_file(FILE).is_some_and(|path| std::fs::write(path, format(skins)).is_ok())
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("{r:02X}{g:02X}{b:02X}")
}

fn unhex(text: &str) -> Option<[u8; 3]> {
    let value = u32::from_str_radix(text, 16).ok().filter(|_| text.len() == 6)?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// `selected=N`, then one skin a line: its name and seven colours, separated by tabs.
fn format(skins: &CustomSkins) -> String {
    let mut text = format!("selected={}\n", skins.selected);
    for skin in &skins.skins {
        let colours: Vec<String> = skin.colours.iter().map(|colour| hex(*colour)).collect();
        text.push_str(&format!("{}\t{}\n", skin.name.replace(['\t', '\r', '\n'], " "), colours.join("\t")));
    }
    text
}

fn parse(text: &str) -> CustomSkins {
    let mut skins = CustomSkins::default();
    for line in text.lines() {
        if let Some(index) = line.strip_prefix("selected=") {
            skins.selected = index.trim().parse().unwrap_or(0);
            continue;
        }
        let mut cells = line.split('\t');
        let Some(name) = cells.next().filter(|name| !name.trim().is_empty()) else { continue };
        let colours: Vec<[u8; 3]> = cells.filter_map(unhex).collect();
        if let Ok(colours) = <[[u8; 3]; 7]>::try_from(colours) {
            skins.skins.push(CustomSkin { name: name.to_owned(), colours });
        }
    }
    skins.selected = skins.selected.min(skins.skins.len().saturating_sub(1));
    skins
}

/// While 사용자 정의 스킨's 미리 보기 shows a skin, the window draws it whatever is chosen.
pub(crate) fn previewing() -> bool {
    PREVIEW.with_borrow(Option::is_some)
}

/// The user skin the window draws now, if any.
pub(crate) fn active() -> Option<CustomSkin> {
    if let Some(preview) = PREVIEW.with_borrow(Clone::clone) {
        return Some(preview);
    }
    if crate::phrases::skin() != 4 {
        return None;
    }
    saved().chosen().cloned()
}

/// The skin dialog's working copy, kept until 설정 saves it.
pub(crate) fn begin_working() {
    WORKING.set(saved());
}

pub(crate) fn working() -> CustomSkins {
    WORKING.with_borrow(Clone::clone)
}

pub(crate) fn set_working(skins: CustomSkins) {
    WORKING.set(skins);
}

/// A name for a new skin that no other skin has.
pub(crate) fn new_name(skins: &[CustomSkin]) -> String {
    (1..).map(|number| format!("사용자 스킨 {number}")).find(|name| skins.iter().all(|skin| &skin.name != name)).unwrap_or_default()
}

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const NAME: u16 = 3010;
const SWATCH: u16 = 3011;
const SHOW: u16 = 3020;

const fn part_row(index: usize, top: i32) -> [Control; 2] {
    [
        c(0, Kind::Label, [38, top + 2, 124, 20], PARTS[index]),
        c(SWATCH + index as u16, Kind::OwnerButton, [166, top, 118, 23], PARTS[index]),
    ]
}

static LAYOUT: Layout = Layout { width: 400, height: 346, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 21] = {
    let rows = [
        part_row(EDIT, 78), part_row(BACK, 144), part_row(TITLE_TEXT, 174), part_row(MENU_TEXT, 204),
        part_row(SEPARATOR, 234), part_row(GLYPH, 264), part_row(HOT_EDGE, 294),
    ];
    let head = [
        c(SET, Kind::DefaultButton, [309, 11, 80, 28], "설정(&D)"),
        c(CANCEL, Kind::Button, [309, 45, 80, 28], "취소"),
        c(SHOW, Kind::Button, [309, 79, 80, 28], "미리 보기(&P)"),
        c(0, Kind::Label, [20, 20, 100, 20], "사용자 정의 스킨"),
        field(NAME, [124, 21, 158, 18], ""),
        c(0, Kind::Section, [20, 54, 264, 16], "편집 창"),
    ];
    let mut controls = [head[0]; 21];
    let mut index = 0;
    while index < head.len() {
        controls[index] = head[index];
        index += 1;
    }
    let mut row = 0;
    while row < rows.len() {
        controls[head.len() + row * 2] = rows[row][0];
        controls[head.len() + row * 2 + 1] = rows[row][1];
        row += 1;
    }
    // The 프로그램 제목/메뉴 영역 heading sits between the 편집 창 row and the others.
    controls[head.len() + 2 * rows.len()] = c(0, Kind::Section, [20, 120, 264, 16], "프로그램 제목/메뉴 영역");
    controls
};

/// Shows 사용자 정의 스킨 for `skin`; returns the skin as set, or None when cancelled.
pub(crate) fn edit(owner: HWND, skin: CustomSkin) -> Option<CustomSkin> {
    EDITING.set(Some(skin));
    let template = hd::template("사용자 정의 스킨", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(1),
        )
    };
    if PREVIEW.take().is_some() {
        redraw_main(owner);
    }
    let edited = EDITING.take();
    edited.filter(|_| result == SET as isize)
}

fn redraw_main(window: HWND) {
    let main = unsafe { GetAncestor(window, GA_ROOTOWNER) };
    let _ = unsafe { RedrawWindow(Some(main), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN) };
}

fn read_name(window: HWND) {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(NAME)) }) else { return };
    let mut buffer = [0_u16; 64];
    let length = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    let name = String::from_utf16_lossy(&buffer[..length]).trim().to_owned();
    if !name.is_empty() {
        EDITING.with_borrow_mut(|editing| {
            if let Some(editing) = editing {
                editing.name = name;
            }
        });
    }
}

fn draw_swatch(item: &DRAWITEMSTRUCT) {
    let index = usize::from(item.CtlID as u16 - SWATCH);
    let Some([r, g, b]) = EDITING.with_borrow(|editing| editing.as_ref().map(|skin| skin.colours[index])) else { return };
    let rect = item.rcItem;
    unsafe {
        FillRect(item.hDC, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        let swatch = CreateSolidBrush(COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)));
        let inner = RECT { left: rect.left + 3, top: rect.top + 3, right: rect.right - 3, bottom: rect.bottom - 3 };
        FillRect(item.hDC, &inner, swatch);
        let _ = DeleteObject(HGDIOBJ(swatch.0));
        let edge = CreateSolidBrush(COLORREF(0x00C9_C9C9));
        FrameRect(item.hDC, &rect, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        let name = EDITING.with_borrow(|editing| editing.as_ref().map(|skin| skin.name.clone())).unwrap_or_default();
        if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(NAME)) } {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
        }
        return 1;
    }
    if unsafe { GetWindowLongPtrW(window, STATE) } == 0 {
        return 0;
    }
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if (SWATCH..SWATCH + 7).contains(&(item.CtlID as u16)) {
            draw_swatch(item);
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
    if message != WM_COMMAND || (word.0 >> 16) as u16 != 0 {
        return 0;
    }
    let id = word.0 as u16;
    match id {
        SET | CANCEL => {
            if id == SET {
                read_name(window);
            }
            let _ = unsafe { EndDialog(window, id as isize) };
            1
        }
        SHOW => {
            read_name(window);
            PREVIEW.set(EDITING.with_borrow(Clone::clone));
            redraw_main(window);
            1
        }
        id if (SWATCH..SWATCH + 7).contains(&id) => {
            let Ok(button) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return 1 };
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(button, &mut rect) }.is_err() {
                return 1;
            }
            if let Some(colour) = crate::color_palette::pick_colour(window, POINT { x: rect.left, y: rect.bottom }) {
                EDITING.with_borrow_mut(|editing| {
                    if let Some(editing) = editing {
                        editing.colours[usize::from(id - SWATCH)] = colour;
                    }
                });
                let _ = unsafe { InvalidateRect(Some(button), None, true) };
                if previewing() {
                    PREVIEW.set(EDITING.with_borrow(Clone::clone));
                    redraw_main(window);
                }
            }
            1
        }
        _ => 0,
    }
}

/// A new skin made from the light skin's colours.
pub(crate) fn fresh(skins: &[CustomSkin]) -> CustomSkin {
    CustomSkin::new(new_name(skins))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_skins_keep_their_names_colours_and_choice() {
        let mut first = CustomSkin::new("푸른 하늘".to_owned());
        first.colours[BACK] = [10, 80, 200];
        first.colours[MENU_TEXT] = [255, 255, 255];
        let second = CustomSkin::new("이름\t탭".to_owned());
        let skins = CustomSkins { skins: vec![first.clone(), second], selected: 1 };
        let back = parse(&format(&skins));
        assert_eq!(back.selected, 1);
        assert_eq!(back.skins[0], first);
        assert_eq!(back.skins[1].name, "이름 탭");
        assert_eq!(back.chosen().map(|skin| skin.colours), Some(LIGHT));
    }

    #[test]
    fn broken_lines_are_skipped_and_the_choice_stays_in_range() {
        let skins = parse("selected=5\n빈\tFFFFFF\n좋음\tF5F5F5\tFFFFFF\tAAAAAA\t222222\tE5E3E2\tB5B5B5\tC7C6C6\n");
        assert_eq!(skins.skins.len(), 1);
        assert_eq!(skins.selected, 0);
        assert_eq!(skins.chosen().map(|skin| skin.colours), Some(LIGHT));
        assert_eq!(parse("").chosen(), None);
    }

    #[test]
    fn new_skins_take_the_first_free_name_and_the_light_colours() {
        let taken = vec![CustomSkin::new("사용자 스킨 1".to_owned()), CustomSkin::new("사용자 스킨 3".to_owned())];
        let skin = fresh(&taken);
        assert_eq!(skin.name, "사용자 스킨 2");
        assert_eq!(skin.colours, LIGHT);
    }

    #[test]
    fn the_dialog_lists_every_part_once() {
        let swatches: Vec<u16> = CONTROLS.iter().filter(|control| matches!(control.kind, Kind::OwnerButton)).map(|control| control.id).collect();
        assert_eq!(swatches, (SWATCH..SWATCH + 7).collect::<Vec<_>>());
        assert!(CONTROLS.iter().any(|control| control.text == "프로그램 제목/메뉴 영역"));
        assert!(CONTROLS.iter().any(|control| control.text == "편집 창"));
    }
}
