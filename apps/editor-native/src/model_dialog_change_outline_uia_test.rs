//! Reads the change approval's structure list through a UI Automation client (N029).
//!
//! The client runs on its own thread, attached to the dialog's desktop, while the modal loop of
//! the dialog keeps pumping the messages its cross-thread calls need.

use super::*;
use std::{cell::RefCell, sync::mpsc, thread::JoinHandle};
use windows::Win32::{
    System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
    UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationSelectionItemPattern, TreeScope_Children, UIA_ListControlTypeId,
        UIA_ListItemControlTypeId, UIA_SelectionItemPatternId,
    },
};

/// The item that the client selects through the SelectionItem pattern.
const SELECTED: usize = 40;

#[derive(Debug)]
struct AutomationView {
    list_name: String,
    list_is_list: bool,
    list_focusable: bool,
    list_inside_dialog: bool,
    item_names: Vec<String>,
    items_are_list_items: bool,
    pane_names: [String; 2],
    selected: bool,
}

struct AutomationDriver {
    ticks: Cell<u16>,
    worker: RefCell<Option<(mpsc::Receiver<windows::core::Result<AutomationView>>, JoinHandle<()>)>>,
    list: Cell<Option<HWND>>,
    selection: Cell<isize>,
    view: RefCell<Option<Result<AutomationView, String>>>,
}

#[test]
#[ignore = "requires permission to create an inactive Win32 desktop"]
fn n029_change_approval_list_is_named_and_selectable_through_ui_automation() {
    with_desktop("uia", run_automation);
}

fn run_automation() {
    let (before, after) = sides();
    let structure = ReviewStructure::derive(None, &before, &after);
    let driver = AutomationDriver {
        ticks: Cell::new(0), worker: RefCell::new(None), list: Cell::new(None), selection: Cell::new(-1),
        view: RefCell::new(None),
    };
    let accepted = unsafe {
        let instance = Some(HINSTANCE(GetModuleHandleW(None).unwrap().0));
        let owner = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Change outline automation fixture"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 340, 180, None, None, instance, None).unwrap();
        let _ = SetActiveWindow(owner);
        let previous = TEST_DOCUMENT_CHANGE_WORK_AREA.replace(Some(RECT { left: -30_000, top: -30_000, right: 30_000, bottom: 30_000 }));
        SetWindowLongPtrW(owner, GWLP_USERDATA, (&raw const driver) as isize);
        assert_ne!(SetTimer(Some(owner), 2, 25, Some(drive_automation)), 0);
        let accepted = confirm_agent_edit(owner, &before, &after);
        let _ = KillTimer(Some(owner), 2);
        TEST_DOCUMENT_CHANGE_WORK_AREA.set(previous);
        DestroyWindow(owner).unwrap();
        accepted
    };
    if let Some((_, worker)) = driver.worker.take() {
        worker.join().expect("UI Automation worker panicked");
    }
    assert_eq!(accepted, Ok(false), "the fixture only reads and closes the window");
    let view = driver.view.take().expect("UI Automation driver ran").unwrap();
    // Win32 names a list box after the static text directly before it, without the mnemonic marker.
    assert!(view.list_name.starts_with("변경 구조") && !view.list_name.contains('&')
        && view.list_name.contains(&structure.summary()), "{view:?}");
    assert!(view.list_is_list && view.list_focusable && view.list_inside_dialog, "{view:?}");
    assert!(view.items_are_list_items, "{view:?}");
    assert_eq!(view.item_names, structure.rows(), "every structure row is an accessible list item");
    // The list does not take the labels that name the two approval panes.
    assert_eq!(view.pane_names, ["현재 선택 내용".to_owned(), "바꿀 내용".to_owned()]);
    assert!(view.selected);
    assert_eq!(driver.selection.get(), SELECTED as isize, "selection through UI Automation reaches the list box");
}

unsafe extern "system" fn drive_automation(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(driver) = (unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const AutomationDriver).as_ref() })
        else { return };
    let dialog = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }.ok().filter(|&window| {
        window != owner && unsafe { GetWindow(window, GW_OWNER) }.ok() == Some(owner)
    });
    driver.ticks.set(driver.ticks.get() + 1);
    let finish = |view: Result<AutomationView, String>| {
        driver.view.replace(Some(view));
        unsafe {
            let _ = KillTimer(Some(owner), timer);
            match dialog {
                Some(dialog) => { SendMessageW(dialog, WM_CLOSE, None, None); }
                None => PostQuitMessage(1),
            }
        }
    };
    if driver.ticks.get() >= 400 {
        return finish(Err("UI Automation fixture timed out".into()));
    }
    let Some(dialog) = dialog else { return };
    if driver.worker.borrow().is_none() {
        let child = |id: u16| unsafe { GetDlgItem(Some(dialog), i32::from(id)) };
        let (Ok(list), Ok(before), Ok(after)) = (child(CHANGE_OUTLINE), child(EDIT_BEFORE), child(EDIT_AFTER)) else {
            return finish(Err("missing approval control".into()));
        };
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) }.0.addr();
        let addresses = [dialog, list, before, after].map(|window| window.0.addr());
        let (sender, reply) = mpsc::channel();
        let worker = std::thread::spawn(move || { let _ = sender.send(automation_view(desktop, addresses)); });
        driver.list.set(Some(list));
        driver.worker.replace(Some((reply, worker)));
        return;
    }
    let received = driver.worker.borrow().as_ref().and_then(|(reply, _)| reply.try_recv().ok());
    let Some(view) = received else { return };
    if let Some(list) = driver.list.get() {
        driver.selection.set(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0);
    }
    finish(view.map_err(|error| error.to_string()));
}

fn automation_view(desktop: usize, [dialog, list, before, after]: [usize; 4]) -> windows::core::Result<AutomationView> {
    windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
    unsafe {
        SetThreadDesktop(HANDLE(std::ptr::without_provenance_mut(desktop))).ok()?;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = (|| {
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let element = |address: usize| client.ElementFromHandle(HWND(std::ptr::without_provenance_mut(address)));
            let (window, list_element) = (element(dialog)?, element(list)?);
            let items = list_element.FindAll(TreeScope_Children, &client.CreateTrueCondition()?)?;
            let mut item_names = Vec::new();
            let mut items_are_list_items = true;
            for index in 0..items.Length()? {
                let item = items.GetElement(index)?;
                items_are_list_items &= item.CurrentControlType()? == UIA_ListItemControlTypeId;
                item_names.push(item.CurrentName()?.to_string());
            }
            let selected = if item_names.len() > SELECTED {
                let item = items.GetElement(SELECTED as i32)?;
                let pattern: IUIAutomationSelectionItemPattern = item.GetCurrentPatternAs(UIA_SelectionItemPatternId)?;
                pattern.Select()?;
                pattern.CurrentIsSelected()?.as_bool()
            } else {
                false
            };
            let (outer, inner) = (window.CurrentBoundingRectangle()?, list_element.CurrentBoundingRectangle()?);
            Ok(AutomationView {
                list_name: list_element.CurrentName()?.to_string(),
                list_is_list: list_element.CurrentControlType()? == UIA_ListControlTypeId,
                list_focusable: list_element.CurrentIsKeyboardFocusable()?.as_bool(),
                list_inside_dialog: inner.left < inner.right && inner.top < inner.bottom && outer.left <= inner.left
                    && inner.right <= outer.right && outer.top <= inner.top && inner.bottom <= outer.bottom,
                item_names, items_are_list_items,
                pane_names: [element(before)?.CurrentName()?.to_string(), element(after)?.CurrentName()?.to_string()],
                selected,
            })
        })();
        CoUninitialize();
        result
    }
}
