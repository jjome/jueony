//! [NR-23 N038 3차·4차] Inline body pictures embedded as JPEG, BMP or TIFF, beside PNG.
//!
//! The engine's picture insertion and its picture property write take any embedded image
//! format, and its painter decodes BMP, JPEG, PNG and TIFF (not GIF), so no engine patch
//! is needed. Only the PNG-specific parts of this wrapper change: the PNG signature and
//! static decode become a header check of the detected format, and a resize compares the
//! picture box and the unchanged embedded bytes instead of a PNG preview payload.

use ::rhwp::model::{
    page::PageAreas,
    raw_provenance::{bytes_digest, section_model_digest},
};

use super::super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::super::EngineDocument;
use super::{body_picture, fits_body_picture, picture_asset, trace_resize_rejection, validate_static_png, MAX_PNG_BYTES, MAX_PNG_SIDE};
use crate::{
    BodyParagraph, BodyPictureImage, EditDocumentError, PageLength, PictureAddress, PictureError, PictureImageFormat, TextPosition,
};

impl PictureImageFormat {
    /// NR-23 4차: detects a supported picture format from its bytes and reads its pixel size
    /// with the same checks as an insertion. A PNG is fully decoded.
    pub fn measure(bytes: &[u8]) -> Result<(Self, u32, u32), PictureError> {
        if bytes.len() > MAX_PNG_BYTES {
            return Err(PictureError::ImageLimit);
        }
        let format = Self::of_bytes(bytes).ok_or(PictureError::InvalidPng)?;
        let (width, height) = format.natural_size()(bytes)?;
        Ok((format, width, height))
    }

    /// The file extension the picture is stored under.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Bmp => "bmp",
            Self::Tiff => "tif",
            Self::Gif => "gif",
            Self::WebP => "webp",
            Self::Svg => "svg",
            Self::Wmf => "wmf",
            Self::Emf => "emf",
        }
    }

    /// The format a picture file's extension names.
    pub(crate) fn extension_is_known(extension: &str) -> Option<Self> {
        Self::of_extension(extension)
    }

    fn of_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"BM") {
            Some(Self::Bmp)
        } else if bytes.starts_with(b"II*\x00") || bytes.starts_with(b"MM\x00*") {
            Some(Self::Tiff)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            Some(Self::WebP)
        } else if bytes.starts_with(&[1, 0, 0, 0]) && bytes.get(40..44) == Some(b" EMF") {
            Some(Self::Emf)
        } else if bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) || bytes.starts_with(&[1, 0, 9, 0, 0, 3]) || bytes.starts_with(&[1, 0, 9, 0, 0, 1]) {
            Some(Self::Wmf)
        } else if is_svg(bytes) {
            Some(Self::Svg)
        } else {
            None
        }
    }

    fn of_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "bmp" => Some(Self::Bmp),
            "tif" | "tiff" => Some(Self::Tiff),
            "gif" => Some(Self::Gif),
            "webp" => Some(Self::WebP),
            "svg" => Some(Self::Svg),
            "wmf" => Some(Self::Wmf),
            "emf" => Some(Self::Emf),
            _ => None,
        }
    }

    fn natural_size(self) -> fn(&[u8]) -> Result<(u32, u32), PictureError> {
        match self {
            Self::Png => validate_static_png,
            Self::Jpeg => jpeg_size,
            Self::Bmp => bmp_size,
            Self::Tiff => tiff_size,
            Self::Gif => gif_size,
            Self::WebP => webp_size,
            Self::Svg => svg_picture_size,
            Self::Wmf => wmf_size,
            Self::Emf => emf_size,
        }
    }
}

fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let first = head.iter().position(|byte| !byte.is_ascii_whitespace());
    first.is_some_and(|at| head[at] == b'<') && head.windows(4).any(|part| part == b"<svg")
}

/// The pixel size in a GIF's screen descriptor.
fn gif_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    let side = |at: usize| bytes.get(at..at + 2).map(|b| u32::from(u16::from_le_bytes([b[0], b[1]]))).ok_or(PictureError::InvalidPng);
    checked_side(side(6)?, side(8)?)
}

/// The pixel size of a WebP: its extended, lossless or lossy header.
fn webp_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    let invalid = PictureError::InvalidPng;
    let at = |index: usize| bytes.get(index).copied().map(u32::from).ok_or(invalid);
    match bytes.get(12..16).ok_or(invalid)? {
        b"VP8X" => {
            let side = |from: usize| Ok::<u32, PictureError>((at(from)? | at(from + 1)? << 8 | at(from + 2)? << 16) + 1);
            checked_side(side(24)?, side(27)?)
        }
        b"VP8L" => {
            let word = at(21)? | at(22)? << 8 | at(23)? << 16 | at(24)? << 24;
            checked_side((word & 0x3FFF) + 1, (word >> 14 & 0x3FFF) + 1)
        }
        b"VP8 " => checked_side((at(26)? | at(27)? << 8) & 0x3FFF, (at(28)? | at(29)? << 8) & 0x3FFF),
        _ => Err(invalid),
    }
}

fn svg_picture_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    let (width, height) = super::super::svg_raster::svg_size(bytes).ok_or(PictureError::InvalidPng)?;
    Ok(shrunk(f64::from(width), f64::from(height)))
}

/// A drawing has no pixels of its own: too big a one keeps its shape within the limit.
fn shrunk(width: f64, height: f64) -> (u32, u32) {
    let scale = (f64::from(MAX_PNG_SIDE) / width.max(height).max(1.0)).min(1.0);
    let side = |value: f64| ((value * scale).round() as u32).max(1);
    (side(width), side(height))
}

/// The size at 96 dots an inch in a WMF's placement header; without one, 480×360.
fn wmf_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    if !bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
        return Ok((480, 360));
    }
    let word = |at: usize| bytes.get(at..at + 2).map(|b| i16::from_le_bytes([b[0], b[1]])).ok_or(PictureError::InvalidPng);
    let (left, top, right, bottom, inch) = (word(6)?, word(8)?, word(10)?, word(12)?, word(14)? as u16);
    if inch == 0 || left == right || top == bottom {
        return Err(PictureError::InvalidPng);
    }
    let side = |from: i16, to: i16| f64::from((i32::from(to) - i32::from(from)).unsigned_abs()) * 96.0 / f64::from(inch);
    Ok(shrunk(side(left, right), side(top, bottom)))
}

/// The size at 96 dots an inch of an EMF's frame (0.01 mm).
fn emf_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    let word = |at: usize| bytes.get(at..at + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(PictureError::InvalidPng);
    let (left, top, right, bottom) = (word(24)?, word(28)?, word(32)?, word(36)?);
    if right <= left || bottom <= top {
        return Err(PictureError::InvalidPng);
    }
    let side = |from: i32, to: i32| (f64::from(to) - f64::from(from)) * 96.0 / 2540.0;
    Ok(shrunk(side(left, right), side(top, bottom)))
}

/// NR-23 4차: the PNG the native preview layer paints for an embedded JPEG, BMP or TIFF.
/// It is the engine's own conversion, and its pixel size must match the picture header.
/// A PNG is not converted here; the caller shows its bytes as they are.
pub(in crate::rhwp) fn preview_png(extension: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    use ::rhwp::renderer::image_resolver::{bmp_bytes_to_png_bytes, cmyk_jpeg_bytes_to_png_bytes, tiff_bytes_to_png_bytes};
    let format = PictureImageFormat::of_bytes(bytes)
        .filter(|format| PictureImageFormat::of_extension(extension) == Some(*format))?;
    let size = format.natural_size()(bytes).ok()?;
    let png = match format {
        PictureImageFormat::Png => return None,
        // The engine's JPEG conversion decodes any JPEG to RGB, not only four-component ones.
        PictureImageFormat::Jpeg => cmyk_jpeg_bytes_to_png_bytes(bytes)?,
        PictureImageFormat::Bmp => bmp_bytes_to_png_bytes(bytes)?,
        PictureImageFormat::Tiff => tiff_bytes_to_png_bytes(bytes)?,
        PictureImageFormat::Gif => return super::super::svg_raster::picture_png("image/gif", bytes, size),
        PictureImageFormat::WebP => return super::super::svg_raster::picture_png("image/webp", bytes, size),
        PictureImageFormat::Svg => return super::super::svg_raster::picture_png("image/svg+xml", bytes, size),
        // Windows draws a metafile better than any conversion: the app gets its bytes as they are.
        PictureImageFormat::Wmf | PictureImageFormat::Emf => return Some(bytes.to_vec()),
    };
    let header = png.strip_prefix(b"\x89PNG\r\n\x1a\n")?.get(..16)?;
    let width = u32::from_be_bytes(header[8..12].try_into().ok()?);
    let height = u32::from_be_bytes(header[12..16].try_into().ok()?);
    (&header[..8] == b"\0\0\0\x0dIHDR" && (width, height) == size && png.len() <= MAX_PNG_BYTES).then_some(png)
}

fn checked_side(width: u32, height: u32) -> Result<(u32, u32), PictureError> {
    if width == 0 || height == 0 {
        return Err(PictureError::InvalidPng);
    }
    if width > MAX_PNG_SIDE || height > MAX_PNG_SIDE {
        return Err(PictureError::ImageLimit);
    }
    Ok((width, height))
}

/// The frame size of a baseline, extended or progressive Huffman JPEG. Lossless and
/// arithmetic-coded frames are refused because the engine's decoder does not paint them.
/// `InvalidPng` is the wrapper's malformed-image error for every format.
fn jpeg_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    let invalid = PictureError::InvalidPng;
    if bytes.len() > MAX_PNG_BYTES {
        return Err(PictureError::ImageLimit);
    }
    if !bytes.starts_with(&[0xFF, 0xD8]) || !bytes.ends_with(&[0xFF, 0xD9]) {
        return Err(invalid);
    }
    let mut at = 2;
    loop {
        if bytes.get(at) != Some(&0xFF) {
            return Err(invalid);
        }
        // A marker may be preceded by fill bytes.
        while bytes.get(at) == Some(&0xFF) {
            at += 1;
        }
        let marker = *bytes.get(at).ok_or(invalid)?;
        at += 1;
        match marker {
            0x01 | 0xD0..=0xD7 => continue,
            // A scan, an image end or a second start before any frame header.
            0x00 | 0xD8 | 0xD9 | 0xDA => return Err(invalid),
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes([*bytes.get(at).ok_or(invalid)?, *bytes.get(at + 1).ok_or(invalid)?]));
        let segment = bytes.get(at + 2..at + length.max(2)).filter(|_| length >= 2).ok_or(invalid)?;
        match marker {
            0xC0..=0xC2 => {
                let [_, h0, h1, w0, w1, ..] = segment else { return Err(invalid) };
                return checked_side(u32::from(u16::from_be_bytes([*w0, *w1])), u32::from(u16::from_be_bytes([*h0, *h1])));
            }
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return Err(PictureError::UnsupportedContent),
            _ => at += length,
        }
    }
}

/// The pixel size of an uncompressed, RLE or bit-field Windows bitmap.
fn bmp_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    let invalid = PictureError::InvalidPng;
    if bytes.len() > MAX_PNG_BYTES {
        return Err(PictureError::ImageLimit);
    }
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let declared = u32_at(2).ok_or(invalid)?;
    if !bytes.starts_with(b"BM") || (declared != 0 && declared as usize != bytes.len()) {
        return Err(invalid);
    }
    let pixels = u32_at(10).ok_or(invalid)? as usize;
    let header = u32_at(14).ok_or(invalid)?;
    let (width, height) = match header {
        12 => (u32::from(u16_at(18).ok_or(invalid)?), u32::from(u16_at(20).ok_or(invalid)?)),
        40 | 52 | 56 | 108 | 124 => {
            if u32_at(30).ok_or(invalid)? > 3 {
                return Err(PictureError::UnsupportedContent);
            }
            let width = u32_at(18).ok_or(invalid)? as i32;
            let height = u32_at(22).ok_or(invalid)? as i32;
            if width <= 0 || height == 0 || height == i32::MIN {
                return Err(invalid);
            }
            (width as u32, height.unsigned_abs())
        }
        _ => return Err(PictureError::UnsupportedContent),
    };
    if pixels < 14 + header as usize || pixels >= bytes.len() {
        return Err(invalid);
    }
    checked_side(width, height)
}

/// NR-23 4차: the pixel size of a TIFF from the width and length tags of its first image
/// directory. Each tag must hold one SHORT or LONG value.
fn tiff_size(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    let invalid = PictureError::InvalidPng;
    if bytes.len() > MAX_PNG_BYTES {
        return Err(PictureError::ImageLimit);
    }
    let little = match bytes.get(..4) {
        Some([0x49, 0x49, 0x2A, 0x00]) => true,
        Some([0x4D, 0x4D, 0x00, 0x2A]) => false,
        _ => return Err(invalid),
    };
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| {
        if little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) }
    });
    let u32_at = |at: usize| bytes.get(at..at + 4).map(|b| {
        let b = [b[0], b[1], b[2], b[3]];
        if little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }
    });
    let directory = u32_at(4).ok_or(invalid)? as usize;
    let entries = usize::from(u16_at(directory).ok_or(invalid)?);
    if directory < 8 || entries == 0 {
        return Err(invalid);
    }
    let (mut width, mut height) = (None, None);
    for index in 0..entries {
        let entry = directory + 2 + index * 12;
        let tag = u16_at(entry).ok_or(invalid)?;
        let kind = u16_at(entry + 2).ok_or(invalid)?;
        let count = u32_at(entry + 4).ok_or(invalid)?;
        let value = match (kind, count) {
            (3, 1) => u32::from(u16_at(entry + 8).ok_or(invalid)?),
            (4, 1) => u32_at(entry + 8).ok_or(invalid)?,
            _ => continue,
        };
        match tag {
            256 => width = Some(value),
            257 => height = Some(value),
            _ => {}
        }
    }
    checked_side(width.ok_or(invalid)?, height.ok_or(invalid)?)
}

impl EngineDocument {
    pub(crate) fn body_picture_image(&self, address: PictureAddress) -> Result<BodyPictureImage, PictureError> {
        let picture = body_picture(&self.core, address)?;
        if picture.image_attr.external_path.is_some() {
            return Err(PictureError::UnsupportedContent);
        }
        let asset = picture_asset(&self.core, picture.image_attr.bin_data_id).ok_or(PictureError::ImageLoadFailed)?;
        let bytes = asset.data.load_limited(MAX_PNG_BYTES).ok_or(PictureError::ImageLoadFailed)?;
        let format = PictureImageFormat::of_bytes(&bytes)
            .filter(|format| PictureImageFormat::of_extension(&asset.extension) == Some(*format))
            .ok_or(PictureError::UnsupportedContent)?;
        let (natural_width_px, natural_height_px) = format.natural_size()(&bytes)?;
        Ok(BodyPictureImage {
            width: PageLength(picture.common.width),
            height: PageLength(picture.common.height),
            natural_width_px,
            natural_height_px,
            inline: picture.common.treat_as_char,
            format,
            digest: bytes_digest(&bytes),
        })
    }

    /// Inserts a PNG, JPEG or BMP as an inline picture with the same checks as a PNG insertion.
    pub(crate) fn insert_inline_picture(
        &mut self, at: TextPosition, width: PageLength, height: PageLength, bytes: &[u8],
    ) -> Result<PictureAddress, PictureError> {
        if bytes.len() > MAX_PNG_BYTES {
            return Err(PictureError::ImageLimit);
        }
        let format = PictureImageFormat::of_bytes(bytes).ok_or(PictureError::InvalidPng)?;
        self.insert_inline_image(at, width, height, bytes, format.extension(), format.natural_size())
    }

    /// Resizes one inline picture of any supported format. A PNG keeps its preview check;
    /// another format must keep its picture box inside the body and its embedded bytes.
    pub(crate) fn resize_inline_picture(
        &mut self, address: PictureAddress, width: PageLength, height: PageLength,
    ) -> Result<(), PictureError> {
        let original = self.body_picture_image(address)?;
        if original.format == PictureImageFormat::Png {
            return self.resize_inline_png(address, width, height);
        }
        let BodyParagraph { section, paragraph } = address.anchor;
        let document = self.core.document();
        let source = &document.sections[section];
        let picture = body_picture(&self.core, address)?;
        if !original.inline || picture.caption.is_some() || picture.common.locked || picture.common.size_protect {
            return Err(PictureError::UnsupportedContent);
        }
        let area = PageAreas::from_page_def(&source.section_def.page_def).body_area;
        if width.0 == 0 || height.0 == 0 || width.0 > area.width() as u32 || height.0 > area.height() as u32 {
            return Err(PictureError::InvalidSize);
        }
        if (original.width, original.height) == (width, height) {
            return Ok(());
        }
        let mut expected = copy_section_model(source);
        if !raw_section_can_rebuild(source, &expected) {
            return Err(PictureError::UnsupportedContent);
        }
        let asset_id = picture.image_attr.bin_data_id;
        let image_dimensions = picture.img_dim;
        let original_control = expected.paragraphs[paragraph].controls[address.control].clone();
        let resources = document_resource_state(document);
        let neighbors = other_section_state(document, section);
        let props = format!(r#"{{"width":{},"height":{}}}"#, width.0, height.0);
        self.atomic_edit(|core| {
            core.set_picture_properties_native(section, paragraph, address.control, &props)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let resized = body_picture(core, address).map_err(|_| EditDocumentError::EditFailed)?;
            let same_bytes = picture_asset(core, resized.image_attr.bin_data_id)
                .and_then(|asset| asset.data.load_limited(MAX_PNG_BYTES))
                .is_some_and(|bytes| bytes_digest(&bytes) == original.digest);
            let document = core.document();
            let mut actual = copy_section_model(&document.sections[section]);
            let target = actual.paragraphs.get_mut(paragraph)
                .and_then(|parent| parent.controls.get_mut(address.control))
                .ok_or(EditDocumentError::EditFailed)?;
            *target = original_control;
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            let model_checks = [
                ("size", resized.common.width != width.0 || resized.common.height != height.0),
                ("asset", resized.image_attr.bin_data_id != asset_id || !same_bytes),
                ("image_dimensions", resized.img_dim != image_dimensions),
                ("section_model", section_model_digest(&expected) != section_model_digest(&actual)),
                ("resources", document_resource_state(document) != resources),
                ("other_sections", other_section_state(document, section) != neighbors),
            ];
            let failed: Vec<_> = model_checks.iter().filter(|(_, failed)| *failed).map(|(name, _)| *name).collect();
            let fits = if failed.is_empty() { fits_body_picture(core, address, (width, height), None) } else { Ok(false) };
            if fits != Ok(true) {
                trace_resize_rejection(&failed, &expected, &actual);
                return Err(fits.err().unwrap_or(EditDocumentError::EditFailed));
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PictureError::RecoveryFailed,
            _ => PictureError::UpdateFailed,
        })
    }
}

impl crate::Document {
    /// The format, size and byte digest of one embedded PNG, JPEG or BMP body picture.
    pub fn body_picture_image(&self, address: PictureAddress) -> Result<BodyPictureImage, PictureError> {
        self.inner.body_picture_image(address)
    }

    /// Inserts a PNG, JPEG or BMP as an inline picture at `at`.
    pub fn insert_inline_picture(
        &mut self, at: TextPosition, width: PageLength, height: PageLength, bytes: &[u8],
    ) -> Result<PictureAddress, PictureError> {
        self.inner.insert_inline_picture(at, width, height, bytes)
    }

    /// Resizes one inline PNG, JPEG or BMP picture, restoring the document on any failed check.
    pub fn resize_inline_picture(
        &mut self, address: PictureAddress, width: PageLength, height: PageLength,
    ) -> Result<(), PictureError> {
        self.inner.resize_inline_picture(address, width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    /// A bottom-up 24-bit bitmap whose rows are padded to four bytes.
    fn encode_bmp(width: u32, height: u32) -> Vec<u8> {
        let row = (width * 3).div_ceil(4) * 4;
        let pixels = row * height;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"BM");
        bytes.extend_from_slice(&(54 + pixels).to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&54u32.to_le_bytes());
        bytes.extend_from_slice(&40u32.to_le_bytes());
        bytes.extend_from_slice(&(width as i32).to_le_bytes());
        bytes.extend_from_slice(&(height as i32).to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&24u16.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&pixels.to_le_bytes());
        bytes.extend_from_slice(&[0; 16]);
        for y in 0..height {
            for x in 0..width {
                bytes.extend_from_slice(&[(x * 40) as u8, (y * 60) as u8, 200]);
            }
            bytes.resize(bytes.len() + (row - width * 3) as usize, 0);
        }
        bytes
    }

    fn jpeg_header(frame: u8) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        bytes.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        bytes.extend_from_slice(&[0xFF, frame, 0x00, 0x0B, 0x08, 0x00, 0x01, 0x00, 0x02, 0x01, 0x01, 0x11, 0x00]);
        bytes.extend_from_slice(&[0xFF, 0xD9]);
        bytes
    }

    #[test]
    fn picture_headers_measure_jpeg_and_bmp_and_refuse_other_bytes() {
        assert_eq!(jpeg_size(&jpeg_header(0xC0)), Ok((2, 1)));
        assert_eq!(jpeg_size(&jpeg_header(0xC2)), Ok((2, 1)));
        assert_eq!(jpeg_size(&jpeg_header(0xC3)), Err(PictureError::UnsupportedContent));
        let mut unterminated = jpeg_header(0xC0);
        unterminated.truncate(unterminated.len() - 2);
        assert_eq!(jpeg_size(&unterminated), Err(PictureError::InvalidPng));
        let scan_first = [0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9];
        assert_eq!(jpeg_size(&scan_first), Err(PictureError::InvalidPng));
        let fixture = include_bytes!("../../tests/fixtures/two-by-one.jpg");
        assert_eq!(jpeg_size(fixture), Ok((2, 1)));

        let bmp = encode_bmp(2, 1);
        assert_eq!(bmp_size(&bmp), Ok((2, 1)));
        let mut top_down = bmp.clone();
        top_down[22..26].copy_from_slice(&(-1i32).to_le_bytes());
        assert_eq!(bmp_size(&top_down), Ok((2, 1)));
        assert_eq!(bmp_size(&bmp[..40]), Err(PictureError::InvalidPng));
        let mut wide = bmp.clone();
        wide[18..22].copy_from_slice(&4097i32.to_le_bytes());
        assert_eq!(bmp_size(&wide), Err(PictureError::ImageLimit));

        let tiff = include_bytes!("../../tests/fixtures/two-by-one.tif");
        assert_eq!(PictureImageFormat::of_bytes(tiff), Some(PictureImageFormat::Tiff));
        assert_eq!(tiff_size(tiff), Ok((2, 1)));
        let mut big_endian = vec![0x4D, 0x4D, 0x00, 0x2A, 0, 0, 0, 8, 0, 2];
        big_endian.extend_from_slice(&[0x01, 0x00, 0, 3, 0, 0, 0, 1, 0, 5, 0, 0]);
        big_endian.extend_from_slice(&[0x01, 0x01, 0, 4, 0, 0, 0, 1, 0, 0, 0, 3]);
        assert_eq!(tiff_size(&big_endian), Ok((5, 3)));
        assert_eq!(tiff_size(&big_endian[..20]), Err(PictureError::InvalidPng));
        assert_eq!(PictureImageFormat::of_extension("TIFF"), Some(PictureImageFormat::Tiff));

        assert_eq!(PictureImageFormat::of_bytes(b"GIF89a\x02\0\x01\0"), Some(PictureImageFormat::Gif));
        assert_eq!(PictureImageFormat::of_extension("JPEG"), Some(PictureImageFormat::Jpeg));
    }

    #[test]
    fn jpeg_bmp_and_tiff_inline_pictures_insert_resize_and_reopen_in_both_formats() {
        let jpeg = include_bytes!("../../tests/fixtures/two-by-one.jpg").to_vec();
        let bmp = encode_bmp(2, 1);
        let tiff = include_bytes!("../../tests/fixtures/two-by-one.tif").to_vec();
        for (bytes, format) in [(jpeg, PictureImageFormat::Jpeg), (bmp, PictureImageFormat::Bmp), (tiff, PictureImageFormat::Tiff)] {
            let mut seed = new_document(NewDocument::default()).unwrap();
            seed.inner.core.insert_text_native(0, 0, 0, "앞뒤").unwrap();
            let at = TextPosition { paragraph: FIRST, byte: "앞".len() };
            let address = seed.insert_inline_picture(at, PageLength(1_800), PageLength(1_200), &bytes).unwrap();
            let image = seed.body_picture_image(address).unwrap();
            assert_eq!((image.format, image.natural_width_px, image.natural_height_px, image.inline), (format, 2, 1, true));
            assert_eq!(image.digest, bytes_digest(&bytes));
            assert_eq!(seed.body_png_picture(address), Err(PictureError::InvalidPng), "{format:?} is not a PNG");
            let layout = seed.layout(crate::PageRange(0..1)).unwrap();
            let [shown] = layout.pages[0].pictures.as_slice() else { panic!("{format:?}: the preview layer shows the picture") };
            assert_eq!((shown.address, shown.inline), (address, true), "{format:?}");
            assert_eq!(validate_static_png(&shown.png), Ok((2, 1)), "{format:?}: the engine conversion keeps the pixel grid");

            for document_format in FORMATS {
                let mut document = open_document(&seed.encode(document_format).unwrap()).unwrap();
                let address = document.pictures_in_paragraph(FIRST).unwrap()[0];
                assert_eq!(document.body_picture_image(address), Ok(image.clone()), "{format:?} {document_format:?}");
                let original = document.encode(document_format).unwrap();
                assert_eq!(document.resize_inline_picture(address, PageLength(0), image.height), Err(PictureError::InvalidSize));
                assert_eq!(document.encode(document_format).unwrap(), original);

                let (width, height) = (PageLength(2_250), PageLength(1_500));
                document.resize_inline_picture(address, width, height).unwrap();
                let reopened = open_document(&document.encode(document_format).unwrap()).unwrap();
                let resized = reopened.body_picture_image(address).unwrap();
                assert_eq!(resized, BodyPictureImage { width, height, ..image.clone() }, "{format:?} {document_format:?}");
                assert_eq!(reopened.paragraph_text(FIRST).unwrap(), "앞뒤");
            }
        }
    }
}
