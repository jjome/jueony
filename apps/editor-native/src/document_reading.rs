//! What XML 문서, 점자로 바꾸기 and DAISY로 저장하기 read from a document and change in it.
use crate::model::{CellTextPosition, Paragraph, TableAddress, TextPosition};

/// The raw `Schema`, `Instance` and `_SchemaName` streams of an XML form document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmlFormStreams {
    pub schema: Vec<u8>,
    pub mapping: Vec<u8>,
    pub name: Vec<u8>,
}

/// Where a 누름틀 starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlFieldPlace {
    Body(TextPosition),
    Cell(CellTextPosition),
    /// Deeper: in a table in a cell, or in a text box, under this body paragraph.
    Inside(Paragraph),
}

/// A 누름틀 of the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlFormField {
    pub key: u32,
    pub name: String,
    pub guide: String,
    pub memo: String,
    pub value: String,
    pub place: XmlFieldPlace,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmlFieldSpec {
    /// The new field's key; no field of the document may have it.
    pub key: u32,
    pub name: String,
    pub guide: String,
    pub memo: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XmlFormPart {
    Heading(String),
    Line { label: String, field: XmlFieldSpec },
    /// A heading row and one row of fields.
    Table { columns: Vec<(String, XmlFieldSpec)> },
}

/// One change of an XML form; a list of them is one undo step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XmlFormEdit {
    SetTemplate(Option<XmlFormStreams>),
    InsertInBody { at: TextPosition, field: XmlFieldSpec },
    InsertInCell { at: CellTextPosition, field: XmlFieldSpec },
    SetValue { key: u32, value: String },
    SetSpec { key: u32, name: String, guide: String, memo: String },
    RemoveField { key: u32 },
    /// Copies the rows (or paragraphs) holding `keys` after them once per entry of `copies`,
    /// whose keys the copied fields take in the same order.
    Duplicate { keys: Vec<u32>, copies: Vec<Vec<u32>> },
    DeleteUnit { keys: Vec<u32> },
    Append { after: Paragraph, parts: Vec<XmlFormPart> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadingInline {
    Text { text: String, bold: bool, italic: bool },
    /// The note at this index of [`ReadingContent::notes`].
    Note(usize),
    /// An equation's script.
    Equation(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingParagraph {
    pub style: String,
    /// The outline level from 1.
    pub level: Option<u8>,
    /// The number or bullet shown before the text.
    pub head: String,
    /// Whether `head` belongs to a list rather than to an outline.
    pub list: bool,
    pub inlines: Vec<ReadingInline>,
    /// The body paragraph, or the one that holds the object it is in.
    pub at: Paragraph,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingCell {
    pub header: bool,
    pub row_span: u16,
    pub col_span: u16,
    pub blocks: Vec<ReadingBlock>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadingBlock {
    Paragraph(ReadingParagraph),
    Table { rows: Vec<Vec<ReadingCell>>, caption: Vec<ReadingBlock> },
    Picture { description: String, extension: String, data: Vec<u8>, caption: Vec<ReadingBlock> },
    Box { description: String, blocks: Vec<ReadingBlock> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingNote {
    pub endnote: bool,
    pub number: usize,
    pub blocks: Vec<ReadingBlock>,
}

/// The body in reading order, its notes apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadingContent {
    pub blocks: Vec<ReadingBlock>,
    pub notes: Vec<ReadingNote>,
}

/// A style 스타일 가져오기 adds, made from 바탕글's shapes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingStyle {
    pub name: String,
    pub english_name: String,
    /// The outline level from 1 for a heading.
    pub level: Option<u8>,
    /// The letter size in 1/100 pt; `None` keeps 바탕글's.
    pub size: Option<i32>,
    pub bold: bool,
    pub italic: bool,
    /// 왼쪽 여백 in HWPUNIT.
    pub margin_left: i32,
    pub center: bool,
}

/// The table and row of a field in a body table's cell.
pub fn field_row(place: XmlFieldPlace) -> Option<(TableAddress, u16)> {
    match place {
        XmlFieldPlace::Cell(at) => Some((at.paragraph.table, at.paragraph.row)),
        _ => None,
    }
}
