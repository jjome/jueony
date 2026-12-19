//! Layout and painting of the Hangul-style chrome. Each paint function returns the clickable
//! places it drew so the window can map a click back to a command without a second layout. What the
//! ribbon's tabs hold is in `items`.

use jueony_editor_native::cell_looks::TableGallery;

use crate::document_menu::MenuCommand;

use super::icons::{self, Icon};
use super::items::{
    Act, Gallery, HIDDEN_COMMENT_TAB, Item, Large, NEW, OPEN, SAVE, SHAPE_CELLS, SHAPES, Small, TAB_KEYS, TABS, context_tab_name, group_face,
    tab_groups,
};
use super::palette::*;
use crate::custom_skin;
use super::{custom_part, Align, Canvas, FORMAT_BAR, Font, MENU_ROW, RIBBON as RIBBON_HEIGHT, Rect, TITLE_ROW, rgb};

use MenuCommand as M;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    /// Show the commands of ribbon tab `index`.
    Tab(usize),
    /// Open the dropdown menu of ribbon tab `index`.
    TabMenu(usize),
    /// Open the 파일 menu.
    FileMenu,
    /// Send an existing menu command.
    Command(MenuCommand),
    /// Open a dropdown with the commands listed for one ribbon button.
    Dropdown(&'static [MenuCommand]),
    /// Open the commands of group `.1` of tab `.0`, folded into one button for want of room.
    Group(usize, usize),
    /// Press one tile of a gallery.
    Tile(Gallery, usize),
    /// Show a gallery from this row.
    GalleryScroll(Gallery, usize),
    /// Open the whole gallery as a list.
    GalleryList(Gallery),
    /// A Hangul command this editor does not offer yet; the label names it.
    Missing(&'static str),
    /// Collapse or expand the ribbon commands.
    ToggleRibbon,
    /// Select the document tab at this index of the shown tab list.
    DocumentTab(usize),
    /// Open the zoom percentage prompt.
    ZoomPrompt,
    /// Scroll the document by a number of pages (negative goes up).
    PageStep(i32),
    /// Start dragging the vertical scroll thumb.
    ScrollThumb,
    /// Scroll the document towards a point of the scroll track (fraction of the track).
    ScrollTo(f32),
    WindowMinimize,
    WindowMaximize,
    WindowClose,
    /// Open the classic help menu.
    HelpMenu,
    /// 글꼴 언어: which script the font box shows and changes.
    FontLanguageList,
    /// A greyed button: clicking it does nothing.
    Disabled,
    /// Format bar lists applied to the selection or caret paragraph.
    FontList,
    SizeList,
    LineSpacingList,
    ColorList,
    /// 형광펜: shade the selection from the colour palette.
    HighlightList,
    /// 보기 > 문서 보기 색.
    DocumentColourList,
    /// 보기 > 안내선: the drawing and object-moving guides.
    GuideList,
    /// The 쪽 tab's 글자 방향 list.
    TextDirectionList,
    /// 보기 > 창 배열: tile, cascade or minimise the editor windows.
    ArrangeList,
    /// 보기 > 창 전환: the open editor windows.
    WindowList,
    /// 도구 > 빠른 교정: the list and its switches.
    QuickCorrectList,
    /// 도구 > 참고 문헌 스타일.
    CitationStyleList,
    /// Flip a 보기 check box.
    ViewToggle(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub(crate) rect: Rect,
    pub(crate) action: Action,
}

/// What a gallery tile shows.
#[derive(Clone, Debug)]
pub(crate) enum TileLook {
    /// A paragraph style's name with its letter size in hundredths of a point (0 when unknown).
    Text { size: i32 },
    Table(Box<TableGallery>),
    /// A shape: its fill, its line and whether the line is thick.
    Shape { fill: Option<[u8; 3]>, line: Option<[u8; 3]>, thick: bool },
    /// A picture with its line and the effect beside it.
    Picture { line: Option<[u8; 3]>, thick: bool, effect: PictureLook },
    /// A chart on its ground, with the colour of its grid.
    Chart { ground: [u8; 3], grid: [u8; 3] },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PictureLook {
    Plain,
    Shadow,
    Around,
    Soft,
    Reflection,
    Glow,
}

#[derive(Clone, Debug)]
pub(crate) struct Tile {
    pub(crate) name: String,
    pub(crate) look: TileLook,
    /// The one the caret or the chosen object has now.
    pub(crate) current: bool,
}

/// What the top band shows besides the static command layout.
pub(crate) struct TopState<'a> {
    /// Whether the window caption is drawn here instead of by Windows.
    pub(crate) custom_frame: bool,
    pub(crate) title: &'a str,
    pub(crate) maximized: bool,
    pub(crate) active: bool,
    pub(crate) active_tab: usize,
    /// The tabs that apply now besides the fixed ones, in their order.
    pub(crate) context_tabs: &'a [usize],
    /// The menu row entry whose dropdown is open: usize::MAX for 파일.
    pub(crate) menu_open: Option<usize>,
    pub(crate) collapsed: bool,
    pub(crate) hot: Option<Rect>,
    /// The place the keyboard stands on after Alt or F10; the tabs then show their letters.
    pub(crate) focus: Option<Rect>,
    pub(crate) style: &'a str,
    /// 글꼴 언어 shown left of the font name.
    pub(crate) language: &'a str,
    pub(crate) font: &'a str,
    pub(crate) size: &'a str,
    pub(crate) line_spacing: &'a str,
    pub(crate) available: &'a dyn Fn(MenuCommand) -> bool,
    /// Whether a command that stays on is on now: its button is shown pressed.
    pub(crate) checked: &'a dyn Fn(MenuCommand) -> bool,
    pub(crate) tiles: &'a dyn Fn(Gallery) -> Vec<Tile>,
    /// The first row each gallery shows.
    pub(crate) gallery_row: &'a dyn Fn(Gallery) -> usize,
    /// Bold, italic, underline and strike at the caret or selection, shown pressed as in Hangul.
    pub(crate) marks: [bool; 4],
    /// The caret paragraph's alignment button.
    pub(crate) alignment: Option<MenuCommand>,
}

/// Height of the ribbon band for the collapse state.
pub(crate) fn band_height(collapsed: bool, custom_frame: bool) -> f32 {
    let title = if custom_frame { TITLE_ROW } else { 0.0 };
    title + if collapsed { MENU_ROW + FORMAT_BAR } else { super::BAND }
}

fn push(hits: &mut Vec<Hit>, rect: Rect, action: Action) {
    hits.push(Hit { rect, action });
}

pub(crate) fn act_action(act: Act, label: &'static str) -> Action {
    match act {
        // A button whose list is empty does nothing when clicked, as a greyed one in Hangul.
        Act::Menu(commands) if commands.is_empty() => Action::Disabled,
        Act::Cmd(command) | Act::Split(command, _) => Action::Command(command),
        Act::Menu(commands) => Action::Dropdown(commands),
        Act::View => Action::ViewToggle(label),
        Act::Do(action) | Act::DoSplit(action, _) => action,
    }
}

fn act_enabled(act: Act, state: &TopState<'_>) -> bool {
    match act {
        Act::Cmd(command) => (state.available)(command),
        Act::Menu(commands) => commands.iter().any(|command| (state.available)(*command)),
        Act::Split(command, commands) => (state.available)(command) || commands.iter().any(|command| (state.available)(*command)),
        Act::View | Act::Do(_) | Act::DoSplit(..) => true,
    }
}

fn act_pressed(act: Act, state: &TopState<'_>) -> bool {
    match act {
        Act::Cmd(command) | Act::Split(command, _) => (state.checked)(command),
        Act::Do(Action::ViewToggle(flag)) | Act::DoSplit(Action::ViewToggle(flag), _) => super::view_flag(flag),
        _ => false,
    }
}

/// Paints the title row, tab row, ribbon and format bar into a canvas the width of the window.
pub(crate) fn paint_top(canvas: &Canvas<'_>, state: &TopState<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    canvas.clear(RIBBON);
    let title = if state.custom_frame { TITLE_ROW } else { 0.0 };
    // A user skin colours the 프로그램 제목/메뉴 영역 behind the title and the menu tabs.
    if let Some(back) = custom_part(custom_skin::BACK) {
        canvas.fill(Rect::new(0.0, 0.0, canvas.width, title + MENU_ROW), back);
    }
    if state.custom_frame {
        paint_title_row(canvas, state, &mut hits);
    }
    paint_menu_row(canvas, state, title, &mut hits);
    let ribbon_top = title + MENU_ROW;
    if !state.collapsed {
        // 스킨 그림: the picture fills the 도구 상자's height and repeats across its width.
        if let Some(picture) = super::toolbox_picture() {
            let band = Rect::new(0.0, ribbon_top, canvas.width, ribbon_top + RIBBON_HEIGHT);
            let tile = picture.width as f32 * RIBBON_HEIGHT / picture.height as f32;
            canvas.clip(band, || {
                let mut x = 0.0;
                while x < canvas.width && tile >= 1.0 {
                    canvas.picture(Rect::new(x, band.top, x + tile, band.bottom), picture.width, picture.height, &picture.bytes);
                    x += tile;
                }
            });
            // A wash of the 도구 상자's own colour keeps its labels readable over the picture.
            let (back, ink) = (super::skinned(RIBBON), super::skinned(TEXT));
            let parts = |colour: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F| [colour.r, colour.g, colour.b];
            let alpha = custom_skin::picture_veil(picture.average_over(parts(back)), parts(back), parts(ink));
            canvas.fill(band, windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F { a: alpha, ..RIBBON });
        }
        paint_ribbon(canvas, state, ribbon_top, &mut hits);
    }
    let format_top = if state.collapsed { ribbon_top } else { ribbon_top + RIBBON_HEIGHT };
    paint_format_bar(canvas, state, format_top, &mut hits);
    if let Some(hot) = state.hot {
        // Hot tracking is drawn last as a light frame so it never hides content.
        let edge = if hot.top < title + MENU_ROW { custom_part(custom_skin::HOT_EDGE).unwrap_or(PRESSED_EDGE) } else { PRESSED_EDGE };
        canvas.round_outline(hot, 2.0, edge, 1.0);
    }
    if let Some(focus) = state.focus {
        canvas.round_outline(focus.inset(-1.0, -1.0), 3.0, ACCENT, 2.0);
    }
    hits
}

fn paint_title_row(canvas: &Canvas<'_>, state: &TopState<'_>, hits: &mut Vec<Hit>) {
    let width = canvas.width;
    let center = 17.0;
    // Jueony's own mark: a blue page with a white fold, not the Hancom logo.
    let mark = Rect::sized(5.0, 5.0, 24.0, 24.0);
    canvas.round_fill(mark, 3.0, ACCENT);
    canvas.fill(Rect::new(mark.left + 12.0, mark.top + 4.0, mark.right - 4.0, mark.top + 12.0), PAPER);
    canvas.fill(Rect::new(mark.left + 4.0, mark.top + 14.0, mark.right - 4.0, mark.top + 16.0), PAPER);
    canvas.fill(Rect::new(mark.left + 4.0, mark.top + 18.0, mark.right - 8.0, mark.top + 20.0), PAPER);
    canvas.text("J", Rect::new(mark.left + 3.0, mark.top + 1.0, mark.left + 12.0, mark.top + 13.0), Font::Glyph, Align::Center, PAPER);
    push(hits, mark, Action::FileMenu);
    // Title text centred in the window.
    canvas.text(state.title, Rect::new(200.0, 0.0, width - 200.0, center * 2.0), Font::Menu, Align::Center,
        if state.active { custom_part(custom_skin::TITLE_TEXT).unwrap_or(DISABLED) } else { rgb(200, 200, 200) });

    // Window buttons at the right edge.
    let glyph = if state.active { custom_part(custom_skin::GLYPH).unwrap_or(TITLE_GLYPH) } else { rgb(210, 210, 210) };
    let separator = custom_part(custom_skin::SEPARATOR).unwrap_or(SEPARATOR);
    let close = Rect::new(width - 34.0, 0.0, width, 34.0);
    if state.hot == Some(close) {
        canvas.fill(close, rgb(232, 17, 35));
    }
    let close_ink = if state.hot == Some(close) { PAPER } else { glyph };
    let (cx, cy) = ((close.left + close.right) / 2.0, center);
    canvas.line(cx - 6.0, cy - 6.0, cx + 6.0, cy + 6.0, close_ink, 1.0);
    canvas.line(cx + 6.0, cy - 6.0, cx - 6.0, cy + 6.0, close_ink, 1.0);
    push(hits, close, Action::WindowClose);
    let maximize = Rect::new(close.left - 32.0, 0.0, close.left, 34.0);
    let (mx, my) = ((maximize.left + maximize.right) / 2.0, center);
    if state.maximized {
        canvas.outline(Rect::new(mx - 6.0, my - 3.0, mx + 3.0, my + 6.0), glyph, 1.0);
        canvas.path(&[(mx - 3.0, my - 3.0), (mx - 3.0, my - 6.0), (mx + 6.0, my - 6.0), (mx + 6.0, my + 3.0), (mx + 3.0, my + 3.0)], glyph, false, false, 1.0);
    } else {
        canvas.outline(Rect::new(mx - 6.0, my - 6.0, mx + 7.0, my + 7.0), glyph, 1.0);
    }
    push(hits, maximize, Action::WindowMaximize);
    let minimize = Rect::new(maximize.left - 32.0, 0.0, maximize.left, 34.0);
    let nx = (minimize.left + minimize.right) / 2.0;
    canvas.hline(nx - 7.0, nx + 7.0, center + 6.0, glyph);
    push(hits, minimize, Action::WindowMinimize);
    canvas.vline(minimize.left - 8.0, 8.0, 26.0, separator);
    // Help, touch, full screen and settings buttons, then the account button.
    // Centres measured from Hangul: ? at -24 from the minimize button, then every 29-30 DIPs.
    let mut x = minimize.left - 24.0;
    for (icon, action) in [
        (Icon::Help, Action::HelpMenu),
        (Icon::Hand, Action::Missing("터치 모드")),
        (Icon::Expand, Action::Command(MenuCommand::FullScreen)),
        (Icon::Gear, Action::Command(MenuCommand::Preferences)),
    ] {
        let rect = Rect::new(x - 14.0, 4.0, x + 14.0, 30.0);
        icons::draw_inked(canvas, icon, x - 9.0, center - 9.0, 18.0, true, if state.active { custom_part(custom_skin::GLYPH) } else { None });
        push(hits, rect, action);
        x -= 30.0;
    }
    let gear = x + 30.0;
    canvas.vline(gear - 19.0, 8.0, 26.0, separator);
    let login_width = canvas.text_width("로그인", Font::Menu) + 6.0;
    let login = Rect::new(gear - 24.0 - login_width, 5.0, gear - 24.0, 29.0);
    canvas.round_fill(login, 4.0, rgb(51, 51, 51));
    canvas.text("로그인", login, Font::Menu, Align::Center, PAPER);
    push(hits, login, Action::Dropdown(ACCOUNT));
}

const ACCOUNT: &[M] = &[M::ConnectChatGptAccount, M::DisconnectChatGptAccount, M::ConnectGeminiGoogleAccount,
    M::DisconnectGeminiGoogleAccount, M::Workspaces];

fn paint_menu_row(canvas: &Canvas<'_>, state: &TopState<'_>, top: f32, hits: &mut Vec<Hit>) {
    // Hangul draws the tab names in the upper part of the row and the underline at its bottom.
    let text_top = top + 3.0;
    let text_bottom = top + 23.0;
    let center = (text_top + text_bottom) / 2.0;
    let underline = top + MENU_ROW - 5.0;
    // After Alt each tab carries the letter that opens its menu.
    let key_tip = |x: f32, key: &str| {
        if state.focus.is_some() {
            let tip = Rect::sized(x - 12.0, text_bottom - 7.0, 13.0, 13.0);
            canvas.round_fill(tip, 2.0, rgb(51, 51, 51));
            canvas.text(key, tip, Font::Ruler, Align::Center, PAPER);
        }
    };
    // 파일
    let file = Rect::new(8.0, text_top, 58.0, text_bottom);
    let file_open = state.menu_open == Some(usize::MAX);
    let menu_text = custom_part(custom_skin::MENU_TEXT).unwrap_or(TEXT);
    let glyph = custom_part(custom_skin::GLYPH).unwrap_or(DISABLED);
    canvas.text("파일", Rect::new(20.0, text_top, 58.0, text_bottom), Font::Menu, Align::Left, if file_open { ACCENT } else { menu_text });
    if file_open {
        canvas.fill(Rect::new(8.0, underline, 58.0, underline + 3.0), ACCENT);
    }
    push(hits, file, Action::FileMenu);
    key_tip(20.0, "F");
    canvas.vline(70.0, center - 8.0, center + 8.0, custom_part(custom_skin::SEPARATOR).unwrap_or(PRESSED_EDGE));
    let mut x = 91.0;
    // A tab that comes and goes has no dropdown of its own.
    let context_tab = |x: f32, tab: usize, number: usize, hits: &mut Vec<Hit>| -> f32 {
        let name = context_tab_name(tab);
        let text_width = canvas.text_width(name, Font::Menu);
        let active = state.active_tab == tab;
        canvas.text(name, Rect::new(x, text_top, x + text_width + 2.0, text_bottom), Font::Menu, Align::Left,
            if active { ACCENT } else { menu_text });
        if active && !file_open {
            canvas.fill(Rect::new(x - 10.0, underline, x + text_width + 10.0, underline + 3.0), ACCENT);
        }
        push(hits, Rect::new(x - 10.0, text_top, x + text_width + 10.0, underline), Action::Tab(tab));
        key_tip(x, &number.to_string());
        x + text_width + 32.0
    };
    // The 숨은 설명 tab comes first while its editing screen is open; the others follow 도구.
    let mut number = 1;
    for &tab in state.context_tabs.iter().filter(|tab| **tab == HIDDEN_COMMENT_TAB) {
        x = context_tab(x, tab, number, hits);
        number += 1;
    }
    for (index, name) in TABS.iter().enumerate() {
        let text_width = canvas.text_width(name, Font::Menu);
        let chevron_x = x + text_width + 12.0;
        let label = Rect::new(x - 10.0, text_top, chevron_x - 7.0, underline);
        let arrow = Rect::new(chevron_x - 7.0, text_top, chevron_x + 14.0, underline);
        let active = index == state.active_tab;
        let colour = if active { ACCENT } else { menu_text };
        canvas.text(name, Rect::new(x, text_top, x + text_width + 2.0, text_bottom), Font::Menu, Align::Left, colour);
        canvas.chevron(chevron_x, center, if active { ACCENT } else { MUTED });
        if active && !file_open {
            canvas.fill(Rect::new(x - 17.0, underline, chevron_x + 7.0, underline + 3.0), ACCENT);
        }
        push(hits, label, Action::Tab(index));
        push(hits, arrow, Action::TabMenu(index));
        key_tip(x, &TAB_KEYS[index].to_string());
        x = chevron_x + 26.0;
    }
    for &tab in state.context_tabs.iter().filter(|tab| **tab != HIDDEN_COMMENT_TAB) {
        x = context_tab(x, tab, number, hits);
        number += 1;
    }
    // The people icon after the tabs opens Jueony's 업무 (workspace) manager.
    icons::draw(canvas, Icon::UserSettings, x - 9.0, center - 8.0, 16.0, true);
    push(hits, Rect::sized(x - 8.0, text_top, 20.0, text_bottom - text_top), Action::Command(MenuCommand::Workspaces));

    // Right side: the 찾을 내용 box, collapse and close buttons.
    let width = canvas.width;
    let close = Rect::new(width - 28.0, top + 2.0, width - 8.0, top + 24.0);
    let (cx, cy) = ((close.left + close.right) / 2.0, center);
    canvas.line(cx - 5.0, cy - 5.0, cx + 5.0, cy + 5.0, glyph, 1.0);
    canvas.line(cx + 5.0, cy - 5.0, cx - 5.0, cy + 5.0, glyph, 1.0);
    push(hits, close, Action::Command(MenuCommand::CloseTab));
    let collapse = Rect::new(close.left - 30.0, top + 2.0, close.left - 10.0, top + 24.0);
    let cx = (collapse.left + collapse.right) / 2.0;
    if state.collapsed {
        canvas.chevron(cx, cy, glyph);
    } else {
        canvas.path(&[(cx - 4.5, cy + 2.0), (cx, cy - 2.5), (cx + 4.5, cy + 2.0)], glyph, false, false, 1.0);
    }
    push(hits, collapse, Action::ToggleRibbon);
    let search = Rect::new(collapse.left - 170.0, top + 2.0, collapse.left - 12.0, top + 25.0);
    // The tabs of a narrow window need the box's place.
    if search.left > x + 16.0 {
        canvas.fill(search, RIBBON);
        canvas.round_outline(search, 3.0, rgb(225, 225, 225), 1.0);
        canvas.text("찾을 내용", Rect::new(search.left + 8.0, search.top, search.right - 20.0, search.bottom), Font::Label, Align::Left, rgb(200, 200, 200));
        canvas.chevron(search.right - 12.0, (search.top + search.bottom) / 2.0, DISABLED);
        push(hits, search, Action::Command(MenuCommand::Find));
    }
}

/// Tiles across, rows, and one tile's size; `compact` in a window short of room.
fn gallery_grid(gallery: Gallery, compact: bool) -> (usize, usize, f32, f32) {
    match gallery {
        Gallery::ParagraphStyles => (if compact { 1 } else { 2 }, 2, 197.0, 34.0),
        Gallery::ChartStyles => (if compact { 3 } else { 5 }, 2, 46.0, 34.0),
        _ => (if compact { 3 } else { 6 }, 2, 42.0, 34.0),
    }
}

/// Whether an item is left out: an empty button or gallery of a tab that comes and goes.
fn left_out(item: &Item, tab: usize, tiles: &Tiles) -> bool {
    match item {
        Item::Large(large) => tab >= TABS.len() && matches!(large.act, Act::Menu(commands) if commands.is_empty()),
        Item::Gallery(gallery) => tiles.of(*gallery).is_empty(),
        _ => false,
    }
}

/// The tiles of the galleries on the shown tab.
struct Tiles(Vec<(Gallery, Vec<Tile>)>);

impl Tiles {
    fn of(&self, gallery: Gallery) -> &[Tile] {
        self.0.iter().find(|(known, _)| *known == gallery).map_or(&[][..], |(_, tiles)| tiles.as_slice())
    }
}

fn large_width(canvas: &Canvas<'_>, label: &str, arrow: bool) -> f32 {
    let lines = label.split('\n').count();
    let widest = label.split('\n').map(|line| canvas.text_width(line, Font::Label)).fold(0.0_f32, f32::max);
    let arrow_extra = if arrow && lines > 1 { 18.0 } else { 0.0 };
    (widest + arrow_extra + 8.0).max(38.0).round()
}

fn stack_width(canvas: &Canvas<'_>, rows: &[Small]) -> f32 {
    // A column is its box or icon, the label and 9 DIPs of padding.
    let widest = rows.iter().map(|row| {
        let lead = if row.check { 23.0 } else if row.icon.is_some() { 22.0 } else { 0.0 };
        let text = if row.label.is_empty() { 0.0 } else { canvas.text_width(row.label, Font::Label) };
        lead + text + if row.arrow { 14.0 } else { 0.0 }
    }).fold(0.0_f32, f32::max);
    (widest + 9.0).round()
}

fn item_width(canvas: &Canvas<'_>, item: &Item, compact: bool) -> f32 {
    match item {
        Item::Large(large) => large_width(canvas, large.label, large.arrow),
        Item::Stack(rows) => stack_width(canvas, rows),
        Item::Shapes => 149.0,
        Item::Gallery(gallery) => {
            let (columns, _, width, _) = gallery_grid(*gallery, compact);
            columns as f32 * width + 25.0
        }
        Item::CharacterBlock => 333.0,
        Item::Sep => 13.0,
    }
}

fn paint_ribbon(canvas: &Canvas<'_>, state: &TopState<'_>, top: f32, hits: &mut Vec<Hit>) {
    // Measured from Hangul 2024: buttons are at least 38 wide, touch each other, and separators
    // sit 6 DIPs after a group with 6 more before the next one.
    let mut x = 15.0;
    let inner_top = top + 6.0;
    let inner_bottom = top + RIBBON_HEIGHT - 4.0;
    let tab = state.active_tab;
    let groups = tab_groups(tab);
    let tiles = Tiles(groups.iter().flat_map(|group| group.iter()).filter_map(|item| match item {
        Item::Gallery(gallery) => Some((*gallery, (state.tiles)(*gallery))),
        _ => None,
    }).collect());
    // In a narrow window the galleries shrink first; then groups fold into one button each, from
    // the right, until the rest has room.
    let widths = |compact: bool| -> Vec<f32> {
        groups.iter().map(|group| group.iter().filter(|item| !left_out(item, tab, &tiles)).map(|item| item_width(canvas, item, compact)).sum()).collect()
    };
    let room = canvas.width - x - 4.0;
    let separators = 13.0 * groups.len().saturating_sub(1) as f32;
    let mut compact = false;
    let mut sizes: Vec<f32> = widths(false);
    if sizes.iter().sum::<f32>() + separators > room {
        compact = true;
        sizes = widths(true);
    }
    let mut folded = vec![false; groups.len()];
    for index in (0..groups.len()).rev() {
        if sizes.iter().sum::<f32>() + separators <= room {
            break;
        }
        let width = large_width(canvas, group_face(groups[index]).1, true);
        if width < sizes[index] {
            (folded[index], sizes[index]) = (true, width);
        }
    }
    let mut first = true;
    for (index, group) in groups.iter().enumerate() {
        if group.iter().all(|item| left_out(item, tab, &tiles)) {
            continue;
        }
        if !first {
            x += 6.0;
            canvas.vline(x, inner_top + 2.0, inner_bottom - 2.0, SEPARATOR);
            x += 7.0;
        }
        first = false;
        if folded[index] {
            let (icon, label) = group_face(group);
            let rect = Rect::new(x, inner_top, x + sizes[index], inner_bottom);
            paint_large(canvas, rect, icon, label, true, true, false);
            push(hits, rect, Action::Group(tab, index));
            x = rect.right;
            continue;
        }
        for item in group.iter().filter(|item| !left_out(item, tab, &tiles)) {
            let width = item_width(canvas, item, compact);
            let rect = Rect::new(x, inner_top, x + width, inner_bottom);
            match *item {
                Item::Large(large) => large_item(canvas, state, rect, large, hits),
                Item::Stack(rows) => paint_stack(canvas, state, rect, rows, hits),
                Item::Shapes => paint_shapes(canvas, state, rect, hits),
                Item::Gallery(gallery) => paint_gallery(canvas, state, rect, gallery, compact, tiles.of(gallery), hits),
                Item::CharacterBlock => paint_character_block(canvas, state, rect, hits),
                Item::Sep => {}
            }
            x += width;
        }
    }
}

/// A large button: its icon above one or two lines of label, with the chevron of a list.
fn paint_large(canvas: &Canvas<'_>, rect: Rect, icon: Icon, label: &str, arrow: bool, enabled: bool, pressed: bool) {
    let (x, width, inner_top) = (rect.left, rect.width(), rect.top);
    let lines: Vec<&str> = label.split('\n').collect();
    if pressed {
        canvas.round_fill(rect, 3.0, PRESSED);
        canvas.round_outline(rect, 3.0, PRESSED_EDGE, 1.0);
    }
    let icon_x = x + (width - 24.0) / 2.0;
    icons::draw(canvas, icon, icon_x.round(), inner_top + 6.0, 24.0, enabled);
    let colour = if enabled { TEXT } else { DISABLED };
    let first = inner_top + 40.0;
    for (row, line) in lines.iter().enumerate() {
        let y = first + row as f32 * 15.0;
        let last = row + 1 == lines.len();
        if last && arrow && lines.len() > 1 {
            let line_width = canvas.text_width(line, Font::Label);
            let left = x + (width - line_width - 12.0) / 2.0;
            canvas.text(line, Rect::new(left, y, left + line_width + 1.0, y + 15.0), Font::Label, Align::Left, colour);
            canvas.chevron(left + line_width + 6.0, y + 8.0, colour);
        } else {
            canvas.text(line, Rect::new(x, y, x + width, y + 15.0), Font::Label, Align::Center, colour);
        }
    }
    if arrow && lines.len() == 1 {
        canvas.chevron(x + width / 2.0, first + 15.0 + 7.0, colour);
    }
}

fn large_item(canvas: &Canvas<'_>, state: &TopState<'_>, rect: Rect, large: Large, hits: &mut Vec<Hit>) {
    paint_large(canvas, rect, large.icon, large.label, large.arrow, act_enabled(large.act, state), act_pressed(large.act, state));
    let action = act_action(large.act, large.label);
    if let Act::Split(_, list) | Act::DoSplit(_, list) = large.act {
        // Icon half runs the command; label and arrow open the list, as in Hangul.
        let split = rect.top + 36.0;
        push(hits, Rect::new(rect.left, rect.top, rect.right, split), action);
        push(hits, Rect::new(rect.left, split, rect.right, rect.bottom), Action::Dropdown(list));
    } else {
        push(hits, rect, action);
    }
}

fn paint_stack(canvas: &Canvas<'_>, state: &TopState<'_>, column: Rect, rows: &[Small], hits: &mut Vec<Hit>) {
    // Hangul stacks rows 26 apart with the first centred 18 below the ribbon top.
    let row_height = 26.0;
    for (index, row) in rows.iter().enumerate() {
        let y = column.top - 1.0 + index as f32 * row_height;
        let rect = Rect::new(column.left, y, column.right, y + row_height);
        let enabled = act_enabled(row.act, state);
        let colour = if enabled { TEXT } else { DISABLED };
        let mut cursor = column.left;
        if !row.check && act_pressed(row.act, state) {
            let pressed = Rect::new(rect.left - 2.0, rect.top + 1.0, rect.right - 3.0, rect.bottom - 1.0);
            canvas.round_fill(pressed, 3.0, PRESSED);
            canvas.round_outline(pressed, 3.0, PRESSED_EDGE, 1.0);
        }
        if row.check {
            let checked = super::view_flag(row.label);
            let box_rect = Rect::sized(cursor, (y + (row_height - 14.0) / 2.0).round(), 14.0, 14.0);
            canvas.round_fill(box_rect, 3.0, RIBBON);
            canvas.round_outline(box_rect, 3.0, rgb(190, 190, 190), 1.0);
            if checked {
                canvas.path(&[(box_rect.left + 3.0, box_rect.top + 7.0), (box_rect.left + 6.0, box_rect.top + 10.0),
                    (box_rect.left + 11.0, box_rect.top + 4.0)], ACCENT, false, false, 1.4);
            }
            cursor += 23.0;
        } else if let Some(icon) = row.icon {
            icons::draw(canvas, icon, cursor, y + (row_height - 16.0) / 2.0, 16.0, enabled);
            cursor += 20.0;
        }
        if !row.label.is_empty() {
            let text_width = canvas.text_width(row.label, Font::Label);
            canvas.text(row.label, Rect::new(cursor, y, cursor + text_width + 2.0, y + row_height), Font::Label, Align::Left, colour);
            cursor += text_width + 4.0;
        }
        if row.arrow {
            canvas.chevron(cursor + 4.0, y + row_height / 2.0, colour);
        }
        let action = act_action(row.act, row.label);
        if let Act::Split(_, list) = row.act {
            push(hits, Rect::new(cursor - 2.0, y, rect.right, rect.bottom), Action::Dropdown(list));
        }
        push(hits, rect, action);
    }
}

/// The scroll column at a gallery's right: up, down, and the whole list.
fn gallery_scroll(canvas: &Canvas<'_>, rect: Rect) -> [Rect; 3] {
    let scroll = Rect::new(rect.right - 16.0, rect.top, rect.right, rect.bottom);
    canvas.vline(scroll.left, scroll.top, scroll.bottom, FIELD_EDGE);
    let third = scroll.height() / 3.0;
    let zones = [0.0, 1.0, 2.0].map(|index| Rect::new(scroll.left, scroll.top + index * third, scroll.right, scroll.top + (index + 1.0) * third));
    let middle = |zone: Rect| (zone.top + zone.bottom) / 2.0;
    let y = middle(zones[0]);
    canvas.path(&[(scroll.left + 4.0, y + 2.0), (scroll.left + 8.0, y - 2.0), (scroll.left + 12.0, y + 2.0)], MUTED, false, false, 1.0);
    canvas.chevron(scroll.left + 8.0, middle(zones[1]), MUTED);
    canvas.chevron(scroll.left + 8.0, middle(zones[2]) - 2.0, MUTED);
    canvas.chevron(scroll.left + 8.0, middle(zones[2]) + 3.0, MUTED);
    zones
}

fn paint_shapes(canvas: &Canvas<'_>, state: &TopState<'_>, item: Rect, hits: &mut Vec<Hit>) {
    let rect = Rect::new(item.left + 1.0, item.top + 2.0, item.left + 143.0, item.bottom - 2.0);
    canvas.outline(rect, FIELD_EDGE, 1.0);
    for (index, command) in SHAPE_CELLS.into_iter().enumerate() {
        let cell = Rect::sized(rect.left + 4.0 + (index % 5) as f32 * 22.0, rect.top + 1.0 + (index / 5) as f32 * 22.0, 20.0, 21.0);
        mini_shape(canvas, command, cell, if (state.available)(command) { INK } else { DISABLED });
        push(hits, cell, Action::Command(command));
    }
    gallery_scroll(canvas, rect);
    push(hits, rect, Action::Dropdown(SHAPES));
}

fn paint_gallery(canvas: &Canvas<'_>, state: &TopState<'_>, item: Rect, gallery: Gallery, compact: bool, tiles: &[Tile], hits: &mut Vec<Hit>) {
    let (columns, rows, width, height) = gallery_grid(gallery, compact);
    let rect = Rect::new(item.left + 1.0, item.top + 2.0, item.left + 1.0 + columns as f32 * width + 18.0, item.bottom - 2.0);
    canvas.outline(rect, FIELD_EDGE, 1.0);
    let last = tiles.len().div_ceil(columns).saturating_sub(rows);
    let row = (state.gallery_row)(gallery).min(last);
    for (place, (index, tile)) in tiles.iter().enumerate().skip(row * columns).take(columns * rows).enumerate() {
        let cell = Rect::sized(rect.left + 1.0 + (place % columns) as f32 * width, rect.top + 1.0 + (place / columns) as f32 * height, width, height);
        if tile.current {
            canvas.fill(cell, PRESSED);
        }
        paint_tile(canvas, cell, tile);
        push(hits, cell, Action::Tile(gallery, index));
    }
    let [up, down, more] = gallery_scroll(canvas, rect);
    push(hits, up, Action::GalleryScroll(gallery, row.saturating_sub(1)));
    push(hits, down, Action::GalleryScroll(gallery, (row + 1).min(last)));
    push(hits, more, Action::GalleryList(gallery));
}

fn colour([red, green, blue]: [u8; 3]) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
    rgb(red, green, blue)
}

fn paint_tile(canvas: &Canvas<'_>, cell: Rect, tile: &Tile) {
    let inner = cell.inset(5.0, 5.0);
    match &tile.look {
        TileLook::Text { size } => {
            // Hangul marks the caret paragraph's style in the gallery.
            icons::draw(canvas, if tile.current { Icon::Style } else { Icon::StyleMark }, cell.left + 8.0, cell.top + 9.0, 16.0, true);
            let font = if tile.current { Font::Glyph } else { Font::Label };
            canvas.text(&tile.name, Rect::new(cell.left + 30.0, cell.top, cell.right - 40.0, cell.bottom), font, Align::Left, TEXT);
            if *size > 0 {
                let points = if size % 100 == 0 { format!("{}pt", size / 100) } else { format!("{:.1}pt", f64::from(*size) / 100.0) };
                canvas.text(&points, Rect::new(cell.right - 46.0, cell.top, cell.right - 6.0, cell.bottom), Font::Label, Align::Right, MUTED);
            }
        }
        TileLook::Table(design) => {
            let (wide, tall) = (inner.width() / 4.0, inner.height() / 4.0);
            let part = |left: usize, top: usize, right: usize, bottom: usize| Rect::new(
                inner.left + left as f32 * wide, inner.top + top as f32 * tall, inner.left + right as f32 * wide, inner.top + bottom as f32 * tall,
            );
            canvas.fill(inner, PAPER);
            for row in [1, 3] {
                if let Some(fill) = design.band_rows {
                    canvas.fill(part(0, row, 4, row + 1), colour(fill));
                }
                if let Some(fill) = design.band_columns {
                    canvas.fill(part(row, 0, row + 1, 4), colour(fill));
                }
            }
            if let Some(fill) = design.header.fill {
                canvas.fill(part(0, 0, 4, 1), colour(fill));
            }
            for step in 1..4 {
                if design.horizontal.kind != 0 {
                    canvas.hline(inner.left, inner.right, (inner.top + step as f32 * tall).round(), colour(design.horizontal.color));
                }
                if design.vertical.kind != 0 {
                    canvas.vline((inner.left + step as f32 * wide).round(), inner.top, inner.bottom, colour(design.vertical.color));
                }
            }
            if design.outer.kind != 0 {
                canvas.outline(inner, colour(design.outer.color), if design.outer.width >= 7 { 2.0 } else { 1.0 });
            } else if design.horizontal.kind == 0 {
                canvas.outline(inner, SEPARATOR, 1.0);
            }
        }
        TileLook::Shape { fill, line, thick } => {
            let shape = inner.inset(1.0, 2.0);
            if let Some(fill) = fill {
                canvas.round_fill(shape, 3.0, colour(*fill));
            }
            if let Some(line) = line {
                canvas.round_outline(shape, 3.0, colour(*line), if *thick { 2.5 } else { 1.0 });
            }
        }
        TileLook::Picture { line, thick, effect } => {
            let mut picture = inner.inset(2.0, 1.0);
            match effect {
                PictureLook::Shadow => canvas.fill(Rect::new(picture.left + 3.0, picture.top + 3.0, picture.right + 3.0, picture.bottom + 3.0), PRESSED_EDGE),
                PictureLook::Around => canvas.round_fill(Rect::new(picture.left - 2.0, picture.top - 2.0, picture.right + 2.0, picture.bottom + 2.0), 3.0, PRESSED_EDGE),
                PictureLook::Soft => canvas.round_fill(Rect::new(picture.left - 2.0, picture.top - 2.0, picture.right + 2.0, picture.bottom + 2.0), 4.0, HOT),
                PictureLook::Glow => canvas.round_fill(Rect::new(picture.left - 3.0, picture.top - 3.0, picture.right + 3.0, picture.bottom + 3.0), 4.0, SKY),
                PictureLook::Reflection => {
                    let mirror = picture.bottom;
                    picture.bottom -= 8.0;
                    canvas.fill(Rect::new(picture.left, picture.bottom + 1.0, picture.right, mirror), HOT);
                }
                PictureLook::Plain => {}
            }
            canvas.fill(picture, SKY);
            canvas.path(&[(picture.left, picture.bottom), (picture.left + picture.width() * 0.35, picture.top + picture.height() * 0.45),
                (picture.left + picture.width() * 0.6, picture.top + picture.height() * 0.75), (picture.left + picture.width() * 0.75, picture.top + picture.height() * 0.55),
                (picture.right, picture.bottom)], GREEN, true, true, 1.0);
            if let Some(line) = line {
                canvas.outline(picture, colour(*line), if *thick { 2.5 } else { 1.0 });
                if *line == [255; 3] {
                    canvas.outline(Rect::new(picture.left - 1.0, picture.top - 1.0, picture.right + 1.0, picture.bottom + 1.0), FIELD_EDGE, 1.0);
                }
            }
        }
        TileLook::Chart { ground, grid } => {
            canvas.fill(inner, colour(*ground));
            canvas.outline(inner, FIELD_EDGE, 1.0);
            for step in [0.3, 0.6] {
                canvas.hline(inner.left + 3.0, inner.right - 3.0, (inner.top + inner.height() * step).round(), colour(*grid));
            }
            let wide = (inner.width() - 8.0) / 4.0;
            for (index, (shade, rise)) in [(BLUE, 0.45), (ORANGE, 0.75), (SKY, 0.6), (GREEN, 0.3)].into_iter().enumerate() {
                let left = inner.left + 4.0 + index as f32 * wide;
                canvas.fill(Rect::new(left + 0.5, inner.bottom - 3.0 - inner.height() * rise, left + wide - 1.0, inner.bottom - 3.0), shade);
            }
        }
    }
}

fn paint_character_block(canvas: &Canvas<'_>, state: &TopState<'_>, item: Rect, hits: &mut Vec<Hit>) {
    let row1 = item.top + 6.0;
    let mut cx = item.left + 4.0;
    for (index, (label, width)) in [(state.language, 90.0), (state.font, 116.0), (state.size, 90.0)].into_iter().enumerate() {
        let field = Rect::sized(cx, row1, width, 22.0);
        match index {
            0 => combo(canvas, field, label, None),
            1 => combo(canvas, field, label, Some(Icon::FontMark)),
            _ => spin_field(canvas, field, label, "pt", None),
        }
        push(hits, field, match index {
            0 => Action::FontLanguageList,
            1 => Action::FontList,
            _ => Action::SizeList,
        });
        cx = field.right + 9.0;
    }
    let row2 = item.top + 40.0;
    let mut bx = item.left;
    for (icon, action, arrow, on) in [
        (Icon::Bold, Action::Command(M::Bold), false, state.marks[0]), (Icon::Italic, Action::Command(M::Italic), false, state.marks[1]),
        (Icon::Underline, Action::Command(M::Underline), true, state.marks[2]), (Icon::Strike, Action::Command(M::Strikethrough), true, state.marks[3]),
        (Icon::Superscript, Action::Command(M::BodySuperscript), false, false),
        (Icon::Subscript, Action::Command(M::BodySubscript), false, false),
        (Icon::Highlight, Action::HighlightList, true, false), (Icon::FontColor, Action::ColorList, true, false),
    ] {
        let button = Rect::sized(bx, row2, if arrow { 30.0 } else { 22.0 }, 22.0);
        if on {
            let pressed = Rect::sized(bx, row2, 22.0, 22.0);
            canvas.fill(pressed, PRESSED);
            canvas.outline(pressed, PRESSED_EDGE, 1.0);
        }
        let enabled = match action { Action::Command(command) => (state.available)(command), _ => true };
        icons::draw(canvas, icon, bx + 3.0, row2 + 3.0, 16.0, enabled);
        if arrow {
            canvas.chevron(bx + 24.0, row2 + 11.0, MUTED);
        }
        push(hits, button, action);
        bx = button.right + 2.0;
    }
}

/// One cell of the shape gallery: the outline its command draws.
fn mini_shape(canvas: &Canvas<'_>, command: MenuCommand, cell: Rect, ink: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F) {
    let r = cell.inset(3.0, 4.0);
    let open = |points: &[(f32, f32)]| canvas.path(points, ink, false, false, 1.0);
    let arrow = |x: f32, y: f32| canvas.path(&[(x - 4.0, y - 3.0), (x, y), (x - 4.0, y + 3.0)], ink, false, false, 1.0);
    let (cx, cy) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
    match command {
        M::ShapeTextBox | M::ShapeVerticalTextBox => {
            canvas.outline(r, ink, 1.0);
            if command == M::ShapeTextBox {
                canvas.hline(r.left + 3.0, r.right - 3.0, r.top + 4.0, ink);
                canvas.hline(r.left + 3.0, r.right - 5.0, r.top + 7.0, ink);
            } else {
                canvas.vline(r.right - 5.0, r.top + 3.0, r.bottom - 3.0, ink);
                canvas.vline(r.right - 8.0, r.top + 3.0, r.bottom - 5.0, ink);
            }
        }
        M::ShapeRectangle => canvas.outline(r, ink, 1.0),
        M::ShapeRoundRectangle => canvas.round_outline(r, 4.0, ink, 1.0),
        M::ShapeEllipse => canvas.ellipse(cx, cy, r.width() / 2.0, r.height() / 2.0, ink, false, 1.0),
        M::ShapeLine | M::ConnectorStraight => open(&[(r.left, r.bottom), (r.right, r.top)]),
        M::ShapeArc => open(&[(r.left, r.bottom), (r.left + 1.0, r.top + 5.0), (r.left + 5.0, r.top + 1.0), (r.right, r.top)]),
        M::ShapePolygon => canvas.path(&[(r.left, r.bottom), (r.left + 4.0, r.top), (r.right, r.top + 3.0), (r.right - 3.0, r.bottom)], ink, false, true, 1.0),
        M::ShapeCurve => open(&[(r.left, r.bottom), (r.left + 2.0, r.top + 3.0), (r.left + 5.0, r.top + 1.0), (cx + 1.0, cy), (r.right - 4.0, r.bottom - 1.0),
            (r.right - 1.0, r.bottom - 4.0), (r.right, r.top)]),
        M::ShapeFreeLine => open(&[(r.left, cy), (r.left + 2.0, r.top), (r.left + 4.0, r.bottom), (cx, r.top + 2.0), (cx + 2.0, r.bottom - 2.0), (r.right, r.top + 4.0)]),
        M::ConnectorStraightArrow => {
            canvas.line(r.left, cy, r.right, cy, ink, 1.0);
            arrow(r.right, cy);
        }
        M::ConnectorBent | M::ConnectorBentArrow => {
            open(&[(r.left, r.top + 1.0), (cx, r.top + 1.0), (cx, r.bottom - 1.0), (r.right, r.bottom - 1.0)]);
            if command == M::ConnectorBentArrow {
                arrow(r.right, r.bottom - 1.0);
            }
        }
        _ => open(&[(r.left, r.top), (cx - 1.0, r.top + 1.0), (cx, cy), (cx + 1.0, r.bottom - 1.0), (r.right, r.bottom)]),
    }
}

fn combo(canvas: &Canvas<'_>, rect: Rect, label: &str, icon: Option<Icon>) {
    canvas.fill(rect, RIBBON);
    canvas.round_outline(rect, 3.0, FIELD_EDGE, 1.0);
    let mut left = rect.left + 6.0;
    if let Some(icon) = icon {
        icons::draw(canvas, icon, left, rect.top + (rect.height() - 16.0) / 2.0, 16.0, true);
        left += 20.0;
    }
    canvas.text(label, Rect::new(left, rect.top, rect.right - 18.0, rect.bottom), Font::Label, Align::Left, TEXT);
    canvas.chevron(rect.right - 10.0, (rect.top + rect.bottom) / 2.0, MUTED);
}

fn spin_field(canvas: &Canvas<'_>, rect: Rect, value: &str, unit: &str, icon: Option<Icon>) {
    canvas.fill(rect, RIBBON);
    canvas.round_outline(rect, 3.0, FIELD_EDGE, 1.0);
    let mut left = rect.left + 5.0;
    if let Some(icon) = icon {
        icons::draw(canvas, icon, left, rect.top + (rect.height() - 16.0) / 2.0, 16.0, true);
        left += 20.0;
    }
    let unit_right = rect.right - 30.0;
    canvas.text(value, Rect::new(left, rect.top, unit_right - 18.0, rect.bottom), Font::Label, Align::Left, TEXT);
    canvas.text(unit, Rect::new(unit_right - 22.0, rect.top, unit_right - 2.0, rect.bottom), Font::Label, Align::Right, TEXT);
    canvas.chevron(unit_right + 5.0, (rect.top + rect.bottom) / 2.0, MUTED);
    let spin = Rect::new(rect.right - 14.0, rect.top, rect.right, rect.bottom);
    canvas.vline(spin.left, spin.top + 1.0, spin.bottom - 1.0, FIELD_EDGE);
    let mid = (spin.top + spin.bottom) / 2.0;
    let cx = (spin.left + spin.right) / 2.0 + 0.5;
    canvas.path(&[(cx - 3.0, mid - 2.5), (cx, mid - 5.5), (cx + 3.0, mid - 2.5)], MUTED, false, false, 1.0);
    canvas.path(&[(cx - 3.0, mid + 2.5), (cx, mid + 5.5), (cx + 3.0, mid + 2.5)], MUTED, false, false, 1.0);
}

fn paint_format_bar(canvas: &Canvas<'_>, state: &TopState<'_>, top: f32, hits: &mut Vec<Hit>) {
    // Item centres measured from Hangul 2024's format bar at 100% scale.
    let center = top + 20.0;
    let field_top = top + 9.0;
    let field = |left: f32, right: f32| Rect::new(left, field_top, right, field_top + 23.0);
    let button = |canvas: &Canvas<'_>, hits: &mut Vec<Hit>, icon_x: f32, chevron: Option<f32>, icon: Icon, action: Action, enabled: bool| {
        icons::draw(canvas, icon, icon_x - 8.0, center - 8.0, 16.0, enabled);
        let right = chevron.map_or(icon_x + 12.0, |chevron| {
            canvas.chevron(chevron, center, if enabled { MUTED } else { DISABLED });
            chevron + 6.0
        });
        push(hits, Rect::new(icon_x - 12.0, center - 12.0, right, center + 12.0), action);
    };
    let available = |command: MenuCommand| (state.available)(command);
    button(canvas, hits, 31.0, Some(49.0), Icon::New, Action::Dropdown(NEW), true);
    button(canvas, hits, 74.0, Some(93.0), Icon::Open, Action::Dropdown(OPEN), true);
    button(canvas, hits, 119.0, Some(138.0), Icon::Save, Action::Dropdown(SAVE), true);
    button(canvas, hits, 163.0, None, Icon::Print, Action::Command(MenuCommand::Print), true);
    button(canvas, hits, 190.0, None, Icon::Preview, Action::Command(MenuCommand::PrintPreview), true);
    button(canvas, hits, 219.0, Some(238.0), Icon::Undo, Action::Command(MenuCommand::Undo), available(MenuCommand::Undo));
    button(canvas, hits, 264.0, Some(283.0), Icon::Redo, Action::Command(MenuCommand::Redo), available(MenuCommand::Redo));
    let style = field(296.0, 401.0);
    combo(canvas, style, state.style, Some(Icon::StyleMark));
    push(hits, style, Action::GalleryList(Gallery::ParagraphStyles));
    let language = field(406.0, 497.0);
    combo(canvas, language, state.language, None);
    push(hits, language, Action::FontLanguageList);
    let font = field(501.0, 618.0);
    combo(canvas, font, state.font, Some(Icon::FontMark));
    push(hits, font, Action::FontList);
    let size = field(622.0, 728.0);
    spin_field(canvas, size, state.size, "pt", None);
    push(hits, Rect::new(size.left, size.top, size.right - 14.0, size.bottom), Action::SizeList);
    push(hits, Rect::new(size.right - 14.0, size.top, size.right, (size.top + size.bottom) / 2.0), Action::Command(MenuCommand::BodySizeLarger));
    push(hits, Rect::new(size.right - 14.0, (size.top + size.bottom) / 2.0, size.right, size.bottom), Action::Command(MenuCommand::BodySizeSmaller));
    for (icon_x, on) in [(744.0, state.marks[0]), (772.0, state.marks[1]), (800.0, state.marks[2]), (844.0, state.marks[3])] {
        if on {
            let pressed = Rect::new(icon_x - 11.0, field_top, icon_x + 12.0, field_top + 23.0);
            canvas.fill(pressed, PRESSED);
            canvas.outline(pressed, PRESSED_EDGE, 1.0);
        }
    }
    button(canvas, hits, 744.0, None, Icon::Bold, Action::Command(MenuCommand::Bold), true);
    button(canvas, hits, 772.0, None, Icon::Italic, Action::Command(MenuCommand::Italic), true);
    button(canvas, hits, 800.0, Some(818.0), Icon::Underline, Action::Command(MenuCommand::Underline), true);
    button(canvas, hits, 844.0, Some(862.0), Icon::Strike, Action::Command(MenuCommand::Strikethrough), true);
    button(canvas, hits, 887.0, Some(906.0), Icon::FontColor, Action::ColorList, true);
    for (icon_x, icon, command) in [
        (931.0, Icon::AlignJustify, MenuCommand::ParagraphJustify), (959.0, Icon::AlignLeft, MenuCommand::ParagraphLeft),
        (987.0, Icon::AlignCenter, MenuCommand::ParagraphCenter), (1015.0, Icon::AlignRight, MenuCommand::ParagraphRight),
        (1043.0, Icon::AlignDistribute, MenuCommand::ParagraphDistribute), (1071.0, Icon::AlignSplit, MenuCommand::ParagraphSplit),
    ] {
        if state.alignment == Some(command) {
            let pressed = Rect::new(icon_x - 11.0, field_top, icon_x + 12.0, field_top + 23.0);
            canvas.fill(pressed, PRESSED);
            canvas.outline(pressed, PRESSED_EDGE, 1.0);
        }
        button(canvas, hits, icon_x, None, icon, Action::Command(command), true);
    }
    let spacing = field(1089.0, 1211.0);
    spin_field(canvas, spacing, state.line_spacing, "%", Some(Icon::LineSpacing));
    push(hits, spacing, Action::LineSpacingList);
}

/// Geometry of the page under the horizontal ruler, in the ruler's own coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RulerPage {
    /// Left and right paper edges.
    pub(crate) left: f32,
    pub(crate) right: f32,
    /// Body edges inside the margins.
    pub(crate) body_left: f32,
    pub(crate) body_right: f32,
    /// Device-independent pixels per centimetre at the current zoom.
    pub(crate) per_cm: f32,
}

/// Paints the horizontal ruler. `corner` is the width of the corner box over the vertical ruler.
pub(crate) fn paint_hruler(canvas: &Canvas<'_>, corner: f32, page: Option<RulerPage>) {
    let width = canvas.width;
    let height = canvas.height;
    canvas.clear(WORKSPACE);
    canvas.hline(0.0, width, 0.0, RULER_EDGE);
    // Corner tab-type box.
    let corner_box = Rect::sized(corner - 14.0, 8.0, 13.0, 13.0);
    canvas.fill(corner_box, RULER_BAND);
    canvas.path(&[(corner_box.left + 4.0, corner_box.top + 3.0), (corner_box.left + 4.0, corner_box.bottom - 3.0),
        (corner_box.right - 3.0, corner_box.bottom - 3.0)], INK, false, false, 1.5);
    let Some(page) = page else { return };
    let band = Rect::new(page.left, 9.0, page.right, height);
    canvas.clip(Rect::new(corner, 0.0, width, height), || {
        canvas.fill(band, RULER_BAND);
        canvas.fill(Rect::new(page.body_left, band.top, page.body_right, band.bottom), RULER_BODY);
        canvas.vline(band.left, band.top, band.bottom, RULER_EDGE);
        canvas.vline(band.right - 1.0, band.top, band.bottom, RULER_EDGE);
        if page.per_cm > 2.0 {
            let ticks_per_cm = if page.per_cm >= 20.0 { 8 } else if page.per_cm >= 10.0 { 4 } else { 2 };
            let step = page.per_cm / ticks_per_cm as f32;
            let mut paint_side = |direction: f32, limit: f32| {
                let mut index = 0;
                loop {
                    let x = page.body_left + direction * index as f32 * step;
                    if (direction > 0.0 && x > limit) || (direction < 0.0 && x < limit) {
                        break;
                    }
                    if index % ticks_per_cm == 0 {
                        let number = index / ticks_per_cm;
                        if number != 0 {
                            let label = number.to_string();
                            canvas.text(&label, Rect::new(x - 10.0, band.top - 1.0, x + 10.0, band.top + 10.0), Font::Ruler, Align::Center, RULER_TICK);
                        }
                    } else if index * 2 % ticks_per_cm == 0 {
                        canvas.vline(x.round(), band.bottom - 6.0, band.bottom - 1.0, RULER_TICK);
                    } else {
                        canvas.vline(x.round(), band.bottom - 3.0, band.bottom - 1.0, RULER_TICK);
                    }
                    index += 1;
                }
            };
            paint_side(1.0, page.right);
            paint_side(-1.0, page.left);
        }
        // Indent markers at the body edges.
        for (edge, hourglass) in [(page.body_left, true), (page.body_right, false)] {
            if hourglass {
                canvas.path(&[(edge - 4.0, band.top - 1.0), (edge + 4.0, band.top - 1.0), (edge, band.top + 5.0)], RULER_BODY, true, true, 1.0);
                canvas.path(&[(edge - 4.0, band.top - 1.0), (edge + 4.0, band.top - 1.0), (edge, band.top + 5.0)], INK, false, true, 1.0);
                canvas.path(&[(edge - 4.0, band.bottom), (edge + 4.0, band.bottom), (edge, band.bottom - 6.0)], RULER_BODY, true, true, 1.0);
                canvas.path(&[(edge - 4.0, band.bottom), (edge + 4.0, band.bottom), (edge, band.bottom - 6.0)], INK, false, true, 1.0);
            } else {
                canvas.path(&[(edge - 4.0, band.bottom), (edge + 4.0, band.bottom), (edge, band.bottom - 6.0)], RULER_BODY, true, true, 1.0);
                canvas.path(&[(edge - 4.0, band.bottom), (edge + 4.0, band.bottom), (edge, band.bottom - 6.0)], INK, false, true, 1.0);
            }
        }
    });
}

/// Vertical ruler geometry in the ruler's own coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VRulerPage {
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    pub(crate) body_top: f32,
    pub(crate) body_bottom: f32,
    pub(crate) per_cm: f32,
    /// 세로 눈금자에 문단 시작/끝 기호 표시: where the caret's paragraph starts and ends.
    pub(crate) paragraph: Option<(f32, f32)>,
}

pub(crate) fn paint_vruler(canvas: &Canvas<'_>, page: Option<VRulerPage>) {
    let width = canvas.width;
    let height = canvas.height;
    canvas.clear(WORKSPACE);
    let Some(page) = page else { return };
    let band = Rect::new(9.0, page.top, width, page.bottom);
    canvas.fill(band, RULER_BAND);
    canvas.fill(Rect::new(band.left, page.body_top, band.right, page.body_bottom), RULER_BODY);
    canvas.hline(band.left, band.right, band.top, RULER_EDGE);
    canvas.hline(band.left, band.right, band.bottom - 1.0, RULER_EDGE);
    if page.per_cm > 2.0 {
        let ticks_per_cm = if page.per_cm >= 20.0 { 8 } else if page.per_cm >= 10.0 { 4 } else { 2 };
        let step = page.per_cm / ticks_per_cm as f32;
        for (direction, limit) in [(1.0_f32, page.bottom), (-1.0, page.top)] {
            let mut index = 0;
            loop {
                let y = page.body_top + direction * index as f32 * step;
                if (direction > 0.0 && y > limit) || (direction < 0.0 && y < limit) || y < -50.0 || y > height + 50.0 && direction > 0.0 {
                    break;
                }
                if index % ticks_per_cm == 0 {
                    let number = index / ticks_per_cm;
                    if number != 0 {
                        canvas.text(&number.to_string(), Rect::new(band.left, y - 6.0, band.right - 4.0, y + 6.0), Font::Ruler, Align::Center, RULER_TICK);
                    }
                } else if index * 2 % ticks_per_cm == 0 {
                    canvas.hline(band.right - 6.0, band.right - 1.0, y.round(), RULER_TICK);
                } else {
                    canvas.hline(band.right - 3.0, band.right - 1.0, y.round(), RULER_TICK);
                }
                index += 1;
            }
        }
    }
    if let Some((start, end)) = page.paragraph {
        // A bracket down the ruler's left from the paragraph's first line to its last.
        let mark = crate::hangul_chrome::rgb(40, 110, 200);
        let (start, end) = (start.round(), end.round().max(start.round() + 2.0));
        canvas.vline(band.left + 2.0, start, end, mark);
        canvas.hline(band.left + 2.0, band.left + 7.0, start, mark);
        canvas.hline(band.left + 2.0, band.left + 7.0, end - 1.0, mark);
    }
}

/// Paints the vertical scroll bar. `thumb` is (start, length) as fractions of the track.
pub(crate) fn paint_vscroll(canvas: &Canvas<'_>, thumb: Option<(f32, f32)>) -> Vec<Hit> {
    // Layout measured from Hangul 2024: the bar starts at the ruler's top edge with a split
    // handle, then ∧, the track and ∨, and ends with a page-view button and ⇞ ⇟.
    let mut hits = Vec::new();
    let width = canvas.width;
    let height = canvas.height;
    let gap = WORKSPACE;
    let face = SCROLL_TRACK;
    let ink = rgb(136, 136, 136);
    canvas.clear(face);
    canvas.hline(0.0, width, 0.0, RULER_EDGE);
    canvas.hline(0.0, width, 1.0, gap);
    // Split handle.
    let split = Rect::new(0.0, 2.0, width, 12.0);
    canvas.hline(split.left + 4.0, split.right - 4.0, 6.0, rgb(115, 115, 115));
    // Hangul splits the window in two from this handle and joins it again from the same place.
    let toggle = if crate::render::split().mode == 0 { MenuCommand::SplitHorizontal } else { MenuCommand::SplitNone };
    push(&mut hits, split, Action::Command(toggle));
    canvas.hline(0.0, width, 12.0, gap);
    let chevron = |y: f32, up: bool| {
        let cx = width / 2.0;
        if up {
            canvas.path(&[(cx - 4.0, y + 2.0), (cx, y - 2.0), (cx + 4.0, y + 2.0)], ink, false, false, 1.0);
        } else {
            canvas.path(&[(cx - 4.0, y - 2.0), (cx, y + 2.0), (cx + 4.0, y - 2.0)], ink, false, false, 1.0);
        }
    };
    let up = Rect::new(0.0, 13.0, width, 33.0);
    chevron(20.0, true);
    push(&mut hits, up, Action::PageStep(-1));
    let buttons = 53.0;
    let down = Rect::new(0.0, height - buttons - 22.0, width, height - buttons);
    chevron(down.top + 9.0, false);
    push(&mut hits, down, Action::PageStep(1));
    let inner = Rect::new(0.0, up.bottom, width, down.top);
    if let Some((start, length)) = thumb {
        let top = inner.top + inner.height() * start.clamp(0.0, 1.0);
        let size = (inner.height() * length.clamp(0.0, 1.0)).max(18.0);
        let thumb = Rect::new(2.0, top.round(), width - 3.0, (top + size).min(inner.bottom).round());
        canvas.fill(thumb, SCROLL_THUMB);
        push(&mut hits, thumb, Action::ScrollThumb);
    }
    push(&mut hits, inner, Action::ScrollTo(0.0));
    // Page view, previous page and next page buttons.
    let mut y = height - buttons;
    canvas.hline(0.0, width, y, gap);
    let view = Rect::new(0.0, y + 1.0, width, y + 18.0);
    canvas.outline(Rect::new(width / 2.0 - 5.0, view.top + 3.0, width / 2.0 + 5.0, view.top + 13.0), rgb(115, 115, 115), 1.0);
    canvas.outline(Rect::new(width / 2.0 - 3.0, view.top + 5.0, width / 2.0 + 3.0, view.top + 11.0), rgb(115, 115, 115), 1.0);
    push(&mut hits, view, Action::Command(MenuCommand::FitPage));
    y = view.bottom;
    canvas.hline(0.0, width, y, gap);
    let previous = Rect::new(0.0, y + 1.0, width, y + 17.0);
    let next = Rect::new(0.0, previous.bottom, width, height);
    for (rect, step, up) in [(previous, -10, true), (next, 10, false)] {
        let cy = (rect.top + rect.bottom) / 2.0;
        chevron(cy - 2.5, up);
        chevron(cy + 2.5, up);
        push(&mut hits, rect, Action::PageStep(step));
    }
    hits
}

pub(crate) struct BottomState<'a> {
    pub(crate) tabs: &'a [String],
    pub(crate) active: usize,
    pub(crate) status: &'a [String],
    pub(crate) notice: Option<&'a str>,
    pub(crate) zoom: f32,
    pub(crate) view: usize,
    pub(crate) hot: Option<Rect>,
}

/// Paints the document tab row and the status bar below it.
pub(crate) fn paint_bottom(canvas: &Canvas<'_>, state: &BottomState<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    let width = canvas.width;
    canvas.clear(BAR);
    // Tab row, unless 보기 > 문서 탭 is off.
    let tabs_shown = super::view_flag("문서 탭");
    if tabs_shown {
    canvas.hline(0.0, width, 0.0, BAR_EDGE);
    let row = Rect::new(0.0, 1.0, width, super::TAB_ROW);
    let mid = (row.top + row.bottom) / 2.0;
    // Positions measured from Hangul 2024's document tab row.
    icons::draw(canvas, Icon::DocumentList, 14.0, mid - 8.0, 16.0, true);
    push(&mut hits, Rect::sized(8.0, row.top + 3.0, 28.0, 22.0), Action::Command(MenuCommand::Workspaces));
    canvas.vline(39.0, row.top + 5.0, row.bottom - 5.0, rgb(220, 220, 220));
    let mut x = 47.0;
    for (index, glyph) in ["|<", "<", ">", ">|"].iter().enumerate() {
        let cx = x + 8.0;
        let colour = if state.tabs.len() > 1 { MUTED } else { rgb(200, 200, 200) };
        match index {
            0 => {
                canvas.vline(cx - 4.0, mid - 4.0, mid + 4.0, colour);
                canvas.path(&[(cx + 2.0, mid - 4.0), (cx - 2.0, mid), (cx + 2.0, mid + 4.0)], colour, false, false, 1.0);
            }
            1 => canvas.path(&[(cx + 2.0, mid - 4.0), (cx - 2.0, mid), (cx + 2.0, mid + 4.0)], colour, false, false, 1.0),
            2 => canvas.path(&[(cx - 2.0, mid - 4.0), (cx + 2.0, mid), (cx - 2.0, mid + 4.0)], colour, false, false, 1.0),
            _ => {
                canvas.path(&[(cx - 2.0, mid - 4.0), (cx + 2.0, mid), (cx - 2.0, mid + 4.0)], colour, false, false, 1.0);
                canvas.vline(cx + 4.0, mid - 4.0, mid + 4.0, colour);
            }
        }
        let rect = Rect::sized(x, row.top + 4.0, 16.0, 20.0);
        let action = match index {
            0 => Action::DocumentTab(0),
            1 => Action::Command(MenuCommand::PreviousDocumentTab),
            2 => Action::Command(MenuCommand::NextDocumentTab),
            _ => Action::DocumentTab(state.tabs.len().saturating_sub(1)),
        };
        let _ = glyph;
        push(&mut hits, rect, action);
        x += 24.0;
    }
    x = 145.0;
    let tabs_right = width * 0.48;
    for (index, label) in state.tabs.iter().enumerate() {
        let text_width = canvas.text_width(label, Font::Label);
        let tab = Rect::new(x, row.top, (x + (text_width + 40.0).max(92.0)).min(tabs_right), row.bottom);
        if tab.width() < 30.0 {
            break;
        }
        if index == state.active {
            canvas.fill(Rect::new(tab.left, tab.top - 1.0, tab.right, tab.bottom), RIBBON);
        }
        canvas.vline(tab.left, tab.top, tab.bottom, rgb(220, 220, 220));
        canvas.vline(tab.right - 1.0, tab.top, tab.bottom, rgb(220, 220, 220));
        canvas.text(label, Rect::new(tab.left + 8.0, tab.top, tab.right - 8.0, tab.bottom), Font::Label, Align::Center,
            if index == state.active { TEXT } else { MUTED });
        push(&mut hits, tab, Action::DocumentTab(index));
        x = tab.right;
    }
    let plus = Rect::sized(x + 1.0, row.top + 2.0, 26.0, row.height() - 4.0);
    canvas.vline(plus.right, row.top + 4.0, row.bottom - 4.0, rgb(220, 220, 220));
    let px = (plus.left + plus.right) / 2.0;
    canvas.line(px - 6.0, mid, px + 6.0, mid, MUTED, 1.0);
    canvas.line(px, mid - 6.0, px, mid + 6.0, MUTED, 1.0);
    push(&mut hits, plus, Action::Command(MenuCommand::NewTab));
    // Horizontal scroll bar on the right half.
    let scroll = Rect::new(tabs_right + 12.0, row.top + 7.0, width - 18.0, row.bottom - 7.0);
    if scroll.width() > 40.0 {
        canvas.vline(scroll.left - 4.0, row.top + 4.0, row.bottom - 4.0, MUTED);
        canvas.vline(scroll.left - 2.0, row.top + 4.0, row.bottom - 4.0, MUTED);
        canvas.fill(scroll, SCROLL_TRACK);
        canvas.fill(Rect::new(scroll.left + 14.0, scroll.top + 2.0, scroll.right - 14.0, scroll.bottom - 2.0), SCROLL_THUMB);
        canvas.path(&[(scroll.left + 8.0, scroll.top + 3.0), (scroll.left + 5.0, scroll.top + 7.0), (scroll.left + 8.0, scroll.bottom - 3.0)], MUTED, false, false, 1.0);
        canvas.path(&[(scroll.right - 8.0, scroll.top + 3.0), (scroll.right - 5.0, scroll.top + 7.0), (scroll.right - 8.0, scroll.bottom - 3.0)], MUTED, false, false, 1.0);
        canvas.vline(width - 10.0, row.top + 8.0, row.bottom - 8.0, MUTED);
    }

    }

    // Status bar.
    let status_top = if tabs_shown { super::TAB_ROW } else { 0.0 };
    canvas.hline(0.0, width, status_top, BAR_EDGE);
    canvas.fill(Rect::new(0.0, status_top + 1.0, width, canvas.height), RIBBON);
    let status = Rect::new(0.0, status_top + 1.0, width, canvas.height);
    let right_block = 330.0;
    if let Some(notice) = state.notice {
        canvas.text(notice, Rect::new(20.0, status.top, width - right_block - 10.0, status.bottom), Font::Label, Align::Left, TEXT);
    } else {
        let mut x = 20.0;
        for (index, field) in state.status.iter().enumerate() {
            let colour = if field.starts_with("변경 내용") { LINK } else { TEXT };
            let field_width = canvas.text_width(field, Font::Label);
            canvas.text(field, Rect::new(x, status.top, x + field_width + 2.0, status.bottom), Font::Label, Align::Left, colour);
            x += field_width + if index == 0 { 20.0 } else { 18.0 };
            if x > width - right_block {
                break;
            }
        }
    }
    // View buttons, fit, zoom slider and percentage at Hangul's offsets from the right edge.
    let icon_top = status.top + (status.height() - 16.0) / 2.0;
    for (index, (center, icon, command)) in [
        (315.0, Icon::ViewNormal, MenuCommand::ActualSize), (283.0, Icon::ViewWidth, MenuCommand::FitWidth),
        (251.0, Icon::ViewPage, MenuCommand::FitPage),
    ].into_iter().enumerate() {
        let x = width - center;
        let rect = Rect::new(x - 14.0, status.top, x + 14.0, status.bottom);
        if index == state.view {
            canvas.fill(rect, PRESSED);
        }
        icons::draw(canvas, icon, x - 8.0, icon_top, 16.0, true);
        push(&mut hits, rect, Action::Command(command));
    }
    let fit = width - 211.0;
    icons::draw(canvas, Icon::ViewFit, fit - 8.0, icon_top, 16.0, true);
    push(&mut hits, Rect::new(fit - 12.0, status.top, fit + 12.0, status.bottom), Action::Command(MenuCommand::FitPage));
    let slider = Rect::new(width - 190.0, status.top, width - 100.0, status.bottom);
    let line_y = ((slider.top + slider.bottom) / 2.0).round();
    canvas.hline(slider.left, slider.right, line_y, rgb(170, 170, 170));
    // 10%..100% fills the left half and 100%..500% the right half, as in Hangul.
    let fraction = if state.zoom <= 1.0 {
        ((state.zoom - 0.1) / 0.9).clamp(0.0, 1.0) * 0.5
    } else {
        0.5 + ((state.zoom - 1.0) / 4.0).clamp(0.0, 1.0) * 0.5
    };
    let knob = slider.left + slider.width() * fraction;
    canvas.ellipse(knob, line_y + 0.5, 5.0, 5.0, RIBBON, true, 1.0);
    canvas.ellipse(knob, line_y + 0.5, 5.0, 5.0, MUTED, false, 1.0);
    push(&mut hits, slider, Action::ZoomPrompt);
    let page_fit = width - 81.0;
    icons::draw(canvas, Icon::StatusFit, page_fit - 8.0, icon_top, 16.0, true);
    push(&mut hits, Rect::new(page_fit - 12.0, status.top, page_fit + 12.0, status.bottom), Action::Command(MenuCommand::FitWidth));
    let glass = width - 50.0;
    icons::draw(canvas, Icon::Magnifier, glass - 8.0, icon_top, 16.0, true);
    let percent = format!("{:.0}%", state.zoom * 100.0);
    canvas.text(&percent, Rect::new(width - 38.0, status.top, width - 2.0, status.bottom), Font::Label, Align::Left, TEXT);
    push(&mut hits, Rect::new(glass - 10.0, status.top, width, status.bottom), Action::ZoomPrompt);
    if let Some(hot) = state.hot {
        canvas.round_outline(hot, 2.0, PRESSED_EDGE, 1.0);
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hangul_chrome::items::tab_items;

    fn large(tab: usize, label: &str) -> Large {
        tab_items(tab).iter().find_map(|item| match item {
            Item::Large(large) if large.label == label => Some(*large),
            _ => None,
        }).unwrap()
    }

    /// 편집 탭's 글자 바꾸기 opens Hangul's list (한자로 바꾸기 first, then the block conversions),
    /// and 입력 탭's OLE 개체 inserts an OLE object instead of saying it is missing (12-14).
    #[test]
    fn change_text_and_ole_buttons_run_their_commands() {
        let edit = TABS.iter().position(|name| *name == "편집").unwrap();
        let insert = TABS.iter().position(|name| *name == "입력").unwrap();
        assert!(matches!(large(edit, "글자\n바꾸기").act, Act::Split(M::ConvertHanja, list)
            if list == [M::ConvertHanja, M::ConvertToHangul, M::ConvertCase, M::ConvertWidth, M::ConvertKana, M::ConvertChinese]));
        assert!(matches!(large(edit, "찾기").act, Act::Split(M::Find, list) if list.contains(&M::Replace)));
        assert!(matches!(large(insert, "OLE\n개체").act, Act::Split(M::InsertOleObject, _)));
    }

    /// 숨은 설명's editing screen has its own tab (Hangul 2024, 12-15): 숨은 설명 지우기 and 닫기.
    #[test]
    fn hidden_comment_tab_holds_delete_and_close() {
        assert!(matches!(large(HIDDEN_COMMENT_TAB, "숨은 설명\n지우기").act, Act::Cmd(M::DeleteHiddenComment)));
        assert!(matches!(large(HIDDEN_COMMENT_TAB, "닫기").act, Act::Cmd(M::CloseHiddenComment)));
        assert_eq!(tab_items(HIDDEN_COMMENT_TAB).len(), 2);
        assert!(HIDDEN_COMMENT_TAB >= TABS.len());
    }
}
