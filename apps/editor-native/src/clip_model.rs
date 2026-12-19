//! A copied piece of a document and the places it comes from and goes to.

use crate::{
    BodyCharacterMetrics, BodyObjectAddress, BodyScript, CellParagraph, CellPathStep, CellTextPosition, NestedCellAddress, Paragraph,
    ParagraphAlignment, TableAddress, TextPosition,
};

/// A place in a body paragraph or, with `path` steps, in a table cell's paragraph. The last step
/// names the cell and paragraph; the steps before it lead to the cell its table is in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipSpot {
    pub anchor: Paragraph,
    pub path: Vec<CellPathStep>,
    pub byte: usize,
}

impl ClipSpot {
    pub fn nested(address: &NestedCellAddress, byte: usize) -> Self {
        Self { anchor: address.anchor, path: address.path.clone(), byte }
    }

    /// The body position, for a place outside tables.
    pub fn body(&self) -> Option<TextPosition> {
        self.path.is_empty().then_some(TextPosition { paragraph: self.anchor, byte: self.byte })
    }

    /// The cell position, for a place in a body table's cell.
    pub fn cell(&self) -> Option<CellTextPosition> {
        let [step] = self.path.as_slice() else { return None };
        let table = TableAddress { anchor: self.anchor, control: step.control };
        Some(CellTextPosition {
            paragraph: CellParagraph { table, row: step.row, column: step.column, paragraph: step.paragraph },
            byte: self.byte,
        })
    }
}

impl From<TextPosition> for ClipSpot {
    fn from(at: TextPosition) -> Self {
        Self { anchor: at.paragraph, path: Vec::new(), byte: at.byte }
    }
}

impl From<CellTextPosition> for ClipSpot {
    fn from(at: CellTextPosition) -> Self {
        let CellParagraph { table, row, column, paragraph } = at.paragraph;
        Self { anchor: table.anchor, path: vec![CellPathStep { control: table.control, row, column, paragraph }], byte: at.byte }
    }
}

/// A table: the paragraph `path` leads to (the body paragraph `anchor` when empty) holds it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClipTable {
    pub anchor: Paragraph,
    pub path: Vec<CellPathStep>,
    pub control: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipSource {
    /// From `start` to `end`, in the body (any sections) or in one cell.
    Text { start: ClipSpot, end: ClipSpot },
    /// The cells of rows and columns first to last, both included.
    Cells { table: ClipTable, rows: (u16, u16), columns: (u16, u16) },
    Objects(Vec<BodyObjectAddress>),
    /// What one page shows.
    Page(u32),
}

/// A copied piece in every form another program may want.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ClipPiece {
    /// A file Jueony reads back; its first paragraph only holds the section's settings.
    pub document: Vec<u8>,
    pub html: String,
    pub rtf: Vec<u8>,
    pub text: String,
    /// The stored picture when the piece is exactly one picture.
    pub picture: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug)]
pub enum ClipContent<'a> {
    /// [`ClipPiece::document`].
    Piece(&'a [u8]),
    /// Another program's HWP or HWPX file.
    Document(&'a [u8]),
    Html(&'a str),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipPlace {
    /// At a caret, or over a selection.
    Text { start: ClipSpot, end: ClipSpot },
    /// The copied cells over the cells from `row` and `column` on.
    Cells { table: ClipTable, row: u16, column: u16, content_only: bool },
    /// A page of its own after this one.
    Page(u32),
}

/// Which shapes 모양 복사 puts on its target.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ShapeCopyParts {
    pub characters: bool,
    pub paragraphs: bool,
    pub character_style: bool,
    pub paragraph_style: bool,
    pub cell_properties: bool,
    pub cell_borders: bool,
    pub cell_fill: bool,
}

impl ShapeCopyParts {
    pub fn on_cells(self) -> bool {
        self.cell_properties || self.cell_borders || self.cell_fill
    }
}

/// Changes to a body selection that may hold objects; `None` leaves a property alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpanFormat {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub script: Option<BodyScript>,
    /// 1/100 pt.
    pub size: Option<i32>,
    pub fonts: Option<[u16; 7]>,
    pub color: Option<[u8; 3]>,
    /// White takes the shade away.
    pub shade: Option<[u8; 3]>,
    pub metrics: Option<BodyCharacterMetrics>,
    pub alignment: Option<ParagraphAlignment>,
    pub margin_left: Option<i32>,
    pub margin_right: Option<i32>,
    pub indent: Option<i32>,
    pub spacing_before: Option<i32>,
    pub spacing_after: Option<i32>,
    pub percent_line_spacing: Option<u16>,
}

/// What can be read of a piece without changing the document.
#[derive(Clone, Debug)]
pub enum ClipRead<'a> {
    Piece(&'a ClipSource),
    /// 모양 복사: a sample of the letter at the place, with `cell` also of its cell.
    Shapes { at: &'a ClipSpot, cell: bool },
}

/// One clipboard edit, one undo step.
#[derive(Clone, Debug)]
pub enum ClipEdit<'a> {
    Paste { content: ClipContent<'a>, place: &'a ClipPlace },
    /// Takes the source out with the objects and notes in it; cells are emptied.
    Delete(&'a ClipSource),
    /// 모양 붙이기: the shapes of a sample on the text or cells of `target`.
    Shapes { sample: &'a [u8], parts: ShapeCopyParts, target: &'a ClipSource },
    /// Formats a body selection, whatever objects it holds.
    Format { start: &'a ClipSpot, end: &'a ClipSpot, format: &'a SpanFormat },
}
