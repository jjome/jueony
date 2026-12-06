use super::*;
use std::{cell::RefCell, sync::mpsc, thread::{JoinHandle, spawn}};
use windows::Win32::Foundation::{HANDLE, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationValuePattern, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_EditControlTypeId, UIA_TextControlTypeId, UIA_ValuePatternId, UIA_WindowControlTypeId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DELETE, VK_HOME, VK_RETURN, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetDlgItem, GetForegroundWindow, GetMenuState, GetMenuStringW, GetSubMenu, GetWindowTextW,
    IDCANCEL, IDOK, MF_BYCOMMAND, MF_DISABLED, MF_GRAYED, PostMessageW, WM_INITMENUPOPUP,
};

const LABEL: &str = "현재 위치: 위 가운데 · 위 가운데: 1 · 아래 가운데: 2";
const TIMER: usize = 18_291;

#[derive(Debug)]
struct AutomationSnapshot {
    names: [String; 4], // Dialog, Edit, Apply, Cancel.
    edit_label: Option<String>,
    instruction: bool,
    native_descendants: [bool; 3],
    roles_match: bool,
    tab_stops: [bool; 3],
    focused: [bool; 3],
    value: String,
    editable: bool,
    bounds: [RECT; 4],
}

fn snapshot(desktop: usize, addresses: [usize; 4]) -> windows::core::Result<AutomationSnapshot> {
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
    unsafe {
        SetThreadDesktop(HANDLE(std::ptr::without_provenance_mut(desktop))).ok()?;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = (|| {
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let [window, edit, apply, cancel] = addresses.map(|address| HWND(std::ptr::without_provenance_mut(address)));
            let dialog = client.ElementFromHandle(window)?;
            let field = client.ElementFromHandle(edit)?;
            let apply = client.ElementFromHandle(apply)?;
            let cancel = client.ElementFromHandle(cancel)?;
            let tree = dialog.FindAll(TreeScope_Descendants, &client.CreateTrueCondition()?)?;
            let mut native_descendants = [false; 3];
            let mut instruction = false;
            for index in 0..tree.Length()? {
                let item = tree.GetElement(index)?;
                let handle = item.CurrentNativeWindowHandle()?.0.addr();
                for (found, expected) in native_descendants.iter_mut().zip(&addresses[1..]) {
                    *found |= handle == *expected;
                }
                instruction |= item.CurrentControlType()? == UIA_TextControlTypeId && item.CurrentName()?.to_string() == LABEL;
            }
            let value: IUIAutomationValuePattern = field.GetCurrentPatternAs(UIA_ValuePatternId)?;
            Ok(AutomationSnapshot {
                names: [dialog.CurrentName()?.to_string(), field.CurrentName()?.to_string(),
                    apply.CurrentName()?.to_string(), cancel.CurrentName()?.to_string()],
                edit_label: field.CurrentLabeledBy().ok().and_then(|label| label.CurrentName().ok()).map(|name| name.to_string()),
                instruction, native_descendants,
                roles_match: dialog.CurrentControlType()? == UIA_WindowControlTypeId
                    && field.CurrentControlType()? == UIA_EditControlTypeId
                    && apply.CurrentControlType()? == UIA_ButtonControlTypeId
                    && cancel.CurrentControlType()? == UIA_ButtonControlTypeId,
                tab_stops: [field.CurrentIsKeyboardFocusable()?.as_bool(), apply.CurrentIsKeyboardFocusable()?.as_bool(),
                    cancel.CurrentIsKeyboardFocusable()?.as_bool()],
                focused: [field.CurrentHasKeyboardFocus()?.as_bool(), apply.CurrentHasKeyboardFocus()?.as_bool(),
                    cancel.CurrentHasKeyboardFocus()?.as_bool()],
                value: value.CurrentValue()?.to_string(),
                editable: !value.CurrentIsReadOnly()?.as_bool(),
                bounds: [dialog.CurrentBoundingRectangle()?, field.CurrentBoundingRectangle()?,
                    apply.CurrentBoundingRectangle()?, cancel.CurrentBoundingRectangle()?],
            })
        })();
        CoUninitialize();
        result
    }
}

#[derive(Clone, Copy)]
enum Phase { Find, Read, EditFocus, Value, ApplyFocus, Done }

struct Probe {
    phase: Phase,
    accept: bool,
    deadline: Instant,
    dialog: HWND,
    controls: [HWND; 3], // Edit, Apply, Cancel.
    initial_focus: HWND,
    foreground: bool,
    dpi: u32,
    reply: Option<mpsc::Receiver<windows::core::Result<AutomationSnapshot>>>,
    worker: Option<JoinHandle<()>>,
    observation: Option<windows::core::Result<AutomationSnapshot>>,
    failure: Option<String>,
}

thread_local! {
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

fn queue_key(hwnd: HWND, key: u16) -> windows::core::Result<()> {
    // Let DialogBox's own message loop handle navigation and the default action.
    unsafe { PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(usize::from(key)), LPARAM(1)) }
}

impl Probe {
    fn tick(&mut self, owner: HWND) -> windows::core::Result<()> {
        if matches!(self.phase, Phase::Done) { return Ok(()); }
        if Instant::now() >= self.deadline {
            return Err(windows::core::Error::new(windows::core::HRESULT(0x8007_05B4u32 as i32), "N021 modal probe exceeded its deadline"));
        }
        match self.phase {
            Phase::Find => {
                let Ok(dialog) = (unsafe { FindWindowExW(None, None, w!("#32770"), w!("쪽 번호 위치")) }) else { return Ok(()); };
                if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return Ok(()); }
                self.dialog = dialog;
                self.controls = unsafe { [
                    GetDlgItem(Some(dialog), 610)?,
                    GetDlgItem(Some(dialog), IDOK.0)?,
                    GetDlgItem(Some(dialog), IDCANCEL.0)?,
                ] };
                self.initial_focus = unsafe { GetFocus() };
                self.foreground = unsafe { GetForegroundWindow() } == dialog;
                self.dpi = unsafe { GetDpiForWindow(dialog) };
                windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
                windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
                let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) }.0.addr();
                let [edit, apply, cancel] = self.controls;
                let addresses = [dialog, edit, apply, cancel].map(|window| window.0.addr());
                let (sender, reply) = mpsc::channel();
                self.worker = Some(spawn(move || { let _ = sender.send(snapshot(desktop, addresses)); }));
                self.reply = Some(reply);
                self.phase = Phase::Read;
            }
            Phase::Read => {
                match self.reply.as_ref().and_then(|reply| reply.try_recv().ok()) {
                    Some(result) => self.observation = Some(result),
                    None => return Ok(()),
                }
                if self.initial_focus == self.controls[2] {
                    queue_key(self.initial_focus, VK_TAB.0)?;
                }
                self.phase = Phase::EditFocus;
            }
            Phase::EditFocus if unsafe { GetFocus() } == self.controls[0] => {
                let edit = self.controls[0];
                if self.accept {
                    queue_key(edit, VK_HOME.0)?;
                    queue_key(edit, VK_DELETE.0)?;
                    unsafe { PostMessageW(Some(edit), WM_CHAR, WPARAM(usize::from(b'2')), LPARAM(1))?; }
                    self.phase = Phase::Value;
                } else {
                    queue_key(edit, VK_ESCAPE.0)?;
                    self.phase = Phase::Done;
                }
            }
            Phase::Value => {
                let mut text = [0; 8];
                let length = unsafe { GetWindowTextW(self.controls[0], &mut text) };
                if length == 1 && text[0] == u16::from(b'2') {
                    queue_key(self.controls[0], VK_TAB.0)?;
                    self.phase = Phase::ApplyFocus;
                }
            }
            Phase::ApplyFocus if unsafe { GetFocus() } == self.controls[1] => {
                queue_key(self.controls[1], VK_RETURN.0)?;
                self.phase = Phase::Done;
            }
            _ => {}
        }
        Ok(())
    }
}

unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
    PROBE.with_borrow_mut(|probe| {
        let Some(probe) = probe.as_mut() else { return };
        if let Err(error) = probe.tick(owner) {
            probe.failure = Some(error.to_string());
            probe.phase = Phase::Done;
            let _ = unsafe { KillTimer(Some(owner), timer) };
            if !probe.dialog.0.is_null() {
                let _ = unsafe { PostMessageW(Some(probe.dialog), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }
    });
}

fn inspect_dialog(window: &Window, accept: bool, open: impl FnOnce()) -> Result<(), String> {
    PROBE.replace(Some(Probe {
        phase: Phase::Find, accept, deadline: Instant::now() + Duration::from_secs(6), dialog: HWND::default(),
        controls: [HWND::default(); 3], initial_focus: HWND::default(), foreground: false, dpi: 0, reply: None, worker: None,
        observation: None, failure: None,
    }));
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), TIMER, 20, Some(drive)) }, 0);
    open();
    let _ = unsafe { KillTimer(Some(window.hwnd), TIMER) };
    let probe = PROBE.take().expect("owned modal probe state");
    if let Some(worker) = probe.worker {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !worker.is_finished() && Instant::now() < deadline {
            let mut message = MSG::default();
            if unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message); }
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        if !worker.is_finished() { return Err("UI Automation worker did not exit".into()); }
        worker.join().map_err(|_| "UI Automation worker panicked".to_string())?;
    }
    if let Some(failure) = probe.failure { return Err(failure); }
    if !matches!(probe.phase, Phase::Done) { return Err("No completed keyboard path in the owned modal".into()); }
    let initial = probe.controls.iter().position(|&control| control == probe.initial_focus)
        .ok_or_else(|| "Initial focus is outside the modal controls".to_string())?;
    let observed = probe.observation.ok_or_else(|| "Expected one UI Automation observation".to_string())?
        .map_err(|error| format!("N021 UI Automation unverified at observed DPI={}: {error}", probe.dpi))?;
    eprintln!("N021 modal observed DPI={} foreground={} initial focus={initial}; {observed:?}", probe.dpi, probe.foreground);
    let owner = observed.bounds[0];
    let rectangles_fit = observed.bounds[1..].iter().all(|rect| {
        rect.left < rect.right && rect.top < rect.bottom && owner.left <= rect.left && owner.top <= rect.top
            && rect.right <= owner.right && rect.bottom <= owner.bottom
    }) && observed.bounds[1].bottom <= observed.bounds[2].top && observed.bounds[1].bottom <= observed.bounds[3].top
        && observed.bounds[2].right <= observed.bounds[3].left;
    let labelled = observed.names[1] == LABEL || observed.edit_label.as_deref() == Some(LABEL);
    // A private desktop can exercise its own keyboard focus without being the input desktop.
    let automation_focus_matches = !probe.foreground && observed.focused == [false; 3]
        || observed.focused == std::array::from_fn(|index| index == initial);
    if probe.dpi == 0 || !rectangles_fit || observed.names[0] != TITLE || observed.names[2] != "적용" || observed.names[3] != "취소"
        || !labelled || !observed.instruction || !observed.roles_match || observed.native_descendants != [true; 3]
        || observed.tab_stops != [true; 3] || initial != 2 || !automation_focus_matches
        || observed.value != "1" || !observed.editable
    {
        return Err(format!("N021 modal UI Automation evidence differs: {observed:?}"));
    }
    Ok(())
}

fn verify_menu_entry(hwnd: HWND) {
    let id = MenuCommand::PageNumberPlacement as u32;
    let mut caption = [0_u16; 96];
    let (length, state) = unsafe {
        let file_menu = GetSubMenu(crate::document_menu::document_menu(hwnd), 0);
        assert!(!file_menu.0.is_null());
        SendMessageW(hwnd, WM_INITMENUPOPUP, Some(WPARAM(file_menu.0.addr())), None);
        (GetMenuStringW(file_menu, id, Some(&mut caption), MF_BYCOMMAND), GetMenuState(file_menu, id, MF_BYCOMMAND))
    };
    assert!(length > 0 && state != u32::MAX);
    assert_eq!(String::from_utf16_lossy(&caption[..length as usize]), "쪽 번호 위치...\tCtrl+N,P");
    assert_eq!(state & (MF_GRAYED.0 | MF_DISABLED.0), 0);
}

#[test]
fn n021_page_number_modal_uia_and_keyboard_at_observed_dpi() {
    on_worker_desktop("n021_page_number_modal_uia_and_keyboard_at_observed_dpi", || {
        let scratch = tempfile::tempdir().unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(window.hwnd).unwrap();
        let mut automation_failures = Vec::new();
        for (format, ext, _) in FORMAT_CASES {
            let (path, bytes) = open_case(&window, scratch.path(), format, ext, true, "accessibility");
            verify_menu_entry(window.hwnd);
            let original = state.preview.borrow().current_page_number_placement().unwrap();
            let tab = state.active_document_tab();
            let result = inspect_dialog(&window, false, || {
                unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::PageNumberPlacement as usize)), None); }
            });
            automation_failures.extend(result.err().map(|error| format!("{ext} menu: {error}")));
            assert_eq!(state.preview.borrow().current_page_number_placement().unwrap(), original);
            assert_eq!(unsafe { GetFocus() }, window.hwnd);

            let result = inspect_dialog(&window, true, || {
                arm_at(&window, 1000);
                dispatch_at(&window, WM_KEYDOWN, VK_P.0, 0, 0, 1499);
                keyup_p(&window);
            });
            automation_failures.extend(result.err().map(|error| format!("{ext} chord: {error}")));
            let changed = state.preview.borrow().current_page_number_placement().unwrap();
            assert_eq!(changed.0.revision, original.0.revision + 1);
            assert_eq!(changed.2.unwrap().location, PageNumberLocation::BottomCenter);
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(unsafe { GetFocus() }, window.hwnd);
            unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::Undo as usize)), None); }
            assert_eq!(state.preview.borrow().current_page_number_placement().unwrap().2, original.2);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            eprintln!("{ext}: menu Tab/Escape and Ctrl+N,P Tab, typed 2, Tab/Enter and Undo verified");
        }
        assert!(automation_failures.is_empty(), "{automation_failures:#?}");
    });
}
