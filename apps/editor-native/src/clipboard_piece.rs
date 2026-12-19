//! Copied pieces on the Windows clipboard: every form they leave in (Jueony's own file, HTML, RTF,
//! text and a picture), and every form a paste can read, best first.

use jueony_editor_native::clip_model::ClipPiece;
use windows::Win32::System::DataExchange::{EnumClipboardFormats, GetClipboardFormatNameW};
use windows::Win32::System::Ole::{CF_BITMAP, CF_DIB, CF_DIBV5, CF_ENHMETAFILE, CF_METAFILEPICT, CF_TEXT};

use super::*;

const MAX_PIECE_BYTES: usize = 256 * 1024 * 1024;
const PIECE_VERSION: u8 = 1;

/// A form on the clipboard 골라 붙이기 can paste, in the order 붙이기 tries them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    /// What Jueony copied, with everything in it.
    Piece,
    /// Hangul's own piece of a document.
    Document,
    Html,
    Rtf,
    Text,
    Picture,
    Bitmap,
    Metafile,
    Object,
}

impl Offer {
    /// The name 골라 붙이기 lists it under and what pasting it does.
    pub(crate) fn describe(self) -> (&'static str, &'static str) {
        match self {
            Self::Piece => ("아래아한글(HWP) 문서 형식", "글자·문단 모양과 표, 그림, 수식, 그리기 개체를 복사한 그대로 붙입니다."),
            Self::Document => ("한글 문서 형식", "한글에서 복사한 내용을 모양과 개체까지 그대로 붙입니다."),
            Self::Html => ("인터넷 문서(HTML) 형식", "글자·문단 모양과 표, 그림을 인터넷 문서 형식으로 붙입니다."),
            Self::Rtf => ("서식 있는 문자열(RTF)", "글자·문단 모양과 표, 그림을 서식 있는 문자열로 붙입니다."),
            Self::Text => ("텍스트 문서", "모양 없이 글자만 현재 위치의 모양으로 붙입니다."),
            Self::Picture => ("그림(PNG)", "그림 파일 형식으로 붙입니다."),
            Self::Bitmap => ("장치 독립적 비트맵", "비트맵 그림으로 붙입니다."),
            Self::Metafile => ("그림(메타 파일)", "메타 파일을 그림으로 붙입니다."),
            Self::Object => ("OLE 개체", "복사한 프로그램에서 고칠 수 있는 개체로 붙입니다."),
        }
    }
}

struct Formats {
    piece: u32,
    html: u32,
    rtf: u32,
    png: u32,
    jpeg: u32,
}

impl Formats {
    fn register() -> Self {
        let register = |name| unsafe { RegisterClipboardFormatW(name) };
        Self {
            piece: register(w!("Jueony.DocumentPiece.v1")), html: register(w!("HTML Format")), rtf: register(w!("Rich Text Format")),
            png: register(w!("PNG")), jpeg: register(w!("JFIF")),
        }
    }
}

fn present(format: u32) -> bool {
    format != 0 && unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// What another program registered for a piece of a HWP document.
fn document_format_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["hwp", "hancom", "haansoft", "hnc"].iter().any(|part| name.contains(part)) && !name.contains("hwpctrl")
}

/// The clipboard, open, must hold it; formats Hangul registered that may hold a document.
fn document_formats() -> Vec<u32> {
    let mut found = Vec::new();
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 || found.len() > 32 {
            return found;
        }
        let mut name = [0u16; 256];
        let length = unsafe { GetClipboardFormatNameW(format, &mut name) };
        if length > 0 && document_format_name(&String::from_utf16_lossy(&name[..length as usize])) {
            found.push(format);
        }
    }
}

fn read_bytes(format: u32, limit: usize) -> Result<Vec<u8>, ClipboardError> {
    let handle = unsafe { GetClipboardData(format) }.map_err(|_| ClipboardError::TransferFailed)?;
    let memory = HGLOBAL(handle.0);
    let size = unsafe { GlobalSize(memory) };
    if size == 0 {
        return Err(ClipboardError::InvalidText);
    }
    if size > limit {
        return Err(ClipboardError::TooLarge);
    }
    let locked = LockedMemory::new(memory)?;
    Ok(unsafe { std::slice::from_raw_parts(locked.address.as_ptr().cast::<u8>(), size) }.to_vec())
}

/// The HWP or HWPX file in `bytes`, which may have a short header of its own before it.
fn document_in(bytes: &[u8]) -> Option<&[u8]> {
    const COMPOUND: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    let head = &bytes[..bytes.len().min(4096)];
    let at = head.windows(COMPOUND.len()).position(|part| part == COMPOUND).or_else(|| head.windows(4).position(|part| part == b"PK\x03\x04"))?;
    Some(&bytes[at..])
}

/// The forms on the clipboard, without opening their data.
pub(crate) fn offers(owner: HWND) -> Vec<Offer> {
    let formats = Formats::register();
    let mut offers = Vec::new();
    let mut add = |offer, here: bool| {
        if here {
            offers.push(offer);
        }
    };
    add(Offer::Piece, present(formats.piece));
    let hangul = ClipboardAccess::open(owner).is_ok_and(|_access| !document_formats().is_empty());
    add(Offer::Document, hangul || crate::ole_insert::clipboard_is_hangul_object());
    add(Offer::Html, present(formats.html));
    add(Offer::Rtf, present(formats.rtf));
    add(Offer::Text, present(UNICODE_TEXT) || present(u32::from(CF_TEXT.0)));
    add(Offer::Picture, present(formats.png) || present(formats.jpeg));
    add(Offer::Bitmap, present(u32::from(CF_DIB.0)) || present(u32::from(CF_DIBV5.0)) || present(u32::from(CF_BITMAP.0)));
    add(Offer::Metafile, present(u32::from(CF_ENHMETAFILE.0)) || present(u32::from(CF_METAFILEPICT.0)));
    add(Offer::Object, crate::ole_insert::clipboard_has_object());
    offers
}

/// Whether 붙이기 has anything to try.
pub(crate) fn holds_anything() -> bool {
    let formats = Formats::register();
    [formats.piece, formats.html, formats.rtf, formats.png, formats.jpeg].into_iter().any(present)
        || [UNICODE_TEXT, u32::from(CF_DIB.0), u32::from(CF_BITMAP.0), u32::from(CF_ENHMETAFILE.0), u32::from(CF_METAFILEPICT.0)].into_iter().any(present)
        || crate::ole_insert::clipboard_has_object()
}

/// Reads one form; a form another program names but does not deliver is an error.
pub(crate) fn read_offer(owner: HWND, offer: Offer) -> Result<PasteInput, ClipboardError> {
    let formats = Formats::register();
    if offer == Offer::Document {
        let held = {
            let _access = ClipboardAccess::open(owner)?;
            document_formats().into_iter().find_map(|format| {
                let bytes = read_bytes(format, MAX_PIECE_BYTES).ok()?;
                document_in(&bytes).map(<[u8]>::to_vec)
            })
        };
        // Hangul also offers the copied part as an object, whose storage is a HWP file.
        return held.or_else(crate::ole_insert::hangul_object_document).map(PasteInput::Document).ok_or(ClipboardError::UnsupportedFormat);
    }
    if offer == Offer::Metafile || (offer == Offer::Bitmap && !present(u32::from(CF_DIB.0)) && !present(u32::from(CF_DIBV5.0))) {
        return crate::ole_insert::clipboard_drawing().map(PasteInput::Picture).ok_or(ClipboardError::UnsupportedFormat);
    }
    let _access = ClipboardAccess::open(owner)?;
    match offer {
        Offer::Piece => {
            let packet = read_bytes(formats.piece, MAX_PIECE_BYTES)?;
            let length = packet.get(..4).and_then(|bytes| bytes.try_into().ok()).map(|bytes| u32::from_le_bytes(bytes) as usize);
            let payload = length.and_then(|length| packet.get(4..4 + length)).ok_or(ClipboardError::InvalidText)?;
            let [PIECE_VERSION, cells, document @ ..] = payload else { return Err(ClipboardError::UnsupportedFormat) };
            Ok(PasteInput::Piece { document: document.to_vec(), cells: *cells == 1 })
        }
        Offer::Html => markup::canonical(&read_bytes(formats.html, MAX_PIECE_BYTES)?).map(PasteInput::Markup).ok_or(ClipboardError::InvalidText),
        Offer::Rtf => rtf::to_html(&read_bytes(formats.rtf, MAX_PIECE_BYTES)?).map(PasteInput::Markup).ok_or(ClipboardError::InvalidText),
        Offer::Text => read_open_text().map(PasteInput::Text),
        Offer::Picture => {
            let bytes = if present(formats.png) { read_bytes(formats.png, MAX_PIECE_BYTES) } else { read_bytes(formats.jpeg, MAX_PIECE_BYTES) }?;
            if bytes.starts_with(b"\x89PNG") {
                return Ok(PasteInput::Png(trim_png(bytes)));
            }
            Ok(PasteInput::Picture(bytes))
        }
        Offer::Bitmap => {
            let format = if present(u32::from(CF_DIB.0)) { u32::from(CF_DIB.0) } else { u32::from(CF_DIBV5.0) };
            let file = bitmap_file(&read_bytes(format, MAX_PIECE_BYTES)?).ok_or(ClipboardError::InvalidText)?;
            let (width, height, rgb) = pixels(file).ok_or(ClipboardError::InvalidText)?;
            Ok(PasteInput::Png(crate::chart_image::encode_png(width, height, &rgb)))
        }
        Offer::Document | Offer::Metafile | Offer::Object => Err(ClipboardError::UnsupportedFormat),
    }
}

/// Clipboard text, taking broken letters as they come.
fn read_open_text() -> Result<Option<String>, ClipboardError> {
    if !present(UNICODE_TEXT) {
        return read_bytes(u32::from(CF_TEXT.0), MAX_PIECE_BYTES).map(|bytes| {
            let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
            Some(rtf::system_text(&bytes[..end], 0))
        });
    }
    let bytes = read_bytes(UNICODE_TEXT, MAX_PIECE_BYTES)?;
    let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).take_while(|unit| *unit != 0).collect();
    Ok(Some(String::from_utf16_lossy(&units)))
}

/// Global memory rounds sizes up; the file ends with its IEND chunk.
fn trim_png(mut bytes: Vec<u8>) -> Vec<u8> {
    if let Some(at) = bytes.windows(8).rposition(|part| part == b"IEND\xAE\x42\x60\x82") {
        bytes.truncate(at + 8);
    }
    bytes
}

/// A device-independent bitmap as a BMP file.
pub(super) fn bitmap_file(dib: &[u8]) -> Option<Vec<u8>> {
    let word = |at: usize| dib.get(at..at + 4)?.try_into().ok().map(u32::from_le_bytes);
    let header = word(0)?;
    let (depth, compression, used) = if header == 12 {
        (u32::from(u16::from_le_bytes(dib.get(10..12)?.try_into().ok()?)), 0, 0)
    } else {
        (u32::from(u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?)), word(16)?, word(32)?)
    };
    let colors = if depth <= 8 { if used == 0 { 1 << depth } else { used.min(256) } } else { used.min(256) };
    let masks = if header == 40 { match compression { 3 => 12, 6 => 16, _ => 0 } } else { 0 };
    let offset = 14 + header.checked_add(masks)?.checked_add(colors * if header == 12 { 3 } else { 4 })?;
    let size = u32::try_from(dib.len() + 14).ok().filter(|size| *size > offset)?;
    let mut file = Vec::with_capacity(size as usize);
    file.extend(b"BM");
    file.extend(size.to_le_bytes());
    file.extend([0; 4]);
    file.extend(offset.to_le_bytes());
    file.extend(dib);
    Some(file)
}

/// A picture file's pixels as red, green, blue on white. The decoder wants a thread of its own.
fn pixels(file: Vec<u8>) -> Option<(u32, u32, Vec<u8>)> {
    let bitmap = file.starts_with(b"BM");
    let (width, height, bgra) = std::thread::spawn(move || crate::print_raster::decode_picture(&file).ok()).join().ok()??;
    // Programs leave the unused byte of a 32-bit bitmap at 0, which is not transparency.
    let opaque = bitmap && bgra.chunks_exact(4).all(|pixel| pixel[3] == 0);
    let rgb = bgra.chunks_exact(4).flat_map(|pixel| {
        let alpha = if opaque { 255 } else { u32::from(pixel[3]) };
        let on_white = |value: u8| ((u32::from(value) * alpha + 255 * (255 - alpha)) / 255) as u8;
        [on_white(pixel[2]), on_white(pixel[1]), on_white(pixel[0])]
    }).collect();
    Some((width, height, rgb))
}

/// `picture` as a PNG, whatever file it was.
pub(crate) fn as_png(picture: &[u8]) -> Option<Vec<u8>> {
    if picture.starts_with(b"\x89PNG") {
        return Some(picture.to_vec());
    }
    let (width, height, rgb) = pixels(picture.to_vec()).or_else(|| pixels(crate::ole_insert::any_metafile_picture(picture)?))?;
    Some(crate::chart_image::encode_png(width, height, &rgb))
}

/// The picture as `CF_DIB`: 24-bit rows, bottom up.
fn dib(picture: &[u8]) -> Option<Vec<u8>> {
    let (width, height, rgb) = pixels(picture.to_vec())?;
    let row = (width as usize * 3).next_multiple_of(4);
    let size = row.checked_mul(height as usize).filter(|size| *size <= 64 * 1024 * 1024)?;
    let mut dib = Vec::with_capacity(40 + size);
    dib.extend(40u32.to_le_bytes());
    dib.extend((width as i32).to_le_bytes());
    dib.extend((height as i32).to_le_bytes());
    dib.extend(1u16.to_le_bytes());
    dib.extend(24u16.to_le_bytes());
    dib.extend(0u32.to_le_bytes());
    dib.extend((size as u32).to_le_bytes());
    dib.extend([0; 16]);
    for line in rgb.chunks_exact(width as usize * 3).rev() {
        let start = dib.len();
        dib.extend(line.chunks_exact(3).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]));
        dib.resize(start + row, 0);
    }
    Some(dib)
}

/// Puts a copied piece on the clipboard in every form. `drawing` is a picture of it for programs
/// that take nothing else.
pub(crate) fn publish(owner: HWND, piece: &ClipPiece, cells: bool, drawing: Option<&[u8]>) -> Result<(), ClipboardError> {
    let formats = Formats::register();
    if piece.document.len() > MAX_PIECE_BYTES || formats.piece == 0 {
        return Err(ClipboardError::TooLarge);
    }
    let mut packet = Vec::with_capacity(piece.document.len() + 6);
    packet.extend((piece.document.len() as u32 + 2).to_le_bytes());
    packet.extend([PIECE_VERSION, u8::from(cells)]);
    packet.extend(&piece.document);
    let mut blocks = vec![(formats.piece, OwnedMemory::from_bytes(&packet)?)];
    if formats.html != 0 && !piece.html.is_empty() {
        blocks.push((formats.html, OwnedMemory::from_bytes(&html::envelope(&piece.html))?));
    }
    if formats.rtf != 0 && !piece.rtf.is_empty() {
        let mut rtf = piece.rtf.clone();
        rtf.push(0);
        blocks.push((formats.rtf, OwnedMemory::from_bytes(&rtf)?));
    }
    let text: String = piece.text.chars().filter(|character| *character != '\0').collect();
    if !text.is_empty() {
        blocks.push((UNICODE_TEXT, OwnedMemory::from_text(&text)?));
    }
    if let Some(picture) = piece.picture.as_deref().or(drawing) {
        if formats.png != 0 {
            if let Some(png) = as_png(picture) {
                blocks.push((formats.png, OwnedMemory::from_bytes(&png)?));
            }
        }
        if formats.jpeg != 0 && picture.starts_with(&[0xFF, 0xD8]) {
            blocks.push((formats.jpeg, OwnedMemory::from_bytes(picture)?));
        }
        if let Some(dib) = dib(picture) {
            blocks.push((u32::from(CF_DIB.0), OwnedMemory::from_bytes(&dib)?));
        }
    }
    let _access = ClipboardAccess::open(owner)?;
    unsafe { EmptyClipboard() }.map_err(|_| ClipboardError::TransferFailed)?;
    for (format, memory) in blocks {
        publish_open(format, memory)?;
    }
    let published = read_bytes(formats.piece, usize::MAX)?;
    // A cut goes on only when the whole piece is there.
    if published.get(..packet.len()) == Some(packet.as_slice()) { Ok(()) } else { Err(ClipboardError::TransferFailed) }
}
