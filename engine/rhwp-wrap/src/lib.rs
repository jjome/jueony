//! The native document boundary for Jueony.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphTabStop {
    pub position: u32,
    pub alignment: u8,
    pub leader: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParagraphTabs {
    pub stops: Vec<ParagraphTabStop>,
    pub auto_left: bool,
    pub auto_right: bool,
}

pub use rhwp::line_numbers::{LineNumberRestart, SectionLineNumbers};
pub use rhwp::page_border_policy::{PageBorderInclusion, PageBorderPages, SectionPageBorderPolicy};
pub use rhwp::section_settings::{SectionPageStart, SectionSettings};
pub use rhwp::presentation::{
    Presentation, PresentationAsset, PresentationColor, PresentationFill, PresentationGradation, PresentationImage,
    EFFECT_NAMES as PRESENTATION_EFFECT_NAMES, IMAGE_MODE_NAMES as PRESENTATION_IMAGE_MODES, PRESENTATION_SHOW_TIME,
};

/// How a host measures a letter the engine's width tables lack: the advance in its font, as a
/// share of the font size.
pub use ::rhwp::renderer::layout::GlyphMeasurer;

/// Lets the host measure the letters the engine's width tables lack (Greek, Cyrillic, extended
/// Latin…) with the font it draws them in, so the layout and the painting agree. Set once, before
/// any document is laid out; later calls are ignored.
pub fn set_glyph_measurer(measure: GlyphMeasurer) {
    let _ = ::rhwp::renderer::layout::GLYPH_MEASURER.set(measure);
}

mod annotation_types;
mod chart_draw;
mod chart_part;
mod chart_trend;
mod ink;
mod mirror;
pub use annotation_types::*;

mod rhwp;
mod story_screens;
pub use story_screens::{EditedStory, MasterPageChange, MasterPageInfo, MasterPageKind, StoryScreen, TextBoxPlace};
pub use rhwp::object_geometry::{ConnectorEnd, DrawnKind, DrawnShape, ObjectEdit, ObjectGeometry, ObjectKind as GeometryKind};
pub use rhwp::ReadBodySectionSpan;
pub use rhwp::control_codes::CONTROL_CODE_KINDS;
pub use rhwp::{CaptionEdit, CaptionPlace, CellDiagonal, CellFill, CellLook, CellSettings, CellsAt, CellsEdit, CellsState, GalleryPart, TableGallery, TableMargins};
pub use rhwp::{
    ObjectAlignment, ObjectEquation, ObjectFill, ObjectGradient, ObjectKind, ObjectLine, ObjectLook, ObjectPicture, ObjectShadow,
    ObjectTextBox, PictureGlowLook, PictureReflectionLook, PictureShadowLook,
};
pub use rhwp::{DirectStoryForm, DirectStoryFormParagraph, DirectStoryFormTarget, FlatTableForm, BodyOleObject, OleFrame, FormSourceParagraph, FieldInput, LocalMoment, date_code_text, ContentsMarks, MailMergeField, TableBorder, TableFlip, CellStart, TableGrid, TableGridCell, TableOp, TableOpOutcome, TableResize, TableGradient, PageBorderEntry, PageBorderLine, PageBorderSetting, PageFill, PageFillPicture, TablePlacementState, TablePosition};
pub use rhwp::link_places::{LinkPlace, LinkPlaces, LINK_TO_BOOKMARK, LINK_TO_EQUATION, LINK_TO_OUTLINE, LINK_TO_PICTURE, LINK_TO_TABLE};
pub use rhwp::{DocumentInsertOptions, PageNumberText};
pub use rhwp::{DocumentFont, DocumentPictureFile};
pub use rhwp::svg_raster::{equation_svg, svg_outlines, svg_to_png, OutlineSegment, OutlineStep};
pub use rhwp::read_linked_pictures_on_open;
pub use rhwp::{DocumentPicture, DocumentVideo, NewPicture, NewVideo, PictureAssetChange, PictureSource, VectorPiece};
pub use rhwp::DocumentSummary;
pub use rhwp::document_security::{DistributionLimits, DocumentScript, PrivateDetail, PrivateField, PrivatePlace, distribution_limits, open_distribution_document, open_password_document, release_distribution_document};
pub use rhwp::{CopyPart, document_copy};
pub use rhwp::objects_as_pictures;
pub use rhwp::compound_streams;
pub use rhwp::{translated_document, translation_texts};
pub use rhwp::{DocumentDifference, KeptVersion, TrackedChange, TrackingChoice, TrackingSession, TrackingView};
pub use rhwp::{StoryAddress, StoryCharacterFormat, StoryControl, StoryEdit, StoryEditOutcome, StoryField, StoryFormat, StoryKind, StoryLine, StoryLineTabs, StoryParagraphFormat, StoryParagraphInfo, STORY_CONTROL_LABELS};
pub use rhwp::cell_formula::{FORMULA_FORMATS, WRONG_FORMULA, valid_formula_format};
pub use rhwp::{XmlFieldSpec, XmlFormEdit, XmlFormField, XmlFormPart, XmlFormPlace, XmlFormStep, XmlFormStreams};
pub use rhwp::{ReadingBlock, ReadingCell, ReadingContent, ReadingInline, ReadingNote, ReadingParagraph, ReadingStyle};
pub use rhwp::{MAIL_MERGE_ADDRESS_FIELDS, mail_merge_address_command};
/// 글자 바꾸기 over selected characters: the same count back, one for one.
pub use rhwp::convert_characters;
pub use rhwp::{CharacterChange, CharacterLook, FormatTarget, NewList, NumberingSpec, OutlineScheme, ParagraphChange, ParagraphHead, ParagraphLook, StoryObject, StyleSetEntry, NUMBER_FORMAT_COUNT};
pub use rhwp::header_footer_view::TwoParagraphHeaderFooter;
pub use rhwp::story_evidence::{ParagraphRecordIdentity, StoryFormatEvidence};

pub use rhwp::clip_piece::{ClipContent, ClipPiece, ClipPlace, ClipSource, ClipSpot, ClipTable, ShapeCopyParts, SpanFormat};
pub use rhwp::page_paper_paste::BodyPagePaperPaste;

pub use rhwp::table_projection::{
    BottomCaptionCellGeometry, CaptionRunGeometry, NestedBottomCaptionEvidence, NestedTopCaptionEvidence,
    NestedVerticalCaptionCreation, NestedTopCaptionRemoval,
    ProjectedCellText, ProjectedRightCaption, ProjectedRightTextBox, ProjectedTableCell, ProjectedTableOwner, TableCellPage, TableOwnerStep,
};

use std::fmt;
use std::ops::Range;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NestedCellAddress {
    pub anchor: BodyParagraph,
    pub path: Vec<CellPathStep>,
}

/// 글자 방향.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextDirection {
    /// 가로쓰기.
    Horizontal,
    /// 세로쓰기, 영문 눕힘.
    RotatedLatin,
    /// 세로쓰기, 영문 세움.
    UprightLatin,
}

/// 글자 방향 설정's 적용 범위.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SectionDirectionScope {
    /// The sections from the first to the last, both included.
    Sections(usize, usize),
    Document,
    /// 새 구역으로: split at the position, and the part after it.
    NewSection(TextPosition),
    /// 선택된 문자열: the block as a section of its own.
    SelectedText(TextPosition, TextPosition),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NestedVerticalCaption {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NestedCaptionDirection {
    Vertical(NestedVerticalCaption),
    Left,
    Right,
}

/// The narrow manual edit adds or removes one trailing ASCII letter.
pub fn is_nested_caption_end_change(source: &str, replacement: &str) -> bool {
    let letter = |suffix: &str| matches!(suffix.as_bytes(), [letter] if letter.is_ascii_alphabetic());
    replacement.strip_prefix(source).is_some_and(letter) || source.strip_prefix(replacement).is_some_and(letter)
}

fn is_hangul_syllable(ch: char) -> bool {
    ('\u{ac00}'..='\u{d7a3}').contains(&ch)
}

/// Supported text for a single-run Korean caption end edit.
pub fn supports_nested_hangul_caption_text(text: &str) -> bool {
    let mut emoji = 0;
    let allowed = text.chars().all(|ch| {
        if ('\u{1f300}'..='\u{1faff}').contains(&ch) {
            emoji += 1;
            true
        } else { is_hangul_syllable(ch) || ch == ' ' }
    });
    allowed && emoji == 1 && text.starts_with(is_hangul_syllable) && text.ends_with(is_hangul_syllable)
}

/// Local-only edit for a single-run Korean caption with one emoji.
pub fn is_nested_hangul_caption_end_change(source: &str, replacement: &str) -> bool {
    let one = |suffix: &str| {
        let mut chars = suffix.chars();
        chars.next().is_some_and(is_hangul_syllable) && chars.next().is_none()
    };
    supports_nested_hangul_caption_text(source) && supports_nested_hangul_caption_text(replacement)
        && (replacement.strip_prefix(source).is_some_and(one) || source.strip_prefix(replacement).is_some_and(one))
}

/// Manual top-caption edit, including bounded plain Hangul without an emoji.
pub fn is_manual_nested_hangul_caption_end_change(source: &str, replacement: &str) -> bool {
    let plain = |text: &str| text.chars().count() <= 24
        && text.starts_with(is_hangul_syllable) && text.ends_with(is_hangul_syllable)
        && text.chars().all(|ch| is_hangul_syllable(ch) || ch == ' ');
    let one = |suffix: &str| {
        let mut chars = suffix.chars();
        chars.next().is_some_and(is_hangul_syllable) && chars.next().is_none()
    };
    is_nested_hangul_caption_end_change(source, replacement)
        || (plain(source) && plain(replacement)
            && (replacement.strip_prefix(source).is_some_and(one) || source.strip_prefix(replacement).is_some_and(one)))
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CellPathStep {
    pub control: usize,
    pub row: u16,
    pub column: u16,
    pub paragraph: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NestedCellRange {
    pub address: NestedCellAddress,
    pub bytes: Range<usize>,
}

pub enum CharacterStyleRange {
    Body(TextRange),
    NestedCell(NestedCellRange),
}

/// Whether the text that stores a character style's shape can be attributed
/// to that style alone. HWP and HWPX keep no style ID on a run: the stored
/// character-shape ID is the only durable link to the definition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CharacterStyleOwnership {
    /// No other style declares the shape. Direct formatting never resolves to
    /// a shape that a character style declares, so every run that stores it
    /// belongs to this style.
    Owned,
    /// These other style definitions declare the same shape. Their text and
    /// this style's text cannot be told apart.
    SharedWithStyles(Vec<u8>),
    /// A numbering head or bullet draws with the same shape.
    ReferencedByResources,
}

/// The story that holds a linked character range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterStyleStory {
    /// Body paragraphs, including table cells anchored in the body.
    Body,
    Header,
    Footer,
    Footnote,
    Endnote,
    /// Hidden comments and field memos.
    Memo,
    TextBox,
    /// Table, picture and drawing captions.
    Caption,
    MasterPage,
}

/// One stretch of text that stores the shape declared by a character style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterStyleLinkedRange {
    /// The body paragraph that anchors the story's outermost control. For a
    /// master page it is the first paragraph of its section.
    pub anchor: BodyParagraph,
    pub story: CharacterStyleStory,
    /// The text is in a table cell of that story.
    pub in_table: bool,
    /// UTF-8 bytes in the paragraph that holds the text.
    pub bytes: Range<usize>,
    pub text: String,
}

/// The stored link between a named character style and the text using it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterStyleLink {
    /// The character-shape record ID the style declares.
    pub shape: u16,
    /// Identity of the declaration and its shape content. A definition edit
    /// must present the value read from the current document.
    pub definition: [u8; 32],
    pub ownership: CharacterStyleOwnership,
    /// Text in every story that a definition edit moves to the new definition.
    pub linked: Vec<CharacterStyleLinkedRange>,
    /// Stored references outside the listed text, such as paragraph-end marks,
    /// overlapped characters and duplicated master page copies. A definition
    /// edit of an owned style moves them as well.
    pub other_references: usize,
}

/// Properties to change in a character style definition. `None` keeps the value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterStyleDefinitionChange {
    pub weight: Option<FontWeight>,
    pub slant: Option<FontSlant>,
    /// Turns the bottom underline on or off. Its colour and line shape stay.
    pub underline: Option<bool>,
    pub strikethrough: Option<bool>,
    /// Size in hundredths of a point, from 100 through 20000.
    pub size: Option<i32>,
    /// Text colour as red, green and blue.
    pub text_color: Option<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterStyleDefinitionEdit {
    pub changed: bool,
    /// The character-shape record the style declares after the edit.
    pub shape: u16,
    /// Linked text ranges that received the new definition.
    pub ranges: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellSearchFragment {
    pub page_index: u32,
    pub run: usize,
    pub utf16: Range<u32>,
    pub bounds: Rect,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NewDocument {
    #[default]
    A4Portrait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentFormat {
    Hwp,
    Hwpx,
}

/// A read-only hit on a rendered run in a rectangle one group below a root body group.
#[derive(Debug, Clone, PartialEq)]
pub struct NestedGroupTextHit {
    pub group: BodyObjectAddress,
    pub children: [usize; 2],
    pub utf16: std::ops::Range<usize>,
    pub bounds: Rect,
}

/// N014: a read-only hit on the line of a text box three or more group levels below a root
/// body group, with the child index at each level.
#[derive(Debug, Clone, PartialEq)]
pub struct DeepGroupTextHit {
    pub group: BodyObjectAddress,
    pub path: Vec<usize>,
    /// Range in the leaf's sole paragraph, in UTF-16 code units.
    pub utf16: std::ops::Range<usize>,
    pub bounds: Rect,
}

/// N015: a read-only hit on a direct child of a root body group, of any shape kind, with its visible bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectGroupShapeHit {
    pub group: BodyObjectAddress,
    /// Zero-based index in the saved group's children.
    pub child: usize,
    pub bounds: Rect,
}

/// A read-only hit on a rendered run of a direct child of a root body group.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectGroupTextHit {
    pub root_bounds: Option<Rect>,
    pub group: BodyObjectAddress,
    /// Zero-based index in the saved group's children.
    pub child: usize,
    /// Range in the child's sole paragraph, in UTF-16 code units.
    pub utf16: std::ops::Range<usize>,
    pub bounds: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GroupTextHit {
    Direct(DirectGroupTextHit),
    Nested(NestedGroupTextHit),
}

impl Document {
    /// Resolves a direct or nested group text hit from one current Screen render.
    pub fn group_text_hit(&self, page: u32, x: f64, y: f64) -> Option<GroupTextHit> {
        self.inner.group_text_hit(page, x, y)
    }

    /// Resolves a hit in this document's current Screen render, in page-local DIPs.
    /// A caller holding a previously painted frame must separately validate its revision.
    pub fn direct_group_text_hit(&self, page: u32, x: f64, y: f64) -> Option<DirectGroupTextHit> {
        self.inner.direct_group_text_hit(page, x, y)
    }

    /// Reads the whole plain line of a text box three or more group levels below a root body group.
    pub fn deep_group_text_view(&self, page: u32, x: f64, y: f64) -> Option<(DeepGroupTextHit, String)> {
        self.inner.deep_group_text_view(page, x, y)
    }

    /// Replaces one verified line three or more group levels below a root body group, with
    /// same-format readback.
    pub fn replace_deep_group_text_line(
        &mut self, format: DocumentFormat, point: (f64, f64), hit: &DeepGroupTextHit,
        original: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_deep_group_text_line(format, point, hit, original, replacement)
    }

    /// The topmost direct child of a root body group visible under the point, of any shape kind.
    pub fn direct_group_shape_hit(&self, page: u32, x: f64, y: f64) -> Option<DirectGroupShapeHit> {
        self.inner.direct_group_shape_hit(page, x, y)
    }

    /// Reads the entire single plain paragraph of a verified, visible direct group child.
    pub fn direct_group_text_view(&self, page: u32, x: f64, y: f64) -> Option<(DirectGroupTextHit, String)> {
        self.inner.direct_group_text_view(page, x, y)
    }

    /// Replaces one verified direct group textbox line, with same-format readback.
    pub fn replace_direct_group_text_line(
        &mut self, format: DocumentFormat, point: (f64, f64), hit: &DirectGroupTextHit,
        original: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_direct_group_text_line(format, point, hit, original, replacement)
    }

    /// Replaces one verified line two group levels below a root body group, with same-format readback.
    pub fn replace_nested_group_text_line(
        &mut self, format: DocumentFormat, point: (f64, f64), hit: &NestedGroupTextHit,
        original: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_nested_group_text_line(format, point, hit, original, replacement)
    }

    /// Resolves a verified two-level group hit in this document's current Screen render.
    /// Reads one fully visible plain paragraph from the verified nested child.
    pub fn nested_group_text_view(&self, page: u32, x: f64, y: f64) -> Option<(NestedGroupTextHit, String)> {
        self.inner.nested_group_text_view(page, x, y)
    }

    pub fn nested_group_text_hit(&self, page: u32, x: f64, y: f64) -> Option<NestedGroupTextHit> {
        self.inner.nested_group_text_hit(page, x, y)
    }
}

pub struct Document {
    inner: rhwp::EngineDocument,
}

/// The prepared engine's per-axis limit for subdividing a body cell.
pub const MAX_BODY_CELL_SUBDIVISION_AXIS: u16 = 8;

pub fn supports_body_cell_subdivision_dimensions(rows: u16, columns: u16) -> bool {
    (1..=MAX_BODY_CELL_SUBDIVISION_AXIS).contains(&rows)
        && (1..=MAX_BODY_CELL_SUBDIVISION_AXIS).contains(&columns)
        && (rows, columns) != (1, 1)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellViewPosition {
    pub root: TableAddress,
    pub owners: Vec<NestedTableOwner>,
    pub row: u16,
    pub column: u16,
    pub paragraph: usize,
    pub byte: usize,
}

impl Document {
    /// Returns an exact selectable body edge for single-section documents.
    pub fn single_section_body_edge(&self, end: bool) -> Option<TextPosition> {
        self.inner.single_section_body_edge(end)
    }

    /// The exact document boundary when its outer paragraph is selectable body text.
    pub fn body_document_edge(&self, end: bool) -> Option<TextPosition> {
        self.inner.body_document_edge(end)
    }

    pub fn subdivide_body_cell(
        &mut self, table: TableAddress, row: u16, column: u16, rows: u16, columns: u16,
    ) -> Result<(), EditDocumentError> {
        self.inner.subdivide_body_cell(table, row, column, rows, columns)
    }
    pub fn view_cell_hit(&self, page: u32, x: f64, y: f64) -> Option<(CellViewPosition, CaretRect)> {
        self.inner.view_cell_hit(page, x, y)
    }

    /// Resolve a hit inside a supported root-table field's laid-out text.
    pub fn direct_cell_endnote_selection_source(
        &self, page: u32, x: f64, y: f64, expected: CellParagraph,
    ) -> Option<DirectCellEndnoteText<'_>> {
        self.inner.view_direct_cell_endnote(page, x, y, expected)
    }

    /// Reads rendered endnote ink only when the engine's page source identifies this exact cell.
    pub fn view_direct_cell_endnote(
        &self, page: u32, x: f64, y: f64, expected: CellParagraph,
    ) -> Option<&str> {
        self.direct_cell_endnote_selection_source(page, x, y, expected).map(|source| source.text)
    }

    pub fn view_cell_input_field(
        &self, page: u32, x: f64, y: f64,
    ) -> Option<(CellInputField<'_>, usize)> {
        self.inner.view_cell_input_field(page, x, y)
    }

    /// Identifies the nested owner of a laid-out, read-only cell input field.
    pub fn view_nested_cell_input_field(
        &self, page: u32, x: f64, y: f64,
    ) -> Option<(Vec<NestedTableOwner>, CellInputField<'_>, usize, CaretRect)> {
        self.inner.view_nested_cell_input_field(page, x, y)
    }

    pub fn nested_cell_input_field(
        &self, address: CellInputFieldAddress, owners: &[NestedTableOwner],
    ) -> Option<CellInputField<'_>> {
        self.inner.nested_cell_input_field(address, owners)
    }

    pub fn view_cell_caret(&self, position: &CellViewPosition) -> Option<CaretRect> {
        self.inner.view_cell_caret(position)
    }

    pub fn view_table_regions(
        &self, page: u32, root: TableAddress, owners: &[NestedTableOwner],
    ) -> Vec<TableCellRegion> {
        self.inner.view_table_regions(page, root, owners)
    }

    pub fn view_page_count(&self) -> u32 {
        self.inner.view_page_count()
    }
}

/// A reusable snapshot of the owning document's content and formatting.
pub struct DocumentCheckpoint {
    inner: rhwp::EngineCheckpoint,
}

/// Zero-based section and paragraph indices in the current body structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyParagraph {
    pub section: usize,
    pub paragraph: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphStyleOwners {
    pub body: Vec<BodyParagraph>,
    pub next_style_sources: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderFooterKind {
    Header,
    Footer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParagraphAlignment {
    Justify,
    Left,
    Right,
    Center,
    Distribute,
    Split,
}

/// One paragraph style's stored shapes, as Hangul's 스타일 dialog lists them. Margins and the
/// first-line indent are in the stored paragraph units (200 per point), the size in 1/100 pt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphStyleDetails {
    pub margin_left: i32,
    pub margin_right: i32,
    pub indent: i32,
    pub alignment: &'static str,
    pub line_spacing: i32,
    pub line_spacing_percent: bool,
    pub font: String,
    pub font_size: i32,
    pub ratio: u8,
    pub spacing: i8,
    pub next: Option<String>,
    pub heading: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphStyleBasics {
    pub id: u8,
    pub name: String,
    pub font_size: i32,
    pub bold: bool,
    pub italic: bool,
    pub alignment: &'static str,
}

/// One validated plain v1 definition. The pair's order determines its mutual next link.
pub struct PortableParagraphStyleDefinition {
    pub name: String,
    pub english_name: String,
    pub paragraph: serde_json::Value,
    pub character: serde_json::Value,
}

/// A portable paragraph style and the index of its next style in the package.
pub struct PortableParagraphStyleEntry {
    pub definition: PortableParagraphStyleDefinition,
    pub next_package_index: usize,
}

/// A supported standalone v1 package, after checking its names, fields and local links.
pub enum PortableStylePackage {
    Paragraphs(Vec<PortableParagraphStyleEntry>),
    Character(PortableParagraphStyleDefinition),
}

/// 문단 모양's 확장 tab: the paragraph kind and the 기타 and 세로 정렬 settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphOptions {
    /// 문단 종류: 0 없음, 1 개요 문단, 2 번호 문단, 3 글머리표 문단. Read-only.
    pub kind: u8,
    /// Zero-based 수준 of a numbered paragraph. Read-only.
    pub level: u8,
    pub widow_orphan: bool,
    pub keep_with_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    /// 세로 정렬: 0 글꼴 기준, 1 위쪽, 2 가운데, 3 아래.
    pub vertical_align: u8,
    pub font_line_height: bool,
    pub single_line: bool,
    pub auto_space_korean_english: bool,
    pub auto_space_korean_number: bool,
}

/// A paragraph's 테두리/배경, as 문단 모양 shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphFrame {
    /// 왼쪽, 오른쪽, 위, 아래: line kind (0 none, 1 실선, 2 파선, 3 점선, 4 일점 쇄선, 5 이점 쇄선,
    /// 6 긴 파선, 7 원형 점선, 8 이중선, 9 가는선-굵은선, 10 굵은선-가는선, 11 삼중선), width step
    /// (0 is 0.1 mm to 15 is 5 mm, as 굵기 lists them) and colour.
    pub sides: [(u8, u8, [u8; 3]); 4],
    /// 면 색.
    pub fill: Option<[u8; 3]>,
    /// 무늬 모양 (0 없음, 1 가로줄, 2 세로줄, 3 역대각선, 4 대각선, 5 십자, 6 격자) and 무늬 색.
    pub pattern: (u8, [u8; 3]),
    /// 간격 왼쪽, 오른쪽, 위쪽, 아래쪽 in HWPUNIT.
    pub spacing: [u16; 4],
    /// 문단 테두리 연결.
    pub connect: bool,
    /// 문단 여백 무시.
    pub ignore_margin: bool,
}

/// Text's 테두리/배경, as 글자 모양 shows it: the sides, 면 색 and 무늬 of [`ParagraphFrame`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterFrame {
    /// 왼쪽, 오른쪽, 위, 아래: line kind (0 none to 11 삼중선), width step (0 to 15) and colour.
    pub sides: [(u8, u8, [u8; 3]); 4],
    /// 면 색.
    pub fill: Option<[u8; 3]>,
    /// 무늬 모양 (0 없음 to 6 격자) and 무늬 색.
    pub pattern: (u8, [u8; 3]),
}

/// A paragraph's 줄 나눔 기준, as 문단 모양 shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphBreaking {
    /// 한글 단위: `true` for 어절, `false` for 글자.
    pub korean_by_word: bool,
    /// 영어 단위: 0 단어, 1 하이픈, 2 글자.
    pub english: u8,
    /// 최소 공백, 25–100 percent.
    pub minimum_space: u8,
    /// 편집 용지의 줄 격자 사용.
    pub grid: bool,
}

/// Paragraph distances in the document model's native units (1/14400 inch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphGeometry {
    pub margin_left: i32,
    pub margin_right: i32,
    pub indent: i32,
    pub spacing_before: i32,
    pub spacing_after: i32,
}

/// A stored document-local numbering definition and its zero-based level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphNumbering {
    pub definition_id: u16,
    pub level: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasicNumberingPattern {
    Decimal,
    Parenthesized,
    ClosingParenthesis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BasicNumbering {
    pub pattern: BasicNumberingPattern,
    /// Zero-based numbering level, from 0 through 6.
    pub level: u8,
    pub start: u16,
}

/// Outline levels are zero-based and use the stored definition of the paragraph's section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphOutline {
    pub definition_id: u16,
    pub level: Option<u8>,
    available_levels: u16,
}

impl ParagraphOutline {
    /// Hangul 2024's 개요 has ten levels: the first seven always, the eighth to tenth when the
    /// section's outline definition stores them (HWPX `paraHead` 8-10, the HWP 5.1 extension).
    /// A level whose number format is empty is still a level, as in Hangul (its default 개요
    /// draws nothing at levels 9 and 10).
    pub fn supports_level(self, level: u8) -> bool {
        level < 10 && self.available_levels & (1 << level) != 0
    }

    /// How many levels the outline definition stores (7, or 10 with Hangul 2024's extension).
    pub fn level_count(self) -> u8 {
        (0..10).take_while(|level| self.supports_level(*level)).count() as u8
    }
}

/// The standard character a bullet stored as a symbol-font private-use character (Wingdings
/// U+F020-U+F0FF, like Hangul's default bullet U+F06C) reads as where the symbol font is not
/// used: dialogs and menus. The document view and printing draw it in its symbol font.
pub fn readable_bullet_char(mark: char) -> char {
    ::rhwp::renderer::layout::map_pua_bullet_char(mark)
}

/// The pages to which a stored header or footer declaration applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderFooterPages {
    All,
    Even,
    Odd,
}

/// One of Hangul's 머리말/꼬리말 마당 layouts for a new header or footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum HeaderFooterTemplate {
    Empty = 0,
    PageNumberLeft = 1,
    PageNumberCenter = 2,
    PageNumberRight = 3,
    PageNumberAndFileName = 4,
    FileNameAndPageNumber = 5,
}

/// A directly declared header or footer at its current body control address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderFooterAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
    pub kind: HeaderFooterKind,
    pub pages: HeaderFooterPages,
}

/// Plain text and stored style identities for a fully rendered authored form story.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderFooterForm {
    pub text: String,
    pub style_fingerprints: Vec<[u8; 32]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedHeaderFooterEdit {
    pub changed: bool,
    /// The resulting paragraph-relative UTF-8 caret.
    pub caret_byte: usize,
}

/// A borrowed plain body paragraph at its current document address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditableBodyParagraph<'a> {
    pub paragraph: BodyParagraph,
    pub text: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextPosition {
    pub paragraph: BodyParagraph,
    /// A paragraph-relative UTF-8 byte boundary.
    pub byte: usize,
}

/// A note paragraph owned by a control in a top-level body paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyNoteAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
    pub paragraph: usize,
    pub kind: BodyNoteKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyNoteKind {
    Footnote,
    Endnote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedBodyNoteEdit {
    pub changed: bool,
    pub caret_byte: usize,
    /// Body text position at the note marker.
    pub return_to: TextPosition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyNoteError {
    BodyNotFound,
    NoteNotFound,
    InvalidRange,
    UnsupportedContent,
    UpdateFailed,
    RecoveryFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRange {
    pub paragraph: BodyParagraph,
    /// A half-open paragraph-relative range of UTF-8 bytes.
    pub bytes: Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Regular,
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontSlant {
    Upright,
    Italic,
}

/// Underline state exposed by the plain-body formatting contract.
/// Baseline position for an editable body character.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyScript {
    Normal,
    Superscript,
    Subscript,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyUnderline {
    Off,
    /// A black solid line below the text.
    Single,
    /// A different imported underline style.
    Other,
}

/// Direct body formatting. Each `None` preserves the existing property.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CharacterFormat {
    pub weight: Option<FontWeight>,
    pub slant: Option<FontSlant>,
}

/// The effective weight and slant at a body text position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyCharacterFormat {
    pub weight: FontWeight,
    pub slant: FontSlant,
}

/// A top-level table control in a body paragraph. Indices are zero-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
}

pub struct ComparisonSourceTable<'a> {
    pub address: TableAddress,
    pub dimensions: (u16, u16),
    pub cells: Vec<ComparisonSourceCell<'a>>,
}

pub struct ComparisonSourceCell<'a> {
    pub start: (u16, u16),
    pub span: (u16, u16),
    pub paragraphs: Vec<&'a str>,
    pub stored_sum: Option<ComparisonStoredSum<'a>>,
}

pub struct ComparisonStoredSum<'a> {
    pub field_id: u32,
    pub expression: &'a str,
    pub precision: &'a str,
    pub value: &'a str,
}

/// One step from a table through a cell paragraph to a nested table control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NestedTableOwner {
    pub row: u16,
    pub column: u16,
    pub paragraph: usize,
    pub control: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedTableRowInsertion {
    pub table: TableAddress,
    pub inserted_row: u16,
    pub rows: u16,
    pub columns: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableColumnSide {
    Left,
    Right,
}

/// One row or column edit of a one-page body table whose merged cells tile its grid exactly.
/// Merged cells that cross the edited row or column grow or shrink with it and keep their content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanGridEdit {
    /// Insert a blank row that becomes row `index`. The row count appends a row.
    InsertRow { index: u16 },
    /// Delete one row. With `empty_only`, every removed cell must be blank and the bottom row is kept.
    DeleteRow { row: u16, empty_only: bool },
    /// Insert a blank column that becomes column `index`. HWPX keeps every surviving paragraph ID.
    InsertColumn { index: u16 },
    /// Delete one column. With `empty_only`, every removed cell must be blank and the last column is kept.
    DeleteColumn { column: u16, empty_only: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedTableColumnInsertion {
    pub table: TableAddress,
    pub inserted_column: u16,
    pub rows: u16,
    pub columns: u16,
}

/// 표 만들기's 높이 and 글자처럼 취급 for a new table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TableCreationLayout {
    /// The whole table's height, shared equally by its rows; `None` keeps the automatic height.
    pub height: Option<PageLength>,
    pub treat_as_char: bool,
    /// For a table not treated as a character: 본문과의 배치 (0 어울림, 1 자리 차지, 2 글 앞으로,
    /// 3 글 뒤로), 가로 (0 왼쪽, 1 가운데, 2 오른쪽 of the column) and 세로 (0 위 of the paragraph,
    /// 1 가운데 or 2 아래 of the page). `None` keeps the engine's own placement.
    pub position: Option<[u8; 3]>,
    /// 본문 위치 for 어울림: which side text runs on (0 양쪽, 1 왼쪽, 2 오른쪽, 3 큰 쪽). `None` keeps
    /// the engine's own.
    pub text_flow: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedTableCreation {
    pub table: TableAddress,
    pub rows: u16,
    pub columns: u16,
    /// The exact combined width of all columns, excluding the table's outer margins.
    pub width: PageLength,
}

/// Relative stacking change for a floating body object among the section's shapes and pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectOrder {
    Forward,
    Backward,
    Front,
    Back,
}

/// Position, stacking and text side of a floating body PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloatingPicturePlacement {
    /// Signed HWPUNIT offset from the horizontal reference.
    pub horizontal_offset: i32,
    /// Signed HWPUNIT offset from the vertical reference.
    pub vertical_offset: i32,
    pub z_order: i32,
    /// `Some(true)` in front of the text, `Some(false)` behind it, `None` for wrapping layouts.
    pub over_text: Option<bool>,
}

/// A top-level picture control in a body paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyPngPicture {
    pub width: PageLength,
    pub height: PageLength,
    pub natural_width_px: u32,
    pub natural_height_px: u32,
    pub inline: bool,
    pub png: Vec<u8>,
}

/// [NR-23 N038] An embedded picture format that the engine decodes for painting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureImageFormat {
    Png,
    Jpeg,
    Bmp,
    Tiff,
    Gif,
    WebP,
    Svg,
    Wmf,
    Emf,
}

/// [NR-23 N038] One embedded PNG, JPEG, BMP or TIFF body picture, identified by its format,
/// pixel size and a digest of the embedded bytes that a resize must keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyPictureImage {
    pub width: PageLength,
    pub height: PageLength,
    pub natural_width_px: u32,
    pub natural_height_px: u32,
    pub inline: bool,
    pub format: PictureImageFormat,
    pub digest: [u8; 32],
}

/// A paragraph inside an unmerged cell of a top-level table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellParagraph {
    pub table: TableAddress,
    pub row: u16,
    pub column: u16,
    pub paragraph: usize,
}

/// What stands for each 글자 겹치기 in the text Jueony's 머리말/꼬리말 edit box shows
/// ([`Document::story_overlap_text`]): the object replacement character.
pub const OVERLAP_MARK: char = '\u{FFFC}';

/// What stands for each 숨은 설명 in the text Jueony's 머리말/꼬리말 and 각주/미주 edit boxes show
/// ([`Document::story_overlap_text`]): a circled i, apart from [`OVERLAP_MARK`].
pub const HIDDEN_COMMENT_MARK: char = '\u{24D8}';

/// What stands for each other 조판 부호 (쪽 번호, 날짜 코드·누름틀 같은 필드의 시작, 책갈피…) in
/// those boxes when a 숨은 설명 or 글자 겹치기 is there too: a square with a square inside. It
/// keeps its place while text is typed on either side of it, and cannot be typed or taken out.
pub const CONTROL_MARK: char = '\u{25A3}';

/// A paragraph outside the body text that can hold a 글자 겹치기: a body table's cell (a merged
/// cell by its first row and column), a text box, a 머리말/꼬리말 or a 각주/미주.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryParagraph {
    Cell(CellParagraph),
    TextBox { owner: BodyObjectAddress, paragraph: usize },
    HeaderFooter { owner: HeaderFooterAddress, paragraph: usize },
    Note(BodyNoteAddress),
}

/// A paragraph that can hold a 숨은 설명: a body paragraph, a paragraph of a body table's cell,
/// text box, 머리말/꼬리말 or 각주/미주 ([`StoryParagraph`]), or a cell paragraph of a table inside
/// a table cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommentParagraph {
    Body(BodyParagraph),
    Story(StoryParagraph),
    NestedCell(NestedCellAddress),
    /// No paragraph but a whole 바탕쪽 or 머리말/꼬리말, edited on a screen as a 숨은 설명 is: it is its
    /// own only "comment", control 0.
    Whole(EditedStory),
    /// A paragraph of a text box inside a cell paragraph (or inside another text box).
    InnerBox { holder: Box<CommentParagraph>, control: usize, paragraph: usize },
    /// No paragraph but the 각주 or 미주 that is the control named beside it, of the paragraph
    /// inside: edited on a screen as a 숨은 설명 is.
    Note(Box<CommentParagraph>),
}

/// A table directly inside a paragraph of an unmerged body-table cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NestedTableAddress {
    pub parent: CellParagraph,
    pub control: usize,
}

/// A plain source paragraph at a current document address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentSourceLocation {
    Body(BodyParagraph),
    Cell(CellParagraph),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellTextPosition {
    pub paragraph: CellParagraph,
    /// A paragraph-relative UTF-8 byte boundary.
    pub byte: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellTextRange {
    pub paragraph: CellParagraph,
    /// A half-open range of cell paragraph-relative UTF-8 bytes.
    pub bytes: Range<usize>,
}

/// A field in a table cell's paragraph (a 상호 참조, 날짜 코드, 누름틀, 하이퍼링크 …), as the
/// caret meets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellField {
    /// Its text, in paragraph-relative UTF-8 bytes.
    pub bytes: Range<usize>,
    /// The caret steps over it in one step and Delete or BackSpace beside it takes it away whole
    /// (Hangul 2024 asks "[상호 참조] 를 지울까요?" first); false for a 누름틀, link, memo or
    /// 블록 책갈피, whose text the caret goes through.
    pub whole: bool,
    /// Hangul's name for it, as its 지울까요? question shows it.
    pub label: &'static str,
}

pub enum ClipboardTextRange {
    Body(TextRange),
    Cell(CellTextRange),
    Nested(NestedCellRange),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedCellEdit {
    pub changed: bool,
    pub caret: CellTextPosition,
}

pub enum DocumentEdit<'a> {
    ReplaceText {
        range: TextRange,
        replacement: &'a str,
    },
    /// Start a new body paragraph at a UTF-8 byte boundary.
    SplitParagraph { at: TextPosition },
    /// Join this paragraph with its immediate successor in the same section.
    JoinParagraphs { first: BodyParagraph },
    InsertTable {
        at: TextPosition,
        rows: u16,
        columns: u16,
    },
    /// Insert an empty 누름틀 (click-here input field) with `guide` as its prompt text.
    InsertInputField {
        at: TextPosition,
        guide: &'a str,
    },
    /// Insert a 메모 (Hangul MEMO field) at a body caret with this text and author.
    InsertMemo {
        at: TextPosition,
        text: &'a str,
        author: &'a str,
    },
    /// Insert a 양식 개체 at a body caret. `kind` follows Hangul's menu: 0 명령 단추,
    /// 1 선택 상자, 2 콤보 상자, 3 라디오 단추, 4 입력 상자.
    InsertFormObject {
        at: TextPosition,
        kind: u8,
    },
    /// Insert a drawing object anchored at a body caret, in front of the text at `offset`
    /// (x, y from the paper corner). `kind`: 0 가로 글상자, 1 직사각형, 2 타원, 3 직선, 4 호, 5 다각형, 6 곡선.
    InsertShape {
        at: TextPosition,
        kind: u8,
        size: (PageLength, PageLength),
        offset: (PageLength, PageLength),
        /// The text box's first text; empty for a rectangle.
        text: &'a str,
    },
    /// Link a run of body text to an http or https address (Hangul's 하이퍼링크).
    InsertHyperlink {
        range: TextRange,
        uri: &'a str,
    },
    /// 원고지: turn a blank document into a manuscript sheet of `columns` by `rows` square
    /// cells of `cell` (1/7200 inch) ruled in `color`.
    MakeManuscript {
        columns: u16,
        rows: u16,
        cell: PageLength,
        color: [u8; 3],
    },
    /// 교정 부호: mark a run of body text with proofreading mark `kind` (0 뺌표, 1 고침표 with
    /// `text` as the new wording, 2 지움표, 3 붙임표, 4 줄 붙임표, 5 톱니표, 6 생각표, 7 칭찬표, 8 줄표).
    InsertProofMark {
        range: TextRange,
        kind: u8,
        text: &'a str,
    },
    /// 조판 부호 지우기: remove each control whose bit is set in `kinds` (bit n names
    /// `CONTROL_CODE_KINDS[n]`) inside `range`, or in the whole body when it is None.
    RemoveControlCodes {
        range: Option<(TextPosition, TextPosition)>,
        kinds: u8,
    },
    /// 개체 보호하기 on one body object (anchor paragraph, control index), or with `None` and
    /// `locked` false, 모든 보호 개체 해제하기.
    SetObjectLock {
        object: Option<(BodyParagraph, usize)>,
        locked: bool,
    },
    /// 하이퍼링크 on a chosen body picture or drawing object (anchor paragraph, control index):
    /// `command` is the link command Hangul's dialog stores, `None` takes the link away. On a
    /// group every object in it takes the link, as Hangul 2024 does (12-19).
    SetObjectLink {
        object: (BodyParagraph, usize),
        command: Option<&'a str>,
    },
    /// 덧말 넣기: `main` (본말) with `ruby` (덧말) over it, or under it when `below`, replacing
    /// the text in `range` as one edit. The caret goes after it. `style` is the dialog's 적용할
    /// 스타일 (a style ID, 0 바탕글), which Hangul stores with it.
    InsertRuby {
        range: TextRange,
        main: &'a str,
        ruby: &'a str,
        below: bool,
        style: u16,
    },
    /// 덧말 고치기: the 덧말 at `at` (its caret position) takes new text, placement and style.
    EditRuby {
        at: TextPosition,
        main: &'a str,
        ruby: &'a str,
        below: bool,
        style: u16,
    },
    /// 덧말 지우기: the 덧말 at `at` goes, and its 본말 stays as plain text.
    RemoveRuby {
        at: TextPosition,
    },
    /// 덧말을 지움 (Backspace after or Delete before it): the 덧말 at `at` goes with its 본말.
    DeleteRuby {
        at: TextPosition,
    },
    /// Typing with the caret right before the 덧말 at `at` (its caret position): `text` goes in
    /// front of the 덧말, where [`DocumentEdit::ReplaceText`] at `at` would put it after it.
    TypeBeforeRuby {
        at: TextPosition,
        text: &'a str,
    },
    /// 새 번호로 시작 at a body caret. `kind`: 0 쪽, 1 각주, 2 미주, 3 그림, 4 표, 5 수식 번호.
    InsertNewNumber {
        at: TextPosition,
        kind: u8,
        start: u16,
    },
    /// Convert a block of body text, one row per paragraph, into a tab-separated table (문자열을 표로).
    ConvertTabularText { start: TextPosition, end: TextPosition },
    ConvertTableToText { table: TableAddress },
    /// 문자열을 표로 with Hangul 2024's 분리 방법 and 구분자 유지 (`keep_delimiter`).
    ConvertDelimitedText { start: TextPosition, end: TextPosition, delimiter: TableDelimiter, keep_delimiter: bool },
    ConvertTableToDelimitedText { table: TableAddress, delimiter: TableDelimiter },
    /// 글자 바꾸기 (대문자/소문자, 전각/반각, 일어) over a body selection in one section; each
    /// character changes one for one and keeps its shape.
    ConvertCharacters { start: TextPosition, end: TextPosition, conversion: CharacterConversion },
    /// 글자 바꾸기 in a body table's cells, as one edit.
    ConvertCellCharacters { span: CellConversionSpan, conversion: CharacterConversion },
    /// 한글로 바꾸기 and other edits that change characters in place: each replacement's text
    /// takes the place of its range (an empty range inserts), all as one edit.
    ReplaceCharacters { replacements: &'a [CharacterReplacement] },
    /// [`Self::ReplaceCharacters`] in any paragraph [`Document::conversion_paragraphs`] lists:
    /// body paragraphs, cells (nested ones too), text boxes, 머리말/꼬리말 and 각주/미주, as one
    /// edit (Hangul 2024's 한글로 바꾸기 is one undo step wherever the block reaches, 12-16).
    ReplaceStoryCharacters { replacements: &'a [StoryCharacterReplacement] },
}

/// A paragraph 글자 바꾸기 and 한글로 바꾸기 read and change: a body paragraph; one in a story
/// under a body paragraph reached by `(control, cell, paragraph)` steps (a table's cell, or cell 0
/// of a text box), at any depth; or one of a 머리말/꼬리말 or 각주/미주 whose control is in a body
/// paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionPlace {
    Body(BodyParagraph),
    Story { anchor: BodyParagraph, path: Vec<(usize, usize, usize)> },
    Attached { anchor: BodyParagraph, control: usize, paragraph: usize },
}

/// Where a block 한글로 바꾸기 reads lies: a body block (it may cross sections) or a block in a
/// table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversionScope {
    Body { start: TextPosition, end: TextPosition },
    Cell(CellConversionSpan),
}

/// One paragraph a block reaches, in text order: its text, the bytes the block covers and the
/// byte offsets of its controls (a control sits before the character at its offset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionParagraph {
    pub place: ConversionPlace,
    pub text: String,
    pub bytes: Range<usize>,
    pub breaks: Vec<usize>,
}

/// One change of [`DocumentEdit::ReplaceStoryCharacters`], as [`CharacterReplacement`] but in any
/// [`ConversionPlace`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryCharacterReplacement {
    pub place: ConversionPlace,
    pub bytes: Range<usize>,
    pub text: String,
}

/// One change of [`DocumentEdit::ReplaceCharacters`]. `range` is in a body paragraph's text
/// before the edit, and replacements must not overlap. The new text takes the character shape of
/// the first replaced character, or for an insertion that of the character before it (the one
/// after it at a paragraph's start); fields, notes and other controls keep their places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterReplacement {
    pub range: TextRange,
    pub text: String,
}

/// Where [`DocumentEdit::ConvertCellCharacters`] works in a body table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellConversionSpan {
    /// A block in one cell paragraph.
    Text(CellTextRange),
    /// An F5 cell block between two (row, column) corners: every paragraph of every cell the
    /// rectangle touches.
    Block { table: TableAddress, first: (u16, u16), last: (u16, u16) },
    /// A block in one paragraph of a cell of a table nested in a cell.
    NestedText(NestedCellRange),
    /// An F5 cell block in a nested table, from the corner cell `cell` (any paragraph of it; its
    /// last step names the nested table) to the (row, column) corner `last`.
    NestedBlock { cell: NestedCellAddress, last: (u16, u16) },
    /// A block across paragraphs of one cell of a body table, `start` before `end`: the rest of
    /// the first paragraph, the paragraphs between and the last one up to `end` (Hangul 2024
    /// converts such a block, 12-14).
    Paragraphs { start: CellTextPosition, end: CellTextPosition },
}

/// Hangul 2024's 글자 바꾸기 choices.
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

/// Hangul 2024's 호환 문서 programs (`HCompatibleDocument.TargetProgram` 0..=3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompatibleProgram {
    /// 한글 문서 (`HWP201X`).
    Hangul,
    /// 한글 2007 호환 문서 (`HWP200X`); Hangul 2024 lists it only for a document that has it.
    Hangul2007,
    /// MS 워드 호환 문서 (`MS_WORD`).
    MsWord,
    /// 훈민정음 호환 문서 (`Hunmin`); listed only for a document that has it.
    Hunmin,
}

/// Hangul 2024's 분리 방법 for 문자열을 표로 and 표를 문자열로.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableDelimiter {
    /// 자동으로 넣기: a tab or three or more spaces end a cell (문자열을 표로 only).
    Auto,
    Tab,
    Comma,
    /// 3칸 이상의 빈칸 for 문자열을 표로; one 빈칸 between cells for 표를 문자열로.
    Spaces,
    /// 기타 문자 (one character) or 문자열 for 문자열을 표로; 기타 문자열 for 표를 문자열로.
    Text(String),
    /// 선 그리기 문자: a Hangul 97 box drawn with ─│┌┐└┘├┤┬┴┼ (문자열을 표로 only).
    LineDrawing,
}

impl TableDelimiter {
    /// What 표를 문자열로 puts between two cells.
    fn joiner(&self) -> Option<&str> {
        match self {
            Self::Auto | Self::LineDrawing => None,
            Self::Tab => Some("\t"),
            Self::Comma => Some(","),
            Self::Spaces => Some(" "),
            Self::Text(text) => usable_delimiter_text(text).then_some(text.as_str()),
        }
    }

    /// The byte length of the delimiter at the start of `rest`, for 문자열을 표로.
    fn separator_at(&self, rest: &str) -> Option<usize> {
        let spaces = || {
            let run = rest.bytes().take_while(|byte| *byte == b' ').count();
            (run >= 3).then_some(run)
        };
        match self {
            Self::Auto if rest.starts_with('\t') => Some(1),
            Self::Auto | Self::Spaces => spaces(),
            Self::Tab => rest.starts_with('\t').then_some(1),
            Self::Comma => rest.starts_with(',').then_some(1),
            Self::Text(text) => rest.starts_with(text.as_str()).then_some(text.len()),
            Self::LineDrawing => None,
        }
    }

    /// Splits one paragraph's text into the byte ranges of its cells. With `keep`, each delimiter
    /// stays at the end of the cell before it (구분자 유지).
    fn split_cells(&self, text: &str, keep: bool) -> Vec<std::ops::Range<usize>> {
        let mut cells = Vec::new();
        let (mut cell_start, mut index) = (0, 0);
        while index < text.len() {
            match self.separator_at(&text[index..]) {
                Some(length) => {
                    cells.push(cell_start..if keep { index + length } else { index });
                    index += length;
                    cell_start = index;
                }
                None => index += text[index..].chars().next().map_or(1, char::len_utf8),
            }
        }
        cells.push(cell_start..text.len());
        cells
    }
}

fn usable_delimiter_text(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(|ch| ch.is_control() || ch == '\u{fffc}')
}

/// 주석 모양: a section's 각주 모양 or 미주 모양, as Hangul 2024's dialog shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteShape {
    /// 번호 모양: table 134 codes 0 (1,2,3) … 16 (甲,乙,丙), 0x80 `*, †, ‡, §`, 0x81 user symbol.
    pub number_format: u8,
    /// 기호 모양 for 0x81 (`*`, `#`, `+` or any 기호).
    pub user_char: Option<char>,
    /// 앞 장식 문자.
    pub prefix: Option<char>,
    /// 뒤 장식 문자.
    pub suffix: Option<char>,
    /// 시작 번호 (with 현재 구역부터 새로 시작).
    pub start_number: u16,
    /// 번호 매기기: 0 앞 구역에 이어서, 1 현재 구역부터 새로 시작, 2 쪽마다 새로 시작 (각주).
    pub numbering: u8,
    /// 각주: 0 각 단 아래, 1 전단, 2 오른쪽 단 아래. 미주: 0 문서의 끝, 1 구역의 끝.
    pub placement: u8,
    /// 각주 세로 위치 본문 아래 (otherwise 꼬리말 바로 위).
    pub beneath_text: bool,
    /// 내용 번호 속성 작게.
    pub small_number: bool,
    /// 구분선 길이: 0 none, -1 5 cm, -2 2 cm, -3 단 너비의 1/3, -4 단 너비, else HWPUNIT.
    pub separator_length: i32,
    /// 구분선 종류: 0 none, 1 실선 … 11 얇고 굵고 얇은 삼중선 (Hangul's list order + 1).
    pub separator_type: u8,
    /// 구분선 굵기: 0 0.1 mm … 15 5 mm.
    pub separator_width: u8,
    /// 구분선 색 (0x00BBGGRR).
    pub separator_color: u32,
    /// 구분선 위, 구분선 아래 and 주석 사이, in HWPUNIT.
    pub above: i16,
    pub below: i16,
    pub between: u16,
}

/// A 덧말 (Hangul's 덧말 넣기) in a body paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyRuby {
    /// Its caret position: the byte offset in the paragraph text where it sits.
    pub at: TextPosition,
    /// 본말, drawn in the line.
    pub main: String,
    /// 덧말, the small text over or under it.
    pub ruby: String,
    pub below: bool,
    /// 적용할 스타일: the style ID it stores (0 바탕글). Hangul 2024 keeps it but draws the
    /// 덧말 with its 본말's character shape whatever it names (12-14).
    pub style: u16,
}

/// A 덧말 in a paragraph of a body table's cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellRuby {
    /// Its caret position: the byte offset in the cell paragraph's text where it sits.
    pub at: CellTextPosition,
    pub main: String,
    pub ruby: String,
    pub below: bool,
    pub style: u16,
}

/// The kinds Hangul's 고치기 opens, as its help lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifyKind {
    Table,
    Picture,
    Equation,
    /// 그리기 개체, 글상자, 글맵시.
    Shape,
    Header,
    Footer,
    Footnote,
    Endnote,
    CharOverlap,
    Ruby,
    PageNumberPosition,
    PageHide,
    HiddenComment,
    IndexMark,
    Bookmark,
    Hyperlink,
    /// 누름틀.
    ClickHere,
    /// 필드 입력's other fields: 날짜, 파일 이름, 문서 요약, 사용자 정보.
    FieldInput,
    CrossReference,
    Formula,
    MailMerge,
}

/// What 고치기 would edit: its kind, where it sits in the body (its caret position) and its
/// control index in that paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifyTarget {
    pub kind: ModifyKind,
    pub at: TextPosition,
    pub control: usize,
}

/// What 고치기's dialog shows and changes for a body control whose own data it edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModifyData {
    /// 하이퍼링크 고치기: 표시할 문자열 and the web address. An empty address is 링크 지우기: the
    /// link goes and its text stays.
    Hyperlink { text: String, uri: String },
    /// 필드 입력 고치기's 누름틀 tab: 안내문, 메모 내용, 필드 이름 and 양식 모드에서 편집 가능.
    ClickHere { guide: String, memo: String, name: String, editable: bool },
    /// 글자 겹치기: the letters (up to nine), the shape around them (0 테두리 없음 to 13 반전된
    /// 재활용 글자 in the dialog's order), 글자 크기 조절 as it is stored (each step is 10 %: −3 is
    /// the dialog's 100 %, −8 its 50 % and 2 its 150 %) and 모양 안에 글자 겹치기 (the letters lie
    /// on one another instead of side by side).
    CharOverlap { chars: String, shape: u8, size: i8, inside: bool },
    /// 색인 표시: 첫 번째 낱말 and 두 번째 낱말 (empty when there is none).
    IndexMark { first: String, second: String },
    /// 숨은 설명: its text, a line for each paragraph (↵ for a 강제 줄 나눔 inside one), and how
    /// many tables, objects and other controls its paragraphs hold. Those are not shown and
    /// stay whatever the text becomes; a changed line keeps its 문단 모양 and the 글자 모양 of
    /// the letters that stay.
    HiddenComment { text: String, objects: usize },
    /// 필드 입력 고치기 for a 사용자 정보, 문서 요약 or 작성한 날짜 field, 파일 이름 넣기 for a 파일
    /// 이름/경로 field and the 날짜/시간 window for a 날짜/시간 코드: the field as 필드 입력 puts it in
    /// (its command, 날짜 형식 and the text it shows) and 양식 모드에서 편집 가능. 고치기 keeps the
    /// field's kind.
    Field { field: FieldInput, editable: bool },
    /// 메일 머지 표시: the field's name; it shows `{{name}}`.
    MailMerge { name: String },
    /// 상호 참조 고치기 for a reference into this document, as Hangul 2024 writes its command
    /// `?대상;종류;내용;…`: the 참조 대상 종류 (0 표, 1 그림, 2 수식, 3 각주, 4 미주, 5 개요,
    /// 6 책갈피), the 참조 내용 (0 쪽 번호, 1 번호 — a 책갈피's name, 2 내용, 3 위/아래; a 각주
    /// writes its 위/아래 as 2), the target (a 책갈피's name, or `#` and the instance ID of the
    /// 표, 그림, 수식, 각주, 미주 or 개요 문단, as [`CrossReferenceTarget::target`] names it) and the
    /// text the reference shows. 고치기 can change it to any kind, content and target. `link` is
    /// 하이퍼링크로 연결: Hangul 2024 (12-17) writes it as `1` in the command's fourth part and as
    /// HWPX `RefHyperLink`, and Ctrl+클릭 on such a reference goes to its target. A target in
    /// another document is the file's path, `?` and the target there (Hangul's `경로?대상;…`,
    /// its `:` written `\:`; a path starting with `.` is taken from the document's folder,
    /// [`Document::set_reference_folder`]). `open` is 연결 문서 열기, the command's fifth part and
    /// HWPX `RefOpenType` (0 현재 탭으로 `HWPHYPERLINK_JUMP_CURRENTTAB`, 1 새 탭으로 `…_NEWTAB`,
    /// 2 새 창으로 `…_NEWWINDOW`); Hangul 2024 (12-18) keeps it whether the reference is linked
    /// or not.
    CrossReference { kind: u8, content: u8, target: String, shown: String, link: bool, open: u8 },
    /// 책갈피 이름 바꾸기 for a 책갈피 or a 블록 책갈피: its name, and the names of the document's
    /// other bookmarks, which the new name may not take (Hangul 2024, 12-15: "같은 이름의 책갈피가
    /// 이미 등록되어 있습니다."). `others` is read only.
    Bookmark { name: String, others: Vec<String> },
    /// The 날짜/시간 window's 문자열로 넣기 on a 날짜/시간 코드: the code goes and `text` stays in its
    /// place as plain text (Hangul 2024, 12-14). Only [`Document::set_modify_data`] takes it.
    DateText { text: String },
}

/// Where a 하이퍼링크로 연결 상호 참조 leads (Ctrl+클릭).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferencePlace {
    /// Its target in this document, where it stands in the body.
    Here(TextPosition),
    /// Its target is gone.
    Gone,
    /// A target in the document at `path` (made whole when the reference names it from the
    /// document's folder): where it stands there, None when the file or the target is not
    /// there; and 연결 문서 열기 (`open`: 0 현재 탭, 1 새 탭, 2 새 창).
    OtherDocument { path: String, at: Option<TextPosition>, open: u8 },
}

/// One thing 상호 참조 can refer to, as Hangul 2024's 참조 대상 선택 lists it (12-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossReferenceTarget {
    /// 참조 대상 종류: 0 표, 1 그림, 2 수식, 3 각주, 4 미주, 5 개요, 6 책갈피. A target in
    /// another document (상호 참조's 파일, Hangul 2024 12-17/12-18) is named by the file's path,
    /// `?` and the target there, in [`ModifyData::CrossReference`] and in 넣기.
    pub kind: u8,
    /// What the command names: `#` and the instance ID, or a 책갈피's name. A target with no
    /// ID yet is named by the one Jueony gives it when a reference to it goes in.
    pub target: String,
    /// The list row: the caption (`표 1 표글`, `표 2` without one), `1) 각주글`, `1.첫 제목` or
    /// the 책갈피 name.
    pub label: String,
    /// What 번호 shows: `1`, a heading's `1.`, or a 책갈피's name.
    pub number: String,
    /// What 내용 shows: the caption (a table without one its row, `표 2`), the heading's text,
    /// the text a 블록 책갈피 spans, or a plain 책갈피's name.
    pub text: String,
    /// Where it sits in the body, for its page and 위/아래: itself, or the body's table, 글상자
    /// or note it is inside.
    pub at: TextPosition,
    /// A 블록 책갈피, which the dialog lists apart and which alone has 책갈피 내용.
    pub block: bool,
    /// The page it is on, from 1 (where the caret cannot stand at it, the page its paragraph
    /// starts on), as 쪽 번호 shows it.
    pub page: u32,
}

/// 상호 참조's 참조 내용 codes for a 참조 대상 종류, in the order its dialog lists them (Hangul
/// 2024, 12-15): 표·그림·수식·개요 쪽 번호, 번호, 내용, 위/아래; 각주 쪽 번호, 번호, 위/아래 (written
/// as 2); 미주 쪽 번호, 번호; 책갈피 쪽 번호, 이름, 내용 (a 블록 책갈피 alone, 12-16), 위/아래.
pub fn cross_reference_contents(kind: u8) -> &'static [u8] {
    rhwp::cross_reference::contents(kind)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedEdit {
    pub changed: bool,
    /// The first body paragraph affected by the command.
    pub affected_from: BodyParagraph,
    /// The resulting caret for a text or paragraph edit.
    pub insertion_end: Option<TextPosition>,
}

/// A half-open range of zero-based page indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRange(pub Range<u32>);

/// An exact physical length in 1/7200 inch units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageLength(pub u32);

/// Parity of the displayed page number used by page background records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundParity {
    Even,
    Odd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterPageText {
    pub text: String,
    pub x: PageLength,
    pub y: PageLength,
    /// Font size in hundredths of a point.
    pub font_size: u16,
    pub color: [u8; 3],
    pub bold: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageOrientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageMargins {
    pub left: PageLength,
    pub right: PageLength,
    pub top: PageLength,
    pub bottom: PageLength,
    pub header: PageLength,
    pub footer: PageLength,
    pub gutter: PageLength,
}

/// 편집 용지's 제본: 한쪽, 맞쪽 (even pages mirror the left and right margins) or 위로.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageBinding {
    OneSide,
    Facing,
    Top,
}

/// The paper stock dimensions and margins for an existing section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionPageSetup {
    /// Width of the stock before orientation is applied.
    pub paper_width: PageLength,
    /// Height of the stock before orientation is applied.
    pub paper_height: PageLength,
    pub orientation: PageOrientation,
    pub margins: PageMargins,
}

impl SectionPageSetup {
    pub fn oriented_size(self) -> (PageLength, PageLength) {
        match self.orientation {
            PageOrientation::Portrait => (self.paper_width, self.paper_height),
            PageOrientation::Landscape => (self.paper_height, self.paper_width),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageLayout {
    pub total_pages: u32,
    pub pages: Vec<Page>,
}

/// Page-local coordinates are device-independent pixels (1/96 inch), with the
/// origin at the upper left of the sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A 양식 개체 as drawn on a page. `kind` follows Hangul's menu: 0 명령 단추, 1 선택 상자,
/// 2 콤보 상자, 3 라디오 단추, 4 입력 상자. `label` is the caption, or the shown text of a
/// combo or edit box. For a check box or radio button `checked` is its state; for an empty
/// combo or edit box it says `label` is the object's name, shown in its place.
#[derive(Debug, Clone, PartialEq)]
pub struct FormMark {
    pub bounds: Rect,
    pub kind: u8,
    pub label: String,
    pub checked: bool,
}

/// A body caret in page-local device-independent pixels (1/96 inch).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretRect {
    /// Zero-based page index.
    pub page_index: u32,
    pub x: f64,
    pub y: f64,
    pub height: f64,
    /// A caret of vertical text: a level bar from (`x`, `y`) `height` long, lines following one
    /// another from right to left.
    pub turned: bool,
}

impl CaretRect {
    /// The right and bottom ends of the bar.
    pub(crate) fn end(self) -> (f64, f64) {
        if self.turned { (self.x + self.height, self.y) } else { (self.x, self.y + self.height) }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub index: u32,
    pub solid_background: Option<(Rect, [u8; 3])>,
    pub cell_backgrounds: Vec<(Rect, [u8; 3])>,
    pub paragraph_backgrounds: Vec<(Rect, [u8; 3])>,
    pub paragraph_borders: Vec<(Rect, [u8; 3], f64)>,
    pub gradient_background: Option<PageGradientPaint>,
    pub png_background: Option<PagePngBackground>,
    pub size: Rect,
    /// Visible horizontal text runs for the current preview path.
    pub text: Vec<PageTextRun>,
    /// 각주·미주 번호 in the text, which belong to no run.
    pub note_marks: Vec<PageTextRun>,
    pub tables: Vec<Rect>,
    /// Visible regions of unmerged cells in top-level body tables.
    pub table_cells: Vec<TableCellRegion>,
    /// Visible direct merged cells for structure commands only.
    pub merged_cells: Vec<TableCellRegion>,
    /// Bounded embedded PNGs with directly representable page geometry.
    pub pictures: Vec<PagePicture>,
    /// 그림 글머리표 pictures: paragraph heads, not objects, so they have no owner.
    pub bullet_pictures: Vec<PageBulletPicture>,
    /// OLE objects drawn by their stored preview (an EMF or WMF metafile).
    pub ole_previews: Vec<PageOlePreview>,
    /// Visible direct body equation regions from the engine render tree.
    pub equations: Vec<PageEquation>,
    pub text_boxes: Vec<PageTextBox>,
    /// Paint data for one verified, unobscured body rectangle on this page.
    pub basic_rectangle: Option<PageBasicRectangle>,
    pub basic_rectangle_pair: Option<[PageBasicRectangle; 2]>,
    pub basic_rectangle_triple: Option<[PageBasicRectangle; 3]>,
    /// Four to thirty-two verified, unlocked, unobscured body rectangles in
    /// section, paragraph, control order. Empty for every other count.
    pub basic_rectangle_set: Vec<PageBasicRectangle>,
    /// Direct text boxes drawn with a rotation. They are kept apart from `text_boxes`, whose
    /// single-box rules, caret geometry and F2 input assume an unrotated frame.
    pub rotated_text_boxes: Vec<PageRotatedTextBox>,
    /// Direct text boxes in a cell paragraph of a direct body table.
    pub cell_text_boxes: Vec<PageCellTextBox>,
    /// Unrotated body ellipses and straight lines with plain solid paint.
    pub simple_shapes: Vec<PageSimpleShape>,
    /// Each simple shape's body control, in the same order, when it is a direct body object.
    pub simple_shape_owners: Vec<Option<BodyObjectAddress>>,
    /// Lines drawn one by one: 단 구분선 and the sides of paragraph borders that are not one
    /// plain rectangle.
    pub rules: Vec<PageRule>,
    /// 문단 무늬: the box, the pattern (1 가로줄, 2 세로줄, 3 역대각선, 4 대각선, 5 십자, 6 격자) and
    /// its colour, drawn over the box's background.
    pub paragraph_patterns: Vec<(Rect, u8, [u8; 3])>,
    /// The page's objects, and what its drawing objects paint.
    pub drawings: PageDrawings,
}

pub use ink::{InkCommand, InkPaint, InkSegment, InkStroke};
/// What a chart shows, its colours and lines.
pub mod chart_spec;

/// What a 글맵시 says and how it looks.
#[derive(Debug, Clone, PartialEq)]
pub struct TextArtLook {
    /// Its lines, parted by `\n`.
    pub text: String,
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    /// 글맵시 모양, 0 to 54.
    pub shape: u32,
    /// 0 왼쪽, 1 오른쪽, 2 가운데, 3 양쪽, 4 배분.
    pub align: u32,
    /// 줄 간격 and 글자 간격 in percent.
    pub line_spacing: i32,
    pub char_spacing: i32,
    /// `Auto` is a pattern or picture another program gave it.
    pub fill: chart_spec::Paint,
    pub line: chart_spec::Stroke,
    /// 그림자: 0 없음, 1 비연속, 2 연속.
    pub shadow: u8,
    pub shadow_color: chart_spec::Rgb,
    /// In percent of the box.
    pub shadow_offset: (i32, i32),
}

/// An object made of data that its own dialog edits.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawnContent {
    /// `source` is the stored part `spec` was read from; empty for a new chart.
    Chart { spec: Box<chart_spec::ChartSpec>, source: Vec<u8> },
    TextArt(Box<TextArtLook>),
}

/// One step down from a paragraph: the control, its cell (0 for a text box or note) and the
/// paragraph in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectStep {
    pub control: usize,
    pub cell: usize,
    pub paragraph: usize,
}

/// Where an object is: a body paragraph, the steps down through cells, text boxes and notes,
/// and the object's control in the paragraph reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectPath {
    pub section: usize,
    pub paragraph: usize,
    pub steps: Vec<ObjectStep>,
    pub control: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageObjectKind {
    Table,
    Picture,
    Equation,
    Chart,
    Ole,
    Group,
    TextArt,
    TextBox,
    Rectangle,
    /// 타원, 직선, 호, 다각형, 곡선 or 연결선.
    Shape,
    Form,
}

/// An object on a page, wherever it is, with the box it takes there.
#[derive(Debug, Clone, PartialEq)]
pub struct PageObject {
    /// Its address for the object commands.
    pub owner: BodyObjectAddress,
    pub path: ObjectPath,
    pub kind: PageObjectKind,
    pub bounds: Rect,
}

/// A drawing object as painted, in page DIPs.
#[derive(Debug, Clone, PartialEq)]
pub struct PageDrawing {
    /// Its control when it is directly in the body.
    pub owner: Option<BodyObjectAddress>,
    /// 0 behind the text, 1 with it, 2 in front of it.
    pub plane: u8,
    pub clip: Option<Rect>,
    pub bounds: Rect,
    /// A picture, which 보기 > 그림 can hide.
    pub picture: bool,
    /// Painted from `Page::pictures` at this place in the order; `ink` is empty.
    pub native: bool,
    pub ink: std::sync::Arc<Vec<InkCommand>>,
}

/// Pages compare equal whatever this holds: it only says again, for painting and choosing, what
/// the page's document already has.
impl PartialEq for PageDrawings {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Default)]
pub struct PageDrawings {
    /// In painting order.
    pub items: Vec<PageDrawing>,
    /// Every object of the page, an object in another after it.
    pub objects: Vec<PageObject>,
    /// Ranges of `Page::text` the drawings paint themselves (text in turned shapes).
    pub own_text: Vec<(usize, usize)>,
}

/// A straight line in page DIPs, in one of the engine's dash styles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageRule {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub color: [u8; 3],
    pub width: f64,
    /// 0 solid, 1 dashed, 2 dotted, 3 dash-dot, 4 dash-dot-dot.
    pub dash: u8,
}

/// An ellipse or a straight line to paint, in page DIPs.
#[derive(Debug, Clone, PartialEq)]
pub enum PageSimpleShape {
    Ellipse { bounds: Rect, fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f64)> },
    Line { from: (f64, f64), to: (f64, f64), color: [u8; 3], width: f64 },
    /// A 호, 다각형 or other path, flattened to points; `fill` only when closed.
    Path { points: Vec<(f64, f64)>, closed: bool, fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f64)> },
    /// A closed outline that belongs to the text (a 글자 겹치기 shape): painted under the text,
    /// filled or stroked, and never an object of its own.
    Mark { points: Vec<(f64, f64)>, fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f64)> },
}

/// A direct text box anchored in a paragraph of one cell of a direct body table.
/// `table` names the table control in its body paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellTextBoxAddress {
    pub table: BodyObjectAddress,
    /// Index in the table's cell list.
    pub cell: usize,
    /// Paragraph inside that cell.
    pub paragraph: usize,
    /// Shape control inside that cell paragraph.
    pub control: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageCellTextBox {
    pub owner: CellTextBoxAddress,
    pub bounds: Rect,
    /// One to sixteen paragraphs whose last paragraph is a supported edit target.
    pub story_paragraphs: Option<usize>,
}

/// A direct body text box painted as `frame` rotated clockwise by `rotation` degrees about its center.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageRotatedTextBox {
    pub owner: BodyObjectAddress,
    /// Unrotated frame in page DIPs.
    pub frame: Rect,
    /// Clockwise rotation in degrees, as painted.
    pub rotation: f64,
    /// Axis-aligned bounds of the rotated frame, clipped to the body.
    pub bounds: Rect,
    /// One to sixteen paragraphs whose last paragraph is a supported edit target.
    pub story_paragraphs: Option<usize>,
    /// The page runs of a one-paragraph box on one line, inside its unrotated frame.
    pub story_runs: Option<TextBoxStoryRuns>,
}

impl PageRotatedTextBox {
    /// Whether a page point lies inside the rotated frame.
    pub fn hits(&self, x: f64, y: f64) -> bool {
        let (cx, cy) = (self.frame.x + self.frame.width / 2.0, self.frame.y + self.frame.height / 2.0);
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        let (dx, dy) = (x - cx, y - cy);
        // Undo the clockwise rotation of a y-down page.
        let (ux, uy) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        ux.abs() * 2.0 < self.frame.width && uy.abs() * 2.0 < self.frame.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBasicRectangle {
    pub owner: BodyObjectAddress,
    pub bounds: Rect,
    pub fill: Option<[u8; 3]>,
    pub stroke: Option<([u8; 3], f64)>,
}

/// Exactly three independently selectable body rectangles on one page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBasicRectangleTriple {
    pub page: u32,
    /// Ordered by original section, paragraph, then control address.
    pub rectangles: [PageBasicRectangle; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageTextBox {
    pub owner: BodyObjectAddress,
    pub bounds: Rect,
    pub restorable_selection: bool,
    pub restorable_second_paragraph: bool,
    pub restorable_middle_paragraph: bool,
    pub restorable_plain_paragraph_count: Option<usize>,
    /// Paragraph count of a captioned, unrotated direct text box story whose last paragraph
    /// is a supported edit target; two to sixteen paragraphs.
    pub captioned_story_paragraphs: Option<usize>,
    /// The page runs of the one-paragraph story. An empty story has none: then `count` and
    /// `utf16_len` are zero and `empty_caret` says where its caret stands.
    pub story_runs: Option<TextBoxStoryRuns>,
    /// The caret of an empty one-paragraph story in page DIPs, at the start of its first line
    /// inside the box margins, as Hangul shows it.
    pub empty_caret: Option<Rect>,
    /// The frame line (colour and width in DIPs), when the box has a visible one.
    pub stroke: Option<([u8; 3], f64)>,
}

/// A contiguous range of page text runs covering the verified one-paragraph story.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextBoxStoryRuns {
    pub first: usize,
    pub count: usize,
    pub utf16_len: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageEquation {
    pub owner: BodyObjectAddress,
    pub bounds: Rect,
    /// Original HWP equation script.
    pub script: String,
    /// Engine-generated SVG fragment when the complete equation fits its clip.
    pub svg_content: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PagePicture {
    pub address: PictureAddress,
    pub inline: bool,
    pub bounds: Rect,
    pub png: Vec<u8>,
}

/// A 그림 글머리표 picture as drawn on a page, toned (brightness, contrast, effect) like the engine
/// draws it. Hangul 2024 stretches it to a square of the bullet's font size.
#[derive(Debug, Clone, PartialEq)]
pub struct PageBulletPicture {
    pub bounds: Rect,
    pub png: Vec<u8>,
}

/// An OLE object on a page and the metafile it keeps for drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct PageOlePreview {
    pub owner: BodyObjectAddress,
    pub bounds: Rect,
    /// The picture the object stores (empty when it keeps none).
    pub metafile: Vec<u8>,
    /// A Windows metafile (WMF) rather than an enhanced one (EMF).
    pub wmf: bool,
    /// The object's storage, given when it keeps no picture, so the object itself can draw.
    pub storage: Vec<u8>,
}

/// Direct body object identity within the current document state. An object inside a cell, a text
/// box or a story has one too, its `control` standing for the way in: [`ObjectPath::address`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyObjectAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RectangleResizeAxis {
    Width,
    Height,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyObjectKind {
    Table,
    Picture,
    Shape,
    TextBox,
    Group,
    Equation,
    Chart,
    Ole,
}

/// Stored object dimensions and offsets, in HWPUNIT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyObject {
    pub address: BodyObjectAddress,
    pub kind: BodyObjectKind,
    pub width: PageLength,
    pub height: PageLength,
    pub horizontal_offset: PageLength,
    pub vertical_offset: PageLength,
    pub z_order: i32,
    pub inline: bool,
    pub locked: bool,
    pub caption_paragraphs: Option<usize>,
    pub text_box_paragraphs: Option<usize>,
}

impl Page {
    /// Find the topmost visible PNG at a page-local point in DIPs.
    pub fn picture_at(&self, x: f64, y: f64) -> Option<PictureAddress> {
        self.pictures.iter().rev().find_map(|picture| {
            let Rect { x: left, y: top, width, height } = picture.bounds;
            (x >= left && x < left + width && y >= top && y < top + height)
                .then_some(picture.address)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableCellRegion {
    pub table: TableAddress,
    pub row: u16,
    pub column: u16,
    pub bounds: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageTextRun {
    pub text: String,
    pub bounds: Rect,
    /// The page-local vertical position of the baseline, in DIPs.
    pub baseline_y: f64,
    pub font_family: String,
    pub font_size: f64,
    pub font_weight: FontWeight,
    pub font_slant: FontSlant,
    pub underline: BodyUnderline,
    /// The run's text colour as [red, green, blue].
    pub color: [u8; 3],
    /// The 형광펜 shade behind the run, if any.
    pub highlight: Option<[u8; 3]>,
    /// 자간: extra advance after each character, in DIPs.
    pub letter_spacing: f64,
    /// 장평: the glyphs' width as a share of their natural width (1.0 is 100 %).
    pub width_ratio: f64,
    /// 첨자, 밑줄, 취소선, 강조점, 그림자, 외곽선, 양각 and 음각.
    pub effects: RunEffects,
}

/// What a run draws besides its letters in their place. Lengths are DIPs; heights are from the
/// run's baseline, down positive, and places along the run from its left edge.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunEffects {
    /// 위 첨자·아래 첨자: the letters' size and how far their baseline stands from the run's.
    pub script: Option<(f64, f64)>,
    /// The same letters drawn under the run's own, moved by (x, y): 그림자, 양각, 음각.
    pub under: Vec<(f64, f64, [u8; 3])>,
    /// How far the run's own letters stand from their place (양각, 음각).
    pub shift: (f64, f64),
    /// 외곽선: white letters with a pen of this width in the text colour.
    pub outline: Option<f64>,
    /// The lines below hold the run's underline, so the text layout draws none.
    pub lines_underline: bool,
    pub lines: Vec<RunStroke>,
    /// 강조점.
    pub marks: Vec<RunMark>,
    /// A character of vertical text, whose `bounds` are its place in the column: 1 upright, 2
    /// lying on its side (turned a quarter to the right). Its middle is the place's middle.
    pub vertical: u8,
    /// What 양쪽·배분·나눔 정렬 and 한 줄로 입력 put after every character, and after a blank besides.
    pub justified: (f64, f64),
}

/// One line of 밑줄 or 취소선: 0 실선, 1~6 the dashed kinds in their order, 11 물결선.
#[derive(Debug, Clone, PartialEq)]
pub struct RunStroke {
    pub from: f64,
    pub to: f64,
    pub y: f64,
    pub width: f64,
    pub shape: u8,
    pub color: [u8; 3],
}

/// One 강조점, its middle at `x` and its baseline at `y`.
#[derive(Debug, Clone, PartialEq)]
pub struct RunMark {
    pub ch: char,
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreateDocumentError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenDocumentError {
    UnsupportedFormat,
    ProtectedDocument,
    InvalidDocument,
    OpenFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadDocumentError {
    ParagraphNotFound,
    InvalidRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceReadError {
    NotFound,
    UnsupportedContent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditDocumentError {
    ParagraphNotFound,
    InvalidRange,
    UnsupportedContent,
    InvalidTableSize,
    EditFailed,
    RecoveryFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableDateStep {
    Days(i32),
    Months(i32),
    Years(i32),
}

/// What a nested-table fill writes. Rows, columns and rectangles follow the top-level table fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestedTableFill {
    /// Dates after each line's first cell.
    Dates(TableDateStep),
    /// Integers after each line's first two cells.
    Integers,
    /// The text of each line's first cell.
    Copies,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableDateFillError {
    InvalidRange,
    InvalidDate,
    Edit(EditDocumentError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePrecision {
    Integer,
    OneDecimal,
    TwoDecimals,
    /// Hangul's `%g`, which its 블록 합계·곱 store: every whole digit and at most six decimals,
    /// without trailing zeros.
    General,
}

/// Hangul 2024's 1,000 단위 구분 쉼표 commands on a cell block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThousandsSeparators {
    /// 자릿점 넣기: a comma after every three digits of a number's whole part.
    Insert,
    /// 자릿점 빼기: the commas inside numbers go.
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableNumberFormat {
    pub precision: TablePrecision,
    pub group_thousands: bool,
}

/// A cell's 계산식 as its calculation field stores it: the formula (`=SUM(LEFT)`), the stored
/// format (`%.2f,`) and the value it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellFormula {
    pub formula: String,
    pub format: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableCalculationError {
    InvalidTarget,
    InvalidFormula,
    Edit(EditDocumentError),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableStructureError {
    TableNotFound,
    InvalidRowIndex,
    UnsupportedContent,
    UpdateFailed,
    RecoveryFailed,
}

/// Margins in HWP units, ordered left, right, top, bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPadding {
    pub stored: [i16; 4],
    pub table_default: [i16; 4],
    pub custom: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableColumnInsertionError {
    TableNotFound,
    InvalidColumnIndex,
    UnsupportedContent,
    WouldChangeLayout,
    UpdateFailed,
    RecoveryFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableCreationError {
    InvalidWidth,
    WouldChangeLayout,
    Edit(EditDocumentError),
}

impl From<EditDocumentError> for TableCreationError {
    fn from(error: EditDocumentError) -> Self {
        Self::Edit(error)
    }
}

impl fmt::Display for TableCreationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWidth => formatter.write_str("The requested table width cannot fit these columns within the body"),
            Self::WouldChangeLayout => formatter.write_str("The new table would not fit entirely in one page body"),
            Self::Edit(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for TableCreationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Edit(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderFooterError {
    PageNotFound,
    SectionNotFound,
    StoryNotFound,
    AlreadyDeclared,
    AmbiguousDeclaration,
    UnsupportedContent,
    InvalidRange,
    UpdateFailed,
    RecoveryFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureError {
    ParagraphNotFound,
    PictureNotFound,
    InvalidPosition,
    InvalidPng,
    ImageLimit,
    ImageLoadFailed,
    InvalidSize,
    UnsupportedContent,
    UpdateFailed,
    RecoveryFailed,
}

/// 글자 모양's 확장 settings: 외곽선 (0–6), 그림자 (0 없음, 1 비연속, 2 연속) with its offsets
/// (−100–100 %) and colour, 밑줄 and 취소선 모양 (0–10) with their colours, 강조점 (0–6) and 커닝.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BodyCharacterEffects {
    pub outline: u8,
    pub shadow: u8,
    pub shadow_x: i8,
    pub shadow_y: i8,
    pub shadow_color: [u8; 3],
    /// Whether the underline runs above the text (밑줄 위치 위쪽); it counts only while there is one.
    pub underline_top: bool,
    pub underline_shape: u8,
    pub underline_color: [u8; 3],
    pub strike_shape: u8,
    pub strike_color: [u8; 3],
    pub emphasis: u8,
    pub kerning: bool,
    pub emboss: bool,
    pub engrave: bool,
}

/// Per-language 글자 모양 metrics: 장평 (50–200 %), 자간 (−50–50 %), 상대 크기 (10–250 %)
/// and 글자 위치 (−100–100 %), in the seven language slots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyCharacterMetrics {
    pub ratios: [u8; 7],
    pub spacings: [i8; 7],
    pub relative_sizes: [u8; 7],
    pub offsets: [i8; 7],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterFormatQueryError {
    ParagraphNotFound,
    InvalidPosition,
    UnsupportedContent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutDocumentError {
    InvalidPageRange,
    LayoutFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSetupError {
    SectionNotFound,
    InvalidGeometry,
    UnsupportedContent,
    UpdateFailed,
    RecoveryFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaretRectError {
    ParagraphNotFound,
    InvalidPosition,
    UnsupportedContent,
    GeometryUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyHitTestError {
    PageOutOfRange,
    InvalidPoint,
    GeometryUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellGeometryError {
    ParagraphNotFound,
    InvalidPosition,
    InvalidPoint,
    PageOutOfRange,
    UnsupportedContent,
    GeometryUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfExportError {
    InvalidPageRange,
    RenderFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckpointError {
    CapacityReached,
    InvalidCheckpoint,
    RestoreFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeDocumentError {
    SerializationFailed,
    ContentLoss,
}

macro_rules! document_error {
    ($error:ty, $($pattern:pat => $message:literal),+ $(,)?) => {
        impl fmt::Display for $error {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(match self { $($pattern => $message),+ })
            }
        }

        impl std::error::Error for $error {}
    };
}

document_error!(CreateDocumentError, CreateDocumentError => "Could not create the document");
document_error!(OpenDocumentError,
    OpenDocumentError::UnsupportedFormat => "Unsupported document format",
    OpenDocumentError::ProtectedDocument => "Protected documents cannot be opened for editing",
    OpenDocumentError::InvalidDocument => "Invalid document data",
    OpenDocumentError::OpenFailed => "Could not open the document",
);
document_error!(ReadDocumentError,
    ReadDocumentError::ParagraphNotFound => "Body paragraph not found",
    ReadDocumentError::InvalidRange => "Invalid text range",
);
document_error!(SourceReadError,
    SourceReadError::NotFound => "No source paragraph at this address",
    SourceReadError::UnsupportedContent => "Content at this address is outside the source selection scope",
);
document_error!(EditDocumentError,
    EditDocumentError::ParagraphNotFound => "Body paragraph not found",
    EditDocumentError::InvalidRange => "Invalid text range",
    EditDocumentError::UnsupportedContent => "This content requires a different edit command",
    EditDocumentError::InvalidTableSize => "Invalid table dimensions",
    EditDocumentError::EditFailed => "Could not apply the edit",
    EditDocumentError::RecoveryFailed => "Could not restore the document after a failed edit",
);
document_error!(TableStructureError,
    TableStructureError::TableNotFound => "Body table not found",
    TableStructureError::InvalidRowIndex => "Table row insertion position is out of range",
    TableStructureError::UnsupportedContent => "This table requires a different structural edit",
    TableStructureError::UpdateFailed => "Could not apply and verify the table structure change",
    TableStructureError::RecoveryFailed => "Could not restore the table after a failed structure change",
);

document_error!(TableColumnInsertionError,
    TableColumnInsertionError::TableNotFound => "Body table not found",
    TableColumnInsertionError::InvalidColumnIndex => "Selected table column is out of range",
    TableColumnInsertionError::UnsupportedContent => "This table requires a different structural edit",
    TableColumnInsertionError::WouldChangeLayout => "The extra column would overflow or move existing page content",
    TableColumnInsertionError::UpdateFailed => "Could not apply and verify the table column insertion",
    TableColumnInsertionError::RecoveryFailed => "Could not restore the table after a failed column insertion",
);
document_error!(BodyNoteError,
    BodyNoteError::BodyNotFound => "Body paragraph not found",
    BodyNoteError::NoteNotFound => "Note paragraph not found at this address",
    BodyNoteError::InvalidRange => "Invalid note UTF-8 range",
    BodyNoteError::UnsupportedContent => "This note requires a different edit",
    BodyNoteError::UpdateFailed => "Could not apply and verify the note edit",
    BodyNoteError::RecoveryFailed => "Could not restore the note after a failed edit",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyFieldAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
    pub field_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyField {
    pub address: BodyFieldAddress,
    pub range: TextRange,
    pub name: Option<String>,
    pub value: String,
}

/// A footnote owned by a paragraph of a direct table cell, read whole from
/// the page it is drawn on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellFootnoteView {
    pub cell: CellParagraph,
    /// Control index of the footnote in the cell paragraph.
    pub control: usize,
    /// The number drawn with the footnote.
    pub number: u16,
    /// Plain text of the note's paragraphs joined by CRLF.
    pub text: String,
    /// Format digest of each note paragraph.
    pub style_fingerprints: Vec<[u8; 32]>,
}

/// A footnote of a cell of a table inside a table cell, read whole from the page it is drawn on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NestedCellFootnoteView {
    pub address: NestedCellAddress,
    /// Byte of the note mark in the cell paragraph.
    pub byte: usize,
    /// Control index of the footnote in the cell paragraph.
    pub control: usize,
    /// The number drawn with the footnote.
    pub number: u16,
    /// Plain text of the note's paragraphs joined by CRLF.
    pub text: String,
}

/// The only footnote of a body text box, read whole from the page it is drawn on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextBoxFootnoteView {
    /// The text box's shape control in its body paragraph.
    pub owner: BodyObjectAddress,
    /// Paragraph of the text box that owns the footnote.
    pub paragraph: usize,
    /// Control index of the footnote in that paragraph.
    pub control: usize,
    /// The number drawn with the footnote.
    pub number: u16,
    /// Plain text of the note's paragraphs joined by CRLF.
    pub text: String,
    /// Format digest of each note paragraph.
    pub style_fingerprints: Vec<[u8; 32]>,
}

/// Exact paragraph of a cell endnote, independent of the rendered virtual paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectCellEndnoteAddress {
    pub cell: CellParagraph,
    pub control: usize,
    pub paragraph: usize,
}

/// The plain model text for a verified rendered endnote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectCellEndnoteText<'a> {
    pub address: DirectCellEndnoteAddress,
    pub text: &'a str,
}

impl DirectCellEndnoteText<'_> {
    pub fn contains_selection(&self, anchor: usize, focus: usize) -> bool {
        self.text.is_char_boundary(anchor) && self.text.is_char_boundary(focus)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellInputFieldAddress {
    pub paragraph: CellParagraph,
    pub control: usize,
    pub field_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellInputField<'a> {
    pub address: CellInputFieldAddress,
    /// Paragraph-relative UTF-8 byte range.
    pub bytes: Range<usize>,
    pub value: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyFieldError {
    NotFound,
    InvalidText,
    UnsupportedContent,
    UpdateFailed,
    RecoveryFailed,
}

document_error!(BodyFieldError,
    BodyFieldError::NotFound => "Body input field not found",
    BodyFieldError::InvalidText => "Invalid body field text",
    BodyFieldError::UnsupportedContent => "This field requires a different edit",
    BodyFieldError::UpdateFailed => "Could not apply and verify the field edit",
    BodyFieldError::RecoveryFailed => "Could not restore the field after a failed edit",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyBookmarkAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyBookmark {
    pub address: BodyBookmarkAddress,
    pub position: TextPosition,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyBookmarkError {
    NotFound,
    InvalidName,
    DuplicateName,
    InvalidPosition,
    UnsupportedContent,
    UpdateFailed,
    RecoveryFailed,
}

document_error!(BodyBookmarkError,
    BodyBookmarkError::NotFound => "Body paragraph or bookmark not found",
    BodyBookmarkError::InvalidName => "Invalid bookmark name",
    BodyBookmarkError::DuplicateName => "Bookmark name is already in use",
    BodyBookmarkError::InvalidPosition => "Invalid bookmark position",
    BodyBookmarkError::UnsupportedContent => "This document requires a different bookmark edit",
    BodyBookmarkError::UpdateFailed => "Could not apply and verify the bookmark edit",
    BodyBookmarkError::RecoveryFailed => "Could not restore the bookmark after a failed edit",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyMemoAddress {
    pub anchor: BodyParagraph,
    pub control: usize,
    pub field_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyMemo {
    pub address: BodyMemoAddress,
    pub position: TextPosition,
    pub author: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyMemoError {
    NotFound,
    InvalidText,
    UnsupportedContent,
    UpdateFailed,
    RecoveryFailed,
}

document_error!(BodyMemoError,
    BodyMemoError::NotFound => "Body point memo not found",
    BodyMemoError::InvalidText => "Invalid memo text",
    BodyMemoError::UnsupportedContent => "This memo requires a different edit",
    BodyMemoError::UpdateFailed => "Could not apply and verify the memo edit",
    BodyMemoError::RecoveryFailed => "Could not restore the memo after a failed edit",
);

document_error!(HeaderFooterError,
    HeaderFooterError::PageNotFound => "Page not found",
    HeaderFooterError::SectionNotFound => "Section not found",
    HeaderFooterError::StoryNotFound => "Header or footer not found at this address",
    HeaderFooterError::AmbiguousDeclaration => "The section declares the same header or footer more than once",
    HeaderFooterError::AlreadyDeclared => "The section already declares this kind of header or footer for overlapping pages",
    HeaderFooterError::UnsupportedContent => "This header or footer requires a different edit",
    HeaderFooterError::InvalidRange => "Invalid header or footer UTF-8 range",
    HeaderFooterError::UpdateFailed => "Could not apply and verify the header or footer edit",
    HeaderFooterError::RecoveryFailed => "Could not restore the header or footer after a failed edit",
);
document_error!(PictureError,
    PictureError::ParagraphNotFound => "Body paragraph not found",
    PictureError::PictureNotFound => "Body picture not found at this address",
    PictureError::InvalidPosition => "Picture position must be a UTF-8 boundary within the paragraph",
    PictureError::InvalidPng => "Invalid PNG image data",
    PictureError::ImageLimit => "PNG exceeds the supported image limits",
    PictureError::ImageLoadFailed => "Embedded PNG bytes could not be loaded within limits",
    PictureError::InvalidSize => "The picture size must fit inside the section body",
    PictureError::UnsupportedContent => "This image or paragraph requires a different picture command",
    PictureError::UpdateFailed => "Could not insert and verify the body picture",
    PictureError::RecoveryFailed => "Could not restore the document after a failed picture edit",
);
document_error!(CharacterFormatQueryError,
    CharacterFormatQueryError::ParagraphNotFound => "Body paragraph not found",
    CharacterFormatQueryError::InvalidPosition => "Position must be a UTF-8 boundary within the paragraph",
    CharacterFormatQueryError::UnsupportedContent => "This body paragraph has unsupported character formatting",
);
document_error!(LayoutDocumentError,
    LayoutDocumentError::InvalidPageRange => "Invalid page range",
    LayoutDocumentError::LayoutFailed => "Could not lay out the document",
);
document_error!(PageSetupError,
    PageSetupError::SectionNotFound => "Section not found",
    PageSetupError::InvalidGeometry => "Paper size and margins must leave usable body space",
    PageSetupError::UnsupportedContent => "This section layout requires preservation support before editing",
    PageSetupError::UpdateFailed => "Could not apply and verify section page settings",
    PageSetupError::RecoveryFailed => "Could not restore the document after a failed page settings update",
);
document_error!(CaretRectError,
    CaretRectError::ParagraphNotFound => "Body paragraph not found",
    CaretRectError::InvalidPosition => "Caret position must be a UTF-8 boundary within the paragraph",
    CaretRectError::UnsupportedContent => "This body paragraph has unsupported caret positions",
    CaretRectError::GeometryUnavailable => "Could not resolve caret geometry",
);
document_error!(BodyHitTestError,
    BodyHitTestError::PageOutOfRange => "Page index is out of range",
    BodyHitTestError::InvalidPoint => "Hit test coordinates must be finite",
    BodyHitTestError::GeometryUnavailable => "Could not locate a body position on the page",
);
document_error!(CellGeometryError,
    CellGeometryError::ParagraphNotFound => "Table cell paragraph not found",
    CellGeometryError::InvalidPosition => "Caret position must be a UTF-8 boundary within the cell paragraph",
    CellGeometryError::InvalidPoint => "Hit test coordinates must be finite",
    CellGeometryError::PageOutOfRange => "Page index is out of range",
    CellGeometryError::UnsupportedContent => "This table cell paragraph does not support text geometry",
    CellGeometryError::GeometryUnavailable => "Could not locate the cell text geometry on the page",
);
document_error!(PdfExportError,
    PdfExportError::InvalidPageRange => "PDF export requires a non-empty range of existing pages",
    PdfExportError::RenderFailed => "Could not render every requested page to PDF",
);
document_error!(CheckpointError,
    CheckpointError::CapacityReached => "Document checkpoint capacity reached",
    CheckpointError::InvalidCheckpoint => "Checkpoint is no longer available for this document",
    CheckpointError::RestoreFailed => "Could not restore the document checkpoint",
);
document_error!(EncodeDocumentError,
    EncodeDocumentError::SerializationFailed => "Could not encode the document",
    EncodeDocumentError::ContentLoss => "Encoding could discard document content",
);

pub fn new_document(settings: NewDocument) -> Result<Document, CreateDocumentError> {
    let inner = rhwp::EngineDocument::create(settings)?;
    Ok(Document { inner })
}

/// Creates a blank document with optional page setup and existing template font IDs.
pub fn new_document_with_defaults(
    paper: Option<SectionPageSetup>, font_ids: Option<[u16; 7]>,
) -> Result<Document, CreateDocumentError> {
    let mut document = new_document(NewDocument::default())?;
    // What the application opens as a new document takes Hangul 2024's own page; the bare blank
    // above stays as the engine makes it. Hangul's new document also has #C0C0C0 as the shadow
    // colour of its character shapes and textDir="LTR" on its paragraph shapes: both are left as
    // the engine has them, because the strict checks behind the font menu, paste, numbering and
    // style copies refuse shapes that differ there, and neither shows on screen.
    // Hangul 2024's own new document (12-23) is 59528 x 84186 with a 5668 top margin; the blank the
    // engine starts from is a hair off (84189, 5669).
    if let Ok(mut setup) = document.section_page_setup(0) {
        if setup.paper_height == PageLength(84189) && setup.margins.top == PageLength(5669) {
            setup.paper_height = PageLength(84186);
            setup.margins.top = PageLength(5668);
            document.set_section_page_setup(0, setup).map_err(|_| CreateDocumentError)?;
        }
    }
    if let Some(paper) = paper {
        document.set_section_page_setup(0, paper).map_err(|_| CreateDocumentError)?;
    }
    if let Some(font_ids) = font_ids {
        document.inner.initialize_blank_fonts(font_ids)?;
    }
    Ok(document)
}

pub fn open_document(bytes: &[u8]) -> Result<Document, OpenDocumentError> {
    let inner = rhwp::EngineDocument::open(bytes)?;
    Ok(Document { inner })
}

/// Creates a detached HWPX review copy with one blank direct story in its second section.
/// Returns None when the source lies outside the scoped native writer's input contract.
#[doc(hidden)]
pub fn encode_blank_story_review_copy(
    source: &[u8], kind: HeaderFooterKind,
) -> Result<Option<Vec<u8>>, EncodeDocumentError> {
    ::rhwp::DocumentCore::encode_blank_story_review_copy_native(source, kind == HeaderFooterKind::Header)
        .map_err(|_| EncodeDocumentError::SerializationFailed)
}

/// Reopens password-protected HWPX bytes for verification without producing an editable document.
pub fn verify_password_protected_hwpx(bytes: &[u8], password: &[u8]) -> Result<(), OpenDocumentError> {
    verify_password_protected_copy(bytes, DocumentFormat::Hwpx, password)
}

/// Detects the password-required parser result for native HWP and HWPX.
pub fn is_password_protected(bytes: &[u8]) -> bool {
    rhwp::is_password_protected(bytes)
}

/// Projects the first visible page after authenticating the protected input.
pub fn password_protected_first_page(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<Page, OpenDocumentError> {
    password_protected_page(bytes, format, password, 0)?.ok_or(OpenDocumentError::InvalidDocument)
}

/// Projects one zero-based page, returning None when it is outside the authenticated document.
pub fn password_protected_page(
    bytes: &[u8], format: DocumentFormat, password: &[u8], index: u32,
) -> Result<Option<Page>, OpenDocumentError> {
    rhwp::password_protected_page(bytes, format, password, index)
}

/// Authenticates a password-protected file and reads only its page count.
pub fn password_protected_page_count(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<u32, OpenDocumentError> {
    rhwp::password_protected_page_count(bytes, format, password)
}

/// Verifies a protected copy without exposing an editable document.
pub fn verify_password_protected_copy(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<(), OpenDocumentError> {
    rhwp::verify_password_protected_copy(bytes, format, password)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChangeDocumentPasswordError {
    AuthenticationFailed,
    InvalidNewPassword,
    ContentLoss,
    VerificationFailed,
}

/// Re-encodes an already protected document in its original format and checks the reopened result.
pub fn change_document_password(
    bytes: &[u8], format: DocumentFormat, old_password: &[u8], new_password: &[u8],
) -> Result<Vec<u8>, ChangeDocumentPasswordError> {
    rhwp::change_document_password(bytes, format, old_password, new_password)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnprotectedCopyEncodingError {
    AuthenticationFailed,
    ContentLoss,
    VerificationFailed,
}

/// Authenticates a protected document and verifies a same-format plain copy in memory.
pub fn encode_unprotected_document_copy(
    bytes: &[u8], format: DocumentFormat, password: &[u8],
) -> Result<Vec<u8>, UnprotectedCopyEncodingError> {
    rhwp::encode_unprotected_document_copy(bytes, format, password)
}

/// Authenticated document with one body edit surface and encrypted output only.
pub struct ProtectedBodyDocument {
    inner: rhwp::EngineDocument,
    format: DocumentFormat,
}

impl ProtectedBodyDocument {
    pub fn authenticate(
        bytes: &[u8], format: DocumentFormat, password: &[u8],
    ) -> Result<Self, OpenDocumentError> {
        Ok(Self { inner: rhwp::authenticated_document(bytes, format, password)?, format })
    }

    /// Locates a single exact occurrence without exposing the authenticated paragraph text.
    pub fn unique_body_range(&self, paragraph: BodyParagraph, expected: &str) -> Option<TextRange> {
        if expected.is_empty() {
            return None;
        }
        let text = self.inner.paragraph_text(paragraph).ok()?;
        let start = text.find(expected)?;
        // Search from the next character so overlapping matches are ambiguous too.
        let next = start + expected.chars().next()?.len_utf8();
        (!text[next..].contains(expected)).then_some(TextRange {
            paragraph,
            bytes: start..start + expected.len(),
        })
    }

    pub fn replace_confirmed(
        &mut self, range: TextRange, expected: &str, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        let text = self.inner.paragraph_text(range.paragraph)
            .map_err(|_| EditDocumentError::ParagraphNotFound)?;
        if text.get(range.bytes.clone()) != Some(expected) {
            return Err(EditDocumentError::InvalidRange);
        }
        self.inner.apply(DocumentEdit::ReplaceText { range, replacement }).map(|_| ())
    }

    pub fn encode_encrypted(&self, password: &[u8]) -> Result<Vec<u8>, EncodeDocumentError> {
        self.inner.encode_password_protected_copy(self.format, password)
    }
}

impl Document {
    /// Encodes a separate password-protected HWPX copy. The caller owns publication.
    pub fn encode_password_protected_hwpx(&self, password: &[u8]) -> Result<Vec<u8>, EncodeDocumentError> {
        self.encode_password_protected_copy(DocumentFormat::Hwpx, password)
    }

    /// Encodes a password-protected copy and verifies that it can be reopened.
    pub fn encode_password_protected_copy(
        &self, format: DocumentFormat, password: &[u8],
    ) -> Result<Vec<u8>, EncodeDocumentError> {
        self.inner.encode_password_protected_copy(format, password)
    }

    pub fn paragraph_text(&self, paragraph: BodyParagraph) -> Result<&str, ReadDocumentError> {
        self.inner.paragraph_text(paragraph)
    }

    /// Walk direct plain body paragraphs in section and paragraph order.
    /// Editable empty paragraphs are included. Unsupported anchors are skipped
    /// and the addresses of following paragraphs retain their original indices.
    pub fn editable_body_paragraphs(&self) -> impl Iterator<Item = EditableBodyParagraph<'_>> + '_ {
        self.inner.editable_body_paragraphs()
    }

    /// The body paragraphs with text to look in, in document order: the plain ones and those that
    /// hold objects beside their text.
    pub fn searchable_body_paragraphs(&self) -> impl Iterator<Item = EditableBodyParagraph<'_>> + '_ {
        self.inner.searchable_body_paragraphs()
    }

    pub fn editable_body_paragraphs_in_section(&self, section: usize) -> impl Iterator<Item = EditableBodyParagraph<'_>> + '_ {
        self.inner.editable_body_paragraphs_in_section(section)
    }

    /// Enumerate source addresses without reading the listed text into the result.
    /// Shape of an exact plain top-level table with one canonical text paragraph per cell.
    pub fn flat_source_table_size(&self, address: TableAddress, max_cells: usize) -> Option<(u16, u16)> {
        self.inner.flat_source_table_size(address, max_cells)
    }

    /// Read the sole body table when its logical cell rectangles tile the grid exactly.
    pub fn comparison_source_table(&self, max_cells: usize) -> Option<ComparisonSourceTable<'_>> {
        self.inner.comparison_source_table(max_cells)
    }

    /// Read one complete flat body table containing a supported stored SUM.
    pub fn comparison_source_sum_table(&self, max_cells: usize) -> Option<ComparisonSourceTable<'_>> {
        self.inner.comparison_source_sum_table(max_cells)
    }

    /// Present direct tables at their host paragraph in control order, then
    /// rows, columns and paragraphs within each supported cell.
    pub fn source_locations(&self) -> impl Iterator<Item = DocumentSourceLocation> + '_ {
        self.inner.source_locations()
    }

    /// Inventory a complete plain section with one uniquely rendered flat table.
    pub fn flat_table_form(&self) -> Result<FlatTableForm, EditDocumentError> {
        self.inner.flat_table_form()
    }

    /// Borrow text only for the explicitly selected location. The same source
    /// eligibility rules apply even if a location was built by the caller.
    pub fn source_text(&self, location: DocumentSourceLocation) -> Result<&str, SourceReadError> {
        self.inner.source_text(location)
    }

    /// List declarations owned directly by the section in body control order.
    /// This discovery also includes declarations whose content cannot be edited.
    pub fn section_header_footers(&self, section: usize) -> Result<Vec<HeaderFooterAddress>, HeaderFooterError> {
        self.inner.section_header_footers(section)
    }

    /// The direct declaration rendered on this page, which may belong to an earlier section.
    pub fn page_header_footer(
        &self, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, HeaderFooterError> {
        self.inner.page_header_footer(page, kind, false)
    }

    /// Resolve a displayed declaration only when the page owns it directly.
    pub fn direct_page_header_footer(
        &self, page: u32, kind: HeaderFooterKind,
    ) -> Result<Option<HeaderFooterAddress>, HeaderFooterError> {
        self.inner.page_header_footer(page, kind, true)
    }

    /// Creates one plain, empty declaration when the section has no existing declaration of this kind.
    pub fn create_header_footer(
        &mut self, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, HeaderFooterError> {
        self.inner.create_header_footer(section, kind, pages)
    }

    /// Creates a declaration holding one of the 머리말/꼬리말 마당 layouts.
    /// Creates an empty header or footer in the paragraph `anchor`: it applies from that page on.
    pub fn create_header_footer_in(
        &mut self, anchor: BodyParagraph, kind: HeaderFooterKind, pages: HeaderFooterPages,
    ) -> Result<HeaderFooterAddress, HeaderFooterError> {
        self.inner.create_header_footer_in(anchor, kind, pages)
    }

    pub fn create_header_footer_from_template(
        &mut self, section: usize, kind: HeaderFooterKind, pages: HeaderFooterPages, template: HeaderFooterTemplate,
    ) -> Result<HeaderFooterAddress, HeaderFooterError> {
        self.inner.create_header_footer_from_template(section, kind, pages, template)
    }

    /// Read an unambiguous direct header or footer with a single plain paragraph.
    pub fn header_footer_text(&self, address: HeaderFooterAddress) -> Result<&str, HeaderFooterError> {
        self.inner.header_footer_text(address)
    }

    /// Read two to eight fully rendered paragraphs of a direct form story.
    pub fn header_footer_form(&self, page: u32, address: HeaderFooterAddress) -> Option<HeaderFooterForm> {
        self.inner.header_footer_form(page, address)
    }

    /// Read two to sixteen fully rendered single-line plain paragraphs of the
    /// page's header or footer, with each paragraph's stored style identity.
    /// The view is read-only and reaches sixteen paragraphs; the editable form reaches eight.
    pub fn header_footer_view(&self, page: u32, address: HeaderFooterAddress) -> Option<HeaderFooterForm> {
        self.inner.header_footer_view(page, address)
    }

    /// Inventory plain body paragraphs and all direct story declarations in a single section.
    pub fn direct_story_form(&self) -> Result<DirectStoryForm, EditDocumentError> {
        self.inner.direct_story_form()
    }

    pub fn body_notes(&self, anchor: BodyParagraph) -> Result<Vec<BodyNoteAddress>, BodyNoteError> {
        self.inner.body_notes(anchor)
    }

    /// Insert a body-owned note at a UTF-8 byte boundary and return its first paragraph.
    pub fn add_body_note(&mut self, at: TextPosition, kind: BodyNoteKind) -> Result<BodyNoteAddress, BodyNoteError> {
        self.inner.add_body_note(at, kind)
    }

    /// Find the next or previous body-owned note of the same kind in document order.
    /// The destination is its first paragraph. Navigation stops at document boundaries.
    pub fn adjacent_body_note(
        &self, from: BodyNoteAddress, forward: bool,
    ) -> Result<Option<BodyNoteAddress>, BodyNoteError> {
        self.inner.adjacent_body_note(from, forward)
    }

    /// Resolves the current page's uniquely rendered direct footnote and inherited style.
    pub fn page_direct_footnote_style_alignment(
        &self, page: u32, id: u8,
    ) -> Result<(BodyNoteAddress, TextPosition, u16, ParagraphAlignment), EditDocumentError> {
        self.inner.page_direct_footnote_style_alignment(page, id)
    }

    /// Reads the inherited shape and alignment of one reviewed direct body footnote.
    pub fn direct_footnote_style_alignment(
        &self, address: BodyNoteAddress, marker: TextPosition, id: u8,
    ) -> Result<(u16, ParagraphAlignment), EditDocumentError> {
        self.inner.direct_footnote_style_alignment(address, marker, id)
    }

    /// Changes only the scoped footnote style after same-format preservation checks.
    pub fn set_direct_footnote_style_alignment(
        &mut self, address: BodyNoteAddress, marker: TextPosition, id: u8, shape: u16,
        alignment: ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_direct_footnote_style_alignment(address, marker, id, shape, alignment)
    }

    pub fn body_note_text(&self, address: BodyNoteAddress) -> Result<&str, BodyNoteError> {
        self.inner.body_note_text(address)
    }

    pub fn footnote_view_text(&self, address: BodyNoteAddress) -> Result<&str, BodyNoteError> {
        if address.kind != BodyNoteKind::Footnote {
            return Err(BodyNoteError::UnsupportedContent);
        }
        self.body_note_view_text(address)
    }

    /// Read the two verified paragraphs of a rendered root footnote.
    /// A page containing two such notes requires distinct owners and exact rendered text for both.
    /// A valid single-paragraph footnote returns `Ok(None)`.
    pub fn two_paragraph_footnote_view(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<Option<String>, BodyNoteError> {
        self.inner.two_paragraph_footnote_view(page, address)
    }

    /// Read exactly three plain paragraphs of the sole rendered root footnote.
    /// The two CRLF separators are part of the read-only view text.
    pub fn three_paragraph_footnote_view(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<String, BodyNoteError> {
        self.inner.three_paragraph_footnote_view(page, address)
    }

    /// Read exactly four plain paragraphs of the sole fully rendered root footnote.
    /// The three CRLF separators are part of the read-only view text.
    pub fn extended_root_footnote_view(&self, page: u32, address: BodyNoteAddress) -> Result<String, BodyNoteError> {
        self.inner.extended_root_footnote_view(page, address)
    }

    /// Read the only footnote drawn on `page` when a paragraph of a direct,
    /// unmerged, unprotected table cell owns it and the whole note is drawn
    /// there. Notes of one to sixteen plain paragraphs are read.
    pub fn page_cell_footnote_view(&self, page: u32) -> Result<CellFootnoteView, BodyNoteError> {
        self.inner.page_cell_footnote_view(page)
    }

    /// Read every footnote of a direct table cell drawn on `page`, in page
    /// order, when all footnotes on the page, of cells or of the body, are one
    /// to sixteen plain notes drawn whole and in order with their own numbers.
    pub fn page_cell_footnote_views(&self, page: u32) -> Result<Vec<CellFootnoteView>, BodyNoteError> {
        self.inner.page_cell_footnote_views(page)
    }

    /// Read every footnote of a cell of a table inside a table cell drawn on `page`, in page
    /// order, under the same page proof as [`Self::page_cell_footnote_views`].
    pub fn page_nested_cell_footnote_views(&self, page: u32) -> Result<Vec<NestedCellFootnoteView>, BodyNoteError> {
        self.inner.page_nested_cell_footnote_views(page)
    }

    /// Read every footnote of a body text box drawn whole on `page`, in page
    /// order, under the same page proof as cell footnotes. A text box that
    /// holds more than one footnote is refused, since the page names the text
    /// box but not the paragraph that owns the note.
    pub fn page_text_box_footnote_views(&self, page: u32) -> Result<Vec<TextBoxFootnoteView>, BodyNoteError> {
        self.inner.page_text_box_footnote_views(page)
    }

    pub fn four_paragraph_footnote_view(
        &self, page: u32, address: BodyNoteAddress,
    ) -> Result<String, BodyNoteError> {
        self.inner.four_paragraph_footnote_view(page, address)
    }

    pub fn body_note_view_text(&self, address: BodyNoteAddress) -> Result<&str, BodyNoteError> {
        self.inner.body_note_view_text(address)
    }

    pub fn body_note_return_position(&self, address: BodyNoteAddress) -> Result<TextPosition, BodyNoteError> {
        self.inner.body_note_return_position(address)
    }

    pub fn replace_body_note_text(
        &mut self,
        address: BodyNoteAddress,
        bytes: Range<usize>,
        replacement: &str,
    ) -> Result<AppliedBodyNoteEdit, BodyNoteError> {
        self.inner.replace_body_note_text(address, bytes, replacement)
    }

    /// 글자 바꾸기 in a 각주/미주 box: `text` replaces the note paragraph character for character
    /// (the same count, each of the same UTF-16 length), each keeping its shape, as one edit.
    /// Ok(false) when nothing changes.
    pub fn replace_body_note_characters(&mut self, address: BodyNoteAddress, text: &str) -> Result<bool, BodyNoteError> {
        self.inner.replace_body_note_characters(address, text)
    }

    pub fn body_fields(&self) -> Result<Vec<BodyField>, BodyFieldError> {
        self.inner.body_fields()
    }

    /// Positions of empty 누름틀 in the cells of body tables with their prompt (guide) text.
    pub fn empty_cell_field_guides(&self) -> Vec<(CellTextPosition, String)> {
        self.inner.empty_cell_field_guides()
    }

    /// Positions of empty body 누름틀 with their prompt (guide) text.
    pub fn empty_field_guides(&self) -> Vec<(TextPosition, String)> {
        self.inner.empty_field_guides()
    }

    /// 개체 선택's 지우기: removes the body objects at `objects` as one edit.
    pub fn delete_body_objects(&mut self, objects: &[BodyObjectAddress]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.delete_body_objects(objects)
    }

    /// 개체 묶기 (G): the floating drawing objects and pictures at `objects`, all on one page,
    /// become one group at the first one's anchor, keeping their places and look, as one edit.
    /// Returns the group's address.
    pub fn group_body_objects(&mut self, objects: &[BodyObjectAddress]) -> Result<(AppliedEdit, BodyObjectAddress), EditDocumentError> {
        self.inner.group_body_objects(objects)
    }

    /// 개체 풀기 (U): the group at `object` becomes its children again, one level, at the same
    /// places, as one edit. Returns the children's addresses.
    pub fn ungroup_body_object(&mut self, object: BodyObjectAddress) -> Result<(AppliedEdit, Vec<BodyObjectAddress>), EditDocumentError> {
        self.inner.ungroup_body_object(object)
    }

    /// What a body object is for the pointer: its kind, size, turn and what may be done to it.
    pub fn object_geometry(&self, object: BodyObjectAddress) -> Option<ObjectGeometry> {
        self.inner.object_geometry(object)
    }

    /// The points of an unturned line, 연결선, 다각형 or 곡선 on the paper (HWPUNIT), and whether
    /// the figure is closed.
    pub fn object_points(&self, object: BodyObjectAddress) -> Option<(Vec<(i32, i32)>, bool)> {
        self.inner.object_points(object)
    }

    /// The drawing objects in the groups on page `page`: the group, the number a [`ConnectorEnd`]
    /// names one by and its box in page DIPs. Lines are left out.
    pub fn group_leaf_places(&self, page: u32) -> Vec<(BodyObjectAddress, usize, Rect)> {
        self.inner.group_leaf_places(page)
    }

    /// Moves, resizes, turns, reshapes or draws body objects as one edit; the objects to choose.
    pub fn edit_object_geometry(&mut self, edit: &ObjectEdit) -> Result<Vec<BodyObjectAddress>, EditDocumentError> {
        self.inner.edit_object_geometry(edit)
    }

    /// 개체 선택's drawing objects on `page`: body drawing objects, pictures and groups, with
    /// their page bounds and whether each is a group.
    pub fn page_drawing_objects(&self, page: u32) -> Vec<(BodyObjectAddress, Rect, bool)> {
        self.inner.page_drawing_objects(page)
    }

    /// Where the caret before `byte` of a paragraph in the body, a cell, a text box or a note is drawn.
    pub fn place_caret_rect(&self, place: &CommentParagraph, byte: usize) -> Option<CaretRect> {
        self.inner.place_caret_rect(place, byte)
    }

    /// What the object at `path` is; `None` when there is none.
    pub fn object_kind(&self, path: &ObjectPath) -> Option<PageObjectKind> {
        self.inner.object_kind(path)
    }

    /// How many body objects are 보호 (locked).
    pub fn locked_object_count(&self) -> usize {
        self.inner.locked_object_count()
    }

    /// How many controls of each `CONTROL_CODE_KINDS` kind the body holds.
    pub fn control_code_counts(&self) -> [usize; 6] {
        self.inner.control_code_counts()
    }

    /// Each 덧말 in a body paragraph, in text order.
    pub fn body_rubies(&self, paragraph: BodyParagraph) -> Vec<BodyRuby> {
        self.inner.body_rubies(paragraph)
    }

    /// Each 덧말 in a paragraph of a body table's cell, in text order.
    pub fn cell_rubies(&self, paragraph: CellParagraph) -> Vec<CellRuby> {
        self.inner.cell_rubies(paragraph)
    }

    /// 덧말 넣기 in a body table's cell, as [`DocumentEdit::InsertRuby`] in the body (Hangul 2024
    /// puts 덧말 in cells too); returns the caret, at the 덧말.
    pub fn insert_cell_ruby(
        &mut self, range: CellTextRange, main: &str, ruby: &str, below: bool, style: u16,
    ) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.insert_cell_ruby(range, main, ruby, below, style)
    }

    /// 덧말 고치기 (`Some((main, ruby, below, style))`) or 덧말 지우기 (`None`, its 본말 stays as
    /// text) for the 덧말 at `at` in a cell; returns the caret after it.
    pub fn change_cell_ruby(
        &mut self, at: CellTextPosition, ruby: Option<(&str, &str, bool, u16)>,
    ) -> Result<CellTextPosition, EditDocumentError> {
        match ruby {
            Some((main, text, below, style)) => self.inner.edit_cell_ruby(at, main, text, below, style),
            None => self.inner.remove_cell_ruby(at),
        }
    }

    /// 덧말을 지움 in a cell: the 덧말 at `at` goes with its 본말.
    pub fn delete_cell_ruby(&mut self, at: CellTextPosition) -> Result<(), EditDocumentError> {
        self.inner.delete_cell_ruby(at)
    }

    /// The caret drawn before and after the 덧말 at `at` (both sides are the same text position).
    pub fn ruby_caret_sides(&self, at: TextPosition) -> Option<(CaretRect, CaretRect)> {
        self.inner.ruby_caret_sides(at)
    }

    /// The cell caret drawn before and after the 덧말 at `at`, as in the body.
    pub fn cell_ruby_caret_sides(&self, at: CellTextPosition) -> Option<(CaretRect, CaretRect)> {
        self.inner.cell_ruby_caret_sides(at)
    }

    /// Typing with the cell caret right before the 덧말 at `at`: `text` goes in front of it, as
    /// in the body (typing right after it is a plain [`Self::replace_cell_text`] at `at`).
    pub fn type_before_cell_ruby(&mut self, at: CellTextPosition, text: &str) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.type_before_cell_ruby(at, text)
    }

    /// 고치기 (Ctrl+N,K): what Hangul would edit from the body caret `at`, the control right after
    /// the caret or else the nearest one before it, through earlier paragraphs and sections.
    pub fn modify_target(&self, at: TextPosition) -> Option<ModifyTarget> {
        self.inner.modify_target(at)
    }

    /// What 고치기's dialog shows for body control `control` of `paragraph`: a 하이퍼링크, 누름틀,
    /// 글자 겹치기, 색인 표시, 숨은 설명, 날짜/시간 코드 or other 필드 입력 field, 메일 머지 표시 or
    /// 상호 참조. None for other controls and for ones it cannot edit.
    pub fn modify_data(&self, paragraph: BodyParagraph, control: usize) -> Option<ModifyData> {
        self.inner.modify_data(paragraph, control)
    }

    /// 고치기's 고치기 (or 넣기) for that control: it takes `data`, as one edit. False when nothing
    /// changed; an error leaves the document as it was.
    pub fn set_modify_data(&mut self, paragraph: BodyParagraph, control: usize, data: &ModifyData) -> Result<bool, EditDocumentError> {
        if let ModifyData::CrossReference { kind, content, target, .. } = data {
            // 책갈피 내용 is a 블록 책갈피's alone.
            if !self.inner.reference_content_fits(*kind, *content, target) {
                return Err(EditDocumentError::InvalidRange);
            }
        }
        self.inner.set_modify_data(paragraph, control, data)
    }

    /// Takes the 색인 표시 or 숨은 설명 that is body control `control` of `paragraph` away, its
    /// text around it staying, as one edit (Hangul's 숨은 설명 지우기, or Delete on the mark). In
    /// Hangul's own HWP the section's other stored records stay as Hangul wrote them.
    pub fn delete_marked_control(&mut self, paragraph: BodyParagraph, control: usize) -> Result<(), EditDocumentError> {
        self.inner.delete_marked_control(paragraph, control)
    }

    /// 숨은 설명's editing screen: the paragraphs of the 숨은 설명 that is body control `control` of
    /// `paragraph`, as a document of their own (this document's 글자·문단 모양, styles and pictures,
    /// the paper of the comment's section), encoded in the format this document was opened from.
    pub fn hidden_comment_story(&self, paragraph: BodyParagraph, control: usize) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.hidden_comment_story(paragraph, control)
    }

    /// Closing 숨은 설명's editing screen: that 숨은 설명 takes the paragraphs of `story` (what
    /// [`Self::hidden_comment_story`] gave, edited), with their 글자·문단 모양, tables and
    /// pictures, as one edit.
    pub fn set_hidden_comment_story(&mut self, paragraph: BodyParagraph, control: usize, story: &[u8]) -> Result<(), EditDocumentError> {
        self.inner.set_hidden_comment_story(paragraph, control, story)
    }

    /// 입력 > 주석 > 숨은 설명 (Hangul 2024's `Comment`): a new, empty 숨은 설명 at the body caret
    /// `at` (one paragraph in style 0's 글자·문단 모양, stored in HWP and HWPX as Hangul stores
    /// one), as one edit. Gives the comment, for [`Self::hidden_comment_story`].
    pub fn insert_hidden_comment(&mut self, at: TextPosition) -> Result<ModifyTarget, EditDocumentError> {
        let control = self.inner.insert_hidden_comment(at)?;
        Ok(ModifyTarget { kind: ModifyKind::HiddenComment, at, control })
    }

    /// Each 숨은 설명 of a body, story or nested cell paragraph, in control order: the byte the
    /// caret stands at right after it and its control index in that paragraph.
    pub fn hidden_comments_in(&self, paragraph: &CommentParagraph) -> Vec<(usize, usize)> {
        self.inner.hidden_comments_in(paragraph)
    }

    /// 입력 > 주석 > 숨은 설명 with the caret at `byte` of a body paragraph, a table cell (a
    /// merged one by its first row and column, or a cell of a table inside a table cell), a text
    /// box or a 각주/미주 paragraph, as Hangul 2024 puts one there: a new, empty 숨은 설명 as one
    /// edit. Gives its control index in that paragraph. A 머리말/꼬리말 is refused, as Hangul
    /// refuses it.
    pub fn insert_hidden_comment_in(&mut self, paragraph: &CommentParagraph, byte: usize) -> Result<usize, EditDocumentError> {
        self.inner.insert_hidden_comment_in(paragraph, byte)
    }

    /// The 각주/미주 marks of a table cell paragraph (a merged cell by its first row and column):
    /// the byte the caret stands at in front of each and its kind.
    pub fn cell_notes(&self, paragraph: CellParagraph) -> Vec<(usize, BodyNoteKind)> {
        self.inner.cell_notes(paragraph)
    }

    /// 각주 (Ctrl+N,N) at a table cell caret, a merged cell's included, as Hangul 2024 puts one
    /// there (12-17): a new footnote numbered among the document's, as one edit. Gives the caret,
    /// in front of the new mark.
    pub fn add_cell_footnote(&mut self, at: CellTextPosition) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.add_cell_note(at, BodyNoteKind::Footnote)
    }

    /// 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at a table cell caret, a merged cell's included, as
    /// Hangul 2024 puts either there (12-17): a new note numbered among the document's notes of
    /// its kind, as one edit. Gives the caret, in front of the new mark.
    pub fn add_cell_note(&mut self, at: CellTextPosition, kind: BodyNoteKind) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.add_cell_note(at, kind)
    }

    /// Text typed at a table cell caret standing on the back side of a 각주/미주 mark: it goes
    /// after the mark, as Hangul 2024 puts it (12-17), as one edit. Gives the caret after the text.
    pub fn type_after_cell_note(&mut self, at: CellTextPosition, text: &str) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.type_after_cell_note(at, text)
    }

    /// The two caret places at the 각주/미주 mark standing at a table cell caret, in front of the
    /// mark and after it (Hangul 2024 walks 0, 1, 9, 10 over `가[각주]나`, 12-17); `None` when no
    /// mark stands there.
    pub fn cell_note_caret_sides(&self, at: CellTextPosition) -> Option<(CaretRect, CaretRect)> {
        self.inner.cell_note_caret_sides(at)
    }

    /// Takes the 각주/미주 whose mark stands right after a table cell caret away with what it
    /// holds (Delete in front of it), as one edit; the text stays.
    pub fn delete_cell_note(&mut self, at: CellTextPosition) -> Result<(), EditDocumentError> {
        self.inner.delete_cell_note(at)
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at a table cell caret.
    pub fn cell_note_text(&self, at: CellTextPosition) -> Result<String, EditDocumentError> {
        self.inner.cell_note_text(at)
    }

    /// Replaces `bytes` of the first paragraph's text of the 각주/미주 whose mark stands at a
    /// table cell caret, as one edit (Hangul 2024 takes the caret into a note put in a cell).
    pub fn replace_cell_note_text(
        &mut self, at: CellTextPosition, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        self.inner.replace_cell_note_text(at, bytes, replacement)
    }

    /// The 각주/미주 marks of a cell paragraph of a table inside a table cell: the byte the caret
    /// stands at in front of each and its kind.
    pub fn nested_cell_notes(&self, address: &NestedCellAddress) -> Vec<(usize, BodyNoteKind)> {
        self.inner.nested_cell_notes(address)
    }

    /// 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at byte `at` of a cell paragraph of a table inside a table
    /// cell, as Hangul 2024 puts either there (12-18), as one edit. Gives the caret byte, in front
    /// of the new mark.
    pub fn add_nested_cell_note(&mut self, address: &NestedCellAddress, at: usize, kind: BodyNoteKind) -> Result<usize, EditDocumentError> {
        self.inner.add_nested_cell_note(address, at, kind)
    }

    /// [`Self::add_nested_cell_note`] with the caret on the back (`after_overlap`) or front side
    /// of a 글자 겹치기 standing at `at`: the note goes after it or in front of it, as Hangul 2024
    /// puts it there (12-19).
    pub fn add_nested_cell_note_beside(
        &mut self, address: &NestedCellAddress, at: usize, kind: BodyNoteKind, after_overlap: bool,
    ) -> Result<usize, EditDocumentError> {
        self.inner.add_nested_cell_note_beside(address, at, kind, after_overlap)
    }

    /// Text typed at byte `at` of a nested cell paragraph with the caret on the back side of the
    /// 각주/미주 mark there: it goes after the mark, as one edit. Gives the caret byte after it.
    pub fn type_after_nested_cell_note(&mut self, address: &NestedCellAddress, at: usize, text: &str) -> Result<usize, EditDocumentError> {
        self.inner.type_after_nested_cell_note(address, at, text)
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at byte `at` of a nested cell
    /// paragraph.
    pub fn nested_cell_note_text(&self, address: &NestedCellAddress, at: usize) -> Result<String, EditDocumentError> {
        self.inner.nested_cell_note_text(address, at)
    }

    /// Replaces `bytes` of the first paragraph's text of the 각주/미주 whose mark stands at byte
    /// `at` of a nested cell paragraph, as one edit.
    pub fn replace_nested_cell_note_text(
        &mut self, address: &NestedCellAddress, at: usize, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        self.inner.replace_nested_cell_note_text(address, at, bytes, replacement)
    }

    /// Takes the 각주/미주 whose mark stands at byte `at` of a nested cell paragraph away with what
    /// it holds, as one edit; the text stays.
    pub fn delete_nested_cell_note(&mut self, address: &NestedCellAddress, at: usize) -> Result<(), EditDocumentError> {
        self.inner.delete_nested_cell_note(address, at)
    }

    /// Enter at byte `at` of a cell paragraph of a table inside a table cell, plain or holding
    /// 각주/미주 marks: a mark at the caret goes into the new paragraph from its front side and
    /// stays from its back side (`after_mark`), as one edit. Gives the new paragraph's address.
    pub fn split_nested_cell_paragraph(
        &mut self, address: &NestedCellAddress, at: usize, after_mark: bool,
    ) -> Result<NestedCellAddress, EditDocumentError> {
        self.inner.split_nested_cell_paragraph(address, at, after_mark)
    }

    /// Enter over the block `bytes` (empty for none) of a cell paragraph of a table inside a table
    /// cell: the block goes, a mark at its start with it unless the block began on the mark's
    /// back side (`after_mark`), and the paragraph splits where it began, as one edit.
    pub fn split_nested_cell_paragraph_over(
        &mut self, address: &NestedCellAddress, bytes: Range<usize>, after_mark: bool,
    ) -> Result<NestedCellAddress, EditDocumentError> {
        self.inner.split_nested_cell_paragraph_over(address, bytes, after_mark)
    }

    /// The caret drawn on each side of the 각주/미주 mark drawn at `caret`, in a table cell or a
    /// nested one; `None` when no mark is drawn there.
    pub fn note_mark_caret_sides(&self, caret: CaretRect) -> Option<(CaretRect, CaretRect)> {
        self.inner.note_mark_caret_sides(caret)
    }

    /// [`Self::hidden_comment_story`] for the 숨은 설명 that is control `control` of a body, story
    /// or nested cell paragraph.
    pub fn hidden_comment_story_in(&self, paragraph: &CommentParagraph, control: usize) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.hidden_comment_story_in(paragraph, control)
    }

    /// [`Self::set_hidden_comment_story`] for the 숨은 설명 that is control `control` of a body,
    /// story or nested cell paragraph, as one edit.
    pub fn set_hidden_comment_story_in(&mut self, paragraph: &CommentParagraph, control: usize, story: &[u8]) -> Result<(), EditDocumentError> {
        self.inner.set_hidden_comment_story_in(paragraph, control, story)
    }

    /// The 숨은 설명 that is control `control` of a body, story or nested cell paragraph taken
    /// away with all it holds, the text staying, as one edit (Delete on it, 숨은 설명 지우기).
    pub fn delete_hidden_comment_in(&mut self, paragraph: &CommentParagraph, control: usize) -> Result<(), EditDocumentError> {
        self.inner.delete_hidden_comment_in(paragraph, control)
    }

    /// 글자 겹치기's 넣기 (Hangul 2024's `ComposeChars`): a 글자 겹치기 control takes the place of
    /// `range` (the caret or the selected text), holding `chars` (one to nine letters, no blanks),
    /// `shape` (0 … 13), `size` and `inside` as [`ModifyData::CharOverlap`] has them. One edit;
    /// the caret ends after the control.
    pub fn insert_char_overlap(&mut self, range: TextRange, chars: &str, shape: u8, size: i8, inside: bool) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.insert_char_overlap(range, chars, shape, size, inside)
    }

    /// Where each 글자 겹치기 of a body paragraph sits, in control order. The caret at such a
    /// position is right after the control.
    pub fn body_char_overlaps(&self, paragraph: BodyParagraph) -> Vec<TextPosition> {
        self.inner.body_char_overlaps(paragraph)
    }

    /// Removes the 글자 겹치기 right before the caret `at` (Backspace there), as one edit; the
    /// text and the caret stay.
    pub fn delete_char_overlap(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.delete_char_overlap(at)
    }

    /// Each 글자 겹치기 of a table cell, text box, 머리말/꼬리말 or 각주/미주 paragraph, in control
    /// order: the byte the caret stands at right after it and its [`ModifyData::CharOverlap`].
    pub fn story_char_overlaps(&self, paragraph: StoryParagraph) -> Vec<(usize, ModifyData)> {
        self.inner.story_char_overlaps(paragraph)
    }

    /// 글자 겹치기's 넣기 in a table cell, text box, 머리말/꼬리말 or 각주/미주 paragraph, as in
    /// the body (Hangul 2024 stores and draws it there the same way): in place of `bytes`, as one
    /// edit. Gives the caret byte, right after the control.
    pub fn insert_story_char_overlap(
        &mut self, paragraph: StoryParagraph, bytes: Range<usize>, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<usize, EditDocumentError> {
        self.inner.insert_story_char_overlap(paragraph, bytes, chars, shape, size, inside)
    }

    /// 고치기 (`Some((chars, shape, size, inside))`) or removal (`None`) of the 글자 겹치기 right
    /// before the caret byte `at` of a story paragraph, as one edit; the text stays.
    pub fn change_story_char_overlap(
        &mut self, paragraph: StoryParagraph, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), EditDocumentError> {
        self.inner.change_story_char_overlap(paragraph, at, change)
    }

    /// The text of a story paragraph's own letters (a merged cell is named by its first row and
    /// column), without its controls.
    pub fn story_paragraph_text(&self, paragraph: StoryParagraph) -> Result<&str, EditDocumentError> {
        self.inner.story_paragraph_text(paragraph)
    }

    /// The text of a story paragraph that holds 글자 겹치기 or 숨은 설명 and no other control (a
    /// 각주/미주 keeps its number), with [`OVERLAP_MARK`] or [`HIDDEN_COMMENT_MARK`] where each
    /// one stands: what Jueony's 머리말/꼬리말 and 각주/미주 edit boxes show. A 머리말/꼬리말 or
    /// 각주/미주 of several paragraphs, named by its first, shows them all, a line each joined by
    /// `\n`; [`Document::replace_story_overlap_text`] then keeps their count.
    pub fn story_overlap_text(&self, paragraph: StoryParagraph) -> Result<String, EditDocumentError> {
        self.inner.story_overlap_text(paragraph)
    }

    /// Applies the edit box's text for [`Document::story_overlap_text`] (`original`) as one edit:
    /// typed text goes around the marks, a mark taken out takes its 글자 겹치기 or 숨은 설명 (with
    /// what it holds) away. A mark
    /// cannot be typed or moved. False when nothing changed.
    pub fn replace_story_overlap_text(
        &mut self, paragraph: StoryParagraph, original: &str, edited: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_story_overlap_text(paragraph, original, edited)
    }

    /// Each 글자 겹치기 of a cell paragraph of a table inside a table cell, in control order: the
    /// byte the caret stands at right after it and its [`ModifyData::CharOverlap`].
    pub fn nested_cell_char_overlaps(&self, address: &NestedCellAddress) -> Vec<(usize, ModifyData)> {
        self.inner.nested_cell_char_overlaps(address)
    }

    /// 글자 겹치기's 넣기 in a cell of a table inside a table cell, in place of `bytes`, as one
    /// edit. Gives the caret byte, right after the control.
    pub fn insert_nested_cell_char_overlap(
        &mut self, address: &NestedCellAddress, bytes: Range<usize>, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<usize, EditDocumentError> {
        self.inner.insert_nested_cell_char_overlap(address, bytes, chars, shape, size, inside)
    }

    /// 고치기 (`Some`) or removal (`None`) of the 글자 겹치기 right before the caret byte `at` of a
    /// nested cell paragraph, as one edit; the text stays.
    pub fn change_nested_cell_char_overlap(
        &mut self, address: &NestedCellAddress, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), EditDocumentError> {
        self.inner.change_nested_cell_char_overlap(address, at, change)
    }

    /// Typing with the caret in front of the 글자 겹치기 right before byte `at` of a nested cell
    /// paragraph: `text` goes in front of it, as one edit. Gives the caret byte, still in front of
    /// it; typing right after it is [`Self::type_nested_cell_text`].
    pub fn type_before_nested_cell_char_overlap(
        &mut self, address: &NestedCellAddress, at: usize, text: &str,
    ) -> Result<usize, EditDocumentError> {
        self.inner.type_before_nested_cell_char_overlap(address, at, text)
    }

    /// Typing with the caret in front of the 글자 겹치기 at the body caret `at` (Hangul 2024 has a
    /// caret position on each side of one): `text` goes in front of it, as one edit. Typing right
    /// after it is a plain [`DocumentEdit::ReplaceText`] at `at`.
    pub fn type_before_char_overlap(&mut self, at: TextPosition, text: &str) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.type_before_char_overlap(at, text)
    }

    /// Whether body paragraph `paragraph` begins with a table, where Hangul 2024 has a caret
    /// place before the table as well as after it.
    pub fn paragraph_starts_with_table(&self, paragraph: BodyParagraph) -> bool {
        self.inner.paragraph_starts_with_table(paragraph)
    }

    /// Typing with the caret in front of the table that begins `paragraph` (문서의 처음 of a
    /// document that begins with a table): `text` goes before the table, as one edit.
    /// 감추기 flags of a body paragraph: header, footer, master page, border, fill, page number.
    pub fn paragraph_page_hide(&self, paragraph: BodyParagraph) -> [bool; 6] {
        self.inner.paragraph_page_hide(paragraph)
    }

    /// Puts 감추기 in a body paragraph; all false takes it away. False when nothing changes.
    pub fn set_paragraph_page_hide(&mut self, paragraph: BodyParagraph, flags: [bool; 6]) -> Result<bool, EditDocumentError> {
        self.inner.set_paragraph_page_hide(paragraph, flags)
    }

    pub fn type_before_table(&mut self, paragraph: BodyParagraph, text: &str) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.type_before_table(paragraph, text)
    }

    /// [`Self::type_before_char_overlap`] in a table cell, text box, 머리말/꼬리말 or 각주/미주
    /// paragraph, at caret byte `at`. Gives the caret byte, still in front of the 글자 겹치기.
    pub fn type_before_story_char_overlap(&mut self, paragraph: StoryParagraph, at: usize, text: &str) -> Result<usize, EditDocumentError> {
        self.inner.type_before_story_char_overlap(paragraph, at, text)
    }

    /// The caret drawn on each side of the 글자 겹치기 right before `caret` (the caret the engine
    /// draws at a 글자 겹치기's position, after it), in the body or any story; `None` when no
    /// 글자 겹치기 is drawn there.
    pub fn char_overlap_caret_sides(&self, caret: CaretRect) -> Option<(CaretRect, CaretRect)> {
        self.inner.char_overlap_caret_sides(caret)
    }

    /// What 상호 참조 can refer to, in Hangul's order of kinds and then document order: captioned
    /// or not 표, 그림 and 수식, 각주, 미주, 개요 headings, 책갈피 and 블록 책갈피, in the body and
    /// in its table cells, text boxes, captions and notes. The numbers count on through them
    /// all and follow 새 번호 (Hangul 2024, 12-16).
    pub fn cross_reference_targets(&self) -> Vec<CrossReferenceTarget> {
        self.inner.cross_reference_targets()
    }

    /// What this document offers a 상호 참조 from another document that picks its file: the
    /// targets of [`Document::cross_reference_targets`] that have their ID already, named as
    /// they are here. A heading without an ID Hangul keeps is left out: Hangul 2024 gives such
    /// a heading a new ID each time it opens the file (12-18), so nothing could find it again.
    pub fn file_cross_reference_targets(&self) -> Vec<CrossReferenceTarget> {
        self.inner.file_cross_reference_targets()
    }

    /// What a reference at `from` shows for 참조 내용 `content` of `target`: its page, number,
    /// text or 위/아래. None when no listed target of `kind` is named so.
    pub fn cross_reference_text(&self, from: TextPosition, kind: u8, content: u8, target: &str) -> Option<String> {
        self.inner.cross_reference_text(from, kind, content, target)
    }

    /// Whether a reference, in the body or in a table cell, 글상자, caption or note, shows
    /// something its target no longer is.
    pub fn cross_references_are_stale(&self) -> bool {
        self.inner.cross_references_are_stale()
    }

    /// Makes every reference, in the body and in table cells and 글상자, show what its target is
    /// now, as Hangul 2024 does when it opens, saves or prints a document (12-16). Returns each
    /// change: where the shown text started before any of them, and its length in bytes before
    /// and after; one inside a table or 글상자 is reported where that control stands in the body,
    /// with both lengths 0 (the body's text stays).
    pub fn refresh_cross_references(&mut self) -> Vec<(TextPosition, usize, usize)> {
        self.inner.refresh_cross_references()
    }

    /// 상호 참조's 넣기: a reference to `target` (one of [`Document::cross_reference_targets`])
    /// showing `content` as `shown`, written as Hangul 2024 writes it, at `at`. A target with
    /// no ID yet gets the one it was listed with in the same edit. `link`: 하이퍼링크로 연결;
    /// `open`: 연결 문서 열기 (0 현재 탭, 1 새 탭, 2 새 창). Returns the caret after it.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_cross_reference(
        &mut self, at: TextPosition, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_cross_reference(at, kind, content, target, shown, link, open)
    }

    /// 상호 참조's 넣기 with the caret at `byte` of a body table's cell or a 글상자 paragraph, as
    /// in the body (Hangul 2024 puts references there too). Returns the caret byte after it.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_story_cross_reference(
        &mut self, paragraph: StoryParagraph, byte: usize, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<usize, EditDocumentError> {
        self.inner.insert_story_cross_reference(paragraph, byte, kind, content, target, shown, link, open)
    }

    /// The folder of the file this document was opened from or saved to: a 상호 참조 to another
    /// document whose path starts with `.` (`.\other.hwpx`, `..\x\other.hwpx`) is read from
    /// there, as Hangul 2024 read it (12-18); without a folder such a reference shows `?`.
    pub fn set_reference_folder(&self, folder: Option<&std::path::Path>) {
        self.inner.set_reference_folder(folder)
    }

    /// The 하이퍼링크로 연결 상호 참조 whose text holds byte `at` of a body paragraph: the bytes it
    /// spans and where its target stands in the body (a target in a table cell, 글상자, caption
    /// or note stands where that control does), or in the other document it names.
    pub fn linked_cross_reference_at(&self, at: TextPosition) -> Option<(Range<usize>, ReferencePlace)> {
        self.inner.linked_cross_reference_at(at)
    }

    /// Ctrl+클릭 at page point (`x`, `y`) of page `page_index`: the 하이퍼링크로 연결 상호 참조
    /// there (where it starts) and where its target stands, as
    /// [`Document::linked_cross_reference_at`]. A paragraph holding a reference takes no click
    /// caret, so the point is read from the layout alone.
    pub fn linked_cross_reference_at_point(&self, page_index: u32, x: f64, y: f64) -> Option<(TextPosition, ReferencePlace)> {
        let at = self.inner.body_text_at_point(page_index, x, y)?;
        let (bytes, place) = self.inner.linked_cross_reference_at(at)?;
        Some((TextPosition { paragraph: at.paragraph, byte: bytes.start }, place))
    }

    /// The 차례 표식 right after the caret `at` inside its paragraph (not at its start, where the
    /// caret sits after the marks): `Some(true)` for 제목 차례 표시, `Some(false)` for 차례 숨기기.
    pub fn contents_mark_at(&self, at: TextPosition) -> Option<bool> {
        self.inner.contents_mark_at(at)
    }

    /// Delete right before a 차례 표식 inside a paragraph, once Hangul's question is answered:
    /// the mark goes and the text stays. False when there is no such mark at `at`.
    pub fn remove_contents_mark(&mut self, at: TextPosition) -> Result<bool, EditDocumentError> {
        self.inner.remove_contents_mark(at)
    }

    /// 주석 모양 of a section: its 각주 모양, or 미주 모양 when `endnote`.
    pub fn note_shape(&self, section: usize, endnote: bool) -> Option<NoteShape> {
        self.inner.note_shape(section, endnote)
    }

    /// 주석 모양 설정 for one section, or every section (`None`, 문서 전체), as one edit: every
    /// note of the kind is renumbered and redrawn with the new number look and separator.
    pub fn set_note_shape(&mut self, section: Option<usize>, endnote: bool, shape: &NoteShape) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_note_shape(section, endnote, shape)
    }

    /// Several 주석 모양 settings — each (section or `None` for all, `endnote`, shape) — as one
    /// edit, as the dialog's 설정 applies both tabs.
    pub fn set_note_shapes(&mut self, changes: &[(Option<usize>, bool, &NoteShape)]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_note_shapes(changes)
    }

    /// 쪽 테두리/배경 of a section as Hangul 2024's dialog shows it: 양쪽, 홀수 쪽 and 짝수 쪽 entries
    /// and 적용 쪽 for the border and the fill.
    pub fn page_border_setting(&self, section: usize) -> Result<PageBorderSetting, EditDocumentError> {
        self.inner.page_border_setting(section)
    }

    /// 쪽 테두리/배경's 설정 for one section, or every section (`None`, 문서 전체), as one edit.
    pub fn set_page_border_setting(&mut self, section: Option<usize>, setting: &PageBorderSetting) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_page_border_setting(section, setting)
    }

    /// The number a body note at `control` of a body paragraph shows (`1)`, `(가]`, `**`).
    pub fn note_marker_label(&self, paragraph: BodyParagraph, control: usize) -> Option<String> {
        self.inner.note_marker_label(paragraph.section, paragraph.paragraph, control)
    }

    /// Each 새 번호 in a body paragraph: kind (0 쪽 … 5 수식 번호) and starting number.
    pub fn new_numbers(&self, paragraph: BodyParagraph) -> Vec<(u8, u16)> {
        self.inner.new_numbers(paragraph)
    }

    /// Web addresses linked in a body paragraph, with the byte range of their text.
    pub fn body_hyperlinks(&self, paragraph: BodyParagraph) -> Vec<(Range<usize>, String)> {
        // 자료 연결 is followed like a link.
        let mut links = self.inner.body_hyperlinks(paragraph);
        links.extend(self.inner.body_data_links(paragraph));
        links
    }

    /// The 대상 종류 (`LINK_TO_*`) of each link in a body paragraph, with its byte range.
    pub fn body_hyperlink_target_types(&self, paragraph: BodyParagraph) -> Vec<(Range<usize>, u32)> {
        self.inner.body_hyperlink_target_types(paragraph)
    }

    /// The 여는 방법 of each link in a body paragraph (0 현재 탭으로, 1 새 탭으로, 2 새 창으로),
    /// with its byte range.
    pub fn body_hyperlink_opens(&self, paragraph: BodyParagraph) -> Vec<(Range<usize>, u32)> {
        self.inner.body_hyperlink_opens(paragraph)
    }

    /// 하이퍼링크's 한글 문서 tree: bookmarks, outline paragraphs, tables, pictures and equations.
    /// `editable` is for the document the link goes in: its outline paragraphs without an ID are
    /// offered with the ID a link to them gives them. Another file is read with `false`.
    pub fn link_places(&self, editable: bool) -> LinkPlaces {
        self.inner.link_places(editable)
    }

    /// Where a link of 대상 종류 `target_type` to `mark` (after the `?`) leads in this document.
    pub fn link_place_position(&self, target_type: u32, mark: &str) -> Option<TextPosition> {
        self.inner.link_place_position(target_type, mark)
    }

    /// 교정 부호 marks in a body paragraph: byte range, kind and 고침표 text.
    pub fn body_proof_marks(&self, paragraph: BodyParagraph) -> Vec<(Range<usize>, u8, String)> {
        self.inner.body_proof_marks(paragraph)
    }

    /// 양식 개체 drawn on a page, in page coordinates.
    pub fn form_marks(&self, page_index: u32) -> Vec<FormMark> {
        self.inner.form_marks(page_index)
    }

    /// Reads one direct, unmerged root-table field from this document snapshot.
    pub fn cell_input_field(&self, address: CellInputFieldAddress) -> Option<CellInputField<'_>> {
        self.inner.cell_input_field(address)
    }

    pub fn body_field_view_text(&self, address: BodyFieldAddress) -> Result<&str, BodyFieldError> {
        self.inner.body_field_view_text(address)
    }

    pub fn replace_body_field_value(&mut self, address: BodyFieldAddress, value: &str) -> Result<bool, BodyFieldError> {
        self.inner.replace_body_field_value(address, value)
    }

    /// Read the directly owned point bookmarks in document order.
    pub fn body_bookmarks(&self) -> Result<Vec<BodyBookmark>, BodyBookmarkError> {
        self.inner.body_bookmarks()
    }

    /// 색인 표시 at a body position, kept in the document as Hangul keeps it.
    pub fn add_body_index_mark(&mut self, position: TextPosition, first: &str, second: &str) -> Result<(), EditDocumentError> {
        self.inner.add_body_index_mark(position, first, second)
    }

    /// Every 색인 표시 in the body: 첫 번째 낱말 and 두 번째 낱말.
    pub fn body_index_marks(&self) -> Vec<(String, String)> {
        self.inner.body_index_marks()
    }

    pub fn add_body_bookmark(&mut self, position: TextPosition, name: &str) -> Result<BodyBookmarkAddress, BodyBookmarkError> {
        self.inner.add_body_bookmark(position, name)
    }

    pub fn rename_body_bookmark(&mut self, address: BodyBookmarkAddress, name: &str) -> Result<bool, BodyBookmarkError> {
        self.inner.rename_body_bookmark(address, name)
    }

    pub fn delete_body_bookmark(&mut self, address: BodyBookmarkAddress) -> Result<(), BodyBookmarkError> {
        self.inner.delete_body_bookmark(address)
    }

    /// Every memo of the body, table cells and text boxes, in reading order.
    pub fn memo_views(&self) -> Vec<MemoView> {
        self.inner.memo_views()
    }

    /// The memos whose text is drawn on a page, with the boxes of that text.
    pub fn page_memos(&self, page_index: u32) -> Vec<(MemoView, Vec<Rect>)> {
        self.inner.page_memos(page_index)
    }

    /// Every 각주 and 미주 of the body, table cells and text boxes, in reading order.
    pub fn note_views(&self) -> Vec<NoteView> {
        self.inner.note_views()
    }

    /// The 각주 and 미주 drawn on a page, each with the room it has there: from its first line to
    /// the next note's, over the width of its column.
    pub fn page_notes(&self, page_index: u32) -> Vec<PlacedControl> {
        self.inner.page_notes(page_index)
    }

    /// The editing screen of the note `place`, with page `page_index` behind it when the note is
    /// drawn there, or else the page it is on. With `typed` (what its open screen holds now)
    /// there is no new document: the page and the note's place are as they become with that.
    pub fn note_screen(&self, place: &ControlPlace, page_index: u32, typed: Option<&[u8]>) -> Result<StoryScreen, EditDocumentError> {
        self.inner.note_screen(place, page_index, typed)
    }

    /// Moves the body of an editing screen's document to `area` ([`StoryScreen::area`]). No edit.
    pub fn set_story_area(&mut self, area: [u32; 4]) -> Result<(), EditDocumentError> {
        self.inner.set_story_area(area)
    }

    /// Every 양식 개체 of the body, table cells and text boxes, in reading order.
    pub fn form_views(&self) -> Vec<FormView> {
        self.inner.form_views()
    }

    /// The 양식 개체 drawn on a page.
    pub fn page_forms(&self, page_index: u32) -> Vec<PlacedControl> {
        self.inner.page_forms(page_index)
    }

    /// The font, size (1/100 pt), 진하게 and 기울임 of a 양식 개체.
    pub fn form_font(&self, place: &ControlPlace) -> Option<(String, i32, bool, bool)> {
        self.inner.form_font(place)
    }

    /// One change to memos, notes or form objects.
    pub fn edit_annotation(&mut self, edit: &AnnotationEdit) -> Result<(), EditDocumentError> {
        self.inner.edit_annotation(edit)
    }

    pub fn body_memos(&self) -> Result<Vec<BodyMemo>, BodyMemoError> {
        self.inner.body_memos()
    }

    pub fn update_body_memo(&mut self, address: BodyMemoAddress, text: &str) -> Result<bool, BodyMemoError> {
        self.inner.update_body_memo(address, text)
    }

    pub fn delete_body_memo(&mut self, address: BodyMemoAddress) -> Result<(), BodyMemoError> {
        self.inner.delete_body_memo(address)
    }

    /// Delete one exact directly owned header or footer declaration.
    pub fn delete_header_footer(&mut self, address: HeaderFooterAddress) -> Result<(), HeaderFooterError> {
        self.inner.delete_header_footer(address)
    }

    /// Reads the stored alignment of a supported single-paragraph header or footer.
    pub fn header_footer_alignment(&self, address: HeaderFooterAddress) -> Result<ParagraphAlignment, HeaderFooterError> {
        self.inner.header_footer_alignment(address)
    }

    /// Center one supported plain header or footer paragraph at its stored definition.
    pub fn center_header_footer(&mut self, address: HeaderFooterAddress) -> Result<bool, HeaderFooterError> {
        self.inner.center_header_footer(address)
    }

    /// Reads the inherited shape ID and alignment for a supported direct odd-page header.
    pub fn direct_odd_header_style_alignment(
        &self, address: HeaderFooterAddress, id: u8,
    ) -> Result<(u16, ParagraphAlignment), EditDocumentError> {
        self.inner.direct_odd_header_style_alignment(address, id)
    }

    /// Changes a reviewed paragraph style inherited only by a direct odd-page header.
    /// Applicability requires a same-format round trip and preserved stored geometry.
    pub fn set_direct_odd_header_style_alignment(
        &mut self, address: HeaderFooterAddress, id: u8, expected_shape: u16, alignment: ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_direct_odd_header_style_alignment(address, id, expected_shape, alignment)
    }

    /// Reads bold from the stored character shape of a supported single-run declaration.
    pub fn header_footer_bold(&self, address: HeaderFooterAddress) -> Result<bool, HeaderFooterError> {
        self.inner.header_footer_bold(address)
    }

    /// Make the exact single-line, single-run declaration bold.
    pub fn bold_header_footer(&mut self, address: HeaderFooterAddress) -> Result<bool, HeaderFooterError> {
        self.inner.bold_header_footer(address)
    }

    /// Replace a half-open UTF-8 byte range in one existing plain header or footer.
    pub fn replace_header_footer_text(
        &mut self,
        address: HeaderFooterAddress,
        bytes: Range<usize>,
        replacement: &str,
    ) -> Result<AppliedHeaderFooterEdit, HeaderFooterError> {
        self.inner.replace_header_footer_text(address, bytes, replacement, false)
    }

    /// 글자 바꾸기 while editing a 머리말/꼬리말: `text` replaces the plain story paragraph character
    /// for character (the same count, each of the same UTF-16 length), each keeping its shape, as
    /// one edit. False when nothing changes.
    pub fn replace_header_footer_characters(
        &mut self, address: HeaderFooterAddress, text: &str,
    ) -> Result<bool, HeaderFooterError> {
        self.inner.replace_header_footer_characters(address, text)
    }

    /// 글자 바꾸기 over `bytes` of a plain 머리말/꼬리말 paragraph; see
    /// [`Document::replace_header_footer_characters`].
    pub fn convert_header_footer_characters(
        &mut self, address: HeaderFooterAddress, bytes: Range<usize>, conversion: CharacterConversion,
    ) -> Result<bool, HeaderFooterError> {
        let text = self.header_footer_text(address)?;
        let (Some(before), Some(selected), Some(after)) = (text.get(..bytes.start), text.get(bytes.clone()), text.get(bytes.end..))
        else {
            return Err(HeaderFooterError::InvalidRange);
        };
        let old: Vec<char> = selected.chars().collect();
        let converted: String = before.chars().chain(convert_characters(&old, conversion)).chain(after.chars()).collect();
        self.replace_header_footer_characters(address, &converted)
    }

    /// Replaces text while retaining the exact stored character shape and one rendered line.
    pub fn replace_single_line_header_footer_text(
        &mut self, address: HeaderFooterAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<AppliedHeaderFooterEdit, HeaderFooterError> {
        self.inner.replace_header_footer_text(address, bytes, replacement, true)
    }

    /// Changes a range in one of two fully rendered direct story paragraphs.
    pub fn replace_two_paragraph_header_footer_text(
        &mut self, page: u32, address: HeaderFooterAddress, paragraph: usize, bytes: Range<usize>, replacement: &str,
    ) -> Result<AppliedHeaderFooterEdit, HeaderFooterError> {
        if self.direct_page_header_footer(page, address.kind)? != Some(address) {
            return Err(HeaderFooterError::StoryNotFound);
        }
        if self.two_paragraph_header_footer(page, address).is_none() {
            return Err(HeaderFooterError::UnsupportedContent);
        }
        self.replace_header_footer_form_text(page, address, paragraph, bytes, replacement)
    }

    /// Replaces a range in one of one to four fully rendered direct story paragraphs.
    pub fn replace_header_footer_form_text(
        &mut self, page: u32, address: HeaderFooterAddress, paragraph: usize, bytes: Range<usize>, replacement: &str,
    ) -> Result<AppliedHeaderFooterEdit, HeaderFooterError> {
        self.inner.replace_header_footer_form_text(page, address, paragraph, bytes, replacement)
    }

    pub fn read_text(&self, range: TextRange) -> Result<String, ReadDocumentError> {
        self.paragraph_text(range.paragraph)?
            .get(range.bytes)
            .map(str::to_owned)
            .ok_or(ReadDocumentError::InvalidRange)
    }

    pub fn body_paragraph_tabs(&self, paragraph: BodyParagraph) -> Result<ParagraphTabs, EditDocumentError> {
        self.inner.body_paragraph_tabs(paragraph)
    }

    pub fn set_body_paragraph_tabs(
        &mut self, paragraph: BodyParagraph, tabs: ParagraphTabs,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_tabs(paragraph, tabs)
    }

    /// Read the stored next style, if it resolves to a valid paragraph style.
    pub fn next_paragraph_style(&self, style: u8) -> Result<Option<u8>, EditDocumentError> {
        self.inner.next_paragraph_style(style)
    }

    /// Lists explicit references in plain body paragraphs and incoming next-style links.
    /// Rejects documents whose other stories or resources cannot be accounted for.
    pub fn paragraph_style_owners(&self, style: u8) -> Result<ParagraphStyleOwners, EditDocumentError> {
        self.inner.paragraph_style_owners(style)
    }

    /// Change one existing paragraph style's next-style link.
    pub fn set_next_paragraph_style(&mut self, style: u8, next: u8) -> Result<bool, EditDocumentError> {
        self.inner.set_next_paragraph_style(style, next)
    }

    pub fn body_paragraph_style(&self, paragraph: BodyParagraph) -> Result<u8, EditDocumentError> {
        self.inner.body_paragraph_style(paragraph)
    }

    /// Reads the declared style resources, independently of direct formatting.
    /// Returns the stored paragraph- and character-shape record IDs for a paragraph style.
    pub fn paragraph_style_shape_ids(&self, id: u8) -> Result<(u16, u16), EditDocumentError> {
        self.inner.paragraph_style_shape_ids(id)
    }

    /// The stored shapes of one paragraph style, for the 스타일 dialog.
    pub fn paragraph_style_details(&self, id: u8) -> Result<ParagraphStyleDetails, EditDocumentError> {
        self.inner.paragraph_style_details(id)
    }

    pub fn paragraph_style_basics(&self, id: u8) -> Result<ParagraphStyleBasics, EditDocumentError> {
        self.inner.paragraph_style_basics(id)
    }

    /// Verifies the requested fields against one existing paragraph style.
    /// The seven font names use the document's language order. Success certifies
    /// only these fields, and does not authorize importing a full definition.
    pub fn match_paragraph_style_basics(
        &self, expected: &ParagraphStyleBasics, fonts: [&str; 7],
    ) -> Result<(), EditDocumentError> {
        self.inner.match_paragraph_style_basics(expected, fonts)
    }

    pub fn paragraph_style_declarations(&self) -> Vec<(u8, String)> {
        self.inner.paragraph_style_declarations()
    }

    /// Move an existing paragraph style to a new positional ID in a plain body
    /// document. The fallback style (ID 0) is fixed.
    pub fn delete_unused_character_style(&mut self, id: u8) -> Result<(), EditDocumentError> {
        self.inner.delete_unused_character_style(id)
    }

    pub fn delete_unused_paragraph_style(&mut self, id: u8) -> Result<(), EditDocumentError> {
        self.inner.delete_unused_paragraph_style(id)
    }

    pub fn move_paragraph_style(&mut self, from: u8, to: u8) -> Result<bool, EditDocumentError> {
        self.inner.move_paragraph_style(from, to)
    }

    pub fn rename_character_style(&mut self, id: u8, name: &str) -> Result<bool, EditDocumentError> {
        self.inner.rename_character_style(id, name)
    }

    pub fn rename_paragraph_style(&mut self, id: u8, name: &str) -> Result<bool, EditDocumentError> {
        self.inner.rename_paragraph_style(id, name)
    }

    pub fn character_style_declarations(&self) -> Vec<(u8, String)> {
        self.inner.character_style_declarations()
    }

    pub fn apply_character_style(
        &mut self, range: CharacterStyleRange, style: u8,
    ) -> Result<bool, EditDocumentError> {
        self.inner.apply_character_style(range, style)
    }

    /// Reads whether a named character style owns its stored shape and which
    /// text ranges store that shape.
    pub fn character_style_link(&self, style: u8) -> Result<CharacterStyleLink, EditDocumentError> {
        self.inner.character_style_link(style)
    }

    /// Gives a character style its own copy of the shape it declares, so later
    /// applications are linked to this style alone. Text that already stores
    /// the previous shape is left as it is.
    pub fn dedicate_character_style_shape(
        &mut self, style: u8, definition: [u8; 32],
    ) -> Result<u16, EditDocumentError> {
        self.inner.dedicate_character_style_shape(style, definition)
    }

    /// Separates a character style that shares its shape with other styles:
    /// the style gets its own copy and the `picked` ranges, indexes into the
    /// `listed` linked ranges read with `definition`, move to it in one edit.
    /// Master page ranges cannot be picked. Nothing picked is a plain
    /// dedication.
    pub fn separate_character_style_ranges(
        &mut self, style: u8, definition: [u8; 32], listed: usize, picked: &[usize],
    ) -> Result<u16, EditDocumentError> {
        self.inner.separate_character_style_ranges(style, definition, listed, picked)
    }

    /// Separates a character style from numbering heads and bullets that draw
    /// with its shape: all of the style's text moves to its own copy in one
    /// edit, and the numbering and bullet definitions keep the previous shape.
    pub fn separate_character_style_from_resources(
        &mut self, style: u8, definition: [u8; 32],
    ) -> Result<u16, EditDocumentError> {
        self.inner.separate_character_style_from_resources(style, definition)
    }

    /// Changes an owned character style definition and moves its linked text
    /// to the new definition in one edit. Shared or externally referenced
    /// definitions and a stale `definition` identity are refused unchanged.
    pub fn set_character_style_definition(
        &mut self, style: u8, definition: [u8; 32], change: CharacterStyleDefinitionChange,
    ) -> Result<CharacterStyleDefinitionEdit, EditDocumentError> {
        self.inner.set_character_style_definition(style, definition, change)
    }

    /// Serializes a mutually linked pair of supported plain paragraph styles as portable v1 JSON.
    pub fn export_portable_paragraph_pair(&self, id: u8) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.export_portable_paragraph_styles(&[id], true, None)
    }

    /// Appends two mutually linked styles in one edit using existing exact resource bindings.
    pub fn import_portable_paragraph_pair(
        &mut self, styles: &[PortableParagraphStyleDefinition; 2],
    ) -> Result<[u8; 2], EditDocumentError> {
        self.inner.import_portable_paragraph_styles(&[(&styles[0], 1), (&styles[1], 0)], None)?
            .try_into().map_err(|_| EditDocumentError::EditFailed)
    }

    /// Serializes the selected style and every paragraph style reachable through its next link.
    pub fn export_portable_paragraph_styles(&self, id: u8) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.export_portable_paragraph_styles(&[id], false, None)
    }

    pub fn export_portable_paragraph_style_roots(&self, roots: &[u8]) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.export_portable_paragraph_styles(roots, false, None)
    }

    pub fn export_portable_paragraph_styles_from_saved_format(
        &self, roots: &[u8], pair_only: bool, saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.export_portable_paragraph_styles(roots, pair_only, saved_format)
    }

    /// Appends all styles and their package-local links in one verified edit.
    pub fn import_portable_paragraph_styles(
        &mut self, styles: &[PortableParagraphStyleEntry],
    ) -> Result<Vec<u8>, EditDocumentError> {
        if !(1..=64).contains(&styles.len()) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let entries: Vec<_> = styles.iter().map(|entry| (&entry.definition, entry.next_package_index)).collect();
        self.inner.import_portable_paragraph_styles(&entries, None)
    }

    pub fn export_portable_styles(&self, id: u8) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.export_portable_styles(id, None)
    }

    pub fn export_portable_styles_from_saved_format(
        &self, id: u8, saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.export_portable_styles(id, saved_format)
    }

    pub fn import_portable_styles(&mut self, package: &PortableStylePackage) -> Result<Vec<u8>, EditDocumentError> {
        self.import_portable_styles_with_validation_format(package, None)
    }

    /// N013: imports a portable package into a document created in memory and
    /// never opened from a file, as one edit. The package is proved on an HWP and
    /// an HWPX copy of this revision, which must append the same style records
    /// and nothing else; the live document then appends them and both of its
    /// saves must read them back. Refusals print the step and the engine error.
    pub fn import_portable_styles_before_first_save(
        &mut self, package: &PortableStylePackage,
    ) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.import_portable_styles_in_memory(package)
    }

    /// Uses the saved file's format for preflight when the live document was created in memory.
    pub fn import_portable_styles_with_validation_format(
        &mut self, package: &PortableStylePackage, saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        match package {
            PortableStylePackage::Paragraphs(styles) => {
                if !(1..=64).contains(&styles.len()) {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                let entries: Vec<_> = styles.iter().map(|entry| (&entry.definition, entry.next_package_index)).collect();
                self.inner.import_portable_paragraph_styles(&entries, saved_format)
            }
            PortableStylePackage::Character(style) =>
                self.inner.import_portable_character_style(style, saved_format).map(|id| vec![id]),
        }
    }

    pub fn create_body_character_style(&mut self, range: TextRange, name: &str) -> Result<u8, EditDocumentError> {
        self.inner.create_body_character_style(range, name)
    }

    pub fn create_paragraph_style(&mut self, source: u8, name: &str) -> Result<u8, EditDocumentError> {
        self.inner.create_paragraph_style(source, name)
    }

    pub fn import_paragraph_style(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_paragraph_style(&source.inner, style, name)
    }

    pub fn import_character_style(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_character_style(&source.inner, style, name)
    }

    /// Imports a paragraph style and appends the basic line border, tab,
    /// numbering, bullet and shape records it references when the target has
    /// no equal record. Fonts must already be declared in the target.
    pub fn import_paragraph_style_with_resources(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_paragraph_style_with_resources(&source.inner, style, name)
    }

    /// Imports a character style and appends its character shape or basic
    /// line border when the target has no equal record.
    pub fn import_character_style_with_resources(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_character_style_with_resources(&source.inner, style, name)
    }

    /// Creates a character style from a uniformly formatted body selection on
    /// a character-shape record of its own. With `link_selection` the
    /// selection is moved to that record in the same edit.
    pub fn create_owned_body_character_style(
        &mut self, range: TextRange, name: &str, link_selection: bool,
    ) -> Result<u8, EditDocumentError> {
        self.inner.create_owned_body_character_style(range, name, link_selection)
    }

    /// Imports a character style from another document onto a record of its own.
    pub fn import_owned_character_style(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_owned_character_style(&source.inner, style, name)
    }

    /// Imports a portable v1 package like `import_portable_styles_with_validation_format`.
    /// When no existing shapes match, builds the paragraph shape, character
    /// shape, tab definition and basic border from the package values and
    /// requires their portable projection to equal the package. Fonts must be
    /// declared in the target; outline-linked styles keep the strict rules.
    pub fn import_portable_styles_constructing(
        &mut self, package: &PortableStylePackage, saved_format: Option<DocumentFormat>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.import_portable_styles_constructing(package, saved_format)
    }

    /// Imports an outline paragraph style and, when the two section outline
    /// definitions differ, moves the source definition into this document's
    /// single section. Refused while any paragraph here uses an outline shape,
    /// because those paragraphs would be renumbered.
    pub fn import_outline_paragraph_style_with_definition(
        &mut self, source: &Self, style: u8, name: &str,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_outline_paragraph_style_with_definition(&source.inner, style, name)
    }

    /// Like `import_outline_paragraph_style_with_definition` for documents
    /// with several sections: the outline definition of the source section
    /// moves into the chosen target section. Refused while any paragraph of
    /// that target section uses an outline shape; other sections keep theirs.
    pub fn import_outline_paragraph_style_into_section(
        &mut self, source: &Self, source_section: usize, style: u8, name: &str, target_section: usize,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_outline_paragraph_style_into_section(&source.inner, source_section, style, name, target_section)
    }

    /// Imports a portable v1 character style onto a record of its own.
    pub fn import_owned_portable_character_style(
        &mut self, style: &PortableParagraphStyleDefinition, saved_format: Option<DocumentFormat>,
    ) -> Result<u8, EditDocumentError> {
        self.inner.import_owned_portable_character_style(style, saved_format)
    }

    pub fn set_body_paragraph_style(
        &mut self, paragraph: BodyParagraph, style: u8,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_style(paragraph, style)
    }

    pub fn check_body_format_source(&self, source: TextPosition) -> Result<(), EditDocumentError> {
        self.inner.check_body_format_source(source)
    }

    pub fn copy_body_format(&mut self, source: TextPosition, start: TextPosition, end: TextPosition) -> Result<bool, EditDocumentError> {
        self.inner.copy_body_format(source, start, end)
    }

    /// 모양 복사 limited to the 글자 모양 (`characters`), the 문단 모양 (`paragraphs`) or both.
    pub fn copy_body_format_parts(
        &mut self, source: TextPosition, start: TextPosition, end: TextPosition, characters: bool, paragraphs: bool,
    ) -> Result<bool, EditDocumentError> {
        self.inner.copy_body_format_parts(source, start, end, characters, paragraphs)
    }

    /// 복사한 모양 붙이기 on a cell block (F5→Alt+C): the shapes copied at a body `source` go
    /// onto every listed cell paragraph, as one edit.
    pub fn copy_body_format_to_cells(
        &mut self, source: TextPosition, cells: &[CellParagraph], characters: bool, paragraphs: bool,
    ) -> Result<bool, EditDocumentError> {
        self.inner.copy_body_format_to_cells(source, cells, characters, paragraphs)
    }

    /// 캡션 넣기: a one-paragraph caption reading `text` under a body table that has none. An
    /// empty `text` reads as Hangul's default, "표" and the table's number among captioned tables.
    pub fn create_table_caption(&mut self, table: TableAddress, text: &str) -> Result<(), EditDocumentError> {
        self.inner.create_table_caption(table, text)
    }

    /// Where an object's caption stands; `None` without one.
    pub fn caption_place(&self, object: BodyObjectAddress) -> Result<Option<CaptionPlace>, EditDocumentError> {
        self.inner.caption_place(object)
    }

    /// The caption's paragraphs with their automatic numbers in them.
    pub fn caption_lines(&self, object: BodyObjectAddress) -> Result<Vec<String>, EditDocumentError> {
        self.inner.caption_lines(object)
    }

    /// Makes, moves, numbers, rewrites or takes away an object's caption; false when nothing changed.
    pub fn edit_caption(&mut self, object: BodyObjectAddress, edit: &CaptionEdit) -> Result<bool, EditDocumentError> {
        self.inner.edit_caption(object, edit)
    }

    /// 캡션 넣기 on a body table, picture, equation or drawn shape that has no caption: one
    /// paragraph under it in the 캡션 style. An empty `text` reads as Hangul's default, 표, 그림
    /// or 수식 by the object's 번호 종류 and its number among captions of that kind.
    pub fn create_object_caption(&mut self, object: BodyObjectAddress, text: &str) -> Result<(), EditDocumentError> {
        self.inner.create_object_caption(object, text)
    }

    pub fn body_paragraph_alignment(&self, paragraph: BodyParagraph) -> Result<ParagraphAlignment, EditDocumentError> {
        self.inner.body_paragraph_alignment(paragraph)
    }

    pub fn body_paragraph_geometry(&self, paragraph: BodyParagraph) -> Result<ParagraphGeometry, EditDocumentError> {
        self.inner.body_paragraph_geometry(paragraph)
    }

    /// Reads percentage line spacing for a target eligible for the single-paragraph edit.
    pub fn body_percent_line_spacing(&self, paragraph: BodyParagraph) -> Result<i32, EditDocumentError> {
        self.inner.body_percent_line_spacing(paragraph)
    }

    pub fn paragraph_numbering_definition_count(&self) -> u16 {
        self.inner.paragraph_numbering_definition_count()
    }

    /// Get the stored definition ID of a basic character bullet in one body paragraph.
    pub fn body_paragraph_bullet(&self, paragraph: BodyParagraph) -> Result<Option<u16>, EditDocumentError> {
        self.inner.body_paragraph_bullet(paragraph)
    }

    pub fn new_basic_bullet_characters(&self, paragraph: BodyParagraph) -> Result<Vec<char>, EditDocumentError> {
        self.inner.new_basic_bullet_characters(paragraph)
    }

    pub fn create_basic_bullet(&mut self, paragraph: BodyParagraph, character: char) -> Result<u16, EditDocumentError> {
        self.inner.create_basic_bullet(paragraph, character)
    }

    pub fn paragraph_bullet_declarations(&self) -> Vec<(u16, char)> {
        self.inner.paragraph_bullet_declarations()
    }

    /// Each paragraph numbering definition (1-based id) with its first three levels written out,
    /// such as "1. 가. 1)", for the 글머리표 및 문단 번호 grid.
    pub fn paragraph_numbering_previews(&self) -> Vec<(u16, String)> {
        self.inner.paragraph_numbering_previews()
    }

    /// Apply a stored character bullet to an unlisted or character-bulleted body paragraph.
    /// Pass `None` to clear the bullet.
    pub fn set_body_paragraph_bullet(
        &mut self, paragraph: BodyParagraph, definition: Option<u16>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_bullet(paragraph, definition)
    }

    pub fn body_paragraph_numbering(&self, paragraph: BodyParagraph) -> Result<Option<ParagraphNumbering>, EditDocumentError> {
        self.inner.body_paragraph_numbering(paragraph)
    }

    pub fn body_paragraph_solid_background(&self, paragraph: BodyParagraph) -> Result<Option<[u8; 3]>, EditDocumentError> {
        self.inner.body_paragraph_solid_background(paragraph)
    }

    pub fn body_paragraph_solid_border(&self, paragraph: BodyParagraph) -> Result<Option<[u8; 3]>, EditDocumentError> {
        self.inner.body_paragraph_solid_border(paragraph)
    }

    pub fn set_body_paragraph_solid_border(
        &mut self, paragraph: BodyParagraph, color: [u8; 3],
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_solid_border(paragraph, color)
    }

    /// A body paragraph's 테두리/배경: each side's line, 면 색, 무늬, 간격 and the two flags.
    pub fn body_paragraph_frame(&self, paragraph: BodyParagraph) -> Result<ParagraphFrame, EditDocumentError> {
        self.inner.body_paragraph_frame(paragraph)
    }

    /// Gives a body paragraph this 테두리/배경, as one edit.
    pub fn set_body_paragraph_frame(
        &mut self, paragraph: BodyParagraph, frame: ParagraphFrame,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_frame(paragraph, frame)
    }

    pub fn set_body_paragraph_solid_background(
        &mut self, paragraph: BodyParagraph, color: [u8; 3],
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_solid_background(paragraph, color)
    }

    /// Removes a body paragraph's solid background; its border is kept.
    pub fn clear_body_paragraph_solid_background(&mut self, paragraph: BodyParagraph) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.clear_body_paragraph_solid_background(paragraph)
    }

    /// Removes a body paragraph's border on all four sides; its background is kept.
    pub fn clear_body_paragraph_solid_border(&mut self, paragraph: BodyParagraph) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.clear_body_paragraph_solid_border(paragraph)
    }

    pub fn create_basic_numbering(
        &mut self, paragraph: BodyParagraph, numbering: BasicNumbering,
    ) -> Result<u16, EditDocumentError> {
        self.inner.create_basic_numbering(paragraph, numbering)
    }

    /// 문단 번호 적용 with nothing to continue: appends 한글 2024's own new numbering (1. 가. 1) 가)
    /// (1) (가) ① ㉮, 10 levels) and gives it to the paragraph at `level`.
    pub fn create_default_numbering(&mut self, paragraph: BodyParagraph, level: u8) -> Result<u16, EditDocumentError> {
        self.inner.create_default_numbering(paragraph, level)
    }

    /// 문단 번호 새 번호로 시작: appends a copy of numbering `source` that starts again and gives it
    /// to the paragraph at `level`. The paragraph must have no list.
    pub fn restart_numbering(
        &mut self, paragraph: BodyParagraph, source: u16, level: u8,
    ) -> Result<u16, EditDocumentError> {
        self.inner.restart_numbering(paragraph, source, level)
    }

    pub fn cloneable_basic_numberings(&self) -> Result<Vec<u16>, EditDocumentError> {
        self.inner.cloneable_basic_numberings()
    }

    pub fn clone_basic_numbering(
        &mut self, paragraph: BodyParagraph, source: u16, level: u8,
    ) -> Result<u16, EditDocumentError> {
        self.inner.clone_basic_numbering(paragraph, source, level)
    }

    pub fn basic_numbering_is_supported(&self, paragraph: BodyParagraph) -> bool {
        self.inner.basic_numbering_source(paragraph).is_ok()
    }

    pub fn body_paragraph_outline(&self, paragraph: BodyParagraph) -> Result<ParagraphOutline, EditDocumentError> {
        self.inner.body_paragraph_outline(paragraph)
    }

    pub fn export_body_outline_binding(&self, paragraph: BodyParagraph) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.export_body_outline_binding(paragraph)
    }

    pub fn checked_body_outline_binding_level(
        &self, paragraph: BodyParagraph, bytes: &[u8],
    ) -> Result<u8, EditDocumentError> {
        self.inner.checked_body_outline_binding_level(paragraph, bytes)
    }

    pub fn set_body_paragraph_outline(
        &mut self, paragraph: BodyParagraph, level: Option<u8>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_outline(paragraph, level)
    }

    pub fn set_body_paragraph_numbering(
        &mut self, paragraph: BodyParagraph, numbering: Option<ParagraphNumbering>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_numbering(paragraph, numbering)
    }

    pub fn set_body_paragraph_geometry(
        &mut self, paragraph: BodyParagraph, geometry: ParagraphGeometry,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_geometry(paragraph, geometry)
    }

    /// Updates percentage spacing for one plain paragraph in a single-page, single-column document.
    pub fn set_body_percent_line_spacing(
        &mut self, paragraph: BodyParagraph, percent: i32,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_percent_line_spacing(paragraph, percent)
    }

    /// Reads a body paragraph's 줄 나눔 기준 (문단 모양's line-breaking settings).
    pub fn body_paragraph_breaking(&self, paragraph: BodyParagraph) -> Result<ParagraphBreaking, EditDocumentError> {
        self.inner.body_paragraph_breaking(paragraph)
    }

    /// Changes a body paragraph's 줄 나눔 기준 and reflows that paragraph.
    pub fn set_body_paragraph_breaking(
        &mut self, paragraph: BodyParagraph, breaking: ParagraphBreaking,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_breaking(paragraph, breaking)
    }

    /// Whether a body paragraph is written from right to left.
    pub fn body_paragraph_rtl(&self, paragraph: BodyParagraph) -> Result<bool, EditDocumentError> {
        self.inner.body_paragraph_rtl(paragraph)
    }

    /// Makes a body paragraph run from right to left, or takes that away again.
    pub fn set_body_paragraph_rtl(&mut self, paragraph: BodyParagraph, rtl: bool) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_rtl(paragraph, rtl)
    }

    /// Reads a body paragraph's 문단 모양 확장 settings.
    pub fn body_paragraph_options(&self, paragraph: BodyParagraph) -> Result<ParagraphOptions, EditDocumentError> {
        self.inner.body_paragraph_options(paragraph)
    }

    /// Changes a body paragraph's 문단 모양 확장 settings; the kind and level must stay as read.
    pub fn set_body_paragraph_options(
        &mut self, paragraph: BodyParagraph, options: ParagraphOptions,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_options(paragraph, options)
    }

    pub fn set_body_paragraph_alignment(
        &mut self, paragraph: BodyParagraph, alignment: ParagraphAlignment,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_paragraph_alignment(paragraph, alignment)
    }

    /// Read the inherited alignment and shape ID of a stored paragraph style.
    pub fn plain_body_style_alignment(
        &self, id: u8,
    ) -> Result<(u16, ParagraphAlignment), EditDocumentError> {
        self.inner.plain_body_style_alignment(id)
    }

    /// Change one existing plain-body style's inherited paragraph alignment.
    pub fn set_plain_body_style_alignment(
        &mut self, id: u8, expected_shape: u16, alignment: ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_plain_body_style_alignment(id, expected_shape, alignment)
    }

    /// List top-level tables hosted directly by this paragraph.
    /// Body control codes (section definitions, tables, fields and so on) with Hangul's names.
    pub fn control_marks(&self) -> Vec<(TextPosition, &'static str)> {
        self.inner.control_marks()
    }

    /// Every paragraph a block reaches, in text order, as Hangul 2024's 한글로 바꾸기 visits
    /// them: each paragraph's covered text, then the cells (nested ones too), text boxes,
    /// 머리말/꼬리말 and 각주/미주 whose controls the block holds, whole (measured 12-16).
    pub fn conversion_paragraphs(&self, scope: &ConversionScope) -> Result<Vec<ConversionParagraph>, EditDocumentError> {
        self.inner.conversion_paragraphs(scope)
    }

    /// The character shape where `target` starts, in any story.
    pub fn character_look(&self, target: &FormatTarget) -> Result<CharacterLook, EditDocumentError> {
        self.inner.character_look(target)
    }

    /// The paragraph shape where `target` starts, in any story.
    pub fn paragraph_look(&self, target: &FormatTarget) -> Result<ParagraphLook, EditDocumentError> {
        self.inner.paragraph_look(target)
    }

    /// Every paragraph `target` reaches, with the bytes taken.
    pub fn format_places(&self, target: &FormatTarget) -> Result<Vec<(ConversionPlace, Range<usize>)>, EditDocumentError> {
        self.inner.format_places(target)
    }

    /// Changes the character and paragraph settings of everything `target` reaches, as one edit;
    /// false when nothing was left to change.
    pub fn change_format(
        &mut self, target: &FormatTarget, characters: &CharacterChange, paragraphs: &ParagraphChange,
    ) -> Result<bool, EditDocumentError> {
        self.inner.change_format(target, characters, paragraphs)
    }

    /// Every run of highlighted text in the body and in the cells of body tables, in text order.
    pub fn highlighted_runs(&self) -> Vec<(DocumentSourceLocation, Range<usize>)> {
        self.inner.highlighted_runs()
    }

    /// 탭 넣기 (`add`) or 탭 빼기 at the start of every paragraph of `places`, as one edit.
    pub fn tab_paragraphs(&mut self, places: &[ConversionPlace], add: bool) -> Result<bool, EditDocumentError> {
        self.inner.tab_paragraphs(places, add)
    }

    /// Adds a new numbering or bullet and puts it on every paragraph `target` reaches, as one edit.
    pub fn give_new_list(&mut self, target: &FormatTarget, list: &NewList) -> Result<bool, EditDocumentError> {
        self.inner.give_new_list(target, list)
    }

    /// 스타일마당: puts a set of paragraph styles over the document's, as one edit.
    pub fn apply_style_set(&mut self, entries: &[StyleSetEntry]) -> Result<bool, EditDocumentError> {
        self.inner.apply_style_set(entries)
    }

    /// The seven first levels of numbering `id` (1-based).
    pub fn numbering_spec(&self, id: u16) -> Option<NumberingSpec> {
        self.inner.numbering_spec(id)
    }

    /// The document's picture bullets: each one's number (1-based) and the stored picture.
    pub fn picture_bullets(&self) -> Vec<(u16, Vec<u8>)> {
        self.inner.picture_bullets()
    }

    /// Puts a picture, shape, form object or field in a paragraph outside the body (a table's
    /// cell, a text box, a 머리말/꼬리말 or a note), as one edit; returns the byte after it.
    pub fn insert_in_story(&mut self, place: &ConversionPlace, byte: usize, object: StoryObject<'_>) -> Result<usize, EditDocumentError> {
        self.inner.insert_in_story(place, byte, object)
    }

    /// Each cell's (row, column, [left, right, top, bottom] has a border line) of a body table.
    pub fn table_cell_edges(&self, table: TableAddress) -> Option<Vec<(u16, u16, [bool; 4])>> {
        self.inner.table_cell_edges(table)
    }

    /// Each cell's (row, column, [left, right, top, bottom]) lines of a body table: kind (0 none,
    /// 1 실선, 2 파선, 3 점선, … 8 이중선 …), width in hundredths of a millimetre, colour.
    pub fn table_cell_lines(&self, table: TableAddress) -> Option<Vec<(u16, u16, [(u8, u16, [u8; 3]); 4])>> {
        self.inner.table_cell_lines(table)
    }

    /// The colour of a body table's cell lines, when it is not black.
    pub fn table_line_color(&self, table: TableAddress) -> Option<[u8; 3]> {
        self.inner.table_line_color(table)
    }

    pub fn tables_in_paragraph(
        &self,
        anchor: BodyParagraph,
    ) -> Result<Vec<TableAddress>, ReadDocumentError> {
        self.inner.tables_in_paragraph(anchor)
    }

    /// Find tables directly inside the identified cell paragraph.
    pub fn nested_tables_in_cell(&self, parent: CellParagraph) -> Result<Vec<NestedTableAddress>, TableStructureError> {
        self.inner.nested_tables_in_cell(parent)
    }

    /// 표 안에 표 만들기 (Ctrl+N,T in a cell): a `rows` × `columns` table in the cell paragraph of
    /// `at`, which Hangul splits at the caret. Returns where the new table is.
    pub fn insert_table_in_cell(
        &mut self, at: CellTextPosition, rows: u16, columns: u16,
    ) -> Result<NestedTableAddress, EditDocumentError> {
        self.inner.insert_table_in_cell(at, rows, columns)
    }

    /// Check whether the nested table model supports the requested span change.
    pub fn can_edit_nested_table_span(
        &self, table: NestedTableAddress, row: u16, column: u16, last_column: Option<u16>,
    ) -> bool {
        self.inner.can_edit_nested_table_span(table, row, column, last_column)
    }

    /// Merge adjacent columns of a single row of a nested table.
    pub fn merge_nested_table_cells(
        &mut self, table: NestedTableAddress, row: u16, column: u16, last_column: u16,
    ) -> Result<(), TableStructureError> {
        self.inner.edit_nested_table_span(table, row, column, Some(last_column))
    }

    /// Split a horizontally merged nested cell with witnessed track widths.
    pub fn split_nested_table_cell(
        &mut self, table: NestedTableAddress, row: u16, column: u16,
    ) -> Result<(), TableStructureError> {
        self.inner.edit_nested_table_span(table, row, column, None)
    }

    /// Read the expression, number format and stored display of one direct formula field.
    pub fn stored_formula_parts(&self, source: CellParagraph) -> Option<(&str, &str, &str)> {
        self.inner.stored_formula_parts(source)
    }

    /// Read the expression of a supported stored SUM field.
    pub fn stored_table_formula(&self, source: CellParagraph) -> Option<&str> {
        self.inner.stored_table_formula(source)
    }

    pub fn preview_stored_sum_refresh(&self, source: CellParagraph) -> Option<StoredSumRefresh> {
        self.inner.preview_stored_sum_refresh(source)
    }

    pub fn preview_stored_direct_formula_refresh(&self, source: CellParagraph) -> Option<StoredSumRefresh> {
        self.inner.preview_stored_direct_formula_refresh(source)
    }

    pub fn preview_stored_direct_formula_edit(
        &self, source: CellParagraph, expression: &str, format: &str,
    ) -> Option<StoredSumRefresh> {
        self.inner.preview_stored_direct_formula_edit(source, expression, format)
    }

    pub fn apply_stored_sum_refresh(&mut self, source: CellParagraph, approved: &StoredSumRefresh)
        -> Result<bool, EditDocumentError>
    {
        self.inner.apply_stored_sum_refresh(source, approved)
    }

    /// Resolve the A1 references for every destination without writing fields.
    pub fn preview_table_formulas(
        &self, first: CellParagraph, through: (u16, u16), template: &str,
    ) -> Result<Vec<String>, TableCalculationError> {
        self.inner.preview_table_formulas(first, through, template)
    }

    /// 블록 합계·평균·곱 into a cell holding text: a calculation field for `formula` (such as
    /// `=SUM(LEFT)`) showing `value` at `at`, keeping the cell's text.
    pub fn insert_table_formula_at(&mut self, at: CellTextPosition, formula: &str, value: &str, format: TableNumberFormat) -> Result<(), EditDocumentError> {
        self.inner.insert_table_formula_at(at, formula, value, format)
    }

    /// The 계산식 of a cell paragraph: its one calculation field, filling the cell or among its
    /// text, as Hangul's 계산식 window shows it for 고치기.
    pub fn cell_formula(&self, at: CellParagraph) -> Option<CellFormula> {
        self.inner.cell_formula(at)
    }

    /// 계산식's 설정 (Hangul 2024's 표 > 계산식 and 고치기): the cell's own calculation field takes
    /// `formula` and the stored `format` (one of [`FORMULA_FORMATS`], `,` after it for 세 자리마다
    /// 쉼표), or a new field goes in at the caret of a cell without one, keeping its text. The value
    /// is calculated as one edit. Returns what the field stores.
    pub fn set_cell_formula(&mut self, at: CellTextPosition, formula: &str, format: &str) -> Result<CellFormula, EditDocumentError> {
        self.inner.set_cell_formula(at, formula, format)
    }

    /// After the text of `input` changed: every calculation field of its table that reads it,
    /// whole-cell or among a cell's text, shows its new value, as Hangul recalculates them.
    /// Returns whether any field changed.
    pub fn refresh_formulas_reading(&mut self, input: CellParagraph) -> Result<bool, EditDocumentError> {
        self.inner.refresh_formulas_reading(input)
    }

    /// Fill a row or column with native stored formulas. Dollar markers in the
    /// template fix the corresponding axes while resolving each A1 expression.
    pub fn fill_table_formulas(
        &mut self, first: CellParagraph, through: (u16, u16), template: &str, format: TableNumberFormat,
    ) -> Result<usize, TableCalculationError> {
        self.inner.fill_table_formulas(first, through, template, format)
    }

    /// Preview ordinary cell values calculated from a shifted A1 template.
    pub fn preview_table_formula_values(
        &self, first: CellParagraph, through: (u16, u16), template: &str, format: TableNumberFormat,
    ) -> Result<Vec<String>, TableCalculationError> {
        self.inner.preview_table_formula_values(first, through, template, format)
    }

    /// Atomically apply the approved plain numbers to the selected simple table.
    pub fn fill_table_formula_values(
        &mut self, first: CellParagraph, through: (u16, u16), template: &str, format: TableNumberFormat,
        approved: &[String],
    ) -> Result<usize, TableCalculationError> {
        self.inner.fill_table_formula_values(first, through, template, format, approved)
    }

    /// Preview the destination values inferred from two signed integer seeds per line.
    pub fn preview_table_integers(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, EditDocumentError> {
        self.inner.preview_table_integers(first, through)
    }

    /// Fill one row or column in selection order, or fill each row of a flat grid from its left two cells.
    /// Return the number of changed cells.
    pub fn fill_table_integers(
        &mut self, first: CellParagraph, through: (u16, u16),
    ) -> Result<usize, EditDocumentError> {
        self.inner.fill_table_integers(first, through)
    }

    /// Read the values a fill of a nested table would write. `first` addresses the selection's
    /// first cell by its full path, and `through` is the opposite cell in the same nested table.
    pub fn preview_nested_table_fill(
        &self, first: &NestedCellAddress, through: (u16, u16), fill: NestedTableFill,
    ) -> Result<Vec<String>, TableDateFillError> {
        self.inner.preview_nested_table_fill(first, through, fill)
    }

    /// Fill one line or rectangle of a nested table in one transaction.
    /// Returns the number of cells whose text changed.
    pub fn fill_nested_table(
        &mut self, first: &NestedCellAddress, through: (u16, u16), fill: NestedTableFill,
    ) -> Result<usize, TableDateFillError> {
        self.inner.fill_nested_table(first, through, fill)
    }

    /// Read the fixed values a copy fill would write, without changing the document.
    pub fn preview_table_copies(
        &self, first: CellParagraph, through: (u16, u16),
    ) -> Result<Vec<String>, EditDocumentError> {
        self.inner.preview_table_copies(first, through)
    }

    /// Copy the first cell along one row or column, or each row's left cell across a rectangle,
    /// in one transaction. Returns the number of cells whose text changed.
    pub fn fill_table_copies(
        &mut self, first: CellParagraph, through: (u16, u16),
    ) -> Result<usize, EditDocumentError> {
        self.inner.fill_table_copies(first, through)
    }

    /// Hangul 2024's 자릿점 넣기 or 자릿점 빼기 on the cells that meet rows `rows` and columns
    /// `columns` (inclusive) of a top-level table, in one transaction. Returns the number of cells
    /// whose text changed.
    pub fn change_table_thousands_separators(
        &mut self, table: TableAddress, rows: (u16, u16), columns: (u16, u16), change: ThousandsSeparators,
    ) -> Result<usize, EditDocumentError> {
        self.inner.change_table_thousands_separators(table, rows, columns, change)
    }

    /// Read the proposed dates without changing the document.
    pub fn preview_table_dates(
        &self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, TableDateFillError> {
        self.inner.preview_table_dates(seed, through, step)
    }

    /// Fill consecutive cells on one axis after a YYYY-MM-DD, YYYY.MM.DD or YYYY년 MM월 DD일 seed.
    /// A Korean seed may end with a verified single-character weekday, for example 2024년 02월 29일 (목).
    /// Month and year steps clamp to the last day of each destination month.
    /// Returns the number of cells whose text changed.
    pub fn fill_table_dates(
        &mut self, seed: CellParagraph, through: (u16, u16), step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        self.inner.fill_table_dates(seed, through, step)
    }

    /// Preview a 2×2 body-table block, filling right from each row's own left seed.
    /// Returns the upper and lower destination values in that order.
    pub fn preview_table_dates_two_rows(
        &self, top_left: CellParagraph, step: TableDateStep,
    ) -> Result<[String; 2], TableDateFillError> {
        self.inner.preview_table_dates_two_rows(top_left, step)
    }

    /// Apply both right-hand destinations of a 2×2 block in one transaction.
    pub fn fill_table_dates_two_rows(
        &mut self, top_left: CellParagraph, step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        self.inner.fill_table_dates_two_rows(top_left, step)
    }

    /// Preview each row's dates from its leftmost cell, in row order.
    pub fn preview_table_date_grid(
        &self, top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep,
    ) -> Result<Vec<String>, TableDateFillError> {
        self.inner.preview_table_date_grid(top_left, bottom_right, step)
    }

    /// Fill every row in a rectangular date selection in one transaction.
    pub fn fill_table_date_grid(
        &mut self, top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep,
    ) -> Result<usize, TableDateFillError> {
        self.inner.fill_table_date_grid(top_left, bottom_right, step)
    }

    /// Read the formatted calculation result without changing the destination.
    pub fn preview_table_calculation(
        &self, target: CellParagraph, formula: &str, format: TableNumberFormat,
    ) -> Result<String, TableCalculationError> {
        self.inner.preview_table_calculation(target, formula, format)
    }

    /// Evaluate a formula at the cell's logical location and write the formatted result as text.
    pub fn calculate_table_cell(
        &mut self, target: CellParagraph, formula: &str, format: TableNumberFormat,
    ) -> Result<String, TableCalculationError> {
        self.inner.calculate_table_cell(target, formula, format)
    }

    pub fn table_outer_margin(&self, table: TableAddress) -> Result<[i16; 4], EditDocumentError> {
        self.inner.table_outer_margin(table)
    }

    pub fn set_table_outer_margin(&mut self, table: TableAddress, padding: [i16; 4]) -> Result<(), EditDocumentError> {
        self.inner.set_table_outer_margin(table, padding)
    }

    pub fn table_default_padding(&self, table: TableAddress) -> Result<[i16; 4], EditDocumentError> {
        self.inner.table_default_padding(table)
    }

    pub fn set_table_default_padding(&mut self, table: TableAddress, padding: [i16; 4]) -> Result<(), EditDocumentError> {
        self.inner.set_table_default_padding(table, padding)
    }

    pub fn table_cell_padding(&self, table: TableAddress, cell: (u16, u16)) -> Result<CellPadding, EditDocumentError> {
        self.inner.table_cell_padding(table, cell)
    }

    pub fn set_table_cell_padding(&mut self, table: TableAddress, cell: (u16, u16), padding: Option<[i16; 4]>)
        -> Result<(), EditDocumentError>
    {
        self.inner.set_table_cell_padding(table, cell, padding)
    }

    pub fn table_cell_size(
        &self, table: TableAddress, cell: (u16, u16),
    ) -> Result<(PageLength, PageLength), EditDocumentError> {
        self.inner.table_cell_size(table, cell)
    }

    pub fn equal_rows_pending(&self, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<bool, EditDocumentError> {
        self.inner.equal_rows_pending(table, columns, rows.0, rows.1)
    }

    pub fn equalize_rows(&mut self, table: TableAddress, columns: u16, rows: (u16, u16)) -> Result<(), EditDocumentError> {
        self.inner.equalize_rows(table, columns, rows.0, rows.1)
    }

    pub fn equal_columns_pending(&self, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<bool, EditDocumentError> {
        self.inner.equal_columns_pending(table, rows, columns.0, columns.1)
    }

    pub fn equalize_columns(&mut self, table: TableAddress, rows: u16, columns: (u16, u16)) -> Result<(), EditDocumentError> {
        self.inner.equalize_columns(table, rows, columns.0, columns.1)
    }

    pub fn set_table_cell_size(
        &mut self, table: TableAddress, cell: (u16, u16), size: (PageLength, PageLength),
    ) -> Result<(), EditDocumentError> {
        self.inner.set_table_cell_size(table, cell, size)
    }

    pub fn table_pagination(&self, table: TableAddress) -> Result<TablePagination, TableStructureError> {
        self.inner.table_pagination(table)
    }

    /// Verify physical title fragments without changing the editable cell projection.
    pub fn verify_table_title_layout(&self, table: TableAddress, origin_page: u32) -> Result<(), TableStructureError> {
        self.inner.verify_table_title_layout(table, origin_page)
    }

    /// Set the page-break policy and leading heading rows of a flat table.
    pub fn set_table_pagination(
        &mut self, table: TableAddress, options: TablePagination,
    ) -> Result<(), TableStructureError> {
        self.inner.set_table_pagination(table, options)
    }

    /// Change only the page-break policy of a flat table, keeping its current heading rows and repeat setting.
    pub fn set_table_page_break(
        &mut self, table: TableAddress, page_break: TablePageBreak,
    ) -> Result<(), TableStructureError> {
        let current = self.table_pagination(table)?;
        self.set_table_pagination(table, TablePagination { page_break, ..current })
    }

    /// Merge the inclusive rectangle of a flat table that fits on one page.
    pub fn merge_table_cells(
        &mut self, table: TableAddress, start: (u16, u16), end: (u16, u16),
    ) -> Result<(), TableStructureError> {
        self.inner.edit_table_span(table, start, Some(end))
    }

    /// Reads an editable paragraph of a first-level horizontal merged primary.
    pub fn merged_primary_paragraph(&self, target: CellParagraph) -> Result<&str, EditDocumentError> {
        self.inner.merged_primary_paragraph(target)
    }

    /// Returns the stored style, paragraph shape and single character shape IDs, including for an empty paragraph.
    pub fn merged_primary_paragraph_shape_ids(&self, target: CellParagraph) -> Result<(u8, u16, u32), EditDocumentError> {
        self.inner.merged_primary_paragraph_shape_ids(target)
    }

    /// Replaces one verified paragraph of a first-level horizontal merged primary.
    pub fn replace_merged_primary_paragraph(
        &mut self, target: CellParagraph, original: &str, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        self.inner.replace_merged_primary_paragraph(target, original, replacement)
    }

    /// Reads plain text after one protected field or between two, excluding boundary characters.
    pub fn merged_primary_field_tail(&self, target: CellParagraph, range: std::ops::Range<usize>)
        -> Result<&str, EditDocumentError> {
        self.inner.merged_primary_field_tail(target, range)
    }

    /// Locates a unique permitted selection without returning field text.
    pub fn find_merged_primary_field_tail(&self, target: CellParagraph, selected: &str)
        -> Result<std::ops::Range<usize>, EditDocumentError> {
        self.inner.find_merged_primary_field_tail(target, selected)
    }

    /// Replaces equally sized plain text without changing the protected fields.
    pub fn replace_merged_primary_field_tail(
        &mut self, target: CellParagraph, range: std::ops::Range<usize>, original: &str, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        self.inner.replace_merged_primary_field_tail(target, range, original, replacement)
    }

    /// Restore the grid of a merged cell, leaving its paragraphs in the primary cell.
    /// The address must identify the cell's top-left corner.
    pub fn split_table_cell(
        &mut self, table: TableAddress, cell: (u16, u16),
    ) -> Result<(), TableStructureError> {
        self.inner.edit_table_span(table, cell, None)
    }

    pub fn can_edit_table_span(
        &self, table: TableAddress, start: (u16, u16), end: Option<(u16, u16)>,
    ) -> bool {
        self.inner.can_edit_table_span(table, start, end)
    }

    /// Checks whether one strip of a direct simple body table can be deleted.
    pub fn can_delete_table_strip(&self, table: TableAddress, index: u16, by_row: bool) -> bool {
        self.inner.can_delete_table_strip(table, index, by_row)
    }

    /// Deletes one row or column and returns the surviving row and column counts.
    pub fn delete_table_strip(&mut self, table: TableAddress, index: u16, by_row: bool) -> Result<(u16, u16), EditDocumentError> {
        self.inner.delete_table_strip(table, index, by_row)
    }

    /// Deletes a provably empty row before the bottom row of a flat body table.
    pub fn delete_empty_table_row(&mut self, table: TableAddress, row: u16) -> Result<(u16, u16), EditDocumentError> {
        self.inner.delete_empty_table_row(table, row)
    }

    pub fn delete_repeated_first_body_row(&mut self, table: TableAddress, row: u16) -> Result<(u16, u16), EditDocumentError> {
        self.inner.delete_repeated_first_body_row(table, row)
    }

    pub fn delete_empty_first_title_row(&mut self, table: TableAddress, row: u16) -> Result<(u16, u16), EditDocumentError> {
        self.inner.delete_empty_first_title_row(table, row)
    }

    /// Delete only the last blank heading when another repeated heading remains.
    /// The one-page flat grid and same-format readback must preserve all surviving cells.
    pub fn delete_empty_last_title_row(&mut self, table: TableAddress, row: u16) -> Result<(u16, u16), EditDocumentError> {
        self.inner.delete_empty_last_title_row(table, row)
    }


    /// Deletes a provably empty column before the rightmost column of a flat body table.
    pub fn delete_empty_table_column(&mut self, table: TableAddress, column: u16) -> Result<(u16, u16), EditDocumentError> {
        self.inner.delete_empty_table_column(table, column)
    }

    pub fn can_join_table_with_next(&self, front: TableAddress, rear: TableAddress) -> bool {
        self.inner.check_table_join(front, rear).is_ok()
    }

    /// Joins the two explicitly addressed compatible HWPX tables across one empty paragraph.
    pub fn join_table_with_next(&mut self, front: TableAddress, rear: TableAddress) -> Result<(), EditDocumentError> {
        self.inner.join_table_with_next(front, rear)
    }

    /// Splits a verified direct HWPX table at an interior row and returns the new rear table.
    pub fn split_table_at_row(&mut self, table: TableAddress, row: u16) -> Result<TableAddress, EditDocumentError> {
        self.inner.split_table_at_row(table, row)
    }

    /// 표 나누기 of a table in a cell (Hangul 2024, 12-17): the rows from `row` on go to a new table
    /// in a new cell paragraph right after the table's. Returns where the new table is.
    pub fn split_nested_table_at_row(&mut self, table: NestedTableAddress, row: u16) -> Result<NestedTableAddress, EditDocumentError> {
        self.inner.split_nested_table_at_row(table, row)
    }

    /// 표 나누기 of the table that is control `control` of the cell paragraph `holder`, any number
    /// of tables deep (Hangul 2024, 12-18): the rows from `row` on go to a new table in a new cell
    /// paragraph right after the table's, and each table on the way grows to its cell. Returns that
    /// paragraph; its only control is the new table.
    pub fn split_table_in_nested_cell(&mut self, holder: &NestedCellAddress, control: usize, row: u16) -> Result<NestedCellAddress, EditDocumentError> {
        self.inner.split_table_in_nested_cell(holder, control, row)
    }

    /// Insert a blank row at a zero-based position in an ordinary direct table.
    /// The current row count is the append position. Existing content and the
    /// table address are preserved, and rows at or after the position shift down.
    pub fn insert_table_row(
        &mut self,
        table: TableAddress,
        index: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.inner.insert_table_row(table, index)
    }

    /// Inserts an empty row in a flat, unprotected body table on one page.
    pub fn insert_simple_table_row(
        &mut self, table: TableAddress, index: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.inner.insert_simple_table_row(table, index)
    }

    /// Inserts a blank row before the first body row of a one-page 4×2 repeat-title table.
    pub fn insert_repeated_first_body_row(
        &mut self, table: TableAddress, index: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.inner.insert_repeated_first_body_row(table, index)
    }

    /// Prepends an empty repeated title row to a verified one-page 4×2 title table.
    pub fn insert_first_repeated_title_row(
        &mut self, table: TableAddress,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.inner.insert_first_repeated_title_row(table)
    }

    /// Inserts a blank repeating heading before the first body row of a verified
    /// one-page flat table with explicit row heights and a nonempty title and body band.
    pub fn insert_last_repeated_title_row(
        &mut self, table: TableAddress,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.inner.insert_last_repeated_title_row(table)
    }

    /// Inserts a blank title before the selected last title of a verified flat two-title table.
    pub fn insert_before_last_repeated_title_row(
        &mut self, table: TableAddress, selected_row: u16,
    ) -> Result<AppliedTableRowInsertion, TableStructureError> {
        self.inner.insert_before_last_repeated_title_row(table, selected_row)
    }

    /// Adds an empty column to the requested side of an existing column, preserving
    /// the original column widths. The table must still fit within its original body.
    /// A036's HWP-only original owner and empty raw body tail.
    pub fn a036_hwp_empty_tail(&self, address: TableAddress) -> bool {
        self.inner.hwp_disjoint_column_empty_tail(address, 2)
    }

    #[doc(hidden)]
    pub fn a038_hwp_empty_tail(&self, address: TableAddress) -> bool {
        self.inner.hwp_disjoint_column_empty_tail(address, 3)
    }

    pub fn insert_table_column(
        &mut self,
        table: TableAddress,
        selected_column: u16,
        side: TableColumnSide,
    ) -> Result<AppliedTableColumnInsertion, TableColumnInsertionError> {
        self.inner.insert_table_column(table, selected_column, side)
    }

    /// Edits one row or column of a verified merged table and returns its new row and column counts.
    /// The stored sizes, the layout and a same-format readback must agree, otherwise nothing changes.
    pub fn edit_span_grid(&mut self, table: TableAddress, edit: SpanGridEdit) -> Result<(u16, u16), EditDocumentError> {
        self.inner.edit_span_grid(table, edit)
    }

    /// Creates a plain body table with equal-as-possible columns whose widths sum
    /// to the requested physical width. The entire table must fit in one page body.
    pub fn insert_table_with_width(
        &mut self,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<AppliedTableCreation, TableCreationError> {
        self.inner.insert_table_with_width(at, rows, columns, width)
    }

    /// The column width 표 만들기's 단에 맞춤 fills at a body paragraph (the narrowest of its
    /// columns, the body width in one column), before the table's outer margins.
    pub fn table_column_width_at(&self, at: BodyParagraph) -> Result<PageLength, EditDocumentError> {
        self.inner.table_column_width_at(at)
    }

    /// Creates a table like [`Self::insert_table_with_width`] and applies 표 만들기's 높이 and
    /// 글자처럼 취급 in the same edit.
    pub fn insert_table_with_layout(
        &mut self, at: TextPosition, rows: u16, columns: u16, width: PageLength, layout: TableCreationLayout,
    ) -> Result<AppliedTableCreation, TableCreationError> {
        self.inner.insert_table_with_layout(at, rows, columns, width, layout)
    }

    /// List direct body objects and their stored properties in control order.
    pub fn body_objects(&self, paragraph: BodyParagraph) -> Option<Vec<BodyObject>> {
        self.inner.body_objects(paragraph)
    }

    /// Query exactly three eligible rectangles without changing ordinary page projection.
    pub fn basic_rectangle_triple(&self, page: u32) -> Result<Option<PageBasicRectangleTriple>, LayoutDocumentError> {
        self.inner.basic_rectangle_triple(page)
    }

    /// Resize one physical axis of an untransformed direct body Rectangle.
    /// The expected width and height are the stored extents captured at inspection.
    pub fn resize_body_rectangle_axis(
        &mut self,
        owner: BodyObjectAddress,
        expected: (PageLength, PageLength),
        axis: RectangleResizeAxis,
        extent: PageLength,
    ) -> Result<bool, EditDocumentError> {
        self.inner.resize_body_rectangle_axis(owner, expected, axis, extent)
    }

    /// Resize both axes of one untransformed direct body rectangle atomically.
    pub fn resize_body_rectangle(
        &mut self,
        owner: BodyObjectAddress,
        expected: (PageLength, PageLength),
        size: (PageLength, PageLength),
    ) -> Result<bool, EditDocumentError> {
        self.inner.resize_body_rectangle_extents(owner, expected, (Some(size.0), Some(size.1)))
    }

    /// Read one paragraph in a direct body text box at the current owner address.
    pub fn body_text_box_text(
        &self, owner: BodyObjectAddress, paragraph: usize,
    ) -> Result<&str, EditDocumentError> {
        self.inner.body_text_box_text(owner, paragraph)
    }

    /// Replace a UTF-8 byte range inside one plain text-box paragraph atomically.
    pub fn replace_body_text_box_text(
        &mut self, owner: BodyObjectAddress, paragraph: usize,
        bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_body_text_box_text(owner, paragraph, bytes, replacement)
    }

    /// Read one paragraph of a text box in a cell paragraph of a direct body table.
    pub fn cell_text_box_text(&self, owner: CellTextBoxAddress, paragraph: usize) -> Result<&str, EditDocumentError> {
        self.inner.cell_text_box_text(owner, paragraph)
    }

    /// Replace a UTF-8 byte range inside one plain paragraph of a cell text box atomically.
    pub fn replace_cell_text_box_text(
        &mut self, owner: CellTextBoxAddress, paragraph: usize,
        bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_cell_text_box_text(owner, paragraph, bytes, replacement)
    }

    /// Read one paragraph of an existing caption on a direct body table or picture.
    pub fn body_caption_text(
        &self, owner: BodyObjectAddress, paragraph: usize,
    ) -> Result<&str, EditDocumentError> {
        self.inner.body_caption_text(owner, paragraph)
    }

    /// Replace a UTF-8 byte range in a plain caption paragraph. Returns whether it changed.
    pub fn replace_body_caption_text(
        &mut self, owner: BodyObjectAddress, paragraph: usize,
        bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_body_caption_text(owner, paragraph, bytes, replacement)
    }

    /// List direct picture controls in one body paragraph in control order.
    pub fn pictures_in_paragraph(&self, paragraph: BodyParagraph) -> Result<Vec<PictureAddress>, PictureError> {
        self.inner.pictures_in_paragraph(paragraph)
    }

    /// 미리 보기 이미지 저장: a PNG the next save writes as the file's preview picture.
    pub fn set_preview_png(&mut self, png: Vec<u8>) {
        self.inner.set_preview_png(png)
    }

    /// The file's PNG preview picture, if it has one.
    pub fn preview_png(&self) -> Option<Vec<u8>> {
        self.inner.preview_png()
    }

    /// 인터넷 문서 (*.htm): the whole document as one HTML page of positioned pages; none when a
    /// page cannot be drawn.
    pub fn export_html(&self, title: &str) -> Option<String> {
        self.inner.export_html(title)
    }

    /// The document as HWPX for a copy in another format, also when HWPX cannot hold all of it.
    pub fn conversion_hwpx(&self) -> Option<Vec<u8>> {
        self.inner.conversion_hwpx()
    }

    /// 개체 설명문: the description a body picture, table or drawing object carries; none when
    /// it has none or the address holds no object.
    pub fn body_object_description(&self, address: BodyObjectAddress) -> Option<String> {
        self.inner.body_object_description(address)
    }

    /// The hyperlink on a body picture or drawing object (Ctrl+클릭 follows it): where it leads,
    /// its 대상 종류 and 여는 방법 (0 현재 탭으로, 1 새 탭으로, 2 새 창으로); none without one.
    pub fn body_object_link(&self, address: BodyObjectAddress) -> Option<(String, u32, u32)> {
        self.inner.body_object_link(address)
    }

    /// The link command on a body picture or drawing object, or with `child` on that object of
    /// a body group (its direct child); none without one. A group's own command is the one all
    /// its objects share.
    pub fn body_object_link_command(&self, address: BodyObjectAddress, child: Option<usize>) -> Option<String> {
        self.inner.body_object_link_command(address, child)
    }

    /// Whether body text position `at` holds a 하이퍼링크's text or a 하이퍼링크로 연결 상호 참조,
    /// without reading where it leads.
    pub fn link_under(&self, at: TextPosition) -> bool {
        self.inner.link_at(at)
    }

    /// [`Document::link_under`] at page point (`x`, `y`) of page `page_index`, for the pointer's
    /// hand shape.
    pub fn link_under_point(&self, page_index: u32, x: f64, y: f64) -> bool {
        self.inner.body_text_at_point(page_index, x, y).is_some_and(|at| self.inner.link_at(at))
    }

    /// Read a direct embedded static PNG and its stored physical dimensions.
    pub fn body_png_picture(&self, address: PictureAddress) -> Result<BodyPngPicture, PictureError> {
        self.inner.body_png_picture(address)
    }

    pub fn inline_png_for_cut(&self, address: PictureAddress) -> Result<Vec<u8>, PictureError> {
        self.inner.inline_png_for_cut(address)
    }

    pub fn remove_cut_inline_png(&mut self, address: PictureAddress, png: &[u8]) -> Result<TextPosition, PictureError> {
        self.inner.remove_cut_inline_png(address, png)
    }

    /// Return the UTF-8 body byte position of a direct picture's text anchor.
    /// Identify one complete plain body page carrying a single embedded direct PNG.
    pub fn inspect_single_png_body_page(&self, page: u32, owner: PictureAddress)
        -> Result<SinglePngBodyPage, PictureError>
    {
        self.inner.inspect_single_png_body_page(page, owner)
    }

    /// Append an approved body paragraph and PNG on a new final page in one transaction.
    pub fn append_single_png_body_page(&mut self, source: &SinglePngBodyPage, at: TextPosition)
        -> Result<TextPosition, EditDocumentError>
    {
        self.inner.append_single_png_body_page(source, at)
    }

    pub fn export_png_body_page(&self, page: u32, owner: PictureAddress)
        -> Result<PortablePngBodyPage, EditDocumentError>
    {
        self.inner.export_png_body_page(page, owner)
    }

    pub fn check_portable_png_body_page(&self, evidence: &PortablePngBodyPage, at: TextPosition)
        -> Result<(), EditDocumentError>
    {
        self.inner.check_portable_png_body_page(evidence, at)
    }

    pub fn append_portable_png_body_page(&mut self, evidence: &PortablePngBodyPage, at: TextPosition)
        -> Result<TextPosition, EditDocumentError>
    {
        self.inner.append_portable_png_body_page(evidence, at)
    }

    pub fn body_picture_anchor(&self, address: PictureAddress) -> Result<TextPosition, PictureError> {
        self.inner.body_picture_anchor(address)
    }

    /// Make a direct floating PNG inline at its existing text anchor.
    /// Returns whether its placement changed.
    pub fn make_body_png_inline(&mut self, address: PictureAddress) -> Result<bool, PictureError> {
        self.inner.make_body_png_inline(address)
    }

    /// Reads the position, stacking and text side of a direct floating PNG.
    pub fn floating_png_placement(&self, address: PictureAddress) -> Result<FloatingPicturePlacement, PictureError> {
        self.inner.floating_png_placement(address)
    }

    /// Moves a direct floating PNG by signed HWPUNIT steps. Returns whether it moved.
    pub fn move_floating_png(&mut self, address: PictureAddress, dx: i32, dy: i32) -> Result<bool, PictureError> {
        self.inner.move_floating_png(address, dx, dy)
    }

    /// Changes a direct floating PNG's stacking among the section's shapes and pictures.
    pub fn reorder_floating_png(&mut self, address: PictureAddress, order: ObjectOrder) -> Result<bool, PictureError> {
        self.inner.reorder_floating_png(address, order)
    }

    /// Places a direct floating PNG in front of (`true`) or behind the body text.
    pub fn set_floating_png_over_text(&mut self, address: PictureAddress, over: bool) -> Result<bool, PictureError> {
        self.inner.set_floating_png_over_text(address, over)
    }

    /// Resize a direct inline PNG without replacing its embedded image.
    pub fn resize_inline_png(
        &mut self,
        address: PictureAddress,
        width: PageLength,
        height: PageLength,
    ) -> Result<(), PictureError> {
        self.inner.resize_inline_png(address, width, height)
    }

    /// Insert a bounded static PNG inline at a plain body UTF-8 byte boundary.
    /// Physical width and height are separate from the PNG's pixel dimensions.
    pub fn delete_inline_equation(
        &mut self, format: DocumentFormat, page: u32, owner: BodyObjectAddress, original: &str,
    ) -> Result<(), EditDocumentError> {
        self.inner.delete_inline_equation(format, page, owner, original)
    }

    pub fn replace_inline_equation_script(
        &mut self, format: DocumentFormat, page: u32, owner: BodyObjectAddress,
        original: &str, script: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_inline_equation_script(format, page, owner, original, script)
    }

    /// 수식 at `byte` of a body, cell, text box, 머리말/꼬리말, note or nested cell paragraph; its
    /// control index.
    pub fn insert_equation_in(&mut self, place: &CommentParagraph, byte: usize, script: &str) -> Result<usize, EditDocumentError> {
        self.inner.insert_equation_in(place, byte, script)
    }

    /// The script of the equation at `path`.
    pub fn equation_script(&self, path: &ObjectPath) -> Option<&str> {
        self.inner.equation_script(path)
    }

    /// The equation at `path` takes `script`, or goes away with `None`. False when nothing changed.
    pub fn set_equation_script(&mut self, path: &ObjectPath, script: Option<&str>) -> Result<bool, EditDocumentError> {
        self.inner.set_equation_script(path, script)
    }

    /// A new chart or 글맵시 of `width`×`height` at `byte` of a paragraph; its control index.
    pub fn insert_drawn_content(
        &mut self, place: &CommentParagraph, byte: usize, content: &DrawnContent, width: PageLength, height: PageLength,
    ) -> Result<usize, EditDocumentError> {
        self.inner.insert_drawn_content(place, byte, content, width, height)
    }

    /// The chart or 글맵시 at `path`, whatever program made it.
    pub fn drawn_content(&self, path: &ObjectPath) -> Option<DrawnContent> {
        self.inner.drawn_content(path)
    }

    /// The chart or 글맵시 at `path` becomes `content`. False when nothing changed.
    pub fn set_drawn_content(&mut self, path: &ObjectPath, content: &DrawnContent) -> Result<bool, EditDocumentError> {
        self.inner.set_drawn_content(path, content)
    }

    /// The equations right at `byte` of the paragraph `place`, in order.
    pub fn equations_at(&self, place: &CommentParagraph, byte: usize) -> Vec<ObjectPath> {
        self.inner.equations_at(place, byte)
    }

    pub fn insert_clipboard_equation(
        &mut self, at: TextPosition, format: DocumentFormat, script: &str,
    ) -> Result<(), EditDocumentError> {
        self.inner.insert_clipboard_equation(at, format, script)
    }

    pub fn insert_inline_png(
        &mut self,
        at: TextPosition,
        width: PageLength,
        height: PageLength,
        png: &[u8],
    ) -> Result<PictureAddress, PictureError> {
        self.inner.insert_inline_png(at, width, height, png)
    }

    pub fn cell_fill(&self, target: CellParagraph) -> Result<Option<[u8; 3]>, EditDocumentError> {
        self.inner.cell_fill(target)
    }

    pub fn set_cell_fill(&mut self, target: CellParagraph, color: Option<[u8; 3]>) -> Result<bool, EditDocumentError> {
        self.inner.set_cell_fill(target, color)
    }

    /// Makes a table a label sheet: borderless cells that write from the top; false when it already was one.
    /// `label` is Hangul's label information for the table, in the order of HWPX `hp:label`'s attributes.
    pub fn make_label_table(&mut self, table: TableAddress, label: Option<[i32; 11]>) -> Result<bool, EditDocumentError> {
        self.inner.make_label_table(table, label)
    }

    /// What a rectangle of cells looks like and how it is set.
    pub fn cells_state(&self, at: &CellsAt) -> Result<CellsState, EditDocumentError> {
        self.inner.cells_state(at)
    }

    /// The text of a rectangle of cells by row and column.
    pub fn cells_text(&self, at: &CellsAt) -> Result<Vec<Vec<String>>, EditDocumentError> {
        self.inner.cells_text(at)
    }

    /// 셀 테두리/배경, 셀 속성, 셀 정렬, 여백 and 표마당 on a rectangle of cells; false when nothing changed.
    pub fn edit_cells(&mut self, at: &CellsAt, edits: &[CellsEdit]) -> Result<bool, EditDocumentError> {
        self.inner.edit_cells_together(at, edits)
    }

    /// 표마당: lines, first-row, first-column and banded-row colours for a whole table.
    pub fn set_table_look(&mut self, table: TableAddress, look: [Option<[u8; 3]>; 4]) -> Result<bool, EditDocumentError> {
        self.inner.set_table_look(table, look)
    }

    /// 개체 설명문 of a body table.
    pub fn table_description(&self, table: TableAddress) -> Result<String, EditDocumentError> {
        self.inner.table_description(table)
    }

    /// Sets 개체 설명문 of a body table; false when it already read so.
    pub fn set_table_description(&mut self, table: TableAddress, text: &str) -> Result<bool, EditDocumentError> {
        self.inner.set_table_description(table, text)
    }

    /// 표/셀 속성's 위치 of a body table.
    pub fn table_position(&self, table: TableAddress) -> Result<TablePosition, EditDocumentError> {
        self.inner.table_position(table)
    }

    /// Moves a body table to a 위치; false when it already was there.
    pub fn set_table_position(&mut self, table: TableAddress, position: TablePosition) -> Result<bool, EditDocumentError> {
        self.inner.set_table_position(table, position)
    }

    /// 크기 고정 and 개체 보호하기 of a body table.
    pub fn table_protection(&self, table: TableAddress) -> Result<(bool, bool), EditDocumentError> {
        self.inner.table_protection(table)
    }

    /// Sets 크기 고정 and 개체 보호하기 of a body table; false when it already had them.
    pub fn set_table_protection(&mut self, table: TableAddress, protection: (bool, bool)) -> Result<bool, EditDocumentError> {
        self.inner.set_table_protection(table, protection)
    }

    /// 표/셀 속성's 너비 and 높이 of a simple body table.
    pub fn table_size(&self, table: TableAddress) -> Result<(PageLength, PageLength), EditDocumentError> {
        self.inner.table_size(table)
    }

    /// Gives a simple body table a new 너비 and 높이, each column and row keeping its share; false
    /// when it already had that size.
    pub fn set_table_size(&mut self, table: TableAddress, size: (PageLength, PageLength)) -> Result<bool, EditDocumentError> {
        self.inner.set_table_size(table, size)
    }

    /// 셀 간격 of a body table in HWP units.
    pub fn table_cell_spacing(&self, table: TableAddress) -> Result<i16, EditDocumentError> {
        self.inner.table_cell_spacing(table)
    }

    /// 표/셀 속성's 셀 간격 (0 to 10 mm in HWP units); false when the table already had it.
    pub fn set_table_cell_spacing(&mut self, table: TableAddress, spacing: i16) -> Result<bool, EditDocumentError> {
        self.inner.set_table_cell_spacing(table, spacing)
    }

    /// 맨 앞으로 (`front`) or 맨 뒤로 for a body table among its section's objects; false when it
    /// already was there.
    pub fn move_table_to_edge(&mut self, table: TableAddress, front: bool) -> Result<bool, EditDocumentError> {
        self.inner.move_table_to_edge(table, front)
    }

    /// A body table's own border (표/셀 속성's 테두리 tab).
    pub fn table_border(&self, table: TableAddress) -> Result<TableBorder, EditDocumentError> {
        self.inner.table_border(table)
    }

    /// Gives a body table's own border one line on all four sides; false when it already had it.
    pub fn set_table_border(&mut self, table: TableAddress, border: TableBorder) -> Result<bool, EditDocumentError> {
        self.inner.set_table_border(table, border)
    }

    /// Every OLE object directly in the body, with its compound-file storage.
    pub fn body_ole_objects(&self) -> Vec<BodyOleObject> {
        self.inner.body_ole_objects()
    }

    /// OLE 개체 삽입: an embedded OLE object (`storage`, a compound file as OleSave writes it) of
    /// `width`×`height` at `at`, placed 어울림 as Hangul places one; returns the caret after it.
    pub fn insert_ole_object(&mut self, at: TextPosition, storage: &[u8], width: PageLength, height: PageLength) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_ole_object(at, storage, width, height)
    }

    /// OLE 개체 고치기: the body OLE object at `object` keeps `storage` (its program's saved
    /// compound file, with a fresh picture) at `width`×`height`.
    pub fn replace_ole_object(&mut self, object: BodyObjectAddress, storage: &[u8], width: PageLength, height: PageLength) -> Result<(), EditDocumentError> {
        self.inner.replace_ole_object(object, storage, width, height)
    }

    /// 개체 속성: the body OLE object at `object` takes `width`×`height`.
    pub fn resize_ole_object(&mut self, object: BodyObjectAddress, width: PageLength, height: PageLength) -> Result<(), EditDocumentError> {
        self.inner.resize_ole_object(object, width, height)
    }

    /// 개체 속성 (기본, 여백/캡션, 선) of the body OLE object at `object`.
    pub fn ole_object_frame(&self, object: BodyObjectAddress) -> Option<OleFrame> {
        self.inner.ole_object_frame(object)
    }

    /// Sets the 개체 속성 of the body OLE object at `object`; false when nothing changed.
    pub fn set_ole_object_frame(&mut self, object: BodyObjectAddress, frame: &OleFrame) -> Result<bool, EditDocumentError> {
        self.inner.set_ole_object_frame(object, frame)
    }

    /// 개체 속성 of any body drawing object, text box, picture, group, equation or OLE object.
    pub fn object_look(&self, object: BodyObjectAddress) -> Option<ObjectLook> {
        self.inner.object_look(object)
    }

    /// The picture a shape is filled with.
    pub fn object_fill_picture(&self, object: BodyObjectAddress) -> Option<Vec<u8>> {
        self.inner.object_fill_picture(object)
    }

    /// The object in front of all others in a section: the one just inserted.
    pub fn front_object(&self, section: usize) -> Option<BodyObjectAddress> {
        self.inner.front_object(section)
    }

    /// Gives body objects their looks as one edit; not changed when all had them already.
    pub fn set_object_looks(&mut self, looks: &[(BodyObjectAddress, ObjectLook)]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_object_looks(looks)
    }

    /// 앞으로, 뒤로, 맨 앞으로, 맨 뒤로 for body objects of one section together.
    pub fn reorder_objects(&mut self, objects: &[BodyObjectAddress], order: ObjectOrder) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.reorder_objects(objects, order)
    }

    /// 맞춤 and 간격 동일 for body objects laid out on `page`.
    pub fn align_objects(&mut self, page: u32, objects: &[BodyObjectAddress], how: ObjectAlignment) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.align_objects(page, objects, how)
    }

    /// 도형에 글자 넣기: an empty text box in a shape.
    pub fn add_shape_text_box(&mut self, object: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.add_shape_text_box(object)
    }

    /// 글상자 속성 없애기: the shape without its text box.
    pub fn remove_shape_text_box(&mut self, object: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.remove_shape_text_box(object)
    }

    /// 글상자 연결: the text of `from` goes on in the empty box `to`.
    pub fn link_text_boxes(&mut self, from: BodyObjectAddress, to: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.link_text_boxes(from, to)
    }

    /// 글상자 연결 between boxes that may be in groups: the text of the chain `from` is in goes on in
    /// the empty box `to`, when both stand in the same body, cell, 글상자 or note.
    pub fn link_text_box_places(&mut self, from: TextBoxPlace, to: TextBoxPlace) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.link_text_box_places(from, to)
    }

    /// 글상자 연결 끊기 after `object`.
    pub fn unlink_text_box(&mut self, object: BodyObjectAddress) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.unlink_text_box(object)
    }

    /// 이전 글상자 and 다음 글상자 of a linked text box.
    pub fn linked_text_boxes(&self, object: BodyObjectAddress) -> (Option<BodyObjectAddress>, Option<BodyObjectAddress>) {
        self.inner.linked_text_boxes(object)
    }

    /// 아이콘으로 표시 (or the content again) for the body OLE object at `object`.
    pub fn set_ole_object_icon(&mut self, object: BodyObjectAddress, icon: bool) -> Result<(), EditDocumentError> {
        self.inner.set_ole_object_icon(object, icon)
    }

    /// 연결 (or embedded again) for the body OLE object at `object`: a linked object's storage
    /// keeps the linked file's moniker.
    pub fn set_ole_object_link(&mut self, object: BodyObjectAddress, link: bool) -> Result<(), EditDocumentError> {
        self.inner.set_ole_object_link(object, link)
    }

    /// Every 메일 머지 field in the body.
    pub fn mail_merge_fields(&self) -> Vec<MailMergeField> {
        self.inner.mail_merge_fields()
    }

    /// 메일 머지 필드 넣기: a mail merge field named `name` showing `{{name}}` at `at`; returns the
    /// caret after it.
    pub fn insert_mail_merge_field(&mut self, at: TextPosition, name: &str) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_mail_merge_field(at, name)
    }

    /// 메일 머지 필드 넣기 in a cell of a body table: as [`Self::insert_mail_merge_field`].
    pub fn insert_mail_merge_field_in_cell(&mut self, at: CellTextPosition, name: &str) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.insert_mail_merge_field_in_cell(at, name)
    }

    /// 필드 입력 (Ctrl+K,E): a 누름틀, 사용자 정보, 문서 요약, 작성한 날짜 or 파일 이름/경로 field at
    /// `at`, as Hangul 2024 writes it; `editable` is 양식 모드에서 편집 가능. Returns the caret after
    /// the field's text (a 누름틀 leaves it at `at`).
    pub fn insert_field_input(&mut self, at: TextPosition, input: &FieldInput, editable: bool) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_field_input(at, input, editable)
    }

    /// What Hangul 2024 does on opening a file: every body 날짜/시간 코드 shows `now` in its own
    /// format. Call it on a document just opened, before it counts as unchanged; it records no
    /// edit. Returns how many fields changed.
    pub fn refresh_date_codes(&mut self, now: LocalMoment) -> usize {
        self.inner.refresh_date_codes(now)
    }

    /// 제목 차례 표시 (Ctrl+K,T; `hide` false) or 차례 숨기기 (Ctrl+K,S; `hide` true) at the start of
    /// body paragraph `at`, stored as Hangul 2024 stores them. Returns false when the paragraph
    /// has that mark already; nothing changes when the marks would not survive a save.
    pub fn mark_contents(&mut self, at: BodyParagraph, hide: bool) -> Result<bool, EditDocumentError> {
        self.inner.mark_contents(at, hide)
    }

    /// The body paragraphs carrying 제목 차례 표시 or 차례 숨기기, in document order.
    pub fn body_contents_marks(&self) -> Vec<(BodyParagraph, ContentsMarks)> {
        self.inner.body_contents_marks()
    }

    /// Every paragraph anywhere in the document with its 조판 부호, in document order.
    pub fn story_paragraphs(&self) -> Vec<StoryParagraphInfo> {
        self.inner.listed_story_paragraphs()
    }

    /// Whether each range and its paragraph have `format` (찾을 글자 모양·문단 모양·스타일).
    pub fn story_format_matches(&self, ranges: &[(StoryAddress, std::ops::Range<usize>)], format: &StoryFormat) -> Vec<bool> {
        self.inner.story_format_matches(ranges, format)
    }

    /// The place of a body table's cell paragraph for a [`StoryEdit`].
    pub fn cell_story_address(&self, at: CellParagraph) -> Option<StoryAddress> {
        self.inner.cell_story_address(at)
    }

    /// The caret's own address of a paragraph in the body, a cell or a body text box.
    pub fn story_text_place(&self, at: &StoryAddress) -> Option<CommentParagraph> {
        self.inner.story_text_place(at)
    }

    /// The caption the paragraph at `at` stands in, for its editing screen.
    pub fn story_caption_place(&self, at: &StoryAddress) -> Option<TextBoxPlace> {
        self.inner.story_caption_place(at)
    }

    /// Whether the paragraph at `place` can be rewritten by a [`StoryEdit`].
    pub fn story_is_editable(&self, place: &StoryAddress) -> bool {
        self.inner.story_is_editable(place)
    }

    /// Where each line of the body starts, in order (찾아가기's 줄).
    pub fn body_line_starts(&self) -> Vec<(BodyParagraph, usize)> {
        self.inner.body_line_starts()
    }

    /// 문서 속성's names and values; times are UTC.
    pub fn document_properties(&self) -> Vec<(String, String)> {
        self.inner.document_properties()
    }

    /// The styles in number order: (number, name, whether it is a character style).
    pub fn story_styles(&self) -> Vec<(u8, String, bool)> {
        self.inner.story_styles()
    }

    /// Makes `edit` as one change; nothing changes when it fails.
    pub fn apply_story_edit(&mut self, edit: &StoryEdit) -> Result<StoryEditOutcome, EditDocumentError> {
        self.inner.apply_story_edit(edit)
    }

    /// 문서 끼워 넣기: another HWP or HWPX file's body, tables and pictures go in at `at`, with their
    /// shapes; returns the position just after them. Nothing changes when the file cannot go in.
    pub fn insert_document(&mut self, at: TextPosition, bytes: &[u8]) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_document(at, bytes)
    }

    /// A copied piece of this document in every clipboard form; the document stays as it is.
    pub fn clip_piece(&self, source: &ClipSource) -> Result<ClipPiece, EditDocumentError> {
        self.inner.clip_piece(source)
    }

    /// Puts a copied piece, another document or HTML at `place`; returns the caret after it.
    pub fn clip_paste(&mut self, content: ClipContent<'_>, place: &ClipPlace) -> Result<ClipSpot, EditDocumentError> {
        self.inner.clip_paste(content, place)
    }

    /// Takes what `source` names out, with the objects and notes in it; returns the caret left.
    pub fn clip_delete(&mut self, source: &ClipSource) -> Result<ClipSpot, EditDocumentError> {
        self.inner.clip_delete(source)
    }

    /// Formats a body selection, whatever objects it holds, as one edit.
    pub fn clip_format(&mut self, start: &ClipSpot, end: &ClipSpot, format: &SpanFormat) -> Result<(), EditDocumentError> {
        self.inner.clip_format(start, end, format)
    }

    /// 모양 복사: a sample of the letter at `at`, with `cell` also of the cell around it.
    pub fn clip_shape_sample(&self, at: &ClipSpot, cell: bool) -> Result<Vec<u8>, EditDocumentError> {
        self.inner.clip_shape_sample(at, cell)
    }

    /// 모양 붙이기: puts the shapes of a sample on the text or cells of `target`.
    pub fn clip_apply_shapes(&mut self, sample: &[u8], parts: ShapeCopyParts, target: &ClipSource) -> Result<bool, EditDocumentError> {
        self.inner.clip_apply_shapes(sample, parts, target)
    }

    /// 쪽 번호 넣기: the page number, the page count or both at a body caret, in number shape
    /// `format`; returns the caret after them.
    pub fn insert_page_number_text(
        &mut self, at: TextPosition, what: PageNumberText, format: u8,
    ) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_page_number_text(at, what, format)
    }

    /// 문서 끼워 넣기 with the choices of Hangul's dialog: what comes along of the other
    /// document's styles and page layout.
    pub fn insert_document_with(
        &mut self, at: TextPosition, bytes: &[u8], options: &DocumentInsertOptions,
    ) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_document_with(at, bytes, options)
    }

    /// Puts several documents in one after another as one change: all of them or none.
    pub fn insert_documents(
        &mut self, at: TextPosition, documents: &[(Vec<u8>, DocumentInsertOptions)],
    ) -> Result<TextPosition, EditDocumentError> {
        self.inner.insert_documents(at, documents)
    }

    /// 표 뒤집기: mirrors or turns a simple body table as Hangul does; false when nothing moved.
    pub fn flip_table(&mut self, table: TableAddress, flip: TableFlip) -> Result<bool, EditDocumentError> {
        self.inner.flip_table(table, flip)
    }

    /// The grid of a body or nested table, with every cell's place, shown size and text.
    pub fn table_grid(&self, root: TableAddress, owners: &[NestedTableOwner]) -> Option<TableGrid> {
        self.inner.table_grid(root, owners)
    }

    /// The rows 정렬 can move in a cell block, each with its cells' texts.
    pub fn table_sort_rows(&self, root: TableAddress, owners: &[NestedTableOwner], first: CellStart, last: CellStart) -> Option<Vec<Vec<String>>> {
        self.inner.table_sort_rows(root, owners, first, last)
    }

    /// One command on a table's rows, columns or cells, merged cells included.
    pub fn apply_table_op(&mut self, root: TableAddress, owners: &[NestedTableOwner], op: &TableOp) -> Result<TableOpOutcome, EditDocumentError> {
        self.inner.apply_table_op(root, owners, op)
    }

    /// 표 그리기 on the page: a one-cell table of that size, `offset` from the paper's top left corner.
    pub fn insert_drawn_table(&mut self, at: BodyParagraph, offset: (i32, i32), size: (PageLength, PageLength)) -> Result<TableAddress, EditDocumentError> {
        self.inner.insert_drawn_table(at, offset, size)
    }

    /// A body table's 글자처럼 취급 and 본문과의 배치 (Hangul's button order).
    pub fn table_placement(&self, table: TableAddress) -> Result<TablePlacementState, EditDocumentError> {
        self.inner.table_placement(table)
    }

    /// Makes a body table 글자처럼 취급 or floats it with a 본문과의 배치; false when unchanged.
    pub fn set_table_placement(&mut self, table: TableAddress, placement: TablePlacementState) -> Result<bool, EditDocumentError> {
        self.inner.set_table_placement(table, placement)
    }

    /// The plain fill every cell of a table shares; `None` when no cell has a fill.
    pub fn table_fill(&self, table: TableAddress) -> Result<Option<[u8; 3]>, EditDocumentError> {
        self.inner.table_fill(table)
    }

    /// 표/셀 속성's 배경: one plain fill (or none) on every cell, keeping their lines.
    pub fn set_table_fill(&mut self, table: TableAddress, color: Option<[u8; 3]>) -> Result<bool, EditDocumentError> {
        self.inner.set_table_fill(table, color)
    }

    /// 무늬 over the fill every cell of a table shares: (모양 1 가로줄 … 6 격자, 무늬 색).
    pub fn table_fill_pattern(&self, table: TableAddress) -> Result<Option<(u8, [u8; 3])>, EditDocumentError> {
        self.inner.table_fill_pattern(table)
    }

    /// 표/셀 속성's 배경 with 무늬: a face colour and a pattern over it on every cell.
    pub fn set_table_fill_pattern(
        &mut self, table: TableAddress, color: Option<[u8; 3]>, pattern: Option<(u8, [u8; 3])>,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_table_fill_pattern(table, color, pattern)
    }

    /// The two-colour gradation every cell of a table shares (표/셀 속성's 그러데이션).
    pub fn table_fill_gradient(&self, table: TableAddress) -> Result<Option<TableGradient>, EditDocumentError> {
        self.inner.table_fill_gradient(table)
    }

    /// Gives every cell of a table the same two-colour gradation; false when they had it.
    pub fn set_table_fill_gradient(&mut self, table: TableAddress, gradient: TableGradient) -> Result<bool, EditDocumentError> {
        self.inner.set_table_fill_gradient(table, gradient)
    }

    /// The picture every cell of a table shows: (채우기 유형 index, its PNG or JPEG bytes).
    pub fn table_fill_picture(&self, table: TableAddress) -> Result<Option<(u8, Vec<u8>)>, EditDocumentError> {
        self.inner.table_fill_picture(table)
    }

    /// Gives every cell of a table one PNG or JPEG picture (or keeps the one they show, for
    /// `None`) placed by 채우기 유형 `mode`; false when they already had it.
    pub fn set_table_fill_picture(&mut self, table: TableAddress, picture: Option<&[u8]>, mode: u8) -> Result<bool, EditDocumentError> {
        self.inner.set_table_fill_picture(table, picture, mode)
    }

    /// 번호 종류 of a body table: 0 없음, 1 그림, 2 표, 3 수식.
    pub fn table_numbering(&self, table: TableAddress) -> Result<u8, EditDocumentError> {
        self.inner.table_numbering(table)
    }

    /// Sets 번호 종류 of a body table; false when it already had it.
    pub fn set_table_numbering(&mut self, table: TableAddress, kind: u8) -> Result<bool, EditDocumentError> {
        self.inner.set_table_numbering(table, kind)
    }

    pub fn cell_vertical_alignment(&self, target: CellParagraph) -> Result<CellVerticalAlignment, EditDocumentError> {
        self.inner.cell_vertical_alignment(target)
    }

    pub fn set_cell_vertical_alignment(&mut self, target: CellParagraph, alignment: CellVerticalAlignment) -> Result<bool, EditDocumentError> {
        self.inner.set_cell_vertical_alignment(target, alignment)
    }

    pub fn cell_alignment(&self, target: CellParagraph) -> Result<ParagraphAlignment, EditDocumentError> {
        self.inner.cell_alignment(target)
    }

    pub fn set_cell_alignment(&mut self, target: CellParagraph, alignment: ParagraphAlignment) -> Result<bool, EditDocumentError> {
        self.inner.set_cell_alignment(target, alignment)
    }

    pub fn cell_paragraph_geometry(&self, target: CellParagraph) -> Result<ParagraphGeometry, EditDocumentError> {
        self.inner.cell_paragraph_geometry(target)
    }

    pub fn set_cell_paragraph_margins(&mut self, target: CellParagraph, left: i32, right: i32) -> Result<bool, EditDocumentError> {
        self.inner.set_cell_paragraph_margins(target, left, right)
    }

    /// Adjusts the existing margins of an adjacent pair in a supported direct table atomically.
    pub fn set_cell_paragraph_indent(&mut self, target: CellParagraph, indent: i32) -> Result<bool, EditDocumentError> {
        self.inner.set_cell_paragraph_indent(target, indent)
    }

    pub fn adjust_adjacent_cell_paragraph_margins(
        &mut self, targets: [CellParagraph; 2], left_delta: i32, right_delta: i32,
    ) -> Result<bool, EditDocumentError> {
        self.inner.adjust_adjacent_cell_paragraph_margins(targets, left_delta, right_delta)
    }

    pub fn cell_centered(&self, target: CellParagraph) -> Result<bool, EditDocumentError> {
        self.inner.cell_centered(target)
    }

    pub fn center_cell_paragraph(&mut self, target: CellParagraph) -> Result<bool, EditDocumentError> {
        self.inner.center_cell_paragraph(target)
    }

    pub fn cell_character_format(&self, target: CellParagraph, property: CellCharacterFormat) -> Result<CellCharacterFormat, EditDocumentError> {
        self.inner.cell_character_format(target, property)
    }

    pub fn set_cell_character_format(&mut self, target: CellParagraph, value: CellCharacterFormat) -> Result<bool, EditDocumentError> {
        self.inner.set_cell_character_format(target, value)
    }

    pub fn cell_bold(&self, target: CellParagraph) -> Result<bool, EditDocumentError> {
        self.inner.cell_bold(target)
    }

    pub fn set_cell_bold(&mut self, target: CellParagraph, bold: bool) -> Result<bool, EditDocumentError> {
        self.inner.set_cell_bold(target, bold)
    }

    pub fn cell_paragraph_text(&self, paragraph: CellParagraph) -> Result<&str, ReadDocumentError> {
        self.inner.cell_paragraph_text(paragraph)
    }

    /// The fields of a table cell's paragraph in order (empty when it holds none). Typing,
    /// Enter, BackSpace and Delete work around them as Hangul 2024 does (12-17).
    pub fn cell_fields(&self, paragraph: CellParagraph) -> Result<Vec<CellField>, ReadDocumentError> {
        self.inner.cell_fields(paragraph)
    }

    /// 지움 for the field the caret steps over right before (`back`, BackSpace) or after
    /// (Delete) the cell caret: the field goes with its text as one edit, and the caret stands
    /// where it began.
    pub fn delete_cell_field(&mut self, at: CellTextPosition, back: bool) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.delete_cell_field(at, back)
    }

    /// Typing with the cell caret inside the edge of a 누름틀 or 하이퍼링크 (Hangul 2024 has a
    /// caret place inside and outside each edge, 12-17): inside the start of the field beginning
    /// at the caret (`at_start`) or the end of the one ending there; the text becomes the
    /// field's. Gives the caret after it.
    pub fn type_into_cell_field(&mut self, at: CellTextPosition, at_start: bool, text: &str) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.type_into_cell_field(at, at_start, text)
    }

    /// Tests for a cell origin in the exact table ownership path.
    pub fn contains_cell_at(&self, root: TableAddress, owners: &[NestedTableOwner], row: u16, column: u16) -> bool {
        self.inner.view_cell(root, owners, row, column).is_some()
    }

    /// Identifies a canonical horizontal merge for structural selection.
    pub fn has_horizontal_cell_span_at(&self, root: TableAddress, owners: &[NestedTableOwner], row: u16, column: u16) -> bool {
        self.inner.view_cell(root, owners, row, column)
            .is_some_and(|cell| cell.row_span == 1 && cell.col_span > 1)
    }

    /// Reads a plain cell paragraph for caret validation without editing the document.
    pub fn cell_paragraph_text_at(
        &self, root: TableAddress, owners: &[NestedTableOwner], row: u16, column: u16, paragraph: usize,
    ) -> Result<&str, ReadDocumentError> {
        // A merged cell takes the caret as any cell, named by its first row and column (Hangul
        // 2024, 12-17).
        self.inner.view_cell(root, owners, row, column)
            .and_then(|cell| cell.paragraphs.get(paragraph))
            // A paragraph with 글자 겹치기 only takes the caret too; its text is what is typed
            // around them.
            .filter(|paragraph| paragraph.controls.is_empty() || rhwp::paragraph_holds_only_overlaps(paragraph)
                // In a table inside a cell, 각주/미주 marks too (12-18).
                || (!owners.is_empty() && rhwp::paragraph_holds_notes(paragraph)))
            .map(|paragraph| paragraph.text.as_str())
            .ok_or(ReadDocumentError::ParagraphNotFound)
    }

    pub fn read_cell_text(&self, range: CellTextRange) -> Result<String, ReadDocumentError> {
        self.cell_paragraph_text(range.paragraph)?
            .get(range.bytes)
            .map(str::to_owned)
            .ok_or(ReadDocumentError::InvalidRange)
    }

    pub fn replace_cell_text(
        &mut self,
        range: CellTextRange,
        replacement: &str,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        self.inner.replace_cell_text(range, replacement)
    }

    /// Erases `range` of a table cell paragraph keeping a 각주/미주 mark at its start (the
    /// character after a mark erased, or a block chosen from its back side); marks inside the range
    /// go with it, as [`Self::replace_cell_text`] takes them.
    pub fn erase_cell_text_after_marks(&mut self, range: CellTextRange) -> Result<AppliedCellEdit, EditDocumentError> {
        self.inner.erase_cell_text_after_marks(range)
    }

    /// [`Self::erase_cell_text_after_marks`] typing `replacement` where the block was, after the
    /// mark kept at its start: a block chosen from a mark's back side typed over (12-18).
    pub fn replace_cell_text_after_marks(&mut self, range: CellTextRange, replacement: &str) -> Result<AppliedCellEdit, EditDocumentError> {
        self.inner.replace_cell_text_after_marks(range, replacement)
    }

    /// Enter in a plain table cell whose every paragraph is text: splits the caret's paragraph
    /// and returns the start of the new paragraph after it, as Hangul 2024 does. A 덧말 at the
    /// caret goes into the new paragraph unless the caret is on its back side (`after_ruby`).
    pub fn split_cell_paragraph(&mut self, at: CellTextPosition, after_ruby: bool) -> Result<CellTextPosition, EditDocumentError> {
        self.inner.split_cell_paragraph(at, after_ruby)
    }

    /// Replaces the ordered text from `start` to `end` in one such cell, joining the paragraphs
    /// between them (BackSpace or Delete at a paragraph edge, a block across paragraphs).
    pub fn replace_cell_span(
        &mut self, start: CellTextPosition, end: CellTextPosition, replacement: &str,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        self.inner.replace_cell_span(start, end, replacement)
    }

    pub fn apply(&mut self, edit: DocumentEdit<'_>) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.apply(edit)
    }

    /// Splits a plain body paragraph at the UTF-8 caret and starts the new
    /// paragraph on the next physical page. The resulting caret is at its start.
    pub fn insert_page_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.insert_page_break(at)
    }

    /// Verifies one complete interior body page for explicit removal.
    pub fn page_hide_target(&self, page: u32) -> Result<PageHideTarget, EditDocumentError> {
        self.inner.page_hide_target(page)
    }

    pub fn set_page_hide_flags(&mut self, page: u32, target: &PageHideTarget, flags: PageHideFlags)
        -> Result<bool, EditDocumentError>
    {
        self.inner.set_page_hide_flags(page, target, flags)
    }


    /// Identify the complete body paragraph eligible for original-paper capture.
    pub fn body_page_paper_source(&self, page: u32) -> Result<BodyParagraph, EditDocumentError> {
        self.inner.body_page_paper_source(page)
    }

    /// Preview insertion of a different-paper body page after the exact target page.
    pub fn preview_body_page_paper_paste(
        &self, source: &Self, source_page: u32, target_page: u32,
    ) -> Result<BodyPagePaperPaste, EditDocumentError> {
        self.inner.preview_body_page_paper_paste(&source.inner, source_page, target_page)
    }

    /// Revalidate the full preview and apply the insertion atomically.
    pub fn apply_body_page_paper_paste(
        &mut self, source: &Self, source_page: u32, approved: &BodyPagePaperPaste,
    ) -> Result<TextPosition, EditDocumentError> {
        self.inner.apply_body_page_paper_paste(&source.inner, source_page, approved)
    }
    pub fn preview_body_page_removal(&self, page: u32) -> Result<BodyPageRemoval, EditDocumentError> {
        self.inner.preview_body_page_removal(page)
    }

    pub fn remove_body_page(&mut self, page: u32, approved: &BodyPageRemoval) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.remove_body_page(page, approved)
    }

    pub fn can_remove_empty_section(&self, caret: TextPosition) -> bool {
        self.inner.can_remove_empty_section(caret)
    }

    /// Removes one compatible, empty interior or final section at the exact body caret.
    pub fn remove_empty_section(&mut self, caret: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.remove_empty_section(caret)
    }

    /// Fingerprint the original adjacent sections and their physical body boundary.
    pub fn section_merge_fingerprint(&self, right: usize) -> Result<[u8; 32], EditDocumentError> {
        self.inner.section_merge_fingerprint(right)
    }

    /// Merges an eligible body section into its preceding section.
    /// The preceding section's settings are kept and the caret is at the join.
    pub fn merge_section_boundary(&mut self, right_section: usize) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.merge_section_boundary(right_section)
    }

    pub fn can_insert_page_break(&self, at: TextPosition) -> bool {
        self.inner.can_insert_page_break(at)
    }

    /// Splits a body paragraph in a multi-column region and starts the rest in the next column.
    pub fn insert_column_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.insert_column_break(at)
    }

    pub fn can_insert_column_break(&self, at: TextPosition) -> bool {
        self.inner.can_insert_column_break(at)
    }

    /// Equal-width column count and gap (HWPUNIT) of the column region holding a body paragraph.
    pub fn region_columns_at(&self, at: BodyParagraph) -> Result<(u8, PageLength), EditDocumentError> {
        self.inner.region_columns_at(at)
    }

    /// Splits a body paragraph and starts a new equal-width column region with the rest.
    pub fn insert_multi_column_break(
        &mut self, at: TextPosition, count: u8, gap: PageLength,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.insert_multi_column_break(at, count, gap)
    }

    pub fn can_insert_multi_column_break(&self, at: TextPosition) -> bool {
        self.inner.can_insert_multi_column_break(at)
    }

    /// Splits inside a plain body paragraph and starts a new section with the
    /// current section's page setup. The resulting caret is at the new start.
    /// Read-only fingerprint of the exact section accepted by manual section splitting.
    pub fn section_break_fingerprint(&self, at: TextPosition) -> Result<[u8; 32], EditDocumentError> {
        self.inner.section_break_fingerprint(at)
    }

    /// Splits inside a plain body paragraph and starts a new section with the
    /// current section's page setup. The resulting caret is at the new start.
    pub fn insert_section_break(&mut self, at: TextPosition) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.insert_section_break(at)
    }

    /// Atomically replace nonempty, disjoint UTF-8 ranges in editable body
    /// paragraphs. Every range refers to the document before the first edit.
    /// The return value counts ranges whose text changed.
    pub fn replace_body_text_ranges(
        &mut self,
        ranges: &[TextRange],
        replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        self.inner.replace_body_text_ranges(ranges, replacement)
    }

    pub fn replace_cell_ranges(
        &mut self, ranges: &[CellTextRange], replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        self.inner.replace_cell_ranges(ranges, replacement)
    }

    pub fn nested_cell_sources(&self) -> impl Iterator<Item = (NestedCellAddress, &str)> + '_ {
        self.inner.nested_cell_sources()
    }

    pub fn cell_search_fragments(&self, range: &CellTextRange) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        self.inner.cell_search_fragments(range)
    }

    /// Resolve a verified, visible horizontal body line on the given page.
    pub fn body_line_range(&self, page: u32, at: TextPosition) -> Option<std::ops::Range<usize>> {
        self.inner.body_line_range(page, at)
    }

    /// The unrounded width in DIPs from a body paragraph's first-line start to a position on
    /// that line, when the line is plain horizontal text (caret rectangles round x to 0.1 DIP).
    pub fn first_line_advance(&self, page: u32, at: TextPosition) -> Option<f64> {
        self.inner.first_line_advance(page, at)
    }

    /// Resolve the first or last complete ordinary body line in a page-local viewport.
    pub fn viewport_body_line(
        &self, page: u32, viewport: Rect, end: bool,
    ) -> Option<(TextPosition, usize, Option<CaretRect>)> {
        self.inner.viewport_body_line(page, viewport, end)
    }

    /// Return the visible source line and its wrapped trailing caret, when verified.
    pub fn visible_body_line_end(
        &self, page: u32, at: TextPosition,
    ) -> Option<(std::ops::Range<usize>, Option<CaretRect>)> {
        self.inner.visible_body_line_end(page, at)
    }

    pub fn body_span_fragments(
        &self, page: u32, start: TextPosition, end: TextPosition,
    ) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        self.inner.body_span_fragments(page, start, end)
    }

    /// Reads the exact plain source of a same-section body selection, with CRLF between paragraphs.
    pub fn body_span_plain_text(&self, start: TextPosition, end: TextPosition) -> Result<String, EditDocumentError> {
        self.inner.body_span_plain_text(start, end)
    }

    /// Copies the selected text only if Unicode can represent it and one body edit can join the range.
    pub fn body_span_cut_text(&self, start: TextPosition, end: TextPosition) -> Result<String, EditDocumentError> {
        self.inner.body_span_cut_text(start, end)
    }

    /// Validates ordered endpoints in different sections for read-only body text and highlighting.
    pub fn read_body_section_span(
        &self, start: TextPosition, end: TextPosition,
    ) -> Result<ReadBodySectionSpan<'_>, EditDocumentError> {
        self.inner.read_body_section_span(start, end)
    }

    pub fn nested_cell_search_fragments(&self, range: &NestedCellRange) -> Result<Vec<CellSearchFragment>, EditDocumentError> {
        self.inner.nested_cell_search_fragments(range)
    }

    /// Reads the inherited paragraph style of one uniquely owned depth-one nested cell.
    pub fn nested_leaf_style_alignment(
        &self, address: &NestedCellAddress, id: u8,
    ) -> Result<(u16, ParagraphAlignment), EditDocumentError> {
        self.inner.nested_leaf_style_alignment(address, id)
    }

    /// Stages and verifies an alignment-only change to the reviewed nested cell's style.
    pub fn set_nested_leaf_style_alignment(
        &mut self, address: &NestedCellAddress, id: u8, shape: u16, alignment: ParagraphAlignment,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_nested_leaf_style_alignment(address, id, shape, alignment)
    }

    pub fn nested_cell_text(&self, address: &NestedCellAddress) -> Result<&str, EditDocumentError> {
        self.inner.nested_cell_text(address)
    }

    /// Reads a fully visible, plain, single-line caption of the nested table, at any
    /// depth, that owns the specified cell and is rendered on the specified page.
    pub fn read_nested_table_caption(
        &self, page: u32, address: &NestedCellAddress,
    ) -> Result<&str, EditDocumentError> {
        self.inner.read_nested_table_caption(page, address)
    }

    /// Replaces a proven centered upper caption while preserving its page projection.
    pub fn replace_nested_top_caption(
        &mut self, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.replace_nested_vertical_caption(page, address, source, replacement, NestedVerticalCaption::Top)
    }

    /// Replaces a proven centered lower caption while preserving its page projection.
    pub fn replace_nested_bottom_caption(
        &mut self, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.replace_nested_vertical_caption(page, address, source, replacement, NestedVerticalCaption::Bottom)
    }

    pub fn replace_nested_vertical_caption(
        &mut self, page: u32, address: &NestedCellAddress, source: &str, replacement: &str, direction: NestedVerticalCaption,
    ) -> Result<bool, EditDocumentError> {
        self.replace_positioned_nested_caption(page, address, source, replacement, NestedCaptionDirection::Vertical(direction))
    }

    pub fn read_nested_vertical_caption(
        &self, page: u32, address: &NestedCellAddress, direction: NestedVerticalCaption,
    ) -> Result<&str, EditDocumentError> {
        self.read_positioned_nested_caption(page, address, NestedCaptionDirection::Vertical(direction))
    }

    pub fn replace_positioned_nested_caption(
        &mut self, page: u32, address: &NestedCellAddress, source: &str, replacement: &str, direction: NestedCaptionDirection,
    ) -> Result<bool, EditDocumentError> {
        self.inner.replace_positioned_nested_caption(page, address, source, replacement, direction)
    }

    pub fn read_positioned_nested_caption(
        &self, page: u32, address: &NestedCellAddress, direction: NestedCaptionDirection,
    ) -> Result<&str, EditDocumentError> {
        self.inner.read_positioned_nested_caption(page, address, direction)
    }

    pub fn prepare_nested_top_caption_removal(
        &self, page: u32, address: &NestedCellAddress,
    ) -> Result<NestedTopCaptionRemoval, EditDocumentError> {
        self.prepare_nested_vertical_caption_removal(page, address, NestedVerticalCaption::Top)
    }

    pub fn prepare_nested_vertical_caption_creation(
        &self, page: u32, address: &NestedCellAddress, direction: NestedVerticalCaption,
    ) -> Result<NestedVerticalCaptionCreation, EditDocumentError> {
        self.inner.prepare_nested_vertical_caption_creation(page, address, direction)
    }

    pub fn create_nested_vertical_caption(
        &mut self, page: u32, address: &NestedCellAddress, approval: NestedVerticalCaptionCreation, text: &str,
    ) -> Result<(), EditDocumentError> {
        self.inner.create_nested_vertical_caption(page, address, approval, text)
    }

    pub fn prepare_nested_vertical_caption_removal(
        &self, page: u32, address: &NestedCellAddress, direction: NestedVerticalCaption,
    ) -> Result<NestedTopCaptionRemoval, EditDocumentError> {
        self.inner.prepare_nested_vertical_caption_removal(page, address, direction)
    }

    pub fn remove_nested_vertical_caption(
        &mut self, page: u32, address: &NestedCellAddress, approval: NestedTopCaptionRemoval,
    ) -> Result<(), EditDocumentError> {
        self.inner.remove_nested_vertical_caption(page, address, approval)
    }

    pub fn remove_nested_top_caption(
        &mut self, page: u32, address: &NestedCellAddress, approval: NestedTopCaptionRemoval,
    ) -> Result<(), EditDocumentError> {
        if !approval.is_top() { return Err(EditDocumentError::InvalidRange); }
        self.remove_nested_vertical_caption(page, address, approval)
    }

    pub fn read_nested_top_caption_for_end_edit(&self, page: u32, address: &NestedCellAddress) -> Result<&str, EditDocumentError> {
        self.inner.read_nested_top_caption_for_end_edit(page, address)
    }

    pub fn nested_top_caption_evidence(&self, page: u32, address: &NestedCellAddress) -> Result<NestedTopCaptionEvidence, EditDocumentError> {
        self.inner.nested_top_caption_evidence(page, address, false)
    }

    pub fn nested_top_hangul_caption_evidence(&self, page: u32, address: &NestedCellAddress) -> Result<NestedTopCaptionEvidence<1>, EditDocumentError> {
        self.inner.nested_top_caption_evidence(page, address, true)
    }

    pub fn change_nested_top_caption_end(
        &mut self, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.change_nested_top_caption_end(page, address, source, replacement)
    }

    pub fn nested_bottom_caption_evidence(
        &self, page: u32, address: &NestedCellAddress,
    ) -> Result<NestedBottomCaptionEvidence, EditDocumentError> {
        self.inner.nested_bottom_caption_evidence(page, address)
    }

    pub fn change_nested_bottom_caption_end(
        &mut self, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.change_nested_bottom_caption_end(page, address, source, replacement)
    }

    pub fn change_nested_top_caption_hangul_end(
        &mut self, page: u32, address: &NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, EditDocumentError> {
        self.inner.change_nested_top_caption_hangul_end(page, address, source, replacement)
    }

    pub fn delete_cell_word(
        &mut self, address: &NestedCellAddress, bytes: Option<Range<usize>>, join_next: bool,
    ) -> Result<Option<usize>, EditDocumentError> {
        self.inner.delete_cell_word(address, bytes, join_next)
    }

    pub fn replace_nested_cell_ranges(
        &mut self, ranges: &[NestedCellRange], replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        self.inner.replace_nested_cell_ranges(ranges, replacement)
    }

    /// Typing in a nested table's cell: `bytes` (empty to insert) of the cell paragraph at
    /// `address` becomes `replacement`. Returns the caret byte after the new text.
    pub fn type_nested_cell_text(
        &mut self, address: &NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        self.inner.type_nested_cell_text(address, bytes, replacement)
    }

    /// [`Self::type_nested_cell_text`] keeping a 각주/미주 mark at the start of `bytes`: for the
    /// character after a mark erased (BackSpace or Delete there) or a block chosen from a mark's
    /// back side. A mark inside `bytes` still goes with them.
    pub fn type_nested_cell_text_after_marks(
        &mut self, address: &NestedCellAddress, bytes: Range<usize>, replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        self.inner.type_nested_cell_text_with(address, bytes, replacement, false)
    }

    /// Capture the expected result of a two-line paste at the last body caret.
    pub fn review_final_two_line_paste(
        &self, caret: TextPosition, lines: [&str; 2],
    ) -> Result<FinalTwoLinePasteEvidence, EditDocumentError> {
        self.inner.review_final_two_line_paste(caret, lines)
    }

    /// Check the result after paste, including after opening a same-format copy.
    pub fn verify_final_two_line_paste(
        &self, evidence: &FinalTwoLinePasteEvidence,
    ) -> Result<(), EditDocumentError> {
        self.inner.verify_final_two_line_paste(evidence)
    }

    pub fn paste_body(
        &mut self, start: TextPosition, end: TextPosition, paragraphs: &[&str],
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.paste_body(start, end, paragraphs)
    }

    /// Get selection-relative UTF-8 ranges whose weight is representable in clipboard HTML.
    pub fn text_cut_bold_runs(
        &self, range: ClipboardTextRange,
    ) -> Result<Vec<std::ops::Range<usize>>, EditDocumentError> {
        self.inner.text_cut_bold_runs(range)
    }

    /// Replace one plain body range with text and explicit weight as a single edit.
    pub fn paste_inline_body(
        &mut self, range: TextRange, runs: &[(&str, bool)],
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.paste_inline_body(range, runs)
    }

    /// Require matching existing paragraph-shape and named-style references in this document.
    pub fn matching_cross_document_body_weight_copy_format(
        &self, source: &Self, origin: BodyParagraph, target: BodyParagraph,
    ) -> Result<bool, EditDocumentError> {
        self.inner.matching_cross_document_body_weight_copy_format(&source.inner, origin, target)
    }

    pub fn matching_body_weight_copy_format(
        &self, source: BodyParagraph, target: BodyParagraph,
    ) -> Result<bool, EditDocumentError> {
        self.inner.matching_body_weight_copy_format(source, target)
    }

    /// Set weight or slant in a plain body paragraph's UTF-8 range.
    /// Empty and already-matching selections preserve the document.
    pub fn set_body_character_format(
        &mut self,
        range: TextRange,
        format: CharacterFormat,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_character_format(range, format)
    }

    /// Checks the stored character shape across a UTF-8 body range.
    pub fn body_range_has_single_character_shape(&self, range: TextRange) -> Result<bool, EditDocumentError> {
        self.inner.body_range_has_single_character_shape(range)
    }

    /// Read the effective format of the character at this UTF-8 boundary.
    /// At paragraph end, use the preceding character. In an empty paragraph,
    /// use the paragraph's inherited character format.
    pub fn body_character_format_at(
        &self,
        position: TextPosition,
    ) -> Result<BodyCharacterFormat, CharacterFormatQueryError> {
        self.inner.body_character_format_at(position)
    }

    /// Enable or remove the supported single underline in a plain body range.
    /// Ranges containing an imported `Other` underline are rejected unchanged.
    pub fn set_body_underline(
        &mut self,
        range: TextRange,
        enabled: bool,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_underline(range, enabled)
    }

    /// Read the effective underline at a UTF-8 position using the same boundary
    /// and inheritance rules as [`Document::body_character_format_at`].
    pub fn body_underline_at(
        &self,
        position: TextPosition,
    ) -> Result<BodyUnderline, CharacterFormatQueryError> {
        self.inner.body_underline_at(position)
    }

    /// Read a plain strike state; None denotes a complex or noncanonical line.
    pub fn body_strike_at(&self, at: TextPosition) -> Result<Option<bool>, CharacterFormatQueryError> {
        self.inner.body_strike_at(at)
    }

    pub fn set_body_strike(&mut self, range: TextRange, enabled: bool) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_strike(range, enabled)
    }

    /// Read RGB plus the reserved high byte of the stored color.
    pub fn body_text_color_at(&self, at: TextPosition) -> Result<[u8; 4], CharacterFormatQueryError> {
        self.inner.body_text_color_at(at)
    }

    pub fn set_body_text_color(&mut self, range: TextRange, rgb: [u8; 3]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_text_color(range, rgb)
    }

    /// The 형광펜 shade behind body text ([255, 255, 255] means none).
    pub fn body_shade_color_at(&self, at: TextPosition) -> Result<[u8; 4], CharacterFormatQueryError> {
        self.inner.body_shade_color_at(at)
    }

    /// 금칙 문자 사용자 설정: the characters no line may start with and those no line may end
    /// with, for every document laid out on this thread from now on; `None` keeps the
    /// built-in 기본 값. A document opened while the lists are set lays out again the stored
    /// lines that go against them; for documents already open, see
    /// [`Document::apply_line_break_rule`].
    pub fn set_line_break_forbidden(lists: Option<(&str, &str)>) {
        ::rhwp::renderer::composer::set_custom_line_break_forbidden(lists);
    }

    /// Whether a stored line of the body or of a body table's cells goes against the 금칙 문자
    /// 사용자 설정 set on this thread; always false under the built-in lists.
    pub fn breaks_line_break_rule(&self) -> bool {
        self.inner.breaks_line_break_rule()
    }

    /// Lays out again, as an edit would, each paragraph whose stored lines go against the 금칙
    /// 문자 사용자 설정 set on this thread; lines the rule allows keep their stored breaks.
    /// Returns how many paragraphs changed.
    pub fn apply_line_break_rule(&mut self) -> usize {
        self.inner.apply_line_break_rule()
    }

    /// Sets the 형광펜 shade behind body text; white removes it.
    pub fn set_body_shade_color(&mut self, range: TextRange, rgb: [u8; 3]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_shade_color(range, rgb)
    }

    /// XML 문서: the schema streams the document carries, if it is an XML form.
    pub fn xml_form_streams(&self) -> Option<XmlFormStreams> {
        self.inner.xml_form_streams()
    }

    /// XML 문서: every 누름틀 of the body, its tables and text boxes, in document order.
    pub fn xml_form_fields(&self) -> Vec<XmlFormField> {
        self.inner.xml_form_fields()
    }

    /// XML 문서: applies `edits` in order as one change, or nothing.
    pub fn edit_xml_form(&mut self, edits: &[XmlFormEdit]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.edit_xml_form(edits)
    }

    /// The body in reading order, for 점자로 바꾸기 and DAISY로 저장하기.
    pub fn reading_content(&self) -> ReadingContent {
        self.inner.reading_content()
    }

    /// DAISY 스타일 가져오기: adds the styles the document lacks; returns how many.
    pub fn add_reading_styles(&mut self, styles: &[ReadingStyle]) -> Result<usize, EditDocumentError> {
        self.inner.add_reading_styles(styles)
    }

    /// Links body text to `uri` in 하이퍼링크 글자 모양: `colour`, a matching underline when
    /// `underline`, and a `shade` behind it, in one edit.
    /// 문서 연결: the next document's path, as the file names it; `None` without a link.
    pub fn linked_document(&self) -> Option<String> {
        self.inner.linked_document()
    }

    /// 문서 연결: links to `path` (`None` or blank removes it) as one undo step. HWPX keeps the
    /// link in `linkinfo`, HWP in its `_LinkDoc` stream, as Hangul 2024 reads them.
    pub fn set_linked_document(&mut self, path: Option<&str>) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_linked_document(path)
    }

    /// 호환 문서: the program the document keeps compatible with (한글 문서 when the file names none).
    pub fn compatible_program(&self) -> CompatibleProgram {
        self.inner.compatible_program()
    }

    /// 호환 문서: chooses `program`, with the layout switches Hangul 2024 saves for it, as one
    /// undo step. HWP keeps it in DocInfo `COMPATIBLE_DOCUMENT`/`LAYOUT_COMPATIBILITY`, HWPX in
    /// `hh:compatibleDocument`.
    pub fn set_compatible_program(&mut self, program: CompatibleProgram) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_compatible_program(program)
    }

    /// 문서 정보 › 글꼴 정보: every font the document names.
    pub fn document_fonts(&self) -> Vec<DocumentFont> {
        self.inner.document_fonts()
    }

    /// 문서 정보 › 그림 정보: every picture file the document holds or links to.
    pub fn document_picture_files(&self) -> Vec<DocumentPictureFile> {
        self.inner.document_picture_files()
    }

    /// 문서 정보 › 사용자 지정: the document's own name and value pairs.
    pub fn custom_properties(&self) -> Vec<(String, String)> {
        self.inner.custom_properties()
    }

    /// Replaces the 사용자 지정 pairs as one undo step; HWP and HWPX both keep them.
    pub fn set_custom_properties(&mut self, properties: &[(String, String)]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_custom_properties(properties)
    }

    /// 한글 문서(*.hwp) 압축 저장 for the next HWP save; true when it changed. Not an edit.
    pub fn set_hwp_compression(&mut self, compressed: bool) -> bool {
        self.inner.set_hwp_compression(compressed)
    }

    /// 문서 정보 › 문서 요약: 제목, 주제, 지은이, 키워드, 설명 and 날짜, and whether they can
    /// change; `None` when the summary storage cannot be read.
    pub fn document_summary(&self) -> Option<DocumentSummary> {
        self.inner.document_summary()
    }

    /// Replaces 제목, 주제, 지은이, 키워드, 설명 and 날짜 as one undo step, in HWP's summary stream
    /// and HWPX's `content.hpf` alike; 문서 요약 fields show the new strings.
    pub fn set_document_summary(&mut self, values: &[String; 6]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_document_summary(values)
    }

    /// The 제목 Hangul 2024 gives a document saved with an empty 제목: the first body text up
    /// to a tab, line break or field, its leading blanks left out, at most 256 characters.
    pub fn summary_title_from_body(&self) -> String {
        self.inner.summary_title_from_body()
    }

    /// Stamps the summary as Hangul 2024 does on each save: 마지막 저장한 사람 `user`, the
    /// modified time `now` (FILETIME ticks, UTC) and, when the file has none, the created time.
    /// Not an undo step; true when something changed.
    pub fn stamp_save(&mut self, user: &str, now: u64) -> Result<bool, EditDocumentError> {
        self.inner.stamp_save(user, now)
    }

    /// Gives a document just made the created time `now` (FILETIME ticks, UTC). Not an undo step.
    pub fn stamp_created(&mut self, now: u64) -> Result<bool, EditDocumentError> {
        self.inner.stamp_created(now)
    }

    /// 사용자 정보 fields show 환경 설정's 사용자 정보 anew: each field whose command (`$UserName`,
    /// `$Company`, ...) `shown` lists shows that text on one line, wherever it stands. Not
    /// `changed` when every such field showed it already.
    pub fn refresh_user_info_fields(&mut self, shown: &[(String, String)]) -> Result<AppliedEdit, EditDocumentError> {
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let due = |command: &str| shown.iter().find(|entry| entry.0 == command).map(|entry| entry.1.clone());
        let changed = self.inner.refresh_user_info_fields(&due) > 0;
        Ok(AppliedEdit { changed, affected_from: first, insertion_end: None })
    }

    /// Gives linked text at `ranges` the look `colour`, an underline or none, and `shade` or
    /// none, in one edit (하이퍼링크 글자 모양's 문서 전체 적용, 열어 본 링크).
    pub fn restyle_hyperlinks(
        &mut self, ranges: &[TextRange], colour: [u8; 3], underline: bool, shade: Option<[u8; 3]>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.restyle_hyperlinks(ranges, colour, underline, shade)
    }

    pub fn insert_hyperlink_with_look(
        &mut self, range: TextRange, uri: &str, colour: [u8; 3], underline: bool, shade: Option<[u8; 3]>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.insert_hyperlink_with_look(range, uri, colour, underline, shade)
    }

    pub fn body_script_at(&self, at: TextPosition) -> Result<BodyScript, CharacterFormatQueryError> {
        self.inner.body_script_at(at)
    }

    pub fn set_body_script(&mut self, range: TextRange, script: BodyScript) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_script(range, script)
    }

    /// Turns off bold, italic, underline, strikethrough and scripts in one body range.
    pub fn set_plain_body_character_shape(&mut self, range: TextRange) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_plain_body_character_shape(range)
    }

    /// Read the effective base font size in hundredths of a point.
    pub fn body_font_size_at(&self, at: TextPosition) -> Result<i32, CharacterFormatQueryError> {
        self.inner.body_font_size_at(at)
    }

    /// Set a base font size from 1 through 200 points on a UTF-8 body range.
    pub fn set_body_font_size(&mut self, range: TextRange, size: i32) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_font_size(range, size)
    }

    /// Read the seven document-local font references at a UTF-8 body position.
    pub fn body_font_ids_at(&self, position: TextPosition) -> Result<[u16; 7], CharacterFormatQueryError> {
        self.inner.body_font_ids_at(position)
    }

    /// Returns the first run's font IDs and the language slots that differ anywhere in the range.
    pub fn body_font_range_ids(&self, range: TextRange) -> Result<([u16; 7], [bool; 7]), EditDocumentError> {
        self.inner.body_font_range_ids(range)
    }

    pub fn font_declarations(&self, language: usize) -> Result<Vec<(u16, String)>, EditDocumentError> {
        self.inner.font_declarations(language)
    }

    /// True only for an explicitly typed, non-embedded TTF declaration without extra face data.
    pub fn is_plain_ttf_font(&self, language: usize, id: u16) -> Result<bool, EditDocumentError> {
        self.inner.is_plain_ttf_font(language, id)
    }

    /// Apply confirmed representative fonts and append the missing plain TTF faces supported by this format.
    pub fn add_verified_ttf_to_body_fonts(
        &mut self, range: TextRange, names: [&str; 7], confirmed_ttf: [bool; 7],
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.add_verified_ttf_to_body_fonts(range, names, confirmed_ttf)
    }

    /// Apply existing font references without changing other character properties.
    pub fn set_body_font_ids(&mut self, range: TextRange, font_ids: [u16; 7]) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_font_ids(range, font_ids)
    }

    /// 글자 모양's 장평, 자간, 상대 크기 and 글자 위치 at a body position.
    pub fn body_character_metrics_at(&self, position: TextPosition) -> Result<BodyCharacterMetrics, CharacterFormatQueryError> {
        self.inner.body_character_metrics_at(position)
    }

    /// Sets 장평, 자간, 상대 크기 and 글자 위치 for every language slot over `range`.
    pub fn set_body_character_metrics(&mut self, range: TextRange, metrics: BodyCharacterMetrics) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_character_metrics(range, metrics)
    }

    /// 글자 모양's 확장 settings at a body position.
    pub fn body_character_effects_at(&self, position: TextPosition) -> Result<BodyCharacterEffects, CharacterFormatQueryError> {
        self.inner.body_character_effects_at(position)
    }

    /// Sets 글자 모양's 확장 settings over `range`.
    pub fn set_body_character_effects(&mut self, range: TextRange, effects: BodyCharacterEffects) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_character_effects(range, effects)
    }

    /// The solid 테두리 colour and the 배경 colour of body text, as 글자 모양's 테두리/배경 shows them.
    pub fn body_character_decoration_at(&self, position: TextPosition) -> Result<(Option<[u8; 3]>, Option<[u8; 3]>), CharacterFormatQueryError> {
        self.inner.body_character_decoration_at(position)
    }

    /// Gives body text a solid 테두리 and a 배경 colour; `None` removes each.
    pub fn set_body_character_decoration(
        &mut self, range: TextRange, border: Option<[u8; 3]>, fill: Option<[u8; 3]>,
    ) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_character_decoration(range, border, fill)
    }

    /// 글자 모양's 테두리/배경 of body text: each side's line, 면 색 and 무늬.
    pub fn body_character_frame_at(&self, position: TextPosition) -> Result<CharacterFrame, CharacterFormatQueryError> {
        self.inner.body_character_frame_at(position)
    }

    /// Gives body text this 테두리/배경, as one edit.
    pub fn set_body_character_frame(&mut self, range: TextRange, frame: CharacterFrame) -> Result<AppliedEdit, EditDocumentError> {
        self.inner.set_body_character_frame(range, frame)
    }

    /// Save document content and formatting. Dropped checkpoints are reclaimed
    /// on a subsequent edit or checkpoint creation.
    pub fn checkpoint(&mut self) -> Result<DocumentCheckpoint, CheckpointError> {
        let inner = self.inner.checkpoint()?;
        Ok(DocumentCheckpoint { inner })
    }

    /// Replace direct body text, using the returned undo checkpoint for rollback as well.
    pub fn replace_body_text_recorded(
        &mut self, range: TextRange, replacement: &str,
    ) -> Result<(AppliedEdit, DocumentCheckpoint), EditDocumentError> {
        let (edit, inner) = self.inner.replace_body_text_recorded(range, replacement)?;
        Ok((edit, DocumentCheckpoint { inner }))
    }

    /// Restore a checkpoint without consuming it.
    pub fn restore_checkpoint(&mut self, checkpoint: &DocumentCheckpoint) -> Result<(), CheckpointError> {
        self.inner.restore_checkpoint(&checkpoint.inner)
    }

    /// 변경 내용 추적: whether edits are recorded.
    pub fn tracking_on(&self) -> bool {
        self.inner.tracking_on()
    }

    pub fn set_tracking(&mut self, on: bool) {
        self.inner.set_tracking(on);
    }

    pub fn has_tracked_changes(&self) -> bool {
        self.inner.has_tracked_changes()
    }

    /// Carries tracked changes over the edit made since `checkpoint` and records it while
    /// tracking is on. On an error the document is as it was at the checkpoint.
    pub fn record_tracked_edit(
        &mut self, checkpoint: &DocumentCheckpoint, session: &TrackingSession,
    ) -> Result<(), EditDocumentError> {
        self.inner.record_tracked_edit(&checkpoint.inner, session)
    }

    pub fn tracking_view(&self) -> TrackingView {
        self.inner.tracking_view()
    }

    /// Shows the document with a part of its changes left out. Not an edit: what is saved stays.
    pub fn set_tracking_view(&mut self, view: TrackingView) -> Result<(), EditDocumentError> {
        self.inner.set_tracking_view(view)
    }

    /// 변경 내용 보호.
    pub fn tracking_protected(&self) -> bool {
        self.inner.tracking_protected()
    }

    pub fn tracking_password_matches(&self, password: &str) -> bool {
        self.inner.tracking_password_matches(password)
    }

    pub fn set_tracking_password(&mut self, password: Option<&str>) -> Result<(), EditDocumentError> {
        self.inner.set_tracking_password(password)
    }

    /// 변경 내용 적용 (`apply`) or 적용 안 함. Whether anything changed.
    pub fn resolve_tracked(&mut self, choice: &TrackingChoice, apply: bool) -> Result<bool, EditDocumentError> {
        self.inner.resolve_tracked(choice, apply)
    }

    pub fn tracked_changes(&self) -> Vec<TrackedChange> {
        self.inner.tracked_changes()
    }

    /// The byte past the shown deletion right behind (`back`) or in front of a body caret.
    pub fn past_tracked_deletion(&self, at: TextPosition, back: bool) -> Option<usize> {
        self.inner.past_tracked_deletion(Some(at.paragraph), None, at.byte, back)
    }

    /// The same for a caret in a table cell of the body.
    pub fn past_tracked_cell_deletion(&self, at: CellTextPosition, back: bool) -> Option<usize> {
        self.inner.past_tracked_deletion(None, Some(at.paragraph), at.byte, back)
    }

    /// 문서 비교: every difference from this document to `newer`.
    pub fn differences_to(&self, newer: &Document) -> Vec<DocumentDifference> {
        self.inner.differences_to(&newer.inner)
    }

    /// Page, left, top, right and height of the lines characters `start..end` at `place` cover.
    pub fn place_boxes(&self, place: &[usize], start: usize, end: usize) -> Vec<(u32, f64, f64, f64, f64)> {
        self.inner.place_boxes(place, start, end)
    }

    /// 문서 이력: the versions kept in the document, oldest first.
    pub fn kept_versions(&self) -> Vec<KeptVersion> {
        self.inner.kept_versions()
    }

    pub fn keep_version(&mut self, version: KeptVersion, format: DocumentFormat) -> Result<(), EncodeDocumentError> {
        self.inner.keep_version(version, format)
    }

    pub fn remove_version(&mut self, number: u32) -> bool {
        self.inner.remove_version(number)
    }

    pub fn set_version_auto_save(&mut self, on: bool) -> bool {
        self.inner.set_version_auto_save(on)
    }

    pub fn version_bytes(&self, number: u32) -> Option<Vec<u8>> {
        self.inner.version_bytes(number)
    }

    /// Immediately release the snapshot and invalidate its token.
    pub fn discard_checkpoint(&mut self, checkpoint: &DocumentCheckpoint) -> Result<(), CheckpointError> {
        self.inner.discard_checkpoint(&checkpoint.inner)
    }

    /// Resolve a body caret and project its page in one immutable document read.
    pub fn page_after_caret(
        &self, position: TextPosition, displayed: u32,
    ) -> Result<(Option<CaretRect>, PageLayout), LayoutDocumentError> {
        self.inner.page_after_caret(position, displayed)
    }

    pub fn layout(&self, range: PageRange) -> Result<PageLayout, LayoutDocumentError> {
        self.inner.layout(range)
    }

    /// Read source-validated visible body table cells, including nested and merged cells.
    pub fn project_table_cells(&self, range: PageRange) -> Result<Vec<TableCellPage>, LayoutDocumentError> {
        self.inner.project_table_cells(range)
    }

    /// Read a section's 제본.
    pub fn section_page_binding(&self, section: usize) -> Result<PageBinding, PageSetupError> {
        self.inner.section_page_binding(section)
    }

    /// Store 제본 for a run of sections. Returns false when nothing changed.
    pub fn set_section_range_page_binding(
        &mut self, sections: std::ops::Range<usize>, binding: PageBinding,
    ) -> Result<bool, PageSetupError> {
        self.inner.set_section_range_page_binding(sections, binding)
    }

    /// Read a section's 줄 격자 and 글자 격자.
    pub fn section_page_grid(&self, section: usize) -> Result<(i16, i16), PageSetupError> {
        self.inner.section_page_grid(section)
    }

    /// Store 줄 격자 and 글자 격자 for a run of sections. Returns false when nothing changed.
    pub fn set_section_range_page_grid(
        &mut self, sections: std::ops::Range<usize>, grid: (i16, i16),
    ) -> Result<bool, PageSetupError> {
        self.inner.set_section_range_page_grid(sections, grid)
    }


    /// Read the exact stored paper geometry of a zero-based section.
    pub fn section_page_setup(&self, section: usize) -> Result<SectionPageSetup, PageSetupError> {
        self.inner.section_page_setup(section)
    }

    pub fn section_line_numbers(&self, section: usize) -> Result<SectionLineNumbers, PageSetupError> {
        self.inner.section_line_numbers(section)
    }

    pub fn section_page_border_policy(&self, section: usize) -> Result<SectionPageBorderPolicy, PageSetupError> {
        self.inner.section_page_border_policy(section)
    }

    pub fn section_default_tab_spacing(&self, section: usize) -> Result<PageLength, PageSetupError> {
        self.inner.section_default_tab_spacing(section)
    }

    pub fn set_section_line_numbers(&mut self, section: usize, settings: SectionLineNumbers) -> Result<bool, PageSetupError> {
        self.inner.set_section_line_numbers(section, settings)
    }

    /// Whether a body paragraph is left out of 줄 번호 (현재 문단 건너뜀).
    pub fn paragraph_skips_line_numbers(&self, at: BodyParagraph) -> Result<bool, EditDocumentError> {
        self.inner.paragraph_skips_line_numbers(at)
    }

    /// 현재 문단 건너뜀 on or off for a run of one section's body paragraphs; false when they
    /// all are that way already.
    pub fn set_paragraphs_skip_line_numbers(
        &mut self, section: usize, paragraphs: std::ops::RangeInclusive<usize>, skip: bool,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_paragraphs_skip_line_numbers(section, paragraphs, skip)
    }

    pub fn set_section_page_border_policy(&mut self, section: usize, settings: SectionPageBorderPolicy) -> Result<bool, PageSetupError> {
        self.inner.set_section_page_border_policy(section, settings)
    }

    pub fn set_section_default_tab_spacing(
        &mut self, section: usize, spacing: PageLength,
    ) -> Result<bool, PageSetupError> {
        self.inner.set_section_default_tab_spacing(section, spacing)
    }

    /// 구역의 프레젠테이션 설정(한글 프레젠테이션 설정 창). 프레젠테이션 구역이 아니면 `None`.
    pub fn section_presentation(&self, section: usize) -> Result<Option<Presentation>, EditDocumentError> {
        self.inner.section_presentation(section)
    }

    /// 모든 구역의 프레젠테이션 설정, 구역 순서대로.
    pub fn presentation_sections(&self) -> Result<Vec<Option<Presentation>>, EditDocumentError> {
        self.inner.presentation_sections()
    }

    /// 프레젠테이션 배경 그림이나 효과음으로 포함된 BinData의 바이트.
    pub fn presentation_asset(&self, id: u16) -> Option<Vec<u8>> {
        self.inner.presentation_asset(id)
    }

    /// 구역 `sections`마다 같은 프레젠테이션 설정을 쓴다(`None`이면 프레젠테이션 구역을 없앤다).
    /// 새 배경 그림이나 효과음은 함께 문서에 포함한다. HWP·HWPX로 저장해 다시 열어도 같은지
    /// 확인하고, 아니면 되돌린다. 바뀐 것이 있으면 `Ok(true)`.
    pub fn set_presentation_sections(
        &mut self, sections: Range<usize>, value: Option<Presentation>, assets: &[PresentationAsset<'_>],
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_presentation_sections(sections, value, assets)
    }

    /// 구역 설정 창의 값: 시작 쪽·개체 번호, 첫 쪽 감추기, 빈 줄 감추기, 단 사이 간격.
    pub fn section_settings(&self, section: usize) -> Result<SectionSettings, EditDocumentError> {
        self.inner.section_settings(section)
    }

    /// 구역 설정을 쓴다. HWP·HWPX로 저장해 다시 열어도 같은지 확인하고, 아니면 되돌린다.
    pub fn set_section_settings(&mut self, section: usize, settings: SectionSettings) -> Result<bool, EditDocumentError> {
        self.inner.set_section_settings(section, settings)
    }

    /// 구역 설정의 적용 범위 '선택된 구역': 구역 `first..=last`마다 같은 설정을 쓴다. 모두
    /// 들어가거나 아무것도 바뀌지 않는다. 바뀐 것이 있으면 `Ok(true)`.
    pub fn set_selected_sections_settings(
        &mut self, first: usize, last: usize, settings: SectionSettings,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_selected_sections_settings(first..=last, settings)
    }

    /// 구역 설정의 적용 범위 '선택된 문자열': 한글처럼 블록 `start..end` 앞뒤에서 구역을 나눠
    /// 블록만의 구역을 만들고 그 구역에 설정을 쓴다. 그 구역의 처음을 돌려준다.
    pub fn set_selected_text_section_settings(
        &mut self, start: TextPosition, end: TextPosition, settings: SectionSettings,
    ) -> Result<TextPosition, EditDocumentError> {
        self.inner.set_selected_text_section_settings(start, end, settings)
    }

    /// 쪽 › 글자 방향 of a section, and whether its headers and footers are vertical with it.
    pub fn section_text_direction(&self, section: usize) -> Option<(TextDirection, bool)> {
        self.inner.section_text_direction(section)
    }

    /// 글자 방향 설정: writes the sections `scope` names in `direction`. Returns whether anything
    /// changed and the start of the section made for it, if one was.
    pub fn set_sections_text_direction(
        &mut self, scope: SectionDirectionScope, direction: TextDirection, vertical_headers: bool,
    ) -> Result<(bool, Option<TextPosition>), EditDocumentError> {
        self.inner.set_sections_text_direction(scope, direction, vertical_headers)
    }

    /// 셀 글자 방향 of the cell at the end of `address`.
    pub fn cell_text_direction(&self, address: &NestedCellAddress) -> Result<TextDirection, EditDocumentError> {
        self.inner.cell_text_direction(address)
    }

    pub fn set_cells_text_direction(
        &mut self, cells: &[NestedCellAddress], direction: TextDirection,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_cells_text_direction(cells, direction)
    }

    /// 글상자 글자 방향: `path` goes (control, cell, paragraph) through the tables holding the box,
    /// and ends at the box's control with cell and paragraph 0.
    pub fn text_box_text_direction(
        &self, anchor: BodyParagraph, path: &[(usize, usize, usize)],
    ) -> Result<TextDirection, EditDocumentError> {
        self.inner.text_box_text_direction(anchor, path)
    }

    pub fn set_text_box_text_direction(
        &mut self, anchor: BodyParagraph, path: &[(usize, usize, usize)], direction: TextDirection,
    ) -> Result<bool, EditDocumentError> {
        self.inner.set_text_box_text_direction(anchor, path, direction)
    }

    /// Returns the equal-width, left-to-right column count and gap in HWPUNIT.
    pub fn section_columns(&self, section: usize) -> Result<(u8, PageLength), PageSetupError> {
        self.inner.section_columns(section)
    }

    /// Whether a 구분선 is drawn between the section's columns.
    pub fn section_column_separator(&self, section: usize) -> Result<Option<(u8, u8, u32)>, PageSetupError> {
        self.inner.section_column_separator(section)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub fn section_column_direction(&self, section: usize) -> Result<u8, PageSetupError> {
        self.inner.section_column_direction(section)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub fn section_column_kind(&self, section: usize) -> Result<u8, PageSetupError> {
        self.inner.section_column_kind(section)
    }

    /// 개요 번호 모양: each outline level's format string and number format code.
    pub fn outline_scheme(&self) -> Result<[(String, u8); 7], EditDocumentError> {
        self.inner.outline_scheme()
    }

    /// Gives the outline levels new marks; `false` when they already are these.
    pub fn set_outline_scheme(&mut self, scheme: &OutlineScheme<'_>) -> Result<bool, EditDocumentError> {
        self.inner.set_outline_scheme(scheme)
    }

    /// Draws a thin solid 구분선 between the section's columns, or removes it.
    pub fn set_section_column_separator(&mut self, section: usize, line: Option<(u8, u8, u32)>) -> Result<bool, PageSetupError> {
        self.inner.set_section_column_separator(section, line)
    }

    /// 단 방향: 0 왼쪽부터, 1 오른쪽부터, 2 맞쪽.
    pub fn set_section_column_direction(&mut self, section: usize, direction: u8) -> Result<bool, PageSetupError> {
        self.inner.set_section_column_direction(section, direction)
    }

    /// 단 종류: 0 일반 단, 1 배분 단, 2 평행 단.
    pub fn set_section_column_kind(&mut self, section: usize, kind: u8) -> Result<bool, PageSetupError> {
        self.inner.set_section_column_kind(section, kind)
    }

    /// 단별 너비: each column's width and the gap after it, in HWPUNIT; the last gap is 0.
    pub fn section_column_widths(&self, section: usize) -> Result<Vec<(PageLength, PageLength)>, PageSetupError> {
        self.inner.section_column_widths(section)
    }

    /// Gives two or more columns widths of their own (단 너비 동일하게 off); the last gap is unused.
    pub fn set_section_column_widths(&mut self, section: usize, columns: &[(PageLength, PageLength)]) -> Result<bool, PageSetupError> {
        self.inner.set_section_column_widths(section, columns)
    }

    /// Sets equal-width, left-to-right columns in an eligible body section.
    pub fn set_section_columns(&mut self, section: usize, count: u8, gap: PageLength) -> Result<bool, PageSetupError> {
        self.inner.set_section_columns(section, count, gap)
    }

    /// Reads the basic text master shared by both odd and even pages.
    pub fn section_master_text(&self, section: usize) -> Result<Option<MasterPageText>, PageSetupError> {
        self.inner.section_master_text(section)
    }

    /// Sets the shared basic text master, or removes it when passed `None`.
    pub fn set_section_master_text(
        &mut self, section: usize, master: Option<&MasterPageText>,
    ) -> Result<bool, PageSetupError> {
        self.inner.set_section_master_text(section, master)
    }

    /// Returns the section's uniform page background as RGB, or no fill.
    /// Embeds a small RGB PNG as the first page's centered background in a simple section.
    /// The caller supplies the SHA-256 of bytes read from its approved source.
    pub fn set_section_png_background(
        &mut self, section: usize, bytes: &[u8], sha256: [u8; 32],
    ) -> Result<bool, PageSetupError> {
        self.inner.set_section_png_background(section, bytes, sha256)
    }

    /// Returns the embedded bytes' SHA-256 for matching centered first-page PNG backgrounds.
    pub fn section_png_background_sha256(&self, section: usize) -> Result<Option<[u8; 32]>, PageSetupError> {
        self.inner.section_png_background_sha256(section)
    }

    pub fn section_page_gradient(&self, section: usize, parity: Option<BackgroundParity>) -> Result<Option<PageGradient>, PageSetupError> {
        self.inner.section_page_gradient(section, parity)
    }

    pub fn set_section_page_gradient(&mut self, section: usize, parity: Option<BackgroundParity>, gradient: PageGradient) -> Result<bool, PageSetupError> {
        self.inner.set_section_page_gradient(section, parity, gradient)
    }

    /// Explicitly replaces supported gradient fills in the given section and parity.
    /// Existing solid or empty fills in the scope remain unchanged.
    pub fn replace_section_page_gradient(
        &mut self, section: usize, parity: Option<BackgroundParity>, color: Option<[u8; 3]>,
    ) -> Result<bool, PageSetupError> {
        self.inner.replace_section_page_gradient(section, parity, color)
    }

    pub fn section_solid_background(&self, section: usize) -> Result<Option<[u8; 3]>, PageSetupError> {
        self.inner.section_solid_background(section)
    }

    /// Reads the effective solid fill for one parity, including the common fallback.
    pub fn section_parity_background(&self, section: usize, parity: BackgroundParity) -> Result<Option<[u8; 3]>, PageSetupError> {
        self.inner.section_parity_background(section, parity)
    }

    /// Sets one parity's fill, leaving the common and opposite fills intact.
    /// `None` clears the fill for that parity, including any inherited color.
    pub fn set_section_parity_background(&mut self, section: usize, parity: BackgroundParity, color: Option<[u8; 3]>) -> Result<bool, PageSetupError> {
        self.inner.update_solid_background(section, Some(parity), color)
    }

    /// Sets or clears the solid background of all pages of one section.
    pub fn set_section_solid_background(
        &mut self, section: usize, color: Option<[u8; 3]>,
    ) -> Result<bool, PageSetupError> {
        self.inner.set_section_solid_background(section, color)
    }

    /// Applies one page setup atomically to every section that needs a change.
    /// Changes the zero-based, end-exclusive contiguous section range atomically.
    pub fn set_section_range_page_setup(&mut self, sections: Range<usize>, setup: SectionPageSetup) -> Result<bool, PageSetupError> {
        self.inner.set_section_range_page_setup(sections, setup)
    }

    pub fn set_all_section_page_setup(&mut self, setup: SectionPageSetup) -> Result<bool, PageSetupError> {
        self.inner.set_all_section_page_setup(setup)
    }

    /// Replace the page setup of one supported body section. Returns true when
    /// the stored geometry changed and can be saved with its existing content.
    pub fn set_section_page_setup(
        &mut self,
        section: usize,
        setup: SectionPageSetup,
    ) -> Result<bool, PageSetupError> {
        self.inner.set_section_page_setup(section, setup)
    }

    /// Look up the caret for a committed UTF-8 position in a plain body paragraph.
    pub fn caret_rect(&self, position: TextPosition) -> Result<CaretRect, CaretRectError> {
        self.inner.caret_rect(position)
    }

    /// Resolve the nearest text position for a page-local point in DIPs.
    /// Returns no body hit outside the sheet or in a different document story.
    pub fn hit_test_body(
        &self,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<TextPosition>, BodyHitTestError> {
        self.inner.hit_test_body(page_index, x, y)
    }

    /// Look up the page-local caret for a UTF-8 position in a supported cell paragraph.
    pub fn cell_caret_rect(&self, position: CellTextPosition) -> Result<CaretRect, CellGeometryError> {
        self.inner.cell_caret_rect(position)
    }

    /// Resolve the nearest text boundary inside the supported cell that contains
    /// this page-local DIP point. Returns no hit for other document stories.
    pub fn hit_test_cell(
        &self,
        page_index: u32,
        x: f64,
        y: f64,
    ) -> Result<Option<CellTextPosition>, CellGeometryError> {
        self.inner.hit_test_cell(page_index, x, y)
    }

    /// Return a print-profile PDF for a non-empty range without writing an output file.
    pub fn export_pdf(&self, range: PageRange) -> Result<Vec<u8>, PdfExportError> {
        self.inner.export_pdf(range)
    }

    /// As [`Self::export_pdf`], leaving out what 인쇄's 선택 사항 turn off: 그리기 개체 (1),
    /// 그림 개체 (2), 양식 개체 (4) and 형광펜 (8).
    pub fn export_print_pdf(&self, range: PageRange, omit: u8) -> Result<Vec<u8>, PdfExportError> {
        self.inner.export_print_pdf(range, omit)
    }

    /// The number printed on each page in page order, with 쪽 번호 매기기 and 새 번호로 시작
    /// applied; `None` when a page cannot be read.
    pub fn printed_page_numbers(&self) -> Option<Vec<u32>> {
        self.inner.printed_page_numbers()
    }

    /// Render zero-based document pages in the supplied order.
    /// The same pages made elsewhere: the job may run on another thread while the document is
    /// looked at or changed.
    pub fn pdf_pages_job(&self, pages: Vec<u32>) -> impl FnOnce() -> Result<Vec<u8>, PdfExportError> + Send + 'static {
        let mut copy = self.inner.output_copy();
        move || {
            if !copy.lay_out_output_copy() {
                return Err(PdfExportError::RenderFailed);
            }
            copy.preview_pdf_pages(&pages)
        }
    }

    /// [`Self::encode`] as a job for another thread, of the document as it is now; None when only
    /// the document itself can be written.
    pub fn encode_job(&self, format: DocumentFormat) -> Option<impl FnOnce() -> Result<Vec<u8>, EncodeDocumentError> + Send + 'static> {
        let mut copy = self.inner.encoding_copy()?;
        Some(move || {
            if !copy.lay_out_output_copy() {
                return Err(EncodeDocumentError::SerializationFailed);
            }
            copy.encode(format)
        })
    }

    /// The document as an HWPX file, also when HWPX cannot hold all of it, made on any thread.
    pub fn conversion_job(&self) -> impl FnOnce() -> Option<Vec<u8>> + Send + 'static {
        let mut copy = self.inner.output_copy();
        move || copy.lay_out_output_copy().then(|| copy.conversion_hwpx()).flatten()
    }

    pub fn preview_pdf_pages(&self, pages: &[u32]) -> Result<Vec<u8>, PdfExportError> {
        self.inner.preview_pdf_pages(pages)
    }

    /// Encode a complete in-memory document. The caller owns filesystem writes.
    pub fn encode(&self, format: DocumentFormat) -> Result<Vec<u8>, EncodeDocumentError> {
        self.inner.encode(format)
    }
}


/// Two distinct RGB endpoints and the HWP linear gradient angle in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageGradient {
    pub start: [u8; 3],
    pub end: [u8; 3],
    pub angle: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageGradientPaint {
    pub bounds: Rect,
    pub start: (f64, f64),
    pub end: (f64, f64),
    pub stops: Vec<(f64, [u8; 3])>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PagePngBackground {
    pub bounds: Rect,
    pub clip: Rect,
    pub png: Vec<u8>,
    /// Further places the same picture is painted (바둑판식 채우기), after `bounds`.
    pub repeats: Vec<Rect>,
}

pub use rhwp::page_hide::{PageHideFlags, PageHideTarget};
pub use rhwp::page_remove::BodyPageRemoval;

/// Read-only source identity for a single direct PNG and its complete body paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinglePngBodyPage {
    pub page: u32,
    pub owner: PictureAddress,
    pub text: String,
    pub anchor: TextPosition,
    pub embedded_resource_position: u16,
    pub picture: BodyPngPicture,
}
/// Validated source projection and document-local formatting for a read-only transfer.
#[derive(Debug, PartialEq)]
pub struct PortablePngBodyPage {
    format: DocumentFormat,
    source: SinglePngBodyPage,
    following_text: Option<String>,
    style: [u8; 32],
    paper: SectionPageSetup,
    projection: Page,
}

impl PortablePngBodyPage {
    /// Whether the bounded HWPX transfer has a second rowless body paragraph.
    pub fn is_two_paragraph(&self) -> bool {
        self.following_text.is_some()
    }
}

/// The exact stored SUM field and calculated value reviewed before an explicit refresh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredSumRefresh {
    pub field_id: u32,
    pub expression: String,
    pub stored: String,
    pub calculated: String,
    command: String,
    replacement_format: Option<String>,
}

/// Verified same-width calculation result for a new HWP copy.
#[derive(PartialEq, Eq)]
pub struct VerifiedHwpSumCopy {
    bytes: Vec<u8>,
    stored: String,
    calculated: String,
}

impl VerifiedHwpSumCopy {
    pub const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    pub fn stored(&self) -> &str { &self.stored }
    pub fn calculated(&self) -> &str { &self.calculated }
}

impl Document {
    /// Computes a new copy only when the live model exactly matches the original bound HWP.
    pub fn prepare_bound_hwp_sum_copy(
        &self, original: &[u8], target: CellParagraph,
    ) -> Result<VerifiedHwpSumCopy, EditDocumentError> {
        self.inner.prepare_bound_hwp_sum_copy(original, target).ok_or(EditDocumentError::UnsupportedContent)
    }
}

/// Opaque, document-local evidence for the narrow final two-line paste.
#[derive(Debug, PartialEq, Eq)]
pub struct FinalTwoLinePasteEvidence {
    target: BodyParagraph,
    source: String,
    lines: [String; 2],
    style_names: (String, String),
    direction: u8,
    source_shapes: Vec<u32>,
    insertion_shape_bytes: Vec<u8>,
    resolved_format: [u8; 32],
}
impl FinalTwoLinePasteEvidence {
    /// Format fingerprint for this reviewed source, independent of local shape IDs.
    pub fn resolved_format(&self) -> [u8; 32] { self.resolved_format }

    /// Portable review fields. Character shapes and document addresses remain local.
    pub fn source_style(&self) -> (&str, &str, &str, Option<bool>) {
        (
            &self.source, &self.style_names.0, &self.style_names.1,
            match self.direction { 1 => Some(false), 2 => Some(true), _ => None },
        )
    }
}

pub use rhwp::table_fragment::{PlainTableFragment, PreparedHwpxTableCut};
pub use rhwp::rectangle_fragment::{HwpxRectangleCutRejection, PlainRectangleFragment, PreparedHwpxRectangleCut};
pub use rhwp::page_number_position::{PageNumberLocation, PageNumberPlacement};
