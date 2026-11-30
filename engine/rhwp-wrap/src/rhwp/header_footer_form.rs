use ::rhwp::model::style::ParagraphTextDirection;
use ::rhwp::renderer::render_tree::{BoundingBox, FieldMarkerType, RenderNode, RenderNodeType};
use std::ops::Range;

use super::{
    AppliedHeaderFooterEdit, Control, DocumentCore, EditDocumentError, EngineDocument, HeaderFooterAddress,
    HeaderFooterError, HeaderFooterKind, Paragraph, Section, character_shapes, copy_section_model,
    document_resource_state, other_section_state, page_marker, paragraph_properties_preserved,
    raw_section_can_rebuild, replacement_source, section_model_digest, serialize_char_shape,
};
use crate::rhwp::header_footer_view::plain_style;
use crate::rhwp::paragraph_alignment::raw_shape_can_rebuild;
use crate::HeaderFooterForm;

#[path = "header_footer_form_inventory.rs"]
mod inventory;
pub use inventory::{DirectStoryForm, DirectStoryFormParagraph, DirectStoryFormTarget};

const UNSUPPORTED: HeaderFooterError = HeaderFooterError::UnsupportedContent;
const FORM_PARAGRAPH_COUNT: std::ops::RangeInclusive<usize> = 1..=4;

impl EngineDocument {
    pub(crate) fn header_footer_form(&self, page: u32, address: HeaderFooterAddress) -> Option<HeaderFooterForm> {
        if self.page_header_footer(page, address.kind, true).ok().flatten()? != address {
            return None;
        }
        let document = self.core.document();
        let section = document.sections.get(address.anchor.section)?;
        if !supports_form_section(document, section) { return None; }
        let paragraphs = story_paragraphs(section, address)?;
        if paragraphs.len() < 2 { return None; }
        let rows: Vec<_> = paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
        let style_fingerprints = paragraphs.iter().map(|paragraph| form_style(paragraph, &document.doc_info))
            .collect::<Option<Vec<_>>>()?;
        if !covered_pages(&self.core, address, &rows)?.contains(&page) { return None; }
        Some(HeaderFooterForm { text: rows.join("\r\n"), style_fingerprints })
    }

    pub(crate) fn replace_header_footer_form_text(
        &mut self, page: u32, address: HeaderFooterAddress, target: usize, bytes: Range<usize>, replacement: &str,
    ) -> Result<AppliedHeaderFooterEdit, HeaderFooterError> {
        if self.page_header_footer(page, address.kind, true)? != Some(address) {
            return Err(HeaderFooterError::StoryNotFound);
        }
        let document = self.core.document();
        let section_index = address.anchor.section;
        let section = document.sections.get(section_index).ok_or(UNSUPPORTED)?;
        if !supports_form_section(document, section) {
            return Err(UNSUPPORTED);
        }
        let original = story_paragraphs(section, address).ok_or(UNSUPPORTED)?;
        for paragraph in original {
            if form_style(paragraph, &document.doc_info).is_none() { return Err(UNSUPPORTED); }
        }
        let paragraph = original.get(target).ok_or(HeaderFooterError::InvalidRange)?;
        let (prefix, selected) = replacement_source(&paragraph.text, &bytes, replacement)
            .map_err(|error| match error {
                EditDocumentError::InvalidRange => HeaderFooterError::InvalidRange,
                _ => UNSUPPORTED,
            })?;
        let mut rows: Vec<_> = original.iter().map(|paragraph| paragraph.text.as_str()).collect();
        let pages = covered_pages(&self.core, address, &rows).ok_or(UNSUPPORTED)?;
        if !pages.contains(&page) { return Err(UNSUPPORTED); }
        let row_count = rows.len();

        let start = prefix.chars().count();
        let end = start + selected.chars().count();
        let styles = character_shapes(paragraph).ok_or(UNSUPPORTED)?;
        let source_styles = styles.get(start..end).ok_or(UNSUPPORTED)?;
        let selected_style = *source_styles.first().ok_or(UNSUPPORTED)?;
        if source_styles.iter().any(|style| *style != selected_style) {
            return Err(UNSUPPORTED);
        }
        let result = AppliedHeaderFooterEdit { changed: selected != replacement, caret_byte: bytes.start + replacement.len() };
        if !result.changed { return Ok(result); }
        let mut expected_text = paragraph.text.clone();
        expected_text.replace_range(bytes, replacement);
        if !valid_plain_text(&expected_text) { return Err(UNSUPPORTED); }
        rows[target] = &expected_text;
        if !fits_text_budget(&rows) { return Err(UNSUPPORTED); }
        let new_end = start + replacement.chars().count();

        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) { return Err(UNSUPPORTED); }
        let before = remove_target(&mut expected, address, target).ok_or(UNSUPPORTED)?;
        let expected_section = section_model_digest(&expected);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        let page_count = self.core.page_count();
        self.atomic_edit(|core| {
            let edit_failed = EditDocumentError::EditFailed;
            let header = address.kind == HeaderFooterKind::Header;
            let marker = page_marker(address.pages);
            // Insert after the selected run so the text inherits its style, then
            // remove the original range. These setters reflow only this paragraph.
            core.insert_text_in_header_footer_native(section_index, header, marker, target, end, replacement)
                .map_err(|_| edit_failed)?;
            core.delete_text_in_header_footer_native(
                section_index, header, marker, target, start, end - start,
            ).map_err(|_| edit_failed)?;
            let document = core.document();
            let section = document.sections.get(section_index).ok_or(edit_failed)?;
            let updated_story = story_paragraphs(section, address).ok_or(edit_failed)?;
            if updated_story.len() != row_count { return Err(edit_failed); }
            let updated = updated_story.get(target).ok_or(edit_failed)?;
            let updated_styles = character_shapes(updated).ok_or(edit_failed)?;
            let updated_rows: Vec<_> = updated_story.iter().map(|paragraph| paragraph.text.as_str()).collect();
            if updated.text != expected_text
                || updated_styles.get(..start) != styles.get(..start)
                || updated_styles.get(new_end..) != styles.get(end..)
                || !updated_styles.get(start..new_end).is_some_and(|runs| runs.iter().all(|style| *style == selected_style))
                || !paragraph_properties_preserved(before, updated)
                || core.page_count() != page_count
                || covered_pages(core, address, &updated_rows).as_ref() != Some(&pages)
            {
                return Err(edit_failed);
            }
            let mut section = copy_section_model(section);
            if remove_target(&mut section, address, target).is_none()
                || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(edit_failed);
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => HeaderFooterError::RecoveryFailed,
            _ => HeaderFooterError::UpdateFailed,
        })?;
        Ok(result)
    }
}

fn valid_plain_text(text: &str) -> bool {
    !text.trim().is_empty() && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}'))
}

fn fits_text_budget(rows: &[&str]) -> bool {
    let separators = 2 * rows.len().saturating_sub(1);
    rows.iter().map(|text| text.encode_utf16().count()).sum::<usize>() + separators <= 4096
}

fn story_paragraphs(section: &Section, address: HeaderFooterAddress) -> Option<&[Paragraph]> {
    story_paragraphs_within(section, address, FORM_PARAGRAPH_COUNT)
}

fn story_paragraphs_within(
    section: &Section, address: HeaderFooterAddress, counts: std::ops::RangeInclusive<usize>,
) -> Option<&[Paragraph]> {
    let host = section.paragraphs.get(address.anchor.paragraph)?;
    if host.ctrl_data_records.get(address.control).is_some_and(Option::is_some) { return None; }
    let marker = page_marker(address.pages);
    let marker_ok = |attr: u32| matches!(attr, 0) || attr == u32::from(marker);
    let paragraphs = match host.controls.get(address.control)? {
        Control::Header(header) if address.kind == HeaderFooterKind::Header && marker_ok(header.raw_attr)
            && header.raw_ctrl_extra.iter().all(|&byte| byte == 0)
            && header.list_attr == 0 && header.text_ref == 0 && header.num_ref == 0 => &header.paragraphs,
        Control::Footer(footer) if address.kind == HeaderFooterKind::Footer && marker_ok(footer.raw_attr)
            && footer.raw_ctrl_extra.iter().all(|&byte| byte == 0)
            && footer.list_attr == 0 && footer.text_ref == 0 && footer.num_ref == 0 => &footer.paragraphs,
        _ => return None,
    };
    if !counts.contains(&paragraphs.len()) { return None; }
    let rows: Vec<_> = paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
    fits_text_budget(&rows).then_some(paragraphs.as_slice())
}

/// Paragraph counts of the read-only story view. Editing keeps the form limit.
const VIEW_PARAGRAPH_COUNT: std::ops::RangeInclusive<usize> = 2..=8;

impl EngineDocument {
    /// Reads two to eight fully rendered single-line plain paragraphs of the
    /// page's header or footer. Same checks as the editable form, read-only.
    pub(crate) fn header_footer_view(&self, page: u32, address: HeaderFooterAddress) -> Option<HeaderFooterForm> {
        if self.page_header_footer(page, address.kind, true).ok().flatten()? != address {
            return None;
        }
        let document = self.core.document();
        let section = document.sections.get(address.anchor.section)?;
        if !supports_form_section(document, section) { return None; }
        let paragraphs = story_paragraphs_within(section, address, VIEW_PARAGRAPH_COUNT)?;
        let rows: Vec<_> = paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
        let style_fingerprints = paragraphs.iter().map(|paragraph| form_style(paragraph, &document.doc_info))
            .collect::<Option<Vec<_>>>()?;
        if !covered_pages(&self.core, address, &rows)?.contains(&page) { return None; }
        Some(HeaderFooterForm { text: rows.join("\r\n"), style_fingerprints })
    }
}

fn supports_form_section(document: &super::EngineModel, section: &Section) -> bool {
    !document.header.encrypted && !document.header.distribution && !document.provenance.hwp3_lineage
        && section.section_def.text_direction == 0
}

fn form_style(paragraph: &Paragraph, info: &::rhwp::model::document::DocInfo) -> Option<[u8; 32]> {
    if !paragraph.controls.is_empty() || !valid_plain_text(&paragraph.text) || paragraph.line_segs.len() > 1 {
        return None;
    }
    let fingerprint = plain_style(paragraph, info)?;
    let shape = &info.para_shapes[usize::from(paragraph.para_shape_id)];
    if paragraph.char_shapes[0].start_pos != 0
        || matches!(shape.hwpx_text_direction, Some(ParagraphTextDirection::Rtl | ParagraphTextDirection::Unknown(_)))
        || !raw_shape_can_rebuild(shape)
    {
        return None;
    }
    paragraph.char_shapes.iter().all(|run| {
        let shape = &info.char_shapes[run.char_shape_id as usize];
        shape.raw_data.as_deref().is_none_or(|raw| raw == serialize_char_shape(shape))
    }).then_some(fingerprint)
}

fn remove_target(section: &mut Section, address: HeaderFooterAddress, target: usize) -> Option<Paragraph> {
    let control = section.paragraphs.get_mut(address.anchor.paragraph)?.controls.get_mut(address.control)?;
    let paragraphs = match control {
        Control::Header(header) if address.kind == HeaderFooterKind::Header => &mut header.paragraphs,
        Control::Footer(footer) if address.kind == HeaderFooterKind::Footer => &mut footer.paragraphs,
        _ => return None,
    };
    (FORM_PARAGRAPH_COUNT.contains(&paragraphs.len()) && target < paragraphs.len()).then(|| paragraphs.remove(target))
}

fn covered_pages(core: &DocumentCore, address: HeaderFooterAddress, rows: &[&str]) -> Option<Vec<u32>> {
    let mut pages = Vec::new();
    let kind = match address.kind {
        HeaderFooterKind::Header => super::RenderedStoryKind::Header,
        HeaderFooterKind::Footer => super::RenderedStoryKind::Footer,
    };
    for page in 0..core.page_count() {
        let tree = core.build_page_render_tree(page).ok()?;
        let mut stories = tree.root.children.iter().filter(|node| {
            node.header_footer_source.as_ref().is_some_and(|(section, source)| {
                *section == address.anchor.section && source.kind == kind
                    && source.outer_para_index == address.anchor.paragraph && source.outer_control_index == address.control
            })
        });
        let Some(story) = stories.next() else { continue };
        if stories.next().is_some() { return None; }
        let (area, paper) = page_bounds(core, page, address.kind)?;
        let mut lines = story.children.iter().filter(|node| matches!(node.node_type, RenderNodeType::TextLine(_)));
        for (index, &text) in rows.iter().enumerate() {
            let line = lines.next()?;
            let mut rendered = String::new();
            if !collect_line_text(line, index, &area, &paper, &mut rendered) || rendered != text {
                return None;
            }
        }
        if lines.next().is_some() { return None; }
        pages.push(page);
    }
    Some(pages)
}

fn page_bounds(core: &DocumentCore, page: u32, kind: HeaderFooterKind) -> Option<(BoundingBox, BoundingBox)> {
    let info: serde_json::Value = serde_json::from_str(&core.get_page_info_native(page).ok()?).ok()?;
    let area = match kind {
        HeaderFooterKind::Header => info.get("headerArea")?,
        HeaderFooterKind::Footer => info.get("footerArea")?,
    };
    // Page info rounds to one decimal place. Cover that rounding only.
    let padding = 0.05;
    let band = BoundingBox::new(
        area["x"].as_f64()? - padding, area["y"].as_f64()? - padding,
        area["width"].as_f64()? + 2.0 * padding, area["height"].as_f64()? + 2.0 * padding,
    );
    let paper = BoundingBox::new(
        -padding, -padding, info["width"].as_f64()? + 2.0 * padding, info["height"].as_f64()? + 2.0 * padding,
    );
    Some((band, paper))
}

fn collect_line_text(node: &RenderNode, index: usize, area: &BoundingBox, paper: &BoundingBox, rendered: &mut String) -> bool {
    if !node.visible || node.editor_only { return false; }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        if !run.text.is_empty() {
            if run.para_index != Some(usize::MAX - index) || run.char_start != Some(rendered.chars().count())
                || run.display_or_text() != run.text || run.cell_context.is_some() || run.is_vertical
                || run.rotation != 0.0 || run.char_overlap.is_some() || run.field_marker != FieldMarkerType::None
                || node.bbox.width <= 0.0 || node.bbox.height <= 0.0 || !area.contains(&node.bbox) || !paper.contains(&node.bbox)
            {
                return false;
            }
            rendered.push_str(&run.text);
        }
    }
    node.children.iter().all(|child| collect_line_text(child, index, area, paper, rendered))
}
