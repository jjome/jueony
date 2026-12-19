//! What can be asked of a table's rows, columns and cells (줄/칸 추가·지우기, 셀 나누기, 크기 조절,
//! 표 그리기·지우개, 표 뒤집기, 정렬, 자동 채우기, 블록 계산식), merged and nested tables included.

/// A cell's first row and column.
pub type CellStart = (u16, u16);

/// Which lines move with a changed size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableResize {
    /// The whole row or column, and the table with it (Ctrl).
    Table,
    /// The whole row or column against its neighbour; the table keeps its size (Alt, and a
    /// column border dragged without a key).
    Neighbour,
    /// Only the chosen cells against theirs (Shift).
    Cells,
}

/// Blocks go from `first` to `last`, the starts of the cells at two of its corners.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableOp {
    Insert { first: CellStart, last: CellStart, rows: bool, after: bool, count: u16 },
    Delete { first: CellStart, last: CellStart, rows: bool },
    /// 셀 내용 지우기.
    Clear { first: CellStart, last: CellStart },
    Split { first: CellStart, last: CellStart, rows: u16, columns: u16, equal: bool, merge: bool },
    Equalize { first: CellStart, last: CellStart, rows: bool },
    /// 표 뒤집기: `flip` in Hangul's dialog order, `margins` for 여백 뒤집기.
    Flip { flip: u8, margins: bool },
    /// `delta` in HWPUNIT.
    Resize { first: CellStart, last: CellStart, rows: bool, delta: i32, way: TableResize },
    /// A cell's border dragged by `delta`: `side` is 0 left, 1 right, 2 top or 3 bottom.
    Drag { cell: CellStart, side: u8, delta: i32, way: TableResize },
    /// A row line (`rows`) or column line across cells, each with how far inside it.
    DrawLine { rows: bool, cells: Vec<(CellStart, i32)> },
    DrawDiagonal { cell: CellStart, down: bool },
    Erase { edges: Vec<(CellStart, u8)> },
    /// 정렬: the block's row `order[n]` comes to place n.
    Reorder { first: CellStart, last: CellStart, order: Vec<usize> },
    /// Texts for cells, with their own look or, in turn, that of the cells in `like`.
    Texts { texts: Vec<(CellStart, String)>, like: Vec<CellStart> },
    /// Calculation fields in empty cells of a body table, all with one stored format.
    Formulas { formulas: Vec<(CellStart, String)>, format: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableOpOutcome {
    pub changed: bool,
    /// The whole table went.
    pub deleted: bool,
    /// The cells to keep chosen.
    pub first: CellStart,
    pub last: CellStart,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableGridCell {
    pub row: u16,
    pub column: u16,
    pub row_span: u16,
    pub column_span: u16,
    /// The cell's shown size in HWPUNIT.
    pub width: u32,
    pub height: u32,
    /// Its paragraphs, with a line break between them.
    pub text: String,
    /// Holds nothing at all.
    pub blank: bool,
    /// Holds a calculation field.
    pub formula: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableGrid {
    pub rows: u16,
    pub columns: u16,
    pub cells: Vec<TableGridCell>,
    /// 크기 고정 or 개체 보호하기 is on.
    pub fixed: bool,
}

impl TableGrid {
    /// The cell covering a place of the grid.
    pub fn cell(&self, row: u16, column: u16) -> Option<&TableGridCell> {
        self.cells.iter().find(|cell| {
            (cell.row..cell.row.saturating_add(cell.row_span)).contains(&row)
                && (cell.column..cell.column.saturating_add(cell.column_span)).contains(&column)
        })
    }

    /// The rows and columns a block covers, grown until no merged cell sticks out of it, as
    /// `(top, left)` and `(bottom, right)`.
    pub fn block(&self, first: CellStart, last: CellStart) -> (CellStart, CellStart) {
        let mut block = ((first.0.min(last.0), first.1.min(last.1)), (first.0.max(last.0), first.1.max(last.1)));
        loop {
            let before = block;
            for cell in &self.cells {
                let (bottom, right) = (cell.row + cell.row_span - 1, cell.column + cell.column_span - 1);
                if cell.row <= before.1.0 && bottom >= before.0.0 && cell.column <= before.1.1 && right >= before.0.1 {
                    block = (
                        (block.0.0.min(cell.row), block.0.1.min(cell.column)),
                        (block.1.0.max(bottom), block.1.1.max(right)),
                    );
                }
            }
            if block == before {
                return block;
            }
        }
    }
}

/// A table cell, or the part of it on one page, as drawn there.
#[derive(Clone, Debug)]
pub struct PageTableCell {
    pub table: crate::view_preferences::CellTablePath,
    pub row: u16,
    pub column: u16,
    pub row_span: u16,
    pub column_span: u16,
    pub bounds: crate::PageRect,
    /// The cell goes on from or to another page.
    pub fragment: bool,
}
