//! 셀 테두리/배경, 셀 정렬, 셀 속성, 여백, 표마당 and 캡션: the values the commands and dialogs pass,
//! and the document port's entries for them. Each edit is one Undo step.
pub use crate::adapters::cell_looks::{
    CaptionEdit, CaptionPlace, CellDiagonal, CellFill, CellLook, CellSettings, CellsEdit, CellsState, GalleryPart, TableBorder, TableGallery,
    TableMargins,
};
use crate::model::TableAddress;

/// The cell and paragraph a table inside a cell hangs from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellsOwner {
    pub row: u16,
    pub column: u16,
    pub paragraph: usize,
    pub control: usize,
}

/// A rectangle of cells, rows and columns inclusive, in a body table or (through `owners`) in a
/// table inside a cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellsRange {
    pub table: TableAddress,
    pub owners: Vec<CellsOwner>,
    pub rows: (u16, u16),
    pub columns: (u16, u16),
}
