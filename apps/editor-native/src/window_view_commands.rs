//! The commands of 보기 and 도구 that change the window rather than the document: 쪽 배열, 화면 잠금, the
//! bars around the document, 작업 창, 한자 발음 표시 설정, 글자판 자동 변경 and 추가 기능 설정; and the check every
//! menu command passes first.

use super::*;
use super::window_task_panes::PaneKind;
use crate::page_arrangement::{Arrangement, arrangement};
use crate::view_layout::{self, Bar};

thread_local! {
    /// The panes that are open, for the check marks of menus built without the window; the last
    /// is whether they are at the left.
    static OPEN_PANES: Cell<[bool; 9]> = const { Cell::new([false; 9]) };
}

const PANE_COMMANDS: [(MenuCommand, PaneKind); 8] = [
    (MenuCommand::PaneOutline, PaneKind::Outline), (MenuCommand::PanePages, PaneKind::Pages), (MenuCommand::PaneClipboard, PaneKind::Clipboard),
    (MenuCommand::PaneStyles, PaneKind::Styles), (MenuCommand::PaneBookmarks, PaneKind::Bookmarks), (MenuCommand::PaneObjects, PaneKind::Objects),
    (MenuCommand::PaneQuickRun, PaneKind::QuickRun), (MenuCommand::PaneDictionary, PaneKind::Dictionary),
];

const BAR_COMMANDS: [(MenuCommand, Bar); 4] = [
    (MenuCommand::ToggleHorizontalScrollBar, Bar::HorizontalScroll), (MenuCommand::ToggleVerticalScrollBar, Bar::VerticalScroll),
    (MenuCommand::ToggleHorizontalRuler, Bar::HorizontalRuler), (MenuCommand::ToggleVerticalRuler, Bar::VerticalRuler),
];

/// Whether a menu shows `command` checked.
pub(super) fn checked(command: MenuCommand) -> bool {
    if let Some(index) = PANE_COMMANDS.iter().position(|(pane, _)| *pane == command) {
        return OPEN_PANES.get()[index];
    }
    if let Some((_, bar)) = BAR_COMMANDS.iter().find(|(listed, _)| *listed == command) {
        return view_layout::shown(*bar);
    }
    match command {
        MenuCommand::PaneSide => OPEN_PANES.get()[8],
        MenuCommand::ZoomLock => view_layout::zoom_locked(),
        MenuCommand::PagesAuto => arrangement() == Arrangement::Auto,
        MenuCommand::PagesSingle => arrangement() == Arrangement::Single,
        MenuCommand::PagesTwo => arrangement() == Arrangement::Two,
        MenuCommand::PagesFacing => arrangement() == Arrangement::Facing,
        MenuCommand::PagesGrid => matches!(arrangement(), Arrangement::Grid { .. }),
        MenuCommand::SplitNone => crate::render::split().mode == 0,
        MenuCommand::SplitHorizontal => crate::render::split().mode == 1,
        MenuCommand::SplitVertical => crate::render::split().mode == 2,
        MenuCommand::SplitBoth => crate::render::split().mode == 3,
        MenuCommand::ToggleHanjaReading => crate::hangul_chrome::view_flag("한자 발음 표시"),
        MenuCommand::ToggleBasicToolbar => crate::customize::bar_shown(crate::customize::BASIC),
        MenuCommand::ToggleFormatToolbar => crate::customize::bar_shown(crate::customize::FORMAT),
        MenuCommand::ToggleUserToolbar => crate::customize::bar_shown(2),
        MenuCommand::ToggleAutoKeyboard => crate::keyboard_mistype::enabled(),
        _ => false,
    }
}

impl WindowState {
    /// Runs before every menu command, whatever it came from: keeps it for 빠른 실행, and answers for a
    /// part that is off or a zoom that is locked. True when nothing more is to be done.
    pub(super) fn view_command_first(&self, hwnd: HWND, command: MenuCommand) -> bool {
        self.finish_own_keyboard(hwnd);
        if let Some(module) = crate::optional_modules::blocked_by(command) {
            self.set_notice(hwnd, format!("‘{}’은(는) 추가 기능 설정에서 꺼 두었습니다.", module.name));
            return true;
        }
        if view_layout::zoom_locked() && matches!(command,
            MenuCommand::ZoomIn | MenuCommand::ZoomOut | MenuCommand::FitPage | MenuCommand::FitWidth | MenuCommand::ActualSize)
        {
            self.set_notice(hwnd, "화면 잠금을 풀어야 확대 비율을 바꿀 수 있습니다.");
            return true;
        }
        self.note_recent_command(command);
        false
    }

    pub(super) fn run_view_command(&self, hwnd: HWND, command: MenuCommand) {
        if let Some((_, kind)) = PANE_COMMANDS.iter().find(|(pane, _)| *pane == command) {
            return self.toggle_task_pane(hwnd, *kind);
        }
        if let Some((_, bar)) = BAR_COMMANDS.iter().find(|(listed, _)| *listed == command) {
            return self.toggle_view_bar(hwnd, *bar);
        }
        match command {
            MenuCommand::PaneSide => self.switch_task_pane_side(hwnd),
            MenuCommand::ZoomLock => self.toggle_zoom_lock(hwnd),
            MenuCommand::PagesAuto => self.set_page_arrangement(hwnd, Arrangement::Auto),
            MenuCommand::PagesSingle => self.set_page_arrangement(hwnd, Arrangement::Single),
            MenuCommand::PagesTwo => self.set_page_arrangement(hwnd, Arrangement::Two),
            MenuCommand::PagesFacing => self.set_page_arrangement(hwnd, Arrangement::Facing),
            MenuCommand::PagesGrid => {
                // 여러 쪽 starts as three by two; the dialog takes other numbers.
                if !matches!(arrangement(), Arrangement::Grid { .. }) {
                    self.set_page_arrangement(hwnd, Arrangement::Grid { columns: 3, rows: 2 });
                }
                self.open_zoom_dialog(hwnd);
            }
            MenuCommand::NextSplitPane => self.next_split_pane(hwnd),
            MenuCommand::HanjaReadingSettings => {
                self.file_prompt.set(true);
                let changed = crate::hanja_reading::show(hwnd);
                self.end_file_prompt(hwnd);
                if changed && !crate::hangul_chrome::view_flag("한자 발음 표시") {
                    // Choosing how readings look shows them.
                    crate::hangul_chrome::toggle_view_flag("한자 발음 표시");
                }
                invalidate(hwnd);
            }
            MenuCommand::ToggleUserToolbar => {
                if crate::customize::setup().bars.len() > 2 {
                    self.toggle_tool_bar(hwnd, 2);
                } else {
                    self.set_notice(hwnd, "사용자 설정에서 새 도구 상자를 만드세요.");
                    self.customize_toolbars(hwnd);
                }
            }
            MenuCommand::ToggleAutoKeyboard => {
                let on = crate::keyboard_mistype::toggle();
                self.set_notice(hwnd, if on { "글자판 자동 변경을 켰습니다. 한/영을 잘못 두고 친 낱말을 바꿉니다." } else { "글자판 자동 변경을 껐습니다." });
            }
            MenuCommand::OptionalModules => {
                self.file_prompt.set(true);
                crate::optional_modules::show(hwnd);
                self.end_file_prompt(hwnd);
                self.refresh_chrome();
            }
            _ => {}
        }
    }

    /// Tells the menus which panes are open.
    pub(super) fn note_open_panes(&self) {
        let mut open = [false; 9];
        for (slot, (_, kind)) in open.iter_mut().zip(PANE_COMMANDS) {
            *slot = self.task_pane_open(kind);
        }
        open[8] = self.task_panes_left();
        OPEN_PANES.set(open);
    }
}
