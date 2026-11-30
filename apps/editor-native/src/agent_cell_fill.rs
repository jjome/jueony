use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::{Selection, sizes};
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct CellFillReview {
    owner: SplitPrimaryTarget,
    color: Option<[u8; 3]>,
    /// The structure list rows, recorded while the previous fill and cell are known.
    units: Vec<crate::review_structure::StructureUnit>,
}

impl CellFillReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, color: Option<[u8; 3]>) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let original_sizes = sizes(editor, selection)?;
        let original = editor.cell_fill(version, cell).map_err(document_error)?;
        if original == color {
            return Err(AgentEditError::InvalidRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        preflight_document(editor, version, format, |copy, version| {
            let changed = copy.set_cell_fill(version, cell, color).map_err(document_error)?;
            if copy.cell_fill(changed, cell).map_err(document_error)? != color
                || sizes(copy, Selection { version: changed, ..selection })? != original_sizes
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(changed)
        }, |copy, changed, path| {
            copy.save_new_file(changed, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, reopened, saved| {
            verify_copy(before, version, reopened, saved)?;
            if before.cell_fill(version, cell).map_err(document_error)?
                != reopened.cell_fill(saved, cell).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let describe = |value| format!("{}행 {}열 · 셀 배경 · {}", cell.row + 1, cell.column + 1, value);
        let label = |value: Option<[u8; 3]>| match value {
            None => "채우기 없음".to_string(),
            Some([r, g, b]) => format!("#{r:02X}{g:02X}{b:02X}"),
        };
        let units = {
            use crate::review_structure::{StructureKind, StructureUnit};
            let location = format!("{}행 {}열 · 셀 배경", cell.row + 1, cell.column + 1);
            vec![match (original, color) {
                (None, Some(_)) => StructureUnit::insert(StructureKind::TableCell, &location, &label(color)),
                (Some(_), None) => StructureUnit::delete(StructureKind::TableCell, &location, &label(original)),
                _ => StructureUnit::replace(StructureKind::TableCell, &location, &label(original), &label(color)),
            }]
        };
        Ok((Self { owner, color, units }, AgentReviewText {
            before: describe(label(original)), after: describe(label(color)), changed: 1,
        }))
    }

    /// The cell background the approval adds, changes or removes, for the structure list.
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
        editor.set_cell_fill(version, cell, self.color).map_err(document_error)
    }
}
