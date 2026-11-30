use jueony_editor_native::{DocumentError, DocumentFormat, DocumentVersion, Jueony, PageLength};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

use super::agent_cell_width::{Selection, sizes};

pub(crate) struct RowHeightReview {
    owner: SplitPrimaryTarget,
    height: PageLength,
    width: PageLength,
    /// The structure list rows, recorded while the previous height and cell are known.
    units: Vec<crate::review_structure::StructureUnit>,
}

pub(crate) struct ApprovedRowHeight(RowHeightReview);

impl RowHeightReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, height: PageLength) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        // Rounded HWPUNIT endpoints of the G050 1–300 mm contract.
        if format == DocumentFormat::Hwpx && !(283..=85_039).contains(&height.0) {
            return Err(AgentEditError::InvalidRange);
        }
        let old = sizes(editor, selection)?;
        let (width, original) = old[usize::from(cell.row * 2 + cell.column)];
        if height == original {
            return Err(AgentEditError::Engine(DocumentError::TableRowWouldChangeLayout));
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        let mut expected = old;
        for index in [usize::from(cell.row) * 2, usize::from(cell.row) * 2 + 1] {
            expected[index].1 = height;
        }
        preflight_document(editor, version, format, |copy, version| {
            let changed = apply_height(copy, version, cell, format, width, height)?;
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
        let location = format!("{}행 {}열에서 선택한 행 전체", cell.row + 1, cell.column + 1);
        let review = AgentReviewText {
            before: format!("{location} · 높이 {:.3} mm", f64::from(original.0) * 25.4 / 7200.0),
            after: format!("{location} · 높이 {:.3} mm", f64::from(height.0) * 25.4 / 7200.0),
            changed: 2,
        };
        let millimetres = |length: PageLength| format!("높이 {:.3} mm", f64::from(length.0) * 25.4 / 7200.0);
        let units = vec![crate::review_structure::StructureUnit::replace(crate::review_structure::StructureKind::Table,
            &location, &millimetres(original), &millimetres(height))];
        Ok((Self { owner, height, width, units }, review))
    }

    /// The height of the selected row, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }

    pub(crate) fn verify(&self, editor: &Jueony, selection: Selection) -> Result<(), AgentEditError> {
        self.owner.verify(editor, selection.version, selection.page, Some(selection.cell), selection.format)
    }

    pub(crate) fn approve(self) -> ApprovedRowHeight { ApprovedRowHeight(self) }
}

impl ApprovedRowHeight {
    pub(crate) fn apply(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let review = self.0;
        review.owner.verify(editor, version, page, Some(cell), format)?;
        apply_height(editor, version, cell, format, review.width, review.height)
    }
}

#[cfg(all(test, windows))]
#[path = "agent_review/row_height_tests.rs"]
mod tests;

fn apply_height(
    editor: &mut Jueony, version: DocumentVersion, cell: jueony_editor_native::CellParagraph,
    format: DocumentFormat, width: PageLength, height: PageLength,
) -> Result<DocumentVersion, AgentEditError> {
    match format {
        DocumentFormat::Hwpx => editor.set_exact_table_row_height(version, cell, height),
        DocumentFormat::Hwp => editor.set_table_cell_size(version, cell, (width, height)),
    }.map_err(document_error)
}
