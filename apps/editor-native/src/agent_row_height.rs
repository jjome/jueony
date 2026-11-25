use jueony_editor_native::{DocumentVersion, Jueony, PageLength};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

use super::agent_cell_width::{Selection, sizes};

pub(crate) struct RowHeightReview {
    owner: SplitPrimaryTarget,
    height: PageLength,
    width: PageLength,
}

pub(crate) struct ApprovedRowHeight(RowHeightReview);

impl RowHeightReview {
    pub(crate) fn prepare(editor: &Jueony, selection: Selection, height: PageLength) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let old = sizes(editor, selection)?;
        let (width, original) = old[usize::from(cell.row * 2 + cell.column)];
        if height == original {
            return Err(AgentEditError::InvalidRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        let mut expected = old;
        for index in [usize::from(cell.row) * 2, usize::from(cell.row) * 2 + 1] {
            expected[index].1 = height;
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
        let location = format!("{}행 {}열에서 선택한 행 전체", cell.row + 1, cell.column + 1);
        let review = AgentReviewText {
            before: format!("{location} · 높이 {:.3} mm", f64::from(original.0) * 25.4 / 7200.0),
            after: format!("{location} · 높이 {:.3} mm", f64::from(height.0) * 25.4 / 7200.0),
            changed: 2,
        };
        Ok((Self { owner, height, width }, review))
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
        editor.set_table_cell_size(version, cell, (review.width, review.height)).map_err(document_error)
    }
}

#[cfg(all(test, windows))]
#[path = "agent_review/row_height_tests.rs"]
mod tests;
