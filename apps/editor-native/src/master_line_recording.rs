use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{DocumentError, DocumentFormat, DocumentPage, DocumentVersion, Jueony, PageTextRun, contracts::MasterLineStyle};
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct MasterLineChange {
    section: usize,
    hwpx: bool,
    style: MasterLineStyle,
    before: String,
    after: String,
}

fn supported_text(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= 4000
        && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

impl MasterLineChange {
    pub(super) fn valid(&self) -> bool {
        supported_text(&self.before) && supported_text(&self.after) && self.before != self.after
    }
}

fn take_visible_line(page: &mut DocumentPage, text: &str) -> Option<PageTextRun> {
    let mut matches = page.text.iter().enumerate().filter(|(_, run)| run.text == text);
    let (index, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(page.text.remove(index))
}

fn unchanged_except_line(
    old: &mut DocumentPage, new: &mut DocumentPage, change: &MasterLineChange,
) -> bool {
    let Some(mut prior) = take_visible_line(old, &change.before) else { return false };
    let Some(next) = take_visible_line(new, &change.after) else { return false };
    prior.text.clone_from(&next.text);
    prior.bounds.width = next.bounds.width;
    prior == next
}

fn recipe_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}

pub struct MasterLineProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: MasterLineChange,
}

impl MasterLineProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, section: usize, format: DocumentFormat, after: String,
    ) -> Result<Self, ReplayError> {
        let before = editor.section_master_line(version, section).map_err(recipe_error)?
            .ok_or(ReplayError::ChangedMasterLine)?;
        let style = editor.section_master_line_style(version, section).map_err(recipe_error)?;
        let change = MasterLineChange { section, hwpx: format == DocumentFormat::Hwpx, style, before, after };
        if !change.valid() {
            return Err(ReplayError::ChangedMasterLine);
        }
        let page = super::section_columns_recording::single_page(editor, version, section)
            .map_err(|_| ReplayError::ChangedMasterLine)?;
        let mut copy = crate::open();
        let bytes = editor.encode_document(version, format).map_err(recipe_error)?;
        let copied = copy.open_document(&bytes).map_err(recipe_error)?;
        if copy.section_master_line(copied, section).map_err(recipe_error)?.as_deref() != Some(change.before.as_str())
            || copy.section_master_line_style(copied, section).map_err(recipe_error)? != style
        {
            return Err(ReplayError::ChangedMasterLine);
        }
        let updated = copy.set_section_master_line(copied, section, Some(&change.after)).map_err(recipe_error)?;
        let bytes = copy.encode_document(updated, format).map_err(recipe_error)?;
        let reopened = copy.open_document(&bytes).map_err(recipe_error)?;
        let total = editor.page_layout(version, 0..0).map_err(recipe_error)?.total_pages;
        if copy.section_master_line(reopened, section).map_err(recipe_error)?.as_deref() != Some(change.after.as_str())
            || copy.section_master_line_style(reopened, section).map_err(recipe_error)? != style
            || copy.page_layout(reopened, 0..0).map_err(recipe_error)?.total_pages != total
        {
            return Err(ReplayError::ChangedMasterLine);
        }
        let mut start = 0;
        while start < total {
            let end = start.saturating_add(4).min(total);
            let mut old = editor.page_layout(version, start..end).map_err(recipe_error)?;
            let mut new = copy.page_layout(reopened, start..end).map_err(recipe_error)?;
            if (start..end).contains(&page) {
                let index = (page - start) as usize;
                if !unchanged_except_line(&mut old.pages[index], &mut new.pages[index], &change) {
                    return Err(ReplayError::ChangedMasterLine);
                }
            }
            if old.pages != new.pages {
                return Err(ReplayError::ChangedMasterLine);
            }
            start = end;
        }
        Ok(Self { owner: editor.host_identity(), version, change })
    }

    pub fn review(&self) -> (&str, &str) {
        (&self.change.before, &self.change.after)
    }

    pub fn approve(self) -> ApprovedMasterLineRecording {
        ApprovedMasterLineRecording(self)
    }
}

pub struct ApprovedMasterLineRecording(MasterLineProposal);

impl ApprovedMasterLineRecording {
    pub fn section(&self) -> usize {
        self.0.change.section
    }

    pub fn apply<P>(
        self, editor: &mut Jueony, version: DocumentVersion,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        match publish {
            Some(publish) => {
                let after = change.after.clone();
                let section = change.section;
                let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::ReplaceMasterLine(change)] };
                editor.record_section_master_line(version, section, &after, || publish(&recipe))
                    .map_err(recipe_error)
            }
            None => editor.set_section_master_line(version, change.section, Some(&change.after)).map(Ok).map_err(recipe_error),
        }
    }
}

impl DocumentMacro {
    pub fn preview_recorded_master_line(
        &self, editor: &Jueony, version: DocumentVersion, section: usize, format: DocumentFormat,
    ) -> Result<MasterLineProposal, ReplayError> {
        let [Command::ReplaceMasterLine(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedMasterLine);
        };
        if !self.variables.is_empty() || change.section != section || change.hwpx != (format == DocumentFormat::Hwpx) {
            return Err(ReplayError::ChangedMasterLine);
        }
        let proposal = MasterLineProposal::preview(editor, version, section, format, change.after.clone())?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedMasterLine);
        }
        Ok(proposal)
    }
}
