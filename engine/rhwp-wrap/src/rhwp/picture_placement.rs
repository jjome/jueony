use ::rhwp::model::shape::{HorzRelTo, VertRelTo};
use ::rhwp::model::control::Control;

use super::{
    body_picture, copy_section_model, document_resource_state, fits_body_layout, other_section_state,
    raw_section_can_rebuild, section_model_digest, EngineDocument,
};
use crate::{BodyParagraph, EditDocumentError, PictureAddress, PictureError};

const ANCHOR_BITS: u32 = 1 | (3 << 3) | (3 << 8);

impl EngineDocument {
    pub(crate) fn make_body_png_inline(&mut self, address: PictureAddress) -> Result<bool, PictureError> {
        let png = self.body_png_picture(address)?;
        if png.inline {
            return Ok(false);
        }
        let BodyParagraph { section, paragraph } = address.anchor;
        let picture = body_picture(&self.core, address)?;
        if picture.caption.is_some() || picture.common.locked || picture.common.size_protect {
            return Err(PictureError::UnsupportedContent);
        }
        let document = self.core.document();
        let source = &document.sections[section];
        let mut expected = copy_section_model(source);
        if !raw_section_can_rebuild(source, &expected) {
            return Err(PictureError::UnsupportedContent);
        }
        let neighbors = other_section_state(document, section);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            core.set_picture_properties_native(section, paragraph, address.control, r#"{"treatAsChar":true}"#)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let placed = body_picture(core, address).map_err(|_| EditDocumentError::EditFailed)?;
            let common = &placed.common;
            if !common.treat_as_char || common.horz_rel_to != HorzRelTo::Para
                || common.vert_rel_to != VertRelTo::Para || common.horizontal_offset != 0
                || common.vertical_offset != 0
            {
                return Err(EditDocumentError::EditFailed);
            }
            let Control::Picture(expected_picture) = &mut expected.paragraphs[paragraph].controls[address.control] else {
                return Err(EditDocumentError::EditFailed);
            };
            let expected_common = &mut expected_picture.common;
            if (expected_common.attr ^ common.attr) & !ANCHOR_BITS != 0 {
                return Err(EditDocumentError::EditFailed);
            }
            expected_common.treat_as_char = true;
            expected_common.horz_rel_to = HorzRelTo::Para;
            expected_common.vert_rel_to = VertRelTo::Para;
            expected_common.horizontal_offset = 0;
            expected_common.vertical_offset = 0;
            // The engine synchronizes the packed placement bits during the migration.
            expected_common.attr = common.attr;

            let document = core.document();
            let actual = &document.sections[section];
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&expected) != section_model_digest(actual)
                || resources != document_resource_state(document)
                || neighbors != other_section_state(document, section)
                || !fits_body_layout(core, address, (png.width, png.height))?
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(true)
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PictureError::RecoveryFailed,
            _ => PictureError::UpdateFailed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument, PageLength, PageRange};

    #[test]
    fn floating_png_keeps_its_anchor_and_asset_when_made_inline_in_both_formats() {
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let mut png = Vec::new();
        {
            let mut writer = png::Encoder::new(&mut png, 1, 1).write_header().unwrap();
            writer.write_image_data(&[42]).unwrap();
            writer.finish().unwrap();
        }
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        core.insert_picture_native(0, 0, 2, &[], &png, 3_000, 1_500, 1, 1, "png", "", None, None).unwrap();
        let address = source.pictures_in_paragraph(anchor).unwrap()[0];
        source.inner.core.set_picture_properties_native(0, 0, address.control,
            r#"{"treatAsChar":false,"horzOffset":1500,"vertOffset":900,"textWrap":"InFrontOfText"}"#).unwrap();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = open_document(&source.encode(format).unwrap()).unwrap();
            let address = document.pictures_in_paragraph(anchor).unwrap()[0];
            let original = document.body_png_picture(address).unwrap();
            assert!(!original.inline);
            let before = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let position = |document: &crate::Document| {
                super::super::body_paragraph(&document.inner.core, anchor).unwrap()
                    .control_text_positions()[address.control]
            };
            assert_eq!(position(&document), 2);
            assert_eq!(document.make_body_png_inline(address), Ok(true), "{format:?}");
            assert_eq!(document.make_body_png_inline(address), Ok(false));
            assert_eq!(position(&document), 2);
            let expected = crate::BodyPngPicture { inline: true, ..original };
            assert_eq!(document.body_png_picture(address), Ok(expected.clone()));
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.pictures_in_paragraph(anchor).unwrap(), [address]);
            assert_eq!(position(&reopened), 2);
            assert_eq!(reopened.paragraph_text(anchor).unwrap(), "앞🙂뒤");
            assert_eq!(reopened.body_png_picture(address), Ok(expected));
            let page = &reopened.layout(PageRange(0..1)).unwrap().pages[0];
            let [picture] = page.pictures.as_slice() else { panic!("inline PNG missing from page layout") };
            assert_eq!(picture.address, address);
            assert_eq!(picture.png, png);
            assert_eq!((picture.bounds.width, picture.bounds.height), (40.0, 20.0));
            assert!(fits_body_layout(&reopened.inner.core, address, (PageLength(3_000), PageLength(1_500))).unwrap());

            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), before);
            assert!(!document.body_png_picture(address).unwrap().inline);
        }
    }
}
