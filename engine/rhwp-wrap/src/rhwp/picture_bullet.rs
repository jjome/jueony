//! 그림 글머리표 pictures on the native preview.
//!
//! The engine draws an image bullet's stored picture where the bullet character would be, in a
//! square of the bullet's font size (Hangul 2024 stretches it the same way). The preview paints
//! it as an owner-less PNG, toned as the engine's SVG filters tone it: brightness and contrast
//! first (`slope = (100 + contrast) / 100`, `intercept = 0.5 - 0.5 * slope + brightness / 100`),
//! then the gray-scale or black-and-white effect.

use super::*;
use crate::PageBulletPicture;

/// The preview of an image bullet's picture, when it lies wholly in `clip`.
pub(in crate::rhwp) fn preview_bullet_picture(
    core: &DocumentCore, node: &RenderNode, image: &ImageNode, clip: Rect, budget: &mut usize,
) -> Option<PageBulletPicture> {
    if !image.bullet || *budget == 0 {
        return None;
    }
    let bounds = page_rect(node.bbox);
    let visible = intersect_rects(bounds, clip)?;
    if (visible.width - bounds.width).abs() > 0.02 || (visible.height - bounds.height).abs() > 0.02 {
        return None;
    }
    let asset = picture_asset(core, image.bin_data_id)?;
    let data = asset.data.load_limited_shared((*budget).min(MAX_PNG_BYTES))?;
    let png = if data.starts_with(PNG_SIGNATURE) {
        data.as_ref().to_vec()
    } else {
        formats::preview_png(&asset.extension, data.as_ref())?
    };
    let png = toned_png(png, image.effect, image.brightness, image.contrast)?;
    *budget = budget.checked_sub(data.len().max(png.len()))?;
    Some(PageBulletPicture { bounds, png })
}

/// `png` with the engine's picture tone applied; unchanged for a plain picture.
pub(super) fn toned_png(png: Vec<u8>, effect: ImageEffect, brightness: i8, contrast: i8) -> Option<Vec<u8>> {
    let (brightness, contrast) = (brightness.clamp(-100, 100), contrast.clamp(-100, 100));
    if matches!(effect, ImageEffect::RealPic) && brightness == 0 && contrast == 0 {
        return Some(png);
    }
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(&png), png::Limits { bytes: MAX_DECODED_BYTES });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size().filter(|&size| size <= MAX_DECODED_BYTES)?];
    let frame = reader.next_frame(&mut buffer).ok()?;
    let pixels = &buffer[..frame.buffer_size()];
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => pixels.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    let slope = (100.0 + f64::from(contrast)) / 100.0;
    let intercept = 0.5 - 0.5 * slope + f64::from(brightness) / 100.0;
    let tone = |value: u8| (slope * f64::from(value) / 255.0 + intercept).clamp(0.0, 1.0);
    let mut toned = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        let (r, g, b) = (tone(pixel[0]), tone(pixel[1]), tone(pixel[2]));
        let gray = 0.299 * r + 0.587 * g + 0.114 * b;
        let [r, g, b] = match effect {
            ImageEffect::RealPic => [r, g, b],
            ImageEffect::BlackWhite => [if gray < 0.5 { 0.0 } else { 1.0 }; 3],
            _ => [gray; 3],
        };
        toned.extend([r, g, b].map(|value| (value * 255.0).round() as u8));
        toned.push(pixel[3]);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&toned).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb_png(pixels: &[[u8; 3]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, pixels.len() as u32, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&pixels.concat()).unwrap();
        bytes
    }

    fn rgba_pixels(png: &[u8]) -> Vec<u8> {
        let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut buffer).unwrap();
        assert_eq!(frame.color_type, png::ColorType::Rgba);
        buffer[..frame.buffer_size()].to_vec()
    }

    #[test]
    fn bullet_pictures_are_toned_like_the_engine_svg_filters() {
        let png = rgb_png(&[[200, 100, 0], [20, 40, 60], [250, 250, 250]]);
        assert_eq!(toned_png(png.clone(), ImageEffect::RealPic, 0, 0).unwrap(), png, "a plain picture is unchanged");
        // Brightness 10, contrast 20: slope 1.2, intercept 0.5 - 0.6 + 0.1 = 0.
        assert_eq!(rgba_pixels(&toned_png(png.clone(), ImageEffect::RealPic, 10, 20).unwrap()), [240, 120, 0, 255, 24, 48, 72, 255, 255, 255, 255, 255]);
        let gray = rgba_pixels(&toned_png(png.clone(), ImageEffect::GrayScale, 0, 0).unwrap());
        assert_eq!(&gray[4..], &[36, 36, 36, 255, 250, 250, 250, 255]);
        let black_white = rgba_pixels(&toned_png(png, ImageEffect::BlackWhite, 0, 0).unwrap());
        assert_eq!(black_white, [0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255]);
    }
}
