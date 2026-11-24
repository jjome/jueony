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

impl EngineDocument {
    pub(super) fn project_png_background(
        &self, page: u32, root: &::rhwp::renderer::render_tree::RenderNode,
    ) -> Option<crate::PagePngBackground> {
        use ::rhwp::renderer::render_tree::RenderNodeType;
        let (node, image) = root.children.iter().find_map(|node| {
            let RenderNodeType::PageBackground(background) = &node.node_type else { return None };
            Some((node, background.image.as_ref()?))
        })?;
        if image.data.len() > MAX_BYTES || image.fill_mode != ImageFillMode::Center {
            return None;
        }
        let info: serde_json::Value = serde_json::from_str(&self.core.get_page_info_native(page).ok()?).ok()?;
        let section = usize::try_from(info["sectionIndex"].as_u64()?).ok()?;
        if self.section_png_background_sha256(section).ok().flatten()? != sha256(&image.data) {
            return None;
        }
        let rgba = |slice: &[u8]| Some(f64::from(u32::from_be_bytes(slice.try_into().ok()?)));
        let width = rgba(image.data.get(16..20)?)?;
        let height = rgba(image.data.get(20..24)?)?;
        let clip = super::page_rect(node.bbox);
        let bounds = crate::Rect {
            x: clip.x + (clip.width - width) / 2.0,
            y: clip.y + (clip.height - height) / 2.0,
            width, height,
        };
        Some(crate::PagePngBackground { bounds, clip, png: image.data.clone() })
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
