use jueony_editor_native::view_preferences::{
    ViewPreferencesStore,
    recent_fonts::{LIMIT, RecentFonts},
    representative_fonts::RepresentativeFontSnapshot,
};

use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
};

use crate::preview::body_font_menu::{BodyFontChoice, choose_declaration};
use super::{HWND, MenuCommand, POINT, WindowState};

fn visible_font_popup_point(body: RECT, work_area: RECT, caret: Option<POINT>) -> Option<POINT> {
    let left = body.left.max(work_area.left);
    let top = body.top.max(work_area.top);
    let right = body.right.min(work_area.right);
    let bottom = body.bottom.min(work_area.bottom);
    if left >= right || top >= bottom {
        return None;
    }
    caret.filter(|point| (left..right).contains(&point.x) && (top..bottom).contains(&point.y))
        .or_else(|| Some(POINT { x: left.midpoint(right - 1), y: top.midpoint(bottom - 1) }))
}

impl WindowState {
    pub(super) fn body_font_popup_anchor(&self, hwnd: HWND) -> Option<POINT> {
        use crate::pointer::ClientPoint;

        let size = self.document_client_size(hwnd)?;
        let dpi = super::dpi(hwnd);
        let mut viewport = super::viewport_in_screen(hwnd, size, dpi, self.document_client_left(hwnd))?;
        let tabs = self.tab_height.get();
        viewport.top = viewport.top.checked_add(i32::try_from(tabs).ok()?)?;
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return None;
        }
        let preview = self.preview.borrow();
        let caret = preview.text_snapshot().ok()
            .and_then(|selection| preview.displayed_caret_at(selection.caret, true).ok())
            .filter(|caret| preview.page().is_some_and(|page| page.index == caret.page_index));
        let point = caret.and_then(|caret| ClientPoint::visible_page_point(
            (size.width, size.height.checked_sub(tabs)?), dpi, self.view.get(),
            preview.sheet(), (caret.x, caret.y),
        ));
        let caret = point.and_then(|point| Some(POINT {
            x: viewport.left.checked_add(point.x)?,
            y: viewport.top.checked_add(point.y)?,
        }));
        visible_font_popup_point(viewport, info.rcWork, caret)
    }

    pub(super) fn body_font_context_allows_edit(&self) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing() && self.active_document_allows_cell_edit()
    }

    pub(super) fn choose_body_font(&self, hwnd: HWND, command: MenuCommand) {
        let Some(language) = command.font_language() else { return };
        if !self.body_font_context_allows_edit() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_body_font_menu(language);
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "글꼴을 바꿀 한 문단의 본문 범위를 확인하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let Some(point) = self.body_font_popup_anchor(hwnd) else {
            return self.set_notice(hwnd, "글꼴 메뉴 위치를 확인할 수 없습니다.");
        };
        let recent = self.load_recent_fonts().unwrap_or_default();
        let representative = self.load_representative_fonts();
        self.file_prompt.set(true);
        let choice = captured.choose(hwnd, point.x, point.y, &recent);
        self.file_prompt.set(false);
        match choice {
            Ok(Some(BodyFontChoice::Declaration(id))) => self.run_formatting_edit(hwnd, scope, |preview| {
                match preview.apply_body_font_menu(captured, id) {
                    Ok(Some(font)) if self.view_profile.borrow().is_some() => {
                        if self.font_preferences_store().and_then(|store| Ok(store.record_recent_font(font)?)).is_err() {
                            preview.show_notice("글꼴은 적용했지만 최근 글꼴 기록을 저장할 수 없습니다.");
                        }
                    }
                    Err(_) => preview.show_notice("현재 선택 범위에 글꼴을 적용할 수 없습니다."),
                    Ok(_) => {}
                }
            }),
            Ok(Some(BodyFontChoice::SaveRepresentative)) => self.save_representative_fonts(hwnd, scope, captured, representative),
            Ok(Some(BodyFontChoice::ApplyRepresentative)) => self.run_formatting_edit(hwnd, scope, |preview| {
                let applied = representative.ok().flatten().is_some_and(|expected| {
                    self.load_representative_fonts().ok().flatten().is_some_and(|current| {
                        current == expected && preview.apply_representative_fonts(captured, &current).is_ok()
                    })
                });
                if !applied {
                    preview.show_notice("대표 글꼴을 적용할 수 없습니다. 선택과 문서 글꼴 또는 설정을 확인하세요.");
                }
            }),
            Ok(Some(BodyFontChoice::DisplayOptions)) => {
                self.choose_recent_font_display(hwnd, recent);
            }
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "글꼴 메뉴를 열 수 없습니다."),
        }
    }

    fn load_recent_fonts(&self) -> std::result::Result<RecentFonts, Box<dyn std::error::Error>> {
        crate::preference_session::recent_fonts(self.view_profile.borrow().as_ref())
    }

    /// 대표 글꼴 등록: the block's fonts become the representative fonts.
    fn save_representative_fonts(
        &self, hwnd: HWND, scope: super::window_paragraph_tabs::FormattingTarget, captured: crate::preview::body_font_menu::BodyFontMenu,
        representative: std::result::Result<Option<RepresentativeFontSnapshot>, Box<dyn std::error::Error>>,
    ) {
        self.run_formatting_edit(hwnd, scope, |preview| {
            // A saved choice no version can read is moved aside, bytes kept, so the new one can be saved.
            let expected = match representative {
                Ok(expected) => Some(expected),
                Err(_) => self.font_preferences_store().ok()
                    .and_then(|store| store.set_aside_damaged_representative_fonts().ok().flatten())
                    .map(|_| None),
            };
            let committed = expected.is_some_and(|expected| {
                let Ok((fonts, confirmed_ttf)) = preview.capture_representative_fonts(&captured) else { return false };
                self.font_preferences_store()
                    .is_ok_and(|store| store.save_verified_representative_fonts(expected.as_ref(), fonts, confirmed_ttf).is_ok())
            });
            preview.show_notice(if committed {
                "선택의 대표 글꼴을 저장했습니다."
            } else {
                "대표 글꼴을 저장할 수 없습니다. 선택과 설정을 확인하고 다시 시도하세요."
            });
        });
    }

    /// 환경 설정's 대표 글꼴 등록하기: the fonts of the block in the document become the
    /// representative fonts.
    pub(super) fn register_representative_fonts(&self, hwnd: HWND) {
        if !self.body_font_context_allows_edit() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let captured = self.preview.borrow().capture_body_font_menu(0);
        let Ok(captured) = captured else {
            return self.set_notice(hwnd, "대표 글꼴로 등록할 글자를 한 문단 안에서 블록으로 선택하세요.");
        };
        let Some(scope) = self.capture_formatting_target(hwnd) else { return };
        let representative = self.load_representative_fonts();
        self.save_representative_fonts(hwnd, scope, captured, representative);
    }

    fn load_representative_fonts(&self) -> std::result::Result<Option<RepresentativeFontSnapshot>, Box<dyn std::error::Error>> {
        crate::preference_session::representative_fonts(self.view_profile.borrow().as_ref())
    }

    fn font_preferences_store(&self) -> std::result::Result<ViewPreferencesStore, Box<dyn std::error::Error>> {
        let profile = self.view_profile.borrow();
        let profile = profile.as_ref().ok_or(crate::profile_directory::ProfileError::InvalidDirectory)?;
        crate::preference_session::ensure(profile)
    }

    fn choose_recent_font_display(&self, hwnd: HWND, recent: RecentFonts) {
        // The declaration popup pumps resize and DPI messages before it returns.
        let Some(point) = self.body_font_popup_anchor(hwnd) else {
            return self.set_notice(hwnd, "글꼴 메뉴 위치를 확인할 수 없습니다.");
        };
        let options: Vec<_> = std::iter::once((0u16, "숨기기".to_owned()))
            .chain((1..=LIMIT).map(|count| (u16::from(count), format!("{count}개 표시"))))
            .collect();
        self.file_prompt.set(true);
        let current = if recent.shown { u16::from(recent.count) } else { 0 };
        let choice = choose_declaration(hwnd, point.x, point.y, &options, Some(current));
        self.file_prompt.set(false);
        let result = match choice {
            Ok(Some(count)) => self.font_preferences_store()
                .and_then(|store| Ok(store.set_recent_font_display((count != 0).then_some(count as u8))?)),
            Ok(None) => return,
            Err(error) => Err(error.into()),
        };
        if result.is_err() {
            self.set_notice(hwnd, "최근 글꼴 표시 옵션을 저장할 수 없습니다.");
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) mod tests {
    use std::cell::Cell;

    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextPosition, TextRange};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP, VK_Y, VK_Z},
            WindowsAndMessaging::{
                EndMenu, GetMenuItemCount, GetMenuItemID, GetSubMenu, GetWindowLongPtrW, GWLP_USERDATA, KillTimer, PostMessageW,
                SW_SHOWNOACTIVATE, SendMessageW, SetTimer, ShowWindow, WM_CHAR, WM_COMMAND, WM_KEYDOWN,
            },
        },
    };

    use super::*;
    use crate::window::{Window, on_test_desktop, window_tabs_test::shortcut};

    const TIMER: usize = 871;
    #[derive(Clone, Copy)]
    enum PopupInput {
        Mnemonic(u8),
        Last,
        /// The item with this command ID, found in the open menu by ID rather than by position.
        Command(u32),
    }

    thread_local! {
        static ACTION: Cell<u8> = const { Cell::new(0) };
        static INPUT: Cell<Option<PopupInput>> = const { Cell::new(None) };
        static OPTION_KEY: Cell<Option<u8>> = const { Cell::new(None) };
        static BEFORE_KEY: Cell<Option<fn(HWND)>> = const { Cell::new(None) };
        static FORMAT_CHANGE: std::cell::RefCell<Option<(&'static str, std::path::PathBuf)>> = const { std::cell::RefCell::new(None) };
        static OPTIONS_RESIZE: Cell<Option<u32>> = const { Cell::new(None) };
        static OPTIONS_FRESH_ANCHOR: Cell<Option<POINT>> = const { Cell::new(None) };
        /// Ticks spent looking for the open menu or its command item.
        static POPUP_ATTEMPTS: Cell<u8> = const { Cell::new(0) };
        /// Why a command item could not be chosen, reported once the menu has closed.
        static POPUP_FAILURE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
        /// Whether the menu a popup driver waits for has been seen open.
        static MENU_SEEN: Cell<bool> = const { Cell::new(false) };
        /// Ticks a dialog has stood where a popup driver expected its menu.
        static DIALOG_TICKS: Cell<u8> = const { Cell::new(0) };
        /// What [`choose_in_style_dialog`] does once 스타일 is open, and its callback before that.
        static STYLE_PICK: Cell<Option<(StylePick, Option<fn(HWND)>)>> = const { Cell::new(None) };
        static STYLE_SEEN: std::cell::RefCell<Option<StyleDialogSeen>> = const { std::cell::RefCell::new(None) };
        static STYLE_TICKS: Cell<u8> = const { Cell::new(0) };
        static STYLE_FAILURE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    }

    /// Ticks (100 ms each) a driver waits for its menu or dialog before it fails the test.
    const OPEN_TICKS: u8 = 30;

    /// The visible top-level windows of `class` (`#32768` menus, `#32770` dialogs) on `owner`'s
    /// thread, topmost first, with their titles.
    fn thread_windows(owner: HWND, class: windows::core::PCWSTR) -> Vec<(HWND, String)> {
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};
        let thread = unsafe { GetWindowThreadProcessId(owner, None) };
        let mut found = Vec::new();
        let mut after = None;
        while let Ok(window) = unsafe { FindWindowExW(None, after, class, windows::core::PCWSTR::null()) } {
            after = Some(window);
            if unsafe { GetWindowThreadProcessId(window, None) } != thread || !unsafe { IsWindowVisible(window) }.as_bool() {
                continue;
            }
            let mut units = [0u16; 256];
            let count = unsafe { GetWindowTextW(window, &mut units) }.max(0) as usize;
            found.push((window, String::from_utf16_lossy(&units[..count])));
        }
        found
    }

    /// How [`choose_in_style_dialog`] answers 스타일.
    #[derive(Clone, Copy, Debug)]
    pub(in crate::window) enum StylePick {
        /// 취소: nothing is applied.
        Cancel,
        /// Chooses this row of 스타일 목록 and presses 설정.
        Row(usize),
        /// Chooses the last row of 스타일 목록 and presses 설정.
        Last,
    }

    /// What [`choose_in_style_dialog`] read from 스타일 before answering it.
    #[derive(Clone, Debug, Default)]
    pub(in crate::window) struct StyleDialogSeen {
        /// 스타일 목록's rows: the style names, without the 단축키 column.
        pub(in crate::window) rows: Vec<String>,
        /// The row 스타일 opened on.
        pub(in crate::window) selected: Option<usize>,
        /// 현재 커서 위치 스타일, as the dialog shows it (": 이름").
        pub(in crate::window) current: String,
        /// The dialog's screen rectangle.
        pub(in crate::window) rect: RECT,
        /// Whether the window held its file prompt (modal) state while 스타일 was open.
        pub(in crate::window) modal: bool,
    }

    unsafe extern "system" fn answer_style_list(owner: HWND, _: u32, timer: usize, _: u32) {
        use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindowRect, IDCANCEL, IDOK};
        const LB_GETTEXT: u32 = 0x0189;
        const LB_GETTEXTLEN: u32 = 0x018A;
        const LB_GETCOUNT: u32 = 0x018B;
        const LB_GETCURSEL: u32 = 0x0188;
        const LB_SETCURSEL: u32 = 0x0186;
        const LBN_SELCHANGE: usize = 1;
        const STYLES: i32 = 1500;
        const CURRENT: i32 = 1509;
        let dialog = thread_windows(owner, windows::core::w!("#32770")).into_iter()
            .find(|(_, title)| title == "스타일").map(|(window, _)| window);
        let Some(dialog) = dialog else {
            let menus = thread_windows(owner, windows::core::w!("#32768"));
            let ticks = STYLE_TICKS.replace(STYLE_TICKS.get() + 1);
            if !menus.is_empty() || ticks >= OPEN_TICKS {
                STYLE_FAILURE.set(Some(if menus.is_empty() {
                    format!("스타일 did not open within {} ms", u32::from(OPEN_TICKS) * 100)
                } else {
                    "a context menu opened instead of 스타일".to_owned()
                }));
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    let _ = EndMenu();
                }
            }
            return;
        };
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let Some((pick, before)) = STYLE_PICK.take() else { return };
        let mut seen = StyleDialogSeen::default();
        let list = unsafe { GetDlgItem(Some(dialog), STYLES) }.ok();
        if let Some(list) = list {
            let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0.max(0) as usize;
            for row in 0..count {
                let length = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(row)), None) }.0.max(0) as usize;
                let mut units = vec![0u16; length + 1];
                let copied = unsafe {
                    SendMessageW(list, LB_GETTEXT, Some(WPARAM(row)), Some(LPARAM(units.as_mut_ptr() as isize)))
                }.0.max(0) as usize;
                let text = String::from_utf16_lossy(&units[..copied.min(length)]);
                seen.rows.push(text.split('\t').next().unwrap_or_default().to_owned());
            }
            let selected = unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0;
            seen.selected = usize::try_from(selected).ok();
        }
        let mut units = [0u16; 256];
        let length = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDlgItemTextW(dialog, CURRENT, &mut units) };
        seen.current = String::from_utf16_lossy(&units[..length as usize]);
        let _ = unsafe { GetWindowRect(dialog, &mut seen.rect) };
        seen.modal = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }
            .is_some_and(|state| state.file_prompt.get());
        let rows = seen.rows.len();
        STYLE_SEEN.set(Some(seen));
        if let Some(before) = before {
            before(owner);
        }
        let row = match pick {
            StylePick::Cancel => None,
            StylePick::Row(row) => Some(row),
            StylePick::Last => rows.checked_sub(1),
        };
        unsafe {
            match (row, list) {
                (Some(row), Some(list)) if row < rows => {
                    SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None);
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(STYLES as usize | LBN_SELCHANGE << 16)),
                        Some(LPARAM(list.0 as isize)));
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
                }
                (None, _) => {
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None);
                }
                _ => {
                    STYLE_FAILURE.set(Some(format!("{pick:?} is not a row of 스타일's {rows} styles")));
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None);
                }
            }
        }
    }

    /// Runs 문단 스타일 적용 (F6), which opens Hangul's 스타일 dialog, and answers it with `pick`
    /// after calling `before`. Fails, instead of waiting, when 스타일 does not open.
    pub(in crate::window) fn choose_in_style_dialog(
        hwnd: HWND, pick: StylePick, before: Option<fn(HWND)>,
    ) -> StyleDialogSeen {
        STYLE_PICK.set(Some((pick, before)));
        STYLE_SEEN.set(None);
        STYLE_TICKS.set(0);
        STYLE_FAILURE.set(None);
        assert_ne!(unsafe { SetTimer(Some(hwnd), STYLE_TIMER, 100, Some(answer_style_list)) }, 0);
        send_command(hwnd, MenuCommand::ParagraphStyle);
        let _ = unsafe { KillTimer(Some(hwnd), STYLE_TIMER) };
        STYLE_PICK.set(None);
        if let Some(failure) = STYLE_FAILURE.take() {
            panic!("스타일 not answered: {failure}");
        }
        STYLE_SEEN.take().unwrap_or_else(|| panic!("스타일 did not open: {:?}",
            unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }
                .and_then(|state| state.preview.borrow().notice().map(str::to_owned))))
    }

    const STYLE_TIMER: usize = 0x957;

    /// The Down presses that move the open context menu of `owner`'s thread to the item with
    /// command `id`, from the item it highlights now or from no highlight.
    fn command_presses(owner: HWND, id: u32) -> std::result::Result<usize, String> {
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowExW, GetMenuState, GetWindowThreadProcessId, HMENU, IsWindowVisible, MF_BYPOSITION,
        };
        const MN_GETHMENU: u32 = 0x01E1;
        const HILITE: u32 = 0x80;
        let thread = unsafe { GetWindowThreadProcessId(owner, None) };
        let mut after = None;
        while let Ok(window) = unsafe {
            FindWindowExW(None, after, windows::core::w!("#32768"), windows::core::PCWSTR::null())
        } {
            after = Some(window);
            if unsafe { GetWindowThreadProcessId(window, None) } != thread || !unsafe { IsWindowVisible(window) }.as_bool() {
                continue;
            }
            let menu = HMENU(unsafe { SendMessageW(window, MN_GETHMENU, None, None) }.0 as *mut std::ffi::c_void);
            if menu.0.is_null() {
                continue;
            }
            let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0);
            let items: Vec<u32> = (0..count).map(|position| unsafe { GetMenuItemID(menu, position) }).collect();
            let Some(target) = items.iter().position(|&item| item == id) else {
                return Err(format!("the open context menu has no item {id}; its item IDs are {items:?}"));
            };
            let highlighted = (0..count).map(|position| position as usize).find(|&position| {
                (unsafe { GetMenuState(menu, position as u32, MF_BYPOSITION) } & HILITE) != 0
            });
            // Down from no highlight selects the first item; from a highlight it moves one item and wraps.
            return Ok(match highlighted {
                Some(current) => (target + items.len() - current) % items.len(),
                None => target + 1,
            });
        }
        Err("no open context menu on the editor thread".to_owned())
    }

    unsafe extern "system" fn drive_popup(hwnd: HWND, _: u32, timer: usize, _: u32) {
        // Until the menu shows, a dialog of this thread means the command opened a dialog instead
        // (문단 스타일 적용 opens 스타일 since 12-06). Nothing here answers it, so close it and fail
        // rather than wait in its modal loop forever.
        if !MENU_SEEN.get() {
            if !thread_windows(hwnd, windows::core::w!("#32768")).is_empty() {
                MENU_SEEN.set(true);
            } else {
                let dialogs = thread_windows(hwnd, windows::core::w!("#32770"));
                if !dialogs.is_empty() {
                    if DIALOG_TICKS.replace(DIALOG_TICKS.get() + 1) < OPEN_TICKS {
                        return;
                    }
                    let titles: Vec<_> = dialogs.iter().map(|(_, title)| title.as_str()).collect();
                    POPUP_FAILURE.set(Some(format!("dialogs {titles:?} opened instead of a context menu; cancelled them")));
                    unsafe {
                        let _ = KillTimer(Some(hwnd), timer);
                        for (dialog, _) in &dialogs {
                            let _ = PostMessageW(Some(*dialog), WM_COMMAND, WPARAM(2), LPARAM(0));
                        }
                    }
                    return;
                }
            }
        }
        match ACTION.with(|action| action.replace(action.get() + 1)) {
            1 => {
                if let Some(callback) = BEFORE_KEY.with(Cell::take) {
                    callback(hwnd);
                }
                match INPUT.with(Cell::get) {
                    Some(PopupInput::Mnemonic(key)) => unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_CHAR, WPARAM(usize::from(key)), LPARAM(1));
                    },
                    Some(PopupInput::Last) => unsafe {
                        for key in [VK_UP, VK_RETURN] {
                            let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(usize::from(key.0)), LPARAM(1));
                        }
                    },
                    Some(PopupInput::Command(id)) => match command_presses(hwnd, id) {
                        Ok(downs) => unsafe {
                            for key in std::iter::repeat_n(VK_DOWN, downs).chain([VK_RETURN]) {
                                let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(usize::from(key.0)), LPARAM(1));
                            }
                        },
                        Err(reason) => {
                            if POPUP_ATTEMPTS.replace(POPUP_ATTEMPTS.get() + 1) < 10 {
                                // Look again on the next tick; the menu may not be shown yet.
                                ACTION.set(1);
                            } else {
                                POPUP_FAILURE.set(Some(reason));
                            }
                        }
                    },
                    None => {}
                }
            }
            2 if OPTION_KEY.with(Cell::get).is_some() => {
                if let Some(key) = OPTION_KEY.with(Cell::take) {
                    unsafe { let _ = PostMessageW(Some(hwnd), WM_CHAR, WPARAM(usize::from(key)), LPARAM(1)); }
                }
            }
            _ => unsafe {
                let _ = KillTimer(Some(hwnd), timer);
                let _ = EndMenu();
            },
        }
    }

    pub(in crate::window) fn send_command(hwnd: HWND, command: MenuCommand) {
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
    }

    pub(in crate::window) fn operate_popup(hwnd: HWND, command: MenuCommand, key: Option<u8>) {
        operate_popup_with(hwnd, command, key, None);
    }

    pub(in crate::window) fn operate_popup_with(
        hwnd: HWND, command: MenuCommand, key: Option<u8>, before_key: Option<fn(HWND)>,
    ) {
        drive_popup_with(hwnd, key.map(PopupInput::Mnemonic), before_key, || send_command(hwnd, command));
    }

    pub(in crate::window) fn choose_last_popup_entry(
        hwnd: HWND, command: MenuCommand, before_key: Option<fn(HWND)>,
    ) {
        drive_popup_with(hwnd, Some(PopupInput::Last), before_key, || send_command(hwnd, command));
    }

    pub(in crate::window) fn drive_single_item_popup(
        hwnd: HWND, select: bool, before_key: Option<fn(HWND)>, trigger: impl FnOnce(),
    ) {
        drive_popup_with(hwnd, select.then_some(PopupInput::Last), before_key, trigger);
    }

    /// Opens a context menu through `trigger` and chooses the item with `command`, found by its
    /// ID. Object menus add change or delete items for a selected, editable object, so neither
    /// the first nor the last position names the property item reliably.
    pub(in crate::window) fn choose_popup_command(
        hwnd: HWND, command: MenuCommand, before_key: Option<fn(HWND)>, trigger: impl FnOnce(),
    ) {
        drive_popup_with(hwnd, Some(PopupInput::Command(command as u32)), before_key, trigger);
    }

    fn drive_popup_with(
        hwnd: HWND, input: Option<PopupInput>, before_key: Option<fn(HWND)>, trigger: impl FnOnce(),
    ) {
        INPUT.with(|value| value.set(input));
        BEFORE_KEY.with(|callback| callback.set(before_key));
        let start = if input.is_some() { 1 } else { 3 };
        ACTION.with(|action| action.set(start));
        POPUP_ATTEMPTS.set(0);
        POPUP_FAILURE.set(None);
        MENU_SEEN.set(false);
        DIALOG_TICKS.set(0);
        assert_ne!(unsafe { SetTimer(Some(hwnd), TIMER, 100, Some(drive_popup)) }, 0);
        trigger();
        let _ = unsafe { KillTimer(Some(hwnd), TIMER) };
        BEFORE_KEY.with(Cell::take);
        if let Some(failure) = POPUP_FAILURE.take() {
            panic!("context menu command not chosen: {failure}");
        }
        assert!(ACTION.with(Cell::get) > start, "popup timer ran: {:?}",
            unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }
                .and_then(|state| state.preview.borrow().notice().map(str::to_owned)));
    }

    fn assert_font_popup_blocked(hwnd: HWND, command: MenuCommand) {
        MENU_SEEN.set(true);
        ACTION.set(3);
        assert_ne!(unsafe { SetTimer(Some(hwnd), TIMER, 100, Some(drive_popup)) }, 0);
        send_command(hwnd, command);
        let _ = unsafe { KillTimer(Some(hwnd), TIMER) };
        assert_eq!(ACTION.get(), 3, "unavailable font command opened the popup");
    }

    fn change_formatting_source_during_dialog(hwnd: HWND) {
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let (scenario, path) = FORMAT_CHANGE.take().unwrap();
        let owner = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        match scenario {
            "external-edit" => std::fs::write(path, b"external synthetic edit").unwrap(),
            "same-bytes" => {
                let previous = path.with_extension("displaced");
                std::fs::rename(&path, &previous).unwrap();
                std::fs::copy(previous, path).unwrap();
            }
            "tab" => assert!(owner.create_document_tab(hwnd, None)),
            "new-binding" => owner.preview.borrow_mut().save_new_file(path).unwrap(),
            "workspace" => {
                let mut store = WorkspaceStore::open(&path).unwrap();
                let name = format!("합성 변경 업무 {}", store.state().revision());
                store.apply(WorkspaceCommand::CreateWorkspace { name: &name }).unwrap();
            }
            _ => unreachable!(),
        }
    }

    fn resize_during_font_declarations(hwnd: HWND) {
        use windows::Win32::{
            Foundation::RECT,
            UI::WindowsAndMessaging::{GetWindowRect, WM_DPICHANGED},
        };
        let Some(dpi) = OPTIONS_RESIZE.take() else { return };
        let Some(state) = (unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }) else {
            return;
        };
        let mut current = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut current) }.is_err() {
            return;
        }
        let frame = RECT {
            left: current.left + 120, top: current.top + 32,
            right: current.left + 680, bottom: current.top + 492,
        };
        crate::window::TEST_WINDOW_DPI.set(Some((hwnd, dpi)));
        unsafe {
            SendMessageW(hwnd, WM_DPICHANGED, Some(WPARAM((dpi | dpi << 16) as usize)),
                Some(LPARAM(&frame as *const RECT as isize)));
        }
        OPTIONS_FRESH_ANCHOR.set(state.body_font_popup_anchor(hwnd));
    }

    #[test]
    fn n023_recent_font_options_reanchor_after_resize_during_declarations() {
        use crate::preview::body_font_menu::DECLARATION_POPUP_ANCHOR;
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{GetWindowRect, WM_DPICHANGED}};

        super::super::window_tabs_test::on_worker_desktop(
            "n023_recent_font_options_reanchor_after_resize_during_declarations",
            || {
                let root = tempfile::tempdir().unwrap();
                let window = Window::create().unwrap();
                let (state, hwnd) = (&window.state, window.hwnd);
                state.enable_document_tabs(hwnd).unwrap();
                let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
                state.load_view_profile(profile);
                unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
                let mut editor = jueony_editor_native::open();
                let paragraph = Paragraph { section: 0, index: 0 };
                let blank = editor.create_document().unwrap();
                let source = editor.replace_text(ReplaceText {
                    version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "본문 AB",
                }).unwrap();
                let mut original_frame = RECT::default();
                unsafe { GetWindowRect(hwnd, &mut original_frame).unwrap(); }
                for (format, ext, start_dpi, next_dpi) in [
                    (DocumentFormat::Hwp, "hwp", 144u32, 125u32),
                    (DocumentFormat::Hwpx, "hwpx", 192u32, 96u32),
                ] {
                    let bytes = editor.encode_document(source, format).unwrap();
                    let path = root.path().join(format!("source.{ext}"));
                    std::fs::write(&path, &bytes).unwrap();
                    assert!(state.create_document_tab(hwnd, Some(path.clone())));
                    let window_dpi = crate::window::window_test_state::test_window_dpi(Some((hwnd, start_dpi)));
                    unsafe {
                        SendMessageW(hwnd, WM_DPICHANGED, Some(WPARAM((start_dpi | start_dpi << 16) as usize)),
                            Some(LPARAM(&original_frame as *const RECT as isize)));
                    }
                    window.draw_initial_frame().unwrap();
                    shortcut(state, hwnd, VK_RIGHT.0, false, true);
                    assert!(state.preview.borrow().capture_body_font_menu(1).is_ok());
                    let version = state.preview.borrow().document_version();
                    let target = state.preview.borrow().body_formatting_target();
                    let tab = state.active_document_tab();
                    let old = state.body_font_popup_anchor(hwnd).unwrap();
                    DECLARATION_POPUP_ANCHOR.take();
                    OPTIONS_FRESH_ANCHOR.take();
                    OPTIONS_RESIZE.set(Some(next_dpi));
                    OPTION_KEY.set(None);
                    choose_last_popup_entry(hwnd, MenuCommand::FontLatin, Some(resize_during_font_declarations));
                    let fresh = OPTIONS_FRESH_ANCHOR.take().expect("declaration popup did not process the DPI change");
                    let current = state.body_font_popup_anchor(hwnd).unwrap();
                    let mut narrowed = RECT::default();
                    unsafe { GetWindowRect(hwnd, &mut narrowed).unwrap(); }
                    assert_eq!((narrowed.right - narrowed.left, crate::window::dpi(hwnd)), (560, next_dpi));
                    drop(window_dpi);
                    assert_eq!((fresh.x, fresh.y), (current.x, current.y), "{ext}: current geometry");
                    assert_ne!((old.x, old.y), (fresh.x, fresh.y), "{ext}: stale and current anchors");
                    assert_eq!(DECLARATION_POPUP_ANCHOR.take(), Some((hwnd, fresh.x, fresh.y)), "{ext}");
                    assert_eq!(state.active_document_tab(), tab);
                    assert_eq!(state.preview.borrow().document_version(), version);
                    assert!(state.preview.borrow().matches_body_formatting_target(&target));
                    assert!(!state.preview.borrow().has_unsaved_changes());
                    assert_eq!(std::fs::read(path).unwrap(), bytes);
                }
            },
        );
    }

    #[test]
    fn n023_narrow_font_options_and_declarations_accept_keyboard_input_in_both_formats() {
        let body = RECT { left: -120, top: 90, right: 200, bottom: 380 };
        let area = RECT { left: 0, top: 0, right: 240, bottom: 200 };
        let hidden = POINT { x: -20, y: 240 };
        let visible = POINT { x: 23, y: 120 };
        let fallback = visible_font_popup_point(body, area, Some(hidden)).unwrap();
        assert!((0..200).contains(&fallback.x) && (90..200).contains(&fallback.y));
        let retained = visible_font_popup_point(body, area, Some(visible)).unwrap();
        assert_eq!((retained.x, retained.y), (visible.x, visible.y));
        assert!(visible_font_popup_point(RECT { top: 200, ..body }, area, None).is_none());
        use crate::preview::body_font_menu::DECLARATION_POPUP_ANCHOR;
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
        use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{
            GetMenuState, GetWindowRect, MF_BYPOSITION, MF_GRAYED, WM_DPICHANGED, WM_INITMENUPOPUP,
        }};

        super::super::window_tabs_test::on_worker_desktop(
            "n023_narrow_font_options_and_declarations_accept_keyboard_input_in_both_formats",
            || {
                let scratch = tempfile::tempdir().unwrap();
                let test_profile = crate::window::window_test_state::test_profile(Some(scratch.path().to_owned()));
                let profile = ProfileDirectory::from_local_app_data(
                    scratch.path(), ProfileArea::ViewPreferences,
                ).unwrap();
                let work_root = scratch.path().join("work");
                std::fs::create_dir(&work_root).unwrap();
                let workspaces_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
                let mut workspaces = WorkspaceStore::open(&workspaces_path).unwrap();
                workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "글꼴 메뉴 검수" }).unwrap();
                let workspace = workspaces.state().active_workspace().unwrap();
                workspaces.set_work_root(workspace, Some(&work_root)).unwrap();
                let work_root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
                let protector = WorkspaceMutations::for_workspace(work_root, &workspaces_path, workspace).unwrap();
                let window = Window::create().unwrap();
                let (state, hwnd) = (&window.state, window.hwnd);
                state.enable_document_tabs(hwnd).unwrap();
                state.load_view_profile(profile.clone());
                unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
                let mut original_frame = RECT::default();
                unsafe { GetWindowRect(hwnd, &mut original_frame).unwrap(); }

                let mut editor = jueony_editor_native::open();
                let paragraph = Paragraph { section: 0, index: 0 };
                let at = |byte| TextPosition { paragraph, byte };
                let text = "앞A📝끝";
                let blank = editor.create_document().unwrap();
                let source = editor.replace_text(ReplaceText {
                    version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
                }).unwrap();
                let show_options = |key, before: Option<fn(HWND)>| {
                    OPTION_KEY.set(key);
                    choose_last_popup_entry(hwnd, MenuCommand::FontLatin, before);
                };
                let menu_state = || {
                    let edit = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
                    let position = unsafe { GetMenuItemCount(Some(edit)) } - 1;
                    let fonts = unsafe { GetSubMenu(edit, position) };
                    unsafe { SendMessageW(hwnd, WM_INITMENUPOPUP, Some(WPARAM(edit.0.addr())), None); }
                    let parent = unsafe { GetMenuState(edit, position as u32, MF_BYPOSITION) };
                    assert_ne!(parent, u32::MAX);
                    assert_eq!(unsafe { GetMenuItemCount(Some(fonts)) }, 7);
                    let leaves: [bool; 7] = std::array::from_fn(|position| {
                        let state = unsafe { GetMenuState(fonts, position as u32, MF_BYPOSITION) };
                        assert_ne!(state, u32::MAX);
                        state & MF_GRAYED.0 == 0
                    });
                    (parent & MF_GRAYED.0 == 0, leaves)
                };

                for (format, ext, start_dpi, next_dpi) in [
                    (DocumentFormat::Hwp, "hwp", 144u32, 125u32),
                    (DocumentFormat::Hwpx, "hwpx", 192u32, 96u32),
                ] {
                    let source_bytes = editor.encode_document(source, format).unwrap();
                    let mut inspection = jueony_editor_native::open();
                    let original = inspection.open_document(&source_bytes).unwrap();
                    let baseline = [0, 3, 4, 8].map(|byte| inspection.body_font_ids_at(original, at(byte)).unwrap());
                    let languages: [_; 7] = std::array::from_fn(|slot| inspection.font_declarations(original, slot).unwrap());
                    let (choice_index, (chosen, name)) = languages[1].iter().take(9).enumerate()
                        .find(|(_, (id, _))| *id != baseline[1][1]).expect("fixture has an alternate Latin declaration");
                    let key = b'1' + u8::try_from(choice_index).unwrap();
                    let path = work_root.directory().join(format!("typed-source.{ext}"));
                    std::fs::write(&path, &source_bytes).unwrap();
                    assert!(state.create_document_tab(hwnd, Some(path.clone())));
                    let start_frame = LPARAM(&original_frame as *const RECT as isize);
                    let window_dpi = crate::window::window_test_state::test_window_dpi(Some((hwnd, start_dpi)));
                    unsafe {
                        SendMessageW(hwnd, WM_DPICHANGED, Some(WPARAM((start_dpi | start_dpi << 16) as usize)), Some(start_frame));
                    }
                    window.draw_initial_frame().unwrap();
                    assert_eq!(menu_state(), (false, [false; 7]));
                    for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
                    for _ in 0..2 { shortcut(state, hwnd, VK_LEFT.0, false, true); }

                    let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
                    let selected = selection();
                    assert_eq!((selected.start, selected.end), (1, 4));
                    let version = state.preview.borrow().document_version();
                    let tab = state.active_document_tab();
                    assert_eq!(menu_state(), (true, [true; 7]));
                    state.file_prompt.set(true);
                    assert_eq!(menu_state(), (false, [false; 7]));
                    state.file_prompt.set(false);
                    protector.protect_directory(&FolderRelativePath::root(), true).unwrap();
                    assert_eq!(menu_state(), (false, [false; 7]));
                    assert_font_popup_blocked(hwnd, MenuCommand::FontLatin);
                    assert_eq!(state.preview.borrow().document_version(), version);
                    protector.protect_directory(&FolderRelativePath::root(), false).unwrap();
                    assert_eq!(menu_state(), (true, [true; 7]));
                    let initial = state.body_font_popup_anchor(hwnd).unwrap();
                    let store = state.font_preferences_store().unwrap();
                    store.set_recent_font_display(Some(LIMIT)).unwrap();
                    let preferences = profile.ensure().unwrap().join("recent-fonts.json");

                    DECLARATION_POPUP_ANCHOR.take();
                    OPTIONS_FRESH_ANCHOR.take();
                    OPTIONS_RESIZE.set(Some(next_dpi));
                    show_options(Some(b'3'), Some(resize_during_font_declarations));
                    let anchor = OPTIONS_FRESH_ANCHOR.take().expect("declaration popup did not process the DPI change");
                    let mut narrowed = RECT::default();
                    unsafe { GetWindowRect(hwnd, &mut narrowed).unwrap(); }
                    assert_eq!((narrowed.right - narrowed.left, crate::window::dpi(hwnd)), (560, next_dpi));
                    assert_ne!((initial.x, initial.y), (anchor.x, anchor.y));
                    assert_eq!(DECLARATION_POPUP_ANCHOR.take(), Some((hwnd, anchor.x, anchor.y)));
                    let two = store.load_recent_fonts().unwrap();
                    assert_eq!((two.shown, two.count), (true, 2));
                    show_options(Some(b'1'), None);
                    let hidden = store.load_recent_fonts().unwrap();
                    assert_eq!((hidden.shown, hidden.count), (false, 2));
                    let hidden_bytes = std::fs::read(&preferences).unwrap();
                    show_options(None, None);
                    assert_eq!(std::fs::read(&preferences).unwrap(), hidden_bytes);
                    assert_eq!(state.active_document_tab(), tab);
                    assert_eq!(selection(), selected);
                    assert_eq!(state.preview.borrow().document_version(), version);
                    assert!(!state.preview.borrow().has_unsaved_changes());

                    operate_popup(hwnd, MenuCommand::FontLatin, Some(key));
                    assert_eq!(state.preview.borrow().document_version().revision, version.revision + 1);
                    assert_eq!(selection(), selected);
                    assert_eq!(state.active_document_tab(), tab);
                    assert!(state.preview.borrow().has_unsaved_changes());
                    let recent = store.load_recent_fonts().unwrap();
                    assert_eq!((recent.shown, recent.count), (false, 2));
                    assert_eq!(recent.visible(1).count(), 0);
                    show_options(Some(b'3'), None);
                    let updated = store.load_recent_fonts().unwrap();
                    assert_eq!(updated.visible(1).next(), Some(name.as_str()));
                    assert_eq!(updated.visible(0).count(), 0);
                    assert_eq!(state.preview.borrow().document_version().revision, version.revision + 1);
                    shortcut(state, hwnd, VK_LEFT.0, false, true);
                    assert_eq!(menu_state(), (true, [false, true, false, false, false, false, false]));
                    shortcut(state, hwnd, VK_RIGHT.0, false, true);
                    assert_eq!(selection(), selected);
                    assert_eq!(menu_state(), (true, [true; 7]));

                    let copy = scratch.path().join(format!("typed-copy.{ext}"));
                    state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
                    let reopened = inspection.open_file(copy).unwrap();
                    assert_eq!(inspection.paragraph(reopened, paragraph), Ok(text));
                    for (slot, declarations) in languages.iter().enumerate() {
                        assert_eq!(&inspection.font_declarations(reopened, slot).unwrap(), declarations);
                    }
                    for (index, byte) in [0, 3, 4, 8].into_iter().enumerate() {
                        let mut expected = baseline[index];
                        if matches!(byte, 3 | 4) { expected[1] = *chosen; }
                        assert_eq!(inspection.body_font_ids_at(reopened, at(byte)), Ok(expected), "{ext}: byte {byte}");
                    }
                    assert_eq!(std::fs::read(&path).unwrap(), source_bytes);
                    drop(window_dpi);
                }
                drop(window);
                drop(test_profile);
            },
        );
    }

    #[test]
    fn g120_format_modal_checks_bound_source_and_scope() {
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use crate::window::window_tabs_test::drive_single_line_dialog;
        use crate::window::window_test_state::{
            form_save_request, override_cell, override_ref_cell, style_menu_anchor, test_profile, test_window_dpi,
            test_work_area,
        };
        use windows::Win32::Foundation::HANDLE;
        windows::core::link!("kernel32.dll" "system" fn GetCurrentProcess() -> HANDLE);
        windows::core::link!("user32.dll" "system" fn GetGuiResources(process: HANDLE, flags: u32) -> u32);

        /// This process's GDI and USER object counts. Each process may hold
        /// at most 10,000 of either, so objects leaked by earlier tests in
        /// the same binary can make later window creation fail.
        fn gui_objects() -> (u32, u32) {
            unsafe { (GetGuiResources(GetCurrentProcess(), 0), GetGuiResources(GetCurrentProcess(), 1)) }
        }

        /// On a panic, writes the last verified step and the object counts
        /// straight to stderr. Captured test output is printed only when the
        /// run ends, which a later hung test can prevent.
        struct FailureTrace {
            step: std::cell::RefCell<String>,
            start: (u32, u32),
        }
        impl Drop for FailureTrace {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    use std::io::Write as _;
                    let _ = writeln!(std::io::stderr(),
                        "G120 failed after {:?}; GDI and USER objects at start {:?}, now {:?}",
                        self.step.borrow(), self.start, gui_objects());
                }
            }
        }

        // Like the other tests in this module, G120 stays on the thread's own desktop. Switching
        // to the isolated desktop let threads that its font popups, keys and dialogs set going
        // attach to that desktop and outlive the worker, so its close failed with ERROR_BUSY.
        on_test_desktop("G120FormattingSource", |_| {
            let trace = FailureTrace { step: std::cell::RefCell::new("start".to_owned()), start: gui_objects() };
            let scratch = tempfile::tempdir().unwrap();
            // Every test hook this exercise reads starts from a known value
            // and is put back when the exercise ends or panics.
            let _hooks = [
                test_profile(Some(scratch.path().to_owned())),
                test_work_area(None),
                test_window_dpi(None),
                form_save_request(None),
                style_menu_anchor(None),
                override_cell(&ACTION, 0),
                override_cell(&INPUT, None),
                override_cell(&OPTION_KEY, None),
                override_cell(&BEFORE_KEY, None),
                override_ref_cell(&FORMAT_CHANGE, None),
                override_cell(&OPTIONS_RESIZE, None),
                override_cell(&OPTIONS_FRESH_ANCHOR, None),
            ];
            let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
            let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let window = Window::create().unwrap();
            let (hwnd, state) = (window.hwnd, &window.state);
            // A popup or dialog nothing answers fails G120 instead of hanging the binary.
            let _watchdog = crate::file_dialog::modal_test::ModalWatchdog::start(hwnd, String::new);
            state.load_view_profile(profile.clone());
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph, byte };
            let text = "앞한📝끝";
            let blank = editor.create_document().unwrap();
            let source = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();

            for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
                let original = editor.encode_document(source, format).unwrap();
                let baseline = editor.open_document(&original).unwrap();
                let fonts = editor.body_font_ids_at(baseline, at(3)).unwrap();
                let (font, name) = editor.font_declarations(baseline, 1).unwrap().remove(0);
                assert_ne!(font, fonts[1]);
                let old_tabs = editor.paragraph_tabs(baseline, paragraph).unwrap();
                for command in [MenuCommand::FontLatin, MenuCommand::ParagraphTabs] {
                    let font_menu = command == MenuCommand::FontLatin;
                    for scenario in ["external-edit", "same-bytes", "tab", "new-binding", "workspace", "cancel", "apply"] {
                        let input = scratch.path().join(format!("{font_menu}-{scenario}.{extension}"));
                        std::fs::write(&input, &original).unwrap();
                        assert!(state.create_document_tab(hwnd, Some(input.clone())));
                        if font_menu {
                            for _ in 0..3 { shortcut(state, hwnd, VK_RIGHT.0, false, false); }
                            for _ in 0..2 { shortcut(state, hwnd, VK_LEFT.0, false, true); }
                        }
                        let version = || state.preview.borrow().page_with_version().unwrap().0;
                        let before = version();
                        let recent = state.load_recent_fonts().unwrap();
                        let stored = profile.ensure().unwrap().join("recent-fonts.json");
                        let stored_before = std::fs::read(&stored).ok();
                        let binding = scratch.path().join(format!("{font_menu}-rebound.{extension}"));
                        let callback = if matches!(scenario, "cancel" | "apply") { None } else {
                            let path = match scenario {
                                "new-binding" => binding.clone(),
                                "workspace" => workspace_path.clone(),
                                _ => input.clone(),
                            };
                            FORMAT_CHANGE.replace(Some((scenario, path)));
                            Some(change_formatting_source_during_dialog as fn(HWND))
                        };
                        if font_menu {
                            operate_popup_with(hwnd, command, (scenario != "cancel").then_some(b'1'), callback);
                        } else {
                            drive_single_line_dialog(&window, command, "문단 탭 위치",
                                (scenario != "cancel").then_some("자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0"), callback);
                        }
                        assert!(FORMAT_CHANGE.take().is_none());
                        if scenario == "tab" { state.cycle_document_tab(hwnd, true); }
                        if scenario == "apply" {
                            assert_eq!(version().revision, before.revision + 1, "{extension} {command:?}: {:?}", state.preview.borrow().notice());
                            let output = scratch.path().join(format!("{font_menu}-edited.{extension}"));
                            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                            let saved = editor.open_file(output).unwrap();
                            assert_eq!(editor.paragraph(saved, paragraph), Ok(text));
                            if font_menu {
                                let mut expected = fonts;
                                expected[1] = font;
                                assert_eq!(editor.body_font_ids_at(saved, at(3)), Ok(expected));
                                assert_eq!(state.load_recent_fonts().unwrap().visible(1).next(), Some(name.as_str()));
                            } else {
                                assert_eq!(editor.paragraph_tabs(saved, paragraph).unwrap().stops[0].position, 7200);
                            }
                            send_command(hwnd, MenuCommand::Undo);
                            let output = scratch.path().join(format!("{font_menu}-undone.{extension}"));
                            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                            let saved = editor.open_file(output).unwrap();
                            assert_eq!(editor.body_font_ids_at(saved, at(3)), Ok(fonts));
                            assert_eq!(editor.paragraph_tabs(saved, paragraph), Ok(old_tabs.clone()));
                        } else {
                            assert_eq!(version(), before, "{extension} {command:?} {scenario}");
                            assert_eq!(state.load_recent_fonts().unwrap(), recent);
                            assert_eq!(std::fs::read(&stored).ok(), stored_before);
                        }
                        assert_eq!(state.preview.borrow_mut().test_read_loop_undo(), Err(jueony_editor_native::DocumentError::HistoryUnavailable));
                        assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, text);
                        let expected: &[u8] = if scenario == "external-edit" { b"external synthetic edit" } else { &original };
                        assert_eq!(std::fs::read(input).unwrap(), expected);
                        *trace.step.borrow_mut() = format!("{extension} {command:?} {scenario}");
                        println!("{extension} {command:?} {scenario}: verified");
                    }
                }
            }
            assert!(state.create_document_tab(hwnd, None));
            let before = state.preview.borrow().current_paragraph_tabs().unwrap().0;
            drive_single_line_dialog(&window, MenuCommand::ParagraphTabs, "문단 탭 위치",
                Some("자동왼쪽:0; 자동오른쪽:1; 7200:왼쪽:0"), None);
            assert_eq!(state.preview.borrow().current_paragraph_tabs().unwrap().0.revision, before.revision + 1);
            assert!(matches!(state.preview.borrow().view_source(), Err(jueony_editor_native::FileError::NoFileBinding)));
            assert!(state.create_document_tab(hwnd, None));
            state.run_edit_key(hwnd, |preview| assert!(preview.insert_character('A')));
            shortcut(state, hwnd, VK_LEFT.0, false, true);
            let before = state.preview.borrow().page_with_version().unwrap().0;
            operate_popup(hwnd, MenuCommand::FontLatin, Some(b'1'));
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, before.revision + 1);
            assert!(matches!(state.preview.borrow().view_source(), Err(jueony_editor_native::FileError::NoFileBinding)));
            println!("unbound font and paragraph tabs: verified");
        });
    }

    #[test]
    fn font_menu_recent_fonts_round_trip_through_win32() {
        on_test_desktop("FontMenu", |_| {
            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let edit = unsafe { GetSubMenu(crate::document_menu::document_menu(hwnd), 1) };
            let fonts = unsafe { GetSubMenu(edit, GetMenuItemCount(Some(edit)) - 1) };
            assert_eq!(unsafe { GetMenuItemCount(Some(fonts)) }, 7);
            for language in 0..7 {
                let id = unsafe { GetMenuItemID(fonts, language) };
                assert_eq!(id, 1501 + language as u32);
                let command = MenuCommand::from_window_message(WPARAM(id as usize), LPARAM(0)).unwrap();
                assert_eq!(command.font_language(), Some(language as usize));
            }

            let scratch = tempfile::tempdir().unwrap();
            let profile = crate::profile_directory::ProfileDirectory::from_local_app_data(
                scratch.path(), crate::profile_directory::ProfileArea::ViewPreferences,
            ).unwrap();
            state.load_view_profile(profile.clone());
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let source = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "앞한📝끝",
            }).unwrap();
            let at = |byte| TextPosition { paragraph, byte };
            let original = editor.body_font_ids_at(source, at(3)).unwrap();
            let language = 1;
            let (chosen, font_name) = editor.font_declarations(source, language).unwrap().remove(0);
            assert_ne!(chosen, original[language]);
            let mut expected = original;
            expected[language] = chosen;
            let input = scratch.path().join("source.hwp");
            std::fs::write(&input, editor.encode_document(source, DocumentFormat::Hwp).unwrap()).unwrap();
            state.open_document_path(hwnd, input);
            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let before = revision();
            send_command(hwnd, MenuCommand::FontLatin);
            assert_eq!(revision(), before);
            assert!(state.preview.borrow().notice().unwrap().contains("본문 범위"));
            for _ in 0..3 {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
            }
            for _ in 0..2 {
                shortcut(state, hwnd, VK_LEFT.0, false, true);
            }
            let selection = || state.tsf.borrow().as_ref().unwrap().staging_view().1;
            let selected = selection();
            assert_eq!((selected.start, selected.end), (1, 4));
            operate_popup(hwnd, MenuCommand::FontLatin, None);
            assert_eq!(revision(), before);
            assert_eq!(selection(), selected);
            assert!(profile.existing().unwrap().is_none());
            operate_popup(hwnd, MenuCommand::FontLatin, Some(b'1'));
            assert_eq!(revision().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), selected);
            let recent = state.load_recent_fonts().unwrap();
            assert_eq!(recent.visible(language).collect::<Vec<_>>(), [font_name.as_str()]);
            assert_eq!(recent.visible(0).count(), 0);
            let file = profile.existing().unwrap().unwrap().join("recent-fonts.json");
            let bytes = std::fs::read(&file).unwrap();
            operate_popup(hwnd, MenuCommand::FontLatin, Some(b'1'));
            assert_eq!(revision().revision, before.revision + 1);
            assert_eq!(std::fs::read(file).unwrap(), bytes);

            OPTION_KEY.with(|key| key.set(Some(b'1')));
            choose_last_popup_entry(hwnd, MenuCommand::FontLatin, None);
            assert!(!state.load_recent_fonts().unwrap().shown);
            OPTION_KEY.with(|key| key.set(Some(b'3')));
            choose_last_popup_entry(hwnd, MenuCommand::FontLatin, None);
            let options = state.load_recent_fonts().unwrap();
            assert!(options.shown);
            assert_eq!(options.count, 2);
            assert_eq!(revision().revision, before.revision + 1);
            for extension in ["hwp", "hwpx"] {
                let output = scratch.path().join(format!("edited.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let reopened = editor.open_file(output.clone()).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok("앞한📝끝"));
                for (byte, wanted) in [(0, original), (3, expected), (6, expected), (10, original)] {
                    assert_eq!(editor.body_font_ids_at(reopened, at(byte)), Ok(wanted));
                }
            }
            let result = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "window::window_body_font::tests::recent_fonts_restart_probe", "--nocapture"])
                .env("JUEONY_G112_TEST_PROFILE", scratch.path())
                .env("JUEONY_G112_TEST_FONT", &font_name)
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&result.stdout);
            assert!(result.status.success() && stdout.contains("1 passed"),
                "{stdout} {}", String::from_utf8_lossy(&result.stderr));
        });
    }

    fn replace_representative_fonts_during_popup(hwnd: HWND) {
        let owner = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }.unwrap();
        let store = owner.font_preferences_store().unwrap();
        let snapshot = store.load_representative_fonts().unwrap().unwrap();
        let mut changed = snapshot.value().clone();
        changed.0[6] = "합성 미지원 글꼴".into();
        store.save_representative_fonts(Some(&snapshot), changed).unwrap();
    }

    fn synthetic_ttf_declarations(bytes: &[u8]) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
        let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            if entry.name() != "Contents/header.xml" {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let edits: Vec<_> = tree.descendants().filter(|node| node.tag_name().name() == "font")
                .filter(|node| node.attribute("type") == Some("TTF"))
                .map(|node| {
                    let face = node.attribute_node("face").unwrap();
                    let language = node.parent().unwrap().attribute("lang").unwrap();
                    (face.range_value(), format!("G113 Synthetic {language} {}", node.attribute("id").unwrap()))
                }).collect();
            assert!(!edits.is_empty());
            for (range, name) in edits.into_iter().rev() {
                xml.replace_range(range, &name);
            }
            output.start_file(entry.name(), SimpleFileOptions::default()).unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    // Add a plain declaration without changing any original font IDs.
    fn g113_slot_fixture(bytes: &[u8], user_kind: Option<&str>) -> Vec<u8> {
        use std::io::{Cursor, Read, Write};
        use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
        let mut source = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            if entry.name() != "Contents/header.xml" {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let tree = roxmltree::Document::parse(&xml).unwrap();
            let mut edits = Vec::new();
            for node in tree.descendants().filter(|node| node.has_tag_name("fontface")) {
                let language = node.attribute("lang").unwrap();
                let kind = if language == "USER" {
                    let Some(kind) = user_kind else { continue };
                    kind
                } else { "TTF" };
                let count = node.attribute_node("fontCnt").unwrap();
                let id = count.value().parse::<usize>().unwrap();
                assert_eq!(node.children().filter(|font| font.has_tag_name("font")).count(), id);
                let end = node.range().end - "</hh:fontface>".len();
                assert!(xml[end..node.range().end].starts_with("</hh:fontface>"));
                edits.push((count.range_value(), (id + 1).to_string()));
                edits.push((end..end, format!(
                    r#"<hh:font id="{id}" face="G113 Plain {language}" type="{kind}" isEmbedded="0"/>"#
                )));
            }
            assert_eq!(edits.len(), if user_kind.is_some() { 14 } else { 12 });
            edits.sort_by_key(|(range, _)| range.start);
            for (range, replacement) in edits.into_iter().rev() {
                xml.replace_range(range, &replacement);
            }
            output.start_file(entry.name(), SimpleFileOptions::default()).unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn g113_representative_menu_adds_verified_hwp_latin_run() {
        on_test_desktop("RepresentativeHwpLatinRun", |_| exercise_g113_representative_run(1, rhwp_wrap::DocumentFormat::Hwp));
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn g113_representative_menu_adds_verified_hwp_hangul_run() {
        on_test_desktop("RepresentativeHwpHangulRun", |_| exercise_g113_representative_run(0, rhwp_wrap::DocumentFormat::Hwp));
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn g113_representative_menu_adds_verified_hwpx_hangul_slot() {
        on_test_desktop("RepresentativeHwpxHangulRun", |_| exercise_g113_representative_run(0, rhwp_wrap::DocumentFormat::Hwpx));
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn g113_representative_menu_adds_verified_hwpx_latin_slot() {
        on_test_desktop("RepresentativeHwpxLatinRun", |_| {
            exercise_g113_representative_run(1, rhwp_wrap::DocumentFormat::Hwpx);
        });
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn exercise_g113_representative_run(language: usize, format: rhwp_wrap::DocumentFormat) {
        use jueony_editor_native::view_preferences::representative_fonts::RepresentativeFonts;
        use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
        use crate::profile_directory::{ProfileArea, ProfileDirectory};
        use crate::window::window_test_state::test_profile;

        thread_local! {
            static POPUP_LOCKED: Cell<bool> = const { Cell::new(false) };
        }

        fn lock_during_popup(_: HWND) {
            let locked = || {
                let directory = ProfileDirectory::for_current_user(ProfileArea::Workspaces).ok()?.existing().ok()??;
                let store = WorkspaceStore::open(&directory).ok()?;
                let state = store.state();
                let workspace = state.active_workspace()?;
                let root = state.workspace(workspace)?.work_root()?;
                WorkspaceMutations::for_workspace(root, &directory, workspace).ok()?
                    .protect_directory(&FolderRelativePath::root(), true).ok()
            };
            POPUP_LOCKED.set(locked().is_some());
        }

        {
            let (text, run_bytes, command) = if language == 0 {
                ("A한글B", [1, 4, 7], MenuCommand::FontHangul)
            } else {
                ("한AB끝", [3, 4, 5], MenuCommand::FontLatin)
            };
            let ext = match format {
                rhwp_wrap::DocumentFormat::Hwp => "hwp",
                rhwp_wrap::DocumentFormat::Hwpx => "hwpx",
            };
            let scratch = tempfile::tempdir().unwrap();
            let _profile = test_profile(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
            let work_root = scratch.path().join("work");
            std::fs::create_dir(&work_root).unwrap();
            let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut workspaces = WorkspaceStore::open(&directory).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "G113 검수" }).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            workspaces.set_work_root(workspace, Some(&work_root)).unwrap();
            let protect = |locked| {
                let root = workspaces.state().workspace(workspace).unwrap().work_root().unwrap();
                WorkspaceMutations::for_workspace(root, &directory, workspace).unwrap()
                    .protect_directory(&FolderRelativePath::root(), locked).unwrap();
            };
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();

            // Use the same plain paragraph as the corresponding HWP wrapper proof.
            let mut seed = rhwp_wrap::new_document(rhwp_wrap::NewDocument::default()).unwrap();
            seed.apply(rhwp_wrap::DocumentEdit::ReplaceText {
                range: rhwp_wrap::TextRange {
                    paragraph: rhwp_wrap::BodyParagraph { section: 0, paragraph: 0 },
                    bytes: 0..0,
                },
                replacement: text,
            }).unwrap();
            let original = seed.encode(format).unwrap();
            let input = work_root.join(format!("original.{ext}"));
            let partial = scratch.path().join(format!("partial.{ext}"));
            std::fs::write(&input, &original).unwrap();
            std::fs::write(&partial, &original).unwrap();

            let mut inspector = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let at = |byte| TextPosition { paragraph, byte };
            let baseline = inspector.open_document(&original).unwrap();
            let old_refs = inspector.body_font_ids_at(baseline, at(run_bytes[0])).unwrap();
            let old_faces: [_; 7] = std::array::from_fn(|slot| {
                inspector.font_declarations(baseline, slot).unwrap()
            });
            let mut names = std::array::from_fn(|slot| {
                old_faces[slot].iter().find(|(id, _)| *id == old_refs[slot]).unwrap().1.clone()
            });
            let hwpx = seed.encode(rhwp_wrap::DocumentFormat::Hwpx).unwrap();
            let donor = inspector.open_document(&g113_slot_fixture(&hwpx, None)).unwrap();
            let (donor_id, donor_name) = inspector.font_declarations(donor, language).unwrap()
                .into_iter().find(|(_, name)| name.starts_with("G113 Plain ")).unwrap();
            assert!(inspector.is_plain_ttf_font(donor, language, donor_id).unwrap());
            assert!(old_faces[language].iter().all(|(_, name)| name != &donor_name));
            names[language] = donor_name.clone();
            let mut confirmed = [false; 7];
            confirmed[language] = true;
            state.font_preferences_store().unwrap()
                .save_verified_representative_fonts(None, RepresentativeFonts(names), confirmed).unwrap();

            let revision = || state.preview.borrow().page_with_version().unwrap().0;
            let selection = || {
                let selected = state.tsf.borrow().as_ref().unwrap().staging_view().1;
                (selected.start, selected.end)
            };
            let choose = |key| operate_popup(hwnd, command, key);
            state.open_document_path(hwnd, partial.clone());
            let before_partial = revision();
            if format == rhwp_wrap::DocumentFormat::Hwp {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
                shortcut(state, hwnd, VK_RIGHT.0, false, true);
                assert_eq!(selection(), (1, 2));
                choose(Some(b'a'));
            } else {
                send_command(hwnd, command);
                assert!(state.preview.borrow().notice().unwrap().contains("본문 범위"));
            }
            assert_eq!(revision(), before_partial);

            state.open_document_path(hwnd, input.clone());
            shortcut(state, hwnd, VK_RIGHT.0, false, false);
            for _ in 0..2 {
                shortcut(state, hwnd, VK_RIGHT.0, false, true);
            }
            assert_eq!(selection(), (1, 3));
            let before = revision();
            let edit_policy = || state.preview.borrow().body_font_test_edit_policy();
            assert_eq!(edit_policy(), Ok(()));
            choose(None);
            assert_eq!(revision(), before);
            assert_eq!(selection(), (1, 3));
            protect(true);
            assert!(matches!(edit_policy(), Err(jueony_editor_native::DocumentError::ProtectedDocument)));
            assert_font_popup_blocked(hwnd, command);
            assert_eq!(revision(), before, "the protected workspace allowed a font edit");
            assert_eq!(std::fs::read(&input).unwrap(), original);
            protect(false);
            assert_eq!(edit_policy(), Ok(()));

            POPUP_LOCKED.set(false);
            operate_popup_with(hwnd, command, Some(b'a'), Some(lock_during_popup));
            assert!(POPUP_LOCKED.get(), "the popup callback did not publish workspace protection");
            assert!(matches!(edit_policy(), Err(jueony_editor_native::DocumentError::ProtectedDocument)));
            assert_eq!(revision(), before, "approval used the policy from before the popup");
            assert_eq!(std::fs::read(&input).unwrap(), original);
            protect(false);
            assert_eq!(edit_policy(), Ok(()));
            choose(Some(b'a'));
            assert_eq!(revision().revision, before.revision + 1, "{:?}", state.preview.borrow().notice());
            assert_eq!(selection(), (1, 3));

            let output = scratch.path().join(format!("edited.{ext}"));
            state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
            let edited = inspector.open_file(output).unwrap();
            let mut expected = old_refs;
            expected[language] = u16::try_from(old_faces[language].len()).unwrap();
            assert!(inspector.is_plain_ttf_font(edited, language, expected[language]).unwrap());
            for (slot, faces) in old_faces.iter().enumerate() {
                let mut wanted = faces.clone();
                if slot == language {
                    wanted.push((expected[language], donor_name.clone()));
                }
                assert_eq!(inspector.font_declarations(edited, slot).unwrap(), wanted);
            }
            assert_eq!(inspector.paragraph(edited, paragraph).unwrap(), text);
            for (byte, refs) in [(0, old_refs), (run_bytes[0], expected), (run_bytes[1], expected), (run_bytes[2], old_refs)] {
                assert_eq!(inspector.body_font_ids_at(edited, at(byte)).unwrap(), refs);
            }

            shortcut(state, hwnd, VK_Z.0, true, false);
            let undo_file = scratch.path().join(format!("undo.{ext}"));
            state.preview.borrow_mut().save_new_file(undo_file.clone()).unwrap();
            let undone = inspector.open_file(undo_file).unwrap();
            assert_eq!(inspector.paragraph(undone, paragraph).unwrap(), text);
            for byte in [0, run_bytes[0], run_bytes[1], run_bytes[2]] {
                assert_eq!(inspector.body_font_ids_at(undone, at(byte)).unwrap(), old_refs);
            }
            for (slot, faces) in old_faces.iter().enumerate() {
                assert_eq!(&inspector.font_declarations(undone, slot).unwrap(), faces);
            }
            let after_undo = revision();
            shortcut(state, hwnd, VK_Z.0, true, false);
            assert_eq!(revision(), after_undo, "the menu created more than one undo unit");
            if language == 0 {
                shortcut(state, hwnd, VK_Z.0, true, true);
                assert_eq!(revision().revision, after_undo.revision + 1);
                let redo_file = scratch.path().join(format!("redo.{ext}"));
                state.preview.borrow_mut().save_new_file(redo_file.clone()).unwrap();
                let redone = inspector.open_file(redo_file).unwrap();
                assert_eq!(inspector.paragraph(redone, paragraph), Ok(text));
                assert_eq!(inspector.font_declarations(redone, language).unwrap().last(),
                    Some(&(expected[language], donor_name.clone())));
                assert_eq!(inspector.body_font_ids_at(redone, at(run_bytes[0])), Ok(expected));

                let caret = || {
                    let preview = state.preview.borrow();
                    let snapshot = preview.text_snapshot().unwrap();
                    assert_eq!(snapshot.paragraph, jueony_editor_native::DocumentSourceLocation::Body(paragraph));
                    (snapshot.caret, snapshot.anchor)
                };
                eprintln!("G113 {ext}: caret and anchor after Redo: {:?}", caret());
                // Unshifted End is not a body navigation binding here. Use
                // the public horizontal key path to reach the logical end.
                for _ in 0..=text.chars().count() {
                    let before = caret();
                    if before == (text.len(), None) {
                        break;
                    }
                    assert!(text.is_char_boundary(before.0));
                    shortcut(state, hwnd, VK_RIGHT.0, false, false);
                    assert_ne!(caret(), before, "the body caret did not advance");
                }
                assert_eq!(caret(), (text.len(), None));
                unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(usize::from(b'Z'))), Some(LPARAM(1))); }
                let continued = scratch.path().join(format!("continued.{ext}"));
                state.preview.borrow_mut().save_new_file(continued.clone()).unwrap();
                let continued = inspector.open_file(continued).unwrap();
                assert_eq!(inspector.paragraph(continued, paragraph).unwrap(), format!("{text}Z"));
                assert_eq!(inspector.body_font_ids_at(continued, at(run_bytes[0])), Ok(expected));
            }
            assert_eq!(std::fs::read(input).unwrap(), original);
            assert_eq!(std::fs::read(partial).unwrap(), original);

            let blank = inspector.create_document().unwrap();
            let table = inspector.insert_table(blank, at(0), 1, 1).unwrap();
            let [address] = inspector.tables(table, paragraph).unwrap()[..] else {
                panic!("expected one direct table");
            };
            let cell = jueony_editor_native::CellParagraph { table: address, row: 0, column: 0, paragraph: 0 };
            let table = inspector.replace_cell_text(jueony_editor_native::ReplaceCellText {
                version: table,
                range: jueony_editor_native::CellTextRange { paragraph: cell, bytes: 0..0 },
                replacement: "AB",
            }).unwrap().version;
            let table_bytes = inspector.encode_document(table, DocumentFormat::Hwp).unwrap();
            let cell_file = scratch.path().join("cell.hwp");
            std::fs::write(&cell_file, &table_bytes).unwrap();
            let model = inspector.open_document(&table_bytes).unwrap();
            let [address] = inspector.tables(model, paragraph).unwrap()[..] else {
                panic!("expected one direct table after HWP reopen");
            };
            let cell = jueony_editor_native::CellParagraph { table: address, ..cell };
            assert_eq!(inspector.cell_paragraph(model, cell), Ok("AB"));

            use jueony_editor_native::view_preferences::{
                CellCoordinate, CellTablePath, CellViewLocation, StoredCellSelection,
            };
            use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP};
            let path = CellTablePath::new(address, &[]).unwrap();
            let location = CellViewLocation::Caret {
                cell: CellCoordinate { row: 0, column: 0 }, paragraph: 0, byte: 1,
            };
            let resolver = inspector.cell_view_resolver(model).unwrap();
            let caret = resolver.caret(&path, location).unwrap();
            let cell_view_store = ViewPreferencesStore::open_document(
                &profile.ensure().unwrap(), workspace, &cell_file.canonicalize().unwrap(),
            ).unwrap();
            let fingerprint = cell_view_store.cell_document_fingerprint(&table_bytes).unwrap();
            let expected_cell = StoredCellSelection::capture(fingerprint, path, location, &resolver).unwrap();
            state.open_document_path(hwnd, cell_file.clone());
            use crate::pointer::ClientPoint;
            let size = state.document_client_size(hwnd).unwrap();
            let dpi = super::super::dpi(hwnd);
            let view = state.view.get();
            let top = state.tab_height.get();
            let initial_page = state.preview.borrow();
            assert_eq!(initial_page.page().unwrap().index, caret.page_index);
            assert!(!initial_page.cell_has_focus() && !initial_page.cell_view_active());
            let sheet = initial_page.sheet();
            drop(initial_page);
            let projected = ClientPoint::visible_page_point(
                (size.width, size.height.checked_sub(top).unwrap()), dpi, view, sheet,
                (caret.x + 1.0, caret.y + caret.height / 2.0),
            ).unwrap();
            let projected = ClientPoint { y: projected.y + i32::try_from(top).unwrap(), ..projected };
            let (hit_x, hit_y) = projected.on_page_below((size.width, size.height), dpi, view, sheet, top).unwrap();
            assert_eq!(inspector.hit_test_cell(model, caret.page_index, hit_x, hit_y).unwrap(),
                Some(jueony_editor_native::CellTextPosition { paragraph: cell, byte: 1 }));
            let x = u16::try_from(projected.x + state.document_client_left(hwnd)).unwrap();
            let y = u16::try_from(projected.y).unwrap();
            let point = LPARAM((u32::from(x) | (u32::from(y) << 16)) as isize);
            unsafe {
                SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
            }
            assert!(state.preview.borrow().cell_has_focus(), "the direct cell must own the input caret");
            assert_eq!(state.preview.borrow().capture_cell_view(fingerprint).as_ref(), Some(&expected_cell));
            let cell_revision = revision();
            send_command(hwnd, command);
            assert_eq!(revision(), cell_revision);
            assert_eq!(state.preview.borrow().capture_cell_view(fingerprint).as_ref(), Some(&expected_cell));
            assert!(state.preview.borrow().notice().unwrap().contains("본문 범위"));
            assert_eq!(std::fs::read(cell_file).unwrap(), table_bytes);
        }
    }

    #[test]
    fn g113_representative_menu_adds_verified_language_slots() {
        on_test_desktop("RepresentativeFontSlot", |_| {
            let scratch = tempfile::tempdir().unwrap();
            let profile = crate::profile_directory::ProfileDirectory::from_local_app_data(
                scratch.path(), crate::profile_directory::ProfileArea::ViewPreferences,
            ).unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let text = "외한字あA📝끝";
            let start = "외".len();
            let end = "외한字あA📝".len();
            let original = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap();
            let base = editor.encode_document(original, DocumentFormat::Hwpx).unwrap();
            let donor = editor.open_document(&g113_slot_fixture(&base, Some("TTF"))).unwrap();
            let desired = std::array::from_fn(|slot| editor.font_declarations(donor, slot).unwrap()
                .into_iter().find(|(_, name)| name.starts_with("G113 Plain ")).unwrap().0);
            let styled = editor.set_body_font_ids(donor, TextRange { paragraph, bytes: start..end }, desired).unwrap();
            let donor_bytes = editor.encode_document(styled, DocumentFormat::Hwpx).unwrap();
            let donor_file = scratch.path().join("donor.hwpx");
            std::fs::write(&donor_file, &donor_bytes).unwrap();
            let choose = |key| operate_popup(hwnd, MenuCommand::FontHangul, Some(key));
            let select = || {
                shortcut(state, hwnd, VK_RIGHT.0, false, false);
                for _ in 0..5 { shortcut(state, hwnd, VK_RIGHT.0, false, true); }
                let selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
                assert_eq!((selection.start, selection.end), (1, 7));
                selection
            };
            state.open_document_path(hwnd, donor_file.clone());
            select();
            choose(b's');
            let store = ViewPreferencesStore::open(&profile.existing().unwrap().unwrap()).unwrap();
            let verified = store.load_representative_fonts().unwrap().unwrap();
            let proof = *verified.confirmed_ttf().unwrap();
            assert_eq!(proof, [true; 7]);
            let fonts = verified.value().clone();

            let missing = g113_slot_fixture(&base, None);
            let hwp_source = editor.open_document(&missing).unwrap();
            let hwp = editor.encode_document(hwp_source, DocumentFormat::Hwp).unwrap();
            let whole_hwp_text = "한AB끝";
            let blank = editor.create_document().unwrap();
            let whole_hwp = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: whole_hwp_text,
            }).unwrap();
            let whole_hwp = editor.encode_document(whole_hwp, DocumentFormat::Hwp).unwrap();
            let at = |byte| TextPosition { paragraph, byte };
            for (case, ext, bytes) in [
                ("legacy", "hwpx", base.clone()), ("hwp", "hwp", hwp),
                ("rep", "hwpx", g113_slot_fixture(&base, Some("REP"))), ("apply", "hwpx", base),
                ("hwp-whole", "hwp", whole_hwp),
            ] {
                if case == "legacy" {
                    store.save_representative_fonts(Some(&verified), fonts.clone()).unwrap();
                }
                if case == "hwp" {
                    let legacy = store.load_representative_fonts().unwrap().unwrap();
                    assert!(legacy.confirmed_ttf().is_none());
                    store.save_verified_representative_fonts(Some(&legacy), fonts.clone(), proof).unwrap();
                }
                let file = scratch.path().join(format!("{case}.{ext}"));
                std::fs::write(&file, &bytes).unwrap();
                state.open_document_path(hwnd, file.clone());
                let (selected_text, selected_range) = if case == "hwp-whole" {
                    (whole_hwp_text, 0..whole_hwp_text.len())
                } else {
                    (text, start..end)
                };
                let selection = if case == "hwp-whole" {
                    for _ in whole_hwp_text.chars() { shortcut(state, hwnd, VK_RIGHT.0, false, true); }
                    let selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
                    assert_eq!((selection.start, selection.end), (0, 4));
                    selection
                } else {
                    select()
                };
                let before = state.preview.borrow().page_with_version().unwrap().0;
                choose(b'a');
                let after = state.preview.borrow().page_with_version().unwrap().0;
                assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection, "{case}");
                if matches!(case, "apply" | "hwp-whole") {
                    assert_eq!(after.revision, before.revision + 1, "{case}: {:?}", state.preview.borrow().notice());
                    let output = scratch.path().join(format!("verified.{ext}"));
                    state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                    let mut read = jueony_editor_native::open();
                    let original = read.open_document(&bytes).unwrap();
                    let declarations: [_; 7] = std::array::from_fn(|slot| read.font_declarations(original, slot).unwrap());
                    let expected = std::array::from_fn(|slot| u16::try_from(declarations[slot].len()).unwrap());
                    let stored = read.open_file(output.clone()).unwrap();
                    assert_eq!(read.paragraph(stored, paragraph).unwrap(), selected_text);
                    for (byte, _) in selected_text.char_indices() {
                        assert_eq!(read.body_font_ids_at(stored, at(byte)).unwrap(), if selected_range.contains(&byte) {
                            expected
                        } else {
                            read.body_font_ids_at(original, at(byte)).unwrap()
                        });
                    }
                    for (slot, faces) in declarations.iter().enumerate() {
                        let actual = read.font_declarations(stored, slot).unwrap();
                        assert_eq!(actual.len(), faces.len() + 1);
                        assert!(actual.starts_with(faces));
                        assert_eq!(actual.last(), Some(&(expected[slot], fonts.0[slot].clone())));
                        assert!(read.is_plain_ttf_font(stored, slot, expected[slot]).unwrap());
                    }
                    if ext == "hwpx" { assert_hwpx_representative_face_ids(&output, &fonts.0, expected); }
                    shortcut(state, hwnd, VK_Z.0, true, false);
                    let undo = scratch.path().join(format!("undone.{ext}"));
                    state.preview.borrow_mut().save_new_file(undo.clone()).unwrap();
                    let undone = read.open_file(undo).unwrap();
                    for (byte, _) in selected_text.char_indices() {
                        assert_eq!(read.body_font_ids_at(undone, at(byte)), read.body_font_ids_at(original, at(byte)));
                    }
                    for (slot, faces) in declarations.iter().enumerate() {
                        assert_eq!(read.font_declarations(undone, slot).unwrap(), *faces);
                    }
                    let reverted = state.preview.borrow().page_with_version().unwrap().0;
                    shortcut(state, hwnd, VK_Z.0, true, false);
                    assert_eq!(state.preview.borrow().page_with_version().unwrap().0, reverted);
                    println!("{ext}: one representative-font edit added and restored all seven language declarations and selection references");
                } else {
                    assert_eq!(after, before, "{case}");
                }
                assert_eq!(std::fs::read(file).unwrap(), bytes, "{case}");
            }
            assert_eq!(std::fs::read(donor_file).unwrap(), donor_bytes);
        });
    }

    fn assert_hwpx_representative_face_ids(output: &std::path::Path, names: &[String; 7], ids: [u16; 7]) {
        use std::io::Read;
        let mut archive = zip::ZipArchive::new(std::fs::File::open(output).unwrap()).unwrap();
        let mut xml = String::new();
        archive.by_name("Contents/header.xml").unwrap().read_to_string(&mut xml).unwrap();
        let header = roxmltree::Document::parse(&xml).unwrap();
        let languages = ["HANGUL", "LATIN", "HANJA", "JAPANESE", "OTHER", "SYMBOL", "USER"];
        for (slot, language) in languages.into_iter().enumerate() {
            let fonts = header.descendants().find(|node| node.has_tag_name("fontface")
                && node.attribute("lang") == Some(language)).unwrap();
            let face = fonts.children().find(|node| node.has_tag_name("font")
                && node.attribute("face") == Some(names[slot].as_str())).unwrap();
            assert_eq!(face.attribute("id").unwrap().parse::<u16>().unwrap(), ids[slot]);
            assert_eq!(face.attribute("type"), Some("TTF"));
            assert_eq!(face.attribute("isEmbedded"), Some("0"));
        }
    }

    #[test]
    fn representative_fonts_win32_preserve_selection_and_round_trip_both_formats() {
        on_test_desktop("RepresentativeFonts", |_| {
            let scratch = tempfile::tempdir().unwrap();
            let profile = crate::profile_directory::ProfileDirectory::from_local_app_data(
                scratch.path(), crate::profile_directory::ProfileArea::ViewPreferences,
            ).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let hwnd = window.hwnd;
            state.load_view_profile(profile.clone());
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();

            let mut editor = jueony_editor_native::open();
            let paragraph = Paragraph { section: 0, index: 0 };
            let blank = editor.create_document().unwrap();
            let source = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph, bytes: 0..0 }, replacement: "한字あA📝끝",
            }).unwrap();
            let source_bytes = editor.encode_document(source, DocumentFormat::Hwpx).unwrap();
            let source_bytes = synthetic_ttf_declarations(&source_bytes);
            let source = editor.open_document(&source_bytes).unwrap();
            let at = |byte| TextPosition { paragraph, byte };
            let original = editor.body_font_ids_at(source, at(0)).unwrap();
            let desired = std::array::from_fn(|slot| {
                let declarations = editor.font_declarations(source, slot).unwrap();
                declarations.iter().find(|(id, name)| *id != original[slot]
                    && name.starts_with("G113 Synthetic ") && declarations.iter().filter(|(_, other)| other == name).count() == 1)
                    .unwrap().0
            });
            let styled = editor.set_body_font_ids(source, TextRange { paragraph, bytes: 0..14 }, desired).unwrap();
            let select = || {
                for _ in 0..5 {
                    shortcut(state, hwnd, VK_RIGHT.0, false, true);
                }
                let selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
                assert_eq!((selection.start, selection.end), (0, 6));
                selection
            };
            let choose = |key| operate_popup(hwnd, MenuCommand::FontHangul, Some(key));

            let sample = scratch.path().join("sample.hwp");
            std::fs::write(&sample, editor.encode_document(styled, DocumentFormat::Hwp).unwrap()).unwrap();
            state.open_document_path(hwnd, sample);
            let selection = select();
            let revision = state.preview.borrow().page_with_version().unwrap().0;
            choose(b's');
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, revision);
            assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
            let store = ViewPreferencesStore::open(&profile.existing().unwrap().unwrap()).unwrap();
            let saved_fonts = store.load_representative_fonts().unwrap().unwrap();

            // Rebuild the source after styling, which invalidated its earlier revision.
            let source = editor.open_document(&source_bytes).unwrap();
            let declarations: [_; 7] = std::array::from_fn(|slot| editor.font_declarations(source, slot).unwrap());
            for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
                let path = scratch.path().join(format!("source.{extension}"));
                let bytes = editor.encode_document(source, format).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                let selection = select();
                let revision = state.preview.borrow().page_with_version().unwrap().0;
                operate_popup_with(hwnd, MenuCommand::FontHangul, Some(b'a'), Some(replace_representative_fonts_during_popup));
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0, revision);
                assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
                let changed = store.load_representative_fonts().unwrap().unwrap();
                assert_eq!(changed.value().0[6], "합성 미지원 글꼴");
                choose(b'a');
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0, revision);
                assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
                assert_eq!(store.load_representative_fonts().unwrap().unwrap(), changed);
                store.save_representative_fonts(Some(&changed), saved_fonts.value().clone()).unwrap();

                choose(b'a');
                assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, revision.revision + 1,
                    "{:?}", state.preview.borrow().notice());
                assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
                shortcut(state, hwnd, VK_Z.0, true, false);
                shortcut(state, hwnd, VK_Z.0, true, true);
                let output = scratch.path().join(format!("applied.{extension}"));
                state.preview.borrow_mut().save_new_file(output.clone()).unwrap();
                let mut reopened = jueony_editor_native::open();
                let saved = reopened.open_file(output).unwrap();
                assert_eq!(reopened.body_font_ids_at(saved, at(0)).unwrap(), desired);
                assert_eq!(reopened.body_font_ids_at(saved, at(14)).unwrap(), original);
                for (slot, names) in declarations.iter().enumerate() {
                    assert_eq!(&reopened.font_declarations(saved, slot).unwrap(), names);
                }
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
            assert_eq!(store.load_recent_fonts().unwrap(), RecentFonts::default());
            assert_eq!(store.load_new_document_defaults().unwrap(), Default::default());
        });
    }

    #[test]
    fn recent_fonts_restart_probe() {
        if std::env::var_os("JUEONY_G112_TEST_PROFILE").is_none() {
            return;
        }
        on_test_desktop("RecentFontsRestart", |_| {
            let root = std::path::PathBuf::from(std::env::var_os("JUEONY_G112_TEST_PROFILE").unwrap());
            let font_name = std::env::var("JUEONY_G112_TEST_FONT").unwrap();
            let profile = crate::profile_directory::ProfileDirectory::from_local_app_data(
                &root, crate::profile_directory::ProfileArea::ViewPreferences,
            ).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let hwnd = window.hwnd;
            state.load_view_profile(profile);
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            let recent = state.load_recent_fonts().unwrap();
            assert!(recent.shown);
            assert_eq!(recent.count, 2);
            assert_eq!(recent.visible(1).collect::<Vec<_>>(), [font_name.as_str()]);
            assert_eq!(state.new_document_defaults().unwrap(), Default::default());
            for extension in ["hwp", "hwpx"] {
                state.open_document_path(hwnd, root.join(format!("edited.{extension}")));
                for _ in 0..2 {
                    shortcut(state, hwnd, VK_RIGHT.0, false, false);
                }
                shortcut(state, hwnd, VK_LEFT.0, false, true);
                let preview = state.preview.borrow();
                let captured = preview.capture_body_font_menu(1).unwrap();
                assert_eq!(captured.displayed_declarations(&recent)[0].1, format!("최근 · {font_name}"));
                let korean = preview.capture_body_font_menu(0).unwrap();
                assert!(korean.displayed_declarations(&recent).iter().all(|(_, name)| !name.starts_with("최근 · ")));
            }
        });
    }
}
