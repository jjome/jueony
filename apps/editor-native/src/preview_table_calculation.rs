use super::*;

const PRECISION: jueony_editor_native::TablePrecision = jueony_editor_native::TablePrecision::TwoDecimals;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CalculationTarget {
    version: DocumentVersion,
    page: u32,
    focus: CellFocus,
}

impl Preview {
    pub(crate) fn calculation_target(&self) -> Option<CalculationTarget> {
        let focus = self.cell_focus?;
        if self.active_cell_view().is_some() || focus.caret.paragraph.paragraph != 0 {
            return None;
        }
        Some(CalculationTarget { version: self.version, page: self.page()?.index, focus })
    }

    pub(crate) fn preview_calculation(&self, target: CalculationTarget, formula: &str) -> Result<String, DocumentError> {
        if self.calculation_target() != Some(target) {
            return Err(DocumentError::StaleVersion);
        }
        self.editor.preview_table_calculation(
            target.version, target.focus.caret.paragraph, formula, PRECISION, false,
        )
    }

    pub(crate) fn apply_calculation(
        &mut self, target: CalculationTarget, formula: &str, approved_value: &str,
    ) -> Result<(), DocumentError> {
        if self.preview_calculation(target, formula)? != approved_value {
            return Err(DocumentError::StaleVersion);
        }
        let paragraph = target.focus.caret.paragraph;
        let receipt = self.editor.edit_table_values(target.version, TableValueEdit::Calculate {
            target: paragraph, formula, precision: PRECISION, group_thousands: false,
        })?;
        if receipt.version != target.version {
            let caret = TextPosition { paragraph: paragraph.table.anchor, byte: 0 };
            self.apply_edit(Ok(EditReceipt { version: receipt.version, caret }));
            self.set_cell_selection(CellTextPosition { paragraph, byte: approved_value.len() }, approved_value.len());
        }
        Ok(())
    }
}
