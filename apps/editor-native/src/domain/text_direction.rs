//! 글자 방향: what a 글자 방향 command writes and where.

use crate::{BodyObjectAddress, CellTextBoxAddress, NestedCellAddress, TextPosition};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TextDirection {
    /// 가로쓰기.
    #[default]
    Horizontal,
    /// 세로쓰기, 영문 눕힘.
    RotatedLatin,
    /// 세로쓰기, 영문 세움.
    UprightLatin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TextDirectionTarget {
    /// The sections from the first to the last, both included.
    Sections(usize, usize),
    Document,
    /// 새 구역으로: split at the position, and the part after it.
    NewSection(TextPosition),
    /// 선택된 문자열: the block as a section of its own.
    SelectedText(TextPosition, TextPosition),
    Cells(Vec<NestedCellAddress>),
    TextBox(BodyObjectAddress),
    CellTextBox(CellTextBoxAddress),
}
