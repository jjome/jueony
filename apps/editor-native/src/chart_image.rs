//! 차트: a bar chart drawn from "항목:값" pairs into a PNG, inserted as a picture.

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, CreateFontIndirectW, CreatePen,
    CreateSolidBrush, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC,
    DeleteObject, DrawTextW, FillRect, GdiFlush, HGDIOBJ, LOGFONTW, LineTo, MoveToEx, PS_SOLID, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT,
};

pub(crate) const WIDTH: i32 = 560;
pub(crate) const HEIGHT: i32 = 320;
const MAX_ITEMS: usize = 12;

/// "1분기:120, 2분기:150" into labelled values; None when any item is malformed.
pub(crate) fn parse_chart_data(input: &str) -> Option<Vec<(String, f64)>> {
    let items: Vec<(String, f64)> = input.split([',', ';', '\n']).map(str::trim).filter(|item| !item.is_empty())
        .map(|item| {
            let (label, value) = item.rsplit_once(':')?;
            let value: f64 = value.trim().replace(',', "").parse().ok()?;
            (value.is_finite() && value >= 0.0).then(|| (label.trim().to_owned(), value))
        })
        .collect::<Option<_>>()?;
    (!items.is_empty() && items.len() <= MAX_ITEMS && items.iter().any(|(_, value)| *value > 0.0)).then_some(items)
}

/// A bar chart with axis, gridlines, values and labels, as PNG bytes.
pub(crate) fn render_bar_chart(items: &[(String, f64)]) -> Option<Vec<u8>> {
    let pixels = draw(items)?;
    Some(encode_png(WIDTH as u32, HEIGHT as u32, &pixels))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn format_value(value: f64) -> String {
    if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value:.1}") }
}

/// Draws into a top-down 32-bit DIB and returns its RGB rows.
fn draw(items: &[(String, f64)]) -> Option<Vec<u8>> {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: WIDTH,
                biHeight: -HEIGHT,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old_bitmap = SelectObject(dc, HGDIOBJ(bitmap.0));
        let white = CreateSolidBrush(COLORREF(0x00FF_FFFF));
        FillRect(dc, &RECT { left: 0, top: 0, right: WIDTH, bottom: HEIGHT }, white);
        let _ = DeleteObject(HGDIOBJ(white.0));

        let mut face = LOGFONTW { lfHeight: -13, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in face.lfFaceName.iter_mut().zip("맑은 고딕".encode_utf16()) {
            *out = unit;
        }
        let font = CreateFontIndirectW(&face);
        let old_font = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);

        // Plot area and a rounded-up axis maximum with five gridlines.
        let (left, top, right, bottom) = (56, 20, WIDTH - 20, HEIGHT - 44);
        let largest = items.iter().map(|(_, value)| *value).fold(0.0_f64, f64::max);
        let magnitude = 10_f64.powf(largest.log10().floor());
        let step = [1.0, 2.0, 2.5, 5.0, 10.0].into_iter().map(|factor| factor * magnitude / 5.0)
            .find(|step| step * 5.0 >= largest).unwrap_or(magnitude * 2.0);
        let maximum = step * 5.0;
        let grid = CreatePen(PS_SOLID, 1, COLORREF(0x00E0_E0E0));
        let axis = CreatePen(PS_SOLID, 1, COLORREF(0x0080_8080));
        let old_pen = SelectObject(dc, HGDIOBJ(grid.0));
        SetTextColor(dc, COLORREF(0x0050_5050));
        for line in 0..=5 {
            let y = bottom - (bottom - top) * line / 5;
            SelectObject(dc, HGDIOBJ(if line == 0 { axis.0 } else { grid.0 }));
            let _ = MoveToEx(dc, left, y, None);
            let _ = LineTo(dc, right, y);
            let mut label = wide(&format_value(step * f64::from(line)));
            let mut area = RECT { left: 0, top: y - 9, right: left - 6, bottom: y + 9 };
            DrawTextW(dc, &mut label, &mut area, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
        }
        SelectObject(dc, HGDIOBJ(axis.0));
        let _ = MoveToEx(dc, left, top, None);
        let _ = LineTo(dc, left, bottom);

        // Bars in Hangul's default blue, with the value above and the label below.
        let slot = (right - left) / items.len() as i32;
        let bar = CreateSolidBrush(COLORREF(0x00C4_7244));
        for (index, (label, value)) in items.iter().enumerate() {
            let x = left + slot * index as i32;
            let height = ((bottom - top) as f64 * value / maximum).round() as i32;
            let inset = slot / 5;
            FillRect(dc, &RECT { left: x + inset, top: bottom - height, right: x + slot - inset, bottom }, bar);
            SetTextColor(dc, COLORREF(0x0030_3030));
            let mut shown = wide(&format_value(*value));
            let mut above = RECT { left: x, top: bottom - height - 20, right: x + slot, bottom: bottom - height - 2 };
            DrawTextW(dc, &mut shown, &mut above, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            let mut name = wide(label);
            let mut below = RECT { left: x, top: bottom + 4, right: x + slot, bottom: bottom + 28 };
            DrawTextW(dc, &mut name, &mut below, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        }
        let _ = GdiFlush();
        let count = (WIDTH * HEIGHT) as usize;
        let bgra = std::slice::from_raw_parts(bits.cast::<u8>(), count * 4);
        let rgb: Vec<u8> = bgra.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect();

        SelectObject(dc, old_pen);
        SelectObject(dc, old_font);
        SelectObject(dc, old_bitmap);
        for object in [HGDIOBJ(grid.0), HGDIOBJ(axis.0), HGDIOBJ(bar.0), HGDIOBJ(font.0), HGDIOBJ(bitmap.0)] {
            let _ = DeleteObject(object);
        }
        let _ = DeleteDC(dc);
        Some(rgb)
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    for &byte in bytes {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

/// An RGB PNG using stored (uncompressed) deflate blocks.
pub(crate) fn encode_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in rgb.chunks_exact(row) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        let length = block.len() as u16;
        zlib.extend_from_slice(&length.to_le_bytes());
        zlib.extend_from_slice(&(!length).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        png.extend_from_slice(&body);
        png.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    png
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_data_accepts_labelled_values_only() {
        assert_eq!(parse_chart_data("1분기:120, 2분기: 150.5").unwrap(),
            vec![("1분기".to_owned(), 120.0), ("2분기".to_owned(), 150.5)]);
        for invalid in ["", "가", "가:-1", "가:x", "가:0"] {
            assert!(parse_chart_data(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn encoded_chart_is_a_png_of_the_chart_size() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        let png = render_bar_chart(&parse_chart_data("가:1, 나:3").unwrap()).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), WIDTH as u32);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), HEIGHT as u32);
    }
}
