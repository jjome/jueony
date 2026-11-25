use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::{Selection, sizes};
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct CellBoldReview {
    owner: SplitPrimaryTarget,
    bold: bool,
}

impl CellBoldReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let original_sizes = sizes(editor, selection)?;
        let original = editor.cell_bold(version, cell).map_err(document_error)?;
        let bold = !original;
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        preflight_document(editor, version, format, |copy, version| {
            let changed = copy.set_cell_bold(version, cell, bold).map_err(document_error)?;
            if copy.cell_bold(changed, cell).map_err(document_error)? != bold
                || sizes(copy, Selection { version: changed, ..selection })? != original_sizes
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(changed)
        }, |copy, changed, path| {
            copy.save_new_file(changed, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, reopened, saved| {
            verify_copy(before, version, reopened, saved)?;
            if before.cell_bold(version, cell).map_err(document_error)?
                != reopened.cell_bold(saved, cell).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let state = |value| if value { "굵게" } else { "보통" };
        let describe = |value| format!("{}행 {}열 · 셀 문단 전체 · {}", cell.row + 1, cell.column + 1, state(value));
        Ok((Self { owner, bold }, AgentReviewText {
            before: describe(original), after: describe(bold), changed: 1,
        }))
    }

    pub(crate) fn proposed_bold(&self) -> bool { self.bold }

    pub(crate) fn verify(&self, editor: &Jueony, selection: Selection) -> Result<(), AgentEditError> {
        self.owner.verify(editor, selection.version, selection.page, Some(selection.cell), selection.format)
    }

    pub(crate) fn apply_after_confirmation(
        self, confirmed: bool, editor: &mut Jueony, selection: Selection,
    ) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        if !confirmed {
            return Ok(version);
        }
        self.owner.verify(editor, version, page, Some(cell), format)?;
        editor.set_cell_bold(version, cell, self.bold).map_err(document_error)
    }
}
