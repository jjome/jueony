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

#[derive(Clone, Copy, Eq, PartialEq)]
enum CaptionMode { TopAscii, TopHangul, BottomAscii }

impl CaptionMode {
    fn edit(self) -> fn(&mut Jueony, DocumentVersion, u32, &NestedCellAddress, &str, &str) -> Result<DocumentVersion, DocumentError> {
        match self {
            Self::TopAscii => Jueony::change_nested_top_caption_end,
            Self::TopHangul => Jueony::change_nested_top_caption_hangul_end,
            Self::BottomAscii => Jueony::change_nested_bottom_caption_end,
        }
    }
}

pub struct NestedCaptionProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    address: NestedCellAddress,
    change: NestedCaptionChange,
    mode: CaptionMode,
}

impl NestedCaptionProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress,
        format: DocumentFormat, after: String,
    ) -> Result<Self, ReplayError> {
        let mode = if crate::supports_nested_hangul_caption_text(&after) { CaptionMode::TopHangul } else { CaptionMode::TopAscii };
        Self::preview_mode(editor, version, page, address, format, after, mode)
    }

    pub fn preview_bottom(
        editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress,
        format: DocumentFormat, after: String,
    ) -> Result<Self, ReplayError> {
        Self::preview_mode(editor, version, page, address, format, after, CaptionMode::BottomAscii)
    }

    fn preview_mode(
        editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress,
        format: DocumentFormat, after: String, mode: CaptionMode,
    ) -> Result<Self, ReplayError> {
        let read = match mode {
            CaptionMode::TopAscii => Jueony::nested_top_caption_evidence,
            CaptionMode::TopHangul => Jueony::nested_top_hangul_caption_evidence,
            CaptionMode::BottomAscii => Jueony::nested_bottom_caption_evidence,
        };
        let (actual, before, evidence) = read(editor, version, page, address).map_err(replay_error)?;
        let change = NestedCaptionChange { hwpx: format == DocumentFormat::Hwpx, before, after, evidence };
        if actual != format || !change.valid(mode == CaptionMode::TopHangul) {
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
        let edit = mode.edit();
        edit(&mut copy, copied, page, address, &change.before, &change.after).map_err(replay_error)?;
        Ok(Self { owner: editor.host_identity(), version, address: address.clone(), change, mode })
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
        let mode = self.0.mode;
        match publish {
            Some(publish) => {
                let recipe = DocumentMacro {
                    variables: BTreeMap::new(), commands: vec![match mode {
                        CaptionMode::TopAscii => Command::NestedTopCaptionEnd(change.clone()),
                        CaptionMode::TopHangul => Command::NestedTopHangulCaptionEnd(change.clone()),
                        CaptionMode::BottomAscii => Command::NestedBottomCaptionEnd(change.clone()),
                    }],
                };
                let record = match mode {
                    CaptionMode::TopAscii => Jueony::record_nested_top_caption_end,
                    CaptionMode::TopHangul => Jueony::record_nested_top_hangul_caption_end,
                    CaptionMode::BottomAscii => Jueony::record_nested_bottom_caption_end,
                };
                record(editor, version, address, &change.before, &change.after, || publish(&recipe))
                    .map_err(replay_error)
            }
            None => {
                let edit = mode.edit();
                edit(editor, version, 0, address, &change.before, &change.after).map(Ok).map_err(replay_error)
            }
        }
    }
}

impl DocumentMacro {
    pub fn preview_recorded_nested_caption(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress, format: DocumentFormat,
    ) -> Result<NestedCaptionProposal, ReplayError> {
        self.preview_recorded_caption_mode(editor, version, page, address, format, false)
    }

    pub fn preview_recorded_bottom_caption(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress, format: DocumentFormat,
    ) -> Result<NestedCaptionProposal, ReplayError> {
        self.preview_recorded_caption_mode(editor, version, page, address, format, true)
    }

    fn preview_recorded_caption_mode(
        &self, editor: &Jueony, version: DocumentVersion, page: u32, address: &NestedCellAddress, format: DocumentFormat,
        bottom: bool,
    ) -> Result<NestedCaptionProposal, ReplayError> {
        let (change, mode) = match (bottom, self.commands.as_slice()) {
            (false, [Command::NestedTopCaptionEnd(change)]) => (change, CaptionMode::TopAscii),
            (false, [Command::NestedTopHangulCaptionEnd(change)]) => (change, CaptionMode::TopHangul),
            (true, [Command::NestedBottomCaptionEnd(change)]) => (change, CaptionMode::BottomAscii),
            _ => return Err(ReplayError::ChangedNestedCaption),
        };
        if !self.variables.is_empty() || change.hwpx != (format == DocumentFormat::Hwpx) {
            return Err(ReplayError::ChangedNestedCaption);
        }
        let proposal = NestedCaptionProposal::preview_mode(editor, version, page, address, format, change.after.clone(), mode)?;
        if proposal.change != *change { return Err(ReplayError::ChangedNestedCaption); }
        Ok(proposal)
    }
}
