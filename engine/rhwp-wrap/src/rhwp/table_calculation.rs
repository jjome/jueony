use ::rhwp::document_core::table_calc::{evaluate_formula, evaluate_stored_formula, TableContext};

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
        self.preview_table_calculation_with(target, formula, format, |_, _| None)
    }

    pub(super) fn preview_table_calculation_with(
        &self, target: CellParagraph, formula: &str, format: TableNumberFormat,
        prior_value: impl Fn(u16, u16) -> Option<f64>,
    ) -> Result<String, TableCalculationError> {
        if target.paragraph != 0 {
            return Err(TableCalculationError::InvalidTarget);
        }
        super::table_fill::resolve_fill_cell(&self.core, target).map_err(TableCalculationError::Edit)?;
        let table = body_table(&self.core, target.table).ok_or(TableCalculationError::InvalidTarget)?;
        validate_calculation_references(formula, table.row_count, table.col_count)
            .ok_or(TableCalculationError::InvalidFormula)?;
        let context = TableContext {
            row_count: usize::from(table.row_count),
            col_count: usize::from(table.col_count),
            current_row: usize::from(target.row),
            current_col: usize::from(target.column),
        };
        let read_number = |col: usize, row: usize| {
            let (row, col) = (u16::try_from(row).ok()?, u16::try_from(col).ok()?);
            if let Some(value) = prior_value(row, col) { return Some(value); }
            let index = table.cell_index_at(row, col)?;
            let cell = table.cells.get(index)?;
            if (cell.row, cell.col) != (row, col) {
                return None;
            }
            parse_table_number(&cell.paragraphs.first()?.text)
        };
        let value = if table.cells.iter().any(|cell| (cell.row_span, cell.col_span) != (1, 1)) {
            // As in the engine's own formula fields: a covered position reads its merged cell,
            // and a range or direction counts each merged cell once.
            let owners: Vec<Option<usize>> = (0..table.row_count)
                .flat_map(|row| (0..table.col_count).map(move |col| table.cell_index_at(row, col)))
                .collect();
            let read_owner = |col: usize, row: usize| {
                let owner = table.cells.get((*owners.get(row * usize::from(table.col_count) + col)?)?)?;
                let (row, col) = (u16::try_from(row).ok()?, u16::try_from(col).ok()?);
                if let Some(value) = prior_value(row, col).or_else(|| prior_value(owner.row, owner.col)) {
                    return Some(value);
                }
                parse_table_number(&owner.paragraphs.first()?.text)
            };
            evaluate_stored_formula(formula, &context, &owners, &read_owner)
        } else {
            evaluate_formula(formula, &context, &read_number)
        }.ok().filter(|number| number.is_finite()).ok_or(TableCalculationError::InvalidFormula)?;
        Ok(format_table_number(value, format))
    }
}

pub(super) fn parse_table_number(text: &str) -> Option<f64> {
    let cleaned: String = text.chars().filter(|character| !character.is_whitespace() && *character != ',').collect();
    cleaned.parse::<f64>().ok().filter(|number| number.is_finite())
}

fn validate_calculation_references(formula: &str, rows: u16, columns: u16) -> Option<()> {
    let bytes = formula.as_bytes();
    let mut depth = 0usize;
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let start = index;
        index += 1;
        match byte {
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            // The legacy evaluator accepts a prefix before a top-level comma.
            b',' if depth == 0 => return None,
            b'A'..=b'Z' | b'a'..=b'z' | b'?' => {
                while bytes.get(index).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(*b, b'?' | b'_')) {
                    index += 1;
                }
                // The engine interprets words immediately followed by '(' as functions.
                if bytes.get(index) == Some(&b'(') { continue; }
                let word = &bytes[start..index];
                let column_len = if byte == b'?' { 1 } else {
                    word.iter().take_while(|b| b.is_ascii_alphabetic()).count()
                };
                let (column, row) = word.split_at(column_len);
                if row != b"?" && (row.is_empty() || !row.iter().all(u8::is_ascii_digit)) {
                    continue;
                }
                if row != b"?" && !(1..=rows).contains(&std::str::from_utf8(row).ok()?.parse().ok()?) {
                    return None;
                }
                if column != b"?" {
                    let number = column.iter().try_fold(0u16, |number, letter| {
                        number.checked_mul(26)?.checked_add(u16::from(letter.to_ascii_uppercase() - b'A' + 1))
                    })?;
                    if !(1..=columns).contains(&number) { return None; }
                }
            }
            _ => {}
        }
    }
    (depth == 0).then_some(())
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
