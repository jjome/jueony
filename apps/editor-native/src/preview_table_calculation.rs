use super::*;

use crate::agent_review::{AgentReviewText, document_error, preflight_document, verify_copy};
use crate::window::window_agent_review::RepeatedRowWorkspace;
use super::month_fill_agent::source;
use jueony_editor_native::{StoredSumApproval, view_preferences::DocumentContentFingerprint};
use jueony_editor_native::TablePrecision;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CalculationFormat {
    pub(crate) precision: TablePrecision,
    pub(crate) group_thousands: bool,
}

impl Default for CalculationFormat {
    fn default() -> Self {
        Self { precision: TablePrecision::TwoDecimals, group_thousands: false }
    }
}

pub(crate) struct CalculationTarget {
    editor: Arc<()>,
    version: DocumentVersion,
    page: u32,
    focus: CellFocus,
}

pub(crate) struct StoredSumReview {
    tab: Option<u64>,
    pub(crate) workspace: RepeatedRowWorkspace,
    target: CalculationTarget,
    binding: (PathBuf, DocumentContentFingerprint),
    cell: CellParagraph,
    approval: StoredSumApproval,
}

impl StoredSumReview {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let describe = |value| format!("{}행 {}열 · {}\n{}",
            u32::from(self.cell.row) + 1, u32::from(self.cell.column) + 1,
            self.approval.expression(), value);
        AgentReviewText { before: describe(self.approval.stored()), after: describe(self.approval.calculated()), changed: 1 }
    }

    fn plan_matches(&self, plan: &StoredSumApproval) -> bool {
        self.approval.field_id() == plan.field_id()
            && self.approval.expression() == plan.expression()
            && self.approval.stored() == plan.stored()
            && self.approval.calculated() == plan.calculated()
    }
}

impl Preview {
    pub(crate) fn capture_agent_stored_sum(
        &self, tab: Option<u64>, workspace: RepeatedRowWorkspace,
    ) -> Result<StoredSumReview, AgentEditError> {
        if self.preferred_format() != DocumentFormat::Hwpx { return Err(AgentEditError::ProtectedRange); }
        let target = self.calculation_target().ok_or(AgentEditError::InvalidRange)?;
        let binding = source(&self.editor, target.version)?;
        let (cell, approval) = self.adjacent_sum_refresh(&target).ok_or(AgentEditError::ProtectedRange)?;
        if approval.calculated() == approval.stored() { return Err(AgentEditError::InvalidRange); }
        Ok(StoredSumReview { tab, workspace, target, binding, cell, approval })
    }

    pub(crate) fn check_agent_stored_sum(
        &self, tab: Option<u64>, review: &StoredSumReview,
    ) -> Result<(), AgentEditError> {
        if tab != review.tab || !self.calculation_target_is_current(&review.target)
            || self.preferred_format() != DocumentFormat::Hwpx
        {
            return Err(AgentEditError::ChangedContext);
        }
        if source(&self.editor, self.version)? != review.binding { return Err(AgentEditError::SourceChanged); }
        Ok(())
    }

    pub(crate) fn apply_agent_stored_sum(
        &mut self, tab: Option<u64>, review: StoredSumReview,
    ) -> Result<bool, AgentEditError> {
        self.check_agent_stored_sum(tab, &review)?;
        let version = review.target.version;
        preflight_document(
            &self.editor, version, DocumentFormat::Hwpx,
            |copy, version| {
                let plan = copy.preview_stored_sum_refresh(version, review.cell).map_err(document_error)?;
                if !review.plan_matches(&plan) { return Err(AgentEditError::PreflightReadback); }
                let updated = copy.apply_stored_sum_refresh(version, plan).map_err(document_error)?;
                if updated == version || !copy.stored_formula_parts(updated, review.cell)
                    .is_some_and(|(formula, _, value)| formula == review.approval.expression() && value == review.approval.calculated())
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(updated)
            },
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |before, version, after, reopened| {
                verify_copy(before, version, after, reopened)?;
                if before.stored_formula_parts(version, review.cell) != after.stored_formula_parts(reopened, review.cell) {
                    return Err(AgentEditError::PreflightReadback);
                }
                let original = before.preview_stored_sum_refresh(version, review.cell).map_err(document_error)?;
                let plan = after.preview_stored_sum_refresh(reopened, review.cell).map_err(document_error)?;
                if plan.field_id() != original.field_id() || plan.expression() != original.expression()
                    || plan.stored() != original.stored() || plan.calculated() != original.calculated()
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        self.check_agent_stored_sum(tab, &review)?;
        self.apply_adjacent_sum_refresh(&review.target, review.approval).map_err(document_error)
    }
}

impl Preview {
    pub(crate) fn preview_hwp_sum_copy(
        &self, target: &CalculationTarget,
    ) -> Result<jueony_editor_native::HwpSumCopyApproval, FileError> {
        if !self.calculation_target_is_current(target) || self.has_unsaved_changes() {
            return Err(FileError::Document(DocumentError::StaleVersion));
        }
        let cell = target.focus.caret.paragraph;
        let column = cell.column.checked_sub(1).ok_or(FileError::Document(DocumentError::InvalidRange))?;
        self.editor.preview_bound_hwp_sum_copy(target.version, CellParagraph { column, ..cell })
    }

    pub(crate) fn save_hwp_sum_copy(
        &self, target: &CalculationTarget, approved: jueony_editor_native::HwpSumCopyApproval, path: PathBuf,
    ) -> Result<(), FileError> {
        if !self.calculation_target_is_current(target) || self.has_unsaved_changes() {
            return Err(FileError::Document(DocumentError::StaleVersion));
        }
        self.editor.save_bound_hwp_sum_copy(target.version, approved, path).map(|_| ())
    }

    pub(crate) fn adjacent_sum_refresh(
        &self, target: &CalculationTarget,
    ) -> Option<(CellParagraph, jueony_editor_native::StoredSumApproval)> {
        if !self.calculation_target_is_current(target) { return None; }
        let selection = target.focus.caret.paragraph;
        let source = CellParagraph { column: selection.column.checked_sub(1)?, ..selection };
        let approval = self.editor.preview_stored_sum_refresh(target.version, source).ok()?;
        Some((source, approval))
    }

    pub(crate) fn apply_adjacent_sum_refresh(
        &mut self, target: &CalculationTarget, approval: jueony_editor_native::StoredSumApproval,
    ) -> Result<bool, DocumentError> {
        self.verify_calculation_write(target)?;
        let version = self.editor.apply_stored_sum_refresh(target.version, approval)?;
        if version == target.version { return Ok(false); }
        let caret = TextPosition { paragraph: target.focus.caret.paragraph.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(true)
    }
    pub(crate) fn adjacent_stored_sum(&self, target: &CalculationTarget) -> Option<String> {
        if !self.calculation_target_is_current(target) { return None; }
        self.editor.adjacent_stored_sum(target.version, target.focus.caret.paragraph)
    }
    pub(crate) fn calculation_target(&self) -> Option<CalculationTarget> {
        let focus = self.cell_focus?;
        if self.active_cell_view().is_some() || focus.caret.paragraph.paragraph != 0 {
            return None;
        }
        Some(CalculationTarget { editor: self.editor.review_identity(), version: self.version, page: self.page()?.index, focus })
    }

    fn calculation_target_is_current(&self, target: &CalculationTarget) -> bool {
        Arc::ptr_eq(&target.editor, &self.editor.review_identity())
            && target.version == self.version
            && self.page().map(|page| page.index) == Some(target.page)
            && self.cell_focus == Some(target.focus)
            && self.active_cell_view().is_none()
    }

    fn verify_calculation_write(&self, target: &CalculationTarget) -> Result<(), DocumentError> {
        if !self.calculation_target_is_current(target) {
            return Err(DocumentError::StaleVersion);
        }
        match self.editor.view_source(target.version) {
            Ok((path, _)) if std::fs::metadata(&path).is_ok_and(|file| !file.permissions().readonly()) => Ok(()),
            Err(FileError::NoFileBinding) => Ok(()),
            _ => Err(DocumentError::StaleVersion),
        }
    }

    pub(crate) fn preview_calculation(
        &self, target: &CalculationTarget, formula: &str, format: CalculationFormat,
    ) -> Result<String, DocumentError> {
        if !self.calculation_target_is_current(target) {
            return Err(DocumentError::StaleVersion);
        }
        self.editor.preview_table_calculation(
            target.version, target.focus.caret.paragraph, formula, format.precision, format.group_thousands,
        )
    }

    pub(crate) fn apply_calculation(
        &mut self, target: &CalculationTarget, formula: &str, format: CalculationFormat, approved_value: &str,
    ) -> Result<bool, DocumentError> {
        self.verify_calculation_write(target)?;
        if self.preview_calculation(target, formula, format)? != approved_value {
            return Err(DocumentError::StaleVersion);
        }
        let paragraph = target.focus.caret.paragraph;
        let receipt = self.editor.edit_table_values(target.version, TableValueEdit::Calculate {
            target: paragraph, formula, precision: format.precision, group_thousands: format.group_thousands,
        })?;
        if receipt.version == target.version {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: paragraph.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
        self.set_cell_selection(CellTextPosition { paragraph, byte: approved_value.len() }, approved_value.len());
        Ok(true)
    }

    pub(crate) fn sum_preview_matches_stored(
        &self, target: &CalculationTarget, formula: &str, format: CalculationFormat, calculated: &str,
    ) -> Option<bool> {
        if !self.calculation_target_is_current(target) {
            return None;
        }
        self.editor.sum_preview_matches_stored(
            target.version, target.focus.caret.paragraph, formula,
            format.precision, format.group_thousands, calculated,
        )
    }
}
