use ::rhwp::model::{
    raw_provenance::record_digest,
    style::{BorderLineType, CenterLine, FillType},
};

use super::preservation::{copy_section_model, doc_info_can_rebuild, document_resource_state, other_section_state, raw_section_can_rebuild, resource_state};
use super::{supports_plain_body_edit, EngineDocument};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, TextPosition};

impl EngineDocument {
    pub(crate) fn can_remove_empty_section(&self, caret: TextPosition) -> bool {
        self.empty_section_token(caret).is_ok()
    }

    fn empty_section_token(&self, caret: TextPosition) -> Result<(String, TextPosition, usize), EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let index = caret.paragraph.section;
        let doc = self.core.document();
        if caret.byte != 0 || caret.paragraph.paragraph != 0 || index >= doc.sections.len() {
            return Err(EditDocumentError::InvalidRange);
        }
        if index == 0 || !doc_info_can_rebuild(doc) {
            return Err(unsupported);
        }
        let section = &doc.sections[index];
        let [paragraph] = section.paragraphs.as_slice() else { return Err(unsupported) };
        let def = &section.section_def;
        if !paragraph.text.is_empty() || !supports_plain_body_edit(paragraph) || !paragraph.char_offsets.is_empty()
            || paragraph.para_shape_id != 0 || paragraph.style_id != 0
            || paragraph.char_shapes.iter().any(|shape| shape.char_shape_id != 0)
            || paragraph.ctrl_data_records.iter().any(Option::is_some)
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || def.hide_header || def.hide_footer || def.hide_master_page || def.hide_border || def.hide_fill
            || def.first_page_border || def.first_page_fill || def.page_num != 0 || def.line_numbers.enabled
            || [index - 1, index + 1].into_iter().filter(|&neighbor| neighbor < doc.sections.len()).any(|neighbor|
                record_digest(&doc.sections[neighbor].section_def) != record_digest(def))
        {
            return Err(unsupported);
        }
        if self.section_solid_background(index).map_err(|_| unsupported)?.is_some() {
            return Err(unsupported);
        }
        for slot in std::iter::once(&def.page_border_fill).chain(&def.extra_page_border_fills) {
            if let Some(id) = slot.border_fill_id.checked_sub(1) {
                let fill = doc.doc_info.border_fills.get(usize::from(id)).ok_or(unsupported)?;
                if fill.fill.fill_type != FillType::None || fill.three_d || fill.center_line != CenterLine::None
                    || fill.borders.iter().any(|line| line.line_type != BorderLineType::None)
                {
                    return Err(unsupported);
                }
            }
        }
        let (destination, offset) = if index + 1 < doc.sections.len() {
            (TextPosition { paragraph: BodyParagraph { section: index, paragraph: 0 }, byte: 0 }, 0)
        } else {
            let previous = &doc.sections[index - 1].paragraphs;
            let paragraph = previous.len().checked_sub(1).ok_or(unsupported)?;
            let text = &previous[paragraph].text;
            (TextPosition { paragraph: BodyParagraph { section: index - 1, paragraph }, byte: text.len() },
                text.chars().count())
        };
        let raw = self.core.get_empty_section_removal_plan_native(index).map_err(|_| unsupported)?;
        let plan: serde_json::Value = serde_json::from_str(&raw).map_err(|_| unsupported)?;
        if plan["ok"].as_bool() != Some(true) || plan["supported"].as_bool() != Some(true)
            || plan["section"].as_u64() != Some(index as u64)
            || plan["sectionCountBefore"].as_u64() != Some(doc.sections.len() as u64)
            || plan["pagesBefore"].as_u64() != Some(u64::from(self.core.page_count()))
            || plan["cursorSection"].as_u64() != Some(destination.paragraph.section as u64)
            || plan["cursorParagraph"].as_u64() != Some(destination.paragraph.paragraph as u64)
            || plan["cursorOffset"].as_u64() != Some(offset as u64)
        {
            return Err(unsupported);
        }
        plan["token"].as_str().filter(|token| token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(|token| (token.to_owned(), destination, offset)).ok_or(unsupported)
    }

    pub(crate) fn remove_empty_section(&mut self, caret: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        let (token, destination, offset) = self.empty_section_token(caret)?;
        let index = caret.paragraph.section;
        let original = self.core.document().clone();
        let sections = original.sections.len();
        let pages = self.core.page_count();
        let retained = other_section_state(&original, index);
        let mut properties = original.doc_properties.clone();
        properties.section_count = u16::try_from(sections - 1).map_err(|_| EditDocumentError::UnsupportedContent)?;
        properties.raw_data = None;
        self.atomic_edit(|core| {
            let failed = EditDocumentError::EditFailed;
            let reply = core.remove_empty_section_native(index, &token).map_err(|_| failed)?;
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| failed)?;
            let actual = core.document();
            properties.caret_list_id = actual.doc_properties.caret_list_id;
            properties.caret_para_id = actual.doc_properties.caret_para_id;
            properties.caret_char_pos = actual.doc_properties.caret_char_pos;
            if reply["ok"].as_bool() != Some(true)
                || reply["removedSection"].as_u64() != Some(index as u64)
                || reply["sectionIdx"].as_u64() != Some(destination.paragraph.section as u64)
                || reply["paraIdx"].as_u64() != Some(destination.paragraph.paragraph as u64)
                || reply["charOffset"].as_u64() != Some(offset as u64)
                || actual.sections.len() + 1 != sections || core.page_count() + 1 != pages
                || other_section_state(actual, usize::MAX) != retained
                || document_resource_state(actual) != resource_state(&original, &original.doc_info, &properties)
            {
                return Err(failed);
            }
            Ok(())
        })?;
        Ok(AppliedEdit { changed: true, affected_from: destination.paragraph, insertion_end: Some(destination) })
    }
}
