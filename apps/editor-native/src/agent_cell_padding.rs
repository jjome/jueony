//! Internal review of explicit left, right, top and bottom cell margins in HWP units.
use jueony_editor_native::{CellPadding, DocumentFormat, DocumentVersion, Jueony};

use super::agent_cell_width::{Selection, sizes};
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct CellPaddingReview {
    owner: SplitPrimaryTarget,
    /// The explicit margins, or `None` to return the cell to the table default.
    units: Option<[i16; 4]>,
    /// The structure list rows, recorded while the previous padding and cell are known.
    structure: Vec<crate::review_structure::StructureUnit>,
}

pub(crate) struct ApprovedCellPadding(CellPaddingReview);

fn padding(editor: &Jueony, selection: Selection) -> Result<[CellPadding; 4], AgentEditError> {
    let read = |row, column| editor.table_cell_padding(selection.version,
        jueony_editor_native::CellParagraph { row, column, ..selection.cell }).map_err(document_error);
    Ok([read(0, 0)?, read(0, 1)?, read(1, 0)?, read(1, 1)?])
}

impl CellPaddingReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, units: [i16; 4]) -> Result<(Self, AgentReviewText), AgentEditError> {
        Self::prepare_padding(editor, selection, Some(units))
    }

    /// G045: returns a cell with its own margins to the table default, the reverse of `prepare`.
    pub(crate) fn prepare_reset(editor: &Jueony, selection: Selection) -> Result<(Self, AgentReviewText), AgentEditError> {
        Self::prepare_padding(editor, selection, None)
    }

    fn prepare_padding(
        editor: &Jueony, selection: Selection, units: Option<[i16; 4]>,
    ) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        if format != DocumentFormat::Hwpx {
            return Err(AgentEditError::ProtectedRange);
        }
        let dimensions = sizes(editor, selection)?;
        let old = padding(editor, selection)?;
        let index = usize::from(cell.row * 2 + cell.column);
        let current = old[index];
        // Nothing to change: the same explicit margins, or a cell that already follows the table.
        if units.map_or(!current.custom, |units| current.custom && current.stored == units) {
            return Err(AgentEditError::InvalidRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        // The other cells keep their margins. A reset cell follows the table default again.
        let matches = |found: &[CellPadding; 4]| found.iter().enumerate().all(|(position, found)| {
            if position != index {
                return *found == old[position];
            }
            match units {
                Some(units) => *found == CellPadding { stored: units, custom: true, ..current },
                None => !found.custom && found.table_default == current.table_default,
            }
        });
        preflight_document(editor, version, format, |copy, version| {
            let edited = copy.set_table_cell_padding(version, cell, units).map_err(document_error)?;
            let selected = Selection { version: edited, ..selection };
            if !matches(&padding(copy, selected)?) || sizes(copy, selected)? != dimensions {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(edited)
        }, |copy, edited, path| {
            copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, after, reopened| {
            verify_copy(before, version, after, reopened)?;
            if padding(before, Selection { version, ..selection })? != padding(after, Selection { version: reopened, ..selection })? {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let location = format!("{}행 {}열", cell.row + 1, cell.column + 1);
        let (old_mode, effective) = if current.custom { ("셀 지정", current.stored) } else { ("표 기본값 상속", current.table_default) };
        let (new_mode, shown) = match units {
            Some(units) => ("셀 지정", units),
            None => ("표 기본값 상속", current.table_default),
        };
        let mut text = ReviewTextBuilder::default();
        text.both(&location).both(" · ");
        if old_mode != new_mode {
            text.unit(StructureUnit::replace(StructureKind::TableCell, &location, old_mode, new_mode));
        }
        text.sides(old_mode, new_mode).both("\r\n");
        for (index, ((side, old), new)) in ["왼쪽", "오른쪽", "위", "아래"].into_iter().zip(effective).zip(shown).enumerate() {
            if index > 0 {
                text.both(" · ");
            }
            let (old, new) = (format!("{side} {old}"), format!("{side} {new}"));
            if old != new {
                text.unit(StructureUnit::replace(StructureKind::TableCell, &format!("{location} · 안 여백"), &old, &new));
            }
            text.sides(&old, &new);
        }
        text.both(" (HWPUNIT)");
        let text = text.finish();
        Ok((Self { owner, units, structure: text.units }, AgentReviewText { before: text.before, after: text.after, changed: 1 }))
    }

    /// The padding mode and each side that changes in the selected cell, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structure.clone()
    }

    pub(crate) fn verify(&self, editor: &Jueony, selection: Selection) -> Result<(), AgentEditError> {
        self.owner.verify(editor, selection.version, selection.page, Some(selection.cell), selection.format)
    }

    pub(crate) fn approve(self) -> ApprovedCellPadding {
        ApprovedCellPadding(self)
    }
}

impl ApprovedCellPadding {
    pub(crate) fn apply(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.0.owner.verify(editor, version, page, Some(cell), format)?;
        editor.set_table_cell_padding(version, cell, self.0.units).map_err(document_error)
    }
}

#[cfg(all(test, windows))]
#[path = "agent_review/cell_padding_tests.rs"]
mod tests;
