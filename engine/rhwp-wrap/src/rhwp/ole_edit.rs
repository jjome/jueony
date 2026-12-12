//! OLE 개체 고치기: an OLE object already in the body takes back its storage after its program
//! changed it (with a fresh picture), a new size (개체 속성), or 아이콘으로 표시.
//!
//! HWP keeps the display in the OLE record's property, as Hangul 2024 writes it: the draw aspect
//! in bits 0–7 (1 content, 4 icon) and the object kind in bits 16–21 (1 embedded). The engine
//! reads only the size and binary item from that record, so the record is written here whole and
//! the aspect is read back from it when a file opens. HWPX keeps it as `drawAspect`.
use ::rhwp::model::bin_data::BinDataBytes;
use ::rhwp::model::control::Control;
use ::rhwp::model::shape::{OleDrawingAspect, OleShape, ShapeObject};

use super::{DocumentCore, EngineDocument};
use crate::{BodyObjectAddress, DocumentFormat, EditDocumentError, PageLength};

const CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const MAX_OLE_BYTES: usize = 32 * 1024 * 1024;
/// DVASPECT_ICON in the record's low byte.
const ICON_ASPECT: u32 = 4;
/// Object kind 1, embedded, in bits 16–21.
const EMBEDDED_KIND: u32 = 1 << 16;

/// The draw aspect an HWP OLE record carries, from its property word.
pub(super) fn record_shows_icon(ole: &OleShape) -> bool {
    ole.drawing_aspect == OleDrawingAspect::Icon
        || ole.raw_tag_data.get(..4).is_some_and(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]) & 0xFF == ICON_ASPECT)
}

/// HWP's OLE record as Hangul writes it: property, extent, binary item (u16), border colour,
/// width and kind (none), instance id.
fn hangul_ole_record(ole: &OleShape) -> Vec<u8> {
    let aspect: u32 = match ole.drawing_aspect {
        OleDrawingAspect::Content => 1,
        OleDrawingAspect::Thumbnail => 2,
        OleDrawingAspect::Icon => ICON_ASPECT,
        OleDrawingAspect::DocPrint => 8,
    };
    let mut record = Vec::with_capacity(30);
    record.extend_from_slice(&(aspect | EMBEDDED_KIND).to_le_bytes());
    record.extend_from_slice(&ole.extent_x.to_le_bytes());
    record.extend_from_slice(&ole.extent_y.to_le_bytes());
    record.extend_from_slice(&u16::try_from(ole.bin_data_id).unwrap_or(0).to_le_bytes());
    record.extend_from_slice(&[0; 12]);
    record.extend_from_slice(&ole.common.instance_id.to_le_bytes());
    record
}

/// Writes `ole`'s record from its fields and seals it, so a later change of size or item is not
/// hidden by the stored bytes.
pub(super) fn refresh_ole_record(ole: &mut OleShape) {
    ole.raw_tag_data = hangul_ole_record(ole);
    ole.raw_tag_seal = Some(::rhwp::model::raw_provenance::ole_payload_digest(ole));
}

/// Whether the record bytes themselves say icon.
fn raw_record_shows_icon(ole: &OleShape) -> bool {
    ole.raw_tag_data.get(..4).is_some_and(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]) & 0xFF == ICON_ASPECT)
}

/// After opening: a body OLE object shown as an icon carries that in both places a save reads,
/// the model's aspect (HWPX) and the record (HWP), whichever the file gave.
pub(super) fn normalize_ole_aspects(core: &mut DocumentCore) {
    let unsettled = |ole: &OleShape| (ole.drawing_aspect == OleDrawingAspect::Icon) != raw_record_shows_icon(ole);
    let needs = core.document().sections.iter().flat_map(|section| section.paragraphs.iter())
        .flat_map(|paragraph| paragraph.controls.iter())
        .any(|control| matches!(control, Control::Shape(shape) if matches!(shape.as_ref(), ShapeObject::Ole(ole) if unsettled(ole))));
    if !needs {
        return;
    }
    for section in &mut core.document_mut().sections {
        for paragraph in &mut section.paragraphs {
            for control in &mut paragraph.controls {
                let Control::Shape(shape) = control else { continue };
                let ShapeObject::Ole(ole) = shape.as_mut() else { continue };
                if !unsettled(ole) {
                    continue;
                }
                if raw_record_shows_icon(ole) {
                    ole.drawing_aspect = OleDrawingAspect::Icon;
                } else {
                    refresh_ole_record(ole);
                }
            }
        }
    }
}

/// What a change gives an OLE object.
#[derive(Clone, Copy)]
struct OleChange<'a> {
    storage: Option<&'a [u8]>,
    size: Option<(PageLength, PageLength)>,
    icon: Option<bool>,
}

impl EngineDocument {
    /// The program changed the OLE object at `object`: it keeps `storage` (a compound file, with
    /// its fresh `\x02OlePres000` picture) and takes `width`×`height`. It must survive HWP and
    /// HWPX saves.
    pub(crate) fn replace_ole_object(
        &mut self, object: BodyObjectAddress, storage: &[u8], width: PageLength, height: PageLength,
    ) -> Result<(), EditDocumentError> {
        if storage.len() < 512 || storage.len() > MAX_OLE_BYTES || storage[..8] != CFB_MAGIC {
            return Err(EditDocumentError::InvalidRange);
        }
        self.change_ole(object, OleChange { storage: Some(storage), size: Some((width, height)), icon: None })
    }

    /// 개체 속성: the OLE object at `object` takes `width`×`height`.
    pub(crate) fn resize_ole_object(&mut self, object: BodyObjectAddress, width: PageLength, height: PageLength) -> Result<(), EditDocumentError> {
        self.change_ole(object, OleChange { storage: None, size: Some((width, height)), icon: None })
    }

    /// 아이콘으로 표시 (or not) for the OLE object at `object`.
    pub(crate) fn set_ole_object_icon(&mut self, object: BodyObjectAddress, icon: bool) -> Result<(), EditDocumentError> {
        self.change_ole(object, OleChange { storage: None, size: None, icon: Some(icon) })
    }

    fn change_ole(&mut self, object: BodyObjectAddress, change: OleChange<'_>) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if let Some((width, height)) = change.size {
            if width.0 == 0 || height.0 == 0 || i32::try_from(width.0).is_err() || i32::try_from(height.0).is_err() {
                return Err(InvalidRange);
            }
        }
        let before = self.body_ole_objects();
        let Some(current) = before.iter().find(|item| item.paragraph == object.anchor && item.control == object.control).cloned() else {
            return Err(InvalidRange);
        };
        let expected = super::ole_object::BodyOleObject {
            storage: change.storage.map_or_else(|| current.storage.clone(), <[u8]>::to_vec),
            width: change.size.map_or(current.width, |size| size.0),
            height: change.size.map_or(current.height, |size| size.1),
            icon: change.icon.unwrap_or(current.icon),
            ..current.clone()
        };
        if expected == current {
            return Ok(());
        }
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<(), EditDocumentError> {
            let mut staged = self.core.document().clone();
            let section = staged.sections.get_mut(object.anchor.section).ok_or(InvalidRange)?;
            let paragraph = section.paragraphs.get_mut(object.anchor.paragraph).ok_or(InvalidRange)?;
            let Some(Control::Shape(shape)) = paragraph.controls.get_mut(object.control) else { return Err(InvalidRange) };
            let ShapeObject::Ole(ole) = shape.as_mut() else { return Err(InvalidRange) };
            if ole.chart_id_ref.is_some() {
                return Err(UnsupportedContent);
            }
            if let Some((width, height)) = change.size {
                ole.common.width = width.0;
                ole.common.height = height.0;
                ole.drawing.shape_attr.current_width = width.0;
                ole.drawing.shape_attr.current_height = height.0;
                ole.extent_x = i32::try_from(width.0).map_err(|_| InvalidRange)?;
                ole.extent_y = i32::try_from(height.0).map_err(|_| InvalidRange)?;
            }
            if let Some(icon) = change.icon {
                ole.drawing_aspect = if icon { OleDrawingAspect::Icon } else { OleDrawingAspect::Content };
            }
            refresh_ole_record(ole);
            let id = ole.bin_data_id;
            section.raw_stream = None;
            if let Some(storage) = change.storage {
                // A binary item two objects share would change both; that is not this object's alone.
                let users = before.iter().filter(|item| {
                    staged_bin_id(&staged, item.paragraph.section, item.paragraph.paragraph, item.control) == Some(id)
                }).count();
                if users != 1 {
                    return Err(UnsupportedContent);
                }
                let index = usize::try_from(id).ok().and_then(|id| id.checked_sub(1)).ok_or(UnsupportedContent)?;
                let asset = staged.bin_data_content.get_mut(index).ok_or(UnsupportedContent)?;
                asset.data = BinDataBytes::from_shared(storage.to_vec());
            }
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let objects = candidate.body_ole_objects();
                (objects.len() == before.len() && objects.contains(&expected)).then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

fn staged_bin_id(document: &::rhwp::model::document::Document, section: usize, paragraph: usize, control: usize) -> Option<u32> {
    let Control::Shape(shape) = document.sections.get(section)?.paragraphs.get(paragraph)?.controls.get(control)? else { return None };
    let ShapeObject::Ole(ole) = shape.as_ref() else { return None };
    Some(ole.bin_data_id)
}

#[cfg(test)]
mod tests {
    use crate::{BodyObjectAddress, BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition, TextRange, new_document, open_document};

    /// A compound file standing in for an object's storage: an HWP file holding `text`.
    fn storage(text: &str) -> Vec<u8> {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let start = TextRange { paragraph: BodyParagraph { section: 0, paragraph: 0 }, bytes: 0..0 };
        doc.apply(DocumentEdit::ReplaceText { range: start, replacement: text }).unwrap();
        doc.encode(DocumentFormat::Hwp).unwrap()
    }

    fn document_with_object(format: DocumentFormat, first: &[u8]) -> (crate::Document, BodyObjectAddress) {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        let mut doc = open_document(&doc.encode(format).unwrap()).unwrap();
        doc.insert_ole_object(TextPosition { byte: "앞".len(), ..start }, first, PageLength(14173), PageLength(8504)).unwrap();
        let object = doc.body_ole_objects()[0].clone();
        (doc, BodyObjectAddress { anchor: object.paragraph, control: object.control })
    }

    #[test]
    fn a_changed_object_keeps_its_new_storage_and_size_in_both_formats() {
        let (first, second) = (storage("처음"), storage("고친 개체"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (mut doc, object) = document_with_object(format, &first);
            assert_eq!(doc.replace_ole_object(object, b"not a compound file", PageLength(100), PageLength(100)), Err(EditDocumentError::InvalidRange));
            let elsewhere = BodyObjectAddress { control: object.control + 5, ..object };
            assert_eq!(doc.replace_ole_object(elsewhere, &second, PageLength(100), PageLength(100)), Err(EditDocumentError::InvalidRange));
            doc.replace_ole_object(object, &second, PageLength(20000), PageLength(9000)).unwrap();
            for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&doc.encode(saved).unwrap()).unwrap();
                let objects = reopened.body_ole_objects();
                assert_eq!(objects.len(), 1, "{format:?} → {saved:?}");
                assert!(objects[0].storage == second, "{format:?} → {saved:?}: the new storage");
                assert_eq!((objects[0].width, objects[0].height, objects[0].icon), (PageLength(20000), PageLength(9000), false), "{format:?} → {saved:?}");
                assert_eq!(reopened.paragraph_text(object.anchor).unwrap(), "앞뒤", "{format:?} → {saved:?}");
            }
        }
    }

    #[test]
    fn an_object_shown_as_an_icon_stays_an_icon_through_both_formats() {
        let first = storage("아이콘");
        let (mut doc, object) = document_with_object(DocumentFormat::Hwp, &first);
        doc.set_ole_object_icon(object, true).unwrap();
        // HWP → HWPX → HWP: the aspect read back from Hangul's record survives a change of format.
        let mut bytes = doc.encode(DocumentFormat::Hwp).unwrap();
        for format in [DocumentFormat::Hwpx, DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&bytes).unwrap();
            let objects = reopened.body_ole_objects();
            assert!(objects.len() == 1 && objects[0].icon && objects[0].storage == first, "before {format:?}");
            bytes = reopened.encode(format).unwrap();
        }
        let mut reopened = open_document(&bytes).unwrap();
        // A new size keeps the icon; showing the content again clears it.
        reopened.resize_ole_object(object, PageLength(3076), PageLength(4051)).unwrap();
        let objects = reopened.body_ole_objects();
        assert_eq!((objects[0].width, objects[0].height, objects[0].icon), (PageLength(3076), PageLength(4051), true));
        reopened.set_ole_object_icon(object, false).unwrap();
        let back = open_document(&reopened.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert!(!back.body_ole_objects()[0].icon);
    }
}
