//! G047·G048·G049: the preview side of the table geometry Agent. The context is read from
//! the same block or cell selection the manual commands use, so the Agent covers exactly
//! what the menus allow, and it is read again before sending, before the review and on apply.
use super::*;
use crate::agent_review::agent_table_geometry::{
    ApprovedTableGeometry, TableGeometryChange, TableGeometryContext, TableGeometryKind, TableGeometryReview,
    TableGeometryTarget,
};

impl Preview {
    /// The live context of `change`: the selection must still cover the same band or cell.
    fn table_geometry_context(&self, tab: u64, change: TableGeometryChange) -> Result<TableGeometryContext, AgentEditError> {
        let cell = match change {
            TableGeometryChange::EqualColumns { rows, columns } => {
                let (target, live_rows, live_columns) = self.equal_columns_target().ok_or(AgentEditError::ChangedContext)?;
                if (live_rows, live_columns) != (rows, columns) {
                    return Err(AgentEditError::ChangedContext);
                }
                target.cell()
            }
            // The single cell of the size dialog.
            TableGeometryChange::ColumnWidth { .. } => self.table_cell_size_target().ok_or(AgentEditError::ChangedContext)?.0.cell(),
            TableGeometryChange::EqualRows { columns, rows } => {
                let (target, live_columns, live_rows) = self.equal_rows_target().ok_or(AgentEditError::ChangedContext)?;
                if (live_columns, live_rows) != (columns, rows) {
                    return Err(AgentEditError::ChangedContext);
                }
                target.cell()
            }
        };
        let page = self.page().ok_or(AgentEditError::ChangedContext)?.index;
        Ok(TableGeometryContext { tab, version: self.version, page, cell, format: self.preferred_format() })
    }

    /// Captures the selected change of `kind`, when the selection allows it and it changes the table.
    /// A column width is captured with its locally entered value instead.
    pub(crate) fn capture_agent_table_geometry(&self, tab: u64, kind: TableGeometryKind) -> Result<TableGeometryTarget, AgentEditError> {
        let change = match kind {
            TableGeometryKind::EqualColumns => {
                let (_, rows, columns) = self.equal_columns_target().ok_or(AgentEditError::ProtectedRange)?;
                TableGeometryChange::EqualColumns { rows, columns }
            }
            TableGeometryKind::ColumnWidth => return Err(AgentEditError::InvalidRange),
            TableGeometryKind::EqualRows => {
                let (_, columns, rows) = self.equal_rows_target().ok_or(AgentEditError::ProtectedRange)?;
                TableGeometryChange::EqualRows { columns, rows }
            }
        };
        self.capture_agent_table_geometry_change(tab, change)
    }

    /// G048: the selected cell's column at the width entered locally.
    pub(crate) fn capture_agent_column_width(&self, tab: u64, width: PageLength) -> Result<TableGeometryTarget, AgentEditError> {
        self.capture_agent_table_geometry_change(tab, TableGeometryChange::ColumnWidth { width })
    }

    fn capture_agent_table_geometry_change(&self, tab: u64, change: TableGeometryChange) -> Result<TableGeometryTarget, AgentEditError> {
        TableGeometryTarget::capture(&self.editor, self.table_geometry_context(tab, change)?, change)
    }

    pub(crate) fn check_agent_table_geometry(&self, tab: u64, target: &TableGeometryTarget) -> Result<(), AgentEditError> {
        target.verify(&self.editor, self.table_geometry_context(tab, target.change())?)
    }

    pub(crate) fn propose_agent_table_geometry(
        &self, tab: u64, target: TableGeometryTarget,
    ) -> Result<(TableGeometryReview, crate::agent_review::AgentReviewText), AgentEditError> {
        let live = self.table_geometry_context(tab, target.change())?;
        target.propose(&self.editor, live)
    }

    /// Applies the approved change as one undoable edit and leaves the caret in the selected cell.
    pub(crate) fn apply_agent_table_geometry(&mut self, tab: u64, approved: ApprovedTableGeometry) -> Result<(), AgentEditError> {
        let context = self.table_geometry_context(tab, approved.change())?;
        let version = approved.apply(&mut self.editor, context)?;
        self.publish_cell_caret(version, CellTextPosition { paragraph: context.cell, byte: 0 });
        Ok(())
    }
}
