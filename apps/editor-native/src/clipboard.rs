use std::ptr::NonNull;
use jueony_editor_native::{PlainRectangleFragment, PlainTableFragment};

use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, CountClipboardFormats, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::{System::Ole::{CF_HDROP, CF_UNICODETEXT}, UI::Shell::HDROP};

const UNICODE_TEXT: u32 = CF_UNICODETEXT.0 as u32;
const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;
const MAX_EQUATION_SCRIPT_BYTES: usize = 4096;

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static SYNTHETIC_EQUATION_TRANSFER: std::cell::Cell<Option<Vec<u8>>> =
        const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_PNG_TRANSFER: std::cell::Cell<Option<Vec<u8>>> =
        const { std::cell::Cell::new(None) };
}

#[path = "clipboard_html.rs"]
mod html;
#[path = "clipboard_markup.rs"]
mod markup;
#[path = "clipboard_rtf.rs"]
mod rtf;
#[path = "clipboard_piece.rs"]
mod piece;
pub(crate) use piece::{Offer, as_png, holds_anything, offers, publish, read_offer};
use piece::bitmap_file;

/// Plain text and a picture as the plain HTML a paste puts in anywhere.
pub(crate) fn text_markup(text: &str) -> String {
    markup::from_text(text)
}

pub(crate) fn picture_markup(picture: &[u8], width: u32, height: u32) -> String {
    markup::from_picture(picture, width, height)
}
#[cfg(test)]
pub(crate) use html::envelope as synthetic_html;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClipboardError {
    Busy,
    TransferFailed,
    InvalidText,
    UnsupportedMultiline,
    UnsupportedFormat,
    UnsupportedTarget,
    TooLarge,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClipboardCommand {
    Copy,
    Cut,
    Paste,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PasteFormat {
    Unicode,
    Html,
    Table,
    Rectangle,
    Equation,
    Png,
}

pub enum PasteInput {
    Text(Option<String>),
    Html(Vec<(String, bool)>),
    Table(PlainTableFragment),
    Rectangle(PlainRectangleFragment),
    Equation(String),
    Png(Vec<u8>),
    /// Jueony's own piece; `cells` when a block of cells was copied.
    Piece { document: Vec<u8>, cells: bool },
    /// Another program's HWP or HWPX file.
    Document(Vec<u8>),
    /// HTML or RTF read into plain HTML.
    Markup(String),
    /// A picture file other than PNG.
    Picture(Vec<u8>),
}

impl PasteInput {
    /// Whether it is a block of cells, which asks how it goes into other cells.
    pub(crate) fn is_cells(&self) -> bool {
        match self {
            Self::Piece { cells, .. } => *cells,
            Self::Markup(html) => html.starts_with("<table>") && html.ends_with("</table>"),
            _ => false,
        }
    }
}

thread_local! {
    /// 복사 제한: the document in view is a 배포용 문서 whose content may not be copied.
    static COPY_BLOCKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn set_copy_blocked(blocked: bool) {
    COPY_BLOCKED.set(blocked);
}

fn check_copy_allowed() -> Result<(), ClipboardError> {
    if COPY_BLOCKED.get() { Err(ClipboardError::UnsupportedTarget) } else { Ok(()) }
}

pub trait TextClipboard {
    fn read(&mut self) -> Result<Option<String>, ClipboardError>;
    fn write(&mut self, text: &str) -> Result<(), ClipboardError>;

    fn write_confirmed_text_cut(
        &mut self, _text: &str, _bold: &[std::ops::Range<usize>],
    ) -> Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }

    fn write_confirmed_plain_cut(&mut self, _text: &str) -> Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }

    fn write_png(&mut self, _png: &[u8]) -> Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }

    fn write_equation(&mut self, script: &str) -> Result<(), ClipboardError> {
        self.write(script)
    }

    fn write_table_fragment(&mut self, _: &PlainTableFragment) -> Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }

    fn write_rectangle_fragment(&mut self, _: &PlainRectangleFragment) -> Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }

    fn read_paste(&mut self) -> Result<PasteInput, ClipboardError> {
        self.read().map(PasteInput::Text)
    }

    /// The n-th form to try, best first; None when there are no more.
    fn read_next_paste(&mut self, attempt: usize) -> Option<Result<PasteInput, ClipboardError>> {
        (attempt == 0).then(|| self.read_paste())
    }

    /// Puts a copied piece on the clipboard in every form.
    fn write_piece(
        &mut self, _piece: &jueony_editor_native::clip_model::ClipPiece, _cells: bool, _drawing: Option<&[u8]>,
    ) -> Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }
}

pub struct WindowsClipboard(pub HWND);

/// A picture made from a copied OLE object (그림(메타 파일) 형식으로 개체 붙이기), pasted the
/// way a copied picture is.
pub(crate) struct PictureClipboard(pub(crate) Option<Vec<u8>>);

impl TextClipboard for PictureClipboard {
    fn read(&mut self) -> Result<Option<String>, ClipboardError> {
        Ok(None)
    }

    fn write(&mut self, _text: &str) -> Result<(), ClipboardError> {
        Err(ClipboardError::UnsupportedFormat)
    }

    fn read_paste(&mut self) -> Result<PasteInput, ClipboardError> {
        self.0.take().map(PasteInput::Png).ok_or(ClipboardError::UnsupportedFormat)
    }
}

impl WindowsClipboard {
    fn publish_confirmed_cut(&self, text: &str, markup: Option<&[u8]>) -> Result<(), ClipboardError> {
        let unicode: Vec<_> = encode(text)?.into_iter().flat_map(u16::to_le_bytes).collect();
        #[cfg(test)]
        if let Some(result) = SYNTHETIC_TEXT_CUT.take() {
            return result;
        }
        if unicode.len() > MAX_TEXT_BYTES {
            return Err(ClipboardError::TransferFailed);
        }
        let unicode_memory = OwnedMemory::from_bytes(&unicode)?;
        let html = markup.map(|bytes| {
            let format = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
            if format == 0 {
                return Err(ClipboardError::TransferFailed);
            }
            Ok((format, OwnedMemory::from_bytes(bytes)?, bytes))
        }).transpose()?;
        let _access = ClipboardAccess::open(self.0)?;
        unsafe { EmptyClipboard() }.map_err(|_| ClipboardError::TransferFailed)?;
        let unicode_handle = publish_open(UNICODE_TEXT, unicode_memory)?;
        let html = html.map(|(format, memory, bytes)| {
            Ok::<_, ClipboardError>((format, publish_open(format, memory)?, bytes))
        }).transpose()?;
        for (format, handle, bytes) in std::iter::once((UNICODE_TEXT, unicode_handle, unicode.as_slice())).chain(html) {
            let published = unsafe { GetClipboardData(format) }.map_err(|_| ClipboardError::TransferFailed)?;
            confirm_publication(handle, HGLOBAL(published.0), bytes)?;
        }
        Ok(())
    }
}

impl TextClipboard for WindowsClipboard {
    fn read_next_paste(&mut self, attempt: usize) -> Option<Result<PasteInput, ClipboardError>> {
        #[cfg(test)]
        if attempt > 0 || synthetic_transfer() {
            return (attempt == 0).then(|| self.read_paste());
        }
        let as_text = crate::phrases::html_paste_as_text();
        let mut offers = offers(self.0);
        offers.retain(|offer| *offer != Offer::Object && !(as_text && matches!(offer, Offer::Html | Offer::Rtf)));
        match offers.get(attempt) {
            Some(offer) => Some(read_offer(self.0, *offer)),
            // Jueony's older private forms, and the message for a clipboard with nothing known.
            None if attempt == offers.len() => Some(self.read_paste()),
            None => None,
        }
    }

    fn write_piece(
        &mut self, piece: &jueony_editor_native::clip_model::ClipPiece, cells: bool, drawing: Option<&[u8]>,
    ) -> Result<(), ClipboardError> {
        #[cfg(test)]
        if synthetic_transfer() {
            return Err(ClipboardError::UnsupportedFormat);
        }
        publish(self.0, piece, cells, drawing)
    }

    fn write_equation(&mut self, script: &str) -> Result<(), ClipboardError> {
        if !equation_script_is_supported(script) { return self.write(script); }
        let mut packet = Vec::with_capacity(5 + script.len());
        packet.extend(((1 + script.len()) as u32).to_le_bytes());
        packet.push(1);
        packet.extend(script.as_bytes());
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if SYNTHETIC_EQUATION_TRANSFER.take().is_some() {
            SYNTHETIC_EQUATION_TRANSFER.set(Some(packet[4..].to_vec()));
            return Ok(());
        }
        let Ok(format) = equation_clipboard_format() else { return self.write(script); };
        let text: Vec<_> = encode(script)?.into_iter().flat_map(u16::to_le_bytes).collect();
        let unicode_memory = OwnedMemory::from_bytes(&text)?;
        let equation_memory = OwnedMemory::from_bytes(&packet)?;
        let _access = ClipboardAccess::open(self.0)?;
        unsafe { EmptyClipboard() }.map_err(|_| ClipboardError::TransferFailed)?;
        publish_open(UNICODE_TEXT, unicode_memory)?;
        let expected = publish_open(format, equation_memory)?;
        let actual = unsafe { GetClipboardData(format) }.map_err(|_| ClipboardError::TransferFailed)?;
        confirm_publication(expected, HGLOBAL(actual.0), &packet)
    }

    fn write_confirmed_text_cut(
        &mut self, text: &str, bold: &[std::ops::Range<usize>],
    ) -> Result<(), ClipboardError> {
        self.publish_confirmed_cut(text, Some(&html::encode_cut(text, bold)?))
    }

    fn write_confirmed_plain_cut(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.publish_confirmed_cut(text, None)
    }

    fn write_png(&mut self, png: &[u8]) -> Result<(), ClipboardError> {
        #[cfg(test)]
        if let Some(result) = SYNTHETIC_PNG_WRITE.take() {
            return result;
        }
        if png.is_empty() {
            return Err(ClipboardError::InvalidText);
        }
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if SYNTHETIC_PNG_TRANSFER.take().is_some() {
            SYNTHETIC_PNG_TRANSFER.set(Some(png.to_vec()));
            return Ok(());
        }
        let format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
        if format == 0 {
            return Err(ClipboardError::TransferFailed);
        }
        let memory = OwnedMemory::from_bytes(png)?;
        let _access = ClipboardAccess::open(self.0)?;
        let handle = HANDLE(memory.0.0);
        unsafe {
            EmptyClipboard().map_err(|_| ClipboardError::TransferFailed)?;
            SetClipboardData(format, Some(handle)).map_err(|_| ClipboardError::TransferFailed)?;
        }
        std::mem::forget(memory);
        let readback = unsafe { GetClipboardData(format) }.map_err(|_| ClipboardError::TransferFailed)?;
        confirm_publication(HGLOBAL(handle.0), HGLOBAL(readback.0), png)
    }

    fn write_table_fragment(&mut self, fragment: &PlainTableFragment) -> Result<(), ClipboardError> {
        let payload = fragment.encode_clipboard().map_err(|_| ClipboardError::InvalidText)?;
        #[cfg(test)]
        if let Some(result) = SYNTHETIC_TABLE_WRITE.take() {
            if result.is_ok() { SYNTHETIC_TABLE_PASTE.set(Some(payload)); }
            return result;
        }
        self.write_structured_packet(table_clipboard_format()?, &payload)
    }

    fn write_rectangle_fragment(&mut self, fragment: &PlainRectangleFragment) -> Result<(), ClipboardError> {
        let payload = fragment.encode_clipboard().map_err(|_| ClipboardError::InvalidText)?;
        #[cfg(test)]
        if let Some(result) = SYNTHETIC_RECTANGLE_WRITE.take() {
            if result.is_ok() { SYNTHETIC_RECTANGLE_PASTE.set(Some(payload)); }
            return result;
        }
        self.write_structured_packet(rectangle_clipboard_format()?, &payload)
    }

    fn read_paste(&mut self) -> Result<PasteInput, ClipboardError> {
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if let Some(payload) = SYNTHETIC_EQUATION_TRANSFER.take() {
            return decode_equation_payload(&payload);
        }
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if let Some(png) = SYNTHETIC_PNG_TRANSFER.take() {
            return Ok(PasteInput::Png(png));
        }
        #[cfg(test)]
        if let Some(bytes) = SYNTHETIC_TABLE_PASTE.take() {
            return decode_table_payload(&bytes);
        }
        #[cfg(test)]
        if let Some(bytes) = SYNTHETIC_RECTANGLE_PASTE.take() {
            return decode_rectangle_payload(&bytes);
        }
        #[cfg(test)]
        if let Some(bytes) = SYNTHETIC_HTML.take() {
            return html::decode(&bytes).map(PasteInput::Html);
        }
        let formats = paste_formats()?;
        let _access = ClipboardAccess::open(self.0)?;
        let format = match available_paste_format(formats) {
            Some((PasteFormat::Table, id)) => {
                return read_structured_packet(id, PlainTableFragment::MAX_WIRE_BYTES, decode_table_payload);
            }
            Some((PasteFormat::Rectangle, id)) => {
                return read_structured_packet(id, PlainRectangleFragment::MAX_WIRE_BYTES, decode_rectangle_payload);
            }
            Some((PasteFormat::Equation, id)) => {
                return read_structured_packet(id, MAX_EQUATION_SCRIPT_BYTES + 1, decode_equation_payload);
            }
            Some((PasteFormat::Html, id)) => id,
            Some((PasteFormat::Png, id)) => {
                let handle = unsafe { GetClipboardData(id) }.map_err(|_| ClipboardError::TransferFailed)?;
                let memory = HGLOBAL(handle.0);
                let size = unsafe { GlobalSize(memory) };
                if size as u64 > crate::picture_input::MAX_PNG_BYTES { return Err(ClipboardError::TooLarge); }
                let locked = LockedMemory::new(memory)?;
                let bytes = unsafe { std::slice::from_raw_parts(locked.address.as_ptr().cast::<u8>(), size) };
                return Ok(PasteInput::Png(bytes.to_vec()));
            }
            _ => return read_open_unicode().map(PasteInput::Text),
        };
        let handle = unsafe { GetClipboardData(format) }.map_err(|_| ClipboardError::TransferFailed)?;
        let memory = HGLOBAL(handle.0);
        let size = unsafe { GlobalSize(memory) };
        if size > html::MAX_HTML_BYTES {
            return Err(ClipboardError::TooLarge);
        }
        let locked = LockedMemory::new(memory)?;
        let bytes = unsafe { std::slice::from_raw_parts(locked.address.as_ptr().cast::<u8>(), size) };
        html::decode(bytes).map(PasteInput::Html)
    }

    fn read(&mut self) -> Result<Option<String>, ClipboardError> {
        let _access = ClipboardAccess::open(self.0)?;
        read_open_unicode()
    }

    fn write(&mut self, text: &str) -> Result<(), ClipboardError> {
        // Stage and unlock the replacement before taking ownership of the clipboard.
        let memory = OwnedMemory::from_text(text)?;
        let _access = ClipboardAccess::open(self.0)?;
        unsafe {
            EmptyClipboard().map_err(|_| ClipboardError::TransferFailed)?;
            SetClipboardData(UNICODE_TEXT, Some(HANDLE(memory.0.0))).map_err(|_| ClipboardError::TransferFailed)?;
        }
        // Windows takes ownership only on successful SetClipboardData.
        std::mem::forget(memory);
        Ok(())
    }
}

impl WindowsClipboard {
    pub(crate) fn paste_format() -> Option<PasteFormat> {
        #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
        if let Some(formats) = SYNTHETIC_PASTE_FORMAT.get() {
            return first_paste_format(|candidate| formats.contains(&candidate).then_some(()))
                .map(|(format, ())| format);
        }
        available_paste_format(paste_formats().ok()?).map(|(format, _)| format)
    }

    fn write_structured_packet(&self, format: u32, payload: &[u8]) -> Result<(), ClipboardError> {
        let mut packet = Vec::with_capacity(4 + payload.len());
        packet.extend((payload.len() as u32).to_le_bytes());
        packet.extend(payload);
        let memory = OwnedMemory::from_bytes(&packet)?;
        let _access = ClipboardAccess::open(self.0)?;
        unsafe { EmptyClipboard() }.map_err(|_| ClipboardError::TransferFailed)?;
        let expected = publish_open(format, memory)?;
        let actual = unsafe { GetClipboardData(format) }.map_err(|_| ClipboardError::TransferFailed)?;
        confirm_publication(expected, HGLOBAL(actual.0), &packet)
    }
}

fn paste_formats() -> Result<impl Fn(PasteFormat) -> Option<u32>, ClipboardError> {
    let html = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
    if html == 0 {
        return Err(ClipboardError::TransferFailed);
    }
    let table = table_clipboard_format().ok();
    let rectangle = rectangle_clipboard_format().ok();
    let equation = equation_clipboard_format().ok();
    let png = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    Ok(move |format| match format {
        PasteFormat::Table => table,
        PasteFormat::Rectangle => rectangle,
        PasteFormat::Equation => equation,
        // 코드 형식 › HTML 문서 붙이기 형식 지정 › 텍스트만: the page's plain text instead.
        PasteFormat::Html => (!crate::phrases::html_paste_as_text()).then_some(html),
        PasteFormat::Unicode => Some(UNICODE_TEXT),
        PasteFormat::Png => (png != 0).then_some(png),
    })
}

fn first_paste_format<T>(available: impl Fn(PasteFormat) -> Option<T>) -> Option<(PasteFormat, T)> {
    [PasteFormat::Table, PasteFormat::Rectangle, PasteFormat::Equation, PasteFormat::Html, PasteFormat::Unicode, PasteFormat::Png]
        .into_iter().find_map(|format| available(format).map(|value| (format, value)))
}

fn available_paste_format(id_for: impl Fn(PasteFormat) -> Option<u32>) -> Option<(PasteFormat, u32)> {
    first_paste_format(|format| {
        let id = id_for(format)?;
        unsafe { IsClipboardFormatAvailable(id) }.is_ok().then_some(id)
    })
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static SYNTHETIC_PASTE_FORMAT: std::cell::Cell<Option<&'static [PasteFormat]>> =
        const { std::cell::Cell::new(None) };
}

fn table_clipboard_format() -> Result<u32, ClipboardError> {
    let format = unsafe { RegisterClipboardFormatW(w!("Jueony.PlainTable.v1")) };
    (format != 0).then_some(format).ok_or(ClipboardError::TransferFailed)
}

fn equation_clipboard_format() -> Result<u32, ClipboardError> {
    let format = unsafe { RegisterClipboardFormatW(w!("Jueony.InlineEquation.v1")) };
    (format != 0).then_some(format).ok_or(ClipboardError::TransferFailed)
}

fn equation_script_is_supported(script: &str) -> bool {
    !script.trim().is_empty() && script.len() <= MAX_EQUATION_SCRIPT_BYTES && !script.chars().any(char::is_control)
}

fn decode_equation_payload(bytes: &[u8]) -> Result<PasteInput, ClipboardError> {
    let Some((1, script)) = bytes.split_first().map(|(version, script)| (*version, script)) else {
        return Err(ClipboardError::UnsupportedFormat);
    };
    let script = std::str::from_utf8(script).map_err(|_| ClipboardError::InvalidText)?;
    if !equation_script_is_supported(script) { return Err(ClipboardError::InvalidText); }
    Ok(PasteInput::Equation(script.to_owned()))
}

fn rectangle_clipboard_format() -> Result<u32, ClipboardError> {
    let format = unsafe { RegisterClipboardFormatW(w!("Jueony.PlainRectangle.v1")) };
    (format != 0).then_some(format).ok_or(ClipboardError::TransferFailed)
}

fn read_structured_packet(format: u32, max_bytes: usize, decode: fn(&[u8]) -> Result<PasteInput, ClipboardError>)
    -> Result<PasteInput, ClipboardError>
{
    let handle = unsafe { GetClipboardData(format) }.map_err(|_| ClipboardError::TransferFailed)?;
    let memory = HGLOBAL(handle.0);
    let size = unsafe { GlobalSize(memory) };
    if size < 4 { return Err(ClipboardError::InvalidText); }
    let locked = LockedMemory::new(memory)?;
    let ptr = locked.address.as_ptr().cast::<u8>();
    let length = u32::from_le_bytes(unsafe { ptr.cast::<[u8; 4]>().read_unaligned() }) as usize;
    if length > max_bytes || length > size - 4 {
        return Err(ClipboardError::TooLarge);
    }
    decode(unsafe { std::slice::from_raw_parts(ptr.add(4), length) })
}

fn decode_table_payload(bytes: &[u8]) -> Result<PasteInput, ClipboardError> {
    PlainTableFragment::decode_clipboard(bytes).map(PasteInput::Table).map_err(|_| ClipboardError::InvalidText)
}

fn decode_rectangle_payload(bytes: &[u8]) -> Result<PasteInput, ClipboardError> {
    PlainRectangleFragment::decode_clipboard(bytes).map(PasteInput::Rectangle).map_err(|_| ClipboardError::InvalidText)
}

fn publish_open(format: u32, memory: OwnedMemory) -> Result<HGLOBAL, ClipboardError> {
    let handle = memory.0;
    unsafe { SetClipboardData(format, Some(HANDLE(handle.0))) }.map_err(|_| ClipboardError::TransferFailed)?;
    std::mem::forget(memory);
    Ok(handle)
}

fn read_open_unicode() -> Result<Option<String>, ClipboardError> {
    unsafe {
        if IsClipboardFormatAvailable(UNICODE_TEXT).is_err() {
            return if CountClipboardFormats() == 0 {
                Ok(None)
            } else {
                Err(ClipboardError::UnsupportedFormat)
            };
        }
        let handle = GetClipboardData(UNICODE_TEXT).map_err(|_| ClipboardError::TransferFailed)?;
        read_memory(HGLOBAL(handle.0)).map(Some)
    }
}

pub fn copy_selection(clipboard: &mut impl TextClipboard, selected: &str) -> Result<bool, ClipboardError> {
    if selected.is_empty() {
        return Ok(false);
    }
    clipboard.write(selected)?;
    Ok(true)
}

pub fn read_text(input: Option<String>) -> Result<Option<String>, ClipboardError> {
    let Some(text) = input else { return Ok(None) };
    if text.contains('\0') {
        return Err(ClipboardError::InvalidText);
    }
    let max_units = MAX_TEXT_BYTES / size_of::<u16>();
    if text.encode_utf16().take(max_units).count() == max_units {
        return Err(ClipboardError::TooLarge);
    }
    Ok((!text.is_empty()).then_some(text))
}

pub fn read_paragraph(input: Option<String>) -> Result<Option<String>, ClipboardError> {
    let text = read_text(input)?;
    if text.as_ref().is_some_and(|text| text.contains(['\r', '\n'])) {
        return Err(ClipboardError::UnsupportedMultiline);
    }
    Ok(text)
}

/// Whether a test set one of the stand-ins for the clipboard.
#[cfg(test)]
fn synthetic_transfer() -> bool {
    fn set<T>(cell: &'static std::thread::LocalKey<std::cell::Cell<Option<T>>>) -> bool {
        cell.with(|cell| {
            let held = cell.take();
            let set = held.is_some();
            cell.set(held);
            set
        })
    }
    #[cfg(feature = "native-isolated-desktop-tests")]
    if set(&SYNTHETIC_EQUATION_TRANSFER) || set(&SYNTHETIC_PNG_TRANSFER) {
        return true;
    }
    set(&SYNTHETIC_TEXT_CUT) || set(&SYNTHETIC_PNG_WRITE) || set(&SYNTHETIC_TABLE_WRITE) || set(&SYNTHETIC_TABLE_PASTE)
        || set(&SYNTHETIC_RECTANGLE_WRITE) || set(&SYNTHETIC_RECTANGLE_PASTE) || set(&SYNTHETIC_HTML)
}

#[cfg(test)]
thread_local! {
    pub(crate) static SYNTHETIC_TEXT_CUT: std::cell::Cell<Option<Result<(), ClipboardError>>> = const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_PNG_WRITE: std::cell::Cell<Option<Result<(), ClipboardError>>> = const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_FILE_CLIPBOARD: std::cell::Cell<Option<HDROP>> = const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_TABLE_WRITE: std::cell::Cell<Option<Result<(), ClipboardError>>> = const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_TABLE_PASTE: std::cell::Cell<Option<Vec<u8>>> = const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_RECTANGLE_WRITE: std::cell::Cell<Option<Result<(), ClipboardError>>> = const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_RECTANGLE_PASTE: std::cell::Cell<Option<Vec<u8>>> = const { std::cell::Cell::new(None) };
    pub(crate) static SYNTHETIC_HTML: std::cell::Cell<Option<Vec<u8>>> = const { std::cell::Cell::new(None) };
}

/// The clipboard owns the HDROP and keeps it valid only during this read.
pub(crate) fn with_file_drop<T>(
    owner: HWND,
    read: impl FnOnce(HDROP) -> Option<T>,
) -> Result<Option<T>, ClipboardError> {
    #[cfg(test)]
    if let Some(drop) = SYNTHETIC_FILE_CLIPBOARD.take() {
        return Ok(read(drop));
    }
    let _access = ClipboardAccess::open(owner)?;
    let format = CF_HDROP.0 as u32;
    unsafe {
        if IsClipboardFormatAvailable(format).is_err() {
            return Ok(None);
        }
        let handle = GetClipboardData(format).map_err(|_| ClipboardError::TransferFailed)?;
        Ok(read(HDROP(handle.0)))
    }
}

struct ClipboardAccess;

impl ClipboardAccess {
    fn open(owner: HWND) -> Result<Self, ClipboardError> {
        unsafe { OpenClipboard(Some(owner)) }.map_err(|_| ClipboardError::Busy)?;
        Ok(Self)
    }
}

impl Drop for ClipboardAccess {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

struct OwnedMemory(HGLOBAL);

impl OwnedMemory {
    fn from_bytes(bytes: &[u8]) -> Result<Self, ClipboardError> {
        check_copy_allowed()?;
        let memory = Self(unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) }
            .map_err(|_| ClipboardError::TransferFailed)?);
        {
            let locked = LockedMemory::new(memory.0)?;
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked.address.as_ptr().cast(), bytes.len()) };
        }
        Ok(memory)
    }

    fn from_text(text: &str) -> Result<Self, ClipboardError> {
        check_copy_allowed()?;
        let units = encode(text)?;
        let size = units.len().checked_mul(size_of::<u16>()).ok_or(ClipboardError::InvalidText)?;
        let memory = Self(unsafe { GlobalAlloc(GMEM_MOVEABLE, size) }.map_err(|_| ClipboardError::TransferFailed)?);
        {
            let locked = LockedMemory::new(memory.0)?;
            unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), locked.address.as_ptr(), units.len()) };
        }
        Ok(memory)
    }
}

impl Drop for OwnedMemory {
    fn drop(&mut self) {
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

struct LockedMemory {
    handle: HGLOBAL,
    address: NonNull<u16>,
}

impl LockedMemory {
    fn new(handle: HGLOBAL) -> Result<Self, ClipboardError> {
        let address = NonNull::new(unsafe { GlobalLock(handle) }.cast()).ok_or(ClipboardError::TransferFailed)?;
        let result = Self { handle, address };
        if !result.address.as_ptr().is_aligned() {
            return Err(ClipboardError::InvalidText);
        }
        Ok(result)
    }
}

impl Drop for LockedMemory {
    fn drop(&mut self) {
        let _ = unsafe { GlobalUnlock(self.handle) };
    }
}

fn read_memory(memory: HGLOBAL) -> Result<String, ClipboardError> {
    let size = unsafe { GlobalSize(memory) };
    if size > MAX_TEXT_BYTES {
        return Err(ClipboardError::TooLarge);
    }
    if size < size_of::<u16>() {
        return Err(ClipboardError::InvalidText);
    }
    let locked = LockedMemory::new(memory)?;
    let units = unsafe { std::slice::from_raw_parts(locked.address.as_ptr(), size / size_of::<u16>()) };
    decode(units)
}

fn confirm_publication(expected: HGLOBAL, published: HGLOBAL, png: &[u8]) -> Result<(), ClipboardError> {
    if published != expected || unsafe { GlobalSize(published) } < png.len() {
        return Err(ClipboardError::TransferFailed);
    }
    let locked = LockedMemory::new(published)?;
    let bytes = unsafe { std::slice::from_raw_parts(locked.address.as_ptr().cast::<u8>(), png.len()) };
    if bytes != png {
        return Err(ClipboardError::TransferFailed);
    }
    Ok(())
}

fn encode(text: &str) -> Result<Vec<u16>, ClipboardError> {
    if text.contains('\0') {
        return Err(ClipboardError::InvalidText);
    }
    let mut units = Vec::new();
    let mut rest = text.chars().peekable();
    while let Some(character) = rest.next() {
        match character {
            '\r' | '\n' => {
                if character == '\r' && rest.peek() == Some(&'\n') {
                    rest.next();
                }
                units.extend([13, 10]);
            }
            character => units.extend_from_slice(character.encode_utf16(&mut [0; 2])),
        }
    }
    units.push(0);
    Ok(units)
}

fn decode(units: &[u16]) -> Result<String, ClipboardError> {
    let end = units.iter().position(|unit| *unit == 0).ok_or(ClipboardError::InvalidText)?;
    String::from_utf16(&units[..end]).map_err(|_| ClipboardError::InvalidText)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_publication_requires_the_same_handle_and_bytes() {
        let bytes = b"synthetic PNG bytes";
        let staged = OwnedMemory::from_bytes(bytes).unwrap();
        let other = OwnedMemory::from_bytes(bytes).unwrap();
        assert_eq!(confirm_publication(staged.0, staged.0, bytes), Ok(()));
        assert_eq!(confirm_publication(staged.0, other.0, bytes), Err(ClipboardError::TransferFailed));
        assert_eq!(confirm_publication(staged.0, staged.0, b"different PNG bytes"), Err(ClipboardError::TransferFailed));
        let oversized = vec![0; unsafe { GlobalSize(staged.0) } + 1];
        assert_eq!(confirm_publication(staged.0, staged.0, &oversized), Err(ClipboardError::TransferFailed));
    }

    struct TestClipboard {
        input: Option<String>,
        output: Vec<String>,
        busy: bool,
    }

    impl TextClipboard for TestClipboard {
        fn read(&mut self) -> Result<Option<String>, ClipboardError> {
            Ok(self.input.clone())
        }
        fn write(&mut self, text: &str) -> Result<(), ClipboardError> {
            if self.busy {
                return Err(ClipboardError::Busy);
            }
            self.output.push(text.to_owned());
            Ok(())
        }
    }

    #[test]
    fn clipboard_allocation_over_limit_is_rejected_before_decode() {
        let bytes = MAX_TEXT_BYTES + size_of::<u16>();
        let memory = OwnedMemory(unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }.unwrap());
        assert_eq!(read_memory(memory.0), Err(ClipboardError::TooLarge));
        let memory = OwnedMemory::from_text("한🙂").unwrap();
        assert_eq!(read_memory(memory.0).unwrap(), "한🙂");
    }

    #[test]
    fn native_text_encoding_has_a_terminator_and_preserves_unicode() {
        let data = encode("한📝글\n다음\r\n끝").unwrap();
        assert_eq!(data.last(), Some(&0));
        assert_eq!(decode(&data).unwrap(), "한📝글\r\n다음\r\n끝");
        assert_eq!(decode(&[0xd83d, 0]), Err(ClipboardError::InvalidText));
        assert_eq!(decode(&[0xd55c]), Err(ClipboardError::InvalidText));
        assert_eq!(encode("한\0글"), Err(ClipboardError::InvalidText));
    }

    #[test]
    fn movable_windows_memory_round_trips_without_opening_the_clipboard() {
        let memory = OwnedMemory::from_text("한📝글").unwrap();
        assert_eq!(read_memory(memory.0).unwrap(), "한📝글");
    }

    #[test]
    fn unicode_text_wire_fields_preserve_tabs_crlf_and_supplementary_characters() {
        // Two tab-delimited fields, followed by an empty final row and a terminator.
        let wire = [0xd55c, 9, 0xd83d, 0xde80, 13, 10, 0];
        assert_eq!(encode("한\t🚀\n").unwrap(), wire);
        assert_eq!(decode(&wire).unwrap(), "한\t🚀\r\n");
        assert_eq!(decode(&[wire.as_slice(), &[0xdbff, 0]].concat()).unwrap(), "한\t🚀\r\n");
        assert_eq!(decode(&wire[..wire.len() - 1]), Err(ClipboardError::InvalidText));
        assert_eq!(decode(&[0xde80, 0xd83d, 0]), Err(ClipboardError::InvalidText));
    }

    #[test]
    fn only_a_successful_nonempty_transfer_approves_a_cut() {
        let mut clipboard = TestClipboard { input: None, output: Vec::new(), busy: true };
        assert_eq!(copy_selection(&mut clipboard, ""), Ok(false));
        assert_eq!(copy_selection(&mut clipboard, "한📝"), Err(ClipboardError::Busy));
        assert!(clipboard.output.is_empty());
        clipboard.busy = false;
        assert_eq!(copy_selection(&mut clipboard, "한📝"), Ok(true));
        assert_eq!(clipboard.output, ["한📝"]);
    }

    #[test]
    fn pasting_a_paragraph_does_not_flatten_multiline_content() {
        let mut clipboard = TestClipboard { input: Some("한글\r\n다음".into()), output: Vec::new(), busy: false };
        assert_eq!(read_paragraph(clipboard.read().unwrap()), Err(ClipboardError::UnsupportedMultiline));
        clipboard.input = Some("한📝글".into());
        assert_eq!(read_paragraph(clipboard.read().unwrap()), Ok(Some("한📝글".into())));
        clipboard.input = Some(String::new());
        assert_eq!(read_paragraph(clipboard.read().unwrap()), Ok(None));
    }
}
