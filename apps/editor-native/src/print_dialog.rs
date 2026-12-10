use std::{
    fmt,
    mem::{MaybeUninit, align_of, offset_of, size_of},
    ops::Range,
    ptr::NonNull,
    slice,
};

use windows::{
    Win32::{
        Foundation::{GlobalFree, HGLOBAL, HWND},
        Graphics::Gdi::{CreateDCW, DEVMODEW, DM_NUP, DMNUP_ONEUP, DeleteDC, HDC},
        System::{
            Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
        UI::Controls::Dialogs::{
            DEVNAMES, PD_COLLATE, PD_CURRENTPAGE, PD_DISABLEPRINTTOFILE, PD_HIDEPRINTTOFILE,
            PD_NOCURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_PRINTTOFILE, PD_RESULT_APPLY,
            PD_RESULT_CANCEL, PD_RESULT_PRINT, PD_RETURNDC, PD_SELECTION, PD_USEDEVMODECOPIESANDCOLLATE,
            PRINTDLGEXW, PRINTDLGEX_FLAGS, PRINTPAGERANGE, PrintDlgExW, START_PAGE_GENERAL,
        },
    },
    core::{Error, PCWSTR},
};

use windows::Win32::{
    Foundation::{HINSTANCE, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{BST_CHECKED, IsDlgButtonChecked},
        WindowsAndMessaging::{
            BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER,
            DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW, EndDialog, IDCANCEL, IDOK,
            WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WS_CAPTION, WS_CHILD, WS_GROUP, WS_POPUP,
            WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
        },
    },
};

use crate::print_workflow::{PageOrder, PageParity};

const ALL_PAGES: u16 = 610;
const ODD_PAGES: u16 = 611;
const EVEN_PAGES: u16 = 612;
const REVERSE_PAGES: u16 = 613;
const APPLY_ORDER: u16 = IDOK.0 as u16;
const CANCEL_ORDER: u16 = IDCANCEL.0 as u16;

/// On the UI thread, choose the application order and approve a printer range.
/// Pass the returned settings and order to start_print_with_options after
/// generating a contiguous subset PDF for settings.pages().
pub(crate) fn select_printer_with_order(
    owner: HWND, page_count: u32,
) -> Result<Option<(PrintSettings, PageOrder)>, PrintDialogError> {
    if owner.is_invalid() || page_count == 0 {
        return Err(PrintDialogError::InvalidRequest);
    }
    let Some(order) = select_page_order(owner, "프린터 선택")? else {
        return Ok(None);
    };
    Ok(select_printer(owner, page_count)?.map(|settings| (settings, order)))
}

pub(crate) fn select_page_order(owner: HWND, apply: &str) -> Result<Option<PageOrder>, PrintDialogError> {
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(PrintDialogError::Dialog)?;
    let template = page_order_template(apply);
    let mut order = PageOrder::default();
    let result = unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(page_order_proc), LPARAM((&mut order as *mut PageOrder) as isize),
        )
    };
    match result {
        1 => Ok(Some(order)),
        2 => Ok(None),
        _ => Err(PrintDialogError::Dialog(Error::from_thread())),
    }
}

unsafe extern "system" fn page_order_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    use windows::Win32::UI::{
        Controls::CheckRadioButton,
        WindowsAndMessaging::{GWLP_USERDATA, GetWindowLongPtrW, SetWindowLongPtrW},
    };
    match message {
        WM_INITDIALOG => {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
                let _ = CheckRadioButton(hwnd, ALL_PAGES.into(), EVEN_PAGES.into(), ALL_PAGES.into());
            }
            1
        }
        WM_COMMAND if wparam.0 as u16 == APPLY_ORDER => {
            let order = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut PageOrder;
            if !order.is_null() {
                let checked = |id: u16| unsafe { IsDlgButtonChecked(hwnd, id.into()) } == BST_CHECKED.0;
                let parity = if checked(ODD_PAGES) {
                    PageParity::Odd
                } else if checked(EVEN_PAGES) {
                    PageParity::Even
                } else {
                    PageParity::All
                };
                unsafe {
                    *order = PageOrder { parity, reverse: checked(REVERSE_PAGES) };
                    let _ = EndDialog(hwnd, 1);
                }
            }
            1
        }
        WM_CLOSE | WM_COMMAND if message == WM_CLOSE || wparam.0 as u16 == CANCEL_ORDER => {
            let _ = unsafe { EndDialog(hwnd, 2) };
            1
        }
        _ => 0,
    }
}

fn page_order_template(apply: &str) -> Vec<u32> {
    const BUTTON: u16 = 0x0080;
    let radio = BS_AUTORADIOBUTTON as u32;
    let controls = [
        (ALL_PAGES, [10, 10, 140, 13], radio | (WS_GROUP | WS_TABSTOP).0, "범위 내 모든 쪽"),
        (ODD_PAGES, [10, 26, 140, 13], radio, "홀수 쪽만"),
        (EVEN_PAGES, [10, 42, 140, 13], radio, "짝수 쪽만"),
        (REVERSE_PAGES, [10, 62, 140, 13], BS_AUTOCHECKBOX as u32 | (WS_TABSTOP | WS_GROUP).0, "역순"),
        (APPLY_ORDER, [28, 83, 67, 17], BS_DEFPUSHBUTTON as u32 | WS_TABSTOP.0, apply),
        (CANCEL_ORDER, [101, 83, 49, 17], WS_TABSTOP.0, "취소"),
    ];
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, controls.len() as u16, 0, 0, 160, 110, 0, 0];
    units.extend("인쇄할 쪽과 순서".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    for (id, bounds, style, text) in controls {
        if units.len() % 2 != 0 {
            units.push(0);
        }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id, 0xffff, BUTTON]);
        units.extend(text.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}

#[derive(Debug)]
pub(crate) enum PrintDialogError {
    InvalidRequest,
    InvalidRange,
    TooManyPages,
    InvalidSettings,
    Dialog(Error),
    OpenDevice,
}

impl fmt::Display for PrintDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest => output.write_str("인쇄할 문서 쪽이나 소유 창이 없습니다."),
            Self::InvalidRange => output.write_str("문서에 있는 연속된 인쇄 쪽 범위를 선택하세요."),
            Self::TooManyPages => write!(output, "한 작업에서 인쇄할 수 있는 범위는 최대 {MAX_PREVIEW_PAGES}쪽입니다."),
            Self::InvalidSettings => output.write_str("선택한 프린터의 인쇄 설정을 읽을 수 없습니다."),
            Self::Dialog(error) => write!(output, "인쇄 대화상자를 사용할 수 없습니다. {error}"),
            Self::OpenDevice => output.write_str("선택한 프린터를 열 수 없습니다."),
        }
    }
}

/// Owns the transferred driver configuration and the zero-based, half-open page range.
#[derive(Clone)]
pub(crate) struct PrintSettings {
    pages: Range<u32>,
    device_name: Vec<u16>,
    device_mode: Vec<MaybeUninit<u32>>,
}

impl PrintSettings {
    #[cfg(test)]
    pub(crate) fn device_name_for_test(&self) -> String {
        String::from_utf16_lossy(self.device_name.strip_suffix(&[0]).unwrap_or(&self.device_name))
    }

    pub(crate) fn pages(&self) -> Range<u32> {
        self.pages.clone()
    }

    /// The same printer and driver settings for `pages` of another document.
    pub(crate) fn with_pages(&self, pages: Range<u32>) -> Self {
        Self { pages, ..self.clone() }
    }

    /// Call on the worker that will use and drop the printer DC.
    pub(crate) fn open_dc(&self) -> Result<PrinterDc, PrintDialogError> {
        self.open_dc_with(&self.device_mode)
    }

    /// The application has already grouped the logical pages into sheets.
    pub(crate) fn open_dc_for_composed_sheets(&self) -> Result<PrinterDc, PrintDialogError> {
        let mode = composed_sheet_mode(&self.device_mode)?;
        self.open_dc_with(&mode)
    }

    fn open_dc_with(&self, mode: &[MaybeUninit<u32>]) -> Result<PrinterDc, PrintDialogError> {
        // Both buffers remain alive for the call. The driver buffer includes its private tail.
        let handle = unsafe {
            CreateDCW(
                PCWSTR::null(),
                PCWSTR(self.device_name.as_ptr()),
                PCWSTR::null(),
                Some(mode.as_ptr().cast()),
            )
        };
        PrinterDc::take(handle).ok_or(PrintDialogError::OpenDevice)
    }
}

fn composed_sheet_mode(mode: &[MaybeUninit<u32>]) -> Result<Vec<MaybeUninit<u32>>, PrintDialogError> {
    const FIELDS_OFFSET: usize = offset_of!(DEVMODEW, dmFields);
    const NUP_OFFSET: usize = offset_of!(DEVMODEW, Anonymous2);
    const WORD: usize = size_of::<u32>();
    const _: () = assert!(FIELDS_OFFSET % WORD == 0 && NUP_OFFSET % WORD == 0);
    // The DEVMODE is the owned copy from copy_device_mode. Windows initializes its public header.
    let bytes = unsafe { slice::from_raw_parts(mode.as_ptr().cast(), size_of_val(mode)) };
    let size = usize::from(unsafe { read_u16(bytes, offset_of!(DEVMODEW, dmSize))? });
    if size < NUP_OFFSET + WORD || size > bytes.len() {
        return Err(PrintDialogError::InvalidSettings);
    }
    let mut request = mode.to_vec();
    let fields = unsafe { request[FIELDS_OFFSET / WORD].assume_init() };
    request[FIELDS_OFFSET / WORD].write(fields | DM_NUP.0);
    request[NUP_OFFSET / WORD].write(DMNUP_ONEUP);
    Ok(request)
}

pub(crate) struct PrinterDc(HDC);

impl PrinterDc {
    fn take(handle: HDC) -> Option<Self> {
        (!handle.is_invalid()).then(|| Self(handle))
    }

    pub(crate) fn handle(&self) -> HDC {
        self.0
    }
}

impl Drop for PrinterDc {
    fn drop(&mut self) {
        // This DC was obtained through PrintDlgExW or CreateDCW.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// Shows the property sheet on the window's UI thread. Cancel and Apply return no settings.
pub(crate) fn select_printer(
    owner: HWND,
    page_count: u32,
) -> Result<Option<PrintSettings>, PrintDialogError> {
    if owner.is_invalid() || page_count == 0 {
        return Err(PrintDialogError::InvalidRequest);
    }

    let _apartment = DialogApartment::enter()?;
    let mut range = PRINTPAGERANGE::default();
    let mut dialog = PRINTDLGEXW {
        lStructSize: size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: owner,
        // RETURNDC also ensures that driver-managed copies and collation are set in DEVMODE.
        Flags: PD_RETURNDC
            | PD_USEDEVMODECOPIESANDCOLLATE
            | PD_NOSELECTION
            | PD_NOCURRENTPAGE
            | PD_HIDEPRINTTOFILE
            | PD_DISABLEPRINTTOFILE,
        nMaxPageRanges: 1,
        lpPageRanges: &mut range,
        nMinPage: 1,
        nMaxPage: page_count,
        nCopies: 1,
        nStartPage: START_PAGE_GENERAL,
        ..Default::default()
    };

    // The property sheet uses our live range buffer for this synchronous call.
    let result = unsafe { PrintDlgExW(&mut dialog) };
    take_result(result, dialog, range, page_count)
}

fn take_result(
    result: windows::core::Result<()>,
    dialog: PRINTDLGEXW,
    range: PRINTPAGERANGE,
    page_count: u32,
) -> Result<Option<PrintSettings>, PrintDialogError> {
    drop(PrinterDc::take(dialog.hDC));
    let mode_handle = dialog.hDevMode;
    let names_handle = dialog.hDevNames;
    let mode = GlobalMemory::take(mode_handle);
    let names = if mode_handle == names_handle { None } else { GlobalMemory::take(names_handle) };
    result.map_err(PrintDialogError::Dialog)?;

    let flags = dialog.Flags;
    let Some(pages) =
        result_pages(dialog.dwResultAction, flags, dialog.nPageRanges, range, page_count)?
    else {
        return Ok(None);
    };
    if dialog.nCopies != 1 || flags.contains(PD_COLLATE) {
        return Err(PrintDialogError::InvalidSettings);
    }
    let names = names.ok_or(PrintDialogError::InvalidSettings)?;
    let mode = mode.ok_or(PrintDialogError::InvalidSettings)?;
    // For the Print outcome, Windows initializes the name through its terminating zero and
    // the size fields of the driver configuration. Allocation padding is not read.
    let device_name = unsafe { copy_device_name(names.lock()?.bytes())? };
    let device_mode = unsafe { copy_device_mode(mode.lock()?.bytes())? };
    Ok(Some(PrintSettings { pages, device_name, device_mode }))
}

fn result_pages(
    action: u32,
    flags: PRINTDLGEX_FLAGS,
    range_count: u32,
    range: PRINTPAGERANGE,
    page_count: u32,
) -> Result<Option<Range<u32>>, PrintDialogError> {
    match action {
        PD_RESULT_CANCEL | PD_RESULT_APPLY => return Ok(None),
        PD_RESULT_PRINT => {}
        _ => return Err(PrintDialogError::InvalidSettings),
    }
    if flags.contains(PD_PRINTTOFILE) {
        return Err(PrintDialogError::InvalidSettings);
    }
    if flags.contains(PD_SELECTION) || flags.contains(PD_CURRENTPAGE) {
        return Err(PrintDialogError::InvalidRange);
    }
    let pages = if flags.contains(PD_PAGENUMS) {
        let first = range.nFromPage;
        let last = range.nToPage;
        if range_count != 1 || first == 0 || first > last || last > page_count {
            return Err(PrintDialogError::InvalidRange);
        }
        (first - 1)..last
    } else {
        0..page_count
    };
    // The app builds a contiguous source PDF before it applies print order.
    if pages.len() > MAX_PREVIEW_PAGES {
        return Err(PrintDialogError::TooManyPages);
    }
    Ok(Some(pages))
}

// The device offset field and the UTF-16 name through its terminator must be initialized.
unsafe fn copy_device_name(bytes: &[MaybeUninit<u8>]) -> Result<Vec<u16>, PrintDialogError> {
    let device_offset = unsafe { read_u16(bytes, offset_of!(DEVNAMES, wDeviceOffset))? };
    let start = usize::from(device_offset) * 2;
    if start < size_of::<DEVNAMES>() {
        return Err(PrintDialogError::InvalidSettings);
    }
    let suffix = bytes.get(start..).ok_or(PrintDialogError::InvalidSettings)?;
    let mut name = Vec::new();
    for word in suffix.chunks_exact(2) {
        let unit = unsafe { u16::from_le_bytes([word[0].assume_init(), word[1].assume_init()]) };
        name.push(unit);
        if unit == 0 {
            return (name.len() > 1).then_some(name).ok_or(PrintDialogError::InvalidSettings);
        }
    }
    Err(PrintDialogError::InvalidSettings)
}

// The dmSize and dmDriverExtra fields must be initialized, when present in the buffer.
unsafe fn copy_device_mode(
    bytes: &[MaybeUninit<u8>],
) -> Result<Vec<MaybeUninit<u32>>, PrintDialogError> {
    const HEADER_SIZE: usize = offset_of!(DEVMODEW, dmFields) + size_of::<u32>();
    const _: () = assert!(align_of::<u32>() >= align_of::<DEVMODEW>());
    let public = usize::from(unsafe { read_u16(bytes, offset_of!(DEVMODEW, dmSize))? });
    let private = usize::from(unsafe { read_u16(bytes, offset_of!(DEVMODEW, dmDriverExtra))? });
    if public < HEADER_SIZE {
        return Err(PrintDialogError::InvalidSettings);
    }
    let source = bytes.get(..public + private).ok_or(PrintDialogError::InvalidSettings)?;
    let buffer_size = source.len().max(size_of::<DEVMODEW>());
    let mut words = vec![MaybeUninit::new(0); buffer_size.div_ceil(size_of::<u32>())];
    // Copy the opaque driver data without interpreting its padding or private fields.
    let destination = words.as_mut_ptr().cast::<MaybeUninit<u8>>();
    unsafe { source.as_ptr().copy_to_nonoverlapping(destination, source.len()) };
    Ok(words)
}

// Both bytes must be initialized when the field is present in the buffer.
unsafe fn read_u16(bytes: &[MaybeUninit<u8>], offset: usize) -> Result<u16, PrintDialogError> {
    let encoded = bytes.get(offset..offset + 2).ok_or(PrintDialogError::InvalidSettings)?;
    Ok(unsafe { u16::from_le_bytes([encoded[0].assume_init(), encoded[1].assume_init()]) })
}

struct GlobalMemory(HGLOBAL);

impl GlobalMemory {
    fn take(handle: HGLOBAL) -> Option<Self> {
        (!handle.is_invalid()).then(|| Self(handle))
    }

    fn lock(&self) -> Result<LockedGlobal<'_>, PrintDialogError> {
        // The dialog provides a global memory allocation whose lifetime we own.
        let length = unsafe { GlobalSize(self.0) };
        if length == 0 || length > isize::MAX as usize {
            return Err(PrintDialogError::InvalidSettings);
        }
        let pointer = unsafe { GlobalLock(self.0) };
        let pointer = NonNull::new(pointer.cast()).ok_or(PrintDialogError::InvalidSettings)?;
        Ok(LockedGlobal { memory: self, pointer, length })
    }
}

impl Drop for GlobalMemory {
    fn drop(&mut self) {
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

struct LockedGlobal<'a> {
    memory: &'a GlobalMemory,
    pointer: NonNull<MaybeUninit<u8>>,
    length: usize,
}

impl LockedGlobal<'_> {
    fn bytes(&self) -> &[MaybeUninit<u8>] {
        // GlobalLock keeps the returned dialog bytes stationary for this borrow.
        unsafe { slice::from_raw_parts(self.pointer.as_ptr(), self.length) }
    }
}

impl Drop for LockedGlobal<'_> {
    fn drop(&mut self) {
        let _ = unsafe { GlobalUnlock(self.memory.0) };
    }
}

struct DialogApartment;

impl DialogApartment {
    fn enter() -> Result<Self, PrintDialogError> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()
        }.map_err(PrintDialogError::Dialog)?;
        Ok(Self)
    }
}

impl Drop for DialogApartment {
    fn drop(&mut self) {
        // Each successful CoInitializeEx, including S_FALSE, requires CoUninitialize.
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::{
        Foundation::E_FAIL,
        Graphics::Gdi::{CreateCompatibleDC, GdiFlush, GetCurrentObject, OBJ_BITMAP},
        System::Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalFlags},
    };

    #[test]
    fn copies_and_collation_land_in_the_public_device_mode_fields() {
        let mut mode = vec![MaybeUninit::new(0_u32); size_of::<DEVMODEW>().div_ceil(4)];
        set_copies(&mut mode, 3, true);
        // SAFETY: the buffer was zero-initialised and is at least one DEVMODEW long.
        let read = unsafe { mode.as_ptr().cast::<DEVMODEW>().read_unaligned() };
        assert_eq!(read.dmFields.0 & 0x8100, 0x8100);
        assert_eq!(unsafe { read.Anonymous1.Anonymous1.dmCopies }, 3);
        assert_eq!(read.dmCollate.0, 1);
        set_copies(&mut mode, 0, false);
        let read = unsafe { mode.as_ptr().cast::<DEVMODEW>().read_unaligned() };
        assert_eq!(unsafe { read.Anonymous1.Anonymous1.dmCopies }, 1);
        assert_eq!(read.dmCollate.0, 0);
        let mut short = vec![MaybeUninit::new(0_u32); 4];
        set_copies(&mut short, 5, true);
        assert!(short.iter().all(|word| unsafe { word.assume_init() } == 0));
    }

    #[test]
    #[cfg(feature = "native-isolated-desktop-tests")]
    fn page_order_dialog_accepts_radio_checkbox_and_cancel_clicks() {
        crate::window::on_test_desktop("PrintOrder", |_| exercise_page_order_dialog());
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    fn exercise_page_order_dialog() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, KillTimer, SetTimer, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
        };
        use windows::core::w;

        let owner = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Print order test"),
                WS_OVERLAPPEDWINDOW, 0, 0, 160, 100, None, None, None, None)
        }.unwrap();
        for (timer, expected) in [(1, Some(PageParity::Even)), (2, None)] {
            assert_ne!(unsafe { SetTimer(Some(owner), timer, 25, Some(click_page_order)) }, 0);
            let result = select_page_order(owner, "미리 보기");
            let _ = unsafe { KillTimer(Some(owner), timer) };
            match (result.unwrap(), expected) {
                (Some(order), Some(PageParity::Even)) => {
                    assert!(matches!(order.parity, PageParity::Even));
                    assert!(order.reverse);
                }
                (None, None) => {}
                _ => panic!("unexpected page order result"),
            }
        }
        unsafe { DestroyWindow(owner) }.unwrap();
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    unsafe extern "system" fn click_page_order(owner: HWND, _: u32, timer: usize, _: u32) {
        use windows::Win32::UI::WindowsAndMessaging::{
            BM_CLICK, GW_ENABLEDPOPUP, GetDlgItem, GetWindow, SendMessageW,
        };
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if dialog == owner {
            return;
        }
        let buttons: &[u16] = if timer == 1 {
            &[EVEN_PAGES, REVERSE_PAGES, APPLY_ORDER]
        } else {
            &[CANCEL_ORDER]
        };
        for &id in buttons {
            let Ok(button) = (unsafe { GetDlgItem(Some(dialog), id.into()) }) else { return };
            unsafe { SendMessageW(button, BM_CLICK, None, None) };
        }
    }

    const GMEM_INVALID_HANDLE: u32 = 0x8000;
    const GMEM_LOCKCOUNT: u32 = 0x00ff;

    #[test]
    fn caps_approved_print_pages_before_pdf_generation() {
        let all = PRINTDLGEX_FLAGS(0);
        let max = MAX_PREVIEW_PAGES as u32;
        let placeholder = PRINTPAGERANGE { nFromPage: 0, nToPage: 0 };
        assert_eq!(result_pages(PD_RESULT_PRINT, all, 0, placeholder, max).unwrap(), Some(0..max));
        for page_count in [max + 1, u32::MAX] {
            assert!(matches!(
                result_pages(PD_RESULT_PRINT, all, 0, placeholder, page_count),
                Err(PrintDialogError::TooManyPages)
            ));
        }
        let last = PRINTPAGERANGE { nFromPage: u32::MAX - max + 1, nToPage: u32::MAX };
        assert_eq!(
            result_pages(PD_RESULT_PRINT, PD_PAGENUMS, 1, last, u32::MAX).unwrap(),
            Some((u32::MAX - max)..u32::MAX)
        );
        let whole = PRINTPAGERANGE { nFromPage: 1, nToPage: u32::MAX };
        assert!(matches!(
            result_pages(PD_RESULT_PRINT, PD_PAGENUMS, 1, whole, u32::MAX),
            Err(PrintDialogError::TooManyPages)
        ));
        assert!(matches!(
            result_pages(PD_RESULT_PRINT, PD_PAGENUMS, 1, whole, 1),
            Err(PrintDialogError::InvalidRange)
        ));
        assert_eq!(result_pages(PD_RESULT_CANCEL, all, 0, placeholder, u32::MAX).unwrap(), None);
    }

    #[test]
    fn dialog_prints_all_or_an_exact_contiguous_range() {
        let two_to_four = PRINTPAGERANGE { nFromPage: 2, nToPage: 4 };
        let all = result_pages(PD_RESULT_PRINT, PRINTDLGEX_FLAGS(0), 0, two_to_four, 5);
        assert_eq!(all.unwrap(), Some(0..5));
        let selected = result_pages(PD_RESULT_PRINT, PD_PAGENUMS, 1, two_to_four, 5);
        assert_eq!(selected.unwrap(), Some(1..4));
        let first = PRINTPAGERANGE { nFromPage: 1, nToPage: 1 };
        assert_eq!(result_pages(PD_RESULT_PRINT, PD_PAGENUMS, 1, first, 1).unwrap(), Some(0..1));
    }

    #[test]
    fn unsupported_flags_and_out_of_bounds_ranges_do_not_broaden_printing() {
        let one = PRINTPAGERANGE { nFromPage: 1, nToPage: 1 };
        let invalid_ranges = [
            (0, one),
            (2, one),
            (1, PRINTPAGERANGE { nFromPage: 0, nToPage: 1 }),
            (1, PRINTPAGERANGE { nFromPage: 2, nToPage: 1 }),
            (1, PRINTPAGERANGE { nFromPage: 1, nToPage: 6 }),
        ];
        for (count, range) in invalid_ranges {
            assert!(matches!(
                result_pages(PD_RESULT_PRINT, PD_PAGENUMS, count, range, 5),
                Err(PrintDialogError::InvalidRange)
            ));
        }
        for flag in [PD_SELECTION, PD_CURRENTPAGE] {
            assert!(matches!(
                result_pages(PD_RESULT_PRINT, flag, 0, one, 5),
                Err(PrintDialogError::InvalidRange)
            ));
        }
        for (action, flags) in [(PD_RESULT_PRINT, PD_PRINTTOFILE), (9, PRINTDLGEX_FLAGS(0))] {
            assert!(matches!(
                result_pages(action, flags, 0, one, 5),
                Err(PrintDialogError::InvalidSettings)
            ));
        }
    }

    #[test]
    fn invalid_owner_and_empty_document_never_open_a_dialog() {
        assert!(matches!(select_printer(HWND::default(), 3), Err(PrintDialogError::InvalidRequest)));
        assert!(matches!(select_printer(HWND::default(), 0), Err(PrintDialogError::InvalidRequest)));
    }

    #[test]
    fn invalid_device_buffers_are_rejected_and_unlocked() {
        let (mut names, _) = names_fixture();
        let offset = offset_of!(DEVNAMES, wDeviceOffset);
        names[offset..offset + 2].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(matches!(
            unsafe { copy_device_name(opaque_bytes(&names)) },
            Err(PrintDialogError::InvalidSettings)
        ));

        let (mut names, _) = names_fixture();
        names.truncate(names.len() - 2);
        assert!(matches!(
            unsafe { copy_device_name(opaque_bytes(&names)) },
            Err(PrintDialogError::InvalidSettings)
        ));

        let mut mode = mode_fixture();
        mode.truncate(mode.len() - 1);
        assert!(matches!(
            unsafe { copy_device_mode(opaque_bytes(&mode)) },
            Err(PrintDialogError::InvalidSettings)
        ));

        let raw = memory_fixture(&[0; 8]);
        let memory = GlobalMemory::take(raw).unwrap();
        {
            let locked = memory.lock().unwrap();
            assert_eq!(unsafe { GlobalFlags(raw) } & GMEM_LOCKCOUNT, 1);
            assert!(matches!(
                unsafe { copy_device_name(locked.bytes()) },
                Err(PrintDialogError::InvalidSettings)
            ));
        }
        assert_eq!(unsafe { GlobalFlags(raw) } & GMEM_LOCKCOUNT, 0);
    }

    #[test]
    fn cancel_apply_and_dialog_errors_release_native_resources() {
        for (action, result) in [
            (PD_RESULT_CANCEL, Ok(())),
            (PD_RESULT_APPLY, Ok(())),
            (PD_RESULT_PRINT, Err(Error::from_hresult(E_FAIL))),
        ] {
            // Leave the buffers invalid to ensure they are never parsed for these outcomes.
            let mode = memory_fixture(&[0; 8]);
            let names = memory_fixture(&[0; 8]);
            let dc = unsafe { CreateCompatibleDC(None) };
            assert!(!unsafe { GetCurrentObject(dc, OBJ_BITMAP) }.is_invalid());
            let response = take_result(
                result,
                PRINTDLGEXW {
                    dwResultAction: action,
                    hDevMode: mode,
                    hDevNames: names,
                    hDC: dc,
                    ..Default::default()
                },
                PRINTPAGERANGE::default(),
                5,
            );
            match action {
                PD_RESULT_PRINT => assert!(matches!(response, Err(PrintDialogError::Dialog(_)))),
                _ => assert!(matches!(response, Ok(None))),
            }
            assert!(unsafe { GlobalFlags(mode) } == GMEM_INVALID_HANDLE);
            assert!(unsafe { GlobalFlags(names) } == GMEM_INVALID_HANDLE);
            let _ = unsafe { GdiFlush() };
            assert!(unsafe { GetCurrentObject(dc, OBJ_BITMAP) }.is_invalid());
        }
    }

    #[test]
    fn selected_device_name_and_private_mode_survive_in_the_worker() {
        let (fixture, name) = names_fixture();
        let names = memory_fixture(&fixture);
        let fixture = mode_fixture();
        let mode = memory_fixture(&fixture);
        let response = take_result(
            Ok(()),
            PRINTDLGEXW {
                dwResultAction: PD_RESULT_PRINT,
                Flags: PD_PAGENUMS,
                nPageRanges: 1,
                nCopies: 1,
                hDevMode: mode,
                hDevNames: names,
                ..Default::default()
            },
            PRINTPAGERANGE { nFromPage: 2, nToPage: 3 },
            3,
        )
        .unwrap()
        .unwrap();
        assert!(unsafe { GlobalFlags(mode) } == GMEM_INVALID_HANDLE);
        assert!(unsafe { GlobalFlags(names) } == GMEM_INVALID_HANDLE);
        // Moving the settings verifies the worker needs no dialog-owned pointers.
        std::thread::spawn(move || {
            assert_eq!(response.pages(), 1..3);
            assert_eq!(response.device_name, name);
            let bytes: Vec<_> = response
                .device_mode
                .iter()
                .flat_map(|word| unsafe { word.assume_init() }.to_ne_bytes())
                .collect();
            assert_eq!(&bytes[..fixture.len()], &fixture);
            assert_eq!(bytes[fixture.len()..], [0]);
        })
        .join()
        .unwrap();
    }

    fn names_fixture() -> (Vec<u8>, Vec<u16>) {
        let name: Vec<_> = "한글 가상 프린터\0".encode_utf16().collect();
        let device_offset = (size_of::<DEVNAMES>() / 2) as u16;
        let header = [0, device_offset, 0, 0];
        let names = header.into_iter().chain(name.iter().copied()).flat_map(u16::to_le_bytes);
        (names.collect(), name)
    }

    #[test]
    fn app_composed_sheets_set_one_up_on_a_copy_of_the_driver_mode() {
        const FIELDS: usize = offset_of!(DEVMODEW, dmFields);
        const NUP: usize = offset_of!(DEVMODEW, Anonymous2);
        let mut input = mode_fixture();
        input[FIELDS..FIELDS + 4].copy_from_slice(&1u32.to_le_bytes());
        let original = unsafe { copy_device_mode(opaque_bytes(&input)) }.unwrap();
        let request = composed_sheet_mode(&original).unwrap();
        let bytes = |words: &[MaybeUninit<u32>]| -> Vec<u8> {
            words.iter().flat_map(|word| unsafe { word.assume_init() }.to_le_bytes()).collect()
        };
        let mut expected = input.clone();
        expected[FIELDS..FIELDS + 4].copy_from_slice(&(1 | DM_NUP.0).to_le_bytes());
        expected[NUP..NUP + 4].copy_from_slice(&DMNUP_ONEUP.to_le_bytes());
        assert_eq!(&bytes(&request)[..expected.len()], expected);
        assert_eq!(&bytes(&original)[..input.len()], input);

        let old_header = FIELDS + size_of::<u32>();
        let size = offset_of!(DEVMODEW, dmSize);
        input[size..size + 2].copy_from_slice(&(old_header as u16).to_le_bytes());
        let short = unsafe { copy_device_mode(opaque_bytes(&input)) }.unwrap();
        assert!(matches!(composed_sheet_mode(&short), Err(PrintDialogError::InvalidSettings)));
    }

    fn mode_fixture() -> Vec<u8> {
        let mut mode = vec![0; size_of::<DEVMODEW>()];
        let public = offset_of!(DEVMODEW, dmSize);
        let private = offset_of!(DEVMODEW, dmDriverExtra);
        mode[public..public + 2].copy_from_slice(&(size_of::<DEVMODEW>() as u16).to_le_bytes());
        mode[private..private + 2].copy_from_slice(&3_u16.to_le_bytes());
        mode.extend_from_slice(&[0xf0, 0x17, 0x95]);
        mode
    }

    fn memory_fixture(bytes: &[u8]) -> HGLOBAL {
        let handle = unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len()).unwrap() };
        unsafe {
            let data = GlobalLock(handle).cast::<u8>();
            assert!(!data.is_null());
            data.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            let _ = GlobalUnlock(handle);
        }
        handle
    }

    fn opaque_bytes(bytes: &[u8]) -> &[MaybeUninit<u8>] {
        // These representations have the same size and alignment.
        unsafe { slice::from_raw_parts(bytes.as_ptr().cast(), bytes.len()) }
    }
}

/// Parse one-based page numbers and inclusive ranges into zero-based source indices.
/// Overlaps contribute each page only at its first occurrence.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn parse_page_list(input: &str, count: u32) -> Option<Vec<u32>> {
    let parse = |value: &str| value.trim().parse::<u32>().ok().filter(|page| (1..=count).contains(page));
    // Disjoint half-open intervals keep repeated broad ranges from being scanned page by page.
    let mut covered = std::collections::BTreeMap::<u32, u32>::new();
    let mut pages = Vec::new();
    for part in input.split(',') {
        let (first, last) = match part.split_once('-') {
            Some((first, last)) => (parse(first)?, parse(last)?),
            None => {
                let page = parse(part)?;
                (page, page)
            }
        };
        if first > last {
            return None;
        }
        let first = first - 1;
        let mut cursor = first;
        let mut start = first;
        let mut end = last;
        if let Some((&prior_start, &prior_end)) = covered.range(..=first).next_back() {
            if prior_end >= first {
                start = prior_start;
                cursor = prior_end;
                end = end.max(prior_end);
                covered.remove(&prior_start);
            }
        }
        while let Some((&next_start, &next_end)) = covered.range(cursor..=end).next() {
            append_preview_pages(&mut pages, cursor..next_start)?;
            covered.remove(&next_start);
            cursor = next_end;
            end = end.max(next_end);
        }
        append_preview_pages(&mut pages, cursor..end)?;
        covered.insert(start, end);
    }
    Some(pages)
}

pub(crate) const MAX_PREVIEW_PAGES: usize = 100_000;

fn append_preview_pages(pages: &mut Vec<u32>, range: std::ops::Range<u32>) -> Option<()> {
    let length = (range.end - range.start) as usize;
    if length > MAX_PREVIEW_PAGES - pages.len() {
        return None;
    }
    pages.extend(range);
    Some(())
}

#[cfg(test)]
#[test]
fn preview_page_list_preserves_explicit_order_and_validates_the_entire_input() {
    assert_eq!(parse_page_list("1, 3, 5", 5), Some(vec![0, 2, 4]));
    assert_eq!(parse_page_list("5, 1-3, 2", 5), Some(vec![4, 0, 1, 2]));
    for input in ["", " ", "1,", "5-1", "0", "1,6", "2--3", "2-"] {
        assert_eq!(parse_page_list(input, 5), None, "{input}");
    }
}

#[cfg(test)]
#[test]
fn preview_page_list_caps_unique_pages_and_preserves_order_through_overlap() {
    assert_eq!(parse_page_list("8-9, 2-3, 6, 1-9, 9-10", 10), Some(vec![7, 8, 1, 2, 5, 0, 3, 4, 6, 9]));
    assert_eq!(parse_page_list("4294967295,4294967294-4294967295", u32::MAX), Some(vec![u32::MAX - 1, u32::MAX - 2]));
    assert!(parse_page_list("1-4294967295", u32::MAX).is_none());
    assert!(parse_page_list("1-100000,100001", 100_001).is_none());
    let repeated = "1-100000,".repeat(350) + "1-100000";
    let pages = parse_page_list(&repeated, 100_000).unwrap();
    assert!(pages.into_iter().eq(0..100_000));
}

/// Settings for a printer chosen in the Hangul-style 인쇄 dialog. `device_mode` comes from
/// [`printer_device_mode`] for the same printer.
pub(crate) fn printer_settings(
    device_name: &str, device_mode: Vec<MaybeUninit<u32>>, pages: Range<u32>, page_count: u32,
) -> Result<PrintSettings, PrintDialogError> {
    if pages.is_empty() || pages.end > page_count {
        return Err(PrintDialogError::InvalidRange);
    }
    if pages.len() > MAX_PREVIEW_PAGES {
        return Err(PrintDialogError::TooManyPages);
    }
    if device_name.is_empty() || size_of_val(device_mode.as_slice()) < size_of::<DEVMODEW>() {
        return Err(PrintDialogError::InvalidSettings);
    }
    Ok(PrintSettings { pages, device_name: device_name.encode_utf16().chain([0]).collect(), device_mode })
}

/// Writes 매수 and 한 부씩 인쇄 into a printer's DEVMODE, which the driver applies to the job.
pub(crate) fn set_copies(device_mode: &mut [MaybeUninit<u32>], copies: u16, collate: bool) {
    const DM_COPIES: u32 = 0x0100;
    const DM_COLLATE: u32 = 0x8000;
    // Fixed public DEVMODEW layout: dmFields, then the printer union's dmCopies, then dmCollate.
    const FIELDS: usize = offset_of!(DEVMODEW, dmFields);
    const COPIES: usize = FIELDS + 4 + 10;
    const COLLATE: usize = offset_of!(DEVMODEW, dmCollate);
    if size_of_val(device_mode) < size_of::<DEVMODEW>() {
        return;
    }
    // SAFETY: the buffer is at least one DEVMODEW long and every offset lies in its public part.
    unsafe {
        let bytes = device_mode.as_mut_ptr().cast::<u8>();
        let fields = bytes.add(FIELDS).cast::<u32>();
        fields.write_unaligned(fields.read_unaligned() | DM_COPIES | DM_COLLATE);
        bytes.add(COPIES).cast::<i16>().write_unaligned(copies.clamp(1, 9999) as i16);
        bytes.add(COLLATE).cast::<i16>().write_unaligned(i16::from(collate));
    }
}

/// 프린터 용지: the papers `printer` offers, as (DEVMODE paper number, name), in its own order.
pub(crate) fn printer_papers(printer: &str) -> Vec<(u16, String)> {
    const DC_PAPERS: u16 = 2;
    const DC_PAPERNAMES: u16 = 16;
    const NAME: usize = 64;
    let device: Vec<u16> = printer.encode_utf16().chain([0]).collect();
    let device = PCWSTR(device.as_ptr());
    // SAFETY: a null output asks only for the count; the buffers below hold `count` entries.
    let count = unsafe { DeviceCapabilitiesW(device, PCWSTR::null(), DC_PAPERS, windows::core::PWSTR::null(), std::ptr::null()) };
    let Ok(count) = usize::try_from(count) else { return Vec::new() };
    if count == 0 || count > 1024 {
        return Vec::new();
    }
    let mut numbers = vec![0u16; count];
    let mut names = vec![0u16; count * NAME];
    let read = unsafe {
        DeviceCapabilitiesW(device, PCWSTR::null(), DC_PAPERS, windows::core::PWSTR(numbers.as_mut_ptr()), std::ptr::null()) == count as i32
            && DeviceCapabilitiesW(device, PCWSTR::null(), DC_PAPERNAMES, windows::core::PWSTR(names.as_mut_ptr()), std::ptr::null()) == count as i32
    };
    if !read {
        return Vec::new();
    }
    numbers.into_iter().zip(names.chunks(NAME)).map(|(number, name)| {
        let end = name.iter().position(|&unit| unit == 0).unwrap_or(NAME);
        (number, String::from_utf16_lossy(&name[..end]))
    }).filter(|(_, name)| !name.is_empty()).collect()
}

/// Puts paper number `paper` (DMPAPER_*) in a printer's DEVMODE.
pub(crate) fn set_paper(device_mode: &mut [MaybeUninit<u32>], paper: u16) {
    const DM_PAPERSIZE: u32 = 0x0002;
    // The printer union starts after dmFields: dmOrientation, then dmPaperSize.
    const FIELDS: usize = offset_of!(DEVMODEW, dmFields);
    const PAPER: usize = FIELDS + 4 + 2;
    if size_of_val(device_mode) < size_of::<DEVMODEW>() {
        return;
    }
    // SAFETY: the buffer is at least one DEVMODEW long and both offsets lie in its public part.
    unsafe {
        let bytes = device_mode.as_mut_ptr().cast::<u8>();
        let fields = bytes.add(FIELDS).cast::<u32>();
        fields.write_unaligned(fields.read_unaligned() | DM_PAPERSIZE);
        bytes.add(PAPER).cast::<i16>().write_unaligned(paper as i16);
    }
}

windows::core::link!("winspool.drv" "system" fn DeviceCapabilitiesW(
    device: PCWSTR, port: PCWSTR, capability: u16, output: windows::core::PWSTR, mode: *const DEVMODEW,
) -> i32);
windows::core::link!("winspool.drv" "system" fn GetDefaultPrinterW(buffer: windows::core::PWSTR, size: *mut u32) -> windows::core::BOOL);
windows::core::link!("winspool.drv" "system" fn EnumPrintersW(
    flags: u32, name: PCWSTR, level: u32, buffer: *mut u8, size: u32, needed: *mut u32, returned: *mut u32,
) -> windows::core::BOOL);
windows::core::link!("winspool.drv" "system" fn OpenPrinterW(
    name: PCWSTR, printer: *mut windows::Win32::Foundation::HANDLE, defaults: *const core::ffi::c_void,
) -> windows::core::BOOL);
windows::core::link!("winspool.drv" "system" fn ClosePrinter(printer: windows::Win32::Foundation::HANDLE) -> windows::core::BOOL);
windows::core::link!("winspool.drv" "system" fn DocumentPropertiesW(
    owner: HWND, printer: windows::Win32::Foundation::HANDLE, name: PCWSTR,
    output: *mut DEVMODEW, input: *const DEVMODEW, mode: u32,
) -> i32);

/// Installed printers (local and connected) and the default one's name.
pub(crate) fn installed_printers() -> (Vec<String>, Option<String>) {
    // PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS, PRINTER_INFO_4W.
    const FLAGS: u32 = 0x2 | 0x4;
    #[repr(C)]
    struct PrinterInfo4 { name: windows::core::PWSTR, server: windows::core::PWSTR, attributes: u32 }
    let (mut needed, mut count) = (0_u32, 0_u32);
    unsafe { let _ = EnumPrintersW(FLAGS, PCWSTR::null(), 4, std::ptr::null_mut(), 0, &mut needed, &mut count); }
    let mut names = Vec::new();
    if needed > 0 {
        // u64 words keep the PRINTER_INFO_4W records aligned.
        let mut buffer = vec![0_u64; (needed as usize).div_ceil(8)];
        let ok = unsafe {
            EnumPrintersW(FLAGS, PCWSTR::null(), 4, buffer.as_mut_ptr().cast(), needed, &mut needed, &mut count)
        };
        if ok.as_bool() {
            let records = unsafe { slice::from_raw_parts(buffer.as_ptr().cast::<PrinterInfo4>(), count as usize) };
            names = records.iter().filter_map(|record| unsafe { record.name.to_string() }.ok()).collect();
        }
    }
    let mut size = 0_u32;
    unsafe { let _ = GetDefaultPrinterW(windows::core::PWSTR::null(), &mut size); }
    let default = (size > 0).then(|| {
        let mut buffer = vec![0_u16; size as usize];
        let ok = unsafe { GetDefaultPrinterW(windows::core::PWSTR(buffer.as_mut_ptr()), &mut size) };
        ok.as_bool().then(|| String::from_utf16_lossy(&buffer[..(size as usize).saturating_sub(1)]))
    }).flatten();
    (names, default)
}

/// The printer's driver configuration: its defaults, or `current` edited in the driver's own
/// settings window when `prompt` is set. `Ok(None)` means the user cancelled that window.
pub(crate) fn printer_device_mode(
    owner: HWND, name: &str, current: Option<&[MaybeUninit<u32>]>, prompt: bool,
) -> Result<Option<Vec<MaybeUninit<u32>>>, PrintDialogError> {
    const DM_OUT_BUFFER: u32 = 2;
    const DM_IN_PROMPT: u32 = 4;
    const DM_IN_BUFFER: u32 = 8;
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut printer = windows::Win32::Foundation::HANDLE::default();
    if !unsafe { OpenPrinterW(PCWSTR(wide.as_ptr()), &mut printer, std::ptr::null()) }.as_bool() {
        return Err(PrintDialogError::OpenDevice);
    }
    let result = (|| {
        let size = unsafe {
            DocumentPropertiesW(owner, printer, PCWSTR(wide.as_ptr()), std::ptr::null_mut(), std::ptr::null(), 0)
        };
        if size <= 0 {
            return Err(PrintDialogError::InvalidSettings);
        }
        let bytes = (size as usize).max(size_of::<DEVMODEW>());
        let mut output = vec![MaybeUninit::new(0_u32); bytes.div_ceil(size_of::<u32>())];
        let input = current.filter(|mode| size_of_val(*mode) >= size_of::<DEVMODEW>()).map(<[_]>::to_vec);
        let mut mode = DM_OUT_BUFFER;
        if input.is_some() {
            mode |= DM_IN_BUFFER;
        }
        if prompt {
            mode |= DM_IN_PROMPT;
        }
        let answer = unsafe {
            DocumentPropertiesW(
                if prompt { owner } else { HWND::default() }, printer, PCWSTR(wide.as_ptr()),
                output.as_mut_ptr().cast(), input.as_ref().map_or(std::ptr::null(), |input| input.as_ptr().cast()), mode,
            )
        };
        match answer {
            1 => Ok(Some(output)),
            2 if prompt => Ok(None),
            _ => Err(PrintDialogError::InvalidSettings),
        }
    })();
    unsafe { let _ = ClosePrinter(printer); }
    result
}
