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
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// The table that splits into two and the row the new rear table takes, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }

    /// Writes the approval text and places a unit at the moved row and at the split result.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let target = &self.target;
        let place = format!("{}쪽 · {}구역 · 본문 {}문단의 표", target.page + 1,
            target.cell.table.anchor.section + 1, target.cell.table.anchor.index + 1);
        let row = target.cell.row + 1;
        let rear = format!("본문 {}문단의 뒤 표", self.rear_anchor.index + 1);
        let moved = format!("원래 {row}행을 {rear} 1행으로 옮김");
        let split = format!("선택한 {row}행 위에서 나누어 1행 × 2열 표 2개{}",
            if self.upper_span.is_some() { " · 앞 표의 가로 병합 유지" } else { "" });
        let mut text = ReviewTextBuilder::default();
        text.both(&place).both("\n")
            .unit(StructureUnit::insert(StructureKind::Table, &rear, &moved))
            .sides("", &format!("{moved}\n"))
            .unit(StructureUnit::replace(StructureKind::Table, &place, "2행 × 2열 표 1개", &split))
            .sides("2행 × 2열 표 1개", &split);
        text.finish()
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
            index: anchor.index.checked_add(1).ok_or(AgentEditError::OutsideScope)?,
            ..anchor
        };
        let mut review = TableRowSplitReview {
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
        // Hangul 2024 puts the second table in the next paragraph (12-17); a table that does not split at
        // a page edge may keep an empty paragraph before it (the engine reads it back alike only so).
        if rear.anchor.section != anchor.section || !matches!(rear.anchor.index.checked_sub(anchor.index), Some(1 | 2)) {
            return Err(AgentEditError::PreflightReadback);
        }
        if saved.tables(reopened, front.anchor).as_deref() != Ok(&[front])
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
        review.rear_anchor = rear.anchor;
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
