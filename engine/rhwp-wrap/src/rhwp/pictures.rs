use ::rhwp::model::{
    bin_data::BinDataType,
    control::Control,
    document::Section,
    image::{ImageEffect, Picture},
    page::PageAreas,
    raw_provenance::section_model_digest,
};
use ::rhwp::renderer::render_tree::{ImageNode, RenderNode, RenderNodeType};
use ::rhwp::DocumentCore;
use std::io::Cursor;

use super::preservation::{
    character_shapes, copy_section_model, doc_info_can_rebuild, document_resource_state, other_section_state,
    raw_section_can_rebuild, resource_state_without_new_asset,
};
use super::{body_paragraph, intersect_rects, page_rect, structurally_editable_paragraph, EngineDocument};
use crate::{BodyParagraph, BodyPngPicture, EditDocumentError, PageLength, PagePicture, PictureAddress, PictureError, Rect, TextPosition};

const MAX_PNG_BYTES: usize = 16 * 1024 * 1024;
pub(super) const PAGE_PNG_BYTE_BUDGET: usize = 32 * 1024 * 1024;
const MAX_PNG_SIDE: u32 = 4096;
const MAX_DECODED_BYTES: usize = MAX_PNG_SIDE as usize * MAX_PNG_SIDE as usize * 4;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

#[path = "picture_placement.rs"]
mod placement;
#[path = "floating_picture.rs"]
mod floating;

#[path = "picture_formats.rs"]
mod formats;

#[path = "picture_bullet.rs"]
mod bullet;
pub(super) use bullet::preview_bullet_picture;
pub(super) use formats::preview_png;

impl EngineDocument {
    pub(crate) fn inspect_single_png_body_page(
        &self, page: u32, owner: PictureAddress,
    ) -> Result<crate::SinglePngBodyPage, PictureError> {
        self.inspect_png_body_page_shape(page, owner, false)
    }

    fn inspect_png_body_page_shape(
        &self, page: u32, owner: PictureAddress, two: bool,
    ) -> Result<crate::SinglePngBodyPage, PictureError> {
        use ::rhwp::model::paragraph::ColumnBreakType;
        let unsupported = PictureError::UnsupportedContent;
        let doc = self.core.document();
        let [section] = doc.sections.as_slice() else { return Err(unsupported) };
        let count = self.core.page_count();
        let index = page as usize;
        if count > 32 || page == 0 || page >= count.saturating_sub(1)
            || owner.anchor != (BodyParagraph { section: 0, paragraph: index })
            || section.paragraphs.len() != count as usize + usize::from(two) || doc.provenance.hwp3_lineage
            || !doc_info_can_rebuild(doc)
        {
            return Err(unsupported);
        }
        let sd = &section.section_def;
        if sd.hide_empty_line || sd.hide_header || sd.hide_footer
            || sd.hide_master_page || sd.hide_border || sd.hide_fill || sd.first_page_border || sd.first_page_fill
            || sd.page_num != 0 || sd.page_num_type != 0 || sd.line_numbers != Default::default()
            || !sd.master_pages.is_empty() || !sd.extra_child_records.is_empty()
            || sd.raw_ctrl_extra.iter().any(|byte| *byte != 0)
        {
            return Err(unsupported);
        }
        // The preview paints a white page even when the document defines no fill.
        for slot in std::iter::once(&sd.page_border_fill).chain(&sd.extra_page_border_fills) {
            if let Some(id) = slot.border_fill_id.checked_sub(1) {
                use ::rhwp::model::style::{BorderLineType, CenterLine, FillType};
                let fill = doc.doc_info.border_fills.get(usize::from(id)).ok_or(unsupported)?;
                if fill.fill.fill_type != FillType::None || fill.fill.solid.is_some()
                    || fill.fill.gradient.is_some() || fill.fill.image.is_some() || fill.three_d
                    || fill.center_line != CenterLine::None
                    || fill.borders.iter().any(|line| line.line_type != BorderLineType::None)
                {
                    return Err(unsupported);
                }
            }
        }
        let png = self.inline_png_for_cut(owner)?;
        let layout = self.layout(crate::PageRange(0..count)).map_err(|_| unsupported)?;
        if layout.pages.len() != count as usize { return Err(unsupported); }
        for (i, projected) in layout.pages.iter().enumerate() {
            let paragraph_index = i + usize::from(two && i > index);
            let paragraph = &section.paragraphs[paragraph_index];
            let mut expected_text = paragraph.text.clone();
            if two && i == index {
                let following = &section.paragraphs[paragraph_index + 1];
                if paragraph.controls.len() != 1 || !following.controls.is_empty()
                    || !super::supports_plain_body_edit(following)
                    || following.column_type != ColumnBreakType::None
                    || following.page_break_synthesized || following.text.trim().is_empty()
                    || [paragraph, following].into_iter().any(|p| !p.serializable_line_segs().is_empty())
                {
                    return Err(unsupported);
                }
                let following_owner = BodyParagraph { section: 0, paragraph: paragraph_index + 1 };
                for byte in [0, following.text.len()] {
                    if !self.caret_rect(TextPosition { paragraph: following_owner, byte })
                        .is_ok_and(|caret| caret.page_index == page)
                    {
                        return Err(unsupported);
                    }
                }
                expected_text.push_str(&following.text);
                if expected_text.encode_utf16().count() > 512 { return Err(unsupported); }
            }
            if projected.index as usize != i || paragraph.text.trim().is_empty()
                || paragraph.page_break_synthesized
                || (i != 0 && paragraph.column_type != ColumnBreakType::Page)
                || paragraph.controls.iter().any(|control| {
                    matches!(control, Control::ColumnDef(columns) if columns.column_count != 1)
                })
                || (i != index && !super::supports_plain_body_edit(paragraph))
                || !projected.tables.is_empty() || !projected.text_boxes.is_empty()
                || !projected.equations.is_empty() || projected.basic_rectangle.is_some() || projected.basic_rectangle_pair.is_some() || projected.basic_rectangle_triple.is_some()
                || !projected.basic_rectangle_set.is_empty()
                || projected.solid_background.is_some_and(|(_, color)| color != [255; 3])
                || projected.gradient_background.is_some()
                || projected.png_background.is_some()
                || projected.text.iter().map(|run| run.text.as_str()).collect::<String>() != expected_text
            {
                return Err(unsupported);
            }
            if i == index {
                let [picture] = projected.pictures.as_slice() else { return Err(unsupported); };
                if picture.address != owner || !picture.inline || picture.png != png { return Err(unsupported); }
            } else if !projected.pictures.is_empty() {
                return Err(unsupported);
            }
        }
        let picture = body_picture(&self.core, owner)?;
        Ok(crate::SinglePngBodyPage {
            page, owner, text: section.paragraphs[index].text.clone(),
            anchor: self.body_picture_anchor(owner)?, embedded_resource_position: picture.image_attr.bin_data_id,
            picture: self.body_png_picture(owner)?,
        })
    }

    pub(crate) fn append_single_png_body_page(
        &mut self, source: &crate::SinglePngBodyPage, at: TextPosition,
    ) -> Result<TextPosition, EditDocumentError> {
        let current = self.inspect_single_png_body_page(source.page, source.owner)
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        if &current != source { return Err(EditDocumentError::InvalidRange); }
        let original = self.layout(crate::PageRange(source.page..source.page + 1))
            .map_err(|_| EditDocumentError::EditFailed)?.pages.remove(0);
        self.default_png_page_style(source.owner.anchor)?;
        self.default_png_page_style(at.paragraph)?;
        self.append_verified_png_page(source, original, at)
    }

    fn default_png_page_style(&self, paragraph: BodyParagraph) -> Result<[u8; 32], EditDocumentError> {
        use ::rhwp::model::raw_provenance::record_digest;
        let unsupported = EditDocumentError::UnsupportedContent;
        let p = body_paragraph(&self.core, paragraph).ok_or(unsupported)?;
        let info = &self.core.document().doc_info;
        if p.para_shape_id != 0 || p.style_id != 0
            || character_shapes(p).is_none_or(|ids| ids.iter().any(|&id| id != 0))
        {
            return Err(unsupported);
        }
        let para = info.para_shapes.first().ok_or(unsupported)?;
        let chars = info.char_shapes.first().ok_or(unsupported)?;
        let style = info.styles.first().ok_or(unsupported)?;
        Ok(record_digest(&(para, chars, style, &info.font_faces, &info.tab_defs, &info.border_fills)))
    }

    pub(crate) fn export_png_body_page(
        &self, page: u32, owner: PictureAddress,
    ) -> Result<crate::PortablePngBodyPage, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let format = self.opened_format.ok_or(unsupported)?;
        let (source, following_text) = match self.inspect_single_png_body_page(page, owner) {
            Ok(source) => (source, None),
            Err(_) if format == crate::DocumentFormat::Hwpx => {
                let source = self.inspect_png_body_page_shape(page, owner, true).map_err(|_| unsupported)?;
                let following = BodyParagraph { paragraph: owner.anchor.paragraph + 1, ..owner.anchor };
                self.default_png_page_style(following)?;
                (source, Some(body_paragraph(&self.core, following).ok_or(unsupported)?.text.clone()))
            }
            Err(_) => return Err(unsupported),
        };
        Ok(crate::PortablePngBodyPage {
            format,
            source,
            following_text,
            style: self.default_png_page_style(owner.anchor)?,
            paper: self.section_page_setup(owner.anchor.section).map_err(|_| unsupported)?,
            projection: self.layout(crate::PageRange(page..page + 1)).map_err(|_| unsupported)?.pages.remove(0),
        })
    }

    pub(crate) fn check_portable_png_body_page(
        &self, evidence: &crate::PortablePngBodyPage, at: TextPosition,
    ) -> Result<(), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        if self.opened_format != Some(evidence.format)
            || self.default_png_page_style(at.paragraph)? != evidence.style
            || self.section_page_setup(at.paragraph.section).map_err(|_| unsupported)? != evidence.paper
        {
            return Err(unsupported);
        }
        let count = self.core.page_count();
        if !(3..=32).contains(&count) { return Err(unsupported); }
        let layout = self.layout(crate::PageRange(0..count)).map_err(|_| unsupported)?;
        let mut pictures = layout.pages.iter().flat_map(|p| p.pictures.iter().map(move |picture| (p.index, picture.address)));
        if let Some((page, owner)) = pictures.next() {
            if pictures.next().is_some() { return Err(unsupported); }
            self.inspect_single_png_body_page(page, owner).map_err(|_| unsupported)?;
        } else {
            self.preview_body_page_removal(1)?;
        }
        Ok(())
    }

    pub(crate) fn append_portable_png_body_page(
        &mut self, evidence: &crate::PortablePngBodyPage, at: TextPosition,
    ) -> Result<TextPosition, EditDocumentError> {
        self.check_portable_png_body_page(evidence, at)?;
        if let Some(following) = &evidence.following_text {
            return self.append_rowless_png_page(evidence, following, at);
        }
        self.append_verified_png_page(&evidence.source, evidence.projection.clone(), at)
    }

    fn append_rowless_png_page(
        &mut self, evidence: &crate::PortablePngBodyPage, following: &str, at: TextPosition,
    ) -> Result<TextPosition, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let format = crate::DocumentFormat::Hwpx;
        let count = self.core.page_count();
        let initial = self.layout(crate::PageRange(0..count)).map_err(|_| failed)?;
        let [section] = self.core.document().sections.as_slice() else { return Err(unsupported) };
        let last = section.paragraphs.last().ok_or(unsupported)?;
        let first = BodyParagraph { section: 0, paragraph: count as usize };
        if section.paragraphs.len() != count as usize || at.paragraph.section != 0
            || at.paragraph.paragraph.checked_add(1) != Some(first.paragraph) || at.byte != last.text.len()
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let source = &evidence.source;
        if !self.caret_rect(at).is_ok_and(|caret| caret.page_index == count - 1) {
            return Err(EditDocumentError::InvalidRange);
        }
        let before = self.encode(format).map_err(|_| failed)?;
        let mut scratch = Self::open(&before).map_err(|_| failed)?;
        if scratch.encode(format).map_err(|_| failed)? != before
            || scratch.layout(crate::PageRange(0..count)).map_err(|_| failed)? != initial {
            return Err(unsupported);
        }
        let start = TextPosition { paragraph: first, byte: 0 };
        if scratch.insert_page_break(at)?.insertion_end != Some(start) { return Err(failed); }
        scratch.replace_text(crate::TextRange { paragraph: first, bytes: 0..0 }, &source.text)?;
        let split = TextPosition { paragraph: first, byte: source.text.len() };
        let second = BodyParagraph { paragraph: first.paragraph + 1, ..first };
        if scratch.split_paragraph(split)?.insertion_end != Some(TextPosition { paragraph: second, byte: 0 }) {
            return Err(failed);
        }
        scratch.replace_text(crate::TextRange { paragraph: second, bytes: 0..0 }, following)?;
        let anchor = TextPosition { paragraph: first, byte: source.anchor.byte };
        let owner = scratch.insert_inline_png(anchor, source.picture.width, source.picture.height, &source.picture.png)
            .map_err(|_| failed)?;
        let mut model = scratch.core.document().clone();
        let section = &mut model.sections[0];
        let [first_row, second_row] = &mut section.paragraphs[first.paragraph..] else { return Err(failed) };
        for paragraph in [first_row, second_row] {
            paragraph.line_segs.clear();
            paragraph.layout_only_fill_lines = 0;
            paragraph.source_line_seg_vertical_pos = None;
        }
        section.raw_stream = None;
        let resources = document_resource_state(scratch.core.document());
        scratch.core.set_document(model);
        if document_resource_state(scratch.core.document()) != resources {
            return Err(unsupported);
        }
        let mut expected = evidence.projection.clone();
        expected.index = count;
        expected.pictures[0].address = owner;
        let verify = |document: &Self| -> Result<(), EditDocumentError> {
            let actual = document.layout(crate::PageRange(0..count + 1)).map_err(|_| failed)?;
            if body_paragraph(&document.core, first).map(|p| p.text.as_str()) != Some(source.text.as_str())
                || body_paragraph(&document.core, second).map(|p| p.text.as_str()) != Some(following)
                || actual.total_pages != count + 1 || actual.pages.len() != count as usize + 1
                || actual.pages[..count as usize] != initial.pages || actual.pages.last() != Some(&expected)
                || document.body_picture_anchor(owner).ok() != Some(anchor)
                || document.body_png_picture(owner).ok().as_ref() != Some(&source.picture)
                || document.core.document().sections[0].paragraphs[first.paragraph..]
                    .iter().any(|paragraph| !paragraph.serializable_line_segs().is_empty())
            {
                return Err(unsupported);
            }
            Ok(())
        };
        verify(&scratch)?;
        let saved = scratch.encode(format).map_err(|_| failed)?;
        let reopened = Self::open(&saved).map_err(|_| failed)?;
        verify(&reopened)?;

        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        self.core.set_document(scratch.core.document().clone());
        let result = verify(self);
        if result.is_err() {
            self.restore_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result.map(|()| TextPosition { paragraph: second, byte: following.len() })
    }

    fn append_verified_png_page(
        &mut self, source: &crate::SinglePngBodyPage, source_projection: crate::Page, at: TextPosition,
    ) -> Result<TextPosition, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let count = self.core.page_count();
        let document = self.core.document();
        let section = &document.sections[0];
        let last = section.paragraphs.last().ok_or(unsupported)?;
        let destination = BodyParagraph { section: 0, paragraph: count as usize };
        if at.paragraph.section != 0 || at.paragraph.paragraph.checked_add(1) != Some(destination.paragraph)
            || at.byte != last.text.len()
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let expected_resource = u16::try_from(document.bin_data_content.len() + 1).map_err(|_| unsupported)?;
        let previous = self.layout(crate::PageRange(0..count)).map_err(|_| failed)?;
        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            let start = TextPosition { paragraph: destination, byte: 0 };
            if self.insert_page_break(at)?.insertion_end != Some(start) { return Err(failed); }
            self.replace_text(crate::TextRange { paragraph: destination, bytes: 0..0 }, &source.text)?;
            let anchor = TextPosition { paragraph: destination, byte: source.anchor.byte };
            let owner = self.insert_inline_png(anchor, source.picture.width, source.picture.height, &source.picture.png)
                .map_err(|_| failed)?;
            let next = self.layout(crate::PageRange(0..count + 1)).map_err(|_| failed)?;
            let mut new_page = source_projection;
            new_page.index = count;
            new_page.pictures[0].address = owner;
            // HWPX can store text line metrics computed before the inline picture
            // increases the line height. Reflow places the same one-run text and
            // picture at their original origins, using the picture's line height.
            if self.opened_format == Some(crate::DocumentFormat::Hwpx) {
                if let (Some(actual), [expected]) = (next.pages.last(), new_page.text.as_mut_slice()) {
                    if let [run] = actual.text.as_slice() {
                        let bottom = expected.bounds.y + new_page.pictures[0].bounds.height;
                        if run.bounds.height == new_page.pictures[0].bounds.height
                            && run.bounds.height > expected.bounds.height
                            && (expected.baseline_y..=bottom).contains(&run.baseline_y)
                        {
                            expected.bounds.height = run.bounds.height;
                            expected.baseline_y = run.baseline_y;
                        }
                    }
                }
            }
            if self.core.page_count() != count + 1 || next.pages.len() != count as usize + 1
                || next.pages[..count as usize] != previous.pages || next.pages.last() != Some(&new_page)
                || self.body_picture_anchor(owner).map_err(|_| failed)? != anchor
                || body_picture(&self.core, owner).map_err(|_| failed)?.image_attr.bin_data_id != expected_resource
            {
                return Err(failed);
            }
            Ok(anchor)
        })();
        if result.is_err() {
            self.restore_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result
    }

    pub(crate) fn inline_png_for_cut(&self, address: PictureAddress) -> Result<Vec<u8>, PictureError> {
        let picture = body_picture(&self.core, address)?;
        let parent = body_paragraph(&self.core, address.anchor).ok_or(PictureError::ParagraphNotFound)?;
        let section = &self.core.document().sections[address.anchor.section];
        if !picture.common.treat_as_char || picture.caption.is_some() || picture.common.locked
            || picture.common.size_protect
            || !parent.field_ranges.is_empty() || super::has_unmapped_annotations(parent)
            || parent.text.chars().any(char::is_control)
            || parent.controls.iter().enumerate().any(|(index, control)| index != address.control
                && !matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)))
            || parent.char_count < 8
            || self.body_picture_anchor(address)?.byte != parent.text.len()
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(PictureError::UnsupportedContent);
        }
        self.body_png_picture(address).map(|picture| picture.png)
    }

    pub(crate) fn remove_cut_inline_png(
        &mut self, address: PictureAddress, published: &[u8],
    ) -> Result<TextPosition, PictureError> {
        if self.inline_png_for_cut(address)? != published {
            return Err(PictureError::UnsupportedContent);
        }
        let position = self.body_picture_anchor(address)?;
        let BodyParagraph { section, paragraph } = address.anchor;
        let source = self.core.document();
        let resources = document_resource_state(source);
        let neighbors = other_section_state(source, section);
        let mut expected = copy_section_model(&source.sections[section]);
        let parent = &mut expected.paragraphs[paragraph];
        parent.controls.remove(address.control);
        if address.control < parent.ctrl_data_records.len() {
            parent.ctrl_data_records.remove(address.control);
        }
        parent.char_count -= 8;
        self.atomic_edit(|core| {
            core.delete_picture_control_native(section, paragraph, address.control)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let actual = &document.sections[section];
            for (before, after) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
                before.line_segs.clone_from(&after.line_segs);
                before.layout_only_fill_lines = after.layout_only_fill_lines;
                before.hwpx_axis_shift = after.hwpx_axis_shift;
            }
            if section_model_digest(&expected) != section_model_digest(actual)
                || document_resource_state(document) != resources
                || other_section_state(document, section) != neighbors
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PictureError::RecoveryFailed,
            _ => PictureError::UpdateFailed,
        })?;
        Ok(position)
    }

    pub(crate) fn body_picture_anchor(&self, address: PictureAddress) -> Result<TextPosition, PictureError> {
        body_picture(&self.core, address)?;
        let parent = body_paragraph(&self.core, address.anchor).ok_or(PictureError::ParagraphNotFound)?;
        let scalar = *parent.control_text_positions().get(address.control).ok_or(PictureError::InvalidPosition)?;
        let byte = parent.text.char_indices().map(|(byte, _)| byte)
            .chain(std::iter::once(parent.text.len())).nth(scalar).ok_or(PictureError::InvalidPosition)?;
        Ok(TextPosition { paragraph: address.anchor, byte })
    }

    pub(crate) fn pictures_in_paragraph(&self, paragraph: BodyParagraph) -> Result<Vec<PictureAddress>, PictureError> {
        let parent = body_paragraph(&self.core, paragraph).ok_or(PictureError::ParagraphNotFound)?;
        Ok(parent.controls.iter().enumerate().filter_map(|(control, node)| {
            matches!(node, Control::Picture(_)).then_some(PictureAddress { anchor: paragraph, control })
        }).collect())
    }

    pub(crate) fn body_png_picture(&self, address: PictureAddress) -> Result<BodyPngPicture, PictureError> {
        // A linked picture is read from the bytes held to draw it; without its file there are none.
        let picture = body_picture(&self.core, address)?;
        let asset = picture_asset(&self.core, picture.image_attr.bin_data_id).ok_or(PictureError::ImageLoadFailed)?;
        let png = asset.data.load_limited(MAX_PNG_BYTES).ok_or(PictureError::ImageLoadFailed)?;
        let (natural_width_px, natural_height_px) = validate_static_png(&png)?;
        Ok(BodyPngPicture {
            width: PageLength(picture.common.width), height: PageLength(picture.common.height),
            natural_width_px, natural_height_px, inline: picture.common.treat_as_char, png,
        })
    }

    pub(crate) fn resize_inline_png(
        &mut self,
        address: PictureAddress,
        width: PageLength,
        height: PageLength,
    ) -> Result<(), PictureError> {
        let original = self.body_png_picture(address)?;
        let BodyParagraph { section, paragraph } = address.anchor;
        let document = self.core.document();
        let source = &document.sections[section];
        let picture = body_picture(&self.core, address)?;
        if !original.inline || picture.caption.is_some() || picture.common.locked
            || picture.common.size_protect
        {
            return Err(PictureError::UnsupportedContent);
        }
        let area = PageAreas::from_page_def(&source.section_def.page_def).body_area;
        if width.0 == 0 || height.0 == 0 || width.0 > area.width() as u32
            || height.0 > area.height() as u32
        {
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
                ("asset", resized.image_attr.bin_data_id != asset_id),
                ("image_dimensions", resized.img_dim != image_dimensions),
                ("section_model", section_model_digest(&expected) != section_model_digest(&actual)),
                ("resources", document_resource_state(document) != resources),
                ("other_sections", other_section_state(document, section) != neighbors),
            ];
            let failed: Vec<_> = model_checks.iter().filter(|(_, failed)| *failed).map(|(name, _)| *name).collect();
            // A box that is the wrong size or outside the body fails inside the check; trace it too.
            let fits = if failed.is_empty() {
                fits_body_picture(core, address, (width, height), Some(&original.png))
            } else {
                Ok(false)
            };
            if fits != Ok(true) {
                trace_resize_rejection(&failed, &expected, &actual);
                if failed.is_empty() {
                    trace_picture_preview(core, address, (width, height), &original.png);
                }
                return Err(fits.err().unwrap_or(EditDocumentError::EditFailed));
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PictureError::RecoveryFailed,
            _ => PictureError::UpdateFailed,
        })
    }

    pub(crate) fn insert_inline_png(
        &mut self,
        at: TextPosition,
        width: PageLength,
        height: PageLength,
        bytes: &[u8],
    ) -> Result<PictureAddress, PictureError> {
        self.insert_inline_image(at, width, height, bytes, "png", validate_static_png)
    }

    /// Inserts one embedded inline picture whose bytes `natural_size` validates and measures.
    /// The checks after the engine insertion are the same for every image format.
    pub(super) fn insert_inline_image(
        &mut self,
        at: TextPosition,
        width: PageLength,
        height: PageLength,
        bytes: &[u8],
        extension: &'static str,
        natural_size: fn(&[u8]) -> Result<(u32, u32), PictureError>,
    ) -> Result<PictureAddress, PictureError> {
        let plain = |document: &mut Self, at| document.insert_plain_inline_image(at, width, height, bytes, extension, natural_size);
        match plain(self, at) {
            Err(PictureError::UnsupportedContent) => {
                let mut refused = None;
                let moved = self.make_and_move_in(at, |document, blank| {
                    plain(document, blank).map(|_| ()).map_err(|error| {
                        refused = Some(error);
                        EditDocumentError::UnsupportedContent
                    })
                });
                moved.map(|control| PictureAddress { anchor: at.paragraph, control }).map_err(|error| match error {
                    EditDocumentError::RecoveryFailed => PictureError::RecoveryFailed,
                    EditDocumentError::InvalidRange => PictureError::InvalidPosition,
                    EditDocumentError::ParagraphNotFound => PictureError::ParagraphNotFound,
                    EditDocumentError::UnsupportedContent => refused.unwrap_or(PictureError::UnsupportedContent),
                    _ => PictureError::UpdateFailed,
                })
            }
            done => done,
        }
    }

    fn insert_plain_inline_image(
        &mut self,
        at: TextPosition,
        width: PageLength,
        height: PageLength,
        bytes: &[u8],
        extension: &'static str,
        natural_size: fn(&[u8]) -> Result<(u32, u32), PictureError>,
    ) -> Result<PictureAddress, PictureError> {
        let paragraph = structurally_editable_paragraph(&self.core, at.paragraph).map_err(|error| match error {
            EditDocumentError::ParagraphNotFound => PictureError::ParagraphNotFound,
            _ => PictureError::UnsupportedContent,
        })?;
        let start = paragraph.text.get(..at.byte).ok_or(PictureError::InvalidPosition)?.chars().count();
        let styles = character_shapes(paragraph).ok_or(PictureError::UnsupportedContent)?;
        let count = paragraph.char_count.checked_add(8).ok_or(PictureError::UnsupportedContent)?;

        let document = self.core.document();
        let section = &document.sections[at.paragraph.section];
        let settings = self.section_page_setup(at.paragraph.section).map_err(|_| PictureError::InvalidSize)?;
        if !super::page_setup::valid_geometry(settings) {
            return Err(PictureError::UnsupportedContent);
        }
        let area = PageAreas::from_page_def(&section.section_def.page_def).body_area;
        if width.0 == 0 || width.0 > area.width() as u32 || height.0 == 0 || height.0 > area.height() as u32 {
            return Err(PictureError::InvalidSize);
        }
        let (natural_width, natural_height) = natural_size(bytes)?;
        if document.bin_data_content.len() >= usize::from(u16::MAX)
            || document.bin_data_content.iter().any(|asset| asset.id == u16::MAX)
            || document.doc_info.bin_data_list.iter().any(|asset| asset.storage_id == u16::MAX)
        {
            return Err(PictureError::UnsupportedContent);
        }
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) || !doc_info_can_rebuild(document) {
            return Err(PictureError::UnsupportedContent);
        }
        expected.paragraphs[at.paragraph.paragraph].align_ctrl_data_records();
        let resource_state = document_resource_state(document);
        let neighbors = other_section_state(document, at.paragraph.section);
        let new_asset_position = document.bin_data_content.len() as u16 + 1;
        let BodyParagraph { section, paragraph } = at.paragraph;
        let mut address = None;
        self.atomic_edit(|core| {
            core.insert_picture_native(section, paragraph, start, &[], bytes, width.0, height.0,
                natural_width, natural_height, extension, "", None, None)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let parent = body_paragraph(core, at.paragraph).ok_or(EditDocumentError::EditFailed)?;
            let control = parent.controls.iter().position(|node| matches!(node, Control::Picture(_)))
                .ok_or(EditDocumentError::EditFailed)?;
            core.set_picture_properties_native(section, paragraph, control, r#"{"treatAsChar":true}"#)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let target = PictureAddress { anchor: at.paragraph, control };
            let picture = body_picture(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            let parent = body_paragraph(core, at.paragraph).ok_or(EditDocumentError::EditFailed)?;
            if !picture.common.treat_as_char || picture.common.width != width.0 || picture.common.height != height.0
                || picture.img_dim != (natural_width * 75, natural_height * 75)
                || picture.image_attr.bin_data_id != new_asset_position
                || parent.control_text_positions().get(control) != Some(&start)
                || parent.char_count != count || character_shapes(parent).as_ref() != Some(&styles)
                || !reconstructed_section_matches(expected, &core.document().sections[section], target)
                || other_section_state(core.document(), section) != neighbors
                || resource_state_without_new_asset(core.document()).as_ref() != Some(&resource_state)
                || !inserted_asset_matches(core, new_asset_position, bytes, extension)
                || !fits_body_layout(core, target, (width, height))?
            {
                return Err(EditDocumentError::EditFailed);
            }
            // Hangul 2024 numbers a new picture as a picture (12-14: numberingType="PICTURE",
            // HWP attribute bits 26-28 = 1), so its 캡션 넣기 reads 그림 n.
            if let Some(Control::Picture(picture)) = core.document_mut().sections[section].paragraphs[paragraph].controls.get_mut(control) {
                picture.common.numbering_type = ::rhwp::model::shape::ObjectNumberingType::Picture;
                picture.common.attr = (picture.common.attr & !(0x7 << 26)) | (1 << 26);
            }
            address = Some(target);
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => PictureError::RecoveryFailed,
            _ => PictureError::UpdateFailed,
        })?;
        address.ok_or(PictureError::UpdateFailed)
    }
}

pub(super) fn validate_static_png(bytes: &[u8]) -> Result<(u32, u32), PictureError> {
    if bytes.len() > MAX_PNG_BYTES {
        return Err(PictureError::ImageLimit);
    }
    let invalid = PictureError::InvalidPng;
    let chunks = bytes.strip_prefix(PNG_SIGNATURE).ok_or(invalid)?;
    if chunks.get(..8) != Some(b"\0\0\0\x0dIHDR") {
        return Err(invalid);
    }
    let width = u32::from_be_bytes(chunks.get(8..12).ok_or(invalid)?.try_into().map_err(|_| invalid)?);
    let height = u32::from_be_bytes(chunks.get(12..16).ok_or(invalid)?.try_into().map_err(|_| invalid)?);
    if width == 0 || height == 0 {
        return Err(invalid);
    }
    if width > MAX_PNG_SIDE || height > MAX_PNG_SIDE {
        return Err(PictureError::ImageLimit);
    }
    let mut tail = chunks;
    loop {
        let len = u32::from_be_bytes(tail.get(..4).ok_or(invalid)?.try_into().map_err(|_| invalid)?) as usize;
        let name = tail.get(4..8).ok_or(invalid)?;
        tail = tail.get(len.checked_add(12).ok_or(invalid)?..).ok_or(invalid)?;
        match name {
            b"acTL" | b"fcTL" | b"fdAT" => return Err(PictureError::UnsupportedContent),
            b"IEND" if len == 0 && tail.is_empty() => break,
            b"IEND" => return Err(invalid),
            _ => {}
        }
    }

    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), png::Limits { bytes: MAX_DECODED_BYTES });
    decoder.set_ignore_text_chunk(true);
    decoder.set_transformations(png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| invalid)?;
    let size = reader.output_buffer_size().filter(|&size| size <= MAX_DECODED_BYTES).ok_or(PictureError::ImageLimit)?;
    let frame = reader.next_frame(&mut vec![0; size]).map_err(|_| invalid)?;
    reader.finish().map_err(|_| invalid)?;
    if (frame.width, frame.height) != (width, height) {
        return Err(invalid);
    }
    Ok((width, height))
}

fn body_picture(core: &DocumentCore, address: PictureAddress) -> Result<&Picture, PictureError> {
    let paragraph = body_paragraph(core, address.anchor).ok_or(PictureError::ParagraphNotFound)?;
    match paragraph.controls.get(address.control) {
        Some(Control::Picture(picture)) => Ok(picture),
        _ => Err(PictureError::PictureNotFound),
    }
}

pub(super) fn preview_picture(
    core: &DocumentCore, node: &RenderNode, image: &ImageNode, clip: Rect, budget: &mut usize,
) -> Option<PagePicture> {
    let full_image = match image.crop {
        None => true,
        Some((0, 0, right, bottom)) if right > 0 && bottom > 0 => {
            image.original_size_hu.is_none_or(|size| size == (right as u32, bottom as u32))
        }
        Some(_) => false,
    };
    if *budget == 0 || !full_image || image.fill_mode.is_some() || image.transform.has_transform()
        || !matches!(image.effect, ImageEffect::RealPic) || image.opacity != 1.0
        || image.brightness != 0 || image.contrast != 0 || image.effects.is_some() || image.header_footer_ref.is_some()
        || image.cell_context.is_some() || image.cell_index.is_some()
    {
        return None;
    }
    let address = PictureAddress {
        anchor: BodyParagraph { section: image.section_index?, paragraph: image.para_index? },
        control: image.control_index?,
    };
    let picture = body_picture(core, address).ok()?;
    let inline = picture.common.treat_as_char;
    // The native preview paints PNGs before text and can faithfully show this floating layer.
    // Pictures beside or over the text are painted in the same layer.
    let bounds = page_rect(image.paint_bbox(&node.bbox));
    let visible = intersect_rects(bounds, clip)?;
    if (visible.width - bounds.width).abs() > 0.02 || (visible.height - bounds.height).abs() > 0.02 {
        return None;
    }
    let asset = picture_asset(core, picture.image_attr.bin_data_id)?;
    // A linked picture whose file was not found shows its place, as in Hangul.
    if picture.image_attr.external_path.is_some() && asset.data.is_empty() {
        return Some(PagePicture { address, inline, bounds, png: super::picture_tools::missing_picture_png() });
    }
    let data = asset.data.load_limited_shared((*budget).min(MAX_PNG_BYTES))?;
    // NR-23 4차: an embedded JPEG, BMP or TIFF is shown through the engine's PNG conversion.
    let png = if data.starts_with(PNG_SIGNATURE) {
        data.as_ref().to_vec()
    } else {
        formats::preview_png(&asset.extension, data.as_ref())?
    };
    *budget = budget.checked_sub(data.len().max(png.len()))?;
    Some(PagePicture { address, inline, bounds, png })
}

fn picture_asset(core: &DocumentCore, position: u16) -> Option<&::rhwp::model::bin_data::BinDataContent> {
    core.document().bin_data_content.get(usize::from(position.checked_sub(1)?))
}

fn inserted_asset_matches(core: &DocumentCore, position: u16, bytes: &[u8], extension: &str) -> bool {
    let Some(asset) = picture_asset(core, position) else { return false };
    let Some(record) = core.document().doc_info.bin_data_list.last() else { return false };
    record.data_type == BinDataType::Embedding && record.storage_id == asset.id && asset.extension == extension
        && asset.data.load_limited_shared(MAX_PNG_BYTES).is_some_and(|data| data.as_ref() == bytes)
}

fn reconstructed_section_matches(mut expected: Section, after: &Section, target: PictureAddress) -> bool {
    let mut actual = copy_section_model(after);
    let parent = &mut actual.paragraphs[target.anchor.paragraph];
    parent.controls.remove(target.control);
    if parent.ctrl_data_records.get(target.control).is_none_or(Option::is_some) {
        return false;
    }
    parent.ctrl_data_records.remove(target.control);
    let baseline = &mut expected.paragraphs[target.anchor.paragraph];
    baseline.char_count = parent.char_count;
    baseline.char_offsets.clone_from(&parent.char_offsets);
    baseline.char_shapes.clone_from(&parent.char_shapes);
    for (expected, actual) in expected.paragraphs.iter_mut().zip(&actual.paragraphs) {
        expected.line_segs.clone_from(&actual.line_segs);
        expected.layout_only_fill_lines = actual.layout_only_fill_lines;
        expected.hwpx_axis_shift = actual.hwpx_axis_shift;
    }
    section_model_digest(&expected) == section_model_digest(&actual)
}

fn fits_body_layout(core: &DocumentCore, address: PictureAddress, size: (PageLength, PageLength)) -> Result<bool, EditDocumentError> {
    fits_body_picture(core, address, size, None)
}

/// Opt-in diagnosis of a rejected inline PNG resize: set `RHWP_WRAP_TRACE_PICTURE_RESIZE`
/// to print which post-edit check failed and, for a section model change, which
/// paragraph fields differ. Nothing is printed otherwise.
fn trace_resize_rejection(failed: &[&str], expected: &Section, actual: &Section) {
    if std::env::var_os("RHWP_WRAP_TRACE_PICTURE_RESIZE").is_none() {
        return;
    }
    if failed.is_empty() {
        eprintln!("inline PNG resize rejected: the resized picture is not the single visible preview of the same PNG");
        return;
    }
    eprintln!("inline PNG resize rejected: failed checks {failed:?}");
    if !failed.contains(&"section_model") {
        return;
    }
    let fields = |value: serde_json::Value| match value {
        serde_json::Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    if serde_json::to_value(&expected.section_def).ok() != serde_json::to_value(&actual.section_def).ok() {
        eprintln!("  section_def differs");
    }
    if expected.paragraphs.len() != actual.paragraphs.len() {
        eprintln!("  paragraph count {} -> {}", expected.paragraphs.len(), actual.paragraphs.len());
    }
    for (index, (before, after)) in expected.paragraphs.iter().zip(&actual.paragraphs).enumerate() {
        let (before, after) = (
            fields(serde_json::to_value(before).unwrap_or_default()),
            fields(serde_json::to_value(after).unwrap_or_default()),
        );
        let differing: Vec<_> = before.iter().filter(|(key, value)| after.get(*key) != Some(*value))
            .map(|(key, _)| key.as_str()).collect();
        if !differing.is_empty() {
            eprintln!("  paragraph {index} fields {differing:?}");
        }
    }
}

/// Opt-in diagnosis of a rejected preview check: prints, for every render node of the picture,
/// the values `check_picture_box` and `preview_picture` read, and what the preview returns.
fn trace_picture_preview(core: &DocumentCore, address: PictureAddress, size: (PageLength, PageLength), png: &[u8]) {
    if std::env::var_os("RHWP_WRAP_TRACE_PICTURE_RESIZE").is_none() {
        return;
    }
    let (PageLength(width), PageLength(height)) = size;
    eprintln!("  requested {width}x{height} HU = {:.2}x{:.2} pt, source PNG {} bytes",
        f64::from(width) / 75.0, f64::from(height) / 75.0, png.len());
    if let Ok(picture) = body_picture(core, address) {
        eprintln!("  model common {}x{} current {}x{} original {}x{} crop {:?} img_dim {:?} padding {:?}",
            picture.common.width, picture.common.height,
            picture.shape_attr.current_width, picture.shape_attr.current_height,
            picture.shape_attr.original_width, picture.shape_attr.original_height,
            picture.render_crop_rect(), picture.img_dim,
            (picture.padding.left, picture.padding.top, picture.padding.right, picture.padding.bottom));
    }
    for index in 0..core.page_count() {
        match core.build_page_render_tree(index) {
            Ok(tree) => trace_picture_nodes(core, &tree.root, address, png, None, index),
            Err(_) => eprintln!("  page {index}: no render tree"),
        }
    }
}

fn trace_picture_nodes(
    core: &DocumentCore, node: &RenderNode, address: PictureAddress, png: &[u8], body: Option<Rect>, page: u32,
) {
    let body = match &node.node_type {
        RenderNodeType::Body { clip_rect } => {
            let bounds = page_rect(node.bbox);
            let clip = clip_rect.as_ref().map(|clip| page_rect(*clip));
            eprintln!("  page {page}: body {bounds:?} clip {clip:?}");
            clip.and_then(|clip| intersect_rects(bounds, clip)).or(Some(bounds))
        }
        RenderNodeType::Image(image) if image.section_index == Some(address.anchor.section)
            && image.para_index == Some(address.anchor.paragraph)
            && image.control_index == Some(address.control) => {
                eprintln!("  page {page}: image visible {} editor_only {} bbox {:?} paint {:?} crop {:?} reference {:?}",
                    node.visible, node.editor_only, page_rect(node.bbox), page_rect(image.paint_bbox(&node.bbox)),
                    image.crop, image.original_size_hu);
                eprintln!("    fill {:?} transform {} effect {:?} opacity {} brightness {} contrast {} header_footer {} cell {:?}",
                    image.fill_mode, image.transform.has_transform(), image.effect, image.opacity, image.brightness,
                    image.contrast, image.header_footer_ref.is_some(), image.cell_index);
                if let Some(body) = body {
                    let mut budget = MAX_PNG_BYTES;
                    let preview = preview_picture(core, node, image, body, &mut budget);
                    eprintln!("    preview {:?}", preview.map(|picture| {
                        (picture.address, picture.inline, picture.bounds, picture.png.len(), picture.png == png)
                    }));
                }
                return;
            }
        _ => body,
    };
    for child in &node.children {
        trace_picture_nodes(core, child, address, png, body, page);
    }
}

fn fits_body_picture(
    core: &DocumentCore, address: PictureAddress, size: (PageLength, PageLength), png: Option<&[u8]>,
) -> Result<bool, EditDocumentError> {
    let mut count = 0;
    for index in 0..core.page_count() {
        let tree = core.build_page_render_tree(index).map_err(|_| EditDocumentError::EditFailed)?;
        check_picture_box(core, &tree.root, address, size, png, None, &mut count)?;
    }
    Ok(count == 1)
}

fn check_picture_box(
    core: &DocumentCore,
    node: &RenderNode,
    address: PictureAddress,
    size: (PageLength, PageLength),
    png: Option<&[u8]>,
    body: Option<Rect>,
    count: &mut usize,
) -> Result<(), EditDocumentError> {
    if !node.visible || node.editor_only {
        return Ok(());
    }
    let body = match &node.node_type {
        RenderNodeType::Body { clip_rect } => {
            let bounds = page_rect(node.bbox);
            match (png, clip_rect) {
                (Some(_), Some(clip)) => intersect_rects(bounds, page_rect(*clip)),
                _ => Some(bounds),
            }
        }
        RenderNodeType::Image(image) if image.section_index == Some(address.anchor.section)
            && image.para_index == Some(address.anchor.paragraph)
            && image.control_index == Some(address.control)
            && image.header_footer_ref.is_none() && image.cell_index.is_none()
            && image.fill_mode.is_none() => {
                let bbox = page_rect(node.bbox);
                let tolerance = 0.02;
                let (PageLength(width), PageLength(height)) = size;
                let body = body.ok_or(EditDocumentError::EditFailed)?;
                if (bbox.width - f64::from(width) / 75.0).abs() > tolerance
                    || (bbox.height - f64::from(height) / 75.0).abs() > tolerance
                    || bbox.x < body.x - tolerance || bbox.y < body.y - tolerance
                    || bbox.x + bbox.width > body.x + body.width + tolerance
                    || bbox.y + bbox.height > body.y + body.height + tolerance
                {
                    return Err(EditDocumentError::EditFailed);
                }
                if let Some(png) = png {
                    // The engine bounds the stored BinData stream, which in HWP is compressed and
                    // can be longer than the PNG it holds. Load with the PNG limit and compare bytes.
                    let mut budget = MAX_PNG_BYTES;
                    if !preview_picture(core, node, image, body, &mut budget)
                        .is_some_and(|picture| picture.inline && picture.address == address && picture.png == png
                            && (picture.bounds.width - bbox.width).abs() <= tolerance
                            && (picture.bounds.height - bbox.height).abs() <= tolerance)
                    {
                        return Err(EditDocumentError::EditFailed);
                    }
                }
                *count += 1;
                return Ok(());
            }
        _ => body,
    };
    for child in &node.children {
        check_picture_box(core, child, address, size, png, body, count)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const SECOND: BodyParagraph = BodyParagraph { section: 0, paragraph: 1 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn encode_pixel(rgb: [u8; 3]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&rgb).unwrap();
        writer.finish().unwrap();
        bytes
    }

    #[test]
    fn inserting_an_inline_picture_after_an_astral_scalar_keeps_an_earlier_asset() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        document.inner.core.split_paragraph_native(0, 0, 3, None).unwrap();
        document.inner.core.insert_text_native(0, 1, 0, "이웃본문").unwrap();
        let other = encode_pixel([245, 0, 34]);
        let existing = document.insert_inline_png(TextPosition { paragraph: SECOND, byte: 0 }, PageLength(750), PageLength(750), &other).unwrap();
        let png = encode_pixel([0, 9, 245]);
        let position = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        let size = (PageLength(1_800), PageLength(1_200));
        let picture = document.insert_inline_png(position, size.0, size.1, &png).unwrap();
        assert_eq!(picture.anchor, FIRST);
        assert_eq!(document.body_png_picture(existing).unwrap().png, other);
        for format in FORMATS {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let own = reopened.pictures_in_paragraph(FIRST).unwrap()[0];
            let previous = reopened.pictures_in_paragraph(SECOND).unwrap()[0];
            assert_eq!(reopened.body_png_picture(own).unwrap().png, png);
            assert_eq!(reopened.body_png_picture(previous).unwrap().png, other);
            assert_eq!(reopened.paragraph_text(SECOND).unwrap(), "이웃본문");
            let core = &reopened.inner.core;
            assert_eq!(body_paragraph(core, FIRST).unwrap().control_text_positions()[own.control], 2);
            assert!(fits_body_layout(core, own, size).unwrap());
        }
    }

    #[test]
    fn resize_inline_png_preserves_the_selected_preview_in_both_formats() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        seed.inner.core.split_paragraph_native(0, 0, 3, None).unwrap();
        seed.inner.core.insert_text_native(0, 1, 0, "이웃").unwrap();
        let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        let png = encode_pixel([0, 9, 245]);
        let color_adjusted = encode_pixel([245, 100, 34]);
        let target = seed.insert_inline_png(at, PageLength(1_800), PageLength(1_200), &png).unwrap();
        let unsupported = seed.insert_inline_png(
            TextPosition { paragraph: SECOND, byte: 0 }, PageLength(750), PageLength(750), &color_adjusted,
        ).unwrap();
        seed.inner.core.set_picture_properties_native(0, 1, unsupported.control, r#"{"brightness":40}"#).unwrap();
        let (width, height) = (PageLength(2_250), PageLength(1_500));

        for format in FORMATS {
            let source = seed.encode(format).unwrap();
            let mut document = open_document(&source).unwrap();
            let original = document.encode(format).unwrap();
            let checkpoint = document.checkpoint().unwrap();
            let baseline = document.layout(crate::PageRange(0..1)).unwrap();
            assert_eq!(baseline.pages[0].pictures.iter().map(|picture| picture.address).collect::<Vec<_>>(), [target]);
            let neighbor = document.body_png_picture(unsupported).unwrap();
            assert_eq!(neighbor.png, color_adjusted);
            assert_eq!(document.resize_inline_png(unsupported, width, height), Err(PictureError::UpdateFailed));
            assert_eq!(document.resize_inline_png(target, PageLength(0), height), Err(PictureError::InvalidSize));
            let invalid = PictureAddress { control: usize::MAX, ..target };
            assert_eq!(document.resize_inline_png(invalid, width, height), Err(PictureError::PictureNotFound));
            assert_eq!(document.layout(crate::PageRange(0..1)).unwrap(), baseline);
            assert_eq!(document.encode(format).unwrap(), original);

            document.resize_inline_png(target, width, height).unwrap();
            let saved = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(saved.body_picture_anchor(target), Ok(at));
            assert_eq!(saved.paragraph_text(FIRST).unwrap(), "앞🙂뒤");
            assert_eq!(saved.body_png_picture(unsupported), Ok(neighbor));
            let picture = saved.body_png_picture(target).unwrap();
            assert_eq!((picture.png, picture.width, picture.height), (png.clone(), width, height));
            let layout = saved.layout(crate::PageRange(0..1)).unwrap();
            let [visible] = layout.pages[0].pictures.as_slice() else { panic!("expected the selected PNG"); };
            assert_eq!(visible.address, target);
            assert_eq!((visible.bounds.width, visible.bounds.height), (30.0, 20.0));
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
            assert_eq!(open_document(&source).unwrap().encode(format).unwrap(), original);
        }
    }

    // The three tests below separate the differences between
    // `resize_inline_png_preserves_the_selected_preview_in_both_formats` (passing) and the
    // integration test `inline_png_selection_and_resize_preserve_source_and_neighbor_text_styles`
    // (failing with `UpdateFailed`): a 2×1 PNG, bold and italic neighbor runs, and an insertion
    // into a document that was already reopened. Each keeps the same resize contract.

    fn encode_wide_pixels() -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[8, 64, 255, 7, 12, 184]).unwrap();
        writer.finish().unwrap();
        bytes
    }

    fn resize_after_reopen(seed: &crate::Document, at: TextPosition, png: &[u8], insert_after_reopen: bool) {
        let (width, height) = (PageLength(2_250), PageLength(1_500));
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let target = if insert_after_reopen {
                let target = document.insert_inline_png(at, PageLength(1_800), PageLength(1_200), png).unwrap();
                document = open_document(&document.encode(format).unwrap()).unwrap();
                target
            } else {
                document.pictures_in_paragraph(at.paragraph).unwrap()[0]
            };
            assert_eq!(document.resize_inline_png(target, width, height), Ok(()), "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let picture = reopened.body_png_picture(target).unwrap();
            assert_eq!((picture.width, picture.height, picture.png.as_slice()), (width, height, png), "{format:?}");
        }
    }

    #[test]
    fn resize_inline_png_accepts_a_wide_png_in_plain_text() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        let png = encode_wide_pixels();
        seed.insert_inline_png(at, PageLength(1_800), PageLength(1_200), &png).unwrap();
        resize_after_reopen(&seed, at, &png, false);
    }

    #[test]
    fn resize_inline_png_accepts_an_insertion_into_a_reopened_document() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        resize_after_reopen(&seed, at, &encode_pixel([0, 9, 245]), true);
    }

    #[test]
    fn resize_inline_png_accepts_bold_and_italic_neighbor_runs() {
        use crate::{CharacterFormat, FontSlant, FontWeight, TextRange};
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        seed.set_body_character_format(TextRange { paragraph: FIRST, bytes: 0.."앞".len() }, CharacterFormat {
            weight: Some(FontWeight::Bold), slant: None,
        }).unwrap();
        seed.set_body_character_format(TextRange { paragraph: FIRST, bytes: "앞🙂".len().."앞🙂뒤".len() }, CharacterFormat {
            weight: None, slant: Some(FontSlant::Italic),
        }).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        let png = encode_pixel([0, 9, 245]);
        seed.insert_inline_png(at, PageLength(1_800), PageLength(1_200), &png).unwrap();
        resize_after_reopen(&seed, at, &png, false);
    }

    #[test]
    fn nonfitting_inline_picture_rolls_back_asset_registration_and_paragraph() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let png = encode_pixel([0, 9, 245]);
        document.inner.core.insert_text_native(0, 0, 0, "앞🙂뒤").unwrap();
        document.inner.core.apply_para_format_native(0, 0, r#"{"marginLeft":8000}"#).unwrap();
        let setup = document.section_page_setup(0).unwrap();
        let width = setup.paper_width.0 - setup.margins.left.0 - setup.margins.right.0 - setup.margins.gutter.0;
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        assert_eq!(document.insert_inline_png(at, PageLength(width), PageLength(1_500), &png), Err(PictureError::UpdateFailed));
        assert!(document.pictures_in_paragraph(FIRST).unwrap().is_empty());
        assert!(document.inner.core.document().bin_data_content.is_empty());
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);
    }
}
