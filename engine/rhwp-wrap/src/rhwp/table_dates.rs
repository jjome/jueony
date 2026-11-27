use super::{has_unmapped_annotations, resolve_cell_paragraph, EngineDocument};
use crate::{CellParagraph, TableDateFillError, TableDateStep};

impl EngineDocument {
    pub(crate) fn fill_table_dates(
        &mut self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        let plan = self.date_fill_plan(seed, through, step)?;
        self.apply_table_fill(seed.table, &plan).map_err(TableDateFillError::Edit)
    }

    pub(crate) fn preview_table_dates(
        &self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, TableDateFillError> {
        self.date_fill_plan(seed, through, step)?.into_iter().map(|(target, value)| {
            super::table_fill::resolve_fill_cell(&self.core, target).map_err(TableDateFillError::Edit)?;
            Ok(value)
        }).collect()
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
        let first = resolve_cell_paragraph(&self.core, seed).map_err(Edit)?;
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

#[derive(Clone, Copy)]
struct Date {
    year: i64,
    month: i64,
    day: i64,
}

enum DateNotation {
    Separated(char),
    Korean { with_weekday: bool },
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
            (year, month, day, DateNotation::Korean { with_weekday: weekday.is_some() })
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
        let date = Self { year, month, day };
        if weekday.is_some_and(|value| value.strip_prefix(date.weekday()) != Some("")) {
            return None;
        }
        Some((date, notation))
    }

    fn format(self, notation: &DateNotation) -> String {
        let Self { year, month, day } = self;
        match notation {
            DateNotation::Separated(separator) => format!("{year:04}{separator}{month:02}{separator}{day:02}"),
            DateNotation::Korean { with_weekday: false } => format!("{year:04}년 {month:02}월 {day:02}일"),
            DateNotation::Korean { with_weekday: true } => {
                let weekday = self.weekday();
                format!("{year:04}년 {month:02}월 {day:02}일 ({weekday})")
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
