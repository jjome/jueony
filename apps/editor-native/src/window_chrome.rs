//! Hangul 2024 style chrome around the document: ribbon band, rulers, scroll bar, document tab
//! row and status bar. Each part is a child window painted by `hangul_chrome`; clicks become the
//! same `WM_COMMAND` messages the classic menu sent, so commands and their checks are unchanged.

use super::*;
use crate::hangul_chrome::ribbon::{self, Action, BottomState, Hit, RulerPage, TopState, VRulerPage};
use crate::hangul_chrome::{self, ChromePainter, Rect as ChromeRect};
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetDlgCtrlID, GetForegroundWindow, GetParent, GetSubMenu, HTCAPTION,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HTTRANSPARENT, IsZoomed, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, NCCALCSIZE_PARAMS,
    PostMessageW, SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE, SM_CXFRAME, SM_CXPADDEDBORDER, SM_CYFRAME, SWP_FRAMECHANGED, SWP_NOMOVE,
    SWP_NOSIZE, SendMessageW, GetSystemMetrics, TPM_LEFTALIGN, TPM_TOPALIGN, TrackPopupMenu, WM_NCHITTEST, WM_SYSCOMMAND,
    WS_CHILD, WS_CLIPSIBLINGS, WS_VISIBLE,
};
use windows::core::PCWSTR;

#[path = "window_ribbon.rs"]
mod window_ribbon;
pub(super) use window_ribbon::list_point;

const CHROME_CLASS: PCWSTR = w!("JueonyHangulChrome");
const FIRST_PART_ID: i32 = 0x5a01;
const WM_MOUSELEAVE: u32 = 0x02a3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Part {
    Top,
    HRuler,
    VRuler,
    VScroll,
    Bottom,
}

/// Hangul's 글꼴 언어 list: 대표 changes every script, the rest one language slot each.
pub(super) const FONT_LANGUAGES: [&str; 8] = ["대표", "한글", "영문", "한자", "일어", "외국어", "기호", "사용자"];
const PARTS: [Part; 5] = [Part::Top, Part::HRuler, Part::VRuler, Part::VScroll, Part::Bottom];

impl Part {
    fn index(self) -> usize {
        PARTS.iter().position(|part| *part == self).unwrap_or(0)
    }

    fn id(self) -> i32 {
        FIRST_PART_ID + self.index() as i32
    }

    fn from_id(id: i32) -> Option<Self> {
        PARTS.get(usize::try_from(id - FIRST_PART_ID).ok()?).copied()
    }
}

#[derive(Default)]
pub(super) struct Chrome {
    painter: RefCell<Option<ChromePainter>>,
    windows: Cell<Option<[HWND; 5]>>,
    active_tab: Cell<usize>,
    /// The tab shown before one that comes and goes took its place.
    tab_before_context: Cell<usize>,
    /// The tabs shown besides the fixed ones, and the one an editing screen brought.
    context_tabs: RefCell<Vec<usize>>,
    screen_tab: Cell<Option<usize>>,
    /// Whether the document of this version has an XML form.
    xml_form: Cell<Option<(DocumentVersion, bool)>>,
    /// The first row each gallery shows, and the paragraph styles read for theirs.
    gallery_rows: Cell<[usize; crate::hangul_chrome::items::GALLERY_COUNT]>,
    style_tiles: RefCell<Option<(DocumentVersion, Vec<(u8, String, i32)>)>>,
    /// Where the keyboard stands after Alt or F10, and whether Alt went down alone.
    key_focus: Cell<Option<ChromeRect>>,
    alt_alone: Cell<bool>,
    /// 글꼴 언어: 0 for 대표, otherwise the language slot plus one.
    font_language: Cell<usize>,
    collapsed: Cell<bool>,
    hits: RefCell<[Vec<Hit>; 5]>,
    hot: Cell<Option<(usize, ChromeRect)>>,
    /// While dragging the scroll thumb: the grab point inside the thumb as a track fraction.
    thumb_drag: Cell<Option<f32>>,
    page_count: Cell<Option<(DocumentVersion, u32)>>,
    /// The menu row entry whose dropdown is open: usize::MAX for 파일, otherwise a tab index.
    menu_open: Cell<Option<usize>>,
    /// Rendered menu item icons, deleted with the chrome.
    menu_icons: RefCell<Vec<(crate::hangul_chrome::icons::Icon, windows::Win32::Graphics::Gdi::HBITMAP)>>,
}

impl Drop for Chrome {
    fn drop(&mut self) {
        for (_, bitmap) in self.menu_icons.get_mut().drain(..) {
            let _ = unsafe { windows::Win32::Graphics::Gdi::DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(bitmap.0)) };
        }
    }
}

fn register_class() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(chrome_proc),
            hInstance: HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH::default(),
            lpszClassName: CHROME_CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

fn px(dip: f32, dpi: u32) -> i32 {
    (dip * dpi.max(1) as f32 / 96.0).round() as i32
}

impl WindowState {
    /// Creates the chrome child windows once the editor window exists.
    pub(super) fn attach_chrome(&self, owner: HWND) {
        if self.chrome.windows.get().is_some() || !register_class() {
            return;
        }
        let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| HINSTANCE(module.0));
        let mut handles = [HWND::default(); 5];
        for part in PARTS {
            let created = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), CHROME_CLASS, None,
                    WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, 0, 0, 0, 0, Some(owner),
                    Some(HMENU(std::ptr::without_provenance_mut(part.id() as usize))), instance, None,
                )
            };
            match created {
                Ok(handle) => handles[part.index()] = handle,
                Err(_) => {
                    for handle in handles.into_iter().filter(|handle| !handle.is_invalid()) {
                        let _ = unsafe { DestroyWindow(handle) };
                    }
                    return;
                }
            }
        }
        if self.chrome.painter.borrow().is_none() {
            self.chrome.painter.replace(ChromePainter::new().ok());
        }
        self.chrome.windows.set(Some(handles));
        self.chat_pane.chrome_margins.set(true);
        // DWM keeps drawing the thin window border and shadow around the extended client area.
        #[repr(C)]
        struct Margins { left: i32, right: i32, top: i32, bottom: i32 }
        windows::core::link!("dwmapi.dll" "system" fn DwmExtendFrameIntoClientArea(hwnd: HWND, margins: *const Margins) -> windows::core::HRESULT);
        let margins = Margins { left: 0, right: 0, top: 1, bottom: 0 };
        let _ = unsafe { DwmExtendFrameIntoClientArea(owner, &margins) };
        // Recompute the frame now that the drawn title row replaces the caption.
        let _ = unsafe {
            SetWindowPos(owner, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)
        };
        self.layout_chat_pane(owner);
    }

    pub(super) fn chrome_attached(&self) -> bool {
        self.chrome.windows.get().is_some()
    }

    /// Makes the whole window the client area, as Hangul does: the drawn title row replaces the
    /// caption and the content reaches the window edges. A maximized window is inset by the
    /// frame Windows places beyond the screen.
    pub(super) fn chrome_nccalcsize(&self, owner: HWND, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        if wparam.0 == 0 || !self.chrome_attached() {
            return None;
        }
        if unsafe { IsZoomed(owner) }.as_bool() {
            let params = unsafe { &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS) };
            let frame_x = unsafe { GetSystemMetrics(SM_CXFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) };
            let frame_y = unsafe { GetSystemMetrics(SM_CYFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) };
            let rect = &mut params.rgrc[0];
            rect.left += frame_x;
            rect.right -= frame_x;
            rect.top += frame_y;
            rect.bottom -= frame_y;
        }
        Some(LRESULT(0))
    }

    /// Resize edges around the window, the drawn title row as caption, and client elsewhere.
    pub(super) fn chrome_nchittest(&self, owner: HWND, lparam: LPARAM) -> Option<LRESULT> {
        if !self.chrome_attached() {
            return None;
        }
        let code = self.chrome_frame_hit(owner, lparam).unwrap_or(HTCLIENT);
        Some(LRESULT(code as isize))
    }

    /// The frame hit code for a screen point, or None for the client area.
    fn chrome_frame_hit(&self, owner: HWND, lparam: LPARAM) -> Option<u32> {
        let mut point = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(owner, &mut point) };
        if self.is_full_screen() {
            // No title row to drag and no edges to size while 전체 화면 covers the screen.
            return None;
        }
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(owner, &mut client) };
        let dpi = dpi(owner);
        if !unsafe { IsZoomed(owner) }.as_bool() {
            let edge = px(6.0, dpi);
            let left = point.x < edge;
            let right = point.x >= client.right - edge;
            let top = point.y < edge;
            let bottom = point.y >= client.bottom - edge;
            let code = match (top, bottom, left, right) {
                (true, _, true, _) => Some(HTTOPLEFT),
                (true, _, _, true) => Some(HTTOPRIGHT),
                (_, true, true, _) => Some(HTBOTTOMLEFT),
                (_, true, _, true) => Some(HTBOTTOMRIGHT),
                (true, ..) => Some(HTTOP),
                (_, true, ..) => Some(HTBOTTOM),
                (_, _, true, _) => Some(HTLEFT),
                (_, _, _, true) => Some(HTRIGHT),
                _ => None,
            };
            if code.is_some() {
                return code;
            }
        }
        (point.y < px(hangul_chrome::TITLE_ROW, dpi)).then_some(HTCAPTION)
    }

    /// Whether a point over a chrome child belongs to the window frame (resize edge or plain title
    /// row), so the child lets the editor window handle it.
    fn chrome_passes_to_frame(&self, owner: HWND, hwnd: HWND, part: Part, lparam: LPARAM) -> bool {
        match self.chrome_frame_hit(owner, lparam) {
            Some(code) if code != HTCAPTION => true,
            Some(_) => part == Part::Top && self.chrome_title_background(owner, hwnd, lparam),
            None => false,
        }
    }

    /// Whether a point of the top chrome is plain title row the window should drag by.
    fn chrome_title_background(&self, owner: HWND, hwnd: HWND, lparam: LPARAM) -> bool {
        let mut point = POINT { x: (lparam.0 & 0xffff) as i16 as i32, y: ((lparam.0 >> 16) & 0xffff) as i16 as i32 };
        let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) };
        let scale = 96.0 / dpi(owner).max(1) as f32;
        let (x, y) = (point.x as f32 * scale, point.y as f32 * scale);
        y < hangul_chrome::TITLE_ROW && self.chrome_hit(Part::Top, x, y).is_none()
    }

    /// The native tab strip reserves the top only when the Hangul-style chrome is absent.
    pub(super) fn publish_strip_height(&self, height: u32) {
        if !self.chrome_attached() {
            self.tab_height.set(height);
        }
    }

    /// Height in pixels of the ribbon band and the bars of 사용자 설정 above the ruler.
    pub(super) fn chrome_band_px(&self, owner: HWND) -> i32 {
        self.ribbon_band_px(owner) + self.tool_rows_px(owner)
    }

    /// Height in pixels of the title row, menu row and the two built-in tool bars.
    fn ribbon_band_px(&self, owner: HWND) -> i32 {
        // 전체 화면 hides the title row, menu row and toolbox.
        if self.chrome.windows.get().is_none() || self.is_full_screen() {
            return 0;
        }
        // 서식 is the lowest row, so without it the band just ends above it.
        let format_bar = if crate::customize::built_in_shown(crate::customize::FORMAT) { 0.0 } else { hangul_chrome::FORMAT_BAR };
        px(ribbon::band_height(self.ribbon_collapsed(), true) - format_bar, dpi(owner))
    }

    /// Whether the icon band is away: folded, or 기본 is hidden or has buttons of its own.
    fn ribbon_collapsed(&self) -> bool {
        self.chrome.collapsed.get() || !crate::customize::built_in_shown(crate::customize::BASIC)
    }

    pub(super) fn chrome_font_language(&self) -> usize {
        self.chrome.font_language.get()
    }

    /// Height in pixels of everything above the document: band and horizontal ruler.
    pub(super) fn chrome_top_px(&self, owner: HWND) -> u32 {
        if self.chrome.windows.get().is_none() {
            return 0;
        }
        (self.chrome_band_px(owner) + px(hangul_chrome::ruler_height(), dpi(owner))).max(0) as u32
    }

    /// Places the chrome windows around the document area and publishes the top offset.
    pub(super) fn layout_chrome(&self, owner: HWND) {
        let Some(handles) = self.chrome.windows.get() else { return };
        let Some(size) = client_size(owner) else { return };
        let dpi = dpi(owner);
        let width = size.width as i32;
        let height = size.height as i32;
        let band = self.chrome_band_px(owner);
        let top = self.chrome_top_px(owner) as i32;
        let bottom = px(hangul_chrome::bottom_height(), dpi);
        let left = self.whole_document_left(owner);
        let document_width = self.whole_document_size(owner).map_or(0, |size| size.width as i32);
        let ruler = px(hangul_chrome::ruler_width(), dpi);
        let scroll = px(hangul_chrome::scroll_width(), dpi);
        let area_left = left - ruler;
        let area_right = left + document_width + scroll;
        let places = [
            (0, 0, width, self.ribbon_band_px(owner)),
            (area_left, band, area_right - area_left - scroll, top - band),
            (area_left, top, ruler, (height - bottom - top).max(0)),
            (left + document_width, band, scroll, (height - bottom - band).max(0)),
            (area_left, height - bottom, area_right - area_left, bottom),
        ];
        for (handle, (x, y, w, h)) in handles.into_iter().zip(places) {
            let _ = unsafe { SetWindowPos(handle, None, x, y, w.max(0), h.max(0), SWP_NOACTIVATE | SWP_NOZORDER) };
            let _ = unsafe { InvalidateRect(Some(handle), None, false) };
        }
        self.layout_tool_rows(owner, self.ribbon_band_px(owner), width);
        self.tab_height.set(self.pane_top(owner, top));
        self.place_full_screen_button(owner, top, left + document_width);
    }

    /// Repaints the parts that follow the document view (rulers, scroll bar and status bar).
    pub(super) fn refresh_chrome(&self) {
        let Some(handles) = self.chrome.windows.get() else { return };
        for part in [Part::Top, Part::HRuler, Part::VRuler, Part::VScroll, Part::Bottom] {
            let _ = unsafe { InvalidateRect(Some(handles[part.index()]), None, false) };
        }
        self.refresh_task_panes(HWND::default());
        self.refresh_tool_rows();
    }

    /// Shows the 숨은 설명 tab first in the tab row and selects it, as Hangul 2024 does while 숨은
    /// 설명's editing screen is open (12-15), or takes it away again, going back to the tab shown
    /// before it.
    pub(super) fn show_hidden_comment_tab(&self, shown: bool) {
        let tab = crate::hangul_chrome::items::HIDDEN_COMMENT_TAB;
        if shown {
            self.activate_tab(tab);
            self.chrome.screen_tab.set(Some(tab));
        } else if self.chrome.active_tab.get() == tab {
            self.chrome.active_tab.set(self.chrome.tab_before_context.get());
        }
        self.refresh_chrome();
    }

    pub(super) fn chrome_available(&self, command: MenuCommand) -> bool {
        if !crate::optional_modules::allows(command) {
            return false;
        }
        if let Some((available, _)) = self.story_command_state(command) {
            return available;
        }
        if command == MenuCommand::TranslateCancel {
            return self.translation_running();
        }
        if let Some(available) = self.object_tool_available(command).or_else(|| self.drawn_content_available(command)) {
            return available;
        }
        let Ok(preview) = self.preview.try_borrow() else { return true };
        match command {
            MenuCommand::Undo => preview.history_menu_availability().0,
            MenuCommand::Redo => preview.history_menu_availability().1,
            MenuCommand::CalculateTableCell => preview.calculation_target().is_some(),
            MenuCommand::TableFormula => preview.caret_cell_formula().is_some(),
            // Hangul's 자릿점 넣기·빼기 do nothing without an F5 cell block.
            MenuCommand::InsertThousandsSeparators | MenuCommand::RemoveThousandsSeparators => preview.thousands_separator_target().is_some(),
            command if is_caption_command(command) => preview.caption_state().is_some_and(|caption| {
                caption.is_some() || !matches!(command, MenuCommand::CaptionNone | MenuCommand::CaptionNumber)
            }),
            command if is_table_command(command) => preview.cells_range().is_some(),
            MenuCommand::ReplacePicture | MenuCommand::SavePicture | MenuCommand::EmbedPicture | MenuCommand::RegisterDrawingPiece
            | MenuCommand::SaveObjectAsPicture => preview.has_chosen_object() || preview.selected_object().is_some(),
            MenuCommand::InsertPageNumberField | MenuCommand::InsertPageCountField => self.edited_story().is_some(),
            // Hangul runs 글자 바꾸기 only on a block (한자로 바꾸기 works at the caret too).
            // They also work on a block in a table (an F5 cell block too), as in Hangul.
            MenuCommand::ConvertCase | MenuCommand::ConvertWidth | MenuCommand::ConvertKana => preview.has_character_conversion_block(),
            MenuCommand::ConvertToHangul | MenuCommand::ConvertChinese => preview.has_character_conversion_block()
                || preview.story_conversion_block().is_some(),
            MenuCommand::XmlDocumentSave | MenuCommand::XmlValidate | MenuCommand::XmlFieldCreate | MenuCommand::XmlFieldRepeat
            | MenuCommand::XmlFieldType | MenuCommand::XmlFieldDelete | MenuCommand::XmlGroupSet | MenuCommand::XmlGroupRelease
            | MenuCommand::XmlGroupShow | MenuCommand::XmlGroupRepeat | MenuCommand::XmlGroupDelete => preview.has_xml_form(),
            MenuCommand::BrailleSelection => preview.selected_plain_text().is_some(),
            MenuCommand::HyperlinkBack => super::window_hyperlink_history::hyperlink_history_has(true),
            MenuCommand::HyperlinkForward => super::window_hyperlink_history::hyperlink_history_has(false),
            MenuCommand::GroupObjects => preview.boxed_object_count() >= 2,
            MenuCommand::ResetNewObjectLook => true,
            command if crate::object_commands::is_object_command(command) => preview.has_chosen_object(),
            MenuCommand::UngroupObjects => preview.boxed_group().is_some(),
            MenuCommand::Cut | MenuCommand::Copy => preview.tsf_text_snapshot().ok()
                .is_some_and(|snapshot| snapshot.anchor.is_some_and(|anchor| anchor != snapshot.caret)),
            _ => true,
        }
    }

    /// Body margins of the shown section in page DIPs, for the corner marks.
    pub(super) fn chrome_body_margins(&self, preview: &Preview) -> Option<[f32; 4]> {
        if !self.chrome_attached() {
            return None;
        }
        let (_, _, setup) = preview.current_page_setup().ok()?;
        let dip = |millimetres: f32| millimetres * 96.0 / 25.4;
        let margins = setup.margins;
        Some([
            dip(mm(margins.left)),
            dip(mm(margins.top) + mm(margins.header)),
            dip(mm(margins.right)),
            dip(mm(margins.bottom) + mm(margins.footer)),
        ])
    }

    /// 세로 눈금자에 문단 시작/끝 기호 표시: the caret paragraph's top and bottom on the ruler.
    fn ruler_paragraph(&self, page: &crate::page::Page) -> Option<(f32, f32)> {
        if !crate::phrases::preference(crate::phrases::RULER_PARAGRAPH) {
            return None;
        }
        let (top, bottom) = self.preview.try_borrow().ok()?.caret_paragraph_extent()?;
        Some((page.top + top as f32 * page.zoom, page.top + bottom as f32 * page.zoom))
    }

    /// 제본's width in page DIPs and its kind (0 한쪽, 1 맞쪽, 2 위로), which the corner marks leave out.
    pub(super) fn chrome_body_gutter(&self, preview: &Preview) -> (f32, u8) {
        if !self.chrome_attached() {
            return (0.0, 0);
        }
        let Ok((_, _, setup)) = preview.current_page_setup() else { return (0.0, 0) };
        let kind = match preview.current_page_binding() {
            Some(jueony_editor_native::PageBinding::Facing) => 1,
            Some(jueony_editor_native::PageBinding::Top) => 2,
            _ => 0,
        };
        (mm(setup.margins.gutter) * 96.0 / 25.4, kind)
    }

    /// The header (or footer) band of the shown page in screen pixels, between the body's side
    /// margins, and the page zoom, for typing header text in place.
    pub(super) fn header_band_screen_rect(&self, owner: HWND, footer: bool) -> Option<(RECT, f32)> {
        let (page, setup) = self.document_page_geometry(owner)?;
        let margins = setup?.margins;
        let dip = |length: jueony_editor_native::PageLength| mm(length) * 96.0 / 25.4;
        let paper_height = (page.bottom - page.top) / page.zoom;
        let (top, bottom) = if footer {
            (paper_height - dip(margins.bottom) - dip(margins.footer), paper_height - dip(margins.bottom))
        } else {
            (dip(margins.top), dip(margins.top) + dip(margins.header))
        };
        let paper_width = (page.right - page.left) / page.zoom;
        let scale = dpi(owner) as f32 / 96.0;
        let origin_x = self.document_client_left(owner) as f32;
        let origin_y = self.tab_height.get() as f32;
        let px = |x: f32| (origin_x + (page.left + x * page.zoom) * scale).round() as i32;
        let py = |y: f32| (origin_y + (page.top + y * page.zoom) * scale).round() as i32;
        let mut corner = POINT { x: px(dip(margins.left)), y: py(top) };
        let mut far = POINT { x: px(paper_width - dip(margins.right)), y: py(bottom.max(top + 12.0)) };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(owner, &mut corner);
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(owner, &mut far);
        }
        Some((RECT { left: corner.x, top: corner.y, right: far.x, bottom: far.y }, page.zoom * scale))
    }

    pub(super) fn document_page_geometry(&self, owner: HWND) -> Option<(crate::page::Page, Option<SectionPageSetup>)> {
        let (width, height) = self.document_viewport(owner)?;
        let preview = self.preview.try_borrow().ok()?;
        let page = self.view.get().page(width, height, preview.sheet());
        // 제본 widens the shown page's left margin (맞쪽: the right one on even pages; 위로: the top),
        // so the rulers and header band measure the body as it is laid out.
        let even = preview.page().is_some_and(|shown| shown.index % 2 == 1);
        let binding = preview.current_page_binding();
        let setup = preview.current_page_setup().ok().map(|(_, _, mut setup)| {
            let margins = &mut setup.margins;
            match binding {
                Some(jueony_editor_native::PageBinding::Top) => margins.top.0 += margins.gutter.0,
                Some(jueony_editor_native::PageBinding::Facing) if even => margins.right.0 += margins.gutter.0,
                _ => margins.left.0 += margins.gutter.0,
            }
            margins.gutter.0 = 0;
            setup
        });
        Some((page, setup))
    }

    pub(super) fn document_tab_labels(&self) -> (Vec<String>, usize) {
        if let Ok(tabs) = self.tabs.try_borrow() {
            if let Some(tabs) = tabs.as_ref() {
                let active = tabs.session.active();
                let entries = tabs.session.entries();
                let index = entries.iter().position(|entry| entry.id == active).unwrap_or(0);
                return (entries.iter().map(|entry| entry.label.clone()).collect(), index);
            }
        }
        let label = self.preview.try_borrow().ok().and_then(|preview| {
            preview.file_path().and_then(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned())
        }).unwrap_or_else(|| "빈 문서 1".to_owned());
        (vec![label], 0)
    }

    /// 쪽 번호 재계산: counts the pages again instead of trusting the status bar's kept count, so
    /// 상황 선 shows the right 현재 쪽/전체 쪽수, as Hangul's command does.
    pub(super) fn recalc_page_count(&self, owner: HWND) {
        self.chrome.page_count.set(None);
        let shown = self.preview.try_borrow().ok().map(|preview| {
            (preview.page().map_or(1, |page| page.index + 1), preview.page_count().unwrap_or(1).max(1))
        });
        invalidate(owner);
        if let Some((page, pages)) = shown {
            self.set_notice(owner, format!("쪽 번호를 다시 계산했습니다. 지금 {page}/{pages}쪽입니다."));
        }
    }

    fn status_fields(&self, owner: HWND) -> Vec<String> {
        let Ok(preview) = self.preview.try_borrow() else { return Vec::new() };
        let version = preview.document_version();
        let pages = match self.chrome.page_count.get() {
            Some((cached, count)) if cached == version => count,
            _ => {
                let count = preview.page_count().unwrap_or(1).max(1);
                self.chrome.page_count.set(Some((version, count)));
                count
            }
        };
        let page = preview.page().map_or(1, |page| page.index + 1);
        let paragraph = preview.tsf_text_snapshot().ok().map(|snapshot| {
            snapshot.text.get(..snapshot.caret).map_or(0, |before| before.chars().count())
        });
        let column = paragraph.unwrap_or(0) + 1;
        vec![
            format!("{page}/{pages}쪽"),
            "1단".to_owned(),
            "1줄".to_owned(),
            format!("{column}칸"),
            format!("{}글자", paragraph.unwrap_or(0)),
            self.input_language_field(owner),
            "1/1 구역".to_owned(),
            if crate::phrases::overwrite() { "수정".to_owned() } else { "삽입".to_owned() },
            if self.tracking_changes() { "변경 내용 [기록 중]".to_owned() } else { "변경 내용 [기록 중지]".to_owned() },
            "타수 : 0타".to_owned(),
        ]
    }

    fn paint_chrome(&self, owner: HWND, hwnd: HWND, part: Part) {
        let mut paint = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(hwnd, &mut client) };
        let dpi = dpi(owner);
        let scale = dpi.max(1) as f32 / 96.0;
        let hot = self.chrome.hot.get().filter(|(index, _)| *index == part.index()).map(|(_, rect)| rect);
        let geometry = matches!(part, Part::HRuler | Part::VRuler | Part::VScroll)
            .then(|| self.document_page_geometry(owner)).flatten();
        let (format_marks, format_alignment) = self.preview.try_borrow().ok().map(|preview| {
            let marks = preview.character_shape_target().ok()
                .map_or([false; 4], |target| [target.shape.bold, target.shape.italic, target.shape.underline, target.shape.strike]);
            let alignment = preview.paragraph_shape_target().ok().map(|target| match target.shape.alignment {
                jueony_editor_native::ParagraphAlignment::Justify => MenuCommand::ParagraphJustify,
                jueony_editor_native::ParagraphAlignment::Left => MenuCommand::ParagraphLeft,
                jueony_editor_native::ParagraphAlignment::Right => MenuCommand::ParagraphRight,
                jueony_editor_native::ParagraphAlignment::Center => MenuCommand::ParagraphCenter,
                jueony_editor_native::ParagraphAlignment::Distribute => MenuCommand::ParagraphDistribute,
                jueony_editor_native::ParagraphAlignment::Split => MenuCommand::ParagraphSplit,
            });
            (marks, alignment)
        }).unwrap_or(([false; 4], None));
        let (format_font, format_size, format_spacing) = self.preview.try_borrow().ok()
            .and_then(|preview| preview.caret_format_summary_in(self.chrome.font_language.get().saturating_sub(1)))
            .map_or_else(|| ("함초롬바탕".to_owned(), "10.0".to_owned(), "160".to_owned()), |(font, size, spacing)| {
                (font, format!("{:.1}", f64::from(size) / 100.0), spacing.to_string())
            });
        let style_name = self.preview.try_borrow().ok().and_then(|preview| preview.caret_style_name())
            .unwrap_or_else(|| "바탕글".to_owned());
        let title = {
            let (labels, active) = self.document_tab_labels();
            format!("{} - Jueony", labels.get(active).map_or("빈 문서 1", String::as_str))
        };
        let left = self.document_client_left(owner);
        let ruler_px = px(hangul_chrome::ruler_width(), dpi);
        let top_px = self.tab_height.get() as i32;
        // Which of this part's sides lie on the window edge, where Hangul draws its 1px border.
        let edges = {
            let mut origin = POINT::default();
            let _ = unsafe { windows::Win32::Graphics::Gdi::MapWindowPoints(Some(hwnd), Some(owner), std::slice::from_mut(&mut origin)) };
            let mut owner_client = RECT::default();
            let _ = unsafe { GetClientRect(owner, &mut owner_client) };
            if unsafe { IsZoomed(owner) }.as_bool() {
                [false; 4]
            } else {
                [origin.x <= 0, origin.y <= 0, origin.x + client.right >= owner_client.right, origin.y + client.bottom >= owner_client.bottom]
            }
        };
        let context_tabs = if part == Part::Top { self.follow_context_tabs() } else { Vec::new() };
        let mut painter = self.chrome.painter.borrow_mut();
        if let Some(painter) = painter.as_mut() {
            let _skin = crate::hangul_chrome::SkinScope::enter();
            let hits = painter.paint(hdc, client.right, client.bottom, dpi, |canvas| { let hits = match part {
                Part::Top => {
                    let available = |command: MenuCommand| self.chrome_available(command);
                    let facts = self.shown_facts();
                    let checked = |command: MenuCommand| facts.checked(command);
                    let tiles = |gallery| self.gallery_tiles(gallery);
                    let gallery_row = |gallery| self.gallery_row(gallery);
                    ribbon::paint_top(canvas, &TopState {
                        custom_frame: true,
                        title: &title,
                        maximized: unsafe { IsZoomed(owner) }.as_bool(),
                        active: unsafe { GetForegroundWindow() } == owner,
                        active_tab: self.chrome.active_tab.get(),
                        context_tabs: &context_tabs,
                        menu_open: self.chrome.menu_open.get(),
                        collapsed: self.ribbon_collapsed(),
                        hot,
                        focus: self.chrome.key_focus.get(),
                        style: &style_name,
                        language: FONT_LANGUAGES[self.chrome.font_language.get().min(7)],
                        font: &format_font,
                        size: &format_size,
                        line_spacing: &format_spacing,
                        available: &available,
                        checked: &checked,
                        tiles: &tiles,
                        gallery_row: &gallery_row,
                        marks: format_marks,
                        alignment: format_alignment,
                    })
                }
                Part::HRuler => {
                    // The ruler starts one vertical-ruler width left of the document area.
                    let offset = ruler_px as f32 / scale;
                    let page = geometry.as_ref().map(|(page, setup)| ruler_page(page, setup.as_ref(), offset + self.pane_offset(owner).0));
                    ribbon::paint_hruler(canvas, offset, page);
                    self.paint_ruler_marks(owner, canvas, offset);
                    Vec::new()
                }
                Part::VRuler => {
                    let down = self.pane_offset(owner).1;
                    let (body_top, body_bottom) = self.dragged_body_rows();
                    let page = geometry.as_ref().map(|(page, setup)| {
                        let shown = vruler_page(page, setup.as_ref());
                        VRulerPage {
                            top: shown.top + down, bottom: shown.bottom + down,
                            body_top: body_top.unwrap_or(shown.body_top + down), body_bottom: body_bottom.unwrap_or(shown.body_bottom + down),
                            paragraph: self.ruler_paragraph(page).map(|(start, end)| (start + down, end + down)), ..shown
                        }
                    });
                    ribbon::paint_vruler(canvas, page);
                    Vec::new()
                }
                Part::VScroll => {
                    let thumb = self.document_viewport(owner).and_then(|(width, height)| {
                        let preview = self.preview.try_borrow().ok()?;
                        Some(self.view.get().vertical_thumb(width, height, preview.sheet()))
                    });
                    ribbon::paint_vscroll(canvas, thumb)
                }
                Part::Bottom => {
                    let (tabs, active) = self.document_tab_labels();
                    let status = self.status_fields(owner);
                    let notice = self.preview.try_borrow().ok().and_then(|preview| preview.notice().map(str::to_owned));
                    let zoom = geometry.as_ref().map(|(page, _)| page.zoom).or_else(|| {
                        let (width, height) = self.document_viewport(owner)?;
                        let preview = self.preview.try_borrow().ok()?;
                        Some(self.view.get().page(width, height, preview.sheet()).zoom)
                    }).unwrap_or(1.0);
                    let view = match self.view.get().preference() {
                        jueony_editor_native::view_preferences::ViewPreferences::FitPage => 2,
                        jueony_editor_native::view_preferences::ViewPreferences::FitWidth => 1,
                        _ => 0,
                    };
                    let hits = ribbon::paint_bottom(canvas, &BottomState {
                        tabs: &tabs, active, status: &status, notice: notice.as_deref(), zoom, view, hot,
                    });
                    self.paint_horizontal_scroll(owner, canvas);
                    hits
                }
            }; draw_window_edges(canvas, edges); hits });
            if let Ok(hits) = hits {
                if let Ok(mut stored) = self.chrome.hits.try_borrow_mut() {
                    stored[part.index()] = hits;
                }
            }
        }
        let _ = (left, top_px);
        let _ = unsafe { EndPaint(hwnd, &paint) };
    }

    fn chrome_hit(&self, part: Part, x: f32, y: f32) -> Option<Hit> {
        let hits = self.chrome.hits.try_borrow().ok()?;
        hits[part.index()].iter().find(|hit| hit.rect.contains(x, y)).copied()
    }

    fn chrome_point(&self, owner: HWND, lparam: LPARAM) -> (f32, f32) {
        let scale = 96.0 / dpi(owner).max(1) as f32;
        let x = (lparam.0 & 0xffff) as i16 as f32 * scale;
        let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 * scale;
        (x, y)
    }

    fn chrome_mouse_down(&self, owner: HWND, hwnd: HWND, part: Part, lparam: LPARAM) {
        let (x, y) = self.chrome_point(owner, lparam);
        if matches!(part, Part::HRuler | Part::VRuler) {
            return self.ruler_press(owner, hwnd, part == Part::VRuler, x, y);
        }
        if part == Part::Bottom && self.horizontal_scroll_press(owner, hwnd, x, y) {
            return;
        }
        let Some(hit) = self.chrome_hit(part, x, y) else {
            if part == Part::VScroll {
                self.chrome_scroll_to(owner, y);
            }
            return;
        };
        self.run_chrome_hit(owner, hwnd, hit, y);
    }

    /// Does what a press on `hit` does; `y` is where it was pressed. Lists open under it.
    fn run_chrome_hit(&self, owner: HWND, hwnd: HWND, hit: Hit, y: f32) {
        let scale = dpi(owner).max(1) as f32 / 96.0;
        let anchor = POINT { x: (hit.rect.left * scale) as i32, y: (hit.rect.bottom * scale) as i32 };
        match hit.action {
            Action::Tab(index) => {
                self.activate_tab(index);
                if self.chrome.collapsed.replace(false) {
                    self.layout_chat_pane(owner);
                }
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            Action::TabMenu(index) => {
                let below = POINT { x: ((hit.rect.left - 8.0) * scale) as i32, y: ((hangul_chrome::TITLE_ROW + hangul_chrome::MENU_ROW) * scale) as i32 };
                self.chrome.menu_open.set(Some(index));
                self.show_tab_menu(owner, hwnd, index, below);
            }
            Action::FileMenu => {
                let below = POINT { x: 0, y: ((hangul_chrome::TITLE_ROW + hangul_chrome::MENU_ROW) * scale) as i32 };
                self.chrome.menu_open.set(Some(usize::MAX));
                self.show_file_menu(owner, hwnd, below);
            }
            Action::Command(command) => self.send_anchored_command(owner, hwnd, anchor, command),
            Action::Dropdown(commands) => self.open_command_list(owner, hwnd, anchor, commands),
            Action::Group(tab, group) => self.open_group(owner, hwnd, hit, tab, group),
            Action::Tile(gallery, index) => self.run_tile(owner, gallery, index),
            Action::GalleryScroll(gallery, row) => self.scroll_gallery(gallery, row),
            Action::GalleryList(gallery) => self.open_gallery_list(owner, hwnd, anchor, gallery),
            Action::Missing(label) => {
                let name = label.replace('\n', " ");
                let text: Vec<u16> = format!("'{name}' 기능은 아직 지원하지 않습니다.").encode_utf16().chain([0]).collect();
                let title: Vec<u16> = name.encode_utf16().chain([0]).collect();
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        Some(owner), PCWSTR(text.as_ptr()), PCWSTR(title.as_ptr()),
                        windows::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION,
                    )
                };
                self.memo_view_changed(owner);
                self.refresh_chrome();
            }
            Action::FontLanguageList => self.chrome_font_language_list(hwnd, anchor),
            Action::Disabled => {}
            Action::FontList => self.chrome_font_list(owner, hwnd, anchor),
            Action::SizeList => self.chrome_size_list(owner, hwnd, anchor),
            Action::LineSpacingList => self.chrome_line_spacing_list(owner, hwnd, anchor),
            Action::ColorList => self.chrome_color_list(owner, hwnd, anchor),
            Action::HighlightList => self.chrome_highlight_list(owner, hwnd, anchor),
            Action::DocumentColourList => self.chrome_document_colour_list(owner, hwnd, anchor),
            Action::GuideList => self.chrome_guide_list(owner, hwnd, anchor),
            Action::TextDirectionList => self.chrome_text_direction_list(hwnd, anchor),
            Action::ArrangeList => self.chrome_arrange_list(owner, hwnd, anchor),
            Action::WindowList => self.chrome_window_list(owner, hwnd, anchor),
            Action::QuickCorrectList => self.chrome_quick_correct_list(owner, hwnd, anchor),
            Action::CitationStyleList => {
                let items: Vec<String> = crate::citations::STYLES.iter().map(|name| (*name).to_owned()).collect();
                let now = self.preview.borrow().citation_style().unwrap_or_else(crate::citations::style);
                if let Some(style) = self.chrome_choice(hwnd, anchor, &items, Some(now)) {
                    self.change_citation_style(owner, style);
                }
            }
            Action::ViewToggle(label) => {
                // 눈금자, 상황 선 and 문서 탭 change the layout; every flag repaints its box.
                hangul_chrome::toggle_view_flag(label);
                if label.starts_with("메모") {
                    self.memo_view_changed(owner);
                }
                self.layout_chat_pane(owner);
                self.layout_chrome(owner);
                let _ = unsafe { InvalidateRect(Some(owner), None, false) };
                self.refresh_chrome();
            }
            Action::ToggleRibbon => {
                self.chrome.collapsed.set(!self.chrome.collapsed.get());
                self.layout_chat_pane(owner);
            }
            Action::DocumentTab(index) => {
                let target = self.tabs.borrow().as_ref().and_then(|tabs| tabs.session.entries().get(index).map(|entry| entry.id));
                if let Some(id) = target {
                    self.request_tab(owner, id);
                }
                self.refresh_chrome();
            }
            Action::ZoomPrompt => {
                self.open_zoom_dialog(owner);
                self.refresh_chrome();
            }
            Action::PageStep(step) if step.abs() >= 10 => {
                self.send_chrome_command(owner, if step < 0 { MenuCommand::BrowsePrevious } else { MenuCommand::BrowseNext });
            }
            Action::PageStep(step) => {
                self.change_view(owner, |view, width, height, sheet| view.scroll(0.0, step as f32, width, height, sheet));
                self.refresh_chrome();
            }
            Action::ScrollThumb => {
                let start = self.document_viewport(owner).and_then(|(width, height)| {
                    let preview = self.preview.try_borrow().ok()?;
                    Some(self.view.get().vertical_thumb(width, height, preview.sheet()).0)
                }).unwrap_or(0.0);
                let fraction = track_fraction(hwnd, owner, y);
                self.chrome.thumb_drag.set(Some(fraction - start));
                unsafe { SetCapture(hwnd) };
            }
            Action::ScrollTo(_) => self.chrome_scroll_to(owner, y),
            Action::WindowMinimize => unsafe {
                let _ = SendMessageW(owner, WM_SYSCOMMAND, Some(WPARAM(SC_MINIMIZE as usize)), Some(LPARAM(0)));
            },
            Action::WindowMaximize => unsafe {
                let command = if IsZoomed(owner).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                let _ = SendMessageW(owner, WM_SYSCOMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0)));
            },
            Action::WindowClose => unsafe {
                let _ = PostMessageW(Some(owner), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            Action::HelpMenu => {
                let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(owner), 5) };
                self.track_menu(owner, hwnd, menu, anchor);
            }
        }
    }

    fn chrome_scroll_to(&self, owner: HWND, y: f32) {
        let Some(handles) = self.chrome.windows.get() else { return };
        let fraction = track_fraction(handles[Part::VScroll.index()], owner, y);
        let thumb = self.document_viewport(owner).and_then(|(width, height)| {
            let preview = self.preview.try_borrow().ok()?;
            Some(self.view.get().vertical_thumb(width, height, preview.sheet()))
        });
        if let Some((start, length)) = thumb {
            let steps = if fraction < start { -6.0 } else if fraction > start + length { 6.0 } else { 0.0 };
            if steps != 0.0 {
                self.change_view(owner, |view, width, height, sheet| view.scroll(0.0, steps, width, height, sheet));
                self.refresh_chrome();
            }
        }
    }

    fn chrome_mouse_move(&self, owner: HWND, hwnd: HWND, part: Part, lparam: LPARAM) {
        let (x, y) = self.chrome_point(owner, lparam);
        if self.ruler_drag(part == Part::VRuler, x, y) || self.horizontal_scroll_drag(owner, hwnd, x) {
            return;
        }
        if let Some(grab) = self.chrome.thumb_drag.get() {
            let fraction = track_fraction(hwnd, owner, y) - grab;
            self.change_view(owner, |view, width, height, sheet| view.set_vertical_fraction(fraction, width, height, sheet));
            self.refresh_chrome();
            return;
        }
        if !matches!(part, Part::Top | Part::Bottom) {
            return;
        }
        let hit = self.chrome_hit(part, x, y).filter(|hit| !matches!(hit.action, Action::Tab(_)));
        let hot = hit.map(|hit| (part.index(), hit.rect));
        if hot != self.chrome.hot.get() {
            self.chrome.hot.set(hot);
            show_chrome_tip(owner, hwnd, hit);
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = unsafe { TrackMouseEvent(&mut track) };
        }
    }

    fn send_chrome_command(&self, owner: HWND, command: MenuCommand) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
        self.refresh_chrome();
    }

    fn track_menu(&self, owner: HWND, source: HWND, menu: HMENU, anchor: POINT) {
        if menu.is_invalid() {
            return;
        }
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        // Paint the highlighted menu row entry before the modal menu loop starts.
        let _ = unsafe { InvalidateRect(Some(source), None, false) };
        let _ = unsafe { UpdateWindow(source) };
        show_chrome_tip(owner, source, None);
        let _ = unsafe { TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN, point.x, point.y, None, owner, None) };
        self.chrome.menu_open.set(None);
        self.chrome.hot.set(None);
        self.refresh_chrome();
    }

    /// The 파일 menu in Hangul 2024's order. Hangul commands this editor lacks are greyed; every
    /// classic file command stays reachable under 기타 파일 명령.
    fn show_file_menu(&self, owner: HWND, source: HWND, anchor: POINT) {
        self.show_hangul_menu(owner, source, anchor, Self::file_menu_entries(), 0);
    }

    fn file_menu_entries() -> &'static [FileEntry] {
        use FileEntry::*;
        use MenuCommand as M;
        const ENTRIES: &[FileEntry] = &[
            Item("새 문서(&N)", M::NewWindow), Item("문서마당(&T)...", M::DocumentMadang), Item("문서 시작 도우미(&G)...", M::StartAssistant),
            Item("불러오기(&O)...", M::Open), Item("PDF를 오피스 문서로 변환하기(&D)...", M::ConvertPdf),
            // 호환 문서 sits where Hangul's 파일 command list has it, before XML 문서.
            Item("그림을 오피스 문서로 변환하기(&H)...", M::ConvertPictures), Item("호환 문서(&U)...", M::CompatibleDocument),
            Sub("XML 문서(&M)", &[M::XmlFormCreate, M::XmlFormMadang, M::XmlDocumentOpen, M::XmlDocumentSave, M::XmlValidate, M::XmlFieldCreate, M::XmlFieldRepeat,
                M::XmlFieldType, M::XmlFieldDelete, M::XmlGroupSet, M::XmlGroupRelease, M::XmlGroupShow, M::XmlGroupRepeat, M::XmlGroupDelete]), Separator,
            Item("저장하기(&S)", M::Save), Item("다른 이름으로 저장하기(&A)...", M::SaveAs), Item("블록 저장(&R)...", M::SaveBlock),
            Item("PDF로 저장하기(&F)...", M::ExportPdf), Item("그림으로 저장하기(&Z)...", M::SavePagesAsPictures), Item("저장 설정(&Y)...", M::SaveSettings),
            Item("모바일 최적화 문서로 저장하기(&B)...", M::SavePhoneCopy), Item("한글 97 문서로 저장하기(&7)...", M::SaveHangul97), Separator,
            Item("문서 정보(&I)...", M::DocumentInfo), Item("문서 연결(&Q)...", M::DocumentLink), Sub("DAISY 문서(&W)", &[M::DaisySave, M::DaisyStyles]), List("CCL 넣기(&L)...", LIST_CCL),
            List("공공누리 넣기(&K)...", LIST_KOGL), Separator,
            Sub("점자로 바꾸기(&2)", &[M::BrailleDocument, M::BrailleSelection, M::BrailleSettings]),
            Sub("보내기(&E)", &[M::SendLetter, M::SendBrowser, M::SendWebFolder, M::ExportReviewBundle, M::OpenReviewBundle, M::OpenReviewBundleAttachment, M::ArchiveReviewBundle]),
            Separator,
            Item("편집 용지(&J)...", M::PageSetup), Item("미리 보기(&V)", M::PrintPreview), Item("워터마크(&3)...", M::PrintWatermark), Item("인쇄(&P)...", M::Print),
            Separator, Recent, Separator, Classic, Separator,
            Item("문서 닫기(&C)", M::CloseTab), Item("끝(&X)", M::Close),
        ];
        ENTRIES
    }

    /// Builds a Hangul-ordered dropdown. Borrowed classic popups (recent documents and attached
    /// classic menus) are detached again before the dropdown is destroyed.
    /// 환경 설정: the dialog keeps its own choices and hands back 새 문서's paper and 자동 저장.
    pub(super) fn open_preferences(&self, owner: HWND) {
        let paper = self.new_document_defaults().ok().and_then(|defaults| defaults.paper).or_else(|| {
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().ok()?;
            editor.section_page_setup(blank, 0).ok()
        });
        let Some(paper) = paper else {
            return self.set_notice(owner, "환경 설정에 보일 새 문서 용지를 읽을 수 없습니다.");
        };
        let recent = crate::preference_session::recent_fonts(self.view_profile.borrow().as_ref()).unwrap_or_default();
        let offer = crate::preference_dialog::PreferenceOffer {
            paper, recovery: self.auto_recovery_schedule.get(), recent_fonts: (recent.shown, recent.count),
        };
        let choice = crate::preference_dialog::show(owner, offer);
        if let Some(count) = choice.recent_fonts {
            let profile = self.view_profile.borrow().clone();
            let saved = profile.ok_or(crate::profile_directory::ProfileError::InvalidDirectory.into())
                .and_then(|profile| crate::preference_session::ensure(&profile))
                .and_then(|store| Ok(store.set_recent_font_display(count)?));
            if saved.is_err() {
                self.set_notice(owner, "최근 글꼴 표시 옵션을 저장할 수 없습니다.");
            }
        }
        if let Some(paper) = choice.paper {
            self.save_new_document_paper(owner, paper);
        }
        if choice.clear_search {
            self.clear_search_history();
        }
        if let Some(schedule) = choice.recovery {
            self.store_auto_recovery_schedule(owner, schedule);
        }
        if choice.register_representative {
            self.register_representative_fonts(owner);
        }
        // 금칙 문자 설정 takes effect for lines laid out from now on, and on the stored lines of
        // the open document (other tabs get it when they come to the front).
        crate::phrases::apply_line_break_rules();
        self.apply_line_break_rule_to_document(owner);
        if choice.line_rules_to_template {
            let template = crate::phrases::preference_text(crate::phrases::TEMPLATE_DOCUMENT);
            let told = match std::path::Path::new(template.trim()) {
                path if path.is_file() => match Preview::apply_line_rules_to_file(path) {
                    Ok(true) => "금칙 문자를 현재 문서와 바탕 문서에 적용했습니다.",
                    Ok(false) => "금칙 문자를 현재 문서에 적용했습니다. 바탕 문서에는 고칠 줄이 없습니다.",
                    Err(_) => "금칙 문자를 현재 문서에 적용했지만 바탕 문서는 고치지 못했습니다.",
                },
                _ => "금칙 문자를 현재 문서에 적용했습니다. 새 빈 문서도 이 설정으로 줄을 나눕니다.",
            };
            self.set_notice(owner, told);
        }
        // 사용자 정보 changed: its fields show the new values (other tabs when they come to the front).
        self.catch_up_user_info(owner);
        if choice.restyle_links {
            let restyled = self.preview.try_borrow_mut().map_err(|_| DocumentError::Unsupported)
                .and_then(|mut preview| preview.restyle_all_hyperlinks(crate::phrases::hyperlink_look()));
            match restyled {
                Ok(0) => self.set_notice(owner, "문서에 하이퍼링크가 없습니다."),
                Ok(count) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.set_notice(owner, &format!("하이퍼링크 {count}개에 글자 모양을 적용했습니다."));
                }
                Err(_) => self.set_notice(owner, "하이퍼링크 글자 모양을 문서 전체에 적용할 수 없습니다."),
            }
        }
        self.refresh_file_view(owner);
        if choice.recovery_dialog {
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(owner), 0x0111, windows::Win32::Foundation::WPARAM(MenuCommand::AutoRecoverySettings as usize), windows::Win32::Foundation::LPARAM(0)) };
        }
    }

    /// The menus 사용자 설정 can change, with each one's rows.
    pub(super) fn customizable_menus(&self) -> Vec<(String, Vec<crate::customize_dialog::MenuRow>)> {
        use crate::customize_dialog::MenuRow;
        let clean = |label: &str| label.split('\t').next().unwrap_or_default().split("(&").next().unwrap_or_default().to_owned();
        let rows = |entries: &[FileEntry]| -> Vec<MenuRow> {
            entries.iter().flat_map(|entry| match entry {
                FileEntry::Item(label, command) => vec![MenuRow { id: *command as u16, label: clean(*label) }],
                FileEntry::List(label, id) => vec![MenuRow { id: *id as u16, label: clean(*label) }],
                FileEntry::Sub(label, commands) => commands.iter()
                    .map(|command| MenuRow { id: *command as u16, label: format!("{} › {}", clean(*label), crate::customize::item_name(*command as u16)) })
                    .collect(),
                _ => Vec::new(),
            }).collect()
        };
        std::iter::once(("파일".to_owned(), rows(Self::file_menu_entries())))
            .chain(crate::hangul_chrome::items::TABS.iter().enumerate().map(|(index, name)| ((*name).to_owned(), rows(Self::hangul_menu_entries(index)))))
            .collect()
    }

    fn show_hangul_menu(&self, owner: HWND, source: HWND, anchor: POINT, entries: &[FileEntry], menu_index: usize) {
        use FileEntry::*;
        let classic = crate::document_menu::document_menu(owner);
        let recent = self.recent_menu.get();
        let mut borrowed: Vec<HMENU> = recent.into_iter().collect();
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        let facts = self.shown_facts();
        let entries_iter = entries;
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
        for entry in entries_iter {
            match entry {
                // 환경 설정 › RTL 언어 글자 방향 변경 옵션 표시 brings these two out.
                Item(_, MenuCommand::ParagraphLeftToRight | MenuCommand::ParagraphRightToLeft)
                    if !crate::phrases::preference(crate::phrases::RTL_DIRECTION) => {}
                Item(label, command) => {
                    let shortcut = crate::document_menu::command_shortcut(*command);
                    let text = wide(&match shortcut { Some(keys) => format!("{label}\t{keys}"), None => (*label).to_owned() });
                    let mut flags = if self.chrome_available(*command) { MF_STRING } else { MF_STRING | MF_GRAYED };
                    if facts.checked(*command) {
                        flags |= windows::Win32::UI::WindowsAndMessaging::MF_CHECKED;
                    }
                    let _ = unsafe { AppendMenuW(menu, flags, *command as usize, PCWSTR(text.as_ptr())) };
                    if let Some(icon) = file_menu_icon(*command) {
                        self.set_menu_icon(owner, menu, *command, icon);
                    }
                }
                List(label, id) => {
                    let text = wide(label);
                    let checked = *id == LIST_GRID && hangul_chrome::view_flag("격자");
                    let greyed = match *id {
                        LIST_SORT => self.preview.try_borrow().is_ok_and(|preview| !preview.has_body_span()),
                        LIST_OBJECT_PROPERTIES => self.object_properties_command(owner).is_none(),
                        LIST_EDIT_OBJECT => !self.can_modify_control(owner),
                        LIST_OUTLINE_TOGGLE | LIST_OUTLINE_DEEPER | LIST_OUTLINE_SHALLOWER =>
                            self.preview.try_borrow().is_ok_and(|preview| preview.current_paragraph_outline().is_err()),
                        _ => false,
                    };
                    let flags = if checked { MF_STRING | windows::Win32::UI::WindowsAndMessaging::MF_CHECKED } else if greyed { MF_STRING | MF_GRAYED } else { MF_STRING };
                    let _ = unsafe { AppendMenuW(menu, flags, *id, PCWSTR(text.as_ptr())) };
                }
                GreySub(label) => {
                    if let Ok(submenu) = unsafe { CreatePopupMenu() } {
                        let text = wide(label);
                        let _ = unsafe { AppendMenuW(menu, MF_POPUP | MF_GRAYED, submenu.0 as usize, PCWSTR(text.as_ptr())) };
                    }
                }
                Sub(label, commands) => {
                    if let Ok(submenu) = unsafe { CreatePopupMenu() } {
                        for command in *commands {
                            append_command(submenu, *command, self.chrome_available(*command), facts.checked(*command));
                        }
                        let text = wide(label);
                        let _ = unsafe { AppendMenuW(menu, MF_POPUP, submenu.0 as usize, PCWSTR(text.as_ptr())) };
                    }
                }
                Separator => unsafe { let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()); },
                Recent => {
                    if let Some(recent) = recent.filter(|_| crate::phrases::preference(crate::phrases::SHOW_RECENT)) {
                        let text = wide("최근 작업 문서(&4)");
                        let _ = unsafe { AppendMenuW(menu, MF_POPUP, recent.0 as usize, PCWSTR(text.as_ptr())) };
                    }
                }
                Classic => {
                    if let Ok(submenu) = unsafe { CreatePopupMenu() } {
                        for (command, title) in crate::document_menu::menu_items(0) {
                            let _ = unsafe { AppendMenuW(submenu, MF_STRING, *command as usize, *title) };
                        }
                        let text = wide("기타 파일 명령(&5)");
                        let _ = unsafe { AppendMenuW(menu, MF_POPUP, submenu.0 as usize, PCWSTR(text.as_ptr())) };
                    }
                }
                Attach(label, index) => {
                    // The classic popup itself, so its WM_INITMENUPOPUP availability refresh still applies.
                    let popup = unsafe { GetSubMenu(classic, *index as i32) };
                    if !popup.is_invalid() {
                        let text = wide(label);
                        let _ = unsafe { AppendMenuW(menu, MF_POPUP, popup.0 as usize, PCWSTR(text.as_ptr())) };
                        borrowed.push(popup);
                    }
                }
                Flag(label, flag) => append_flag(menu, label, flag),
                FlagSub(label, flags) => {
                    if let Ok(submenu) = unsafe { CreatePopupMenu() } {
                        for (label, flag) in *flags {
                            append_flag(submenu, label, flag);
                        }
                        let text = wide(label);
                        let _ = unsafe { AppendMenuW(menu, MF_POPUP, submenu.0 as usize, PCWSTR(text.as_ptr())) };
                    }
                }
                Tabs => {
                    let (labels, active) = self.document_tab_labels();
                    for (index, label) in labels.iter().enumerate().take(9) {
                        let text = wide(&format!("&{} {label}", index + 1));
                        let checked = if index == active { windows::Win32::UI::WindowsAndMessaging::MF_CHECKED } else { Default::default() };
                        let command = if index == active { 0 } else if index < active { MenuCommand::PreviousDocumentTab as usize } else { MenuCommand::NextDocumentTab as usize };
                        let _ = unsafe { AppendMenuW(menu, MF_STRING | checked, command, PCWSTR(text.as_ptr())) };
                    }
                }
            }
        }
        crate::customize::apply_menu(menu, menu_index, &borrowed);
        // The choice comes back here so that List rows can open their own lists.
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let _ = unsafe { InvalidateRect(Some(source), None, false) };
        let _ = unsafe { UpdateWindow(source) };
        let chosen = unsafe {
            TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | windows::Win32::UI::WindowsAndMessaging::TPM_RETURNCMD, point.x, point.y, None, owner, None)
        }.0 as usize;
        self.chrome.menu_open.set(None);
        self.chrome.hot.set(None);
        self.refresh_chrome();
        // Borrowed popups belong to the classic menu: detach them before destroying ours.
        let count = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemCount(Some(menu)) };
        for position in (0..count.max(0)).rev() {
            if borrowed.contains(&unsafe { GetSubMenu(menu, position) }) {
                let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::RemoveMenu(menu, position as u32, windows::Win32::UI::WindowsAndMessaging::MF_BYPOSITION) };
            }
        }
        let _ = unsafe { DestroyMenu(menu) };
        self.run_chrome_choice(owner, source, anchor, chosen);
    }

    /// Runs a row chosen from a Hangul menu: a List row opens its own list or dialog, and any
    /// other row is posted as its menu command. Hangul's chord shortcuts reach List rows here too.
    pub(super) fn run_chrome_choice(&self, owner: HWND, source: HWND, anchor: POINT, chosen: usize) {
        match chosen {
            0 => {}
            LIST_QUICK_CORRECT => self.chrome_quick_correct_list(owner, source, anchor),
            LIST_ARRANGE => self.chrome_arrange_list(owner, source, anchor),
            LIST_TEXT_DIRECTION => self.chrome_text_direction_list(source, anchor),
            LIST_GUIDES => self.chrome_guide_list(owner, source, anchor),
            LIST_VIEW_COLOUR => self.chrome_document_colour_list(owner, source, anchor),
            LIST_GRID => {
                hangul_chrome::toggle_view_flag("격자");
                let _ = unsafe { InvalidateRect(Some(owner), None, false) };
                self.refresh_chrome();
            }
            LIST_OUTLINE_TOGGLE => self.step_paragraph_outline(owner, 0),
            LIST_OUTLINE_DEEPER => self.step_paragraph_outline(owner, 1),
            LIST_OUTLINE_SHALLOWER => self.step_paragraph_outline(owner, -1),
            LIST_PARAGRAPH_BAND => self.insert_body_shape(owner, 8),
            LIST_FIND_DOCUMENT => self.find_body_document(owner),
            LIST_SORT => self.sort_body_paragraphs(owner),
            LIST_BOOKMARKS => self.open_body_bookmarks(owner),
            LIST_BULLETS => self.open_bullet_gallery(owner),
            LIST_NUMBER_TOGGLE => self.toggle_paragraph_list(owner, crate::preview::BodyList::Numbering),
            LIST_BULLET_TOGGLE => self.toggle_paragraph_list(owner, crate::preview::BodyList::Bullet),
            LIST_TRACK_DISPLAY => self.open_track_display(owner),
            LIST_OUTLINE_SHAPE => {
                use crate::outline_number_dialog::{engine_levels, scheme_of, show};
                let current = self.preview.borrow().outline_scheme().ok().and_then(|levels| scheme_of(&levels));
                if let Some(levels) = show(owner, current).and_then(engine_levels) {
                    let changed = self.preview.borrow_mut().set_outline_scheme(&levels);
                    match changed {
                        Ok(true) => {
                            self.sync_active_tsf(&mut self.preview.borrow_mut());
                            self.refresh_file_view(owner);
                            self.set_notice(owner, "개요 번호 모양을 바꿨습니다.");
                        }
                        Ok(false) => {}
                        Err(_) => self.set_notice(owner, "이 문서의 개요 번호 모양은 바꿀 수 없습니다."),
                    }
                }
            }
            LIST_PREFERENCES => self.open_preferences(owner),
            LIST_MEMO_SHAPE => {
                self.memo_shape_dialog(owner);
            }
            LIST_SKIN => {
                if crate::look_dialogs::show_skin(owner) {
                    use windows::Win32::Graphics::Gdi::{RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow};
                    let _ = unsafe { RedrawWindow(Some(owner), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN) };
                }
            }
            LIST_RUBY => self.insert_body_ruby(owner),
            LIST_CCL => self.insert_body_ccl(owner),

            LIST_KOGL => self.insert_body_kogl(owner),
            LIST_DROP_CAP => {
                if let Some(lines) = crate::look_dialogs::show_drop_cap(owner) {
                    let made = self.preview.borrow_mut().insert_drop_cap(lines);
                    match made {
                        Ok(()) => {
                            self.sync_active_tsf(&mut self.preview.borrow_mut());
                            self.refresh_file_view(owner);
                            self.set_notice(owner, "문단 첫 글자를 장식했습니다. 되돌리려면 실행 취소하거나 글상자를 지우세요.");
                        }
                        Err(_) => self.set_notice(owner, "이 문단의 첫 글자는 장식할 수 없습니다. 글자로 시작하는 본문 문단에 캐럿을 두세요."),
                    }
                }
            }
            LIST_OLE => self.show_ole_links(owner),

            LIST_WINDOWS => self.chrome_window_list(owner, source, anchor),
            LIST_INSERT_DOCUMENT => self.insert_document_file(owner),
            LIST_EDIT_OBJECT => self.modify_control(owner),
            LIST_OBJECT_PROPERTIES => {
                if let Some(command) = self.object_properties_command(owner) {
                    self.run_file_command(owner, command);
                }
            }
            flag if (FLAG_BASE..FLAG_BASE + hangul_chrome::VIEW_FLAGS.len()).contains(&flag) => {
                // As the 보기 tab's check boxes: some flags change the layout, all repaint.
                hangul_chrome::toggle_view_flag(hangul_chrome::VIEW_FLAGS[flag - FLAG_BASE].0);
                self.memo_view_changed(owner);
                self.layout_chat_pane(owner);
                self.layout_chrome(owner);
                let _ = unsafe { InvalidateRect(Some(owner), None, false) };
                self.refresh_chrome();
            }
            command => unsafe {
                let _ = PostMessageW(Some(owner), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, WPARAM(command), LPARAM(0));
            },
        }
    }

    /// Hangul 2024's 편집 and 보기 dropdowns; the classic menus hang below them.
    fn show_hangul_tab_menu(&self, owner: HWND, source: HWND, index: usize, anchor: POINT) {
        self.show_hangul_menu(owner, source, anchor, Self::hangul_menu_entries(index), index + 1);
    }

    fn hangul_menu_entries(index: usize) -> &'static [FileEntry] {
        use FileEntry::*;
        use MenuCommand as M;
        const EDIT: &[FileEntry] = &[
            Item("되돌리기(&U)", M::Undo), Item("다시 실행(&R)", M::Redo), Separator,
            Item("오려 두기(&T)", M::Cut), Item("복사하기(&C)", M::Copy), Item("붙이기(&P)", M::Paste),
            Item("골라 붙이기(&S)...", M::PasteChoice), Item("모양 복사(&Q)...", M::CaptureBodyFormat), Separator,
            Item("지우기(&E)", M::DeleteSelection), Item("조판 부호 지우기(&Y)...", M::RemoveControlCodes), Item("필드 지우기(&D)...", M::RemoveFields), Item("모두 선택(&L)", M::SelectAllBody), Separator,
            Sub("찾기(&F)", &[M::Find, M::Replace, M::FindNext, M::GoTo, M::PreviousCaretPosition, M::NextCaretPosition, M::MacroReplace]),
            Sub("찾아가기 단위(&G)", &[M::BrowsePrevious, M::BrowseNext, M::BrowseByPage, M::BrowseBySection, M::BrowseByLine, M::BrowseByStyle, M::BrowseByCode, M::BrowseByBookmark]),
            Sub("글자 바꾸기(&N)", &[M::ConvertHanja, M::ConvertToHangul, M::ConvertCase, M::ConvertWidth, M::ConvertKana, M::ConvertChinese]), List("정렬(&B)...", LIST_SORT), Separator,
            List("고치기(&M)...\tCtrl+N,K", LIST_EDIT_OBJECT), Separator, List("OLE 연결(&O)...", LIST_OLE), Item("OLE 개체 속성(&I)...", M::OleObjectProperties), Separator,
            Attach("기타 편집 명령", 1),
        ];
        const VIEW: &[FileEntry] = &[
            Item("확대/축소(&S)...", M::SetZoomPercent), Flag("쪽 윤곽(&A)", "쪽 윤곽"), FlagSub("표시/숨기기(&H)", &[("문단 부호(&P)", "문단 부호"), ("조판 부호(&C)", "조판 부호"), ("교정 부호(&R)", "교정 부호"), ("그림(&G)", "그림"), ("투명 선(&T)", "투명 선"), ("메모(&M)", "메모")]),
            FlagSub("메모(&E)", &[("모든 메모 표시(&A)", "메모"), ("메모 안내선 표시(&L)", "메모 안내선"), ("메모 내용 보기(&C)", "메모 내용")]),
            Sub("한자 발음(&P)", &[M::ToggleHanjaReading, M::HanjaReadingSettings]), List("격자 보기(&G)", LIST_GRID), Item("격자 설정(&I)...", M::GridSettings), List("안내선(&D)...", LIST_GUIDES), List("문서 보기 색(&C)...", LIST_VIEW_COLOUR), Separator,
            Sub("도구 상자(&T)", &[M::ToggleBasicToolbar, M::ToggleFormatToolbar, M::ToggleUserToolbar, M::CustomizeToolbars]),
            Sub("작업 창(&W)", &[M::PaneOutline, M::PanePages, M::PaneClipboard, M::PaneStyles, M::PaneBookmarks, M::PaneObjects, M::PaneQuickRun, M::PaneDictionary, M::PaneSide,
                M::WorkspaceNavigationPane, M::WorkspaceChatPane, M::DocumentFocusView]),
            Sub("쪽 배열(&Z)", &[M::PagesAuto, M::PagesSingle, M::PagesTwo, M::PagesFacing, M::PagesGrid, M::ZoomLock]),
            Sub("이동 막대/눈금자(&R)", &[M::ToggleHorizontalScrollBar, M::ToggleVerticalScrollBar, M::ToggleHorizontalRuler, M::ToggleVerticalRuler]),
            Sub("문서 창(&N)", &[M::NextDocumentTab, M::PreviousDocumentTab]), Separator,
            Sub("편집 화면 나누기(&B)", &[M::SplitNone, M::SplitHorizontal, M::SplitVertical, M::SplitBoth, M::NextSplitPane]), List("창 배열(&O)...", LIST_ARRANGE), List("창 목록(&F)...", LIST_WINDOWS), Separator,
            Tabs, Separator, Attach("기타 보기 명령", 2),
        ];
        const BORDERS: &[M] = &[M::CellBorderAll, M::CellBorderOutside, M::CellBorderInside, M::CellBorderInsideHorizontal, M::CellBorderInsideVertical,
            M::CellBorderTop, M::CellBorderBottom, M::CellBorderLeft, M::CellBorderRight, M::CellDiagonalDown, M::CellDiagonalUp, M::CellBorderNone,
            M::CellLineKind, M::CellLineWidth, M::CellLineColour, M::CellLookEach, M::CellLookAsOne];
        const FILLS: &[M] = &[M::CellFillDialog, M::CellFillColour, M::CellFillNone, M::CellShadeMore, M::CellShadeLess];
        const ALIGNS: &[M] = &[M::CellAlignTopLeft, M::CellAlignTopCentre, M::CellAlignTopRight, M::CellAlignMiddleLeft, M::CellAlignMiddleCentre,
            M::CellAlignMiddleRight, M::CellAlignBottomLeft, M::CellAlignBottomCentre, M::CellAlignBottomRight, M::CellVerticalTop, M::CellVerticalMiddle, M::CellVerticalBottom];
        const MARGINS: &[M] = &[M::CellMarginNone, M::CellMarginNarrow, M::CellMarginNormal, M::CellMarginWide, M::CellMarginDialog, M::TableInnerMarginDialog,
            M::TableMarginNone, M::TableMarginNarrow, M::TableMarginNormal, M::TableMarginWide, M::TableMarginDialog];
        const CAPTIONS: &[M] = &[M::CaptionTop, M::CaptionBottom, M::CaptionLeftTop, M::CaptionLeftMiddle, M::CaptionLeftBottom, M::CaptionRightTop,
            M::CaptionRightMiddle, M::CaptionRightBottom, M::CaptionNone, M::CaptionNumber, M::EditObjectCaption, M::EditFirstTableCaption];
        const CHART: &[MenuCommand] = &[M::InsertChart, M::InsertChartFromTable, M::EditChartData, M::ChartTurnRows, M::ChangeChartKind, M::ChartParts,
            M::ChartDesign, M::ChartFormat, M::ChartSeries, M::ChartTitle, M::ChartAxisTitles, M::ChartLabels, M::ChartGridLines,
            M::ChartLegendNone, M::ChartLegendRight, M::ChartLegendLeft, M::ChartLegendTop, M::ChartLegendBottom, M::ChartDataTable,
            M::ChartLayout1, M::ChartLayout2, M::ChartLayout3, M::ChartLayout4, M::ChartLayout5, M::ChartLayout6,
            M::ChartLayout7, M::ChartLayout8, M::ChartColours1, M::ChartColours2, M::ChartColours3, M::ChartColours4,
            M::ChartColours5, M::ChartColours6, M::ChartColours7, M::ChartColours8, M::ChartColours9, M::ChartStyle1,
            M::ChartStyle2, M::ChartStyle3, M::ChartStyle4, M::ChartStyle5, M::ChartStyle6, M::ChartStyle7, M::ChartStyle8];
        const TEXT_ART: &[MenuCommand] = &[M::InsertTextArt, M::EditTextArt, M::TextArtLeft, M::TextArtRight, M::TextArtCenter, M::TextArtJustify,
            M::TextArtDistribute, M::TextArtShadowNone, M::TextArtShadowApart, M::TextArtShadowJoined];
        const INSERT: &[FileEntry] = &[
            Sub("도형(&G)", &[M::ShapeTextBox, M::ShapeVerticalTextBox, M::ShapeRectangle, M::ShapeEllipse, M::ShapeLine, M::ShapeArc, M::ShapePolygon, M::ShapeCurve, M::ShapeFreeLine, M::ShapeRoundRectangle, M::ShapePalette, M::DrawContinuously]),
            Sub("연결선(&Z)", &[M::ConnectorStraight, M::ConnectorStraightArrow, M::ConnectorStraightBoth, M::ConnectorBent, M::ConnectorBentArrow, M::ConnectorBentBoth,
                M::ConnectorCurved, M::ConnectorCurvedArrow, M::ConnectorCurvedBoth]),
            Sub("그림(&P)", &[M::InsertPng, M::InsertPictureByDrag, M::DrawingGallery, M::InsertScreenShot, M::ReplacePicture, M::SavePicture, M::SaveAllPictures, M::ReducePictures,
                M::EmbedPicture, M::RefreshLinkedPictures, M::PictureInformation, M::RegisterDrawingPiece, M::SaveObjectAsPicture, M::ResizePicture, M::DeletePicture]),
            Sub("표(&T)", &[M::InsertTable, M::InsertTableGrid, M::TableGallery, M::ConvertTabularText, M::ConvertTableToText, M::TableCellSize, M::TablePagination, M::TableFormula, M::CalculateTableCell,
                M::InsertThousandsSeparators, M::RemoveThousandsSeparators]),
            Item("표/셀 속성(&2)...", M::TableProperties), Sub("셀 테두리(&3)", BORDERS), Sub("셀 배경(&4)", FILLS), Sub("셀 정렬(&5)", ALIGNS), Sub("표·셀 여백(&6)", MARGINS),
            Sub("차트(&J)", CHART), Sub("글맵시(&W)", TEXT_ART), Item("글상자(&Q)", M::EditTextBox), Sub("멀티미디어(&R)", &[M::InsertVideo, M::InsertSound, M::PlayVideo]),
            Item("수식(&S)...", M::InsertEquation), Sub("개체(&O)", &[M::InsertOleObject, M::EditOleObject, M::OleObjectProperties]),
            Sub("캡션 넣기(&M)", CAPTIONS), List("문단 띠(&L)", LIST_PARAGRAPH_BAND), Separator,
            Sub("입력 도우미(&N)", &[M::InputHelperPhrases, M::InputHelperOverlap, M::InputHelperLoanword, M::RomanizeSelection, M::InputHelperRomanRegister]),
            Sub("상용구 항목(&V)", &[M::ItemPageNumber, M::ItemPageCount, M::ItemPageOfCount, M::ItemAuthor, M::ItemTitle, M::ItemLastSavedBy, M::ItemCreated, M::ItemLastSaved, M::ItemLastPrinted, M::ItemFileName, M::ItemFilePath, M::ItemAuthorPageDate]),
            Item("문서 속성 삽입(&7)...", M::InsertDocumentProperty),
            Sub("채우기(&I)", &[M::FillTableIntegers, M::FillTableCopies, M::FillTableDatesDaily, M::FillTableFormulas]),
            Sub("주석(&K)", &[M::AddFootnote, M::AddEndnote, M::EditFootnote, M::EditEndnote, M::NoteShape, M::PreviousNote, M::NextNote, M::DeleteNote, M::ConvertNote, M::ConvertFootnotes, M::ConvertEndnotes, M::ExchangeNotes, M::RestoreNoteNumber, M::SaveNotes, M::InsertHiddenComment]),
            Sub("양식 개체(&X)", &[M::InsertFormPushButton, M::InsertFormCheckBox, M::InsertFormComboBox, M::InsertFormListBox, M::InsertFormRadioButton, M::InsertFormEdit, M::InsertFormScrollBar, M::FormDesignMode, M::FormProperties, M::FormCharacterShape, M::FormRadioGroup]),
            Sub("날짜/시간/파일 이름(&D)", &[M::InsertCalendarStampNow, M::InsertCalendarCode, M::InsertCalendarStamp]), List("덧말 넣기(&A)...", LIST_RUBY),
            List("문서 끼워 넣기(&F)...", LIST_INSERT_DOCUMENT), Separator,
            Item("문자표(&C)...", M::InsertSymbol), Sub("한자 입력(&H)", &[M::ConvertHanja, M::RegisterHanjaWord, M::InputHanjaByRadical, M::InputHanjaByMeaning]), Separator,
            Sub("메모(&U)", &[M::InsertBodyMemo, M::MemoShapeDialog, M::EditBodyMemo, M::FindBodyMemo, M::PreviousBodyMemo, M::NextBodyMemo, M::DeleteBodyMemo]),
            Item("상호 참조(&E)...", M::InsertCrossReference), List("책갈피(&B)...", LIST_BOOKMARKS), Item("하이퍼링크(&Y)...", M::InsertHyperlink),
        ];
        const FORMAT: &[FileEntry] = &[
            Item("글자 모양(&L)...", M::CharacterShapeDialog), Item("문단 모양(&M)...", M::ParagraphShapeDialog), List("문단 첫 글자 장식(&D)...", LIST_DROP_CAP), Separator,
            Sub("글자 서식(&H)", &[M::Bold, M::Italic, M::Underline, M::Strikethrough, M::BodySuperscript, M::BodySubscript, M::CharacterBorder, M::NormalCharacterShape,
                M::BodySizeLarger, M::BodySizeSmaller, M::NarrowerSpacing, M::WiderSpacing, M::NarrowerRatio, M::WiderRatio]),
            Sub("글자 색(&J)", &[M::TextColourBlack, M::TextColourRed, M::TextColourBlue, M::TextColourPurple, M::TextColourGreen, M::TextColourYellow, M::TextColourCyan, M::TextColourWhite]),
            Sub("형광펜(&K)", &[M::HighlightText, M::HighlightColour, M::PreviousHighlight, M::NextHighlight, M::RemoveHighlight]),
            Sub("문단 서식(&G)", &[M::SingleLineInput, M::KeepWithNextParagraph, M::ProtectParagraph, M::QuickHangingIndent, M::InsertLineTabs, M::RemoveLineTabs]),
            Item("왼쪽에서 오른쪽(&4)", M::ParagraphLeftToRight), Item("오른쪽에서 왼쪽(&5)", M::ParagraphRightToLeft), Separator,
            Item("문단 번호 모양(&N)...", M::NumberBulletDialog), List("문단 번호 적용/해제(&U)\tCtrl+Shift+Insert", LIST_NUMBER_TOGGLE),
            List("글머리표 적용/해제(&B)\tCtrl+Shift+Delete", LIST_BULLET_TOGGLE), Item("그림 글머리표 적용/해제(&E)", M::TogglePictureBullet),
            Item("글머리표 모양(&F)...", M::BulletDialog), Item("그림 글머리표 모양(&I)...", M::PictureBulletDialog), Separator,
            List("개요 번호 모양(&T)...", LIST_OUTLINE_SHAPE), List("개요 적용/해제(&O)\tCtrl+Insert", LIST_OUTLINE_TOGGLE), Separator,
            List("한 수준 증가(&A)\tCtrl+Num -", LIST_OUTLINE_SHALLOWER), List("한 수준 감소(&C)\tCtrl+Num +", LIST_OUTLINE_DEEPER), Separator,
            Item("스타일(&S)...", M::ParagraphStyle), Item("스타일마당(&Y)...", M::StyleMadang), Separator,
            List("개체 속성(&P)...", LIST_OBJECT_PROPERTIES),
            Sub("개체 모양(&Q)", crate::object_commands::SHAPE), Sub("개체 그림자(&R)", crate::object_commands::SHADOW),
            Sub("개체 배치(&V)", crate::object_commands::PLACE), Sub("개체 맞춤(&Z)", crate::object_commands::ALIGN),
            Sub("회전/대칭(&W)", crate::object_commands::TURN), Sub("글상자(&X)", crate::object_commands::TEXT_BOX),
            Sub("그림(&1)", crate::object_commands::PICTURE),
        ];
        const PAGE: &[FileEntry] = &[
            Item("편집 용지(&J)...", M::PageSetup), Sub("용지 방향(&V)", &[M::PagePortrait, M::PageLandscape]),
            Sub("쪽 여백(&Y)", &[M::PageMarginsBasic, M::PageMarginsNarrow, M::PageMarginsNormal, M::PageMarginsWide, M::PageMarginsCustom]), Item("글자 방향(&C)...", M::TextDirectionSettings),
            Item("쪽 테두리/배경(&B)...", M::PageBorderDialog), Item("바탕쪽(&F)...", M::MasterPageEdit),
            Sub("바탕쪽 편집(&Q)", &[M::MasterPageKinds, M::MasterKindBoth, M::MasterKindOdd, M::MasterKindEven, M::MasterKindLast, M::MasterKindPage,
                M::MasterPreviousSection, M::MasterNextSection, M::MasterPrevious, M::MasterNext, M::MasterDelete, M::MasterDeleteSection, M::MasterDeleteAll,
                M::MasterToFront, M::MasterHideFirst, M::MasterImport, M::MasterLinkPrevious, M::MasterOverlap, M::MasterNewSection, M::MasterShowMargins,
                M::StoryScreenClose, M::SectionMasterLine, M::SectionMasterPosition]), Separator,
            Item("머리말/꼬리말(&H)...", M::HeaderFooterDialog),
            Sub("머리말/꼬리말 편집(&X)", &[M::EditHeader, M::EditFooter, M::HeaderFooterPrevious, M::HeaderFooterNext, M::HeaderFooterDelete,
                M::MasterShowMargins, M::StoryScreenClose]),
            Item("쪽 번호 매기기(&G)...", M::PageNumberPlacement),
            Item("새 번호로 시작(&W)...", M::InsertNewNumber), Item("현재 쪽만 감추기(&I)...", M::HideBodyPage),
            Sub("쪽 번호 넣기(&T)", &[M::InsertCurrentPageNumber, M::InsertPageCount, M::InsertPageNumberOfCount, M::InsertPageNumberDialog]),
            Sub("줄 번호(&M)", &[M::LineNumbersShow, M::LineNumbersSkipParagraph, M::SectionLineNumbers]), Separator,
            Item("쪽 나누기(&P)", M::InsertPageBreak), Item("단 나누기(&D)", M::InsertColumnBreak), Separator,
            Sub("단(&U)", &[M::SectionOneColumn, M::SectionTwoColumns, M::SectionThreeColumns, M::SectionLeftColumns, M::SectionRightColumns,
                M::SectionColumnsDialog, M::MoveToLeftColumn, M::MoveToRightColumn]),
            Item("단 설정 나누기(&N)", M::InsertMultiColumnBreak), Item("구역 설정(&E)...", M::SectionSettings),
            Item("구역 나누기(&S)", M::InsertSectionBreak), Item("앞 구역과 합치기(&Z)", M::MergeBodySection), Separator,
            Item("쪽 복사하기(&K)", M::CopyPage), Item("쪽 붙이기(&O)", M::PastePage),
            Item("쪽 지우기(&R)", M::DeletePage), Separator,
            Item("원고지(&A)...", M::ManuscriptDocument), Sub("라벨(&L)", &[M::LabelDocument, M::LabelAddPage]),
        ];
        const SECURITY: &[FileEntry] = &[
            Item("문서 암호 설정(&W)...", M::ProtectOriginal), Item("문서 암호 변경/해제(&R)...", M::ChangeDocumentPassword),
            Item("쓰기 암호 입력(&K)...", M::UnlockWriting), Separator,
            Item("배포용 문서로 저장(&B)...", M::SaveDistribution), Item("배포용 문서 편집(&I)...", M::EditDistribution),
            Item("배포용 문서 암호 변경/해제(&H)...", M::ChangeDistributionPassword), Separator,
            Sub("개인 정보 보호(&P)", &[M::PrivacyProtect, M::PrivacyProtectSelection, M::PrivacyRelease, M::PrivacyPasswordChange]), Separator,
            Item("문서 보안 설정(&S)...", M::DocumentSecurityLevel),
        ];
        const REVIEW: &[FileEntry] = &[
            Sub("교정 부호(&R)", &[M::ProofMarkClipping, M::ProofMarkChange, M::ProofMarkErase, M::ProofMarkAttach, M::ProofMarkLineAttach, M::ProofMarkSawtooth, M::ProofMarkThinking, M::ProofMarkPraise, M::ProofMarkLine, M::ProofMarkSpace, M::ProofMarkInsert, M::ProofMarkSymbol, M::ProofMarkLineBreak, M::ProofMarkLineSpace, M::ProofMarkMemo, M::ProofMarkLineLink, M::ProofMarkTransfer, M::ProofMarkLineTransfer, M::ProofMarkRightMove, M::ProofMarkLeftMove]),
            Item("자료 연결(&L)...", M::ProofMarkDataLink), Separator,
            Item("변경 내용 추적(&C)", M::TrackChangesToggle), Item("사용자 이름 변경(&N)...", M::TrackUserName),
            Item("변경 내용 보호(&P)...", M::TrackProtection), List("변경 내용 표시 설정(&S)...", LIST_TRACK_DISPLAY),
            Sub("변경 내용 보기(&W)", &[M::ShowOriginalText, M::ShowOriginalWithChanges, M::ShowFinalWithChanges, M::ShowFinalText, M::TrackShowText, M::TrackShowFormats, M::TrackShowNotes, M::TrackShowMemos]),
            Sub("변경 내용 적용(&A)", &[M::AcceptChangeAtCaret, M::AcceptChangeNext, M::AcceptChangePrevious, M::AcceptShownChanges, M::AcceptTrackedChanges]),
            Sub("변경 내용 적용 안 함(&X)", &[M::RejectChangeAtCaret, M::RejectChangeNext, M::RejectChangePrevious, M::RejectShownChanges, M::RejectTrackedChanges]),
            Sub("변경 내용 이동(&G)", &[M::PreviousTrackedChange, M::NextTrackedChange]), Separator,
            Item("문서 이력 관리(&V)...", M::DocumentVersions), Item("문서 비교(&D)...", M::CompareDocuments), Separator,
            Item("새 메모(&M)", M::InsertBodyMemo), List("메모 모양(&F)...", LIST_MEMO_SHAPE), Flag("모든 메모 표시(&U)", "메모"),
        ];
        const TOOLS: &[FileEntry] = &[
            Item("맞춤법(&S)...", M::SpellingCheck), Item("한컴 사전(&H)...", M::HancomDictionary), Item("한자 사전(&J)...", M::HanjaDictionary), Item("유의어/반의어 사전(&T)...", M::Thesaurus),
            Item("낱말 사전(&W)...", M::WordDictionary),
            Sub("번역(&B)", &[M::TranslateText, M::TranslateParagraph, M::TranslateDocument, M::TranslateCancel, M::TranslateEnglish, M::TranslateKorean, M::TranslateJapanese, M::TranslateChinese]), List("빠른 교정(&Q)...", LIST_QUICK_CORRECT), Separator,
            Item("업무 관리(&D)...", M::Workspaces), Sub("메일 머지(&M)", &[M::InsertMailMergeField, M::MakeMailMerge, M::FillBodyFormFields]),
            Sub("스크립트 매크로(&R)", &[M::DefineKeyMacro, M::RunKeyMacro, M::PauseKeyMacro, M::StopKeyMacro, M::DocumentMacros, M::MacroSecurityLevel, M::MacroLibrary, M::MacroReplace, M::BusinessTemplates]),
            Sub("차례/색인(&C)", &[M::MakeContents, M::RefreshContents, M::RefreshAllContents, M::MarkContentsTitle, M::HideContents, M::IndexMake, M::IndexMark]), Sub("참고 문헌(&G)", &[M::CitationAdd, M::CitationManage, M::CitationBibliography, M::CitationRefresh]),
            Sub("블록 계산(&L)", &[M::CalculateTableCell, M::FillTableFormulas, M::FillTableFormulaValues]),
            List("문서 찾기(&F)...", LIST_FIND_DOCUMENT), Sub("개인 정보 바꾸기(&E)", &[M::PrivacyReplaceNow, M::PrivacyFindReplace]), Separator,
            Sub("프레젠테이션(&P)", &[M::RunPresentation, M::PresentationSettings, M::PreviousPresentationSection, M::NextPresentationSection, M::PresentationRange]), Separator,
            Item("AI 도우미(&1)", M::ModelPrompt), Separator,
            Sub("글자판(&K)", &[M::ChangeKeyboardLayout, M::ShowKeyboardLayout, M::ToggleAutoKeyboard, M::ShowShortcutMatrix, M::ShowHangulCommandMap]), Separator,
            Item("추가 기능 설정(&A)...", M::OptionalModules), Item("사용자 설정(&Z)...", M::CustomizeToolbars),
            List("환경 설정(&U)...", LIST_PREFERENCES), List("스킨 설정(&I)...", LIST_SKIN), Separator,
            Attach("업무", 3), Attach("AI", 4), Attach("도움말", 5),
        ];
        match index {
            0 => EDIT,
            1 => VIEW,
            2 => INSERT,
            3 => FORMAT,
            4 => PAGE,
            5 => SECURITY,
            6 => REVIEW,
            _ => TOOLS,
        }
    }

    /// Shows a list as a popup under `anchor` and returns the chosen index.
    pub(super) fn chrome_choice(&self, source: HWND, anchor: POINT, items: &[String], checked: Option<usize>) -> Option<usize> {
        use windows::Win32::UI::WindowsAndMessaging::{MF_CHECKED, TPM_NONOTIFY, TPM_RETURNCMD};
        let menu = unsafe { CreatePopupMenu() }.ok()?;
        for (index, item) in items.iter().enumerate() {
            let text: Vec<u16> = item.encode_utf16().chain([0]).collect();
            let flags = if checked == Some(index) { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(text.as_ptr())) };
        }
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let chosen = unsafe {
            TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, source, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        usize::try_from(chosen.0).ok().filter(|chosen| *chosen > 0).map(|chosen| chosen - 1)
    }

    /// The 글꼴 list, in 탭별 목록's tabs when given; with 서식 도구 상자에서 글꼴 미리 보기
    /// (`preview`) each name is drawn in its own font.
    fn chrome_font_choice(
        &self, source: HWND, anchor: POINT, names: &[String], checked: Option<usize>,
        tabs: Option<&[(&str, std::ops::Range<usize>)]>, declared: usize, preview: bool,
    ) -> Option<usize> {
        use windows::Win32::UI::WindowsAndMessaging::{MF_CHECKED, MF_OWNERDRAW, MF_POPUP, MF_SEPARATOR, TPM_NONOTIFY, TPM_RETURNCMD};
        let menu = unsafe { CreatePopupMenu() }.ok()?;
        let add = |menu: HMENU, index: usize| {
            let kind = if preview { MF_OWNERDRAW } else { MF_STRING };
            let flags = if checked == Some(index) { kind | MF_CHECKED } else { kind };
            if preview {
                // An owner-drawn item's "text" is its item data: the index into FONT_PREVIEW.
                let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(index as *const u16)) };
            } else {
                let text: Vec<u16> = names[index].encode_utf16().chain([0]).collect();
                let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(text.as_ptr())) };
            }
        };
        match tabs {
            // 탭별 목록: one submenu per kind of font; the menu owns and frees them.
            Some(tabs) => for (label, range) in tabs {
                let Ok(part) = (unsafe { CreatePopupMenu() }) else { continue };
                for index in range.clone() {
                    add(part, index);
                }
                let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
                let _ = unsafe { AppendMenuW(menu, MF_POPUP, part.0 as usize, PCWSTR(wide.as_ptr())) };
            },
            None => for index in 0..names.len() {
                // A line parts the document's own fonts from the installed ones after them.
                if index == declared && index > 0 {
                    let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
                }
                add(menu, index);
            },
        }
        FONT_PREVIEW.set(names.to_vec());
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let chosen = unsafe {
            TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, source, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        FONT_PREVIEW.set(Vec::new());
        usize::try_from(chosen.0).ok().filter(|chosen| *chosen > 0).map(|chosen| chosen - 1)
    }

    /// Changes the selection's character shape the way the format bar does in Hangul.
    fn chrome_change_shape(&self, owner: HWND, change: impl FnOnce(&mut crate::preview::CharacterShape, &crate::preview::CharacterShapeTarget)) {
        let target = match self.preview.try_borrow().map(|preview| preview.character_shape_target()) {
            Ok(Ok(target)) => target,
            _ => return self.set_notice(owner, "글자 모양을 바꿀 본문에 캐럿을 놓으세요."),
        };
        let mut shape = target.shape.clone();
        change(&mut shape, &target);
        self.run_edit_key(owner, |preview| preview.apply_character_shape(&target, &shape));
        self.refresh_chrome();
    }

    pub(super) fn chrome_font_language_list(&self, source: HWND, anchor: POINT) {
        let items: Vec<String> = FONT_LANGUAGES.iter().map(|name| (*name).to_owned()).collect();
        let Some(index) = self.chrome_choice(source, anchor, &items, Some(self.chrome.font_language.get())) else { return };
        self.chrome.font_language.set(index);
        self.refresh_chrome();
    }

    pub(super) fn chrome_font_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        let Ok(Ok(target)) = self.preview.try_borrow().map(|preview| preview.character_shape_target()) else {
            return self.set_notice(owner, "글꼴을 바꿀 본문에 캐럿을 놓으세요.");
        };
        let language = self.chrome.font_language.get();
        let slot = language.saturating_sub(1).min(6);
        let fonts = target.fonts.get(slot).cloned().unwrap_or_default();
        let declared: Vec<String> = fonts.iter().map(|(_, name)| name.clone()).collect();
        // 오피스 글꼴 우선 표시 may put some names first.
        let order = crate::phrases::font_list_order(&declared);
        let mut names: Vec<String> = order.iter().map(|&index| declared[index].clone()).collect();
        let current = order.iter().position(|&index| fonts[index].0 == target.shape.fonts[slot]);
        // Hangul lists every installed font after the document's own ones. 탭별 목록 groups them
        // as Hangul's tabs do: 모든 글꼴, 제목, 본문, 꾸미기, 한컴 글꼴, 시스템 글꼴, and 글꼴 목록
        // 설정's own list. Hangul fills 제목/본문/꾸미기 from its own catalogue; Jueony sorts each
        // installed family by its name and OS/2 table (crate::font_category).
        let own = names.len();
        let tabs = crate::phrases::font_list_tabs();
        let details = crate::font_check::installed_font_details();
        let installed: Vec<&crate::font_check::FontDetails> = details.iter().filter(|font| !declared.contains(&font.name)).collect();
        let push_group = |names: &mut Vec<String>, part: Vec<String>| {
            let start = names.len();
            names.extend(crate::phrases::font_list_order(&part).into_iter().map(|index| part[index].clone()));
            start..names.len()
        };
        let all = push_group(&mut names, installed.iter().map(|font| font.name.clone()).collect());
        let mut groups = vec![("모든 글꼴".to_owned(), 0..all.end)];
        if tabs {
            for (category, label) in crate::font_category::TABS {
                let part = push_group(&mut names, details.iter().filter(|font| font.category == category).map(|font| font.name.clone()).collect());
                groups.push((label.to_owned(), part));
            }
            let hancom = push_group(&mut names, details.iter().filter(|font| font.hancom).map(|font| font.name.clone()).collect());
            let system = push_group(&mut names, details.iter().filter(|font| !font.hancom).map(|font| font.name.clone()).collect());
            groups.push(("한컴 글꼴".to_owned(), hancom));
            groups.push(("시스템 글꼴".to_owned(), system));
            if let Some((list_name, fonts)) = crate::phrases::user_font_list() {
                let mine = names.len()..names.len() + fonts.len();
                names.extend(fonts);
                groups.push((list_name, mine));
            }
        }
        let tab_view: Vec<(&str, std::ops::Range<usize>)> = groups.iter().map(|(label, range)| (label.as_str(), range.clone())).collect();
        let preview = crate::phrases::preference(crate::phrases::FONT_PREVIEW);
        let chosen = if preview || tabs {
            self.chrome_font_choice(source, anchor, &names, current, if tabs { Some(&tab_view) } else { None }, own, preview)
        } else {
            self.chrome_choice(source, anchor, &names, current)
        };
        let Some(index) = chosen else { return };
        let name = names[index].clone();
        // 영문 글꼴을 대표 글꼴로 자동 등록 off: an English-only font chosen as 대표 goes on 영문 only.
        let english_only = details.iter().any(|font| font.name == name && !font.hangul);
        let language = if language == 0 && english_only && !crate::phrases::preference(crate::phrases::ENGLISH_REPRESENTATIVE) { 2 } else { language };
        let slot = language.saturating_sub(1).min(6);
        if !declared.contains(&name) {
            // A font the document does not declare yet joins it as a TrueType face.
            let result = self.preview.try_borrow_mut().map_err(|_| DocumentError::Unsupported)
                .and_then(|mut preview| preview.apply_installed_font(language, &name));
            match result {
                Ok(()) => {
                    self.sync_active_tsf(&mut self.preview.borrow_mut());
                    self.refresh_file_view(owner);
                    self.refresh_chrome();
                }
                Err(DocumentError::InvalidRange) => self.set_notice(owner, "문서에 없는 글꼴은 글자를 블록으로 선택한 뒤 고르세요."),
                Err(_) => self.set_notice(owner, "이 문서에는 설치된 글꼴을 더할 수 없습니다."),
            }
            invalidate(owner);
            return;
        }
        self.chrome_change_shape(owner, |shape, target| {
            for (each, fonts) in target.fonts.iter().enumerate().take(7) {
                if language != 0 && each != slot {
                    continue;
                }
                if let Some((id, _)) = fonts.iter().find(|(_, candidate)| *candidate == name) {
                    shape.fonts[each] = *id;
                }
            }
        });
    }

    pub(super) fn chrome_size_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        const SIZES: [i32; 20] = [8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 28, 32, 36, 40, 48, 72];
        let current = self.preview.try_borrow().ok().and_then(|preview| preview.caret_format_summary()).map(|(_, size, _)| size);
        let items: Vec<String> = SIZES.iter().map(|size| size.to_string()).collect();
        let checked = current.and_then(|size| SIZES.iter().position(|candidate| candidate * 100 == size));
        let Some(index) = self.chrome_choice(source, anchor, &items, checked) else { return };
        let size = SIZES[index] * 100;
        self.chrome_change_shape(owner, |shape, _| shape.size = size);
    }

    pub(super) fn chrome_line_spacing_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        const SPACINGS: [i32; 9] = [100, 130, 150, 160, 180, 200, 250, 300, 400];
        let Ok(Ok(target)) = self.preview.try_borrow().map(|preview| preview.paragraph_shape_target()) else {
            return self.set_notice(owner, "줄 간격을 바꿀 본문 문단에 캐럿을 놓으세요.");
        };
        let items: Vec<String> = SPACINGS.iter().map(|spacing| format!("{spacing} %")).collect();
        let checked = SPACINGS.iter().position(|spacing| *spacing == target.shape.line_spacing);
        let Some(index) = self.chrome_choice(source, anchor, &items, checked) else { return };
        let mut shape = target.shape;
        shape.line_spacing = SPACINGS[index];
        self.run_edit_key(owner, |preview| preview.apply_paragraph_shape(&target, &shape));
        self.refresh_chrome();
    }

    pub(super) fn chrome_color_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        // Hangul's palette of theme colours, their shades and the standard colours.
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let Some(colour) = crate::color_palette::pick_colour(owner, point) else { return };
        self.chrome_change_shape(owner, |shape, _| shape.color = colour);
    }

    /// Hangul's 빠른 교정 menu: 빠른 교정 내용, and the 동작 and 효과음 switches checked when on.
    fn chrome_quick_correct_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        use windows::Win32::UI::WindowsAndMessaging::{MF_CHECKED, MF_GRAYED, TPM_NONOTIFY, TPM_RETURNCMD};
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        let items: [(&str, Option<bool>); 4] = [
            ("빠른 교정 내용(&R)...\tShift+F8", None),
            ("빠른 교정 동작(&A)", Some(crate::phrases::quick_correct_enabled())),
            // Switching the input method automatically is left to Windows.
            ("입력기 자동 실행(&I)", Some(false)),
            ("빠른 교정 효과음(&S)", Some(crate::phrases::quick_correct_sound())),
        ];
        for (index, (label, checked)) in items.iter().enumerate() {
            let text: Vec<u16> = label.encode_utf16().chain([0]).collect();
            let mut flags = MF_STRING;
            if *checked == Some(true) { flags |= MF_CHECKED; }
            if index == 2 { flags |= MF_GRAYED; }
            let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(text.as_ptr())) };
        }
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let chosen = unsafe {
            TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, source, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        match chosen.0 {
            1 => self.open_quick_corrections(owner),
            2 => crate::phrases::toggle_quick_correct(),
            4 => crate::phrases::toggle_quick_correct_sound(),
            _ => {}
        }
    }

    /// Hangul's 창 배열 menu: lay the editor's windows out side by side, one above another,
    /// overlapping, or minimise them all.
    /// Hangul's 창 목록: the open editor windows; choosing one brings it to the front.
    fn chrome_window_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        use windows::Win32::Foundation::{LPARAM, TRUE};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumThreadWindows, GetClassNameW, GetWindowTextW, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindow,
        };
        unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> windows::core::BOOL {
            let mut class = [0_u16; 64];
            let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
            if unsafe { IsWindowVisible(window) }.as_bool() && String::from_utf16_lossy(&class[..length]) == "JueonyNativeWindow" {
                unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
            }
            TRUE
        }
        let mut windows: Vec<HWND> = Vec::new();
        let thread = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(owner, None) };
        let _ = unsafe { EnumThreadWindows(thread, Some(collect), LPARAM(&mut windows as *mut Vec<HWND> as isize)) };
        if windows.is_empty() {
            windows.push(owner);
        }
        let titles: Vec<String> = windows.iter().enumerate().map(|(index, window)| {
            let mut title = [0_u16; 260];
            let length = unsafe { GetWindowTextW(*window, &mut title) }.max(0) as usize;
            format!("&{} {}", index + 1, String::from_utf16_lossy(&title[..length]))
        }).collect();
        let current = windows.iter().position(|window| *window == owner);
        let Some(choice) = self.chrome_choice(source, anchor, &titles, current) else { return };
        let Some(target) = windows.get(choice).copied() else { return };
        unsafe {
            if IsIconic(target).as_bool() {
                let _ = ShowWindow(target, SW_RESTORE);
            }
            let _ = SetForegroundWindow(target);
        }
    }

    fn chrome_arrange_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        use windows::Win32::Foundation::{LPARAM, TRUE};
        use windows::Win32::UI::WindowsAndMessaging::{
            CascadeWindows, EnumThreadWindows, GetClassNameW, IsWindowVisible, MDITILE_HORIZONTAL, MDITILE_VERTICAL,
            TileWindows,
        };
        let items = ["가로 배열(&H)", "세로 배열(&V)", "겹치게 배열(&O)", "모두 아이콘으로(&I)\tCtrl+W,M"].map(str::to_owned);
        let Some(choice) = self.chrome_choice(source, anchor, &items, None) else { return };
        if choice == 3 {
            // 모두 아이콘으로 covers the windows Alt+N opened in their own processes too.
            return self.minimize_all_windows(owner);
        }
        // Every visible editor window on this thread.
        unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> windows::core::BOOL {
            let mut class = [0_u16; 64];
            let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
            if unsafe { IsWindowVisible(window) }.as_bool() && String::from_utf16_lossy(&class[..length]) == "JueonyNativeWindow" {
                unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
            }
            TRUE
        }
        let mut windows: Vec<HWND> = Vec::new();
        let thread = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(owner, None) };
        let _ = unsafe { EnumThreadWindows(thread, Some(collect), LPARAM(&mut windows as *mut Vec<HWND> as isize)) };
        if windows.is_empty() {
            windows.push(owner);
        }
        unsafe {
            match choice {
                0 => { TileWindows(None, MDITILE_VERTICAL, None, Some(&windows)); }
                1 => { TileWindows(None, MDITILE_HORIZONTAL, None, Some(&windows)); }
                _ => { CascadeWindows(None, Default::default(), None, Some(&windows)); }
            }
        }
    }

    /// Hangul's 안내선 menu: show or hide the drawing guides and the object-moving guides.

    fn chrome_guide_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        use windows::Win32::UI::WindowsAndMessaging::{MF_CHECKED, TPM_NONOTIFY, TPM_RETURNCMD};
        const GUIDES: [(&str, &str); 2] = [("그리기 안내선", "그리기 안내선 보기(&G)"), ("개체 이동 안내선", "개체 이동 안내선 보기(&V)")];
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        for (index, (flag, label)) in GUIDES.iter().enumerate() {
            let text: Vec<u16> = label.encode_utf16().chain([0]).collect();
            let flags = if hangul_chrome::view_flag(flag) { MF_STRING | MF_CHECKED } else { MF_STRING };
            let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(text.as_ptr())) };
        }
        let settings: Vec<u16> = "개체 이동 안내선 설정(&D)...".encode_utf16().chain([0]).collect();
        let _ = unsafe { AppendMenuW(menu, MF_STRING, 3, PCWSTR(settings.as_ptr())) };
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let chosen = unsafe {
            TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, source, None)
        };
        let _ = unsafe { DestroyMenu(menu) };
        if chosen.0 == 3 {
            self.object_tool_command(owner, MenuCommand::ObjectGuideSettings);
            return;
        }
        if let Some((flag, _)) = usize::try_from(chosen.0).ok().and_then(|chosen| chosen.checked_sub(1)).and_then(|index| GUIDES.get(index)) {
            hangul_chrome::toggle_view_flag(flag);
            invalidate(owner);
            self.refresh_chrome();
        }
    }

    /// Hangul's 문서 보기 색: how the page is shown, with the current choice checked. The last
    /// item picks the 사용자 색 paper from the palette.
    fn chrome_document_colour_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        let mut items: Vec<String> = hangul_chrome::VIEW_COLOURS.iter().map(|name| (*name).to_owned()).collect();
        items.push("사용자 색 설정...".to_owned());
        let Some(index) = self.chrome_choice(source, anchor, &items, Some(hangul_chrome::view_colour())) else { return };
        if index == hangul_chrome::VIEW_COLOURS.len() {
            let mut point = anchor;
            let _ = unsafe { ClientToScreen(source, &mut point) };
            let Some(paper) = crate::color_palette::pick_colour(owner, point) else { return };
            hangul_chrome::set_view_colour(hangul_chrome::VIEW_COLOURS.len() - 1, Some(paper));
        } else {
            hangul_chrome::set_view_colour(index, None);
        }
        invalidate(owner);
        self.refresh_chrome();
    }

    /// Hangul's 형광펜: the same palette; white takes the shade away.
    pub(super) fn chrome_highlight_list(&self, owner: HWND, source: HWND, anchor: POINT) {
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let Some(colour) = crate::color_palette::pick_colour(owner, point) else { return };
        self.run_edit_key(owner, |preview| preview.highlight_characters(colour));
        self.refresh_chrome();
    }

    /// Shows an icon beside a menu item, rendering and caching it on first use.
    fn set_menu_icon(&self, owner: HWND, menu: HMENU, command: MenuCommand, icon: crate::hangul_chrome::icons::Icon) {
        use windows::Win32::UI::WindowsAndMessaging::{MENUITEMINFOW, MIIM_BITMAP, SetMenuItemInfoW};
        let cached = self.chrome.menu_icons.borrow().iter().find(|(candidate, _)| *candidate == icon).map(|(_, bitmap)| *bitmap);
        let bitmap = cached.or_else(|| {
            let dpi = dpi(owner);
            let bitmap = self.chrome.painter.borrow().as_ref()?.icon_bitmap(icon, px(16.0, dpi), dpi)?;
            self.chrome.menu_icons.borrow_mut().push((icon, bitmap));
            Some(bitmap)
        });
        if let Some(bitmap) = bitmap {
            let info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_BITMAP,
                hbmpItem: bitmap,
                ..Default::default()
            };
            let _ = unsafe { SetMenuItemInfoW(menu, command as u32, false, &info) };
        }
    }

    fn show_tab_menu(&self, owner: HWND, source: HWND, index: usize, anchor: POINT) {
        self.show_hangul_tab_menu(owner, source, index, anchor);
    }
}

/// Draws Hangul's 1px #7F7F7F window border on the given sides (left, top, right, bottom).
fn draw_window_edges(canvas: &crate::hangul_chrome::Canvas<'_>, edges: [bool; 4]) {
    let colour = crate::hangul_chrome::rgb(127, 127, 127);
    let (width, height) = (canvas.width, canvas.height);
    // One device pixel in DIPs: the canvas is laid out in DIPs on a pixel-sized target.
    let pixel = 1.0;
    if edges[0] { canvas.fill(ChromeRect::new(0.0, 0.0, pixel, height), colour); }
    if edges[1] { canvas.fill(ChromeRect::new(0.0, 0.0, width, pixel), colour); }
    if edges[2] { canvas.fill(ChromeRect::new(width - pixel, 0.0, width, height), colour); }
    if edges[3] { canvas.fill(ChromeRect::new(0.0, height - pixel, width, height), colour); }
}

fn append_command(menu: HMENU, command: MenuCommand, enabled: bool, checked: bool) {
    let Some(title) = crate::document_menu::command_title(command) else { return };
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let mut flags = if enabled && crate::optional_modules::allows(command) { MF_STRING } else { MF_STRING | MF_GRAYED };
    if checked {
        flags |= windows::Win32::UI::WindowsAndMessaging::MF_CHECKED;
    }
    let _ = unsafe { AppendMenuW(menu, flags, command as usize, PCWSTR(title.as_ptr())) };
}

/// The 캡션 넣기 commands, which need an object or table that can take a caption.
fn is_caption_command(command: MenuCommand) -> bool {
    crate::cell_menu::CAPTION_ITEMS.iter().any(|(known, _)| *known == command)
}

/// The commands of the 표 tabs that work on the table holding the caret, a cell block or a chosen table.
fn is_table_command(command: MenuCommand) -> bool {
    use MenuCommand as M;
    crate::cell_menu::items().any(|(known, _)| *known == command)
        || matches!(command, M::TableProperties | M::TableGallery | M::InsertTableStrips | M::DeleteTableStrips | M::DeleteTableCells
            | M::SplitTableCells | M::TableBlockSum | M::TableBlockAverage | M::TableBlockProduct | M::AutoFillTable | M::TallerTableRows
            | M::ShorterTableRows | M::WiderTableColumns | M::NarrowerTableColumns | M::EqualTableRows | M::EqualTableColumns)
}

fn track_fraction(hwnd: HWND, owner: HWND, y_dip: f32) -> f32 {
    let mut client = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut client) };
    let scale = 96.0 / dpi(owner).max(1) as f32;
    let height = client.bottom as f32 * scale;
    // Matches paint_vscroll: the track runs from 33 DIPs below the top to 75 above the bottom.
    let track = (height - 33.0 - 75.0).max(1.0);
    ((y_dip - 33.0) / track).clamp(0.0, 1.0)
}

/// HWPUNIT (1/7200 inch) to millimetres.
fn mm(length: jueony_editor_native::PageLength) -> f32 {
    (f64::from(length.0) * 25.4 / 7200.0) as f32
}

fn ruler_page(page: &crate::page::Page, setup: Option<&SectionPageSetup>, offset: f32) -> RulerPage {
    let per_mm = 96.0 / 25.4 * page.zoom;
    let (left_margin, right_margin) = setup.map_or((30.0, 30.0), |setup| (mm(setup.margins.left), mm(setup.margins.right)));
    RulerPage {
        left: offset + page.left,
        right: offset + page.right,
        body_left: offset + page.left + left_margin * per_mm,
        body_right: offset + page.right - right_margin * per_mm,
        per_cm: per_mm * 10.0,
    }
}

fn vruler_page(page: &crate::page::Page, setup: Option<&SectionPageSetup>) -> VRulerPage {
    let per_mm = 96.0 / 25.4 * page.zoom;
    let (top_margin, bottom_margin) = setup.map_or((35.0, 30.0), |setup| {
        (mm(setup.margins.top) + mm(setup.margins.header), mm(setup.margins.bottom) + mm(setup.margins.footer))
    });
    VRulerPage {
        top: page.top,
        bottom: page.bottom,
        body_top: page.top + top_margin * per_mm,
        body_bottom: page.bottom - bottom_margin * per_mm,
        per_cm: per_mm * 10.0,
        paragraph: None,
    }
}

pub(super) fn file_menu_icon(command: MenuCommand) -> Option<crate::hangul_chrome::icons::Icon> {
    use crate::hangul_chrome::icons::Icon;
    Some(match command {
        MenuCommand::New | MenuCommand::NewWindow => Icon::New,
        MenuCommand::Open => Icon::Open,
        MenuCommand::ImportPdfCopy | MenuCommand::ConvertPdf | MenuCommand::ExportPdf => Icon::PdfDocument,
        MenuCommand::ImportPdfOcrCopy | MenuCommand::ConvertPictures => Icon::PictureDocument,
        MenuCommand::Save => Icon::Save,
        MenuCommand::SaveAs | MenuCommand::SaveBlock | MenuCommand::SaveHangul97 | MenuCommand::SavePhoneCopy => Icon::SaveAs,
        MenuCommand::CurrentDocumentHistory | MenuCommand::DocumentInfo => Icon::Info,
        MenuCommand::PageSetup => Icon::EditPaper,
        MenuCommand::PrintPreview => Icon::Preview,
        MenuCommand::PrintWatermark => Icon::Glyph,
        MenuCommand::SavePagesAsPictures => Icon::PictureDocument,
        MenuCommand::Print => Icon::Print,
        MenuCommand::Undo => Icon::Undo,
        MenuCommand::Redo => Icon::Redo,
        MenuCommand::Cut => Icon::Cut,
        MenuCommand::Copy => Icon::Copy,
        MenuCommand::Paste => Icon::Paste,
        MenuCommand::CaptureBodyFormat => Icon::FormatPainter,
        MenuCommand::SelectAllBody => Icon::SelectObject,
        MenuCommand::SetZoomPercent => Icon::Magnifier,
        MenuCommand::EditTextBox => Icon::InputHelper,
        MenuCommand::InsertEquation => Icon::Equation,
        MenuCommand::InsertSymbol => Icon::Symbol,
        MenuCommand::AddBodyBookmark => Icon::Bookmark,
        MenuCommand::ParagraphNumbering | MenuCommand::CreateBasicNumbering | MenuCommand::NumberBulletDialog => Icon::Numbering,
        MenuCommand::ParagraphBullet => Icon::Bullets,
        MenuCommand::ParagraphOutline => Icon::Outline,
        MenuCommand::ParagraphStyle => Icon::Style,
        MenuCommand::PreviewStyleGallery => Icon::StyleAdd,
        MenuCommand::SectionSolidBackground => Icon::PageBorder,
        MenuCommand::PageBorderDialog => Icon::PageBorder,
        MenuCommand::CreateHeader | MenuCommand::HeaderFooterDialog => Icon::Header,
        MenuCommand::PageNumberPlacement => Icon::PageNumber,
        MenuCommand::InsertColumnBreak => Icon::ColumnBreak,
        MenuCommand::InsertMultiColumnBreak => Icon::ColumnSetBreak,
        MenuCommand::InsertSectionBreak => Icon::SectionBreak,
        MenuCommand::RemoveBodyPage => Icon::EraseBreak,
        MenuCommand::ProtectOriginal => Icon::Password,
        MenuCommand::SavePasswordCopy => Icon::Distribute,
        MenuCommand::EditBodyMemo => Icon::Memo,
        MenuCommand::Workspaces => Icon::Asset,
        MenuCommand::ModelPrompt => Icon::Assistant,
        MenuCommand::CustomizeToolbars => Icon::UserSettings,
        MenuCommand::AutoRecoverySettings => Icon::Preferences,
        _ => return None,
    })
}

/// Menu ids of the List rows, above every command id.
const LIST_QUICK_CORRECT: usize = 0xE101;
const LIST_ARRANGE: usize = 0xE102;
const LIST_TEXT_DIRECTION: usize = 0xE103;
const LIST_GUIDES: usize = 0xE104;
const LIST_VIEW_COLOUR: usize = 0xE105;
const LIST_GRID: usize = 0xE106;
const LIST_OUTLINE_TOGGLE: usize = 0xE107;
const LIST_OUTLINE_DEEPER: usize = 0xE108;
const LIST_OUTLINE_SHALLOWER: usize = 0xE109;
const LIST_OBJECT_PROPERTIES: usize = 0xE10A;
pub(super) const LIST_EDIT_OBJECT: usize = 0xE10B;
const LIST_WINDOWS: usize = 0xE10C;
const LIST_INSERT_DOCUMENT: usize = 0xE10D;
pub(super) const LIST_PARAGRAPH_BAND: usize = 0xE10E;
const LIST_FIND_DOCUMENT: usize = 0xE10F;
const LIST_SORT: usize = 0xE110;
const LIST_BOOKMARKS: usize = 0xE111;
const LIST_BULLETS: usize = 0xE112;
const LIST_TRACK_DISPLAY: usize = 0xE113;
pub(super) const LIST_OUTLINE_SHAPE: usize = 0xE114;
const LIST_PREFERENCES: usize = 0xE115;
const LIST_MEMO_SHAPE: usize = 0xE116;
const LIST_SKIN: usize = 0xE117;
pub(super) const LIST_RUBY: usize = 0xE118;
const LIST_CCL: usize = 0xE119;
const LIST_KOGL: usize = 0xE11B;
const LIST_DROP_CAP: usize = 0xE11C;
const LIST_OLE: usize = 0xE11F;
/// 서식 › 문단 번호·글머리표 적용/해제: toggled straight away, as Hangul's Ctrl+Shift+Insert and Ctrl+Shift+Delete.
const LIST_NUMBER_TOGGLE: usize = 0xE1F0;
const LIST_BULLET_TOGGLE: usize = 0xE1F1;
/// Menu ids of the view flags: `FLAG_BASE` + the flag's place in `VIEW_FLAGS`.
const FLAG_BASE: usize = 0xE200;

/// A menu row that shows a view flag's state and flips it when chosen.
fn append_flag(menu: windows::Win32::UI::WindowsAndMessaging::HMENU, label: &str, flag: &str) {
    let Some(place) = hangul_chrome::VIEW_FLAGS.iter().position(|(name, _)| *name == flag) else { return };
    let text: Vec<u16> = label.encode_utf16().chain([0]).collect();
    let checked = if hangul_chrome::view_flag(flag) { windows::Win32::UI::WindowsAndMessaging::MF_CHECKED } else { Default::default() };
    let _ = unsafe { AppendMenuW(menu, MF_STRING | checked, FLAG_BASE + place, PCWSTR(text.as_ptr())) };
}

enum FileEntry {
    Item(&'static str, MenuCommand),
    /// A row that opens one of the ribbon's own lists (or flips a view flag) once the menu closes.
    List(&'static str, usize),
    GreySub(&'static str),
    Sub(&'static str, &'static [MenuCommand]),
    Separator,
    Recent,
    Classic,
    /// One classic top-level popup attached as a submenu (not copied).
    Attach(&'static str, usize),
    /// A view flag: checked while it is on, flipped when chosen.
    Flag(&'static str, &'static str),
    /// A submenu of view flags (label, flag).
    FlagSub(&'static str, &'static [(&'static str, &'static str)]),
    /// The open document tabs, numbered as Hangul's window list.
    Tabs,
}


unsafe extern "system" fn chrome_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let owner = unsafe { GetParent(hwnd) }.unwrap_or_default();
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
    let part = Part::from_id(unsafe { GetDlgCtrlID(hwnd) });
    let (Some(state), Some(part)) = (state, part) else {
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };
    match message {
        // 글꼴 미리 보기: the owner-drawn font list's items.
        0x002C if measure_font_item(hwnd, lparam) => return LRESULT(1),
        0x002B if draw_font_item(lparam) => return LRESULT(1),
        WM_NCHITTEST if state.chrome_passes_to_frame(owner, hwnd, part, lparam) => {
            return LRESULT(HTTRANSPARENT as isize);
        }
        WM_PAINT => state.paint_chrome(owner, hwnd, part),
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => {
            show_chrome_tip(owner, hwnd, None);
            state.chrome_mouse_down(owner, hwnd, part, lparam)
        }
        WM_MOUSEMOVE => state.chrome_mouse_move(owner, hwnd, part, lparam),
        WM_SETCURSOR if matches!(part, Part::HRuler | Part::VRuler) && state.ruler_cursor(owner, hwnd, part == Part::VRuler) => {
            return LRESULT(1);
        }
        WM_LBUTTONUP => {
            if state.ruler_release(owner) || state.end_horizontal_scroll() {
                return LRESULT(0);
            }
            if state.chrome.thumb_drag.take().is_some() {
                let _ = unsafe { ReleaseCapture() };
            }
        }
        WM_CAPTURECHANGED => {
            state.cancel_ruler_drag();
            state.chrome.thumb_drag.set(None);
        }
        WM_MOUSELEAVE => {
            show_chrome_tip(owner, hwnd, None);
            if state.chrome.hot.take().is_some() {
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
        }
        WM_MOUSEWHEEL => {
            // Wheel over the chrome scrolls the document like Hangul's rulers and scroll bar.
            if matches!(part, Part::HRuler | Part::VRuler | Part::VScroll) {
                return unsafe { SendMessageW(owner, message, Some(wparam), Some(lparam)) };
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}

thread_local! {
    /// The chrome's 풍선 도움말 window, made on first use.
    static CHROME_TIP: std::cell::Cell<Option<HWND>> = const { std::cell::Cell::new(None) };
}

/// What a ribbon or toolbar button's 풍선 도움말 says: its command's name and shortcut.
fn chrome_tip_text(action: Action) -> Option<String> {
    let command = match action {
        Action::Command(command) => command,
        Action::Dropdown(commands) => *commands.first()?,
        Action::Tile(gallery, _) | Action::GalleryList(gallery) => return Some(gallery.name().to_owned()),
        Action::Missing(name) => return Some(name.replace('\n', " ")),
        _ => return None,
    };
    let title = crate::document_menu::command_title(command)?.replace('&', "").replace("...", "").replace('…', "");
    let title = title.split('(').next().unwrap_or_default().trim().to_owned();
    let help = if crate::phrases::preference(crate::phrases::EASY_HELP) { easy_help(&title, command) } else { None };
    let shown = match crate::document_menu::command_shortcut(command) {
        Some(keys) => format!("{title} ({keys})"),
        None => title,
    };
    Some(match help {
        Some(help) => format!("{shown}\r\n{help}"),
        None => shown,
    })
}

/// 간편 도움말: the line of Jueony's own help that tells of the command, else its note in the list
/// of shortcut keys.
fn easy_help(title: &str, command: MenuCommand) -> Option<String> {
    let line = crate::help_pages::HELP_PAGES.iter().flat_map(|page| page.text.lines())
        .map(|line| line.trim().trim_start_matches('○').trim())
        .filter(|line| line.split([':', '.', ',', '(']).next().is_some_and(|head| head.trim() == title) || line.contains(&format!(" > {title}")))
        .min_by_key(|line| line.chars().count()).map(str::to_owned);
    line.or_else(|| {
        crate::shortcut_matrix::SHORTCUT_MATRIX.iter().find(|row| row.command == Some(command) && !row.note.is_empty())
            .map(|row| row.note.to_owned())
    })
}

/// Shows 도구 상자 풍선 도움말 under the button `hit` of `source`, or hides it.
pub(super) fn show_chrome_tip(owner: HWND, source: HWND, hit: Option<Hit>) {
    // The tool record without `lpReserved`, which every common controls version accepts.
    const TIP_INFO_SIZE: u32 = (size_of::<windows::Win32::UI::Controls::TTTOOLINFOW>() - size_of::<*mut core::ffi::c_void>()) as u32;
    use windows::Win32::UI::Controls::{
        TOOLTIPS_CLASS, TTF_ABSOLUTE, TTF_TRACK, TTM_ADDTOOLW, TTM_TRACKACTIVATE, TTM_TRACKPOSITION, TTM_UPDATETIPTEXTW,
        TTTOOLINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WINDOW_STYLE, WS_EX_TOPMOST, WS_POPUP};
    let tips = crate::phrases::preference(crate::phrases::TOOLTIPS) || crate::phrases::preference(crate::phrases::EASY_HELP);
    let text = hit.filter(|_| tips).and_then(|hit| chrome_tip_text(hit.action).map(|text| (hit, text)));
    let tip = CHROME_TIP.get().or_else(|| {
        // TTS_ALWAYSTIP | TTS_NOPREFIX
        let tip = unsafe {
            CreateWindowExW(WS_EX_TOPMOST, TOOLTIPS_CLASS, None, WS_POPUP | WINDOW_STYLE(0x01 | 0x02), 0, 0, 0, 0, Some(owner), None, None, None)
        }.ok()?;
        let mut tool = TTTOOLINFOW {
            cbSize: TIP_INFO_SIZE, uFlags: TTF_TRACK | TTF_ABSOLUTE, hwnd: owner, uId: 1,
            ..Default::default()
        };
        unsafe { SendMessageW(tip, TTM_ADDTOOLW, None, Some(LPARAM(&mut tool as *mut _ as isize))) };
        // A width lets 간편 도움말 take a second line.
        unsafe { SendMessageW(tip, windows::Win32::UI::Controls::TTM_SETMAXTIPWIDTH, None, Some(LPARAM((dpi(owner).max(96) * 4) as isize))) };
        CHROME_TIP.set(Some(tip));
        Some(tip)
    });
    let Some(tip) = tip else { return };
    let mut tool = TTTOOLINFOW { cbSize: TIP_INFO_SIZE, hwnd: owner, uId: 1, ..Default::default() };
    let Some((hit, text)) = text else {
        unsafe { SendMessageW(tip, TTM_TRACKACTIVATE, Some(WPARAM(0)), Some(LPARAM(&mut tool as *mut _ as isize))) };
        return;
    };
    let mut wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    tool.lpszText = windows::core::PWSTR(wide.as_mut_ptr());
    let scale = dpi(owner).max(96) as f32 / 96.0;
    let mut point = POINT { x: (hit.rect.left * scale) as i32, y: (hit.rect.bottom * scale) as i32 + 2 };
    let _ = unsafe { ClientToScreen(source, &mut point) };
    unsafe {
        SendMessageW(tip, TTM_UPDATETIPTEXTW, None, Some(LPARAM(&mut tool as *mut _ as isize)));
        SendMessageW(tip, TTM_TRACKPOSITION, None, Some(LPARAM(((point.y as isize & 0xFFFF) << 16) | (point.x as isize & 0xFFFF))));
        SendMessageW(tip, TTM_TRACKACTIVATE, Some(WPARAM(1)), Some(LPARAM(&mut tool as *mut _ as isize)));
    }
}

thread_local! {
    /// The font names of the open 글꼴 미리 보기 list, by item data.
    static FONT_PREVIEW: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A font list entry's font: `name` at `height` pixels.
fn preview_font(name: &str, height: i32) -> windows::Win32::Graphics::Gdi::HFONT {
    use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DEFAULT_CHARSET, LOGFONTW};
    let mut face = [0u16; 32];
    for (slot, unit) in face.iter_mut().zip(name.encode_utf16().take(31)) {
        *slot = unit;
    }
    let font = LOGFONTW { lfHeight: -height, lfCharSet: DEFAULT_CHARSET, lfFaceName: face, ..Default::default() };
    unsafe { CreateFontIndirectW(&font) }
}

pub(super) fn measure_font_item(source: HWND, lparam: LPARAM) -> bool {
    use windows::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetTextExtentPoint32W, HGDIOBJ, ReleaseDC, SelectObject};
    use windows::Win32::UI::Controls::{MEASUREITEMSTRUCT, ODT_MENU};
    let item = unsafe { &mut *(lparam.0 as *mut MEASUREITEMSTRUCT) };
    if item.CtlType != ODT_MENU {
        return false;
    }
    let Some(name) = FONT_PREVIEW.with_borrow(|names| names.get(item.itemData).cloned()) else { return false };
    let scale = dpi(source).max(96) as f32 / 96.0;
    let height = (16.0 * scale) as i32;
    let wide: Vec<u16> = name.encode_utf16().collect();
    let mut size = windows::Win32::Foundation::SIZE::default();
    unsafe {
        let dc = GetDC(Some(source));
        let font = preview_font(&name, height);
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
        ReleaseDC(Some(source), dc);
    }
    item.itemWidth = (size.cx + (40.0 * scale) as i32).max((120.0 * scale) as i32) as u32;
    // One height for every entry: a face with tall line spacing (Cambria Math) stays one line.
    item.itemHeight = (height * 3 / 2) as u32;
    true
}

pub(super) fn draw_font_item(lparam: LPARAM) -> bool {
    use windows::Win32::Graphics::Gdi::{
        CreateSolidBrush, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect, HGDIOBJ, SelectObject,
        SetBkMode, SetTextColor, TRANSPARENT,
    };
    use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_CHECKED, ODS_SELECTED, ODT_MENU};
    let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
    if item.CtlType != ODT_MENU {
        return false;
    }
    let Some(name) = FONT_PREVIEW.with_borrow(|names| names.get(item.itemData).cloned()) else { return false };
    let selected = item.itemState.0 & ODS_SELECTED.0 != 0;
    let height = item.rcItem.bottom - item.rcItem.top;
    unsafe {
        let background = CreateSolidBrush(windows::Win32::Foundation::COLORREF(if selected { 0x00F8_DEC9 } else { 0x00FF_FFFF }));
        FillRect(item.hDC, &item.rcItem, background);
        let _ = DeleteObject(HGDIOBJ(background.0));
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, windows::Win32::Foundation::COLORREF(0x0022_2222));
        if item.itemState.0 & ODS_CHECKED.0 != 0 {
            let mut mark: Vec<u16> = "✓".encode_utf16().collect();
            let mut area = RECT { left: item.rcItem.left + 6, right: item.rcItem.left + 28, ..item.rcItem };
            DrawTextW(item.hDC, &mut mark, &mut area, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        }
        let font = preview_font(&name, (height * 2 / 3).max(8));
        let old = SelectObject(item.hDC, HGDIOBJ(font.0));
        let mut wide: Vec<u16> = name.encode_utf16().collect();
        let mut area = RECT { left: item.rcItem.left + 30, ..item.rcItem };
        DrawTextW(item.hDC, &mut wide, &mut area, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(item.hDC, old);
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
    true
}
