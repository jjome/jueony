use std::cell::Cell;
use std::collections::HashSet;
use std::fmt;
use std::num::NonZeroU64;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{
    E_ACCESSDENIED, E_FAIL, ERROR_INVALID_WINDOW_HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, DEFAULT_CHARSET, DeleteObject, HFONT, HGDIOBJ, LOGFONTW};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, NMHDR, TCIF_PARAM, TCIF_TEXT,
    TCITEMW, TCM_ADJUSTRECT, TCM_GETCURSEL, TCM_GETITEMCOUNT, TCM_GETITEMW, TCM_INSERTITEMW,
    TCM_SETCURSEL, TCN_SELCHANGE, TCS_FOCUSNEVER, TCS_SINGLELINE, WC_TABCONTROLW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetDlgCtrlID, GetParent, GetWindowThreadProcessId, HMENU,
    SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos,
    ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_NCDESTROY, WM_SETFONT, WS_CHILD,
};
use windows::core::{Error, PWSTR};

const MAX_TABS: usize = 128;
pub(crate) const MAX_LABEL_UNITS: usize = 260;
const BASE_DPI: u32 = 96;
const SUBCLASS_ID: usize = 1;
static NEXT_CONTROL_ID: AtomicU32 = AtomicU32::new(0x4a00);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct DocumentTabId(NonZeroU64);

impl DocumentTabId {
    pub(crate) const fn new(value: u64) -> Option<Self> {
        match NonZeroU64::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub(crate) const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DocumentTab {
    pub(crate) id: DocumentTabId,
    pub(crate) label: String,
}

#[derive(Debug)]
pub(crate) enum DocumentTabsError {
    DuplicateId,
    InvalidLabel,
    TooManyTabs,
    UnknownSelection,
    NativeListMismatch,
    InvalidGeometry,
    Unavailable,
    Windows(Error),
}

impl fmt::Display for DocumentTabsError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        use DocumentTabsError::*;
        output.write_str(match self {
            DuplicateId | UnknownSelection => "문서 탭의 선택이나 식별자를 확인하세요.",
            InvalidLabel => "문서 탭 이름은 260 UTF-16 코드 단위 이내의 한 줄이어야 합니다.",
            TooManyTabs => "문서 탭은 128개까지 열 수 있습니다.",
            NativeListMismatch => "Windows의 탭 목록과 편집기 문서 목록이 다릅니다.",
            InvalidGeometry => "문서 탭의 크기나 배율을 적용할 수 없습니다.",
            Unavailable | Windows(_) => "문서 탭을 사용할 수 없습니다.",
        })
    }
}

impl std::error::Error for DocumentTabsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Windows(error) => Some(error),
            _ => None,
        }
    }
}

impl From<Error> for DocumentTabsError {
    fn from(error: Error) -> Self {
        Self::Windows(error)
    }
}

type Result<T> = std::result::Result<T, DocumentTabsError>;

pub(crate) struct DocumentTabs {
    owner: HWND,
    control: NativeControl,
    font: TabFont,
    rows: Vec<TabRow>,
    selected: Option<DocumentTabId>,
    left: i32,
    width: u32,
    height: u32,
    /// Keeps the native strip hidden while another view (the Hangul-style tab row) shows the tabs.
    concealed: bool,
}

impl DocumentTabs {
    pub(crate) fn attach(owner: HWND) -> Result<Self> {
        verify_owner(owner)?;
        let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_TAB_CLASSES };
        if !unsafe { InitCommonControlsEx(&classes) }.as_bool() {
            return Err(Error::from_hresult(E_FAIL).into());
        }
        let dpi = unsafe { GetDpiForWindow(owner) };
        let font = TabFont::create(if dpi == 0 { BASE_DPI } else { dpi })?;
        let control = NativeControl::create(owner, &font)?;
        Ok(Self { owner, control, font, rows: Vec::new(), selected: None, left: 0, width: 0, height: 0, concealed: false })
    }

    /// Fully validates a replacement on a hidden child before publishing it as the current list.
    pub(crate) fn replace(&mut self, tabs: &[DocumentTab], selected: Option<DocumentTabId>) -> Result<()> {
        self.current_control()?;
        let rows = checked_rows(tabs)?;
        let index = selection_index(&rows, selected)?;
        if rows == self.rows {
            return self.select(selected);
        }

        let staged = NativeControl::create(self.owner, &self.font)?;
        let hwnd = staged.hwnd();
        for (index, row) in rows.iter().enumerate() {
            let mut item = TCITEMW {
                mask: TCIF_TEXT | TCIF_PARAM,
                pszText: PWSTR(row.label.as_ptr().cast_mut()),
                lParam: row_token(index),
                ..Default::default()
            };
            let inserted = unsafe { SendMessageW(hwnd, TCM_INSERTITEMW, Some(WPARAM(index)), Some(as_lparam(&mut item))) }.0;
            if inserted != index as isize {
                return Err(DocumentTabsError::NativeListMismatch);
            }
        }
        check_native_rows(hwnd, &rows)?;
        set_native_selection(hwnd, index)?;
        let height = position_control(hwnd, self.left, self.width, !rows.is_empty())?;

        let old = std::mem::replace(&mut self.control, staged);
        self.rows = rows;
        self.selected = selected;
        self.height = height;
        update_visibility(old.hwnd(), 0);
        update_visibility(hwnd, if self.concealed { 0 } else { height });
        Ok(())
    }

    /// Applies the caller's selected tab without raising a user-selection notification.
    pub(crate) fn select(&mut self, selected: Option<DocumentTabId>) -> Result<()> {
        let hwnd = self.current_control()?;
        let index = selection_index(&self.rows, selected)?;
        check_native_rows(hwnd, &self.rows)?;
        set_native_selection(hwnd, index)?;
        self.selected = selected;
        Ok(())
    }

    /// Places the strip along the owner's top edge and returns the reserved height in pixels.
    pub(crate) fn resize_at(&mut self, left: i32, width_px: u32, dpi: u32) -> Result<u32> {
        let hwnd = self.current_control()?;
        if left == self.left && width_px == self.width && dpi == self.font.dpi {
            return Ok(self.height);
        }
        let font = (dpi != self.font.dpi).then(|| TabFont::create(dpi)).transpose()?;
        if let Some(font) = &font {
            font.apply(hwnd);
        }
        let height = position_control(hwnd, left, width_px, !self.rows.is_empty());
        if height.is_err() && font.is_some() {
            self.font.apply(hwnd);
        }
        let height = height?;
        if let Some(font) = font {
            self.font = font;
        }
        self.left = left;
        self.width = width_px;
        self.height = height;
        update_visibility(hwnd, if self.concealed { 0 } else { height });
        Ok(height)
    }

    /// Hides the native strip; selection still works through the stored rows.
    pub(crate) fn conceal(&mut self) {
        self.concealed = true;
        if let Ok(hwnd) = self.current_control() {
            update_visibility(hwnd, 0);
        }
    }

    pub(crate) fn height_px(&self) -> u32 {
        self.height
    }

    /// Reads a synchronous parent WM_NOTIFY and reselects the committed tab until the caller accepts.
    ///
    /// # Safety
    /// For a nonzero parameter the caller supplies the unmodified, live NMHDR pointer from Win32
    /// during delivery of that WM_NOTIFY. The pointer is never retained by the strip.
    pub(crate) unsafe fn selection_request(
        &self, receiver: HWND, word: WPARAM, parameter: LPARAM,
    ) -> Result<Option<DocumentTabId>> {
        if receiver != self.owner || word.0 != self.control.id as usize || parameter.0 == 0 {
            return Ok(None);
        }
        let hwnd = self.current_control()?;
        let notice = unsafe { std::ptr::with_exposed_provenance::<NMHDR>(parameter.0 as usize).read_unaligned() };
        if notice.hwndFrom != hwnd || notice.idFrom != word.0 || notice.code != TCN_SELCHANGE {
            return Ok(None);
        }
        check_native_rows(hwnd, &self.rows)?;
        let requested = native_selection(hwnd);
        let committed = selection_index(&self.rows, self.selected)?;
        set_native_selection(hwnd, committed)?;
        if requested < 0 && self.rows.is_empty() {
            return Ok(None);
        }
        let row = usize::try_from(requested).ok().and_then(|index| self.rows.get(index))
            .ok_or(DocumentTabsError::NativeListMismatch)?;
        Ok((Some(row.id) != self.selected).then_some(row.id))
    }

    fn current_control(&self) -> Result<HWND> {
        verify_owner(self.owner)?;
        let hwnd = self.control.hwnd();
        if hwnd == HWND::default() || unsafe { GetParent(hwnd) }.ok() != Some(self.owner)
            || unsafe { GetDlgCtrlID(hwnd) } != self.control.id
        {
            return Err(DocumentTabsError::Unavailable);
        }
        Ok(hwnd)
    }
}

#[derive(PartialEq, Eq)]
struct TabRow {
    id: DocumentTabId,
    label: Vec<u16>,
}

fn checked_rows(tabs: &[DocumentTab]) -> Result<Vec<TabRow>> {
    if tabs.len() > MAX_TABS {
        return Err(DocumentTabsError::TooManyTabs);
    }
    let mut seen = HashSet::with_capacity(tabs.len());
    tabs.iter().map(|tab| {
        if !seen.insert(tab.id) {
            return Err(DocumentTabsError::DuplicateId);
        }
        if tab.label.is_empty() || tab.label.chars().any(char::is_control)
            || tab.label.encode_utf16().count() > MAX_LABEL_UNITS
        {
            return Err(DocumentTabsError::InvalidLabel);
        }
        Ok(TabRow { id: tab.id, label: tab.label.encode_utf16().chain([0]).collect() })
    }).collect()
}

fn selection_index(rows: &[TabRow], selected: Option<DocumentTabId>) -> Result<isize> {
    selected.map_or(Ok(-1), |id| rows.iter().position(|row| row.id == id)
        .map(|index| index as isize).ok_or(DocumentTabsError::UnknownSelection))
}

fn row_token(index: usize) -> LPARAM {
    LPARAM(index as isize + 1)
}

fn check_native_rows(hwnd: HWND, rows: &[TabRow]) -> Result<()> {
    if unsafe { SendMessageW(hwnd, TCM_GETITEMCOUNT, None, None) }.0 != rows.len() as isize {
        return Err(DocumentTabsError::NativeListMismatch);
    }
    for (index, row) in rows.iter().enumerate() {
        // One extra unit distinguishes an overlong native label from the largest valid label.
        let mut label = [0; MAX_LABEL_UNITS + 2];
        let mut item = TCITEMW {
            mask: TCIF_TEXT | TCIF_PARAM,
            pszText: PWSTR(label.as_mut_ptr()),
            cchTextMax: label.len() as i32,
            ..Default::default()
        };
        let returned = unsafe { SendMessageW(hwnd, TCM_GETITEMW, Some(WPARAM(index)), Some(as_lparam(&mut item))) };
        if returned.0 == 0 || item.lParam != row_token(index)
            || label[..row.label.len()] != row.label
        {
            return Err(DocumentTabsError::NativeListMismatch);
        }
    }
    Ok(())
}

fn native_selection(hwnd: HWND) -> isize {
    unsafe { SendMessageW(hwnd, TCM_GETCURSEL, None, None) }.0
}

fn set_native_selection(hwnd: HWND, index: isize) -> Result<()> {
    unsafe { SendMessageW(hwnd, TCM_SETCURSEL, Some(WPARAM(index as usize)), None) };
    if native_selection(hwnd) != index {
        return Err(DocumentTabsError::NativeListMismatch);
    }
    Ok(())
}

fn position_control(hwnd: HWND, left: i32, width: u32, has_rows: bool) -> Result<u32> {
    let width = i32::try_from(width).map_err(|_| DocumentTabsError::InvalidGeometry)?;
    let height = if width == 0 || !has_rows {
        0
    } else {
        let mut rect = RECT { left: 0, top: 0, right: width, bottom: 0 };
        unsafe { SendMessageW(hwnd, TCM_ADJUSTRECT, Some(WPARAM(1)), Some(as_lparam(&mut rect))) };
        rect.bottom.checked_sub(rect.top).filter(|&height| height > 0)
            .ok_or(DocumentTabsError::InvalidGeometry)?
    };
    unsafe { SetWindowPos(hwnd, None, left, 0, width, height, SWP_NOACTIVATE | SWP_NOZORDER)? };
    Ok(height as u32)
}

fn update_visibility(hwnd: HWND, height: u32) {
    let _ = unsafe { ShowWindow(hwnd, if height == 0 { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
}

fn verify_owner(owner: HWND) -> Result<()> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut pid = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut pid)) };
    if thread == 0 {
        return Err(Error::from_hresult(ERROR_INVALID_WINDOW_HANDLE.to_hresult()).into());
    }
    if pid != std::process::id() || thread != unsafe { GetCurrentThreadId() } {
        return Err(Error::from_hresult(E_ACCESSDENIED).into());
    }
    Ok(())
}

fn as_lparam<T>(value: &mut T) -> LPARAM {
    LPARAM(std::ptr::from_mut(value).expose_provenance() as isize)
}

struct TabFont {
    handle: HFONT,
    dpi: u32,
}

impl TabFont {
    fn create(dpi: u32) -> Result<Self> {
        if dpi == 0 {
            return Err(DocumentTabsError::InvalidGeometry);
        }
        let height = (12 * u64::from(dpi)).div_ceil(u64::from(BASE_DPI));
        let height = i32::try_from(height).map_err(|_| DocumentTabsError::InvalidGeometry)?;
        let mut font = LOGFONTW { lfHeight: -height, lfWeight: 400, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in font.lfFaceName.iter_mut().zip("Segoe UI".encode_utf16()) {
            *out = unit;
        }
        let handle = unsafe { CreateFontIndirectW(&font) };
        if handle.is_invalid() {
            return Err(Error::from_hresult(E_FAIL).into());
        }
        Ok(Self { handle, dpi })
    }

    fn apply(&self, hwnd: HWND) {
        unsafe { SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(self.handle.0.addr())), Some(LPARAM(1))) };
    }
}

impl Drop for TabFont {
    fn drop(&mut self) {
        let _ = unsafe { DeleteObject(HGDIOBJ(self.handle.0)) };
    }
}

struct NativeControl {
    handle: Rc<Cell<HWND>>,
    id: i32,
}

impl NativeControl {
    fn create(owner: HWND, font: &TabFont) -> Result<Self> {
        let id = NEXT_CONTROL_ID.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |next| {
            (next < i32::MAX as u32).then(|| next + 1)
        }).map_err(|_| DocumentTabsError::Unavailable)? as i32;
        let instance = unsafe { GetModuleHandleW(None)? };
        let handle = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(), WC_TABCONTROLW, None,
                WS_CHILD | WINDOW_STYLE(TCS_SINGLELINE | TCS_FOCUSNEVER),
                0, 0, 0, 0, Some(owner), Some(HMENU(std::ptr::without_provenance_mut(id as usize))),
                Some(HINSTANCE(instance.0)), None,
            )?
        };
        let control = Self { handle: Rc::new(Cell::new(handle)), id };
        let binding = Rc::into_raw(control.handle.clone());
        if !unsafe { SetWindowSubclass(handle, Some(control_proc), SUBCLASS_ID, binding.expose_provenance()) }.as_bool() {
            unsafe { drop(Rc::from_raw(binding)) };
            return Err(Error::from_hresult(E_FAIL).into());
        }
        font.apply(handle);
        Ok(control)
    }

    fn hwnd(&self) -> HWND {
        self.handle.get()
    }
}

impl Drop for NativeControl {
    fn drop(&mut self) {
        let hwnd = self.hwnd();
        if hwnd != HWND::default() {
            let _ = unsafe { DestroyWindow(hwnd) };
        }
    }
}

unsafe extern "system" fn control_proc(
    hwnd: HWND, message: u32, word: WPARAM, parameter: LPARAM, _: usize, binding: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        // Windows owns this reference from subclass installation through final destruction.
        let handle = unsafe { Rc::from_raw(std::ptr::with_exposed_provenance::<Cell<HWND>>(binding)) };
        handle.set(HWND::default());
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(control_proc), SUBCLASS_ID) };
    }
    unsafe { DefSubclassProc(hwnd, message, word, parameter) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_tabs_distinguish_large_ids_and_preserve_scalar_boundaries() {
        let first = DocumentTabId::new(1).unwrap();
        let last = DocumentTabId::new(u64::MAX).unwrap();
        assert!(DocumentTabId::new(0).is_none());
        assert_eq!(last.get(), u64::MAX);
        let limit = format!("{}📝", "한".repeat(MAX_LABEL_UNITS - 2));
        let rows = checked_rows(&[
            DocumentTab { id: last, label: limit.clone() },
            DocumentTab { id: first, label: limit.clone() },
        ]).unwrap();
        assert_eq!(rows[0].label.len(), MAX_LABEL_UNITS + 1);
        assert_eq!(String::from_utf16(&rows[0].label[..MAX_LABEL_UNITS]).unwrap(), limit);
        assert_eq!(selection_index(&rows, Some(last)).unwrap(), 0);
        assert_eq!(selection_index(&rows, Some(first)).unwrap(), 1);
        assert_eq!(selection_index(&rows, None).unwrap(), -1);
        assert!(matches!(selection_index(&rows, DocumentTabId::new(2)), Err(DocumentTabsError::UnknownSelection)));
    }

    #[test]
    fn rejects_duplicate_ids_and_unrepresentable_tab_labels() {
        let id = DocumentTabId::new(1).unwrap();
        assert!(matches!(checked_rows(&[
            DocumentTab { id, label: "중복".into() },
            DocumentTab { id, label: "다른 표시".into() },
        ]), Err(DocumentTabsError::DuplicateId)));
        for label in [String::new(), "다음\n줄".into(), "널\0문자".into(), "a".repeat(MAX_LABEL_UNITS + 1)] {
            assert!(matches!(checked_rows(&[DocumentTab { id, label }]), Err(DocumentTabsError::InvalidLabel)));
        }
        let too_many = vec![DocumentTab { id, label: "한글".into() }; MAX_TABS + 1];
        assert!(matches!(checked_rows(&too_many), Err(DocumentTabsError::TooManyTabs)));
    }

    #[test]
    fn invalid_owner_cannot_create_a_strip() {
        assert!(matches!(DocumentTabs::attach(HWND::default()), Err(DocumentTabsError::Windows(error))
            if error.code() == ERROR_INVALID_WINDOW_HANDLE.to_hresult()));
    }
}
