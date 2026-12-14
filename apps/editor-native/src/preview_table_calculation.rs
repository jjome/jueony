use super::*;

use crate::agent_review::{AgentReviewText, document_error, preflight_document, verify_copy};
use crate::window::window_agent_review::RepeatedRowWorkspace;
use super::month_fill_agent::source;
use jueony_editor_native::{HwpSumCopyApproval, StoredSumApproval,
    view_preferences::{DocumentContentFingerprint, VerifiedViewSource}};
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
    /// N009: the stored formula cell itself was selected; `focus` names it at byte 0.
    formula_cell: bool,
}

impl CalculationTarget {
    /// The stored sum this selection names: the selected stored formula cell itself, or the
    /// cell immediately left of a cell caret.
    fn sum_cell(&self) -> Option<CellParagraph> {
        let cell = self.focus.caret.paragraph;
        if self.formula_cell {
            return Some(cell);
        }
        Some(CellParagraph { column: cell.column.checked_sub(1)?, ..cell })
    }

    /// Whether the stored formula cell itself, not a neighbouring cell, is selected.
    pub(crate) fn is_stored_formula_cell(&self) -> bool {
        self.formula_cell
    }
}

enum StoredSumPlan {
    UpdateHwpx(StoredSumApproval),
    SaveHwpCopy { binding: VerifiedViewSource, approval: HwpSumCopyApproval },
}

pub(crate) struct StoredSumReview {
    tab: Option<u64>,
    pub(crate) workspace: RepeatedRowWorkspace,
    target: CalculationTarget,
    binding: (PathBuf, DocumentContentFingerprint),
    cell: CellParagraph,
    plan: StoredSumPlan,
    /// Set when the model proposes a new expression and number format for the stored formula.
    formula_edit: Option<FormulaEdit>,
}

/// The stored formula the request describes and, after the response, the model's proposal.
struct FormulaEdit {
    prompt: String,
    expression: String,
    format: String,
    proposal: Option<(String, String)>,
    bound: Option<(TablePrecision, bool)>,
}

/// The six number formats a stored table formula may use, as precision and thousands grouping.
fn number_format(format: &str) -> Option<(TablePrecision, bool)> {
    Some(match format {
        "%.0f" => (TablePrecision::Integer, false), "%.0f," => (TablePrecision::Integer, true),
        "%.1f" => (TablePrecision::OneDecimal, false), "%.1f," => (TablePrecision::OneDecimal, true),
        "%.2f" => (TablePrecision::TwoDecimals, false), "%.2f," => (TablePrecision::TwoDecimals, true),
        _ => return None,
    })
}

fn number_format_label(format: &str) -> &'static str {
    match format {
        "%.0f" => "정수", "%.0f," => "정수·천 단위 쉼표",
        "%.1f" => "소수 한 자리", "%.1f," => "소수 한 자리·천 단위 쉼표",
        "%.2f" => "소수 두 자리", "%.2f," => "소수 두 자리·천 단위 쉼표",
        _ => "기존 형식",
    }
}

impl StoredSumReview {
    pub(crate) fn comparison(&self) -> AgentReviewText {
        let text = self.structured();
        AgentReviewText { before: text.before, after: text.after, changed: 1 }
    }

    /// Writes the approval text and places a unit at the formula when it changes, at the
    /// stored value and at the HWP copy it is saved to.
    fn structured(&self) -> crate::review_structure::BuiltReviewText {
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let (formula, stored, calculated) = match &self.plan {
            StoredSumPlan::UpdateHwpx(approval) => (approval.expression(), approval.stored(), approval.calculated()),
            StoredSumPlan::SaveHwpCopy { approval, .. } => ("=SUM(A1:A2)", approval.stored(), approval.calculated()),
        };
        let location = format!("{}행 {}열", u32::from(self.cell.row) + 1, u32::from(self.cell.column) + 1);
        let mut text = ReviewTextBuilder::default();
        if let Some(edit) = &self.formula_edit {
            let new_format = edit.proposal.as_ref().map_or("", |(_, format)| format.as_str());
            let (old_formula, new_formula) = (format!("{} · {}", edit.expression, number_format_label(&edit.format)),
                format!("{formula} · {}", number_format_label(new_format)));
            text.both(&location).both(" · ")
                .unit(StructureUnit::replace(StructureKind::TableCell, &format!("{location} · 저장 수식"), &old_formula, &new_formula))
                .sides(&old_formula, &new_formula).both("\n");
        } else {
            text.both(&format!("{location} · {formula}\n"));
        }
        text.unit(StructureUnit::replace(StructureKind::TableCell, &format!("{location} · 저장 계산값"), stored, calculated))
            .sides(stored, calculated);
        if self.formula_edit.is_none() && self.saves_hwp_copy() {
            let copy = "새 HWP 갱신 사본으로 저장합니다.";
            text.sides("", "\n").unit(StructureUnit::insert(StructureKind::Other, "", copy)).sides("", copy);
        }
        text.finish()
    }

    pub(crate) fn saves_hwp_copy(&self) -> bool {
        matches!(self.plan, StoredSumPlan::SaveHwpCopy { .. })
    }

    /// The request text of a formula edit, which names the current expression and format.
    pub(crate) fn edit_prompt(&self) -> Option<&str> {
        self.formula_edit.as_ref().map(|edit| edit.prompt.as_str())
    }

    /// Records the model's unvalidated proposal. Binding it to the document validates it.
    pub(crate) fn with_model_proposal(mut self, expression: String, format: String) -> Self {
        if let Some(edit) = &mut self.formula_edit {
            edit.proposal = Some((expression, format));
        }
        self
    }

    /// The stored SUM value of the cell, and the HWP copy it is saved to, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.structured().units
    }
}

impl Preview {
    pub(crate) fn capture_agent_stored_sum(
        &self, tab: Option<u64>, workspace: RepeatedRowWorkspace,
    ) -> Result<StoredSumReview, AgentEditError> {
        let target = self.calculation_target().ok_or(AgentEditError::InvalidRange)?;
        let binding = source(&self.editor, target.version)?;
        let (cell, plan) = match self.preferred_format() {
            DocumentFormat::Hwpx => {
                // The selected formula cell itself, otherwise the stored formula immediately to its left.
                // Direct SUM and AVERAGE references share the same reviewed refresh plan.
                let (cell, approval) = self.stored_formula_edit_source(&target).ok_or(AgentEditError::ProtectedRange)?;
                if approval.calculated() == approval.stored() { return Err(AgentEditError::InvalidRange); }
                (cell, StoredSumPlan::UpdateHwpx(approval))
            }
            DocumentFormat::Hwp => {
                let cell = target.sum_cell().ok_or(AgentEditError::ProtectedRange)?;
                let binding = self.editor.verified_streaming_view_source(target.version).map_err(|_| AgentEditError::SourceChanged)?;
                let approval = self.preview_hwp_sum_copy(&target).map_err(|_| AgentEditError::ProtectedRange)?;
                (cell, StoredSumPlan::SaveHwpCopy { binding, approval })
            }
        };
        Ok(StoredSumReview { tab, workspace, target, binding, cell, plan, formula_edit: None })
    }

    /// Captures the selected HWPX stored formula, or the one immediately left of the selection,
    /// so that the model may propose a new direct expression and number format for it.
    pub(crate) fn capture_agent_stored_formula_edit(
        &self, tab: Option<u64>, workspace: RepeatedRowWorkspace,
    ) -> Result<StoredSumReview, AgentEditError> {
        if self.preferred_format() != DocumentFormat::Hwpx {
            return Err(AgentEditError::ProtectedRange);
        }
        let target = self.calculation_target().ok_or(AgentEditError::InvalidRange)?;
        let binding = source(&self.editor, target.version)?;
        let (cell, approval) = self.stored_formula_edit_source(&target).ok_or(AgentEditError::ProtectedRange)?;
        let (expression, format, _) = self.editor.stored_formula_parts(target.version, cell)
            .ok_or(AgentEditError::ProtectedRange)?;
        number_format(format).ok_or(AgentEditError::ProtectedRange)?;
        let prompt = format!(
            "{} 현재 수식 {expression} · 표시 형식 {format}",
            jueony_editor_native::model_runtime::OpenAiResponses::STORED_FORMULA_EDIT_PROMPT,
        );
        let formula_edit = FormulaEdit {
            prompt, expression: expression.to_owned(), format: format.to_owned(), proposal: None, bound: None,
        };
        Ok(StoredSumReview {
            tab, workspace, target, binding, cell, plan: StoredSumPlan::UpdateHwpx(approval), formula_edit: Some(formula_edit),
        })
    }

    /// Validates the model's proposal against the current stored formula and binds its approval.
    /// A refresh review passes through unchanged.
    pub(crate) fn bind_agent_formula_proposal(&self, mut review: StoredSumReview) -> Result<StoredSumReview, AgentEditError> {
        let Some(edit) = &mut review.formula_edit else { return Ok(review) };
        let (expression, format) = edit.proposal.as_ref().ok_or(AgentEditError::InvalidReplacement)?;
        let (precision, grouped) = number_format(format).ok_or(AgentEditError::InvalidReplacement)?;
        if expression.len() > 64 || (*expression == edit.expression && *format == edit.format) {
            return Err(AgentEditError::InvalidReplacement);
        }
        if !self.calculation_target_is_current(&review.target) {
            return Err(AgentEditError::ChangedContext);
        }
        let approval = self.editor.preview_stored_direct_formula_edit(
            review.target.version, review.cell, expression, precision, grouped,
        ).map_err(|error| match error {
            DocumentError::StaleVersion => AgentEditError::StaleRevision,
            _ => AgentEditError::InvalidReplacement,
        })?;
        edit.bound = Some((precision, grouped));
        review.plan = StoredSumPlan::UpdateHwpx(approval);
        Ok(review)
    }

    pub(crate) fn check_agent_stored_sum(
        &self, tab: Option<u64>, review: &StoredSumReview,
    ) -> Result<(), AgentEditError> {
        let format = if review.saves_hwp_copy() { DocumentFormat::Hwp } else { DocumentFormat::Hwpx };
        if tab != review.tab || !self.calculation_target_is_current(&review.target) || self.preferred_format() != format {
            return Err(AgentEditError::ChangedContext);
        }
        if source(&self.editor, self.version)? != review.binding { return Err(AgentEditError::SourceChanged); }
        if let StoredSumPlan::SaveHwpCopy { binding, .. } = &review.plan
            && (self.has_unsaved_changes() || self.editor.verified_streaming_view_source(self.version).as_ref().ok() != Some(binding))
        {
            return Err(AgentEditError::SourceChanged);
        }
        Ok(())
    }

    pub(crate) fn save_agent_hwp_sum_copy(&self, review: StoredSumReview, path: PathBuf) -> Result<(), FileError> {
        let StoredSumPlan::SaveHwpCopy { approval, .. } = review.plan else {
            return Err(FileError::FormatMismatch);
        };
        self.save_hwp_sum_copy(&review.target, approval, path)
    }

    pub(crate) fn apply_agent_stored_sum(
        &mut self, tab: Option<u64>, review: StoredSumReview,
    ) -> Result<bool, AgentEditError> {
        self.check_agent_stored_sum(tab, &review)?;
        let version = review.target.version;
        let StoredSumPlan::UpdateHwpx(approval) = &review.plan else { return Err(AgentEditError::ProtectedRange) };
        // A model proposal is applied only once it is bound to an approval for this document.
        let edit = match &review.formula_edit {
            None => None,
            Some(FormulaEdit { proposal: Some((expression, _)), bound: Some(format), .. }) => Some((expression.as_str(), *format)),
            Some(_) => return Err(AgentEditError::InvalidReplacement),
        };
        preflight_document(
            &self.editor, version, DocumentFormat::Hwpx,
            |copy, version| {
                let plan = match edit {
                    Some((expression, (precision, grouped))) => copy.preview_stored_direct_formula_edit(
                        version, review.cell, expression, precision, grouped),
                    None => copy.preview_stored_direct_formula_refresh(version, review.cell),
                }.map_err(document_error)?;
                if (plan.field_id(), plan.expression(), plan.stored(), plan.calculated())
                    != (approval.field_id(), approval.expression(), approval.stored(), approval.calculated())
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                let updated = copy.apply_stored_sum_refresh(version, plan).map_err(document_error)?;
                if updated == version || !copy.stored_formula_parts(updated, review.cell)
                    .is_some_and(|(formula, _, value)| formula == approval.expression() && value == approval.calculated())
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
                let original = before.preview_stored_direct_formula_refresh(version, review.cell).map_err(document_error)?;
                let plan = after.preview_stored_direct_formula_refresh(reopened, review.cell).map_err(document_error)?;
                if plan.field_id() != original.field_id() || plan.expression() != original.expression()
                    || plan.stored() != original.stored() || plan.calculated() != original.calculated()
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                Ok(())
            },
        )?;
        self.check_agent_stored_sum(tab, &review)?;
        let StoredSumPlan::UpdateHwpx(approval) = review.plan else { return Err(AgentEditError::ProtectedRange) };
        self.apply_adjacent_sum_refresh(&review.target, approval).map_err(document_error)
    }
}

impl Preview {
    pub(crate) fn preview_hwp_sum_copy(
        &self, target: &CalculationTarget,
    ) -> Result<jueony_editor_native::HwpSumCopyApproval, FileError> {
        if !self.calculation_target_is_current(target) || self.has_unsaved_changes() {
            return Err(FileError::Document(DocumentError::StaleVersion));
        }
        let cell = target.sum_cell().ok_or(FileError::Document(DocumentError::InvalidRange))?;
        self.editor.preview_bound_hwp_sum_copy(target.version, cell)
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
        let source = target.sum_cell()?;
        let approval = self.editor.preview_stored_direct_formula_refresh(target.version, source).ok()?;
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

    pub(crate) fn stored_formula_edit_source(
        &self, target: &CalculationTarget,
    ) -> Option<(CellParagraph, StoredSumApproval)> {
        if !self.calculation_target_is_current(target) { return None; }
        let selected = target.focus.caret.paragraph;
        if self.editor.stored_formula_parts(target.version, selected).is_some() {
            let approval = self.editor.preview_stored_direct_formula_refresh(target.version, selected).ok()?;
            Some((selected, approval))
        } else {
            self.adjacent_sum_refresh(target)
        }
    }

    /// Whether the cell holding the caret (or the chosen stored formula cell) has a stored 계산식
    /// of its own, which 고치기 opens as Hangul does.
    pub(crate) fn caret_cell_holds_formula(&self) -> bool {
        self.calculation_target().is_some_and(|target| {
            self.editor.stored_formula_parts(target.version, target.focus.caret.paragraph).is_some()
        })
    }

    pub(crate) fn preview_selected_formula_edit(
        &self, target: &CalculationTarget, source: CellParagraph, expression: &str, format: CalculationFormat,
    ) -> Result<StoredSumApproval, DocumentError> {
        self.verify_calculation_write(target)?;
        if self.stored_formula_edit_source(target).map(|(cell, _)| cell) != Some(source) {
            return Err(DocumentError::StaleVersion);
        }
        self.editor.preview_stored_direct_formula_edit(
            target.version, source, expression, format.precision, format.group_thousands,
        )
    }
    pub(crate) fn adjacent_stored_sum(&self, target: &CalculationTarget) -> Option<String> {
        if !self.calculation_target_is_current(target) { return None; }
        self.editor.adjacent_stored_sum(target.version, target.focus.caret.paragraph)
    }
    pub(crate) fn calculation_target(&self) -> Option<CalculationTarget> {
        // N009: the stored formula cell itself, selected by a click, names its own stored sum.
        if let Some(cell) = self.selected_stored_formula_cell() {
            let focus = CellFocus { caret: CellTextPosition { paragraph: cell, byte: 0 }, anchor: None };
            return Some(CalculationTarget {
                editor: self.editor.review_identity(), version: self.version, page: self.page()?.index, focus, formula_cell: true,
            });
        }
        let focus = self.cell_focus?;
        if self.active_cell_view().is_some() || focus.caret.paragraph.paragraph != 0 {
            return None;
        }
        Some(CalculationTarget {
            editor: self.editor.review_identity(), version: self.version, page: self.page()?.index, focus, formula_cell: false,
        })
    }

    fn calculation_target_is_current(&self, target: &CalculationTarget) -> bool {
        let selection = if target.formula_cell {
            self.selected_stored_formula_cell() == Some(target.focus.caret.paragraph)
        } else {
            self.cell_focus == Some(target.focus) && self.active_cell_view().is_none()
        };
        Arc::ptr_eq(&target.editor, &self.editor.review_identity())
            && target.version == self.version
            && self.page().map(|page| page.index) == Some(target.page)
            && selection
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
