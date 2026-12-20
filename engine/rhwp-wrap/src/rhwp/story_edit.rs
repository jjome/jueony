//! One way to list and change every paragraph of a document, wherever it stands: the body, table
//! cells, 글상자, captions, 각주/미주, 머리말/꼬리말, 숨은 설명, 메모 and 바탕쪽.
//!
//! 찾기/찾아 바꾸기 with 글자 모양·문단 모양·스타일, 찾아가기's 조판 부호 and 스타일, 조판 부호
//! 지우기, 필드 지우기, the 차례 and 참고 문헌 fields and 상용구's page numbers are built on it.
//! Each [`StoryEdit`] is one undoable change; the paragraphs are rewritten through [`Flow`].

use ::rhwp::document_core::{story_lists, StoryPlace};
use ::rhwp::model::control::{AutoNumberType, Control, Field, FieldType};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::ShapeObject;
use ::rhwp::model::style::{Alignment, LineSpacingType, UnderlineType};

use super::story_change as change;
use super::story_flow::Flow;
use super::EngineDocument;
use crate::{BodyParagraph, CellParagraph, DocumentFormat, EditDocumentError};

pub use ::rhwp::document_core::StoryPlace as StoryAddress;

/// What kind of list a paragraph stands in (its innermost one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryKind {
    Body,
    Cell,
    TextBox,
    Caption,
    Footnote,
    Endnote,
    Header,
    Footer,
    HiddenComment,
    Memo,
    MasterPage,
}

/// One 조판 부호 of a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryControl {
    /// Names it in an edit: the control's index, or [`TITLE_SLOT`] and up for 차례 표식.
    pub slot: usize,
    /// Its name in 조판 부호 지우기 and 찾아가기.
    pub label: String,
    /// Where it stands in the text (UTF-8 bytes).
    pub byte: usize,
    /// A field's text, when it ends in the same paragraph.
    pub text: Option<std::ops::Range<usize>>,
    /// A field's command.
    pub command: String,
    /// A 책갈피's or field's name.
    pub name: String,
    pub is_field: bool,
}

/// The first [`StoryControl::slot`] that names a 차례 표식 rather than a control.
pub const TITLE_SLOT: usize = 1 << 24;

/// One paragraph anywhere in the document.
#[derive(Clone, Debug)]
pub struct StoryParagraphInfo {
    pub place: StoryAddress,
    pub kind: StoryKind,
    pub text: String,
    pub style: u8,
    pub controls: Vec<StoryControl>,
    /// How many fields begun in earlier paragraphs end here.
    pub ends: usize,
    /// The cell of a body table it stands directly in: (anchor, control, row, column).
    pub cell: Option<(BodyParagraph, usize, u16, u16)>,
}

/// 글자 모양 parts to look for or to give; None leaves one out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoryCharacterFormat {
    pub font: Option<String>,
    /// 1/100 pt.
    pub size: Option<i32>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub outline: Option<bool>,
    pub shadow: Option<bool>,
    pub emboss: Option<bool>,
    pub engrave: Option<bool>,
    pub superscript: Option<bool>,
    pub subscript: Option<bool>,
    pub color: Option<[u8; 3]>,
    /// White is no shade.
    pub shade: Option<[u8; 3]>,
    pub ratio: Option<u8>,
    pub spacing: Option<i8>,
}

/// 문단 모양 parts to look for or to give. Lengths are in paragraph units (200 to a point).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoryParagraphFormat {
    /// 양쪽, 왼쪽, 오른쪽, 가운데, 배분, 나눔.
    pub alignment: Option<u8>,
    pub left: Option<i32>,
    pub right: Option<i32>,
    /// 첫 줄 들여쓰기 (above 0) or 내어쓰기 (below 0).
    pub first_line: Option<i32>,
    pub before: Option<i32>,
    pub after: Option<i32>,
    /// 줄 간격 in percent.
    pub line_spacing: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StoryFormat {
    pub character: StoryCharacterFormat,
    pub paragraph: StoryParagraphFormat,
    /// A paragraph or character style's number.
    pub style: Option<u8>,
}

/// A field to put in, as Hangul names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoryField {
    /// 차례 (`%toc`).
    Contents { command: String },
    /// 인용 (`%cit`): its command names the source.
    Citation { command: String },
    /// 참고 문헌 목록 (`%bib`).
    Bibliography { command: String },
}

/// One line of a 차례 or 참고 문헌 목록.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoryLine {
    pub text: String,
    /// From 0; picks the `차례 1`… style.
    pub level: u8,
    /// A Hangul link command the line leads by.
    pub link: Option<String>,
}

/// How a block of lines is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoryLineTabs {
    /// 문단 오른쪽 끝 자동 탭.
    pub auto_right: bool,
    /// 오른쪽 탭 at this place (HWPUNIT) with 채울 모양 0 없음, 1 실선, 2 파선, 3 점선.
    pub right: Option<(u32, u8)>,
    /// Give 차례 lines the `차례 1`… styles.
    pub contents_styles: bool,
}

/// One change of the document.
#[derive(Clone, Debug)]
pub enum StoryEdit {
    /// 찾아 바꾸기: each range takes the text (None keeps it) and the format.
    Replace { changes: Vec<(StoryAddress, std::ops::Range<usize>, Option<String>)>, format: StoryFormat },
    /// 조판 부호 지우기 and 필드 지우기. `keep_text` None: each kind as Hangul takes it.
    RemoveControls { targets: Vec<(StoryAddress, usize)>, keep_text: Option<bool> },
    /// 현재 쪽 (false) or 전체 쪽수 (true) at a place.
    InsertPageNumber { at: (StoryAddress, usize), total: bool },
    /// A field with one line of text.
    InsertField { at: (StoryAddress, usize), field: StoryField, shown: String },
    /// A field of several paragraphs, or the same lines as plain text when `field` is None.
    InsertBlock { at: (StoryAddress, usize), field: Option<StoryField>, lines: Vec<StoryLine>, tabs: StoryLineTabs },
    /// New lines (and command) for the field that begins at control `at.1`.
    SetBlock { at: (StoryAddress, usize), command: Option<String>, lines: Vec<StoryLine> },
    /// New texts (and commands) for fields inside one paragraph.
    SetFields { fields: Vec<(StoryAddress, usize, String, Option<String>)> },
    /// Several edits as one, each on the document the one before left.
    Many(Vec<StoryEdit>),
}

/// What a [`StoryEdit`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoryEditOutcome {
    /// How many ranges, controls or lines changed.
    pub changed: usize,
    /// How many were kept because their paragraph cannot be rewritten.
    pub kept: usize,
    /// A place just after what went in.
    pub after: Option<(StoryAddress, usize)>,
}

pub(super) const CITATION_ID: u32 = u32::from_be_bytes(*b"%cit");
pub(super) const BIBLIOGRAPHY_ID: u32 = u32::from_be_bytes(*b"%bib");
pub(super) const CONTENTS_ID: u32 = u32::from_be_bytes(*b"%toc");
const VIDEO_ID: u32 = u32::from_be_bytes(*b"$vid");

/// Every name 조판 부호 지우기 and 찾아가기 list, in 가나다 order.
pub const STORY_CONTROL_LABELS: &[&str] = &[
    "각주", "각주 번호", "감추기", "개인 정보 보호", "계산식", "교정 부호: 고침표", "교정 부호: 넣음표", "교정 부호: 띄움표",
    "교정 부호: 부호 넣음표", "교정 부호: 붙임표", "교정 부호: 뺌표", "교정 부호: 생각표", "교정 부호: 오른 자리 옮김표",
    "교정 부호: 왼 자리 옮김표", "교정 부호: 자리 바꿈표", "교정 부호: 줄 바꿈표", "교정 부호: 줄 붙임표", "교정 부호: 줄 비움표",
    "교정 부호: 줄 서로 바꿈표", "교정 부호: 줄 이음표", "교정 부호: 줄표", "교정 부호: 지움표", "교정 부호: 칭찬표", "교정 부호: 톱니표",
    "구역 시작", "그리기", "그림", "그림 번호", "글상자", "글자 겹치기", "기타 조판 부호", "꼬리말", "누름틀", "덧말", "동영상", "머리말",
    "메모", "메일 머지", "문서 요약", "미주", "미주 번호", "사용자 정보", "상호 참조", "새 각주 번호", "새 그림 번호", "새 단 정의",
    "새 미주 번호", "새 수식 번호", "새 쪽 번호", "새 표 번호", "색인 표시", "수식", "수식 번호", "숨은 설명", "양식 개체", "연결된 그림",
    "인용", "작성한 날짜", "전체 쪽수", "제목 차례 표시", "쪽 번호", "쪽 번호 위치", "차례", "차례 숨기기", "차트", "참고 문헌 목록",
    "책갈피", "파일 이름/경로", "표", "표 번호", "하이퍼링크", "현재 날짜", "홀수 쪽 시작", "OLE 개체",
];

fn proof_label(command: &str) -> Option<String> {
    let rest = command.strip_prefix("$Revision")?;
    let name = match rest.split(['?', ';']).next().unwrap_or("") {
        "Clipping" => "뺌표",
        "SimpleChange" => "고침표",
        "Delete" => "지움표",
        "Attach" => "붙임표",
        "LineAttach" => "줄 붙임표",
        "Sawtooth" => "톱니표",
        "Thinking" => "생각표",
        "Praise" => "칭찬표",
        "Line" => "줄표",
        "LineLink" => "줄 이음표",
        "LineTransfer" => "줄 서로 바꿈표",
        "Transfer" => "자리 바꿈표",
        "LeftMove" => "왼 자리 옮김표",
        "RightMove" => "오른 자리 옮김표",
        "SimpleInsert" => "넣음표",
        "Split" => "띄움표",
        "Sign" => match rest.trim_end_matches(';').rsplit(';').next() {
            Some("1") => "띄움표",
            Some("14") => "부호 넣음표",
            Some("2") => "줄 바꿈표",
            Some("3") => "줄 비움표",
            _ => "넣음표",
        },
        _ => return None,
    };
    Some(format!("교정 부호: {name}"))
}

fn field_label(field: &Field) -> String {
    if let Some(label) = proof_label(&field.command) {
        return label;
    }
    if field.command.starts_with("MEMO/") {
        return "메모".to_owned();
    }
    match (field.ctrl_id, field.raw_type.as_deref()) {
        (CITATION_ID, _) | (_, Some("CITATION")) => return "인용".to_owned(),
        (BIBLIOGRAPHY_ID, _) | (_, Some("BIBLIOGRAPHY")) => return "참고 문헌 목록".to_owned(),
        _ => {}
    }
    match field.field_type {
        FieldType::Date => "현재 날짜",
        FieldType::DocDate => "작성한 날짜",
        FieldType::Path => "파일 이름/경로",
        FieldType::Bookmark => "책갈피",
        FieldType::MailMerge => "메일 머지",
        FieldType::CrossRef => "상호 참조",
        FieldType::Formula => "계산식",
        FieldType::ClickHere => "누름틀",
        FieldType::Summary => "문서 요약",
        FieldType::UserInfo => "사용자 정보",
        FieldType::Hyperlink => "하이퍼링크",
        FieldType::Memo => "메모",
        FieldType::PrivateInfoSecurity => "개인 정보 보호",
        FieldType::TableOfContents => "차례",
        FieldType::Unknown => "기타 조판 부호",
    }.to_owned()
}

fn number_label(number: AutoNumberType, new: bool) -> &'static str {
    match (number, new) {
        (AutoNumberType::Page, false) => "쪽 번호",
        (AutoNumberType::Footnote, false) => "각주 번호",
        (AutoNumberType::Endnote, false) => "미주 번호",
        (AutoNumberType::Picture, false) => "그림 번호",
        (AutoNumberType::Table, false) => "표 번호",
        (AutoNumberType::Equation, false) => "수식 번호",
        (AutoNumberType::TotalPage, _) => "전체 쪽수",
        (AutoNumberType::Page, true) => "새 쪽 번호",
        (AutoNumberType::Footnote, true) => "새 각주 번호",
        (AutoNumberType::Endnote, true) => "새 미주 번호",
        (AutoNumberType::Picture, true) => "새 그림 번호",
        (AutoNumberType::Table, true) => "새 표 번호",
        (AutoNumberType::Equation, true) => "새 수식 번호",
    }
}

/// A control's name in Hangul's lists.
fn control_label(control: &Control) -> String {
    match control {
        Control::SectionDef(_) => "구역 시작",
        Control::ColumnDef(_) => "새 단 정의",
        Control::Table(_) => "표",
        Control::Shape(shape) => match shape.as_ref() {
            ShapeObject::Ole(_) => "OLE 개체",
            ShapeObject::Chart(_) => "차트",
            ShapeObject::Picture(_) => "그림",
            ShapeObject::Group(_) => "그리기",
            other if other.drawing().is_some_and(|drawing| drawing.text_box.is_some()) => "글상자",
            _ => "그리기",
        },
        Control::Picture(picture) if picture.image_attr.external_path.is_some() => "연결된 그림",
        Control::Picture(_) => "그림",
        Control::Header(_) => "머리말",
        Control::Footer(_) => "꼬리말",
        Control::Footnote(_) => "각주",
        Control::Endnote(_) => "미주",
        Control::AutoNumber(number) => number_label(number.number_type, false),
        Control::NewNumber(number) => number_label(number.number_type, true),
        Control::PageNumberPos(_) => "쪽 번호 위치",
        Control::Bookmark(_) => "책갈피",
        Control::IndexMark(_) => "색인 표시",
        Control::PageNumCtrl(_) => "홀수 쪽 시작",
        Control::Hyperlink(_) => "하이퍼링크",
        Control::Ruby(_) => "덧말",
        Control::CharOverlap(_) => "글자 겹치기",
        Control::PageHide(_) => "감추기",
        Control::HiddenComment(_) => "숨은 설명",
        Control::Equation(_) => "수식",
        Control::Form(_) => "양식 개체",
        Control::Unknown(unknown) if unknown.ctrl_id == VIDEO_ID => "동영상",
        Control::Unknown(_) => "기타 조판 부호",
        Control::Field(field) => return field_label(field),
    }.to_owned()
}

/// Fields whose text is the document's own and stays when the field goes; the others show a value
/// and go whole, as Hangul's 지움 takes them.
pub(super) fn field_text_stays(field: &Field) -> bool {
    field.command.starts_with("MEMO/") || proof_label(&field.command).is_some()
        || matches!(field.field_type, FieldType::Hyperlink | FieldType::Memo | FieldType::Bookmark | FieldType::PrivateInfoSecurity
            | FieldType::TableOfContents)
}

fn kind_of(control: &Control, list: usize) -> StoryKind {
    match control {
        Control::Table(table) => if list < table.cells.len() { StoryKind::Cell } else { StoryKind::Caption },
        Control::Shape(shape) => {
            let text_box = match shape.as_ref() {
                ShapeObject::Picture(_) => false,
                // Every list of a group but its own caption, which comes last.
                ShapeObject::Group(group) => group.caption.is_none() || list + 1 < story_lists(control).len(),
                other => other.drawing().is_some_and(|drawing| drawing.text_box.is_some()) && list == 0,
            };
            if text_box { StoryKind::TextBox } else { StoryKind::Caption }
        }
        Control::Header(_) => StoryKind::Header,
        Control::Footer(_) => StoryKind::Footer,
        Control::Footnote(_) => StoryKind::Footnote,
        Control::Endnote(_) => StoryKind::Endnote,
        Control::HiddenComment(_) => StoryKind::HiddenComment,
        Control::Field(_) => StoryKind::Memo,
        _ => StoryKind::Caption,
    }
}

pub(super) const MAX_DEPTH: usize = 8;

/// The list a [`walk`] is in.
#[derive(Clone)]
struct Within {
    section: usize,
    master: Option<usize>,
    /// The body paragraph and the steps down to the list's owner; None for the outermost list.
    inner: Option<(usize, Vec<(usize, usize, usize)>, usize, usize)>,
    kind: StoryKind,
}

fn walk<'a>(list: &'a [Paragraph], within: &Within, meet: &mut dyn FnMut(StoryPlace, StoryKind, &'a Paragraph)) {
    for (index, paragraph) in list.iter().enumerate() {
        let (root, steps) = match &within.inner {
            None => (index, Vec::new()),
            Some((root, steps, control, story)) => {
                let mut steps = steps.clone();
                steps.push((*control, *story, index));
                (*root, steps)
            }
        };
        meet(StoryPlace { section: within.section, master: within.master, root, steps: steps.clone() }, within.kind, paragraph);
        if steps.len() >= MAX_DEPTH {
            continue;
        }
        for (control, item) in paragraph.controls.iter().enumerate() {
            for (story, inner) in story_lists(item).into_iter().enumerate() {
                let next = Within { inner: Some((root, steps.clone(), control, story)), kind: kind_of(item, story), ..within.clone() };
                walk(inner, &next, meet);
            }
        }
    }
}

pub(super) fn scalar_byte(text: &str, scalar: usize) -> usize {
    text.char_indices().nth(scalar).map_or(text.len(), |(byte, _)| byte)
}

pub(super) fn byte_scalar(text: &str, byte: usize) -> Option<usize> {
    text.get(..byte).map(|prefix| prefix.chars().count())
}

fn controls_of(paragraph: &Paragraph) -> Vec<StoryControl> {
    let positions = paragraph.control_text_positions();
    let mut found: Vec<StoryControl> = paragraph.controls.iter().enumerate().map(|(slot, control)| {
        let range = paragraph.field_ranges.iter().find(|range| range.control_idx == slot);
        let at = range.map_or_else(|| positions.get(slot).copied().unwrap_or(0), |range| range.start_char_idx);
        let (command, name) = match control {
            Control::Field(field) => (field.command.clone(), field.ctrl_data_name.clone().unwrap_or_default()),
            Control::Bookmark(bookmark) => (String::new(), bookmark.name.clone()),
            _ => (String::new(), String::new()),
        };
        StoryControl {
            slot, label: control_label(control), byte: scalar_byte(&paragraph.text, at),
            text: range.map(|range| scalar_byte(&paragraph.text, range.start_char_idx)..scalar_byte(&paragraph.text, range.end_char_idx)),
            command, name, is_field: matches!(control, Control::Field(_)),
        }
    }).collect();
    found.extend(paragraph.title_marks.iter().enumerate().map(|(index, mark)| StoryControl {
        slot: TITLE_SLOT + index, label: if mark.ignore { "제목 차례 표시" } else { "차례 숨기기" }.to_owned(),
        byte: scalar_byte(&paragraph.text, mark.char_idx), text: None, command: String::new(), name: String::new(), is_field: false,
    }));
    found
}

fn alignment_code(alignment: Alignment) -> u8 {
    match alignment {
        Alignment::Justify => 0,
        Alignment::Left => 1,
        Alignment::Right => 2,
        Alignment::Center => 3,
        Alignment::Distribute => 4,
        Alignment::Split => 5,
    }
}

fn rgb(color: u32) -> Option<[u8; 3]> {
    let [red, green, blue, none] = color.to_le_bytes();
    (none == 0).then_some([red, green, blue])
}

impl EngineDocument {
    /// Every paragraph of the document in document order, 바탕쪽 last in its section.
    pub(crate) fn listed_story_paragraphs(&self) -> Vec<StoryParagraphInfo> {
        let mut found = Vec::new();
        let mut meet = |place: StoryPlace, kind: StoryKind, paragraph: &Paragraph| {
            let anchor = BodyParagraph { section: place.section, paragraph: place.root };
            let cell = match (place.master, place.steps.as_slice()) {
                (None, &[(control, list, _)]) if kind == StoryKind::Cell => {
                    match super::body_paragraph(&self.core, anchor).and_then(|owner| owner.controls.get(control)) {
                        Some(Control::Table(table)) => table.cells.get(list).map(|cell| (anchor, control, cell.row, cell.col)),
                        _ => None,
                    }
                }
                _ => None,
            };
            found.push(StoryParagraphInfo {
                place, kind, text: paragraph.text.clone(), style: paragraph.style_id, controls: controls_of(paragraph), ends: paragraph.orphan_field_ends.len(), cell,
            });
        };
        for (index, section) in self.core.document().sections.iter().enumerate() {
            walk(&section.paragraphs, &Within { section: index, master: None, inner: None, kind: StoryKind::Body }, &mut meet);
            for (master, page) in section.section_def.master_pages.iter().enumerate() {
                walk(&page.paragraphs, &Within { section: index, master: Some(master), inner: None, kind: StoryKind::MasterPage }, &mut meet);
            }
        }
        found
    }

    /// The place of a body table's cell paragraph.
    pub(crate) fn cell_story_address(&self, at: CellParagraph) -> Option<StoryAddress> {
        let table = super::body_table(&self.core, at.table)?;
        let cell = table.cell_index_at(at.row, at.column)?;
        table.cells.get(cell)?.paragraphs.get(at.paragraph)?;
        let anchor = at.table.anchor;
        Some(StoryPlace { section: anchor.section, master: None, root: anchor.paragraph, steps: vec![(at.table.control, cell, at.paragraph)] })
    }

    /// The caret's own address of the paragraph at `at`, when it is in the body, a cell (merged and
    /// nested ones too) or a body text box.
    pub(crate) fn story_text_place(&self, at: &StoryAddress) -> Option<crate::CommentParagraph> {
        use ::rhwp::model::control::Control;
        if at.master.is_some() {
            return None;
        }
        let anchor = BodyParagraph { section: at.section, paragraph: at.root };
        let mut host = super::body_paragraph(&self.core, anchor)?;
        if let [(control, 0, paragraph)] = at.steps[..] {
            if matches!(host.controls.get(control)?, Control::Shape(shape) if shape.drawing().is_some_and(|drawing| drawing.text_box.is_some())) {
                let owner = crate::BodyObjectAddress { anchor, control };
                return Some(crate::CommentParagraph::Story(crate::StoryParagraph::TextBox { owner, paragraph }));
            }
        }
        let mut path = Vec::with_capacity(at.steps.len());
        for &(control, cell, paragraph) in &at.steps {
            let Control::Table(table) = host.controls.get(control)? else { return None };
            let cell = table.cells.get(cell)?;
            path.push(crate::CellPathStep { control, row: cell.row, column: cell.col, paragraph });
            host = cell.paragraphs.get(paragraph)?;
        }
        Some(match path[..] {
            [] => crate::CommentParagraph::Body(anchor),
            [step] => crate::CommentParagraph::Story(crate::StoryParagraph::Cell(CellParagraph {
                table: crate::TableAddress { anchor, control: step.control }, row: step.row, column: step.column, paragraph: step.paragraph,
            })),
            _ => crate::CommentParagraph::NestedCell(crate::NestedCellAddress { anchor, path }),
        })
    }

    /// The caption the paragraph at `at` stands in, when its object is drawn with an address of its
    /// own: in the body, a cell, a text box or a note, not inside a group.
    pub(crate) fn story_caption_place(&self, at: &StoryAddress) -> Option<crate::TextBoxPlace> {
        if at.master.is_some() {
            return None;
        }
        let (&(control, list, _), outer) = at.steps.split_last()?;
        let mut steps = Vec::with_capacity(outer.len());
        let mut host = super::body_paragraph(&self.core, BodyParagraph { section: at.section, paragraph: at.root })?;
        for &(control, list, paragraph) in outer {
            let item = host.controls.get(control)?;
            let plain = match item {
                Control::Table(table) => list < table.cells.len(),
                Control::Shape(shape) => list == 0 && shape.drawing().is_some_and(|drawing| drawing.text_box.is_some()),
                Control::Footnote(_) | Control::Endnote(_) => true,
                _ => false,
            };
            if !plain {
                return None;
            }
            steps.push(crate::ObjectStep { control, cell: list, paragraph });
            host = story_lists(item).into_iter().nth(list)?.get(paragraph)?;
        }
        (kind_of(host.controls.get(control)?, list) == StoryKind::Caption).then_some(())?;
        crate::TextBoxPlace::caption(&crate::ObjectPath { section: at.section, paragraph: at.root, steps, control })
    }

    /// Whether every character of each range, and its paragraph, has `format`. An empty range
    /// looks at the paragraph and the character there.
    pub(crate) fn story_format_matches(&self, ranges: &[(StoryAddress, std::ops::Range<usize>)], format: &StoryFormat) -> Vec<bool> {
        ranges.iter().map(|(place, bytes)| self.range_has_format(place, bytes, format)).collect()
    }

    fn range_has_format(&self, place: &StoryAddress, bytes: &std::ops::Range<usize>, format: &StoryFormat) -> bool {
        let info = &self.core.document().doc_info;
        let Some(paragraph) = change::paragraph_at(&self.core, place) else { return false };
        let mut character_style = None;
        if let Some(id) = format.style {
            let Some(style) = info.styles.get(usize::from(id)) else { return false };
            if style.style_type == 1 {
                character_style = Some(u32::from(style.char_shape_id));
            } else if paragraph.style_id != id {
                return false;
            }
        }
        let wanted = &format.paragraph;
        if *wanted != StoryParagraphFormat::default() {
            let Some(shape) = info.para_shapes.get(usize::from(paragraph.para_shape_id)) else { return false };
            let same = |wanted: Option<i32>, has: i32| wanted.is_none_or(|wanted| (wanted - has).abs() <= 10);
            let fits = wanted.alignment.is_none_or(|code| code == alignment_code(shape.alignment))
                && same(wanted.left, shape.margin_left) && same(wanted.right, shape.margin_right)
                && same(wanted.first_line, shape.indent) && same(wanted.before, shape.spacing_before)
                && same(wanted.after, shape.spacing_after)
                && wanted.line_spacing.is_none_or(|percent| shape.line_spacing_type == LineSpacingType::Percent && shape.line_spacing == percent);
            if !fits {
                return false;
            }
        }
        if format.character == StoryCharacterFormat::default() && character_style.is_none() {
            return true;
        }
        let (Some(start), Some(end)) = (byte_scalar(&paragraph.text, bytes.start), byte_scalar(&paragraph.text, bytes.end)) else { return false };
        (start..end.max(start + 1)).all(|index| {
            let id = paragraph.char_shape_id_at(index).unwrap_or(0);
            character_style.is_none_or(|style| style == id) && self.character_matches(id, &format.character)
        })
    }

    fn character_matches(&self, id: u32, wanted: &StoryCharacterFormat) -> bool {
        let info = &self.core.document().doc_info;
        let Some(shape) = info.char_shapes.get(id as usize) else { return false };
        let is = |wanted: Option<bool>, has: bool| wanted.is_none_or(|wanted| wanted == has);
        is(wanted.bold, shape.bold) && is(wanted.italic, shape.italic)
            && is(wanted.underline, shape.underline_type != UnderlineType::None) && is(wanted.strike, shape.strikethrough)
            && is(wanted.outline, shape.outline_type != 0) && is(wanted.shadow, shape.shadow_type != 0)
            && is(wanted.emboss, shape.emboss) && is(wanted.engrave, shape.engrave)
            && is(wanted.superscript, shape.superscript) && is(wanted.subscript, shape.subscript)
            && wanted.size.is_none_or(|size| size == shape.base_size)
            && wanted.color.is_none_or(|color| rgb(shape.text_color) == Some(color))
            && wanted.shade.is_none_or(|shade| rgb(shape.shade_color).unwrap_or([255, 255, 255]) == shade)
            && wanted.ratio.is_none_or(|ratio| shape.ratios[0] == ratio)
            && wanted.spacing.is_none_or(|spacing| shape.spacings[0] == spacing)
            && wanted.font.as_ref().is_none_or(|name| info.font_faces.iter().zip(shape.font_ids).any(|(faces, id)| {
                faces.get(usize::from(id)).is_some_and(|font| font.name.eq_ignore_ascii_case(name))
            }))
    }

    /// Each body paragraph's lines in order: (the paragraph, the byte its line starts at).
    pub(crate) fn body_line_starts(&self) -> Vec<(BodyParagraph, usize)> {
        let mut lines = Vec::new();
        for (section, body) in self.core.document().sections.iter().enumerate() {
            for (paragraph, owner) in body.paragraphs.iter().enumerate() {
                let at = BodyParagraph { section, paragraph };
                let before = lines.len();
                for line in &owner.line_segs {
                    // Lines beside an 어울림 object come in pieces at one height: one line.
                    let start = owner.char_offsets.partition_point(|&offset| offset < line.text_start);
                    let byte = scalar_byte(&owner.text, start);
                    if lines.len() == before || lines.last().is_some_and(|&(_, last)| last < byte) {
                        lines.push((at, byte));
                    }
                }
                if lines.len() == before {
                    lines.push((at, 0));
                }
            }
        }
        lines
    }

    /// The styles in number order: (number, name, whether it is a character style).
    pub(crate) fn story_styles(&self) -> Vec<(u8, String, bool)> {
        self.core.document().doc_info.styles.iter().take(256).enumerate()
            .map(|(id, style)| (id as u8, style.local_name.clone(), style.style_type == 1)).collect()
    }

    /// 문서 속성: each property's name and value, as 문서 속성 삽입 offers them: the six of 문서 요약,
    /// 마지막 저장한 사람, the stored times (UTC, as 2026-12-20T05:04:03Z) and the document's own others.
    pub(crate) fn document_properties(&self) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = Vec::new();
        if let Some(summary) = self.document_summary() {
            for (name, value) in ["제목", "주제", "지은이", "키워드", "기타", "날짜"].into_iter().zip(&summary.values) {
                found.push((name.to_owned(), value.clone()));
            }
            found.push(("마지막 저장한 사람".to_owned(), summary.last_saved_by));
        }
        let times: serde_json::Value = serde_json::from_str(&self.core.get_document_stored_information_native()).unwrap_or_default();
        for (name, key) in [("만든 날짜", "created"), ("마지막 저장한 날짜", "modified"), ("마지막 인쇄한 날짜", "lastPrinted")] {
            let stored = times[key].as_object().and_then(|value| value.values().filter_map(serde_json::Value::as_str).find(|text| text.ends_with('Z') && !text.starts_with("1601-")));
            found.push((name.to_owned(), stored.unwrap_or("").to_owned()));
        }
        // 사용자 지정, from Jueony's stream of an HWP file or the package, then the package's others.
        found.extend(self.custom_properties());
        let package = self.core.document().hwpx_aux_entry("Contents/content.hpf").map(String::from_utf8_lossy);
        found.extend(package.map(|xml| own_properties(&xml)).unwrap_or_default().into_iter()
            .filter(|(name, _)| !name.starts_with(super::document_details::META_PREFIX)));
        found
    }

    /// Makes `edit` as one change; nothing changes when it fails.
    pub(crate) fn apply_story_edit(&mut self, edit: &StoryEdit) -> Result<StoryEditOutcome, EditDocumentError> {
        let checkpoint = self.checkpoint().map_err(|_| EditDocumentError::EditFailed)?;
        let result = self.make_story_edit(edit);
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(EditDocumentError::RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| EditDocumentError::RecoveryFailed)?;
        result
    }

    fn make_story_edit(&mut self, edit: &StoryEdit) -> Result<StoryEditOutcome, EditDocumentError> {
        let outcome = self.atomic_edit(|core| change::apply(core, edit))?;
        // What goes in or out as structure must read back from both formats.
        if outcome.changed == 0 || matches!(edit, StoryEdit::Replace { .. }) {
            return Ok(outcome);
        }
        let now = self.body_measure();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            // A document one format cannot hold as it was keeps that refusal for its saving.
            let Ok(bytes) = self.encode(format) else { continue };
            let back = EngineDocument::open(&bytes).map_err(|_| EditDocumentError::EditFailed)?;
            if back.body_measure() != now {
                return Err(EditDocumentError::UnsupportedContent);
            }
        }
        Ok(outcome)
    }

    /// How many body paragraphs there are and how many characters other than blanks they hold.
    fn body_measure(&self) -> (usize, usize) {
        let paragraphs = || self.core.document().sections.iter().flat_map(|section| section.paragraphs.iter());
        (paragraphs().count(), paragraphs().map(|paragraph| paragraph.text.chars().filter(|ch| !ch.is_whitespace()).count()).sum())
    }

    /// Whether the paragraph at `place` can be rewritten.
    pub(crate) fn story_is_editable(&self, place: &StoryAddress) -> bool {
        change::paragraph_at(&self.core, place).is_some_and(|paragraph| Flow::read(paragraph).is_some())
    }
}

/// The `<opf:meta name="…">` properties of an HWPX package that 문서 요약 does not show.
fn own_properties(xml: &str) -> Vec<(String, String)> {
    const KNOWN: [&str; 8] = ["subject", "creator", "keyword", "description", "date", "lastsaveby", "CreatedDate", "ModifiedDate"];
    let plain = |text: &str| text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
    let mut found = Vec::new();
    for element in xml.split("<opf:meta ").skip(1) {
        let Some((attributes, rest)) = element.split_once('>') else { continue };
        let quoted = |name: &str| attributes.split_once(&format!("{name}=\"")).and_then(|(_, value)| value.split_once('"')).map(|(value, _)| plain(value));
        let Some(name) = quoted("name").filter(|name| !KNOWN.contains(&name.as_str())) else { continue };
        // The value is the element's text, or its `content` when that is not only the type's name.
        let text = if attributes.ends_with('/') { String::new() } else { plain(rest.split('<').next().unwrap_or("")) };
        let value = if text.is_empty() { quoted("content").filter(|value| value != "text").unwrap_or_default() } else { text };
        found.push((name, value));
    }
    found
}
