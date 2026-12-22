use std::sync::Arc;

use ::rhwp::model::{control::Control, raw_provenance::record_digest};
use sha2::{Digest, Sha256};

use super::{page_remove::BodyPageRemoval, preservation::{copy_section_model, raw_section_can_rebuild, resource_state}, EngineDocument};
use crate::{DocumentFormat, EditDocumentError, PageRange};

/// Hide flags in header, footer, master page, border, fill and page-number order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageHideFlags {
    pub header: bool,
    pub footer: bool,
    pub master_page: bool,
    pub border: bool,
    pub fill: bool,
    pub page_number: bool,
}

/// A checked physical-page owner and its original flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageHideTarget {
    owner: BodyPageRemoval,
    identity: Arc<()>,
    flags: PageHideFlags,
    document_digest: [u8; 32],
}

impl PageHideTarget {
    pub fn flags(&self) -> PageHideFlags { self.flags }
    pub fn paragraph(&self) -> crate::BodyParagraph { self.owner.paragraph() }
}

impl EngineDocument {
    /// 감추기 of the page a body paragraph begins: the flags of its PageHide control, in header,
    /// footer, master page, border, fill and page-number order; all false without one.
    pub(crate) fn paragraph_page_hide(&self, paragraph: crate::BodyParagraph) -> [bool; 6] {
        self.core.document().sections.get(paragraph.section)
            .and_then(|section| section.paragraphs.get(paragraph.paragraph))
            .and_then(|paragraph| paragraph.controls.iter().find_map(|control| match control {
                Control::PageHide(hide) => Some([hide.hide_header, hide.hide_footer, hide.hide_master_page, hide.hide_border, hide.hide_fill, hide.hide_page_num]),
                _ => None,
            }))
            .unwrap_or_default()
    }

    /// Puts 감추기 in a body paragraph, as Hangul 2024 does at the caret on any page (12-22);
    /// all false takes it away. False when nothing changes.
    pub(crate) fn set_paragraph_page_hide(&mut self, paragraph: crate::BodyParagraph, flags: [bool; 6]) -> Result<bool, EditDocumentError> {
        let header = &self.core.document().header;
        if header.encrypted || header.distribution {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if self.core.document().sections.get(paragraph.section).and_then(|section| section.paragraphs.get(paragraph.paragraph)).is_none() {
            return Err(EditDocumentError::InvalidRange);
        }
        if self.paragraph_page_hide(paragraph) == flags {
            return Ok(false);
        }
        let [header, footer, master, border, fill, number] = flags;
        self.atomic_edit(|core| {
            core.set_page_hide_native(paragraph.section, paragraph.paragraph, header, footer, master, border, fill, number)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })?;
        Ok(true)
    }

    pub(crate) fn page_hide_target(&self, page: u32) -> Result<PageHideTarget, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let [section] = self.core.document().sections.as_slice() else { return Err(unsupported) };
        if self.opened_format != Some(DocumentFormat::Hwpx) || self.core.page_count() > 32
            || !raw_section_can_rebuild(section, &copy_section_model(section))
        {
            return Err(unsupported);
        }

        for (index, paragraph) in section.paragraphs.iter().enumerate() {
            let count = paragraph.controls.iter().filter(|c| matches!(c, Control::PageHide(_))).count();
            if count > 1 || (count != 0 && index != page as usize) {
                return Err(unsupported);
            }
        }
        let source = self.encode(DocumentFormat::Hwpx).map_err(|_| unsupported)?;
        let mut shadow = Self::open(&source).map_err(|_| unsupported)?;
        let original_layout = self.layout(PageRange(0..self.core.page_count())).map_err(|_| unsupported)?;
        if shadow.layout(PageRange(0..shadow.core.page_count())).map_err(|_| unsupported)? != original_layout {
            return Err(unsupported);
        }

        // The deletion proof excludes PageHide. Remove only the checked control
        // from the private model while retaining the reopened pagination.
        let [reopened] = shadow.core.document_mut().sections.as_mut_slice() else { return Err(unsupported) };
        let mut flags = PageHideFlags::default();
        for (index, paragraph) in reopened.paragraphs.iter_mut().enumerate() {
            let mut hides = paragraph.controls.iter().enumerate().filter_map(|(slot, control)| {
                match control { Control::PageHide(hide) => Some((slot, hide)), _ => None }
            });
            if let Some((slot, hide)) = hides.next() {
                if index != page as usize || hides.next().is_some()
                    || paragraph.ctrl_data_records.get(slot).is_some_and(Option::is_some)
                {
                    return Err(unsupported);
                }
                flags = PageHideFlags {
                    header: hide.hide_header, footer: hide.hide_footer, master_page: hide.hide_master_page,
                    border: hide.hide_border, fill: hide.hide_fill, page_number: hide.hide_page_num,
                };
                paragraph.controls.remove(slot);
                if slot < paragraph.ctrl_data_records.len() {
                    paragraph.ctrl_data_records.remove(slot);
                }
            }
        }
        let owner = shadow.preview_body_page_removal(page)?;
        Ok(PageHideTarget { owner, identity: Arc::clone(&self.page_hide_identity), flags, document_digest: Sha256::digest(&source).into() })
    }

    pub(crate) fn set_page_hide_flags(&mut self, page: u32, target: &PageHideTarget, flags: PageHideFlags)
        -> Result<bool, EditDocumentError>
    {
        if !Arc::ptr_eq(&self.page_hide_identity, &target.identity) || self.page_hide_target(page)? != *target {
            return Err(EditDocumentError::InvalidRange);
        }
        if target.flags == flags { return Ok(false); }
        let failed = EditDocumentError::EditFailed;
        let page_count = self.core.page_count();
        let layout = self.layout(PageRange(0..page_count)).map_err(|_| failed)?;
        let paragraph = target.owner.paragraph();
        let original = self.core.document();
        let original_section = &original.sections[0];
        let properties = record_digest(&original_section.section_def);
        let resources = resource_state(original, &original.doc_info, &original.doc_properties);
        let neighbors: Vec<_> = original_section.paragraphs.iter().enumerate()
            .filter(|(index, _)| *index != paragraph.paragraph)
            .map(|(_, paragraph)| record_digest(paragraph)).collect();
        let checkpoint = self.checkpoint().map_err(|_| failed)?;
        let result = (|| {
            self.core.set_page_hide_native(paragraph.section, paragraph.paragraph, flags.header, flags.footer,
                flags.master_page, flags.border, flags.fill, flags.page_number).map_err(|_| failed)?;
            let applied = self.page_hide_target(page)?;
            let actual = self.core.document();
            let actual_section = &actual.sections[0];
            let actual_neighbors = actual_section.paragraphs.iter().enumerate()
                .filter(|(index, _)| *index != paragraph.paragraph)
                .map(|(_, paragraph)| record_digest(paragraph));
            if record_digest(&actual_section.section_def) != properties
                || resource_state(actual, &actual.doc_info, &actual.doc_properties) != resources
                || !actual_neighbors.eq(neighbors)
                || applied.flags != flags || applied.owner.paragraph() != paragraph || applied.owner.text() != target.owner.text()
                || self.layout(PageRange(0..self.core.page_count())).map_err(|_| failed)? != layout
            {
                return Err(failed);
            }
            Ok(true)
        })();
        if result.is_err() {
            self.restore_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result
    }
}

#[cfg(test)]
#[test]
fn page_hide_flags_reopen_update_and_rollback() {
    use crate::{BodyParagraph, DocumentEdit, NewDocument, TextPosition, TextRange};
    let mut fixture = crate::new_document(NewDocument::default()).unwrap();
    let paragraph = BodyParagraph { section: 0, paragraph: 0 };
    fixture.apply(DocumentEdit::ReplaceText {
        range: TextRange { paragraph, bytes: 0..0 }, replacement: "onetwothree",
    }).unwrap();
    fixture.insert_page_break(TextPosition { paragraph, byte: 3 }).unwrap();
    fixture.insert_page_break(TextPosition { paragraph: BodyParagraph { paragraph: 1, ..paragraph }, byte: 3 }).unwrap();
    let bytes = fixture.encode(DocumentFormat::Hwpx).unwrap();
    let mut document = EngineDocument::open(&bytes).unwrap();
    let target = document.page_hide_target(1).unwrap();
    assert_eq!(target.flags(), PageHideFlags::default());
    assert!(document.page_hide_target(0).is_err());
    assert!(document.set_page_hide_flags(2, &target, PageHideFlags::default()).is_err());
    let mut other = EngineDocument::open(&bytes).unwrap();
    assert!(other.set_page_hide_flags(1, &target, PageHideFlags::default()).is_err());
    let flags = PageHideFlags { footer: true, border: true, ..PageHideFlags::default() };
    let checkpoint = document.checkpoint().unwrap();
    let before = document.encode(DocumentFormat::Hwpx).unwrap();
    assert_eq!(document.set_page_hide_flags(1, &target, flags), Ok(true));
    assert!(document.set_page_hide_flags(1, &target, flags).is_err());
    let saved = document.encode(DocumentFormat::Hwpx).unwrap();
    let mut reopened = EngineDocument::open(&saved).unwrap();
    let current = reopened.page_hide_target(1).unwrap();
    assert_eq!(current.flags(), flags);
    let updated = PageHideFlags { header: true, ..current.flags() };
    assert_eq!(reopened.set_page_hide_flags(1, &current, updated), Ok(true));
    assert_eq!(reopened.page_hide_target(1).unwrap().flags(), updated);
    let paragraph = &mut reopened.core.document_mut().sections[0].paragraphs[1];
    let duplicate = paragraph.controls.iter().find(|control| matches!(control, Control::PageHide(_))).unwrap().clone();
    paragraph.controls.push(duplicate);
    assert!(reopened.page_hide_target(1).is_err());
    document.restore_checkpoint(&checkpoint).unwrap();
    assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
}
