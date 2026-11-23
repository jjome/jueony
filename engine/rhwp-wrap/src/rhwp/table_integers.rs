use super::{has_unmapped_annotations, resolve_cell_paragraph, EngineDocument};
use super::table_fill::resolve_fill_cell;
use crate::{CellParagraph, EditDocumentError};

const MAX_CELLS: i32 = 1000;
const MAX_VALUE: u64 = 999_999_999_999;

impl EngineDocument {
    pub(crate) fn preview_table_integers(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, EditDocumentError> {
        self.integer_fill_plan(first, through)?.into_iter().map(|(target, value)| {
            resolve_fill_cell(&self.core, target)?;
            Ok(value)
        }).collect()
    }

    pub(crate) fn fill_table_integers(
        &mut self, first: CellParagraph, through: (u16, u16),
    ) -> Result<usize, EditDocumentError> {
        let plan = self.integer_fill_plan(first, through)?;
        self.apply_table_fill(first.table, &plan)
    }

    fn integer_fill_plan(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<(CellParagraph, String)>, EditDocumentError> {
        let rows = i32::from(through.0) - i32::from(first.row);
        let columns = i32::from(through.1) - i32::from(first.column);
        let distance = rows.abs().max(columns.abs());
        if first.paragraph != 0 || (rows == 0) == (columns == 0)
            || !(2..MAX_CELLS).contains(&distance)
        {
            return Err(EditDocumentError::InvalidRange);
        }

        let address = |index| CellParagraph {
            row: (i32::from(first.row) + rows.signum() * index) as u16,
            column: (i32::from(first.column) + columns.signum() * index) as u16,
            ..first
        };
        let read_seed = |address| {
            let cell = resolve_cell_paragraph(&self.core, address)?;
            if cell.cell.paragraphs.len() != 1 || has_unmapped_annotations(cell.paragraph) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            parse_seed(&cell.paragraph.text).ok_or(EditDocumentError::UnsupportedContent)
        };
        let (initial, initial_padding) = read_seed(first)?;
        let (second, second_padding) = read_seed(address(1))?;
        let step = second - initial;
        let padding = initial_padding.max(second_padding);
        (2..=distance).map(|index| {
            let value = initial + step * i64::from(index);
            let magnitude = value.unsigned_abs();
            if magnitude > MAX_VALUE {
                return Err(EditDocumentError::InvalidRange);
            }
            let sign = if value < 0 { "-" } else { "" };
            Ok((address(index), format!("{sign}{magnitude:0padding$}")))
        }).collect()
    }
}

fn parse_seed(text: &str) -> Option<(i64, usize)> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if !(1..=12).contains(&digits.len()) || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let padding = if digits.starts_with('0') { digits.len() } else { 0 };
    Some((text.parse().ok()?, padding))
}
