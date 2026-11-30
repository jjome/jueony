use super::*;
use crate::model_dialog::{TEST_DOCUMENT_CHANGE_WORK_AREA, confirm_agent_edit};
use std::{cell::Cell, ffi::c_void, ptr::null};
use windows::{
    Win32::{
        Foundation::{HANDLE, HINSTANCE},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetFocus, SetActiveWindow, VK_DOWN},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GW_ENABLEDPOPUP, GW_HWNDPREV, GW_OWNER, GWLP_USERDATA, GetWindow,
                GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK, IsDialogMessageW, IsWindowVisible, KillTimer,
                LB_GETCOUNT, LB_GETTEXT, LB_GETTEXTLEN, LB_SETCURSEL, MSG, PostQuitMessage, SetTimer,
                SetWindowLongPtrW, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_KEYDOWN, WM_SYSCHAR,
                WS_OVERLAPPEDWINDOW, WS_VISIBLE,
            },
        },
    },
    core::{BOOL, Error, PCWSTR, w},
};

windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
    mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);

const UNITS: usize = 60;

#[derive(Clone, Copy)]
enum Layout {
    Natural,
    Constrained,
}

struct Driver<'a> {
    layout: Layout,
    before: &'a str,
    after: &'a str,
    structure: &'a ReviewStructure,
    ticks: Cell<u16>,
    result: Cell<Option<Result<(), &'static str>>>,
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n029_change_approval_lists_structures_and_moves_both_panes() {
    with_desktop("list", || run(Layout::Natural));
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n029_change_approval_fits_a_small_work_area_without_overlap() {
    with_desktop("fit", || run(Layout::Constrained));
}

fn with_desktop(tag: &str, exercise: impl FnOnce() + Send + 'static) {
    let name: Vec<u16> = format!("Jueony-Change-Outline-{tag}-{}", std::process::id()).encode_utf16().chain([0]).collect();
    let (desktop, result) = std::thread::spawn(move || {
        // A new UI thread attaches to this desktop without switching the input desktop.
        let desktop = unsafe {
            CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null())
        };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(exercise));
        (desktop.0.addr(), result)
    }).join().unwrap();
    assert!(unsafe { CloseDesktop(HANDLE(desktop as *mut c_void)) }.as_bool(), "{}", Error::from_thread());
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

/// Sixty changed cells under a shared summary, long enough that both panes must scroll.
fn sides() -> (String, String) {
    let side = |value: &str| {
        let cells: Vec<String> = (0..UNITS).map(|index| format!("1쪽 · {}행 1열\r\n{value} {index}", index + 1)).collect();
        format!("검토 대상 {UNITS}개 · 변경 {UNITS}개 · 미변경 0개\r\n\r\n{}", cells.join("\r\n\r\n"))
    };
    (side("이전 값"), side("이후 값"))
}

fn run(layout: Layout) {
    let (before, after) = sides();
    let structure = ReviewStructure::derive(None, &before, &after);
    assert_eq!(structure.rows().len(), UNITS);
    assert_eq!(structure.summary(), format!("{UNITS}개 · 표 셀 {UNITS}"));
    let driver = Driver {
        layout, before: &before, after: &after, structure: &structure, ticks: Cell::new(0), result: Cell::new(None),
    };
    unsafe {
        let instance = Some(HINSTANCE(GetModuleHandleW(None).unwrap().0));
        let owner = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Change outline fixture"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 340, 180, None, None, instance, None).unwrap();
        let _ = SetActiveWindow(owner);
        let area = match layout {
            // Large enough that the window keeps its template layout on any monitor.
            Layout::Natural => RECT { left: -30_000, top: -30_000, right: 30_000, bottom: 30_000 },
            Layout::Constrained => constrained_area(owner),
        };
        let previous = TEST_DOCUMENT_CHANGE_WORK_AREA.replace(Some(area));
        SetWindowLongPtrW(owner, GWLP_USERDATA, (&raw const driver) as isize);
        assert_ne!(SetTimer(Some(owner), 1, 25, Some(drive)), 0);
        let accepted = confirm_agent_edit(owner, &before, &after);
        let _ = KillTimer(Some(owner), 1);
        TEST_DOCUMENT_CHANGE_WORK_AREA.set(previous);
        DestroyWindow(owner).unwrap();
        driver.result.get().expect("Win32 modal driver ran").unwrap();
        assert_eq!(accepted, Ok(false), "the fixture only inspects and closes the window");
    }
}

fn constrained_area(owner: HWND) -> RECT {
    let monitor = unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    assert!(unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool());
    let scale = |value: i32| value * unsafe { GetDpiForWindow(owner) }.max(96) as i32 / 96;
    let mut area = info.rcWork;
    area.left += scale(24);
    area.top += scale(24);
    area.right = area.right.min(area.left + scale(330));
    area.bottom = area.bottom.min(area.top + scale(350));
    area
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(driver) = (unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const Driver<'_>).as_ref() })
        else { return };
    let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&window| {
        window != owner && unsafe { GetWindow(window, GW_OWNER) }.ok() == Some(owner)
    });
    driver.ticks.set(driver.ticks.get() + 1);
    if driver.ticks.get() >= 120 {
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            driver.result.set(Some(Err("change approval fixture timed out")));
            if let Some(dialog) = dialog {
                SendMessageW(dialog, WM_CLOSE, None, None);
            } else {
                PostQuitMessage(1);
            }
        }
        return;
    }
    let Some(dialog) = dialog else { return };
    if driver.result.get().is_some() {
        return;
    }
    driver.result.set(Some(inspect(dialog, driver)));
    unsafe { SendMessageW(dialog, WM_CLOSE, None, None) };
}

fn inspect(dialog: HWND, driver: &Driver<'_>) -> Result<(), &'static str> {
    let child = |id: u16| (unsafe { GetDlgItem(Some(dialog), i32::from(id)) }).map_err(|_| "missing approval control");
    let (label, list) = (child(CHANGE_OUTLINE_LABEL)?, child(CHANGE_OUTLINE)?);
    let panes = [child(EDIT_BEFORE)?, child(EDIT_AFTER)?];
    if text_of(panes[0]) != driver.before || text_of(panes[1]) != driver.after {
        return Err("panes differ from the approved text");
    }
    match driver.layout {
        Layout::Natural => inspect_list(dialog, driver, label, list, panes),
        Layout::Constrained => inspect_fit(dialog, label, list),
    }
}

fn inspect_list(dialog: HWND, driver: &Driver<'_>, label: HWND, list: HWND, panes: [HWND; 2]) -> Result<(), &'static str> {
    let structure = driver.structure;
    let rows = structure.rows();
    if text_of(label) != format!("{CHANGE_OUTLINE_HEADING} {}", structure.summary()) {
        return Err("list label does not state the structure counts");
    }
    // Win32 names a list for assistive tools by the label directly before it in window order.
    if unsafe { GetWindow(list, GW_HWNDPREV) }.ok() != Some(label) {
        return Err("list is not named by its label");
    }
    let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0;
    if count != rows.len() as isize || list_row(list, 0) != rows[0] || list_row(list, UNITS - 1) != rows[UNITS - 1] {
        return Err("list rows differ from the structure units");
    }
    if selected(list) != -1 || panes.iter().any(|&pane| first_line(pane) != 0) {
        return Err("opening the window selected a row or moved a pane");
    }
    let shown = |row: usize| {
        let Some((before, after)) = structure.row_target(row) else { return false };
        panes.iter().zip([before, after]).all(|(&pane, position)| {
            let line = unsafe { SendMessageW(pane, EM_LINEFROMCHAR, Some(WPARAM(position)), None) }.0;
            line > 0 && first_line(pane) == line
        })
    };
    unsafe {
        SendMessageW(list, LB_SETCURSEL, Some(WPARAM(40)), None);
        let notice = usize::from(CHANGE_OUTLINE) | ((LBN_SELCHANGE as usize) << 16);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(notice)), Some(LPARAM(list.0 as isize)));
    }
    if !shown(40) {
        return Err("selecting a structure did not move both panes to it");
    }
    // Alt+S reaches the list from the default Cancel focus. Arrow keys then walk the structures.
    let mnemonic = MSG {
        hwnd: unsafe { GetFocus() }, message: WM_SYSCHAR, wParam: WPARAM('s' as usize), lParam: LPARAM(1 << 29),
        ..Default::default()
    };
    if !unsafe { IsDialogMessageW(dialog, &mnemonic) }.as_bool() || unsafe { GetFocus() } != list {
        return Err("Alt+S did not focus the structure list");
    }
    unsafe { SendMessageW(list, WM_KEYDOWN, Some(WPARAM(usize::from(VK_DOWN.0))), None) };
    if selected(list) != 41 || !shown(41) {
        return Err("the arrow key did not move both panes to the next structure");
    }
    if text_of(panes[0]) != driver.before || text_of(panes[1]) != driver.after {
        return Err("navigation changed the approved text");
    }
    Ok(())
}

/// Whatever stays visible in a small window is inside it, in order, and does not overlap.
fn inspect_fit(dialog: HWND, label: HWND, list: HWND) -> Result<(), &'static str> {
    let Some(area) = TEST_DOCUMENT_CHANGE_WORK_AREA.get() else { return Err("no constrained work area") };
    let bounds = |window: HWND| {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(window, &mut rect) }.ok().map(|()| rect)
    };
    let inside = |outer: RECT, inner: RECT| {
        inner.left < inner.right && inner.top < inner.bottom && outer.left <= inner.left
            && inner.right <= outer.right && outer.top <= inner.top && inner.bottom <= outer.bottom
    };
    let visible = |window: HWND| unsafe { IsWindowVisible(window) }.as_bool();
    let frame = bounds(dialog).ok_or("dialog has no frame")?;
    if !inside(area, frame) {
        return Err("dialog does not fit the work area");
    }
    if visible(list) && !visible(label) {
        return Err("the list is shown without the label that names it");
    }
    let mut stack = Vec::new();
    stack.extend([label, list].into_iter().filter(|&window| visible(window)));
    for id in [DOCUMENT_CHANGE_BEFORE_LABEL, EDIT_BEFORE, DOCUMENT_CHANGE_AFTER_LABEL, EDIT_AFTER, ACTION] {
        let child = (unsafe { GetDlgItem(Some(dialog), i32::from(id)) }).map_err(|_| "missing approval control")?;
        if !visible(child) {
            return Err("a pane, its label or the action button is hidden");
        }
        stack.push(child);
    }
    let mut previous_bottom = frame.top;
    for window in stack {
        let rect = bounds(window).ok_or("control has no bounds")?;
        if !inside(frame, rect) || rect.top < previous_bottom {
            return Err("controls are clipped or overlap");
        }
        previous_bottom = rect.bottom;
    }
    let cancel = (unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }).map_err(|_| "missing cancel control")?;
    let action = (unsafe { GetDlgItem(Some(dialog), IDOK.0) }).map_err(|_| "missing action control")?;
    if unsafe { GetFocus() } != cancel || !visible(action) || !bounds(cancel).is_some_and(|rect| inside(frame, rect)) {
        return Err("Cancel is not the visible default focus");
    }
    Ok(())
}

fn text_of(control: HWND) -> String {
    let mut units = vec![0; unsafe { GetWindowTextLengthW(control) }.max(0) as usize + 1];
    let length = unsafe { GetWindowTextW(control, &mut units) }.max(0) as usize;
    String::from_utf16_lossy(&units[..length])
}

fn list_row(list: HWND, row: usize) -> String {
    let length = unsafe { SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(row)), None) }.0.max(0) as usize;
    let mut units = vec![0u16; length + 1];
    let copied = unsafe {
        SendMessageW(list, LB_GETTEXT, Some(WPARAM(row)), Some(LPARAM(units.as_mut_ptr() as isize)))
    }.0.max(0) as usize;
    String::from_utf16_lossy(&units[..copied.min(length)])
}

fn selected(list: HWND) -> isize {
    unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0
}

fn first_line(pane: HWND) -> isize {
    unsafe { SendMessageW(pane, EM_GETFIRSTVISIBLELINE, None, None) }.0
}

#[path = "model_dialog_change_outline_uia_test.rs"]
mod automation;
