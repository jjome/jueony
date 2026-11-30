//! N011: the image assets that a copied style's borders paint with.
//!
//! A border with an image fill names its picture by position in the
//! document's binary asset list. Before a style's resources are copied, this
//! module prepares a copy of the source resources: every image-filled border
//! that the style reaches is pointed at an asset planned in the target (an
//! identical existing asset is reused), and every other image-filled border is
//! pointed at position 0, which `copy_border` refuses. The planned assets are
//! installed with the style and compared byte for byte after a saved reopen.

use ::rhwp::model::bin_data::{
    BinData, BinDataBytes, BinDataCompression, BinDataContent, BinDataStatus, BinDataType,
};

use super::*;

/// The largest single image asset copied with a style.
const MAX_IMAGE_BYTES: usize = 32 << 20;

impl EngineDocument {
    /// Returns the source resources to copy `style` from, with image fills
    /// pointing at target positions, and plans the assets they need.
    pub(super) fn prepare_style_source(
        &self, source: &Self, style: u8, planned: &mut DocInfo, original: &mut OriginalCounts,
    ) -> Result<DocInfo, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let model = source.core.document();
        let target = self.core.document();
        let reached = reached_borders(&model.doc_info, style);
        let mut prepared = model.doc_info.clone();
        let mut positions = std::collections::HashMap::new();
        let mut next_storage = target.bin_data_content.iter().map(|asset| asset.id)
            .chain(planned.bin_data_list.iter().map(|record| record.storage_id))
            .max().unwrap_or(0);
        for (index, border) in prepared.border_fills.iter_mut().enumerate() {
            let Some(image) = border.fill.image.as_mut() else { continue };
            let id = u16::try_from(index + 1).map_err(|_| unsupported)?;
            if !reached.contains(&id) {
                image.bin_data_id = 0;
                continue;
            }
            let source_position = image.bin_data_id;
            let position = match positions.get(&source_position) {
                Some(&position) => position,
                None => {
                    let asset = source_position.checked_sub(1)
                        .and_then(|index| model.bin_data_content.get(usize::from(index)))
                        .ok_or(unsupported)?;
                    let record = model.doc_info.bin_data_list.iter()
                        .find(|record| record.storage_id == asset.id).ok_or(unsupported)?;
                    if record.data_type != BinDataType::Embedding || asset.extension.is_empty() {
                        return Err(unsupported);
                    }
                    let bytes = asset.data.load_limited_shared(MAX_IMAGE_BYTES).ok_or(unsupported)?;
                    let existing = target.bin_data_content.iter().position(|candidate| {
                        candidate.extension == asset.extension
                            && candidate.data.load_limited_shared(MAX_IMAGE_BYTES)
                                .is_some_and(|data| data.as_ref() == bytes.as_ref())
                    });
                    let position = match existing {
                        Some(index) => index + 1,
                        None => {
                            next_storage = next_storage.checked_add(1).ok_or(unsupported)?;
                            original.assets.push(BinDataContent {
                                id: next_storage,
                                data: BinDataBytes::from_shared(bytes),
                                extension: asset.extension.clone(),
                            });
                            planned.bin_data_list.push(BinData {
                                raw_data: None,
                                // Embedding, default compression, loaded.
                                attr: 0x0101,
                                data_type: BinDataType::Embedding,
                                compression: BinDataCompression::Default,
                                status: BinDataStatus::Success,
                                abs_path: None,
                                rel_path: None,
                                storage_id: next_storage,
                                extension: Some(asset.extension.clone()),
                            });
                            target.bin_data_content.len() + original.assets.len()
                        }
                    };
                    let position = u16::try_from(position).map_err(|_| unsupported)?;
                    positions.insert(source_position, position);
                    position
                }
            };
            image.bin_data_id = position;
            border.raw_data = None;
        }
        Ok(prepared)
    }
}

/// Border IDs (1-based) that a style's paragraph shape, character shape and
/// numbering or bullet heads reach.
fn reached_borders(info: &DocInfo, style: u8) -> std::collections::HashSet<u16> {
    let mut reached = std::collections::HashSet::new();
    let Some(declaration) = info.styles.get(usize::from(style)) else { return reached };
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
    reached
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
        let end = TextPosition { paragraph: BODY, byte: "그림 테두리".len() };
        seed.insert_inline_png(end, crate::PageLength(720), crate::PageLength(360), image).unwrap();
        let style = seed.create_body_character_style(TextRange { paragraph: BODY, bytes: 0.."그".len() }, "합성 그림 테두리").unwrap();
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
}
