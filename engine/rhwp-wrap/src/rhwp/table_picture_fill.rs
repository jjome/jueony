//! 표/셀 속성's 배경 그림 for a whole table: every cell shows one embedded PNG or JPEG picture,
//! placed by its 채우기 유형.
use ::rhwp::model::style::{Fill, FillType, ImageFill, ImageFillMode};

use super::preservation::doc_info_can_rebuild;
use super::{EngineDocument, body_table};
use crate::{DocumentFormat, EditDocumentError, TableAddress};

const MAX_PICTURE_BYTES: usize = 10 * 1024 * 1024;

/// Hangul's 채우기 유형 list, in its order.
pub(super) const MODES: [ImageFillMode; 15] = [
    ImageFillMode::TileAll, ImageFillMode::TileHorzTop, ImageFillMode::TileHorzBottom, ImageFillMode::TileVertLeft,
    ImageFillMode::TileVertRight, ImageFillMode::FitToSize, ImageFillMode::Center, ImageFillMode::CenterTop,
    ImageFillMode::CenterBottom, ImageFillMode::LeftCenter, ImageFillMode::LeftTop, ImageFillMode::LeftBottom,
    ImageFillMode::RightCenter, ImageFillMode::RightTop, ImageFillMode::RightBottom,
];

/// The file kind of a PNG or JPEG picture, as the engine names it.
pub(super) fn picture_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else {
        None
    }
}

impl EngineDocument {
    /// The picture every cell of a table shows: (채우기 유형 index, its bytes), or `None` when the
    /// cells have no picture.
    pub(crate) fn table_fill_picture(&self, address: TableAddress) -> Result<Option<(u8, Vec<u8>)>, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        let document = self.core.document();
        let mut shared: Option<(u16, ImageFillMode)> = None;
        for (index, cell) in table.cells.iter().enumerate() {
            let border = cell.border_fill_id.checked_sub(1).and_then(|id| document.doc_info.border_fills.get(usize::from(id)))
                .ok_or(UnsupportedContent)?;
            let picture = match (&border.fill.fill_type, &border.fill.image) {
                (FillType::Image, Some(image)) if border.fill.solid.is_none() && border.fill.gradient.is_none()
                    && image.brightness == 0 && image.contrast == 0 && image.effect == 0 =>
                {
                    Some((image.bin_data_id, image.fill_mode))
                }
                (FillType::Image, _) => return Err(UnsupportedContent),
                _ => None,
            };
            if index > 0 && picture != shared {
                return Err(UnsupportedContent);
            }
            shared = picture;
        }
        let Some((id, mode)) = shared else { return Ok(None) };
        // HWPX TOTAL is 크기에 맞추어, as HWP's 5.
        let mode = MODES.iter().position(|candidate| *candidate == mode)
            .or((mode == ImageFillMode::Total).then_some(5)).ok_or(UnsupportedContent)?;
        let asset = document.bin_data_content.get(usize::from(id.checked_sub(1).ok_or(UnsupportedContent)?)).ok_or(UnsupportedContent)?;
        let bytes = asset.data.load_limited(MAX_PICTURE_BYTES).ok_or(UnsupportedContent)?;
        picture_extension(&bytes).ok_or(UnsupportedContent)?;
        Ok(Some((mode as u8, bytes)))
    }

    /// Gives every cell of a table the picture `picture` (PNG or JPEG), or keeps the picture the
    /// cells already show when it is `None`, placed by 채우기 유형 `mode`. The picture and its
    /// placement survive HWP and HWPX saves. False when the cells already had it.
    pub(crate) fn set_table_fill_picture(&mut self, address: TableAddress, picture: Option<&[u8]>, mode: u8) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let fill_mode = *MODES.get(usize::from(mode)).ok_or(InvalidRange)?;
        let current = self.table_fill_picture(address).ok().flatten();
        let bytes = match picture {
            Some(bytes) => {
                if bytes.len() > MAX_PICTURE_BYTES {
                    return Err(InvalidRange);
                }
                bytes.to_vec()
            }
            None => current.as_ref().map(|(_, bytes)| bytes.clone()).ok_or(InvalidRange)?,
        };
        let extension = picture_extension(&bytes).ok_or(InvalidRange)?;
        if current.as_ref().is_some_and(|(shown, shown_bytes)| *shown == mode && *shown_bytes == bytes) {
            return Ok(false);
        }
        body_table(&self.core, address).ok_or(InvalidRange)?;
        if picture.is_some() && !doc_info_can_rebuild(self.core.document()) {
            return Err(UnsupportedContent);
        }
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            (candidate.table_fill_picture(address)? == Some((mode, bytes.clone()))).then_some(()).ok_or(EditFailed)
        };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let edited = (|| -> Result<(), EditDocumentError> {
            let id = match picture {
                Some(_) => {
                    let registered = self.core.register_page_background_image_native(&bytes, extension).map_err(|_| UnsupportedContent)?;
                    let response: serde_json::Value = serde_json::from_str(&registered).map_err(|_| EditFailed)?;
                    response["binDataId"].as_u64().and_then(|id| u16::try_from(id).ok()).filter(|id| *id != 0).ok_or(EditFailed)?
                }
                None => {
                    let table = body_table(&self.core, address).ok_or(InvalidRange)?;
                    let fills = &self.core.document().doc_info.border_fills;
                    let cell = table.cells.first().ok_or(UnsupportedContent)?;
                    let border = cell.border_fill_id.checked_sub(1).and_then(|id| fills.get(usize::from(id))).ok_or(UnsupportedContent)?;
                    border.fill.image.as_ref().ok_or(UnsupportedContent)?.bin_data_id
                }
            };
            let image = ImageFill { bin_data_id: id, fill_mode, brightness: 0, contrast: 0, effect: 0 };
            self.rework_table_cells(address, false, &|_, _, desired| {
                desired.fill = Fill { fill_type: FillType::Image, image: Some(image.clone()), ..Fill::default() };
            })?;
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        })();
        if edited.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        edited.map(|()| true)
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyParagraph, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition, new_document, open_document};

    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
        0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
        120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
        0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn a_picture_table_fill_survives_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        assert_eq!(doc.set_table_fill_picture(table, Some(b"not a picture"), 0), Err(EditDocumentError::InvalidRange));
        assert_eq!(doc.set_table_fill_picture(table, None, 0), Err(EditDocumentError::InvalidRange), "no picture to keep");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(copy.set_table_fill_picture(table, Some(PNG), 5), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.table_fill_picture(table), Ok(Some((5, PNG.to_vec()))), "{format:?}");
            assert_eq!(copy.set_table_fill_picture(table, None, 5), Ok(false));
            // Only the placement changes; the picture stays.
            assert_eq!(copy.set_table_fill_picture(table, None, 6), Ok(true), "{format:?}");
            assert_eq!(copy.table_fill_picture(table), Ok(Some((6, PNG.to_vec()))), "{format:?}");
            // 색 채우기 없음 takes the picture away.
            assert_eq!(copy.set_table_fill(table, None), Ok(true), "{format:?}");
            assert_eq!(copy.table_fill_picture(table), Ok(None), "{format:?}");
        }
    }
}
