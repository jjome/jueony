use super::*;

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

impl Preview {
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
