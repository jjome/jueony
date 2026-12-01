use crate::{DocumentError, FileError, file_storage::FileBinding};
use std::sync::Arc;
use windows::Win32::{
    Foundation::{COLORREF, HWND, RECT},
    Graphics::Gdi::{
        CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DEFAULT_QUALITY, DeleteObject, FillRect, FW_BOLD, FW_NORMAL,
        GetDC, GetStockObject, HBRUSH, HGDIOBJ, IntersectClipRect, OUT_DEFAULT_PRECIS, ReleaseDC,
        RestoreDC, SaveDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT, TextOutW, WHITE_BRUSH,
    },
    UI::WindowsAndMessaging::{GetClientRect, GetWindowThreadProcessId},
};
use windows::core::PCWSTR;
use zeroize::Zeroizing;

const MAX_RUNS: usize = 2048;
const MAX_TEXT_BYTES: usize = 128 * 1024;

/// First-page horizontal text projection for a dedicated screen preview window.
/// The projection has no document version, text accessor, or export port.
pub struct ProtectedFirstPage {
    source: Arc<FileBinding>,
    number: u32,
    width: f64,
    height: f64,
    runs: Vec<crate::PageTextRun>,
    #[cfg(feature = "native-isolated-desktop-tests")]
    paint_fonts: std::cell::Cell<(usize, usize)>,
}

impl ProtectedFirstPage {
    pub(crate) fn new(source: Arc<FileBinding>, page: crate::adapters::protected_format::ProtectedPage) -> Result<Self, FileError> {
        let width = page.size.width;
        let height = page.size.height;
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0
            || page.text.len() > MAX_RUNS
            || page.text.iter().map(|run| run.text.len()).sum::<usize>() > MAX_TEXT_BYTES
        {
            return Err(FileError::Document(DocumentError::Unsupported));
        }
        Ok(Self {
            source, number: page.index + 1, width, height, runs: page.text,
            #[cfg(feature = "native-isolated-desktop-tests")]
            paint_fonts: std::cell::Cell::new((0, 0)),
        })
    }

    pub fn page_number(&self) -> u32 { self.number }

    /// The isolated HWND test receipt counts bold italic draws and selected-font mismatches.
    #[cfg(feature = "native-isolated-desktop-tests")]
    pub fn paint_font_receipt(&self) -> (usize, usize) { self.paint_fonts.get() }

    /// Paint into a dedicated client window owned by the current UI thread.
    /// The original file is revalidated on every paint, including redraws.
    pub fn paint(&self, window: HWND) -> Result<usize, FileError> {
        #[cfg(feature = "native-isolated-desktop-tests")]
        self.paint_fonts.set((0, 0));
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
        let mut process = 0;
        let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        if thread == 0 || thread != unsafe { GetCurrentThreadId() } || process != std::process::id() {
            return Err(FileError::InvalidTarget);
        }
        let mut client = RECT::default();
        unsafe { GetClientRect(window, &mut client) }.map_err(|_| FileError::InvalidTarget)?;
        if client.right <= 0 || client.bottom <= 0 {
            return Ok(0);
        }
        let dc = unsafe { GetDC(Some(window)) };
        if dc.is_invalid() {
            return Err(FileError::InvalidTarget);
        }
        let result = (|| {
            let white = HBRUSH(unsafe { GetStockObject(WHITE_BRUSH) }.0);
            unsafe { FillRect(dc, &client, white) };
            let _verified = self.source.hold_verified_source()?;
            let scale = (f64::from(client.right) / self.width).min(f64::from(client.bottom) / self.height);
            let saved = unsafe { SaveDC(dc) };
            if saved == 0 {
                return Err(FileError::InvalidTarget);
            }
            unsafe {
                IntersectClipRect(dc, 0, 0, client.right, client.bottom);
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0));
            }
            let mut painted = 0;
            for run in &self.runs {
                if !run.bounds.x.is_finite() || !run.bounds.y.is_finite() || !run.font_size.is_finite() {
                    continue;
                }
                let height = -(run.font_size * scale).round().clamp(1.0, 512.0) as i32;
                let text = Zeroizing::new(run.text.encode_utf16().collect::<Vec<_>>());
                let weight = match run.font_weight {
                    crate::FontWeight::Regular => FW_NORMAL,
                    crate::FontWeight::Bold => FW_BOLD,
                };
                let italic = u32::from(run.font_slant == crate::FontSlant::Italic);
                let font = unsafe {
                    CreateFontW(height, 0, 0, 0, weight.0 as i32, italic, 0, 0, DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, PCWSTR::null())
                };
                let object = HGDIOBJ(font.0);
                if object.is_invalid() { continue; }
                let previous = unsafe { SelectObject(dc, object) };
                unsafe {
                    if !previous.is_invalid() {
                        if TextOutW(dc, (run.bounds.x * scale).round() as i32, (run.bounds.y * scale).round() as i32, &text).as_bool() {
                            painted += 1;
                            #[cfg(feature = "native-isolated-desktop-tests")]
                            {
                                use windows::Win32::Graphics::Gdi::{GetCurrentObject, GetObjectW, LOGFONTW, OBJ_FONT};
                                let mut selected = LOGFONTW::default();
                                let size = size_of::<LOGFONTW>() as i32;
                                let read = GetObjectW(GetCurrentObject(dc, OBJ_FONT), size, Some((&raw mut selected).cast()));
                                let (bold_italic, mismatches) = self.paint_fonts.get();
                                let matches = read == size && selected.lfWeight == weight.0 as i32
                                    && u32::from(selected.lfItalic) == italic;
                                let bold_italic_draw = usize::from(matches && weight == FW_BOLD && italic != 0);
                                self.paint_fonts.set((bold_italic + bold_italic_draw, mismatches + usize::from(!matches)));
                            }
                        }
                        SelectObject(dc, previous);
                    }
                    let _ = DeleteObject(object);
                }
            }
            unsafe { let _ = RestoreDC(dc, saved); }
            Ok(painted)
        })();
        unsafe { ReleaseDC(Some(window), dc) };
        result
    }
}

impl Drop for ProtectedFirstPage {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        for run in &mut self.runs {
            run.text.zeroize();
        }
    }
}
