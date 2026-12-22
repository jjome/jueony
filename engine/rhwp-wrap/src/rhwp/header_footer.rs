use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section},
    header_footer::{Footer, Header, HeaderFooterApply},
    paragraph::Paragraph,
    raw_provenance::{bytes_digest, record_digest, section_model_digest},
    style::{Alignment, CharShapeMods, ParaShapeMods, ParagraphTextDirection},
};
use ::rhwp::DocumentCore;
use ::rhwp::renderer::render_tree::{HeaderFooterKind as RenderedStoryKind, RenderNode, RenderNodeType};
use ::rhwp::serializer::doc_info::serialize_char_shape;
use std::ops::Range;

use super::preservation::{
    character_shapes, copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state,
    raw_section_can_rebuild,
};
use super::{has_unmapped_annotations, replacement_source, EngineDocument};
use super::paragraph_alignment::{raw_shape_can_rebuild, same_target_shape};
use crate::{AppliedHeaderFooterEdit, BodyParagraph, EditDocumentError, HeaderFooterAddress, HeaderFooterError, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate, ParagraphAlignment};

#[path = "header_footer_form.rs"]
mod form;
pub use form::{DirectStoryForm, DirectStoryFormParagraph, DirectStoryFormTarget};

impl EngineDocument {
    pub(crate) fn page_header_footer(
        &self, page: u32, kind: HeaderFooterKind, direct_only: bool,
    ) -> Result<Option<HeaderFooterAddress>, HeaderFooterError> {
        if page >= self.core.page_count() {
            return Err(HeaderFooterError::PageNotFound);
        }
        let tree = self.core.build_page_render_tree(page).map_err(|_| HeaderFooterError::UnsupportedContent)?;
        let rendered_kind = match kind {
            HeaderFooterKind::Header => RenderedStoryKind::Header,
            HeaderFooterKind::Footer => RenderedStoryKind::Footer,
        };
        let mut sources = tree.root.children.iter()
            .filter_map(|node| node.header_footer_source.as_ref())
            .filter(|(_, reference)| reference.kind == rendered_kind);
        let Some((section, source)) = sources.next() else { return Ok(None) };
        if sources.next().is_some() {
            return Err(HeaderFooterError::AmbiguousDeclaration);
        }
        // Pagination owns the physical page's section and displayed number.
        let page_info = self.core.get_page_info_native(page).map_err(|_| HeaderFooterError::UnsupportedContent)?;
        let page_info: serde_json::Value = serde_json::from_str(&page_info)
            .map_err(|_| HeaderFooterError::UnsupportedContent)?;
        let page_section = page_info.get("sectionIndex").and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok()).ok_or(HeaderFooterError::UnsupportedContent)?;
        let inherited = page_section != *section;
        if direct_only && inherited {
            return Ok(None);
        }
        let address = self.section_header_footers(*section)?.into_iter().find(|address| {
            address.kind == kind && address.anchor.paragraph == source.outer_para_index
                && address.control == source.outer_control_index
        }).ok_or(HeaderFooterError::UnsupportedContent)?;
        // The renderer can fall back to the other parity when inheriting a
        // story. It is not a valid editable or restorable owner on that page.
        if inherited && address.pages != HeaderFooterPages::All {
            let number = page_info.get("pageNumber").and_then(serde_json::Value::as_u64)
                .ok_or(HeaderFooterError::UnsupportedContent)?;
            if (number % 2 == 1) != (address.pages == HeaderFooterPages::Odd) {
                return Ok(None);
            }
        }
        Ok(Some(address))
    }

    pub(crate) fn section_header_footers(&self, index: usize) -> Result<Vec<HeaderFooterAddress>, HeaderFooterError> {
        let section = self.core.document().sections.get(index).ok_or(HeaderFooterError::SectionNotFound)?;
        let mut addresses: Vec<HeaderFooterAddress> = Vec::new();
        for (address, story) in direct_stories(section, index) {
            if !story.has_known_marker() {
                return Err(HeaderFooterError::UnsupportedContent);
            }
            if addresses.iter().any(|other| other.kind == address.kind && other.pages == address.pages) {
                return Err(HeaderFooterError::AmbiguousDeclaration);
            }
            addresses.push(address);
        }
        Ok(addresses)
    }

    pub(crate) fn header_footer_text(&self, address: HeaderFooterAddress) -> Result<&str, HeaderFooterError> {
        Ok(plain_paragraph(&self.core, address)?.text.as_str())
    }

    pub(crate) fn create_header_footer(
        &mut self,
        section_index: usize,
        kind: HeaderFooterKind,
        pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, HeaderFooterError> {
        self.create_header_footer_in(BodyParagraph { section: section_index, paragraph: 0 }, kind, pages)
    }

    /// Creates an empty header or footer whose control stands in the paragraph `anchor`, so it
    /// applies from that paragraph's page on, as one made at the caret does in Hangul 2024 (12-22).
    pub(crate) fn create_header_footer_in(
        &mut self,
        anchor: BodyParagraph,
        kind: HeaderFooterKind,
        pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, HeaderFooterError> {
        let section_index = anchor.section;
        let document = self.core.document();
        let section = document.sections.get(section_index).ok_or(HeaderFooterError::SectionNotFound)?;
        if direct_stories(section, section_index).any(|(address, _)| {
            address.kind == kind && (address.pages == pages || address.pages == HeaderFooterPages::All || pages == HeaderFooterPages::All)
        }) {
            return Err(HeaderFooterError::AlreadyDeclared);
        }
        if !supports_story_creation(section) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        for address in self.section_header_footers(section_index)? {
            plain_or_field_paragraph(&self.core, address)?;
        }

        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        let owner = expected.paragraphs.get_mut(anchor.paragraph).ok_or(HeaderFooterError::UnsupportedContent)?;
        let address = HeaderFooterAddress {
            anchor,
            control: owner.controls.len(),
            kind,
            pages,
        };
        // A representable extended HWP control occupies eight UTF-16 code units.
        // Predict its append-only delta and leave all original control slots intact.
        owner.char_count = owner.char_count.checked_add(8).ok_or(HeaderFooterError::UnsupportedContent)?;
        let area = story_text_area(&expected.section_def.page_def, kind);
        let owner = &mut expected.paragraphs[anchor.paragraph];
        owner.controls.push(empty_story(kind, pages, area));
        owner.align_ctrl_data_records();
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            core.create_header_footer_at_native(section_index, anchor.paragraph, kind == HeaderFooterKind::Header, page_marker(pages))
                .map_err(|_| EditDocumentError::EditFailed)?;
            verify_created_story(core, address, expected_section)?;

            let document = core.document();
            if other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => HeaderFooterError::RecoveryFailed,
            _ => HeaderFooterError::UpdateFailed,
        })?;
        Ok(address)
    }

    /// Creates a header or footer already holding one of Hangul's 머리말/꼬리말 마당 layouts: a page
    /// number, or a page number and the file name at opposite margins.
    pub(crate) fn create_header_footer_from_template(
        &mut self,
        section_index: usize,
        kind: HeaderFooterKind,
        pages: HeaderFooterPages,
        template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterAddress, HeaderFooterError> {
        let text = match template {
            HeaderFooterTemplate::Empty => return self.create_header_footer(section_index, kind, pages),
            HeaderFooterTemplate::PageNumberLeft | HeaderFooterTemplate::PageNumberCenter
            | HeaderFooterTemplate::PageNumberRight => "\u{15}",
            HeaderFooterTemplate::PageNumberAndFileName => "\u{15}\t\u{17}",
            HeaderFooterTemplate::FileNameAndPageNumber => "\u{17}\t\u{15}",
        };
        let document = self.core.document();
        let section = document.sections.get(section_index).ok_or(HeaderFooterError::SectionNotFound)?;
        if direct_stories(section, section_index).any(|(address, _)| {
            address.kind == kind && (address.pages == pages || address.pages == HeaderFooterPages::All || pages == HeaderFooterPages::All)
        }) {
            return Err(HeaderFooterError::AlreadyDeclared);
        }
        if !supports_story_creation(section) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        for address in self.section_header_footers(section_index)? {
            plain_or_field_paragraph(&self.core, address)?;
        }
        let address = HeaderFooterAddress {
            anchor: BodyParagraph { section: section_index, paragraph: 0 },
            control: section.paragraphs[0].controls.len(),
            kind,
            pages,
        };
        let neighbors = other_section_state(document, section_index);
        self.atomic_edit(|core| {
            core.apply_hf_template_native(section_index, kind == HeaderFooterKind::Header, page_marker(pages), template as u8)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let created = direct_stories(&document.sections[section_index], section_index)
                .find(|(found, _)| *found == address)
                .map(|(_, story)| story)
                .ok_or(EditDocumentError::EditFailed)?;
            let [paragraph] = created.paragraphs else { return Err(EditDocumentError::EditFailed) };
            if paragraph.text != text || other_section_state(document, section_index) != neighbors {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => HeaderFooterError::RecoveryFailed,
            _ => HeaderFooterError::UpdateFailed,
        })?;
        Ok(address)
    }

    pub(crate) fn delete_header_footer(&mut self, address: HeaderFooterAddress) -> Result<(), HeaderFooterError> {
        plain_paragraph(&self.core, address)?;
        let section_index = address.anchor.section;
        let document = self.core.document();
        let section = &document.sections[section_index];
        if address.anchor.paragraph != 0 || !supports_story_creation(section) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        let owner = &mut expected.paragraphs[0];
        let (attr, extra, text_ref, num_ref, list_attr) = match &owner.controls[address.control] {
            Control::Header(story) => (story.raw_attr, &story.raw_ctrl_extra, story.text_ref, story.num_ref, story.list_attr),
            Control::Footer(story) => (story.raw_attr, &story.raw_ctrl_extra, story.text_ref, story.num_ref, story.list_attr),
            _ => return Err(HeaderFooterError::StoryNotFound),
        };
        if attr & !3 != 0 || extra.iter().any(|&byte| byte != 0) || text_ref != 0 || num_ref != 0 || list_attr != 0
            || owner.ctrl_data_records.get(address.control).is_some_and(Option::is_some)
        {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        owner.char_count = owner.char_count.checked_sub(8).ok_or(HeaderFooterError::UnsupportedContent)?;
        owner.align_ctrl_data_records();
        owner.ctrl_data_records.remove(address.control);
        owner.controls.remove(address.control);
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            // The native command removes the control and repaginates. It leaves the
            // addressed CTRL_DATA slot behind, so remove that slot before invoking it.
            let owner = &mut core.document_mut().sections[section_index].paragraphs[0];
            owner.align_ctrl_data_records();
            owner.ctrl_data_records.remove(address.control);
            core.delete_header_footer_native(section_index, address.kind == HeaderFooterKind::Header, page_marker(address.pages))
                .map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let section = &document.sections[section_index];
            if section.raw_stream.is_some() || section_model_digest(section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => HeaderFooterError::RecoveryFailed,
            _ => HeaderFooterError::UpdateFailed,
        })
    }

    pub(crate) fn header_footer_alignment(&self, address: HeaderFooterAddress) -> Result<ParagraphAlignment, HeaderFooterError> {
        let shape = supported_story_shape(&self.core, address)?;
        Ok(match shape.alignment {
            Alignment::Justify => ParagraphAlignment::Justify,
            Alignment::Left => ParagraphAlignment::Left,
            Alignment::Right => ParagraphAlignment::Right,
            Alignment::Center => ParagraphAlignment::Center,
            Alignment::Distribute => ParagraphAlignment::Distribute,
            Alignment::Split => ParagraphAlignment::Split,
        })
    }

    pub(crate) fn center_header_footer(&mut self, address: HeaderFooterAddress) -> Result<bool, HeaderFooterError> {
        let current = supported_story_shape(&self.core, address)?;
        let index = address.anchor.section;
        let header = address.kind == HeaderFooterKind::Header;
        let marker = page_marker(address.pages);
        let document = self.core.document();
        let section = &document.sections[index];
        let info = &document.doc_info;
        if current.alignment == Alignment::Center {
            return Ok(false);
        }
        let desired = ParaShapeMods { alignment: Some(Alignment::Center), ..ParaShapeMods::default() }.apply_to(current);
        let existing = info.para_shapes.iter().position(|shape| shape == &desired);
        let expected_id = u16::try_from(existing.unwrap_or(info.para_shapes.len()))
            .map_err(|_| HeaderFooterError::UnsupportedContent)?;
        let expected_resources = if existing.is_some() {
            document_resource_state(document)
        } else {
            if !doc_info_can_rebuild(document) {
                return Err(HeaderFooterError::UnsupportedContent);
            }
            let mut expected = info.clone();
            expected.para_shapes.push(desired.clone());
            document_resource_state_with_doc_info(document, &expected)
        };
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        let mut formatted = remove_story_paragraph(&mut expected, address).ok_or(HeaderFooterError::StoryNotFound)?;
        formatted.para_shape_id = expected_id;
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, index);
        self.atomic_edit(|core| {
            core.apply_para_format_in_hf_native(index, header, marker, 0, r#"{"alignment":"center"}"#)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let actual = plain_paragraph(core, address).map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let mut section = copy_section_model(&document.sections[index]);
            formatted.line_segs.clone_from(&actual.line_segs);
            if actual.para_shape_id != expected_id
                || !document.doc_info.para_shapes.get(usize::from(expected_id)).is_some_and(|shape| same_target_shape(shape, &desired))
                || record_digest(&formatted) != record_digest(actual)
                || remove_story_paragraph(&mut section, address).is_none()
                || section_model_digest(&section) != expected_section
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != expected_resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => HeaderFooterError::RecoveryFailed,
            _ => HeaderFooterError::UpdateFailed,
        })?;
        Ok(true)
    }

    pub(crate) fn checked_style_order_header_footers(
        &self,
    ) -> Result<Vec<(HeaderFooterAddress, u8)>, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        self.check_style_reference_resources()?;
        let document = self.core.document();
        let [section] = document.sections.as_slice() else { return Err(unsupported); };
        let ordinary = |definition: &::rhwp::model::document::SectionDef| {
            definition.master_pages.is_empty()
                && definition.extra_child_records.is_empty()
                && definition.raw_ctrl_extra.iter().all(|&byte| byte == 0)
        };
        if self.core.page_count() != 1 || document.header.encrypted || document.header.distribution
            || document.doc_properties.page_start_num != 1 || section.section_def.page_num > 1
            || !ordinary(&section.section_def)
            || section.paragraphs.iter().any(|paragraph| {
                usize::from(paragraph.style_id) >= document.doc_info.styles.len()
                    || has_unmapped_annotations(paragraph) || super::has_unmapped_paragraph_metadata(paragraph)
                    || paragraph.text.chars().any(char::is_control)
                    || paragraph.ctrl_data_records.iter().any(Option::is_some)
                    || paragraph.controls.iter().any(|control| match control {
                        Control::SectionDef(definition) => !ordinary(definition),
                        Control::ColumnDef(columns) => columns.column_count != 1,
                        Control::Header(_) | Control::Footer(_) => false,
                        _ => true,
                    })
            })
        {
            return Err(unsupported);
        }
        let addresses = self.section_header_footers(0).map_err(|_| unsupported)?;
        if addresses.is_empty() {
            return Err(unsupported);
        }
        addresses.into_iter().map(|address| {
            // The section's declarations reject duplicate kind/parity pairs.
            // Requiring odd parity admits at most one header and one footer.
            if address.pages != HeaderFooterPages::Odd
                || self.page_header_footer(0, address.kind, true).map_err(|_| unsupported)? != Some(address)
                || !story_renders_in_one_line(&self.core, address)
            {
                return Err(unsupported);
            }
            let paragraph = plain_paragraph(&self.core, address).map_err(|_| unsupported)?;
            let declaration = document.doc_info.styles.get(usize::from(paragraph.style_id)).ok_or(unsupported)?;
            if declaration.style_type != 0 || paragraph.line_segs.len() != 1
                || paragraph.line_segs[0].line_height <= 0
                || paragraph.ctrl_data_records.iter().any(Option::is_some)
                || super::has_unmapped_paragraph_metadata(paragraph)
            {
                return Err(unsupported);
            }
            Ok((address, paragraph.style_id))
        }).collect()
    }

    pub(crate) fn direct_odd_header_style_alignment(
        &self, address: HeaderFooterAddress, id: u8,
    ) -> Result<(u16, ParagraphAlignment), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        self.check_style_reference_resources()?;
        self.opened_format.ok_or(unsupported)?;
        let document = self.core.document();
        let [section] = document.sections.as_slice() else { return Err(unsupported); };
        let plain_definition = |definition: &::rhwp::model::document::SectionDef| {
            definition.master_pages.is_empty()
                && definition.extra_child_records.is_empty()
                && definition.raw_ctrl_extra.iter().all(|&byte| byte == 0)
        };
        if address.anchor.section != 0 || address.kind != HeaderFooterKind::Header
            || address.pages != HeaderFooterPages::Odd || document.header.encrypted || document.header.distribution
            || self.core.page_count() != 1 || document.doc_properties.page_start_num != 1
            || section.section_def.page_num > 1 || !plain_definition(&section.section_def)
            || section.paragraphs.iter().any(|paragraph| {
                paragraph.style_id == id
                    || usize::from(paragraph.style_id) >= document.doc_info.styles.len()
                    || super::has_unmapped_paragraph_metadata(paragraph)
                    || has_unmapped_annotations(paragraph) || paragraph.text.chars().any(char::is_control)
                    || paragraph.ctrl_data_records.iter().any(Option::is_some)
                    || paragraph.controls.iter().any(|control| match control {
                        Control::SectionDef(definition) => !plain_definition(definition),
                        Control::ColumnDef(columns) => columns.column_count != 1,
                        Control::Header(_) => false,
                        _ => true,
                    })
            })
            || self.section_header_footers(0).map_err(|_| unsupported)?.as_slice() != [address]
        {
            return Err(unsupported);
        }
        let paragraph = plain_paragraph(&self.core, address).map_err(|_| unsupported)?;
        let current = supported_story_shape(&self.core, address).map_err(|_| unsupported)?;
        let style = document.doc_info.styles.get(usize::from(id)).ok_or(unsupported)?;
        if id == 0 || style.style_type != 0
            || paragraph.style_id != id || paragraph.para_shape_id != style.para_shape_id
            || paragraph.line_segs.len() != 1 || paragraph.line_segs[0].line_height <= 0
            || paragraph.ctrl_data_records.iter().any(Option::is_some)
            || super::has_unmapped_paragraph_metadata(paragraph)
        {
            return Err(unsupported);
        }
        Ok((style.para_shape_id, super::paragraph_alignment::public_alignment(current.alignment)))
    }

    pub(crate) fn set_direct_odd_header_style_alignment(
        &mut self, address: HeaderFooterAddress, id: u8, expected_shape: u16, alignment: ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let (shape, _) = self.direct_odd_header_style_alignment(address, id)?;
        if shape != expected_shape { return Err(unsupported); }
        let format = self.opened_format.ok_or(unsupported)?;
        let document = self.core.document();
        let section = &document.sections[0];
        let paragraph = plain_paragraph(&self.core, address).map_err(|_| unsupported)?;
        let current = &document.doc_info.para_shapes[usize::from(shape)];
        let requested = match alignment {
            ParagraphAlignment::Left => Alignment::Left,
            ParagraphAlignment::Center => Alignment::Center,
            ParagraphAlignment::Right => Alignment::Right,
            _ => return Err(unsupported),
        };
        let (before_page, before_run) = direct_style_header_layout(self, address, &paragraph.text)?;
        if current.alignment == requested { return Ok(false); }
        let desired = ParaShapeMods { alignment: Some(requested), ..Default::default() }.apply_to(current);
        let mut predicted = copy_section_model(section);
        if !raw_section_can_rebuild(section, &predicted) { return Err(unsupported); }
        let mut planned = document.clone();
        let replacement = super::paragraph_alignment::stage_alignment_shape(&mut planned.doc_info, id, format, desired)?;
        let Control::Header(header) = &mut predicted.paragraphs[address.anchor.paragraph].controls[address.control] else {
            return Err(unsupported);
        };
        header.paragraphs[0].para_shape_id = replacement;
        let section_digest = section_model_digest(&predicted);
        planned.sections[0].paragraphs[address.anchor.paragraph].controls[address.control] =
            predicted.paragraphs[address.anchor.paragraph].controls[address.control].clone();
        planned.sections[0].raw_stream = None;
        let expected_resources = document_resource_state(&planned);
        let mut staged = crate::new_document(crate::NewDocument::default()).map_err(|_| failed)?;
        staged.inner.core.set_document(planned);
        let copy = staged.encode(format).map_err(|_| failed)?;
        let reopened = crate::open_document(&copy).map_err(|_| failed)?;
        for candidate in [&staged.inner, &reopened.inner] {
            let (after_page, mut after_run) = direct_style_header_layout(candidate, address, &paragraph.text)?;
            let delta = (after_run.bounds.x - before_run.bounds.x).abs();
            after_run.bounds.x = before_run.bounds.x;
            let result = candidate.core.document();
            if !delta.is_finite() || delta < 1.0 || before_page != after_page || after_run != before_run
                || document_resource_state(result) != expected_resources
                || section_model_digest(&result.sections[0]) != section_digest
            {
                return Err(failed);
            }
        }
        self.atomic_edit(|core| {
            core.set_document(staged.inner.core.document().clone());
            if document_resource_state(core.document()) != expected_resources
                || section_model_digest(&core.document().sections[0]) != section_digest
            {
                return Err(failed);
            }
            Ok(true)
        })
    }

    pub(crate) fn header_footer_bold(&self, address: HeaderFooterAddress) -> Result<bool, HeaderFooterError> {
        Ok(supported_story_character_shape(&self.core, address)?.1.bold)
    }

    pub(crate) fn bold_header_footer(&mut self, address: HeaderFooterAddress) -> Result<bool, HeaderFooterError> {
        let (paragraph, shape) = supported_story_character_shape(&self.core, address)?;
        let index = address.anchor.section;
        let header = address.kind == HeaderFooterKind::Header;
        let marker = page_marker(address.pages);
        let document = self.core.document();
        let section = &document.sections[index];
        let info = &document.doc_info;
        if shape.bold {
            return Ok(false);
        }
        let length = paragraph.text.chars().count();
        let mut expected_model = EngineModel::default();
        expected_model.doc_info = info.clone();
        let mods = CharShapeMods { bold: Some(true), ..CharShapeMods::default() };
        let shape_id = expected_model.find_or_create_char_shape(paragraph.char_shapes[0].char_shape_id, &mods);
        if expected_model.doc_info.char_shapes.len() != info.char_shapes.len() && !doc_info_can_rebuild(document) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        let expected_resources = document_resource_state_with_doc_info(document, &expected_model.doc_info);
        let raw_doc_info = info.raw_stream.as_deref().map(bytes_digest);
        let doc_info_seal = info.raw_provenance.clone();
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        let mut formatted = remove_story_paragraph(&mut expected, address).ok_or(HeaderFooterError::StoryNotFound)?;
        formatted.char_shapes[0].char_shape_id = shape_id;
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, index);
        self.atomic_edit(|core| {
            core.apply_char_format_in_header_footer_native(index, header, marker, 0, 0, 0, length, r#"{"bold":true}"#)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let actual = plain_paragraph(core, address).map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let mut section = copy_section_model(&document.sections[index]);
            formatted.line_segs.clone_from(&actual.line_segs);
            if record_digest(&formatted) != record_digest(actual)
                || !story_renders_in_one_line(core, address)
                || remove_story_paragraph(&mut section, address).is_none()
                || section_model_digest(&section) != expected_section
                || other_section_state(document, index) != neighbors
                || document_resource_state(document) != expected_resources
                || document.doc_info.raw_stream.as_deref().map(bytes_digest) != raw_doc_info
                || document.doc_info.raw_provenance != doc_info_seal
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => HeaderFooterError::RecoveryFailed,
            _ => HeaderFooterError::UpdateFailed,
        })?;
        Ok(true)
    }

    pub(crate) fn replace_header_footer_text(
        &mut self,
        address: HeaderFooterAddress,
        bytes: Range<usize>,
        replacement: &str,
        single_line: bool,
    ) -> Result<AppliedHeaderFooterEdit, HeaderFooterError> {
        let paragraph = if single_line {
            supported_story_character_shape(&self.core, address)?.0
        } else {
            plain_paragraph(&self.core, address)?
        };
        let (before, selected) = replacement_source(&paragraph.text, &bytes, replacement).map_err(|error| match error {
            EditDocumentError::InvalidRange => HeaderFooterError::InvalidRange,
            _ => HeaderFooterError::UnsupportedContent,
        })?;
        let changed = selected != replacement;
        let result = AppliedHeaderFooterEdit { changed, caret_byte: bytes.start + replacement.len() };
        if !changed {
            return Ok(result);
        }
        let start = before.chars().count();
        let end = start + selected.chars().count();
        let new_end = start + replacement.chars().count();
        let mut expected_text = paragraph.text.clone();
        expected_text.replace_range(bytes, replacement);
        if single_line && (expected_text.trim().is_empty()
            || expected_text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')))
        {
            return Err(HeaderFooterError::UnsupportedContent);
        }

        let document = self.core.document();
        let section_index = address.anchor.section;
        let section = &document.sections[section_index];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        let before = remove_story_paragraph(&mut expected, address).ok_or(HeaderFooterError::UnsupportedContent)?;
        let before_styles = character_shapes(&before).ok_or(HeaderFooterError::UnsupportedContent)?;
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);

        self.atomic_edit(|core| {
            core.replace_range_in_header_footer_native(
                section_index, address.kind == HeaderFooterKind::Header, page_marker(address.pages),
                0, start, 0, end, replacement,
            ).map_err(|_| EditDocumentError::EditFailed)?;
            let updated = plain_paragraph(core, address).map_err(|_| EditDocumentError::EditFailed)?;
            let styles = character_shapes(updated).ok_or(EditDocumentError::EditFailed)?;
            if updated.text != expected_text
                || styles.get(..start) != before_styles.get(..start)
                || styles.get(new_end..) != before_styles.get(end..)
                || (single_line && (!updated.char_shapes.iter().map(|run| (run.start_pos, run.char_shape_id))
                    .eq(before.char_shapes.iter().map(|run| (run.start_pos, run.char_shape_id)))
                    || !story_renders_in_one_line(core, address)))
                || !paragraph_properties_preserved(before, updated)
            {
                return Err(EditDocumentError::EditFailed);
            }

            let document = core.document();
            let section = document.sections.get(section_index).ok_or(EditDocumentError::EditFailed)?;
            let mut section = copy_section_model(section);
            if remove_story_paragraph(&mut section, address).is_none()
                || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => HeaderFooterError::RecoveryFailed,
            _ => HeaderFooterError::UpdateFailed,
        })?;
        Ok(result)
    }
}

fn direct_style_header_layout(
    document: &EngineDocument, address: HeaderFooterAddress, text: &str,
) -> Result<(crate::Page, crate::PageTextRun), EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    if document.core.page_count() != 1 || text.is_empty()
        || document.page_header_footer(0, HeaderFooterKind::Header, true).map_err(|_| unsupported)? != Some(address)
        || !story_renders_in_one_line(&document.core, address)
    {
        return Err(unsupported);
    }
    let [mut page]: [crate::Page; 1] = document.layout(crate::PageRange(0..1))
        .map_err(|_| unsupported)?.pages.try_into().map_err(|_| unsupported)?;
    let mut matching = page.text.iter().enumerate().filter(|(_, run)| run.text == text);
    let (index, _) = matching.next().ok_or(unsupported)?;
    if matching.next().is_some() { return Err(unsupported); }
    let header = page.text.remove(index);
    Ok((page, header))
}

fn story_renders_in_one_line(core: &DocumentCore, address: HeaderFooterAddress) -> bool {
    fn count_lines(node: &RenderNode) -> usize {
        usize::from(matches!(node.node_type, RenderNodeType::TextLine(_)))
            + node.children.iter().map(count_lines).sum::<usize>()
    }
    let kind = match address.kind {
        HeaderFooterKind::Header => RenderedStoryKind::Header,
        HeaderFooterKind::Footer => RenderedStoryKind::Footer,
    };
    let mut rendered = false;
    for page in 0..core.page_count() {
        let Ok(tree) = core.build_page_render_tree(page) else { return false };
        let mut matches = tree.root.children.iter().filter(|node| {
            node.header_footer_source.as_ref().is_some_and(|(section, source)| {
                *section == address.anchor.section && source.kind == kind
                    && source.outer_para_index == address.anchor.paragraph && source.outer_control_index == address.control
            })
        });
        if let Some(story) = matches.next() {
            if matches.next().is_some() || count_lines(story) != 1 {
                return false;
            }
            rendered = true;
        }
    }
    rendered
}

struct Story<'a> {
    kind: HeaderFooterKind,
    pages: HeaderFooterPages,
    raw_attr: u32,
    paragraphs: &'a [Paragraph],
}

impl<'a> Story<'a> {
    fn from_control(control: &'a Control) -> Option<Self> {
        let (kind, pages, raw_attr, paragraphs) = match control {
            Control::Header(header) => (HeaderFooterKind::Header, header.apply_to, header.raw_attr, &header.paragraphs),
            Control::Footer(footer) => (HeaderFooterKind::Footer, footer.apply_to, footer.raw_attr, &footer.paragraphs),
            _ => return None,
        };
        let pages = match pages {
            HeaderFooterApply::Both => HeaderFooterPages::All,
            HeaderFooterApply::Even => HeaderFooterPages::Even,
            HeaderFooterApply::Odd => HeaderFooterPages::Odd,
        };
        Some(Self { kind, pages, raw_attr, paragraphs })
    }

    fn has_known_marker(&self) -> bool {
        // HWPX defines the applicability independently of its absent HWP attr.
        let stored = self.raw_attr & 0b11;
        stored == 0 || stored == u32::from(page_marker(self.pages))
    }
}

fn page_marker(pages: HeaderFooterPages) -> u8 {
    match pages {
        HeaderFooterPages::All => 0,
        HeaderFooterPages::Even => 1,
        HeaderFooterPages::Odd => 2,
    }
}

fn supports_story_creation(section: &Section) -> bool {
    let Some(owner) = section.paragraphs.first() else { return false };
    let definition = &section.section_def;
    if !definition.master_pages.is_empty()
        || !definition.extra_child_records.is_empty() || has_unmapped_annotations(owner)
        || owner.text.chars().any(char::is_control)
        || owner.ctrl_data_records.len() > owner.controls.len()
        || !owner.controls.iter().all(|control| match control {
            Control::ColumnDef(columns) => columns.column_count <= 1,
            Control::SectionDef(_) | Control::Header(_) | Control::Footer(_) => true,
            _ => false,
        })
    {
        return false;
    }
    let mut definitions = section.paragraphs.iter().enumerate().flat_map(|(index, paragraph)| {
        paragraph.controls.iter().filter_map(move |control| match control {
            Control::SectionDef(definition) => Some((index, definition.as_ref())),
            _ => None,
        })
    });
    let Some((0, owner_definition)) = definitions.next() else { return false };
    definitions.next().is_none() && record_digest(owner_definition) == record_digest(definition)
}

/// The text area Hangul 2024 gives a new 머리말/꼬리말: the body's width and its own margin
/// (12-22: 42520 × 4252 on A4 with 30 mm sides and a 15 mm header).
fn story_text_area(page: &::rhwp::model::page::PageDef, kind: HeaderFooterKind) -> (u32, u32) {
    let paper_width = if page.landscape { page.height } else { page.width };
    let width = paper_width.saturating_sub(page.margin_left).saturating_sub(page.margin_right).saturating_sub(page.margin_gutter);
    (width, if kind == HeaderFooterKind::Header { page.margin_header } else { page.margin_footer })
}

fn empty_story(kind: HeaderFooterKind, pages: HeaderFooterPages, (text_width, text_height): (u32, u32)) -> Control {
    let apply_to = match pages {
        HeaderFooterPages::All => HeaderFooterApply::Both,
        HeaderFooterPages::Even => HeaderFooterApply::Even,
        HeaderFooterPages::Odd => HeaderFooterApply::Odd,
    };
    let raw_attr = u32::from(page_marker(pages));
    let paragraphs = vec![Paragraph::default()];
    match kind {
        HeaderFooterKind::Header => Control::Header(Box::new(Header { apply_to, raw_attr, paragraphs, text_width, text_height, ..Header::default() })),
        HeaderFooterKind::Footer => Control::Footer(Box::new(Footer { apply_to, raw_attr, paragraphs, text_width, text_height, ..Footer::default() })),
    }
}

fn verify_created_story(
    core: &DocumentCore,
    address: HeaderFooterAddress,
    expected: [u8; 32],
) -> Result<(), EditDocumentError> {
    let paragraph = plain_paragraph(core, address).map_err(|_| EditDocumentError::EditFailed)?;
    let section = &core.document().sections[address.anchor.section];
    if !paragraph.text.is_empty() || section_model_digest(section) != expected || section.raw_stream.is_some() {
        return Err(EditDocumentError::EditFailed);
    }
    Ok(())
}

fn direct_stories(section: &Section, index: usize) -> impl Iterator<Item = (HeaderFooterAddress, Story<'_>)> {
    section.paragraphs.iter().enumerate().flat_map(move |(paragraph, host)| {
        host.controls.iter().enumerate().filter_map(move |(control, node)| {
            let story = Story::from_control(node)?;
            let address = HeaderFooterAddress {
                anchor: BodyParagraph { section: index, paragraph }, control,
                kind: story.kind, pages: story.pages,
            };
            Some((address, story))
        })
    })
}

fn supported_story_character_shape(
    core: &DocumentCore, address: HeaderFooterAddress,
) -> Result<(&Paragraph, &::rhwp::model::style::CharShape), HeaderFooterError> {
    let paragraph = plain_paragraph(core, address)?;
    let [run] = paragraph.char_shapes.as_slice() else { return Err(HeaderFooterError::UnsupportedContent) };
    if paragraph.text.is_empty() || run.start_pos != 0 || paragraph.line_segs.len() > 1 {
        return Err(HeaderFooterError::UnsupportedContent);
    }
    let index = address.anchor.section;
    let header = address.kind == HeaderFooterKind::Header;
    let marker = page_marker(address.pages);
    core.stored_style_hf_state(index, header, marker)
        .map_err(|_| HeaderFooterError::UnsupportedContent)?;
    if !story_renders_in_one_line(core, address) {
        return Err(HeaderFooterError::UnsupportedContent);
    }
    let document = core.document();
    let section = &document.sections[index];
    let shape = document.doc_info.char_shapes.get(run.char_shape_id as usize).ok_or(HeaderFooterError::UnsupportedContent)?;
    if document.header.distribution || document.header.encrypted
        || shape.raw_data.as_deref().is_some_and(|raw| raw != serialize_char_shape(shape))
    {
        return Err(HeaderFooterError::UnsupportedContent);
    }
    Ok((paragraph, shape))
}

fn supported_story_shape(
    core: &DocumentCore, address: HeaderFooterAddress,
) -> Result<&::rhwp::model::style::ParaShape, HeaderFooterError> {
    let paragraph = plain_paragraph(core, address)?;
    let index = address.anchor.section;
    core.stored_style_hf_state(index, address.kind == HeaderFooterKind::Header, page_marker(address.pages))
        .map_err(|_| HeaderFooterError::UnsupportedContent)?;
    let document = core.document();
    let section = &document.sections[index];
    let shape = document.doc_info.para_shapes.get(usize::from(paragraph.para_shape_id))
        .ok_or(HeaderFooterError::UnsupportedContent)?;
    if document.header.distribution || document.header.encrypted
        || matches!(shape.hwpx_text_direction, Some(ParagraphTextDirection::Rtl | ParagraphTextDirection::Unknown(_)))
        || !raw_shape_can_rebuild(shape)
    {
        return Err(HeaderFooterError::UnsupportedContent);
    }
    Ok(shape)
}

pub(super) fn plain_paragraph(core: &DocumentCore, target: HeaderFooterAddress) -> Result<&Paragraph, HeaderFooterError> {
    let section = core.document().sections.get(target.anchor.section).ok_or(HeaderFooterError::SectionNotFound)?;
    let mut candidates = direct_stories(section, target.anchor.section)
        .filter(|(address, _)| address.kind == target.kind && address.pages == target.pages);
    let (address, story) = candidates.next().ok_or(HeaderFooterError::StoryNotFound)?;
    if candidates.next().is_some() {
        return Err(HeaderFooterError::AmbiguousDeclaration);
    }
    if address != target {
        return Err(HeaderFooterError::StoryNotFound);
    }
    let [paragraph] = story.paragraphs else { return Err(HeaderFooterError::UnsupportedContent) };
    if !story.has_known_marker() || !paragraph.controls.is_empty() || has_unmapped_annotations(paragraph)
        || paragraph.text.chars().any(char::is_control)
    {
        return Err(HeaderFooterError::UnsupportedContent);
    }
    Ok(paragraph)
}

/// Accepts a plain story, and one that holds only the fields a 머리말/꼬리말 마당 layout writes.
fn plain_or_field_paragraph(core: &DocumentCore, target: HeaderFooterAddress) -> Result<(), HeaderFooterError> {
    match plain_paragraph(core, target) {
        Ok(_) => Ok(()),
        Err(HeaderFooterError::UnsupportedContent) if field_story(core, target) => Ok(()),
        Err(error) => Err(error),
    }
}

fn field_story(core: &DocumentCore, target: HeaderFooterAddress) -> bool {
    let Some(section) = core.document().sections.get(target.anchor.section) else { return false };
    let mut stories = direct_stories(section, target.anchor.section).filter(|(address, _)| *address == target);
    let (Some((_, story)), None) = (stories.next(), stories.next()) else { return false };
    let [paragraph] = story.paragraphs else { return false };
    // Saving turns the markers into an automatic number and a file name field.
    story.has_known_marker() && !has_unmapped_annotations(paragraph)
        && paragraph.controls.iter().all(|control| matches!(control, Control::AutoNumber(_) | Control::Field(_)))
        && paragraph.text.chars().all(|ch| !ch.is_control() || matches!(ch, '\u{15}' | '\u{16}' | '\u{17}' | '\t'))
}

fn remove_story_paragraph(section: &mut Section, address: HeaderFooterAddress) -> Option<Paragraph> {
    let control = section.paragraphs.get_mut(address.anchor.paragraph)?.controls.get_mut(address.control)?;
    let paragraphs = match control {
        Control::Header(header) if address.kind == HeaderFooterKind::Header => &mut header.paragraphs,
        Control::Footer(footer) if address.kind == HeaderFooterKind::Footer => &mut footer.paragraphs,
        _ => return None,
    };
    (paragraphs.len() == 1).then(|| paragraphs.pop()).flatten()
}

pub(super) fn paragraph_properties_preserved(mut expected: Paragraph, actual: &Paragraph) -> bool {
    // Only the actual text, associated character runs, and its stored layout
    // may change. Paragraph style and imported metadata must survive the edit.
    expected.text.clone_from(&actual.text);
    expected.char_count = actual.char_count;
    expected.has_para_text = actual.has_para_text;
    expected.char_offsets.clone_from(&actual.char_offsets);
    expected.char_shapes.clone_from(&actual.char_shapes);
    expected.line_segs.clone_from(&actual.line_segs);
    expected.hwpx_axis_shift = actual.hwpx_axis_shift;
    expected.layout_only_fill_lines = actual.layout_only_fill_lines;
    record_digest(&expected) == record_digest(actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_document, open_document, Document, DocumentFormat, NewDocument};

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const SECOND: BodyParagraph = BodyParagraph { section: 1, paragraph: 0 };

    #[test]
    fn inherited_stories_follow_the_restarted_displayed_page_number() {
        for (restart, expected_pages, expected_text) in [
            (7, HeaderFooterPages::Odd, "홀수 머리말"),
            (8, HeaderFooterPages::Even, "짝수 머리말"),
        ] {
            let mut document = new_document(NewDocument::default()).unwrap();
            let core = &mut document.inner.core;
            core.insert_text_native(0, 0, 0, "첫째둘째").unwrap();
            core.insert_section_break_native(0, 0, 2).unwrap();
            core.insert_new_number_native(1, 0, 0, restart).unwrap();
            for (pages, caption) in [(HeaderFooterPages::Odd, "홀수 머리말"), (HeaderFooterPages::Even, "짝수 머리말")] {
                let address = document.create_header_footer(0, HeaderFooterKind::Header, pages).unwrap();
                document.replace_header_footer_text(address, 0..0, caption).unwrap();
            }
            for format in FORMATS {
                let bytes = document.encode(format).unwrap();
                let reopened = open_document(&bytes).unwrap();
                let core = &reopened.inner.core;
                assert_eq!(core.page_count(), 2);
                let info: serde_json::Value = serde_json::from_str(&core.get_page_info_native(1).unwrap()).unwrap();
                assert_eq!(info["pageNumber"].as_u64(), Some(u64::from(restart)));
                assert_eq!(info["sectionIndex"].as_u64(), Some(1));
                let owner = reopened.page_header_footer(1, HeaderFooterKind::Header).unwrap().unwrap();
                assert_eq!((owner.anchor, owner.pages), (FIRST, expected_pages));
                assert_eq!(reopened.header_footer_text(owner), Ok(expected_text));
                assert_eq!(reopened.direct_page_header_footer(1, HeaderFooterKind::Header), Ok(None));
                let layout = reopened.inner.layout(crate::PageRange(1..2)).unwrap();
                assert_eq!(layout.pages[0].text.iter().filter(|run| run.text.ends_with("머리말"))
                    .map(|run| run.text.as_str()).collect::<Vec<_>>(), [expected_text]);
                println!("{format:?}: physical page 2, displayed {restart}, inherited {expected_pages:?}");
            }
        }
    }

    #[test]
    fn hidden_inherited_story_retains_source_and_wrong_parity_is_not_selectable() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "첫째둘째셋째").unwrap();
        core.insert_section_break_native(0, 0, 2).unwrap();
        core.insert_section_break_native(1, 0, 2).unwrap();
        let address = document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::Odd).unwrap();
        document.replace_header_footer_text(address, 0..0, "홀수 머리말").unwrap();
        document.bold_header_footer(address).unwrap();

        for hide in [false, true] {
            document.inner.core.set_section_def_native(1, if hide { r#"{"hideHeader":true}"# }
                else { r#"{"hideHeader":false}"# }).unwrap();
            for format in FORMATS {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.inner.core.page_count(), 3);
                assert_eq!(reopened.paragraph_text(FIRST), Ok("첫째"));
                assert_eq!(reopened.paragraph_text(SECOND), Ok("둘째"));
                assert_eq!(reopened.paragraph_text(BodyParagraph { section: 2, paragraph: 0 }), Ok("셋째"));
                let declaration = reopened.section_header_footers(0).unwrap()[0];
                assert_eq!(reopened.header_footer_text(declaration), Ok("홀수 머리말"));
                assert_eq!(reopened.header_footer_bold(declaration), Ok(true));
                assert!(reopened.section_header_footers(1).unwrap().is_empty());
                assert!(reopened.section_header_footers(2).unwrap().is_empty());
                assert_eq!(reopened.inner.core.document().sections[1].section_def.hide_header, hide);
                assert_eq!(reopened.page_header_footer(0, HeaderFooterKind::Header), Ok(Some(declaration)));
                assert_eq!(reopened.page_header_footer(1, HeaderFooterKind::Header), Ok(None));
                assert_eq!(reopened.page_header_footer(2, HeaderFooterKind::Header), Ok(Some(declaration)));
                assert_eq!(reopened.direct_page_header_footer(2, HeaderFooterKind::Header), Ok(None));
            }
        }
    }

    #[test]
    fn rendered_page_resolves_the_exact_inherited_parity_declaration() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "첫 구역둘째 구역").unwrap();
        core.insert_section_break_native(0, 0, "첫 구역".chars().count()).unwrap();
        let odd = document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::Odd).unwrap();
        let even = document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::Even).unwrap();
        document.replace_header_footer_text(odd, 0..0, "홀수 머리말").unwrap();
        document.replace_header_footer_text(even, 0..0, "짝수 머리말").unwrap();
        for format in FORMATS {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(reopened.section_header_footers(1).unwrap().is_empty());
            let rendered_odd = reopened.page_header_footer(0, HeaderFooterKind::Header).unwrap().unwrap();
            let rendered_even = reopened.page_header_footer(1, HeaderFooterKind::Header).unwrap().unwrap();
            assert_eq!(reopened.direct_page_header_footer(0, HeaderFooterKind::Header), Ok(Some(rendered_odd)));
            assert_eq!(reopened.direct_page_header_footer(1, HeaderFooterKind::Header), Ok(None));
            assert_eq!(rendered_odd.anchor, FIRST);
            assert_eq!(rendered_even.anchor, FIRST);
            assert_eq!(rendered_odd.pages, HeaderFooterPages::Odd);
            assert_eq!(rendered_even.pages, HeaderFooterPages::Even);
            assert_eq!(reopened.header_footer_text(rendered_odd).unwrap(), "홀수 머리말");
            assert_eq!(reopened.header_footer_text(rendered_even).unwrap(), "짝수 머리말");
            assert_eq!(reopened.page_header_footer(1, HeaderFooterKind::Footer), Ok(None));
            assert_eq!(reopened.page_header_footer(u32::MAX, HeaderFooterKind::Footer), Err(HeaderFooterError::PageNotFound));
        }
    }

    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
        8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 48, 41, 155, 2,
        0, 2, 31, 63, 212, 17, 101, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    fn fixture() -> Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.insert_text_native(0, 0, 0, "본문둘째 구역").unwrap();
        core.insert_section_break_native(0, 0, 2).unwrap();
        core.create_header_footer_native(0, true, 2).unwrap();
        core.insert_text_in_header_footer_native(0, true, 2, 0, 0, "가🙂다").unwrap();
        core.apply_char_format_in_header_footer_native(0, true, 2, 0, 0, 0, 1, r#"{"bold":true}"#).unwrap();
        core.apply_char_format_in_header_footer_native(0, true, 2, 0, 2, 0, 3, r#"{"italic":true}"#).unwrap();
        core.create_header_footer_native(0, false, 1).unwrap();
        core.insert_text_in_header_footer_native(0, false, 1, 0, 0, "짝수 꼬리말").unwrap();
        core.create_header_footer_native(1, true, 0).unwrap();
        core.insert_text_in_header_footer_native(1, true, 0, 0, 0, "다른 구역 머리말").unwrap();
        document
    }

    fn assert_current_declarations(document: &Document) -> (HeaderFooterAddress, HeaderFooterAddress, HeaderFooterAddress) {
        let declarations = document.section_header_footers(0).unwrap();
        assert_eq!(declarations.len(), 2);
        let (header, footer) = (declarations[0], declarations[1]);
        assert_eq!((header.anchor, header.kind, header.pages), (FIRST, HeaderFooterKind::Header, HeaderFooterPages::Odd));
        assert_eq!((footer.anchor, footer.kind, footer.pages), (FIRST, HeaderFooterKind::Footer, HeaderFooterPages::Even));
        assert_ne!(header.control, footer.control);

        let other = document.section_header_footers(1).unwrap()[0];
        assert_eq!((other.anchor.section, other.kind, other.pages), (1, HeaderFooterKind::Header, HeaderFooterPages::All));
        assert_eq!(document.header_footer_text(other).unwrap(), "다른 구역 머리말");
        assert_eq!(document.header_footer_text(footer).unwrap(), "짝수 꼬리말");
        assert_eq!(document.paragraph_text(FIRST).unwrap(), "본문");
        assert_eq!(document.paragraph_text(BodyParagraph { section: 1, paragraph: 0 }).unwrap(), "둘째 구역");
        (header, footer, other)
    }

    #[test]
    fn g039_direct_odd_header_style_alignment_hwp() {
        exercise_g039_direct_odd_header_style_alignment(DocumentFormat::Hwp);
    }

    #[test]
    fn g039_direct_odd_header_style_alignment_hwpx() {
        exercise_g039_direct_odd_header_style_alignment(DocumentFormat::Hwpx);
    }

    #[test]
    #[ignore = "requires an isolated empty fixture directory"]
    fn g039_export_direct_odd_header_style_fixtures() {
        use std::io::Write;
        let dir = std::path::PathBuf::from(std::env::var_os("JUEONY_G039_SYNTHETIC_FIXTURES").unwrap());
        let (seed, _, _, _, _) = g039_direct_odd_header_fixture();
        for (format, name) in [(DocumentFormat::Hwp, "header.hwp"), (DocumentFormat::Hwpx, "header.hwpx")] {
            std::fs::File::create_new(dir.join(name)).unwrap()
                .write_all(&seed.encode(format).unwrap()).unwrap();
        }
    }

    fn g039_direct_odd_header_fixture() -> (
        Document, HeaderFooterAddress, u8, u16, Vec<::rhwp::model::paragraph::CharShapeRef>,
    ) {
        direct_odd_story_fixture(HeaderFooterKind::Header, "G039 직속 홀수", "합성 머리말")
    }

    fn direct_odd_story_fixture(kind: HeaderFooterKind, name: &str, text: &str) -> (
        Document, HeaderFooterAddress, u8, u16, Vec<::rhwp::model::paragraph::CharShapeRef>,
    ) {
        use ::rhwp::model::paragraph::LineSeg;
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "본문").unwrap();
        let header = seed.create_header_footer(0, kind, HeaderFooterPages::Odd).unwrap();
        seed.replace_header_footer_text(header, 0..0, text).unwrap();
        seed.bold_header_footer(header).unwrap();
        let original = plain_paragraph(&seed.inner.core, header).unwrap();
        let base_style = original.style_id;
        let runs = original.char_shapes.clone();
        let style = seed.create_paragraph_style(base_style, name).unwrap();
        let (shape, _) = seed.paragraph_style_shape_ids(style).unwrap();
        let section = &mut seed.inner.core.document_mut().sections[0];
        let mut story_paragraph = remove_story_paragraph(section, header).unwrap();
        story_paragraph.style_id = style;
        story_paragraph.para_shape_id = shape;
        // Author a real stored row in the fixture; runtime-only rows may be
        // discarded by the HWPX serializer before validation.
        story_paragraph.line_segs = vec![LineSeg {
            line_height: 1000, text_height: 1000, baseline_distance: 850,
            line_spacing: 600, segment_width: 42520, tag: 393216, ..LineSeg::default()
        }];
        let owner = match &mut section.paragraphs[header.anchor.paragraph].controls[header.control] {
            Control::Header(story) => &mut story.paragraphs,
            Control::Footer(story) => &mut story.paragraphs,
            _ => panic!("fixture must have a direct header or footer"),
        };
        owner.push(story_paragraph);
        section.raw_stream = None;
        let seed = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (seed, header, style, shape, runs)
    }

    #[test]
    fn g038_direct_odd_header_style_order_hwp() {
        exercise_g038_story_order(DocumentFormat::Hwp, HeaderFooterKind::Header);
    }

    #[test]
    fn g038_direct_odd_header_style_order_hwpx() {
        exercise_g038_story_order(DocumentFormat::Hwpx, HeaderFooterKind::Header);
    }

    #[test]
    #[ignore = "requires an isolated G038 fixture directory"]
    fn g038_export_header_order_fixtures() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G038_SYNTHETIC_FIXTURES").unwrap());
        let (seed, _, _, _) = g038_header_order_fixture(HeaderFooterKind::Header);
        for (format, name) in [(DocumentFormat::Hwp, "header-order.hwp"), (DocumentFormat::Hwpx, "header-order.hwpx")] {
            std::fs::File::create_new(directory.join(name)).unwrap()
                .write_all(&seed.encode(format).unwrap()).unwrap();
        }
    }

    #[test]
    #[ignore = "requires an isolated G038 fixture directory"]
    fn g038_export_footer_order_fixtures() {
        use std::io::Write;
        let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_G038_SYNTHETIC_FIXTURES").unwrap());
        let (seed, _, _, _) = g038_header_order_fixture(HeaderFooterKind::Footer);
        for (format, name) in [(DocumentFormat::Hwp, "footer-order.hwp"), (DocumentFormat::Hwpx, "footer-order.hwpx")] {
            std::fs::File::create_new(directory.join(name)).unwrap().write_all(&seed.encode(format).unwrap()).unwrap();
        }
    }

    fn g038_header_order_fixture(kind: HeaderFooterKind) -> (Document, HeaderFooterAddress, u8, u8) {
        let (mut seed, header, style, _, _) = match kind {
            HeaderFooterKind::Header => g039_direct_odd_header_fixture(),
            HeaderFooterKind::Footer => direct_odd_story_fixture(kind, "G038 직속 꼬리말", "합성 꼬리말"),
        };
        let body_style = seed.create_paragraph_style(style, "G038 본문 이웃").unwrap();
        assert_eq!(body_style, style + 1);
        seed.set_next_paragraph_style(style, body_style).unwrap();
        seed.set_next_paragraph_style(body_style, style).unwrap();
        seed.inner.core.split_paragraph_native(0, 0, 2, None).unwrap();
        seed.inner.core.insert_text_native(0, 1, 0, "독립 본문").unwrap();
        let section = &mut seed.inner.core.document_mut().sections[0];
        section.paragraphs[0].style_id = body_style;
        section.paragraphs[1].style_id = body_style;
        section.raw_stream = None;
        section.raw_provenance = None;
        let seed = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        (seed, header, style, body_style)
    }

    #[test]
    fn g038_direct_odd_footer_style_order_hwp() {
        exercise_g038_story_order(DocumentFormat::Hwp, HeaderFooterKind::Footer);
    }

    #[test]
    fn g038_direct_odd_footer_style_order_hwpx() {
        exercise_g038_story_order(DocumentFormat::Hwpx, HeaderFooterKind::Footer);
    }

    fn exercise_g038_story_order(format: DocumentFormat, kind: HeaderFooterKind) {
        let (seed, header, style, body_style) = g038_header_order_fixture(kind);
        let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
        let original = doc.encode(format).unwrap();
        let original_page = doc.inner.layout(crate::PageRange(0..1)).unwrap();
        let mut expected_header = plain_paragraph(&doc.inner.core, header).unwrap().clone();
        expected_header.style_id = body_style;
        let mut expected_body = doc.inner.core.document().sections[0].paragraphs[0].clone();
        expected_body.style_id = style;
        let independent = BodyParagraph { section: 0, paragraph: 1 };
        assert_eq!(doc.body_paragraph_style(independent), Ok(body_style));
        match &mut expected_body.controls[header.control] {
            Control::Header(owner) => owner.paragraphs[0] = expected_header.clone(),
            Control::Footer(owner) => owner.paragraphs[0] = expected_header.clone(),
            _ => unreachable!(),
        }
        for (from, to) in [(style, body_style), (body_style, style)] {
            let checkpoint = doc.checkpoint().unwrap();
            assert_eq!(doc.move_paragraph_style(from, to), Ok(true), "{format:?} {from}->{to}");
            let saved = open_document(&doc.encode(format).unwrap()).unwrap();
            let definitions = saved.paragraph_style_declarations();
            let name = if kind == HeaderFooterKind::Footer { "G038 직속 꼬리말" } else { "G039 직속 홀수" };
            assert!(definitions.iter().any(|(id, label)| *id == body_style && label == name));
            assert_eq!(saved.direct_page_header_footer(0, kind), Ok(Some(header)));
            assert!(definitions.iter().any(|(id, name)| *id == style && name == "G038 본문 이웃"));
            assert_eq!(saved.next_paragraph_style(body_style), Ok(Some(style)));
            assert_eq!(saved.next_paragraph_style(style), Ok(Some(body_style)));
            assert_eq!(record_digest(plain_paragraph(&saved.inner.core, header).unwrap()), record_digest(&expected_header));
            assert_eq!(record_digest(&saved.inner.core.document().sections[0].paragraphs[0]), record_digest(&expected_body));
            assert_eq!(saved.body_paragraph_style(independent), Ok(style));
            assert_eq!(saved.paragraph_text(independent), Ok("독립 본문"));
            assert_eq!(saved.inner.layout(crate::PageRange(0..1)).unwrap(), original_page);
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), original);
        }
        let mut other = open_document(&fixture().encode(format).unwrap()).unwrap();
        let before = other.encode(format).unwrap();
        // G038 all-owner path in both formats: both sections, the odd header, the even
        // footer and the second section's header move together as one edit. The HWP
        // copy of this new document was refused until the blank template's track-change
        // record became known content (`6d9ae1965`); it now passes the same proof.
        let names = other.paragraph_style_declarations();
        let name = |id: u8| names.iter().find(|(candidate, _)| *candidate == id).unwrap().1.clone();
        let swap = |id: u8| match id { 1 => 2, 2 => 1, id => id };
        let next = [other.next_paragraph_style(1).unwrap(), other.next_paragraph_style(2).unwrap()];
        let pages = 0..other.inner.core.page_count();
        let layout = other.inner.layout(crate::PageRange(pages.clone())).unwrap();
        let addresses = assert_current_declarations(&other);
        let stories = [addresses.0, addresses.1, addresses.2];
        let expected_stories: Vec<_> = stories.iter().map(|&address| {
            let mut story = plain_paragraph(&other.inner.core, address).unwrap().clone();
            story.style_id = swap(story.style_id);
            story
        }).collect();
        let undo = other.checkpoint().unwrap();
        assert_eq!(other.move_paragraph_style(1, 2), Ok(true), "{format:?} {kind:?}");
        let saved = open_document(&other.encode(format).unwrap()).unwrap();
        let moved = saved.paragraph_style_declarations();
        assert!(moved.contains(&(1, name(2))) && moved.contains(&(2, name(1))), "{format:?}: {moved:?}");
        assert_eq!(saved.next_paragraph_style(2), Ok(next[0].map(swap)), "{format:?}");
        assert_eq!(saved.next_paragraph_style(1), Ok(next[1].map(swap)), "{format:?}");
        assert_eq!(assert_current_declarations(&saved), addresses, "{format:?}");
        for (address, expected) in stories.iter().zip(&expected_stories) {
            assert_eq!(record_digest(plain_paragraph(&saved.inner.core, *address).unwrap()), record_digest(expected),
                "{format:?}: the story record with its style renumbered");
        }
        assert_eq!(saved.header_footer_text(addresses.0).unwrap(), "가🙂다");
        assert_eq!(saved.inner.layout(crate::PageRange(pages)).unwrap(), layout);
        // One undo step restores the document byte for byte.
        other.restore_checkpoint(&undo).unwrap();
        assert_eq!(other.encode(format).unwrap(), before);
    }

    fn exercise_g039_direct_odd_header_style_alignment(format: DocumentFormat) {
        let (seed, header, style, shape, runs) = g039_direct_odd_header_fixture();
        let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
        let before = document.encode(format).unwrap();
        let prior_story = plain_paragraph(&document.inner.core, header).unwrap().clone();
        let requested = if document.header_footer_alignment(header).unwrap() == ParagraphAlignment::Center {
            ParagraphAlignment::Left
        } else {
            ParagraphAlignment::Center
        };
        let stale = HeaderFooterAddress { control: header.control + 1, ..header };
        assert_eq!(document.set_direct_odd_header_style_alignment(stale, style, shape, requested),
            Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.set_direct_odd_header_style_alignment(header, style, u16::MAX, requested),
            Err(EditDocumentError::UnsupportedContent));
        assert_eq!(document.encode(format).unwrap(), before);

        let checkpoint = document.checkpoint().unwrap();
        assert_eq!(document.set_direct_odd_header_style_alignment(header, style, shape, requested),
            Ok(true), "{format:?}");
        let saved = open_document(&document.encode(format).unwrap()).unwrap();
        let (replacement, _) = saved.paragraph_style_shape_ids(style).unwrap();
        assert_ne!(replacement, shape);
        let mut expected_story = prior_story;
        expected_story.para_shape_id = replacement;
        let actual = plain_paragraph(&saved.inner.core, header).unwrap();
        assert_eq!(record_digest(actual), record_digest(&expected_story));
        assert_eq!(record_digest(&actual.char_shapes), record_digest(&runs));
        assert_eq!(saved.header_footer_alignment(header), Ok(requested));
        assert_eq!(saved.paragraph_text(FIRST), Ok("본문"));
        assert_eq!(document.set_direct_odd_header_style_alignment(header, style, replacement, requested), Ok(false));
        document.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(document.encode(format).unwrap(), before);
    }

    #[test]
    fn g039_body_alignment_rejects_direct_header_owner_without_mutation() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        fixture.inner.core.insert_text_native(0, 0, 0, "본문").unwrap();
        let header = fixture.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::Odd).unwrap();
        fixture.replace_header_footer_text(header, 0..0, "합성 머리말").unwrap();
        let original_style = plain_paragraph(&fixture.inner.core, header).unwrap().style_id;
        let style = fixture.create_paragraph_style(original_style, "G039 직속 머리말").unwrap();
        let (shape, _) = fixture.paragraph_style_shape_ids(style).unwrap();
        let section = &mut fixture.inner.core.document_mut().sections[header.anchor.section];
        let mut paragraph = remove_story_paragraph(section, header).unwrap();
        paragraph.style_id = style;
        paragraph.para_shape_id = shape;
        let Control::Header(story) = &mut section.paragraphs[header.anchor.paragraph].controls[header.control] else {
            panic!("fixture must have a direct header control");
        };
        story.paragraphs.push(paragraph);
        section.raw_stream = None;

        for format in FORMATS {
            let mut document = open_document(&fixture.encode(format).unwrap()).unwrap();
            assert_eq!(document.direct_page_header_footer(0, HeaderFooterKind::Header), Ok(Some(header)));
            let before = document.encode(format).unwrap();
            let before_story = record_digest(plain_paragraph(&document.inner.core, header).unwrap());
            let before_resources = document_resource_state(document.inner.core.document());
            let before_pages = document.inner.core.page_count();
            assert_eq!(plain_paragraph(&document.inner.core, header).unwrap().style_id, style);
            assert_eq!(document.plain_body_style_alignment(style), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(document.set_plain_body_style_alignment(style, shape, ParagraphAlignment::Center),
                Err(EditDocumentError::UnsupportedContent), "{format:?}: body-only port must refuse this owner");
            assert_eq!(document.encode(format).unwrap(), before);
            assert_eq!(record_digest(plain_paragraph(&document.inner.core, header).unwrap()), before_story);
            assert!(document_resource_state(document.inner.core.document()) == before_resources);
            assert_eq!(document.inner.core.page_count(), before_pages);
        }
    }

    #[test]
    fn g039_propagates_exact_header_style_and_preserves_direct_runs_and_neighbors() {
        use ::rhwp::{model::paragraph::CharShapeRef, wasm_api::HwpDocument};

        let mut fixture = fixture();
        let (header, footer, other) = assert_current_declarations(&fixture);
        let original = plain_paragraph(&fixture.inner.core, header).unwrap();
        let direct = character_shapes(original).unwrap();
        let style = fixture.create_paragraph_style(original.style_id, "G039 머리말 공유").unwrap();
        let neighbor_style = fixture.create_paragraph_style(style, "G039 이웃 유지").unwrap();
        let (old_para, old_char) = fixture.paragraph_style_shape_ids(style).unwrap();
        let inherited = u32::from(old_char);
        assert_ne!(direct[0], inherited);
        assert_ne!(direct[2], inherited);
        fixture.inner.core.insert_text_in_header_footer_native(0, true, 2, 0, 1, "중").unwrap();

        let model = fixture.inner.core.document_mut();
        for address in [header, footer, other] {
            let section = &mut model.sections[address.anchor.section];
            let mut paragraph = remove_story_paragraph(section, address).unwrap();
            paragraph.style_id = if address == header { style } else { neighbor_style };
            paragraph.para_shape_id = old_para;
            paragraph.char_shapes = if address == header {
                vec![
                    CharShapeRef { start_pos: 0, char_shape_id: direct[0] },
                    CharShapeRef { start_pos: paragraph.char_offsets[1], char_shape_id: inherited },
                    CharShapeRef { start_pos: *paragraph.char_offsets.last().unwrap(), char_shape_id: direct[2] },
                ]
            } else {
                vec![CharShapeRef { start_pos: 0, char_shape_id: inherited }]
            };
            match &mut section.paragraphs[address.anchor.paragraph].controls[address.control] {
                Control::Header(story) => story.paragraphs.push(paragraph),
                Control::Footer(story) => story.paragraphs.push(paragraph),
                _ => unreachable!(),
            }
            section.raw_stream = None;
        }

        let story_identity = |document: &Document, address| {
            let paragraph = plain_paragraph(&document.inner.core, address).unwrap();
            (paragraph.style_id, paragraph.para_shape_id, character_shapes(paragraph).unwrap(), paragraph.text.clone())
        };
        for format in FORMATS {
            let original = fixture.encode(format).unwrap();
            let source = open_document(&original).unwrap();
            assert_eq!(source.direct_page_header_footer(0, HeaderFooterKind::Header), Ok(Some(header)));
            assert_eq!(story_identity(&source, header),
                (style, old_para, vec![direct[0], inherited, inherited, direct[2]], "가중🙂다".into()));
            let unchanged = [story_identity(&source, footer), story_identity(&source, other)];
            assert!(unchanged.iter().all(|(id, para, runs, _)| {
                (*id, *para) == (neighbor_style, old_para) && runs.iter().all(|&id| id == inherited)
            }));
            let old = &source.inner.core.document().doc_info;
            let char_count = old.char_shapes.len();
            let para_count = old.para_shapes.len();
            let size = old.char_shapes[usize::from(old_char)].base_size + 100;
            let original_copy = source.encode(format).unwrap();
            let mut engine = HwpDocument::new(&original).unwrap();
            let export = |engine: &HwpDocument| match format {
                DocumentFormat::Hwp => engine.export_hwp().unwrap(),
                DocumentFormat::Hwpx => engine.export_hwpx().unwrap(),
            };
            let before_style = export(&engine);
            let style_undo = engine.save_snapshot();
            assert!(engine.update_style_shapes(u32::from(style),
                &format!(r#"{{"fontSize":{size}}}"#), r#"{"alignment":"center"}"#));
            let changed = export(&engine);
            engine.restore_snapshot(style_undo).unwrap();
            assert_eq!(export(&engine), before_style, "{format:?} style undo");
            let copy = open_document(&changed).unwrap().encode(format).unwrap();
            let mut saved = open_document(&copy).unwrap();
            let (new_para, new_char) = saved.paragraph_style_shape_ids(style).unwrap();
            let target_runs = vec![direct[0], u32::from(new_char), u32::from(new_char), direct[2]];
            assert_eq!(story_identity(&saved, header), (style, new_para, target_runs.clone(), "가중🙂다".into()), "{format:?}");
            assert_eq!(saved.direct_page_header_footer(0, HeaderFooterKind::Header), Ok(Some(header)));
            assert_eq!([story_identity(&saved, footer), story_identity(&saved, other)], unchanged);
            let new = &saved.inner.core.document().doc_info;
            assert_eq!(new.char_shapes[usize::from(new_char)].base_size, size);
            assert_eq!(new.para_shapes[usize::from(new_para)].alignment, Alignment::Center);
            assert_eq!((new.char_shapes.len(), new.para_shapes.len()), (char_count + 1, para_count + 1));
            assert_eq!(record_digest(&&new.char_shapes[..char_count]), record_digest(&old.char_shapes));
            assert_eq!(record_digest(&&new.para_shapes[..para_count]), record_digest(&old.para_shapes));
            assert_eq!(record_digest(&new.styles[usize::from(neighbor_style)]), record_digest(&old.styles[usize::from(neighbor_style)]));
            assert_eq!(saved.paragraph_text(FIRST), source.paragraph_text(FIRST));
            assert_eq!(saved.paragraph_text(SECOND), source.paragraph_text(SECOND));

            let before_edit = saved.encode(format).unwrap();
            let checkpoint = saved.checkpoint().unwrap();
            let stale = HeaderFooterAddress { control: footer.control, ..header };
            let range = "가중".len().."가중🙂".len();
            assert_eq!(saved.replace_header_footer_text(stale, range.clone(), "😃"), Err(HeaderFooterError::StoryNotFound));
            assert_eq!(saved.encode(format).unwrap(), before_edit);
            let edit = saved.replace_header_footer_text(header, range, "😃").unwrap();
            assert_eq!(edit.caret_byte, "가중😃".len());
            let edited = open_document(&saved.encode(format).unwrap()).unwrap();
            assert_eq!(story_identity(&edited, header), (style, new_para, target_runs, "가중😃다".into()));
            assert_eq!([story_identity(&edited, footer), story_identity(&edited, other)], unchanged);
            saved.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(saved.encode(format).unwrap(), before_edit);
            assert_eq!(source.encode(format).unwrap(), original_copy);
        }
    }

    #[test]
    fn deletion_of_one_direct_story_preserves_other_declarations_and_checkpoint() {
        let fixture = fixture();
        for format in FORMATS {
            let source = fixture.encode(format).unwrap();
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                let mut document = open_document(&source).unwrap();
                let before = document.encode(format).unwrap();
                let (header, footer, neighbor) = assert_current_declarations(&document);
                let (target, sibling) = if kind == HeaderFooterKind::Header { (header, footer) } else { (footer, header) };
                let stale = HeaderFooterAddress { control: sibling.control, ..target };
                assert_eq!(document.delete_header_footer(stale), Err(HeaderFooterError::StoryNotFound));
                assert_eq!(document.encode(format).unwrap(), before);
                let sibling_text = document.header_footer_text(sibling).unwrap().to_owned();
                let checkpoint = document.checkpoint().unwrap();
                document.delete_header_footer(target).unwrap();
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                let shifted = HeaderFooterAddress { control: sibling.control - usize::from(target.control < sibling.control), ..sibling };
                assert_eq!(reopened.section_header_footers(0).unwrap(), [shifted]);
                assert_eq!(reopened.header_footer_text(shifted).unwrap(), sibling_text);
                assert_eq!(reopened.section_header_footers(1).unwrap(), [neighbor]);
                assert_eq!(reopened.header_footer_text(neighbor), Ok("다른 구역 머리말"));
                assert_eq!(reopened.paragraph_text(FIRST), Ok("본문"));
                assert_eq!(reopened.paragraph_text(SECOND), Ok("둘째 구역"));
                document.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(document.encode(format).unwrap(), before);
            }
        }
    }

    #[test]
    fn centering_changes_only_the_exact_story_paragraph_and_roundtrips() {
        let fixture = fixture();
        for format in FORMATS {
            let bytes = fixture.encode(format).unwrap();
            for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
                let mut document = open_document(&bytes).unwrap();
                let (header, footer, neighbor) = assert_current_declarations(&document);
                let (target, other) = if kind == HeaderFooterKind::Header { (header, footer) } else { (footer, header) };
                let wrong = HeaderFooterAddress { control: other.control, ..target };
                let before = document.encode(format).unwrap();
                assert_eq!(document.center_header_footer(wrong), Err(HeaderFooterError::StoryNotFound));
                assert_eq!(document.encode(format).unwrap(), before);
                let paragraph = plain_paragraph(&document.inner.core, target).unwrap();
                let text = paragraph.text.clone();
                let runs = character_shapes(paragraph).unwrap();
                let old_shape = &document.inner.core.document().doc_info.para_shapes[usize::from(paragraph.para_shape_id)];
                let centered = ParaShapeMods { alignment: Some(Alignment::Center), ..ParaShapeMods::default() }.apply_to(old_shape);
                let neighbor_id = plain_paragraph(&document.inner.core, neighbor).unwrap().para_shape_id;
                let other_id = plain_paragraph(&document.inner.core, other).unwrap().para_shape_id;
                let checkpoint = document.checkpoint().unwrap();
                assert_eq!(document.center_header_footer(target), Ok(true));
                let saved = document.encode(format).unwrap();
                assert_eq!(document.center_header_footer(target), Ok(false));
                assert_eq!(document.encode(format).unwrap(), saved);
                let reopened = open_document(&saved).unwrap();
                assert_eq!(assert_current_declarations(&reopened), (header, footer, neighbor));
                let core = &reopened.inner.core;
                let paragraph = plain_paragraph(core, target).unwrap();
                let shape = &core.document().doc_info.para_shapes[usize::from(paragraph.para_shape_id)];
                assert_eq!(shape.alignment, centered.alignment);
                assert_eq!(shape.margin_left, centered.margin_left);
                assert_eq!(shape.margin_right, centered.margin_right);
                assert_eq!(shape.spacing_after, centered.spacing_after);
                assert_eq!(paragraph.text, text);
                assert_eq!(character_shapes(paragraph).unwrap(), runs);
                assert_eq!(plain_paragraph(core, other).unwrap().para_shape_id, other_id);
                assert_eq!(plain_paragraph(core, neighbor).unwrap().para_shape_id, neighbor_id);
                document.restore_checkpoint(&checkpoint).unwrap();
                assert_eq!(document.encode(format).unwrap(), before);
            }
        }
    }

    #[test]
    fn bold_story_preserves_the_single_run_and_changes_rendered_glyphs() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        for kind in [HeaderFooterKind::Header, HeaderFooterKind::Footer] {
            let address = fixture.create_header_footer(0, kind, HeaderFooterPages::All).unwrap();
            let text = if kind == HeaderFooterKind::Header { "Header sample" } else { "Footer sample" };
            fixture.replace_header_footer_text(address, 0..0, text).unwrap();
        }
        for format in FORMATS {
            let source = fixture.encode(format).unwrap();
            let mut document = open_document(&source).unwrap();
            let original = document.encode(format).unwrap();
            let before = document.inner.core.render_page_svg_native(0).unwrap();
            let [header, footer] = document.section_header_footers(0).unwrap().try_into().unwrap();
            let invalid = HeaderFooterAddress { control: footer.control, ..header };
            assert_eq!(document.bold_header_footer(invalid), Err(HeaderFooterError::StoryNotFound));
            assert_eq!(document.encode(format).unwrap(), original);
            let checkpoint = document.checkpoint().unwrap();
            assert_eq!(document.bold_header_footer(header), Ok(true));
            let saved = document.encode(format).unwrap();
            assert_eq!(document.bold_header_footer(header), Ok(false));
            assert_eq!(document.encode(format).unwrap(), saved);
            let reopened = open_document(&saved).unwrap();
            assert_eq!(reopened.section_header_footers(0).unwrap(), [header, footer]);
            let rendered = reopened.inner.core.render_page_svg_native(0).unwrap();
            assert_ne!(rendered, before, "{format:?} text drawing should change");
            for (address, expected) in [(header, true), (footer, false)] {
                let paragraph = plain_paragraph(&reopened.inner.core, address).unwrap();
                let [run] = paragraph.char_shapes.as_slice() else { panic!("expected one run") };
                assert_eq!(reopened.inner.core.document().doc_info.char_shapes[run.char_shape_id as usize].bold, expected);
            }
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.encode(format).unwrap(), original);
        }
    }

    #[test]
    fn bold_story_rejects_a_wrapped_single_run_without_writing() {
        let mut fixture = new_document(NewDocument::default()).unwrap();
        let header = fixture.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::All).unwrap();
        let text = "Wrap me ".repeat(120);
        fixture.replace_header_footer_text(header, 0..0, text.trim_end()).unwrap();
        for format in FORMATS {
            let source = fixture.encode(format).unwrap();
            let mut document = open_document(&source).unwrap();
            let before = document.encode(format).unwrap();
            let header = document.section_header_footers(0).unwrap()[0];
            assert_eq!(plain_paragraph(&document.inner.core, header).unwrap().char_shapes.len(), 1);
            assert_eq!(document.header_footer_bold(header), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.bold_header_footer(header), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), before);
        }
    }

    #[test]
    fn styled_header_edit_keeps_exact_suffix_and_other_section_declarations_in_both_formats() {
        let original = fixture();
        let (synthetic, _, _) = assert_current_declarations(&original);
        assert_eq!(original.header_footer_text(synthetic).unwrap(), "가🙂다");
        for format in FORMATS {
            let mut document = open_document(&original.encode(format).unwrap()).unwrap();
            let (header, _, _) = assert_current_declarations(&document);
            assert_eq!(document.header_footer_text(header).unwrap(), "가🙂다");
            let before = document.encode(format).unwrap();
            assert!(plain_paragraph(&document.inner.core, header).unwrap().char_shapes.len() > 1);
            assert_eq!(document.header_footer_bold(header), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.bold_header_footer(header), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.encode(format).unwrap(), before);
            let applied = document.replace_header_footer_text(header, "가".len().."가🙂".len(), "한글😀").unwrap();
            assert_eq!(applied, AppliedHeaderFooterEdit { changed: true, caret_byte: "가한글😀".len() });
            assert_eq!(document.header_footer_text(header).unwrap(), "가한글😀다");

            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let (header, _, _) = assert_current_declarations(&reopened);
            assert_eq!(reopened.header_footer_text(header).unwrap(), "가한글😀다");
            let core = &reopened.inner.core;
            let paragraph = plain_paragraph(core, header).unwrap();
            let runs = character_shapes(paragraph).unwrap();
            let shapes = &core.document().doc_info.char_shapes;
            assert!(shapes[runs[0] as usize].bold);
            assert!(!shapes[runs[0] as usize].italic);
            let suffix = &shapes[*runs.last().unwrap() as usize];
            assert!(suffix.italic && !suffix.bold);
        }
    }

    #[test]
    fn empty_story_can_be_typed_into_and_cleared() {
        let mut document = new_document(NewDocument::default()).unwrap();
        assert!(document.section_header_footers(0).unwrap().is_empty());
        let footer = document.create_header_footer(0, HeaderFooterKind::Footer, HeaderFooterPages::All).unwrap();
        assert_eq!(document.section_header_footers(0).unwrap(), [footer]);
        assert_eq!(document.header_footer_text(footer), Ok(""));
        assert!(document.replace_header_footer_text(footer, 0..0, "새 꼬리말").unwrap().changed);
        assert_eq!(document.header_footer_text(footer), Ok("새 꼬리말"));
        assert!(document.replace_header_footer_text(footer, 0.."새 꼬리말".len(), "").unwrap().changed);
        for format in FORMATS {
            let document = open_document(&document.encode(format).unwrap()).unwrap();
            let footer = document.section_header_footers(0).unwrap()[0];
            assert_eq!(document.header_footer_text(footer), Ok(""));
        }
    }

    #[test]
    fn creation_appends_exact_addresses_and_preserves_other_sections_and_assets_in_both_formats() {
        let mut original = new_document(NewDocument::default()).unwrap();
        let core = &mut original.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂뒤편").unwrap();
        core.insert_section_break_native(0, 0, "앞🙂".chars().count()).unwrap();
        core.create_header_footer_native(1, true, 0).unwrap();
        core.insert_text_in_header_footer_native(1, true, 0, 0, 0, "이웃 구역").unwrap();
        core.insert_picture_native(1, 0, 0, &[], PNG, 1800, 1800, 1, 1, "png", "이웃 그림", None, None).unwrap();

        for format in FORMATS {
            let source_bytes = original.encode(format).unwrap();
            let mut document = open_document(&source_bytes).unwrap();
            let before = document.inner.core.document();
            let owner_slots = before.sections[0].paragraphs[0].controls.len();
            let neighbors = other_section_state(before, 0);
            let resources = document_resource_state(before);
            let neighbor = document.section_header_footers(1).unwrap()[0];

            let header = document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::Odd).unwrap();
            let footer = document.create_header_footer(0, HeaderFooterKind::Footer, HeaderFooterPages::Even).unwrap();
            assert_eq!(header, HeaderFooterAddress { anchor: FIRST, control: owner_slots, kind: HeaderFooterKind::Header, pages: HeaderFooterPages::Odd });
            assert_eq!(footer, HeaderFooterAddress { anchor: FIRST, control: owner_slots + 1, kind: HeaderFooterKind::Footer, pages: HeaderFooterPages::Even });
            let after = document.inner.core.document();
            assert!(other_section_state(after, 0) == neighbors);
            assert!(document_resource_state(after) == resources);

            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_header_footers(0).unwrap(), [header, footer]);
            assert_eq!(reopened.header_footer_text(header), Ok(""));
            assert_eq!(reopened.header_footer_text(footer), Ok(""));
            assert_eq!(reopened.paragraph_text(FIRST), Ok("앞🙂"));
            assert_eq!(reopened.paragraph_text(SECOND), Ok("뒤편"));
            assert_eq!(reopened.section_header_footers(1).unwrap(), [neighbor]);
            assert_eq!(reopened.header_footer_text(neighbor), Ok("이웃 구역"));
            let [asset] = &reopened.inner.core.document().bin_data_content[..] else { panic!("expected one asset") };
            assert_eq!(asset.data.load(), PNG);
            assert!(reopened.inner.core.document().sections[1].paragraphs[0].controls.iter().any(|control| matches!(control, Control::Picture(_))));
            assert!(open_document(&source_bytes).unwrap().section_header_footers(0).unwrap().is_empty());
        }
    }

    #[test]
    fn template_creation_writes_fields_survives_saving_and_allows_a_second_story() {
        for format in FORMATS {
            let mut document = new_document(NewDocument::default()).unwrap();
            let header = document
                .create_header_footer_from_template(0, HeaderFooterKind::Header, HeaderFooterPages::Odd, HeaderFooterTemplate::PageNumberAndFileName)
                .unwrap();
            assert_eq!(
                document.create_header_footer_from_template(0, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::PageNumberCenter),
                Err(HeaderFooterError::AlreadyDeclared)
            );
            let footer = document
                .create_header_footer_from_template(0, HeaderFooterKind::Footer, HeaderFooterPages::All, HeaderFooterTemplate::PageNumberCenter)
                .unwrap();
            let plain = document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::Even).unwrap();
            // The first page shows its number in both the header and the footer.
            let shown = |document: &crate::Document| {
                let page = document.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
                page.text.iter().filter(|run| run.text.trim() == "1").map(|run| run.bounds.y).collect::<Vec<_>>()
            };
            let numbers = shown(&document);
            assert_eq!(numbers.len(), 2, "{numbers:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(shown(&reopened).len(), 2);
            assert_eq!(reopened.section_header_footers(0).unwrap(), [header, footer, plain]);
            let stories: Vec<_> = direct_stories(&reopened.inner.core.document().sections[0], 0).collect();
            // Saving stores the page number as an automatic number and the file name as a field.
            assert!(matches!(&stories[0].1.paragraphs[0].controls[..], [Control::AutoNumber(_), Control::Field(_)]));
            assert!(matches!(&stories[1].1.paragraphs[0].controls[..], [Control::AutoNumber(_)]));
            assert!(stories[0].1.paragraphs[0].text.contains('\t'));
            let shape = &reopened.inner.core.document().doc_info.para_shapes[usize::from(stories[1].1.paragraphs[0].para_shape_id)];
            assert_eq!(shape.alignment, Alignment::Center);
            assert_eq!(reopened.header_footer_text(plain), Ok(""));
        }
    }

    #[test]
    fn duplicate_kind_complex_story_and_unrebuildable_raw_section_leave_input_unchanged() {
        let mut original = new_document(NewDocument::default()).unwrap();
        let core = &mut original.inner.core;
        core.create_header_footer_native(0, true, 2).unwrap();
        core.insert_text_in_header_footer_native(0, true, 2, 0, 0, "복합문단").unwrap();
        core.split_paragraph_in_header_footer_native(0, true, 2, 0, 2, None).unwrap();

        for format in FORMATS {
            let mut document = open_document(&original.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let complex = document.section_header_footers(0).unwrap()[0];
            assert_eq!(document.delete_header_footer(complex), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.header_footer_alignment(complex), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.center_header_footer(complex), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.bold_header_footer(complex), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::All), Err(HeaderFooterError::AlreadyDeclared));
            assert_eq!(document.create_header_footer(0, HeaderFooterKind::Footer, HeaderFooterPages::All), Err(HeaderFooterError::UnsupportedContent));
            assert_eq!(document.create_header_footer(1, HeaderFooterKind::Footer, HeaderFooterPages::All), Err(HeaderFooterError::SectionNotFound));
            assert!(document.encode(format).unwrap() == before, "rejected requests must preserve {format:?} bytes");
        }

        let mut document = open_document(&new_document(NewDocument::default()).unwrap().encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let section = &mut document.inner.core.document_mut().sections[0];
        let raw = section.raw_stream.as_mut().unwrap();
        raw.extend_from_slice(&[0x44, 0x51, 0x5a]);
        section.seal_raw_provenance();
        let before = document.encode(DocumentFormat::Hwp).unwrap();
        assert_eq!(document.create_header_footer(0, HeaderFooterKind::Header, HeaderFooterPages::All), Err(HeaderFooterError::UnsupportedContent));
        assert!(document.encode(DocumentFormat::Hwp).unwrap() == before);
    }

    #[test]
    fn failed_creation_postcondition_rolls_back_the_real_native_mutation() {
        let original = new_document(NewDocument::default()).unwrap();
        for format in FORMATS {
            let mut document = open_document(&original.encode(format).unwrap()).unwrap();
            let before = document.encode(format).unwrap();
            let section = &document.inner.core.document().sections[0];
            let unchanged_section = section_model_digest(section);
            let address = HeaderFooterAddress {
                anchor: FIRST, control: section.paragraphs[0].controls.len(),
                kind: HeaderFooterKind::Header, pages: HeaderFooterPages::Odd,
            };
            let result = document.inner.atomic_edit(|core| {
                core.create_header_footer_native(0, true, 2).unwrap();
                assert!(plain_paragraph(core, address).unwrap().text.is_empty());
                // A wrong model prediction exercises the production postcondition
                // after the exact native operation has already mutated the document.
                verify_created_story(core, address, unchanged_section)
            });
            assert_eq!(result, Err(EditDocumentError::EditFailed));
            assert!(document.section_header_footers(0).unwrap().is_empty());
            assert!(document.encode(format).unwrap() == before, "rollback must restore {format:?} bytes");
            assert_eq!(document.create_header_footer(0, address.kind, address.pages), Ok(address));
        }
    }

    #[test]
    fn discovery_can_report_a_story_whose_paragraphs_cannot_be_edited() {
        let mut document = fixture();
        let (header, footer, _) = assert_current_declarations(&document);
        let before = FORMATS.map(|format| document.encode(format).unwrap());
        assert_eq!(document.section_header_footers(8), Err(HeaderFooterError::SectionNotFound));
        let forged = HeaderFooterAddress { control: footer.control, ..header };
        assert_eq!(document.header_footer_text(forged), Err(HeaderFooterError::StoryNotFound));
        assert_eq!(document.replace_header_footer_text(header, 1..2, "x"), Err(HeaderFooterError::InvalidRange));
        assert_eq!(document.replace_header_footer_text(header, 0..0, "\n"), Err(HeaderFooterError::UnsupportedContent));
        assert!(!document.replace_header_footer_text(header, 0.."가".len(), "가").unwrap().changed);
        assert_eq!(FORMATS.map(|format| document.encode(format).unwrap()), before);

        document.inner.core.split_paragraph_in_header_footer_native(0, true, 2, 0, 1, None).unwrap();
        assert!(document.section_header_footers(0).unwrap().contains(&header));
        assert_eq!(document.header_footer_text(header), Err(HeaderFooterError::UnsupportedContent));
        assert_eq!(document.replace_header_footer_text(header, 0..0, "x"), Err(HeaderFooterError::UnsupportedContent));
    }

    #[test]
    fn duplicate_applicability_cannot_alias_the_first_declaration() {
        let mut document = fixture();
        let (header, _, _) = assert_current_declarations(&document);
        let section = &mut document.inner.core.document_mut().sections[0];
        let owner = &mut section.paragraphs[0];
        owner.controls.push(owner.controls[header.control].clone());
        owner.align_ctrl_data_records();
        owner.char_count += 8;
        section.raw_stream = None;
        let before = section_model_digest(section);
        assert_eq!(document.section_header_footers(0), Err(HeaderFooterError::AmbiguousDeclaration));
        assert_eq!(document.header_footer_text(header), Err(HeaderFooterError::AmbiguousDeclaration));
        assert_eq!(document.replace_header_footer_text(header, 0..0, "x"), Err(HeaderFooterError::AmbiguousDeclaration));
        assert_eq!(section_model_digest(&document.inner.core.document().sections[0]), before);
    }
}
