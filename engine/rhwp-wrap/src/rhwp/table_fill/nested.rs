//! Date, integer and fixed-value fills inside a nested table.
//!
//! The selection is addressed by the full cell path from a body paragraph. Every seed and
//! destination must be an unmerged, unprotected cell with one plain paragraph, the nested
//! table and its parents must not be locked, and the edit may not change the page count.

use ::rhwp::model::control::Control;
use ::rhwp::model::table::Table;
use ::rhwp::DocumentCore;

use super::super::nested_cell::resolve;
use super::super::table_dates::date_series;
use super::super::table_integers::integer_series;
use super::super::{body_paragraph, sources, unmerged_cell, EngineDocument};
use crate::{BodyParagraph, EditDocumentError, NestedCellAddress, NestedTableFill, TableDateFillError};

const MAX_CELLS: usize = 200;
const MAX_COPY_CHARS: usize = 1000;

/// The nested table that holds the last step of `first`.
fn nested_fill_table<'a>(core: &'a DocumentCore, first: &NestedCellAddress) -> Result<&'a Table, EditDocumentError> {
    use EditDocumentError::{InvalidRange, ParagraphNotFound, UnsupportedContent};
    let (last, parents) = first.path.split_last().ok_or(InvalidRange)?;
    if parents.is_empty() {
        return Err(InvalidRange);
    }
    let mut host = body_paragraph(core, first.anchor).ok_or(ParagraphNotFound)?;
    for step in parents {
        if !sources::supports_table_sources(host) {
            return Err(UnsupportedContent);
        }
        let Some(Control::Table(table)) = host.controls.get(step.control) else { return Err(ParagraphNotFound) };
        let (_, cell) = unmerged_cell(table, step.row, step.column)?;
        if table.common.locked || !sources::supports_cell_source(cell) {
            return Err(UnsupportedContent);
        }
        host = cell.paragraphs.get(step.paragraph).ok_or(ParagraphNotFound)?;
    }
    if !sources::supports_table_sources(host) {
        return Err(UnsupportedContent);
    }
    let Some(Control::Table(table)) = host.controls.get(last.control) else { return Err(ParagraphNotFound) };
    if table.common.locked || table.common.size_protect {
        return Err(UnsupportedContent);
    }
    Ok(table)
}

fn at(first: &NestedCellAddress, row: u16, column: u16) -> NestedCellAddress {
    let mut address = first.clone();
    if let Some(step) = address.path.last_mut() {
        step.row = row;
        step.column = column;
        step.paragraph = 0;
    }
    address
}

impl EngineDocument {
    /// Reads the values the nested fill would write, in plan order.
    pub(crate) fn preview_nested_table_fill(
        &self, first: &NestedCellAddress, through: (u16, u16), fill: NestedTableFill,
    ) -> Result<Vec<String>, TableDateFillError> {
        Ok(self.nested_fill_plan(first, through, fill)?.into_iter().map(|(_, value)| value).collect())
    }

    /// Writes the planned values as one transaction and returns the number of changed cells.
    pub(crate) fn fill_nested_table(
        &mut self, first: &NestedCellAddress, through: (u16, u16), fill: NestedTableFill,
    ) -> Result<usize, TableDateFillError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let plan = self.nested_fill_plan(first, through, fill)?;
        let pages = self.core.page_count();
        self.atomic_edit(|core| {
            let mut changed = 0;
            for (address, value) in &plan {
                let (original, path) = resolve(core, address)?;
                if original == value {
                    continue;
                }
                let count = original.chars().count();
                let BodyParagraph { section, paragraph } = address.anchor;
                if count != 0 {
                    core.delete_text_in_cell_by_path(section, paragraph, &path, 0, count).map_err(|_| EditFailed)?;
                }
                core.insert_text_in_cell_by_path(section, paragraph, &path, 0, value).map_err(|_| EditFailed)?;
                if resolve(core, address)?.0 != value {
                    return Err(EditFailed);
                }
                changed += 1;
            }
            // A fill that pushes content to another page is refused like the top-level grid fill.
            if core.page_count() != pages {
                return Err(UnsupportedContent);
            }
            Ok(changed)
        }).map_err(TableDateFillError::Edit)
    }

    fn nested_fill_plan(
        &self, first: &NestedCellAddress, through: (u16, u16), fill: NestedTableFill,
    ) -> Result<Vec<(NestedCellAddress, String)>, TableDateFillError> {
        use TableDateFillError::{Edit, InvalidRange};
        use EditDocumentError::UnsupportedContent;
        let table = nested_fill_table(&self.core, first).map_err(Edit)?;
        let last = *first.path.last().ok_or(InvalidRange)?;
        let start = (last.row, last.column);
        if last.paragraph != 0 || start == through || through.0 >= table.row_count || through.1 >= table.col_count {
            return Err(InvalidRange);
        }
        let (top, bottom) = (start.0.min(through.0), start.0.max(through.0));
        let (left, right) = (start.1.min(through.1), start.1.max(through.1));
        if usize::from(bottom - top + 1) * usize::from(right - left + 1) > MAX_CELLS {
            return Err(InvalidRange);
        }
        // Every seed and destination is one plain paragraph of an unmerged cell.
        let read = |address: &NestedCellAddress| -> Result<String, TableDateFillError> {
            let step = address.path.last().ok_or(InvalidRange)?;
            let (_, cell) = unmerged_cell(table, step.row, step.column).map_err(Edit)?;
            if cell.paragraphs.len() != 1 {
                return Err(Edit(UnsupportedContent));
            }
            resolve(&self.core, address).map(|(text, _)| text.to_owned()).map_err(Edit)
        };
        let seeds_needed = if fill == NestedTableFill::Integers { 2 } else { 1 };
        // Each line lists its cells in fill order: the seeds first, then the destinations.
        let lines: Vec<Vec<(u16, u16)>> = if top != bottom && left != right {
            (top..=bottom).map(|row| (left..=right).map(|column| (row, column)).collect()).collect()
        } else {
            let dr = i32::from(through.0) - i32::from(start.0);
            let dc = i32::from(through.1) - i32::from(start.1);
            let count = dr.abs().max(dc.abs());
            vec![(0..=count).map(|index| (
                (i32::from(start.0) + dr.signum() * index) as u16,
                (i32::from(start.1) + dc.signum() * index) as u16,
            )).collect()]
        };
        let mut plan = Vec::new();
        for line in lines {
            if line.len() <= seeds_needed {
                return Err(InvalidRange);
            }
            let (seeds, targets) = line.split_at(seeds_needed);
            let seeds = seeds.iter().map(|&(row, column)| read(&at(first, row, column)))
                .collect::<Result<Vec<_>, _>>()?;
            let values = match fill {
                NestedTableFill::Dates(step) => date_series(&seeds[0], step, targets.len())?,
                NestedTableFill::Integers => integer_series(&seeds[0], &seeds[1], targets.len()).map_err(Edit)?,
                NestedTableFill::Copies => {
                    let seed = &seeds[0];
                    if seed.is_empty() || seed.chars().count() > MAX_COPY_CHARS || seed.chars().any(char::is_control) {
                        return Err(Edit(UnsupportedContent));
                    }
                    vec![seed.clone(); targets.len()]
                }
            };
            for (&(row, column), value) in targets.iter().zip(values) {
                let address = at(first, row, column);
                read(&address)?;
                plan.push((address, value));
            }
        }
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellPathStep, DocumentFormat, NewDocument, TableDateStep};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    /// A 1×1 outer table whose only cell holds a 3×3 nested table with the given texts by row.
    fn fixture(texts: [[&str; 3]; 3]) -> (EngineDocument, NestedCellAddress) {
        let table_control = |document: &EngineDocument| body_paragraph(&document.core, FIRST).unwrap().controls.iter()
            .position(|node| matches!(node, Control::Table(_))).unwrap();
        let mut template = EngineDocument::create(NewDocument::default()).unwrap();
        template.core.create_table_native(0, 0, 0, 3, 3).unwrap();
        let control = table_control(&template);
        let Control::Table(inner) = &template.core.document().sections[0].paragraphs[0].controls[control] else {
            panic!("missing template table")
        };
        let inner = inner.clone();
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        document.core.create_table_native(0, 0, 0, 1, 1).unwrap();
        let control = table_control(&document);
        {
            let host = &mut document.core.document_mut().sections[0].paragraphs[0];
            let Control::Table(outer) = &mut host.controls[control] else { panic!("missing outer table") };
            let paragraph = &mut outer.cells[0].paragraphs[0];
            paragraph.controls.push(Control::Table(inner));
            paragraph.align_ctrl_data_records();
            paragraph.char_count += 8;
        }
        let outer = document.tables_in_paragraph(FIRST).unwrap()[0];
        let mut first = NestedCellAddress {
            anchor: FIRST,
            path: vec![
                CellPathStep { control: outer.control, row: 0, column: 0, paragraph: 0 },
                CellPathStep { control: 0, row: 0, column: 0, paragraph: 0 },
            ],
        };
        for (row, line) in texts.into_iter().enumerate() {
            for (column, text) in line.into_iter().enumerate().filter(|(_, text)| !text.is_empty()) {
                let address = at(&first, row as u16, column as u16);
                let (_, path) = resolve(&document.core, &address).unwrap();
                document.core.insert_text_in_cell_by_path(0, 0, &path, 0, text).unwrap();
            }
        }
        first = at(&first, 0, 0);
        (document, first)
    }

    fn text(document: &EngineDocument, first: &NestedCellAddress, row: u16, column: u16) -> String {
        document.nested_cell_text(&at(first, row, column)).unwrap().to_owned()
    }

    #[test]
    fn n010_nested_date_integer_and_copy_fills_round_trip_both_formats() {
        let (sample, first) = fixture([
            ["2024.01.31", "", ""],
            ["7", "10", ""],
            ["결재🙂", "", "유지"],
        ]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let original = document.encode(format).unwrap();
            let undo = document.checkpoint().unwrap();
            let row = |row| at(&first, row, 0);

            assert_eq!(document.preview_nested_table_fill(&row(0), (0, 2), NestedTableFill::Dates(TableDateStep::Months(1))).unwrap(),
                ["2024.02.29", "2024.03.31"], "{format:?}");
            assert_eq!(document.fill_nested_table(&row(0), (0, 2), NestedTableFill::Dates(TableDateStep::Months(1))), Ok(2));
            assert_eq!(document.fill_nested_table(&row(1), (1, 2), NestedTableFill::Integers), Ok(1));
            assert_eq!(document.fill_nested_table(&row(2), (2, 2), NestedTableFill::Copies), Ok(2));
            // The same fill again changes nothing.
            assert_eq!(document.fill_nested_table(&row(2), (2, 2), NestedTableFill::Copies), Ok(0));

            let reopened = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            for (r, c, expected) in [(0, 1, "2024.02.29"), (0, 2, "2024.03.31"), (1, 2, "13"),
                (2, 1, "결재🙂"), (2, 2, "결재🙂")]
            {
                assert_eq!(text(&reopened, &first, r, c), expected, "{format:?} {r},{c}");
            }
            assert_eq!(reopened.layout(crate::PageRange(0..1)).unwrap().pages,
                document.layout(crate::PageRange(0..1)).unwrap().pages, "{format:?}");
            document.restore_checkpoint(&undo).unwrap();
            assert_eq!(document.encode(format).unwrap(), original, "{format:?}");
        }
    }

    #[test]
    fn n010_nested_fill_rejections_keep_the_document() {
        let (sample, first) = fixture([["2024.13.01", "", ""], ["가", "", ""], ["", "", ""]]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = EngineDocument::open(&sample.encode(format).unwrap()).unwrap();
            let original = document.encode(format).unwrap();
            let row = |row| at(&first, row, 0);
            let days = NestedTableFill::Dates(TableDateStep::Days(1));
            assert_eq!(document.fill_nested_table(&row(0), (0, 2), days), Err(TableDateFillError::InvalidDate));
            assert_eq!(document.fill_nested_table(&row(1), (1, 2), NestedTableFill::Integers),
                Err(TableDateFillError::Edit(EditDocumentError::UnsupportedContent)));
            assert_eq!(document.fill_nested_table(&row(2), (2, 2), NestedTableFill::Copies),
                Err(TableDateFillError::Edit(EditDocumentError::UnsupportedContent)), "an empty seed is not copied");
            assert_eq!(document.fill_nested_table(&row(1), (1, 3), NestedTableFill::Copies), Err(TableDateFillError::InvalidRange));
            // A one-step path is a top-level cell, not a nested table.
            let top = NestedCellAddress { anchor: FIRST, path: vec![first.path[0]] };
            assert_eq!(document.fill_nested_table(&top, (0, 0), NestedTableFill::Copies),
                Err(TableDateFillError::Edit(EditDocumentError::InvalidRange)));
            assert_eq!(document.encode(format).unwrap(), original, "{format:?}");
        }
    }
}
