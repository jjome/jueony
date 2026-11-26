use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{DocumentFormat, DocumentVersion, Jueony, PageLength, TextPosition};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionColumnsChange {
    section: usize,
    hwpx: bool,
    to_two: bool,
}

fn fixed(two: bool) -> (u8, PageLength) {
    if two { (2, PageLength(1200)) } else { (1, PageLength(0)) }
}

pub(super) fn single_page(editor: &Jueony, version: DocumentVersion, section: usize) -> Result<u32, ReplayError> {
    let err = |error| ReplayError::Recipe(document_error(error));
    let mut page = None;
    for paragraph in editor.editable_body_addresses_in_section(version, section).map_err(err)? {
        let text = editor.paragraph(version, paragraph).map_err(err)?;
        for byte in [0, text.len()] {
            let index = editor.caret_rect(version, TextPosition { paragraph, byte }).map_err(err)?.page_index;
            if page.is_some_and(|page| page != index) {
                return Err(ReplayError::ChangedSectionColumns);
            }
            page = Some(index);
        }
    }
    page.ok_or(ReplayError::ChangedSectionColumns)
}

pub struct SectionColumnsProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: SectionColumnsChange,
    remapped_from: Option<usize>,
}

impl SectionColumnsProposal {
    pub fn preview(editor: &Jueony, version: DocumentVersion, section: usize, format: DocumentFormat) -> Result<Self, ReplayError> {
        let err = |error| ReplayError::Recipe(document_error(error));
        let previous = editor.section_columns(version, section).map_err(err)?;
        let to_two = previous == fixed(false);
        if !to_two && previous != fixed(true) {
            return Err(ReplayError::ChangedSectionColumns);
        }
        let page = single_page(editor, version, section)?;
        let before = editor.encode_document(version, format).map_err(err)?;
        let mut copy = crate::open();
        let copied = copy.open_document(&before).map_err(err)?;
        let (count, gap) = fixed(to_two);
        let updated = copy.set_section_columns(copied, section, count, gap).map_err(err)?;
        let after = copy.encode_document(updated, format).map_err(err)?;
        let reopened = copy.open_document(&after).map_err(err)?;
        let count_pages = editor.page_layout(version, 0..0).map_err(err)?.total_pages;
        if copy.section_columns(reopened, section).map_err(err)? != (count, gap)
            || single_page(&copy, reopened, section)? != page
            || copy.page_layout(reopened, 0..0).map_err(err)?.total_pages != count_pages
        {
            return Err(ReplayError::ChangedSectionColumns);
        }
        const PAGE_BATCH: u32 = 4;
        for range in [0..page, page + 1..count_pages] {
            let mut start = range.start;
            while start < range.end {
                let end = start.saturating_add(PAGE_BATCH).min(range.end);
                let old_layout = editor.page_layout(version, start..end).map_err(err)?;
                let new_layout = copy.page_layout(reopened, start..end).map_err(err)?;
                if old_layout.pages != new_layout.pages {
                    return Err(ReplayError::ChangedSectionColumns);
                }
                start = end;
            }
        }
        Ok(Self {
            owner: editor.host_identity(), version, remapped_from: None,
            change: SectionColumnsChange { section, hwpx: format == DocumentFormat::Hwpx, to_two },
        })
    }

    pub fn review(&self) -> [(u8, PageLength); 2] {
        [fixed(!self.change.to_two), fixed(self.change.to_two)]
    }

    pub fn approve(self) -> ApprovedSectionColumns {
        ApprovedSectionColumns(self)
    }

    pub fn remapped_from(&self) -> Option<usize> {
        self.remapped_from
    }
}

pub struct ApprovedSectionColumns(SectionColumnsProposal);

impl ApprovedSectionColumns {
    pub fn is_remapped(&self) -> bool {
        self.0.remapped_from.is_some()
    }

    pub fn section(&self) -> usize {
        self.0.change.section
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        let (count, gap) = fixed(self.0.change.to_two);
        editor.set_section_columns(version, self.section(), count, gap)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        if self.is_remapped() {
            return Err(ReplayError::ChangedSectionColumns);
        }
        self.check(editor, version)?;
        let change = self.0.change;
        let (count, gap) = fixed(change.to_two);
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetSectionColumns(change)] };
        editor.set_section_columns_with_recording(version, change.section, count, gap, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_recorded_section_columns(
        &self, editor: &Jueony, version: DocumentVersion, section: usize, format: DocumentFormat,
    ) -> Result<SectionColumnsProposal, ReplayError> {
        self.preview_section_columns_replay(editor, version, section, format, false)
    }

    /// The caller must confirm the recorded and selected sections before applying a remapped proposal.
    pub fn preview_section_columns_at_selected_section(
        &self, editor: &Jueony, version: DocumentVersion, selected_section: usize, format: DocumentFormat,
    ) -> Result<SectionColumnsProposal, ReplayError> {
        self.preview_section_columns_replay(editor, version, selected_section, format, true)
    }

    fn preview_section_columns_replay(
        &self, editor: &Jueony, version: DocumentVersion, section: usize, format: DocumentFormat,
        allow_remap: bool,
    ) -> Result<SectionColumnsProposal, ReplayError> {
        let [Command::SetSectionColumns(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedSectionColumns);
        };
        if !self.variables.is_empty() || change.section.checked_add(1).is_none()
            || (!allow_remap && change.section != section)
            || change.hwpx != (format == DocumentFormat::Hwpx)
        {
            return Err(ReplayError::ChangedSectionColumns);
        }
        let mut proposal = SectionColumnsProposal::preview(editor, version, section, format)?;
        if proposal.change.to_two != change.to_two {
            return Err(ReplayError::ChangedSectionColumns);
        }
        proposal.remapped_from = (change.section != section).then_some(change.section);
        Ok(proposal)
    }
}
