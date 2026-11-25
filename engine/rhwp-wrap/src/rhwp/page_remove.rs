use ::rhwp::model::{
    control::Control, paragraph::ColumnBreakType, raw_provenance::record_digest,
    style::{BorderLineType, CenterLine, FillType},
};
use serde_json::Value;

use super::preservation::{copy_section_model, doc_info_can_rebuild, raw_section_can_rebuild, resource_state};
use super::{supports_plain_body_edit, EngineDocument};
use crate::{AppliedEdit, BodyParagraph, EditDocumentError, PageRange, TextPosition};

/// The verified physical page and full paragraph accepted for removal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyPageRemoval {
    page: u32,
    paragraph: BodyParagraph,
    text: String,
    token: String,
}

impl BodyPageRemoval {
    pub fn page(&self) -> u32 { self.page }
    pub fn paragraph(&self) -> BodyParagraph { self.paragraph }
    pub fn text(&self) -> &str { &self.text }
}

impl EngineDocument {
    pub(crate) fn preview_body_page_removal(&self, page: u32) -> Result<BodyPageRemoval, EditDocumentError> {
        if page == 0 || page >= self.core.page_count().saturating_sub(1) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        self.verify_plain_body_page(page)
    }

    pub(super) fn plain_body_page_for_paste(&self, page: u32) -> Result<BodyParagraph, EditDocumentError> {
        if self.core.page_count() < 2 {
            return Err(EditDocumentError::UnsupportedContent);
        }
        self.verify_plain_body_page(page).map(|owner| owner.paragraph())
    }

    fn verify_plain_body_page(&self, page: u32) -> Result<BodyPageRemoval, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let doc = self.core.document();
        let [section] = doc.sections.as_slice() else { return Err(unsupported) };
        let pages = self.core.page_count();
        if pages > 32 || page >= pages
            || !doc_info_can_rebuild(doc) || !raw_section_can_rebuild(section, &copy_section_model(section))
            || doc.provenance.hwp3_lineage
        {
            return Err(unsupported);
        }
        let sd = &section.section_def;
        if sd.text_direction != 0 || sd.hide_empty_line || sd.hide_header || sd.hide_footer
            || sd.hide_border || sd.hide_fill || sd.first_page_border || sd.first_page_fill
            || sd.page_num != 0 || sd.page_num_type != 0 || sd.line_numbers != Default::default()
            || !sd.master_pages.is_empty() || !sd.extra_child_records.is_empty()
            || sd.raw_ctrl_extra.iter().any(|&byte| byte != 0)
            || section.paragraphs.len() != pages as usize
            || !section.paragraphs.iter().enumerate().all(|(i, paragraph)| {
                supports_plain_body_edit(paragraph) && !paragraph.text.trim().is_empty()
                    && !paragraph.page_break_synthesized
                    && paragraph.ctrl_data_records.iter().all(Option::is_none)
                    && (i == 0 || paragraph.controls.is_empty() && paragraph.column_type == ColumnBreakType::Page)
                    && !paragraph.controls.iter().any(|control| {
                        matches!(control, Control::ColumnDef(columns) if columns.column_count != 1)
                    })
            })
        {
            return Err(unsupported);
        }
        for slot in std::iter::once(&sd.page_border_fill).chain(&sd.extra_page_border_fills) {
            if let Some(id) = slot.border_fill_id.checked_sub(1) {
                let border = doc.doc_info.border_fills.get(usize::from(id)).ok_or(unsupported)?;
                if border.attr != 0 || border.fill.fill_type != FillType::None || border.fill.alpha != 0
                    || border.fill.solid.is_some() || border.fill.gradient.is_some() || border.fill.image.is_some()
                    || border.three_d || border.center_line != CenterLine::None
                    || border.borders.iter().any(|line| line.line_type != BorderLineType::None)
                {
                    return Err(unsupported);
                }
            }
        }
        let plan = |page| -> Result<Value, EditDocumentError> {
            let raw = self.core.get_page_body_deletion_plan_native(page).map_err(|_| unsupported)?;
            serde_json::from_str(&raw).map_err(|_| unsupported)
        };
        // Independently prove the ownership of every page, including both neighbors.
        let mut target = None;
        for i in 0..pages {
            let candidate = plan(i)?;
            let text = &section.paragraphs[i as usize].text;
            if candidate["ok"] != true || candidate["supported"] != true || candidate["page"] != i
                || candidate["section"] != 0 || candidate["firstParagraph"] != i
                || candidate["paragraphCount"] != 1 || candidate["retainsEmptySection"] != false
                || candidate["pagesBefore"] != pages || candidate["texts"] != serde_json::json!([text])
            {
                return Err(unsupported);
            }
            if i == page {
                let token = candidate["token"].as_str()
                    .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
                    .ok_or(unsupported)?;
                target = Some(BodyPageRemoval {
                    page, paragraph: BodyParagraph { section: 0, paragraph: i as usize },
                    text: text.clone(), token: token.to_owned(),
                });
            }
        }
        target.ok_or(unsupported)
    }

    pub(crate) fn remove_body_page(&mut self, page: u32, approved: &BodyPageRemoval) -> Result<AppliedEdit, EditDocumentError> {
        if &self.preview_body_page_removal(page)? != approved {
            return Err(EditDocumentError::InvalidRange);
        }
        let failed = EditDocumentError::EditFailed;
        let original = self.core.document().clone();
        let page_count = self.core.page_count();
        let index = approved.paragraph.paragraph;
        let mut expected = self.layout(PageRange(0..page_count)).map_err(|_| failed)?;
        expected.pages.remove(index);
        for (index, page) in expected.pages.iter_mut().enumerate() {
            page.index = index as u32;
        }
        let retained: Vec<_> = original.sections[0].paragraphs.iter().enumerate()
            .filter(|(i, _)| *i != index).map(|(_, paragraph)| retained_paragraph(paragraph))
            .collect::<Result<_, _>>()?;
        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let applied = (|| {
            let raw = self.core.delete_page_body_native(page, &approved.token).map_err(|_| failed)?;
            let result: Value = serde_json::from_str(&raw).map_err(|_| failed)?;
            let doc = self.core.document();
            let [section] = doc.sections.as_slice() else { return Err(failed) };
            let mut properties = original.doc_properties.clone();
            properties.raw_data = None;
            if result["ok"] != true || result["sectionIdx"] != 0 || result["paraIdx"] != index
                || result["charOffset"] != 0 || result["retainedEmptySection"] != false
                || result["pageCount"] != page_count - 1 || self.core.page_count() != page_count - 1
                || record_digest(&section.section_def) != record_digest(&original.sections[0].section_def)
                || resource_state(doc, &doc.doc_info, &doc.doc_properties) != resource_state(&original, &original.doc_info, &properties)
                || section.paragraphs.iter().map(retained_paragraph).collect::<Result<Vec<_>, _>>()? != retained
                || self.layout(PageRange(0..page_count - 1)).map_err(|_| failed)?.pages != expected.pages
            {
                return Err(failed);
            }
            Ok(())
        })();
        if applied.is_err() {
            self.restore_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        applied?;
        let paragraph = approved.paragraph;
        Ok(AppliedEdit { changed: true, affected_from: paragraph, insertion_end: Some(TextPosition { paragraph, byte: 0 }) })
    }
}


fn retained_paragraph(paragraph: &::rhwp::model::paragraph::Paragraph) -> Result<Value, EditDocumentError> {
    let mut value = serde_json::to_value(paragraph).map_err(|_| EditDocumentError::EditFailed)?;
    // Reflow may regenerate the measurements. The independent page comparison
    // checks their layout outcome while the rest of the paragraph stays exact.
    value.as_object_mut().ok_or(EditDocumentError::EditFailed)?.remove("line_segs");
    Ok(value)
}
