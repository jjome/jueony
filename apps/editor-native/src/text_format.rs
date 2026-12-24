//! 글자 모양 and 문단 모양 wherever text stands: the body, table cells (merged and nested ones, F5
//! cell blocks), text boxes, 머리말/꼬리말 and 각주/미주. A request carries only the settings to
//! change, is one undo step, and leaves every other setting of each run and paragraph alone.

use std::ops::Range;

use crate::model::{
    BodyCharacterEffects, BodyCharacterMetrics, BodyScript, CharacterFrame, PageLength, ParagraphAlignment, ParagraphBreaking,
    ParagraphFrame, ParagraphGeometry, ParagraphOptions, ParagraphTabs, TextPosition,
};
use crate::{CellConversionSpan, ConversionPlace, FieldInputSpec};

/// What a change of shape applies to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatTarget {
    /// A body block; both ends may be the caret. Tables and boxes inside it keep their shapes.
    Body { start: TextPosition, end: TextPosition },
    /// A block in a table's cell (an empty one is the caret) or an F5 cell block.
    Cell(CellConversionSpan),
    /// Paragraphs of text boxes, 머리말/꼬리말 or 각주/미주, each with the bytes taken.
    Places(Vec<(ConversionPlace, Range<usize>)>),
}

/// The character settings to change; `None` (and 0 for the steps) leaves a setting alone. A pair is
/// (what the dialog opened with, what it was closed with): only its differing parts change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterChange {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub script: Option<BodyScript>,
    /// Hundredths of a point.
    pub size: Option<i32>,
    pub fonts: [Option<u16>; 7],
    /// Faces named instead; one the document does not declare joins it as a TrueType face.
    pub new_fonts: [Option<String>; 7],
    pub color: Option<[u8; 3]>,
    /// 음영 색; white means none (and takes 형광펜 off too).
    pub shade: Option<[u8; 3]>,
    /// 형광펜 in this colour: Hangul's marks around the text.
    pub pen: Option<[u8; 3]>,
    pub metrics: Option<(BodyCharacterMetrics, BodyCharacterMetrics)>,
    pub effects: Option<(BodyCharacterEffects, BodyCharacterEffects)>,
    pub frame: Option<CharacterFrame>,
    /// Added to each run's own size, 자간 and 장평.
    pub size_step: i32,
    pub spacing_step: i8,
    pub ratio_step: i8,
}

/// The paragraph settings to change, like [`CharacterChange`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphChange {
    pub alignment: Option<ParagraphAlignment>,
    pub geometry: Option<(ParagraphGeometry, ParagraphGeometry)>,
    /// Added to each paragraph's own left margin, right margin and indent (200 per point).
    pub measure_step: (i32, i32, i32),
    pub line_spacing: Option<i32>,
    pub line_spacing_step: i32,
    pub breaking: Option<(ParagraphBreaking, ParagraphBreaking)>,
    pub options: Option<(ParagraphOptions, ParagraphOptions)>,
    pub frame: Option<ParagraphFrame>,
    pub tabs: Option<ParagraphTabs>,
    pub style: Option<u8>,
    pub head: Option<ParagraphHead>,
}

/// 문단 머리: what a paragraph starts with. Numbering and bullet ids count from 1, levels from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParagraphHead {
    None,
    Outline(u8),
    Number(u16, u8),
    Bullet(u16),
}

/// A numbering of 사용자 정의: each of ten levels' text (`^1` is level 1's number, `^:` level 10's) with its number kind
/// (0 to 14: 1 ① I i A a Ⓐ ⓐ 가 ㉮ ㄱ ㉠ 일 一 ㊀).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberingSpec {
    pub levels: [(String, u8); 10],
    pub start: u16,
}

impl NumberingSpec {
    /// Seven levels from 1, the last three blank as in Hangul's own numberings.
    pub fn of_seven(levels: [(&str, u8); 7]) -> Self {
        Self { levels: std::array::from_fn(|level| levels.get(level).map_or((String::new(), 0), |(text, code)| ((*text).to_owned(), *code))), start: 1 }
    }
}

/// 개요 번호 모양 as Hangul 2024 stores one: ten levels' text and number kind, 자동 내어 쓰기 and each
/// level's 본문과의 거리 in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutlineScheme<'a> {
    pub levels: [(&'a str, u8); 10],
    pub auto_indent: bool,
    pub text_offsets: [u8; 10],
}

/// A list the document does not have yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewList {
    Numbering { spec: NumberingSpec, level: u8 },
    Bullet(char),
    /// 확인용 글머리표: the mark and its ticked form.
    CheckBullet(char, char),
    /// A PNG or JPEG picture.
    PictureBullet(Vec<u8>),
}

/// One change of shape: an undo step over everything `target` reaches.
#[derive(Clone, Debug, PartialEq)]
pub struct FormatRequest {
    pub target: FormatTarget,
    pub characters: CharacterChange,
    pub paragraphs: ParagraphChange,
    /// Adds this list to the document and puts it on the paragraphs; the other settings then stay.
    pub new_list: Option<NewList>,
}

impl FormatRequest {
    pub fn characters(target: FormatTarget, characters: CharacterChange) -> Self {
        Self { target, characters, paragraphs: ParagraphChange::default(), new_list: None }
    }

    pub fn paragraphs(target: FormatTarget, paragraphs: ParagraphChange) -> Self {
        Self { target, characters: CharacterChange::default(), paragraphs, new_list: None }
    }

    pub fn new_list(target: FormatTarget, list: NewList) -> Self {
        Self { new_list: Some(list), ..Self::paragraphs(target, ParagraphChange::default()) }
    }
}

/// The character and paragraph shape where a target starts.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLook {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub script: BodyScript,
    pub size: i32,
    pub fonts: [u16; 7],
    pub color: [u8; 3],
    pub shade: [u8; 3],
    pub metrics: BodyCharacterMetrics,
    pub effects: BodyCharacterEffects,
    pub frame: CharacterFrame,
    pub alignment: ParagraphAlignment,
    pub geometry: ParagraphGeometry,
    pub line_spacing: i32,
    pub breaking: ParagraphBreaking,
    pub options: ParagraphOptions,
    pub paragraph_frame: ParagraphFrame,
    pub tabs: ParagraphTabs,
    pub style: u8,
    pub head: ParagraphHead,
}

/// What [`crate::Jueony::insert_in_story`] puts in a paragraph outside the body.
#[derive(Clone, Debug, PartialEq)]
pub enum StoryObject {
    /// A PNG, JPEG, BMP or TIFF picture.
    Png { width: PageLength, height: PageLength, bytes: Vec<u8> },
    Ole { storage: Vec<u8>, width: PageLength, height: PageLength, icon: bool, link: bool },
    /// By the kinds of [`crate::Jueony::insert_shape`].
    Shape { kind: u8, width: PageLength, height: PageLength, text: String },
    /// By the kinds of [`crate::Jueony::insert_form_object`].
    Form { kind: u8 },
    Field { spec: FieldInputSpec, editable: bool },
    InputField { guide: String },
    Hyperlink { text: String, uri: String },
    Equation { script: String },
    /// A table in a paragraph of its own; the place given back is then that paragraph's number in
    /// the cell or text box.
    Table { rows: u16, columns: u16 },
}

/// One paragraph style of a 스타일마당 set. Lengths are 200 per point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleSetEntry {
    pub name: String,
    /// Hundredths of a point.
    pub size: i32,
    pub bold: bool,
    pub color: [u8; 3],
    pub alignment: ParagraphAlignment,
    pub margin_left: i32,
    pub indent: i32,
    pub spacing_before: i32,
    pub spacing_after: i32,
    pub line_spacing: i32,
}
