use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{DocumentVersion, Jueony, LineNumberRestart, SectionLineNumbers};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
struct Settings {
    enabled: bool,
    restart: u8,
    start: u16,
    interval: u16,
    distance: u16,
}

impl From<SectionLineNumbers> for Settings {
    fn from(value: SectionLineNumbers) -> Self {
        Self { enabled: value.enabled, restart: value.restart as u8, start: value.start, interval: value.interval, distance: value.distance }
    }
}

impl Settings {
    fn decode(self) -> Option<SectionLineNumbers> {
        let restart = match self.restart {
            1 => LineNumberRestart::Page,
            2 => LineNumberRestart::Section,
            3 => LineNumberRestart::Continue,
            _ => return None,
        };
        (self.start > 0 && self.interval > 0 && self.distance <= 14173).then_some(SectionLineNumbers {
            enabled: self.enabled, restart, start: self.start, interval: self.interval, distance: self.distance,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionLineNumbersChange {
    section: usize,
    before: Settings,
    after: Settings,
}

impl SectionLineNumbersChange {
    pub(super) fn valid(self) -> bool {
        self.before != self.after && self.before.decode().is_some() && self.after.decode().is_some()
    }
}

pub struct SectionLineNumbersProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: SectionLineNumbersChange,
    settings: SectionLineNumbers,
}

impl SectionLineNumbersProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, section: usize, settings: SectionLineNumbers,
    ) -> Result<Self, ReplayError> {
        let err = |error| ReplayError::Recipe(document_error(error));
        let before = editor.section_line_numbers(version, section).map_err(err)?;
        let setup = editor.section_page_setup(version, section).map_err(err)?;
        let change = SectionLineNumbersChange { section, before: before.into(), after: settings.into() };
        if !change.valid() || u32::from(settings.distance) >= setup.margins.left.0 {
            return Err(ReplayError::ChangedSectionLineNumbers);
        }
        Ok(Self { owner: editor.host_identity(), version, change, settings })
    }

    pub fn approve(self) -> ApprovedSectionLineNumbers {
        ApprovedSectionLineNumbers(self)
    }

    pub fn settings(&self) -> SectionLineNumbers {
        self.settings
    }
}

pub struct ApprovedSectionLineNumbers(SectionLineNumbersProposal);

impl ApprovedSectionLineNumbers {
    pub fn section(&self) -> usize {
        self.0.change.section
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        let current = editor.section_line_numbers(version, change.section)
            .map_err(document_error).map_err(ReplayError::Recipe)?;
        if Settings::from(current) != change.before {
            return Err(ReplayError::ChangedSectionLineNumbers);
        }
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        editor.set_section_line_numbers(version, self.section(), self.0.settings)
            .map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        self.check(editor, version)?;
        let change = self.0.change;
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetSectionLineNumbers(change)] };
        editor.set_section_line_numbers_with_recording(version, change.section, self.0.settings, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_recorded_section_line_numbers(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionLineNumbersProposal, ReplayError> {
        let (recorded, proposal) = self.preview_section_line_numbers_at_selected_section(editor, version, section)?;
        if recorded != section {
            return Err(ReplayError::ChangedSectionLineNumbers);
        }
        Ok(proposal)
    }

    pub fn preview_section_line_numbers_at_selected_section(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<(usize, SectionLineNumbersProposal), ReplayError> {
        let [Command::SetSectionLineNumbers(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedSectionLineNumbers);
        };
        let settings = change.after.decode().ok_or(ReplayError::ChangedSectionLineNumbers)?;
        let proposal = SectionLineNumbersProposal::preview(editor, version, section, settings)?;
        if !self.variables.is_empty() || proposal.change.before != change.before {
            return Err(ReplayError::ChangedSectionLineNumbers);
        }
        Ok((change.section, proposal))
    }
}
