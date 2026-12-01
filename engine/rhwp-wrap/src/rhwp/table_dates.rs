use super::table_fill::{fill_area, merged_fill_plan, resolve_fill_cell};
use super::{body_table, has_unmapped_annotations, resolve_cell_paragraph, EngineDocument};
use crate::{CellParagraph, TableDateFillError, TableDateStep};

impl EngineDocument {
    pub(crate) fn fill_table_dates(
        &mut self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        let plan = self.date_line_plan(seed, through, step)?;
        self.apply_table_fill(seed.table, &plan).map_err(TableDateFillError::Edit)
    }

    pub(crate) fn preview_table_dates(
        &self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, TableDateFillError> {
        Ok(self.date_line_plan(seed, through, step)?.into_iter().map(|(_, value)| value).collect())
    }

    /// A straight date line. A merged cell on the line must lie wholly on it, and every position
    /// it covers would need the same date, so a merged cell longer than one step refuses the line.
    fn date_line_plan(
        &self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<(CellParagraph, String)>, TableDateFillError> {
        let plan = self.date_fill_plan(seed, through, step)?;
        merged_fill_plan(&self.core, seed.table, fill_area(seed, through), plan).map_err(TableDateFillError::Edit)
    }

    pub(crate) fn preview_table_dates_two_rows(
        &self, top_left: CellParagraph, step: TableDateStep,
    ) -> Result<[String; 2], TableDateFillError> {
        self.preview_table_date_grid(top_left, next_diagonal(top_left)?, step)?
            .try_into().map_err(|_| TableDateFillError::InvalidRange)
    }

    pub(crate) fn fill_table_dates_two_rows(
        &mut self, top_left: CellParagraph, step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        self.fill_table_date_grid(top_left, next_diagonal(top_left)?, step)
    }

    pub(crate) fn preview_table_date_grid(
        &self, top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, TableDateFillError> {
        let (_, plan) = self.date_grid_plan(top_left, bottom_right, step)?;
        Ok(plan.into_iter().map(|(_, value)| value).collect())
    }

    pub(crate) fn fill_table_date_grid(
        &mut self, top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        let (page, plan) = self.date_grid_plan(top_left, bottom_right, step)?;
        self.apply_table_grid_fill(top_left.table, page, &plan).map_err(TableDateFillError::Edit)
    }

    fn date_grid_plan(
        &self, top_left: CellParagraph, (bottom, right): (u16, u16), step: TableDateStep,
    ) -> Result<(u32, Vec<(CellParagraph, String)>), TableDateFillError> {
        use TableDateFillError::{Edit, InvalidRange};
        let address = top_left.table;
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        if top_left.paragraph != 0 || bottom >= table.row_count || right >= table.col_count
            || bottom <= top_left.row || right <= top_left.column
        {
            return Err(InvalidRange);
        }
        let page = self.fill_grid_page(address).map_err(Edit)?;

        let mut plan = Vec::new();
        for row in top_left.row..=bottom {
            let seed = CellParagraph { row, ..top_left };
            resolve_fill_cell(&self.core, seed).map_err(Edit)?;
            plan.extend(self.date_fill_plan(seed, (row, right), step)?);
        }
        // A merged destination wholly inside the rectangle takes the date its rows share.
        let plan = merged_fill_plan(&self.core, address, fill_area(top_left, (bottom, right)), plan).map_err(Edit)?;
        Ok((page, plan))
    }

    fn date_fill_plan(
        &self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<(CellParagraph, String)>, TableDateFillError> {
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
        let table = body_table(&self.core, seed.table).ok_or(InvalidRange)?;
        if table.common.locked || table.common.size_protect {
            return Err(Edit(crate::EditDocumentError::UnsupportedContent));
        }
        let first = resolve_cell_paragraph(&self.core, seed).map_err(Edit)?;
        if first.cell.cell_protect() {
            return Err(Edit(crate::EditDocumentError::UnsupportedContent));
        }
        if first.cell.paragraphs.len() != 1 || has_unmapped_annotations(first.paragraph) {
            return Err(InvalidDate);
        }
        let (date, notation) = Date::parse(&first.paragraph.text).ok_or(InvalidDate)?;
        let count = dr.abs().max(dc.abs());
        (1..=count).map(|index| {
            let row = (i32::from(seed.row) + dr.signum() * index) as u16;
            let column = (i32::from(seed.column) + dc.signum() * index) as u16;
            let offset = i64::from(increment) * i64::from(index);
            let date = match step {
                TableDateStep::Days(_) => date.shift_days(offset),
                TableDateStep::Months(_) => date.shift_months(offset),
                TableDateStep::Years(_) => date.shift_months(12 * offset),
            }.ok_or(InvalidDate)?;
            Ok((CellParagraph { row, column, ..seed }, date.format(&notation)))
        }).collect()
    }
}

/// The `count` dates after one seed text, keeping its notation, as the straight fill writes them.
pub(super) fn date_series(seed: &str, step: TableDateStep, count: usize) -> Result<Vec<String>, TableDateFillError> {
    use TableDateFillError::{InvalidDate, InvalidRange};
    let increment = match step {
        TableDateStep::Days(value) | TableDateStep::Months(value) | TableDateStep::Years(value) => value,
    };
    if increment == 0 || count == 0 || count > 1000 {
        return Err(InvalidRange);
    }
    let (date, notation) = Date::parse(seed).ok_or(InvalidDate)?;
    (1..=count as i64).map(|index| {
        let offset = i64::from(increment) * index;
        match step {
            TableDateStep::Days(_) => date.shift_days(offset),
            TableDateStep::Months(_) => date.shift_months(offset),
            TableDateStep::Years(_) => date.shift_months(12 * offset),
        }.map(|date| date.format(&notation)).ok_or(InvalidDate)
    }).collect()
}

fn next_diagonal(seed: CellParagraph) -> Result<(u16, u16), TableDateFillError> {
    let overflow = TableDateFillError::InvalidRange;
    Ok((seed.row.checked_add(1).ok_or(overflow)?, seed.column.checked_add(1).ok_or(overflow)?))
}

#[derive(Clone, Copy)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
}

#[derive(Clone, Copy)]
enum DateNotation {
    Separated(char),
    Korean { month_width: usize, day_width: usize, with_weekday: bool },
}

impl Date {
    fn parse(text: &str) -> Option<(Self, DateNotation)> {
        let (date_text, weekday) = match text.split_once(" (") {
            Some((date, weekday)) => (date, Some(weekday.strip_suffix(')')?)),
            None => (text, None),
        };
        let (year, month, day, notation) = if let Some(date) = date_text.strip_suffix('일') {
            let (year, rest) = date.split_once("년 ")?;
            let (month, day) = rest.split_once("월 ")?;
            (year, month, day, DateNotation::Korean {
                month_width: month.len(), day_width: day.len(), with_weekday: weekday.is_some(),
            })
        } else {
            if weekday.is_some() {
                return None;
            }
            let separator = match text.as_bytes().get(4)? {
                b'-' => '-',
                b'.' => '.',
                _ => return None,
            };
            let (year, rest) = text.split_once(separator)?;
            let (month, day) = rest.split_once(separator)?;
            (year, month, day, DateNotation::Separated(separator))
        };
        let minimum = if matches!(notation, DateNotation::Korean { .. }) { 1 } else { 2 };
        for (part, widths) in [(year, 4..=4), (month, minimum..=2), (day, minimum..=2)] {
            if !widths.contains(&part.len()) || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
        }
        let (year, month, day) = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month)
            || !(1..=month_length(year, month)).contains(&day)
        {
            return None;
        }
        let date = Self { year, month, day };
        if weekday.is_some_and(|value| value.strip_prefix(date.weekday()) != Some("")) {
            return None;
        }
        Some((date, notation))
    }

    fn format(self, notation: &DateNotation) -> String {
        let Self { year, month, day } = self;
        match *notation {
            DateNotation::Separated(separator) => format!("{year:04}{separator}{month:02}{separator}{day:02}"),
            DateNotation::Korean { month_width, day_width, with_weekday } => {
                let date = format!("{year:04}년 {month:0month_width$}월 {day:0day_width$}일");
                if with_weekday { format!("{date} ({})", self.weekday()) } else { date }
            }
        }
    }

    fn ordinal(self) -> i64 {
        let preceding_months = (1..self.month).map(|month| month_length(self.year, month)).sum::<i64>();
        days_before_year(self.year) + preceding_months + self.day - 1
    }

    fn weekday(self) -> char {
        // 0001-01-01 is Monday in the proleptic Gregorian calendar.
        ['월', '화', '수', '목', '금', '토', '일'][(self.ordinal() % 7) as usize]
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
        let ordinal = self.ordinal() + days;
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

#[cfg(test)]
#[test]
fn n010_two_date_rows_use_independent_seeds_and_one_atomic_edit() {
    use ::rhwp::model::control::Control;
    use crate::{BodyParagraph, CellTextRange, Document, DocumentFormat, EditDocumentError, NewDocument, PageRange};

    let mut seed = EngineDocument::create(NewDocument::default()).unwrap();
    seed.core.create_table_native(0, 0, 0, 3, 3).unwrap();
    let table = seed.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
    let at = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (cell, value) in [(at(1, 0), "2024년 01월 31일 (수)"), (at(2, 0), "2023.01.30"),
        (at(1, 1), "위"), (at(2, 1), "아래"), (at(1, 2), "보호 이웃")]
    {
        seed.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, value).unwrap();
    }
    let protect = |doc: &mut EngineDocument, row, col| {
        let section = &mut doc.core.document_mut().sections[0];
        section.raw_stream = None;
        let Control::Table(model) = &mut section.paragraphs[0].controls[table.control] else { panic!() };
        let index = model.cell_index_at(row, col).unwrap();
        model.cells[index].set_cell_protect(true);
    };
    protect(&mut seed, 1, 2);
    let step = TableDateStep::Months(1);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let bytes = seed.encode(format).unwrap();
        let mut document = Document { inner: EngineDocument::open(&bytes).unwrap() };
        let original = document.encode(format).unwrap();
        let layout = document.layout(PageRange(0..1)).unwrap();
        let undo = document.checkpoint().unwrap();
        assert_eq!(document.preview_table_dates_two_rows(at(1, 0), step).unwrap(),
            ["2024년 02월 29일 (목)", "2023.02.28"]);
        assert_eq!(document.encode(format).unwrap(), original);
        assert_eq!(document.fill_table_dates_two_rows(at(1, 0), step), Ok(2));
        let edited = document.encode(format).unwrap();
        let reopened = crate::open_document(&edited).unwrap();
        for (cell, value) in [(at(1, 0), "2024년 01월 31일 (수)"), (at(2, 0), "2023.01.30"),
            (at(1, 1), "2024년 02월 29일 (목)"), (at(2, 1), "2023.02.28"), (at(1, 2), "보호 이웃")]
        {
            assert_eq!(reopened.cell_paragraph_text(cell), Ok(value));
        }
        let grid = |doc: &Document| doc.layout(PageRange(0..1)).unwrap().pages.remove(0).table_cells;
        assert_eq!(grid(&reopened), layout.pages[0].table_cells);
        let same_neighbor = |doc: &Document| {
            let model = body_table(&doc.inner.core, table).unwrap();
            let cell = &model.cells[model.cell_index_at(1, 2).unwrap()];
            assert!(cell.cell_protect());
            ::rhwp::model::raw_provenance::record_digest(cell)
        };
        let redo = document.checkpoint().unwrap();
        document.restore_checkpoint(&undo).unwrap();
        assert_eq!(document.encode(format).unwrap(), original);
        assert_eq!(same_neighbor(&reopened), same_neighbor(&document));
        document.restore_checkpoint(&redo).unwrap();
        assert_eq!(document.encode(format).unwrap(), edited);

        let mut failed = Document { inner: EngineDocument::open(&bytes).unwrap() };
        protect(&mut failed.inner, 2, 1);
        let before = failed.encode(format).unwrap();
        let error = Err(TableDateFillError::Edit(EditDocumentError::UnsupportedContent));
        assert_eq!(failed.preview_table_dates_two_rows(at(1, 0), step), error);
        assert_eq!(failed.fill_table_dates_two_rows(at(1, 0), step), Err(TableDateFillError::Edit(EditDocumentError::UnsupportedContent)));
        assert_eq!(failed.encode(format).unwrap(), before);
        assert_eq!(failed.cell_paragraph_text(at(1, 1)), Ok("위"));
    }
}

#[cfg(test)]
#[test]
fn korean_date_fill_rejects_a_protected_last_cell_in_both_formats() {
    use ::rhwp::model::control::Control;
    use crate::{BodyParagraph, CellTextRange, DocumentFormat, EditDocumentError, NewDocument};

    let mut document = EngineDocument::create(NewDocument::default()).unwrap();
    document.core.create_table_native(0, 0, 0, 3, 2).unwrap();
    let table = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
    let seed = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
    document.replace_cell_text(CellTextRange { paragraph: seed, bytes: 0..0 }, "2024년 01월 31일 (수)").unwrap();
    let section = &mut document.core.document_mut().sections[0];
    section.raw_stream = None;
    let Control::Table(model) = &mut section.paragraphs[0].controls[table.control] else { panic!() };
    let protected = model.cell_index_at(2, 0).unwrap();
    model.cells[protected].set_cell_protect(true);

    let error = TableDateFillError::Edit(EditDocumentError::UnsupportedContent);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
        let before = reopened.encode(format).unwrap();
        assert_eq!(reopened.preview_table_dates(seed, (1, 1), TableDateStep::Months(1)), Err(TableDateFillError::InvalidRange));
        assert_eq!(reopened.fill_table_dates(seed, (1, 1), TableDateStep::Months(1)), Err(TableDateFillError::InvalidRange));
        assert_eq!(reopened.preview_table_dates(seed, (2, 0), TableDateStep::Months(1)), Err(error));
        assert_eq!(reopened.fill_table_dates(seed, (2, 0), TableDateStep::Months(1)), Err(error));
        assert_eq!(reopened.encode(format).unwrap(), before);
    }
}
