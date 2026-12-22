use super::{FileCommand, PREVIOUS_KEY_STATE, ProfileArea, ProfileDirectory, WindowState, pressed};
use crate::field_input_dialog::{DATE_FORMATS, Moment, format_date};
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};
use jueony_editor_native::{DocumentError, DocumentVersion, FieldInputSpec, TextPosition, view_preferences::CalendarDateStyle};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, VK_CONTROL, VK_D, VK_K, VK_LCONTROL, VK_MENU, VK_RCONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result};

/// Hangul 2024's 날짜/시간 형식 dialog title (Ctrl+K,F).
const TITLE: &str = "날짜/시간";
const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const COUNTRY: u16 = 610;
const ROWS: u16 = 611;
const AS_TEXT: u16 = 612;
const AS_CODE: u16 = 613;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const FAILED: isize = 3;
const PREFIX_MS: u32 = 500;

#[derive(Clone, Copy)]
pub(super) struct CalendarPrefix {
    target: (DocumentVersion, TextPosition),
    tab_epoch: u64,
    started: Instant,
    key_time: u32,
    date_key_pressed: bool,
}

impl CalendarPrefix {
    fn expired(self, key_time: u32) -> bool {
        if self.key_time == 0 || key_time == 0 {
            self.started.elapsed() >= Duration::from_millis(u64::from(PREFIX_MS))
        } else {
            key_time.wrapping_sub(self.key_time) >= PREFIX_MS
        }
    }
}

impl WindowState {
    pub(super) fn route_calendar_prefix(&self, hwnd: HWND, message: &MSG) -> bool {
        if message.hwnd != hwnd { return false; }
        let key = message.wParam.0 as u16;
        match message.message {
            WM_KEYDOWN => self.calendar_prefix_keydown(hwnd, key, message.lParam.0, message.time),
            WM_KEYUP if key == VK_D.0 && self.calendar_prefix.get().is_some_and(|prefix| prefix.date_key_pressed) => {
                let Some(prefix) = self.calendar_prefix.take() else { return false; };
                if self.calendar_prefix_matches(hwnd, prefix) {
                    // Hangul's 날짜/시간 문자열 goes in at once, in the last 날짜/시간 형식.
                    self.run_file_command(hwnd, FileCommand::InsertCalendarStampNow);
                }
                true
            }
            WM_SYSKEYDOWN => {
                self.cancel_calendar_prefix();
                false
            }
            _ => false,
        }
    }

    fn calendar_prefix_keydown(&self, hwnd: HWND, key: u16, flags: isize, key_time: u32) -> bool {
        let prefix = self.calendar_prefix.take();
        if prefix.is_none() && key != VK_K.0 { return false; }
        let repeated = flags & PREVIOUS_KEY_STATE != 0;
        let control = pressed(VK_CONTROL.0);
        let shifted_or_alt = pressed(VK_SHIFT.0) || pressed(VK_MENU.0) || flags & (1 << 29) != 0;
        let starts_prefix = key == VK_K.0 && control && !shifted_or_alt;

        if let Some(mut prefix) = prefix {
            if prefix.date_key_pressed && key == VK_D.0 && repeated && !control && !shifted_or_alt {
                self.calendar_prefix.set(Some(prefix));
                return true;
            }
            if !prefix.date_key_pressed && !prefix.expired(key_time) {
                if [VK_CONTROL.0, VK_LCONTROL.0, VK_RCONTROL.0].contains(&key) || (starts_prefix && repeated) {
                    self.calendar_prefix.set(Some(prefix));
                    return starts_prefix;
                }
                if key == VK_D.0 && !control && !shifted_or_alt && !repeated && self.calendar_prefix_matches(hwnd, prefix) {
                    prefix.date_key_pressed = true;
                    self.calendar_prefix.set(Some(prefix));
                    return true;
                }
            }
        }
        if !starts_prefix || repeated || !self.calendar_prefix_ready(hwnd) || !self.drain_tsf(hwnd, false) {
            return false;
        }
        let target = self.preview.try_borrow().ok().and_then(|preview| preview.calendar_stamp_target().ok());
        let Some(target) = target else { return false; };
        self.calendar_prefix.set(Some(CalendarPrefix {
            target, tab_epoch: self.manual_model_tab_epoch.get(), started: Instant::now(), key_time, date_key_pressed: false,
        }));
        true
    }

    fn calendar_prefix_ready(&self, hwnd: HWND) -> bool {
        (unsafe { GetFocus() == hwnd }) && !self.file_prompt.get()
            && self.rectangle_caret.get().is_none() && self.group_text_highlight.borrow().is_none()
            && self.paint_error.get().is_none() && !self.find_dialog_is_open()
            && self.calendar_input_ready()
    }

    fn calendar_prefix_matches(&self, hwnd: HWND, prefix: CalendarPrefix) -> bool {
        self.calendar_prefix_ready(hwnd) && self.manual_model_tab_epoch.get() == prefix.tab_epoch
            && self.preview.try_borrow().is_ok_and(|preview| preview.calendar_stamp_target().ok() == Some(prefix.target))
    }

    fn calendar_input_ready(&self) -> bool {
        self.tsf.try_borrow().is_ok_and(|slot| {
            slot.as_ref().is_none_or(|session| !session.lock_is_active() && session.document_change_ready())
        })
    }

    pub(super) fn cancel_calendar_prefix(&self) {
        self.calendar_prefix.set(None);
    }

    /// `ask`: 날짜/시간 형식 (Ctrl+K,F) asks for the 기본 형식 and 입력 형식 first and, as Hangul's
    /// 설정 does, puts today in at once as text or as a date code; the choice is kept for
    /// 날짜/시간 문자열 and 날짜/시간 코드. 날짜/시간 문자열 (Ctrl+K,D) puts in the text of the last
    /// format, with no dialog.
    pub(super) fn insert_calendar_stamp(&self, hwnd: HWND, ask: bool) {
        let target = self.preview.borrow().calendar_stamp_target();
        let Ok(target) = target else {
            return self.set_notice(hwnd, "날짜·시간을 넣을 일반 본문 위치를 선택하세요.");
        };
        if !self.calendar_input_ready() {
            return self.set_notice(hwnd, "한글 입력이 끝난 뒤 날짜·시간을 넣으세요.");
        }
        let tab_epoch = self.manual_model_tab_epoch.get();
        let profile = self.calendar_profile();
        let stored = profile.as_ref().ok().and_then(crate::preference_session::calendar_style);
        if !ask {
            let text = format_date(usize::from(stored.unwrap_or_default().row), Moment::from(local_time()));
            let result = self.preview.borrow_mut().insert_calendar_stamp(target, &text);
            if let Err(error) = result {
                return self.set_notice(hwnd, calendar_error(error));
            }
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            return self.refresh_file_view(hwnd);
        }
        self.file_prompt.set(true);
        let chosen = choose(hwnd, stored.unwrap_or_default());
        self.file_prompt.set(false);
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(hwnd)) };
        let style = match chosen {
            Ok(Some(style)) => style,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "날짜·시간 창을 열 수 없습니다."),
        };
        if self.manual_model_tab_epoch.get() != tab_epoch || !self.calendar_input_ready() {
            return self.set_notice(hwnd, "문서나 입력 위치가 바뀌었습니다. 날짜·시간을 다시 선택하세요.");
        }
        let moment = Moment::from(local_time());
        let result = if style.code {
            self.preview.borrow_mut().insert_field_input(&date_code(Some(style), moment), false)
        } else {
            self.preview.borrow_mut().insert_calendar_stamp(target, &format_date(usize::from(style.row), moment))
        };
        if let Err(error) = result {
            return self.set_notice(hwnd, calendar_error(error));
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        let saved = profile.ok().is_some_and(|profile| crate::preference_session::save_calendar_style(&profile, style));
        if !saved {
            self.set_notice(hwnd, "날짜·시간을 넣었습니다. 마지막 형식을 저장하지 못했습니다.");
        }
    }

    /// 날짜/시간 코드 (Ctrl+K,C): Hangul's date code (a DATE field showing today) in the last
    /// 날짜/시간 형식, with no dialog. Hangul shows the current date in it whenever it opens the file.
    pub(super) fn insert_calendar_code(&self, hwnd: HWND) {
        // The file command runner has already taken the prompt flag, so it is not asked here.
        if self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        if !self.preview.borrow().inserts_in_cell() && !self.preview.borrow().can_insert_document() {
            return self.set_notice(hwnd, "날짜 코드는 본문의 캐럿 자리에 넣습니다. 블록을 풀고 본문에 캐럿을 두세요.");
        }
        let stored = self.calendar_profile().ok().and_then(|profile| crate::preference_session::calendar_style(&profile));
        let result = self.preview.borrow_mut().insert_field_input(&date_code(stored, Moment::from(local_time())), false);
        match result {
            Ok(()) => {
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
            }
            Err(error) => self.set_notice(hwnd, calendar_error(error)),
        }
    }

    fn calendar_profile(&self) -> std::result::Result<ProfileDirectory, crate::profile_directory::ProfileError> {
        self.view_profile.borrow().clone().map(Ok).unwrap_or_else(|| ProfileDirectory::for_current_user(ProfileArea::ViewPreferences))
    }
}

fn calendar_error(error: DocumentError) -> &'static str {
    match error {
        DocumentError::ProtectedDocument => "수정 금지 상태이거나 보호 정책을 확인할 수 없습니다.",
        DocumentError::StaleVersion | DocumentError::InvalidRange => "문서나 입력 위치가 바뀌었습니다. 날짜·시간을 다시 선택하세요.",
        _ => "현재 위치에 날짜·시간을 넣을 수 없습니다.",
    }
}

/// The date code Hangul 2024 writes for the 날짜/시간 형식 chosen last. Before any was chosen
/// Hangul writes its first format in the short form `:1년 2월 3일`; once a format is chosen the
/// command is the same as 작성한 날짜's for that format (both read from files Hangul saved).
fn date_code(style: Option<CalendarDateStyle>, moment: Moment) -> FieldInputSpec {
    let row = style.map_or(0, |style| usize::from(style.row)).min(DATE_FORMATS.len() - 1);
    let (command, format) = match style {
        Some(_) => DATE_FORMATS[row],
        None => (FIRST_DATE_CODE, DATE_FORMATS[0].1),
    };
    FieldInputSpec::Date { command: command.to_owned(), format: format.to_owned(), shown: format_date(row, moment) }
}

/// Hangul's date code command before a 날짜/시간 형식 is chosen.
const FIRST_DATE_CODE: &str = ":1년 2월 3일";

/// The 날짜/시간 row a date code's command names: the first for Hangul's command before a format
/// was chosen and for a command of no row.
fn date_code_row(command: &str) -> usize {
    DATE_FORMATS.iter().position(|(known, _)| *known == command).unwrap_or(0)
}

/// 고치기 on a 날짜/시간 코드, as Hangul 2024 (12-14): the 날짜/시간 window with the code's row
/// chosen and 코드로 넣기 on. Returns what 설정 changes, or None when nothing does.
pub(super) fn modify_date_code(owner: HWND, code: &FieldInputSpec, editable: bool) -> Result<Option<jueony_editor_native::ModifyData>> {
    let FieldInputSpec::Date { command, .. } = code else { return Ok(None) };
    let row = u8::try_from(date_code_row(command)).unwrap_or(0);
    let chosen = choose(owner, CalendarDateStyle { row, code: true })?;
    Ok(chosen.and_then(|style| date_code_change(code, editable, style, Moment::from(local_time()))))
}

/// What 설정 does to the date code `code`: 코드로 넣기 on another row writes that row's command
/// and today's date in it; 문자열로 넣기 leaves the date as plain text in place of the code
/// (measured in Hangul 2024 on 12-14). The same row as code changes nothing.
fn date_code_change(code: &FieldInputSpec, editable: bool, style: CalendarDateStyle, moment: Moment) -> Option<jueony_editor_native::ModifyData> {
    use jueony_editor_native::ModifyData;
    let FieldInputSpec::Date { command, .. } = code else { return None };
    let row = usize::from(style.row).min(DATE_FORMATS.len() - 1);
    if !style.code {
        return Some(ModifyData::DateText { text: format_date(row, moment) });
    }
    if row == date_code_row(command) {
        return None;
    }
    let (command, format) = DATE_FORMATS[row];
    let field = FieldInputSpec::Date { command: command.to_owned(), format: format.to_owned(), shown: format_date(row, moment) };
    Some(ModifyData::Field { field, editable })
}

/// Today as 2026-12-09, for 인쇄용 머리말/꼬리말.
pub(crate) fn today_iso() -> String {
    let time = local_time();
    format!("{:04}-{:02}-{:02}", time.wYear, time.wMonth, time.wDay)
}

pub(super) fn local_time() -> SYSTEMTIME {
    windows::core::link!("kernel32.dll" "system" fn GetLocalTime(time: *mut SYSTEMTIME) -> ());
    let mut time = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    time
}

// Positions follow Hangul 2024's 날짜/시간 (373 x 456 with its title bar), read from its
// accessibility tree: 국가 선택 and the 기본 형식 list on the left over 입력 형식, buttons right.
static LAYOUT: Layout = Layout { width: 371, height: 424, controls: &CONTROLS, decor: &[Decor::Frame([26, 331, 230, 73])] };

static CONTROLS: [Control; 8] = [
    c(SET, Kind::DefaultButton, [279, 10, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [279, 44, 80, 28], "취소"),
    c(0, Kind::Label, [29, 28, 52, 20], "국가 선택(&N)"),
    c(COUNTRY, Kind::Combo, [82, 26, 171, 24], ""),
    c(ROWS, Kind::List, [26, 53, 230, 272], ""),
    c(0, Kind::Label, [36, 336, 120, 18], "입력 형식"),
    c(AS_TEXT, Kind::Radio, [41, 356, 150, 18], "문자열로 넣기(&S)"),
    c(AS_CODE, Kind::Radio, [41, 380, 150, 18], "코드로 넣기(&C)"),
];

struct Choice {
    style: CalendarDateStyle,
    rows: Vec<String>,
    chosen: Option<CalendarDateStyle>,
}

/// 날짜/시간 형식: the 기본 형식 rows (today in each of Hangul's 15 formats) and 입력 형식, starting
/// from `style`. Returns the choice when 설정 is pressed.
fn choose(owner: HWND, style: CalendarDateStyle) -> Result<Option<CalendarDateStyle>> {
    let moment = Moment::from(local_time());
    let mut choice = Choice { style, rows: (0..DATE_FORMATS.len()).map(|row| format_date(row, moment)).collect(), chosen: None };
    let template = hd::template(TITLE, &LAYOUT);
    let module = unsafe { GetModuleHandleW(None)? };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog_proc), LPARAM((&mut choice as *mut Choice) as isize))
    };
    match result {
        -1 => Err(Error::from_thread()),
        FAILED => Err(Error::from_hresult(E_FAIL)),
        _ => Ok(choice.chosen),
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(hwnd, STATE, data.0); }
        let owner = unsafe { GetParent(hwnd) }.ok();
        hd::place(hwnd, owner, &LAYOUT);
        let initialized = unsafe { (data.0 as *const Choice).as_ref() }.is_some_and(|choice| initialize(hwnd, choice));
        if !initialized { let _ = unsafe { EndDialog(hwnd, FAILED) }; }
        return 1;
    }
    if let Some(result) = hd::handle(hwnd, message, word, data) {
        return result;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    if message == WM_CLOSE || (message == WM_COMMAND && id == CANCEL) {
        let _ = unsafe { EndDialog(hwnd, IDCANCEL.0 as isize) };
        return 1;
    }
    if message != WM_COMMAND { return 0; }
    let Some(choice) = (unsafe { (GetWindowLongPtrW(hwnd, STATE) as *mut Choice).as_mut() }) else { return 0; };
    // 설정, or a double click on a 기본 형식 row as in Hangul's list.
    if id == SET || (id == ROWS && code == LBN_DBLCLK as u16) {
        let Some(style) = selected_style(hwnd) else { return 1 };
        choice.style = style;
        choice.chosen = Some(style);
        let _ = unsafe { EndDialog(hwnd, IDOK.0 as isize) };
        return 1;
    }
    0
}

/// 국가 선택's entries, in Hangul 2024's order (read from its dialog). Hangul 2024 showed the same
/// 15 rows for each and wrote the same command (DateNation KOR) whichever was chosen, so the
/// choice changes neither here.
const COUNTRIES: [&str; 5] = ["한국", "미국", "일본", "중국", "대만"];

fn initialize(hwnd: HWND, choice: &Choice) -> bool {
    hd::fill_combo(hwnd, COUNTRY, &COUNTRIES, 0);
    let Ok(list) = (unsafe { GetDlgItem(Some(hwnd), i32::from(ROWS)) }) else { return false };
    for (index, row) in choice.rows.iter().enumerate() {
        let wide: Vec<u16> = row.encode_utf16().chain([0]).collect();
        if unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) }.0 != index as isize {
            return false;
        }
    }
    let row = usize::from(choice.style.row).min(choice.rows.len().saturating_sub(1));
    let selected = unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) }.0 == row as isize;
    let radio = if choice.style.code { AS_CODE } else { AS_TEXT };
    selected && unsafe { windows::Win32::UI::Controls::CheckRadioButton(hwnd, i32::from(AS_TEXT), i32::from(AS_CODE), i32::from(radio)) }.is_ok()
}

fn selected_style(hwnd: HWND) -> Option<CalendarDateStyle> {
    let list = unsafe { GetDlgItem(Some(hwnd), i32::from(ROWS)) }.ok()?;
    let row = u8::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()?;
    let code = unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(hwnd, i32::from(AS_CODE)) } == windows::Win32::UI::Controls::BST_CHECKED.0;
    (row < CalendarDateStyle::ROWS).then_some(CalendarDateStyle { row, code })
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use crate::window::{MenuCommand, Window, window_tabs_test::on_worker_desktop};
    use std::cell::{Cell, RefCell};

    const TEST: &str = "window::window_calendar_stamp::tests::native_date_style_inserts_text_or_a_code_and_is_kept";

    thread_local! {
        static PICK: Cell<Option<(CalendarDateStyle, CalendarDateStyle)>> = const { Cell::new(None) };
        static OBSERVED: RefCell<Option<std::result::Result<(), &'static str>>> = const { RefCell::new(None) };
    }

    fn command(hwnd: HWND, command: MenuCommand) {
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
    }

    unsafe extern "system" fn answer(owner: HWND, _: u32, _: usize, _: u32) {
        let Some((initial, pick)) = PICK.get() else { return; };
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return; };
        if dialog == owner { return; }
        let mut title = [0; 64];
        let count = unsafe { GetWindowTextW(dialog, &mut title) } as usize;
        if String::from_utf16_lossy(&title[..count]) != TITLE { return; }
        PICK.take();
        let list = unsafe { GetDlgItem(Some(dialog), i32::from(ROWS)) }.unwrap();
        let rows = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0;
        let result = if rows != DATE_FORMATS.len() as isize || selected_style(dialog) != Some(initial) {
            Err("incorrect rows or initial choice")
        } else {
            unsafe {
                SendMessageW(list, LB_SETCURSEL, Some(WPARAM(usize::from(pick.row))), None);
                let radio = if pick.code { AS_CODE } else { AS_TEXT };
                let _ = windows::Win32::UI::Controls::CheckRadioButton(dialog, i32::from(AS_TEXT), i32::from(AS_CODE), i32::from(radio));
            }
            Ok(())
        };
        OBSERVED.set(Some(result));
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(usize::from(SET))), None); }
    }

    #[test]
    fn native_date_style_inserts_text_or_a_code_and_is_kept() {
        on_worker_desktop(TEST, || {
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let window = Window::create().unwrap();
            window.state.enable_document_tabs(window.hwnd).unwrap();
            window.draw_initial_frame().unwrap();
            let (owner, state) = (window.hwnd, &window.state);
            let text = |state: &WindowState| state.preview.borrow().paragraph_snapshot().unwrap().text.to_owned();
            let today = |row: usize| format_date(row, Moment::from(local_time()));

            // Before any choice, Ctrl+K,D writes Hangul's first format.
            command(owner, MenuCommand::InsertCalendarStampNow);
            assert_eq!(text(state), today(0));
            command(owner, MenuCommand::Undo);

            let pick = CalendarDateStyle { row: 11, code: true };
            PICK.set(Some((CalendarDateStyle::default(), pick)));
            let timer = unsafe { SetTimer(Some(owner), 0x79c, 25, Some(answer)) };
            command(owner, MenuCommand::InsertCalendarStamp);
            let _ = unsafe { KillTimer(Some(owner), timer) };
            assert_eq!(OBSERVED.take(), Some(Ok(())));
            assert_eq!(text(state), today(11), "설정 with 코드로 넣기 puts in a date code");
            let settings = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap().ensure().unwrap();
            let stored: serde_json::Value = serde_json::from_slice(&std::fs::read(settings.join("calendar-format.json")).unwrap()).unwrap();
            assert_eq!(stored["style"], serde_json::json!({"row": 11, "code": true}));

            command(owner, MenuCommand::InsertCalendarCode);
            command(owner, MenuCommand::InsertCalendarStampNow);
            assert_eq!(text(state), today(11).repeat(3));
            MACRO_TEST_PROFILE.set(None);
        });
    }
}

#[cfg(test)]
mod date_code_tests {
    use super::*;

    const SUNDAY: Moment = Moment { year: 2026, month: 12, day: 13, weekday: 0, hour: 3, minute: 53 };

    #[test]
    fn the_date_code_follows_hangul_before_and_after_a_format_is_chosen() {
        assert_eq!(date_code(None, SUNDAY), FieldInputSpec::Date {
            command: ":1년 2월 3일".into(), format: "YYYY년 M월 D일".into(), shown: "2026년 12월 13일".into(),
        });
        let chosen = |row| date_code(Some(CalendarDateStyle { row, code: true }), SUNDAY);
        assert_eq!(chosen(0), FieldInputSpec::Date {
            command: r"\:1년 2월 3일;0;".into(), format: "YYYY년 M월 D일".into(), shown: "2026년 12월 13일".into(),
        });
        assert_eq!(chosen(5), FieldInputSpec::Date {
            command: r"\:!-2-3 7 4\:05;0;".into(), format: "YY-M-D a h:mm".into(), shown: "26-12-13 오전 3:53".into(),
        });
        assert_eq!(chosen(14), FieldInputSpec::Date { command: r"t\:;0;".into(), format: "t".into(), shown: "오전 3:53".into() });
        // The dialog keeps Hangul's title and its 15 기본 형식 rows.
        assert_eq!(TITLE, "날짜/시간");
        assert_eq!(usize::from(CalendarDateStyle::ROWS), DATE_FORMATS.len());
    }

    #[test]
    fn a_date_code_shows_after_reopening_what_its_row_shows_today() {
        // Opening refreshes each 날짜/시간 코드 from its command (the wrapper's reading of Hangul's
        // commands); it must agree with the row the code was put in from.
        let evening = Moment { year: 2027, month: 3, day: 5, weekday: 5, hour: 21, minute: 7 };
        for moment in [SUNDAY, evening] {
            let local = rhwp_wrap::LocalMoment {
                year: moment.year, month: moment.month, day: moment.day, weekday: moment.weekday, hour: moment.hour, minute: moment.minute,
            };
            for (row, (command, _)) in DATE_FORMATS.iter().enumerate() {
                assert_eq!(rhwp_wrap::date_code_text(command, local), Some(format_date(row, moment)), "{command}");
            }
            assert_eq!(rhwp_wrap::date_code_text(FIRST_DATE_CODE, local), Some(format_date(0, moment)));
        }
    }

    /// 고치기 on a date code (Hangul 2024, 12-14): its row is chosen, 설정 with 코드로 넣기 on
    /// another row writes that row's command, and 문자열로 넣기 leaves the date as text.
    #[test]
    fn modify_changes_a_date_code_s_row_or_leaves_its_date_as_text() {
        use jueony_editor_native::ModifyData;
        let first = date_code(None, SUNDAY);
        let FieldInputSpec::Date { command, .. } = &first else { unreachable!() };
        assert_eq!(date_code_row(command), 0);
        assert_eq!(date_code_row(DATE_FORMATS[12].0), 12);
        assert_eq!(date_code_change(&first, false, CalendarDateStyle { row: 0, code: true }, SUNDAY), None, "the same row");
        assert_eq!(date_code_change(&first, false, CalendarDateStyle { row: 3, code: true }, SUNDAY), Some(ModifyData::Field {
            field: FieldInputSpec::Date { command: r"\:1. 2. 3.;0;".into(), format: "YYYY. M. D.".into(), shown: "2026. 12. 13.".into() },
            editable: false,
        }));
        assert_eq!(date_code_change(&first, false, CalendarDateStyle { row: 3, code: false }, SUNDAY),
            Some(ModifyData::DateText { text: "2026. 12. 13.".into() }));
        let other = FieldInputSpec::Path { command: "$F".into(), shown: String::new() };
        assert_eq!(date_code_change(&other, false, CalendarDateStyle { row: 3, code: true }, SUNDAY), None);
    }

    #[test]
    fn the_country_list_is_hangul_s() {
        assert_eq!(COUNTRIES, ["한국", "미국", "일본", "중국", "대만"]);
    }
}
