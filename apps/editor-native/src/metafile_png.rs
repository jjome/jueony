//! An OLE object's stored picture (an EMF or WMF metafile) drawn into a PNG with GDI, so the page
//! shows it as Hangul does.

use windows::Win32::Foundation::RECT;
use windows::Win32::System::DataExchange::SetWinMetaFileBits;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC,
    DeleteEnhMetaFile, DeleteObject, FillRect, GdiFlush, GetDC, HGDIOBJ, PlayEnhMetaFile, ReleaseDC, SelectObject,
    SetEnhMetaFileBits,
};

const MAX_SIDE: u32 = 2048;

/// The PNG a page paints for a picture: a WMF or EMF drawn at twice the size it has there, any
/// other picture as it is. Drawings are kept, so typing beside one does not draw it again.
pub(crate) fn page_picture_png(bytes: Vec<u8>, width: f64, height: f64) -> Vec<u8> {
    use std::cell::RefCell;
    use std::hash::{DefaultHasher, Hash, Hasher};
    thread_local! {
        static DRAWN: RefCell<Vec<(u64, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
    }
    if bytes.starts_with(b"\x89PNG") {
        return bytes;
    }
    let (width, height) = ((width * 2.0).round() as u32, (height * 2.0).round() as u32);
    let mut hasher = DefaultHasher::new();
    (&bytes, width, height).hash(&mut hasher);
    let key = hasher.finish();
    if let Some(png) = DRAWN.with(|drawn| drawn.borrow().iter().find(|(known, _)| *known == key).map(|(_, png)| png.clone())) {
        return png;
    }
    let Some(png) = metafile_file_png(&bytes, width, height) else { return bytes };
    DRAWN.with(|drawn| {
        let mut drawn = drawn.borrow_mut();
        if drawn.len() >= 16 {
            drawn.remove(0);
        }
        drawn.push((key, png.clone()));
    });
    png
}

/// An EMF or WMF file (with or without the placement header WMF files carry) drawn on white.
pub fn metafile_file_png(file: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::GetEnhMetaFileBits;
    use windows::Win32::System::DataExchange::METAFILEPICT;
    if file.get(40..44) == Some(b" EMF") {
        return metafile_png(file, false, width, height);
    }
    let Some(body) = file.strip_prefix(&[0xD7, 0xCD, 0xC6, 0x9A]).and_then(|_| file.get(22..)) else {
        return metafile_png(file, true, width, height);
    };
    // The placement header gives the drawing's real size; Windows takes it apart from the bytes.
    let word = |at: usize| i32::from(i16::from_le_bytes([file[at], file[at + 1]]));
    let inch = i32::from(u16::from_le_bytes([file[14], file[15]])).max(1);
    let place = METAFILEPICT {
        mm: 8, // MM_ANISOTROPIC
        xExt: (word(10) - word(6)).abs().saturating_mul(2540) / inch,
        yExt: (word(12) - word(8)).abs().saturating_mul(2540) / inch,
        ..Default::default()
    };
    let enhanced = unsafe { SetWinMetaFileBits(body, None, Some(&place)) };
    if enhanced.is_invalid() {
        return None;
    }
    let size = unsafe { GetEnhMetaFileBits(enhanced, None) } as usize;
    let mut emf = vec![0_u8; size];
    let copied = size > 0 && unsafe { GetEnhMetaFileBits(enhanced, Some(&mut emf)) } as usize == size;
    let _ = unsafe { DeleteEnhMetaFile(Some(enhanced)) };
    copied.then(|| metafile_png(&emf, false, width, height)).flatten()
}

/// The metafile drawn at `width`×`height` pixels on white, as a PNG; `None` when GDI cannot read it.
pub fn metafile_png(metafile: &[u8], wmf: bool, width: u32, height: u32) -> Option<Vec<u8>> {
    let (width, height) = (width.clamp(1, MAX_SIDE), height.clamp(1, MAX_SIDE));
    let picture = unsafe { if wmf { SetWinMetaFileBits(metafile, None, None) } else { SetEnhMetaFileBits(metafile) } };
    if picture.is_invalid() {
        return None;
    }
    let screen = unsafe { GetDC(None) };
    let canvas = unsafe { CreateCompatibleDC(Some(screen)) };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let result = (|| {
        let bitmap = unsafe { CreateDIBSection(Some(canvas), &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
        let previous = unsafe { SelectObject(canvas, HGDIOBJ(bitmap.0)) };
        let area = RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 };
        let white = unsafe { CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x00FF_FFFF)) };
        unsafe { FillRect(canvas, &area, white) };
        let _ = unsafe { DeleteObject(HGDIOBJ(white.0)) };
        let played = unsafe { PlayEnhMetaFile(canvas, picture, &area) }.as_bool();
        let _ = unsafe { GdiFlush() };
        let pixels = (played && !bits.is_null()).then(|| {
            unsafe { std::slice::from_raw_parts(bits.cast::<u8>(), width as usize * height as usize * 4) }.to_vec()
        });
        unsafe { SelectObject(canvas, previous) };
        let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
        pixels
    })();
    let _ = unsafe { DeleteDC(canvas) };
    unsafe { ReleaseDC(None, screen) };
    let _ = unsafe { DeleteEnhMetaFile(Some(picture)) };
    let pixels = result?;
    let rgb: Vec<u8> = pixels.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect();
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgb).ok()?;
    }
    Some(png)
}
