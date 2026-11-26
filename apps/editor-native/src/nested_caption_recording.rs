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
    pub(super) fn valid(&self, hangul: bool) -> bool {
        let valid_line = |text: &str| !text.is_empty() && text.trim() == text
            && text.chars().count() <= 4000
            && !text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}'));
        valid_line(&self.before) && valid_line(&self.after)
            && if hangul { crate::is_nested_hangul_caption_end_change(&self.before, &self.after) }
                else { crate::is_nested_caption_end_change(&self.before, &self.after) }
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
    hangul: bool,
}

impl NestedCaptionProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress,
        format: DocumentFormat, after: String,
    ) -> Result<Self, ReplayError> {
        let hangul = crate::supports_nested_hangul_caption_text(&after);
        Self::preview_mode(editor, version, page, address, format, after, hangul)
    }

    fn preview_mode(
        editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress,
        format: DocumentFormat, after: String, hangul: bool,
    ) -> Result<Self, ReplayError> {
        let read = if hangul { Jueony::nested_top_hangul_caption_evidence } else { Jueony::nested_top_caption_evidence };
        let (actual, before, evidence) = read(editor, version, page, address).map_err(replay_error)?;
        let change = NestedCaptionChange { hwpx: format == DocumentFormat::Hwpx, before, after, evidence };
        if actual != format || !change.valid(hangul) {
            return Err(ReplayError::ChangedNestedCaption);
        }
        let bytes = editor.encode_document(version, format).map_err(replay_error)?;
        let mut copy = crate::open();
        let copied = copy.open_document(&bytes).map_err(replay_error)?;
        if read(&copy, copied, page, address).map_err(replay_error)?
            != (format, change.before.clone(), evidence)
        {
            return Err(ReplayError::ChangedNestedCaption);
        }
        let edit = if hangul { Jueony::change_nested_top_caption_hangul_end } else { Jueony::change_nested_top_caption_end };
        edit(&mut copy, copied, page, address, &change.before, &change.after).map_err(replay_error)?;
        Ok(Self { owner: editor.host_identity(), version, address: address.clone(), change, hangul })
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
        let hangul = self.0.hangul;
        match publish {
            Some(publish) => {
                let recipe = DocumentMacro {
                    variables: BTreeMap::new(), commands: vec![if hangul { Command::NestedTopHangulCaptionEnd(change.clone()) }
                        else { Command::NestedTopCaptionEnd(change.clone()) }],
                };
                let record = if hangul { Jueony::record_nested_top_hangul_caption_end } else { Jueony::record_nested_top_caption_end };
                record(editor, version, address, &change.before, &change.after, || publish(&recipe))
                    .map_err(replay_error)
            }
            None => {
                let edit = if hangul { Jueony::change_nested_top_caption_hangul_end } else { Jueony::change_nested_top_caption_end };
                edit(editor, version, 0, address, &change.before, &change.after).map(Ok).map_err(replay_error)
            }
        }
    }
}

impl DocumentMacro {
    pub fn preview_recorded_nested_caption(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress, format: DocumentFormat,
    ) -> Result<NestedCaptionProposal, ReplayError> {
        let (change, hangul) = match self.commands.as_slice() {
            [Command::NestedTopCaptionEnd(change)] => (change, false),
            [Command::NestedTopHangulCaptionEnd(change)] => (change, true),
            _ => return Err(ReplayError::ChangedNestedCaption),
        };
        if !self.variables.is_empty() || change.hwpx != (format == DocumentFormat::Hwpx) {
            return Err(ReplayError::ChangedNestedCaption);
        }
        let proposal = NestedCaptionProposal::preview_mode(editor, version, page, address, format, change.after.clone(), hangul)?;
        if proposal.change != *change { return Err(ReplayError::ChangedNestedCaption); }
        Ok(proposal)
    }
}
