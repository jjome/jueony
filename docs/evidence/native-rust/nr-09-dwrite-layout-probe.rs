mod text_formats;

use text_formats::TextFormats;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::Result;
use std::time::Instant;

type Run = (Vec<u16>, bool);
const DIMENSIONS: (f32, f32) = (794.0, 1123.0);

fn layout(formats: &mut TextFormats, (text, underline): &Run, zoom: f32) -> Result<IDWriteTextLayout> {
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
    let pages: Vec<Vec<Run>> = (0..73).map(|page| (0..48).map(|line| {
        (format!("합성 {page:03}/{line:02} DirectWrite ABC 한글 🙂 end").encode_utf16().collect(), line % 2 == 0)
    }).collect()).collect();
    for (page, runs) in pages.iter().enumerate() {
        let zoom = if page % 2 == 0 { 1.0 } else { 1.25 };
        let start = Instant::now();
        let layouts: Vec<_> = runs.iter().map(|run| layout(&mut formats, run, zoom)).collect::<Result<_>>()?;
        let expected: Vec<_> = layouts.iter().zip(runs).map(|(l,run)| geometry(l,run.0.len() as u32)).collect::<Result<_>>()?;
        let prepare = start.elapsed().as_micros();
        let measure = |reuse: bool| -> Result<u128> {
            let start = Instant::now();
            for _ in 0..4 {
                for (index, run) in runs.iter().enumerate() {
                    let fresh;
                    let item = if reuse { &layouts[index] } else {
                        fresh = layout(&mut formats,run,zoom)?;
                        &fresh
                    };
                    assert_eq!(geometry(item,run.0.len() as u32)?, expected[index]);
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
