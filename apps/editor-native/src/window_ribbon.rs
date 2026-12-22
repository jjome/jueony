//! The ribbon beyond its painting: which tabs apply to the caret or the chosen object, what is
//! shown pressed or checked, the galleries, the lists that open under a button, and walking
//! through the ribbon with the keyboard (Alt or F10, arrows, Enter, Esc).

use std::cell::OnceCell;

use jueony_editor_native::cell_looks::CellsState;
use jueony_editor_native::text_format::{ParagraphHead, TextLook};
use jueony_editor_native::chart_spec::LegendPlace;
use jueony_editor_native::{DrawnContent, EditedStory, ObjectLook, PageObjectKind};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MAPVK_VSC_TO_VK, MapVirtualKeyW, VK_F4, VK_F10, VK_MENU, VK_PROCESSKEY, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, MF_CHECKED, TPM_RETURNCMD, WM_KEYUP, WM_NCLBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use super::*;
use crate::hangul_chrome::context_commands::CHART_STYLES;
use crate::hangul_chrome::items::{self, Act, Gallery, TABS, TAB_KEYS};
use crate::hangul_chrome::ribbon::{PictureLook, Tile, TileLook};

thread_local! {
    /// Where the list a ribbon button's command opens goes (screen pixels), while the command runs.
    static LIST_ANCHOR: Cell<Option<POINT>> = const { Cell::new(None) };
}

/// Where a list or palette opens, in screen pixels: under the ribbon button whose command is
/// running, or at the pointer.
pub(in crate::window) fn list_point() -> POINT {
    LIST_ANCHOR.take().unwrap_or_else(|| {
        let mut point = POINT::default();
        let _ = unsafe { GetCursorPos(&mut point) };
        point
    })
}

/// What the buttons and menu rows that stay on show, read from the document once for a whole
/// painting or menu.
pub(super) struct ShownFacts<'a> {
    window: &'a WindowState,
    object: OnceCell<Option<ObjectLook>>,
    cells: OnceCell<Option<CellsState>>,
    text: OnceCell<Option<TextLook>>,
    caption: OnceCell<Option<u8>>,
    landscape: OnceCell<bool>,
    drawn: OnceCell<Option<DrawnContent>>,
}

impl ShownFacts<'_> {
    fn object(&self, test: impl FnOnce(&ObjectLook) -> bool) -> bool {
        self.object.get_or_init(|| self.window.preview.try_borrow().ok()?.chosen_looks().pop().map(|(_, look)| look))
            .as_ref().is_some_and(test)
    }

    fn cells(&self, test: impl FnOnce(&CellsState) -> bool) -> bool {
        self.cells.get_or_init(|| {
            let preview = self.window.preview.try_borrow().ok()?;
            let target = preview.cells_target()?;
            preview.cells_state(&target)
        }).as_ref().is_some_and(test)
    }

    fn text(&self, test: impl FnOnce(&TextLook) -> bool) -> bool {
        self.text.get_or_init(|| self.window.preview.try_borrow().ok()?.format_look().ok()).as_ref().is_some_and(test)
    }

    fn caption(&self) -> Option<u8> {
        *self.caption.get_or_init(|| self.window.preview.try_borrow().ok()?.caption_state()?.map(|(place, _)| place.place))
    }

    fn landscape(&self) -> bool {
        *self.landscape.get_or_init(|| self.window.preview.try_borrow().ok().and_then(|preview| preview.current_page_setup().ok())
            .is_some_and(|(_, _, setup)| setup.orientation == jueony_editor_native::PageOrientation::Landscape))
    }

    /// The chosen 차트 or 글맵시.
    fn drawn(&self) -> Option<&DrawnContent> {
        self.drawn.get_or_init(|| self.window.preview.try_borrow().ok()?.drawn_target().map(|target| target.content)).as_ref()
    }

    fn drawn_checked(&self, command: MenuCommand) -> bool {
        use MenuCommand as M;
        match self.drawn() {
            Some(DrawnContent::Chart { spec, .. }) => match command {
                M::ChartTitle => spec.title.shown,
                M::ChartAxisTitles => spec.x_axis.title.shown && spec.y_axis.title.shown,
                M::ChartLabels => spec.labels.shown(),
                M::ChartGridLines => spec.y_axis.grid,
                M::ChartDataTable => spec.table.shown,
                M::ChartLegendNone => spec.legend.is_none(),
                M::ChartLegendRight => matches!(spec.legend, Some(LegendPlace::Right)),
                M::ChartLegendLeft => matches!(spec.legend, Some(LegendPlace::Left)),
                M::ChartLegendTop => matches!(spec.legend, Some(LegendPlace::Top)),
                M::ChartLegendBottom => matches!(spec.legend, Some(LegendPlace::Bottom)),
                _ => false,
            },
            Some(DrawnContent::TextArt(look)) => match command {
                M::TextArtLeft => look.align == 0,
                M::TextArtRight => look.align == 1,
                M::TextArtCenter => look.align == 2,
                M::TextArtJustify => look.align == 3,
                M::TextArtDistribute => look.align == 4,
                M::TextArtShadowNone => look.shadow == 0,
                M::TextArtShadowApart => look.shadow == 1,
                M::TextArtShadowJoined => look.shadow == 2,
                _ => false,
            },
            None => false,
        }
    }

    /// Whether `command` is on now.
    pub(super) fn checked(&self, command: MenuCommand) -> bool {
        use MenuCommand as M;
        let window = self.window;
        let wrap = |wrap: u8| self.object(|look| !look.treat_as_char && look.wrap == wrap);
        let box_align = |align: u8| self.object(|look| look.text_box.as_ref().is_some_and(|text| text.align == align));
        let vertical = |align: u8| self.cells(|state| state.settings.vertical == Some(align));
        match command {
            M::PagePortrait => !self.landscape(),
            M::PageLandscape => self.landscape(),
            M::TrackChangesToggle => window.tracking_changes(),
            M::ToggleMemos => hangul_chrome::view_flag("메모"),
            M::ToggleMemoGuides => hangul_chrome::view_flag("메모 안내선"),
            M::ToggleMemoPane => hangul_chrome::view_flag("메모 내용"),
            M::ToggleDrawingGuides => hangul_chrome::view_flag("그리기 안내선"),
            M::ToggleObjectGuides => hangul_chrome::view_flag("개체 이동 안내선"),
            M::FormDesignMode => window.preview.try_borrow().is_ok_and(|preview| preview.annotation_context().form_design),
            M::DrawTable => super::super::window_table_ops::table_tool_on(super::super::window_table_ops::TableTool::Draw),
            M::EraseTable => super::super::window_table_ops::table_tool_on(super::super::window_table_ops::TableTool::Erase),
            M::DrawContinuously => super::super::window_shape_drawing::drawing_continuously(),
            M::SingleLineInput => self.text(|look| look.options.single_line),
            M::KeepWithNextParagraph => self.text(|look| look.options.keep_with_next),
            M::ProtectParagraph => self.text(|look| look.options.keep_lines),
            M::ParagraphLeftToRight => window.preview.try_borrow().is_ok_and(|preview| preview.paragraph_rtl() == Some(false)),
            M::ParagraphRightToLeft => window.preview.try_borrow().is_ok_and(|preview| preview.paragraph_rtl() == Some(true)),
            M::ToggleNumbering => self.text(|look| matches!(look.head, ParagraphHead::Number(..))),
            M::ToggleBullet => self.text(|look| matches!(look.head, ParagraphHead::Bullet(_))),
            M::ParagraphJustify => self.text(|look| look.alignment == ParagraphAlignment::Justify),
            M::ParagraphLeft => self.text(|look| look.alignment == ParagraphAlignment::Left),
            M::ParagraphCenter => self.text(|look| look.alignment == ParagraphAlignment::Center),
            M::ParagraphRight => self.text(|look| look.alignment == ParagraphAlignment::Right),
            M::ParagraphDistribute => self.text(|look| look.alignment == ParagraphAlignment::Distribute),
            M::ParagraphSplit => self.text(|look| look.alignment == ParagraphAlignment::Split),
            M::ObjectTreatAsChar => self.object(|look| look.treat_as_char),
            M::ObjectWrapSquare => wrap(0),
            M::ObjectWrapTopBottom => wrap(1),
            M::ObjectWrapFront => wrap(2),
            M::ObjectWrapBehind => wrap(3),
            M::ObjectSizeProtect => self.object(|look| look.size_protect),
            M::ProtectObject => self.object(|look| look.locked),
            M::ObjectFlipHorizontal => self.object(|look| look.flip[0]),
            M::ObjectFlipVertical => self.object(|look| look.flip[1]),
            M::ObjectNoFill => self.object(|look| look.fill.as_ref().is_some_and(|fill| fill.kind == 0)),
            M::TextBoxAlignTop => box_align(0),
            M::TextBoxAlignMiddle => box_align(1),
            M::TextBoxAlignBottom => box_align(2),
            M::PictureGrayscale => self.object(|look| look.picture.as_ref().is_some_and(|picture| picture.effect == 1)),
            M::PictureBlackWhite => self.object(|look| look.picture.as_ref().is_some_and(|picture| picture.effect == 2)),
            M::PictureWatermark => self.object(|look| look.picture.as_ref().is_some_and(|picture| picture.brightness != 0 && picture.contrast != 0)),
            M::PictureShadow => self.object(|look| look.picture.as_ref().is_some_and(|picture| picture.shadow.is_some())),
            M::PictureReflection => self.object(|look| look.picture.as_ref().is_some_and(|picture| picture.reflection.is_some())),
            M::PictureGlow => self.object(|look| look.picture.as_ref().is_some_and(|picture| picture.glow.is_some())),
            M::PictureSoftEdge => self.object(|look| look.picture.as_ref().is_some_and(|picture| picture.soft_edge.is_some())),
            M::CellVerticalTop => vertical(0),
            M::CellVerticalMiddle => vertical(1),
            M::CellVerticalBottom => vertical(2),
            M::CellAlignTopLeft | M::CellAlignTopCentre | M::CellAlignTopRight | M::CellAlignMiddleLeft | M::CellAlignMiddleCentre
            | M::CellAlignMiddleRight | M::CellAlignBottomLeft | M::CellAlignBottomCentre | M::CellAlignBottomRight => {
                // Row by row: 왼쪽, 가운데, 오른쪽.
                let place = command as u16 - M::CellAlignTopLeft as u16;
                // The left ones put 양쪽 정렬, as Hangul 2024 does; 왼쪽 정렬 lights them too.
                let horizontal = [0_u8, 3, 2][usize::from(place % 3)];
                let lit = |now: u8| now == horizontal || (horizontal == 0 && now == 1);
                self.cells(|state| state.settings.vertical == Some((place / 3) as u8) && state.settings.horizontal.is_some_and(lit))
            }
            M::CaptionTop | M::CaptionBottom | M::CaptionLeftTop | M::CaptionLeftMiddle | M::CaptionLeftBottom | M::CaptionRightTop
            | M::CaptionRightMiddle | M::CaptionRightBottom => self.caption() == Some((command as u16 - M::CaptionTop as u16) as u8),
            _ if (M::ChartTitle as u16..=M::TextArtShadowJoined as u16).contains(&(command as u16)) => self.drawn_checked(command),
            _ => window.section_tool_checked(command) || window.story_command_state(command).is_some_and(|(_, on)| on)
                || super::super::window_view_commands::checked(command) || super::super::window_track_changes::review_command_checked(command),
        }
    }
}

/// The tiles of the 그림 스타일 gallery, in the order of 그림 스타일's list.
const PICTURE_TILES: [(Option<[u8; 3]>, bool, PictureLook); 12] = [
    (None, false, PictureLook::Plain), (Some([0; 3]), false, PictureLook::Plain), (Some([0; 3]), true, PictureLook::Plain),
    (Some([255; 3]), true, PictureLook::Shadow), (Some([128; 3]), true, PictureLook::Plain), (None, false, PictureLook::Shadow),
    (None, false, PictureLook::Around), (Some([150; 3]), false, PictureLook::Plain), (None, false, PictureLook::Soft),
    (None, false, PictureLook::Reflection), (Some([255; 3]), true, PictureLook::Reflection), (None, false, PictureLook::Glow),
];

/// The grounds and grids of the 차트 스타일 tiles, in the order of `chart_designs::STYLES`.
const CHART_TILES: [([u8; 3], [u8; 3]); 8] = [
    ([255; 3], [217; 3]), ([255; 3], [227; 3]), ([240; 3], [200; 3]), ([43, 47, 54], [85, 91, 102]), ([251, 246, 234], [226, 214, 184]),
    ([255; 3], [166; 3]), ([220, 232, 246], [197, 213, 234]), ([255; 3], [38; 3]),
];

impl WindowState {
    pub(super) fn shown_facts(&self) -> ShownFacts<'_> {
        ShownFacts {
            window: self, object: OnceCell::new(), cells: OnceCell::new(), text: OnceCell::new(), caption: OnceCell::new(), landscape: OnceCell::new(),
            drawn: OnceCell::new(),
        }
    }

    /// The tabs besides the fixed ones that apply to the caret, the chosen object or the screen.
    fn current_context_tabs(&self) -> Vec<usize> {
        let Ok(preview) = self.preview.try_borrow() else { return self.chrome.context_tabs.borrow().clone() };
        let mut tabs = Vec::new();
        if self.hidden_comment_shown() {
            tabs.push(items::HIDDEN_COMMENT_TAB);
        }
        let kind = if preview.has_body_span() { None } else { preview.selected_object().map(|object| object.kind) };
        match kind {
            Some(PageObjectKind::Picture) => tabs.push(items::PICTURE_TAB),
            Some(PageObjectKind::Chart) => tabs.push(items::CHART_TAB),
            Some(PageObjectKind::TextArt) => tabs.push(items::TEXT_ART_TAB),
            Some(PageObjectKind::Table | PageObjectKind::Form) => {}
            Some(_) => tabs.push(items::SHAPE_TAB),
            None if preview.has_chosen_object() => tabs.push(items::SHAPE_TAB),
            None => {}
        }
        if preview.cells_range().is_some() {
            tabs.extend([items::TABLE_DESIGN_TAB, items::TABLE_LAYOUT_TAB]);
        }
        match self.edited_story() {
            Some(EditedStory::MasterPage { .. }) => tabs.push(items::MASTER_TAB),
            Some(EditedStory::HeaderFooter(_)) => tabs.push(items::HEADER_FOOTER_TAB),
            Some(EditedStory::TextBox(_)) | None => {}
        }
        let annotations = preview.annotation_context();
        if annotations.note.is_some() {
            tabs.push(items::NOTE_TAB);
        }
        if annotations.memo {
            tabs.push(items::MEMO_TAB);
        }
        if annotations.form || annotations.form_design {
            tabs.push(items::FORM_TAB);
        }
        let version = preview.document_version();
        let xml = match self.chrome.xml_form.get() {
            Some((known, xml)) if known == version => xml,
            _ => {
                let xml = preview.has_xml_form();
                self.chrome.xml_form.set(Some((version, xml)));
                xml
            }
        };
        if xml {
            tabs.push(items::XML_TAB);
        }
        tabs
    }

    /// Shows `tab`'s commands; a tab that comes and goes remembers the one before it.
    pub(super) fn activate_tab(&self, tab: usize) {
        let before = self.chrome.active_tab.replace(tab);
        if tab >= TABS.len() && before < TABS.len() {
            self.chrome.tab_before_context.set(before);
        }
    }

    /// The tabs to show now. An editing screen (숨은 설명, 바탕쪽, 머리말/꼬리말) brings its tab to the
    /// front when it opens; choosing an object only shows its tab. A tab that no longer applies
    /// gives way to the one before it.
    pub(super) fn follow_context_tabs(&self) -> Vec<usize> {
        let tabs = self.current_context_tabs();
        let screen = tabs.iter().copied().find(|tab| matches!(*tab, items::HIDDEN_COMMENT_TAB | items::MASTER_TAB | items::HEADER_FOOTER_TAB));
        if self.chrome.screen_tab.replace(screen) != screen {
            if let Some(tab) = screen {
                self.activate_tab(tab);
            }
        }
        let active = self.chrome.active_tab.get();
        if active >= TABS.len() && !tabs.contains(&active) {
            self.chrome.active_tab.set(self.chrome.tab_before_context.get());
        }
        self.chrome.context_tabs.replace(tabs.clone());
        tabs
    }

    /// What a gallery holds now.
    pub(super) fn gallery_tiles(&self, gallery: Gallery) -> Vec<Tile> {
        match gallery {
            Gallery::ParagraphStyles => {
                let Ok(preview) = self.preview.try_borrow() else { return Vec::new() };
                let version = preview.document_version();
                let mut styles = self.chrome.style_tiles.borrow_mut();
                if !styles.as_ref().is_some_and(|(known, _)| *known == version) {
                    let read = preview.style_gallery().into_iter()
                        .map(|(id, name, details)| (id, name, details.map_or(0, |details| details.font_size))).collect();
                    *styles = Some((version, read));
                }
                let current = preview.caret_style_name();
                styles.as_ref().map(|(_, styles)| styles.iter().map(|(_, name, size)| Tile {
                    name: name.clone(), look: TileLook::Text { size: *size }, current: current.as_ref() == Some(name),
                }).collect()).unwrap_or_default()
            }
            Gallery::TableDesigns => (0..crate::table_look_dialog::LOOK_COUNT).map(|index| {
                let (name, design) = crate::table_look_dialog::look(index);
                Tile { name, look: TileLook::Table(Box::new(design)), current: false }
            }).collect(),
            Gallery::ShapeStyles => super::super::window_object_looks::SHAPE_STYLES.iter().map(|style| Tile {
                name: style.name(), look: TileLook::Shape { fill: style.fill, line: style.line, thick: style.width > 50 }, current: false,
            }).collect(),
            Gallery::PictureStyles => super::super::window_object_looks::picture_style_names().into_iter().enumerate().map(|(index, name)| {
                let (line, thick, effect) = PICTURE_TILES.get(index).copied().unwrap_or((None, false, PictureLook::Plain));
                Tile { name, look: TileLook::Picture { line, thick, effect }, current: false }
            }).collect(),
            Gallery::ChartStyles => crate::chart_designs::STYLES.iter().zip(CHART_TILES).map(|(name, (ground, grid))| Tile {
                name: (*name).to_owned(), look: TileLook::Chart { ground, grid }, current: false,
            }).collect(),
        }
    }

    pub(super) fn gallery_row(&self, gallery: Gallery) -> usize {
        self.chrome.gallery_rows.get()[gallery.index()]
    }

    pub(super) fn scroll_gallery(&self, gallery: Gallery, row: usize) {
        let mut rows = self.chrome.gallery_rows.get();
        rows[gallery.index()] = row;
        self.chrome.gallery_rows.set(rows);
        self.refresh_chrome();
    }

    /// Puts tile `index` of a gallery on the caret's paragraphs, the table or the chosen objects.
    pub(super) fn run_tile(&self, owner: HWND, gallery: Gallery, index: usize) {
        match gallery {
            Gallery::ParagraphStyles => {
                let id = self.chrome.style_tiles.borrow().as_ref().and_then(|(_, styles)| styles.get(index).map(|(id, ..)| *id));
                if let Some(id) = id {
                    self.apply_gallery_style(owner, id);
                }
            }
            Gallery::TableDesigns => self.apply_table_design(owner, crate::table_look_dialog::look(index).1),
            Gallery::ShapeStyles => self.apply_shape_style(owner, index),
            Gallery::PictureStyles => self.apply_picture_style(owner, index),
            Gallery::ChartStyles => {
                if let Some(command) = CHART_STYLES.get(index) {
                    self.send_chrome_command(owner, *command);
                }
            }
        }
        self.refresh_chrome();
    }

    /// The whole gallery as a list under its button. 스타일 goes on with the 스타일마당 sets and the
    /// 스타일 window.
    pub(super) fn open_gallery_list(&self, owner: HWND, source: HWND, anchor: POINT, gallery: Gallery) {
        let tiles = self.gallery_tiles(gallery);
        let now = tiles.iter().position(|tile| tile.current);
        let mut names: Vec<String> = tiles.into_iter().map(|tile| tile.name).collect();
        let own = names.len();
        let sets = crate::style_madang_dialog::set_names();
        match gallery {
            Gallery::ParagraphStyles => {
                names.extend(sets.iter().map(|name| format!("스타일마당: {name}")));
                names.push("스타일...".to_owned());
            }
            Gallery::TableDesigns => names.push("표마당...".to_owned()),
            _ => {}
        }
        let Some(chosen) = self.chrome_choice(source, anchor, &names, now) else { return };
        if chosen < own {
            self.run_tile(owner, gallery, chosen);
        } else if gallery == Gallery::TableDesigns {
            self.send_chrome_command(owner, MenuCommand::TableGallery);
        } else if chosen - own < sets.len() {
            self.apply_style_madang(owner, chosen - own);
        } else {
            self.send_chrome_command(owner, MenuCommand::ParagraphStyle);
        }
    }

    /// Runs a command whose own list or palette, if it opens one, goes under the button at
    /// `anchor` of `source`.
    pub(super) fn send_anchored_command(&self, owner: HWND, source: HWND, anchor: POINT, command: MenuCommand) {
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        LIST_ANCHOR.set(Some(point));
        self.send_chrome_command(owner, command);
        LIST_ANCHOR.set(None);
    }

    /// Opens a menu under a button and returns the id of the chosen row (0 for none).
    fn choose_from(&self, owner: HWND, source: HWND, menu: HMENU, anchor: POINT) -> usize {
        let mut point = anchor;
        let _ = unsafe { ClientToScreen(source, &mut point) };
        let _ = unsafe { InvalidateRect(Some(source), None, false) };
        let _ = unsafe { UpdateWindow(source) };
        show_chrome_tip(owner, source, None);
        let chosen = unsafe { TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD, point.x, point.y, None, owner, None) };
        self.chrome.menu_open.set(None);
        self.chrome.hot.set(None);
        self.refresh_chrome();
        usize::try_from(chosen.0).unwrap_or(0)
    }

    /// The list of one ribbon button, under it, with check marks.
    pub(super) fn open_command_list(&self, owner: HWND, source: HWND, anchor: POINT, commands: &[MenuCommand]) {
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        let facts = self.shown_facts();
        for command in commands {
            append_command(menu, *command, self.chrome_available(*command), facts.checked(*command));
            if let Some(icon) = file_menu_icon(*command) {
                self.set_menu_icon(owner, menu, *command, icon);
            }
        }
        let chosen = self.choose_from(owner, source, menu, anchor);
        let _ = unsafe { DestroyMenu(menu) };
        if let Some(command) = MenuCommand::from_window_message(WPARAM(chosen), LPARAM(0)) {
            self.send_anchored_command(owner, source, anchor, command);
        }
    }

    /// A group folded into one button: its buttons as rows, its lists as submenus.
    pub(super) fn open_group(&self, owner: HWND, source: HWND, hit: Hit, tab: usize, group: usize) {
        let groups = items::tab_groups(tab);
        let Some(group) = groups.get(group) else { return };
        let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
        let facts = self.shown_facts();
        let mut actions: Vec<Action> = Vec::new();
        let mut add = |menu: HMENU, label: &str, action: Action, enabled: bool, checked: bool| {
            actions.push(action);
            let text: Vec<u16> = label.replace('\n', " ").encode_utf16().chain([0]).collect();
            let mut flags = if enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
            if checked {
                flags |= MF_CHECKED;
            }
            let _ = unsafe { AppendMenuW(menu, flags, actions.len(), PCWSTR(text.as_ptr())) };
        };
        let title = |command: MenuCommand| crate::document_menu::command_title(command).unwrap_or_default();
        for (label, act) in items::group_rows(group) {
            let name = |command: MenuCommand| if label.is_empty() { title(command) } else { label.to_owned() };
            match act {
                Act::Cmd(command) => add(menu, &name(command), Action::Command(command), self.chrome_available(command), facts.checked(command)),
                Act::View => add(menu, label, Action::ViewToggle(label), true, hangul_chrome::view_flag(label)),
                Act::Do(action) => {
                    let on = matches!(action, Action::ViewToggle(flag) if hangul_chrome::view_flag(flag));
                    let named = if label.is_empty() && action == Action::LineSpacingList { "줄 간격" } else { label };
                    add(menu, named, action, true, on);
                }
                Act::Menu(commands) | Act::Split(_, commands) | Act::DoSplit(_, commands) => {
                    let Ok(submenu) = (unsafe { CreatePopupMenu() }) else { continue };
                    if let Act::DoSplit(action, _) = act {
                        let on = matches!(action, Action::ViewToggle(flag) if hangul_chrome::view_flag(flag));
                        add(submenu, label, action, true, on);
                    }
                    for command in commands {
                        add(submenu, &title(*command), Action::Command(*command), self.chrome_available(*command), facts.checked(*command));
                    }
                    let text: Vec<u16> = match act {
                        Act::Split(command, _) => name(command),
                        _ => label.to_owned(),
                    }.replace('\n', " ").encode_utf16().chain([0]).collect();
                    let flags = if commands.is_empty() { MF_POPUP | MF_GRAYED } else { MF_POPUP };
                    let _ = unsafe { AppendMenuW(menu, flags, submenu.0 as usize, PCWSTR(text.as_ptr())) };
                }
            }
        }
        let scale = dpi(owner).max(1) as f32 / 96.0;
        let anchor = POINT { x: (hit.rect.left * scale) as i32, y: (hit.rect.bottom * scale) as i32 };
        let chosen = self.choose_from(owner, source, menu, anchor);
        let _ = unsafe { DestroyMenu(menu) };
        if let Some(action) = chosen.checked_sub(1).and_then(|index| actions.get(index)) {
            self.run_chrome_hit(owner, source, Hit { rect: hit.rect, action: *action }, hit.rect.bottom);
        }
    }

    // Alt or F10, then the arrows, Enter and Esc.

    fn ribbon_keys_ready(&self, owner: HWND) -> bool {
        self.chrome_attached() && !self.is_full_screen() && !self.file_prompt.get() && !self.tsf_is_composing()
            && unsafe { GetFocus() } == owner
    }

    /// The places the keyboard can stand on: the tabs, the ribbon's buttons and the format bar.
    fn ribbon_places(&self) -> Vec<Hit> {
        self.chrome.hits.try_borrow().map(|hits| {
            hits[Part::Top.index()].iter().copied()
                .filter(|hit| hit.rect.top >= hangul_chrome::TITLE_ROW - 1.0 && hit.action != Action::Disabled).collect()
        }).unwrap_or_default()
    }

    fn repaint_ribbon(&self) {
        if let Some(handles) = self.chrome.windows.get() {
            let top = handles[Part::Top.index()];
            let _ = unsafe { InvalidateRect(Some(top), None, false) };
            let _ = unsafe { UpdateWindow(top) };
        }
    }

    fn start_ribbon_keys(&self, owner: HWND) {
        self.cancel_page_number_prefix(owner);
        self.cancel_calendar_prefix();
        let active = self.chrome.active_tab.get();
        let place = self.ribbon_places().into_iter().find(|hit| hit.action == Action::Tab(active)).map(|hit| hit.rect);
        self.chrome.key_focus.set(place);
        self.repaint_ribbon();
    }

    fn end_ribbon_keys(&self) {
        if self.chrome.key_focus.take().is_some() {
            self.repaint_ribbon();
        }
    }

    /// Sees every message before the document does. Alt or F10 pressed alone puts the keyboard on
    /// the tabs; until Esc, Alt, a command or a click, the keys walk through the ribbon.
    pub(in crate::window) fn route_ribbon_keys(&self, owner: HWND, message: &MSG) -> bool {
        let down = matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN);
        let up = matches!(message.message, WM_KEYUP | WM_SYSKEYUP);
        let click = matches!(message.message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_NCLBUTTONDOWN);
        if !down && !up && !click {
            return false;
        }
        if self.chrome.key_focus.get().is_some() {
            if click || message.hwnd != owner || unsafe { GetFocus() } != owner {
                self.end_ribbon_keys();
                return false;
            }
            if down {
                self.ribbon_key(owner, message);
            }
            return true;
        }
        let key = message.wParam.0 as u16;
        let alone = !pressed(VK_CONTROL.0) && !pressed(VK_SHIFT.0);
        let first = message.lParam.0 & PREVIOUS_KEY_STATE == 0;
        if down && key == VK_MENU.0 && message.hwnd == owner {
            // The right Alt is 한/영 or AltGr. Held down, Alt goes on with a shortcut.
            if first {
                let right = message.lParam.0 & (1 << 24) != 0;
                self.chrome.alt_alone.set(alone && !right && self.ribbon_keys_ready(owner));
            }
            return false;
        }
        if up && key == VK_MENU.0 {
            if !self.chrome.alt_alone.take() || message.hwnd != owner || !self.ribbon_keys_ready(owner) {
                return false;
            }
            self.start_ribbon_keys(owner);
            return self.chrome.key_focus.get().is_some();
        }
        if down || click {
            self.chrome.alt_alone.set(false);
        }
        if down && first && key == VK_F10.0 && alone && !pressed(VK_MENU.0) && message.hwnd == owner && self.ribbon_keys_ready(owner) {
            self.start_ribbon_keys(owner);
            return self.chrome.key_focus.get().is_some();
        }
        false
    }

    fn ribbon_key(&self, owner: HWND, message: &MSG) {
        let Some(focus) = self.chrome.key_focus.get() else { return };
        let mut key = message.wParam.0 as u16;
        if key == VK_PROCESSKEY.0 {
            // The input method took the letter: its place on the keyboard tells which one it was.
            key = unsafe { MapVirtualKeyW(((message.lParam.0 >> 16) & 0xff) as u32, MAPVK_VSC_TO_VK) } as u16;
        }
        let places = self.ribbon_places();
        let Some(current) = places.iter().copied().find(|hit| hit.rect == focus)
            .or_else(|| places.iter().copied().find(|hit| hit.action == Action::Tab(self.chrome.active_tab.get()))) else {
            return self.end_ribbon_keys();
        };
        let letter = char::from_u32(u32::from(key)).filter(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit());
        match key {
            _ if key == VK_ESCAPE.0 || key == VK_MENU.0 || key == VK_F10.0 => self.end_ribbon_keys(),
            _ if key == VK_LEFT.0 || (key == VK_TAB.0 && pressed(VK_SHIFT.0)) => self.move_ribbon_focus(&places, current, (-1, 0)),
            _ if key == VK_RIGHT.0 || key == VK_TAB.0 => self.move_ribbon_focus(&places, current, (1, 0)),
            _ if key == VK_UP.0 => self.move_ribbon_focus(&places, current, (0, -1)),
            _ if key == VK_F4.0 || (key == VK_DOWN.0 && pressed(VK_MENU.0)) => {
                let list = match current.action {
                    Action::Tab(index) => places.iter().copied().find(|hit| hit.action == Action::TabMenu(index)).unwrap_or(current),
                    _ => current,
                };
                self.press_ribbon_place(owner, list);
            }
            _ if key == VK_DOWN.0 => {
                if let Action::Tab(index) = current.action {
                    if self.chrome.collapsed.get() || index != self.chrome.active_tab.get() {
                        return self.press_ribbon_place(owner, current);
                    }
                }
                self.move_ribbon_focus(&places, current, (0, 1));
            }
            _ if key == VK_RETURN.0 || key == VK_SPACE.0 => {
                // Enter on the tab already shown opens its menu.
                let place = match current.action {
                    Action::Tab(index) if index == self.chrome.active_tab.get() && !self.chrome.collapsed.get() =>
                        places.iter().copied().find(|hit| hit.action == Action::TabMenu(index)).unwrap_or(current),
                    _ => current,
                };
                self.press_ribbon_place(owner, place);
            }
            _ => {
                let Some(letter) = letter else { return };
                let wanted = if letter == 'F' {
                    Some(Action::FileMenu)
                } else if let Some(index) = TAB_KEYS.iter().position(|known| *known == letter) {
                    Some(Action::TabMenu(index))
                } else {
                    letter.to_digit(10).and_then(|number| (number as usize).checked_sub(1))
                        .and_then(|index| self.chrome.context_tabs.borrow().get(index).copied()).map(Action::Tab)
                };
                if let Some(place) = wanted.and_then(|wanted| places.iter().copied().find(|hit| hit.action == wanted)) {
                    self.press_ribbon_place(owner, place);
                }
            }
        }
    }

    /// The nearest place in a direction. Left and right stay in their row (the tabs, the ribbon or
    /// the format bar) and go round at its end; up and down also cross from one to the other.
    fn move_ribbon_focus(&self, places: &[Hit], current: Hit, (across, down): (i32, i32)) {
        let ribbon_top = hangul_chrome::TITLE_ROW + hangul_chrome::MENU_ROW;
        let band = |rect: ChromeRect| {
            if rect.top < ribbon_top { 0 } else if !self.ribbon_collapsed() && rect.top < ribbon_top + hangul_chrome::RIBBON { 1 } else { 2 }
        };
        let middle = |rect: ChromeRect| ((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0);
        let (from, at) = (current.rect, middle(current.rect));
        let distance = |rect: ChromeRect| -> Option<f32> {
            let to = middle(rect);
            if across != 0 {
                let gap = if across > 0 { rect.left - from.right } else { from.left - rect.right };
                (band(rect) == band(from) && gap > -1.5).then_some(gap.max(0.0) + (to.1 - at.1).abs() * 2.0)
            } else {
                let gap = if down > 0 { rect.top - from.bottom } else { from.top - rect.bottom };
                (gap > -1.5).then_some(gap.max(0.0) * 4.0 + (to.0 - at.0).abs())
            }
        };
        let near = |one: &(f32, ChromeRect), other: &(f32, ChromeRect)| one.0.total_cmp(&other.0);
        let next = places.iter().filter(|hit| hit.rect != from)
            .filter_map(|hit| distance(hit.rect).map(|gap| (gap, hit.rect))).min_by(near).map(|(_, rect)| rect)
            .or_else(|| {
                // Round to the other end of the row.
                if across == 0 {
                    return None;
                }
                places.iter().filter(|hit| band(hit.rect) == band(from))
                    .map(|hit| (if across > 0 { hit.rect.left } else { -hit.rect.right } + (middle(hit.rect).1 - at.1).abs(), hit.rect))
                    .min_by(near).map(|(_, rect)| rect)
            });
        if let Some(next) = next {
            self.chrome.key_focus.set(Some(next));
            self.repaint_ribbon();
        }
    }

    /// Enter on a place. Another tab's commands come up with the keyboard still on the tab.
    fn press_ribbon_place(&self, owner: HWND, place: Hit) {
        if let Action::Tab(index) = place.action {
            self.activate_tab(index);
            if self.chrome.collapsed.replace(false) {
                self.layout_chat_pane(owner);
            }
            self.chrome.key_focus.set(Some(place.rect));
            return self.repaint_ribbon();
        }
        self.end_ribbon_keys();
        if let Some(handles) = self.chrome.windows.get() {
            self.run_chrome_hit(owner, handles[Part::Top.index()], place, (place.rect.top + place.rect.bottom) / 2.0);
        }
    }
}
