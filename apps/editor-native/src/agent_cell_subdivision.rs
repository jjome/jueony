use jueony_editor_native::{CellTextPosition, DocumentFormat, DocumentVersion, Jueony};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct SubdivisionCall {
    pub(crate) slot: usize,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SubdivisionScope {
    pub(crate) tab: u64,
    pub(crate) workspace: Option<(std::path::PathBuf, Option<jueony_editor_native::workspaces::WorkspaceId>, u64)>,
}

pub(crate) struct SubdivisionSelection {
    scope: Option<SubdivisionScope>,
    owner: SplitPrimaryTarget,
    caret: CellTextPosition,
    format: DocumentFormat,
}

pub(crate) struct SubdivisionTarget {
    selection: SubdivisionSelection,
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
        Self::capture_dimensions(editor, target, page, rows, columns, None)
    }

    pub(crate) fn format(&self) -> DocumentFormat { self.selection.format }

    pub(crate) fn capture_thirds(
        editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32,
        scope: SubdivisionScope, rows: u16, columns: u16,
    ) -> Result<Self, AgentEditError> {
        if !matches!((rows, columns), (1, 3) | (3, 1)) {
            return Err(AgentEditError::InvalidRange);
        }
        Self::capture_dimensions(editor, target, page, rows, columns, Some(scope))
    }

    fn capture_dimensions(
        editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32, rows: u16, columns: u16,
        scope: Option<SubdivisionScope>,
    ) -> Result<Self, AgentEditError> {
        let selection = SubdivisionSelection::capture(editor, target, page, scope)?;
        Ok(Self { selection, rows, columns })
    }

    pub(crate) fn scope(&self) -> Option<&SubdivisionScope> { self.selection.scope.as_ref() }

    pub(crate) fn verify(
        &self, editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32,
    ) -> Result<(), AgentEditError> {
        self.selection.verify(editor, target, page)
    }

    pub(crate) fn propose(
        self, editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32, calls: Option<&[SubdivisionCall]>,
    ) -> Result<(SubdivisionReview, AgentReviewText), AgentEditError> {
        if calls.is_some_and(|calls| !matches!(calls, [SubdivisionCall { slot: 0 }])) {
            return Err(AgentEditError::InvalidBatch);
        }
        self.verify(editor, target, page)?;
        self.check_supported(editor, target.0)?;
        let written = self.written(page);
        let description = AgentReviewText { before: written.before, after: written.after, changed: 1 };
        Ok((SubdivisionReview(self), description))
    }

    /// Writes the approval text and places its unit from the same cell and grid.
    fn written(&self, page: u32) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let cell = self.selection.caret.paragraph;
        let location = format!("{}쪽 · {}행 {}열의 비병합 셀", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
        let grid = format!("{}행 × {}열로 나눕니다. 원래 내용은 왼쪽 위에 유지합니다.", self.rows, self.columns);
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::replace(StructureKind::TableCell, &location, "셀 1개", &grid)).sides(&location, &grid);
        text.finish()
    }

    pub(crate) fn check_supported(&self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let cell = self.selection.caret.paragraph;
        preflight_document(editor, version, self.format(),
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

impl SubdivisionSelection {
    pub(crate) fn capture(
        editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32, scope: Option<SubdivisionScope>,
    ) -> Result<Self, AgentEditError> {
        Self::capture_in_format(editor, target, page, scope, DocumentFormat::Hwpx)
    }

    pub(crate) fn capture_in_format(
        editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32,
        scope: Option<SubdivisionScope>, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        let (version, caret) = target;
        let owner = SplitPrimaryTarget::seal(editor, version, page, caret.paragraph, format)?;
        if scope.is_some() {
            owner.verify_writable_source()?;
        }
        Ok(Self { owner, caret, scope, format })
    }

    fn verify(&self, editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32) -> Result<(), AgentEditError> {
        if target.1 != self.caret {
            return Err(AgentEditError::ChangedContext);
        }
        self.owner.verify(editor, target.0, page, Some(target.1.paragraph), self.format)?;
        if self.scope.is_some() {
            self.owner.verify_writable_source()?;
        }
        Ok(())
    }

    pub(crate) fn hwp_subdivision(self, rows: u16, columns: u16) -> Result<SubdivisionTarget, AgentEditError> {
        if self.format != DocumentFormat::Hwp || self.scope.is_none() || !supports_hwp_subdivision(rows, columns) {
            return Err(AgentEditError::InvalidRange);
        }
        Ok(SubdivisionTarget { selection: self, rows, columns })
    }

    pub(crate) fn bounded_grid(self, rows: u16, columns: u16) -> Result<SubdivisionTarget, AgentEditError> {
        if !supports_bounded_subdivision(rows, columns) {
            return Err(AgentEditError::InvalidRange);
        }
        if self.format == DocumentFormat::Hwp {
            return self.hwp_subdivision(rows, columns);
        }
        if self.format != DocumentFormat::Hwpx || self.scope.is_none() {
            return Err(AgentEditError::InvalidRange);
        }
        Ok(SubdivisionTarget { selection: self, rows, columns })
    }
}

impl SubdivisionReview {
    pub(crate) fn scope(&self) -> Option<&SubdivisionScope> { self.0.scope() }
    pub(crate) fn approve(self) -> ApprovedSubdivision { ApprovedSubdivision(self.0) }

    /// The unmerged cell that splits into a grid, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.0.written(self.0.selection.owner.page()).units
    }
}

impl ApprovedSubdivision {
    pub(crate) fn format(&self) -> DocumentFormat { self.0.format() }
    pub(crate) fn checked_dimensions(
        self, editor: &Jueony, target: (DocumentVersion, CellTextPosition), page: u32,
    ) -> Result<(u16, u16), AgentEditError> {
        self.0.verify(editor, target, page)?;
        Ok((self.0.rows, self.0.columns))
    }
}

pub(crate) fn supports_hwp_subdivision(rows: u16, columns: u16) -> bool {
    jueony_editor_native::supports_body_cell_subdivision_dimensions(rows, columns)
}

pub(crate) fn supports_bounded_subdivision(rows: u16, columns: u16) -> bool {
    supports_hwp_subdivision(rows, columns)
        && (rows >= 4 || columns >= 4 || matches!((rows, columns), (2, 3) | (3, 2 | 3)))
}
