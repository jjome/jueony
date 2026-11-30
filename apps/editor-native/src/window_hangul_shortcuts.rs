//! 한글 기본 글자판에서 빠져 있던 단축키 (N021).
//!
//! 새 단축키는 기존 메뉴 명령으로만 이어진다. 대상·보호·조합 검사는 그 명령이 맡는다.
//! 영역별 동작은 `shortcut_matrix.rs`의 표와 같다.

#[cfg(not(test))]
use super::window_equation_context::choose_canvas_context_command;
use super::*;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_F4, VK_F10, VK_G, VK_INSERT, VK_J, VK_K, VK_L, VK_LCONTROL, VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP};

const CHORD_MS: u32 = 500;
const LEAD_N: u16 = VK_N.0;
const LEAD_K: u16 = VK_K.0;
const LEAD_G: u16 = VK_G.0;

/// 한 번에 누르는 한글 단축키가 가리키는 동작.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum HangulAlias {
    /// 기존 메뉴 명령을 그대로 실행한다.
    Menu(MenuCommand),
    /// 선택이 없으면 모양을 복사하고, 있으면 적용 확인을 연다.
    FormatCopy,
    /// 행·열 추가 메뉴를 연다.
    InsertStrip,
    /// 행·열 삭제 메뉴를 연다.
    DeleteStrip,
    /// 같은 행의 셀 블록을 병합한다.
    BlockMerge,
    /// 선택한 병합 셀을 나눈다.
    BlockSplit,
}

pub(super) fn hangul_alias(message: u32, key: u16, control: bool, alt: bool, shift: bool) -> Option<HangulAlias> {
    let system = message == WM_SYSKEYDOWN;
    if message != WM_KEYDOWN && !system {
        return None;
    }
    Some(match (control, alt, shift) {
        (true, false, false) if key == VK_F4.0 => HangulAlias::Menu(MenuCommand::CloseTab),
        (true, false, false) if key == VK_E.0 => HangulAlias::Menu(MenuCommand::DeleteSelection),
        (true, false, false) if key == VK_J.0 => HangulAlias::Menu(MenuCommand::InsertPageBreak),
        (true, false, false) if key == VK_F10.0 => HangulAlias::Menu(MenuCommand::InsertSymbol),
        (true, true, false) if key == VK_T.0 => HangulAlias::Menu(MenuCommand::NewTab),
        (true, false, true) if key == VK_L.0 => HangulAlias::Menu(MenuCommand::ParagraphLeft),
        (true, false, true) if key == VK_C.0 => HangulAlias::Menu(MenuCommand::ParagraphCenter),
        (true, false, true) if key == VK_T.0 => HangulAlias::Menu(MenuCommand::ParagraphDistribute),
        (false, true, false) if system && key == VK_X.0 => HangulAlias::Menu(MenuCommand::Close),
        (false, true, false) if system && key == VK_C.0 => HangulAlias::FormatCopy,
        (false, true, false) if system && key == VK_INSERT.0 => HangulAlias::InsertStrip,
        (false, true, false) if system && key == VK_DELETE.0 => HangulAlias::DeleteStrip,
        (false, true, true) if system && key == VK_RETURN.0 => HangulAlias::Menu(MenuCommand::InsertSectionBreak),
        (false, false, false) if !system && key == VK_M.0 => HangulAlias::BlockMerge,
        (false, false, false) if !system && key == VK_S.0 => HangulAlias::BlockSplit,
        _ => return None,
    })
}

/// 연속키의 둘째 키가 가리키는 동작.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ChordAction {
    Menu(MenuCommand),
    /// 머리말·꼬리말 편집과 만들기를 고르는 메뉴를 연다.
    HeaderFooter,
}

/// 기존 연속키(Ctrl+N의 E·I·M·N·P·T, Ctrl+K의 D, Ctrl+Q의 F·A·L)는 원래 처리기에 남긴다.
pub(super) fn chord_action(lead: u16, key: u16) -> Option<ChordAction> {
    Some(match (lead, key) {
        (LEAD_N, key) if key == VK_S.0 => ChordAction::Menu(MenuCommand::HideBodyPage),
        (LEAD_N, key) if key == VK_H.0 => ChordAction::HeaderFooter,
        (LEAD_K, key) if key == VK_N.0 => ChordAction::Menu(MenuCommand::ParagraphNumbering),
        (LEAD_K, key) if key == VK_B.0 => ChordAction::Menu(MenuCommand::AddBodyBookmark),
        (LEAD_G, key) if key == VK_P.0 => ChordAction::Menu(MenuCommand::FitPage),
        (LEAD_G, key) if key == VK_W.0 => ChordAction::Menu(MenuCommand::FitWidth),
        _ => return None,
    })
}

#[derive(Clone, Copy)]
struct HangulChord {
    owner: isize,
    lead: u16,
    key_time: u32,
    started: Instant,
    tab_epoch: u64,
    version: DocumentVersion,
    chosen: Option<u16>,
}

impl HangulChord {
    fn expired(self, key_time: u32) -> bool {
        chord_expired(self.key_time, self.started, key_time)
    }
}

/// Windows 메시지 시각으로 키 간격을 잰다. 시각이 없는 합성 메시지는 실제 경과 시간을 쓴다.
fn chord_expired(lead_time: u32, started: Instant, key_time: u32) -> bool {
    if lead_time == 0 || key_time == 0 {
        started.elapsed() >= Duration::from_millis(u64::from(CHORD_MS))
    } else {
        key_time.wrapping_sub(lead_time) >= CHORD_MS
    }
}

thread_local! {
    // 창은 한 UI 스레드에서만 키를 받는다. 창 핸들을 함께 기록해 다른 창의 대기 상태와 섞지 않는다.
    static HANGUL_CHORD: Cell<Option<HangulChord>> = const { Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    static TEST_POPUP_CHOICE: Cell<Option<MenuCommand>> = const { Cell::new(None) };
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(super) fn choose_listed_item_in_test(command: MenuCommand) {
    TEST_POPUP_CHOICE.set(Some(command));
}

/// 포커스 이동이나 메뉴 진입 때 대기 중인 연속키를 버린다.
pub(super) fn cancel_hangul_chord() {
    HANGUL_CHORD.set(None);
}

impl WindowState {
    /// 메시지 루프가 다른 키 처리보다 먼저 부른다. 받은 키만 `true`를 돌려준다.
    pub(super) fn route_hangul_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        if message.hwnd != hwnd || !matches!(message.message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP) {
            return false;
        }
        let handled = self.route_hangul_chord(hwnd, message) || self.route_hangul_alias(hwnd, message);
        if handled {
            // 받은 키는 기존 찾기·쪽 번호·날짜 연속키의 둘째 키가 아니다.
            self.find_prefix.set(None);
            if message.message != WM_KEYUP {
                self.cancel_page_number_prefix(hwnd);
                self.cancel_calendar_prefix();
            }
        }
        handled
    }

    fn hangul_shortcut_ready(&self, hwnd: HWND) -> bool {
        self.canvas_context_ready(hwnd) && !self.file_prompt.get() && self.paint_error.get().is_none()
    }

    fn hangul_chord_current(&self, hwnd: HWND, chord: HangulChord) -> bool {
        self.hangul_shortcut_ready(hwnd) && self.manual_model_tab_epoch.get() == chord.tab_epoch
            && self.preview.try_borrow().is_ok_and(|preview| preview.document_version() == chord.version)
    }

    fn route_hangul_chord(&self, hwnd: HWND, message: &MSG) -> bool {
        let key = message.wParam.0 as u16;
        let owner = hwnd.0 as isize;
        let pending = HANGUL_CHORD.get().filter(|chord| chord.owner == owner);
        match message.message {
            WM_KEYDOWN => self.hangul_chord_keydown(hwnd, key, message.lParam.0, message.time, pending),
            WM_KEYUP => {
                let Some(chord) = pending.filter(|chord| chord.chosen == Some(key)) else { return false };
                HANGUL_CHORD.set(None);
                if self.hangul_chord_current(hwnd, chord) && self.drain_tsf(hwnd, false) {
                    match chord_action(chord.lead, key) {
                        Some(ChordAction::Menu(command)) => {
                            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
                        }
                        Some(ChordAction::HeaderFooter) => self.choose_header_footer(hwnd),
                        None => {}
                    }
                }
                true
            }
            _ => {
                // Alt 조합은 연속키의 둘째 키가 아니다.
                if pending.is_some() {
                    HANGUL_CHORD.set(None);
                }
                false
            }
        }
    }

    fn hangul_chord_keydown(
        &self, hwnd: HWND, key: u16, flags: isize, key_time: u32, pending: Option<HangulChord>,
    ) -> bool {
        let control = pressed(VK_CONTROL.0);
        let modified = pressed(VK_SHIFT.0) || pressed(VK_MENU.0) || flags & (1 << 29) != 0;
        let repeated = flags & PREVIOUS_KEY_STATE != 0;
        let lead = control && !modified && [LEAD_N, LEAD_K, LEAD_G].contains(&key);

        if let Some(chord) = pending {
            if chord.chosen == Some(key) && repeated {
                // 명령은 키를 뗄 때 실행한다. 그 사이의 자동 반복은 글자로 넘기지 않는다.
                return true;
            }
            if chord.chosen.is_none() {
                if [VK_CONTROL.0, VK_LCONTROL.0, VK_RCONTROL.0].contains(&key) {
                    return false;
                }
                if lead && key == chord.lead && repeated {
                    return chord.lead == LEAD_G;
                }
                if !control && !modified && !repeated && !chord.expired(key_time)
                    && chord_action(chord.lead, key).is_some() && self.hangul_chord_current(hwnd, chord)
                {
                    HANGUL_CHORD.set(Some(HangulChord { chosen: Some(key), ..chord }));
                    // 같은 첫 키를 기다리던 기존 연속키가 만료되면서 새 문서를 열지 않게 한다.
                    self.find_prefix.set(None);
                    self.cancel_page_number_prefix(hwnd);
                    self.cancel_calendar_prefix();
                    return true;
                }
            }
            HANGUL_CHORD.set(None);
        }
        if !lead || repeated || !self.hangul_shortcut_ready(hwnd) {
            return false;
        }
        let Some(version) = self.preview.try_borrow().ok().map(|preview| preview.document_version()) else { return false };
        HANGUL_CHORD.set(Some(HangulChord {
            owner: hwnd.0 as isize, lead: key, key_time, started: Instant::now(),
            tab_epoch: self.manual_model_tab_epoch.get(), version, chosen: None,
        }));
        // Ctrl+N과 Ctrl+K는 기존 처리기가 이어서 받는다. Ctrl+G는 다른 뜻이 없어 여기서 끝낸다.
        key == LEAD_G
    }

    fn route_hangul_alias(&self, hwnd: HWND, message: &MSG) -> bool {
        if !matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            return false;
        }
        let control = pressed(VK_CONTROL.0);
        let alt = pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0;
        if control && alt && pressed(VK_RMENU.0) {
            // AltGr는 글자 입력이다.
            return false;
        }
        let key = message.wParam.0 as u16;
        let Some(alias) = hangul_alias(message.message, key, control, alt, pressed(VK_SHIFT.0)) else { return false };
        if !self.hangul_shortcut_ready(hwnd) || !self.document_read_input_ready() {
            return false;
        }
        let Some(command) = self.hangul_alias_command(alias) else { return false };
        if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
            match alias {
                HangulAlias::InsertStrip | HangulAlias::DeleteStrip => self.choose_table_strip(hwnd, alias),
                _ => {
                    self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
                }
            }
        }
        true
    }

    /// 현재 문서 상태에서 이 키를 받을 때의 대표 명령. `None`이면 키를 받지 않는다.
    fn hangul_alias_command(&self, alias: HangulAlias) -> Option<MenuCommand> {
        let preview = self.preview.try_borrow().ok()?;
        let read_only_view = preview.has_read_only_body_span() || preview.has_read_only_direct_objects();
        let command = match alias {
            HangulAlias::Menu(command) => command,
            HangulAlias::FormatCopy if preview.has_ctrl_t_body_selection() => MenuCommand::ApplyBodyFormat,
            HangulAlias::FormatCopy => MenuCommand::CaptureBodyFormat,
            HangulAlias::InsertStrip if preview.cell_has_focus() => MenuCommand::InsertRowBelow,
            HangulAlias::DeleteStrip if preview.cell_has_focus() || preview.cell_view_active() => MenuCommand::DeleteTableRow,
            // 글자를 받는 셀 캐럿에서는 M과 S를 명령으로 받지 않는다. 병합은 캐럿이 없는 셀 블록,
            // 나누기는 병합 셀 선택에서만 받는다.
            HangulAlias::BlockMerge
                if preview.cell_view_active() && !preview.cell_has_focus() && preview.can_edit_table_span(false) =>
                    MenuCommand::MergeTableCells,
            HangulAlias::BlockSplit
                if preview.selected_merged_cell().is_some() && !preview.cell_has_focus()
                    && !preview.cell_view_active() && preview.can_edit_table_span(true) => MenuCommand::SplitTableCell,
            _ => return None,
        };
        // 읽기 선택에서는 선택과 무관한 명령만 받는다. 나머지 키는 기존 처리기가 막는다.
        (!read_only_view || independent_section_selection_menu(command)).then_some(command)
    }

    fn choose_table_strip(&self, hwnd: HWND, alias: HangulAlias) {
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 표는 바꿀 수 없습니다.");
        }
        let insert = [
            (MenuCommand::InsertRowAbove, w!("위에 행 넣기")),
            (MenuCommand::InsertRowBelow, w!("아래에 행 넣기")),
            (MenuCommand::InsertColumnLeft, w!("왼쪽에 열 넣기")),
            (MenuCommand::InsertColumnRight, w!("오른쪽에 열 넣기")),
        ];
        let delete = [
            (MenuCommand::DeleteTableRow, w!("선택한 행 삭제")),
            (MenuCommand::DeleteTableColumn, w!("선택한 열 삭제")),
        ];
        let actions: &[(MenuCommand, PCWSTR)] = if alias == HangulAlias::InsertStrip { &insert } else { &delete };
        self.choose_listed_command(hwnd, actions, "표 메뉴를 연 뒤 문서나 선택이 바뀌었습니다.");
    }

    fn choose_header_footer(&self, hwnd: HWND) {
        let actions = [
            (MenuCommand::EditHeader, w!("머리말 편집")),
            (MenuCommand::CreateHeader, w!("머리말 만들기")),
            (MenuCommand::EditFooter, w!("꼬리말 편집")),
            (MenuCommand::CreateFooter, w!("꼬리말 만들기")),
        ];
        self.choose_listed_command(hwnd, &actions, "머리말·꼬리말 메뉴를 연 뒤 문서가 바뀌었습니다.");
    }

    /// 캐럿 옆에 작은 메뉴를 열고, 고른 명령을 같은 문서 상태에서만 실행한다.
    fn choose_listed_command(&self, hwnd: HWND, actions: &[(MenuCommand, PCWSTR)], stale: &str) {
        let Some(point) = self.caret_screen_point(hwnd).or_else(|| self.document_anchor_point(hwnd)) else { return };
        let tab_epoch = self.manual_model_tab_epoch.get();
        let Some(version) = self.preview.try_borrow().ok().map(|preview| preview.document_version()) else { return };
        self.file_prompt.set(true);
        let chosen = self.track_listed_command(hwnd, point, actions);
        self.end_file_prompt(hwnd);
        match chosen {
            Ok(Some(command)) => {
                let current = self.hangul_shortcut_ready(hwnd) && self.manual_model_tab_epoch.get() == tab_epoch
                    && self.preview.try_borrow().is_ok_and(|preview| preview.document_version() == version);
                if current {
                    self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
                } else {
                    self.set_notice(hwnd, stale);
                }
            }
            Ok(None) => {}
            Err(_) => self.set_notice(hwnd, "메뉴를 열 수 없습니다."),
        }
    }

    #[cfg(not(test))]
    fn track_listed_command(
        &self, hwnd: HWND, point: POINT, actions: &[(MenuCommand, PCWSTR)],
    ) -> Result<Option<MenuCommand>> {
        choose_canvas_context_command(hwnd, point, actions)
    }

    /// 시험은 모달 메뉴 대신 미리 고른 항목을 쓴다. 고르지 않은 시험에서는 메뉴를 띄우지 않는다.
    #[cfg(test)]
    fn track_listed_command(
        &self, _hwnd: HWND, _point: POINT, actions: &[(MenuCommand, PCWSTR)],
    ) -> Result<Option<MenuCommand>> {
        let choice = TEST_POPUP_CHOICE.take();
        Ok(actions.iter().map(|(command, _)| *command).find(|command| Some(*command) == choice))
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_hangul_shortcuts_test.rs"]
mod tests;

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn n021_hangul_alias_keys_resolve_only_with_exact_modifiers() {
        let down = WM_KEYDOWN;
        let system = WM_SYSKEYDOWN;
        assert_eq!(hangul_alias(down, VK_F4.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::CloseTab)));
        assert_eq!(hangul_alias(down, VK_E.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::DeleteSelection)));
        assert_eq!(hangul_alias(down, VK_J.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::InsertPageBreak)));
        assert_eq!(hangul_alias(down, VK_F10.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::InsertSymbol)));
        assert_eq!(hangul_alias(system, VK_F10.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::InsertSymbol)));
        assert_eq!(hangul_alias(down, VK_T.0, true, true, false), Some(HangulAlias::Menu(MenuCommand::NewTab)));
        assert_eq!(hangul_alias(down, VK_L.0, true, false, true), Some(HangulAlias::Menu(MenuCommand::ParagraphLeft)));
        assert_eq!(hangul_alias(down, VK_C.0, true, false, true), Some(HangulAlias::Menu(MenuCommand::ParagraphCenter)));
        assert_eq!(hangul_alias(down, VK_T.0, true, false, true), Some(HangulAlias::Menu(MenuCommand::ParagraphDistribute)));
        assert_eq!(hangul_alias(system, VK_X.0, false, true, false), Some(HangulAlias::Menu(MenuCommand::Close)));
        assert_eq!(hangul_alias(system, VK_C.0, false, true, false), Some(HangulAlias::FormatCopy));
        assert_eq!(hangul_alias(system, VK_INSERT.0, false, true, false), Some(HangulAlias::InsertStrip));
        assert_eq!(hangul_alias(system, VK_DELETE.0, false, true, false), Some(HangulAlias::DeleteStrip));
        assert_eq!(hangul_alias(system, VK_RETURN.0, false, true, true), Some(HangulAlias::Menu(MenuCommand::InsertSectionBreak)));
        assert_eq!(hangul_alias(down, VK_M.0, false, false, false), Some(HangulAlias::BlockMerge));
        assert_eq!(hangul_alias(down, VK_S.0, false, false, false), Some(HangulAlias::BlockSplit));

        // 기존 단축키와 글자 입력은 그대로 둔다.
        assert_eq!(hangul_alias(down, VK_T.0, true, false, false), None);
        assert_eq!(hangul_alias(down, VK_E.0, true, false, true), None);
        assert_eq!(hangul_alias(down, VK_C.0, true, false, false), None);
        assert_eq!(hangul_alias(down, VK_X.0, true, false, false), None);
        assert_eq!(hangul_alias(down, VK_X.0, false, true, false), None);
        assert_eq!(hangul_alias(system, VK_M.0, false, true, false), None);
        assert_eq!(hangul_alias(system, VK_S.0, false, true, false), None);
        assert_eq!(hangul_alias(down, VK_RETURN.0, true, false, false), None);
        assert_eq!(hangul_alias(WM_KEYUP, VK_F4.0, true, false, false), None);
    }

    #[test]
    fn n021_chord_second_keys_leave_existing_prefix_keys_alone() {
        assert_eq!(chord_action(LEAD_N, VK_S.0), Some(ChordAction::Menu(MenuCommand::HideBodyPage)));
        assert_eq!(chord_action(LEAD_N, VK_H.0), Some(ChordAction::HeaderFooter));
        assert_eq!(chord_action(LEAD_K, VK_N.0), Some(ChordAction::Menu(MenuCommand::ParagraphNumbering)));
        assert_eq!(chord_action(LEAD_K, VK_B.0), Some(ChordAction::Menu(MenuCommand::AddBodyBookmark)));
        assert_eq!(chord_action(LEAD_G, VK_P.0), Some(ChordAction::Menu(MenuCommand::FitPage)));
        assert_eq!(chord_action(LEAD_G, VK_W.0), Some(ChordAction::Menu(MenuCommand::FitWidth)));
        for existing in [VK_E.0, VK_I.0, VK_M.0, VK_N.0, VK_P.0, VK_T.0] {
            assert_eq!(chord_action(LEAD_N, existing), None);
        }
        assert_eq!(chord_action(LEAD_K, windows::Win32::UI::Input::KeyboardAndMouse::VK_D.0), None);
        assert_eq!(chord_action(LEAD_G, VK_S.0), None);
    }

    #[test]
    fn n021_chord_expires_by_message_time_across_the_tick_wrap() {
        let started = Instant::now();
        let lead = u32::MAX - 100;
        assert!(!chord_expired(lead, started, u32::MAX));
        assert!(!chord_expired(lead, started, 398));
        assert!(chord_expired(lead, started, 399));
        // 시각 없는 합성 메시지는 방금 시작한 대기를 만료하지 않는다.
        assert!(!chord_expired(0, started, 1_000));
        assert!(chord_expired(0, started - Duration::from_millis(u64::from(CHORD_MS)), 1_000));
    }
}
