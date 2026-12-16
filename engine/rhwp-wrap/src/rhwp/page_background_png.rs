use ::rhwp::model::{
    bin_data::BinDataType,
    control::Control,
    raw_provenance::record_digest,
    style::{Fill, FillType, ImageFill, ImageFillMode},
};
use sha2::{Digest, Sha256};

use super::page_background::update_background_slots;
use super::page_setup::matches_updated_section;
use super::pictures::validate_static_png;
use super::preservation::{
    copy_section_model, doc_info_can_rebuild, document_resource_state, document_resource_state_with_doc_info,
    other_section_state, raw_section_can_rebuild, resource_state_without_new_asset,
};
use super::{supports_plain_body_edit, EngineDocument};
use crate::{DocumentFormat, EditDocumentError, PageSetupError};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_SIDE: u32 = 512;

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn is_rgb_png(bytes: &[u8]) -> bool {
    // These are IHDR bit depth and color type. Only flat RGB is supported.
    let dimension = |offset| bytes.get(offset..offset + 4)
        .and_then(|value| <[u8; 4]>::try_from(value).ok()).map(u32::from_be_bytes);
    bytes.len() <= MAX_BYTES && bytes.get(24..26) == Some(&[8, 2])
        && [16, 20].into_iter().all(|offset| dimension(offset).is_some_and(|n| (1..=MAX_SIDE).contains(&n)))
        && validate_static_png(bytes).is_ok_and(|(w, h)| w <= MAX_SIDE && h <= MAX_SIDE)
}

/// The largest page picture the preview decodes, and the most tiles it repeats.
const MAX_PICTURE_BYTES: usize = 16 * 1024 * 1024;
const MAX_DECODED_BYTES: usize = 4096 * 4096 * 4;
const MAX_TILES: usize = 128;

/// One value of a picture through 밝기 `bright` and 대비 `contrast` (both -100..=100) as Hangul
/// 2024 draws a page picture (measured 12-17 from its page images): 대비 scales around 128 by
/// `(100 + c) / 100` when lowering and `100 / (100 - c)` when raising, and 밝기 adds `b`% of
/// 255 times the mean of 1 and that scale — the halfway point of adding it before and after.
pub(crate) fn tone_value(value: f64, bright: i8, contrast: i8) -> f64 {
    let contrast = f64::from(contrast.clamp(-100, 100));
    let scale = if contrast >= 0.0 { 100.0 / (100.0 - contrast).max(1.0) } else { (100.0 + contrast) / 100.0 };
    let shift = f64::from(bright.clamp(-100, 100)) / 100.0 * 255.0 * (1.0 + scale) / 2.0;
    ((value - 128.0) * scale + 128.0 + shift).clamp(0.0, 255.0)
}

/// `png` with 그림 효과 (`effect` 1 회색조, 2 흑백), 밝기 and 대비 as Hangul 2024 draws them: grey
/// (0.299 R + 0.587 G + 0.114 B) first, then the tone, and 흑백 splits at 128. A plain picture
/// comes back unchanged.
pub(crate) fn toned_picture(png: Vec<u8>, effect: u8, bright: i8, contrast: i8) -> Option<Vec<u8>> {
    use std::io::Cursor;
    if effect == 0 && bright == 0 && contrast == 0 {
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
    let mut toned = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(f64::from);
        let rgb = if effect == 0 {
            [r, g, b].map(|value| tone_value(value, bright, contrast))
        } else {
            let grey = tone_value(0.299 * r + 0.587 * g + 0.114 * b, bright, contrast);
            [if effect == 2 { if grey < 128.0 { 0.0 } else { 255.0 } } else { grey }; 3]
        };
        toned.extend(rgb.map(|value| value.round() as u8));
        toned.push(pixel[3]);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&toned).ok()?;
    Some(out)
}

/// Where a `width` x `height` picture goes in the fill area `clip` for its 채우기 유형, as Hangul
/// 2024 places it: 크기에 맞추어 fills the area, the nine placements put it at its own size at
/// that corner, edge or middle, and the 바둑판식 modes repeat it from the area's top left (or
/// along one edge). At most `MAX_TILES` places.
pub(crate) fn picture_places(mode: ImageFillMode, clip: crate::Rect, width: f64, height: f64) -> Vec<crate::Rect> {
    use ImageFillMode as M;
    if width <= 0.0 || height <= 0.0 || clip.width <= 0.0 || clip.height <= 0.0 {
        return Vec::new();
    }
    let at = |x: f64, y: f64| crate::Rect { x, y, width, height };
    let (left, top) = (clip.x, clip.y);
    let (middle_x, middle_y) = (clip.x + (clip.width - width) / 2.0, clip.y + (clip.height - height) / 2.0);
    let (right, bottom) = (clip.x + clip.width - width, clip.y + clip.height - height);
    let columns = |y: f64| (0..).map(move |i| f64::from(i)).take_while(move |i| i * width < clip.width).map(move |i| at(left + i * width, y));
    let rows = |x: f64| (0..).map(move |i| f64::from(i)).take_while(move |i| i * height < clip.height).map(move |i| at(x, top + i * height));
    let places: Vec<crate::Rect> = match mode {
        M::FitToSize | M::Total => vec![clip],
        M::Zoom => {
            let scale = (clip.width / width).min(clip.height / height);
            let (w, h) = (width * scale, height * scale);
            vec![crate::Rect { x: clip.x + (clip.width - w) / 2.0, y: clip.y + (clip.height - h) / 2.0, width: w, height: h }]
        }
        M::Center => vec![at(middle_x, middle_y)],
        M::CenterTop => vec![at(middle_x, top)],
        M::CenterBottom => vec![at(middle_x, bottom)],
        M::LeftCenter => vec![at(left, middle_y)],
        M::LeftTop => vec![at(left, top)],
        M::LeftBottom => vec![at(left, bottom)],
        M::RightCenter => vec![at(right, middle_y)],
        M::RightTop => vec![at(right, top)],
        M::RightBottom => vec![at(right, bottom)],
        M::TileHorzTop => columns(top).take(MAX_TILES).collect(),
        M::TileHorzBottom => columns(bottom).take(MAX_TILES).collect(),
        M::TileVertLeft => rows(left).take(MAX_TILES).collect(),
        M::TileVertRight => rows(right).take(MAX_TILES).collect(),
        M::TileAll => rows(left).flat_map(|row| columns(row.y)).take(MAX_TILES).collect(),
        M::None => Vec::new(),
    };
    places
}

impl EngineDocument {
    /// The 쪽 테두리/배경 picture of a page as the native preview paints it: as PNG with its 그림
    /// 효과, 밝기 and 대비 applied, placed by its 채우기 유형 in the fill area, over the colour or
    /// gradation set beside it (the preview paints those first).
    pub(super) fn project_png_background(
        &self, _page: u32, root: &::rhwp::renderer::render_tree::RenderNode,
    ) -> Option<crate::PagePngBackground> {
        use ::rhwp::renderer::render_tree::RenderNodeType;
        let (node, image) = root.children.iter().find_map(|node| {
            let RenderNodeType::PageBackground(background) = &node.node_type else { return None };
            Some((node, background.image.as_ref()?))
        })?;
        if image.data.len() > MAX_PICTURE_BYTES {
            return None;
        }
        let png = if image.data.starts_with(b"\x89PNG\r\n\x1a\n") {
            image.data.clone()
        } else {
            let extension = match image.data.get(..4)? {
                [0xFF, 0xD8, 0xFF, _] => "jpg",
                [b'B', b'M', _, _] => "bmp",
                b"II*\x00" | b"MM\x00*" => "tif",
                _ => return None,
            };
            super::pictures::preview_png(extension, &image.data)?
        };
        let (bright, contrast) = image.display_brightness_contrast();
        let effect = match image.effect {
            ::rhwp::model::image::ImageEffect::GrayScale => 1,
            ::rhwp::model::image::ImageEffect::BlackWhite => 2,
            _ => 0,
        };
        let png = toned_picture(png, effect, bright, contrast)?;
        let size = |offset: usize| Some(f64::from(u32::from_be_bytes(png.get(offset..offset + 4)?.try_into().ok()?)));
        let (width, height) = (size(16)?, size(20)?);
        let clip = super::page_rect(node.bbox);
        let mut places = picture_places(image.fill_mode, clip, width, height).into_iter();
        let bounds = places.next()?;
        Some(crate::PagePngBackground { bounds, clip, png, repeats: places.collect() })
    }
    pub(crate) fn section_png_background_sha256(&self, index: usize) -> Result<Option<[u8; 32]>, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        let doc = self.core.document();
        let section = doc.sections.get(index).ok_or(PageSetupError::SectionNotFound)?;
        let def = &section.section_def;
        let Some(id) = def.page_border_fill.border_fill_id.checked_sub(1) else { return Ok(None) };
        let fill = &doc.doc_info.border_fills.get(usize::from(id)).ok_or(unsupported)?.fill;
        let Some(image) = &fill.image else { return Ok(None) };
        if !def.first_page_fill || def.hide_fill || def.extra_page_border_fills.len() > 2
            || fill.fill_type != FillType::Image || fill.solid.is_some() || fill.gradient.is_some() || fill.alpha != 0
            || image.fill_mode != ImageFillMode::Center || image.brightness != 0 || image.contrast != 0 || image.effect != 0
        {
            return Err(unsupported);
        }
        let id = image.bin_data_id;
        let position = usize::from(id.checked_sub(1).ok_or(unsupported)?);
        let metadata = doc.doc_info.bin_data_list.get(position).ok_or(unsupported)?;
        let asset = doc.bin_data_content.get(position).ok_or(unsupported)?;
        if metadata.data_type != BinDataType::Embedding || metadata.storage_id != id || asset.id != id
            || metadata.rel_path.is_some() || metadata.abs_path.is_some()
            || metadata.extension.as_deref() != Some("png") || asset.extension != "png"
        {
            return Err(unsupported);
        }
        let bytes = asset.data.load_limited(MAX_BYTES).ok_or(unsupported)?;
        if !is_rgb_png(&bytes) {
            return Err(unsupported);
        }
        for slot in &def.extra_page_border_fills {
            let row = slot.border_fill_id.checked_sub(1).and_then(|id| doc.doc_info.border_fills.get(usize::from(id)))
                .ok_or(unsupported)?;
            if row.fill != *fill {
                return Err(unsupported);
            }
        }
        let native = self.core.get_page_background_image_bytes_native(index, "both").map_err(|_| unsupported)?;
        if native != bytes {
            return Err(unsupported);
        }
        Ok(Some(sha256(&bytes)))
    }

    pub(crate) fn set_section_png_background(
        &mut self, index: usize, bytes: &[u8], expected_sha: [u8; 32],
    ) -> Result<bool, PageSetupError> {
        let unsupported = PageSetupError::UnsupportedContent;
        if !is_rgb_png(bytes) || sha256(bytes) != expected_sha {
            return Err(unsupported);
        }
        if self.section_png_background_sha256(index)? == Some(expected_sha) {
            return Ok(false);
        }
        if self.section_solid_background(index)?.is_some() {
            return Err(unsupported);
        }
        let document = self.core.document();
        let original = &document.sections[index];
        let def = &original.section_def;
        if def.hide_fill || def.text_direction != 0 || !def.master_pages.is_empty() || !def.extra_child_records.is_empty()
            || !original.paragraphs.iter().all(supports_plain_body_edit)
            || original.paragraphs.iter().flat_map(|p| &p.controls).any(|c| {
                matches!(c, Control::ColumnDef(columns) if columns.column_count != 1)
            })
        {
            return Err(unsupported);
        }
        let mut expected = copy_section_model(original);
        if !raw_section_can_rebuild(original, &expected) || !doc_info_can_rebuild(document) {
            return Err(unsupported);
        }
        let mut owners = expected.paragraphs.iter().enumerate().flat_map(|(paragraph, p)| {
            p.controls.iter().filter_map(move |control| match control {
                Control::SectionDef(owner) => Some((paragraph, owner)),
                _ => None,
            })
        });
        let Some((0, owner)) = owners.next() else { return Err(unsupported) };
        if owners.next().is_some() || record_digest(owner.as_ref()) != record_digest(def) {
            return Err(unsupported);
        }
        let neighbors = other_section_state(document, index);
        let original_resources = document_resource_state(document);
        let original_format = self.opened_format;
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let registered = core.register_page_background_image_native(bytes, "png").map_err(|_| failed)?;
            let response: serde_json::Value = serde_json::from_str(&registered).map_err(|_| failed)?;
            let id = response["binDataId"].as_u64().and_then(|id| u16::try_from(id).ok())
                .filter(|id| *id != 0).ok_or(failed)?;
            let document = core.document();
            if resource_state_without_new_asset(document).as_ref() != Some(&original_resources) {
                return Err(failed);
            }
            let mut info = document.doc_info.clone();
            update_background_slots(&mut expected.section_def, &mut info, None, |_| Ok(Fill {
                fill_type: FillType::Image,
                image: Some(ImageFill { bin_data_id: id, fill_mode: ImageFillMode::Center, brightness: 0, contrast: 0, effect: 0 }),
                ..Fill::default()
            })).map_err(|_| failed)?;
            expected.section_def.first_page_fill = true;
            expected.section_def.flags |= 0x0200;
            let owner = expected.paragraphs[0].controls.iter_mut().find_map(|control| match control {
                Control::SectionDef(owner) => Some(owner),
                _ => None,
            }).ok_or(failed)?;
            **owner = expected.section_def.clone();
            info.raw_stream_dirty = true;
            let resources = document_resource_state_with_doc_info(document, &info);
            let mut updated = document.clone();
            updated.doc_info = info;
            let section = &mut updated.sections[index];
            section.section_def = expected.section_def.clone();
            section.paragraphs.clone_from(&expected.paragraphs);
            section.raw_stream = None;
            core.set_document(updated);

            let actual = core.document();
            if !matches_updated_section(expected, &actual.sections[index], false)
                || other_section_state(actual, index) != neighbors || document_resource_state(actual) != resources
                || core.get_page_background_image_bytes_native(index, "both").ok().as_deref() != Some(bytes)
            {
                return Err(failed);
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                if original_format.is_some_and(|source| source != format) {
                    continue;
                }
                let saved = match format {
                    DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                    DocumentFormat::Hwpx => core.export_hwpx_native_with_report(),
                }.map_err(|_| failed)?;
                if !saved.content_loss().is_empty() {
                    return Err(failed);
                }
                let reopened = EngineDocument::open(&saved.into_bytes()).map_err(|_| failed)?;
                if reopened.section_png_background_sha256(index).map_err(|_| failed)? != Some(expected_sha) {
                    return Err(failed);
                }
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PageSetupError::RecoveryFailed,
            _ => PageSetupError::UpdateFailed,
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::renderer::render_tree::RenderNodeType;
    use crate::{NewDocument, PageLength};

    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
        0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
        120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
        0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn first_page_png_digest_and_actual_render_reopen_in_both_formats() {
        let mut fixture = EngineDocument::create(NewDocument::default()).unwrap();
        fixture.core.insert_text_native(0, 0, 0, "앞뒤").unwrap();
        fixture.core.insert_page_break_native(0, 0, 1).unwrap();
        fixture.core.insert_section_break_native(0, 1, 1).unwrap();
        fixture.core.insert_text_native(1, 0, 0, "다음 구역").unwrap();
        let digest = sha256(PNG);
        let png_at = |doc: &EngineDocument, page| {
            doc.core.build_page_render_tree(page).unwrap().root.children.iter().find_map(|node| {
                let RenderNodeType::PageBackground(background) = &node.node_type else { return None };
                let image = background.image.as_ref()?;
                assert_eq!(image.fill_mode, ImageFillMode::Center);
                Some(sha256(&image.data))
            })
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = EngineDocument::open(&fixture.encode(format).unwrap()).unwrap();
            let stable = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let neighbor = doc.core.render_page_svg_native(2).unwrap();
            assert_eq!(doc.set_section_png_background(0, PNG, [0; 32]), Err(PageSetupError::UnsupportedContent));
            assert_eq!(doc.set_section_png_background(0, b"https://invalid.test/image.png", digest), Err(PageSetupError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), stable);
            assert_eq!(doc.set_section_png_background(0, PNG, digest), Ok(true), "{format:?}");
            assert_eq!(doc.set_section_png_background(0, PNG, digest), Ok(false), "{format:?}");
            let edited = doc.encode(format).unwrap();
            let mut after = EngineDocument::open(&edited).unwrap();
            assert_eq!(after.section_png_background_sha256(0), Ok(Some(digest)));
            assert_eq!(after.section_png_background_sha256(1), Ok(None));
            assert_eq!(png_at(&after, 0), Some(digest));
            assert_eq!(png_at(&after, 1), None);
            assert_eq!(png_at(&after, 2), None);
            assert!(after.core.render_page_svg_native(0).unwrap().contains("data:image/png"));
            assert_eq!(after.core.render_page_svg_native(2).unwrap(), neighbor);
            assert_eq!(after.set_section_solid_background(0, Some([99, 103, 120])), Err(PageSetupError::UnsupportedContent));
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), stable);
            assert_eq!(png_at(&doc, 0), None);
            doc.set_section_columns(0, 2, PageLength(1200)).unwrap();
            let complex = doc.encode(format).unwrap();
            assert_eq!(doc.set_section_png_background(0, PNG, digest), Err(PageSetupError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), complex);
        }
    }
}
