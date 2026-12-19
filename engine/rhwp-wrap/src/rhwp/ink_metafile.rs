//! What an object paints as an enhanced metafile: the picture an OLE object keeps for programs
//! that cannot draw it themselves.
use crate::{InkCommand, InkPaint, InkSegment};

/// Metafile units in a pixel.
const FINE: f32 = 16.0;

fn record(out: &mut Vec<u8>, count: &mut u32, kind: u32, words: &[i32]) {
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&(8 + words.len() as u32 * 4).to_le_bytes());
    for word in words {
        out.extend_from_slice(&word.to_le_bytes());
    }
    *count += 1;
}

/// A plain colour for `paint`, mixed with the white page where it is see-through.
fn color(paint: &InkPaint) -> i32 {
    let stops;
    let shades: &[(f32, [u8; 3], f32)] = match paint {
        InkPaint::Solid { color, opacity } => {
            stops = [(0.0, *color, *opacity)];
            &stops
        }
        InkPaint::Linear { stops, .. } | InkPaint::Radial { stops, .. } => stops,
    };
    let channel = |index: usize| -> i32 {
        if shades.is_empty() {
            return 0;
        }
        let sum: f32 = shades.iter().map(|(_, color, opacity)| f32::from(color[index]) * opacity + 255.0 * (1.0 - opacity)).sum();
        (sum / shades.len() as f32).round().clamp(0.0, 255.0) as i32
    };
    channel(0) | (channel(1) << 8) | (channel(2) << 16)
}

/// `ink` in a box of `width`×`height` pixels. Pictures and clips are left out.
pub(super) fn metafile(ink: &[InkCommand], width: f64, height: f64) -> Vec<u8> {
    const NO_PEN: i32 = 0x8000_0008_u32 as i32;
    const NO_BRUSH: i32 = 0x8000_0005_u32 as i32;
    let (w, h) = ((width.round() as i32).max(1), (height.round() as i32).max(1));
    let fine = |value: f32| (value * FINE).round().clamp(-1.0e8, 1.0e8) as i32;
    let (mut body, mut count) = (Vec::new(), 1_u32);
    let mut put = |kind: u32, words: &[i32]| record(&mut body, &mut count, kind, words);
    // SETMAPMODE anisotropic, window and viewport, SETBKMODE transparent.
    put(17, &[8]);
    put(10, &[0, 0]);
    put(9, &[w * FINE as i32, h * FINE as i32]);
    put(12, &[0, 0]);
    put(11, &[w, h]);
    put(18, &[1]);
    for command in ink {
        let InkCommand::Path { segments, even_odd, fill, stroke } = command else { continue };
        put(19, &[if *even_odd { 1 } else { 2 }]);
        let outline = |put: &mut dyn FnMut(u32, &[i32])| {
            put(59, &[]);
            let mut start = [0.0_f32; 2];
            let mut open = false;
            for segment in segments {
                match segment {
                    InkSegment::Move(to) => {
                        put(27, &[fine(to[0]), fine(to[1])]);
                        (start, open) = (*to, true);
                    }
                    _ if !open => {
                        put(27, &[fine(start[0]), fine(start[1])]);
                        open = true;
                        continue_segment(segment, put, &fine);
                    }
                    InkSegment::Close => {
                        put(61, &[]);
                        open = false;
                    }
                    other => continue_segment(other, put, &fine),
                }
            }
            put(60, &[]);
        };
        let whole = [0, 0, w, h];
        if let Some(paint) = fill {
            // CREATEBRUSHINDIRECT, SELECTOBJECT brush and no pen, the path, FILLPATH.
            put(39, &[1, 0, color(paint), 0]);
            put(37, &[1]);
            put(37, &[NO_PEN]);
            outline(&mut put);
            put(62, &whole);
            put(37, &[NO_BRUSH]);
            put(40, &[1]);
        }
        if let Some(stroke) = stroke {
            put(38, &[1, 0, fine(stroke.width).max(1), 0, color(&stroke.paint)]);
            put(37, &[1]);
            put(37, &[NO_BRUSH]);
            outline(&mut put);
            put(64, &whole);
            put(37, &[NO_PEN]);
            put(40, &[1]);
        }
    }
    put(14, &[0, 16, 20]);
    let mut out = Vec::with_capacity(108 + body.len());
    let hundredths = |pixels: i32| (f64::from(pixels) * 2540.0 / 96.0).round() as i32;
    let total = (108 + body.len()) as u32;
    for word in [1, 108, 0, 0, w, h, 0, 0, hundredths(w), hundredths(h), 0x464D_4520, 0x0001_0000, total as i32, count as i32] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    // Two handles, then no description or palette, and a 1920×1080 device at 96 dots an inch.
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    for word in [0, 0, 0, 1920, 1080, 508, 286, 0, 0, 0, 508_000, 285_750] {
        let word: i32 = word;
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&body);
    out
}

fn continue_segment(segment: &InkSegment, put: &mut dyn FnMut(u32, &[i32]), fine: &dyn Fn(f32) -> i32) {
    match segment {
        InkSegment::Line(to) => put(54, &[fine(to[0]), fine(to[1])]),
        InkSegment::Cubic(points) => {
            let mut words = [0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0];
            for (word, value) in words[5..].iter_mut().zip(points) {
                *word = fine(*value);
            }
            put(5, &words);
        }
        InkSegment::Move(_) | InkSegment::Close => {}
    }
}

/// The `\x02OlePres000` stream holding `metafile`, for an object showing its content.
pub(super) fn presentation(metafile: &[u8], width: f64, height: f64) -> Vec<u8> {
    let hundredths = |pixels: f64| (pixels * 2540.0 / 96.0).round() as i32;
    // A standard format (CF_ENHMETAFILE), no target device, DVASPECT_CONTENT, the whole object.
    let head = [-1, 14, 4, 1, -1, 0, 0, hundredths(width), hundredths(height), metafile.len() as i32];
    let mut out = Vec::with_capacity(40 + metafile.len());
    for word in head {
        out.extend_from_slice(&i32::to_le_bytes(word));
    }
    out.extend_from_slice(metafile);
    out
}
