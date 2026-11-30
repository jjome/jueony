use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::WindowsAndMessaging::{
            CallNextHookEx, GW_OWNER, GetDlgItem, GetWindow,
            GetWindowTextLengthW, GetWindowTextW, HCBT_ACTIVATE, IDCANCEL, IDOK, LBN_SELCHANGE,
            LB_GETCOUNT, LB_GETTEXT, LB_SETCURSEL, LB_SETSEL, MSG, PostMessageW, SendMessageW,
            KillTimer, SetDlgItemTextW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT, WH_GETMESSAGE,
            WM_APP, WM_CLOSE, WM_COMMAND,
        },
    },
    core::{PCWSTR},
};

pub fn drive<T>(owner: HWND, multiple: bool, decide: impl FnMut() -> bool + 'static, invoke: impl FnOnce() -> T) -> (T, u8) {
    drive_reference(owner, Scenario {
        files: if multiple { 2 } else { 1 },
        hits: if multiple { 2 } else { 1 },
        selection: if multiple { 1 } else { 0 },
        expected_rows: &[],
        verify_stale_query: false,
        insufficient_status: None,
        needle: "둘째 쪽 한글",
        label: "sample.pdf",
        location: "2쪽",
        excluded: &["other.pdf", "Gamma Three", "Alpha One"],
    }, decide, invoke)
}

#[derive(Clone, Copy)]
pub struct Scenario {
    pub files: isize,
    pub hits: isize,
    pub selection: usize,
    pub expected_rows: &'static [&'static str],
    pub verify_stale_query: bool,
    pub insufficient_status: Option<&'static str>,
    pub needle: &'static str,
    pub label: &'static str,
    pub location: &'static str,
    pub excluded: &'static [&'static str],
}

thread_local! {
    pub(super) static OPEN_NATIVE_ORIGINAL: Cell<bool> = const { Cell::new(false) };
}

pub fn drive_reference<T>(
    owner: HWND, scenario: Scenario, decide: impl FnMut() -> bool + 'static, invoke: impl FnOnce() -> T,
) -> (T, u8) {
    OWNER.set(owner);
    PASSED.set(0);
    DRIVE.set(Some((scenario, Box::new(decide))));
    let thread = unsafe { GetCurrentThreadId() };
    let activate_hook = unsafe { SetWindowsHookExW(WH_CBT, Some(activate), None, thread) }.unwrap();
    let message_hook = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(message), None, thread) }.unwrap();
    let result = invoke();
    unsafe {
        UnhookWindowsHookEx(message_hook).unwrap();
        UnhookWindowsHookEx(activate_hook).unwrap();
    }
    DRIVE.take();
    (result, PASSED.get())
}

pub fn drive_refresh_and_cancel<T>(
    owner: HWND, scenario: Scenario, replace: impl FnOnce() -> bool + 'static,
    refreshed_query: &'static str, invoke: impl FnOnce() -> T,
) -> (T, u8) {
    REFRESH.set(Some((Box::new(replace), refreshed_query)));
    let result = drive_reference(owner, scenario, || false, invoke);
    REFRESH.take();
    REFRESH_PENDING.set(false);
    result
}

pub fn with_first_linked_file<T>(invoke: impl FnOnce() -> T) -> T {
    FIRST_LINKED_FILE.set(true);
    let result = invoke();
    FIRST_LINKED_FILE.set(false);
    result
}

pub fn with_question<T>(question: &'static str, invoke: impl FnOnce() -> T) -> T {
    QUESTION.set(Some(question));
    let result = invoke();
    QUESTION.set(None);
    result
}

pub fn with_background_search<T>(invoke: impl FnOnce() -> T) -> T {
    BACKGROUND_SEARCH.set(true);
    let result = invoke();
    BACKGROUND_SEARCH.set(false);
    SEARCH_DEADLINE.set(None);
    result
}

// `TEST_REVIEW_WORK_AREA` exists only in the isolated-desktop test build.
#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub fn with_constrained_review<T>(area: windows::Win32::Foundation::RECT, invoke: impl FnOnce() -> T) -> T {
    use crate::reference_review_dialog::TEST_REVIEW_WORK_AREA;
    let previous = TEST_REVIEW_WORK_AREA.replace(Some(area));
    let result = invoke();
    TEST_REVIEW_WORK_AREA.set(previous);
    result
}

pub fn with_selected_search<T>(inspect: impl FnOnce(HWND) + 'static, invoke: impl FnOnce() -> T) -> T {
    with_refreshed_selection(move |dialog| { inspect(dialog); false }, None, invoke)
}

pub fn with_refreshed_selection<T>(
    inspect: impl FnOnce(HWND) -> bool + 'static, review: Option<Scenario>, invoke: impl FnOnce() -> T,
) -> T {
    SELECTED_SEARCH.set(Some((Box::new(inspect), review)));
    let result = invoke();
    assert!(SELECTED_SEARCH.take().is_none(), "search selection was not reached");
    result
}

pub fn with_file_input<T>(input: impl FnOnce(HWND) + 'static, invoke: impl FnOnce() -> T) -> T {
    FILE_INPUT.set(Some(Box::new(input)));
    let result = invoke();
    assert!(FILE_INPUT.take().is_none(), "reference browser never received file input");
    result
}

pub fn drive_close_search<T>(owner: HWND, scenario: Scenario, invoke: impl FnOnce() -> T) -> (T, u8) {
    CLOSE_SEARCH.set(true);
    let result = drive_reference(owner, scenario, || false, invoke);
    CLOSE_SEARCH.set(false);
    result
}

const CHECK: u32 = WM_APP + 91;
const SEARCH_POLL: usize = 0x4a45;
thread_local! {
    static SELECTED_SEARCH: RefCell<Option<(Box<dyn FnOnce(HWND) -> bool>, Option<Scenario>)>> = const { RefCell::new(None) };
    static OWNER: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static PASSED: Cell<u8> = const { Cell::new(0) };
    static FIRST_LINKED_FILE: Cell<bool> = const { Cell::new(false) };
    static QUESTION: Cell<Option<&'static str>> = const { Cell::new(None) };
    static BACKGROUND_SEARCH: Cell<bool> = const { Cell::new(false) };
    static SEARCH_DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static FILE_INPUT: Cell<Option<Box<dyn FnOnce(HWND)>>> = const { Cell::new(None) };
    static CLOSE_SEARCH: Cell<bool> = const { Cell::new(false) };
    static DRIVE: RefCell<Option<(Scenario, Box<dyn FnMut() -> bool>)>> = const { RefCell::new(None) };
    static REFRESH_PENDING: Cell<bool> = const { Cell::new(false) };
    static REFRESH: Cell<Option<(Box<dyn FnOnce() -> bool>, &'static str)>> = const { Cell::new(None) };
}

windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);

fn control(dialog: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(Some(dialog), id) }.unwrap_or_default()
}

fn text(window: HWND) -> String {
    let mut buffer = vec![0; unsafe { GetWindowTextLengthW(window) } as usize + 1];
    let count = unsafe { GetWindowTextW(window, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..count])
}

fn command(dialog: HWND, id: i32, notification: u32) {
    unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM((notification as usize) << 16 | id as usize)),
        Some(LPARAM(control(dialog, id).0 as isize))) };
}

fn row_text(list: HWND, index: usize) -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::LB_GETTEXTLEN;
    let size = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(index)), None) }.0;
    if size <= 0 {
        return None;
    }
    let mut row = vec![0; size as usize + 1];
    let count = unsafe { SendMessageW(list, LB_GETTEXT, Some(WPARAM(index)),
        Some(LPARAM(row.as_mut_ptr() as isize))) }.0;
    (count == size).then(|| String::from_utf16_lossy(&row[..size as usize]))
}

fn put_query(dialog: HWND, value: &str) -> bool {
    let query: Vec<_> = value.encode_utf16().chain([0]).collect();
    unsafe { SetDlgItemTextW(dialog, 107, PCWSTR(query.as_ptr())) }.is_ok()
}

fn arm_search_poll(dialog: HWND) -> bool {
    if unsafe { SetTimer(Some(dialog), SEARCH_POLL, 25, Some(poll_search)) } == 0 {
        return false;
    }
    SEARCH_DEADLINE.set(Some(Instant::now() + Duration::from_secs(5)));
    true
}

unsafe extern "system" fn poll_search(dialog: HWND, _: u32, timer: usize, _: u32) {
    let rows = unsafe { SendMessageW(control(dialog, 109), LB_GETCOUNT, None, None) }.0;
    let timed_out = SEARCH_DEADLINE.get().is_none_or(|deadline| Instant::now() >= deadline);
    let no_answer_ready = rows == 0 && DRIVE.with_borrow(|driver| {
        driver.as_ref().is_some_and(|(scenario, _)| scenario.hits == 0
            && scenario.insufficient_status.is_some_and(|status| text(control(dialog, 100)).contains(status)))
    });
    if rows == 0 && !no_answer_ready && !timed_out {
        return;
    }
    unsafe { let _ = KillTimer(Some(dialog), timer); }
    SEARCH_DEADLINE.set(None);
    if timed_out || !exercise(dialog, true) {
        eprintln!("reference search did not publish expected rows: count={rows}, status={}", text(control(dialog, 100)));
        let _ = unsafe { PostMessageW(Some(dialog), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

fn exercise(dialog: HWND, search_already_started: bool) -> bool {
    let title = text(dialog);
    let scenario = DRIVE.with_borrow(|driver| driver.as_ref().unwrap().0);
    if title == "연결된 참고 문서 선택" {
        let files = control(dialog, 103);
        if unsafe { SendMessageW(files, LB_GETCOUNT, None, None) }.0 != scenario.files {
            return false;
        }
        if scenario.files == 0 {
            PASSED.set(PASSED.get() + 1);
            if let Some(input) = FILE_INPUT.take() {
                input(dialog);
            } else {
                command(dialog, 113, 0);
            }
            return true;
        }
        let row = if FIRST_LINKED_FILE.get() { 0 } else { -1 };
        unsafe { SendMessageW(files, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(row))) };
        command(dialog, 103, LBN_SELCHANGE);
    } else if title == "참고 자료 인용문 선택" {
        if !search_already_started {
            if !put_query(dialog, QUESTION.get().unwrap_or(scenario.needle)) {
                return false;
            }
            command(dialog, if QUESTION.get().is_some() { 115 } else { 108 }, 0);
            if BACKGROUND_SEARCH.get() {
                return arm_search_poll(dialog);
            }
        }
        let matches = control(dialog, 109);
        if scenario.verify_stale_query {
            use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
            unsafe { SendMessageW(matches, LB_SETCURSEL, Some(WPARAM(scenario.selection)), None) };
            command(dialog, 109, LBN_SELCHANGE);
            if text(control(dialog, 110)) != scenario.needle || !put_query(dialog, "missing-from-corpus") {
                return false;
            }
            if unsafe { SendMessageW(matches, LB_GETCOUNT, None, None) }.0 != 0
                || !text(control(dialog, 110)).is_empty()
                || unsafe { IsWindowEnabled(control(dialog, IDOK.0)) }.as_bool() {
                return false;
            }
            command(dialog, IDOK.0, 0);
            if !put_query(dialog, QUESTION.get().unwrap_or(scenario.needle)) {
                return false;
            }
            command(dialog, if QUESTION.get().is_some() { 115 } else { 108 }, 0);
        }
        let expected = scenario.hits;
        if unsafe { SendMessageW(matches, LB_GETCOUNT, None, None) }.0 != expected {
            return false;
        }
        if scenario.expected_rows.iter().enumerate().any(|(index, expected)| {
            row_text(matches, index).as_deref() != Some(*expected)
        }) {
            return false;
        }
        if let Some(status) = scenario.insufficient_status {
            use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
            if !text(control(dialog, 100)).contains(status)
                || unsafe { IsWindowEnabled(control(dialog, IDOK.0)) }.as_bool() {
                return false;
            }
            command(dialog, IDOK.0, 0);
            PASSED.set(PASSED.get() + 1);
            command(dialog, 112, 0);
            return true;
        }
        let target_row = format!("{} · {}", scenario.label, scenario.location);
        if !row_text(matches, scenario.selection).is_some_and(|row| {
            row == target_row || row.strip_prefix(&target_row).is_some_and(|suffix| suffix.starts_with(" · UTF-8 "))
        }) {
            return false;
        }
        unsafe { SendMessageW(matches, LB_SETCURSEL, Some(WPARAM(scenario.selection)), None) };
        command(dialog, 109, LBN_SELCHANGE);
        if text(control(dialog, 110)) != scenario.needle {
            return false;
        }
        if OPEN_NATIVE_ORIGINAL.replace(false) {
            let button = control(dialog, 120);
            if button.is_invalid() || !unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(button) }.as_bool() {
                return false;
            }
            PASSED.set(PASSED.get() + 1);
            command(dialog, 120, 0);
            return true;
        }
        if let Some((inspect, review)) = SELECTED_SEARCH.take() {
            let accept = inspect(dialog);
            if accept && let Some(review) = review {
                DRIVE.with_borrow_mut(|driver| driver.as_mut().unwrap().0 = review);
            }
            PASSED.set(PASSED.get() + 1);
            command(dialog, if accept { IDOK.0 } else { IDCANCEL.0 }, 0);
            return true;
        }
        if CLOSE_SEARCH.replace(false) {
            PASSED.set(PASSED.get() + 1);
            let _ = unsafe { PostMessageW(Some(dialog), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            return true;
        }
        if REFRESH_PENDING.replace(false) {
            PASSED.set(PASSED.get() + 1);
            command(dialog, IDCANCEL.0, 0);
            return true;
        }
        if let Some((replace, refreshed_query)) = REFRESH.take() {
            use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
            if !replace() {
                eprintln!("source replacement failed after the initial result was published");
                return false;
            }
            command(dialog, IDOK.0, 0);
            if !text(control(dialog, 110)).is_empty()
                || unsafe { IsWindowEnabled(control(dialog, IDOK.0)) }.as_bool()
                || !put_query(dialog, refreshed_query) {
                eprintln!("late citation was not cleared or the refreshed query could not be set");
                return false;
            }
            if BACKGROUND_SEARCH.get() {
                DRIVE.with_borrow_mut(|driver| driver.as_mut().unwrap().0.needle = refreshed_query);
                REFRESH_PENDING.set(true);
                println!("stale selection rejected, waiting for {refreshed_query} search");
                command(dialog, if QUESTION.get().is_some() { 115 } else { 108 }, 0);
                return arm_search_poll(dialog);
            }
            command(dialog, if QUESTION.get().is_some() { 115 } else { 108 }, 0);
            if unsafe { SendMessageW(matches, LB_GETCOUNT, None, None) }.0 != 1
                || !row_text(matches, 0).is_some_and(|row| row == target_row
                    || row.strip_prefix(&target_row).is_some_and(|suffix| suffix.starts_with(" · UTF-8 "))) {
                return false;
            }
            unsafe { SendMessageW(matches, LB_SETCURSEL, Some(WPARAM(0)), None) };
            command(dialog, 109, LBN_SELCHANGE);
            if text(control(dialog, 110)) != refreshed_query {
                return false;
            }
            PASSED.set(PASSED.get() + 1);
            command(dialog, IDCANCEL.0, 0);
            return true;
        }
    } else if title == "참고 자료 인용문 전송 확인" {
        let excerpts = text(control(dialog, 102));
        if !excerpts.contains(scenario.label) || !excerpts.contains(scenario.location)
            || excerpts.matches(scenario.needle).count() != 1
            || scenario.excluded.iter().any(|text| excerpts.contains(text)) {
            return false;
        }
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        let outside_work_area = crate::reference_review_dialog::TEST_REVIEW_WORK_AREA.get()
            .is_some_and(|area| !review_fits_work_area(dialog, area));
        #[cfg(not(all(test, feature = "native-isolated-desktop-tests")))]
        let outside_work_area = false;
        if outside_work_area {
            return false;
        }
        PASSED.set(PASSED.get() + 1);
        command(dialog, if DRIVE.with_borrow_mut(|driver| (driver.as_mut().unwrap().1)()) { IDOK.0 } else { IDCANCEL.0 }, 0);
        return true;
    } else {
        return false;
    }
    PASSED.set(PASSED.get() + 1);
    command(dialog, IDOK.0, 0);
    true
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
fn review_fits_work_area(dialog: HWND, area: windows::Win32::Foundation::RECT) -> bool {
    use windows::Win32::{
        Foundation::RECT,
        UI::{Controls::EM_GETFIRSTVISIBLELINE, WindowsAndMessaging::{GetWindowRect, SB_BOTTOM, SB_TOP, WM_VSCROLL}},
    };
    let contains = |outer: RECT, inner: RECT| {
        inner.left < inner.right && inner.top < inner.bottom && outer.left <= inner.left
            && inner.right <= outer.right && outer.top <= inner.top && inner.bottom <= outer.bottom
    };
    let mut frame = RECT::default();
    if unsafe { GetWindowRect(dialog, &mut frame) }.is_err() || !contains(area, frame) {
        eprintln!("Reference approval frame {frame:?} exceeds work area {area:?}");
        return false;
    }
    for id in [IDOK.0, IDCANCEL.0, 100, 101, 102, 103, 104, 105] {
        let mut child = RECT::default();
        if unsafe { GetWindowRect(control(dialog, id), &mut child) }.is_err() || !contains(frame, child) {
            eprintln!("Reference approval control {id} at {child:?} exceeds dialog {frame:?}");
            return false;
        }
    }
    let excerpt = control(dialog, 102);
    let before = text(excerpt);
    unsafe { SendMessageW(excerpt, WM_VSCROLL, Some(WPARAM(SB_BOTTOM.0 as usize)), None) };
    let line = unsafe { SendMessageW(excerpt, EM_GETFIRSTVISIBLELINE, None, None) }.0;
    unsafe { SendMessageW(excerpt, WM_VSCROLL, Some(WPARAM(SB_TOP.0 as usize)), None) };
    if line <= 0 || text(excerpt) != before {
        eprintln!("Reference approval excerpt did not scroll with its text intact (first line at bottom {line})");
        return false;
    }
    println!("Reference approval fitted {frame:?} inside {area:?}, excerpt scrolled to line {line}");
    true
}

unsafe extern "system" fn activate(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
    if code == HCBT_ACTIVATE as i32 {
        let dialog = HWND(word.0 as _);
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(OWNER.get())
            && matches!(text(dialog).as_str(),
                "연결된 참고 문서 선택" | "참고 자료 인용문 선택" | "참고 자료 인용문 전송 확인")
        {
            let _ = unsafe { PostMessageW(Some(dialog), CHECK, WPARAM(0), LPARAM(0)) };
        }
    }
    unsafe { CallNextHookEx(None, code, word, data) }
}

unsafe extern "system" fn message(code: i32, word: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(message) = unsafe { (data.0 as *const MSG).as_ref() } {
            if message.message == CHECK && !exercise(message.hwnd, false) {
                let _ = unsafe { PostMessageW(Some(message.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }
    }
    unsafe { CallNextHookEx(None, code, word, data) }
}
