//! 작업 창 (보기 > 작업 창): a pane docked at the right or the left of the document with a tab per open
//! list — 개요 보기, 쪽 모양 보기, 클립보드, 스타일, 책갈피, 개체 목록, 빠른 실행 and 한자 사전. Which are open, the
//! one shown, the side and the width are kept for the next run. Every list is drawn here; only the
//! search box of 빠른 실행 and 한자 사전 is a control.

use super::*;
use crate::hangul_chrome::icons::{self, Icon};
use crate::hangul_chrome::{Align, Canvas, ChromePainter, Font, Rect as PaneRect, rgb};
use crate::preview::{Heading, ListedObject};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DEFAULT_CHARSET, DeleteObject, HFONT, HGDIOBJ, LOGFONTW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetParent, GetWindowTextLengthW, GetWindowTextW, IDC_SIZEWE, MF_CHECKED,
    MF_GRAYED, MF_SEPARATOR, MF_STRING, MoveWindow, SW_HIDE, SW_SHOWNOACTIVATE, SendMessageW, SetCursor, TPM_NONOTIFY,
    TPM_RETURNCMD, TrackPopupMenu, WINDOW_STYLE, WM_SETFONT, WS_CHILD, WS_CLIPCHILDREN, WS_TABSTOP, WS_VISIBLE,
};

const PANE_CLASS: PCWSTR = w!("JueonyTaskPane");
const QUERY_ID: usize = 1;
const THUMB_TIMER: usize = 1;
const LIST_TIMER: usize = 2;
/// While typing goes on, a list made from the whole document waits this long.
const LIST_WAIT_MS: u32 = 700;
/// Widths and heights in DIPs: the strip of tabs, the title, the line of tools under it.
const STRIP: f32 = 34.0;
const TITLE: f32 = 30.0;
const TOOLS: f32 = 30.0;
const EDGE: f32 = 5.0;
const LEAST: f32 = 180.0;
const MOST: f32 = 560.0;
const START: f32 = 260.0;
/// The most pages whose pictures are kept, and how fine they are drawn.
const THUMBS: usize = 60;
const THUMB_DPI: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaneKind {
    Outline,
    Pages,
    Clipboard,
    Styles,
    Bookmarks,
    Objects,
    QuickRun,
    Dictionary,
    /// 메모 내용 보기.
    Memos,
}

pub(super) const PANES: [PaneKind; 9] = [
    PaneKind::Outline, PaneKind::Pages, PaneKind::Clipboard, PaneKind::Styles, PaneKind::Bookmarks, PaneKind::Objects,
    PaneKind::QuickRun, PaneKind::Dictionary, PaneKind::Memos,
];

thread_local! {
    /// The memo pressed last in 메모 내용 보기 and when: a second press soon after types it.
    static PRESSED_MEMO: Cell<Option<(u32, Instant)>> = const { Cell::new(None) };
}

impl PaneKind {
    const fn key(self) -> &'static str {
        match self {
            Self::Outline => "outline",
            Self::Pages => "pages",
            Self::Clipboard => "clipboard",
            Self::Styles => "styles",
            Self::Bookmarks => "bookmarks",
            Self::Objects => "objects",
            Self::QuickRun => "quick-run",
            Self::Dictionary => "dictionary",
            Self::Memos => "memos",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Outline => "개요 보기",
            Self::Pages => "쪽 모양 보기",
            Self::Clipboard => "클립보드",
            Self::Styles => "스타일",
            Self::Bookmarks => "책갈피",
            Self::Objects => "개체 목록",
            Self::QuickRun => "빠른 실행",
            Self::Dictionary => "한자 사전",
            Self::Memos => "메모 내용 보기",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Outline => Icon::Outline,
            Self::Pages => Icon::PageOutline,
            Self::Clipboard => Icon::Paste,
            Self::Styles => Icon::Style,
            Self::Bookmarks => Icon::Bookmark,
            Self::Objects => Icon::SelectObject,
            Self::QuickRun => Icon::Expand,
            Self::Dictionary => Icon::Dictionary,
            Self::Memos => Icon::Memo,
        }
    }

    const fn has_query(self) -> bool {
        matches!(self, Self::QuickRun | Self::Dictionary)
    }

    /// What the line above the list offers, if anything.
    const fn tool(self) -> &'static str {
        match self {
            Self::Clipboard => "모두 지우기",
            Self::Styles => "스타일 창...",
            Self::Bookmarks => "책갈피 넣기...",
            Self::Memos => "새 메모",
            _ => "",
        }
    }
}

#[derive(Clone)]
enum Target {
    Nothing,
    Place(TextPosition),
    Page(u32),
    Clip(usize),
    Style(String),
    Bookmark(String),
    Object(ListedObject),
    Command(MenuCommand),
    Word(String),
    /// A memo by its field number.
    Memo(u32),
}

struct Row {
    text: String,
    detail: String,
    indent: f32,
    height: f32,
    target: Target,
}

/// What the rows were made from; they are made again when it changes.
#[derive(Clone, PartialEq)]
struct Made {
    kind: PaneKind,
    version: DocumentVersion,
    extra: String,
}

struct Thumb {
    version: DocumentVersion,
    page: u32,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

struct Dock {
    hwnd: HWND,
    query: HWND,
    font: HFONT,
    painter: RefCell<Option<ChromePainter>>,
}

impl Drop for Dock {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
        let _ = unsafe { DeleteObject(HGDIOBJ(self.font.0)) };
    }
}

pub(super) struct TaskPanes {
    dock: RefCell<Option<Dock>>,
    open: RefCell<Vec<PaneKind>>,
    shown: Cell<PaneKind>,
    left: Cell<bool>,
    width: Cell<f32>,
    rows: RefCell<Vec<Row>>,
    made: RefCell<Option<Made>>,
    made_at: Cell<Option<Instant>>,
    scroll: Cell<f32>,
    hot: Cell<Option<usize>>,
    /// 개요 보기's lowest level shown, 1 to 10.
    level: Cell<u8>,
    sizing: Cell<bool>,
    /// The scroll thumb being dragged: how far into it the pointer is, in DIPs.
    thumb_drag: Cell<Option<f32>>,
    thumbs: RefCell<Vec<Thumb>>,
    /// Commands run lately, newest first, for 빠른 실행.
    recent: RefCell<Vec<u16>>,
}

impl Default for TaskPanes {
    fn default() -> Self {
        Self {
            dock: RefCell::new(None), open: RefCell::new(Vec::new()), shown: Cell::new(PaneKind::Outline), left: Cell::new(false),
            width: Cell::new(START), rows: RefCell::new(Vec::new()), made: RefCell::new(None), made_at: Cell::new(None), scroll: Cell::new(0.0),
            hot: Cell::new(None), level: Cell::new(10), sizing: Cell::new(false), thumb_drag: Cell::new(None),
            thumbs: RefCell::new(Vec::new()), recent: RefCell::new(Vec::new()),
        }
    }
}

fn register_class() -> bool {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REGISTERED.get_or_init(|| unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW {
            lpfnWndProc: Some(pane_proc),
            hInstance: HINSTANCE(module.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PANE_CLASS,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    })
}

fn scaled(dip: f32, dpi: u32) -> i32 {
    (dip * dpi.max(96) as f32 / 96.0).round() as i32
}

fn scale_of(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0
}

/// Letters and digits only, in lower case: how 빠른 실행 compares names.
fn plain(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// A command's name without its mnemonic and dots.
pub(super) fn command_name(command: MenuCommand) -> Option<String> {
    let title = crate::document_menu::command_title(command)?;
    let name = title.split("(&").next().unwrap_or_default().replace(['&', '…'], "").replace("...", "");
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// Every command of the menus, once each, in menu order.
pub(super) fn all_commands() -> Vec<MenuCommand> {
    let mut commands: Vec<MenuCommand> = Vec::new();
    for menu in 0..crate::document_menu::MENU_COUNT {
        for (command, _) in crate::document_menu::menu_items(menu) {
            if !commands.contains(command) {
                commands.push(*command);
            }
        }
    }
    for (command, _) in crate::cell_menu::items().chain(crate::object_commands::ITEMS) {
        if !commands.contains(command) {
            commands.push(*command);
        }
    }
    commands
}

impl WindowState {
    /// Opens the panes that were open when Jueony was last closed.
    pub(super) fn restore_task_panes(&self, owner: HWND) {
        let panes = &self.task_panes;
        panes.left.set(crate::view_layout::flag("task-pane-left", false));
        if let Some(width) = crate::view_layout::value("task-pane-width").and_then(|text| text.parse::<f32>().ok()).filter(|width| width.is_finite()) {
            panes.width.set(width.clamp(LEAST, MOST));
        }
        let named = |text: &str| PANES.into_iter().find(|pane| pane.key() == text.trim());
        let open: Vec<PaneKind> = crate::view_layout::value("task-panes").unwrap_or_default().split(',').filter_map(named).collect();
        if open.is_empty() || !self.chrome_attached() {
            return;
        }
        let shown = crate::view_layout::value("task-pane-shown").as_deref().and_then(named).filter(|pane| open.contains(pane)).unwrap_or(open[0]);
        panes.open.replace(open);
        panes.shown.set(shown);
        self.show_dock(owner);
        self.note_open_panes();
        self.mark_memo_pane();
    }

    /// 보기 > 메모 > 메모 내용 보기 is checked while its pane is open.
    fn mark_memo_pane(&self) {
        if crate::hangul_chrome::view_flag("메모 내용") != self.task_pane_open(PaneKind::Memos) {
            crate::hangul_chrome::toggle_view_flag("메모 내용");
        }
    }

    fn keep_task_panes(&self) {
        self.note_open_panes();
        self.mark_memo_pane();
        let panes = &self.task_panes;
        let open: Vec<&str> = panes.open.borrow().iter().map(|pane| pane.key()).collect();
        crate::view_layout::set_value("task-panes", &open.join(","));
        crate::view_layout::set_value("task-pane-shown", panes.shown.get().key());
        crate::view_layout::set_value("task-pane-width", &format!("{:.0}", panes.width.get()));
        crate::view_layout::set_flag("task-pane-left", panes.left.get());
    }

    pub(super) fn task_pane_open(&self, kind: PaneKind) -> bool {
        self.task_panes.open.borrow().contains(&kind)
    }

    /// The 작업 창 menu: opens `kind`, brings it to the front, or closes it when it is in front.
    pub(super) fn toggle_task_pane(&self, owner: HWND, kind: PaneKind) {
        let panes = &self.task_panes;
        if self.task_pane_open(kind) && panes.shown.get() == kind {
            return self.close_task_pane(owner, kind);
        }
        if !self.task_pane_open(kind) {
            panes.open.borrow_mut().push(kind);
        }
        panes.shown.set(kind);
        panes.scroll.set(0.0);
        self.show_dock(owner);
        self.keep_task_panes();
        if kind.has_query() {
            if let Some(query) = panes.dock.borrow().as_ref().map(|dock| dock.query) {
                let _ = unsafe { SetFocus(Some(query)) };
            }
        }
    }

    pub(super) fn close_task_pane(&self, owner: HWND, kind: PaneKind) {
        let panes = &self.task_panes;
        let next = {
            let mut open = panes.open.borrow_mut();
            let place = open.iter().position(|pane| *pane == kind).unwrap_or(0);
            open.retain(|pane| *pane != kind);
            open.get(place.min(open.len().saturating_sub(1))).copied()
        };
        match next {
            Some(next) => {
                if panes.shown.get() == kind {
                    panes.shown.set(next);
                    panes.scroll.set(0.0);
                }
                self.show_dock(owner);
            }
            None => {
                self.chat_pane.task_dock.set((0, 0));
                let dock = panes.dock.borrow_mut().take();
                drop(dock);
                panes.made.replace(None);
                panes.rows.borrow_mut().clear();
                panes.thumbs.borrow_mut().clear();
                let _ = unsafe { SetFocus(Some(owner)) };
                self.layout_chat_pane(owner);
            }
        }
        self.keep_task_panes();
    }

    /// Moves the panes to the other side of the document.
    pub(super) fn switch_task_pane_side(&self, owner: HWND) {
        self.task_panes.left.set(!self.task_panes.left.get());
        self.keep_task_panes();
        if self.task_panes.dock.borrow().is_some() {
            self.show_dock(owner);
        }
    }

    pub(super) fn task_panes_left(&self) -> bool {
        self.task_panes.left.get()
    }

    /// Makes the dock window when there is none, and lays the window out around it.
    fn show_dock(&self, owner: HWND) {
        let panes = &self.task_panes;
        if panes.dock.borrow().is_none() {
            if !register_class() {
                return self.set_notice(owner, "작업 창을 열 수 없습니다.");
            }
            let instance = unsafe { GetModuleHandleW(None) }.ok().map(|module| HINSTANCE(module.0));
            let Ok(hwnd) = (unsafe {
                CreateWindowExW(WINDOW_EX_STYLE::default(), PANE_CLASS, None, WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                    0, 0, 0, 0, Some(owner), None, instance, None)
            }) else {
                return self.set_notice(owner, "작업 창을 열 수 없습니다.");
            };
            // ES_AUTOHSCROLL
            let query = unsafe {
                CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), None, WS_CHILD | WS_TABSTOP | WINDOW_STYLE(0x0080),
                    0, 0, 0, 0, Some(hwnd), Some(HMENU(std::ptr::without_provenance_mut(QUERY_ID))), instance, None)
            };
            let Ok(query) = query else {
                let _ = unsafe { DestroyWindow(hwnd) };
                return self.set_notice(owner, "작업 창을 열 수 없습니다.");
            };
            let mut face = LOGFONTW { lfHeight: -scaled(12.0, dpi(owner)), lfCharSet: DEFAULT_CHARSET, ..Default::default() };
            for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
                *out = unit;
            }
            let font = unsafe { CreateFontIndirectW(&face) };
            unsafe { SendMessageW(query, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0))) };
            panes.dock.replace(Some(Dock { hwnd, query, font, painter: RefCell::new(ChromePainter::new().ok()) }));
        }
        let width = panes.width.get().round() as i32;
        self.chat_pane.task_dock.set(if panes.left.get() { (width, 0) } else { (0, width) });
        panes.made.replace(None);
        self.layout_chat_pane(owner);
        self.refresh_task_panes(owner);
    }

    /// Places the dock beside the document: outside the scroll bar and the 찾기 pane at the right,
    /// or outside the ruler at the left.
    pub(super) fn layout_task_panes(&self, owner: HWND) {
        let panes = &self.task_panes;
        let Some((hwnd, query)) = panes.dock.borrow().as_ref().map(|dock| (dock.hwnd, dock.query)) else { return };
        let Some(size) = client_size(owner) else { return };
        let dpi = dpi(owner);
        let width = scaled(panes.width.get().round(), dpi);
        let top = self.chrome_band_px(owner);
        let left = if panes.left.get() {
            self.whole_document_left(owner) - scaled(crate::hangul_chrome::ruler_width(), dpi) - width
        } else {
            let find = if self.chat_pane.find_pane.borrow().is_some() { scaled(super::window_find_pane::PANE_DIP as f32, dpi) } else { 0 };
            self.whole_document_left(owner) + self.whole_document_size(owner).map_or(0, |size| size.width as i32)
                + scaled(crate::hangul_chrome::scroll_width(), dpi) + find
        };
        let kind = panes.shown.get();
        let box_left = if panes.left.get() { STRIP + 14.0 } else { EDGE + 14.0 };
        unsafe {
            let _ = SetWindowPos(hwnd, None, left, top, width, (size.height as i32 - top).max(0), SWP_NOACTIVATE | SWP_NOZORDER);
            let _ = MoveWindow(query, scaled(box_left, dpi), scaled(TITLE + 8.0, dpi),
                (width - scaled(STRIP + EDGE + 32.0, dpi)).max(0), scaled(16.0, dpi), true);
            let _ = ShowWindow(query, if kind.has_query() { SW_SHOWNOACTIVATE } else { SW_HIDE });
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    /// Keeps a command for 빠른 실행's list of recent ones.
    pub(super) fn note_recent_command(&self, command: MenuCommand) {
        if command_name(command).is_none() {
            return;
        }
        let mut recent = self.task_panes.recent.borrow_mut();
        recent.retain(|id| *id != command as u16);
        recent.insert(0, command as u16);
        recent.truncate(12);
    }

    fn pane_query(&self) -> String {
        let Some(query) = self.task_panes.dock.borrow().as_ref().map(|dock| dock.query) else { return String::new() };
        let length = unsafe { GetWindowTextLengthW(query) }.max(0) as usize;
        let mut buffer = vec![0_u16; length + 1];
        let read = unsafe { GetWindowTextW(query, &mut buffer) }.max(0) as usize;
        String::from_utf16_lossy(&buffer[..read]).trim().to_owned()
    }

    /// Makes the shown list again when the document, or what it was made from, changed.
    pub(super) fn refresh_task_panes(&self, _owner: HWND) {
        let panes = &self.task_panes;
        let Some(hwnd) = panes.dock.borrow().as_ref().map(|dock| dock.hwnd) else { return };
        let Ok(preview) = self.preview.try_borrow() else { return };
        let kind = panes.shown.get();
        let extra = match kind {
            PaneKind::Outline => panes.level.get().to_string(),
            PaneKind::Clipboard => crate::clipboard_history::sequence().to_string(),
            PaneKind::QuickRun => format!("{}|{:?}", self.pane_query(), panes.recent.borrow()),
            PaneKind::Dictionary => self.pane_query(),
            _ => String::new(),
        };
        let made = Made { kind, version: preview.document_version(), extra };
        let edited = panes.made.borrow().as_ref()
            .is_some_and(|old| old.kind == made.kind && old.extra == made.extra && old.version != made.version);
        if edited && matches!(kind, PaneKind::Outline | PaneKind::Objects | PaneKind::Memos)
            && panes.made_at.get().is_some_and(|at| at.elapsed().as_millis() < u128::from(LIST_WAIT_MS))
        {
            unsafe { SetTimer(Some(hwnd), LIST_TIMER, LIST_WAIT_MS, None) };
        } else if panes.made.borrow().as_ref() != Some(&made) {
            let rows = self.pane_rows(&preview, kind);
            panes.rows.replace(rows);
            panes.made.replace(Some(made));
            panes.made_at.set(Some(Instant::now()));
            panes.hot.set(None);
            panes.scroll.set(panes.scroll.get().min(self.pane_scroll_limit(hwnd)));
        }
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }

    fn pane_rows(&self, preview: &Preview, kind: PaneKind) -> Vec<Row> {
        let row = |text: String, target: Target| Row { text, detail: String::new(), indent: 0.0, height: 24.0, target };
        let empty = |text: &str| vec![Row { text: text.to_owned(), detail: String::new(), indent: 0.0, height: 24.0, target: Target::Nothing }];
        let rows: Vec<Row> = match kind {
            PaneKind::Outline => {
                let level = self.task_panes.level.get();
                let rows: Vec<Row> = preview.outline_headings().into_iter().filter(|heading| heading.level < level)
                    .map(|Heading { at, level, text }| Row {
                        text: if text.trim().is_empty() { "(빈 문단)".to_owned() } else { text.trim().to_owned() },
                        detail: String::new(), indent: f32::from(level) * 12.0, height: 24.0, target: Target::Place(at),
                    }).collect();
                if rows.is_empty() { return empty("개요 수준이 있는 문단이 없습니다.") }
                rows
            }
            PaneKind::Pages => {
                let width = self.task_panes.width.get() - STRIP - EDGE - 60.0;
                let sheet = preview.sheet();
                let height = (width * sheet.height / sheet.width.max(1.0)).clamp(40.0, 420.0);
                (0..preview.page_count().unwrap_or(0)).map(|page| Row {
                    text: format!("{}", page + 1), detail: String::new(), indent: 0.0, height: height + 30.0, target: Target::Page(page),
                }).collect()
            }
            PaneKind::Clipboard => {
                let items = crate::clipboard_history::items();
                if items.is_empty() { return empty("복사하거나 오려 둔 내용이 없습니다.") }
                items.iter().enumerate().map(|(index, item)| Row { height: 34.0, ..row(item.label.clone(), Target::Clip(index)) }).collect()
            }
            PaneKind::Styles => preview.stored_body_styles().map(|(_, styles)| styles).unwrap_or_default().into_iter()
                .map(|(_, name)| row(name.clone(), Target::Style(name))).collect(),
            PaneKind::Bookmarks => {
                let places = preview.body_bookmark_places();
                if places.is_empty() { return empty("본문에 책갈피가 없습니다.") }
                places.into_iter().map(|(name, place)| Row { detail: place, ..row(name.clone(), Target::Bookmark(name)) }).collect()
            }
            PaneKind::Objects => {
                let objects = preview.document_objects();
                if objects.is_empty() { return empty("본문에 개체가 없습니다.") }
                let mut counts: std::collections::HashMap<&'static str, usize> = std::collections::HashMap::new();
                objects.into_iter().map(|object| {
                    let count = counts.entry(object.kind).or_default();
                    *count += 1;
                    Row { detail: format!("{}쪽", object.page + 1), ..row(format!("{} {count}", object.kind), Target::Object(object)) }
                }).collect()
            }
            PaneKind::Memos => {
                let all = preview.annotations();
                if all.memos.is_empty() { return empty("문서에 메모가 없습니다.") }
                all.memos.iter().enumerate().map(|(index, memo)| {
                    let text = memo.text.replace('\n', " ");
                    let shown = if text.trim().is_empty() { "(빈 메모)" } else { text.trim() };
                    Row { detail: memo.author.clone(), height: 30.0, ..row(format!("{}. {shown}", index + 1), Target::Memo(memo.field_id)) }
                }).collect()
            }
            PaneKind::QuickRun => {
                let query = plain(&self.pane_query());
                let commands = all_commands();
                let listed: Vec<MenuCommand> = if query.is_empty() {
                    let recent = self.task_panes.recent.borrow();
                    recent.iter().filter_map(|id| commands.iter().copied().find(|command| *command as u16 == *id))
                        .chain(START_COMMANDS.into_iter().filter(|command| !recent.contains(&(*command as u16)))).collect()
                } else {
                    let mut found: Vec<(usize, MenuCommand)> = commands.into_iter().filter_map(|command| {
                        Some((plain(&command_name(command)?).find(&query)?, command))
                    }).collect();
                    found.sort_by_key(|(place, _)| *place);
                    found.into_iter().map(|(_, command)| command).take(200).collect()
                };
                if listed.is_empty() { return empty("그 이름의 기능이 없습니다.") }
                listed.into_iter().filter(|command| crate::optional_modules::allows(*command)).filter_map(|command| Some(Row {
                    detail: crate::document_menu::command_shortcut(command).unwrap_or_default(),
                    ..row(command_name(command)?, Target::Command(command))
                })).collect()
            }
            PaneKind::Dictionary => {
                let query = self.pane_query();
                if query.is_empty() { return empty("한자나 한글 낱말을 입력하세요.") }
                let entries = crate::hanja_lookup_dialog::lookup(&query);
                if entries.is_empty() { return empty("찾는 낱말이 없습니다.") }
                entries.into_iter().take(400).map(|entry| {
                    let mut letters = entry.written.chars();
                    let meaning = match (letters.next(), letters.next()) {
                        (Some(hanja), None) => crate::hanja_dictionary::meaning(hanja).map(|meaning| format!("{} · {meaning}", entry.reading)),
                        _ => None,
                    };
                    Row { detail: meaning.unwrap_or_else(|| entry.reading.clone()), ..row(entry.written.clone(), Target::Word(entry.written)) }
                }).collect()
            }
        };
        rows
    }

    /// The list's part of the pane, in its DIPs.
    fn pane_list_area(&self, hwnd: HWND) -> PaneRect {
        let size = client_size(hwnd).unwrap_or(D2D_SIZE_U { width: 1, height: 1 });
        let scale = scale_of(hwnd);
        let (width, height) = (size.width as f32 / scale, size.height as f32 / scale);
        let kind = self.task_panes.shown.get();
        let top = TITLE + if kind.has_query() || !kind.tool().is_empty() || kind == PaneKind::Outline { TOOLS + 4.0 } else { 0.0 };
        if self.task_panes.left.get() {
            PaneRect::new(STRIP + 8.0, top, width - EDGE - 4.0, height - 8.0)
        } else {
            PaneRect::new(EDGE + 4.0, top, width - STRIP - 8.0, height - 8.0)
        }
    }

    fn pane_rows_height(&self) -> f32 {
        self.task_panes.rows.borrow().iter().map(|row| row.height).sum()
    }

    fn pane_scroll_limit(&self, hwnd: HWND) -> f32 {
        (self.pane_rows_height() - self.pane_list_area(hwnd).height()).max(0.0)
    }

    /// The scroll thumb beside the list, when the list is longer than its place.
    fn pane_thumb(&self, hwnd: HWND) -> Option<PaneRect> {
        let area = self.pane_list_area(hwnd);
        let (total, limit) = (self.pane_rows_height(), self.pane_scroll_limit(hwnd));
        if limit <= 0.0 || area.height() <= 0.0 {
            return None;
        }
        let length = (area.height() * area.height() / total).max(24.0).min(area.height());
        let top = area.top + (area.height() - length) * (self.task_panes.scroll.get() / limit).clamp(0.0, 1.0);
        Some(PaneRect::new(area.right - 8.0, top, area.right - 2.0, top + length))
    }

    fn pane_row_at(&self, hwnd: HWND, x: f32, y: f32) -> Option<usize> {
        let area = self.pane_list_area(hwnd);
        if !area.contains(x, y) {
            return None;
        }
        let mut top = area.top - self.task_panes.scroll.get();
        self.task_panes.rows.borrow().iter().position(|row| {
            let hit = (top..top + row.height).contains(&y);
            top += row.height;
            hit
        })
    }

    /// Whether `row` is where the caret or the shown page is.
    fn row_is_current(&self, preview: &Preview, rows: &[Row], index: usize, style: Option<&str>) -> bool {
        match &rows[index].target {
            Target::Page(page) => preview.page().is_some_and(|shown| shown.index == *page),
            Target::Style(name) => style == Some(name.as_str()),
            Target::Memo(field) => preview.memo_at_caret().is_some_and(|memo| memo.field_id == *field),
            Target::Place(at) => {
                let caret = preview.caret_paragraph();
                let key = |paragraph: jueony_editor_native::Paragraph| (paragraph.section, paragraph.index);
                let after = match rows.get(index + 1).map(|row| &row.target) {
                    Some(Target::Place(next)) => key(next.paragraph) <= key(caret),
                    _ => false,
                };
                key(at.paragraph) <= key(caret) && !after
            }
            _ => false,
        }
    }

    fn paint_task_pane(&self, hwnd: HWND) {
        let mut paint = PAINTSTRUCT::default();
        let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
        let mut client = RECT::default();
        let _ = unsafe { GetClientRect(hwnd, &mut client) };
        let panes = &self.task_panes;
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let area = self.pane_list_area(hwnd);
        let thumb = self.pane_thumb(hwnd);
        if let Some(dock) = panes.dock.borrow().as_ref() {
            if let Some(painter) = dock.painter.borrow_mut().as_mut() {
                let _ = painter.paint(hdc, client.right, client.bottom, dpi, |canvas| self.draw_task_pane(canvas, area, thumb));
            }
        }
        let _ = unsafe { EndPaint(hwnd, &paint) };
    }

    fn draw_task_pane(&self, canvas: &Canvas<'_>, area: PaneRect, thumb: Option<PaneRect>) {
        let panes = &self.task_panes;
        let kind = panes.shown.get();
        let (text, muted, edge) = (rgb(34, 34, 34), rgb(110, 110, 110), rgb(218, 218, 218));
        let (width, height) = (canvas.width, canvas.height);
        canvas.clear(rgb(247, 247, 247));
        let left = panes.left.get();
        // The strip of tabs at the outer side.
        let strip = if left { PaneRect::new(0.0, 0.0, STRIP, height) } else { PaneRect::new(width - STRIP, 0.0, width, height) };
        canvas.fill(strip, rgb(240, 240, 240));
        canvas.vline(if left { strip.right - 1.0 } else { strip.left }, 0.0, height, edge);
        canvas.vline(if left { width - 1.0 } else { 0.0 }, 0.0, height, edge);
        for (index, pane) in panes.open.borrow().iter().enumerate() {
            let tab = tab_rect(strip, index);
            if *pane == kind {
                canvas.fill(tab, rgb(255, 255, 255));
                canvas.outline(tab, edge, 1.0);
            }
            icons::draw(canvas, pane.icon(), tab.left + 6.0, tab.top + 6.0, 16.0, true);
        }
        let plus = tab_rect(strip, panes.open.borrow().len());
        let (cx, cy) = ((plus.left + plus.right) / 2.0, (plus.top + plus.bottom) / 2.0);
        canvas.line(cx - 5.0, cy, cx + 5.0, cy, muted, 1.0);
        canvas.line(cx, cy - 5.0, cx, cy + 5.0, muted, 1.0);
        // The title and the close mark.
        let inside = self.pane_inside(width);
        canvas.text(kind.title(), PaneRect::new(inside.0 + 6.0, 4.0, inside.1 - 30.0, TITLE - 2.0), Font::Menu, Align::Left, text);
        let close = close_rect(inside);
        canvas.line(close.left + 5.0, close.top + 5.0, close.right - 5.0, close.bottom - 5.0, muted, 1.2);
        canvas.line(close.right - 5.0, close.top + 5.0, close.left + 5.0, close.bottom - 5.0, muted, 1.2);
        if kind.has_query() {
            let field = PaneRect::new(inside.0 + 6.0, TITLE + 3.0, inside.1 - 6.0, TITLE + 29.0);
            canvas.fill(field, rgb(255, 255, 255));
            canvas.outline(field, rgb(200, 200, 200), 1.0);
        } else if kind == PaneKind::Outline {
            let tool = tool_rect(inside);
            let level = panes.level.get();
            let label = if level >= 10 { "모든 수준".to_owned() } else { format!("{level} 수준까지") };
            canvas.fill(tool, rgb(255, 255, 255));
            canvas.outline(tool, rgb(200, 200, 200), 1.0);
            canvas.text(&label, PaneRect::new(tool.left + 8.0, tool.top, tool.right - 20.0, tool.bottom), Font::Label, Align::Left, text);
            canvas.chevron(tool.right - 11.0, (tool.top + tool.bottom) / 2.0, muted);
        } else if !kind.tool().is_empty() {
            let tool = tool_rect(inside);
            canvas.outline(tool, rgb(200, 200, 200), 1.0);
            canvas.text(kind.tool(), tool, Font::Label, Align::Center, text);
        }
        canvas.fill(area, rgb(255, 255, 255));
        canvas.outline(area, edge, 1.0);
        let rows = panes.rows.borrow();
        let preview = self.preview.try_borrow().ok();
        let style = if kind == PaneKind::Styles { preview.as_ref().and_then(|preview| preview.caret_style_name()) } else { None };
        let hot = panes.hot.get();
        canvas.clip(area.inset(1.0, 1.0), || {
            let mut top = area.top - panes.scroll.get();
            for (index, row) in rows.iter().enumerate() {
                let bottom = top + row.height;
                if bottom < area.top {
                    top = bottom;
                    continue;
                }
                if top > area.bottom {
                    break;
                }
                let line = PaneRect::new(area.left + 1.0, top, area.right - 1.0, bottom);
                let current = preview.as_ref().is_some_and(|preview| self.row_is_current(preview, &rows, index, style.as_deref()));
                if current {
                    canvas.fill(line, rgb(214, 232, 250));
                } else if hot == Some(index) && !matches!(row.target, Target::Nothing) {
                    canvas.fill(line, rgb(238, 244, 250));
                }
                if let Target::Page(page) = row.target {
                    self.draw_page_row(canvas, line, page, &row.text, current);
                } else {
                    let ink = if matches!(row.target, Target::Nothing) { muted } else { text };
                    let detail = if row.detail.is_empty() { 0.0 } else { canvas.text_width(&row.detail, Font::Label).min(line.width() * 0.6) + 14.0 };
                    let words = PaneRect::new(line.left + 8.0 + row.indent, line.top, (line.right - 10.0 - detail).max(line.left + 8.0), line.bottom);
                    canvas.text(&row.text, words, Font::Label, Align::Left, ink);
                    if detail > 0.0 {
                        canvas.text(&row.detail, PaneRect::new(line.right - detail - 6.0, line.top, line.right - 12.0, line.bottom), Font::Label, Align::Right, muted);
                    }
                    if matches!(kind, PaneKind::Clipboard | PaneKind::Memos) {
                        canvas.hline(line.left, line.right, line.bottom - 1.0, rgb(236, 236, 236));
                    }
                }
                top = bottom;
            }
        });
        if let Some(thumb) = thumb {
            canvas.round_fill(thumb, 3.0, rgb(198, 198, 198));
        }
    }

    /// One page of 쪽 모양 보기: its picture once drawn, a plain sheet until then.
    fn draw_page_row(&self, canvas: &Canvas<'_>, line: PaneRect, page: u32, number: &str, current: bool) {
        let thumbs = self.task_panes.thumbs.borrow();
        // A picture of an older version stays until the new one is drawn.
        let thumb = thumbs.iter().find(|thumb| thumb.page == page);
        let room = PaneRect::new(line.left + 24.0, line.top + 8.0, line.right - 24.0, line.bottom - 22.0);
        let ratio = thumb.map_or(210.0 / 297.0, |thumb| thumb.width as f32 / thumb.height.max(1) as f32);
        let width = room.width().min(room.height() * ratio);
        let height = width / ratio.max(0.01);
        let left = (room.left + room.right - width) / 2.0;
        let sheet = PaneRect::sized(left.round(), room.top.round(), width.round(), height.round());
        canvas.fill(sheet, rgb(255, 255, 255));
        if let Some(thumb) = thumb {
            canvas.picture(sheet, thumb.width, thumb.height, &thumb.pixels);
        }
        canvas.outline(sheet.inset(-1.0, -1.0), if current { rgb(20, 147, 234) } else { rgb(190, 190, 190) }, if current { 2.0 } else { 1.0 });
        canvas.text(number, PaneRect::new(line.left, line.bottom - 20.0, line.right, line.bottom - 2.0), Font::Label, Align::Center, rgb(34, 34, 34));
    }

    /// The part between the sizing edge and the strip, as (left, right).
    fn pane_inside(&self, width: f32) -> (f32, f32) {
        if self.task_panes.left.get() { (STRIP, width - EDGE) } else { (EDGE, width - STRIP) }
    }

    /// Draws one page of 쪽 모양 보기 that is in sight and has no fresh picture; the timer goes on until
    /// all have.
    fn draw_next_thumb(&self, hwnd: HWND) {
        let panes = &self.task_panes;
        if panes.shown.get() != PaneKind::Pages || self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let area = self.pane_list_area(hwnd);
        let Ok(preview) = self.preview.try_borrow() else { return };
        let version = preview.document_version();
        let wanted = {
            let rows = panes.rows.borrow();
            let thumbs = panes.thumbs.borrow();
            let mut top = area.top - panes.scroll.get();
            rows.iter().find_map(|row| {
                let seen = top < area.bottom && top + row.height > area.top;
                top += row.height;
                let Target::Page(page) = row.target else { return None };
                (seen && !thumbs.iter().any(|thumb| thumb.page == page && thumb.version == version)).then_some(page)
            })
        };
        let Some(page) = wanted else { return };
        let mut drawn = Thumb { version, page, width: 1, height: 1, pixels: vec![255; 4] };
        if let Ok(pdf) = preview.print_preview_pdf(&[page]) {
            // Windows' PDF drawing runs off the window's own thread.
            std::thread::scope(|scope| { let _ = scope.spawn(|| crate::print_raster::render_pages(&pdf, 0..1, THUMB_DPI, |raster| {
                let row = raster.width as usize * 4;
                let mut pixels: Vec<u8> = raster.bgrx.chunks_exact(raster.stride).flat_map(|line| line[..row].iter().copied()).collect();
                pixels.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
                (drawn.width, drawn.height, drawn.pixels) = (raster.width, raster.height, pixels);
                std::ops::ControlFlow::Break(())
            })).join(); });
        }
        let mut thumbs = panes.thumbs.borrow_mut();
        thumbs.retain(|thumb| thumb.page != page && thumb.version.document == version.document);
        thumbs.push(drawn);
        let extra = thumbs.len().saturating_sub(THUMBS);
        thumbs.drain(..extra);
        drop(thumbs);
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }

    fn press_task_pane(&self, owner: HWND, hwnd: HWND, x: f32, y: f32) {
        let panes = &self.task_panes;
        let size = client_size(hwnd).map_or(0.0, |size| size.width as f32 / scale_of(hwnd));
        let height = client_size(hwnd).map_or(0.0, |size| size.height as f32 / scale_of(hwnd));
        let left = panes.left.get();
        if if left { x >= size - EDGE } else { x < EDGE } {
            panes.sizing.set(true);
            unsafe { SetCapture(hwnd) };
            return;
        }
        let strip = if left { PaneRect::new(0.0, 0.0, STRIP, height) } else { PaneRect::new(size - STRIP, 0.0, size, height) };
        if strip.contains(x, y) {
            let count = panes.open.borrow().len();
            match (0..=count).find(|index| tab_rect(strip, *index).contains(x, y)) {
                Some(index) if index < count => {
                    let kind = panes.open.borrow()[index];
                    panes.shown.set(kind);
                    panes.scroll.set(0.0);
                    self.show_dock(owner);
                    self.keep_task_panes();
                }
                Some(_) => self.task_pane_menu(owner, hwnd, x, y),
                None => {}
            }
            return;
        }
        let inside = self.pane_inside(size);
        let kind = panes.shown.get();
        if close_rect(inside).contains(x, y) {
            return self.close_task_pane(owner, kind);
        }
        if tool_rect(inside).contains(x, y) && !kind.has_query() {
            match kind {
                PaneKind::Outline => return self.outline_level_menu(owner, hwnd, inside),
                PaneKind::Clipboard => {
                    crate::clipboard_history::clear();
                    panes.made.replace(None);
                    return self.refresh_task_panes(owner);
                }
                PaneKind::Styles => { self.menu_command(owner, WPARAM(MenuCommand::ParagraphStyle as usize), LPARAM(0)); return; }
                PaneKind::Bookmarks => { self.menu_command(owner, WPARAM(MenuCommand::BodyBookmarks as usize), LPARAM(0)); return; }
                PaneKind::Memos => { self.menu_command(owner, WPARAM(MenuCommand::InsertBodyMemo as usize), LPARAM(0)); return; }
                _ => {}
            }
        }
        if let Some(thumb) = self.pane_thumb(hwnd).filter(|_| x >= self.pane_list_area(hwnd).right - 10.0) {
            if thumb.contains(x.clamp(thumb.left, thumb.right - 0.5), y) {
                panes.thumb_drag.set(Some(y - thumb.top));
                unsafe { SetCapture(hwnd) };
            } else {
                let page = self.pane_list_area(hwnd).height() * 0.9;
                self.scroll_task_pane(hwnd, if y < thumb.top { -page } else { page });
            }
            return;
        }
        if let Some(index) = self.pane_row_at(hwnd, x, y) {
            let target = panes.rows.borrow().get(index).map(|row| row.target.clone());
            if let Some(target) = target {
                self.use_pane_row(owner, target);
            }
        }
    }

    /// What a press on a row does: go there, apply it, paste it or run it.
    fn use_pane_row(&self, owner: HWND, target: Target) {
        if matches!(target, Target::Nothing) || self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(owner, false) {
            return;
        }
        self.cancel_text_drag(owner);
        match target {
            Target::Nothing => {}
            Target::Place(at) => {
                let moved = self.preview.borrow_mut().go_to_body_position(at).map(|()| true);
                self.finish_pane_move(owner, moved);
            }
            Target::Page(page) => {
                let moved = {
                    let mut preview = self.preview.borrow_mut();
                    let moved = preview.page_start_position(page).and_then(|at| preview.go_to_body_position(at)).is_ok();
                    // A page without body text is shown with the caret left where it is.
                    preview.turn_to_page(page) || moved
                };
                self.finish_pane_move(owner, if moved { Ok(true) } else { Err(DocumentError::InvalidPageRange) });
            }
            Target::Clip(index) => {
                let Some(item) = crate::clipboard_history::items().get(index).cloned() else { return };
                let _ = unsafe { SetFocus(Some(owner)) };
                if crate::clipboard_history::restore(owner, &item) {
                    self.menu_command(owner, WPARAM(MenuCommand::Paste as usize), LPARAM(0));
                } else {
                    self.set_notice(owner, "클립보드를 사용할 수 없습니다. 잠시 뒤 다시 시도하세요.");
                }
            }
            Target::Style(name) => {
                let _ = unsafe { SetFocus(Some(owner)) };
                self.apply_named_body_style(owner, &name);
            }
            Target::Bookmark(name) => {
                let moved = {
                    let mut preview = self.preview.borrow_mut();
                    let mark = preview.bookmark_navigation_owner();
                    preview.navigate_to_named_bookmark(mark, &name)
                };
                self.finish_pane_move(owner, moved);
            }
            Target::Object(object) => {
                let chosen = self.preview.borrow_mut().choose_listed_object(&object);
                self.finish_pane_move(owner, Ok(true));
                if !chosen {
                    self.set_notice(owner, "그 개체가 있는 쪽으로 옮겼습니다. 이 개체는 목록에서 고를 수 없습니다.");
                }
            }
            Target::Command(command) => {
                let _ = unsafe { SetFocus(Some(owner)) };
                self.menu_command(owner, WPARAM(command as usize), LPARAM(0));
            }
            Target::Memo(field) => {
                let now = Instant::now();
                let again = PRESSED_MEMO.replace(Some((field, now)))
                    .is_some_and(|(last, then)| last == field && now.duration_since(then).as_millis() < 500);
                self.open_listed_memo(owner, field, again);
            }
            Target::Word(word) => {
                let _ = unsafe { SetFocus(Some(owner)) };
                for unit in word.encode_utf16() {
                    unsafe { SendMessageW(owner, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
                }
            }
        }
        self.refresh_task_panes(owner);
    }

    fn finish_pane_move(&self, owner: HWND, moved: std::result::Result<bool, DocumentError>) {
        match moved {
            Err(_) => self.set_notice(owner, "편집을 마치고 본문에 커서를 둔 뒤 그 위치로 옮기세요."),
            moved => self.finish_bookmark_navigation(owner, moved),
        }
        self.sync_shown_page();
        self.refresh_chrome();
    }

    fn scroll_task_pane(&self, hwnd: HWND, change: f32) {
        let panes = &self.task_panes;
        panes.scroll.set((panes.scroll.get() + change).clamp(0.0, self.pane_scroll_limit(hwnd)));
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }

    fn move_in_task_pane(&self, owner: HWND, hwnd: HWND, x: f32, y: f32) {
        let panes = &self.task_panes;
        if panes.sizing.get() {
            let now = client_size(hwnd).map_or(panes.width.get(), |size| size.width as f32 / scale_of(hwnd));
            let width = if panes.left.get() { x + EDGE / 2.0 } else { now - x };
            let width = width.clamp(LEAST, MOST);
            if (width - panes.width.get()).abs() >= 1.0 {
                panes.width.set(width);
                self.show_dock(owner);
            }
            return;
        }
        if let Some(grab) = panes.thumb_drag.get() {
            let area = self.pane_list_area(hwnd);
            if let Some(thumb) = self.pane_thumb(hwnd) {
                let room = (area.height() - thumb.height()).max(1.0);
                panes.scroll.set(((y - grab - area.top) / room * self.pane_scroll_limit(hwnd)).clamp(0.0, self.pane_scroll_limit(hwnd)));
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            }
            return;
        }
        let hot = self.pane_row_at(hwnd, x, y);
        if hot != panes.hot.replace(hot) {
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
    }

    /// The strip's +: every pane with the open ones checked, and the side they are on.
    fn task_pane_menu(&self, owner: HWND, hwnd: HWND, x: f32, y: f32) {
        let mut items: Vec<(String, bool, bool)> = PANES.iter().map(|pane| (pane.title().to_owned(), self.task_pane_open(*pane), true)).collect();
        items.push((String::new(), false, true));
        items.push(("왼쪽에 놓기".to_owned(), self.task_panes.left.get(), true));
        let Some(chosen) = self.pane_popup(owner, hwnd, x, y, &items) else { return };
        match PANES.get(chosen) {
            Some(pane) if self.task_pane_open(*pane) => self.close_task_pane(owner, *pane),
            Some(pane) => self.toggle_task_pane(owner, *pane),
            None => self.switch_task_pane_side(owner),
        }
    }

    /// 수준 조절: how deep 개요 보기 shows the headings.
    fn outline_level_menu(&self, owner: HWND, hwnd: HWND, inside: (f32, f32)) {
        let level = self.task_panes.level.get();
        let mut items: Vec<(String, bool, bool)> = (1..=9).map(|number| (format!("{number} 수준까지"), level == number, true)).collect();
        items.push(("모든 수준".to_owned(), level >= 10, true));
        let tool = tool_rect(inside);
        let Some(chosen) = self.pane_popup(owner, hwnd, tool.left, tool.bottom, &items) else { return };
        self.task_panes.level.set(chosen as u8 + 1);
        self.task_panes.scroll.set(0.0);
        self.refresh_task_panes(owner);
    }

    /// A popup of (label, checked, enabled) rows; an empty label is a line. Returns the row chosen.
    fn pane_popup(&self, owner: HWND, hwnd: HWND, x: f32, y: f32, items: &[(String, bool, bool)]) -> Option<usize> {
        let menu = unsafe { CreatePopupMenu() }.ok()?;
        for (index, (label, checked, enabled)) in items.iter().enumerate() {
            if label.is_empty() {
                let _ = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) };
                continue;
            }
            let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
            let mut flags = MF_STRING;
            if *checked { flags |= MF_CHECKED; }
            if !*enabled { flags |= MF_GRAYED; }
            let _ = unsafe { AppendMenuW(menu, flags, index + 1, PCWSTR(wide.as_ptr())) };
        }
        let scale = scale_of(hwnd);
        let mut point = POINT { x: (x * scale) as i32, y: (y * scale) as i32 };
        let _ = unsafe { ClientToScreen(hwnd, &mut point) };
        let chosen = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, point.x, point.y, None, owner, None) };
        let _ = unsafe { DestroyMenu(menu) };
        usize::try_from(chosen.0).ok()?.checked_sub(1)
    }

    /// The right button: deletes one item of 클립보드.
    fn task_pane_context(&self, owner: HWND, hwnd: HWND, x: f32, y: f32) {
        let Some(index) = self.pane_row_at(hwnd, x, y) else { return };
        let target = self.task_panes.rows.borrow().get(index).map(|row| row.target.clone());
        let Some(Target::Clip(item)) = target else { return };
        match self.pane_popup(owner, hwnd, x, y, &[("붙이기".to_owned(), false, true), ("지우기".to_owned(), false, true)]) {
            Some(0) => self.use_pane_row(owner, Target::Clip(item)),
            Some(1) => {
                crate::clipboard_history::remove(item);
                self.task_panes.made.replace(None);
                self.refresh_task_panes(owner);
            }
            _ => {}
        }
    }
}

/// What 빠른 실행 lists before anything was run or typed.
const START_COMMANDS: [MenuCommand; 14] = [
    MenuCommand::Save, MenuCommand::PrintPreview, MenuCommand::Find, MenuCommand::Replace, MenuCommand::CharacterShapeDialog,
    MenuCommand::ParagraphShapeDialog, MenuCommand::ParagraphStyle, MenuCommand::InsertTable, MenuCommand::InsertPng,
    MenuCommand::InsertEquation, MenuCommand::InsertSymbol, MenuCommand::PageSetup, MenuCommand::SpellingCheck, MenuCommand::Preferences,
];

fn tab_rect(strip: PaneRect, index: usize) -> PaneRect {
    PaneRect::sized(strip.left + 3.0, TITLE + index as f32 * 32.0, 28.0, 28.0)
}

fn close_rect(inside: (f32, f32)) -> PaneRect {
    PaneRect::sized(inside.1 - 26.0, 5.0, 20.0, 20.0)
}

fn tool_rect(inside: (f32, f32)) -> PaneRect {
    PaneRect::new(inside.0 + 6.0, TITLE + 3.0, inside.1 - 6.0, TITLE + 27.0)
}

unsafe extern "system" fn pane_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let owner = unsafe { GetParent(hwnd) }.unwrap_or_default();
    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
    let Some(state) = state else { return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) } };
    let scale = scale_of(hwnd);
    let x = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
    match message {
        WM_PAINT => {
            state.paint_task_pane(hwnd);
            if state.task_panes.shown.get() == PaneKind::Pages {
                // Pictures are drawn one at a time once typing pauses.
                unsafe { SetTimer(Some(hwnd), THUMB_TIMER, 150, None) };
            }
        }
        WM_TIMER if wparam.0 == THUMB_TIMER => {
            let _ = unsafe { KillTimer(Some(hwnd), THUMB_TIMER) };
            state.draw_next_thumb(hwnd);
        }
        WM_TIMER if wparam.0 == LIST_TIMER => {
            let _ = unsafe { KillTimer(Some(hwnd), LIST_TIMER) };
            state.refresh_task_panes(owner);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => state.press_task_pane(owner, hwnd, x, y),
        WM_RBUTTONDOWN => state.task_pane_context(owner, hwnd, x, y),
        WM_MOUSEMOVE => state.move_in_task_pane(owner, hwnd, x, y),
        WM_LBUTTONUP => {
            if state.task_panes.sizing.take() {
                let _ = unsafe { ReleaseCapture() };
                state.keep_task_panes();
            }
            if state.task_panes.thumb_drag.take().is_some() {
                let _ = unsafe { ReleaseCapture() };
            }
        }
        WM_CAPTURECHANGED => {
            state.task_panes.sizing.set(false);
            state.task_panes.thumb_drag.set(None);
        }
        WM_SETCURSOR => {
            let mut point = POINT::default();
            let found = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point) }.is_ok()
                && unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut point) }.as_bool();
            let width = client_size(hwnd).map_or(0, |size| size.width as i32);
            let edge = (EDGE * scale) as i32;
            let on_edge = found && if state.task_panes.left.get() { point.x >= width - edge } else { point.x < edge };
            if !on_edge {
                return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
            }
            if let Ok(cursor) = unsafe { LoadCursorW(None, IDC_SIZEWE) } {
                unsafe { SetCursor(Some(cursor)) };
            }
            return LRESULT(1);
        }
        WM_MOUSEWHEEL => {
            let notches = f32::from((wparam.0 >> 16) as u16 as i16) / 120.0;
            state.scroll_task_pane(hwnd, -notches * 72.0);
        }
        WM_COMMAND => {
            // EN_CHANGE: the list follows what is typed.
            if wparam.0 & 0xFFFF == QUERY_ID && (wparam.0 >> 16) & 0xFFFF == 0x0300 {
                state.task_panes.scroll.set(0.0);
                state.refresh_task_panes(owner);
            }
        }
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}
