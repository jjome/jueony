//! N011: the image assets that a copied style's borders and bullets paint with.
//!
//! A border with an image fill names its picture by position in the
//! document's binary asset list, and so does a picture bullet
//! (`Bullet::image_bin_id`); an HWPX one also keeps the reference
//! (`binaryItemIDRef="image{storage}"`) inside its stored bullet XML. Before a
//! style's resources are copied, this module prepares a copy of the source
//! resources: every picture the style reaches is planned in the target (an
//! identical existing asset is reused) and its reference is rewritten to the
//! target asset. Image-filled borders the style does not reach point at
//! position 0, which `copy_border` refuses; picture bullets that cannot be
//! rewritten get a negative image ID, which `plan_copied_bullet` refuses. The
//! planned assets are installed with the style and compared byte for byte
//! after a saved reopen.

use ::rhwp::model::bin_data::{
    BinData, BinDataBytes, BinDataCompression, BinDataContent, BinDataStatus, BinDataType,
};

use super::*;

/// The largest single image asset copied with a style.
const MAX_IMAGE_BYTES: usize = 32 << 20;

/// Plans target assets for source assets, once per source asset.
struct AssetPlanner<'a> {
    source: &'a ::rhwp::model::document::Document,
    target: &'a ::rhwp::model::document::Document,
    next_storage: u16,
    /// Source asset index to (target position, target storage ID).
    planned: std::collections::HashMap<usize, (u16, u16)>,
}

impl AssetPlanner<'_> {
    fn asset(
        &mut self, index: usize, info: &mut DocInfo, original: &mut OriginalCounts,
    ) -> Result<(u16, u16), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if let Some(&target) = self.planned.get(&index) {
            return Ok(target);
        }
        let asset = self.source.bin_data_content.get(index).ok_or(unsupported)?;
        let record = self.source.doc_info.bin_data_list.iter()
            .find(|record| record.storage_id == asset.id).ok_or(unsupported)?;
        if record.data_type != BinDataType::Embedding || asset.extension.is_empty() {
            return Err(unsupported);
        }
        let bytes = asset.data.load_limited_shared(MAX_IMAGE_BYTES).ok_or(unsupported)?;
        let existing = self.target.bin_data_content.iter().position(|candidate| {
            candidate.extension == asset.extension
                && candidate.data.load_limited_shared(MAX_IMAGE_BYTES)
                    .is_some_and(|data| data.as_ref() == bytes.as_ref())
        });
        let (position, storage) = match existing {
            Some(index) => (index + 1, self.target.bin_data_content[index].id),
            None => {
                self.next_storage = self.next_storage.checked_add(1).ok_or(unsupported)?;
                original.assets.push(BinDataContent {
                    id: self.next_storage,
                    data: BinDataBytes::from_shared(bytes),
                    extension: asset.extension.clone(),
                });
                info.bin_data_list.push(BinData {
                    raw_data: None,
                    // Embedding, default compression, loaded.
                    attr: 0x0101,
                    data_type: BinDataType::Embedding,
                    compression: BinDataCompression::Default,
                    status: BinDataStatus::Success,
                    abs_path: None,
                    rel_path: None,
                    storage_id: self.next_storage,
                    extension: Some(asset.extension.clone()),
                });
                (self.target.bin_data_content.len() + original.assets.len(), self.next_storage)
            }
        };
        let target = (u16::try_from(position).map_err(|_| unsupported)?, storage);
        self.planned.insert(index, target);
        Ok(target)
    }
}

impl EngineDocument {
    /// Returns the source resources to copy `style` from, with picture
    /// references pointing at target assets, and plans the assets they need.
    pub(super) fn prepare_style_source(
        &self, source: &Self, style: u8, planned: &mut DocInfo, original: &mut OriginalCounts,
    ) -> Result<DocInfo, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let model = source.core.document();
        let target = self.core.document();
        let (reached, reached_bullet) = reached_resources(&model.doc_info, style);
        let mut prepared = model.doc_info.clone();
        let mut planner = AssetPlanner {
            source: model,
            target,
            next_storage: target.bin_data_content.iter().map(|asset| asset.id)
                .chain(planned.bin_data_list.iter().map(|record| record.storage_id))
                .max().unwrap_or(0),
            planned: std::collections::HashMap::new(),
        };
        for (index, border) in prepared.border_fills.iter_mut().enumerate() {
            let Some(image) = border.fill.image.as_mut() else { continue };
            let id = u16::try_from(index + 1).map_err(|_| unsupported)?;
            if !reached.contains(&id) {
                image.bin_data_id = 0;
                continue;
            }
            let source_index = usize::from(image.bin_data_id.checked_sub(1).ok_or(unsupported)?);
            image.bin_data_id = planner.asset(source_index, planned, original)?.0;
            border.raw_data = None;
        }

        // An HWPX picture bullet keeps its image reference only in its stored
        // bullet XML, so only an HWPX to HWPX copy can carry it.
        let hwpx = source.opened_format == Some(crate::DocumentFormat::Hwpx)
            && self.opened_format == Some(crate::DocumentFormat::Hwpx);
        for (index, bullet) in prepared.bullets.iter_mut().enumerate() {
            if bullet.image_bullet == 0 {
                continue;
            }
            let id = u16::try_from(index + 1).map_err(|_| unsupported)?;
            let rewritten = (hwpx && reached_bullet == Some(id))
                .then(|| rewrite_bullet_image(bullet, &mut planner, planned, original))
                .transpose()?
                .flatten();
            match rewritten {
                Some((position, heads)) => {
                    bullet.image_bullet = 1;
                    bullet.set_image_bin_id(position);
                    bullet.raw_para_head = Some(heads);
                    bullet.raw_data = None;
                }
                None => bullet.image_bullet = -1,
            }
        }
        Ok(prepared)
    }
}

/// Plans the asset of an HWPX picture bullet and returns its target asset
/// position with the stored bullet XML pointing at it, or `None` when the
/// stored XML does not name exactly one picture. The bullet names its picture
/// by asset position (`Bullet::image_bin_id`, as the engine reads an HWPX
/// manifest), and the saved HWPX names the target asset `image{storage}`.
fn rewrite_bullet_image(
    bullet: &::rhwp::model::style::Bullet, planner: &mut AssetPlanner<'_>, planned: &mut DocInfo,
    original: &mut OriginalCounts,
) -> Result<Option<(u16, String)>, EditDocumentError> {
    let Some(heads) = bullet.raw_para_head.as_deref() else { return Ok(None) };
    const KEY: &str = "binaryItemIDRef=\"";
    let (Some(start), 1) = (heads.find(KEY).map(|at| at + KEY.len()), heads.matches(KEY).count()) else {
        return Ok(None);
    };
    let Some(length) = heads[start..].find('"') else { return Ok(None) };
    let Some(index) = usize::from(bullet.image_bin_id()).checked_sub(1)
        .filter(|index| *index < planner.source.bin_data_content.len()) else {
        return Ok(None);
    };
    let (position, storage) = planner.asset(index, planned, original)?;
    Ok(Some((position, format!("{}image{storage}{}", &heads[..start], &heads[start + length..]))))
}

/// Border IDs (1-based) that a style's paragraph shape, character shape and
/// numbering or bullet heads reach, and the bullet ID its paragraph shape uses.
fn reached_resources(info: &DocInfo, style: u8) -> (std::collections::HashSet<u16>, Option<u16>) {
    let mut reached = std::collections::HashSet::new();
    let mut bullet_id = None;
    let Some(declaration) = info.styles.get(usize::from(style)) else { return (reached, bullet_id) };
    let mut shapes = vec![u32::from(declaration.char_shape_id)];
    if declaration.style_type == 0 {
        if let Some(para) = info.para_shapes.get(usize::from(declaration.para_shape_id)) {
            reached.insert(para.border_fill_id);
            let list = usize::from(para.numbering_id).checked_sub(1);
            match para.head_type {
                HeadType::Number | HeadType::Outline => {
                    if let Some(numbering) = list.and_then(|index| info.numberings.get(index)) {
                        shapes.extend(numbering.heads.iter().map(|head| head.char_shape_id));
                    }
                }
                HeadType::Bullet => {
                    if let Some(bullet) = list.and_then(|index| info.bullets.get(index)) {
                        shapes.push(bullet.char_shape_id);
                        bullet_id = Some(para.numbering_id);
                    }
                }
                _ => {}
            }
        }
    }
    for shape in shapes {
        if let Some(chars) = usize::try_from(shape).ok().and_then(|index| info.char_shapes.get(index)) {
            reached.insert(chars.border_fill_id);
        }
    }
    (reached, bullet_id)
}

/// Whether every planned asset was saved at its position with the same bytes.
pub(super) fn assets_saved(
    saved: &::rhwp::model::document::Document, first: usize, assets: &[BinDataContent],
) -> bool {
    assets.iter().enumerate().all(|(offset, expected)| {
        saved.bin_data_content.get(first + offset).is_some_and(|actual| {
            actual.extension == expected.extension
                && actual.data.load_limited_shared(MAX_IMAGE_BYTES).zip(expected.data.load_limited_shared(MAX_IMAGE_BYTES))
                    .is_some_and(|(actual, expected)| actual.as_ref() == expected.as_ref())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewDocument, TextPosition, TextRange};

    const BODY: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[200, 30, 40, 255, 10, 120, 220, 255]).unwrap();
        writer.finish().unwrap();
        bytes
    }

    /// A character style whose border paints with an embedded PNG, in a
    /// document seeded through HWPX so the style ports accept it.
    fn image_border_source(format: DocumentFormat, image: &[u8]) -> (crate::Document, u8) {
        let mut seed = crate::new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "그림 테두리").unwrap();
        let seed = crate::open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let mut seed = crate::open_document(&seed.encode(format).unwrap()).unwrap();
        // A paragraph that holds a picture is not plain text, so the style is
        // made from the text before the picture goes in.
        let style = seed.create_body_character_style(TextRange { paragraph: BODY, bytes: 0.."그".len() }, "합성 그림 테두리").unwrap();
        let end = TextPosition { paragraph: BODY, byte: "그림 테두리".len() };
        seed.insert_inline_png(end, crate::PageLength(720), crate::PageLength(360), image).unwrap();
        let model = seed.inner.core.document_mut();
        let position = u16::try_from(model.bin_data_content.len()).unwrap();
        let info = &mut model.doc_info;
        info.border_fills.push(BorderFill {
            fill: Fill {
                fill_type: FillType::Image,
                image: Some(::rhwp::model::style::ImageFill { bin_data_id: position, ..Default::default() }),
                ..Fill::default()
            },
            ..BorderFill::default()
        });
        let border = u16::try_from(info.border_fills.len()).unwrap();
        let declared = usize::from(info.styles[usize::from(style)].char_shape_id);
        let mut shape = info.char_shapes[declared].clone();
        shape.raw_data = None;
        shape.border_fill_id = border;
        info.char_shapes.push(shape);
        info.styles[usize::from(style)].char_shape_id = u16::try_from(info.char_shapes.len() - 1).unwrap();
        info.styles[usize::from(style)].raw_data = None;
        info.raw_stream_dirty = true;
        (crate::open_document(&seed.encode(format).unwrap()).unwrap(), style)
    }

    #[test]
    fn n011_image_filled_border_copies_its_picture_asset_in_four_transfers() {
        let image = png();
        for from in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (source, style) = image_border_source(from, &image);
            for to in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let fresh = crate::new_document(NewDocument::default()).unwrap();
                let blank = crate::open_document(&fresh.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
                let mut target = crate::open_document(&blank.encode(to).unwrap()).unwrap();
                let before = target.encode(to).unwrap();
                let assets = target.inner.core.document().bin_data_content.len();
                let checkpoint = target.checkpoint().unwrap();
                let copied = target.import_character_style_with_resources(&source, style, "복사한 그림 테두리")
                    .unwrap_or_else(|error| panic!("{from:?} -> {to:?}: {error:?}"));
                let reopened = crate::open_document(&target.encode(to).unwrap()).unwrap();
                let model = reopened.inner.core.document();
                assert_eq!(model.bin_data_content.len(), assets + 1, "{from:?} -> {to:?}");
                let shape = &model.doc_info.char_shapes[usize::from(model.doc_info.styles[usize::from(copied)].char_shape_id)];
                let border = &model.doc_info.border_fills[usize::from(shape.border_fill_id) - 1];
                let position = border.fill.image.as_ref().map(|image| image.bin_data_id).unwrap();
                let asset = &model.bin_data_content[usize::from(position) - 1];
                assert_eq!(asset.data.load_shared().as_ref(), image.as_slice());
                // A second copy reuses the same asset and border.
                assert!(target.import_character_style_with_resources(&source, style, "다시 복사한 그림 테두리").is_ok());
                assert_eq!(target.inner.core.document().bin_data_content.len(), assets + 1);
                target.restore_checkpoint(&checkpoint).unwrap();
                assert!(target.encode(to).unwrap() == before, "{from:?} -> {to:?}");
            }
        }
    }

    #[test]
    fn n011_hwpx_picture_bullet_copies_its_picture_and_rewrites_its_references() {
        use ::rhwp::model::style::Bullet;
        let image = png();
        let fresh = crate::new_document(NewDocument::default()).unwrap();
        let blank = crate::open_document(&fresh.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let mut seed = crate::open_document(&blank.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "그림 글머리").unwrap();
        let end = TextPosition { paragraph: BODY, byte: "그림 글머리".len() };
        seed.insert_inline_png(end, crate::PageLength(720), crate::PageLength(360), &image).unwrap();
        let style = seed.create_paragraph_style(0, "합성 그림 글머리표").unwrap();
        let model = seed.inner.core.document_mut();
        let storage = model.bin_data_content.last().unwrap().id;
        let position = u16::try_from(model.bin_data_content.len()).unwrap();
        // The stored bullet XML is the only place an HWPX picture bullet keeps its image.
        let namespaces = model.doc_info.numberings.iter().find_map(|numbering| numbering.raw_para_heads_namespaces.clone());
        let heads = format!(
            "<hh:img binaryItemIDRef=\"image{storage}\" bright=\"0\" contrast=\"0\" effect=\"REAL_PIC\" alpha=\"0\"/>\
             <hh:paraHead level=\"0\" align=\"LEFT\" useInstWidth=\"0\" autoIndent=\"1\" widthAdjust=\"0\" \
             textOffsetType=\"PERCENT\" textOffset=\"50\" numFormat=\"DIGIT\" charPrIDRef=\"4294967295\" checkable=\"0\"/>"
        );
        let info = &mut model.doc_info;
        let mut picture_bullet = Bullet {
            bullet_char: '●', image_bullet: 1, char_shape_id: u32::MAX, attr: 1 << 3,
            text_distance: 50, raw_para_head: Some(heads), raw_para_head_namespaces: namespaces, ..Bullet::default()
        };
        picture_bullet.set_image_bin_id(position);
        info.bullets.push(picture_bullet);
        info.bullet_count = info.bullets.len() as u32;
        let bullet = u16::try_from(info.bullets.len()).unwrap();
        let mut shape = info.para_shapes[usize::from(info.styles[usize::from(style)].para_shape_id)].clone();
        shape.raw_data = None;
        shape.head_type = HeadType::Bullet;
        shape.numbering_id = bullet;
        shape.para_level = 0;
        info.para_shapes.push(shape);
        info.styles[usize::from(style)].para_shape_id = u16::try_from(info.para_shapes.len() - 1).unwrap();
        info.styles[usize::from(style)].raw_data = None;
        info.raw_stream_dirty = true;
        let source = crate::open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let reopened_bullet = &source.inner.core.document().doc_info.bullets[usize::from(bullet) - 1];
        assert_eq!((reopened_bullet.image_bullet, reopened_bullet.image_bin_id()), (1, position));

        let mut target = crate::open_document(&blank.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let before = target.encode(DocumentFormat::Hwpx).unwrap();
        let assets = target.inner.core.document().bin_data_content.len();
        let checkpoint = target.checkpoint().unwrap();
        let copied = target.import_paragraph_style_with_resources(&source, style, "복사한 그림 글머리표")
            .unwrap_or_else(|error| panic!("{error:?}"));
        let reopened = crate::open_document(&target.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let model = reopened.inner.core.document();
        assert_eq!(model.bin_data_content.len(), assets + 1);
        let added = model.bin_data_content.last().unwrap();
        assert_eq!(added.data.load_shared().as_ref(), image.as_slice());
        let shape = &model.doc_info.para_shapes[usize::from(style_shapes(&model.doc_info, copied).unwrap().0)];
        assert!(shape.head_type == HeadType::Bullet);
        let saved = &model.doc_info.bullets[usize::from(shape.numbering_id) - 1];
        assert_eq!((saved.image_bullet, saved.image_bin_id()), (1, u16::try_from(model.bin_data_content.len()).unwrap()));
        assert!(saved.raw_para_head.as_deref().unwrap().contains(&format!("binaryItemIDRef=\"image{}\"", added.id)));
        target.restore_checkpoint(&checkpoint).unwrap();
        assert!(target.encode(DocumentFormat::Hwpx).unwrap() == before);

        // HWP keeps no stored bullet XML, and the meaning of its image fields
        // is not settled, so HWP picture bullets stay refused.
        let hwp_source = crate::open_document(&source.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let mut hwp_target = crate::open_document(&blank.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let before = hwp_target.encode(DocumentFormat::Hwp).unwrap();
        assert_eq!(
            hwp_target.import_paragraph_style_with_resources(&hwp_source, style, "거절"),
            Err(EditDocumentError::UnsupportedContent),
        );
        assert!(hwp_target.encode(DocumentFormat::Hwp).unwrap() == before);
    }
}
