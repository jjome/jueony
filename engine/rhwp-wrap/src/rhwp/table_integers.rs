use super::{body_table, has_unmapped_annotations, resolve_cell_paragraph, EngineDocument};
use super::table_fill::{fill_area, merged_fill_plan, resolve_fill_cell, resolve_fill_target};
use crate::{CellParagraph, EditDocumentError};

const MAX_CELLS: i32 = 1000;
const MAX_VALUE: u64 = 999_999_999_999;

impl EngineDocument {
    pub(crate) fn preview_table_integers(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, EditDocumentError> {
        let (_, plan) = self.integer_plan(first, through)?;
        Ok(plan.into_iter().map(|(_, value)| value).collect())
    }

    pub(crate) fn fill_table_integers(
        &mut self, first: CellParagraph, through: (u16, u16),
    ) -> Result<usize, EditDocumentError> {
        let (grid_page, plan) = self.integer_plan(first, through)?;
        match grid_page {
            Some(page) => self.apply_table_grid_fill(first.table, page, &plan),
            None => self.apply_table_fill(first.table, &plan),
        }
    }

    fn integer_plan(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<(Option<u32>, Vec<(CellParagraph, String)>), EditDocumentError> {
        if first.row != through.0 && first.column != through.1 {
            let (page, plan) = self.integer_grid_plan(first, through)?;
            // A merged destination wholly inside the rectangle takes the number its rows share.
            return Ok((Some(page), merged_fill_plan(&self.core, first.table, fill_area(first, through), plan)?));
        }
        let plan = self.integer_line_plan(first, through)?;
        Ok((None, merged_fill_plan(&self.core, first.table, fill_area(first, through), plan)?))
    }

    fn integer_grid_plan(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<(u32, Vec<(CellParagraph, String)>), EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        let table = body_table(&self.core, first.table).ok_or(InvalidRange)?;
        let (top, bottom) = (first.row.min(through.0), first.row.max(through.0));
        let (left, right) = (first.column.min(through.1), first.column.max(through.1));
        if first.paragraph != 0 || right - left < 2 || bottom >= table.row_count || right >= table.col_count {
            return Err(InvalidRange);
        }
        let page = self.fill_grid_page(first.table)?;
        let mut plan = Vec::new();
        for row in top..=bottom {
            for column in left..=right {
                // A merged cell is read at its origin. `merged_fill_plan` then requires the whole
                // cell inside the rectangle and one value for it.
                let owner = table.cell_index_at(row, column).and_then(|index| table.cells.get(index))
                    .ok_or(InvalidRange)?;
                let cell = if (owner.row_span, owner.col_span) == (1, 1) {
                    resolve_fill_cell(&self.core, CellParagraph { row, column, ..first })?
                } else {
                    resolve_fill_target(&self.core, CellParagraph { row: owner.row, column: owner.col, ..first })?
                };
                if !cell.paragraph.controls.is_empty() || cell.paragraph.text.chars().any(char::is_control)
                    || cell.paragraph.char_shapes.windows(2).any(|run| run[0].char_shape_id != run[1].char_shape_id)
                {
                    return Err(UnsupportedContent);
                }
            }
            plan.extend(self.integer_line_plan(CellParagraph { row, column: left, ..first }, (row, right))?);
        }
        Ok((page, plan))
    }

    fn integer_line_plan(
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

/// The `count` integers after two seed texts, with the straight fill's step and zero padding.
pub(super) fn integer_series(first: &str, second: &str, count: usize) -> Result<Vec<String>, EditDocumentError> {
    use EditDocumentError::{InvalidRange, UnsupportedContent};
    if count == 0 || count >= MAX_CELLS as usize {
        return Err(InvalidRange);
    }
    let (initial, initial_padding) = parse_seed(first).ok_or(UnsupportedContent)?;
    let (next, next_padding) = parse_seed(second).ok_or(UnsupportedContent)?;
    let step = next - initial;
    let padding = initial_padding.max(next_padding);
    (2..=count as i64 + 1).map(|index| {
        let value = step.checked_mul(index).and_then(|offset| initial.checked_add(offset)).ok_or(InvalidRange)?;
        let magnitude = value.unsigned_abs();
        if magnitude > MAX_VALUE {
            return Err(InvalidRange);
        }
        let sign = if value < 0 { "-" } else { "" };
        Ok(format!("{sign}{magnitude:0padding$}"))
    }).collect()
}

fn parse_seed(text: &str) -> Option<(i64, usize)> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if !(1..=12).contains(&digits.len()) || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let padding = if digits.starts_with('0') { digits.len() } else { 0 };
    Some((text.parse().ok()?, padding))
}
