//! Internal approval for a locally selected column width in a simple 2×2 body table.
use jueony_editor_native::{CellParagraph, DocumentFormat, DocumentVersion, Jueony, PageLength};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy)]
pub(crate) struct Selection {
    pub(crate) version: DocumentVersion,
    pub(crate) page: u32,
    pub(crate) cell: CellParagraph,
    pub(crate) format: DocumentFormat,
}

type Grid = [(PageLength, PageLength); 4];

pub(crate) struct CellWidthReview {
    owner: SplitPrimaryTarget,
    height: PageLength,
    width: PageLength,
    /// The structure list rows, recorded while the previous width and cell are known.
    units: Vec<crate::review_structure::StructureUnit>,
}

pub(crate) struct ApprovedCellWidth(CellWidthReview);

pub(super) fn sizes(editor: &Jueony, selection: Selection) -> Result<Grid, AgentEditError> {
    simple_grid(editor, selection)?;
    let Selection { version, cell, .. } = selection;
    let mut result = [(PageLength(0), PageLength(0)); 4];
    for ((row, column), size) in [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().zip(&mut result) {
        *size = editor.table_cell_size(version, CellParagraph { row, column, ..cell }).map_err(document_error)?;
    }
    Ok(result)
}

pub(super) fn simple_grid(editor: &Jueony, selection: Selection) -> Result<jueony_editor_native::DocumentPage, AgentEditError> {
    let Selection { version, page, cell, .. } = selection;
    let layout = editor.page_layout(version, page..page.saturating_add(1)).map_err(document_error)?;
    let Ok([layout_page]) = <[_; 1]>::try_from(layout.pages) else { return Err(AgentEditError::ProtectedRange) };
    let coordinates = [(0, 0), (0, 1), (1, 0), (1, 1)];
    if layout.total_pages != 1 || layout_page.tables.len() != 1 || !layout_page.merged_cells.is_empty()
        || layout_page.table_cells.len() != coordinates.len() || cell.paragraph != 0
        || !coordinates.contains(&(cell.row, cell.column))
        || !coordinates.iter().all(|&(row, column)| layout_page.table_cells.iter()
            .any(|region| region.table == cell.table && region.row == row && region.column == column))
    {
        return Err(AgentEditError::ProtectedRange);
    }
    Ok(layout_page)
}

impl CellWidthReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, width: PageLength) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let old = sizes(editor, selection)?;
        let (original, height) = old[usize::from(cell.row * 2 + cell.column)];
        if width == original {
            return Err(AgentEditError::InvalidRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        let mut expected = old;
        for index in [usize::from(cell.column), usize::from(cell.column) + 2] {
            expected[index].0 = width;
        }
        preflight_document(editor, version, format, |copy, version| {
            let changed = copy.set_table_cell_size(version, cell, (width, height)).map_err(document_error)?;
            if sizes(copy, Selection { version: changed, ..selection })? != expected {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(changed)
        }, |copy, changed, path| {
            copy.save_new_file(changed, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, after, reopened| {
            verify_copy(before, version, after, reopened)?;
            if sizes(before, Selection { version, ..selection })? != sizes(after, Selection { version: reopened, ..selection })? {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let location = format!("{}행 {}열에서 선택한 열 전체", cell.row + 1, cell.column + 1);
        let review = AgentReviewText {
            before: format!("{location} · 너비 {:.3} mm", f64::from(original.0) * 25.4 / 7200.0),
            after: format!("{location} · 너비 {:.3} mm", f64::from(width.0) * 25.4 / 7200.0),
            changed: 2,
        };
        let millimetres = |length: PageLength| format!("너비 {:.3} mm", f64::from(length.0) * 25.4 / 7200.0);
        let units = vec![crate::review_structure::StructureUnit::replace(crate::review_structure::StructureKind::Table,
            &location, &millimetres(original), &millimetres(width))];
        Ok((Self { owner, height, width, units }, review))
    }

    pub(crate) fn approve(self) -> ApprovedCellWidth { ApprovedCellWidth(self) }

    /// The width of the selected column, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }
}

impl ApprovedCellWidth {
    pub(crate) fn apply(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let review = self.0;
        review.owner.verify(editor, version, page, Some(cell), format)?;
        editor.set_table_cell_size(version, cell, (review.width, review.height)).map_err(document_error)
    }
}

#[cfg(all(test, windows))]
#[path = "agent_review/cell_width_tests.rs"]
mod tests;
