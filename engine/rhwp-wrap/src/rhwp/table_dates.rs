use super::{has_unmapped_annotations, resolve_cell_paragraph, EngineDocument};
use crate::{CellParagraph, EditDocumentError, TableDateFillError, TableDateStep};

impl EngineDocument {
    pub(crate) fn fill_table_dates(
        &mut self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        use TableDateFillError::{Edit, InvalidDate, InvalidRange};

        let dr = i32::from(through.0) - i32::from(seed.row);
        let dc = i32::from(through.1) - i32::from(seed.column);
        if seed.paragraph != 0 || (dr == 0) == (dc == 0) {
            return Err(InvalidRange);
        }
        let increment = match step {
            TableDateStep::Days(value) | TableDateStep::Months(value) | TableDateStep::Years(value) => value,
        };
        if increment == 0 {
            return Err(InvalidRange);
        }
        let first = resolve_cell_paragraph(&self.core, seed).map_err(Edit)?;
        if first.cell.paragraphs.len() != 1 || has_unmapped_annotations(first.paragraph) {
            return Err(InvalidDate);
        }
        let date = Date::parse(&first.paragraph.text).ok_or(InvalidDate)?;
        let count = dr.abs().max(dc.abs());
        let plan = (1..=count).map(|index| {
            let row = (i32::from(seed.row) + dr.signum() * index) as u16;
            let column = (i32::from(seed.column) + dc.signum() * index) as u16;
            let offset = i64::from(increment) * i64::from(index);
            let date = match step {
                TableDateStep::Days(_) => date.shift_days(offset),
                TableDateStep::Months(_) => date.shift_months(offset),
                TableDateStep::Years(_) => date.shift_months(12 * offset),
            }.ok_or(InvalidDate)?;
            Ok((CellParagraph { row, column, ..seed }, format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)))
        }).collect::<Result<Vec<_>, _>>()?;

        let section = seed.table.anchor.section;
        let paragraph = seed.table.anchor.paragraph;
        let control = seed.table.control;
        let mut changed = 0;
        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for (target, text) in &plan {
                    let cell = resolve_cell_paragraph(core, *target)?;
                    if cell.cell.cell_protect() || cell.cell.paragraphs.len() != 1
                        || cell.cell.field_name.is_some() || cell.cell.text_direction != 0
                        || has_unmapped_annotations(cell.paragraph)
                    {
                        return Err(EditDocumentError::UnsupportedContent);
                    }
                    if cell.paragraph.text == *text {
                        continue;
                    }
                    changed += 1;
                    let index = cell.index;
                    let old_length = cell.paragraph.text.chars().count();
                    if old_length != 0 {
                        core.delete_text_in_cell_native(section, paragraph, control, index, 0, 0, old_length)
                            .map_err(|_| EditDocumentError::EditFailed)?;
                    }
                    core.insert_text_in_cell_native(section, paragraph, control, index, 0, 0, text)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                    let updated = resolve_cell_paragraph(core, *target)?;
                    if updated.index != index || updated.paragraph.text != *text {
                        return Err(EditDocumentError::EditFailed);
                    }
                }
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end.map(|_| ()))
        }).map_err(Edit)?;
        Ok(changed)
    }
}

#[derive(Clone, Copy)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
}

impl Date {
    fn parse(text: &str) -> Option<Self> {
        let (year, rest) = text.split_once('-')?;
        let (month, day) = rest.split_once('-')?;
        for (part, length) in [(year, 4), (month, 2), (day, 2)] {
            if part.len() != length || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
        }
        let (year, month, day) = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month)
            || !(1..=month_length(year, month)).contains(&day)
        {
            return None;
        }
        Some(Self { year, month, day })
    }

    fn shift_months(self, months: i64) -> Option<Self> {
        let index = (self.year - 1) * 12 + (self.month - 1) + months;
        if !(0..9999 * 12).contains(&index) {
            return None;
        }
        let year = index / 12 + 1;
        let month = index % 12 + 1;
        Some(Self { year, month, day: self.day.min(month_length(year, month)) })
    }

    fn shift_days(self, days: i64) -> Option<Self> {
        let day_of_year = (1..self.month).map(|month| month_length(self.year, month)).sum::<i64>() + self.day - 1;
        let ordinal = days_before_year(self.year) + day_of_year + days;
        if !(0..days_before_year(10000)).contains(&ordinal) {
            return None;
        }
        // Locate the year whose first day is at or before the resulting date.
        let (mut low, mut high) = (1, 10000);
        while high - low > 1 {
            let middle = (low + high) / 2;
            if days_before_year(middle) <= ordinal {
                low = middle;
            } else {
                high = middle;
            }
        }
        let year = low;
        let mut day = ordinal - days_before_year(year) + 1;
        let mut month = 1;
        while day > month_length(year, month) {
            day -= month_length(year, month);
            month += 1;
        }
        Some(Self { year, month, day })
    }
}

fn days_before_year(year: i64) -> i64 {
    let years = year - 1;
    years * 365 + years / 4 - years / 100 + years / 400
}

fn month_length(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
