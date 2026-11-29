use std::{collections::BTreeMap, sync::Arc};

use sha2::{Digest, Sha256};

use super::{Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{CellParagraph, CellVerticalAlignment, DocumentError, DocumentFormat, DocumentVersion, Jueony};

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellVerticalAlignmentChange {
    target: CellParagraph,
    hwpx: bool,
    fingerprint: [u8; 32],
    before: CellVerticalAlignment,
    after: CellVerticalAlignment,
}

impl CellVerticalAlignmentChange {
    pub(super) fn valid(&self) -> bool {
        self.target.paragraph == 0 && self.before != self.after
    }

    #[cfg(windows)]
    pub(super) fn exchange_label(&self) -> &'static str {
        match self.after {
            CellVerticalAlignment::Top => "표 셀 세로 정렬 · 위",
            CellVerticalAlignment::Center => "표 셀 세로 정렬 · 가운데",
            CellVerticalAlignment::Bottom => "표 셀 세로 정렬 · 아래",
        }
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph,
        format: DocumentFormat, after: CellVerticalAlignment,
    ) -> Result<(Self, Vec<u8>), ReplayError> {
        if editor.tables(version, target.table.anchor).map_err(replay_error)? != [target.table] {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        let before = editor.cell_vertical_alignment(version, target).map_err(replay_error)?;
        let bytes = editor.encode_document(version, format).map_err(replay_error)?;
        let change = Self { target, hwpx: format == DocumentFormat::Hwpx,
            fingerprint: Sha256::digest(&bytes).into(), before, after };
        if !change.valid() {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        Ok((change, bytes))
    }
}

pub struct CellVerticalAlignmentProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: CellVerticalAlignmentChange,
}

impl CellVerticalAlignmentProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph,
        format: DocumentFormat, after: CellVerticalAlignment,
    ) -> Result<Self, ReplayError> {
        let (change, bytes) = CellVerticalAlignmentChange::capture(editor, version, target, format, after)?;
        let mut copy = crate::open();
        let original = copy.open_document(&bytes).map_err(replay_error)?;
        let size = copy.table_cell_size(original, target).map_err(replay_error)?;
        let edited = copy.set_cell_vertical_alignment(original, target, after).map_err(replay_error)?;
        let encoded = copy.encode_document(edited, format).map_err(replay_error)?;
        let saved = copy.open_document(&encoded).map_err(replay_error)?;
        if copy.cell_vertical_alignment(saved, target).map_err(replay_error)? != after
            || copy.table_cell_size(saved, target).map_err(replay_error)? != size
        {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        Ok(Self { owner: editor.host_identity(), version, change })
    }

    pub fn review(&self) -> (CellVerticalAlignment, CellVerticalAlignment) {
        (self.change.before, self.change.after)
    }

    pub fn apply_confirmed<P>(
        self, editor: &mut Jueony, version: DocumentVersion, target: CellParagraph, format: DocumentFormat,
        publish: Option<impl FnOnce(&DocumentMacro) -> Result<(), P>>,
    ) -> Result<Result<DocumentVersion, P>, ReplayError> {
        check_approval(&self.owner, self.version, editor, version)?;
        #[cfg(windows)]
        let _source = crate::macro_recipe::hold_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let after = self.change.after;
        let (current, _) = CellVerticalAlignmentChange::capture(editor, version, target, format, after)?;
        if self.change != current {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        let result = if let Some(publish) = publish {
            let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetCellVerticalAlignment(self.change)] };
            editor.set_cell_vertical_alignment_with_recording(version, target, after, || publish(&recipe))
        } else {
            editor.set_cell_vertical_alignment(version, target, after).map(Ok)
        };
        result.map_err(replay_error)
    }
}

impl DocumentMacro {
    pub fn preview_recorded_cell_vertical_alignment(
        &self, editor: &Jueony, version: DocumentVersion, target: CellParagraph, format: DocumentFormat,
    ) -> Result<CellVerticalAlignmentProposal, ReplayError> {
        let [Command::SetCellVerticalAlignment(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        };
        if !self.variables.is_empty() || change.target != target {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        let proposal = CellVerticalAlignmentProposal::preview(editor, version, target, format, change.after)?;
        if &proposal.change != change {
            return Err(ReplayError::ChangedCellVerticalAlignment);
        }
        Ok(proposal)
    }
}

fn replay_error(error: DocumentError) -> ReplayError {
    ReplayError::Recipe(document_error(error))
}
