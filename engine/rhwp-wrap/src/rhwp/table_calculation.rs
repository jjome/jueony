use ::rhwp::document_core::table_calc::{evaluate_formula, TableContext};

use super::{body_table, resolve_cell_paragraph, EngineDocument};
use crate::{CellParagraph, CellTextRange, TableCalculationError, TableNumberFormat, TablePrecision};

impl EngineDocument {
    pub(crate) fn calculate_table_cell(
        &mut self, target: CellParagraph, formula: &str, format: TableNumberFormat,
    ) -> Result<String, TableCalculationError> {
        let text = self.preview_table_calculation(target, formula, format)?;
        let original_len = resolve_cell_paragraph(&self.core, target).map_err(TableCalculationError::Edit)?.paragraph.text.len();
        self.replace_cell_text(CellTextRange { paragraph: target, bytes: 0..original_len }, &text)
            .map_err(TableCalculationError::Edit)?;
        Ok(text)
    }

    pub(crate) fn preview_table_calculation(
        &self, target: CellParagraph, formula: &str, format: TableNumberFormat,
    ) -> Result<String, TableCalculationError> {
        if target.paragraph != 0 {
            return Err(TableCalculationError::InvalidTarget);
        }
        // The legacy evaluator can accept an expression prefix. A top-level
        // comma must not silently truncate a decimal.
        let mut depth = 0usize;
        for character in formula.chars() {
            match character {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => return Err(TableCalculationError::InvalidFormula),
                _ => {}
            }
        }
        super::table_fill::resolve_fill_cell(&self.core, target).map_err(TableCalculationError::Edit)?;
        let table = body_table(&self.core, target.table).ok_or(TableCalculationError::InvalidTarget)?;
        let context = TableContext {
            row_count: usize::from(table.row_count),
            col_count: usize::from(table.col_count),
            current_row: usize::from(target.row),
            current_col: usize::from(target.column),
        };
        let read_number = |col: usize, row: usize| {
            let index = table.cell_index_at(u16::try_from(row).ok()?, u16::try_from(col).ok()?)?;
            let cell = table.cells.get(index)?;
            if (usize::from(cell.row), usize::from(cell.col)) != (row, col) {
                return None;
            }
            let cleaned: String = cell.paragraphs.first()?.text.chars()
                .filter(|character| !character.is_whitespace() && *character != ',').collect();
            cleaned.parse::<f64>().ok().filter(|number| number.is_finite())
        };
        let value = evaluate_formula(formula, &context, &read_number)
            .ok().filter(|number| number.is_finite()).ok_or(TableCalculationError::InvalidFormula)?;
        Ok(format_table_number(value, format))
    }
}

fn format_table_number(value: f64, format: TableNumberFormat) -> String {
    let digits = match format.precision {
        TablePrecision::Integer => 0,
        TablePrecision::OneDecimal => 1,
        TablePrecision::TwoDecimals => 2,
    };
    let text = format!("{value:.digits$}");
    if !format.group_thousands {
        return text;
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut grouped = String::new();
    let whole = if let Some(unsigned) = whole.strip_prefix('-') {
        grouped.push('-');
        unsigned
    } else {
        whole
    };
    for (index, digit) in whole.chars().enumerate() {
        if index != 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if digits != 0 {
        grouped.push('.');
        grouped.push_str(fraction);
    }
    grouped
}
