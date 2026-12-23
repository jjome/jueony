//! The commands that change a table's rows, columns and cells, for a body table or one inside a
//! cell, with or without merged cells: 줄/칸 추가하기·지우기, 셀 지우기·나누기, 셀 높이·너비를 같게,
//! 크기 조절 by keys and by dragging a border, 표 그리기·지우개, 표 뒤집기, 정렬, 표 자동 채우기 and
//! 블록 계산식. Each is one edit of the model, through [`super::table_shape`].
use ::rhwp::model::control::{Control, FieldType};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::style::{BorderFill, BorderLine, BorderLineType};
use ::rhwp::model::table::{Cell, Table, TablePageBreak};

use super::table_shape::{is_blank, store_common, turn_margins, Shape, X, Y};
use super::{EngineDocument, TableFlip};
use crate::{BodyParagraph, CellParagraph, CellTextPosition, EditDocumentError, NestedTableOwner, PageLength, TableAddress, TextPosition};

/// A cell's first row and column.
pub type CellStart = (u16, u16);

/// Which lines move with a changed size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableResize {
    /// The whole row or column, and the table with it (Ctrl).
    Table,
    /// The whole row or column against its neighbour; the table keeps its size (Alt, and a
    /// column border dragged without a key).
    Neighbour,
    /// Only the chosen cells against theirs (Shift).
    Cells,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableOp {
    /// 줄/칸 추가하기: `count` rows or columns before or after the block.
    Insert { first: CellStart, last: CellStart, rows: bool, after: bool, count: u16 },
    /// 줄/칸 지우기: every row or column the block runs through.
    Delete { first: CellStart, last: CellStart, rows: bool },
    /// 셀 내용 지우기.
    Clear { first: CellStart, last: CellStart },
    /// 셀 나누기, with 줄 높이를 같게 나누기 and 셀을 합친 후 나누기.
    Split { first: CellStart, last: CellStart, rows: u16, columns: u16, equal: bool, merge: bool },
    /// 셀 높이를 같게 (`rows`) or 셀 너비를 같게.
    Equalize { first: CellStart, last: CellStart, rows: bool },
    /// 표 뒤집기, with 여백 뒤집기.
    Flip { flip: TableFlip, margins: bool },
    /// The block's rows or columns one step larger or smaller.
    Resize { first: CellStart, last: CellStart, rows: bool, delta: i32, way: TableResize },
    /// A cell's border dragged by `delta`: `side` is 0 left, 1 right, 2 top or 3 bottom.
    Drag { cell: CellStart, side: u8, delta: i32, way: TableResize },
    /// 표 그리기: a row line (`rows`) or column line across cells, each with how far inside it.
    DrawLine { rows: bool, cells: Vec<(CellStart, i32)> },
    /// 표 그리기 from corner to corner of a cell; `down` runs from the top left.
    DrawDiagonal { cell: CellStart, down: bool },
    /// 표 지우개 over cell borders (`side` as in `Drag`).
    Erase { edges: Vec<(CellStart, u8)> },
    /// 정렬: the block's row `order[n]` comes to place n.
    Reorder { first: CellStart, last: CellStart, order: Vec<usize> },
    /// 표 자동 채우기: each cell takes a text, with the look of its own or the given model cell.
    Texts { texts: Vec<(CellStart, String)>, like: Vec<CellStart> },
    /// 블록 합계·평균·곱: calculation fields in empty cells of a body table.
    Formulas { formulas: Vec<(CellStart, String)>, format: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableOpOutcome {
    pub changed: bool,
    /// The command took every row or column, and the table with them.
    pub deleted: bool,
    /// The cells to keep chosen.
    pub first: CellStart,
    pub last: CellStart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableGridCell {
    pub row: u16,
    pub column: u16,
    pub row_span: u16,
    pub column_span: u16,
    /// HWPUNIT; the height is the one shown on the page where that is known.
    pub width: u32,
    pub height: u32,
    /// The cell's paragraphs, with a line break between them.
    pub text: String,
    /// Holds nothing at all, or a calculation field.
    pub blank: bool,
    pub formula: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableGrid {
    pub rows: u16,
    pub columns: u16,
    pub cells: Vec<TableGridCell>,
    /// 크기 고정 or 개체 보호하기 is on.
    pub fixed: bool,
}

fn cell_text(cell: &Cell) -> String {
    cell.paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect::<Vec<_>>().join("\n")
}

fn has_formula(cell: &Cell) -> bool {
    cell.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
        .any(|control| matches!(control, Control::Field(field) if field.field_type == FieldType::Formula))
}

/// An empty paragraph like the first one of `cell`.
fn blank_paragraph(cell: &Cell) -> Paragraph {
    Cell::new_from_template(0, 0, cell.width, cell.height, cell).paragraphs.pop().unwrap_or_else(Paragraph::new_empty)
}

/// The one height every cell of a table without merged cells stores, when its frame is taller
/// than those rows: the rows are drawn to fit their text.
fn fitted_height(table: &Table) -> Option<u32> {
    let height = table.cells.first()?.height;
    (height > 0
        && table.cells.iter().all(|cell| (cell.row_span, cell.col_span) == (1, 1) && cell.height == height)
        && u64::from(table.common.height) > u64::from(height) * u64::from(table.row_count))
        .then_some(height)
}

/// The narrowest Hangul draws a cell: its left and right margins and 1 mm.
fn least_width(table: &Table, cell: &Cell) -> u32 {
    let padding = if cell.apply_inner_margin { cell.padding } else { table.padding };
    (i32::from(padding.left.max(0)) + i32::from(padding.right.max(0)) + 283) as u32
}

/// For a table without merged cells turned 줄/칸 into `next`: the widths of its new columns (the
/// old rows' stored heights) and the heights of its new rows (the old columns' drawn widths).
fn turned_sizes(table: &Table, next: &Table) -> Option<(Vec<u32>, Vec<u32>)> {
    let plain = |table: &Table| table.cells.iter().all(|cell| (cell.row_span, cell.col_span) == (1, 1));
    if !plain(table) || !plain(next) || next.row_count != table.col_count || next.col_count != table.row_count {
        return None;
    }
    let mut widths = vec![0_u32; usize::from(table.row_count)];
    let mut heights = vec![0_u32; usize::from(table.col_count)];
    for cell in &table.cells {
        let row = widths.get_mut(usize::from(cell.row))?;
        *row = (*row).max(cell.height);
        let column = heights.get_mut(usize::from(cell.col))?;
        *column = (*column).max(cell.width.max(least_width(table, cell)));
    }
    (widths.iter().chain(&heights).all(|size| *size > 0)).then_some((widths, heights))
}

/// The border list entry equal to `wanted`, or a new one after those in `made`.
fn border_id(fills: &[BorderFill], made: &mut Vec<BorderFill>, mut wanted: BorderFill) -> Option<u16> {
    wanted.raw_data = None;
    let same = fills.iter().chain(made.iter()).position(|fill| {
        let mut fill = fill.clone();
        fill.raw_data = None;
        fill == wanted
    });
    let index = same.unwrap_or_else(|| {
        made.push(wanted);
        fills.len() + made.len() - 1
    });
    u16::try_from(index + 1).ok().filter(|&id| id < u16::MAX)
}

impl EngineDocument {
    fn measured_shape(&self, section: usize, table: &Table) -> Option<Shape> {
        Shape::read(table, self.core.measure_table_rows_native(section, table).as_deref())
    }

    pub(crate) fn table_grid(&self, root: TableAddress, owners: &[NestedTableOwner]) -> Option<TableGrid> {
        let table = self.view_table(root, owners)?;
        let shape = self.measured_shape(root.anchor.section, table)?;
        let cells = shape.pieces.iter().map(|piece| TableGridCell {
            row: piece.cell.row, column: piece.cell.col,
            row_span: piece.cell.row_span.max(1), column_span: piece.cell.col_span.max(1),
            width: piece.area.side(X) as u32, height: piece.area.side(Y) as u32,
            text: cell_text(&piece.cell), blank: is_blank(&piece.cell), formula: has_formula(&piece.cell),
        }).collect();
        Some(TableGrid { rows: table.row_count, columns: table.col_count, cells, fixed: table.common.size_protect || table.common.locked })
    }

    /// The texts 정렬 compares: for each row it can move in the block, its cells from left to right.
    pub(crate) fn table_sort_rows(
        &self, root: TableAddress, owners: &[NestedTableOwner], first: CellStart, last: CellStart,
    ) -> Option<Vec<Vec<String>>> {
        let shape = Shape::read(self.view_table(root, owners)?, None)?;
        let area = shape.region(first, last)?;
        Some(shape.bands(&area).into_iter().map(|band| {
            shape.band_cells(&area, band).into_iter().map(|index| cell_text(&shape.pieces[index].cell)).collect()
        }).collect())
    }

    pub(crate) fn apply_table_op(
        &mut self, root: TableAddress, owners: &[NestedTableOwner], op: &TableOp,
    ) -> Result<TableOpOutcome, EditDocumentError> {
        use EditDocumentError::{InvalidRange, UnsupportedContent};
        if let TableOp::Formulas { formulas, format } = op {
            return self.put_block_formulas(root, owners, formulas, format);
        }
        let section = root.anchor.section;
        let (mut path, control) = self.view_path(root, owners).ok_or(InvalidRange)?;
        path.push((control, 0, 0));
        let table = self.view_table(root, owners).ok_or(InvalidRange)?;
        let sizes = matches!(op, TableOp::Resize { .. } | TableOp::Drag { .. } | TableOp::Equalize { .. } | TableOp::Flip { .. });
        if table.common.locked || (sizes && table.common.size_protect) {
            return Err(UnsupportedContent);
        }
        let mut shape = self.measured_shape(section, table).ok_or(UnsupportedContent)?;
        let fills = &self.core.document().doc_info.border_fills;
        let mut made = Vec::new();
        let mut padding = table.padding;
        let axis = |rows: bool| if rows { Y } else { X };
        let here = |changed: bool, first: CellStart, last: CellStart| TableOpOutcome { changed, deleted: false, first, last };
        let changed = match op {
            TableOp::Insert { first, last, rows, after, count } => {
                let area = shape.region(*first, *last).ok_or(InvalidRange)?;
                if *count == 0 || !shape.insert(area, axis(*rows), *after, *count) {
                    return Err(InvalidRange);
                }
                true
            }
            TableOp::Delete { first, last, rows } => {
                let area = shape.region(*first, *last).ok_or(InvalidRange)?;
                shape.delete(area, axis(*rows));
                if shape.pieces.is_empty() {
                    self.remove_whole_table(root, &path)?;
                    return Ok(TableOpOutcome { changed: true, deleted: true, first: (0, 0), last: (0, 0) });
                }
                true
            }
            TableOp::Clear { first, last } => {
                let area = shape.region(*first, *last).ok_or(InvalidRange)?;
                let mut changed = false;
                for index in shape.inside(&area) {
                    let piece = &mut shape.pieces[index];
                    if !is_blank(&piece.cell) {
                        piece.cell.paragraphs = vec![blank_paragraph(&piece.cell)];
                        piece.touched = true;
                        changed = true;
                    }
                }
                shape.chosen = Some(area);
                changed
            }
            TableOp::Split { first, last, rows, columns, equal, merge } => {
                let area = shape.region(*first, *last).ok_or(InvalidRange)?;
                if !shape.split(area, *rows, *columns, *equal, *merge) {
                    return Err(InvalidRange);
                }
                true
            }
            TableOp::Equalize { first, last, rows } => {
                let area = shape.region(*first, *last).ok_or(InvalidRange)?;
                shape.equalize(area, axis(*rows))
            }
            TableOp::Flip { flip, margins } => {
                let (turn, mirror_rows, mirror_columns) = flip.steps();
                shape.flip(turn, mirror_rows, mirror_columns, *margins);
                if *margins {
                    turn_margins(&mut padding, turn, mirror_rows, mirror_columns);
                }
                for piece in &mut shape.pieces {
                    // The cell's own lines turn with it.
                    let Some(fill) = piece.cell.border_fill_id.checked_sub(1).and_then(|id| fills.get(usize::from(id))) else { continue };
                    let mut turned = fill.clone();
                    if turn {
                        turned.borders = [fill.borders[2], fill.borders[3], fill.borders[0], fill.borders[1]];
                    }
                    if mirror_rows {
                        turned.borders.swap(2, 3);
                    }
                    if mirror_columns {
                        turned.borders.swap(0, 1);
                    }
                    turned.attr = turned_diagonals(fill.attr, turn, mirror_rows, mirror_columns);
                    if turned != *fill {
                        piece.cell.border_fill_id = border_id(fills, &mut made, turned).ok_or(UnsupportedContent)?;
                    }
                }
                true
            }
            TableOp::Resize { first, last, rows, delta, way } => {
                let area = shape.region(*first, *last).ok_or(InvalidRange)?;
                let delta = i64::from(*delta);
                match way {
                    TableResize::Table => shape.grow(area, axis(*rows), delta),
                    TableResize::Neighbour => shape.share(area, axis(*rows), delta, false),
                    TableResize::Cells => shape.share(area, axis(*rows), delta, true),
                }
            }
            TableOp::Drag { cell, side, delta, way } => {
                if *side > 3 || shape.at_origin(*cell).is_none() {
                    return Err(InvalidRange);
                }
                shape.drag(*cell, axis(*side >= 2), side % 2 == 1, i64::from(*delta), *way == TableResize::Table, *way == TableResize::Cells)
            }
            TableOp::DrawLine { rows, cells } => {
                let cells: Vec<_> = cells.iter().map(|(cell, offset)| (*cell, i64::from(*offset))).collect();
                shape.draw_line(axis(*rows), &cells)
            }
            TableOp::DrawDiagonal { cell, down } => {
                let index = shape.at_origin(*cell).ok_or(InvalidRange)?;
                let piece = &mut shape.pieces[index];
                let fill = piece.cell.border_fill_id.checked_sub(1).and_then(|id| fills.get(usize::from(id))).ok_or(UnsupportedContent)?;
                let mut lined = fill.clone();
                lined.attr |= if *down { 0b010 << 5 } else { 0b010 << 2 };
                if lined.diagonal.diagonal_type == 0 {
                    lined.diagonal.diagonal_type = 1;
                }
                let changed = lined != *fill;
                if changed {
                    piece.cell.border_fill_id = border_id(fills, &mut made, lined).ok_or(UnsupportedContent)?;
                }
                shape.chosen = Some(shape.pieces[index].area);
                changed
            }
            TableOp::Erase { edges } => {
                let (mut changed, bare) = shape.erase(edges);
                for (index, side) in bare {
                    let piece = &mut shape.pieces[index];
                    let id = usize::from(piece.cell.border_fill_id);
                    let Some(fill) = id.checked_sub(1).and_then(|id| fills.get(id).or_else(|| made.get(id - fills.len()))) else { continue };
                    let mut open = fill.clone();
                    open.borders[usize::from(side)] = BorderLine { line_type: BorderLineType::None, width: 0, color: 0 };
                    if open != *fill {
                        piece.cell.border_fill_id = border_id(fills, &mut made, open).ok_or(UnsupportedContent)?;
                        changed = true;
                    }
                }
                changed
            }
            TableOp::Reorder { first, last, order } => {
                let area = shape.region(*first, *last).ok_or(InvalidRange)?;
                if order.iter().enumerate().all(|(place, from)| place == *from) {
                    return Ok(here(false, *first, *last));
                }
                if !shape.reorder(area, order) {
                    return Err(UnsupportedContent);
                }
                true
            }
            TableOp::Texts { texts, like } => {
                let mut changed = false;
                for (place, (cell, text)) in texts.iter().enumerate() {
                    let index = shape.at_origin(*cell).ok_or(InvalidRange)?;
                    // 반복 채우기 gives the cells the look of the ones it repeats.
                    let model = match place.checked_rem(like.len()) {
                        Some(turn) => Some(shape.pieces[shape.at_origin(like[turn]).ok_or(InvalidRange)?].cell.clone()),
                        None => None,
                    };
                    let piece = &mut shape.pieces[index];
                    if cell_text(&piece.cell) == *text && model.is_none() {
                        continue;
                    }
                    let blank = blank_paragraph(model.as_ref().unwrap_or(&piece.cell));
                    piece.cell.paragraphs = text.split('\n').map(|line| {
                        let mut paragraph = blank.clone();
                        if !line.is_empty() {
                            paragraph.insert_text_at(0, line);
                            paragraph.has_para_text = true;
                        }
                        paragraph
                    }).collect();
                    if let Some(model) = model {
                        piece.cell.border_fill_id = model.border_fill_id;
                        piece.cell.vertical_align = model.vertical_align;
                        piece.cell.apply_inner_margin = model.apply_inner_margin;
                        piece.cell.padding = model.padding;
                    }
                    piece.touched = true;
                    changed = true;
                }
                changed
            }
            TableOp::Formulas { .. } => return Err(InvalidRange),
        };
        if !changed {
            let (first, last) = shape.chosen_cells().unwrap_or(((0, 0), (0, 0)));
            return Ok(here(false, first, last));
        }
        let (mut next, reflow) = shape.write(table).ok_or(UnsupportedContent)?;
        next.padding = padding;
        // Hangul 2024 (12-22) turns the table's own diagonals over with it, lines or not: the
        // lower-corner bits of its border/fill turn as a cell's diagonals do (줄 기준 뒤집기 and
        // 180도 set both, 줄/칸 뒤집기 the ／ one, 칸 기준 neither).
        if let TableOp::Flip { flip, .. } = op {
            let (turn, mirror_rows, mirror_columns) = flip.steps();
            let own = next.border_fill_id.checked_sub(1).and_then(|id| fills.get(usize::from(id)));
            if let Some(fill) = own {
                let (mut slash, mut back) = (fill.attr & (1 << 11) != 0, fill.attr & (1 << 12) != 0);
                if turn {
                    slash = !slash;
                }
                if mirror_rows {
                    (slash, back) = (!back, !slash);
                }
                if mirror_columns {
                    (slash, back) = (back, slash);
                }
                let mut turned = fill.clone();
                turned.attr = (fill.attr & !((1 << 11) | (1 << 12))) | u16::from(slash) << 11 | u16::from(back) << 12;
                if turned != *fill {
                    next.border_fill_id = border_id(fills, &mut made, turned).ok_or(UnsupportedContent)?;
                }
            }
        }
        // A table whose rows fit their text stores one small height in every cell and keeps the
        // rows in its frame. Hangul 2024 (12-22) keeps that height when it puts in or takes out
        // rows and columns or turns the table over, so the new cells take it too, as long as the
        // rows measure the same.
        let turned = matches!(op, TableOp::Flip { flip, .. } if flip.steps().0);
        if matches!(op, TableOp::Insert { .. } | TableOp::Delete { .. } | TableOp::Flip { .. }) && !turned {
            if let Some(height) = fitted_height(table).filter(|_| next.cells.iter().all(|cell| (cell.row_span, cell.col_span) == (1, 1))) {
                let mut kept = next.clone();
                kept.cells.iter_mut().for_each(|cell| cell.height = height);
                let drawn = self.core.measure_table_rows_native(section, &next);
                if drawn.is_some() && self.core.measure_table_rows_native(section, &kept) == drawn {
                    next = kept;
                }
            }
        }
        // 셀 나누기 on one cell of such a table, as Hangul 2024 stores it (12-23): every other cell keeps
        // the small height; the pieces keep it too when only columns were made, and when rows were
        // made the first row of pieces takes the height the row was drawn at and the rows below 0.
        // 셀을 합친 후 나누기 (12-23) stores the same: the first row of pieces takes the height the
        // joined text needs and the rows below 0, whatever the rows measured before.
        if let TableOp::Split { first, last, rows, merge, .. } = op {
            let pieces = shape.chosen_cells();
            let drawn = self.core.measure_table_rows_native(section, table);
            let joined = *merge && first != last;
            if let (true, Some(height), Some(((top, left), (bottom, right))), Some(mut drawn)) = (first == last || joined || *rows == 1, fitted_height(table), pieces, drawn) {
                if joined {
                    let mut bare = next.clone();
                    for cell in &mut bare.cells {
                        cell.height = if (top..=bottom).contains(&cell.row) && (left..=right).contains(&cell.col) { 0 } else { height };
                    }
                    if let Some(rows) = self.core.measure_table_rows_native(section, &bare) {
                        drawn = rows;
                    }
                }
                let mut kept = next.clone();
                for cell in &mut kept.cells {
                    let piece = (top..=bottom).contains(&cell.row) && (left..=right).contains(&cell.col);
                    cell.height = match (piece, *rows > 1) {
                        (true, true) if cell.row == top => drawn.get(usize::from(top)).copied().unwrap_or(height),
                        (true, true) => 0,
                        _ => height,
                    };
                }
                let measured = self.core.measure_table_rows_native(section, &next);
                if joined || measured.is_some() && self.core.measure_table_rows_native(section, &kept) == measured {
                    next = kept;
                    // The frame of a table whose cells were joined holds what is drawn.
                    if let Some(rows) = self.core.measure_table_rows_native(section, &next).filter(|_| joined) {
                        // A piece over several rows that needs more than they give makes the table taller.
                        let mut over = 0;
                        for index in 0..next.cells.len() {
                            let cell = &next.cells[index];
                            let (row, span) = (usize::from(cell.row), usize::from(cell.row_span));
                            let piece = (top..=bottom).contains(&cell.row) && (left..=right).contains(&cell.col);
                            if !piece || span < 2 {
                                continue;
                            }
                            let mut alone = next.clone();
                            alone.cells[index].row_span = 1;
                            alone.cells[index].height = 0;
                            let needed = self.core.measure_table_rows_native(section, &alone).and_then(|rows| rows.get(row).copied()).unwrap_or(0);
                            let given: u32 = rows.iter().skip(row).take(span).sum();
                            over = over.max(needed.saturating_sub(given));
                        }
                        next.common.height = rows.iter().sum::<u32>() + over;
                        store_common(&mut next);
                    }
                }
            }
        }
        // Hangul 2024 (12-22) turns a table's sizes with it: 줄/칸 뒤집기 and the 90도 turns give
        // the new columns the stored heights of the old rows and the new rows the drawn widths of
        // the old columns, then mirror them as the cells are, and the frame holds what is drawn.
        if let TableOp::Flip { flip, .. } = op {
            let (turn, mirror_rows, mirror_columns) = flip.steps();
            if turn {
                if let Some((mut widths, mut heights)) = turned_sizes(table, &next) {
                    if mirror_rows { heights.reverse(); }
                    if mirror_columns { widths.reverse(); }
                    for cell in &mut next.cells {
                        cell.width = widths[usize::from(cell.col)];
                        cell.height = heights[usize::from(cell.row)];
                    }
                    let drawn: u32 = (0..widths.len()).map(|column| {
                        next.cells.iter().filter(|cell| usize::from(cell.col) == column)
                            .map(|cell| cell.width.max(least_width(&next, cell))).max().unwrap_or(0)
                    }).sum();
                    next.common.width = drawn;
                    next.common.height = heights.iter().sum();
                    store_common(&mut next);
                }
            }
        }
        // In a vertical section the table hangs from its right side: what its left side moves by
        // says nothing, and its top side moves it down the column (Hangul 2024, 12-21).
        if owners.is_empty() && !next.common.treat_as_char && self.core.document().sections[section].section_def.page_def.writing != 0 {
            let down = (next.common.vertical_offset as i32).saturating_sub(table.common.vertical_offset as i32);
            next.common.horizontal_offset = (table.common.horizontal_offset as i32).saturating_add(down) as u32;
            next.common.vertical_offset = table.common.vertical_offset;
            store_common(&mut next);
        }
        let (first, last) = shape.chosen_cells().unwrap_or(((0, 0), (0, 0)));
        let splits = owners.is_empty() && next.page_break != TablePageBreak::None && !next.common.treat_as_char;
        self.atomic_edit(|core| {
            core.replace_table_model_native(section, root.anchor.paragraph, &path, next, &reflow, made)
                .map_err(|_| EditDocumentError::EditFailed)?;
            if splits {
                // A table over pages stores the height of its rows on the first page, as Hangul does.
                let _ = super::text_to_table::fit_split_table_height(core, root);
            }
            Ok(())
        })?;
        Ok(here(true, first, last))
    }

    fn remove_whole_table(&mut self, root: TableAddress, path: &[(usize, usize, usize)]) -> Result<(), EditDocumentError> {
        let (section, paragraph) = (root.anchor.section, root.anchor.paragraph);
        let Some((&(control, _, _), outer)) = path.split_last() else { return Err(EditDocumentError::InvalidRange) };
        let steps: Vec<_> = outer.iter().map(|&(control, cell, paragraph)| {
            serde_json::json!({ "controlIndex": control, "cellIndex": cell, "cellParaIndex": paragraph })
        }).collect();
        self.atomic_edit(|core| {
            if steps.is_empty() {
                core.delete_table_control_native(section, paragraph, control)
            } else {
                core.delete_cell_table_control_by_path_native(section, paragraph, &serde_json::Value::Array(steps).to_string(), control)
            }.map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        })
    }

    fn put_block_formulas(
        &mut self, root: TableAddress, owners: &[NestedTableOwner], formulas: &[(CellStart, String)], format: &str,
    ) -> Result<TableOpOutcome, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let (Some(first), Some(last)) = (formulas.first(), formulas.last()) else { return Err(InvalidRange) };
        if !owners.is_empty() {
            return Err(UnsupportedContent);
        }
        let outcome = TableOpOutcome { changed: true, deleted: false, first: first.0, last: last.0 };
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = formulas.iter().try_for_each(|((row, column), formula)| {
            let paragraph = CellParagraph { table: root, row: *row, column: *column, paragraph: 0 };
            self.set_cell_formula(CellTextPosition { paragraph, byte: 0 }, formula, format).map(|_| ())
        });
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result.map(|()| outcome)
    }

    /// 표 그리기 outside a table: a table of one cell, `size` large and `offset` from the paper's
    /// left and top edges, anchored to the paragraph `at`.
    pub(crate) fn insert_drawn_table(
        &mut self, at: BodyParagraph, offset: (i32, i32), size: (PageLength, PageLength),
    ) -> Result<TableAddress, EditDocumentError> {
        use EditDocumentError::{EditFailed, RecoveryFailed, UnsupportedContent};
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| {
            let layout = crate::TableCreationLayout { height: Some(size.1), ..Default::default() };
            let made = self.insert_table_with_layout(TextPosition { paragraph: at, byte: 0 }, 1, 1, size.0, layout).map_err(|error| match error {
                crate::TableCreationError::Edit(error) => error,
                _ => UnsupportedContent,
            })?.table;
            let place = serde_json::json!({
                "horzRelTo": "Paper", "horzAlign": "Left", "horzOffset": offset.0.max(0),
                "vertRelTo": "Paper", "vertAlign": "Top", "vertOffset": offset.1.max(0),
            }).to_string();
            self.atomic_edit(|core| {
                core.set_table_properties_native(made.anchor.section, made.anchor.paragraph, made.control, &place).map(|_| ()).map_err(|_| EditFailed)
            })?;
            Ok(made)
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

/// The diagonals in a border/fill's `attr` after its cell is turned about ＼ and then mirrored. A
/// fan keeps reaching the sides it reached.
fn turned_diagonals(attr: u16, turn: bool, mirror_rows: bool, mirror_columns: bool) -> u16 {
    const CENTRE_LINE: u16 = 1 << 13;
    if attr & CENTRE_LINE != 0 {
        return attr;
    }
    // The lines (below, middle, beside), whether bent and whether from the lower corner. Jueony
    // used to write a bent ＼ in bit 10.
    let mut slash = ((attr >> 2) & 7, attr & (1 << 8) != 0, attr & (1 << 11) != 0);
    let mut back = ((attr >> 5) & 7, attr & (0b11 << 9) != 0, attr & (1 << 12) != 0);
    if turn {
        for line in [&mut slash, &mut back] {
            line.0 = (line.0 & 0b010) | (line.0 & 1) << 2 | line.0 >> 2;
        }
        slash.2 = !slash.2;
    }
    if mirror_rows {
        std::mem::swap(&mut slash, &mut back);
        (slash.2, back.2) = (!slash.2, !back.2);
    }
    if mirror_columns {
        std::mem::swap(&mut slash, &mut back);
    }
    let bits = |(lines, bent, lower): (u16, bool, bool), shape: u16, bent_bit: u16, lower_bit: u16| {
        // Only a fan has a corner of its own.
        lines << shape | u16::from(bent) << bent_bit | u16::from(lower && lines & 0b101 != 0) << lower_bit
    };
    (attr & !0x1FFC) | bits(slash, 2, 8, 11) | bits(back, 5, 9, 12)
}

#[cfg(test)]
mod diagonal_tests {
    use super::turned_diagonals;

    #[test]
    fn fans_turn_with_their_cell() {
        // ＼ from the upper left to the cells below.
        let below = 0b011 << 5;
        assert_eq!(turned_diagonals(below, true, false, false), 0b110 << 5);
        assert_eq!(turned_diagonals(below, false, false, true), 0b011 << 2);
        assert_eq!(turned_diagonals(below, false, true, false), 0b011 << 2 | 1 << 11);
        assert_eq!(turned_diagonals(below, false, true, true), 0b011 << 5 | 1 << 12);
        // Plain and bent ones only change sides.
        assert_eq!(turned_diagonals(0b010 << 5 | 1 << 9, false, true, false), 0b010 << 2 | 1 << 8);
        assert_eq!(turned_diagonals(0b010 << 2, true, false, false), 0b010 << 2);
        let centre = 1 << 13 | 3 << 8;
        assert_eq!(turned_diagonals(centre, true, true, false), centre);
    }
}
