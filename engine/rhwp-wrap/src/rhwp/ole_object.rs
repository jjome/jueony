//! OLE 개체 삽입 (Hangul's Ctrl+N,O): an embedded OLE object, given as its compound-file storage
//! (as Windows' OleSave writes it, with the `\x02OlePres000` picture the page shows), goes in at a
//! body position. The engine has no OLE insertion, so a placeholder picture goes in first and then
//! takes the storage and becomes the OLE object.
//!
//! Hangul 2024 places a new OLE object as 어울림 (textWrap SQUARE), not 글자처럼 취급: anchored to
//! its paragraph (vertRelTo PARA) and column (horzRelTo COLUMN), numbered as a picture.
use ::rhwp::model::bin_data::{BinDataBytes, BinDataType};
use ::rhwp::model::control::Control;
use ::rhwp::model::shape::{DrawingObjAttr, OleDrawingAspect, OleObjectType, OleShape, ShapeObject};

use super::{EngineDocument, body_paragraph};
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, PageLength, TextPosition};

const CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const MAX_OLE_BYTES: usize = 32 * 1024 * 1024;

/// A one-pixel PNG standing in until the OLE object replaces it.
const PLACEHOLDER_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1,
    0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
    120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17, 101, 144, 0, 0, 0,
    0, 73, 69, 78, 68, 174, 66, 96, 130,
];

/// An OLE object in a body paragraph: its size and the storage bytes it keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyOleObject {
    pub paragraph: BodyParagraph,
    pub control: usize,
    pub width: PageLength,
    pub height: PageLength,
    pub storage: Vec<u8>,
    /// 아이콘으로 표시: the object is drawn as its program's icon.
    pub icon: bool,
    /// 연결: the object is linked to a file (its storage keeps the link), not embedded.
    pub link: bool,
}

/// Where Hangul 2024 puts a newly inserted OLE object: 어울림, at the top left of its paragraph's
/// column, kept on the page.
const HANGUL_OLE_PLACEMENT: &str = r#"{"treatAsChar":false,"textWrap":"Square","vertRelTo":"Para","horzRelTo":"Column","vertAlign":"Top","horzAlign":"Left","vertOffset":0,"horzOffset":0}"#;

impl EngineDocument {
    /// Every OLE object directly in a body paragraph, with its storage.
    pub(crate) fn body_ole_objects(&self) -> Vec<BodyOleObject> {
        let document = self.core.document();
        let mut found = Vec::new();
        for (section_index, section) in document.sections.iter().enumerate() {
            for (paragraph_index, paragraph) in section.paragraphs.iter().enumerate() {
                for (control, node) in paragraph.controls.iter().enumerate() {
                    let Control::Shape(shape) = node else { continue };
                    let ShapeObject::Ole(ole) = shape.as_ref() else { continue };
                    let storage = usize::try_from(ole.bin_data_id).ok().and_then(|id| id.checked_sub(1))
                        .and_then(|index| document.bin_data_content.get(index))
                        .and_then(|asset| asset.data.load_limited(MAX_OLE_BYTES)).unwrap_or_default();
                    found.push(BodyOleObject {
                        paragraph: BodyParagraph { section: section_index, paragraph: paragraph_index },
                        control,
                        width: PageLength(ole.common.width),
                        height: PageLength(ole.common.height),
                        storage,
                        icon: super::ole_edit::record_shows_icon(ole),
                        link: ole.object_type == OleObjectType::Link,
                    });
                }
            }
        }
        found
    }

    /// Puts an embedded OLE object (`storage`: a compound file) of `width`×`height` at `at`, placed
    /// as Hangul places one (어울림); returns the caret after it. It must survive HWP and HWPX saves.
    pub(crate) fn insert_ole_object(
        &mut self, at: TextPosition, storage: &[u8], width: PageLength, height: PageLength,
    ) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if storage.len() < 512 || storage.len() > MAX_OLE_BYTES || storage[..8] != CFB_MAGIC {
            return Err(InvalidRange);
        }
        let before = self.body_ole_objects().len();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<TextPosition, EditDocumentError> {
            let picture = self.insert_inline_png(at, width, height, PLACEHOLDER_PNG).map_err(|_| UnsupportedContent)?;
            // The engine keeps the packed placement bits in step with these fields.
            self.core.set_picture_properties_native(picture.anchor.section, picture.anchor.paragraph, picture.control, HANGUL_OLE_PLACEMENT)
                .map_err(|_| EditFailed)?;
            let mut staged = self.core.document().clone();
            let Some(Control::Picture(placeholder)) = staged.sections.get(picture.anchor.section)
                .and_then(|section| section.paragraphs.get(picture.anchor.paragraph))
                .and_then(|paragraph| paragraph.controls.get(picture.control)).cloned()
            else {
                return Err(EditFailed);
            };
            let id = placeholder.image_attr.bin_data_id;
            let index = usize::from(id).checked_sub(1).ok_or(EditFailed)?;
            let asset = staged.bin_data_content.get_mut(index).ok_or(EditFailed)?;
            asset.data = BinDataBytes::from_shared(storage.to_vec());
            asset.extension = "ole".to_owned();
            let record = staged.doc_info.bin_data_list.get_mut(index).ok_or(EditFailed)?;
            record.extension = Some("ole".to_owned());
            // As Hangul stores an OLE object: a storage item, not an embedded picture.
            record.data_type = BinDataType::Storage;
            record.attr = 0x0002;
            record.raw_data = None;
            staged.doc_info.raw_stream = None;
            staged.doc_info.raw_stream_dirty = true;
            let mut ole = OleShape {
                common: placeholder.common.clone(),
                drawing: DrawingObjAttr { shape_attr: placeholder.shape_attr.clone(), ..DrawingObjAttr::default() },
                extent_x: i32::try_from(width.0).map_err(|_| InvalidRange)?,
                extent_y: i32::try_from(height.0).map_err(|_| InvalidRange)?,
                drawing_aspect: OleDrawingAspect::Content,
                object_type: OleObjectType::Embedded,
                bin_data_id: u32::from(id),
                ..OleShape::default()
            };
            // Numbered as a picture, as Hangul numbers an OLE object (HWP bits 26–28 = 1).
            ole.common.numbering_type = ::rhwp::model::shape::ObjectNumberingType::Picture;
            ole.common.hwp5_gen_shape_attr_bit26 = true;
            ole.common.hwp5_gen_shape_attr_bit28 = false;
            // The record as Hangul writes it: an embedded object showing its content.
            super::ole_edit::refresh_ole_record(&mut ole);
            let section = staged.sections.get_mut(picture.anchor.section).ok_or(EditFailed)?;
            let paragraph = section.paragraphs.get_mut(picture.anchor.paragraph).ok_or(EditFailed)?;
            *paragraph.controls.get_mut(picture.control).ok_or(EditFailed)? = Control::Shape(Box::new(ShapeObject::Ole(Box::new(ole))));
            section.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let objects = candidate.body_ole_objects();
                (objects.len() == before + 1 && objects.iter().any(|object| {
                    object.paragraph == at.paragraph && object.storage == storage && object.width == width && object.height == height
                })).then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            let parent = body_paragraph(&self.core, at.paragraph).ok_or(EditFailed)?;
            let start = parent.control_text_positions().get(picture.control).copied().ok_or(EditFailed)?;
            let byte = parent.text.char_indices().nth(start).map_or(parent.text.len(), |(index, _)| index);
            Ok(TextPosition { paragraph: at.paragraph, byte: byte.max(at.byte) })
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

#[cfg(test)]
mod tests {
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition, TextRange, new_document, open_document};

    #[test]
    fn an_embedded_object_survives_both_formats() {
        // An HWP file is itself a compound file, standing in for an object's storage.
        let storage = new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap();
        let mut doc = new_document(NewDocument::default()).unwrap();
        let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "앞뒤" }).unwrap();
        let (width, height) = (PageLength(14173), PageLength(8504));
        assert_eq!(doc.insert_ole_object(start, b"not a compound file", width, height), Err(EditDocumentError::InvalidRange));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            let at = TextPosition { byte: "앞".len(), ..start };
            copy.insert_ole_object(at, &storage, width, height).unwrap();
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            let objects = reopened.body_ole_objects();
            assert_eq!(objects.len(), 1, "{format:?}");
            assert_eq!((objects[0].width, objects[0].height, objects[0].storage == storage), (width, height, true), "{format:?}");
            assert_eq!(reopened.paragraph_text(start.paragraph).unwrap(), "앞뒤", "{format:?}");
            // Placed as Hangul places a new OLE object, through either save: 어울림, not 글자처럼.
            for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let again = open_document(&reopened.encode(saved).unwrap()).unwrap();
                let common = again.inner.core.document().sections[0].paragraphs[0].controls.iter().find_map(|control| match control {
                    ::rhwp::model::control::Control::Shape(shape) => match shape.as_ref() {
                        ::rhwp::model::shape::ShapeObject::Ole(ole) => Some(ole.common.clone()),
                        _ => None,
                    },
                    _ => None,
                }).unwrap();
                use ::rhwp::model::shape::{HorzRelTo, ObjectNumberingType, TextWrap, VertRelTo};
                assert!(!common.treat_as_char, "{format:?} → {saved:?}");
                assert_eq!(common.text_wrap, TextWrap::Square, "{format:?} → {saved:?}");
                assert_eq!((common.vert_rel_to, common.horz_rel_to), (VertRelTo::Para, HorzRelTo::Column), "{format:?} → {saved:?}");
                assert_eq!((common.vertical_offset, common.horizontal_offset), (0, 0), "{format:?} → {saved:?}");
                // (The engine's HWPX reader marks a picture's number with two HWP bits that its HWP
                // writer reads back as none, so only a save in the same format is checked here.)
                if saved == format {
                    assert_eq!(common.numbering_type, ObjectNumberingType::Picture, "{format:?} → {saved:?}");
                }
                assert_eq!((common.width, common.height), (width.0, height.0), "{format:?} → {saved:?}");
            }
        }
    }
}

/// The preview of an OLE object drawn on a page: the object's own `\x02OlePres000` metafile,
/// EMF if it has one, else WMF. Charts, which have their own drawing, are left out.
pub(super) fn page_ole_preview(
    core: &super::DocumentCore, node: &::rhwp::renderer::render_tree::RenderNode, raw: &::rhwp::renderer::render_tree::RawSvgNode,
) -> Option<crate::PageOlePreview> {
    const MAX_METAFILE_BYTES: usize = 16 * 1024 * 1024;
    let reference = raw.control_ref.as_ref().filter(|reference| reference.kind == "ole")?;
    if raw.cell_context.is_some() {
        return None;
    }
    let document = core.document();
    let paragraph = document.sections.get(reference.section_index)?.paragraphs.get(reference.para_index)?;
    let Control::Shape(shape) = paragraph.controls.get(reference.control_index)? else { return None };
    let ShapeObject::Ole(ole) = shape.as_ref() else { return None };
    let asset = document.bin_data_content.get(usize::try_from(ole.bin_data_id).ok()?.checked_sub(1)?)?;
    let bytes = asset.data.load_limited(MAX_OLE_BYTES)?;
    let container = ::rhwp::parser::ole_container::parse_ole_container(&bytes).unwrap_or_default();
    if container.has_ooxml_chart() {
        return None;
    }
    // An object that keeps no picture (a package made from a file, say) is drawn by itself.
    let (metafile, wmf, storage) = match (container.preview_emf, container.preview_wmf) {
        (Some(emf), _) if !emf.is_empty() => (emf, false, Vec::new()),
        (_, Some(wmf)) if !wmf.is_empty() => (wmf, true, Vec::new()),
        _ => (Vec::new(), false, bytes),
    };
    (metafile.len().max(storage.len()) <= MAX_METAFILE_BYTES).then(|| crate::PageOlePreview {
        owner: crate::BodyObjectAddress {
            anchor: BodyParagraph { section: reference.section_index, paragraph: reference.para_index },
            control: reference.control_index,
        },
        bounds: super::page_rect(node.bbox),
        metafile,
        wmf,
        storage,
    })
}
