use super::{BTreeMap, Command, DocumentMacro, ReplayError, check_approval, document_error};
use crate::{CellParagraph, DocumentError, DocumentFormat, DocumentVersion, Jueony};
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(super) struct CellBoldChange {
    target: CellParagraph,
    hwpx: bool,
    source: [u8; 32],
    before: bool,
}

impl CellBoldChange {
    pub(super) fn valid(&self) -> bool {
        self.target.paragraph == 0 && self.target.row < 2 && self.target.column < 2
    }

    fn capture(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph, format: DocumentFormat,
    ) -> Result<Self, ReplayError> {
        let failure = |error: DocumentError| ReplayError::Recipe(document_error(error));
        let before = editor.cell_bold(version, target).map_err(failure)?;
        // The A033 alignment reader uses the existing complete 2×2 grid guard.
        editor.cell_alignment(version, target).map_err(failure)?;
        if editor.cell_paragraph(version, target).map_err(failure)?.is_empty() {
            return Err(ReplayError::ChangedCellBold);
        }
        let bytes = editor.encode_document(version, format).map_err(failure)?;
        let change = Self {
            target, hwpx: format == DocumentFormat::Hwpx, source: Sha256::digest(bytes).into(), before,
        };
        if !change.valid() {
            return Err(ReplayError::ChangedCellBold);
        }
        Ok(change)
    }
}

pub struct CellBoldProposal {
    owner: Arc<()>,
    version: DocumentVersion,
    change: CellBoldChange,
}

impl CellBoldProposal {
    pub fn preview(
        editor: &Jueony, version: DocumentVersion, target: CellParagraph, format: DocumentFormat,
    ) -> Result<Self, ReplayError> {
        Ok(Self {
            owner: editor.host_identity(), version, change: CellBoldChange::capture(editor, version, target, format)?,
        })
    }

    pub fn review(&self) -> (bool, bool) {
        (self.change.before, !self.change.before)
    }

    pub fn review_text(&self, cell: CellParagraph) -> (String, String) {
        let describe = |bold| format!("구역 {} · 문단 {} · 표 {} · 셀 {}행 {}열\n굵게 {}",
            cell.table.anchor.section + 1, cell.table.anchor.index + 1, cell.table.control + 1,
            u32::from(cell.row) + 1, u32::from(cell.column) + 1, if bold { "켜짐" } else { "꺼짐" });
        let (before, after) = self.review();
        (describe(before), describe(after))
    }

    pub fn approve(self) -> ApprovedCellBold {
        ApprovedCellBold(self)
    }
}

pub struct ApprovedCellBold(CellBoldProposal);

impl ApprovedCellBold {
    fn check(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), ReplayError> {
        check_approval(&self.0.owner, self.0.version, editor, version)?;
        crate::macro_recipe::check_bound_source(editor, version).map_err(ReplayError::Recipe)?;
        let change = &self.0.change;
        let format = if change.hwpx { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        if CellBoldChange::capture(editor, version, change.target, format)? != *change {
            return Err(ReplayError::ChangedCellBold);
        }
        Ok(())
    }

    pub fn apply(self, editor: &mut Jueony, version: DocumentVersion) -> Result<DocumentVersion, ReplayError> {
        self.check(editor, version)?;
        let change = self.0.change;
        editor.set_cell_bold(version, change.target, !change.before).map_err(document_error).map_err(ReplayError::Recipe)
    }

    pub fn record<E>(
        self, editor: &mut Jueony, version: DocumentVersion, publish: impl FnOnce(&DocumentMacro) -> Result<(), E>,
    ) -> Result<Result<DocumentVersion, E>, ReplayError> {
        self.check(editor, version)?;
        let change = self.0.change;
        let (target, bold) = (change.target, !change.before);
        let recipe = DocumentMacro { variables: BTreeMap::new(), commands: vec![Command::SetCellBold(change)] };
        editor.set_cell_bold_with_recording(version, target, bold, || publish(&recipe))
            .map_err(document_error).map_err(ReplayError::Recipe)
    }
}

impl DocumentMacro {
    pub fn preview_recorded_cell_bold(
        &self, editor: &Jueony, version: DocumentVersion, target: CellParagraph, format: DocumentFormat,
    ) -> Result<CellBoldProposal, ReplayError> {
        let [Command::SetCellBold(change)] = self.commands.as_slice() else {
            return Err(ReplayError::ChangedCellBold);
        };
        if !self.variables.is_empty() || change.target != target || change.hwpx != (format == DocumentFormat::Hwpx) {
            return Err(ReplayError::ChangedCellBold);
        }
        let proposal = CellBoldProposal::preview(editor, version, target, format)?;
        if proposal.change != *change {
            return Err(ReplayError::ChangedCellBold);
        }
        Ok(proposal)
    }
}
