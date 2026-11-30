use super::*;
use crate::agent_review::{AgentReviewText, document_error, next_paragraph_style::NextStyleScope, verify_bound_source, verify_copy};

pub(crate) struct TableRowSplitReview {
    scope: NextStyleScope,
    format: DocumentFormat,
    target: TableCellTarget,
    rear_anchor: jueony_editor_native::Paragraph,
    upper_span: Option<jueony_editor_native::TableCellRegion>,
}

impl TableRowSplitReview {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let target = &self.target;
        let place = format!("{}쪽 · {}구역 · 본문 {}문단의 표", target.page + 1,
            target.cell.table.anchor.section + 1, target.cell.table.anchor.index + 1);
        AgentReviewText {
            before: format!("{place}\n2행 × 2열 표 1개"),
            after: format!("{place}\n원래 {}행을 본문 {}문단의 뒤 표 1행으로 옮김\n선택한 {}행 위에서 나누어 1행 × 2열 표 2개{}",
                target.cell.row + 1, self.rear_anchor.index + 1, target.cell.row + 1,
                if self.upper_span.is_some() { " · 앞 표의 가로 병합 유지" } else { "" }),
            changed: 1,
        }
    }

    /// The table that splits into two and the row the new rear table takes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        let target = &self.target;
        let place = format!("{}쪽 · {}구역 · 본문 {}문단의 표", target.page + 1,
            target.cell.table.anchor.section + 1, target.cell.table.anchor.index + 1);
        let merge = if self.upper_span.is_some() { " · 앞 표 가로 병합 유지" } else { "" };
        vec![
            StructureUnit::replace(StructureKind::Table, &place, "2행 × 2열 표 1개", &format!("1행 × 2열 표 2개{merge}")),
            StructureUnit::insert(StructureKind::Table, &format!("본문 {}문단의 뒤 표", self.rear_anchor.index + 1),
                &format!("원래 {}행 이동", target.cell.row + 1)),
        ]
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
        let target = self.table_row_split_target().ok_or(AgentEditError::ProtectedRange)?;
        let anchor = target.cell.table.anchor;
        let rear_anchor = jueony_editor_native::Paragraph {
            index: anchor.index.checked_add(2).ok_or(AgentEditError::OutsideScope)?,
            ..anchor
        };
        let review = TableRowSplitReview {
            scope,
            format,
            target,
            rear_anchor,
            upper_span: self.page().and_then(|page| page.merged_cells.first()).copied(),
        };
        self.check_agent_table_row_split(scope, &review)?;
        let target = &review.target;
        let mut copy = jueony_editor_native::open();
        let bytes = self.editor.encode_document(target.version, format).map_err(|_| AgentEditError::PreflightSave)?;
        let version = copy.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        let front = target.cell.table;
        let (version, rear) = copy.split_table_at_row(version, front, target.cell.row).map_err(document_error)?;
        let bytes = copy.encode_document(version, format).map_err(|_| AgentEditError::PreflightSave)?;
        let mut saved = jueony_editor_native::open();
        let reopened = saved.open_document(&bytes).map_err(|_| AgentEditError::PreflightReadback)?;
        if rear.anchor != review.rear_anchor || saved.tables(reopened, front.anchor).as_deref() != Ok(&[front])
            || saved.tables(reopened, rear.anchor).as_deref() != Ok(&[rear])
        {
            return Err(AgentEditError::PreflightReadback);
        }
        if let Some(span) = review.upper_span {
            verify_copy(&copy, version, &saved, reopened)?;
            let layout = saved.page_layout(reopened, target.page..target.page + 1).map_err(document_error)?;
            let [page] = layout.pages.as_slice() else { return Err(AgentEditError::PreflightReadback); };
            let [reopened_span] = page.merged_cells.as_slice() else { return Err(AgentEditError::PreflightReadback); };
            if layout.total_pages != 1
                || (reopened_span.table, reopened_span.row, reopened_span.column) != (front, 0, 0)
                || (reopened_span.bounds.width - span.bounds.width).abs() >= 0.02
                || (reopened_span.bounds.height - span.bounds.height).abs() >= 0.02
            {
                return Err(AgentEditError::PreflightReadback);
            }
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
        if current.cell != review.target.cell
            || self.page().and_then(|page| page.merged_cells.first()).copied() != review.upper_span
        {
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
