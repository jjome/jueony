//! What a copy of a document holds of it.
use crate::{BodyObjectAddress, CellParagraph, TableAddress, TextPosition};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyPart {
    Whole,
    /// The body from one position to another.
    Text { from: TextPosition, to: TextPosition },
    /// Part of one paragraph of a table cell, in bytes.
    CellText { paragraph: CellParagraph, bytes: std::ops::Range<usize> },
    /// A block of cells, first and last row and column.
    Cells { table: TableAddress, rows: (u16, u16), columns: (u16, u16) },
    /// One table, picture or drawing object.
    Object(BodyObjectAddress),
    /// A copied piece as the clipboard holds it: several paragraphs of a cell, or cells of a table
    /// inside another.
    Piece,
    /// The whole document on paper of this width and height with this margin, in HWPUNIT, in one
    /// column, wide tables and pictures drawn in to fit.
    Phone { width: u32, height: u32, margin: u32 },
}
