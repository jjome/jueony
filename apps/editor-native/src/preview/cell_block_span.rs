//! 최상위 표 F5 셀 블록의 병합·나누기와 칸·줄 전체 블록 (N021 2차).
//!
//! 한글은 셀 블록에서 M으로 병합하고 S로 나누며 F7·F8로 칸·줄 전체를 블록으로 잡는다.
//! 기존 최상위 표 병합은 병합 시작 셀 지정과 셀 캐럿이 필요했다. 여기서는 같은 엔진
//! `TableSpanEdit`을 블록 범위에서 만든다. 블록 범위는 표시 중인 쪽의 셀 영역에서만 잡는다.

use super::*;

impl Preview {
    /// 최상위 표 F5 블록에서 만든 병합·나누기 요청. 중첩 표와 셀 캐럿은 다른 경로가 맡는다.
    pub(super) fn direct_block_span_request(&self, split: bool) -> Option<(CellTablePath, TableSpanEdit)> {
        let focus = self.active_cell_view()?;
        if !focus.path.owners().is_empty() {
            return None;
        }
        let CellViewLocation::Block { anchor, focus: end } = focus.location else { return None };
        let edit = if split {
            if anchor != end {
                return None;
            }
            TableSpanEdit::Split { cell: (anchor.row, anchor.column) }
        } else {
            if anchor == end {
                return None;
            }
            TableSpanEdit::Merge {
                start: (anchor.row.min(end.row), anchor.column.min(end.column)),
                end: (anchor.row.max(end.row), anchor.column.max(end.column)),
            }
        };
        Some((focus.path.clone(), edit))
    }

    /// 블록 요청을 적용하고 결과 셀을 한 칸 블록으로 다시 잡는다.
    pub(super) fn apply_direct_block_span(&mut self, path: CellTablePath, edit: TableSpanEdit) {
        let table = path.root();
        let Ok(version) = self.editor.edit_table_span(self.version, table, edit) else {
            return self.show_notice("현재 셀 블록을 병합하거나 나눌 수 없습니다.");
        };
        self.merge_start = None;
        let (row, column) = match edit {
            TableSpanEdit::Merge { start, .. } => start,
            TableSpanEdit::Split { cell } => cell,
        };
        let caret = TextPosition { paragraph: table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        let cell = CellCoordinate { row, column };
        self.set_cell_view(path, CellViewLocation::Block { anchor: cell, focus: cell });
    }

    /// 최상위 표 F5 블록을 칸 전체(`whole_column`) 또는 줄 전체로 넓힌다.
    pub(crate) fn extend_direct_cell_block_line(&mut self, whole_column: bool) -> bool {
        if let Some(changed) = self.extend_block_over_table(whole_column) {
            return changed;
        }
        let Some((path, current)) = self.cell_view_location() else { return false };
        let CellViewLocation::Block { anchor, focus } = current else { return false };
        if !path.owners().is_empty() {
            return false;
        }
        let Some(page) = self.page() else { return false };
        let table = path.root();
        let rows = anchor.row.min(focus.row)..=anchor.row.max(focus.row);
        let columns = anchor.column.min(focus.column)..=anchor.column.max(focus.column);
        let band: Vec<(u16, u16)> = page.table_cells.iter()
            .filter(|cell| cell.table == table)
            .filter(|cell| if whole_column { columns.contains(&cell.column) } else { rows.contains(&cell.row) })
            .map(|cell| (cell.row, cell.column))
            .collect();
        let (Some(&start), Some(&end)) = (band.iter().min(), band.iter().max()) else { return false };
        let location = CellViewLocation::Block {
            anchor: CellCoordinate { row: start.0, column: start.1 },
            focus: CellCoordinate { row: end.0, column: end.1 },
        };
        if location == current {
            return false;
        }
        self.set_cell_view(path, location).is_some()
    }
}
