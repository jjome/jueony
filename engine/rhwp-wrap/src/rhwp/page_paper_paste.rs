use serde_json::Value;

use super::EngineDocument;
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, Page, PageRange, SectionPageSetup, TextPosition};

/// Reviewed same-format transfer of a complete body page and its paper.
#[derive(Debug, PartialEq)]
pub struct BodyPagePaperPaste {
    page: u32,
    format: DocumentFormat,
    token: String,
    restores_target_paper: bool,
    source_paper: SectionPageSetup,
    target_paper: SectionPageSetup,
    source_text: String,
    expected_pages: Vec<Page>,
    source_data: Vec<u8>,
}

impl BodyPagePaperPaste {
    pub fn source_paper(&self) -> SectionPageSetup { self.source_paper }
    pub fn target_paper(&self) -> SectionPageSetup { self.target_paper }
    pub fn source_text(&self) -> &str { &self.source_text }
    pub fn target_page(&self) -> u32 { self.page }
    pub fn restores_target_paper(&self) -> bool { self.restores_target_paper }
}

impl EngineDocument {
    pub(crate) fn body_page_paper_source(&self, page: u32) -> Result<BodyParagraph, EditDocumentError> {
        self.opened_format.ok_or(EditDocumentError::UnsupportedContent)?;
        self.plain_body_page_for_paste(page)
    }

    pub(crate) fn preview_body_page_paper_paste(
        &self, source: &Self, source_page: u32, target_page: u32,
    ) -> Result<BodyPagePaperPaste, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let format = self.opened_format.filter(|format| Some(*format) == source.opened_format)
            .ok_or(unsupported)?;
        let target = self.plain_body_page_for_paste(target_page)?;
        let restores_target_paper = target_page + 1 < self.core.page_count();
        let sections_added = if restores_target_paper { 2 } else { 1 };
        let source_owner = source.plain_body_page_for_paste(source_page)?;
        let raw_plan = source.core.get_page_body_deletion_plan_native(source_page).map_err(|_| unsupported)?;
        let raw_plan: Value = serde_json::from_str(&raw_plan).map_err(|_| unsupported)?;
        let token = raw_plan["token"].as_str().ok_or(unsupported)?;
        let source_data = source.core.copy_page_body_native(source_page, token).map_err(|_| unsupported)?;
        let plan = self.paper_paste_plan(target_page, &source_data)?;
        if plan["targetSection"] != 0 || plan["sectionIdx"] != 1
            || plan["insertionParagraph"] != target.paragraph + 1
            || plan["sectionCountBefore"] != 1 || plan["sectionsAdded"] != sections_added
            || plan["paperChanged"] != true || plan["styleChanged"] != false
        {
            return Err(unsupported);
        }
        let source_paper = source.section_page_setup(0).map_err(|_| unsupported)?;
        let target_paper = self.section_page_setup(0).map_err(|_| unsupported)?;
        let mut expected_pages = self.layout(PageRange(0..self.core.page_count())).map_err(|_| unsupported)?.pages;
        let mut copied = source.layout(PageRange(source_page..source_page + 1)).map_err(|_| unsupported)?.pages;
        if copied.len() != 1 || expected_pages.len() != self.core.page_count() as usize {
            return Err(unsupported);
        }
        expected_pages.insert(target_page as usize + 1, copied.remove(0));
        for (index, page) in expected_pages.iter_mut().enumerate() {
            page.index = index as u32;
        }
        Ok(BodyPagePaperPaste {
            page: target_page, format, token: plan["token"].as_str().ok_or(unsupported)?.to_owned(),
            restores_target_paper, source_paper, target_paper, source_text: source.core.document().sections[source_owner.section].paragraphs[source_owner.paragraph].text.clone(), expected_pages, source_data,
        })
    }

    fn paper_paste_plan(&self, page: u32, data: &[u8]) -> Result<Value, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let raw = self.core.get_page_body_paste_plan_native(page, data).map_err(|_| unsupported)?;
        serde_json::from_str(&raw).map_err(|_| unsupported)
    }

    pub(crate) fn apply_body_page_paper_paste(
        &mut self, source: &Self, source_page: u32, approved: &BodyPagePaperPaste,
    ) -> Result<TextPosition, EditDocumentError> {
        if &self.preview_body_page_paper_paste(source, source_page, approved.page)? != approved {
            return Err(EditDocumentError::InvalidRange);
        }
        let failed = EditDocumentError::EditFailed;
        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            let raw = self.core.paste_page_body_native(approved.page, &approved.token, &approved.source_data)
                .map_err(|_| failed)?;
            let receipt: Value = serde_json::from_str(&raw).map_err(|_| failed)?;
            if receipt["sectionIdx"] != 1 || receipt["paraIdx"] != 0 || receipt["charOffset"] != 0 {
                return Err(failed);
            }
            self.verify_body_page_paper_paste(approved)?;
            let bytes = self.encode(approved.format).map_err(|_| failed)?;
            Self::open(&bytes).map_err(|_| failed)?.verify_body_page_paper_paste(approved)
        })();
        if result.is_err() {
            self.restore_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result?;
        Ok(TextPosition { paragraph: BodyParagraph { section: 1, paragraph: 0 }, byte: 0 })
    }

    fn verify_body_page_paper_paste(&self, approved: &BodyPagePaperPaste) -> Result<(), EditDocumentError> {
        let failed = EditDocumentError::EditFailed;
        let count = self.core.page_count();
        let sections = &self.core.document().sections;
        let expected_sections = if approved.restores_target_paper { 3 } else { 2 };
        if sections.len() != expected_sections {
            return Err(failed);
        }
        let inserted = &sections[1];
        let [paragraph] = inserted.paragraphs.as_slice() else { return Err(failed) };
        if paragraph.text != approved.source_text
            || self.layout(PageRange(0..count)).map_err(|_| failed)?.pages != approved.expected_pages
        {
            return Err(failed);
        }
        for (index, expected) in [approved.target_paper, approved.source_paper, approved.target_paper].into_iter().take(expected_sections).enumerate() {
            if self.section_page_setup(index).map_err(|_| failed)? != expected {
                return Err(failed);
            }
        }
        Ok(())
    }
}
