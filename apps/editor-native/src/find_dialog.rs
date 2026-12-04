use std::cell::{Cell, UnsafeCell};

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::Dialogs::{
    COMMON_DLG_ERRORS, CommDlgExtendedError, FINDMSGSTRINGW, FINDREPLACEW, FR_DIALOGTERM, FR_DOWN,
    FR_ENABLEHOOK, FR_FINDNEXT, FR_HIDEMATCHCASE, FR_HIDEWHOLEWORD, FR_MATCHCASE, FR_REPLACE,
    FR_REPLACEALL, FindTextW, ReplaceTextW,
};
use windows::Win32::UI::Controls::{EM_SETLIMITTEXT, chx1, edt1, edt2};
use windows::Win32::UI::WindowsAndMessaging::{
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CreateWindowExW, DestroyWindow,
    GetDlgItem, GetWindowRect, GetWindowTextLengthW, HMENU, IsWindow, RegisterWindowMessageW,
    SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_GETFONT, WM_INITDIALOG, WM_SETFONT,
    WS_CHILD, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{Error, PWSTR, Result, w};

const MAX_FIELD_UNITS: usize = 4096;
const FIELD_CAPACITY: usize = MAX_FIELD_UNITS + 1;
type Field = [u16; FIELD_CAPACITY];
const SCOPE_CONTROL: i32 = 1901;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FindScope {
    #[default]
    Body,
    DirectCells,
    NestedCells,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FindDialogMode {
    Find,
    Replace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FindDirection {
    Forward,
    Backward,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum FindDialogEvent {
    Find { query: String, direction: FindDirection },
    Replace { query: String, replacement: String },
    ReplaceAll { query: String, replacement: String },
    Closed,
    InvalidText,
}

#[derive(Debug)]
pub(crate) enum FindDialogError {
    InvalidSeed,
    RegisterMessage(Error),
    Create(COMMON_DLG_ERRORS),
    ScopeControl(Error),
}

impl std::fmt::Display for FindDialogError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSeed => write!(out, "찾기 대화상자의 초기 문구가 올바르지 않습니다."),
            Self::RegisterMessage(error) => write!(out, "찾기 메시지를 등록하지 못했습니다. {error}"),
            Self::Create(error) => write!(out, "찾기 대화상자를 열지 못했습니다. ({:#x})", error.0),
            Self::ScopeControl(error) => write!(out, "찾기 범위를 표시하지 못했습니다. {error}"),
        }
    }
}

struct DialogStorage {
    request: UnsafeCell<FINDREPLACEW>,
    query: UnsafeCell<Field>,
    replacement: UnsafeCell<Field>,
}

pub(crate) struct FindDialog {
    mode: FindDialogMode,
    message: u32,
    window: Cell<Option<HWND>>,
    // The modeless HWND uses this allocation until the native close completes.
    storage: Option<Box<DialogStorage>>,
}

impl FindDialog {
    pub(crate) fn open(
        owner: HWND, mode: FindDialogMode, query: &str, replacement: &str,
    ) -> std::result::Result<Self, FindDialogError> {
        let query = encode_field(query).ok_or(FindDialogError::InvalidSeed)?;
        let replacement = match mode {
            FindDialogMode::Find => [0; FIELD_CAPACITY],
            FindDialogMode::Replace => encode_field(replacement).ok_or(FindDialogError::InvalidSeed)?,
        };
        let message = unsafe { RegisterWindowMessageW(FINDMSGSTRINGW) };
        if message == 0 {
            return Err(FindDialogError::RegisterMessage(Error::from_thread()));
        }
        let storage = Box::new(DialogStorage {
            request: UnsafeCell::new(FINDREPLACEW::default()),
            query: UnsafeCell::new(query),
            replacement: UnsafeCell::new(replacement),
        });
        let request = storage.request.get();
        unsafe {
            // Windows writes both the request flags and the two fixed, heap-backed fields.
            request.write(FINDREPLACEW {
                lStructSize: size_of::<FINDREPLACEW>() as u32,
                hwndOwner: owner,
                Flags: FR_DOWN | FR_MATCHCASE | FR_HIDEMATCHCASE | FR_HIDEWHOLEWORD | FR_ENABLEHOOK,
                lpstrFindWhat: PWSTR(storage.query.get().cast()),
                lpstrReplaceWith: PWSTR(storage.replacement.get().cast()),
                wFindWhatLen: FIELD_CAPACITY as u16,
                wReplaceWithLen: FIELD_CAPACITY as u16,
                lpfnHook: Some(limit_edit_fields),
                ..Default::default()
            });
        }
        let window = unsafe {
            match mode {
                FindDialogMode::Find => FindTextW(request),
                FindDialogMode::Replace => ReplaceTextW(request),
            }
        };
        if window.0.is_null() {
            return Err(FindDialogError::Create(unsafe { CommDlgExtendedError() }));
        }
        let dialog = Self { mode, message, window: Cell::new(Some(window)), storage: Some(storage) };
        unsafe { GetDlgItem(Some(window), SCOPE_CONTROL) }.map_err(FindDialogError::ScopeControl)?;
        Ok(dialog)
    }

    pub(crate) fn mode(&self) -> FindDialogMode {
        self.mode
    }

    pub(crate) fn window(&self) -> Option<HWND> {
        self.window.get()
    }

    pub(crate) fn scope(&self) -> FindScope {
        let control = self.window().and_then(|window| unsafe { GetDlgItem(Some(window), SCOPE_CONTROL) }.ok());
        match control.map(|control| unsafe { SendMessageW(control, CB_GETCURSEL, None, None).0 }) {
            Some(1) => FindScope::DirectCells,
            Some(2) => FindScope::NestedCells,
            _ => FindScope::Body,
        }
    }

    pub(crate) fn set_scope(&self, scope: FindScope) {
        if let Some(control) = self.window().and_then(|window| unsafe { GetDlgItem(Some(window), SCOPE_CONTROL) }.ok()) {
            unsafe { SendMessageW(control, CB_SETCURSEL, Some(WPARAM(scope as usize)), None) };
        }
    }

    pub(crate) fn notification(&self, message: u32, data: LPARAM) -> Option<FindDialogEvent> {
        if message != self.message {
            return None;
        }
        let window = self.window()?;
        let storage = self.storage.as_ref()?;
        let request = storage.request.get();
        if data.0 != request as isize {
            return None;
        }
        let flags = unsafe { (*request).Flags };
        if flags.contains(FR_DIALOGTERM) {
            self.window.set(None);
            return Some(FindDialogEvent::Closed);
        }
        let action = flags & (FR_FINDNEXT | FR_REPLACE | FR_REPLACEALL);
        let event = match action {
            FR_FINDNEXT => read_field(window, edt1, &storage.query).and_then(|query| {
                let direction = if self.mode == FindDialogMode::Replace || flags.contains(FR_DOWN) {
                    FindDirection::Forward
                } else {
                    FindDirection::Backward
                };
                (!query.is_empty()).then_some(FindDialogEvent::Find { query, direction })
            }),
            FR_REPLACE | FR_REPLACEALL if self.mode == FindDialogMode::Replace => {
                read_field(window, edt1, &storage.query).filter(|query| !query.is_empty())
                    .zip(read_field(window, edt2, &storage.replacement))
                    .map(|(query, replacement)| match action {
                        FR_REPLACE => FindDialogEvent::Replace { query, replacement },
                        _ => FindDialogEvent::ReplaceAll { query, replacement },
                    })
            }
            _ => return None,
        };
        Some(event.unwrap_or(FindDialogEvent::InvalidText))
    }

    pub(crate) fn close(&self) -> Result<()> {
        if let Some(window) = self.window() {
            if unsafe { IsWindow(Some(window)) }.as_bool() {
                unsafe { DestroyWindow(window)? };
            }
            self.window.set(None);
        }
        Ok(())
    }
}

impl Drop for FindDialog {
    fn drop(&mut self) {
        if self.close().is_err() && self.window().is_some_and(|window| unsafe { IsWindow(Some(window)) }.as_bool()) {
            // Keep native pointers valid if Windows fails to destroy a still-active dialog.
            if let Some(storage) = self.storage.take() {
                Box::leak(storage);
            }
        }
    }
}

fn encode_field(text: &str) -> Option<Field> {
    let mut field = [0; FIELD_CAPACITY];
    for (index, unit) in text.encode_utf16().enumerate() {
        if unit == 0 || index >= MAX_FIELD_UNITS {
            return None;
        }
        field[index] = unit;
    }
    Some(field)
}

fn read_field(window: HWND, id: u32, field: &UnsafeCell<Field>) -> Option<String> {
    let edit = unsafe { GetDlgItem(Some(window), id as i32) }.ok()?;
    let actual_length = unsafe { GetWindowTextLengthW(edit) } as usize;
    // Read a snapshot synchronously, without calling back into Windows while borrowing it.
    let written = unsafe { &*field.get() };
    let length = written.iter().position(|&unit| unit == 0)?;
    if length != actual_length {
        return None;
    }
    String::from_utf16(&written[..length]).ok()
}

unsafe extern "system" fn limit_edit_fields(
    window: HWND, message: u32, _wparam: WPARAM, _lparam: LPARAM,
) -> usize {
    if message == WM_INITDIALOG {
        for id in [edt1, edt2] {
            if let Ok(edit) = unsafe { GetDlgItem(Some(window), id as i32) } {
                unsafe { SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_FIELD_UNITS)), None) };
            }
        }
        let _ = add_scope_control(window);
        // Returning FALSE here would leave the modeless dialog hidden until a second activation.
        // TRUE lets the default procedure show it and focus the first field.
        return 1;
    }
    0
}

fn add_scope_control(window: HWND) -> Result<()> {
    let hidden = unsafe { GetDlgItem(Some(window), chx1 as i32) }?;
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hidden, &mut rect)? };
    let mut origin = POINT { x: rect.left, y: rect.top };
    if !unsafe { ScreenToClient(window, &mut origin) }.as_bool() {
        return Err(Error::from_thread());
    }
    let control = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(), w!("COMBOBOX"), w!(""),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            origin.x, origin.y, rect.right - rect.left, (rect.bottom - rect.top) * 6,
            Some(window), Some(HMENU(SCOPE_CONTROL as usize as *mut _)), None, None,
        )
    }?;
    unsafe {
        let font = SendMessageW(window, WM_GETFONT, None, None);
        SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        for label in [w!("본문"), w!("표 셀"), w!("중첩 표 셀")] {
            SendMessageW(control, CB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize)));
        }
        SendMessageW(control, CB_SETCURSEL, Some(WPARAM(0)), None);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    use windows::Win32::Foundation::{HINSTANCE, LRESULT};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Controls::{CheckRadioButton, EM_GETLIMITTEXT, psh1, psh2, rad1, rad2};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetWindowLongPtrW,
        IDOK, IsDialogMessageW, IsWindowVisible, MSG, RegisterClassW, SetDlgItemTextW, SetWindowLongPtrW,
        UnregisterClassW, WINDOW_EX_STYLE, WM_COMMAND, WM_KEYDOWN, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{PCWSTR, w};

    const TEST_CLASS: PCWSTR = w!("JueonyFindDialogProbe");

    #[test]
    fn field_limit_counts_utf16_units_with_room_for_the_terminator() {
        let max = "📝".repeat(MAX_FIELD_UNITS / 2);
        let encoded = encode_field(&max).unwrap();
        assert_eq!(encoded[MAX_FIELD_UNITS], 0);
        assert_eq!(String::from_utf16(&encoded[..MAX_FIELD_UNITS]).unwrap(), max);
        assert!(encode_field(&(max + "한")).is_none());
        assert!(encode_field("한\0글").is_none());
        assert_eq!(encode_field("").unwrap()[0], 0);
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_find_and_replace_publish_unicode_notifications_and_close() {
        let probe = Box::new(Probe::default());
        let owner = ProbeWindow::new(&probe).unwrap();
        let find = FindDialog::open(owner.window, FindDialogMode::Find, "한📝글", "").unwrap();
        assert_eq!(find.mode(), FindDialogMode::Find);
        let window = find.window().unwrap();
        assert!(unsafe { IsWindowVisible(window) }.as_bool(), "find dialog must show on first open");
        let message = find.message;
        *probe.dialog.borrow_mut() = Some(find);
        let edit = unsafe { GetDlgItem(Some(window), edt1 as i32) }.unwrap();
        let limit = unsafe { SendMessageW(edit, EM_GETLIMITTEXT, None, None) };
        assert_eq!(limit.0 as usize, MAX_FIELD_UNITS);

        unsafe { SendMessageW(owner.window, message, None, Some(LPARAM(1))) };
        assert!(probe.events.borrow().is_empty());
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::Find {
            query: "한📝글".into(), direction: FindDirection::Forward,
        });
        unsafe { CheckRadioButton(window, rad1 as i32, rad2 as i32, rad1 as i32).unwrap() };
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::Find {
            query: "한📝글".into(), direction: FindDirection::Backward,
        });
        let oversized: Vec<_> = "한".repeat(MAX_FIELD_UNITS + 1)
            .encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { SetDlgItemTextW(window, edt1 as i32, PCWSTR(oversized.as_ptr())).unwrap() };
        assert_eq!(unsafe { GetWindowTextLengthW(edit) } as usize, MAX_FIELD_UNITS + 1);
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::InvalidText);

        let escape = MSG { hwnd: edit, message: WM_KEYDOWN, wParam: WPARAM(VK_ESCAPE.0.into()), ..Default::default() };
        assert!(unsafe { IsDialogMessageW(window, &escape) }.as_bool());
        assert_eq!(probe.next(), FindDialogEvent::Closed);
        assert!(probe.dialog.borrow().as_ref().unwrap().window().is_none());
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());

        let replace = FindDialog::open(owner.window, FindDialogMode::Replace, "한📝글", "새 말").unwrap();
        let window = replace.window().unwrap();
        assert!(unsafe { IsWindowVisible(window) }.as_bool(), "replace dialog must show on first open");
        *probe.dialog.borrow_mut() = Some(replace);
        command(window, IDOK.0 as u32);
        assert_eq!(probe.next(), FindDialogEvent::Find { query: "한📝글".into(), direction: FindDirection::Forward });
        command(window, psh1);
        assert_eq!(probe.next(), FindDialogEvent::Replace { query: "한📝글".into(), replacement: "새 말".into() });
        unsafe { SetDlgItemTextW(window, edt2 as i32, w!("")).unwrap() };
        command(window, psh2);
        assert_eq!(probe.next(), FindDialogEvent::ReplaceAll { query: "한📝글".into(), replacement: String::new() });
        probe.dialog.borrow().as_ref().unwrap().close().unwrap();
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());
        assert!(probe.dialog.borrow().as_ref().unwrap().window().is_none());

        let dropped = FindDialog::open(owner.window, FindDialogMode::Find, "", "").unwrap();
        let window = dropped.window().unwrap();
        drop(dropped);
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());
    }

    fn command(window: HWND, control: u32) {
        let button = unsafe { GetDlgItem(Some(window), control as i32) }.unwrap();
        unsafe { SendMessageW(window, WM_COMMAND, Some(WPARAM(control as usize)), Some(LPARAM(button.0 as isize))) };
    }

    #[derive(Default)]
    struct Probe {
        dialog: RefCell<Option<FindDialog>>,
        events: RefCell<Vec<FindDialogEvent>>,
    }

    impl Probe {
        fn next(&self) -> FindDialogEvent {
            let mut events = self.events.borrow_mut();
            assert_eq!(events.len(), 1, "{events:?}");
            events.pop().unwrap()
        }
    }

    struct ProbeWindow {
        window: HWND,
        instance: HINSTANCE,
    }

    impl ProbeWindow {
        fn new(probe: &Probe) -> Result<Self> {
            let instance = HINSTANCE(unsafe { GetModuleHandleW(None)? }.0);
            let class = WNDCLASSW {
                lpfnWndProc: Some(probe_proc), hInstance: instance, lpszClassName: TEST_CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassW(&class) } == 0 {
                return Err(Error::from_thread());
            }
            let mut owner = Self { window: HWND::default(), instance };
            owner.window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), TEST_CLASS, w!("Jueony find dialog probe"),
                    WS_OVERLAPPEDWINDOW, 40, 40, 480, 320, None, None, Some(instance), None,
                )?
            };
            unsafe { SetWindowLongPtrW(owner.window, GWLP_USERDATA, probe as *const Probe as isize) };
            Ok(owner)
        }
    }

    impl Drop for ProbeWindow {
        fn drop(&mut self) {
            unsafe {
                if !self.window.0.is_null() {
                    let _ = DestroyWindow(self.window);
                }
                let _ = UnregisterClassW(TEST_CLASS, Some(self.instance));
            }
        }
    }

    unsafe extern "system" fn probe_proc(
        window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM,
    ) -> LRESULT {
        let probe = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Probe).as_ref() };
        if let Some(probe) = probe {
            let event = probe.dialog.borrow().as_ref().and_then(|dialog| dialog.notification(message, lparam));
            if let Some(event) = event {
                probe.events.borrow_mut().push(event);
                return LRESULT(0);
            }
        }
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }
}
