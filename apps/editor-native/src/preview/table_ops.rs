//! The table commands that work on rows, columns and cells, from a cell caret or a cell block, with
//! merged cells and tables inside cells. [`super::table_mouse`] has the ones done with the mouse.

use jueony_editor_native::table_ops::{CellStart, TableGrid, TableOp, TableOpOutcome, TableResize};

use super::*;

/// Hangul's step for a cell size changed with the arrow keys, 1 mm (HWPUNIT).
pub(super) const STEP: i32 = 283;

/// Where a table command works.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TableOpTarget {
    pub(super) path: CellTablePath,
    pub(super) first: CellStart,
    pub(super) last: CellStart,
    /// A cell block, not a caret in a cell.
    pub(crate) block: bool,
}

impl TableOpTarget {
    pub(crate) fn several(&self) -> bool {
        self.first != self.last
    }
}

/// Column letters and row number, as a 계산식 names a cell.
fn cell_name((row, column): CellStart) -> String {
    let (mut letters, mut rest) = (String::new(), u32::from(column) + 1);
    while rest > 0 {
        letters.insert(0, char::from(b'A' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    format!("{letters}{}", u32::from(row) + 1)
}

fn place((row, column): CellStart) -> CellCoordinate {
    CellCoordinate { row, column }
}

impl Preview {
    /// The cell block, the cell holding the caret or the chosen merged cell.
    pub(crate) fn table_op_target(&self) -> Option<TableOpTarget> {
        if let Some(cell) = self.chosen_merged_cell().filter(|_| !self.cell_view_active()) {
            let at = (cell.row, cell.column);
            return Some(TableOpTarget { path: CellTablePath::new(cell.table, &[]).ok()?, first: at, last: at, block: false });
        }
        let (path, location) = self.cell_view_location()?;
        let (first, last, block) = match location {
            CellViewLocation::Caret { cell, .. } => ((cell.row, cell.column), (cell.row, cell.column), false),
            CellViewLocation::Block { anchor, focus } => ((anchor.row, anchor.column), (focus.row, focus.column), true),
        };
        Some(TableOpTarget { path, first, last, block })
    }

    pub(crate) fn table_block_active(&self) -> bool {
        self.active_cell_view().is_some_and(|focus| matches!(focus.location, CellViewLocation::Block { .. }))
    }

    /// The block, for the commands that need one of several cells.
    fn table_block(&self) -> Result<TableOpTarget, DocumentError> {
        self.table_op_target().filter(|target| target.block).ok_or(DocumentError::Unsupported)
    }

    fn table_op_grid(&self, target: &TableOpTarget) -> Result<TableGrid, DocumentError> {
        self.editor.table_grid(self.version, &target.path)
    }

    /// Runs one command and leaves its cells chosen as they were: a block stays a block and a
    /// caret goes on in its cell.
    fn run_table_op(&mut self, target: &TableOpTarget, op: &TableOp) -> Result<TableOpOutcome, DocumentError> {
        let caret = match self.cell_view_location() {
            Some((_, CellViewLocation::Caret { paragraph, byte, .. })) => (paragraph, byte),
            _ => (0, 0),
        };
        let outcome = self.change_table(&target.path, op)?;
        if outcome.changed && !outcome.deleted {
            self.choose_table_cells(&target.path, target.block, (outcome.first, outcome.last), caret);
        }
        Ok(outcome)
    }

    pub(super) fn change_table(&mut self, path: &CellTablePath, op: &TableOp) -> Result<TableOpOutcome, DocumentError> {
        if !matches!(self.view_source(), Ok(_) | Err(FileError::NoFileBinding)) {
            return Err(DocumentError::StaleVersion);
        }
        let (version, outcome) = self.editor.apply_table_op(self.version, path, op)?;
        if version != self.version {
            self.cancel_pending_input();
            self.merged_cell = None;
            self.merge_start = None;
            self.box_selection = None;
            self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: path.root().anchor, byte: 0 } }));
        }
        Ok(outcome)
    }

    pub(super) fn choose_table_cells(
        &mut self, path: &CellTablePath, block: bool, (first, last): (CellStart, CellStart), (paragraph, byte): (u32, u32),
    ) {
        if block && self.set_cell_view(path.clone(), CellViewLocation::Block { anchor: place(first), focus: place(last) }).is_some() {
            return;
        }
        let cell = place(first);
        for (paragraph, byte) in [(paragraph, byte), (0, 0)] {
            if self.set_cell_view(path.clone(), CellViewLocation::Caret { cell, paragraph, byte }).is_some() {
                return;
            }
        }
        // A cell whose content takes no caret is chosen as a whole.
        self.set_cell_view(path.clone(), CellViewLocation::Block { anchor: cell, focus: cell });
    }

    /// 줄/칸 추가하기 for the block or the caret's cell.
    pub(crate) fn insert_table_strips(&mut self, rows: bool, after: bool, count: u16) -> Result<(), DocumentError> {
        let target = self.table_op_target().ok_or(DocumentError::Unsupported)?;
        self.run_table_op(&target, &TableOp::Insert { first: target.first, last: target.last, rows, after, count }).map(|_| ())
    }

    /// One row or column put in beside the caret's cell or the block, with a notice when it cannot.
    pub(super) fn insert_strip_or_say(&mut self, rows: bool, after: bool) {
        match self.insert_table_strips(rows, after, 1) {
            Ok(()) => self.show_notice(if rows { "표에 빈 행을 넣었습니다." } else { "표에 빈 열을 넣었습니다." }),
            Err(_) => self.show_notice(if rows { "현재 표에 행을 넣을 수 없습니다." } else { "현재 표에 열을 넣을 수 없습니다." }),
        }
    }

    /// 줄/칸 지우기: every row or column of the block goes. Hangul leaves a caret where they were.
    pub(crate) fn delete_table_strips(&mut self, rows: bool) -> Result<(), DocumentError> {
        let target = self.table_op_target().ok_or(DocumentError::Unsupported)?;
        let outcome = self.run_table_op(&target, &TableOp::Delete { first: target.first, last: target.last, rows })?;
        if !outcome.deleted && target.block {
            self.choose_table_cells(&target.path, false, (outcome.first, outcome.first), (0, 0));
        }
        Ok(())
    }

    /// 셀 내용 지우기 on the whole block as one edit.
    pub(crate) fn clear_table_block(&mut self) -> Result<bool, DocumentError> {
        let target = self.table_block()?;
        self.run_table_op(&target, &TableOp::Clear { first: target.first, last: target.last }).map(|outcome| outcome.changed)
    }

    /// Whether the block covers whole rows (`Some(true)`) or whole columns, which 셀 지우기 can
    /// take away with their cells.
    pub(crate) fn table_block_strips(&self) -> Option<bool> {
        let target = self.table_block().ok()?;
        let grid = self.table_op_grid(&target).ok()?;
        let ((top, left), (bottom, right)) = grid.block(target.first, target.last);
        if left == 0 && right + 1 == grid.columns {
            Some(true)
        } else {
            (top == 0 && bottom + 1 == grid.rows).then_some(false)
        }
    }

    pub(crate) fn split_table_cells(&mut self, split: crate::table_strip_dialog::Split) -> Result<(), DocumentError> {
        let target = self.table_op_target().ok_or(DocumentError::Unsupported)?;
        let crate::table_strip_dialog::Split { rows, columns, equal, merge } = split;
        self.run_table_op(&target, &TableOp::Split { first: target.first, last: target.last, rows, columns, equal, merge }).map(|_| ())
    }

    /// 셀 높이를 같게 (`rows`) and 셀 너비를 같게 for any block; false when they were.
    pub(crate) fn equalize_table_block(&mut self, rows: bool) -> Result<bool, DocumentError> {
        let target = self.table_block()?;
        self.run_table_op(&target, &TableOp::Equalize { first: target.first, last: target.last, rows }).map(|outcome| outcome.changed)
    }

    /// Ctrl, Alt or Shift with an arrow: the block's columns or rows one step larger (→, ↓) or
    /// smaller (←, ↑).
    pub(crate) fn resize_table_block(&mut self, dx: i32, dy: i32, way: TableResize) -> Result<bool, DocumentError> {
        let target = self.table_op_target().ok_or(DocumentError::Unsupported)?;
        let op = TableOp::Resize { first: target.first, last: target.last, rows: dy != 0, delta: (dx + dy).signum() * STEP, way };
        self.run_table_op(&target, &op).map(|outcome| outcome.changed)
    }

    /// 표 뒤집기 for the table of the caret, the block or 개체 선택, merged cells included.
    pub(crate) fn flip_whole_table(&mut self, flip: u8, margins: bool) -> Result<bool, DocumentError> {
        let op = TableOp::Flip { flip, margins };
        if let Some(target) = self.table_op_target() {
            let outcome = self.change_table(&target.path, &op)?;
            if outcome.changed {
                self.choose_table_cells(&target.path, false, ((0, 0), (0, 0)), (0, 0));
            }
            return Ok(outcome.changed);
        }
        let table = self.boxed_table().ok_or(DocumentError::Unsupported)?;
        let path = CellTablePath::new(table, &[]).map_err(|_| DocumentError::InvalidRange)?;
        let outcome = self.change_table(&path, &op)?;
        if outcome.changed {
            self.choose_table_again(table);
        }
        Ok(outcome.changed)
    }

    /// 블록 합계, 평균 or 곱 (Ctrl+Shift+S·A·P; `function` SUM, AVG or PRODUCT): the results go, as
    /// 계산식, in the block's empty last column or row, or in the empty cells just after the block.
    /// Returns how many.
    pub(crate) fn put_block_formulas(&mut self, function: &str) -> Result<usize, DocumentError> {
        let target = self.table_block()?;
        let grid = self.table_op_grid(&target)?;
        let ((top, left), (bottom, right)) = grid.block(target.first, target.last);
        let blank = |row: u16, column: u16| grid.cell(row, column).is_some_and(|cell| cell.blank);
        let empty = |rows: std::ops::RangeInclusive<u16>, columns: std::ops::RangeInclusive<u16>| {
            *rows.end() < grid.rows && *columns.end() < grid.columns
                && rows.into_iter().all(|row| columns.clone().all(|column| blank(row, column)))
        };
        let corner = grid.cell(top, left).ok_or(DocumentError::InvalidRange)?;
        let one_row = corner.row + corner.row_span > bottom;
        let one_column = corner.column + corner.column_span > right;
        let mut result_column = (!one_column && empty(top..=bottom, right..=right) && !empty(top..=bottom, left..=right - 1)).then_some(right);
        let mut result_row = (!one_row && empty(bottom..=bottom, left..=right) && !empty(top..=bottom - 1, left..=right)).then_some(bottom);
        if result_column.is_none() && result_row.is_none() {
            // Nothing empty inside: the cells right after the block, beside it for a single row.
            if !one_row && empty(bottom + 1..=bottom + 1, left..=right) {
                result_row = Some(bottom + 1);
            } else if empty(top..=bottom, right + 1..=right + 1) {
                result_column = Some(right + 1);
            } else if empty(bottom + 1..=bottom + 1, left..=right) {
                result_row = Some(bottom + 1);
            }
        }
        // A calculation right before the result is left out, unless it is all there is.
        let formula = |cells: Vec<CellStart>| -> Option<String> {
            let known = |cell: &CellStart| grid.cell(cell.0, cell.1);
            let keep = cells.iter().rposition(|cell| !known(cell).is_some_and(|found| found.formula)).map_or(cells.len(), |last| last + 1);
            let cells = &cells[..keep];
            cells.iter().any(|cell| known(cell).is_some_and(|found| !found.blank))
                .then(|| format!("={function}({}:{})", cell_name(cells[0]), cell_name(cells[cells.len() - 1])))
        };
        let mut wanted: Vec<(CellStart, Option<String>)> = Vec::new();
        if let Some(column) = result_column {
            let last = result_row.map_or(bottom, |row| row - 1);
            wanted.extend((top..=last).map(|row| ((row, column), formula((left..column).map(|column| (row, column)).collect()))));
        }
        if let Some(row) = result_row {
            let last = result_column.map_or(right, |column| column - 1);
            wanted.extend((left..=last).map(|column| ((row, column), formula((top..row).map(|row| (row, column)).collect()))));
            if let Some(column) = result_column {
                // Both were left empty: the corner adds up the results above it.
                wanted.push(((row, column), Some(format!("={function}({}:{})", cell_name((top, column)), cell_name((row - 1, column))))));
            }
        }
        let mut formulas: Vec<(CellStart, String)> = Vec::new();
        for (cell, text) in wanted {
            let start = grid.cell(cell.0, cell.1).map(|found| (found.row, found.column));
            if let (Some(start), Some(text)) = (start, text)
                && !formulas.iter().any(|(taken, _)| *taken == start)
            {
                formulas.push((start, text));
            }
        }
        if formulas.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        let count = formulas.len();
        let format = if function == "AVG" { "%.2f," } else { "%g," }.to_owned();
        self.change_table(&target.path, &TableOp::Formulas { formulas, format })?;
        self.choose_table_cells(&target.path, true, (target.first, target.last), (0, 0));
        Ok(count)
    }

    /// 표 자동 채우기 (A): the block's empty cells go on from its first ones, along its longer way
    /// and across when both are as long, as Hangul goes. Returns how many were filled.
    pub(crate) fn auto_fill_table_block(&mut self) -> Result<usize, DocumentError> {
        let target = self.table_block()?;
        let grid = self.table_op_grid(&target)?;
        let ((top, left), (bottom, right)) = grid.block(target.first, target.last);
        let down = bottom - top > right - left;
        let mut lines: Vec<Vec<(usize, String)>> = Vec::new();
        let mut seen: Vec<CellStart> = Vec::new();
        for line in if down { left..=right } else { top..=bottom } {
            let mut cells = Vec::new();
            for along in if down { top..=bottom } else { left..=right } {
                let (row, column) = if down { (along, line) } else { (line, along) };
                let Some(cell) = grid.cell(row, column).filter(|cell| !seen.contains(&(cell.row, cell.column))) else { continue };
                cells.push((seen.len(), cell.text.clone()));
                seen.push((cell.row, cell.column));
            }
            if !cells.is_empty() {
                lines.push(cells);
            }
        }
        let mut lists = crate::auto_fill::load_lists();
        lists.extend(crate::auto_fill::known_lists());
        let filled = crate::auto_fill::fill(&lines, &lists).ok_or(DocumentError::InvalidRange)?;
        // 반복 채우기 also takes the look of the cells it repeats.
        let like = if filled.iter().any(|(_, _, like)| like.is_some()) {
            filled.iter().map(|(cell, _, like)| seen[like.unwrap_or(*cell)]).collect()
        } else {
            Vec::new()
        };
        let count = filled.len();
        let texts = filled.into_iter().map(|(cell, text, _)| (seen[cell], text)).collect();
        self.change_table(&target.path, &TableOp::Texts { texts, like })?;
        self.choose_table_cells(&target.path, true, (target.first, target.last), (0, 0));
        Ok(count)
    }

    /// 자동 채우기 내용's 채우기 in a table: the items go down from the caret's cell, or through the
    /// block, as far as there are cells.
    pub(crate) fn fill_table_items(&mut self, items: &[String]) -> Result<usize, DocumentError> {
        let target = self.table_op_target().ok_or(DocumentError::Unsupported)?;
        let grid = self.table_op_grid(&target)?;
        let ((top, left), (bottom, right)) = grid.block(target.first, target.last);
        let places: Vec<CellStart> = if !target.several() {
            (top..grid.rows).map(|row| (row, left)).collect()
        } else if top == bottom {
            (left..=right).map(|column| (top, column)).collect()
        } else {
            (left..=right).flat_map(|column| (top..=bottom).map(move |row| (row, column))).collect()
        };
        let mut cells: Vec<CellStart> = Vec::new();
        for (row, column) in places {
            if let Some(start) = grid.cell(row, column).map(|cell| (cell.row, cell.column)).filter(|start| !cells.contains(start)) {
                cells.push(start);
            }
        }
        let texts: Vec<_> = cells.into_iter().zip(items.iter().cloned()).collect();
        let count = texts.len();
        self.change_table(&target.path, &TableOp::Texts { texts, like: Vec::new() })?;
        self.choose_table_cells(&target.path, target.block, (target.first, target.last), (0, 0));
        Ok(count)
    }

    /// The rows 정렬 can put in order in the block, each with its cells' texts.
    pub(crate) fn table_sort_rows(&self) -> Option<Vec<Vec<String>>> {
        let target = self.table_block().ok()?;
        self.editor.table_sort_rows(self.version, &target.path, target.first, target.last).ok().filter(|rows| rows.len() > 1)
    }

    pub(crate) fn sort_table_rows(&mut self, order: Vec<usize>) -> Result<bool, DocumentError> {
        let target = self.table_block()?;
        self.run_table_op(&target, &TableOp::Reorder { first: target.first, last: target.last, order }).map(|outcome| outcome.changed)
    }

    /// Where an arrow takes a cell block's moving end: past the whole cell it is in, so merged
    /// cells are crossed in one step.
    pub(super) fn step_block_focus(&self, path: &CellTablePath, focus: CellCoordinate, dx: i32, dy: i32) -> Option<CellCoordinate> {
        let grid = self.editor.table_grid(self.version, path).ok()?;
        let mut cell = grid.cell(focus.row, focus.column)?;
        let step = |at: u16, span: u16, by: i32| match by.signum() {
            1 => at.checked_add(span),
            -1 => at.checked_sub(1),
            _ => Some(at),
        };
        // One cell at a time, so a merged cell counts as one.
        for turn in 0..dx.abs().max(dy.abs()) {
            let by = |distance: i32| if turn < distance.abs() { distance.signum() } else { 0 };
            cell = grid.cell(step(cell.row, cell.row_span, by(dy))?, step(cell.column, cell.column_span, by(dx))?)?;
        }
        Some(CellCoordinate { row: cell.row, column: cell.column })
    }

    /// 칸 전체 블록 (F7) and 줄 전체 블록 (F8): from the table's first row or column to its last, on
    /// whatever page they are, with the shown page staying. `None` when the table cannot be read.
    pub(super) fn extend_block_over_table(&mut self, whole_column: bool) -> Option<bool> {
        let target = self.table_block().ok()?;
        let grid = self.table_op_grid(&target).ok()?;
        let ((top, left), (bottom, right)) = grid.block(target.first, target.last);
        let (first, last) = if whole_column { ((0, left), (grid.rows - 1, right)) } else { ((top, 0), (bottom, grid.columns - 1)) };
        let start = |(row, column): CellStart| grid.cell(row, column).map(|cell| CellCoordinate { row: cell.row, column: cell.column });
        let location = CellViewLocation::Block { anchor: start(first)?, focus: start(last)? };
        if self.cell_view_location().is_some_and(|(_, current)| current == location) {
            return Some(false);
        }
        let page = self.page()?.index;
        let shown: Vec<_> = self.page_table_cells()?.iter().filter(|cell| cell.table == target.path)
            .filter(|cell| (first.0..=last.0).contains(&cell.row) && (first.1..=last.1).contains(&cell.column))
            .map(|cell| cell.bounds).collect();
        if shown.is_empty() {
            return Some(self.set_cell_view(target.path, location).is_some());
        }
        Some(self.publish_cell_view(CellViewFocus {
            version: self.version, path: target.path, location, text_anchor: None, page, caret: None, block: shown, input_field: None,
        }).is_some())
    }

    // 블록 합계 and 블록 평균 for text.

    /// The selected body text, across paragraphs too, and where it ends.
    pub(crate) fn selected_text_to_add_up(&self) -> Option<(String, TextPosition)> {
        if self.cell_focus.is_some() || self.cell_view_active() {
            return None;
        }
        if self.has_body_span() {
            let span = self.selection.span(self.caret).ok().flatten()?;
            let text = self.editor.body_span_plain_text(self.version, span.start, span.end).ok()?;
            return Some((text.to_string(), span.end));
        }
        let bytes = self.selected_bytes().ok()??;
        let text = self.editor.paragraph(self.version, self.caret.paragraph).ok()?.get(bytes.clone())?.to_owned();
        Some((text, TextPosition { paragraph: self.caret.paragraph, byte: bytes.end }))
    }

    /// 블록 계산 결과's 넣기: the result goes in right after the selection.
    pub(crate) fn put_after_selection(&mut self, at: TextPosition, text: &str) -> Result<(), DocumentError> {
        let range = TextRange { paragraph: at.paragraph, bytes: at.byte..at.byte };
        let version = self.editor.replace_text(ReplaceText { version: self.version, range, replacement: text })?;
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version, caret: TextPosition { paragraph: at.paragraph, byte: at.byte + text.len() } }));
        Ok(())
    }

    /// 자동 채우기 내용's 채우기 in the body: the items as lines at the caret.
    pub(crate) fn put_body_lines(&mut self, items: &[String]) {
        struct Lines(String);
        impl TextClipboard for Lines {
            fn read(&mut self) -> Result<Option<String>, ClipboardError> {
                Ok(Some(self.0.clone()))
            }
            fn write(&mut self, _: &str) -> Result<(), ClipboardError> {
                Err(ClipboardError::UnsupportedTarget)
            }
        }
        self.clipboard(ClipboardCommand::Paste, &mut Lines(items.join("\r\n")));
    }
}
