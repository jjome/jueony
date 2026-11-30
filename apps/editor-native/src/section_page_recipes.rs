//! NR-23 G088: section, page and master-page recipes recorded after schema 37.
//!
//! Each recipe stores the reviewed target, the value it replaces and the section
//! paper it was recorded on. Replay rereads all three and refuses a target that
//! differs. Recording publishes the recipe before the edit is committed, so a
//! failed publication restores the document and its history.
use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{
    BackgroundParity, DocumentError, DocumentFormat, DocumentVersion, Jueony, PageBorderInclusion, PageBorderPages,
    SectionPageBorderPolicy, SectionPageSetup,
};
use std::sync::Arc;

fn recipe_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}

fn color_label(color: Option<[u8; 3]>) -> String {
    color.map_or_else(|| "배경 없음".to_owned(), |[red, green, blue]| format!("#{red:02X}{green:02X}{blue:02X}"))
}

/// Stored border visibility: displayed pages, then header and footer inclusion per parity slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
struct StoredBorderPolicy {
    pages: u8,
    both: (bool, bool),
    odd: (bool, bool),
    even: (bool, bool),
}

impl StoredBorderPolicy {
    fn encode(policy: SectionPageBorderPolicy) -> Self {
        let pair = |inclusion: PageBorderInclusion| (inclusion.header, inclusion.footer);
        Self {
            pages: match policy.pages {
                PageBorderPages::All => 0,
                PageBorderPages::FirstOnly => 1,
                PageBorderPages::ExceptFirst => 2,
            },
            both: pair(policy.both),
            odd: pair(policy.odd),
            even: pair(policy.even),
        }
    }

    fn decode(self) -> Option<SectionPageBorderPolicy> {
        let inclusion = |(header, footer): (bool, bool)| PageBorderInclusion { header, footer };
        Some(SectionPageBorderPolicy {
            pages: match self.pages {
                0 => PageBorderPages::All,
                1 => PageBorderPages::FirstOnly,
                2 => PageBorderPages::ExceptFirst,
                _ => return None,
            },
            both: inclusion(self.both),
            odd: inclusion(self.odd),
            even: inclusion(self.even),
        })
    }
}

fn describe_border(section: usize, policy: SectionPageBorderPolicy) -> String {
    let pages = match policy.pages {
        PageBorderPages::All => "모든 쪽",
        PageBorderPages::FirstOnly => "첫 쪽만",
        PageBorderPages::ExceptFirst => "첫 쪽 제외",
    };
    let slot = |name: &str, inclusion: PageBorderInclusion| format!(
        "{name}: 머리말 {} · 꼬리말 {}",
        if inclusion.header { "포함" } else { "제외" },
        if inclusion.footer { "포함" } else { "제외" },
    );
    format!(
        "구역 {} · 쪽 테두리 표시 {pages}\n{}\n{}\n{}",
        section + 1, slot("양쪽", policy.both), slot("홀수 쪽", policy.odd), slot("짝수 쪽", policy.even),
    )
}

/// Which pages of one section show the page border and whether it encloses the header and footer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionPageBorderChange {
    section: usize,
    paper: SectionPageSetup,
    before: StoredBorderPolicy,
    after: StoredBorderPolicy,
}

impl SectionPageBorderChange {
    pub(super) fn valid(self) -> bool {
        self.before != self.after && self.section.checked_add(1).is_some()
            && self.before.decode().is_some() && self.after.decode().is_some()
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, section: usize, after: SectionPageBorderPolicy,
    ) -> Result<(Self, SectionPageBorderPolicy), ReplayError> {
        let before = editor.section_page_border_policy(version, section).map_err(recipe_error)?;
        let change = Self {
            section,
            paper: editor.section_page_setup(version, section).map_err(recipe_error)?,
            before: StoredBorderPolicy::encode(before),
            after: StoredBorderPolicy::encode(after),
        };
        if !change.valid() {
            return Err(ReplayError::ChangedSectionPageBorder);
        }
        Ok((change, before))
    }

    /// Replays the stored change in a private copy, such as a reviewed business-form copy.
    pub(super) fn apply_to_copy(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        let after = self.after.decode().ok_or(ReplayError::ChangedSectionPageBorder)?;
        if Self::capture(editor, version, self.section, after)?.0 != self {
            return Err(ReplayError::ChangedSectionPageBorder);
        }
        editor.set_section_page_border_policy(version, self.section, after).map_err(recipe_error)
    }
}

pub struct SectionPageBorderProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: SectionPageBorderChange,
    policies: [SectionPageBorderPolicy; 2],
    remapped_from: Option<usize>,
}

impl SectionPageBorderProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, section: usize, after: SectionPageBorderPolicy,
    ) -> Result<Self, ReplayError> {
        let (change, before) = SectionPageBorderChange::capture(editor, version, section, after)?;
        Ok(Self { owner: editor.host_identity(), version, change, policies: [before, after], remapped_from: None })
    }

    pub fn section(&self) -> usize {
        self.change.section
    }

    /// The reviewed policy before and after the change.
    pub fn review(&self) -> [SectionPageBorderPolicy; 2] {
        self.policies
    }

    /// The section the recipe was recorded on when it is replayed on another selected section.
    pub fn remapped_from(&self) -> Option<usize> {
        self.remapped_from
    }

    pub fn review_text(&self) -> (String, String) {
        let [before, after] = self.policies;
        let section = self.change.section;
        let before = describe_border(section, before);
        let before = match self.remapped_from {
            Some(recorded) => format!("기록된 구역 {}\n현재 선택한 {before}", recorded + 1),
            None => before,
        };
        (before, describe_border(section, after))
    }

    pub fn approve(self) -> ApprovedSectionPageBorder {
        ApprovedSectionPageBorder(self)
    }
}

pub struct ApprovedSectionPageBorder(SectionPageBorderProposal);

impl ApprovedSectionPageBorder {
    pub fn section(&self) -> usize {
        self.0.change.section
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        if SectionPageBorderChange::capture(editor, version, change.section, self.0.policies[1])?.0 != change {
            return Err(ReplayError::ChangedSectionPageBorder);
        }
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        editor.set_section_page_border_policy(version, self.0.change.section, self.0.policies[1]).map_err(recipe_error)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        if self.0.remapped_from.is_some() {
            return Err(ReplayError::ChangedSectionPageBorder);
        }
        self.check(editor, version)?;
        let change = self.0.change;
        let after = self.0.policies[1];
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetSectionPageBorder(change)] };
        editor.set_section_page_border_policy_with_recording(version, change.section, after, || publish(&recipe))
            .map_err(recipe_error)
    }
}

/// A solid background shown only on the odd or only on the even pages of one section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct SectionParityBackgroundChange {
    section: usize,
    odd: bool,
    paper: SectionPageSetup,
    other: Option<[u8; 3]>,
    before: Option<[u8; 3]>,
    after: Option<[u8; 3]>,
}

impl SectionParityBackgroundChange {
    pub(super) fn valid(self) -> bool {
        self.before != self.after && self.section.checked_add(1).is_some()
    }

    fn parity(self) -> BackgroundParity {
        if self.odd { BackgroundParity::Odd } else { BackgroundParity::Even }
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, section: usize, parity: BackgroundParity, after: Option<[u8; 3]>,
    ) -> Result<Self, ReplayError> {
        let odd = parity == BackgroundParity::Odd;
        let opposite = if odd { BackgroundParity::Even } else { BackgroundParity::Odd };
        let change = Self {
            section,
            odd,
            paper: editor.section_page_setup(version, section).map_err(recipe_error)?,
            other: editor.section_parity_background(version, section, opposite).map_err(recipe_error)?,
            before: editor.section_parity_background(version, section, parity).map_err(recipe_error)?,
            after,
        };
        if !change.valid() {
            return Err(ReplayError::ChangedSectionParityBackground);
        }
        Ok(change)
    }

    fn describe(self, color: Option<[u8; 3]>) -> String {
        format!(
            "구역 {} · {} 쪽 배경\n{}\n반대쪽 쪽: {}",
            self.section + 1, if self.odd { "홀수" } else { "짝수" }, color_label(color), color_label(self.other),
        )
    }

    /// Replays the stored change in a private copy, such as a reviewed business-form copy.
    pub(super) fn apply_to_copy(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        if Self::capture(editor, version, self.section, self.parity(), self.after)? != self {
            return Err(ReplayError::ChangedSectionParityBackground);
        }
        editor.set_section_parity_background(version, self.section, self.parity(), self.after).map_err(recipe_error)
    }
}

pub struct SectionParityBackgroundProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: SectionParityBackgroundChange,
    remapped_from: Option<usize>,
}

impl SectionParityBackgroundProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, section: usize, parity: BackgroundParity, after: Option<[u8; 3]>,
    ) -> Result<Self, ReplayError> {
        let change = SectionParityBackgroundChange::capture(editor, version, section, parity, after)?;
        Ok(Self { owner: editor.host_identity(), version, change, remapped_from: None })
    }

    pub fn section(&self) -> usize {
        self.change.section
    }

    pub fn parity(&self) -> BackgroundParity {
        self.change.parity()
    }

    /// The reviewed solid color before and after the change. `None` is no solid background.
    pub fn review(&self) -> [Option<[u8; 3]>; 2] {
        [self.change.before, self.change.after]
    }

    pub fn remapped_from(&self) -> Option<usize> {
        self.remapped_from
    }

    pub fn review_text(&self) -> (String, String) {
        let before = self.change.describe(self.change.before);
        let before = match self.remapped_from {
            Some(recorded) => format!("기록된 구역 {}\n현재 선택한 {before}", recorded + 1),
            None => before,
        };
        (before, self.change.describe(self.change.after))
    }

    pub fn approve(self) -> ApprovedSectionParityBackground {
        ApprovedSectionParityBackground(self)
    }
}

pub struct ApprovedSectionParityBackground(SectionParityBackgroundProposal);

impl ApprovedSectionParityBackground {
    pub fn section(&self) -> usize {
        self.0.change.section
    }

    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        if SectionParityBackgroundChange::capture(editor, version, change.section, change.parity(), change.after)? != change {
            return Err(ReplayError::ChangedSectionParityBackground);
        }
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        let change = self.0.change;
        editor.set_section_parity_background(version, change.section, change.parity(), change.after).map_err(recipe_error)
    }

    pub fn record<P>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), P>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        if self.0.remapped_from.is_some() {
            return Err(ReplayError::ChangedSectionParityBackground);
        }
        self.check(editor, version)?;
        let change = self.0.change;
        let recipe = DocumentMacro {
            variables: BTreeMap::new(), commands: vec![Command::SetSectionParityBackground(change)],
        };
        editor.set_section_parity_background_with_recording(
            version, change.section, change.parity(), change.after, || publish(&recipe),
        ).map_err(recipe_error)
    }
}

fn supported_master_text(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= 4000
        && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'))
}

/// A new one-line master page for a section that does not own one yet.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct MasterLineCreation {
    section: usize,
    hwpx: bool,
    paper: SectionPageSetup,
    text: String,
}

impl MasterLineCreation {
    pub(super) fn valid(&self) -> bool {
        supported_master_text(&self.text) && self.section.checked_add(1).is_some()
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, section: usize, hwpx: bool, text: &str,
    ) -> Result<Self, ReplayError> {
        if editor.section_master_line(version, section).map_err(recipe_error)?.is_some() {
            return Err(ReplayError::ChangedMasterLine);
        }
        let creation = Self {
            section,
            hwpx,
            paper: editor.section_page_setup(version, section).map_err(recipe_error)?,
            text: text.to_owned(),
        };
        if !creation.valid() {
            return Err(ReplayError::ChangedMasterLine);
        }
        Ok(creation)
    }

    /// Replays the stored creation in a private copy. The copy's file format is chosen by its caller.
    pub(super) fn apply_to_copy(&self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        if Self::capture(editor, version, self.section, self.hwpx, &self.text)? != *self {
            return Err(ReplayError::ChangedMasterLine);
        }
        editor.set_section_master_line(version, self.section, Some(self.text.as_str())).map_err(recipe_error)
    }
}

pub struct MasterLineCreationProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    creation: MasterLineCreation,
}

impl MasterLineCreationProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, section: usize, format: DocumentFormat, text: &str,
    ) -> Result<Self, ReplayError> {
        let creation = MasterLineCreation::capture(editor, version, section, format == DocumentFormat::Hwpx, text)?;
        Ok(Self { owner: editor.host_identity(), version, creation })
    }

    pub fn section(&self) -> usize {
        self.creation.section
    }

    /// The reviewed new master-page line.
    pub fn review(&self) -> &str {
        &self.creation.text
    }

    pub fn review_text(&self) -> (String, String) {
        let kind = if self.creation.hwpx { "HWPX" } else { "HWP" };
        let label = format!("구역 {} · {kind} · 양쪽 공통 바탕쪽", self.creation.section + 1);
        (format!("{label}\n바탕쪽 없음"), format!("{label}\n{}", self.creation.text))
    }

    pub fn approve(self) -> ApprovedMasterLineCreation {
        ApprovedMasterLineCreation(self)
    }
}

pub struct ApprovedMasterLineCreation(MasterLineCreationProposal);

impl ApprovedMasterLineCreation {
    pub fn section(&self) -> usize {
        self.0.creation.section
    }

    /// Creates the reviewed line. With `publish`, the recipe is published in the same edit transaction.
    pub fn apply<P>(
        self, editor: &mut Jueony, version: DocumentVersion,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let creation = self.0.creation;
        if MasterLineCreation::capture(editor, version, creation.section, creation.hwpx, &creation.text)? != creation {
            return Err(ReplayError::ChangedMasterLine);
        }
        let section = creation.section;
        let text = creation.text.clone();
        match publish {
            Some(publish) => {
                let recipe = DocumentMacro {
                    variables: BTreeMap::new(), commands: vec![Command::CreateMasterLine(creation)],
                };
                editor.record_section_master_line(version, section, Some(text.as_str()), || publish(&recipe))
                    .map_err(recipe_error)
            }
            None => editor.set_section_master_line(version, section, Some(text.as_str())).map(Ok).map_err(recipe_error),
        }
    }
}

impl DocumentMacro {
    pub fn is_section_page_border_recording(&self) -> bool {
        matches!(self.commands.as_slice(), [Command::SetSectionPageBorder(_)])
    }

    pub fn is_section_parity_background_recording(&self) -> bool {
        matches!(self.commands.as_slice(), [Command::SetSectionParityBackground(_)])
    }

    pub fn is_master_line_creation_recording(&self) -> bool {
        matches!(self.commands.as_slice(), [Command::CreateMasterLine(_)])
    }

    pub fn preview_recorded_section_page_border(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionPageBorderProposal, ReplayError> {
        self.preview_section_page_border_replay(editor, version, section, false)
    }

    /// The caller shows both sections for confirmation before applying a remapped proposal.
    pub fn preview_section_page_border_at_selected_section(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionPageBorderProposal, ReplayError> {
        self.preview_section_page_border_replay(editor, version, section, true)
    }

    fn preview_section_page_border_replay(
        &self, editor: &Jueony, version: DocumentVersion, section: usize, allow_remap: bool,
    ) -> Result<SectionPageBorderProposal, ReplayError> {
        let [Command::SetSectionPageBorder(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedSectionPageBorder);
        };
        if !self.variables.is_empty() || !change.valid() || (!allow_remap && section != change.section) {
            return Err(ReplayError::ChangedSectionPageBorder);
        }
        let after = change.after.decode().ok_or(ReplayError::ChangedSectionPageBorder)?;
        let mut proposal = SectionPageBorderProposal::preview(editor, version, section, after)?;
        if proposal.change.before != change.before || proposal.change.paper != change.paper {
            return Err(ReplayError::ChangedSectionPageBorder);
        }
        proposal.remapped_from = (section != change.section).then_some(change.section);
        Ok(proposal)
    }

    pub fn preview_recorded_section_parity_background(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionParityBackgroundProposal, ReplayError> {
        self.preview_section_parity_background_replay(editor, version, section, false)
    }

    /// The caller shows both sections for confirmation before applying a remapped proposal.
    pub fn preview_section_parity_background_at_selected_section(
        &self, editor: &Jueony, version: DocumentVersion, section: usize,
    ) -> Result<SectionParityBackgroundProposal, ReplayError> {
        self.preview_section_parity_background_replay(editor, version, section, true)
    }

    fn preview_section_parity_background_replay(
        &self, editor: &Jueony, version: DocumentVersion, section: usize, allow_remap: bool,
    ) -> Result<SectionParityBackgroundProposal, ReplayError> {
        let [Command::SetSectionParityBackground(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedSectionParityBackground);
        };
        if !self.variables.is_empty() || !change.valid() || (!allow_remap && section != change.section) {
            return Err(ReplayError::ChangedSectionParityBackground);
        }
        let mut proposal = SectionParityBackgroundProposal::preview(editor, version, section, change.parity(), change.after)?;
        let current = proposal.change;
        if current.before != change.before || current.other != change.other || current.paper != change.paper {
            return Err(ReplayError::ChangedSectionParityBackground);
        }
        proposal.remapped_from = (section != change.section).then_some(change.section);
        Ok(proposal)
    }

    pub fn preview_recorded_master_line_creation(
        &self, editor: &Jueony, version: DocumentVersion, section: usize, format: DocumentFormat,
    ) -> Result<MasterLineCreationProposal, ReplayError> {
        let [Command::CreateMasterLine(creation)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedMasterLine);
        };
        if !self.variables.is_empty() || !creation.valid() || creation.section != section
            || creation.hwpx != (format == DocumentFormat::Hwpx)
        {
            return Err(ReplayError::ChangedMasterLine);
        }
        let proposal = MasterLineCreationProposal::preview(editor, version, section, format, &creation.text)?;
        if proposal.creation != *creation {
            return Err(ReplayError::ChangedMasterLine);
        }
        Ok(proposal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Paragraph, TextPosition, open};

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    fn blank(format: DocumentFormat) -> Vec<u8> {
        let mut seed = open();
        let version = seed.create_document().unwrap();
        seed.encode_document(version, format).unwrap()
    }

    fn two_sections(format: DocumentFormat) -> Vec<u8> {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let body = seed.paste_body(blank, at, at, "앞뒤").unwrap().version;
        let split = seed.insert_section_break(body, TextPosition { paragraph: at.paragraph, byte: "앞".len() })
            .unwrap().version;
        seed.encode_document(split, format).unwrap()
    }

    #[test]
    fn g088_page_border_recipe_records_replays_and_rolls_back() {
        for format in FORMATS {
            let bytes = blank(format);
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let before = editor.section_page_border_policy(version, 0).unwrap();
            let mut after = SectionPageBorderPolicy {
                pages: if before.pages == PageBorderPages::FirstOnly { PageBorderPages::All } else { PageBorderPages::FirstOnly },
                ..before
            };
            after.odd.header = !before.odd.header;

            let unchanged = SectionPageBorderProposal::preview(&editor, version, 0, before);
            assert!(matches!(unchanged, Err(ReplayError::ChangedSectionPageBorder)), "{format:?}");

            let rejected = SectionPageBorderProposal::preview(&editor, version, 0, after).unwrap().approve()
                .record(&mut editor, version, |_| Err::<(), &str>("publish")).unwrap();
            assert_eq!(rejected, Err("publish"), "{format:?}");
            assert_eq!(editor.section_page_border_policy(version, 0).unwrap(), before, "{format:?}");
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}");

            let mut saved = None;
            let proposal = SectionPageBorderProposal::preview(&editor, version, 0, after).unwrap();
            assert_eq!(proposal.review(), [before, after]);
            let edited = proposal.approve().record(&mut editor, version, |recipe| {
                saved = Some(recipe.clone());
                Ok::<(), ()>(())
            }).unwrap().unwrap();
            let recipe = saved.unwrap();
            assert!(recipe.is_section_page_border_recording());
            #[cfg(windows)]
            {
                assert!(recipe.is_valid_recording());
                assert_eq!(recipe.recording_schema(), 38);
                let json = serde_json::to_vec(&recipe).unwrap();
                assert_eq!(serde_json::from_slice::<DocumentMacro>(&json).unwrap(), recipe);
            }
            assert_eq!(editor.section_page_border_policy(edited, 0).unwrap(), after, "{format:?}");
            assert!(matches!(recipe.preview_recorded_section_page_border(&editor, edited, 0),
                Err(ReplayError::ChangedSectionPageBorder)), "{format:?}: already applied");
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.section_page_border_policy(undone, 0).unwrap(), before, "{format:?}");
            assert_eq!(editor.undo(undone), Err(DocumentError::HistoryUnavailable), "{format:?}: one undo step");

            // The stored recipe replays on a separate copy of the same form and survives a save and reopen.
            let mut copy = open();
            let source = copy.open_document(&bytes).unwrap();
            let stale = recipe.preview_recorded_section_page_border(&copy, source, 0).unwrap().approve();
            let replayed = recipe.preview_recorded_section_page_border(&copy, source, 0).unwrap().approve()
                .apply(&mut copy, source).unwrap();
            assert!(stale.apply(&mut copy, replayed).is_err(), "{format:?}: stale approval");
            let reopened = copy.encode_document(replayed, format).unwrap();
            let reopened = copy.open_document(&reopened).unwrap();
            assert_eq!(copy.section_page_border_policy(reopened, 0).unwrap(), after, "{format:?}: reopened");

            let (staged, staged_version) = recipe.stage(&bytes, &BTreeMap::new()).unwrap();
            assert_eq!(staged.section_page_border_policy(staged_version, 0).unwrap(), after, "{format:?}: staged copy");
        }
    }

    #[test]
    fn g088_page_border_recipe_maps_only_to_a_reviewed_other_section() {
        for format in FORMATS {
            let bytes = two_sections(format);
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let before = editor.section_page_border_policy(version, 0).unwrap();
            let after = SectionPageBorderPolicy {
                pages: if before.pages == PageBorderPages::ExceptFirst { PageBorderPages::All } else { PageBorderPages::ExceptFirst },
                ..before
            };
            let mut saved = None;
            let edited = SectionPageBorderProposal::preview(&editor, version, 0, after).unwrap().approve()
                .record(&mut editor, version, |recipe| {
                    saved = Some(recipe.clone());
                    Ok::<(), ()>(())
                }).unwrap().unwrap();
            let recipe = saved.unwrap();
            let neighbor = editor.section_page_border_policy(edited, 1).unwrap();
            assert!(matches!(recipe.preview_recorded_section_page_border(&editor, edited, 1),
                Err(ReplayError::ChangedSectionPageBorder)), "{format:?}: exact replay keeps its section");
            if neighbor == before
                && editor.section_page_setup(edited, 1).unwrap() == editor.section_page_setup(edited, 0).unwrap()
            {
                let remapped = recipe.preview_section_page_border_at_selected_section(&editor, edited, 1).unwrap();
                assert_eq!(remapped.remapped_from(), Some(0), "{format:?}");
                let recorded: Result<Result<DocumentVersion, ()>, ReplayError> = recipe
                    .preview_section_page_border_at_selected_section(&editor, edited, 1).unwrap().approve()
                    .record(&mut editor, edited, |_| Ok(()));
                assert!(matches!(recorded, Err(ReplayError::ChangedSectionPageBorder)),
                    "{format:?}: a remapped replay is not a new recording");
                let mapped = remapped.approve().apply(&mut editor, edited).unwrap();
                assert_eq!(editor.section_page_border_policy(mapped, 1).unwrap(), after, "{format:?}");
                assert_eq!(editor.section_page_border_policy(mapped, 0).unwrap(), after, "{format:?}: first section kept");
            }
        }
    }

    #[test]
    fn g088_parity_background_recipe_records_replays_and_rolls_back() {
        let mut recorded = 0;
        for format in FORMATS {
            let bytes = blank(format);
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            // A file format whose engine cannot read parity fills refuses the recipe before any edit.
            let (Ok(before), Ok(even)) = (
                editor.section_parity_background(version, 0, BackgroundParity::Odd),
                editor.section_parity_background(version, 0, BackgroundParity::Even),
            ) else {
                assert!(SectionParityBackgroundProposal::preview(&editor, version, 0, BackgroundParity::Odd, Some([1, 2, 3])).is_err());
                continue;
            };
            recorded += 1;
            let after = Some(if before == Some([0xEE, 0xF3, 0xFA]) { [0xFA, 0xF3, 0xEE] } else { [0xEE, 0xF3, 0xFA] });

            let rejected = SectionParityBackgroundProposal::preview(&editor, version, 0, BackgroundParity::Odd, after).unwrap()
                .approve().record(&mut editor, version, |_| Err::<(), &str>("publish")).unwrap();
            assert_eq!(rejected, Err("publish"), "{format:?}");
            assert_eq!(editor.section_parity_background(version, 0, BackgroundParity::Odd).unwrap(), before, "{format:?}");
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}");

            let mut saved = None;
            let proposal = SectionParityBackgroundProposal::preview(&editor, version, 0, BackgroundParity::Odd, after).unwrap();
            assert_eq!(proposal.review(), [before, after]);
            let edited = proposal.approve().record(&mut editor, version, |recipe| {
                saved = Some(recipe.clone());
                Ok::<(), ()>(())
            }).unwrap().unwrap();
            let recipe = saved.unwrap();
            assert!(recipe.is_section_parity_background_recording());
            #[cfg(windows)]
            {
                assert!(recipe.is_valid_recording());
                assert_eq!(recipe.recording_schema(), 38);
                let json = serde_json::to_vec(&recipe).unwrap();
                assert_eq!(serde_json::from_slice::<DocumentMacro>(&json).unwrap(), recipe);
            }
            assert_eq!(editor.section_parity_background(edited, 0, BackgroundParity::Odd).unwrap(), after, "{format:?}");
            assert_eq!(editor.section_parity_background(edited, 0, BackgroundParity::Even).unwrap(), even, "{format:?}: even pages kept");
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.section_parity_background(undone, 0, BackgroundParity::Odd).unwrap(), before, "{format:?}");

            let mut copy = open();
            let source = copy.open_document(&bytes).unwrap();
            let replayed = recipe.preview_recorded_section_parity_background(&copy, source, 0).unwrap().approve()
                .apply(&mut copy, source).unwrap();
            let reopened = copy.encode_document(replayed, format).unwrap();
            let reopened = copy.open_document(&reopened).unwrap();
            assert_eq!(copy.section_parity_background(reopened, 0, BackgroundParity::Odd).unwrap(), after, "{format:?}: reopened");
            assert_eq!(copy.section_parity_background(reopened, 0, BackgroundParity::Even).unwrap(), even, "{format:?}: reopened even");
            assert!(matches!(recipe.preview_recorded_section_parity_background(&copy, reopened, 0),
                Err(ReplayError::ChangedSectionParityBackground)), "{format:?}: already applied");
        }
        assert!(recorded > 0, "parity backgrounds must be recordable in at least one file format");
    }

    #[cfg(windows)]
    #[test]
    fn g088_section_recipes_publish_to_the_workspace_and_exchange_as_json() {
        use crate::macro_store::{MacroStore, MacroStoreError};
        use crate::workspaces::{WorkspaceCommand, WorkspaceStore};

        let scratch = tempfile::tempdir().unwrap();
        let mut workspaces = WorkspaceStore::open(scratch.path()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "구역 명령 교환" }).unwrap();
        let workspace = workspaces.state().active_workspace().unwrap();
        let receiver_path = scratch.path().join("receiver");
        std::fs::create_dir(&receiver_path).unwrap();
        let sender = MacroStore::open(scratch.path()).unwrap();
        let receiver = MacroStore::open(&receiver_path).unwrap();
        let exchange = |name: &str, label: &str| {
            let recipe = sender.load_recording(workspace, name).unwrap().expect("published with the edit");
            assert_eq!(recipe.recording_schema(), 38, "{name}");
            let json = scratch.path().join(format!("{name}.json"));
            let destination = receiver.save(workspace, name, "전", "후").unwrap();
            sender.export_manual_recording(workspace, name, &recipe, &json).unwrap();
            let reviewed = MacroStore::preview_manual_import(&json, workspace).unwrap();
            assert_eq!(reviewed.label(), label, "{name}");
            receiver.import_manual_recording_for_reviewed_definition(&json, workspace, &reviewed, &destination).unwrap();
            let loaded = receiver.load_recording(workspace, name).unwrap().unwrap();
            assert_eq!(loaded, recipe, "{name}");
            loaded
        };
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let bytes = blank(format);

            let name = format!("border-{extension}");
            let definition = sender.save(workspace, &name, "전", "후").unwrap();
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let before = editor.section_page_border_policy(version, 0).unwrap();
            let after = SectionPageBorderPolicy {
                pages: if before.pages == PageBorderPages::FirstOnly { PageBorderPages::All } else { PageBorderPages::FirstOnly },
                ..before
            };
            let edited = SectionPageBorderProposal::preview(&editor, version, 0, after).unwrap().approve()
                .record(&mut editor, version, |recipe| sender.insert_recording_for_reviewed_definition(&definition, recipe))
                .unwrap().unwrap();
            // The name now holds a recording, so a second publication fails and the edit is rolled back.
            let undone = editor.undo(edited).unwrap();
            let refused = SectionPageBorderProposal::preview(&editor, undone, 0, after).unwrap().approve()
                .record(&mut editor, undone, |recipe| sender.insert_recording_for_reviewed_definition(&definition, recipe))
                .unwrap();
            assert!(matches!(refused, Err(MacroStoreError::NameInUse)), "{format:?}");
            assert_eq!(editor.section_page_border_policy(undone, 0).unwrap(), before, "{format:?}: rolled back");
            let loaded = exchange(&name, "구역 쪽 테두리 표시");
            let mut copy = open();
            let source = copy.open_document(&bytes).unwrap();
            let replayed = loaded.preview_recorded_section_page_border(&copy, source, 0).unwrap().approve()
                .apply(&mut copy, source).unwrap();
            assert_eq!(copy.section_page_border_policy(replayed, 0).unwrap(), after, "{format:?}: imported border replays");

            // Parity fills and new master lines are exchanged only in a format whose engine supports them.
            let name = format!("parity-{extension}");
            let definition = sender.save(workspace, &name, "전", "후").unwrap();
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let color = Some([0xDD, 0xEB, 0xF7]);
            if let Ok(proposal) = SectionParityBackgroundProposal::preview(&editor, version, 0, BackgroundParity::Even, color) {
                proposal.approve()
                    .record(&mut editor, version, |recipe| sender.insert_recording_for_reviewed_definition(&definition, recipe))
                    .unwrap().unwrap();
                let loaded = exchange(&name, "구역 홀짝 쪽 배경");
                let mut copy = open();
                let source = copy.open_document(&bytes).unwrap();
                let replayed = loaded.preview_recorded_section_parity_background(&copy, source, 0).unwrap().approve()
                    .apply(&mut copy, source).unwrap();
                assert_eq!(copy.section_parity_background(replayed, 0, BackgroundParity::Even).unwrap(), color,
                    "{format:?}: imported background replays");
            }

            let name = format!("master-{extension}");
            let definition = sender.save(workspace, &name, "전", "후").unwrap();
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            let created = MasterLineCreationProposal::preview(&editor, version, 0, format, "내부 검토용").unwrap().approve()
                .apply(&mut editor, version, Some(|recipe: &DocumentMacro| {
                    sender.insert_recording_for_reviewed_definition(&definition, recipe)
                }));
            if let Ok(created) = created {
                created.unwrap();
                let loaded = exchange(&name, "바탕쪽 한 줄 만들기");
                let mut copy = open();
                let source = copy.open_document(&bytes).unwrap();
                let replayed = loaded.preview_recorded_master_line_creation(&copy, source, 0, format).unwrap().approve()
                    .apply(&mut copy, source, None::<fn(&DocumentMacro) -> Result<(), MacroStoreError>>).unwrap().unwrap();
                assert_eq!(copy.section_master_line(replayed, 0).unwrap().as_deref(), Some("내부 검토용"),
                    "{format:?}: imported master line replays");
            } else {
                assert_eq!(sender.load_recording(workspace, &name).unwrap(), None, "{format:?}: no recording without the edit");
            }
        }
    }

    #[test]
    fn g088_master_line_creation_recipe_records_replays_and_rolls_back() {
        let mut created = 0;
        for format in FORMATS {
            let bytes = blank(format);
            let mut editor = open();
            let version = editor.open_document(&bytes).unwrap();
            assert_eq!(editor.section_master_line(version, 0).unwrap(), None, "{format:?}: fixture has no master line");
            assert!(matches!(MasterLineCreationProposal::preview(&editor, version, 0, format, "  "),
                Err(ReplayError::ChangedMasterLine)), "{format:?}: blank text");

            let attempt = MasterLineCreationProposal::preview(&editor, version, 0, format, "대외비 검토본").unwrap().approve()
                .apply(&mut editor, version, Some(|_: &DocumentMacro| Err::<(), &str>("publish")));
            let rejected = match attempt {
                Ok(rejected) => rejected,
                // An engine that cannot create the line in this format leaves the document and history untouched.
                Err(ReplayError::Recipe(_)) => {
                    assert_eq!(editor.section_master_line(version, 0).unwrap(), None, "{format:?}");
                    assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}");
                    continue;
                }
                Err(error) => panic!("{format:?}: unexpected refusal {error:?}"),
            };
            created += 1;
            assert_eq!(rejected, Err("publish"), "{format:?}");
            assert_eq!(editor.section_master_line(version, 0).unwrap(), None, "{format:?}");
            assert_eq!(editor.undo(version), Err(DocumentError::HistoryUnavailable), "{format:?}");

            let mut saved = None;
            let edited = MasterLineCreationProposal::preview(&editor, version, 0, format, "대외비 검토본").unwrap().approve()
                .apply(&mut editor, version, Some(|recipe: &DocumentMacro| {
                    saved = Some(recipe.clone());
                    Ok::<(), ()>(())
                })).unwrap().unwrap();
            let recipe = saved.unwrap();
            assert!(recipe.is_master_line_creation_recording());
            #[cfg(windows)]
            {
                assert!(recipe.is_valid_recording());
                assert_eq!(recipe.recording_schema(), 38);
                let json = serde_json::to_vec(&recipe).unwrap();
                assert_eq!(serde_json::from_slice::<DocumentMacro>(&json).unwrap(), recipe);
            }
            assert_eq!(editor.section_master_line(edited, 0).unwrap().as_deref(), Some("대외비 검토본"), "{format:?}");
            assert!(matches!(recipe.preview_recorded_master_line_creation(&editor, edited, 0, format),
                Err(ReplayError::ChangedMasterLine)), "{format:?}: a section that already owns a line is refused");
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.section_master_line(undone, 0).unwrap(), None, "{format:?}");

            let other = if format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            let mut copy = open();
            let source = copy.open_document(&bytes).unwrap();
            assert!(matches!(recipe.preview_recorded_master_line_creation(&copy, source, 0, other),
                Err(ReplayError::ChangedMasterLine)), "{format:?}: the other file format needs its own recording");
            let replayed = recipe.preview_recorded_master_line_creation(&copy, source, 0, format).unwrap().approve()
                .apply(&mut copy, source, None::<fn(&DocumentMacro) -> Result<(), ()>>).unwrap().unwrap();
            let reopened = copy.encode_document(replayed, format).unwrap();
            let reopened = copy.open_document(&reopened).unwrap();
            assert_eq!(copy.section_master_line(reopened, 0).unwrap().as_deref(), Some("대외비 검토본"), "{format:?}: reopened");
        }
        assert!(created > 0, "a new master-page line must be recordable in at least one file format");
    }
}
