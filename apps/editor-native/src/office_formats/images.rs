//! Pictures made ready for other programs, and the text Windows reads in them.
use windows::Foundation::Rect;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

use super::flow::{FlowImage, image_extension, image_size};
use crate::pdf_ocr_copy::raster;

/// Top-down blue, green, red, alpha bytes.
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Windows reads pictures on a thread of its own: the window's thread is set up another way.
fn aside<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| scope.spawn(work).join().ok())
}

pub fn decode(data: &[u8]) -> Option<Pixels> {
    aside(|| raster::decode_picture(data).ok()).flatten().map(|(width, height, bgra)| Pixels { width, height, bgra })
}

pub fn encode_png(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(data).ok()?;
    Some(bytes)
}

fn pixels_png(pixels: &Pixels) -> Option<Vec<u8>> {
    let solid = pixels.bgra.chunks_exact(4).all(|pixel| pixel[3] == 255);
    let data: Vec<u8> = if solid {
        pixels.bgra.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect()
    } else {
        pixels.bgra.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]]).collect()
    };
    encode_png(pixels.width, pixels.height, if solid { png::ColorType::Rgb } else { png::ColorType::Rgba }, &data)
}

/// Any picture as a PNG.
pub fn to_png(data: &[u8], extension: &str) -> Option<Vec<u8>> {
    match image_extension(data).unwrap_or(extension) {
        "png" => Some(data.to_vec()),
        kind @ ("wmf" | "emf") => {
            let (width, height) = image_size(data).unwrap_or((800, 600));
            let scale = (1600.0 / f64::from(width.max(height).max(1))).min(2.0);
            crate::metafile_png(data, kind == "wmf", (f64::from(width) * scale) as u32, (f64::from(height) * scale) as u32)
        }
        _ => pixels_png(&decode(data)?),
    }
}

/// The picture as a web page or an office program shows it: PNG, JPEG or GIF, with what
/// `crop` hides (thousandths cut off left, right, top and bottom) gone.
pub fn for_web(image: &FlowImage, crop: [i32; 4]) -> Option<(Vec<u8>, String)> {
    let kind = image_extension(&image.data).unwrap_or(&image.extension).to_owned();
    if crop != [0; 4] {
        let whole = match kind.as_str() {
            "wmf" | "emf" => decode(&to_png(&image.data, &kind)?)?,
            _ => decode(&image.data)?,
        };
        let part = |cut: i32, length: u32| (i64::from(cut) * i64::from(length) / 1000) as u32;
        let (left, top) = (part(crop[0], whole.width), part(crop[2], whole.height));
        let width = whole.width.saturating_sub(left + part(crop[1], whole.width)).max(1);
        let height = whole.height.saturating_sub(top + part(crop[3], whole.height)).max(1);
        let bgra = (top..top + height).flat_map(|row| {
            let start = (row as usize * whole.width as usize + left as usize) * 4;
            whole.bgra[start..start + width as usize * 4].iter().copied()
        }).collect();
        return pixels_png(&Pixels { width, height, bgra }).map(|data| (data, "png".into()));
    }
    if matches!(kind.as_str(), "png" | "jpg" | "jpeg" | "gif") {
        return Some((image.data.clone(), kind));
    }
    to_png(&image.data, &kind).map(|data| (data, "png".into()))
}

/// A word Windows read, in the picture's pixels.
#[derive(Debug, Clone)]
pub struct ReadWord {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub type ReadLine = Vec<ReadWord>;

pub const NO_LANGUAGE: &str = "이 컴퓨터에 설치된 Windows 글자 인식 언어가 없습니다. Windows 설정 › 시간 및 언어에서 한국어의 광학 문자 인식을 설치하세요.";
const NOT_READ: &str = "Windows 글자 인식이 그림을 읽지 못했습니다.";

/// The lines of text in a picture, read by Windows in Korean when it can, else in the user's language.
pub fn recognize(pixels: &Pixels) -> Result<Vec<ReadLine>, &'static str> {
    aside(|| {
        let com = unsafe { windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED) };
        let read = read_lines(pixels);
        if com.is_ok() {
            unsafe { windows::Win32::System::WinRT::RoUninitialize() };
        }
        read
    }).unwrap_or(Err(NOT_READ))
}

fn read_lines(pixels: &Pixels) -> Result<Vec<ReadLine>, &'static str> {
    let korean = Language::CreateLanguage(&windows::core::HSTRING::from("ko")).ok()
        .filter(|language| OcrEngine::IsLanguageSupported(language).unwrap_or(false))
        .and_then(|language| OcrEngine::TryCreateFromLanguage(&language).ok());
    let engine = match korean {
        Some(engine) => engine,
        None => OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| NO_LANGUAGE)?,
    };
    let most = OcrEngine::MaxImageDimension().unwrap_or(2600).max(100);
    let step = pixels.width.max(pixels.height).div_ceil(most).max(1);
    let (width, height) = ((pixels.width / step).max(1), (pixels.height / step).max(1));
    // A picture past the reader's limit is read smaller, each point the mean of those it stands for.
    let shrunk;
    let bytes = if step == 1 {
        &pixels.bgra
    } else {
        let mut small = Vec::with_capacity(width as usize * height as usize * 4);
        for row in 0..height {
            for column in 0..width {
                for channel in 0..4 {
                    let mut sum = 0u32;
                    for y in 0..step {
                        for x in 0..step {
                            let at = ((row * step + y) as usize * pixels.width as usize + (column * step + x) as usize) * 4 + channel;
                            sum += u32::from(pixels.bgra.get(at).copied().unwrap_or(255));
                        }
                    }
                    small.push((sum / (step * step)) as u8);
                }
            }
        }
        shrunk = small;
        &shrunk
    };
    let failed = |_| NOT_READ;
    let writer = DataWriter::new().map_err(failed)?;
    writer.WriteBytes(bytes).map_err(failed)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &writer.DetachBuffer().map_err(failed)?, BitmapPixelFormat::Bgra8, width as i32, height as i32, BitmapAlphaMode::Ignore,
    ).map_err(failed)?;
    let result = engine.RecognizeAsync(&bitmap).map_err(failed)?.join().map_err(failed)?;
    let mut lines = Vec::new();
    for line in result.Lines().map_err(failed)? {
        let mut words = Vec::new();
        for word in line.Words().map_err(failed)? {
            let Rect { X, Y, Width, Height } = word.BoundingRect().map_err(failed)?;
            let scale = step as f32;
            words.push(ReadWord {
                text: word.Text().map_err(failed)?.to_string_lossy(), x: X * scale, y: Y * scale, width: Width * scale, height: Height * scale,
            });
        }
        if !words.is_empty() {
            lines.push(words);
        }
    }
    Ok(lines)
}

/// The words of a line with the spaces their gaps show: the Korean reader returns every word it
/// split, and letters that touch belong together.
pub fn line_text(line: &ReadLine) -> String {
    let mut text = String::new();
    let mut end = f32::MIN;
    for word in line {
        if !text.is_empty() && word.x - end > word.height * 0.12 {
            text.push(' ');
        }
        text.push_str(&word.text);
        end = word.x + word.width;
    }
    text
}
