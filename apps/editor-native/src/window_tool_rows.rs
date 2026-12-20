//! 도구 상자 (보기 > 도구 상자, 도구 > 사용자 설정): a bar whose buttons were chosen in 사용자 설정 is a row
//! of icon buttons between the ribbon and the ruler. 기본 and 서식 are the ribbon's own two bars until
//! their buttons are changed; then they are drawn here too.

use super::*;
use crate::customize::{self, COLOUR_BUTTON, FONT_BOX, HIGHLIGHT_BUTTON, LANGUAGE_BOX, SEPARATOR, SIZE_BOX, SPACING_BOX, STYLE_BOX};
use crate::hangul_chrome::icons::{self, Icon};
use crate::hangul_chrome::palette::{DISABLED, FIELD_EDGE, HOT, MUTED, RIBBON, SEPARATOR as LINE, TEXT};
use crate::hangul_chrome::{Align, Canvas, ChromePainter, Font, Rect as RowRect};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetParent, MF_GRAYED, MF_STRING, SendMessageW, TrackPopupMenu, WS_CHILD, WS_VISIBLE,
};

const ROW_CLASS: PCWSTR = w!("JueonyToolRows");
/// One row's height, in DIPs.
const ROW: f32 = 30.0;

#[derive(Default)]
pub(super) struct ToolRows {
    hwnd: Cell<Option<HWND>>,
    painter: RefCell<Option<ChromePainter>>,
    /// Where each button is, with its item, as last painted.
    hits: RefCell<Vec<(RowRect, u16)>>,
    /// The items a row has no room for, behind its ».
    more: RefCell<Vec<(RowRect, Vec<u16>)>>,
    hot: Cell<Option<usize>>,
}

fn register_class() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(row_proc),
            hInstance: HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: ROW_CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

fn menu_command(id: u16) -> Option<MenuCommand> {
    MenuCommand::from_window_message(WPARAM(usize::from(id)), LPARAM(0))
}

/// The icon of a bar item; commands without one show their name.
fn item_icon(id: u16) -> Option<Icon> {
    match id {
        COLOUR_BUTTON => Some(Icon::FontColor),
        HIGHLIGHT_BUTTON => Some(Icon::Highlight),
        _ => match menu_command(id)? {
            MenuCommand::Bold => Some(Icon::Bold),
            MenuCommand::Italic => Some(Icon::Italic),
            MenuCommand::Underline => Some(Icon::Underline),
            MenuCommand::BodySuperscript => Some(Icon::Superscript),
            MenuCommand::BodySubscript => Some(Icon::Subscript),
            MenuCommand::ParagraphJustify => Some(Icon::AlignJustify),
            MenuCommand::ParagraphLeft => Some(Icon::AlignLeft),
            MenuCommand::ParagraphCenter => Some(Icon::AlignCenter),
            MenuCommand::ParagraphRight => Some(Icon::AlignRight),
            MenuCommand::ParagraphDistribute => Some(Icon::AlignDistribute),
            MenuCommand::ParagraphSplit => Some(Icon::AlignSplit),
            MenuCommand::Find => Some(Icon::Find),
            MenuCommand::Replace => Some(Icon::Replace),
            MenuCommand::InsertTable => Some(Icon::Table),
            MenuCommand::InsertPng => Some(Icon::Picture),
            MenuCommand::InsertPageBreak => Some(Icon::PageBreak),
            MenuCommand::CharacterShapeDialog => Some(Icon::CharShape),
            MenuCommand::ParagraphShapeDialog => Some(Icon::ParaShape),
            MenuCommand::SpellingCheck => Some(Icon::Spelling),
            MenuCommand::AddFootnote => Some(Icon::Footnote),
            MenuCommand::AddEndnote => Some(Icon::Endnote),
            MenuCommand::InsertBodyMemo => Some(Icon::NewMemo),
            MenuCommand::InsertHyperlink => Some(Icon::Hyperlink),
            MenuCommand::Preferences => Some(Icon::Preferences),
            MenuCommand::ConvertHanja => Some(Icon::Hanja),
            MenuCommand::FitPage => Some(Icon::FitPage),
            MenuCommand::FitWidth => Some(Icon::FitWidth),
            MenuCommand::ZoomIn => Some(Icon::ZoomIn),
            MenuCommand::ZoomOut => Some(Icon::ZoomOut),
            command => super::window_chrome::file_menu_icon(command),
        },
    }
}

/// The width of a list box among the buttons; none for a button.
fn box_width(id: u16) -> Option<f32> {
    match id {
        STYLE_BOX => Some(100.0),
        LANGUAGE_BOX => Some(58.0),
        FONT_BOX => Some(128.0),
        SIZE_BOX => Some(56.0),
        SPACING_BOX => Some(64.0),
        _ => None,
    }
}

impl WindowState {
    /// Makes the window the rows are drawn in, when a bar has buttons of its own.
    pub(super) fn restore_tool_rows(&self, owner: HWND) {
        if !self.chrome_attached() {
            return;
        }
        if self.tool_rows.hwnd.get().is_none() && !customize::rows().is_empty() && register_class() {
            let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| HINSTANCE(module.0));
            let made = unsafe {
                CreateWindowExW(WINDOW_EX_STYLE::default(), ROW_CLASS, None, WS_CHILD | WS_VISIBLE, 0, 0, 0, 0, Some(owner), None, instance, None)
            };
            self.tool_rows.hwnd.set(made.ok());
            self.tool_rows.painter.replace(ChromePainter::new().ok());
        }
        self.layout_chat_pane(owner);
        self.refresh_chrome();
    }

    /// The rows' height in pixels: nothing in 전체 화면 or before their window is there.
    pub(super) fn tool_rows_px(&self, owner: HWND) -> i32 {
        if self.tool_rows.hwnd.get().is_none() || self.is_full_screen() {
            return 0;
        }
        (customize::rows().len() as f32 * ROW * dpi(owner) as f32 / 96.0).round() as i32
    }

    /// Places the rows under the ribbon, which ends at `top`.
    pub(super) fn layout_tool_rows(&self, owner: HWND, top: i32, width: i32) {
        let Some(hwnd) = self.tool_rows.hwnd.get() else { return };
        unsafe {
            let _ = SetWindowPos(hwnd, None, 0, top, width, self.tool_rows_px(owner), SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    pub(super) fn refresh_tool_rows(&self) {
        if let Some(hwnd) = self.tool_rows.hwnd.get() {
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
    }

    /// 보기 > 도구 상자: shows or hides one bar.
    pub(super) fn toggle_tool_bar(&self, owner: HWND, bar: usize) {
        customize::toggle_bar(bar);
        self.restore_tool_rows(owner);
    }

    /// 사용자 설정: the tool bars, menus and keys.
    pub(super) fn customize_toolbars(&self, owner: HWND) {
        if self.file_prompt.get() {
            return;
        }
        self.file_prompt.set(true);
        let chosen = crate::customize_dialog::show(
            owner, customize::setup(), self.customizable_menus(), super::window_hangul_shortcuts::built_in_shortcut,
        );
        self.end_file_prompt(owner);
        let _ = unsafe { SetFocus(Some(owner)) };
        let Some(setup) = chosen else { return };
        if !customize::save(setup) {
            self.set_notice(owner, "사용자 설정을 저장하지 못했습니다. 이번 실행에만 적용합니다.");
        }
        self.restore_tool_rows(owner);
    }

    /// What a list box of a bar shows.
    fn box_text(&self, id: u16) -> String {
        let Ok(preview) = self.preview.try_borrow() else { return String::new() };
        let summary = preview.caret_format_summary_in(self.chrome_font_language().saturating_sub(1));
        match id {
            STYLE_BOX => preview.caret_style_name().unwrap_or_else(|| "바탕글".to_owned()),
            LANGUAGE_BOX => super::window_chrome::FONT_LANGUAGES[self.chrome_font_language().min(7)].to_owned(),
            FONT_BOX => summary.map(|(font, _, _)| font).unwrap_or_default(),
            SIZE_BOX => summary.map(|(_, size, _)| format!("{:.1}", f64::from(size) / 100.0)).unwrap_or_default(),
            _ => summary.map(|(_, _, spacing)| format!("{spacing} %")).unwrap_or_default(),
        }
    }

    fn paint_tool_rows(&self, hwnd: HWND) {
        let mut paint = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(hwnd, &mut client) };
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let rows = customize::rows();
        let (mut hits, mut more) = (Vec::new(), Vec::new());
        if let Some(painter) = self.tool_rows.painter.borrow_mut().as_mut() {
            let _skin = crate::hangul_chrome::SkinScope::enter();
            let _ = painter.paint(hdc, client.right, client.bottom, dpi, |canvas| {
                canvas.clear(RIBBON);
                for (index, items) in rows.iter().enumerate() {
                    self.paint_tool_row(canvas, index as f32 * ROW, items, &mut hits, &mut more);
                }
            });
        }
        let _ = unsafe { EndPaint(hwnd, &paint) };
        self.tool_rows.hits.replace(hits);
        self.tool_rows.more.replace(more);
    }

    fn paint_tool_row(
        &self, canvas: &Canvas<'_>, top: f32, items: &[u16], hits: &mut Vec<(RowRect, u16)>, more: &mut Vec<(RowRect, Vec<u16>)>,
    ) {
        canvas.hline(0.0, canvas.width, top, LINE);
        let (line_top, line_bottom) = (top + 4.0, top + ROW - 2.0);
        let mut x = 10.0;
        for (place, &id) in items.iter().enumerate() {
            let icon = item_icon(id);
            let name = if id == SEPARATOR || icon.is_some() || box_width(id).is_some() { String::new() } else { customize::item_name(id) };
            let width = if id == SEPARATOR { 7.0 } else {
                box_width(id).unwrap_or_else(|| if icon.is_some() { 24.0 } else { canvas.text_width(&name, Font::Label) + 14.0 })
            };
            if x + width > canvas.width - 24.0 {
                // The rest goes behind a », as on Hangul's bars.
                let arrow = RowRect::new(canvas.width - 22.0, line_top, canvas.width - 4.0, line_bottom);
                canvas.text("»", arrow, Font::Menu, Align::Center, MUTED);
                more.push((arrow, items[place..].iter().copied().filter(|id| *id != SEPARATOR).collect()));
                break;
            }
            let rect = RowRect::new(x, line_top, x + width, line_bottom);
            x += width + 2.0;
            if id == SEPARATOR {
                canvas.vline(rect.left + 3.0, line_top + 3.0, line_bottom - 3.0, LINE);
                continue;
            }
            let enabled = menu_command(id).is_none_or(|command| self.chrome_available(command) && crate::optional_modules::allows(command));
            let hot = self.tool_rows.hot.get() == Some(hits.len());
            if box_width(id).is_some() {
                canvas.fill(rect, crate::hangul_chrome::palette::PAPER);
                canvas.outline(rect, FIELD_EDGE, 1.0);
                canvas.text(&self.box_text(id), RowRect::new(rect.left + 6.0, rect.top, rect.right - 18.0, rect.bottom), Font::Label, Align::Left, TEXT);
                canvas.chevron(rect.right - 10.0, (rect.top + rect.bottom) / 2.0, MUTED);
            } else {
                if hot && enabled {
                    canvas.round_fill(rect, 3.0, HOT);
                }
                match icon {
                    Some(icon) => icons::draw(canvas, icon, rect.left + 4.0, rect.top + 4.0, 16.0, enabled),
                    None => canvas.text(&name, rect, Font::Label, Align::Center, if enabled { TEXT } else { DISABLED }),
                }
            }
            hits.push((rect, id));
        }
    }

    fn tool_row_point(&self, hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
        let scale = 96.0 / unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
        ((lparam.0 & 0xFFFF) as i16 as f32 * scale, ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 * scale)
    }

    fn press_tool_row(&self, owner: HWND, hwnd: HWND, lparam: LPARAM) {
        let (x, y) = self.tool_row_point(hwnd, lparam);
        let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
        let below = |rect: RowRect| POINT { x: (rect.left * scale) as i32, y: (rect.bottom * scale) as i32 };
        let hit = self.tool_rows.hits.borrow().iter().find(|(rect, _)| rect.contains(x, y)).copied();
        if let Some((rect, id)) = hit {
            return self.run_tool_item(owner, hwnd, id, below(rect));
        }
        let rest = self.tool_rows.more.borrow().iter().find(|(rect, _)| rect.contains(x, y)).cloned();
        let Some((rect, items)) = rest else { return };
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        for (index, id) in items.iter().enumerate() {
            let wide: Vec<u16> = customize::item_name(*id).encode_utf16().chain([0]).collect();
            let enabled = menu_command(*id).is_none_or(|command| self.chrome_available(command) && crate::optional_modules::allows(command));
            let _ = unsafe { AppendMenuW(menu, if enabled { MF_STRING } else { MF_STRING | MF_GRAYED }, index + 1, PCWSTR(wide.as_ptr())) };
        }
        let mut point = below(rect);
        let _ = unsafe { ClientToScreen(hwnd, &mut point) };
        use windows::Win32::UI::WindowsAndMessaging::{TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN};
        let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTALIGN, point.x, point.y, None, owner, None) };
        let _ = unsafe { DestroyMenu(menu) };
        if let Some(id) = usize::try_from(chosen.0).ok().and_then(|chosen| chosen.checked_sub(1)).and_then(|index| items.get(index)) {
            self.run_tool_item(owner, hwnd, *id, below(rect));
        }
    }

    fn run_tool_item(&self, owner: HWND, source: HWND, id: u16, anchor: POINT) {
        match id {
            STYLE_BOX => self.bar_command(owner, MenuCommand::ParagraphStyle),
            LANGUAGE_BOX => self.chrome_font_language_list(source, anchor),
            FONT_BOX => self.chrome_font_list(owner, source, anchor),
            SIZE_BOX => self.chrome_size_list(owner, source, anchor),
            SPACING_BOX => self.chrome_line_spacing_list(owner, source, anchor),
            COLOUR_BUTTON => self.chrome_color_list(owner, source, anchor),
            HIGHLIGHT_BUTTON => self.chrome_highlight_list(owner, source, anchor),
            _ => {
                if let Some(command) = menu_command(id).filter(|command| self.chrome_available(*command)) {
                    self.bar_command(owner, command);
                }
            }
        }
        self.refresh_chrome();
    }

    fn bar_command(&self, owner: HWND, command: MenuCommand) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
    }

    fn move_over_tool_rows(&self, owner: HWND, hwnd: HWND, lparam: LPARAM) {
        use crate::hangul_chrome::ribbon::{Action, Hit};
        let (x, y) = self.tool_row_point(hwnd, lparam);
        let hit = self.tool_rows.hits.borrow().iter().enumerate().find(|(_, (rect, _))| rect.contains(x, y)).map(|(index, hit)| (index, *hit));
        let hot = hit.map(|(index, _)| index);
        if hot == self.tool_rows.hot.replace(hot) {
            return;
        }
        let tip = hit.and_then(|(_, (rect, id))| Some(Hit { rect, action: Action::Command(menu_command(id)?) }));
        super::window_chrome::show_chrome_tip(owner, hwnd, tip);
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut track) };
    }
}

unsafe extern "system" fn row_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let owner = unsafe { GetParent(hwnd) }.unwrap_or_default();
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
    let Some(state) = state else { return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) } };
    match message {
        // 글꼴 미리 보기: the font list's owner-drawn rows.
        0x002C if super::window_chrome::measure_font_item(hwnd, lparam) => return LRESULT(1),
        0x002B if super::window_chrome::draw_font_item(lparam) => return LRESULT(1),
        WM_PAINT => state.paint_tool_rows(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => {
            super::window_chrome::show_chrome_tip(owner, hwnd, None);
            state.press_tool_row(owner, hwnd, lparam);
        }
        WM_MOUSEMOVE => state.move_over_tool_rows(owner, hwnd, lparam),
        // WM_MOUSELEAVE
        0x02A3 => {
            super::window_chrome::show_chrome_tip(owner, hwnd, None);
            if state.tool_rows.hot.take().is_some() {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}
