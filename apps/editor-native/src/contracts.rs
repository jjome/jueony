use crate::memo_editing::{BodyMemo, BodyMemoAddress};
use crate::field_editing::{BodyField, BodyFieldAddress};
use crate::bookmark_editing::{BodyBookmark, BodyBookmarkAddress};
use crate::model::{ParagraphTabs};
use crate::model::{
    BodyObjectAddress, BodyObjectStory, ReplaceBodyObjectText,
    BodyCaretRect, BodyCharacterFormat, BodyUnderline, CellParagraph, CellTextPosition, CellTextRange,
    CharacterFormat, DocumentSourceLocation, HeaderFooterAddress, HeaderFooterKind, HeaderFooterPages, HeaderFooterTemplate,
    PageCaretRect, PageLayout, PageLength, Paragraph, ParagraphAlignment, ParagraphBreaking, ParagraphGeometry, ParagraphOptions, ParagraphNumbering,
    SectionPageSetup, TableAddress, TableColumnSide, TableDimensions, TextPosition, TextRange,
};
use std::ops::Range;
use crate::note_editing::{BodyNoteAddress, BodyNoteKind};

// Reads, style queries and approval evidence that extend `DocumentEngine` for the host.
#[path = "contracts_queries.rs"]
mod queries;
pub(crate) use queries::*;
#[path = "contracts_security.rs"]
mod security;
pub(crate) use security::*;
// The verified file port's errors and receipts.
#[path = "contracts_file.rs"]
mod file;
pub use file::{FileError, PdfReceipt, SaveReceipt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentFormat {
    Hwp,
    Hwpx,
}

/// Hangul 2024's 분리 방법 for 문자열을 표로 and 표를 문자열로.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableDelimiter {
    /// 자동으로 넣기: a tab or three or more spaces (문자열을 표로 only).
    Auto,
    Tab,
    Comma,
    /// 3칸 이상의 빈칸 for 문자열을 표로; one 빈칸 for 표를 문자열로.
    Spaces,
    /// 기타 문자 or 문자열 for 문자열을 표로; 기타 문자열 for 표를 문자열로.
    Text(String),
    /// 선 그리기 문자: a Hangul 97 box drawn with ─│┌┐└┘├┤┬┴┼ (문자열을 표로 only).
    LineDrawing,
}

/// One font the document names, for 문서 정보 › 글꼴 정보.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentFont {
    pub name: String,
    /// The font the file names to stand in for it.
    pub substitute: Option<String>,
    /// Whether some text in the document is set in it.
    pub used: bool,
    /// Whether the file carries the font.
    pub embedded: bool,
}

/// One picture file the document holds or links to, for 문서 정보 › 그림 정보.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentPictureFile {
    pub name: String,
    /// The format in capitals ("PNG").
    pub format: String,
    pub bytes: u64,
    /// Zero where the picture's header does not say.
    pub pixels: (u32, u32),
    pub linked: bool,
    /// How many picture objects show it.
    pub uses: u32,
    /// The size of the first of them, in HWPUNIT.
    pub shown: (u32, u32),
}

/// Hangul 2024's 호환 문서 programs, in its target code order (0 한글 문서 … 3 훈민정음).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibleProgram {
    Hangul,
    /// 한글 2007 호환 문서: Hangul lists it only for a document that already has it.
    Hangul2007,
    MsWord,
    /// 훈민정음 호환 문서: listed only for a document that already has it.
    Hunmin,
}

/// Hangul 2024's 글자 바꾸기 (편집 메뉴) choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterConversion {
    /// 대문자/소문자 바꾸기 in the dialog's order: 0 모두 대문자로, 1 모두 소문자로, 2 대/소문자 서로 바꿈,
    /// 3 단어 첫 글자만 대문자로, 4 문장 첫 글자를 대문자로, 5 문장 첫 글자만 대문자로.
    Case(u8),
    /// 전각/반각 바꾸기: `full` for 모두 전각으로; `targets` bits 숫자 1, 영문자 2, 기호 4, 가타카나 8,
    /// 한글 자모 16.
    Width { full: bool, targets: u8 },
    /// 일어 바꾸기: `katakana` for 히라가나를 가타카나로, otherwise 가타카나를 히라가나로.
    Kana { katakana: bool },
}

/// Where 글자 바꾸기 runs in a table: a block in one cell paragraph, or an F5 cell block between
/// two (row, column) corners whose cells change in all their paragraphs, in a body table or in a
/// table nested in a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellConversionSpan {
    Text(CellTextRange),
    Block { table: TableAddress, first: (u16, u16), last: (u16, u16) },
    /// A block in one paragraph of a nested table's cell.
    NestedText { address: crate::NestedCellAddress, bytes: Range<usize> },
    /// An F5 cell block in a nested table from the corner cell `cell` (its last step names the
    /// nested table) to the (row, column) corner `last`.
    NestedBlock { cell: crate::NestedCellAddress, last: (u16, u16) },
    /// A block across paragraphs of one cell of a body table, `start` before `end`.
    Paragraphs { start: crate::CellTextPosition, end: crate::CellTextPosition },
}

/// One change of 한글로 바꾸기: `range` (in a body paragraph's text before the edit) becomes
/// `text`, which takes the shape of the first replaced character or, for an insertion, of the
/// character before it. Fields, notes and other controls keep their places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterReplacement {
    pub range: TextRange,
    pub text: String,
}

/// A paragraph 한글로 바꾸기 reads and changes: a body paragraph; one of a table cell or text box
/// under a body paragraph, reached by `(control, cell, paragraph)` steps (nested tables add
/// steps); or one of a 머리말/꼬리말 or 각주/미주 whose control is in a body paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionPlace {
    Body(Paragraph),
    Story { anchor: Paragraph, path: Vec<(usize, usize, usize)> },
    Attached { anchor: Paragraph, control: usize, paragraph: usize },
}

/// The block 한글로 바꾸기 works on: a body block (which may cross sections) or one in a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionScope {
    Body { start: TextPosition, end: TextPosition },
    Cell(CellConversionSpan),
}

/// One paragraph a block reaches, in text order: its text, the bytes the block covers and the
/// byte offsets of its controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionParagraph {
    pub place: ConversionPlace,
    pub text: String,
    pub bytes: Range<usize>,
    pub breaks: Vec<usize>,
}

/// One change of 한글로 바꾸기 in any [`ConversionPlace`], as [`CharacterReplacement`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryCharacterReplacement {
    pub place: ConversionPlace,
    pub bytes: Range<usize>,
    pub text: String,
}

/// Cell margins in HWP units, ordered left, right, top, bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPadding {
    pub stored: [i16; 4],
    pub table_default: [i16; 4],
    pub custom: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePageBreak {
    None,
    Cell,
    Row,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TablePagination {
    pub page_break: TablePageBreak,
    /// Count of contiguous heading rows, starting at the top of the table.
    pub header_rows: u16,
    pub repeat_header: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub(crate) struct MasterLineStyle {
    pub x: u32,
    pub y: u32,
    pub font_size: u16,
    pub color: [u8; 3],
    pub bold: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentError {
    DocumentNotFound,
    StaleVersion,
    InvalidRange,
    TooManyMatches,
    InvalidPageRange,
    InvalidPageGeometry,
    InvalidTableWidth,
    InvalidTableFormula,
    InvalidTableDate,
    InvalidPoint,
    Unsupported,
    InvalidDocument,
    InvalidImage,
    HeaderFooterAlreadyDeclared,
    TableRowWouldChangeLayout,
    TableColumnWouldChangeLayout,
    TableCreationWouldChangeLayout,
    ImageLimit,
    ProtectedDocument,
    /// Encoding in the requested format would discard document content.
    ContentLoss,
    EngineFailure,
    HistoryUnavailable,
    DocumentIdExhausted,
    RevisionExhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(rename_all = "snake_case"))]
pub enum CellVerticalAlignment {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellCharacterFormat {
    Bold(bool),
    FontSize(i32),
    TextColor([u8; 3]),
}

pub(crate) trait DocumentEngine {
    type Document;
    type Checkpoint;
    type PageHideTarget;
    type BodyPageRemovalTarget;

    fn body_notes(&self, _document: &Self::Document, _anchor: Paragraph) -> Result<Vec<BodyNoteAddress>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_note_text<'a>(&self, _document: &'a Self::Document, _address: BodyNoteAddress) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_note_view_text<'a>(&self, _document: &'a Self::Document, _address: BodyNoteAddress) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn add_body_note(&self, _document: &mut Self::Document, _at: TextPosition, _kind: BodyNoteKind) -> Result<BodyNoteAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The 각주/미주 marks of a table cell paragraph (a merged cell by its first row and column):
    /// the byte the caret stands at in front of each and its kind.
    fn cell_notes(&self, _document: &Self::Document, _paragraph: CellParagraph) -> Vec<(usize, BodyNoteKind)> {
        Vec::new()
    }

    /// 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at a table cell caret, a merged cell's included (Hangul
    /// 2024, 12-17).
    fn add_cell_note(&self, _document: &mut Self::Document, _at: CellTextPosition, _kind: BodyNoteKind) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing with the cell caret on the back side of the 각주/미주 mark at `at`: `text` goes after
    /// the mark; returns the caret after the text.
    fn type_after_cell_note(&self, _document: &mut Self::Document, _at: CellTextPosition, _text: &str) -> Result<CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The cell caret drawn in front of and after the 각주/미주 mark at `at`.
    fn cell_note_caret_sides(&self, _document: &Self::Document, _at: CellTextPosition) -> Option<(BodyCaretRect, BodyCaretRect)> {
        None
    }

    /// Takes away the 각주/미주 whose mark stands right after a table cell caret (Delete in front
    /// of it); the text stays.
    fn delete_cell_note(&self, _document: &mut Self::Document, _at: CellTextPosition) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at a table cell caret.
    fn cell_note_text(&self, _document: &Self::Document, _at: CellTextPosition) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Replaces `bytes` of the first paragraph's text of the 각주/미주 whose mark stands at a table
    /// cell caret (Hangul 2024 takes the caret into a note put in a cell, 12-17/12-18).
    fn replace_cell_note_text(
        &self, _document: &mut Self::Document, _at: CellTextPosition, _bytes: std::ops::Range<usize>, _replacement: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The 각주/미주 marks of a cell paragraph of a table inside a table cell: the byte the caret
    /// stands at in front of each and its kind.
    fn nested_cell_notes(&self, _document: &Self::Document, _address: &crate::NestedCellAddress) -> Vec<(usize, BodyNoteKind)> {
        Vec::new()
    }

    /// 각주 or 미주 at byte `at` of a nested table's cell paragraph (Hangul 2024, 12-18); gives the
    /// caret byte, in front of the mark.
    fn add_nested_cell_note(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _at: usize, _kind: BodyNoteKind, _after_overlap: bool,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing with the nested cell caret on the back side of the 각주/미주 mark at byte `at`: the
    /// text goes after it; gives the caret byte after the text.
    fn type_after_nested_cell_note(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _at: usize, _text: &str,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at byte `at` of a nested cell
    /// paragraph.
    fn nested_cell_note_text(&self, _document: &Self::Document, _address: &crate::NestedCellAddress, _at: usize) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Replaces `bytes` of the first paragraph's text of the 각주/미주 at byte `at` of a nested
    /// cell paragraph.
    fn replace_nested_cell_note_text(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _at: usize,
        _bytes: std::ops::Range<usize>, _replacement: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Takes away the 각주/미주 whose mark stands at byte `at` of a nested cell paragraph.
    fn delete_nested_cell_note(&self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _at: usize) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The caret drawn on each side of the 각주/미주 mark drawn at `caret`.
    fn note_mark_caret_sides(&self, _document: &Self::Document, _caret: BodyCaretRect) -> Option<(BodyCaretRect, BodyCaretRect)> {
        None
    }

    /// Enter at byte `at` of a nested table's cell paragraph, plain or holding 각주/미주 marks; a
    /// mark at the caret goes down from its front side and stays from its back side.
    fn split_nested_cell_paragraph(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _bytes: std::ops::Range<usize>, _after_mark: bool,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// [`Self::type_nested_cell_text`] keeping a 각주/미주 mark at the start of `bytes` (the
    /// character after it erased).
    fn type_nested_cell_text_after_marks(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _bytes: Range<usize>, _replacement: &str,
    ) -> Result<(usize, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn adjacent_body_note(&self, _document: &Self::Document, _from: BodyNoteAddress, _forward: bool) -> Result<Option<BodyNoteAddress>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn page_direct_footnote_style_alignment(
        &self, _: &Self::Document, _: u32, _: u8,
    ) -> Result<crate::note_editing::FootnoteStyleAlignment, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_direct_footnote_style_alignment(
        &self, _: &mut Self::Document, _: crate::note_editing::FootnoteStyleAlignment, _: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_note_return_position(&self, _document: &Self::Document, _address: BodyNoteAddress) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_body_note_text(
        &self, _document: &mut Self::Document, _address: BodyNoteAddress, _bytes: Range<usize>, _replacement: &str,
    ) -> Result<(usize, TextPosition, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 글자 바꾸기 in a 각주/미주 box: `text` replaces the note paragraph character for character,
    /// each keeping its shape; true when something changed.
    fn replace_body_note_characters(
        &self, _document: &mut Self::Document, _address: BodyNoteAddress, _text: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_input_field<'a>(&self, _document: &'a Self::Document, _address: crate::field_editing::CellInputFieldAddress) -> Result<crate::field_editing::CellInputField<'a>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_fields(&self, _document: &Self::Document) -> Result<Vec<BodyField>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Body control codes and Hangul's names for them, for 보기 > 조판 부호.
    fn control_marks(&self, _document: &Self::Document) -> Vec<(TextPosition, &'static str)> {
        Vec::new()
    }

    /// Empty 누름틀 positions and the prompt text drawn in their place.
    fn empty_field_guides(&self, _document: &Self::Document) -> Vec<(TextPosition, String)> {
        Vec::new()
    }

    /// The same in the cells of body tables.
    fn empty_cell_field_guides(&self, _document: &Self::Document) -> Vec<(CellTextPosition, String)> {
        Vec::new()
    }

    /// Form objects drawn on a page: [x, y, width, height] in page DIPs, kind, label, checked.
    fn make_manuscript(&self, _document: &mut Self::Document, _columns: u16, _rows: u16, _cell: PageLength, _color: [u8; 3]) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_proof_mark(&self, _document: &mut Self::Document, _range: TextRange, _kind: u8, _text: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_proof_marks(&self, _document: &Self::Document, _paragraph: Paragraph) -> Vec<(std::ops::Range<usize>, u8, String)> {
        Vec::new()
    }

    /// 변경 내용 추적: whether edits are recorded and how changes are shown.
    fn track_status(&self, _document: &Self::Document) -> crate::tracked_changes::TrackStatus {
        Default::default()
    }

    /// Carries tracked changes over the edit made since `checkpoint` and records it while tracking
    /// is on. On an error the document is as it was at the checkpoint.
    fn record_tracked_edit(&self, _document: &mut Self::Document, _checkpoint: &Self::Checkpoint) -> Result<(), DocumentError> {
        Ok(())
    }

    fn set_tracking(&self, _document: &mut Self::Document, _on: bool) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_track_view(&self, _document: &mut Self::Document, _view: crate::tracked_changes::TrackView) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_track_password(&self, _document: &mut Self::Document, _password: Option<&str>) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn track_password_matches(&self, _document: &Self::Document, _password: &str) -> bool {
        false
    }

    fn resolve_tracked(&self, _document: &mut Self::Document, _choice: &crate::tracked_changes::TrackChoice, _apply: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn tracked_changes(&self, _document: &Self::Document) -> Vec<crate::tracked_changes::TrackedChange> {
        Vec::new()
    }

    /// The byte past the shown deletion right behind (`back`) or in front of a caret.
    fn past_tracked_deletion(&self, _document: &Self::Document, _at: DocumentSourceLocation, _byte: usize, _back: bool) -> Option<usize> {
        None
    }

    /// 문서 비교: every difference from `old` to `new`.
    fn document_differences(&self, _old: &Self::Document, _new: &Self::Document) -> Vec<crate::tracked_changes::DocumentDifference> {
        Vec::new()
    }

    /// The lines the characters `start..end` of the paragraph at `place` cover.
    fn place_boxes(&self, _document: &Self::Document, _place: &[usize], _start: usize, _end: usize) -> Vec<crate::tracked_changes::LineBox> {
        Vec::new()
    }

    /// 문서 이력: the versions kept inside the document, oldest first.
    fn kept_versions(&self, _document: &Self::Document) -> Vec<crate::tracked_changes::KeptVersion> {
        Vec::new()
    }

    fn keep_version(&self, _document: &mut Self::Document, _version: &crate::tracked_changes::KeptVersion, _format: DocumentFormat) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn remove_version(&self, _document: &mut Self::Document, _number: u32) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_version_auto_save(&self, _document: &mut Self::Document, _on: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A kept version as an HWP or HWPX file.
    fn version_bytes(&self, _document: &Self::Document, _number: u32) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn form_marks(&self, _document: &Self::Document, _page: u32) -> Vec<([f32; 4], u8, String, bool)> {
        Vec::new()
    }

    fn body_field_view_text<'a>(&self, _document: &'a Self::Document, _address: BodyFieldAddress) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_body_field_value(
        &self, _document: &mut Self::Document, _address: BodyFieldAddress, _value: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_bookmarks(&self, _document: &Self::Document) -> Result<Vec<BodyBookmark>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 하이퍼링크's 한글 문서 tree for the document a link goes in (`editable`) or one only read.
    fn link_places(&self, _document: &Self::Document, _editable: bool) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The tree of another Hangul file, read without opening it as a document.
    fn link_places_in_file(&self, _bytes: &[u8]) -> Result<crate::bookmark_editing::LinkPlaces, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Where a link of 대상 종류 `target_type` to `mark` (after the `?`) leads.
    fn link_place_position(&self, _document: &Self::Document, _target_type: u32, _mark: &str) -> Result<Option<TextPosition>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The 대상 종류 of each link in a body paragraph, with its byte range.
    fn body_hyperlink_target_types(&self, _document: &Self::Document, _paragraph: Paragraph) -> Result<Vec<(Range<usize>, u32)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The 여는 방법 of each link in a body paragraph (0 현재 탭으로, 1 새 탭으로, 2 새 창으로).
    fn body_hyperlink_opens(&self, _document: &Self::Document, _paragraph: Paragraph) -> Result<Vec<(Range<usize>, u32)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn add_body_bookmark(
        &self, _document: &mut Self::Document, _position: TextPosition, _name: &str,
    ) -> Result<BodyBookmarkAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn rename_body_bookmark(
        &self, _document: &mut Self::Document, _address: BodyBookmarkAddress, _name: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_body_bookmark(
        &self, _document: &mut Self::Document, _address: BodyBookmarkAddress,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Every memo, note and form object of the body, table cells and text boxes.
    fn annotations(&self, _document: &Self::Document) -> crate::annotations::Annotations {
        crate::annotations::Annotations::default()
    }

    fn page_annotations(&self, _document: &Self::Document, _page: u32) -> crate::annotations::PageAnnotations {
        crate::annotations::PageAnnotations::default()
    }

    fn form_font(&self, _document: &Self::Document, _place: &crate::annotations::ControlPlace) -> Option<crate::annotations::FormFont> {
        None
    }

    fn edit_annotation(&self, _document: &mut Self::Document, _edit: &crate::annotations::AnnotationEdit) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_memos(&self, _document: &Self::Document) -> Result<Vec<BodyMemo>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn update_body_memo(&self, _document: &mut Self::Document, _address: BodyMemoAddress, _text: &str) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_body_memo(&self, _document: &mut Self::Document, _address: BodyMemoAddress) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create(&self) -> Result<Self::Document, DocumentError>;
    fn open(&self, bytes: &[u8]) -> Result<Self::Document, DocumentError>;

    fn checkpoint(&self, document: &mut Self::Document) -> Result<Self::Checkpoint, DocumentError>;

    fn restore(
        &self,
        document: &mut Self::Document,
        checkpoint: &Self::Checkpoint,
    ) -> Result<(), DocumentError>;

    fn paragraph<'a>(
        &self,
        document: &'a Self::Document,
        paragraph: Paragraph,
    ) -> Result<&'a str, DocumentError>;

    fn editable_body_paragraphs<'a>(
        &self,
        document: &'a Self::Document,
    ) -> impl Iterator<Item = (Paragraph, &'a str)> + 'a;

    /// The body paragraphs 찾기 looks in; also those that hold objects beside their text.
    fn searchable_body_paragraphs<'a>(
        &self,
        document: &'a Self::Document,
    ) -> impl Iterator<Item = (Paragraph, &'a str)> + 'a {
        self.editable_body_paragraphs(document)
    }

    fn editable_body_addresses_in_section<'a>(
        &self, document: &'a Self::Document, section: usize,
    ) -> impl Iterator<Item = Paragraph> + 'a {
        self.editable_body_paragraphs(document).map(|(address, _)| address)
            .filter(move |address| address.section == section)
    }

    fn paragraph_tabs(&self, _: &Self::Document, _: Paragraph) -> Result<ParagraphTabs, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_tabs(
        &self, _: &mut Self::Document, _: Paragraph, _: ParagraphTabs,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_style(&self, _: &Self::Document, _: Paragraph) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn next_paragraph_style(&self, _: &Self::Document, _: u8) -> Result<Option<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_next_paragraph_style(
        &self, _: &mut Self::Document, _: u8, _: u8,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_style_declarations(&self, _: &Self::Document) -> Result<Vec<(u8, String)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_outline(&self, _: &Self::Document, _: Paragraph) -> Result<crate::ParagraphOutline, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn basic_numbering_is_supported(&self, _: &Self::Document, _: Paragraph) -> bool {
        false
    }

    fn cloneable_basic_numberings(&self, _: &Self::Document) -> Result<Vec<u16>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn clone_basic_numbering(
        &self, _: &mut Self::Document, _: Paragraph, _: u16, _: u8,
    ) -> Result<u16, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create_basic_numbering(
        &self, _: &mut Self::Document, _: Paragraph, _: crate::BasicNumbering,
    ) -> Result<u16, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Appends 한글 2024's new 문단 번호 and gives it to a paragraph without a list, at `level`.
    fn create_default_numbering(&self, _: &mut Self::Document, _: Paragraph, _: u8) -> Result<u16, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Appends a copy of numbering `source` that starts again and gives it to a paragraph without
    /// a list, at `level`.
    fn restart_numbering(&self, _: &mut Self::Document, _: Paragraph, _: u16, _: u8) -> Result<u16, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_outline(
        &self, _: &mut Self::Document, _: Paragraph, _: Option<u8>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_unused_character_style(&self, _: &mut Self::Document, _: u8) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_unused_paragraph_style(&self, _: &mut Self::Document, _: u8) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn move_paragraph_style(&self, _: &mut Self::Document, _: u8, _: u8) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn nested_leaf_style_alignment(
        &self, _: &Self::Document, _: &crate::NestedCellAddress, _: u8,
    ) -> Result<(u16, ParagraphAlignment), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_nested_leaf_style_alignment(
        &self, _: &mut Self::Document, _: &crate::NestedCellAddress, _: u8, _: u16, _: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn plain_body_style_alignment(&self, _: &Self::Document, _: u8) -> Result<(u16, ParagraphAlignment), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_plain_body_style_alignment(
        &self, _: &mut Self::Document, _: u8, _: u16, _: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn rename_character_style(&self, _: &mut Self::Document, _: u8, _: &str) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn rename_paragraph_style(&self, _: &mut Self::Document, _: u8, _: &str) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn character_style_declarations(&self, _: &Self::Document) -> Result<Vec<(u8, String)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn apply_character_style(
        &self, _: &mut Self::Document, _: crate::CharacterStyleSelection, _: u8,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create_body_character_style(&self, _: &mut Self::Document, _: crate::TextRange, _: &str) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create_paragraph_style(&self, _: &mut Self::Document, _: u8, _: &str) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    #[cfg(windows)]
    fn import_portable_styles(
        &self, _: &mut Self::Document, _: &crate::model::PortableStyles, _: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn import_paragraph_style(
        &self, _: &mut Self::Document, _: &Self::Document, _: u8, _: &str,
    ) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn import_character_style(
        &self, _: &mut Self::Document, _: &Self::Document, _: u8, _: &str,
    ) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_style(
        &self, _: &mut Self::Document, _: Paragraph, _: u8,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_alignment(&self, document: &Self::Document, paragraph: Paragraph) -> Result<ParagraphAlignment, DocumentError>;

    fn set_paragraph_alignment(
        &self, document: &mut Self::Document, paragraph: Paragraph, alignment: ParagraphAlignment,
    ) -> Result<bool, DocumentError>;

    fn body_percent_line_spacing(&self, _: &Self::Document, _: Paragraph) -> Result<i32, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_percent_line_spacing(
        &self, _: &mut Self::Document, _: Paragraph, _: i32,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_geometry(&self, _: &Self::Document, _: Paragraph) -> Result<ParagraphGeometry, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_geometry(
        &self, _: &mut Self::Document, _: Paragraph, _: ParagraphGeometry,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_breaking(&self, _: &Self::Document, _: Paragraph) -> Result<ParagraphBreaking, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_breaking(
        &self, _: &mut Self::Document, _: Paragraph, _: ParagraphBreaking,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Whether a paragraph is written from right to left.
    fn paragraph_rtl(&self, _: &Self::Document, _: Paragraph) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_rtl(&self, _: &mut Self::Document, _: Paragraph, _: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_options(&self, _: &Self::Document, _: Paragraph) -> Result<ParagraphOptions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_options(
        &self, _: &mut Self::Document, _: Paragraph, _: ParagraphOptions,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_numbering_definition_count(&self, _: &Self::Document) -> u16 { 0 }

    fn new_basic_bullet_characters(&self, _: &Self::Document, _: Paragraph) -> Result<Vec<char>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create_basic_bullet(&self, _: &mut Self::Document, _: Paragraph, _: char) -> Result<u16, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_solid_border(&self, _: &Self::Document, _: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_solid_border(&self, _: &mut Self::Document, _: Paragraph, _: [u8; 3]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문단 모양's 테두리/배경: each side's line, 면 색, 무늬, 간격 and the two flags.
    fn paragraph_frame(&self, _: &Self::Document, _: Paragraph) -> Result<crate::ParagraphFrame, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_frame(&self, _: &mut Self::Document, _: Paragraph, _: crate::ParagraphFrame) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_solid_background(&self, _: &Self::Document, _: Paragraph) -> Result<Option<[u8; 3]>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_solid_background(&self, _: &mut Self::Document, _: Paragraph, _: [u8; 3]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn clear_paragraph_solid_background(&self, _: &mut Self::Document, _: Paragraph) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn clear_paragraph_solid_border(&self, _: &mut Self::Document, _: Paragraph) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_bullet_declarations(&self, _: &Self::Document) -> Vec<(u16, char)> { Vec::new() }

    /// 문서의 문단 번호 정의마다 1–3수준 견본 글자(예: "1. 가. 1)").
    fn paragraph_numbering_previews(&self, _: &Self::Document) -> Vec<(u16, String)> { Vec::new() }

    fn paragraph_bullet(&self, _: &Self::Document, _: Paragraph) -> Result<Option<u16>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_bullet(
        &self, _: &mut Self::Document, _: Paragraph, _: Option<u16>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paragraph_numbering(&self, _: &Self::Document, _: Paragraph) -> Result<Option<ParagraphNumbering>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraph_numbering(
        &self, _: &mut Self::Document, _: Paragraph, _: Option<ParagraphNumbering>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn comparison_source_table<'a>(&self, _document: &'a Self::Document, _max_cells: usize) -> Option<crate::model::ComparisonSourceTable<'a>> {
        None
    }

    fn source_locations<'a>(
        &self,
        document: &'a Self::Document,
    ) -> impl Iterator<Item = DocumentSourceLocation> + 'a;

    fn source_text<'a>(
        &self,
        document: &'a Self::Document,
        location: DocumentSourceLocation,
    ) -> Result<&'a str, DocumentError>;

    // On failure the open document retains its original contents.
    fn replace(
        &self,
        document: &mut Self::Document,
        range: TextRange,
        replacement: &str,
    ) -> Result<(), DocumentError>;

    fn replace_with_checkpoint(
        &self, document: &mut Self::Document, range: TextRange, replacement: &str,
    ) -> Result<Self::Checkpoint, DocumentError> {
        let checkpoint = self.checkpoint(document)?;
        self.replace(document, range, replacement)?;
        Ok(checkpoint)
    }

    // Disjoint ranges refer to the original document. On failure all ranges retain their text.
    fn replace_body_ranges(
        &self,
        document: &mut Self::Document,
        ranges: &[TextRange],
        replacement: &str,
    ) -> Result<usize, DocumentError>;

    fn body_span_fragments(
        &self, _document: &Self::Document, _page: u32, _start: TextPosition, _end: TextPosition,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_search_fragments(
        &self, _document: &Self::Document, _location: crate::CellSearchLocation<'_>, _bytes: Range<usize>,
    ) -> Result<Vec<crate::CellSearchFragment>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn nested_cell_sources<'a>(
        &self, _document: &'a Self::Document,
    ) -> impl Iterator<Item = (crate::NestedCellAddress, &'a str)> + 'a {
        std::iter::empty()
    }

    fn nested_cell_text<'a>(
        &self, _document: &'a Self::Document, _address: &crate::NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn read_nested_table_caption<'a>(
        &self, _document: &'a Self::Document, _page: u32, _address: &crate::NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn read_nested_top_caption_for_end_edit<'a>(
        &self, _document: &'a Self::Document, _page: u32, _address: &crate::NestedCellAddress,
    ) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn nested_bottom_caption_evidence(
        &self, _: &Self::Document, _: u32, _: &crate::NestedCellAddress,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn nested_top_caption_evidence(
        &self, document: &Self::Document, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        self.nested_top_caption_evidence_for_mode(document, page, address, false)
    }

    fn nested_top_caption_evidence_for_mode(
        &self, _: &Self::Document, _: u32, _: &crate::NestedCellAddress, _: bool,
    ) -> Result<(DocumentFormat, String, [u8; 32]), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn change_nested_top_caption_end(
        &self, _document: &mut Self::Document, _page: u32, _address: &crate::NestedCellAddress,
        _source: &str, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn change_nested_bottom_caption_end(
        &self, _document: &mut Self::Document, _page: u32, _address: &crate::NestedCellAddress,
        _source: &str, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn change_nested_top_caption_hangul_end(
        &self, _document: &mut Self::Document, _page: u32, _address: &crate::NestedCellAddress,
        _source: &str, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn read_positioned_nested_caption<'a>(
        &self, _document: &'a Self::Document, _page: u32, _address: &crate::NestedCellAddress, _direction: crate::NestedCaptionDirection,
    ) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_positioned_nested_caption(
        &self, _document: &mut Self::Document, _page: u32, _address: &crate::NestedCellAddress,
        _source: &str, _replacement: &str, _direction: crate::NestedCaptionDirection,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn inspect_nested_vertical_caption_creation(
        &self, _document: &Self::Document, _page: u32, _address: &crate::NestedCellAddress, _direction: crate::NestedVerticalCaption,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create_nested_vertical_caption(
        &self, _document: &mut Self::Document, _page: u32, _address: &crate::NestedCellAddress, _direction: crate::NestedVerticalCaption, _text: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn inspect_nested_vertical_caption_removal(
        &self, _document: &Self::Document, _page: u32, _address: &crate::NestedCellAddress, _direction: crate::NestedVerticalCaption,
    ) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn remove_nested_vertical_caption(
        &self, _document: &mut Self::Document, _page: u32, _address: &crate::NestedCellAddress, _direction: crate::NestedVerticalCaption,
        _source: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_cell_word(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress,
        _bytes: Option<Range<usize>>, _join_next: bool,
    ) -> Result<Option<usize>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_nested_cell_matches(
        &self, _document: &mut Self::Document, _matches: &[crate::NestedCellTextMatch], _replacement: &str,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing in a nested table's cell: `bytes` (empty to insert) becomes `replacement`.
    /// Returns the caret byte after it and whether the text changed.
    fn type_nested_cell_text(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _bytes: Range<usize>, _replacement: &str,
    ) -> Result<(usize, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_cell_ranges(
        &self, _document: &mut Self::Document, _ranges: &[CellTextRange], _replacement: &str,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paste_body(
        &self, _document: &mut Self::Document, _start: TextPosition, _end: TextPosition,
        _paragraphs: &[&str],
    ) -> Result<(TextPosition, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn text_cut_bold_runs(
        &self, _document: &Self::Document, _location: DocumentSourceLocation, _bytes: Range<usize>,
    ) -> Result<Vec<Range<usize>>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn nested_text_cut_bold_runs(
        &self, _document: &Self::Document, _address: &crate::NestedCellAddress, _bytes: Range<usize>,
    ) -> Result<Vec<Range<usize>>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn paste_inline_body(
        &self, _document: &mut Self::Document, _range: TextRange, _runs: &[(&str, bool)],
    ) -> Result<(TextPosition, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn can_insert_page_break(&self, document: &Self::Document, at: TextPosition) -> bool;

    fn insert_page_break(&self, document: &mut Self::Document, at: TextPosition) -> Result<TextPosition, DocumentError>;

    fn can_insert_column_break(&self, _document: &Self::Document, _at: TextPosition) -> bool {
        false
    }

    /// 번호 종류 of a body table: 0 없음, 1 그림, 2 표, 3 수식.
    fn table_numbering(&self, _document: &Self::Document, _table: TableAddress) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_numbering(&self, _document: &mut Self::Document, _table: TableAddress, _kind: u8) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The picture every cell of a body table shows: (채우기 유형, PNG or JPEG bytes).
    fn table_fill_picture(&self, _document: &Self::Document, _table: TableAddress) -> Result<Option<(u8, Vec<u8>)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_fill_picture(&self, _document: &mut Self::Document, _table: TableAddress, _picture: Option<&[u8]>, _mode: u8) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The two-colour gradation every cell of a body table shares.
    fn table_fill_gradient(&self, _document: &Self::Document, _table: TableAddress) -> Result<Option<crate::TableGradient>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_fill_gradient(&self, _document: &mut Self::Document, _table: TableAddress, _gradient: crate::TableGradient) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 무늬 over a body table's shared fill: (모양 1 가로줄 … 6 격자, 무늬 색).
    fn table_fill_pattern(&self, _document: &Self::Document, _table: TableAddress) -> Result<Option<(u8, [u8; 3])>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_fill_pattern(
        &self, _document: &mut Self::Document, _table: TableAddress, _color: Option<[u8; 3]>, _pattern: Option<(u8, [u8; 3])>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A body table's own border: (종류, 굵기, 색) as indexes into Hangul's lists.
    fn table_border(&self, _document: &Self::Document, _table: TableAddress) -> Result<(u8, u8, [u8; 3]), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_border(&self, _document: &mut Self::Document, _table: TableAddress, _border: (u8, u8, [u8; 3])) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문서 끼워 넣기: another HWP or HWPX file goes in at `at`; returns the caret after it.
    fn insert_document(&self, _document: &mut Self::Document, _at: TextPosition, _bytes: &[u8]) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A copied piece, or a sample of 모양 복사; the document stays as it is.
    fn clip_read(&self, _document: &Self::Document, _read: crate::clip_model::ClipRead<'_>) -> Result<crate::clip_model::ClipPiece, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// One clipboard edit; returns where the caret goes.
    fn clip_edit(&self, _document: &mut Self::Document, _edit: crate::clip_model::ClipEdit<'_>) -> Result<Option<crate::clip_model::ClipSpot>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문서 끼워 넣기 with Hangul's choices; returns the caret after what went in.
    fn insert_document_with(
        &self, _document: &mut Self::Document, _at: TextPosition, _documents: &[(Vec<u8>, crate::DocumentInsertOptions)],
    ) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 쪽 번호 넣기: page number controls at `at` in number shape `format`.
    fn insert_page_number_text(
        &self, _document: &mut Self::Document, _at: TextPosition, _what: crate::PageNumberText, _format: u8,
    ) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// [`Self::insert_page_number_text`] in a table cell's, nested cell's or text box's paragraph;
    /// gives the byte after what went in.
    fn insert_page_number_in(
        &self, _document: &mut Self::Document, _place: &crate::CommentParagraph, _byte: usize, _what: crate::PageNumberText, _format: u8,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Whether a body paragraph is left out of 줄 번호 (현재 문단 건너뜀).
    fn paragraph_skips_line_numbers(&self, _document: &Self::Document, _at: Paragraph) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_paragraphs_skip_line_numbers(
        &self, _document: &mut Self::Document, _section: usize, _paragraphs: std::ops::RangeInclusive<usize>, _skip: bool,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// OLE 개체 삽입: an embedded OLE object (its compound-file storage) of `width`×`height` HWP units at `at`.
    fn insert_ole_object(&self, _document: &mut Self::Document, _at: TextPosition, _storage: &[u8], _width: u32, _height: u32) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 그림 넣기·바꾸기·연결·용량 줄이기, 동영상 and 그리기마당: one edit.
    fn edit_pictures(&self, _document: &mut Self::Document, _edit: &crate::picture_edits::PictureEdit) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Every picture in the document, in order.
    fn document_pictures(&self, _document: &Self::Document) -> Vec<crate::picture_edits::DocumentPicture> {
        Vec::new()
    }

    fn picture_query(&self, _document: &Self::Document, _query: crate::picture_edits::PictureQuery) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 연결 그림 새로 고침: reads linked files; not an edit. The pictures read and the paths not found.
    fn refresh_linked_pictures(&self, _document: &mut Self::Document, _folder: Option<&std::path::Path>, _again: bool) -> (usize, Vec<String>) {
        (0, Vec::new())
    }

    /// Every OLE object directly in the body, with its storage, size and display.
    fn body_ole_objects(&self, _document: &Self::Document) -> Vec<crate::model::BodyOleObject> {
        Vec::new()
    }

    /// Whether lines the document stored go against 금칙 문자 사용자 설정.
    fn breaks_line_break_rule(&self, _document: &Self::Document) -> bool {
        false
    }

    /// 금칙 문자 사용자 설정: lays out again the paragraphs whose stored lines go against it.
    fn apply_line_break_rule(&self, _document: &mut Self::Document) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// OLE 개체 고치기: the object at `owner` keeps the storage its program saved, at `width`×`height`.
    fn replace_ole_object(&self, _document: &mut Self::Document, _owner: BodyObjectAddress, _storage: &[u8], _width: u32, _height: u32) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 속성: the OLE object at `owner` takes `width`×`height` HWP units.
    fn resize_ole_object(&self, _document: &mut Self::Document, _owner: BodyObjectAddress, _width: u32, _height: u32) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 속성 of the OLE object at `owner`.
    fn ole_object_frame(&self, _document: &Self::Document, _owner: BodyObjectAddress) -> Result<crate::model::OleFrame, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Sets the 개체 속성 of the OLE object at `owner`; false when nothing changed.
    fn set_ole_object_frame(&self, _document: &mut Self::Document, _owner: BodyObjectAddress, _frame: &crate::model::OleFrame) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 속성 of the drawing object, picture, group, equation or OLE object at `owner`.
    fn object_look(&self, _document: &Self::Document, _owner: BodyObjectAddress) -> Result<crate::ObjectLook, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The picture the shape at `owner` is filled with.
    fn object_fill_picture(&self, _document: &Self::Document, _owner: BodyObjectAddress) -> Option<Vec<u8>> {
        None
    }

    /// 이전 글상자 and 다음 글상자 the text box at `owner` is linked to.
    fn linked_text_boxes(&self, _document: &Self::Document, _owner: BodyObjectAddress) -> (Option<BodyObjectAddress>, Option<BodyObjectAddress>) {
        (None, None)
    }

    /// Applies one change to body objects; false when nothing changed.
    fn change_objects(&self, _document: &mut Self::Document, _change: &crate::ObjectChange) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 아이콘으로 표시 (or the content again) for the OLE object at `owner`.
    fn set_ole_object_icon(&self, _document: &mut Self::Document, _owner: BodyObjectAddress, _icon: bool) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 연결 (or embedded again) for the OLE object at `owner`: its storage is OLE's link object.
    fn set_ole_object_link(&self, _document: &mut Self::Document, _owner: BodyObjectAddress, _link: bool) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 메일 머지 필드 넣기: a mail merge field named `name` showing `{{name}}`; returns the caret after it.
    fn insert_mail_merge_field(&self, _document: &mut Self::Document, _at: TextPosition, _name: &str) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 메일 머지 필드 넣기 in a body table's cell; returns the caret after the field.
    fn insert_mail_merge_field_in_cell(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _name: &str,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 필드 입력: the field `spec` names at `at`; returns the caret after its text.
    fn insert_field_input(&self, _document: &mut Self::Document, _at: TextPosition, _spec: &crate::FieldInputSpec, _editable: bool) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 제목 차례 표시 (`hide` false) or 차례 숨기기 (true) at the start of `paragraph`; false when it
    /// carries that mark already.
    fn mark_contents(&self, _document: &mut Self::Document, _paragraph: Paragraph, _hide: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The body paragraphs carrying 제목 차례 표시 (`.1`) or 차례 숨기기 (`.2`), in document order.
    fn contents_marks(&self, _document: &Self::Document) -> Vec<(Paragraph, bool, bool)> {
        Vec::new()
    }

    /// The names of the mail merge fields in the body, in order.
    fn mail_merge_fields(&self, _document: &Self::Document) -> Vec<String> {
        Vec::new()
    }

    /// 메일 머지 만들기: one copy per record with each field filled, joined by page breaks, as HWPX;
    /// without `continue_pages` (쪽 번호 잇기) each record restarts the page numbers.
    fn mail_merge(&self, _document: &Self::Document, _records: &[Vec<(String, String)>], _continue_pages: bool) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_column_break(&self, _document: &mut Self::Document, _at: TextPosition) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Equal-width column count and gap (HWPUNIT) of the column region holding a body paragraph.
    fn region_columns_at(&self, _document: &Self::Document, _at: Paragraph) -> Result<(u8, PageLength), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The column width 표 만들기's 단에 맞춤 fills at a body paragraph (HWPUNIT, before the table's
    /// outer margins): the narrowest column of its columns, or the body width in one column.
    fn table_column_width_at(&self, _document: &Self::Document, _at: Paragraph) -> Result<PageLength, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn can_insert_multi_column_break(&self, _document: &Self::Document, _at: TextPosition) -> bool {
        false
    }

    fn insert_multi_column_break(
        &self, _document: &mut Self::Document, _at: TextPosition, _count: u8, _gap: PageLength,
    ) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn split_paragraph(
        &self,
        document: &mut Self::Document,
        at: TextPosition,
    ) -> Result<TextPosition, DocumentError>;

    fn check_body_format_source(&self, _: &Self::Document, _: TextPosition) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn copy_body_format(&self, _: &mut Self::Document, _: TextPosition, _: TextPosition, _: TextPosition) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 모양 복사 limited to the 글자 모양, the 문단 모양 or both.
    fn copy_body_format_parts(
        &self, _: &mut Self::Document, _: TextPosition, _: TextPosition, _: TextPosition, _: bool, _: bool,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 복사한 모양 붙이기 on a cell block (F5→Alt+C): the shapes at a body `source` onto the cells.
    fn copy_body_format_to_cells(
        &self, _: &mut Self::Document, _: TextPosition, _: &[CellParagraph], _: bool, _: bool,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// What a rectangle of cells looks like, and its looks, settings, margins and 표마당 as one edit.
    fn cells_state(&self, _: &Self::Document, _: &crate::cell_looks::CellsRange) -> Result<crate::cell_looks::CellsState, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn edit_cells(
        &self, _: &mut Self::Document, _: &crate::cell_looks::CellsRange, _: &[crate::cell_looks::CellsEdit],
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A body object's caption: its place and paragraphs, and every change to it.
    fn caption_state(
        &self, _: &Self::Document, _: BodyObjectAddress,
    ) -> Result<Option<(crate::cell_looks::CaptionPlace, Vec<String>)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn edit_caption(&self, _: &mut Self::Document, _: BodyObjectAddress, _: &crate::cell_looks::CaptionEdit) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 캡션 넣기: a caption reading `text` under a body table that has none.
    fn create_table_caption(&self, _: &mut Self::Document, _: TableAddress, _: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 캡션 넣기 on a body table, picture, equation or drawn shape that has none.
    fn create_object_caption(&self, _: &mut Self::Document, _: BodyObjectAddress, _: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn join_paragraphs(
        &self,
        document: &mut Self::Document,
        first: Paragraph,
    ) -> Result<TextPosition, DocumentError>;

    fn insert_section_break(
        &self, document: &mut Self::Document, at: TextPosition,
    ) -> Result<TextPosition, DocumentError>;

    fn page_hide_target(&self, doc: &Self::Document, page: u32) -> Result<Self::PageHideTarget, DocumentError>;
    fn set_page_hide_flags(&self, doc: &mut Self::Document, page: u32, target: &Self::PageHideTarget,
        flags: crate::PageHideFlags) -> Result<bool, DocumentError>;

    fn preview_body_page_removal(&self, document: &Self::Document, page: u32) -> Result<Self::BodyPageRemovalTarget, DocumentError>;
    fn remove_body_page(&self, document: &mut Self::Document, page: u32, plan: &Self::BodyPageRemovalTarget) -> Result<TextPosition, DocumentError>;

    fn can_remove_empty_section(&self, document: &Self::Document, at: TextPosition) -> bool;

    fn remove_empty_section(&self, document: &mut Self::Document, at: TextPosition) -> Result<TextPosition, DocumentError>;

    fn merge_section_boundary(
        &self, document: &mut Self::Document, right_section: usize,
    ) -> Result<TextPosition, DocumentError>;

    fn insert_table(
        &self,
        document: &mut Self::Document,
        at: TextPosition,
        rows: u16,
        columns: u16,
    ) -> Result<(), DocumentError>;

    /// Each cell's (row, column, [left, right, top, bottom] drawn) of a body table, if known.
    fn table_cell_edges(&self, _document: &Self::Document, _table: TableAddress) -> Option<Vec<(u16, u16, [bool; 4])>> {
        None
    }

    /// The colour of a body table's cell lines, when it is not black.
    /// Each cell's (row, column, [left, right, top, bottom]) lines: kind, width in hundredths of a
    /// millimetre, colour.
    fn table_cell_lines(&self, _document: &Self::Document, _table: TableAddress) -> Option<Vec<(u16, u16, [(u8, u16, [u8; 3]); 4])>> {
        None
    }

    fn table_line_color(&self, _document: &Self::Document, _table: TableAddress) -> Option<[u8; 3]> {
        None
    }

    /// Inserts a 메모 at a body caret.
    fn insert_memo(&self, _document: &mut Self::Document, _at: TextPosition, _text: &str, _author: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Inserts an empty 누름틀 at a body caret, with `guide` as its prompt text.
    fn insert_input_field(&self, _document: &mut Self::Document, _at: TextPosition, _guide: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Links a run of body text in one paragraph to an http or https address (하이퍼링크).
    fn insert_hyperlink(&self, _document: &mut Self::Document, _range: TextRange, _uri: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 미리 보기 이미지 저장: the PNG the next save writes as the file's preview picture.
    fn set_preview_png(&self, _document: &mut Self::Document, _png: Vec<u8>) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 인터넷 문서: the document as one HTML page.
    fn export_html(&self, _document: &Self::Document, _title: &str) -> Option<String> {
        None
    }

    /// The document as HWPX for a copy in another format, also when HWPX cannot hold all of it.
    fn conversion_hwpx(&self, _document: &Self::Document) -> Option<Vec<u8>> {
        None
    }

    /// `part` of the document in `bytes` (HWP, HWPX, HWPML or Hangul 97) as a file of its own.
    fn document_copy(&self, _bytes: &[u8], _part: &crate::CopyPart, _format: DocumentFormat) -> Option<Vec<u8>> {
        None
    }

    /// 개체 설명문 of a body picture, table or drawing object.
    fn body_object_description(&self, _document: &Self::Document, _object: crate::BodyObjectAddress) -> Option<String> {
        None
    }

    /// The hyperlink on a body picture or drawing object: where it leads, its 대상 종류 and 여는
    /// 방법 (0 현재 탭으로, 1 새 탭으로, 2 새 창으로).
    fn body_object_link(&self, _document: &Self::Document, _object: crate::BodyObjectAddress) -> Option<(String, u32, u8)> {
        None
    }

    /// The link command on a body picture or drawing object, or with `child` on that direct
    /// child of a body group; a group's own is the one all its objects share.
    fn body_object_link_command(&self, _document: &Self::Document, _object: crate::BodyObjectAddress, _child: Option<usize>) -> Option<String> {
        None
    }

    /// 하이퍼링크 on a chosen picture or drawing object (on a group, every object in it):
    /// `command` as Hangul's dialog stores it, `None` takes the link away. Whether it changed.
    fn set_object_link(&self, _document: &mut Self::Document, _object: crate::BodyObjectAddress, _command: Option<&str>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Whether page point (`x`, `y`) holds a 하이퍼링크's text or a 하이퍼링크로 연결 상호 참조.
    fn link_under_point(&self, _document: &Self::Document, _page_index: u32, _x: f64, _y: f64) -> bool {
        false
    }

    /// XML 문서: the schema streams an XML form document carries.
    fn xml_form_streams(&self, _document: &Self::Document) -> Option<crate::document_reading::XmlFormStreams> { None }

    /// XML 문서: every 누름틀 in document order.
    fn xml_form_fields(&self, _document: &Self::Document) -> Vec<crate::document_reading::XmlFormField> { Vec::new() }

    /// XML 문서: applies `edits` as one change, or nothing; true when the document changed.
    fn edit_xml_form(&self, _document: &mut Self::Document, _edits: &[crate::document_reading::XmlFormEdit]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The body in reading order, for 점자로 바꾸기 and DAISY로 저장하기.
    fn reading_content(&self, _document: &Self::Document) -> Result<crate::document_reading::ReadingContent, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// DAISY 스타일 가져오기: adds the styles the document lacks; returns how many.
    fn add_reading_styles(&self, _document: &mut Self::Document, _styles: &[crate::document_reading::ReadingStyle]) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The web addresses linked in a body paragraph, with their byte ranges.
    /// 문서 연결: the next document's path; `None` without a link.
    fn linked_document(&self, _document: &Self::Document) -> Result<Option<String>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문서 연결: links to `path` (`None` removes the link); true when it changed.
    fn set_linked_document(&self, _document: &mut Self::Document, _path: Option<&str>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 호환 문서: the program the document keeps compatible with.
    fn compatible_program(&self, _document: &Self::Document) -> Result<CompatibleProgram, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 호환 문서: chooses `program`; true when it changed.
    fn set_compatible_program(&self, _document: &mut Self::Document, _program: CompatibleProgram) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문서 정보 › 문서 요약: 제목, 주제, 지은이, 키워드, 설명, 날짜, and whether they can change.
    fn document_summary(&self, _document: &Self::Document) -> Result<([String; 6], bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Replaces the six summary strings; true when they changed.
    fn set_document_summary(&self, _document: &mut Self::Document, _values: &[String; 6]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문서 정보 › 글꼴 정보: every font the document names.
    fn document_fonts(&self, _document: &Self::Document) -> Result<Vec<DocumentFont>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문서 정보 › 그림 정보: every picture file the document holds or links to.
    fn document_picture_files(&self, _document: &Self::Document) -> Result<Vec<DocumentPictureFile>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 문서 정보 › 사용자 지정: the document's own name and value pairs.
    fn custom_properties(&self, _document: &Self::Document) -> Result<Vec<(String, String)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Replaces the 사용자 지정 pairs; true when they changed.
    fn set_custom_properties(&self, _document: &mut Self::Document, _properties: &[(String, String)]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 한글 문서(*.hwp) 압축 저장 for the next HWP save; true when it changed. Not an edit.
    fn set_hwp_compression(&self, _document: &mut Self::Document, _compressed: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 마지막 저장한 사람: who saved the document last, as its file holds it.
    fn document_last_saved_by(&self, _document: &Self::Document) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The 제목 an empty 제목 takes when the document is saved (the first body text).
    fn summary_title_from_body(&self, _document: &Self::Document) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Stamps 마지막 저장한 사람 `user`, the modified time `now` (FILETIME ticks, UTC) and a
    /// missing created time before a save; true when something changed. Not an edit.
    fn stamp_save(&self, _document: &mut Self::Document, _user: &str, _now: u64) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Gives a document just made the created time `now` (FILETIME ticks, UTC). Not an edit.
    fn stamp_created(&self, _document: &mut Self::Document, _now: u64) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 사용자 정보 fields show `shown` (command, text) anew; true when one changed.
    fn refresh_user_info_fields(&self, _document: &mut Self::Document, _shown: &[(String, String)]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 주석 모양 of a section: its 각주 모양, or 미주 모양 when `endnote`.
    fn note_shape(&self, _document: &Self::Document, _section: usize, _endnote: bool) -> Option<crate::NoteShape> {
        None
    }

    /// 주석 모양 설정, each change for one section or every section (`None`), as one edit; renumbers and restyles every
    /// note of the kind. True when something changed.
    fn set_note_shapes(&self, _document: &mut Self::Document, _changes: &[(Option<usize>, bool, crate::NoteShape)]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 쪽 테두리/배경 of a section, as Hangul 2024's dialog shows it; `None` when it cannot be read.
    fn page_border_setting(&self, _document: &Self::Document, _section: usize) -> Option<crate::PageBorderSetting> {
        None
    }

    /// 쪽 테두리/배경's 설정 for one section or every section (`None`), as one edit; false when nothing changed.
    fn set_page_border_setting(
        &self, _document: &mut Self::Document, _section: Option<usize>, _setting: &crate::PageBorderSetting,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_hyperlinks(&self, _document: &Self::Document, _paragraph: Paragraph) -> Result<Vec<(Range<usize>, String)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// As [`Self::insert_hyperlink`], in 환경 설정's 하이퍼링크 글자 모양.
    /// 하이퍼링크 글자 모양's 문서 전체 적용 and 열어 본 링크: linked text at `ranges` takes `look`.
    fn restyle_hyperlinks(&self, _document: &mut Self::Document, _ranges: &[TextRange], _look: crate::HyperlinkLook) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_hyperlink_with_look(
        &self, document: &mut Self::Document, range: TextRange, uri: &str, look: crate::HyperlinkLook,
    ) -> Result<(), DocumentError> {
        if look == crate::HyperlinkLook::default() { self.insert_hyperlink(document, range, uri) } else { Err(DocumentError::Unsupported) }
    }

    /// Inserts a 양식 개체 at a body caret; `kind` follows Hangul's menu (0 명령 단추 … 4 입력 상자).
    fn insert_shape(&self, _document: &mut Self::Document, _at: TextPosition, _kind: u8, _size: (PageLength, PageLength), _offset: (PageLength, PageLength), _text: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_form_object(&self, _document: &mut Self::Document, _at: TextPosition, _kind: u8) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 새 번호로 시작 at a body caret; `kind`: 0 쪽, 1 각주, 2 미주, 3 그림, 4 표, 5 수식 번호.
    fn insert_new_number(&self, _document: &mut Self::Document, _at: TextPosition, _kind: u8, _start: u16) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 글자 겹치기's 넣기: a 글자 겹치기 control in place of `range`, holding the letters, shape
    /// (0 … 13), stored size step and 모양 안에 글자 겹치기 of `ModifyData::CharOverlap`.
    fn insert_char_overlap(&self, _document: &mut Self::Document, _range: TextRange, _chars: &str, _shape: u8, _size: i8, _inside: bool) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Where each 글자 겹치기 of a body paragraph sits; the caret there is right after it.
    fn body_char_overlaps(&self, _document: &Self::Document, _paragraph: Paragraph) -> Vec<TextPosition> {
        Vec::new()
    }

    /// Removes the 글자 겹치기 right before the caret `at`; the text stays.
    fn delete_char_overlap(&self, _document: &mut Self::Document, _at: TextPosition) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Each 글자 겹치기 of a cell, text box, 머리말/꼬리말 or 각주/미주 paragraph: the byte the caret
    /// stands at right after it and its `ModifyData::CharOverlap`.
    fn story_char_overlaps(&self, _document: &Self::Document, _paragraph: crate::StoryParagraph) -> Vec<(usize, crate::ModifyData)> {
        Vec::new()
    }

    /// 글자 겹치기's 넣기 in a story paragraph in place of `bytes`; gives the caret byte after it.
    fn insert_story_char_overlap(
        &self, _document: &mut Self::Document, _paragraph: crate::StoryParagraph, _bytes: std::ops::Range<usize>,
        _chars: &str, _shape: u8, _size: i8, _inside: bool,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 고치기 (`Some`) or removal (`None`) of the 글자 겹치기 right before the story caret byte `at`.
    fn change_story_char_overlap(
        &self, _document: &mut Self::Document, _paragraph: crate::StoryParagraph, _at: usize, _change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing with the body caret in front of the 글자 겹치기 at `at`: `text` goes in front of it.
    fn type_before_char_overlap(&self, _document: &mut Self::Document, _at: TextPosition, _text: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Whether body paragraph `paragraph` begins with a table, with a caret place before it.
    fn paragraph_starts_with_table(&self, _document: &Self::Document, _paragraph: Paragraph) -> bool {
        false
    }

    /// 색인 표시 at a body position, kept in the document as Hangul keeps it.
    fn add_body_index_mark(&self, _document: &mut Self::Document, _at: TextPosition, _first: &str, _second: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Every 색인 표시 in the body: 첫 번째 낱말 and 두 번째 낱말.
    fn body_index_marks(&self, _document: &Self::Document) -> Vec<(String, String)> {
        Vec::new()
    }

    /// 감추기 flags of a body paragraph: header, footer, master page, border, fill, page number.
    fn paragraph_page_hide(&self, _document: &Self::Document, _paragraph: Paragraph) -> [bool; 6] {
        [false; 6]
    }

    /// Puts 감추기 in a body paragraph; all false takes it away. False when nothing changes.
    fn set_paragraph_page_hide(&self, _document: &mut Self::Document, _paragraph: Paragraph, _flags: [bool; 6]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing with the caret in front of the table that begins `paragraph`: `text` goes before it.
    fn type_before_table(&self, _document: &mut Self::Document, _paragraph: Paragraph, _text: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing in front of the 글자 겹치기 at caret byte `at` of a story paragraph; gives the caret
    /// byte, still in front of it.
    fn type_before_story_char_overlap(
        &self, _document: &mut Self::Document, _paragraph: crate::StoryParagraph, _at: usize, _text: &str,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The letters of a story paragraph (a merged cell by its first row and column).
    fn story_paragraph_text(&self, _document: &Self::Document, _paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A story paragraph holding 글자 겹치기 and no other control, as the edit box shows it: its
    /// text with [`crate::OVERLAP_MARK`] where each one stands.
    fn story_overlap_text(&self, _document: &Self::Document, _paragraph: crate::StoryParagraph) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Applies the edit box's text for [`Self::story_overlap_text`]; false when nothing changed.
    fn replace_story_overlap_text(
        &self, _document: &mut Self::Document, _paragraph: crate::StoryParagraph, _original: &str, _edited: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Each 글자 겹치기 of a nested table's cell paragraph: the caret byte right after it and its values.
    fn nested_cell_char_overlaps(&self, _document: &Self::Document, _address: &crate::NestedCellAddress) -> Vec<(usize, crate::ModifyData)> {
        Vec::new()
    }

    /// 글자 겹치기's 넣기 in a nested table's cell in place of `bytes`; gives the caret byte after it.
    fn insert_nested_cell_char_overlap(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _bytes: std::ops::Range<usize>,
        _chars: &str, _shape: u8, _size: i8, _inside: bool,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 고치기 (`Some`) or removal (`None`) of the 글자 겹치기 right before a nested cell caret byte `at`.
    fn change_nested_cell_char_overlap(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _at: usize, _change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing in front of the 글자 겹치기 right before nested cell caret byte `at`; gives the caret
    /// byte, still in front of it.
    fn type_before_nested_cell_char_overlap(
        &self, _document: &mut Self::Document, _address: &crate::NestedCellAddress, _at: usize, _text: &str,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The caret drawn in front of and after the 글자 겹치기 right before `caret` (the caret drawn
    /// at its position), in the body or a story.
    fn char_overlap_caret_sides(&self, _document: &Self::Document, _caret: BodyCaretRect) -> Option<(BodyCaretRect, BodyCaretRect)> {
        None
    }

    /// 덧말 넣기: `ruby.main` with `ruby.ruby` over (or under) it in place of `range`.
    fn insert_ruby(&self, _document: &mut Self::Document, _range: TextRange, _ruby: &crate::BodyRuby) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 덧말 고치기 (`Some`) or 덧말 지우기 (`None`, the 본말 stays as text) for the 덧말 at `at`;
    /// returns the caret after it.
    fn change_ruby(&self, _document: &mut Self::Document, _at: TextPosition, _ruby: Option<&crate::BodyRuby>) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Each 덧말 in a body paragraph: where it sits and its texts.
    fn body_rubies(&self, _document: &Self::Document, _paragraph: Paragraph) -> Vec<(TextPosition, crate::BodyRuby)> {
        Vec::new()
    }

    /// 덧말 넣기 in a body table's cell, in place of `range`; returns the caret, at the 덧말.
    fn insert_cell_ruby(
        &self, _document: &mut Self::Document, _range: crate::CellTextRange, _ruby: &crate::BodyRuby,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 덧말 고치기 (`Some`) or 지우기 (`None`) for the 덧말 at a cell caret; returns the caret after it.
    fn change_cell_ruby(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _ruby: Option<&crate::BodyRuby>,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Each 덧말 in a cell paragraph: where it sits and its texts.
    fn cell_rubies(&self, _document: &Self::Document, _paragraph: crate::CellParagraph) -> Vec<(crate::CellTextPosition, crate::BodyRuby)> {
        Vec::new()
    }

    /// The fields of a cell paragraph (a 상호 참조, 누름틀, 하이퍼링크 …) in order: their bytes,
    /// whether the caret steps over each one whole, and Hangul's name for it.
    fn cell_fields(&self, _document: &Self::Document, _paragraph: crate::CellParagraph) -> Vec<(std::ops::Range<usize>, bool, &'static str)> {
        Vec::new()
    }

    /// 지움 for the field right before (`back`, BackSpace) or after (Delete) a cell caret: it goes
    /// with its text; returns the caret, where the field began.
    fn delete_cell_field(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _back: bool,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing with the cell caret inside the edge of a 누름틀 or 하이퍼링크: the start of the field
    /// beginning at `at` (`at_start`) or the end of the one ending there; the text becomes the
    /// field's. Returns the caret after it.
    fn type_into_cell_field(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _at_start: bool, _text: &str,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 덧말을 지움 (Backspace after or Delete before it): the 덧말 at `at` goes with its 본말.
    fn delete_ruby(&self, _document: &mut Self::Document, _at: TextPosition) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing with the caret right before the 덧말 at `at`: `text` goes in front of it (typing
    /// right after it is a plain text replacement at `at`).
    fn type_before_ruby(&self, _document: &mut Self::Document, _at: TextPosition, _text: &str) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The caret drawn before and after the 덧말 at `at`, which share one text position.
    fn ruby_caret_sides(&self, _document: &Self::Document, _at: TextPosition) -> Option<(BodyCaretRect, BodyCaretRect)> {
        None
    }

    /// 덧말을 지움 at a cell caret: the 덧말 at `at` goes with its 본말.
    fn delete_cell_ruby(&self, _document: &mut Self::Document, _at: crate::CellTextPosition) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Typing with the cell caret right before the 덧말 at `at`: `text` goes in front of it;
    /// returns the caret, still before the 덧말.
    fn type_before_cell_ruby(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _text: &str,
    ) -> Result<crate::CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The cell caret drawn before and after the 덧말 at `at`.
    fn cell_ruby_caret_sides(&self, _document: &Self::Document, _at: crate::CellTextPosition) -> Option<(BodyCaretRect, BodyCaretRect)> {
        None
    }

    /// 고치기 (Ctrl+N,K): the control Hangul would edit from the body caret `at`.
    fn modify_target(&self, _document: &Self::Document, _at: TextPosition) -> Option<crate::ModifyTarget> {
        None
    }

    /// What 고치기's dialog shows for a 하이퍼링크, 누름틀, 글자 겹치기, 색인 표시 or 숨은 설명.
    fn modify_data(&self, _document: &Self::Document, _object: crate::BodyObjectAddress) -> Option<crate::ModifyData> {
        None
    }

    /// 고치기 for that control: it takes `data`; false when nothing changed.
    fn set_modify_data(&self, _document: &mut Self::Document, _object: crate::BodyObjectAddress, _data: &crate::ModifyData) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Takes the 색인 표시 or 숨은 설명 at `object` away, the text around it staying (Hangul's
    /// Delete on it, or 숨은 설명 지우기).
    fn delete_marked_control(&self, _document: &mut Self::Document, _object: crate::BodyObjectAddress) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 숨은 설명's editing screen: the paragraphs of the 숨은 설명 at `object` as a document of
    /// their own (the document's looks, the paper of the comment's section), encoded.
    fn hidden_comment_story(&self, _document: &Self::Document, _object: crate::BodyObjectAddress) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Closing 숨은 설명's editing screen: the 숨은 설명 at `object` takes the paragraphs of
    /// `story`, what [`Self::hidden_comment_story`] gave, edited there.
    fn set_hidden_comment_story(&self, _document: &mut Self::Document, _object: crate::BodyObjectAddress, _story: &[u8]) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 입력 > 주석 > 숨은 설명: a new, empty 숨은 설명 at the body caret `at`, stored as Hangul
    /// stores one; gives it, for its editing screen.
    fn insert_hidden_comment(&self, _document: &mut Self::Document, _at: TextPosition) -> Result<crate::ModifyTarget, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Each 숨은 설명 of a body, table cell, text box, 머리말/꼬리말, note or nested cell paragraph:
    /// the byte the caret stands at right after it and its control index.
    fn hidden_comments_in(&self, _document: &Self::Document, _paragraph: &crate::CommentParagraph) -> Vec<(usize, usize)> {
        Vec::new()
    }

    /// Where the caret before `byte` of a paragraph in the body, a cell, a text box or a note is drawn.
    fn place_caret_rect(&self, _document: &Self::Document, _place: &crate::CommentParagraph, _byte: usize) -> Option<crate::BodyCaretRect> {
        None
    }

    /// 입력 > 주석 > 숨은 설명 at `byte` of `paragraph`: a new, empty 숨은 설명 stored as Hangul
    /// stores one; gives its control index.
    fn insert_hidden_comment_in(&self, _document: &mut Self::Document, _paragraph: &crate::CommentParagraph, _byte: usize) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// [`Self::hidden_comment_story`] for a 숨은 설명 anywhere.
    fn hidden_comment_story_in(&self, _document: &Self::Document, _comment: &crate::HiddenCommentAddress) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// [`Self::set_hidden_comment_story`] for a 숨은 설명 anywhere.
    fn set_hidden_comment_story_in(&self, _document: &mut Self::Document, _comment: &crate::HiddenCommentAddress, _story: &[u8]) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A 숨은 설명 anywhere taken away with what it holds; the text stays.
    fn delete_hidden_comment_in(&self, _document: &mut Self::Document, _comment: &crate::HiddenCommentAddress) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Every 바탕쪽 and 머리말/꼬리말 of the document.
    fn document_stories(&self, _document: &Self::Document) -> crate::DocumentStories {
        Default::default()
    }

    /// The 바탕쪽 drawn on a page (from 0), its section's own or one it goes on with.
    fn page_master(&self, _document: &Self::Document, _page: u32) -> Option<crate::MasterPageInfo> {
        None
    }

    /// The 머리말 or 꼬리말 drawn on a page, whatever it holds.
    fn shown_header_footer(&self, _document: &Self::Document, _page: u32, _kind: crate::HeaderFooterKind) -> Option<crate::HeaderFooterAddress> {
        None
    }

    /// The editing screen of a whole 바탕쪽 or 머리말/꼬리말.
    fn story_screen(&self, _document: &Self::Document, _story: crate::EditedStory, _page: u32) -> Result<crate::StoryScreen, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The text box drawn at a point of a page, in a group and in a turned one too.
    fn text_box_at(&self, _document: &Self::Document, _page: u32, _x: f64, _y: f64) -> Option<crate::TextBoxPlace> {
        None
    }

    /// The place of the text box that is an object, or of the first one in a group.
    fn text_box_of(&self, _document: &Self::Document, _path: &crate::ObjectPath) -> Option<crate::TextBoxPlace> {
        None
    }

    /// The editing screen of the 각주 or 미주 at `place`; with `typed`, what its open screen holds
    /// now, only the page behind it and the note's place there.
    fn note_screen(
        &self, _document: &Self::Document, _place: &crate::annotations::ControlPlace, _page: u32, _typed: Option<&[u8]>,
    ) -> Result<crate::StoryScreen, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Moves the body of an editing screen's own document; the story stays as it is.
    fn set_story_area(&self, _document: &mut Self::Document, _area: [u32; 4]) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// One change of the document's 바탕쪽; gives the one it made or changed.
    fn change_master_pages(&self, _document: &mut Self::Document, _change: crate::MasterPageChange) -> Result<Option<crate::EditedStory>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A new 머리말/꼬리말 in one of the 마당 layouts, whatever else its section holds.
    fn create_story_header_footer(
        &self, _document: &mut Self::Document, _section: usize, _kind: crate::HeaderFooterKind, _pages: crate::HeaderFooterPages,
        _template: crate::HeaderFooterTemplate,
    ) -> Result<crate::HeaderFooterAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 쪽 번호 넣기 (or 전체 쪽수) at a body caret; gives the caret after it.
    fn insert_page_number(&self, _document: &mut Self::Document, _at: TextPosition, _total: bool) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// What 상호 참조 can refer to: 표, 그림, 수식, 각주, 미주, 개요 headings and 책갈피.
    fn cross_reference_targets(&self, _document: &Self::Document) -> Vec<crate::CrossReferenceTarget> {
        Vec::new()
    }

    /// What another Hangul file offers 상호 참조 when its 파일 picks it (the targets that have
    /// their ID already), read without opening it as a document.
    fn cross_reference_targets_in_file(&self, _bytes: &[u8]) -> Result<Vec<crate::CrossReferenceTarget>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Makes every 상호 참조 show what its target is now (its page, number, text or 위/아래), as
    /// Hangul 2024 does when a document opens, is saved or is printed. Returns each change: where
    /// the shown text started before any of them, and its length in bytes before and after.
    fn refresh_cross_references(&self, _document: &mut Self::Document) -> Vec<(TextPosition, usize, usize)> {
        Vec::new()
    }

    /// 상호 참조's 넣기: a reference to `target` of `kind` showing `content` as `shown` at `at`,
    /// with 하이퍼링크로 연결 when `link`; returns the caret after it.
    #[allow(clippy::too_many_arguments)]
    fn insert_cross_reference(
        &self, _document: &mut Self::Document, _at: TextPosition, _kind: u8, _content: u8, _target: &str, _shown: &str, _link: bool, _open: u8,
    ) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 상호 참조's 넣기 at `byte` of a table cell's or 글상자's paragraph; gives the caret byte after it.
    #[allow(clippy::too_many_arguments)]
    fn insert_story_cross_reference(
        &self, _document: &mut Self::Document, _paragraph: crate::StoryParagraph, _byte: usize, _kind: u8, _content: u8, _target: &str,
        _shown: &str, _link: bool, _open: u8,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The folder of the document's file: a 상호 참조 path starting with `.` is read from there.
    fn set_reference_folder(&self, _document: &Self::Document, _folder: Option<&std::path::Path>) {}

    /// 클릭 at page point (`x`, `y`): the 하이퍼링크로 연결 상호 참조 there (where it starts)
    /// and where its target stands: here, gone, or in the other document it names.
    fn linked_cross_reference_at_point(
        &self, _document: &Self::Document, _page_index: u32, _x: f64, _y: f64,
    ) -> Option<(TextPosition, crate::ReferencePlace)> {
        None
    }

    /// The 차례 표식 right after the body caret `at` inside its paragraph (`true` for 제목 차례 표시).
    fn contents_mark_at(&self, _document: &Self::Document, _at: TextPosition) -> Option<bool> {
        None
    }

    /// Removes the 차례 표식 right after the body caret `at`; false when there is none.
    fn remove_contents_mark(&self, _document: &mut Self::Document, _at: TextPosition) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 조판 부호 지우기: removes the kinds whose bit is set (각주, 그림, 새 번호, 수식, 양식 개체, 하이퍼링크) in the range or the whole body; true when something went.
    fn remove_control_codes(&self, _document: &mut Self::Document, _range: Option<(TextPosition, TextPosition)>, _kinds: u8) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 글자 바꾸기 over a body selection: each character changes one for one and keeps its shape;
    /// true when something changed.
    fn convert_characters(
        &self, _document: &mut Self::Document, _start: TextPosition, _end: TextPosition, _conversion: CharacterConversion,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 글자 바꾸기 in a body table's cells; true when something changed.
    fn convert_cell_characters(
        &self, _document: &mut Self::Document, _span: &CellConversionSpan, _conversion: CharacterConversion,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 한글로 바꾸기: every replacement as one edit; true when something changed.
    fn replace_characters(&self, _document: &mut Self::Document, _replacements: &[CharacterReplacement]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The paragraphs a block reaches in text order, as 한글로 바꾸기 visits them: the block's own
    /// text, then the cells, text boxes, 머리말/꼬리말 and 각주/미주 it holds.
    fn conversion_paragraphs(&self, _document: &Self::Document, _scope: &ConversionScope) -> Result<Vec<ConversionParagraph>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 한글로 바꾸기 in any paragraph [`Self::conversion_paragraphs`] lists, as one edit; true when
    /// something changed.
    fn replace_story_characters(&self, _document: &mut Self::Document, _replacements: &[StoryCharacterReplacement]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The character and paragraph shape where `target` starts, in the body or any other story.
    fn text_look(&self, _document: &Self::Document, _target: &crate::text_format::FormatTarget) -> Result<crate::text_format::TextLook, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Changes the shapes of everything a request reaches, as one edit; false when nothing changed.
    fn format_text(&self, _document: &mut Self::Document, _request: &crate::text_format::FormatRequest) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Every paragraph a target reaches, with the bytes taken.
    fn format_places(&self, _document: &Self::Document, _target: &crate::text_format::FormatTarget) -> Result<Vec<(ConversionPlace, Range<usize>)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Every run of highlighted text in the body and in body tables' cells, in text order.
    fn highlighted_runs(&self, _document: &Self::Document) -> Vec<(crate::DocumentSourceLocation, Range<usize>)> {
        Vec::new()
    }

    /// 탭 넣기 (`add`) or 탭 빼기 at the start of every paragraph, as one edit; false when none changed.
    fn tab_paragraphs(&self, _document: &mut Self::Document, _places: &[ConversionPlace], _add: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 스타일마당: puts a set of paragraph styles over the document's, as one edit.
    fn apply_style_set(&self, _document: &mut Self::Document, _entries: &[crate::text_format::StyleSetEntry]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The first seven levels of a numbering the document defines (ids count from 1).
    fn numbering_spec(&self, _document: &Self::Document, _id: u16) -> Option<crate::text_format::NumberingSpec> {
        None
    }

    /// The document's picture bullets: each one's id and its stored picture.
    fn picture_bullets(&self, _document: &Self::Document) -> Vec<(u16, Vec<u8>)> {
        Vec::new()
    }

    /// Puts an object or field in a paragraph outside the body, as one edit; the byte after it.
    fn insert_in_story(
        &self, _document: &mut Self::Document, _place: &ConversionPlace, _byte: usize, _object: &crate::text_format::StoryObject,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 선택's 지우기: removes the body objects at `objects` as one edit.
    fn delete_body_objects(&self, _document: &mut Self::Document, _objects: &[BodyObjectAddress]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 묶기: the floating objects at `objects` become one group, as one edit; its address.
    fn group_body_objects(&self, _document: &mut Self::Document, _objects: &[BodyObjectAddress]) -> Result<BodyObjectAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 풀기: the group at `object` becomes its children again, as one edit; their addresses.
    fn ungroup_body_object(&self, _document: &mut Self::Document, _object: BodyObjectAddress) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 선택's drawing objects on `page` (drawing objects, pictures and groups), with their
    /// bounds and whether each is a group.
    fn page_drawing_objects(&self, _document: &Self::Document, _page: u32) -> Vec<(BodyObjectAddress, crate::PageRect, bool)> {
        Vec::new()
    }

    /// What a body object is for the pointer: its kind, size, turn and what may be done to it.
    fn object_geometry(&self, _document: &Self::Document, _object: BodyObjectAddress) -> Option<crate::object_geometry::ObjectGeometry> {
        None
    }

    /// The points of an unturned line, 연결선, 다각형 or 곡선 on the paper, and whether it is closed.
    fn object_points(&self, _document: &Self::Document, _object: BodyObjectAddress) -> Option<(Vec<(i32, i32)>, bool)> {
        None
    }

    /// The drawing objects in the groups of a page: the group, the number a 연결선 end names one by
    /// and its box.
    fn group_leaf_places(&self, _document: &Self::Document, _page: u32) -> Vec<(BodyObjectAddress, usize, crate::PageRect)> {
        Vec::new()
    }

    /// One move, resize, turn, reshape or drawing of body objects; the objects to choose after it.
    fn edit_object_geometry(&self, _document: &mut Self::Document, _edit: &crate::object_geometry::ObjectEdit) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 보호하기 on one object, or with None (and `locked` false) every protected object.
    fn set_object_lock(&self, _document: &mut Self::Document, _object: Option<BodyObjectAddress>, _locked: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// How many body objects are protected.
    fn locked_object_count(&self, _document: &Self::Document) -> usize {
        0
    }

    /// How many of each 조판 부호 지우기 kind the body holds.
    fn control_code_counts(&self, _document: &Self::Document) -> [usize; 6] {
        [0; 6]
    }

    /// 문자열을 표로 over complete body paragraphs; `keep_delimiter` is 구분자 유지.
    fn convert_tabular_text(
        &self, _document: &mut Self::Document, _start: TextPosition, _end: TextPosition, _delimiter: &crate::TableDelimiter,
        _keep_delimiter: bool,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 표를 문자열로; returns the caret, at the end of the last row as in Hangul.
    fn convert_table_to_text(&self, _document: &mut Self::Document, _table: TableAddress, _delimiter: &crate::TableDelimiter) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Creates one table and returns its current address, dimensions, and exact width.
    /// On failure the open document retains its original contents.
    fn prepare_plain_rectangle_cut(&self, _: &Self::Document, _: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn remove_plain_rectangle_for_cut(&self, _: &mut Self::Document, _: BodyObjectAddress, _: &crate::PlainRectangleFragment)
        -> Result<TextPosition, DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn extract_plain_rectangle_fragment(&self, _: &Self::Document, _: BodyObjectAddress)
        -> Result<crate::PlainRectangleFragment, DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn insert_plain_rectangle_fragment(&self, _: &mut Self::Document, _: TextPosition, _: &crate::PlainRectangleFragment)
        -> Result<(), DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn extract_plain_table_fragment(&self, _: &Self::Document, _: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn prepare_plain_table_cut(&self, _: &Self::Document, _: TableAddress)
        -> Result<crate::PlainTableFragment, DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn remove_plain_table_for_cut(&self, _: &mut Self::Document, _: TableAddress, _: &crate::PlainTableFragment)
        -> Result<TextPosition, DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn insert_plain_table_fragment(&self, _: &mut Self::Document, _: TextPosition, _: &crate::PlainTableFragment)
        -> Result<(), DocumentError>
    {
        Err(DocumentError::Unsupported)
    }

    fn insert_table_with_width(
        &self,
        document: &mut Self::Document,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<(TableAddress, TableDimensions, PageLength), DocumentError>;

    /// Creates a table as [`Self::insert_table_with_width`] does, with 표 만들기's 높이 (the whole
    /// table's height) and 글자처럼 취급 applied in the same edit.
    fn insert_table_with_layout(
        &self, document: &mut Self::Document, at: TextPosition, rows: u16, columns: u16, width: PageLength,
        height: Option<PageLength>, placement: crate::TablePlacement,
    ) -> Result<(TableAddress, TableDimensions, PageLength), DocumentError> {
        if height.is_none() && placement == crate::TablePlacement::default() {
            return self.insert_table_with_width(document, at, rows, columns, width);
        }
        Err(DocumentError::Unsupported)
    }

    fn make_body_png_inline(
        &self, _document: &mut Self::Document, _owner: BodyObjectAddress,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn floating_png_placement(
        &self, _document: &Self::Document, _owner: BodyObjectAddress,
    ) -> Result<crate::floating_picture_editing::FloatingPicturePlacement, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Moves, reorders or changes the text side of a direct floating PNG. Returns whether it changed.
    fn edit_floating_png(
        &self, _document: &mut Self::Document, _owner: BodyObjectAddress,
        _edit: crate::floating_picture_editing::FloatingPictureEdit,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn rectangle_size(
        &self, _document: &Self::Document, _page: u32, _owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn resize_rectangle(
        &self, _: &mut Self::Document, _: crate::RectangleSelection, _: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn resize_rectangle_axis(
        &self, _document: &mut Self::Document, _selection: crate::RectangleSelection,
        _axis: crate::RectangleAxis, _extent: PageLength,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn inline_png_size(
        &self, _document: &Self::Document, _owner: BodyObjectAddress,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn resize_inline_png(
        &self, _document: &mut Self::Document, _owner: BodyObjectAddress, _size: (PageLength, PageLength),
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn inline_png_for_cut(&self, _document: &Self::Document, _owner: BodyObjectAddress) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn remove_cut_inline_png(
        &self, _document: &mut Self::Document, _owner: BodyObjectAddress, _png: &[u8],
    ) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 수식 at `byte` of a body, cell, text box, 머리말/꼬리말, note or nested cell paragraph; its
    /// control index.
    fn insert_equation_in(&self, _document: &mut Self::Document, _place: &crate::CommentParagraph, _byte: usize, _script: &str) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The equation at `path` takes `script`, or goes away with `None`. False when nothing changed.
    fn set_equation_script(&self, _document: &mut Self::Document, _path: &crate::ObjectPath, _script: Option<&str>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn equation_script(&self, _document: &Self::Document, _path: &crate::ObjectPath) -> Option<String> {
        None
    }

    /// A new 차트 or 글맵시 of `width`×`height` (HWPUNIT) where text goes; its control index.
    fn insert_drawn_content(
        &self, _document: &mut Self::Document, _place: &crate::CommentParagraph, _byte: usize, _content: &crate::DrawnContent,
        _width: u32, _height: u32,
    ) -> Result<usize, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The 차트 or 글맵시 at `path`.
    fn drawn_content(&self, _document: &Self::Document, _path: &crate::ObjectPath) -> Option<crate::DrawnContent> {
        None
    }

    /// The 차트 or 글맵시 at `path` becomes `content`. False when nothing changed.
    fn set_drawn_content(&self, _document: &mut Self::Document, _path: &crate::ObjectPath, _content: &crate::DrawnContent) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The text of a rectangle of cells by row and column.
    fn cells_text(&self, _document: &Self::Document, _at: &crate::cell_looks::CellsRange) -> Result<Vec<Vec<String>>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The equations right at `byte` of a paragraph, in order.
    fn equations_at(&self, _document: &Self::Document, _place: &crate::CommentParagraph, _byte: usize) -> Vec<crate::ObjectPath> {
        Vec::new()
    }

    fn insert_clipboard_equation(
        &self, _document: &mut Self::Document, _at: TextPosition, _format: DocumentFormat, _script: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_inline_png(
        &self, document: &mut Self::Document, at: TextPosition, width: PageLength, height: PageLength, png: &[u8],
    ) -> Result<(), DocumentError>;

    fn header_footers(&self, document: &Self::Document, section: usize) -> Result<Vec<HeaderFooterAddress>, DocumentError>;

    fn page_header_footer(
        &self, _document: &Self::Document, _page: u32, _kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn direct_page_header_footer(
        &self, _document: &Self::Document, _page: u32, _kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create_header_footer(
        &self, document: &mut Self::Document, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, DocumentError>;

    /// An empty header or footer whose control stands in `anchor`, applying from its page on.
    fn create_header_footer_in(
        &self, _document: &mut Self::Document, _anchor: Paragraph, _kind: HeaderFooterKind, _pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn create_header_footer_from_template(
        &self, _document: &mut Self::Document, _section: usize, _kind: HeaderFooterKind, _pages: HeaderFooterPages,
        _template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_header_footer(&self, _document: &mut Self::Document, _address: HeaderFooterAddress) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn header_footer_alignment(&self, _document: &Self::Document, _address: HeaderFooterAddress) -> Result<ParagraphAlignment, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn direct_odd_header_style_alignment(
        &self, _: &Self::Document, _: HeaderFooterAddress, _: u8,
    ) -> Result<(u16, ParagraphAlignment), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_direct_odd_header_style_alignment(
        &self, _: &mut Self::Document, _: HeaderFooterAddress, _: u8, _: u16, _: ParagraphAlignment,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn center_header_footer(&self, _document: &mut Self::Document, _address: HeaderFooterAddress) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn header_footer_bold(&self, _document: &Self::Document, _address: HeaderFooterAddress) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn bold_header_footer(&self, _document: &mut Self::Document, _address: HeaderFooterAddress) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_object_owners(
        &self, _document: &Self::Document, _anchor: Paragraph, _story: BodyObjectStory,
    ) -> Result<Vec<BodyObjectAddress>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_object_text<'a>(
        &self, _document: &'a Self::Document, _owner: BodyObjectAddress, _story: BodyObjectStory, _paragraph: usize,
    ) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_body_object_text(
        &self, _document: &mut Self::Document, _request: ReplaceBodyObjectText<'_>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// One paragraph of a text box in a cell paragraph of a direct body table.
    fn cell_text_box_text<'a>(
        &self, _document: &'a Self::Document, _owner: crate::CellTextBoxAddress, _paragraph: usize,
    ) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_cell_text_box_text(
        &self, _document: &mut Self::Document, _owner: crate::CellTextBoxAddress, _paragraph: usize,
        _bytes: Range<usize>, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn header_footer_text<'a>(
        &self, document: &'a Self::Document, address: HeaderFooterAddress,
    ) -> Result<&'a str, DocumentError>;

    fn replace_header_footer_text(
        &self, document: &mut Self::Document, address: HeaderFooterAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<bool, DocumentError>;

    /// 글자 바꾸기 in a 머리말/꼬리말 box: `text` replaces the story paragraph character for
    /// character, each keeping its shape; true when something changed.
    fn replace_header_footer_characters(
        &self, _document: &mut Self::Document, _address: HeaderFooterAddress, _text: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_single_line_header_footer_text(
        &self, _document: &mut Self::Document, _address: HeaderFooterAddress, _bytes: Range<usize>, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_header_footer_form_text(
        &self, _document: &mut Self::Document, _page: u32, _address: HeaderFooterAddress,
        _paragraph: usize, _bytes: Range<usize>, _replacement: &str,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn tables(
        &self,
        document: &Self::Document,
        anchor: Paragraph,
    ) -> Result<Vec<TableAddress>, DocumentError>;

    fn can_delete_table_strip(&self, _document: &Self::Document, _cell: CellParagraph, _by_row: bool) -> bool {
        false
    }

    fn delete_table_strip(&self, _document: &mut Self::Document, _cell: CellParagraph, _by_row: bool) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_empty_table_row(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_repeated_first_body_row(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_empty_first_title_row(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_empty_last_title_row(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn delete_empty_table_column(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Edits one row or column of a verified merged table. On failure the document is unchanged.
    fn edit_merged_table_grid(
        &self, _: &mut Self::Document, _: TableAddress, _: crate::model::MergedTableEdit,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn can_join_table_with_next(&self, _: &Self::Document, _: TableAddress, _: TableAddress) -> bool {
        false
    }

    fn join_table_with_next(&self, _: &mut Self::Document, _: TableAddress, _: TableAddress) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn split_table_at_row(&self, _: &mut Self::Document, _: TableAddress, _: u16) -> Result<TableAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 표 나누기 of the table that is control `control` of cell paragraph `holder`: returns the cell
    /// paragraph whose only control is the new table (Hangul 2024 puts it in the next paragraph).
    fn split_nested_table_at_row(
        &self, _: &mut Self::Document, _: crate::CellParagraph, _: usize, _: u16,
    ) -> Result<crate::CellParagraph, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 표 나누기 of the table that is control `control` of the cell paragraph `holder`, any number
    /// of tables deep: returns the cell paragraph whose only control is the new table.
    fn split_table_in_nested_cell(
        &self, _: &mut Self::Document, _: &crate::NestedCellAddress, _: usize, _: u16,
    ) -> Result<crate::NestedCellAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_table_row(
        &self,
        document: &mut Self::Document,
        table: TableAddress,
        row: u16,
    ) -> Result<TableDimensions, DocumentError>;

    fn insert_simple_table_row(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_repeated_first_body_row(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_first_repeated_title_row(
        &self, _: &mut Self::Document, _: TableAddress,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_last_repeated_title_row(
        &self, _: &mut Self::Document, _: TableAddress,
    ) -> Result<(u16, TableDimensions), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn insert_before_last_repeated_title_row(
        &self, _: &mut Self::Document, _: TableAddress, _: u16,
    ) -> Result<TableDimensions, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn preview_table_formulas(
        &self, document: &Self::Document, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError>;

    fn fill_table_formulas(
        &self, document: &mut Self::Document, request: crate::model::TableFormulaFill<'_>,
    ) -> Result<(), DocumentError>;

    /// 블록 합계·평균·곱 into a cell holding text: a calculation field for `formula` showing `value` at `at`.
    fn insert_table_formula_at(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _formula: &str, _value: &str,
        _precision: crate::model::TablePrecision, _group_thousands: bool,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 계산식 (표 > 계산식, 고치기): the one calculation field of a cell paragraph, filling the cell
    /// or among its text.
    fn cell_formula(&self, _document: &Self::Document, _at: crate::CellParagraph) -> Option<crate::model::CellFormula> {
        None
    }

    /// 계산식's 설정: the cell's own calculation field takes `formula` and the stored `format`, or a
    /// new one goes in at `at` in a cell without one, keeping its text; the value is calculated.
    fn set_cell_formula(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _formula: &str, _format: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 표 안에 표 만들기: a `rows` × `columns` table in the cell paragraph of `at`, split at the
    /// caret as Hangul does. Returns the cell paragraph whose only control is the new table.
    fn insert_table_in_cell(
        &self, _document: &mut Self::Document, _at: crate::CellTextPosition, _rows: u16, _columns: u16,
    ) -> Result<crate::CellParagraph, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn preview_table_formula_values(
        &self, _document: &Self::Document, _request: crate::model::TableFormulaFill<'_>,
    ) -> Result<Vec<String>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn preview_table_calculation(
        &self, document: &Self::Document, target: CellParagraph, formula: &str,
        precision: crate::model::TablePrecision, group_thousands: bool,
    ) -> Result<String, DocumentError>;

    fn preview_table_dates(
        &self, document: &Self::Document, seed: CellParagraph, through: (u16, u16), step: crate::model::TableDateStep,
    ) -> Result<Vec<String>, DocumentError>;

    fn preview_table_dates_two_rows(
        &self, _document: &Self::Document, _top_left: CellParagraph, _step: crate::model::TableDateStep,
    ) -> Result<[String; 2], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn preview_table_date_grid(
        &self, _document: &Self::Document, _top_left: CellParagraph, _bottom_right: (u16, u16),
        _step: crate::model::TableDateStep,
    ) -> Result<Vec<String>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn preview_table_integers(
        &self, document: &Self::Document, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, DocumentError>;

    /// The values a fixed-value fill would write, in plan order.
    fn preview_table_copies(
        &self, _: &Self::Document, _: CellParagraph, _: (u16, u16),
    ) -> Result<Vec<String>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The values a fill of a nested table would write, in plan order.
    fn preview_nested_table_fill(
        &self, _: &Self::Document, _: &crate::NestedCellAddress, _: (u16, u16), _: crate::model::NestedTableFill,
    ) -> Result<Vec<String>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn fill_table_integers(
        &self, document: &mut Self::Document, first: CellParagraph, through: (u16, u16),
    ) -> Result<usize, DocumentError>;

    /// Return the value result and whether the document changed. Errors preserve the document.
    fn edit_table_values(
        &self, document: &mut Self::Document, edit: crate::model::TableValueEdit<'_>,
    ) -> Result<(crate::model::TableValueOutcome, bool), DocumentError>;
    fn table_outer_margin(&self, _document: &Self::Document, _table: TableAddress) -> Result<[i16; 4], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_outer_margin(&self, _document: &mut Self::Document, _table: TableAddress, _padding: [i16; 4]) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn table_default_padding(&self, _document: &Self::Document, _table: TableAddress) -> Result<[i16; 4], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_default_padding(&self, _document: &mut Self::Document, _table: TableAddress, _padding: [i16; 4]) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_character_format(&self, _document: &Self::Document, _cell: CellParagraph, _property: CellCharacterFormat) -> Result<CellCharacterFormat, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_cell_character_format(&self, _document: &mut Self::Document, _cell: CellParagraph, _value: CellCharacterFormat) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_bold(&self, _document: &Self::Document, _cell: CellParagraph) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_cell_bold(&self, _document: &mut Self::Document, _cell: CellParagraph, _bold: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_centered(&self, _document: &Self::Document, _cell: CellParagraph) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn center_cell_paragraph(&self, _document: &mut Self::Document, _cell: CellParagraph) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_fill(&self, _document: &Self::Document, _cell: CellParagraph) -> Result<Option<[u8; 3]>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn make_label_table(&self, _document: &mut Self::Document, _table: TableAddress, _label: Option<[i32; 11]>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_look(&self, _document: &mut Self::Document, _table: TableAddress, _look: [Option<[u8; 3]>; 4]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn table_fill(&self, _document: &Self::Document, _table: TableAddress) -> Result<Option<[u8; 3]>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// A body table's 글자처럼 취급 and 본문과의 배치 (0 어울림, 1 자리 차지, 2 글 앞으로, 3 글 뒤로).
    fn table_placement(&self, _document: &Self::Document, _table: TableAddress) -> Result<(bool, u8), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_placement(&self, _document: &mut Self::Document, _table: TableAddress, _placement: (bool, u8)) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 표 뒤집기: `flip` in Hangul's dialog order (줄 기준, 칸 기준, 줄/칸, 반시계 90도, 180도, 시계 90도).
    fn flip_table(&self, _document: &mut Self::Document, _table: TableAddress, _flip: u8) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The grid of a body or nested table: every cell's place, shown size and text.
    fn table_grid(&self, _document: &Self::Document, _path: &crate::view_preferences::CellTablePath) -> Result<crate::table_ops::TableGrid, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// The rows 정렬 can move in a cell block, each with its cells' texts.
    fn table_sort_rows(&self, _document: &Self::Document, _path: &crate::view_preferences::CellTablePath, _first: (u16, u16), _last: (u16, u16)) -> Result<Vec<Vec<String>>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// One command on a table's rows, columns or cells, merged cells included.
    fn apply_table_op(&self, _document: &mut Self::Document, _path: &crate::view_preferences::CellTablePath, _op: &crate::table_ops::TableOp) -> Result<crate::table_ops::TableOpOutcome, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 표 그리기 on the page: a one-cell table of that size (HWPUNIT), `offset` from the paper's corner.
    fn insert_drawn_table(&self, _document: &mut Self::Document, _at: Paragraph, _offset: (i32, i32), _size: (u32, u32)) -> Result<TableAddress, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 맨 앞으로 (`front`) or 맨 뒤로 for a body table.
    fn move_table_to_edge(&self, _document: &mut Self::Document, _table: TableAddress, _front: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 셀 간격 of a body table in HWP units.
    fn table_cell_spacing(&self, _document: &Self::Document, _table: TableAddress) -> Result<i16, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 너비 and 높이 of a whole simple body table.
    fn table_size(&self, _document: &Self::Document, _table: TableAddress) -> Result<(PageLength, PageLength), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 개체 설명문 of a body table.
    fn table_description(&self, _document: &Self::Document, _table: TableAddress) -> Result<String, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_description(&self, _document: &mut Self::Document, _table: TableAddress, _text: &str) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 표/셀 속성's 위치 of a body table.
    fn table_position(&self, _document: &Self::Document, _table: TableAddress) -> Result<crate::TablePosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_position(&self, _document: &mut Self::Document, _table: TableAddress, _position: crate::TablePosition) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 크기 고정 and 개체 보호하기 of a body table.
    fn table_protection(&self, _document: &Self::Document, _table: TableAddress) -> Result<(bool, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_protection(&self, _document: &mut Self::Document, _table: TableAddress, _protection: (bool, bool)) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_size(&self, _document: &mut Self::Document, _table: TableAddress, _size: (PageLength, PageLength)) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_cell_spacing(&self, _document: &mut Self::Document, _table: TableAddress, _spacing: i16) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_fill(&self, _document: &mut Self::Document, _table: TableAddress, _color: Option<[u8; 3]>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_cell_fill(&self, _document: &mut Self::Document, _cell: CellParagraph, _color: Option<[u8; 3]>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_vertical_alignment(&self, _document: &Self::Document, _cell: CellParagraph) -> Result<crate::CellVerticalAlignment, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_cell_vertical_alignment(&self, _document: &mut Self::Document, _cell: CellParagraph, _alignment: crate::CellVerticalAlignment) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_alignment(&self, _document: &Self::Document, _cell: CellParagraph) -> Result<ParagraphAlignment, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_cell_alignment(&self, _document: &mut Self::Document, _cell: CellParagraph, _alignment: ParagraphAlignment) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_paragraph_geometry(&self, _: &Self::Document, _: CellParagraph) -> Result<ParagraphGeometry, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_cell_paragraph_margins(&self, _: &mut Self::Document, _: CellParagraph, _: i32, _: i32) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_cell_paragraph_indent(&self, _: &mut Self::Document, _: CellParagraph, _: i32) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn adjust_adjacent_cell_paragraph_margins(
        &self, _: &mut Self::Document, _: [CellParagraph; 2], _: i32, _: i32,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn table_cell_padding(&self, _document: &Self::Document, _cell: CellParagraph) -> Result<crate::CellPadding, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_cell_padding(&self, _document: &mut Self::Document, _cell: CellParagraph, _padding: Option<[i16; 4]>) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn table_cell_size(
        &self, _document: &Self::Document, _cell: CellParagraph,
    ) -> Result<(PageLength, PageLength), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn equal_rows_pending(&self, _doc: &Self::Document, _table: TableAddress, _columns: u16, _rows: (u16, u16)) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn equalize_rows(&self, _doc: &mut Self::Document, _table: TableAddress, _columns: u16, _rows: (u16, u16)) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn equal_columns_pending(&self, _doc: &Self::Document, _table: TableAddress, _rows: u16, _columns: (u16, u16)) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn equalize_columns(&self, _doc: &mut Self::Document, _table: TableAddress, _rows: u16, _columns: (u16, u16)) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_table_cell_size(
        &self, _document: &mut Self::Document, _cell: CellParagraph, _size: (PageLength, PageLength),
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn table_pagination(&self, document: &Self::Document, table: TableAddress) -> Result<crate::TablePagination, DocumentError>;
    fn set_table_pagination(&self, document: &mut Self::Document, table: TableAddress, options: crate::TablePagination) -> Result<(), DocumentError>;
    fn set_table_page_break(&self, document: &mut Self::Document, table: TableAddress, page_break: crate::TablePageBreak) -> Result<(), DocumentError>;

    fn can_edit_table_span(&self, document: &Self::Document, table: TableAddress, edit: crate::model::TableSpanEdit) -> bool;
    fn can_edit_nested_table_span(&self, document: &Self::Document, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit) -> bool;
    fn edit_nested_table_span(&self, document: &mut Self::Document, path: &crate::view_preferences::CellTablePath, edit: crate::model::TableSpanEdit) -> Result<(), DocumentError>;

    /// Apply one table-span transaction. Errors preserve the document.
    fn edit_table_span(
        &self, document: &mut Self::Document, table: TableAddress, edit: crate::model::TableSpanEdit,
    ) -> Result<(), DocumentError>;

    fn subdivide_body_cell(&self, _document: &mut Self::Document, _cell: CellParagraph, _rows: u16, _columns: u16) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Returns the new column index and table dimensions. On failure the document is unchanged.
    fn insert_table_column(
        &self,
        document: &mut Self::Document,
        table: TableAddress,
        selected_column: u16,
        side: TableColumnSide,
    ) -> Result<(u16, TableDimensions), DocumentError>;

    fn cell_paragraph<'a>(
        &self,
        document: &'a Self::Document,
        address: CellParagraph,
    ) -> Result<&'a str, DocumentError>;

    /// Returns the caret and whether the engine changed the document.
    fn merged_primary_paragraph<'a>(&self, _document: &'a Self::Document, _target: CellParagraph) -> Result<&'a str, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_merged_primary_paragraph(
        &self, _document: &mut Self::Document, _target: CellParagraph, _original: &str, _replacement: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn find_merged_primary_field_tail(&self, _document: &Self::Document, _target: CellParagraph, _selected: &str)
        -> Result<std::ops::Range<usize>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_merged_primary_field_tail(
        &self, _document: &mut Self::Document, _range: CellTextRange, _original: &str, _replacement: &str,
    ) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn replace_cell_text(
        &self,
        document: &mut Self::Document,
        range: CellTextRange,
        replacement: &str,
    ) -> Result<(CellTextPosition, bool), DocumentError>;

    /// Replaces `range` of a table cell paragraph keeping a 각주/미주 mark at its start, the text going
    /// after the mark (the character after a mark erased, or a block begun on its back side;
    /// Hangul 2024 keeps the note then, 12-18).
    fn replace_cell_text_after_marks(&self, _document: &mut Self::Document, _range: CellTextRange, _replacement: &str) -> Result<(CellTextPosition, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// After the text of `input` changed: the calculation fields of its table that read it show
    /// their new values, as Hangul recalculates them. Returns whether any field changed.
    fn refresh_formulas_reading(&self, _document: &mut Self::Document, _input: CellParagraph) -> Result<bool, DocumentError> {
        Ok(false)
    }

    /// Enter in a cell: splits the caret's paragraph and returns the new paragraph's start; a
    /// 덧말 at the caret goes along unless the caret is on its back side (`after_ruby`).
    fn split_cell_paragraph(
        &self, _document: &mut Self::Document, _at: CellTextPosition, _after_ruby: bool,
    ) -> Result<CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Replaces the ordered text from `start` to `end` of one cell, joining its paragraphs between
    /// them; returns the caret after the replacement.
    fn replace_cell_span(
        &self, _document: &mut Self::Document, _start: CellTextPosition, _end: CellTextPosition, _replacement: &str,
    ) -> Result<CellTextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn cell_caret_rect(
        &self,
        document: &Self::Document,
        at: CellTextPosition,
    ) -> Result<PageCaretRect, DocumentError>;

    fn hit_test_cell(
        &self,
        document: &Self::Document,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<CellTextPosition>, DocumentError>;

    fn encode(
        &self,
        document: &Self::Document,
        format: DocumentFormat,
    ) -> Result<Vec<u8>, DocumentError>;

    fn layout(
        &self,
        document: &Self::Document,
        pages: Range<u32>,
    ) -> Result<PageLayout, DocumentError>;

    fn project_table_cells(
        &self, _document: &Self::Document, _pages: Range<u32>,
    ) -> Result<Vec<crate::model::TableCellPage>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn pdf(&self, document: &Self::Document, pages: Range<u32>) -> Result<Vec<u8>, DocumentError>;

    /// The print PDF without the object kinds `omit` names: 1 그리기 개체, 2 그림 개체, 4 양식 개체.
    fn print_pdf(&self, document: &Self::Document, pages: Range<u32>, omit: u8) -> Result<Vec<u8>, DocumentError> {
        if omit == 0 { self.pdf(document, pages) } else { Err(DocumentError::Unsupported) }
    }

    /// The number each page prints, in page order, for 인쇄's 쪽 번호 기준으로 인쇄.
    fn printed_page_numbers(&self, _document: &Self::Document) -> Result<Vec<u32>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn preview_pdf_pages(&self, _document: &Self::Document, _pages: &[u32]) -> Result<Vec<u8>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// `preview_pdf_pages` as a job for another thread.
    fn pdf_pages_job(&self, _document: &Self::Document, _pages: Vec<u32>) -> Result<crate::PagesJob, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// `encode` as a job for another thread; None when only the document itself can be written.
    fn encode_job(&self, _document: &Self::Document, _format: DocumentFormat) -> Option<crate::PagesJob> {
        None
    }

    /// `conversion_hwpx` as a job for another thread.
    fn conversion_job(&self, _document: &Self::Document) -> Option<crate::ConversionJob> {
        None
    }

    fn page_number_placement(&self, _: &Self::Document) -> Result<Option<crate::PageNumberPlacement>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn check_first_hwpx_page_number(&self, _: &Self::Document, _: Paragraph) -> Result<(), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_page_number_placement(&self, _: &mut Self::Document, _: Paragraph,
        _: Option<crate::PageNumberPlacement>, _: crate::PageNumberLocation,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn section_line_numbers(&self, document: &Self::Document, section: usize) -> Result<crate::SectionLineNumbers, DocumentError>;

    fn section_page_border_policy(&self, document: &Self::Document, section: usize) -> Result<crate::SectionPageBorderPolicy, DocumentError>;

    fn section_default_tab_spacing(&self, document: &Self::Document, section: usize) -> Result<crate::PageLength, DocumentError>;

    fn set_section_line_numbers(
        &self, document: &mut Self::Document, section: usize, settings: crate::SectionLineNumbers,
    ) -> Result<bool, DocumentError>;

    fn set_section_page_border_policy(
        &self, document: &mut Self::Document, section: usize, settings: crate::SectionPageBorderPolicy,
    ) -> Result<bool, DocumentError>;

    fn set_section_default_tab_spacing(
        &self, document: &mut Self::Document, section: usize, spacing: crate::PageLength,
    ) -> Result<bool, DocumentError>;

    /// 모든 구역의 프레젠테이션 설정, 구역 순서대로(프레젠테이션 구역이 아니면 `None`).
    fn presentation_sections(&self, _: &Self::Document) -> Result<Vec<Option<crate::Presentation>>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 프레젠테이션 배경 그림이나 효과음으로 문서에 포함된 바이트.
    fn presentation_asset(&self, _: &Self::Document, _: u16) -> Option<Vec<u8>> {
        None
    }

    /// 구역 `sections`마다 같은 프레젠테이션 설정을 쓴다(`None`이면 지운다). 새 자산은 함께 포함한다.
    fn set_presentation_sections(
        &self, _: &mut Self::Document, _: std::ops::Range<usize>, _: Option<crate::Presentation>,
        _: Vec<crate::PresentationAsset>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 구역 설정 창의 값(시작 번호, 첫 쪽 감추기, 빈 줄 감추기, 단 사이 간격).
    fn section_settings(&self, _: &Self::Document, _: usize) -> Result<crate::SectionSettings, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_section_settings(
        &self, _: &mut Self::Document, _: usize, _: crate::SectionSettings,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 구역 설정의 '선택된 구역': 구역 `first..=last`에 모두 쓰거나 아무것도 쓰지 않는다.
    fn set_selected_sections_settings(
        &self, _: &mut Self::Document, _: usize, _: usize, _: crate::SectionSettings,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 글자 방향 of a target and whether its headers and footers are vertical with it; the first
    /// of several sections or cells answers for them.
    fn text_direction(
        &self, _: &Self::Document, _: &crate::TextDirectionTarget,
    ) -> Result<(crate::TextDirection, bool), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Writes the target in a 글자 방향. Returns whether anything changed and the start of the
    /// section made for it, if one was.
    fn set_text_direction(
        &self, _: &mut Self::Document, _: &crate::TextDirectionTarget, _: crate::TextDirection, _vertical_headers: bool,
    ) -> Result<(bool, Option<TextPosition>), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 구역 설정의 '선택된 문자열': 블록 `start..end`만의 구역을 만들어 쓰고 그 구역의 처음을 돌려준다.
    fn set_selected_text_section_settings(
        &self, _: &mut Self::Document, _: TextPosition, _: TextPosition, _: crate::SectionSettings,
    ) -> Result<TextPosition, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn section_columns(&self, document: &Self::Document, section: usize) -> Result<(u8, crate::PageLength), DocumentError>;

    fn set_section_columns(
        &self, document: &mut Self::Document, section: usize, count: u8, gap: crate::PageLength,
    ) -> Result<bool, DocumentError>;

    /// 개요 번호 모양: each outline level's format string and number format code.
    fn outline_scheme(&self, _document: &Self::Document) -> Result<[(String, u8); 7], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_outline_scheme(&self, _document: &mut Self::Document, _levels: &crate::text_format::OutlineScheme<'_>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Whether a 구분선 is drawn between the section's columns.
    fn section_column_separator(&self, _document: &Self::Document, _section: usize) -> Result<Option<(u8, u8, u32)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 어느 문서에서나 읽는 쪽 번호: (위치 1–10, 번호 모양 0–5, 줄표 넣기).
    fn section_page_number_anywhere(&self, _document: &Self::Document, _section: usize) -> Result<Option<(u8, u8, bool)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 어느 문서에서나 넣는 쪽 번호: (문단, 위치, 번호 모양, 줄표 넣기).
    fn set_section_page_number_anywhere(&self, _document: &mut Self::Document, _section: usize, _number: (usize, u8, u8, bool)) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    fn section_page_number_style(&self, _document: &Self::Document, _section: usize) -> Result<Option<(u8, bool)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    fn section_column_direction(&self, _document: &Self::Document, _section: usize) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_section_column_separator(&self, _document: &mut Self::Document, _section: usize, _line: Option<(u8, u8, u32)>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 쪽 번호의 번호 모양 (0: 1, 1: ①, 2: I, 3: i, 4: A, 5: a) 과 줄표 넣기.
    fn set_section_page_number_style(&self, _document: &mut Self::Document, _section: usize, _style: Option<(u8, bool)>) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    fn set_section_column_direction(&self, _document: &mut Self::Document, _section: usize, _direction: u8) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    fn section_column_kind(&self, _document: &Self::Document, _section: usize) -> Result<u8, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    fn set_section_column_kind(&self, _document: &mut Self::Document, _section: usize, _kind: u8) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 단별 너비: each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    fn section_column_widths(&self, _document: &Self::Document, _section: usize) -> Result<Vec<(u32, u32)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Gives two or more columns widths of their own (단 너비 동일하게 off).
    fn set_section_column_widths(&self, _document: &mut Self::Document, _section: usize, _columns: &[(u32, u32)]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn section_master_line(&self, document: &Self::Document, section: usize) -> Result<Option<String>, DocumentError>;
    fn section_master_line_style(&self, _: &Self::Document, _: usize) -> Result<MasterLineStyle, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn section_master_position(&self, document: &Self::Document, section: usize) -> Result<crate::PageLength, DocumentError>;

    fn set_section_master_line(
        &self, document: &mut Self::Document, section: usize, text: Option<&str>,
    ) -> Result<bool, DocumentError>;

    fn set_section_master_position(
        &self, document: &mut Self::Document, section: usize, position: crate::PageLength,
    ) -> Result<bool, DocumentError>;

    fn set_section_png_background(
        &self, document: &mut Self::Document, section: usize, bytes: &[u8], sha256: [u8; 32],
    ) -> Result<bool, DocumentError>;

    fn section_png_background_sha256(
        &self, document: &Self::Document, section: usize,
    ) -> Result<Option<[u8; 32]>, DocumentError>;

    fn section_solid_background(&self, document: &Self::Document, section: usize) -> Result<Option<[u8; 3]>, DocumentError>;

    fn set_section_solid_background(
        &self, document: &mut Self::Document, section: usize, color: Option<[u8; 3]>,
    ) -> Result<bool, DocumentError>;

    fn section_parity_background(&self, document: &Self::Document, section: usize, parity: crate::BackgroundParity) -> Result<Option<[u8; 3]>, DocumentError>;

    fn set_section_parity_background(
        &self, document: &mut Self::Document, section: usize, parity: crate::BackgroundParity, color: Option<[u8; 3]>,
    ) -> Result<bool, DocumentError>;

    fn section_page_gradient(
        &self, document: &Self::Document, section: usize, parity: Option<crate::BackgroundParity>,
    ) -> Result<Option<crate::PageGradient>, DocumentError>;

    fn set_section_page_gradient(
        &self, document: &mut Self::Document, section: usize, parity: Option<crate::BackgroundParity>, gradient: crate::PageGradient,
    ) -> Result<bool, DocumentError>;

    fn replace_section_page_gradient(
        &self, document: &mut Self::Document, section: usize, parity: Option<crate::BackgroundParity>, color: Option<[u8; 3]>,
    ) -> Result<bool, DocumentError>;

    /// A section's 제본.
    fn section_page_binding(&self, _document: &Self::Document, _section: usize) -> Result<crate::PageBinding, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Stores 제본 for a run of sections; false when nothing changed.
    fn set_section_range_page_binding(
        &self, _document: &mut Self::Document, _sections: std::ops::Range<usize>, _binding: crate::PageBinding,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }
    fn section_page_grid(&self, _document: &Self::Document, _section: usize) -> Result<(i16, i16), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// Stores 줄 격자 and 글자 격자 for a run of sections; false when nothing changed.
    fn set_section_range_page_grid(
        &self, _document: &mut Self::Document, _sections: std::ops::Range<usize>, _grid: (i16, i16),
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }


    fn section_page_setup(&self, document: &Self::Document, section: usize) -> Result<SectionPageSetup, DocumentError>;

    fn set_section_page_setup(
        &self,
        document: &mut Self::Document,
        section: usize,
        setup: SectionPageSetup,
    ) -> Result<bool, DocumentError>;

    fn set_all_section_page_setup(
        &self,
        document: &mut Self::Document,
        setup: SectionPageSetup,
    ) -> Result<bool, DocumentError>;

    fn set_section_range_page_setup(
        &self,
        document: &mut Self::Document,
        sections: Range<usize>, setup: SectionPageSetup,
    ) -> Result<bool, DocumentError>;

    fn caret_rect(&self, document: &Self::Document, at: TextPosition) -> Result<BodyCaretRect, DocumentError>;

    fn hit_test_body(
        &self,
        document: &Self::Document,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, DocumentError>;

    fn set_body_character_format(
        &self,
        document: &mut Self::Document,
        range: TextRange,
        format: CharacterFormat,
    ) -> Result<bool, DocumentError>;

    fn body_range_has_single_character_shape(&self, _: &Self::Document, _: TextRange) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_character_format_at(
        &self,
        document: &Self::Document,
        at: TextPosition,
    ) -> Result<BodyCharacterFormat, DocumentError>;

    fn body_underline_at(&self, document: &Self::Document, at: TextPosition) -> Result<BodyUnderline, DocumentError>;

    fn set_body_underline(
        &self,
        document: &mut Self::Document,
        range: TextRange,
        enabled: bool,
    ) -> Result<bool, DocumentError>;

    fn body_strike_at(&self, _: &Self::Document, _: TextPosition) -> Result<Option<bool>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_strike(&self, _: &mut Self::Document, _: TextRange, _: bool) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_text_color_at(&self, _: &Self::Document, _: TextPosition) -> Result<[u8; 4], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_text_color(&self, _: &mut Self::Document, _: TextRange, _: [u8; 3]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_shade_color_at(&self, _: &Self::Document, _: TextPosition) -> Result<[u8; 4], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_shade_color(&self, _: &mut Self::Document, _: TextRange, _: [u8; 3]) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_script_at(&self, _: &Self::Document, _: TextPosition) -> Result<crate::BodyScript, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_script(&self, _: &mut Self::Document, _: TextRange, _: crate::BodyScript) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_plain_body_character_shape(&self, _: &mut Self::Document, _: TextRange) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_font_size_at(&self, _: &Self::Document, _: TextPosition) -> Result<i32, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_font_size(&self, _: &mut Self::Document, _: TextRange, _: i32) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_font_ids_at(&self, _: &Self::Document, _: TextPosition) -> Result<[u16; 7], DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_font_range_ids(&self, _: &Self::Document, _: TextRange) -> Result<([u16; 7], [bool; 7]), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn is_plain_ttf_font(&self, _: &Self::Document, _: usize, _: u16) -> Result<bool, DocumentError> {
        Ok(false)
    }

    fn font_declarations(&self, _: &Self::Document, _: usize) -> Result<Vec<(u16, String)>, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn add_verified_ttf_to_body_fonts(
        &self, _: &mut Self::Document, _: TextRange, _: [&str; 7], _: [bool; 7],
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_font_ids(
        &self,
        _: &mut Self::Document,
        _: TextRange,
        _: [u16; 7],
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_character_metrics_at(&self, _: &Self::Document, _: TextPosition) -> Result<crate::BodyCharacterMetrics, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_character_metrics(
        &self, _: &mut Self::Document, _: TextRange, _: crate::BodyCharacterMetrics,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_character_effects_at(&self, _: &Self::Document, _: TextPosition) -> Result<crate::BodyCharacterEffects, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_character_effects(
        &self, _: &mut Self::Document, _: TextRange, _: crate::BodyCharacterEffects,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn body_character_decoration_at(&self, _: &Self::Document, _: TextPosition) -> Result<(Option<[u8; 3]>, Option<[u8; 3]>), DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_character_decoration(
        &self, _: &mut Self::Document, _: TextRange, _: Option<[u8; 3]>, _: Option<[u8; 3]>,
    ) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    /// 글자 모양's 테두리/배경 of body text: each side's line, 면 색 and 무늬.
    fn body_character_frame_at(&self, _: &Self::Document, _: TextPosition) -> Result<crate::CharacterFrame, DocumentError> {
        Err(DocumentError::Unsupported)
    }

    fn set_body_character_frame(&self, _: &mut Self::Document, _: TextRange, _: crate::CharacterFrame) -> Result<bool, DocumentError> {
        Err(DocumentError::Unsupported)
    }
}
