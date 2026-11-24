use jueony_editor_native::{CellTextPosition, DocumentFormat, DocumentVersion, Jueony};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct SubdivisionCall {
    pub(crate) slot: usize,
}

pub(crate) struct SubdivisionTarget {
    owner: SplitPrimaryTarget,
    caret: CellTextPosition,
    rows: u16,
    columns: u16,
}

pub(crate) struct SubdivisionReview(SubdivisionTarget);
pub(crate) struct ApprovedSubdivision(SubdivisionTarget);

impl SubdivisionTarget {
    pub(crate) fn capture(
        editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32, rows: u16, columns: u16,
    ) -> Result<Self, AgentEditError> {
        if !matches!((rows, columns), (1, 2) | (2, 1) | (2, 2)) {
            return Err(AgentEditError::InvalidRange);
        }
        let (version, caret) = target;
        let owner = SplitPrimaryTarget::seal(editor, version, page, caret.paragraph, DocumentFormat::Hwpx)?;
        Ok(Self { owner, caret, rows, columns })
    }

    pub(crate) fn verify(
        &self, editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32,
    ) -> Result<(), AgentEditError> {
        if target.1 != self.caret {
            return Err(AgentEditError::ChangedContext);
        }
        self.owner.verify(editor, target.0, page, Some(target.1.paragraph), DocumentFormat::Hwpx)
    }

    pub(crate) fn propose(
        self, editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32, calls: Option<&[SubdivisionCall]>,
    ) -> Result<(SubdivisionReview, AgentReviewText), AgentEditError> {
        if calls.is_some_and(|calls| !matches!(calls, [SubdivisionCall { slot: 0 }])) {
            return Err(AgentEditError::InvalidBatch);
        }
        self.verify(editor, target, page)?;
        let cell = self.caret.paragraph;
        self.check_supported(editor, target.0)?;
        let description = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열의 비병합 셀", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after: format!("{}행 × {}열로 나눕니다. 원래 내용은 왼쪽 위에 유지합니다.", self.rows, self.columns),
            changed: 1,
        };
        Ok((SubdivisionReview(self), description))
    }

    pub(crate) fn check_supported(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let cell = self.caret.paragraph;
        preflight_document(editor, version, DocumentFormat::Hwpx,
            |copy, version| copy.subdivide_body_cell(version, cell, self.rows, self.columns).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                if before.cell_paragraph(version, cell).map_err(document_error)?
                    != after.cell_paragraph(reopened, cell).map_err(document_error)?
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )
    }
}

impl SubdivisionReview {
    pub(crate) fn approve(self) -> ApprovedSubdivision { ApprovedSubdivision(self.0) }
}

impl ApprovedSubdivision {
    pub(crate) fn checked_dimensions(
        self, editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32,
    ) -> Result<(u16, u16), AgentEditError> {
        self.0.verify(editor, target, page)?;
        Ok((self.0.rows, self.0.columns))
    }
}
