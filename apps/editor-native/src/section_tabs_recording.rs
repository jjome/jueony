use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{DocumentVersion, Jueony, PageLength};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionTabsChange {
    section: usize,
    before: PageLength,
    after: PageLength,
}

impl SectionTabsChange {
    pub(super) fn valid(self) -> bool {
        self.before != self.after && (10..=999_900).contains(&self.after.0)
    }

    pub(super) fn apply_to_copy(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        let proposal = SectionTabsProposal::preview(editor, version, self.section, self.after)?;
        if proposal.change != self {
            return Err(ReplayError::ChangedSectionTabs);
        }
        proposal.approve().apply(editor, version)
    }
}

pub struct SectionTabsProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: SectionTabsChange,
    remapped_from: Option<usize>,
}

impl SectionTabsProposal {
    pub fn preview(editor: &Jueony, version: DocumentVersion, section: usize, after: PageLength) -> Result<Self, ReplayError> {
        let before = editor.section_default_tab_spacing(version, section)
            .map_err(document_error).map_err(ReplayError::Recipe)?;
        let change = SectionTabsChange { section, before, after };
        if !change.valid() {
            return Err(ReplayError::ChangedSectionTabs);
        }
        Ok(Self { owner: editor.host_identity(), version, change, remapped_from: None })
    }

    pub fn review(&self) -> (PageLength, PageLength) {
        (self.change.before, self.change.after)
    }

    pub fn remapped_from(&self) -> Option<usize> {
        self.remapped_from
    }

    pub fn approve(self) -> ApprovedSectionTabs {
        ApprovedSectionTabs(self)
    }
}

pub struct ApprovedSectionTabs(SectionTabsProposal);

impl ApprovedSectionTabs {
    pub fn section(&self) -> usize {
        self.0.change.section
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        if editor.section_default_tab_spacing(version, change.section)
            .map_err(document_error).map_err(ReplayError::Recipe)? != change.before
        {
            return Err(ReplayError::ChangedSectionTabs);
        }
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        let change = self.0.change;
        editor.set_section_default_tab_spacing(version, change.section, change.after)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        if self.0.remapped_from.is_some() {
            return Err(ReplayError::ChangedSectionTabs);
        }
        self.check(editor, version)?;
        let change = self.0.change;
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetSectionTabs(change)] };
        editor.set_section_default_tab_spacing_with_recording(version, change.section, change.after, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_recorded_section_tabs(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionTabsProposal, ReplayError> {
        self.preview_section_tabs_replay(editor, version, section, false)
    }

    /// The caller shows both sections for confirmation before applying a remapped proposal.
    pub fn preview_section_tabs_at_selected_section(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionTabsProposal, ReplayError> {
        self.preview_section_tabs_replay(editor, version, section, true)
    }

    fn preview_section_tabs_replay(
        &self, editor: &Jueony, version: DocumentVersion, section: usize, allow_remap: bool,
    ) -> Result<SectionTabsProposal, ReplayError> {
        let [Command::SetSectionTabs(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedSectionTabs);
        };
        if !self.variables.is_empty() || change.section.checked_add(1).is_none()
            || (!allow_remap && section != change.section)
        {
            return Err(ReplayError::ChangedSectionTabs);
        }
        let mut proposal = SectionTabsProposal::preview(editor, version, section, change.after)?;
        if proposal.change.before != change.before {
            return Err(ReplayError::ChangedSectionTabs);
        }
        proposal.remapped_from = (section != change.section).then_some(change.section);
        Ok(proposal)
    }
}
