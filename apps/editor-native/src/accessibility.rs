use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jueony_editor_native::DocumentPage;
use windows::Win32::Foundation::{
    E_ACCESSDENIED, ERROR_INVALID_WINDOW_HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::UIA_E_ELEMENTNOTAVAILABLE;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, ES_READONLY, GetParent, GetWindowThreadProcessId, HTTRANSPARENT,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ERASEBKGND,
    WM_NCDESTROY, WM_NCHITTEST, WM_PAINT, WM_PRINT, WM_PRINTCLIENT, WM_SETFOCUS, WM_SETTEXT,
    WS_CHILD, WS_DISABLED,
};
use windows::core::{Error, HRESULT, PCWSTR, Result, w};

use windows::Win32::{
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    UI::{Accessibility::{CAccPropServices, IAccPropServices, PROPID_ACC_NAME}, WindowsAndMessaging::OBJID_CLIENT},
};

pub(crate) fn set_control_name(hwnd: HWND, name: Option<PCWSTR>) {
    let Ok(_apartment) = crate::file_dialog::DialogApartment::enter() else { return };
    let Ok(service) = (unsafe { CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER) })
        else { return };
    unsafe {
        if let Some(name) = name {
            let _ = service.SetHwndPropStr(hwnd, OBJID_CLIENT.0 as u32, 0, PROPID_ACC_NAME, name);
        } else {
            let _ = service.ClearHwndProps(hwnd, OBJID_CLIENT.0 as u32, 0, &[PROPID_ACC_NAME]);
        }
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) fn accessible_client(hwnd: HWND) -> std::result::Result<(String, i32, i32), Box<dyn std::error::Error>> {
    use windows::core::Interface;
    use windows::Win32::{
        System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_I4, VariantToInt32},
        UI::Accessibility::{AccessibleObjectFromWindow, IAccessible},
    };
    let _apartment = crate::file_dialog::DialogApartment::enter().map_err(|error| error.to_string())?;
    let mut raw = std::ptr::null_mut();
    let child = VARIANT { Anonymous: VARIANT_0 { Anonymous: std::mem::ManuallyDrop::new(VARIANT_0_0 {
        vt: VT_I4, Anonymous: VARIANT_0_0_0 { lVal: 0 }, ..Default::default()
    }) } };
    unsafe {
        AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw)?;
        if raw.is_null() { return Err(Error::from_hresult(windows::Win32::Foundation::E_POINTER).into()); }
        let accessible = IAccessible::from_raw(raw);
        let name = accessible.get_accName(&child).unwrap_or_default().to_string();
        let role = VariantToInt32(&accessible.get_accRole(&child)?)?;
        let state = VariantToInt32(&accessible.get_accState(&child)?)?;
        Ok((name, role, state))
    }
}

const MAX_TEXT_UNITS: usize = 4096;
const SUBCLASS_ID: usize = 1;
const PAGE_NAME: PCWSTR = w!("현재 쪽 텍스트");

/// Publishes only an owned snapshot to a stock Windows read-only Edit control.
/// Keeping the proxy in a child window preserves the owner's standard UI Automation provider.
pub(crate) struct PageAccessibility {
    owner: HWND,
    text: AccessibleChild,
    label: AccessibleChild,
    left: Cell<i32>,
    last: RefCell<Vec<u16>>,
}

impl PageAccessibility {
    pub(crate) fn attach(owner: HWND) -> Result<Self> {
        verify_owner(owner)?;
        // The native EDIT proxy uses the preceding STATIC sibling as its accessible label.
        let label = AccessibleChild::create(owner, 0, w!("STATIC"), PAGE_NAME, WINDOW_STYLE(0))?;
        let text = AccessibleChild::create(
            owner, 1, w!("EDIT"), w!(""), WS_DISABLED | WINDOW_STYLE(ES_READONLY as u32),
        )?;
        unsafe {
            let _ = ShowWindow(label.hwnd(), SW_SHOWNOACTIVATE);
            let _ = ShowWindow(text.hwnd(), SW_SHOWNOACTIVATE);
        }
        Ok(Self { owner, text, label, left: Cell::new(0), last: RefCell::new(vec![0]) })
    }

    pub(crate) fn set_document_left(&self, left: i32) {
        if self.left.replace(left) == left {
            return;
        }
        for (child, offset) in [(&self.label, 0), (&self.text, 1)] {
            let _ = unsafe { SetWindowPos(child.hwnd(), None, left + offset, 0, 1, 1,
                SWP_NOACTIVATE | SWP_NOZORDER) };
        }
    }

    /// Replaces the current visible page snapshot. Use None when there is no published page.
    pub(crate) fn publish(&self, page: Option<&DocumentPage>) -> Result<()> {
        let hwnd = self.text.hwnd();
        if hwnd == HWND::default() || unsafe { GetParent(hwnd) }.ok() != Some(self.owner) {
            return Err(Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)));
        }
        let next = page_snapshot(page);
        if *self.last.borrow() == next {
            return Ok(());
        }
        self.text.publish(&next)?;
        self.last.replace(next);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn hwnd(&self) -> HWND {
        self.text.hwnd()
    }
}

fn verify_owner(owner: HWND) -> Result<()> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread == 0 {
        return Err(Error::from_hresult(ERROR_INVALID_WINDOW_HANDLE.to_hresult()));
    }
    if thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
        return Err(Error::from_hresult(E_ACCESSDENIED));
    }
    Ok(())
}

fn page_snapshot(page: Option<&DocumentPage>) -> Vec<u16> {
    let mut units = Vec::new();
    let mut previous_baseline: Option<f64> = None;
    'runs: for run in page.into_iter().flat_map(|page| &page.text).filter(|run| !run.text.is_empty()) {
        let new_line = previous_baseline.is_some_and(|baseline| {
            (baseline - run.baseline_y).abs() > 0.5
        });
        previous_baseline = Some(run.baseline_y);
        let separator = if new_line { " · " } else { "" };
        for character in separator.chars().chain(run.text.chars()) {
            let character = if character.is_control() { ' ' } else { character };
            if units.len() + character.len_utf16() > MAX_TEXT_UNITS {
                if units.len() == MAX_TEXT_UNITS {
                    let last = units.pop().expect("at the fixed text limit");
                    if (0xdc00..=0xdfff).contains(&last) {
                        units.pop();
                    }
                }
                units.push('…' as u16);
                break 'runs;
            }
            units.extend_from_slice(character.encode_utf16(&mut [0; 2]));
        }
    }
    units.push(0);
    units
}

struct AccessibleChild {
    lifetime: Rc<ChildLifetime>,
}

struct ChildLifetime {
    hwnd: Cell<HWND>,
    publishing: Cell<bool>,
}

impl AccessibleChild {
    fn create(owner: HWND, x: i32, class: PCWSTR, initial: PCWSTR, style: WINDOW_STYLE) -> Result<Self> {
        let instance = unsafe { GetModuleHandleW(None)? };
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(), class, initial, WS_CHILD | style,
                x, 0, 1, 1, Some(owner), None, Some(HINSTANCE(instance.0)), None,
            )?
        };
        let child = Self { lifetime: Rc::new(ChildLifetime { hwnd: Cell::new(hwnd), publishing: Cell::new(false) }) };
        let binding = Rc::into_raw(child.lifetime.clone());
        if !unsafe { SetWindowSubclass(hwnd, Some(child_proc), SUBCLASS_ID, binding as usize) }.as_bool() {
            let error = Error::from_thread();
            unsafe { drop(Rc::from_raw(binding)) };
            return Err(error);
        }
        Ok(child)
    }

    fn hwnd(&self) -> HWND {
        self.lifetime.hwnd.get()
    }

    fn publish(&self, text: &[u16]) -> Result<()> {
        self.lifetime.publishing.set(true);
        let result = unsafe { SetWindowTextW(self.hwnd(), PCWSTR(text.as_ptr())) };
        self.lifetime.publishing.set(false);
        result
    }
}

impl Drop for AccessibleChild {
    fn drop(&mut self) {
        let hwnd = self.hwnd();
        if hwnd != HWND::default() {
            let _ = unsafe { DestroyWindow(hwnd) };
        }
    }
}

unsafe extern "system" fn child_proc(
    hwnd: HWND, message: u32, word: WPARAM, parameter: LPARAM, _: usize, binding: usize,
) -> LRESULT {
    match message {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_SETFOCUS => {
            // An explicit UIA focus request can reach even a disabled stock Edit.
            let previous = HWND(std::ptr::without_provenance_mut(word.0));
            let previous = (previous != hwnd && verify_owner(previous).is_ok()).then_some(previous);
            let _ = unsafe { SetFocus(previous) };
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            LRESULT(0)
        }
        WM_PRINT | WM_PRINTCLIENT => LRESULT(0),
        WM_SETTEXT if !unsafe { &*(binding as *const ChildLifetime) }.publishing.get() => LRESULT(0),
        WM_NCDESTROY => {
            // Release the subclass's strong reference when Windows destroys this exact HWND.
            let lifetime = unsafe { Rc::from_raw(binding as *const ChildLifetime) };
            lifetime.hwnd.set(HWND::default());
            let _ = unsafe { RemoveWindowSubclass(hwnd, Some(child_proc), SUBCLASS_ID) };
            unsafe { DefSubclassProc(hwnd, message, word, parameter) }
        }
        _ => unsafe { DefSubclassProc(hwnd, message, word, parameter) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{BodyUnderline, FontSlant, FontWeight, PageRect, PageTextRun};

    #[test]
    fn page_text_combines_runs_and_normalizes_control_characters() {
        let page = example_page(&[("접근", 18.0), ("성 📝\0", 18.0), ("둘째\t줄", 40.0)]);
        let snapshot = page_snapshot(Some(&page));
        assert_eq!(
            String::from_utf16(&snapshot[..snapshot.len() - 1]).unwrap(),
            "접근성 📝  · 둘째 줄",
        );
        assert_eq!(snapshot.last(), Some(&0));
        assert_eq!(page_snapshot(None), [0]);
    }

    #[test]
    fn page_text_bound_keeps_surrogate_pairs_valid() {
        let text = format!("{}😀x", "a".repeat(MAX_TEXT_UNITS - 2));
        let page = example_page(&[(&text, 18.0)]);
        let snapshot = page_snapshot(Some(&page));
        assert!(snapshot.len() <= MAX_TEXT_UNITS + 1);
        let copied = String::from_utf16(&snapshot[..snapshot.len() - 1]).unwrap();
        assert_eq!(copied, format!("{}…", "a".repeat(MAX_TEXT_UNITS - 2)));
    }

    #[test]
    fn absent_owner_returns_the_native_invalid_window_hresult() {
        let error = PageAccessibility::attach(HWND::default()).err().unwrap();
        assert_eq!(error.code(), ERROR_INVALID_WINDOW_HANDLE.to_hresult());
    }

    fn example_page(runs: &[(&str, f64)]) -> DocumentPage {
        let bounds = PageRect { x: 0.0, y: 0.0, width: 100.0, height: 40.0 };
        DocumentPage {
            index: 0, size: bounds, solid_background: None, gradient_background: None, png_background: None, basic_rectangle: None, basic_rectangle_pair: None, basic_rectangle_triple: None, basic_rectangle_set: Vec::new(), rotated_text_boxes: Vec::new(), cell_text_boxes: Vec::new(), simple_shapes: Vec::new(), simple_shape_owners: Vec::new(), rules: Vec::new(), paragraph_patterns: Vec::new(), ole_objects: Vec::new(), drawings: Default::default(),
            cell_backgrounds: Vec::new(), paragraph_backgrounds: Vec::new(),
            paragraph_borders: Vec::new(),
            text: runs.iter().map(|(text, baseline_y)| PageTextRun {
                text: (*text).into(), bounds, baseline_y: *baseline_y,
                font_family: "Segoe UI".into(), font_size: 12.0, font_weight: FontWeight::Regular,
                font_slant: FontSlant::Upright, underline: BodyUnderline::Off, color: [0, 0, 0], highlight: None, letter_spacing: 0.0, width_ratio: 1.0, effects: Default::default(),
            }).collect(),
            note_marks: Vec::new(), tables: Vec::new(), table_cells: Vec::new(), merged_cells: Vec::new(), pictures: Vec::new(), equations: Vec::new(), text_boxes: Vec::new(),
        }
    }
}
