mod text_formats;

use text_formats::TextFormats;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::Result;
use std::time::Instant;

type Run = (String, Vec<u16>, bool);
const DIMENSIONS: (f32, f32) = (794.0, 1123.0);

fn layout(formats: &mut TextFormats, (_, text, underline): &Run, zoom: f32) -> Result<IDWriteTextLayout> {
    let layout = formats.layout(text, "Segoe UI", 14.0 * zoom,
        (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL),
        (DIMENSIONS.0 * zoom, DIMENSIONS.1 * zoom))?;
    if *underline {
        unsafe { layout.SetUnderline(true, DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 })? };
    }
    Ok(layout)
}

fn geometry(layout: &IDWriteTextLayout, len: u32) -> Result<[u32; 7]> {
    let mut line = [DWRITE_LINE_METRICS::default()];
    let mut count = 0;
    let (mut x, mut y) = (0.0, 0.0);
    let mut hit = DWRITE_HIT_TEST_METRICS::default();
    let mut underline = windows::core::BOOL::default();
    unsafe {
        layout.GetLineMetrics(Some(&mut line), &mut count)?;
        layout.HitTestTextPosition(len - 1, true, &mut x, &mut y, &mut hit)?;
        layout.GetUnderline(0, &mut underline, None)?;
    }
    assert_eq!(count, 1);
    Ok([line[0].baseline.to_bits(), line[0].height.to_bits(), x.to_bits(), y.to_bits(),
        hit.width.to_bits(), hit.height.to_bits(), underline.as_bool().into()])
}

fn main() -> Result<()> {
    let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
    let mut formats = TextFormats::new(factory);
    formats.refresh_system_fonts();
    check_body_cache(&mut formats)?;
    let pages: Vec<Vec<Run>> = (0..73).map(|page| (0..48).map(|line| {
        let text = format!("합성 {page:03}/{line:02} DirectWrite ABC 한글 🙂 end");
        let wide = text.encode_utf16().collect();
        (text, wide, line % 2 == 0)
    }).collect()).collect();
    for (page, runs) in pages.iter().enumerate() {
        let zoom = if page % 2 == 0 { 1.0 } else { 1.25 };
        let start = Instant::now();
        let cached = |formats: &mut TextFormats, run: &Run| {
            formats.body_layout(&run.0, "Segoe UI", 14.0 * zoom,
                (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL),
                (DIMENSIONS.0 * zoom, DIMENSIONS.1 * zoom, zoom), run.2)
        };
        let layouts: Vec<_> = runs.iter().map(|run| cached(&mut formats, run)).collect::<Result<_>>()?;
        let expected: Vec<_> = layouts.iter().zip(runs).map(|(l,run)| geometry(l,run.1.len() as u32)).collect::<Result<_>>()?;
        let prepare = start.elapsed().as_micros();
        let measure = |reuse: bool| -> Result<u128> {
            let start = Instant::now();
            for _ in 0..4 {
                for (index, run) in runs.iter().enumerate() {
                    let item = if reuse { cached(&mut formats, run)? } else { layout(&mut formats,run,zoom)? };
                    if reuse { assert_eq!(item, layouts[index]); }
                    assert_eq!(geometry(&item,run.1.len() as u32)?, expected[index]);
                }
            }
            Ok(start.elapsed().as_micros())
        };
        let mut measure = measure;
        let (fresh, retained) = if page % 2 == 0 {
            (measure(false)?, measure(true)?)
        } else {
            let retained = measure(true)?;
            (measure(false)?, retained)
        };
        println!("{page},{zoom},{prepare},{fresh},{retained}");
    }
    Ok(())
}

fn check_body_cache(formats: &mut TextFormats) -> Result<()> {
    let normal = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL);
    let g = (794.0, 1123.0, 1.0);
    let text = "본문 한🙂";
    let first = formats.body_layout(text, "Segoe UI", 14.0, normal, g, false)?;
    assert_eq!(first, formats.body_layout(text, "Segoe UI", 14.0, normal, g, false)?);
    for other in [
        formats.body_layout(text, "Segoe UI", 14.0, normal, g, true)?,
        formats.body_layout(text, "Tahoma", 14.0, normal, g, false)?,
        formats.body_layout(text, "Segoe UI", 15.0, normal, g, false)?,
        formats.body_layout(text, "Segoe UI", 14.0, (DWRITE_FONT_WEIGHT_BOLD, normal.1), g, false)?,
        formats.body_layout(text, "Segoe UI", 14.0, (normal.0, DWRITE_FONT_STYLE_ITALIC), g, false)?,
        formats.body_layout(text, "Segoe UI", 14.0, normal, (793.0, g.1, g.2), false)?,
        formats.body_layout(text, "Segoe UI", 14.0, normal, (g.0, 1122.0, g.2), false)?,
        formats.body_layout(text, "Segoe UI", 14.0, normal, (g.0, g.1, 1.25), false)?,
        formats.body_layout("편집한 본문", "Segoe UI", 14.0, normal, g, false)?,
    ] {
        assert_ne!(first, other);
    }
    let wide: Vec<_> = text.encode_utf16().collect();
    let ime = formats.layout(&wide, "Segoe UI", 14.0, normal, (g.0, g.1))?;
    assert_ne!(first, ime);
    let restored = formats.body_layout(text, "Segoe UI", 14.0, normal, g, false)?;
    assert_eq!(first, restored);
    assert_eq!(geometry(&first, wide.len() as u32)?, geometry(&ime, wide.len() as u32)?);
    let long = "a".repeat(513);
    assert_ne!(formats.body_layout(&long, "Segoe UI", 14.0, normal, g, false)?,
        formats.body_layout(&long, "Segoe UI", 14.0, normal, g, false)?);
    for n in 0..128 {
        formats.body_layout(&format!("새 글줄 {n}"), "Segoe UI", 14.0, normal, g, false)?;
    }
    let recreated = formats.body_layout(text, "Segoe UI", 14.0, normal, g, false)?;
    assert_ne!(first, recreated);
    formats.clear_body_layouts();
    assert_ne!(recreated, formats.body_layout(text, "Segoe UI", 14.0, normal, g, false)?);
    Ok(())
}
