use super::{FileCommand, PREVIOUS_KEY_STATE, ProfileArea, ProfileDirectory, WindowState, pressed};
use jueony_editor_native::{DocumentError, DocumentVersion, TextPosition, view_preferences::CalendarStampFormat};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, VK_CONTROL, VK_D, VK_K, VK_LCONTROL, VK_MENU, VK_RCONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, PCWSTR, Result, w};

/// Hangul 2024's 날짜/시간 형식 dialog title (Ctrl+K,F).
const TITLE: &str = "날짜/시간";
const FORMAT: i32 = 610;
const PREVIEW: i32 = 611;
const REFRESH: i32 = 612;
const STATUS: i32 = 613;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const FAILED: isize = 3;
const LABELS: [&str; 5] = ["점 구분 날짜", "한글 날짜", "ISO 날짜", "시각", "날짜와 시각"];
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

    /// `ask`: 날짜/시간 형식 (Ctrl+K,F) asks for the format first; 날짜/시간 문자열 (Ctrl+K,D)
    /// puts in the last format used, as Hangul does.
    pub(super) fn insert_calendar_stamp(&self, hwnd: HWND, ask: bool) {
        let target = self.preview.borrow().calendar_stamp_target();
        let Ok(target) = target else {
            return self.set_notice(hwnd, "날짜·시간을 넣을 일반 본문 위치를 선택하세요.");
        };
        if !self.calendar_input_ready() {
            return self.set_notice(hwnd, "한글 입력이 끝난 뒤 날짜·시간을 넣으세요.");
        }
        let tab_epoch = self.manual_model_tab_epoch.get();
        let profile = self.view_profile.borrow().clone()
            .map(Ok).unwrap_or_else(|| ProfileDirectory::for_current_user(ProfileArea::ViewPreferences));
        let stored = profile.as_ref().ok().and_then(crate::preference_session::calendar_format);
        if !ask {
            let format = immediate_format(stored);
            let text = format_time(local_time(), format);
            let result = self.preview.borrow_mut().insert_calendar_stamp(target, &text);
            if let Err(error) = result {
                return self.set_notice(hwnd, calendar_error(error));
            }
            self.sync_active_tsf(&mut self.preview.borrow_mut());
            return self.refresh_file_view(hwnd);
        }
        let (format, text) = match choose(hwnd, stored) {
            Ok(Some(selection)) => selection,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "날짜·시간 창을 열 수 없습니다."),
        };
        if self.manual_model_tab_epoch.get() != tab_epoch || !self.calendar_input_ready() {
            return self.set_notice(hwnd, "문서나 입력 위치가 바뀌었습니다. 날짜·시간을 다시 선택하세요.");
        }
        let result = self.preview.borrow_mut().insert_calendar_stamp(target, &text);
        if let Err(error) = result {
            return self.set_notice(hwnd, calendar_error(error));
        }
        self.sync_active_tsf(&mut self.preview.borrow_mut());
        self.refresh_file_view(hwnd);
        let saved = profile.ok().is_some_and(|profile| crate::preference_session::save_calendar_format(&profile, format));
        if !saved {
            self.set_notice(hwnd, "날짜·시간을 넣었습니다. 마지막 형식을 저장하지 못했습니다.");
        }
    }
}

fn calendar_error(error: DocumentError) -> &'static str {
    match error {
        DocumentError::ProtectedDocument => "수정 금지 상태이거나 보호 정책을 확인할 수 없습니다.",
        DocumentError::StaleVersion | DocumentError::InvalidRange => "문서나 입력 위치가 바뀌었습니다. 날짜·시간을 다시 선택하세요.",
        _ => "현재 위치에 날짜·시간을 넣을 수 없습니다.",
    }
}

/// The format 날짜/시간 문자열 uses: the one last chosen in 날짜/시간 형식, else the default.
fn immediate_format(stored: Option<CalendarStampFormat>) -> CalendarStampFormat {
    stored.unwrap_or_default()
}

struct Choice {
    format: CalendarStampFormat,
    time: SYSTEMTIME,
    read_failed: bool,
}

/// Today as 2026-12-09, for 인쇄용 머리말/꼬리말.
pub(crate) fn today_iso() -> String {
    format_time(local_time(), CalendarStampFormat::DateIso)
}

pub(super) fn local_time() -> SYSTEMTIME {
    windows::core::link!("kernel32.dll" "system" fn GetLocalTime(time: *mut SYSTEMTIME) -> ());
    let mut time = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    time
}

fn format_time(time: SYSTEMTIME, format: CalendarStampFormat) -> String {
    let (year, month, day) = (time.wYear, time.wMonth, time.wDay);
    let (hour, minute, second) = (time.wHour, time.wMinute, time.wSecond);
    match format {
        CalendarStampFormat::DateDots => format!("{year:04}.{month:02}.{day:02}"),
        CalendarStampFormat::DateKorean => format!("{year}년 {month}월 {day}일"),
        CalendarStampFormat::DateIso => format!("{year:04}-{month:02}-{day:02}"),
        CalendarStampFormat::Time => format!("{hour:02}:{minute:02}:{second:02}"),
        CalendarStampFormat::DateTime => format!("{year:04}.{month:02}.{day:02} {hour:02}:{minute:02}:{second:02}"),
    }
}

fn choose(owner: HWND, format: Option<CalendarStampFormat>) -> Result<Option<(CalendarStampFormat, String)>> {
    let mut choice = Choice { format: format.unwrap_or_default(), time: local_time(), read_failed: format.is_none() };
    let template = template();
    let module = unsafe { GetModuleHandleW(None)? };
    let result = unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog_proc), LPARAM((&mut choice as *mut Choice) as isize))
    };
    match result {
        response if response == IDOK.0 as isize => Ok(Some((choice.format, format_time(choice.time, choice.format)))),
        response if response == IDCANCEL.0 as isize => Ok(None),
        FAILED => Err(Error::from_hresult(E_FAIL)),
        _ => Err(Error::from_thread()),
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(hwnd, STATE, data.0); }
        let initialized = unsafe { (data.0 as *const Choice).as_ref() }
            .is_some_and(|choice| initialize(hwnd, choice));
        if !initialized { let _ = unsafe { EndDialog(hwnd, FAILED) }; }
        return 1;
    }
    let id = word.0 as u16 as i32;
    if message == WM_CLOSE || (message == WM_COMMAND && id == IDCANCEL.0) {
        let _ = unsafe { EndDialog(hwnd, IDCANCEL.0 as isize) };
        return 1;
    }
    if message != WM_COMMAND { return 0; }
    let Some(choice) = (unsafe { (GetWindowLongPtrW(hwnd, STATE) as *mut Choice).as_mut() }) else { return 0; };
    match id {
        id if id == IDOK.0 => {
            let response = if let Some(format) = selected_format(hwnd) {
                choice.format = format;
                IDOK.0 as isize
            } else { FAILED };
            let _ = unsafe { EndDialog(hwnd, response) };
        }
        FORMAT | REFRESH => {
            if id == REFRESH { choice.time = local_time(); }
            if let Some(format) = selected_format(hwnd) {
                choice.format = format;
                if !update_preview(hwnd, choice) { let _ = unsafe { EndDialog(hwnd, FAILED) }; }
            }
        }
        _ => return 0,
    }
    1
}

fn initialize(hwnd: HWND, choice: &Choice) -> bool {
    let Ok(combo) = (unsafe { GetDlgItem(Some(hwnd), FORMAT) }) else { return false; };
    for (index, label) in LABELS.into_iter().enumerate() {
        let label: Vec<_> = label.encode_utf16().chain([0]).collect();
        if unsafe { SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize))) }.0 != index as isize {
            return false;
        }
    }
    let Some(index) = CalendarStampFormat::ALL.iter().position(|format| *format == choice.format) else { return false; };
    let selection = unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None) }.0;
    selection == index as isize && update_preview(hwnd, choice)
        && (!choice.read_failed || unsafe {
            SetDlgItemTextW(hwnd, STATUS, w!("저장한 형식을 읽을 수 없어 점 구분 날짜로 시작했습니다."))
        }.is_ok())
}

fn selected_format(hwnd: HWND) -> Option<CalendarStampFormat> {
    let combo = unsafe { GetDlgItem(Some(hwnd), FORMAT) }.ok()?;
    let index = usize::try_from(unsafe { SendMessageW(combo, CB_GETCURSEL, None, None) }.0).ok()?;
    CalendarStampFormat::ALL.get(index).copied()
}

fn update_preview(hwnd: HWND, choice: &Choice) -> bool {
    let text: Vec<_> = format_time(choice.time, choice.format).encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(hwnd, PREVIEW, PCWSTR(text.as_ptr())) }.is_ok()
}

fn template() -> Vec<u32> {
    const BUTTON: u16 = 0x80;
    const STATIC: u16 = 0x82;
    const COMBO: u16 = 0x85;
    let fields = [
        (u16::MAX, STATIC, [10, 13, 31, 12], 0, "형식"),
        (FORMAT as u16, COMBO, [47, 10, 168, 82], (WS_TABSTOP | WS_VSCROLL).0 | CBS_DROPDOWNLIST as u32, ""),
        (PREVIEW as u16, STATIC, [10, 39, 120, 14], 0, ""),
        (REFRESH as u16, BUTTON, [142, 35, 73, 18], WS_TABSTOP.0, "시각 새로고침"),
        (STATUS as u16, STATIC, [10, 60, 205, 15], 0, ""),
        (IDOK.0 as u16, BUTTON, [99, 84, 53, 16], WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32, "넣기"),
        (IDCANCEL.0 as u16, BUTTON, [162, 84, 53, 16], WS_TABSTOP.0, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, fields.len() as u16, 0, 0, 226, 110, 0, 0];
    units.extend(TITLE.encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, class, bounds, style, text) in fields {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, class]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use crate::window::{MenuCommand, Window, window_tabs_test::on_worker_desktop};
    use jueony_editor_native::{DocumentFormat, Paragraph, TextPosition, open};
    use std::{cell::{Cell, RefCell}, path::PathBuf};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetActiveWindow, SetFocus, SetKeyboardState, VK_RIGHT};

    const RESTART_PROFILE: &str = "JUEONY_CALENDAR_STAMP_RESTART_PROFILE";
    const TEST: &str = "window::window_calendar_stamp::tests::native_calendar_stamp_keeps_last_successful_format_across_restart";

    #[derive(Clone, Copy)]
    struct Response {
        initial: CalendarStampFormat,
        selected: CalendarStampFormat,
        accept: bool,
        read_failed: bool,
        deadline: Instant,
    }

    thread_local! {
        static RESPONSE: Cell<Option<Response>> = const { Cell::new(None) };
        static OBSERVED: RefCell<Option<std::result::Result<String, &'static str>>> = const { RefCell::new(None) };
    }

    fn command(hwnd: HWND, command: MenuCommand) {
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None); }
    }

    fn dialog_response(
        owner: HWND, initial: CalendarStampFormat, selected: CalendarStampFormat, accept: bool, read_failed: bool,
    ) -> String {
        dialog_response_with(owner, initial, selected, accept, read_failed, || command(owner, MenuCommand::InsertCalendarStamp))
    }

    fn dialog_response_with(
        owner: HWND, initial: CalendarStampFormat, selected: CalendarStampFormat, accept: bool, read_failed: bool,
        trigger: impl FnOnce(),
    ) -> String {
        RESPONSE.set(Some(Response { initial, selected, accept, read_failed, deadline: Instant::now() + Duration::from_secs(5) }));
        let timer = unsafe { SetTimer(Some(owner), 0x79b, 25, Some(answer)) };
        assert_ne!(timer, 0);
        trigger();
        let _ = unsafe { KillTimer(Some(owner), timer) };
        assert!(RESPONSE.take().is_none(), "date/time chooser did not open");
        OBSERVED.take().unwrap().unwrap()
    }

    fn dispatch(window: &Window, message: u32, key: u16, control: bool, flags: isize, time: u32) {
        struct Keyboard([u8; 256]);
        impl Drop for Keyboard {
            fn drop(&mut self) { let _ = unsafe { SetKeyboardState(&self.0) }; }
        }
        let mut previous = Keyboard([0; 256]);
        unsafe { GetKeyboardState(&mut previous.0).unwrap(); }
        let mut keys = previous.0;
        for key in [VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_SHIFT] {
            keys[usize::from(key.0)] = if control && (key == VK_CONTROL || key == VK_LCONTROL) { 0x80 } else { 0 };
        }
        unsafe { SetKeyboardState(&keys).unwrap(); }
        window.dispatch_message(&MSG {
            hwnd: window.hwnd, message, wParam: WPARAM(usize::from(key)), lParam: LPARAM(1 | flags), time, ..MSG::default()
        });
    }

    const KEY_UP: isize = PREVIOUS_KEY_STATE | ((1u32 << 31) as isize);

    fn arm_prefix(window: &Window, time: u32) {
        unsafe {
            let _ = SetActiveWindow(window.hwnd);
            let _ = SetFocus(Some(window.hwnd));
        }
        assert_eq!(unsafe { GetFocus() }, window.hwnd);
        dispatch(window, WM_KEYDOWN, VK_K.0, true, 0, time);
        dispatch(window, WM_KEYUP, VK_K.0, true, KEY_UP, time);
        dispatch(window, WM_KEYUP, VK_CONTROL.0, false, KEY_UP, time);
        assert!(window.state.calendar_prefix.get().is_some());
    }

    fn trigger_prefix(window: &Window) {
        let begin = u32::MAX - 10;
        arm_prefix(window, begin);
        dispatch(window, WM_KEYDOWN, VK_D.0, false, 0, 10);
        dispatch(window, WM_KEYDOWN, VK_D.0, false, PREVIOUS_KEY_STATE, 11);
        assert!(window.state.calendar_prefix.get().is_some_and(|prefix| prefix.date_key_pressed));
        dispatch(window, WM_KEYUP, VK_D.0, false, KEY_UP, 12);
        assert!(window.state.calendar_prefix.get().is_none());
        let mut queued = MSG::default();
        assert!(!unsafe { PeekMessageW(&mut queued, Some(window.hwnd), WM_CHAR, WM_CHAR, PM_REMOVE) }.as_bool());
    }

    unsafe extern "system" fn answer(owner: HWND, _: u32, _: usize, _: u32) {
        let Some(response) = RESPONSE.get() else { return; };
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return; };
        if dialog == owner || unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
        let mut title = [0; 64];
        let count = unsafe { GetWindowTextW(dialog, &mut title) } as usize;
        let is_calendar = String::from_utf16_lossy(&title[..count]) == TITLE;
        if !is_calendar && Instant::now() < response.deadline { return; }
        RESPONSE.take();
        let result = if is_calendar { inspect(dialog, response) } else { Err("unexpected dialog") };
        let id = if result.is_ok() && response.accept { IDOK } else { IDCANCEL };
        OBSERVED.set(Some(result));
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(id.0 as usize)), None); }
    }

    fn inspect(dialog: HWND, response: Response) -> std::result::Result<String, &'static str> {
        let combo = unsafe { GetDlgItem(Some(dialog), FORMAT) }.map_err(|_| "missing format dropdown")?;
        let text = |id| {
            let mut units = [0; 120];
            let count = unsafe { GetDlgItemTextW(dialog, id, &mut units) } as usize;
            String::from_utf16_lossy(&units[..count])
        };
        let has_warning = !text(STATUS).is_empty();
        if unsafe { SendMessageW(combo, CB_GETCOUNT, None, None) }.0 != CalendarStampFormat::ALL.len() as isize
            || selected_format(dialog) != Some(response.initial)
            || response.read_failed != has_warning
        {
            return Err("incorrect initial format, list, or status");
        }
        let index = CalendarStampFormat::ALL.iter().position(|format| *format == response.selected).ok_or("unknown format")?;
        unsafe {
            SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None);
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM((CBN_SELCHANGE as usize) << 16 | FORMAT as usize)),
                Some(LPARAM(combo.0 as isize)));
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(REFRESH as usize)), None);
        }
        let preview = text(PREVIEW);
        if selected_format(dialog) != Some(response.selected) || preview.is_empty() {
            return Err("selected format or preview was lost");
        }
        Ok(preview)
    }

    fn create_window() -> Window {
        let window = Window::create().unwrap();
        window.state.enable_document_tabs(window.hwnd).unwrap();
        unsafe {
            let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(window.hwnd));
        }
        window.draw_initial_frame().unwrap();
        window
    }

    #[test]
    fn native_calendar_stamp_keeps_last_successful_format_across_restart() {
        use CalendarStampFormat::{DateDots, DateIso, DateKorean, DateTime, Time};
        if std::env::var_os(RESTART_PROFILE).is_some() {
            on_worker_desktop(TEST, || {
                let path = PathBuf::from(std::env::var_os(RESTART_PROFILE).unwrap());
                MACRO_TEST_PROFILE.set(Some(path));
                let window = create_window();
                let before = window.state.preview.borrow().document_version();
                dialog_response(window.hwnd, DateTime, Time, false, false);
                assert_eq!(window.state.preview.borrow().document_version(), before);
                MACRO_TEST_PROFILE.set(None);
            });
            return;
        }
        on_worker_desktop(TEST, || {
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let window = create_window();
            let (owner, state) = (window.hwnd, &window.state);
            let settings = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap().ensure().unwrap();
            let preference = settings.join("calendar-format.json");
            let menu = unsafe { GetSubMenu(crate::document_menu::document_menu(owner), 1) };
            assert_ne!(unsafe { GetMenuState(menu, MenuCommand::InsertCalendarStamp as u32, MF_BYCOMMAND) }, u32::MAX);
            let initial = state.preview.borrow().document_version();
            dialog_response(owner, DateDots, DateIso, false, false);
            assert_eq!(state.preview.borrow().document_version(), initial);
            assert!(!preference.exists());

            arm_prefix(&window, 20);
            dispatch(&window, WM_KEYDOWN, VK_RIGHT.0, false, 0, 30);
            assert!(state.calendar_prefix.get().is_none());
            arm_prefix(&window, 40);
            dispatch(&window, WM_KEYDOWN, VK_D.0, false, 0, 540);
            assert!(state.calendar_prefix.get().is_none());
            dispatch(&window, WM_KEYUP, VK_D.0, false, KEY_UP, 541);
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, Some(owner), WM_CHAR, WM_CHAR, PM_REMOVE) }.as_bool() {
                window.dispatch_message(&message);
            }
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "d");
            command(owner, MenuCommand::Undo);
            assert!(!preference.exists());

            let mut editor = open();
            let blank = editor.create_document().unwrap();
            let paragraph = Paragraph { section: 0, index: 0 };
            let at = TextPosition { paragraph, byte: 0 };
            let original = "본문 한🙂";
            let seed = editor.paste_body(blank, at, at, original).unwrap().version;
            for (format, ext, initial, selected, id) in [
                (DocumentFormat::Hwp, "hwp", DateDots, DateKorean, "date-korean"),
                (DocumentFormat::Hwpx, "hwpx", DateKorean, DateTime, "date-time"),
            ] {
                let source = scratch.path().join(format!("source.{ext}"));
                let saved = scratch.path().join(format!("saved.{ext}"));
                let bytes = editor.encode_document(seed, format).unwrap();
                std::fs::write(&source, &bytes).unwrap();
                state.open_document_path(owner, source.clone());
                let before = state.preview.borrow().paragraph_snapshot().unwrap().version;
                arm_prefix(&window, 100);
                dispatch(&window, WM_KEYDOWN, VK_D.0, false, 0, 110);
                state.preview.borrow_mut().return_from_story(TextPosition { byte: original.len(), ..at });
                RESPONSE.set(Some(Response {
                    initial, selected, accept: false, read_failed: false, deadline: Instant::now() + Duration::from_secs(5),
                }));
                let timer = unsafe { SetTimer(Some(owner), 0x79b, 25, Some(answer)) };
                assert_ne!(timer, 0);
                dispatch(&window, WM_KEYUP, VK_D.0, false, KEY_UP, 120);
                let _ = unsafe { KillTimer(Some(owner), timer) };
                assert!(RESPONSE.take().is_some(), "the late caret opened the date/time chooser");
                assert_eq!(state.preview.borrow().document_version(), before);
                state.preview.borrow_mut().return_from_story(at);
                let text = dialog_response(owner, initial, selected, true, false);
                let expected = format!("{text}{original}");
                let snapshot = serde_json::from_slice::<serde_json::Value>(&std::fs::read(&preference).unwrap()).unwrap();
                assert_eq!(snapshot["format"], id);
                assert_eq!(snapshot["version"], 1);
                if selected == DateTime { assert_eq!(snapshot["extension"]["keep"], true); }
                {
                    let preview = state.preview.borrow();
                    let snapshot = preview.paragraph_snapshot().unwrap();
                    assert_eq!(snapshot.text, expected);
                    assert_eq!(snapshot.caret, text.len());
                    assert_eq!(snapshot.version.revision, before.revision + 1);
                }
                state.preview.borrow_mut().save_new_file(saved.clone()).unwrap();
                let reopened = editor.open_file(saved).unwrap();
                assert_eq!(editor.paragraph(reopened, paragraph), Ok(expected.as_str()));
                command(owner, MenuCommand::Undo);
                let undo = state.preview.borrow().document_version();
                assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, original);
                command(owner, MenuCommand::Undo);
                assert_eq!(state.preview.borrow().document_version(), undo);
                assert_eq!(std::fs::read(&source).unwrap(), bytes);
                if selected == DateKorean {
                    let mut current = snapshot;
                    current["extension"] = serde_json::json!({"keep": true});
                    std::fs::write(&preference, serde_json::to_vec(&current).unwrap()).unwrap();
                }
            }

            // Ctrl+K,D puts in 날짜/시간 문자열 at once, in the last format (날짜와 시각), with no dialog.
            let stored_bytes = std::fs::read(&preference).unwrap();
            let (before, caret, original_text) = {
                let preview = state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                (snapshot.version, snapshot.caret, snapshot.text.to_owned())
            };
            RESPONSE.set(Some(Response {
                initial: DateTime, selected: DateTime, accept: false, read_failed: false,
                deadline: Instant::now() + Duration::from_secs(5),
            }));
            let timer = unsafe { SetTimer(Some(owner), 0x79b, 25, Some(answer)) };
            trigger_prefix(&window);
            let _ = unsafe { KillTimer(Some(owner), timer) };
            assert!(RESPONSE.take().is_some(), "Ctrl+K,D opened a dialog");
            {
                let preview = state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                assert_eq!(snapshot.version.revision, before.revision + 1);
                assert_eq!(snapshot.caret, caret + "2026.12.12 10:00:00".len());
                assert_eq!(snapshot.text.len(), original_text.len() + "2026.12.12 10:00:00".len());
            }
            command(owner, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, original_text);
            assert_eq!(std::fs::read(&preference).unwrap(), stored_bytes);

            let reviewed_bytes = std::fs::read(&preference).unwrap();
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", TEST, "--nocapture"]).env(RESTART_PROFILE, scratch.path()).output().unwrap();
            let stdout = String::from_utf8_lossy(&child.stdout);
            assert!(child.status.success() && stdout.contains("1 passed"), "{stdout} {}", String::from_utf8_lossy(&child.stderr));
            assert_eq!(std::fs::read(&preference).unwrap(), reviewed_bytes);

            let future = br#"{"version":2,"format":"time","unknown":true}"#;
            std::fs::write(&preference, future).unwrap();
            let (before, caret, mut expected) = {
                let preview = state.preview.borrow();
                let snapshot = preview.paragraph_snapshot().unwrap();
                (snapshot.version, snapshot.caret, snapshot.text.to_owned())
            };
            let text = dialog_response(owner, DateDots, Time, true, true);
            expected.insert_str(caret, &text);
            let preview = state.preview.borrow();
            let snapshot = preview.paragraph_snapshot().unwrap();
            assert_eq!(snapshot.text, expected);
            assert_eq!(snapshot.caret, caret + text.len());
            assert_eq!(snapshot.version.revision, before.revision + 1);
            assert_eq!(preview.notice(), Some("날짜·시간을 넣었습니다. 마지막 형식을 저장하지 못했습니다."));
            assert_eq!(std::fs::read(&preference).unwrap(), future);
            MACRO_TEST_PROFILE.set(None);
        });
    }
}

#[cfg(test)]
mod immediate_tests {
    use super::*;

    #[test]
    fn calendar_stamp_now_uses_the_last_format_or_the_default() {
        assert_eq!(immediate_format(Some(CalendarStampFormat::Time)), CalendarStampFormat::Time);
        assert_eq!(immediate_format(Some(CalendarStampFormat::DateKorean)), CalendarStampFormat::DateKorean);
        assert_eq!(immediate_format(None), CalendarStampFormat::default());
        // Ctrl+K,F keeps the dialog, named as in Hangul 2024.
        assert_eq!(TITLE, "날짜/시간");
    }
}
