use super::*;
use crate::agent_review::{AgentReviewText, document_error, next_paragraph_style::NextStyleScope, verify_bound_source};

pub(crate) struct TableRowSplitReview {
    scope: NextStyleScope,
    format: DocumentFormat,
    target: TableCellTarget,
}

impl TableRowSplitReview {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let target = &self.target;
        let place = format!("{}쪽 · {}구역 · 본문 {}문단의 표", target.page + 1,
            target.cell.table.anchor.section + 1, target.cell.table.anchor.index + 1);
        AgentReviewText {
            before: format!("{place}\n2행 × 2열 표 1개"),
            after: format!("{place}\n선택한 {}행 위에서 나누어 1행 × 2열 표 2개", target.cell.row + 1),
            changed: 1,
        }
    }
}

impl Preview {
    pub(crate) fn prepare_agent_table_row_split(&self, scope: NextStyleScope)
        -> Result<TableRowSplitReview, AgentEditError>
    {
        let format = self.preferred_format();
        if !matches!(format, DocumentFormat::Hwp | DocumentFormat::Hwpx) {
            return Err(AgentEditError::ProtectedRange);
        }
        let review = TableRowSplitReview {
            scope,
            format,
            target: self.table_row_split_target().ok_or(AgentEditError::ProtectedRange)?,
        };
        self.check_agent_table_row_split(scope, &review)?;
        let target = &review.target;
        let mut copy = jueony_editor_native::open();
        let bytes = self.editor.encode_document(target.version, format).map_err(|_| AgentEditError::PreflightSave)?;
        let version = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        let front = target.cell.table;
        let (version, rear) = copy.split_table_at_row(version, front, target.cell.row).map_err(document_error)?;
        let bytes = copy.encode_document(version, format).map_err(|_| AgentEditError::PreflightSave)?;
        let reopened = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        if copy.tables(reopened, front.anchor).as_deref() != Ok(&[front])
            || copy.tables(reopened, rear.anchor).as_deref() != Ok(&[rear])
        {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(review)
    }

    pub(crate) fn check_agent_table_row_split(&self, scope: NextStyleScope, review: &TableRowSplitReview)
        -> Result<(), AgentEditError>
    {
        if scope.0.is_none() || scope != review.scope || self.preferred_format() != review.format {
            return Err(AgentEditError::ChangedContext);
        }
        self.verify_table_cell_target(&review.target).map_err(document_error)?;
        let current = self.table_row_split_target().ok_or(AgentEditError::ChangedContext)?;
        if current.cell != review.target.cell {
            return Err(AgentEditError::ChangedContext);
        }
        verify_bound_source(&self.editor, review.target.version)
    }

    pub(crate) fn apply_agent_table_row_split(&mut self, scope: NextStyleScope, review: TableRowSplitReview)
        -> Result<bool, AgentEditError>
    {
        self.check_agent_table_row_split(scope, &review)?;
        self.split_selected_table_at_row(review.target).map_err(document_error)?;
        Ok(true)
    }
}
