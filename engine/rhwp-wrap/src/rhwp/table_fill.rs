use ::rhwp::{DocumentCore, model::control::Control};

use super::{body_table, has_unmapped_annotations, resolve_cell_paragraph, EngineDocument, ResolvedCellParagraph};
use super::table_rows::span_grid::drawn_grid_tracks;
use super::table_rows::{complete_grid_page, simple_grid_page, simple_table_anchor};
use crate::{CellParagraph, EditDocumentError, TableAddress};

mod nested;

impl EngineDocument {
    pub(super) fn flat_fill_grid_page(&self, address: TableAddress) -> Result<u32, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let table = body_table(&self.core, address).ok_or(UnsupportedContent)?;
        let count = usize::from(table.row_count) * usize::from(table.col_count);
        // Hangul's own tables split at a page edge and repeat title rows (표 만들기 and 표 안에 표
        // both write `pageBreak="CELL"`, `repeatHeader="1"`). Neither matters here: the grid must
        // lie on one page, and title cells are refused below.
        if !simple_table_anchor(&self.core, address) || count > 200 || table.cells.len() != count
            || table.caption.is_some()
            || !table.zones.is_empty() || table.common.locked || table.common.size_protect || table.common.treat_as_char
            || table.cells.iter().any(|cell| cell.row_span != 1 || cell.col_span != 1 || cell.is_header
                || cell.paragraphs.iter().any(|p| p.controls.iter().any(|c| matches!(c, Control::Table(_)))))
        {
            return Err(UnsupportedContent);
        }
        simple_grid_page(&self.core, address, table.row_count, table.col_count)?.ok_or(UnsupportedContent)
    }

    /// The page of a flat table, or of a one-page table whose merged cells tile its grid exactly.
    /// Rectangular fills still resolve every seed and destination as an unmerged cell.
    pub(super) fn fill_grid_page(&self, address: TableAddress) -> Result<u32, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        if let Ok(page) = self.flat_fill_grid_page(address) {
            return Ok(page);
        }
        let table = body_table(&self.core, address).ok_or(UnsupportedContent)?;
        let count = usize::from(table.row_count) * usize::from(table.col_count);
        if !simple_table_anchor(&self.core, address) || count > 200 || self.core.page_count() != 1 {
            return Err(UnsupportedContent);
        }
        // Fills keep the flat-table rule that repeated title rows are not filled. A new table
        // made by the editor is read through its drawn rows, and the fill leaves its sizes alone.
        drawn_grid_tracks(&self.core, address).filter(|tracks| tracks.headings == 0).ok_or(UnsupportedContent)?;
        let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
        complete_grid_page(&self.core, address, table.row_count, table.col_count, &coordinates)?
            .ok_or(UnsupportedContent)
    }

    pub(super) fn apply_table_grid_fill(
        &mut self, address: TableAddress, page: u32, plan: &[(CellParagraph, String)],
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let count = self.core.page_count();
        let tracks = drawn_grid_tracks(&self.core, address);
        self.apply_table_fill_checked(address, plan, |core| {
            let table = body_table(core, address).ok_or(UnsupportedContent)?;
            // For a flat table these are the row-major coordinates of every cell.
            let coordinates: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col)).collect();
            if core.page_count() != count
                || complete_grid_page(core, address, table.row_count, table.col_count, &coordinates)? != Some(page)
            {
                return Err(UnsupportedContent);
            }
            // A merged table keeps its drawn tracks, stored or settled, and its cells stay on them.
            if tracks.is_some() && drawn_grid_tracks(core, address) != tracks {
                return Err(UnsupportedContent);
            }
            Ok(())
        })
    }

    pub(super) fn apply_table_fill(
        &mut self, table: TableAddress, plan: &[(CellParagraph, String)],
    ) -> Result<usize, EditDocumentError> {
        self.apply_table_fill_checked(table, plan, |_| Ok(()))
    }

    pub(super) fn apply_table_fill_checked(
        &mut self, table: TableAddress, plan: &[(CellParagraph, String)],
        verify: impl FnOnce(&DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<usize, EditDocumentError> {
        let section = table.anchor.section;
        let paragraph = table.anchor.paragraph;
        let control = table.control;
        let mut changed = 0;
        self.atomic_edit(|core| {
            core.begin_batch_native().map_err(|_| EditDocumentError::EditFailed)?;
            let update = (|| {
                for (target, text) in plan {
                    let cell = resolve_fill_target(core, *target)?;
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
                    let updated = resolve_fill_target(core, *target)?;
                    if updated.index != index || updated.paragraph.text != *text {
                        return Err(EditDocumentError::EditFailed);
                    }
                }
                Ok(())
            })();
            let end = core.end_batch_native().map_err(|_| EditDocumentError::EditFailed);
            update.and(end.map(|_| ()))?;
            verify(core)
        })?;
        Ok(changed)
    }

    /// Reads the text that a fixed-value fill would write, in plan order.
    pub(crate) fn preview_table_copies(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, EditDocumentError> {
        let (_, plan) = self.copy_plan(first, through)?;
        Ok(plan.into_iter().map(|(_, value)| value).collect())
    }

    /// Copies the selection's first cell along a row or column. A rectangle copies each row's
    /// left cell to the rest of that row. Returns the number of cells whose text changed.
    pub(crate) fn fill_table_copies(
        &mut self, first: CellParagraph, through: (u16, u16),
    ) -> Result<usize, EditDocumentError> {
        let (page, plan) = self.copy_plan(first, through)?;
        match page {
            Some(page) => self.apply_table_grid_fill(first.table, page, &plan),
            None => self.apply_table_fill(first.table, &plan),
        }
    }

    fn copy_plan(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<(Option<u32>, Vec<(CellParagraph, String)>), EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        const MAX_CELLS: usize = 200;
        const MAX_SEED_CHARS: usize = 1000;
        let table = body_table(&self.core, first.table).ok_or(InvalidRange)?;
        if first.paragraph != 0 || (first.row, first.column) == through
            || first.row >= table.row_count || first.column >= table.col_count
            || through.0 >= table.row_count || through.1 >= table.col_count
        {
            return Err(InvalidRange);
        }
        if table.common.locked || table.common.size_protect {
            return Err(UnsupportedContent);
        }
        // A protected seed may be read. Destinations are checked by `resolve_fill_cell`.
        let seed_text = |seed: CellParagraph| -> Result<String, EditDocumentError> {
            let cell = resolve_cell_paragraph(&self.core, seed)?;
            let text = &cell.paragraph.text;
            if cell.cell.paragraphs.len() != 1 || has_unmapped_annotations(cell.paragraph)
                || text.is_empty() || text.chars().count() > MAX_SEED_CHARS || text.chars().any(char::is_control)
            {
                return Err(UnsupportedContent);
            }
            Ok(text.clone())
        };
        let (top, bottom) = (first.row.min(through.0), first.row.max(through.0));
        let (left, right) = (first.column.min(through.1), first.column.max(through.1));
        let count = usize::from(bottom - top + 1) * usize::from(right - left + 1);
        if count > MAX_CELLS {
            return Err(InvalidRange);
        }
        let mut plan = Vec::with_capacity(count);
        let area = fill_area(first, through);
        if top != bottom && left != right {
            let page = self.fill_grid_page(first.table)?;
            for row in top..=bottom {
                let text = seed_text(CellParagraph { row, column: left, ..first })?;
                for column in left + 1..=right {
                    plan.push((CellParagraph { row, column, ..first }, text.clone()));
                }
            }
            // A merged destination wholly inside the rectangle takes the value its rows share.
            return Ok((Some(page), merged_fill_plan(&self.core, first.table, area, plan)?));
        }
        let text = seed_text(first)?;
        let dr = i32::from(through.0) - i32::from(first.row);
        let dc = i32::from(through.1) - i32::from(first.column);
        for index in 1..=dr.abs().max(dc.abs()) {
            let target = CellParagraph {
                row: (i32::from(first.row) + dr.signum() * index) as u16,
                column: (i32::from(first.column) + dc.signum() * index) as u16,
                ..first
            };
            plan.push((target, text.clone()));
        }
        Ok((None, merged_fill_plan(&self.core, first.table, area, plan)?))
    }
}

pub(super) fn resolve_fill_cell(
    core: &DocumentCore, target: CellParagraph,
) -> Result<ResolvedCellParagraph<'_>, EditDocumentError> {
    let cell = resolve_cell_paragraph(core, target)?;
    if cell.cell.cell_protect() || cell.cell.paragraphs.len() != 1
        || cell.cell.field_name.is_some() || cell.cell.text_direction != 0
        || has_unmapped_annotations(cell.paragraph)
    {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(cell)
}

/// A fill destination. Unlike `resolve_fill_cell`, a merged cell is accepted when it is
/// addressed at its origin. Only a plan checked by `merged_fill_plan` names such a cell.
pub(super) fn resolve_fill_target(
    core: &DocumentCore, target: CellParagraph,
) -> Result<ResolvedCellParagraph<'_>, EditDocumentError> {
    use EditDocumentError::{ParagraphNotFound, UnsupportedContent};
    let table = body_table(core, target.table).ok_or(ParagraphNotFound)?;
    if target.row >= table.row_count || target.column >= table.col_count {
        return Err(ParagraphNotFound);
    }
    let index = table.cell_index_at(target.row, target.column).ok_or(ParagraphNotFound)?;
    let cell = table.cells.get(index).ok_or(ParagraphNotFound)?;
    if (cell.row, cell.col) != (target.row, target.column) {
        return Err(UnsupportedContent);
    }
    let paragraph = cell.paragraphs.get(target.paragraph).ok_or(ParagraphNotFound)?;
    if !paragraph.controls.is_empty() || cell.cell_protect() || cell.paragraphs.len() != 1
        || cell.field_name.is_some() || cell.text_direction != 0 || has_unmapped_annotations(paragraph)
    {
        return Err(UnsupportedContent);
    }
    Ok(ResolvedCellParagraph { cell, paragraph, index })
}

/// Fills are planned position by position inside `area`, given as its top-left and bottom-right.
/// A merged cell takes one value: the whole cell must lie inside `area` and every position it
/// covers must compute the same value. A merged cell only partly selected, or one that would get
/// two different values, refuses the fill. Every destination is then written once, at its origin.
pub(super) fn merged_fill_plan(
    core: &DocumentCore, table: TableAddress, area: ((u16, u16), (u16, u16)),
    plan: Vec<(CellParagraph, String)>,
) -> Result<Vec<(CellParagraph, String)>, EditDocumentError> {
    use EditDocumentError::{ParagraphNotFound, UnsupportedContent};
    let model = body_table(core, table).ok_or(ParagraphNotFound)?;
    let ((top, left), (bottom, right)) = area;
    let mut merged: Vec<(usize, String)> = Vec::new();
    let mut checked = Vec::with_capacity(plan.len());
    for (target, value) in plan {
        if target.table != table || target.row >= model.row_count || target.column >= model.col_count {
            return Err(ParagraphNotFound);
        }
        let index = model.cell_index_at(target.row, target.column).ok_or(ParagraphNotFound)?;
        let cell = model.cells.get(index).ok_or(ParagraphNotFound)?;
        if (cell.row_span, cell.col_span) == (1, 1) {
            checked.push((target, value));
            continue;
        }
        let last_row = u32::from(cell.row) + u32::from(cell.row_span) - 1;
        let last_column = u32::from(cell.col) + u32::from(cell.col_span) - 1;
        if cell.row_span == 0 || cell.col_span == 0 || cell.row < top || cell.col < left
            || last_row > u32::from(bottom) || last_column > u32::from(right)
        {
            return Err(UnsupportedContent);
        }
        match merged.iter().find(|(owner, _)| *owner == index) {
            Some((_, kept)) if *kept != value => return Err(UnsupportedContent),
            Some(_) => {}
            None => {
                merged.push((index, value.clone()));
                checked.push((CellParagraph { row: cell.row, column: cell.col, ..target }, value));
            }
        }
    }
    for (target, _) in &checked {
        resolve_fill_target(core, *target)?;
    }
    Ok(checked)
}

/// The top-left and bottom-right of the rectangle spanned by `first` and `through`.
pub(super) fn fill_area(first: CellParagraph, through: (u16, u16)) -> ((u16, u16), (u16, u16)) {
    (
        (first.row.min(through.0), first.column.min(through.1)),
        (first.row.max(through.0), first.column.max(through.1)),
    )
}

#[cfg(test)]
#[test]
fn straight_table_values_preserve_read_only_seeds_size_protection_and_protected_targets() {
    use crate::{BodyParagraph, CellTextRange, DocumentFormat, NewDocument, TableCalculationError, TableNumberFormat, TablePrecision};

    let mut source = EngineDocument::create(NewDocument::default()).unwrap();
    source.core.create_table_native(0, 0, 0, 2, 3).unwrap();
    let table = source.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (column, text) in [(0, "10"), (1, "12"), (2, "keep")] {
        source.replace_cell_text(CellTextRange { paragraph: cell(0, column), bytes: 0..0 }, text).unwrap();
    }
    let number = TableNumberFormat { precision: TablePrecision::Integer, group_thousands: false };
    let blocked = EditDocumentError::UnsupportedContent;
    let blocked_formula = TableCalculationError::Edit(blocked);
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let plain = source.encode(format).unwrap();
        for (size_protect, protected_column) in [
            (true, None), (false, Some(0)), (false, Some(1)), (false, Some(2)),
        ] {
            let mut fixture = EngineDocument::open(&plain).unwrap();
            let section = &mut fixture.core.document_mut().sections[0];
            section.raw_stream = None;
            let Control::Table(model) = &mut section.paragraphs[0].controls[table.control] else { unreachable!() };
            model.common.size_protect = size_protect;
            if let Some(column) = protected_column {
                let index = model.cell_index_at(0, column).unwrap();
                model.cells[index].set_cell_protect(true);
            }
            let mut document = EngineDocument::open(&fixture.encode(format).unwrap()).unwrap();
            let check_protection = |document: &EngineDocument| {
                let model = body_table(&document.core, table).unwrap();
                assert_eq!(model.common.size_protect, size_protect);
                for column in 0..3 {
                    assert_eq!(model.cells[model.cell_index_at(0, column).unwrap()].cell_protect(), protected_column == Some(column));
                }
            };
            check_protection(&document);
            let target = cell(0, 2);
            if protected_column == Some(2) {
                let before = document.encode(format).unwrap();
                assert_eq!(document.preview_table_integers(cell(0, 0), (0, 2)), Err(blocked));
                assert_eq!(document.fill_table_integers(cell(0, 0), (0, 2)), Err(blocked));
                assert_eq!(document.preview_table_calculation(target, "=A1", number), Err(blocked_formula));
                assert_eq!(document.calculate_table_cell(target, "=A1", number), Err(blocked_formula));
                assert_eq!(document.preview_table_formulas(target, (0, 2), "=A1"), Err(blocked_formula));
                assert_eq!(document.fill_table_formulas(target, (0, 2), "=A1", number), Err(blocked_formula));
                assert_eq!(document.cell_paragraph_text(target).unwrap(), "keep");
                assert_eq!(document.encode(format).unwrap(), before);
                continue;
            }
            assert_eq!(document.preview_table_integers(cell(0, 0), (0, 2)).unwrap(), ["14"]);
            assert_eq!(document.fill_table_integers(cell(0, 0), (0, 2)), Ok(1));
            assert_eq!(document.cell_paragraph_text(target).unwrap(), "14");
            assert_eq!(document.calculate_table_cell(target, "=A1+B1", number).unwrap(), "22");
            assert_eq!(document.fill_table_formulas(cell(1, 0), (1, 1), "=A1", number), Ok(2));
            let saved = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
            check_protection(&saved);
            for (column, value) in [(0, "10"), (1, "12"), (2, "22")] {
                assert_eq!(saved.cell_paragraph_text(cell(0, column)).unwrap(), value);
            }
            assert_eq!(saved.stored_formula_parts(cell(1, 0)), Some(("=A1", "%.0f", "10")));
            assert_eq!(saved.stored_formula_parts(cell(1, 1)), Some(("=B1", "%.0f", "12")));
        }
    }
}

/// A table set as Hangul's own (`pageBreak="CELL"`, `repeatHeader="1"`, no title cell) takes a
/// rectangle fill on its page of a longer document, and keeps both settings.
#[cfg(test)]
#[test]
fn hanguls_table_settings_take_a_rectangle_fill_in_a_longer_document() {
    use ::rhwp::model::table::TablePageBreak;
    use crate::{BodyParagraph, CellTextRange, DocumentFormat, NewDocument, TextPosition};

    let mut source = EngineDocument::create(NewDocument::default()).unwrap();
    source.core.create_table_native(0, 0, 0, 2, 3).unwrap();
    let table = source.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
    let cell = |row, column| CellParagraph { table, row, column, paragraph: 0 };
    for (row, text) in [(0, "가"), (1, "나")] {
        source.replace_cell_text(CellTextRange { paragraph: cell(row, 0), bytes: 0..0 }, text).unwrap();
    }
    source.insert_page_break(TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 1 }, byte: 0 }).unwrap();
    let section = &mut source.core.document_mut().sections[0];
    section.raw_stream = None;
    let Control::Table(model) = &mut section.paragraphs[0].controls[table.control] else { unreachable!() };
    model.page_break = TablePageBreak::RowBreak;
    model.repeat_header = true;
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let mut document = EngineDocument::open(&source.encode(format).unwrap()).unwrap();
        assert_eq!(document.core.page_count(), 2, "{format:?}");
        assert_eq!(document.preview_table_copies(cell(0, 0), (1, 2)).unwrap(), ["가", "가", "나", "나"], "{format:?}");
        assert_eq!(document.fill_table_copies(cell(0, 0), (1, 2)), Ok(4), "{format:?}");
        let saved = EngineDocument::open(&document.encode(format).unwrap()).unwrap();
        assert_eq!(saved.cell_paragraph_text(cell(1, 2)).unwrap(), "나", "{format:?}");
        let model = body_table(&saved.core, table).unwrap();
        assert_eq!((model.page_break, model.repeat_header), (TablePageBreak::RowBreak, true), "{format:?}");
    }
}
