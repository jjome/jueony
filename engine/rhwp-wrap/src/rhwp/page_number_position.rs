use ::rhwp::model::{
    control::{Control, PageNumberPos},
    raw_provenance::section_model_digest,
};

use super::has_unmapped_annotations;
use super::preservation::{copy_section_model, document_resource_state, raw_section_can_rebuild};
use crate::{BodyParagraph, Document, DocumentFormat, EditDocumentError, NewDocument, Page, PageRange,
    new_document, open_document};

const UNSUPPORTED: EditDocumentError = EditDocumentError::UnsupportedContent;

/// Centered decimal page numbers with the standard dash decoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageNumberLocation {
    TopCenter = 2,
    BottomCenter = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageNumberPlacement {
    pub owner: BodyParagraph,
    pub location: PageNumberLocation,
}

impl PageNumberLocation {
    fn props(self) -> String {
        serde_json::json!({"format": 0, "position": self as u8, "sideChar": "-"}).to_string()
    }
}

fn section(document: &Document) -> Result<&::rhwp::model::document::Section, EditDocumentError> {
    let core = &document.inner.core;
    let [section] = core.document().sections.as_slice() else { return Err(UNSUPPORTED) };
    if document.inner.opened_format.is_none() || core.page_count() != 1
        || core.document().doc_properties.page_start_num != 1 || section.section_def.page_num > 1
        || section.section_def.text_direction != 0 || !section.section_def.master_pages.is_empty()
        || !section.section_def.extra_child_records.is_empty()
        || section.paragraphs.iter().any(|paragraph| {
            has_unmapped_annotations(paragraph) || paragraph.text.chars().any(char::is_control)
                || paragraph.ctrl_data_records.iter().any(Option::is_some)
                || paragraph.controls.iter().any(|control| match control {
                    Control::SectionDef(_) | Control::PageNumberPos(_) => false,
                    Control::ColumnDef(columns) => columns.column_count != 1,
                    _ => true,
                })
        })
    {
        return Err(UNSUPPORTED);
    }
    Ok(section)
}

fn body_page(document: &Document, current: Option<PageNumberPlacement>) -> Result<Page, EditDocumentError> {
    let layout = document.layout(PageRange(0..1)).map_err(|_| UNSUPPORTED)?;
    let [mut page] = layout.pages.try_into().map_err(|_| UNSUPPORTED)?;
    if let Some(placement) = current {
        let matches = |run: &crate::PageTextRun| {
            let halfway = page.size.x + page.size.width / 2.0;
            let centered = (run.bounds.x + run.bounds.width / 2.0 - halfway).abs() < 1.0;
            let y = run.bounds.y - page.size.y;
            let in_band = match placement.location {
                PageNumberLocation::TopCenter => y >= 0.0 && y < page.size.height / 4.0,
                PageNumberLocation::BottomCenter => y > page.size.height * 0.75 && y < page.size.height,
            };
            run.text == "- 1 -" && centered && in_band
        };
        let mut runs = page.text.iter().enumerate().filter(|(_, run)| matches(run));
        let (index, _) = runs.next().ok_or(UNSUPPORTED)?;
        if runs.next().is_some() { return Err(UNSUPPORTED); }
        page.text.remove(index);
    }
    Ok(page)
}

impl Document {
    /// Reads the existing supported position in a single ordinary section.
    pub fn page_number_placement(&self) -> Result<Option<PageNumberPlacement>, EditDocumentError> {
        let section = section(self)?;
        let raw = self.inner.core.get_page_number_position_native(0).map_err(|_| UNSUPPORTED)?;
        let state: serde_json::Value = serde_json::from_str(&raw).map_err(|_| UNSUPPORTED)?;
        if state["exists"].as_bool() == Some(false) { return Ok(None); }
        let paragraph = state["paragraphIdx"].as_u64().and_then(|id| usize::try_from(id).ok()).ok_or(UNSUPPORTED)?;
        let host = section.paragraphs.get(paragraph).ok_or(UNSUPPORTED)?;
        let location = match state["position"].as_u64() {
            Some(2) => PageNumberLocation::TopCenter,
            Some(5) => PageNumberLocation::BottomCenter,
            _ => return Err(UNSUPPORTED),
        };
        let supported = host.controls.iter().any(|control| {
            matches!(control, Control::PageNumberPos(value)
                if value.format == 0 && value.position == location as u8 && value.dash_char == '-'
                && value.prefix_char == '\0' && value.suffix_char == '\0' && value.user_symbol == '\0')
        });
        if !supported || state["format"].as_u64() != Some(0) || state["sideChar"].as_str() != Some("-") {
            return Err(UNSUPPORTED);
        }
        Ok(Some(PageNumberPlacement { owner: BodyParagraph { section: 0, paragraph }, location }))
    }

    /// Stages a new position or updates the reviewed control in place. A
    /// successful change preserves the body after a same-format round trip.
    pub fn set_page_number_placement(&mut self, anchor: BodyParagraph, expected: Option<PageNumberPlacement>,
        location: PageNumberLocation,
    ) -> Result<bool, EditDocumentError> {
        let current = self.page_number_placement()?;
        let original = self.inner.core.document();
        let source = section(self)?;
        if current != expected || anchor.section != 0 || anchor.paragraph >= source.paragraphs.len() {
            return Err(EditDocumentError::InvalidRange);
        }
        if current.is_some_and(|placement| placement.location == location) { return Ok(false); }
        let format = self.inner.opened_format.ok_or(UNSUPPORTED)?;
        // Inserting a first control suppresses restoration of the saved HWPX
        // caret in the pinned reader. Existing supported controls can move.
        if format == DocumentFormat::Hwpx && current.is_none() { return Err(UNSUPPORTED); }
        let mut predicted = copy_section_model(source);
        if !raw_section_can_rebuild(source, &predicted) { return Err(UNSUPPORTED); }
        let before_layout = body_page(self, current)?;
        let mut staged = new_document(NewDocument::default()).map_err(|_| UNSUPPORTED)?;
        staged.inner.core.set_document(original.clone());
        let owner = if let Some(current) = current {
            let host = &mut predicted.paragraphs[current.owner.paragraph];
            let value = host.controls.iter_mut().find_map(|control| {
                if let Control::PageNumberPos(value) = control { Some(value) } else { None }
            }).ok_or(UNSUPPORTED)?;
            value.position = location as u8;
            staged.inner.core.update_page_number_position_native(
                0, current.owner.paragraph, &current.location.props(), &location.props(),
            ).map_err(|_| UNSUPPORTED)?;
            current.owner
        } else {
            let host = &mut predicted.paragraphs[anchor.paragraph];
            let number = Control::PageNumberPos(PageNumberPos {
                format: 0, position: location as u8, dash_char: '-',
                user_symbol: '\0', prefix_char: '\0', suffix_char: '\0',
            });
            host.controls.insert(0, number);
            host.ctrl_data_records.insert(0, None);
            host.control_mask |= 1 << 21;
            host.char_count = host.char_count.checked_add(8).ok_or(UNSUPPORTED)?;
            host.has_para_text = true;
            staged.inner.core.insert_page_number_position_native(0, anchor.paragraph, &location.props())
                .map_err(|_| UNSUPPORTED)?;
            anchor
        };
        let reopened = open_document(&staged.encode(format).map_err(|_| UNSUPPORTED)?).map_err(|_| UNSUPPORTED)?;
        let actual = section(&reopened)?;
        let requested = Some(PageNumberPlacement { owner, location });
        let after = reopened.inner.core.document();
        if reopened.page_number_placement()? != requested
            || section_model_digest(&predicted) != section_model_digest(actual)
            || document_resource_state(original) != document_resource_state(after)
            || body_page(&reopened, requested)? != before_layout
        {
            return Err(UNSUPPORTED);
        }
        self.inner.atomic_edit(|core| {
            core.set_document(reopened.inner.core.document().clone());
            Ok(true)
        })
    }
}

#[cfg(test)]
#[path = "page_number_position_probe.rs"]
mod tests;
