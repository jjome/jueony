//! G047·G048·G049: internal Agent approval for HWPX table geometry. A locally selected
//! change is captured with every cell size of its table, run on a same-format copy that is
//! saved and reopened, shown as table structure units in the review queue, rechecked on
//! approval and applied as one undoable edit of the captured revision.
use jueony_editor_native::{CellParagraph, CellTextPosition, DocumentFormat, DocumentVersion, Jueony, PageLength};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

/// The table geometry operations the Agent may propose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableGeometryKind {
    /// G047: equal column widths over a block that spans every row.
    EqualColumns,
    /// G048: the width of the selected cell's column, entered locally in millimetres.
    ColumnWidth,
    /// G049: equal row heights over a block that spans every column.
    EqualRows,
}

/// One locally selected geometry change and the band it covers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TableGeometryChange {
    /// `rows` is the full row count of the block, `columns` its first and last column.
    EqualColumns { rows: u16, columns: (u16, u16) },
    /// The new width of the column of the context cell; its row keeps its height.
    ColumnWidth { width: PageLength },
    /// `columns` is the full column count of the block, `rows` its first and last row.
    EqualRows { columns: u16, rows: (u16, u16) },
}

impl TableGeometryChange {
    pub(crate) fn kind(self) -> TableGeometryKind {
        match self {
            Self::EqualColumns { .. } => TableGeometryKind::EqualColumns,
            Self::ColumnWidth { .. } => TableGeometryKind::ColumnWidth,
            Self::EqualRows { .. } => TableGeometryKind::EqualRows,
        }
    }

    /// Whether the change would alter the table described by `before`.
    fn pending(self, editor: &Jueony, version: DocumentVersion, cell: CellParagraph, before: &Sizes) -> Result<bool, AgentEditError> {
        match self {
            Self::EqualColumns { rows, columns } => editor.equal_columns_pending(version, cell.table, rows, columns)
                .map_err(document_error),
            Self::ColumnWidth { width } => before.iter().find(|(at, _)| *at == (cell.row, cell.column))
                .map(|&(_, (current, _))| current != width).ok_or(AgentEditError::ProtectedRange),
            Self::EqualRows { columns, rows } => editor.equal_rows_pending(version, cell.table, columns, rows)
                .map_err(document_error),
        }
    }

    fn apply_to(self, editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph) -> Result<DocumentVersion, AgentEditError> {
        match self {
            Self::EqualColumns { rows, columns } => editor.equalize_columns(version, cell.table, rows, columns)
                .map_err(document_error),
            // The engine keeps the width inside the body and refuses it otherwise.
            Self::ColumnWidth { width } => {
                let (_, height) = editor.table_cell_size(version, cell).map_err(document_error)?;
                editor.set_table_cell_size(version, cell, (width, height)).map_err(document_error)
            }
            // The engine refuses heights below the content and keeps the common height slack.
            Self::EqualRows { columns, rows } => editor.equalize_rows(version, cell.table, columns, rows)
                .map_err(document_error),
        }
    }

    fn describe(self) -> String {
        match self {
            Self::EqualColumns { rows, columns } => format!(
                "{}–{}열의 너비를 같게 · {}개 행 전체 · 총너비 유지", columns.0 + 1, columns.1 + 1, rows,
            ),
            Self::ColumnWidth { width } => format!("선택한 열 너비 {} · 다른 열과 행 높이 유지", millimetres(width)),
            Self::EqualRows { columns, rows } => format!(
                "{}–{}행의 높이를 같게 · {}개 열 전체 · 총높이 유지", rows.0 + 1, rows.1 + 1, columns,
            ),
        }
    }
}

/// The selection a geometry change belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TableGeometryContext {
    pub(crate) tab: u64,
    pub(crate) version: DocumentVersion,
    pub(crate) page: u32,
    /// The first cell of the block, or the selected cell.
    pub(crate) cell: CellParagraph,
    pub(crate) format: DocumentFormat,
}

/// Every cell of the table painted on the page with its width and height, in row and column order.
type Sizes = Vec<((u16, u16), (PageLength, PageLength))>;

fn table_sizes(editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph) -> Result<Sizes, AgentEditError> {
    let layout = editor.page_layout(version, page..page.saturating_add(1)).map_err(document_error)?;
    let [shown] = layout.pages.as_slice() else { return Err(AgentEditError::ProtectedRange) };
    if shown.merged_cells.iter().any(|region| region.table == cell.table) {
        return Err(AgentEditError::ProtectedRange);
    }
    let mut cells: Vec<(u16, u16)> = shown.table_cells.iter().filter(|region| region.table == cell.table)
        .map(|region| (region.row, region.column)).collect();
    cells.sort_unstable();
    cells.dedup();
    if !cells.contains(&(cell.row, cell.column)) {
        return Err(AgentEditError::ProtectedRange);
    }
    cells.into_iter().map(|(row, column)| {
        let size = editor.table_cell_size(version, CellParagraph { row, column, paragraph: 0, ..cell }).map_err(document_error)?;
        Ok(((row, column), size))
    }).collect()
}

/// HWPUNIT in millimetres with two decimals.
fn millimetres(length: PageLength) -> String {
    format!("{:.2}mm", f64::from(length.0) * 25.4 / 7200.0)
}

pub(crate) struct TableGeometryTarget {
    seal: SplitPrimaryTarget,
    context: TableGeometryContext,
    change: TableGeometryChange,
    before: Sizes,
}

pub(crate) struct TableGeometryReview {
    target: TableGeometryTarget,
    /// The sizes the saved and reopened copy showed.
    after: Sizes,
}

pub(crate) struct ApprovedTableGeometry(TableGeometryTarget);

impl TableGeometryTarget {
    pub(crate) fn capture(editor: &Jueony, context: TableGeometryContext, change: TableGeometryChange) -> Result<Self, AgentEditError> {
        let TableGeometryContext { version, page, cell, format, .. } = context;
        // The table geometry operations of G047–G049 are HWPX operations.
        if format != DocumentFormat::Hwpx
            || editor.cell_caret_rect(version, CellTextPosition { paragraph: cell, byte: 0 }).ok()
                .is_none_or(|caret| caret.page_index != page)
        {
            return Err(AgentEditError::ProtectedRange);
        }
        editor.check_document_edit_policy(version).map_err(document_error)?;
        let before = table_sizes(editor, version, page, cell)?;
        if !change.pending(editor, version, cell, &before)? {
            return Err(AgentEditError::InvalidRange);
        }
        let seal = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        Ok(Self { seal, context, change, before })
    }

    pub(crate) fn change(&self) -> TableGeometryChange { self.change }

    /// Rechecks the revision, page, cell, format, bound source, every cell size and the edit policy.
    pub(crate) fn verify(&self, editor: &Jueony, live: TableGeometryContext) -> Result<(), AgentEditError> {
        if self.context != live {
            return Err(AgentEditError::ChangedContext);
        }
        self.seal.verify(editor, live.version, live.page, Some(live.cell), live.format)?;
        if table_sizes(editor, live.version, live.page, live.cell)? != self.before {
            return Err(AgentEditError::ChangedContext);
        }
        editor.check_document_edit_policy(live.version).map_err(document_error)?;
        Ok(())
    }

    pub(crate) fn propose(self, editor: &Jueony, live: TableGeometryContext)
        -> Result<(TableGeometryReview, AgentReviewText), AgentEditError>
    {
        self.verify(editor, live)?;
        let after = self.preflight(editor, live)?;
        let written = self.written(&after);
        let changed = written.units.len().max(1);
        let text = AgentReviewText { before: written.before, after: written.after, changed };
        Ok((TableGeometryReview { target: self, after }, text))
    }

    /// One table unit for every cell whose width or height changes, then the summary.
    fn written(&self, after: &Sizes) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let page = self.context.page;
        let mut text = ReviewTextBuilder::default();
        for (((row, column), old), (_, new)) in self.before.iter().zip(after) {
            if old != new {
                let location = format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(*row) + 1, u32::from(*column) + 1);
                let describe = |(width, height): (PageLength, PageLength)| {
                    format!("너비 {} · 높이 {}", millimetres(width), millimetres(height))
                };
                text.unit(StructureUnit::replace(StructureKind::Table, &location, &describe(*old), &describe(*new)));
            }
        }
        let cell = self.context.cell;
        text.sides(
            &format!("{}쪽 표 · {}행 {}열 선택", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            &self.change.describe(),
        );
        text.finish()
    }

    /// Runs the change on a same-format copy, saves and reopens it, and returns the cell sizes
    /// the edited copy shows. The reopened copy must show the same sizes.
    fn preflight(&self, editor: &Jueony, live: TableGeometryContext) -> Result<Sizes, AgentEditError> {
        let after = std::cell::RefCell::new(None);
        let (change, page, cell) = (self.change, live.page, live.cell);
        preflight_document(editor, live.version, live.format,
            |copy, version| {
                let edited = change.apply_to(copy, version, cell)?;
                if edited == version {
                    return Err(AgentEditError::PreflightReadback);
                }
                *after.borrow_mut() = Some(table_sizes(copy, edited, page, cell)?);
                Ok(edited)
            },
            |copy, edited, path| copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, reopened, saved| {
                verify_copy(before, version, reopened, saved)?;
                if table_sizes(before, version, page, cell)? != table_sizes(reopened, saved, page, cell)? {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        let after = after.into_inner().ok_or(AgentEditError::PreflightReadback)?;
        if after == self.before || after.len() != self.before.len() {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(after)
    }
}

impl TableGeometryReview {
    pub(crate) fn approve(self) -> ApprovedTableGeometry { ApprovedTableGeometry(self.target) }

    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.target.written(&self.after).units
    }
}

impl ApprovedTableGeometry {
    pub(crate) fn change(&self) -> TableGeometryChange { self.0.change }

    /// One undoable edit of the captured revision; a later revision or any changed cell size is refused.
    pub(crate) fn apply(self, editor: &mut Jueony, live: TableGeometryContext) -> Result<DocumentVersion, AgentEditError> {
        self.0.verify(editor, live)?;
        self.0.change.apply_to(editor, live.version, live.cell)
    }
}

#[cfg(all(test, windows))]
#[path = "agent_review/table_geometry_tests.rs"]
mod tests;
