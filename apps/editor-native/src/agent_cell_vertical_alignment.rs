use jueony_editor_native::{DocumentVersion, Jueony, CellVerticalAlignment};

use super::agent_cell_width::{Selection, sizes};
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct CellVerticalAlignmentReview {
    owner: SplitPrimaryTarget,
    alignment: CellVerticalAlignment,
    /// The structure list rows, recorded while the previous alignment and cell are known.
    units: Vec<crate::review_structure::StructureUnit>,
}

impl CellVerticalAlignmentReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, alignment: CellVerticalAlignment) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let original_sizes = sizes(editor, selection)?;
        let original = editor.cell_vertical_alignment(version, cell).map_err(document_error)?;
        if original == alignment {
            return Err(AgentEditError::InvalidRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        preflight_document(editor, version, format, |copy, version| {
            let changed = copy.set_cell_vertical_alignment(version, cell, alignment).map_err(document_error)?;
            if copy.cell_vertical_alignment(changed, cell).map_err(document_error)? != alignment
                || sizes(copy, Selection { version: changed, ..selection })? != original_sizes
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(changed)
        }, |copy, changed, path| {
            copy.save_new_file(changed, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, reopened, saved| {
            verify_copy(before, version, reopened, saved)?;
            if before.cell_vertical_alignment(version, cell).map_err(document_error)?
                != reopened.cell_vertical_alignment(saved, cell).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let label = |value| match value {
            CellVerticalAlignment::Top => "위",
            CellVerticalAlignment::Center => "가운데",
            CellVerticalAlignment::Bottom => "아래",
        };
        use crate::review_structure::{BuiltReviewText, StructureKind, StructureUnit};
        let location = format!("{}행 {}열 · 셀 세로 정렬", cell.row + 1, cell.column + 1);
        let (old, new) = (label(original), label(alignment));
        let text = BuiltReviewText::one_line(StructureUnit::replace(StructureKind::TableCell, &location, old, new),
            &location, " · ", old, new);
        Ok((Self { owner, alignment, units: text.units }, AgentReviewText { before: text.before, after: text.after, changed: 1 }))
    }

    /// The cell vertical alignment the approval changes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }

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
        editor.set_cell_vertical_alignment(version, cell, self.alignment).map_err(document_error)
    }
}
