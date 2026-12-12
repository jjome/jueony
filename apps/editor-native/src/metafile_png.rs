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

/// The metafile drawn at `width`×`height` pixels on white, as a PNG; `None` when GDI cannot read it.
pub(crate) fn metafile_png(metafile: &[u8], wmf: bool, width: u32, height: u32) -> Option<Vec<u8>> {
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
