use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{DocumentError, DocumentFormat, DocumentVersion, Jueony, NestedCellAddress};
use std::sync::Arc;

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct NestedCaptionChange {
    hwpx: bool,
    before: String,
    after: String,
    evidence: [u8; 32],
}

impl NestedCaptionChange {
    pub(super) fn valid(&self) -> bool {
        let valid_line = |text: &str| !text.is_empty() && text.trim() == text
            && text.chars().count() <= 4000
            && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'));
        valid_line(&self.before) && valid_line(&self.after)
            && crate::is_nested_caption_end_change(&self.before, &self.after)
    }
}

fn replay_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}

pub struct NestedCaptionProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    address: NestedCellAddress,
    change: NestedCaptionChange,
}

impl NestedCaptionProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress,
        format: DocumentFormat, after: String,
    ) -> Result<Self, ReplayError> {
        let (actual, before, evidence) = editor.nested_top_caption_evidence(version, page, address).map_err(replay_error)?;
        let change = NestedCaptionChange { hwpx: format == DocumentFormat::Hwpx, before, after, evidence };
        if actual != format || !change.valid() {
            return Err(ReplayError::ChangedNestedCaption);
        }
        let bytes = editor.encode_document(version, format).map_err(replay_error)?;
        let mut copy = crate::open();
        let copied = copy.open_document(&bytes).map_err(replay_error)?;
        if copy.nested_top_caption_evidence(copied, page, address).map_err(replay_error)?
            != (format, change.before.clone(), evidence)
        {
            return Err(ReplayError::ChangedNestedCaption);
        }
        copy.change_nested_top_caption_end(copied, page, address, &change.before, &change.after).map_err(replay_error)?;
        Ok(Self { owner: editor.host_identity(), version, address: address.clone(), change })
    }

    pub fn review(&self) -> (&str, &str) {
        (&self.change.before, &self.change.after)
    }

    pub fn approve(self) -> ApprovedNestedCaption {
        ApprovedNestedCaption(self)
    }
}

pub struct ApprovedNestedCaption(NestedCaptionProposal);

impl ApprovedNestedCaption {
    pub fn apply<P>(
        self, editor: &mut Jueony, version: DocumentVersion, address: &NestedCellAddress,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        if address != &self.0.address { return Err(ReplayError::ChangedNestedCaption); }
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = self.0.change;
        match publish {
            Some(publish) => {
                let recipe = DocumentMacro {
                    variables: BTreeMap::new(), commands: vec![Command::NestedTopCaptionEnd(change.clone())],
                };
                editor.record_nested_top_caption_end(version, address, &change.before, &change.after, || publish(&recipe))
                    .map_err(replay_error)
            }
            None => editor.change_nested_top_caption_end(version, 0, address, &change.before, &change.after).map(Ok).map_err(replay_error),
        }
    }
}

impl DocumentMacro {
    pub fn preview_recorded_nested_caption(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress, format: DocumentFormat,
    ) -> Result<NestedCaptionProposal, ReplayError> {
        let [Command::NestedTopCaptionEnd(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedNestedCaption);
        };
        if !self.variables.is_empty() || change.hwpx != (format == DocumentFormat::Hwpx) {
            return Err(ReplayError::ChangedNestedCaption);
        }
        let proposal = NestedCaptionProposal::preview(editor, version, page, address, format, change.after.clone())?;
        if proposal.change != *change { return Err(ReplayError::ChangedNestedCaption); }
        Ok(proposal)
    }
}
