//! Memos, 각주/미주 and 양식 개체 wherever they are: in the body, a table cell, a cell of a table
//! inside a table cell, or a text box.
use std::ops::Range;

use crate::{BodyNoteKind, CommentParagraph, Rect};

/// A control by the paragraph holding it and its index there.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ControlPlace {
    pub paragraph: CommentParagraph,
    pub control: usize,
}

/// 메모 모양: 너비 in HWPUNIT, the line kind as HWPX names it, its 굵기 index and colours as 0xBBGGRR.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoShape {
    pub width: u32,
    pub line: String,
    pub weight: u8,
    pub edge: u32,
    pub fill: u32,
    pub active: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoView {
    pub place: ControlPlace,
    pub field_id: u32,
    /// The text it is over; empty for a memo at a point.
    pub bytes: Range<usize>,
    pub author: String,
    /// When it was made, as a Windows FILETIME.
    pub created: Option<u64>,
    pub text: String,
    /// The look the document gives it, if any.
    pub shape: Option<MemoShape>,
    /// For a memo over several paragraphs, the ones after its first and the byte it ends at in
    /// each.
    pub tail: Vec<(CommentParagraph, usize)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoteView {
    pub place: ControlPlace,
    pub kind: BodyNoteKind,
    /// The byte its mark stands at.
    pub byte: usize,
    pub marker: String,
    pub text: String,
    /// Whether its text still starts with its number.
    pub numbered: bool,
}

/// What a 양식 개체 holds. `kind`: 0 명령 단추, 1 선택 상자, 2 콤보 상자, 3 라디오 단추, 4 입력 상자,
/// 5 목록 상자, 6 스크롤 막대. Colours are 0xBBGGRR, lengths HWPUNIT.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FormData {
    pub kind: u8,
    pub name: String,
    pub caption: String,
    pub text: String,
    pub value: i32,
    pub width: u32,
    pub height: u32,
    pub fore: u32,
    pub back: u32,
    pub enabled: bool,
    /// The list of a 콤보 상자 or 목록 상자: value and shown text.
    pub items: Vec<(String, String)>,
    /// The other choices by Hangul's names (`GroupName`, `TabStop`, `MultiLine`, ...).
    pub properties: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormView {
    pub place: ControlPlace,
    pub byte: usize,
    pub data: FormData,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AnnotationEdit {
    /// With `word`, a memo at a point goes over the word there.
    /// `last` is where a memo over several paragraphs ends instead: how many paragraphs on in the
    /// same list, and the byte there.
    InsertMemo {
        paragraph: CommentParagraph, bytes: Range<usize>, last: Option<(usize, usize)>, word: bool, text: String, author: String, created: u64,
    },
    SetMemo { place: ControlPlace, text: String },
    DeleteMemo(ControlPlace),
    /// 메모 모양 for every memo, or those of `section`.
    MemoShape { shape: MemoShape, section: Option<usize> },
    DeleteNote(ControlPlace),
    /// 각주 become 미주 and 미주 각주.
    ConvertNotes(Vec<ControlPlace>),
    RestoreNoteNumber(ControlPlace),
    SetForms(Vec<(ControlPlace, FormData)>),
    DeleteForms(Vec<ControlPlace>),
    /// 양식 글자 모양.
    FormFont { places: Vec<ControlPlace>, font: String, size: i32, bold: bool, italic: bool, color: u32 },
}

/// A control drawn on a page and its box there.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedControl {
    pub place: ControlPlace,
    pub bounds: Rect,
}
