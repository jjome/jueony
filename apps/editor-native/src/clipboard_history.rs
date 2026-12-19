//! 클립보드 작업 창's items: what was copied or cut in Jueony since it started, with every format it
//! went to the clipboard in, so that choosing an item pastes it as it was copied.

use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};

/// As many items as Hangul's pane keeps, and the most bytes one may hold.
const ITEMS: usize = 24;
const ITEM_BYTES: usize = 32 * 1024 * 1024;
const CF_TEXT: u32 = 1;
const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

pub(crate) struct Item {
    formats: Vec<(u32, Vec<u8>)>,
    /// The first words of its text, or what it is.
    pub(crate) label: String,
}

thread_local! {
    static KEPT: RefCell<Vec<Rc<Item>>> = const { RefCell::new(Vec::new()) };
}

/// Changes with every write to the clipboard.
pub(crate) fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub(crate) fn items() -> Vec<Rc<Item>> {
    KEPT.with_borrow(Clone::clone)
}

pub(crate) fn remove(index: usize) {
    KEPT.with_borrow_mut(|items| {
        if index < items.len() {
            items.remove(index);
        }
    });
}

pub(crate) fn clear() {
    KEPT.with_borrow_mut(Vec::clear);
}

/// Formats whose handle is not plain memory: bitmaps, metafiles, palettes and the owner's own.
fn plain_memory(format: u32) -> bool {
    !matches!(format, 2 | 3 | 9 | 14 | 0x0080..=0x0083 | 0x0200..=0x03FF)
}

/// Copies what Jueony just put on the clipboard into the pane's list.
pub(crate) fn remember(owner: HWND) {
    if unsafe { OpenClipboard(Some(owner)) }.is_err() {
        return;
    }
    let mut formats = Vec::new();
    let mut total = 0;
    let mut format = unsafe { EnumClipboardFormats(0) };
    while format != 0 {
        if plain_memory(format) {
            if let Some(bytes) = read_format(format) {
                total += bytes.len();
                formats.push((format, bytes));
            }
        }
        format = unsafe { EnumClipboardFormats(format) };
    }
    let _ = unsafe { CloseClipboard() };
    if formats.is_empty() || total > ITEM_BYTES {
        return;
    }
    let label = label_of(&formats);
    KEPT.with_borrow_mut(|items| {
        items.retain(|item| item.formats != formats);
        items.insert(0, Rc::new(Item { formats, label }));
        items.truncate(ITEMS);
    });
}

fn read_format(format: u32) -> Option<Vec<u8>> {
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    let memory = HGLOBAL(handle.0);
    let size = unsafe { GlobalSize(memory) };
    if size == 0 || size > ITEM_BYTES {
        return None;
    }
    let start = unsafe { GlobalLock(memory) };
    if start.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(start.cast::<u8>(), size) }.to_vec();
    let _ = unsafe { GlobalUnlock(memory) };
    Some(bytes)
}

fn label_of(formats: &[(u32, Vec<u8>)]) -> String {
    let text = formats.iter().find(|(format, _)| *format == CF_UNICODETEXT).map(|(_, bytes)| {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).take_while(|unit| *unit != 0).collect();
        String::from_utf16_lossy(&units).split_whitespace().collect::<Vec<_>>().join(" ")
    }).unwrap_or_default();
    if !text.is_empty() {
        return text.chars().take(80).collect();
    }
    if formats.iter().any(|(format, _)| *format == CF_DIB) { "그림".to_owned() }
    else if formats.iter().any(|(format, _)| *format == CF_TEXT) { "글".to_owned() }
    else { "개체".to_owned() }
}

/// Puts `item` back on the clipboard, for pasting it.
pub(crate) fn restore(owner: HWND, item: &Item) -> bool {
    if unsafe { OpenClipboard(Some(owner)) }.is_err() {
        return false;
    }
    let mut stored = false;
    if unsafe { EmptyClipboard() }.is_ok() {
        for (format, bytes) in &item.formats {
            stored |= write_format(*format, bytes);
        }
    }
    let _ = unsafe { CloseClipboard() };
    stored
}

fn write_format(format: u32, bytes: &[u8]) -> bool {
    let Ok(memory) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) }) else { return false };
    let start = unsafe { GlobalLock(memory) };
    if start.is_null() {
        let _ = unsafe { GlobalFree(Some(memory)) };
        return false;
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), start.cast::<u8>(), bytes.len()) };
    let _ = unsafe { GlobalUnlock(memory) };
    // The clipboard owns the memory once it has taken it.
    if unsafe { SetClipboardData(format, Some(HANDLE(memory.0))) }.is_err() {
        let _ = unsafe { GlobalFree(Some(memory)) };
        return false;
    }
    true
}
