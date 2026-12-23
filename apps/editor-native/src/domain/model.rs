/// Tab position in HWPUNIT (1/7200 inch) and the HWP alignment and leader codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphTabStop {
    pub position: u32,
    pub alignment: u8,
    pub leader: u8,
}

/// User tab stops and automatic edge tabs for one body paragraph.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParagraphTabs {
    pub stops: Vec<ParagraphTabStop>,
    pub auto_left: bool,
    pub auto_right: bool,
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
/// Basic attributes of a stored, document-local paragraph style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParagraphStyleBasics {
    pub id: u8,
    pub name: String,
    pub font_size: i32,
    pub bold: bool,
    pub italic: bool,
    pub alignment: &'static str,
}

/// Body paragraphs and next-style declarations that refer to a paragraph style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParagraphStyleOwners {
    pub body: Vec<Paragraph>,
    pub next_style_sources: Vec<u8>,
}

/// One border line of a page (쪽 테두리/배경): `kind` 0 없음, 1 실선 … 11 얇고 굵고 얇은 삼중선;
/// `width` 0 = 0.1 mm … 15 = 5 mm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageBorderLine {
    pub kind: u8,
    pub width: u8,
    pub color: [u8; 3],
}

/// 채우기 of a 쪽 테두리/배경 entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PageFill {
    /// 색 채우기 없음.
    #[default]
    None,
    /// 면 색 and an optional 무늬 (모양 1 가로줄 … 6 격자, 무늬 색).
    Colour { face: [u8; 3], pattern: Option<(u8, [u8; 3])> },
    Gradient(TableGradient),
}

/// 그림 of a 쪽 테두리/배경 entry, drawn over its 색 or 그러데이션.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageFillPicture {
    /// 채우기 유형 index (5 크기에 맞추어).
    pub mode: u8,
    /// The PNG or JPEG bytes.
    pub bytes: Vec<u8>,
    /// 그림 효과: 0 효과 없음, 1 회색조, 2 흑백.
    pub effect: u8,
    /// 밝기 and 대비, -100..=100 (워터마크 효과 is 70 and -50).
    pub bright: i8,
    pub contrast: i8,
}

/// One 쪽 테두리/배경 entry (양쪽, 홀수 쪽 or 짝수 쪽).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageBorderEntry {
    /// 왼쪽, 오른쪽, 위, 아래.
    pub lines: [PageBorderLine; 4],
    /// 위치 종이 기준 (otherwise 쪽 기준).
    pub paper_based: bool,
    /// 여백 왼쪽, 오른쪽, 위쪽, 아래쪽 in HWPUNIT.
    pub offsets: [i16; 4],
    pub header_inside: bool,
    pub footer_inside: bool,
    pub fill: PageFill,
    /// 그림, over `fill`.
    pub picture: Option<PageFillPicture>,
    /// 채울 영역: 0 종이, 1 쪽, 2 테두리.
    pub fill_area: u8,
}

impl Default for PageBorderEntry {
    /// A new Hangul 2024 document's entry: no lines, 쪽 기준, 5 mm on every side.
    fn default() -> Self {
        Self {
            lines: [PageBorderLine::default(); 4], paper_based: false, offsets: [1417; 4], header_inside: false,
            footer_inside: false, fill: PageFill::None, picture: None, fill_area: 0,
        }
    }
}

/// 쪽 테두리/배경 of a section: 양쪽, 홀수 쪽 and 짝수 쪽 entries; 적용 쪽 of the border and of the
/// fill (0 모두, 1 첫 쪽 제외, 2 첫 쪽만).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageBorderSetting {
    pub entries: [PageBorderEntry; 3],
    pub border_pages: u8,
    pub fill_pages: u8,
}

/// 주석 모양 (Hangul's 각주 모양 / 미주 모양 tabs): a section's note numbering and separator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteShape {
    /// 번호 모양: 0 (1,2,3) … 16 (甲,乙,丙), 0x80 `*, †, ‡, §`, 0x81 a repeated 기호.
    pub number_format: u8,
    pub user_char: Option<char>,
    /// 앞 장식 문자 and 뒤 장식 문자.
    pub prefix: Option<char>,
    pub suffix: Option<char>,
    pub start_number: u16,
    /// 0 앞 구역에 이어서, 1 현재 구역부터 새로 시작, 2 쪽마다 새로 시작.
    pub numbering: u8,
    /// 각주: 0 각 단 아래, 1 전단, 2 오른쪽 단 아래. 미주: 0 문서의 끝, 1 구역의 끝.
    pub placement: u8,
    /// 각주 세로 위치 본문 아래.
    pub beneath_text: bool,
    /// 내용 번호 속성 작게.
    pub small_number: bool,
    /// 0 none, -1 5 cm, -2 2 cm, -3 단 너비의 1/3, -4 단 너비, else HWPUNIT.
    pub separator_length: i32,
    /// 0 none, 1 실선 … 11 (Hangul's 종류 list + 1).
    pub separator_type: u8,
    /// 0 (0.1 mm) … 15 (5 mm).
    pub separator_width: u8,
    /// 0x00BBGGRR.
    pub separator_color: u32,
    /// 구분선 위, 구분선 아래, 주석 사이 in HWPUNIT.
    pub above: i16,
    pub below: i16,
    pub between: u16,
}

/// 덧말 (Hangul's 덧말 넣기): the 본말 drawn in the line and the small 덧말 over it, or under
/// it when `below`. `style` is the dialog's 적용할 스타일 (a style ID, 0 바탕글); Hangul 2024
/// stores it but draws the 덧말 with its 본말's character shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyRuby {
    pub main: String,
    pub ruby: String,
    pub below: bool,
    pub style: u16,
}

/// The kinds Hangul's 고치기 (Ctrl+N,K) opens, as its help lists them.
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
    /// 필드 입력's 날짜, 파일 이름, 문서 요약 and 사용자 정보 fields.
    FieldInput,
    CrossReference,
    Formula,
    MailMerge,
}

impl ModifyKind {
    /// The name Hangul's help gives the kind.
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "표",
            Self::Picture => "그림",
            Self::Equation => "수식",
            Self::Shape => "그리기 개체",
            Self::Header => "머리말",
            Self::Footer => "꼬리말",
            Self::Footnote => "각주",
            Self::Endnote => "미주",
            Self::CharOverlap => "글자 겹치기",
            Self::Ruby => "덧말",
            Self::PageNumberPosition => "쪽 번호 위치",
            Self::PageHide => "감추기",
            Self::HiddenComment => "숨은 설명",
            Self::IndexMark => "색인 표시",
            Self::Bookmark => "책갈피",
            Self::Hyperlink => "하이퍼링크",
            Self::ClickHere => "누름틀",
            Self::FieldInput => "필드",
            Self::CrossReference => "상호 참조",
            Self::Formula => "계산식",
            Self::MailMerge => "메일 머지 표시",
        }
    }
}

/// What 고치기 edits from the body caret: its kind, where it sits (its caret position) and the
/// control it is in that paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifyTarget {
    pub kind: ModifyKind,
    pub at: TextPosition,
    pub object: BodyObjectAddress,
}

/// What 고치기's dialog shows and changes for a control whose own data it edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModifyData {
    /// 하이퍼링크 고치기: 표시할 문자열 and the web address; an empty address is 링크 지우기.
    Hyperlink { text: String, uri: String },
    /// 필드 입력 고치기's 누름틀 tab: 안내문, 메모 내용, 필드 이름 and 양식 모드에서 편집 가능.
    ClickHere { guide: String, memo: String, name: String, editable: bool },
    /// 글자 겹치기: the letters, the shape around them (0 테두리 없음 … 13 반전된 재활용 글자),
    /// 글자 크기 조절 as stored (−3 is 100 %, each step 10 %) and 모양 안에 글자 겹치기.
    CharOverlap { chars: String, shape: u8, size: i8, inside: bool },
    /// 색인 표시: 첫 번째 낱말 and 두 번째 낱말.
    IndexMark { first: String, second: String },
    /// 숨은 설명: its text, a line for each paragraph (↵ for a 강제 줄 나눔 inside one), and how
    /// many tables, objects and other controls it holds; those are not shown and stay.
    HiddenComment { text: String, objects: usize },
    /// 필드 입력 고치기 (사용자 정보, 문서 요약, 작성한 날짜), 파일 이름 넣기 (파일 이름/경로) or the
    /// 날짜/시간 window (날짜/시간 코드): the field as 필드 입력 puts it in and 양식 모드에서 편집
    /// 가능. 고치기 keeps the field's kind.
    Field { field: FieldInputSpec, editable: bool },
    /// 메일 머지 표시: the field's name.
    MailMerge { name: String },
    /// 날짜/시간 window's 문자열로 넣기 on a 날짜/시간 코드: the code becomes this plain text.
    DateText { text: String },
    /// 상호 참조 고치기: 참조 대상 종류 (0 표 … 5 개요, 6 책갈피), 참조 내용 (0 쪽 번호, 1 번호,
    /// 2 내용 — a 각주's 위/아래 —, 3 위/아래), the target (a 책갈피's name or `#` and an ID, as
    /// [`CrossReferenceTarget::target`]) and the text shown, in Hangul's codes. `link`: 하이퍼링크로 연결; `open`: 연결 문서 열기 (0 현재 탭, 1 새 탭, 2 새 창).
    CrossReference { kind: u8, content: u8, target: String, shown: String, link: bool, open: u8 },
    /// 책갈피 이름 바꾸기 (책갈피 or 블록 책갈피): the new name, and the document's other bookmark
    /// names, which it may not take (read only).
    Bookmark { name: String, others: Vec<String> },
}

/// Where a 하이퍼링크로 연결 상호 참조 leads (클릭).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferencePlace {
    /// Its target in this document, where it stands in the body.
    Here(TextPosition),
    /// Its target is gone.
    Gone,
    /// A target in the document at `path`: where it stands there (None when the file or the
    /// target is not there).
    OtherDocument { path: String, at: Option<TextPosition>, open: u8 },
}

/// One thing 상호 참조 can refer to, as Hangul 2024's 참조 대상 선택 lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossReferenceTarget {
    /// 참조 대상 종류: 0 표, 1 그림, 2 수식, 3 각주, 4 미주, 5 개요, 6 책갈피.
    pub kind: u8,
    /// What the reference's command names. A target in another document is named by the
    /// file's path, `?` and the target there.
    pub target: String,
    /// The list row, such as `표 1 표글`, `1) 각주글` or `1.첫 제목`.
    pub label: String,
    /// What 번호 shows.
    pub number: String,
    /// What 내용 shows.
    pub text: String,
    /// Where it sits in the body (the body's table, 글상자 or note it is inside).
    pub at: TextPosition,
    /// A 블록 책갈피: listed apart, and the only target with 책갈피 내용.
    pub block: bool,
    /// The page it is on, from 1.
    pub page: u32,
}

/// 필드 입력 (Ctrl+K,E): the field one of its tabs puts in. `shown` is the text the field shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldInputSpec {
    /// 누름틀: 입력할 내용의 안내문, 메모 내용 and 필드 이름.
    ClickHere { guide: String, memo: String, name: String },
    /// 사용자 정보, such as `$UserName`.
    UserInfo { command: String, shown: String },
    /// 문서 요약, such as `$title`.
    Summary { command: String, shown: String },
    /// 작성한 날짜: Hangul's date command and the format it names.
    DocDate { command: String, format: String, shown: String },
    /// 날짜/시간 코드: today in a 날짜/시간 형식, as Hangul's date code with its command and format.
    Date { command: String, format: String, shown: String },
    /// 파일 이름/경로: `$F` for the file name.
    Path { command: String, shown: String },
}

/// Supported positions for decimal page numbers; the values are the stored HWP position codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageNumberLocation {
    TopLeft = 1,
    TopCenter = 2,
    TopRight = 3,
    BottomLeft = 4,
    BottomCenter = 5,
    BottomRight = 6,
    /// Top, at the outer edge: right on odd pages and left on even ones.
    OutsideTop = 7,
    OutsideBottom = 8,
    /// Top, at the inner edge: left on odd pages and right on even ones.
    InsideTop = 9,
    InsideBottom = 10,
}

/// The owning body paragraph and current location of a page number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageNumberPlacement {
    pub owner: Paragraph,
    pub location: PageNumberLocation,
}

/// Which pages of the target section display its border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageBorderPages {
    All,
    FirstOnly,
    ExceptFirst,
}

/// Whether the border includes the header and footer bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageBorderInclusion {
    pub header: bool,
    pub footer: bool,
}

/// Current-section border policy. Page visibility is shared by all parity slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionPageBorderPolicy {
    pub pages: PageBorderPages,
    pub both: PageBorderInclusion,
    pub odd: PageBorderInclusion,
    pub even: PageBorderInclusion,
}

use std::ops::Range;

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

/// Independent visibility flags for decorations on one physical page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageHideFlags {
    pub header: bool,
    pub footer: bool,
    pub master_page: bool,
    pub border: bool,
    pub fill: bool,
    pub page_number: bool,
}

/// A character style applies to text in one body paragraph or one nested-cell paragraph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CharacterStyleSelection {
    Body { anchor: TextPosition, caret: TextPosition },
    NestedCell { address: crate::NestedCellAddress, anchor: usize, caret: usize },
}

/// Who else stores the character shape that a named character style declares.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CharacterStyleOwnership {
    /// No other style declares the shape, so every run that stores it belongs to this style.
    Owned,
    /// These other style definitions declare the same shape, and their text cannot be told apart.
    SharedWithStyles(Vec<u8>),
    /// A numbering head or bullet draws with the same shape.
    ReferencedByResources,
}

/// The story that holds a linked character range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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

/// One stretch of text, in any story, that stores the shape a character style declares.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CharacterStyleLinkedRange {
    /// The body paragraph that anchors the story's outermost control. For a
    /// master page it is the first paragraph of its section.
    pub anchor: Paragraph,
    pub story: CharacterStyleStory,
    /// The text is in a table cell of that story.
    pub in_table: bool,
    /// UTF-8 bytes in the paragraph that holds the text.
    pub bytes: Range<usize>,
    pub text: String,
}

/// The stored link between a named character style and the text using it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CharacterStyleLink {
    /// The character-shape record ID the style declares.
    pub shape: u16,
    /// Identity of the declaration and its shape content. A definition edit
    /// must present the value read from the current document.
    pub definition: [u8; 32],
    pub ownership: CharacterStyleOwnership,
    /// Text in body paragraphs and table cells that a definition edit moves.
    pub linked: Vec<CharacterStyleLinkedRange>,
    /// Stored references outside the listed text, such as paragraph-end marks
    /// and overlapped characters. An owned style's definition edit moves them too.
    pub other_references: usize,
}

/// Properties to change in a character style definition. `None` keeps the value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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

/// What one character style definition edit changed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharacterStyleDefinitionEdit {
    pub changed: bool,
    /// The character-shape record the style declares after the edit.
    pub shape: u16,
    /// Linked text ranges that received the new definition.
    pub ranges: usize,
}

/// Identifies a live document in this process. Reopening a file issues a fresh ID.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DocumentId(pub(crate) u64);

/// A live document identity and its exact in-memory revision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DocumentVersion {
    pub document: DocumentId,
    pub revision: u64,
}

impl DocumentVersion {
    pub(crate) fn initial(document: DocumentId) -> Self {
        Self {
            document,
            revision: 0,
        }
    }

    pub(crate) fn next(self) -> Option<Self> {
        Some(Self {
            revision: self.revision.checked_add(1)?,
            ..self
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct Paragraph {
    pub section: usize,
    pub index: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(rename_all = "snake_case"))]
pub enum ParagraphAlignment {
    Justify,
    Left,
    Right,
    Center,
    Distribute,
    Split,
}

/// Paragraph distances in 1/14400 inch. A negative indent hangs the first line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphGeometry {
    pub margin_left: i32,
    pub margin_right: i32,
    pub indent: i32,
    pub spacing_before: i32,
    pub spacing_after: i32,
}

/// A paragraph's 줄 나눔 기준: 한글 단위 (어절 when `korean_by_word`), 영어 단위 (0 단어, 1 하이픈,
/// 2 글자), 최소 공백 in percent (25–100) and whether it follows the page's line grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphBreaking {
    pub korean_by_word: bool,
    pub english: u8,
    pub minimum_space: u8,
    pub grid: bool,
}

/// 문단 모양's 확장 settings. `kind` (0 없음, 1 개요, 2 번호, 3 글머리표) and `level` are read-only;
/// `vertical_align` is 0 글꼴 기준, 1 위쪽, 2 가운데, 3 아래.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphOptions {
    pub kind: u8,
    pub level: u8,
    pub widow_orphan: bool,
    pub keep_with_next: bool,
    pub keep_lines: bool,
    pub page_break_before: bool,
    pub vertical_align: u8,
    pub font_line_height: bool,
    pub single_line: bool,
    pub auto_space_korean_english: bool,
    pub auto_space_korean_number: bool,
}

/// A document-local definition ID and zero-based numbering level.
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

/// One change to the lists of body paragraphs, made as a single edit (one undo step), as Hangul's
/// 문단 번호, 글머리표 and 개요 commands are. A list replaces any other list a paragraph had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParagraphListEdit {
    pub paragraphs: Vec<Paragraph>,
    pub list: ParagraphListChange,
    /// The paragraph style each paragraph takes first (개요 스타일 자동 적용).
    pub style: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParagraphListChange {
    /// Takes the chosen kinds off the paragraphs that have them.
    Remove { numbering: bool, bullet: bool, outline: bool },
    Numbering(NumberingChoice),
    /// A stored bullet definition, or a new one with this character.
    Bullet(BulletChoice),
    /// A zero-based level of the section's 개요.
    Outline(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberingChoice {
    /// A stored definition and level, continued.
    Existing(ParagraphNumbering),
    /// 한글 2024's new 문단 번호 (1. 가. 1) …), at a zero-based level.
    New { level: u8 },
    /// 새 번호로 시작: a copy of the `source` definition that starts again, at `level`.
    Restart { source: u16, level: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulletChoice {
    Existing(u16),
    New(char),
}

/// Outline levels are zero-based and use the stored definition of the paragraph's section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphOutline {
    pub definition_id: u16,
    pub level: Option<u8>,
    available_levels: u16,
}

impl ParagraphOutline {
    pub(crate) fn new(definition_id: u16, level: Option<u8>, available_levels: u16) -> Self {
        Self { definition_id, level, available_levels }
    }

    pub fn supports_level(self, level: u8) -> bool {
        level < 10 && self.available_levels & (1 << level) != 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderFooterKind {
    Header,
    Footer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderFooterPages {
    All,
    Even,
    Odd,
}

/// One of Hangul's 머리말/꼬리말 마당 layouts for a new header or footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderFooterTemplate {
    Empty,
    PageNumberLeft,
    PageNumberCenter,
    PageNumberRight,
    PageNumberAndFileName,
    FileNameAndPageNumber,
}

/// A single header or footer declared directly by the body section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeaderFooterAddress {
    pub anchor: Paragraph,
    pub control: usize,
    pub kind: HeaderFooterKind,
    pub pages: HeaderFooterPages,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyObjectAddress {
    pub anchor: Paragraph,
    pub control: usize,
}

impl BodyObjectAddress {
    /// Whether it names an object inside a cell, a text box or a story: its `control` then stands
    /// for the way in from `anchor`, as the page gave it in [`PageObject::owner`].
    pub fn is_inner(self) -> bool {
        self.control >= 1 << 40
    }
}

/// What stands for each 글자 겹치기 in the text a 머리말/꼬리말 edit box shows (the object
/// replacement character); it cannot be typed, and taking it out takes its 글자 겹치기 away.
pub const OVERLAP_MARK: char = '\u{FFFC}';

/// What stands for each 숨은 설명 in the text a 머리말/꼬리말 or 각주/미주 edit box shows (a circled
/// i); it cannot be typed, and taking it out takes the 숨은 설명 away with what it holds.
pub const HIDDEN_COMMENT_MARK: char = '\u{24D8}';

/// A paragraph outside the body text that can hold a 글자 겹치기 (Hangul 2024 puts one in a table
/// cell, a text box, a 머리말/꼬리말 and a 각주/미주 the same way as in the body). A merged cell is
/// named by its first row and column.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoryParagraph {
    Cell(CellParagraph),
    TextBox { owner: BodyObjectAddress, paragraph: usize },
    HeaderFooter { owner: HeaderFooterAddress, paragraph: usize },
    Note(crate::note_editing::BodyNoteAddress),
}

/// A paragraph that can hold a 숨은 설명: Hangul 2024 puts one in the body, a table cell (a merged
/// one too, and a cell of a table inside a table cell), a text box, a 머리말/꼬리말 and a 각주/미주
/// (12-17).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CommentParagraph {
    Body(Paragraph),
    Story(StoryParagraph),
    NestedCell(crate::NestedCellAddress),
    /// No paragraph but a whole 바탕쪽 or 머리말/꼬리말, edited on a screen as a 숨은 설명 is.
    Whole(crate::EditedStory),
    /// A paragraph of a text box inside a cell paragraph (or inside another text box).
    InnerBox { holder: Box<CommentParagraph>, control: usize, paragraph: usize },
    /// No paragraph but the 각주 or 미주 that is the control named beside it, of the paragraph
    /// inside: edited on a screen as a 숨은 설명 is.
    Note(Box<CommentParagraph>),
}

/// A 숨은 설명: the paragraph holding it, its control index there and the byte the caret stands
/// at right after it in that paragraph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HiddenCommentAddress {
    pub paragraph: CommentParagraph,
    pub control: usize,
    pub byte: usize,
}

impl HiddenCommentAddress {
    /// A whole 바탕쪽 or 머리말/꼬리말, edited on a screen of its own as a 숨은 설명 is.
    pub fn of_story(story: crate::EditedStory) -> Self {
        Self { paragraph: CommentParagraph::Whole(story), control: 0, byte: 0 }
    }

    /// The 각주 or 미주 at `place`, whose mark stands at `byte`, edited on a screen of its own.
    pub fn of_note(place: &crate::annotations::ControlPlace, byte: usize) -> Self {
        Self { paragraph: CommentParagraph::Note(Box::new(place.paragraph.clone())), control: place.control, byte }
    }

    /// The note this names, when it is one.
    pub fn note(&self) -> Option<crate::annotations::ControlPlace> {
        match &self.paragraph {
            CommentParagraph::Note(holder) => Some(crate::annotations::ControlPlace { paragraph: (**holder).clone(), control: self.control }),
            _ => None,
        }
    }

    /// The 숨은 설명 a body 고치기 target names.
    pub fn of_body(target: &ModifyTarget) -> Self {
        Self { paragraph: CommentParagraph::Body(target.object.anchor), control: target.object.control, byte: target.at.byte }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyObjectStory {
    TextBox,
    Caption,
}

pub struct ReplaceBodyObjectText<'a> {
    pub version: DocumentVersion,
    pub owner: BodyObjectAddress,
    pub story: BodyObjectStory,
    pub paragraph: usize,
    pub bytes: Range<usize>,
    pub replacement: &'a str,
}

pub struct ReplaceHeaderFooterText<'a> {
    pub version: DocumentVersion,
    pub address: HeaderFooterAddress,
    pub bytes: Range<usize>,
    pub replacement: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeaderFooterReceipt {
    pub version: DocumentVersion,
    pub address: HeaderFooterAddress,
}

/// A zero-based paragraph address and a UTF-8 byte offset within its text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextPosition {
    pub paragraph: Paragraph,
    pub byte: usize,
}

/// Zero-based page and caret coordinates in page-local device-independent pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageCaretRect {
    pub page_index: u32,
    pub x: f64,
    pub y: f64,
    pub height: f64,
    /// A caret of vertical text: a level bar from (`x`, `y`) `height` long.
    pub turned: bool,
}

/// A caret's place by the lines of its text: in vertical text a line runs down the page and
/// the next one stands to its left, so `along` grows downward and `line` grows leftward.
impl PageCaretRect {
    /// How far the caret is along its line.
    pub fn along(&self) -> f64 {
        if self.turned { self.y } else { self.x }
    }

    /// Where its line begins; a later line of the story has a larger one.
    pub fn line(&self) -> f64 {
        if self.turned { -(self.x + self.height) } else { self.y }
    }

    /// The page point `along` the lines of this caret's text and at `line` across them.
    pub fn point(&self, along: f64, line: f64) -> (f64, f64) {
        if self.turned { (-line, along) } else { (along, line) }
    }

    /// The middle of the caret.
    pub fn middle(&self) -> (f64, f64) {
        self.point(self.along(), self.line() + self.height / 2.0)
    }
}

pub type BodyCaretRect = PageCaretRect;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EditReceipt {
    pub version: DocumentVersion,
    pub caret: TextPosition,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct TableAddress {
    pub anchor: Paragraph,
    pub control: usize,
}

pub(crate) struct ComparisonSourceTable<'a> {
    pub address: TableAddress,
    pub dimensions: (u16, u16),
    pub cells: Vec<ComparisonSourceCell<'a>>,
}

pub(crate) struct ComparisonSourceCell<'a> {
    pub start: (u16, u16),
    pub span: (u16, u16),
    pub paragraphs: Vec<&'a str>,
}

/// A comparison table whose cells may hold one stored SUM field.
pub(crate) struct ComparisonSumTable<'a> {
    pub address: TableAddress,
    pub dimensions: (u16, u16),
    pub cells: Vec<ComparisonSumCell<'a>>,
}

pub(crate) struct ComparisonSumCell<'a> {
    pub start: (u16, u16),
    pub paragraphs: Vec<&'a str>,
    pub stored_sum: Option<ComparisonStoredSum<'a>>,
}

/// The stored expression, precision and cached value of one SUM field.
pub(crate) struct ComparisonStoredSum<'a> {
    pub field_id: u32,
    pub expression: &'a str,
    pub precision: &'a str,
    pub value: &'a str,
}

/// One validated plain v1 style definition from a Jueony style package.
/// The paragraph and character fields keep the package's canonical JSON objects.
#[cfg(windows)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortableStyleDefinition {
    pub name: String,
    pub english_name: String,
    pub paragraph: serde_json::Value,
    pub character: serde_json::Value,
}

/// A portable paragraph style and the index of its next style in the same package.
#[cfg(windows)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortableStyleEntry {
    pub definition: PortableStyleDefinition,
    pub next_package_index: usize,
}

/// A supported standalone package after its names, fields and local links were checked.
#[cfg(windows)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PortableStyles {
    Paragraphs(Vec<PortableStyleEntry>),
    Character(PortableStyleDefinition),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableDimensions {
    pub rows: u16,
    pub columns: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableRowReceipt {
    pub version: DocumentVersion,
    pub table: TableAddress,
    pub inserted_row: u16,
    pub dimensions: TableDimensions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableColumnSide {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableFormulaFill<'a> {
    pub first: CellParagraph,
    pub through: (u16, u16),
    pub template: &'a str,
    pub precision: TablePrecision,
    pub group_thousands: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableIntegerFillReceipt {
    pub version: DocumentVersion,
    pub changed_cells: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableDateStep {
    Days(i32),
    Months(i32),
    Years(i32),
}

/// A cell's 계산식 as its calculation field stores it (Hangul 2024's 계산식 window): the formula
/// (`=SUM(LEFT)`), the stored format (`%.2f,`, a trailing comma for 세 자리마다 쉼표) and the value
/// it shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellFormula {
    pub formula: String,
    pub format: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TablePrecision {
    Integer,
    OneDecimal,
    TwoDecimals,
    /// Hangul's `%g`, which its 블록 합계·곱 store: every whole digit and at most six decimals,
    /// without trailing zeros.
    General,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableValueEdit<'a> {
    Calculate { target: CellParagraph, formula: &'a str, precision: TablePrecision, group_thousands: bool },
    FillFormulaValues { request: TableFormulaFill<'a>, approved: &'a [String] },
    FillDates { seed: CellParagraph, through: (u16, u16), step: TableDateStep },
    FillDatesTwoRows { top_left: CellParagraph, step: TableDateStep },
    FillDateGrid { top_left: CellParagraph, bottom_right: (u16, u16), step: TableDateStep },
    /// Copy `first` along one row or column, or each row's left cell across a rectangle.
    FillCopies { first: CellParagraph, through: (u16, u16) },
    /// Fill one line or rectangle of a nested table. `first` is the selection's first cell by its full path.
    FillNested { first: &'a crate::NestedCellAddress, through: (u16, u16), fill: NestedTableFill },
    /// Hangul's 자릿점 넣기 (`insert`) or 자릿점 빼기 on every cell that meets rows `rows` and
    /// columns `columns` (inclusive) of a top-level table.
    ThousandsSeparators { table: TableAddress, rows: (u16, u16), columns: (u16, u16), insert: bool },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TableValueOutcome {
    Calculated(String),
    FormulaValuesFilled(usize),
    DatesFilled(usize),
    CopiesFilled(usize),
    NestedFilled(usize),
    /// The cells whose text 자릿점 넣기·빼기 changed.
    SeparatorsChanged(usize),
}

/// What a nested-table fill writes. Rows, columns and rectangles follow the top-level table fills.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NestedTableFill {
    /// Dates after each line's first cell.
    Dates(TableDateStep),
    /// Integers after each line's first two cells.
    Integers,
    /// The text of each line's first cell.
    Copies,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableValueReceipt {
    pub version: DocumentVersion,
    pub outcome: TableValueOutcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableSpanEdit {
    Merge { start: (u16, u16), end: (u16, u16) },
    Split { cell: (u16, u16) },
}

/// One row or column edit of a one-page table whose merged cells tile its grid exactly.
/// Merged cells that cross the edited row or column grow or shrink with it and keep their content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MergedTableEdit {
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
pub struct TableColumnReceipt {
    pub version: DocumentVersion,
    pub table: TableAddress,
    pub inserted_column: u16,
    pub dimensions: TableDimensions,
}

/// 환경 설정's 하이퍼링크 글자 모양 for a new link: its colour (열어 보지 않은 링크), 밑줄 and 음영 색.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HyperlinkLook {
    pub text: [u8; 3],
    pub underline: bool,
    pub shade: Option<[u8; 3]>,
}

impl Default for HyperlinkLook {
    /// Blue and underlined, as Hangul shows a new link.
    fn default() -> Self {
        Self { text: [0, 0, 255], underline: true, shade: None }
    }
}

/// 표 만들기's 글자처럼 취급, and for a table that is not, 환경 설정's 표 위치.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TablePlacement {
    pub treat_as_char: bool,
    /// 본문과의 배치 (0 어울림, 1 자리 차지, 2 글 앞으로, 3 글 뒤로), 가로 (0 왼쪽, 1 가운데, 2 오른쪽 of the
    /// column) and 세로 (0 위 of the paragraph, 1 가운데 or 2 아래 of the page); `None` keeps the engine's own.
    pub position: Option<[u8; 3]>,
    /// 본문 위치 beside an 어울림 table: 0 양쪽, 1 왼쪽, 2 오른쪽, 3 큰 쪽; `None` keeps the engine's own.
    pub text_flow: Option<u8>,
}

/// 표/셀 속성's 위치 of a floating table, as indexes into Hangul's lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TablePosition {
    /// 가로 기준: 0 종이, 1 쪽, 2 단, 3 문단.
    pub horz_relative: u8,
    /// 가로 정렬: 0 왼쪽, 1 가운데, 2 오른쪽, 3 안쪽, 4 바깥쪽.
    pub horz_align: u8,
    /// Distance from the 가로 기준, HWP units.
    pub horz_offset: i32,
    /// 세로 기준: 0 종이, 1 쪽, 2 문단.
    pub vert_relative: u8,
    /// 세로 정렬: 0 위, 1 가운데, 2 아래, 3 안쪽, 4 바깥쪽.
    pub vert_align: u8,
    pub vert_offset: i32,
    /// 쪽 영역 안으로 제한.
    pub restrict_in_page: bool,
    /// 서로 겹침 허용.
    pub allow_overlap: bool,
    /// 본문 위치 beside an 어울림 table: 0 양쪽, 1 왼쪽, 2 오른쪽, 3 큰 쪽.
    pub text_flow: u8,
    /// 개체와 조판 부호를 항상 같은 쪽에 놓기.
    pub keep_with_anchor: bool,
}

/// 표/셀 속성's 그러데이션: two colours, 형태 (1 줄무늬, 2 원형, 3 원뿔, 4 사각형), 기울임 in
/// degrees, 가로·세로 중심 in percent, 번짐 정도 and 번짐 중심.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableGradient {
    pub start: [u8; 3],
    pub end: [u8; 3],
    pub kind: u8,
    pub angle: i16,
    pub center_x: i16,
    pub center_y: i16,
    pub blur: i16,
    pub blur_center: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TableCreationReceipt {
    pub version: DocumentVersion,
    pub table: TableAddress,
    pub dimensions: TableDimensions,
    /// Combined column width in 1/7200-inch units.
    pub width: PageLength,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct CellParagraph {
    pub table: TableAddress,
    pub row: u16,
    pub column: u16,
    pub paragraph: usize,
}

/// A direct cell's endnote control and the paragraph within its story.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectCellEndnoteAddress {
    pub cell: CellParagraph,
    pub control: usize,
    pub paragraph: usize,
}

/// Plain model text borrowed from a verified, rendered cell endnote.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectCellEndnoteText<'a> {
    pub address: DirectCellEndnoteAddress,
    pub text: &'a str,
}

impl DirectCellEndnoteText<'_> {
    pub fn contains_selection(&self, anchor: usize, focus: usize) -> bool {
        self.text.is_char_boundary(anchor) && self.text.is_char_boundary(focus)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentSourceLocation {
    Body(Paragraph),
    Cell(CellParagraph),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellTextRange {
    pub paragraph: CellParagraph,
    pub bytes: Range<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellTextPosition {
    pub paragraph: CellParagraph,
    pub byte: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellEditReceipt {
    pub version: DocumentVersion,
    pub caret: CellTextPosition,
}

pub struct ReplaceCellText<'a> {
    pub version: DocumentVersion,
    pub range: CellTextRange,
    pub replacement: &'a str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextRange {
    pub paragraph: Paragraph,
    pub bytes: Range<usize>,
}

impl TextRange {
    pub(crate) fn is_valid_in(&self, text: &str) -> bool {
        self.bytes.start <= self.bytes.end
            && text.is_char_boundary(self.bytes.start)
            && text.is_char_boundary(self.bytes.end)
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct ReplaceText<'a> {
    pub version: DocumentVersion,
    pub range: TextRange,
    pub replacement: &'a str,
}

/// Literal body matches anchored to a particular document version.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BodyTextMatches {
    pub version: DocumentVersion,
    pub ranges: Vec<TextRange>,
    pub has_more: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyReplacementReceipt {
    pub version: DocumentVersion,
    pub replaced: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FontWeight {
    Regular,
    Bold,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FontSlant {
    Upright,
    Italic,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyUnderline {
    Off,
    Single,
    Other,
}

/// Baseline position for a character in an editable body range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyScript {
    Normal,
    Superscript,
    Subscript,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CharacterFormat {
    pub weight: Option<FontWeight>,
    pub slant: Option<FontSlant>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyCharacterFormat {
    pub weight: FontWeight,
    pub slant: FontSlant,
}

pub struct FormatBodyText {
    pub version: DocumentVersion,
    pub range: TextRange,
    pub format: CharacterFormat,
}

/// Exact physical length in 1/7200 inch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize))]
pub struct PageLength(pub u32);

/// 편집 용지's 제본: 한쪽, 맞쪽 (even pages mirror the left and right margins) or 위로.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageBinding {
    OneSide,
    Facing,
    Top,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(rename_all = "snake_case"))]
pub enum PageOrientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct PageMargins {
    pub left: PageLength,
    pub right: PageLength,
    pub top: PageLength,
    pub bottom: PageLength,
    pub header: PageLength,
    pub footer: PageLength,
    pub gutter: PageLength,
}

/// The choices of Hangul 2024's 문서 끼워 넣기 dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentInsertOptions {
    /// 스타일의 글자 모양 유지
    pub keep_characters: bool,
    /// 스타일의 문단 모양 유지
    pub keep_paragraphs: bool,
    /// 스타일 유지
    pub keep_styles: bool,
    /// 쪽 모양 유지
    pub keep_pages: bool,
    /// 파일 이름으로 책갈피 넣기
    pub bookmark: Option<String>,
}

/// What 쪽 번호 넣기 puts at the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNumberText {
    Current,
    Total,
    CurrentOfTotal,
}

/// Restart numbering at each page, at the beginning of the section, or go on from before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineNumberRestart {
    Page = 1,
    Section = 2,
    Continue = 3,
}

/// Body line numbering for one section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionLineNumbers {
    pub enabled: bool,
    pub restart: LineNumberRestart,
    pub start: u16,
    pub interval: u16,
    /// Distance from the body in HWPUNIT (1/7200 inch).
    pub distance: u16,
}

/// 구역 첫 쪽의 쪽 번호를 매기는 방식(구역 설정의 시작 쪽 번호).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionPageStart {
    /// 앞 구역에 이어서.
    Continue,
    /// 다음 홀수 번호에서.
    Odd,
    /// 다음 짝수 번호에서.
    Even,
    /// 사용자가 정한 번호(1–65535)에서.
    Number(u16),
}

/// 구역 설정 창(Ctrl+N,G)이 다루는 한 구역의 속성. 기본 탭 간격은 따로 읽고 쓴다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionSettings {
    pub page_start: SectionPageStart,
    /// 그림·표·수식 시작 번호. 0이면 앞 구역에 이어서 매긴다.
    pub picture_start: u16,
    pub table_start: u16,
    pub equation_start: u16,
    /// 구역 첫 쪽에만 감추는 것들.
    pub hide_first_header: bool,
    pub hide_first_footer: bool,
    pub hide_first_master_page: bool,
    pub hide_first_border: bool,
    pub hide_first_fill: bool,
    /// 쪽 머리의 빈 줄 두 개까지 감추기.
    pub hide_empty_lines: bool,
    /// 단 사이 간격(HWPUNIT, 0–32767).
    pub column_spacing: PageLength,
}

impl Default for SectionLineNumbers {
    fn default() -> Self {
        Self { enabled: false, restart: LineNumberRestart::Section, start: 1, interval: 1, distance: 0 }
    }
}

/// Paper stock dimensions before orientation and the section's exact margins.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(deny_unknown_fields))]
pub struct SectionPageSetup {
    pub paper_width: PageLength,
    pub paper_height: PageLength,
    pub orientation: PageOrientation,
    pub margins: PageMargins,
}

/// N014: the line of a text box three or more group levels below a root body group.
#[derive(Clone, Debug, PartialEq)]
pub struct DeepGroupTextHit {
    pub group: BodyObjectAddress,
    /// The child index at each group level below the root group.
    pub path: Vec<usize>,
    pub utf16: std::ops::Range<usize>,
    pub bounds: PageRect,
}

/// N015: a direct child of a root body group under a point, of any shape kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectGroupShapeHit {
    pub group: BodyObjectAddress,
    pub child: usize,
    pub bounds: PageRect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DirectGroupTextHit {
    pub root_bounds: Option<PageRect>,
    pub group: BodyObjectAddress,
    pub child: usize,
    pub utf16: std::ops::Range<usize>,
    pub bounds: PageRect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GroupTextHit {
    Direct(DirectGroupTextHit),
    Nested(NestedGroupTextHit),
}

#[derive(Clone, Debug, PartialEq)]
pub struct NestedGroupTextHit {
    pub group: BodyObjectAddress,
    pub children: [usize; 2],
    pub utf16: std::ops::Range<usize>,
    pub bounds: PageRect,
}

/// An ellipse, straight line or flattened path to paint, in page DIPs.
#[derive(Clone, Debug, PartialEq)]
pub enum PageSimpleShape {
    Ellipse { bounds: PageRect, fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f64)> },
    Line { from: (f64, f64), to: (f64, f64), color: [u8; 3], width: f64 },
    Path { points: Vec<(f64, f64)>, closed: bool, fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f64)> },
    /// A closed outline belonging to the text (a 글자 겹치기 shape), painted under the text.
    Mark { points: Vec<(f64, f64)>, fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f64)> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// An outer-to-inner step in the projected table's model ownership.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TableOwnerStep {
    pub control: usize,
    pub cell: usize,
    pub paragraph: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TableOwner {
    pub anchor: Paragraph,
    pub ancestors: Vec<TableOwnerStep>,
    pub control: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RightCaption {
    pub owner: TableOwner,
    pub bounds: PageRect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RightTextBox {
    pub owner: BodyObjectAddress,
    pub bounds: PageRect,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProjectedCellText {
    pub(crate) paragraph: usize,
    pub(crate) characters: Range<usize>,
    pub(crate) byte_start: usize,
    pub(crate) bounds: PageRect,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProjectedTableCell {
    pub(crate) owner: TableOwner,
    pub(crate) model_cell: usize,
    pub(crate) rows: Range<u32>,
    pub(crate) columns: Range<u32>,
    pub(crate) bounds: PageRect,
    pub(crate) page_fragment: bool,
    pub(crate) text: Vec<ProjectedCellText>,
    pub(crate) repeated_title: Option<PageRect>,
}

pub(crate) struct TableCellPage {
    pub(crate) index: u32,
    pub(crate) cells: Vec<ProjectedTableCell>,
    pub(crate) right_text_boxes: Vec<RightTextBox>,
    pub(crate) right_captions: Vec<RightCaption>,
}

/// Parity of the displayed page number used by the section's background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundParity {
    Even,
    Odd,
}

/// Two RGB endpoints and the HWP linear gradient angle in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageGradient {
    pub start: [u8; 3],
    pub end: [u8; 3],
    pub angle: u16,
}

/// Page-local gradient projection with DIP bounds and RGB stops.
#[derive(Clone, Debug, PartialEq)]
pub struct PageGradientPaint {
    pub bounds: PageRect,
    pub start: (f64, f64),
    pub end: (f64, f64),
    pub stops: Vec<(f64, [u8; 3])>,
}

/// Page-local PNG projection with DIP bounds, clipping, and owned image bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct PagePngBackground {
    pub bounds: PageRect,
    pub clip: PageRect,
    pub png: Vec<u8>,
    /// Further places the same picture is painted (바둑판식 채우기), after `bounds`.
    pub repeats: Vec<PageRect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageTextRun {
    pub text: String,
    pub bounds: PageRect,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableCellRegion {
    pub table: TableAddress,
    pub row: u16,
    pub column: u16,
    pub bounds: PageRect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DocumentPage {
    pub index: u32,
    pub solid_background: Option<(PageRect, [u8; 3])>,
    pub cell_backgrounds: Vec<(PageRect, [u8; 3])>,
    pub paragraph_backgrounds: Vec<(PageRect, [u8; 3])>,
    pub paragraph_borders: Vec<(PageRect, [u8; 3], f64)>,
    pub gradient_background: Option<crate::PageGradientPaint>,
    pub png_background: Option<crate::PagePngBackground>,
    /// Coordinates in device-independent pixels, measured from the upper left of the page.
    pub size: PageRect,
    pub text: Vec<PageTextRun>,
    /// 각주·미주 번호 in the text, which belong to no run.
    pub note_marks: Vec<PageTextRun>,
    pub tables: Vec<PageRect>,
    pub table_cells: Vec<TableCellRegion>,
    pub merged_cells: Vec<TableCellRegion>,
    pub pictures: Vec<PagePicture>,
    pub equations: Vec<PageEquation>,
    pub text_boxes: Vec<PageTextBox>,
    /// Paint data only. Selection must also validate the active page, owner, and viewport.
    pub basic_rectangle: Option<PageBasicRectangle>,
    pub basic_rectangle_pair: Option<[PageBasicRectangle; 2]>,
    pub basic_rectangle_triple: Option<[PageBasicRectangle; 3]>,
    /// Four to thirty-two eligible direct rectangles in address order; empty for every other count.
    pub basic_rectangle_set: Vec<PageBasicRectangle>,
    /// Direct text boxes painted with a rotation, kept apart from `text_boxes`.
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
    pub paragraph_patterns: Vec<(PageRect, u8, [u8; 3])>,
    /// Direct body OLE objects drawn on the page, for choosing one with the pointer.
    pub ole_objects: Vec<PageOleObject>,
    /// The page's objects, and what its drawing objects paint.
    pub drawings: PageDrawings,
}

/// One step down from a paragraph: the control, its cell in the table's cell list (0 for a text
/// box or note) and the paragraph in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectStep {
    pub control: usize,
    pub cell: usize,
    pub paragraph: usize,
}

/// Where an object is, in the body or anywhere inside it: a body paragraph, the steps down
/// through cells, text boxes and notes, and the object's control in the paragraph reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectPath {
    pub anchor: Paragraph,
    pub steps: Vec<ObjectStep>,
    pub control: usize,
}

impl ObjectPath {
    pub fn body(owner: BodyObjectAddress) -> Self {
        Self { anchor: owner.anchor, steps: Vec::new(), control: owner.control }
    }

    /// The object's address when it is directly in the body.
    pub fn body_owner(&self) -> Option<BodyObjectAddress> {
        self.steps.is_empty().then_some(BodyObjectAddress { anchor: self.anchor, control: self.control })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq)]
pub struct PageObject {
    /// Its address for the object commands, wherever it is.
    pub owner: BodyObjectAddress,
    pub path: ObjectPath,
    pub kind: PageObjectKind,
    pub bounds: PageRect,
}

/// A drawing object as painted, in page DIPs.
#[derive(Clone, Debug, PartialEq)]
pub struct PageDrawing {
    /// Its control when it is directly in the body.
    pub owner: Option<BodyObjectAddress>,
    /// 0 behind the text, 1 with it, 2 in front of it.
    pub plane: u8,
    pub clip: Option<PageRect>,
    pub bounds: PageRect,
    /// A picture, which 보기 > 그림 can hide.
    pub picture: bool,
    /// Painted from `DocumentPage::pictures` at this place in the order; `ink` is empty.
    pub native: bool,
    pub ink: std::sync::Arc<Vec<crate::InkCommand>>,
}

/// Pages compare equal whatever this holds: it only says again, for painting and choosing, what
/// the page's document already has.
impl PartialEq for PageDrawings {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Clone, Debug, Default)]
pub struct PageDrawings {
    /// In painting order.
    pub items: Vec<PageDrawing>,
    /// Every object of the page, an object in another after it.
    pub objects: Vec<PageObject>,
    /// Ranges of `DocumentPage::text` the drawings paint themselves (text in turned shapes).
    pub own_text: Vec<(usize, usize)>,
}

impl PageDrawings {
    /// Whether the body object `owner` is painted from `items`.
    pub fn paints(&self, owner: BodyObjectAddress) -> bool {
        self.items.iter().any(|item| item.owner == Some(owner))
    }

    /// Whether the page's text run `index` is painted by a drawing.
    pub fn paints_run(&self, index: usize) -> bool {
        self.own_text.iter().any(|&(from, to)| (from..to).contains(&index))
    }

    /// The innermost object at a page point that `wanted` takes.
    pub fn object_at(&self, x: f64, y: f64, wanted: impl Fn(&PageObject) -> bool) -> Option<&PageObject> {
        self.objects.iter().rev().filter(|object| {
            let bounds = object.bounds;
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height && wanted(object)
        }).min_by(|a, b| (a.bounds.width * a.bounds.height).total_cmp(&(b.bounds.width * b.bounds.height)))
    }
}

/// An OLE object's place on a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageOleObject {
    pub owner: BodyObjectAddress,
    pub bounds: PageRect,
}

/// An OLE object in the body with what it keeps: its compound-file storage, its size in HWP
/// units, whether it is drawn as its program's icon and whether it is linked to a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyOleObject {
    pub owner: BodyObjectAddress,
    pub storage: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub icon: bool,
    pub link: bool,
}

/// 개체 속성 of a body OLE object, as Hangul's 기본 and 여백/캡션 tabs set it. Lengths are HWP
/// units (1/7200 inch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OleFrame {
    pub width: u32,
    pub height: u32,
    pub size_protect: bool,
    pub treat_as_char: bool,
    /// 본문과의 배치: 0 어울림, 1 자리 차지, 2 글 앞으로, 3 글 뒤로.
    pub wrap: u8,
    /// 가로 기준: 0 종이, 1 쪽, 2 단, 3 문단.
    pub horz_rel: u8,
    pub horz_offset: i32,
    /// 세로 기준: 0 종이, 1 쪽, 2 문단.
    pub vert_rel: u8,
    pub vert_offset: i32,
    pub limit_to_page: bool,
    pub allow_overlap: bool,
    pub keep_with_anchor: bool,
    pub locked: bool,
    /// 번호 종류: 0 없음, 1 그림, 2 표, 3 수식.
    pub numbering: u8,
    pub description: String,
    /// 바깥 여백: 왼쪽, 오른쪽, 위쪽, 아래쪽.
    pub margin: [i16; 4],
    /// 선 색.
    pub line_color: [u8; 3],
    /// 선 굵기 (HWP units).
    pub line_width: i32,
    /// 선 종류: 0 선 없음, 1 실선 … 11 삼중선, as 종류 lists them.
    pub line_kind: u8,
    /// 캡션 위치: 0 캡션 없음, 1 왼쪽 위, 2 위, 3 오른쪽 위, 4 왼쪽 가운데, 5 오른쪽 가운데,
    /// 6 왼쪽 아래, 7 아래, 8 오른쪽 아래.
    pub caption: u8,
    /// 캡션 크기 (HWP units).
    pub caption_width: u32,
    /// 개체와의 간격 (HWP units).
    pub caption_gap: i16,
    /// 여백 부분까지 너비 확대.
    pub caption_full_width: bool,
}

/// A paragraph's 테두리/배경, as 문단 모양 shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParagraphFrame {
    /// 왼쪽, 오른쪽, 위, 아래: line kind (0 none, 1 실선 … 11 삼중선 as 종류 lists them), width
    /// step (0 is 0.1 mm to 15 is 5 mm, as 굵기 lists them) and colour.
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

/// A straight line in page DIPs, in one of the engine's dash styles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageRule {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub color: [u8; 3],
    pub width: f64,
    /// 0 solid, 1 dashed, 2 dotted, 3 dash-dot, 4 dash-dot-dot.
    pub dash: u8,
}

/// A direct text box anchored in a paragraph of one cell of a direct body table.
/// `table` names the table control in its body paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellTextBoxAddress {
    pub table: BodyObjectAddress,
    pub cell: usize,
    pub paragraph: usize,
    pub control: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageCellTextBox {
    pub owner: CellTextBoxAddress,
    pub bounds: PageRect,
    /// One to sixteen paragraphs whose last paragraph is a supported edit target.
    pub story_paragraphs: Option<usize>,
}

/// A direct body text box painted as `frame` rotated clockwise by `rotation` degrees about its center.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageRotatedTextBox {
    pub owner: BodyObjectAddress,
    pub frame: PageRect,
    pub rotation: f64,
    /// Axis-aligned bounds of the rotated frame, clipped to the body.
    pub bounds: PageRect,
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
        let (ux, uy) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        ux.abs() * 2.0 < self.frame.width && uy.abs() * 2.0 < self.frame.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, derive(serde::Deserialize, serde::Serialize), serde(rename_all = "snake_case"))]
pub enum RectangleAxis { Width, Height }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectangleSelection {
    pub(crate) version: DocumentVersion,
    pub(crate) page: u32,
    pub(crate) owner: BodyObjectAddress,
    pub(crate) size: (PageLength, PageLength),
}

impl RectangleSelection {
    pub fn size(self) -> (PageLength, PageLength) {
        self.size
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageBasicRectangle {
    pub owner: BodyObjectAddress,
    pub bounds: PageRect,
    pub fill: Option<[u8; 3]>,
    pub stroke: Option<([u8; 3], f64)>,
}

impl PageBasicRectangle {
    pub fn hits(self, x: f64, y: f64) -> bool {
        let bounds = self.bounds;
        let contains = |pad: f64| {
            x >= bounds.x - pad && x < bounds.x + bounds.width + pad
                && y >= bounds.y - pad && y < bounds.y + bounds.height + pad
        };
        self.fill.is_some() && contains(0.0)
            || self.stroke.is_some_and(|(_, width)| contains(width / 2.0) && !contains(-width / 2.0))
    }
}

/// A contiguous range of page text runs owned by a text box story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextBoxStoryRuns {
    pub first: usize,
    pub count: usize,
    pub utf16_len: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageTextBox {
    pub owner: BodyObjectAddress,
    pub bounds: PageRect,
    pub restorable_selection: bool,
    pub restorable_second_paragraph: bool,
    pub restorable_middle_paragraph: bool,
    pub restorable_plain_paragraph_count: Option<usize>,
    /// Two to sixteen paragraphs of a captioned direct text box story; see the engine flag.
    pub captioned_story_paragraphs: Option<usize>,
    /// The page runs of the one-paragraph story; an empty story has none (`count` and
    /// `utf16_len` zero) and then `empty_caret` holds its caret.
    pub story_runs: Option<TextBoxStoryRuns>,
    /// The caret of an empty one-paragraph story (zero width), at the start of its first line
    /// inside the box margins, as Hangul shows it.
    pub empty_caret: Option<PageRect>,
    /// The frame line (colour and width in DIPs), when the box has a visible one.
    pub stroke: Option<([u8; 3], f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageEquation {
    pub owner: BodyObjectAddress,
    pub bounds: PageRect,
    pub script: String,
    pub svg_content: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PagePicture {
    pub owner: Option<BodyObjectAddress>,
    pub inline: bool,
    pub bounds: PageRect,
    pub png: Vec<u8>,
}

impl DocumentPage {
    /// Find a direct body OLE object at a page-local DIP point, the topmost first.
    pub fn ole_object_at(&self, x: f64, y: f64) -> Option<&PageOleObject> {
        self.ole_objects.iter().rev().find(|ole| {
            let bounds = ole.bounds;
            x >= bounds.x && x < bounds.x + bounds.width && y >= bounds.y && y < bounds.y + bounds.height
        })
    }

    /// Find a direct body equation at a page-local DIP point.
    pub fn equation_at(&self, x: f64, y: f64) -> Option<&PageEquation> {
        self.equations.iter().rev().find(|equation| {
            let bounds = equation.bounds;
            x >= bounds.x && x < bounds.x + bounds.width
                && y >= bounds.y && y < bounds.y + bounds.height
        })
    }

    /// Finds a visible direct cell by page-local DIPs, with half-open edges.
    pub fn table_cell_at(&self, x: f64, y: f64) -> Option<&TableCellRegion> {
        Self::cell_at(&self.table_cells, x, y)
    }

    pub fn merged_cell_at(&self, x: f64, y: f64) -> Option<&TableCellRegion> {
        Self::cell_at(&self.merged_cells, x, y)
    }

    fn cell_at(cells: &[TableCellRegion], x: f64, y: f64) -> Option<&TableCellRegion> {
        cells.iter().rev().find(|cell| {
            let bounds = cell.bounds;
            x >= bounds.x && x < bounds.x + bounds.width &&
                y >= bounds.y && y < bounds.y + bounds.height
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageLayout {
    pub total_pages: u32,
    pub pages: Vec<DocumentPage>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_stays_with_its_document() {
        let first = DocumentVersion::initial(DocumentId(2));
        let changed = first.next().unwrap();

        assert_eq!(changed.document, first.document);
        assert_eq!(changed.revision, 1);
        assert_ne!(first, DocumentVersion::initial(DocumentId(3)));
    }

    #[test]
    fn replacement_ranges_respect_unicode_boundaries() {
        let paragraph = Paragraph {
            section: 0,
            index: 0,
        };
        let text = "한📝글";
        let can_replace = |bytes| TextRange { paragraph, bytes }.is_valid_in(text);

        assert!(can_replace(3..7));
        assert!(can_replace(text.len()..text.len()));
        assert!(!can_replace(4..7));
        assert!(!can_replace(Range { start: 7, end: 3 }));
        assert!(!can_replace(7..11));
    }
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

/// 글자 모양's per-language 장평 (50–200 %), 자간 (−50–50 %), 상대 크기 (10–250 %) and
/// 글자 위치 (−100–100 %), in the seven language slots.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BodyCharacterMetrics {
    pub ratios: [u8; 7],
    pub spacings: [i8; 7],
    pub relative_sizes: [u8; 7],
    pub offsets: [i8; 7],
}

impl Default for BodyCharacterMetrics {
    fn default() -> Self {
        Self { ratios: [100; 7], spacings: [0; 7], relative_sizes: [100; 7], offsets: [0; 7] }
    }
}

impl PageNumberLocation {
    /// Every supported position, in Hangul's dialog order: the top row, then the bottom row.
    pub const ALL: [Self; 10] = [
        Self::TopLeft, Self::TopCenter, Self::TopRight, Self::BottomLeft, Self::BottomCenter, Self::BottomRight,
        Self::OutsideTop, Self::OutsideBottom, Self::InsideTop, Self::InsideBottom,
    ];

    /// The position stored as HWP code `code`.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|location| *location as u8 == code)
    }

    pub fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight | Self::OutsideTop | Self::InsideTop)
    }
}

/// 프레젠테이션 설정의 단색 배경(한글 프레젠테이션 설정 > 배경 화면 > 색).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentationColor {
    pub face: [u8; 3],
    pub hatch: [u8; 3],
    /// 무늬 종류. -1이면 무늬 없음.
    pub hatch_style: i32,
    pub alpha: u8,
}

/// 프레젠테이션 배경 그러데이션.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentationGradation {
    /// 1 줄무늬형, 2 원형, 3 원뿔형, 4 사각형.
    pub kind: u8,
    pub angle: i32,
    pub center_x: i32,
    pub center_y: i32,
    /// 번짐 정도(0–255).
    pub step: i32,
    /// 번짐 중심(0–100).
    pub step_center: u8,
    /// 시작 색과 끝 색(2–10개).
    pub colors: Vec<[u8; 3]>,
    pub alpha: u8,
}

/// 프레젠테이션 배경 그림.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresentationImage {
    /// 문서에 포함된 그림의 번호(1부터). 새 그림은 0으로 두고 자산과 함께 넘긴다.
    pub asset: u16,
    /// 채우기 유형: 0 바둑판식으로-모두 … 5 크기에 맞추어, 6 가운데로 … 14 오른쪽 아래로, 15 확대.
    pub mode: u8,
    pub bright: i8,
    pub contrast: i8,
    /// 그림 효과: 0 효과 없음, 1 회색조, 2 흑백, 3 무늬.
    pub effect: u8,
    pub alpha: u8,
}

/// 프레젠테이션 배경 화면: 색, 그러데이션, 그 위에 덮는 그림.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresentationFill {
    pub color: Option<PresentationColor>,
    pub gradation: Option<PresentationGradation>,
    pub image: Option<PresentationImage>,
}

/// 한 구역의 프레젠테이션 설정(한글 도구 > 프레젠테이션 설정).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presentation {
    /// 화면 전환 효과: [`PRESENTATION_EFFECTS`]의 번호.
    pub effect: u8,
    /// 효과음으로 포함된 소리의 번호. 0이면 없음.
    pub sound: u16,
    /// 검은색 글자를 흰색으로.
    pub invert_text: bool,
    /// 자동 시연.
    pub autoshow: bool,
    /// 전환 시간(초, 1–600). 자동 시연을 끄면 한글은 `u32::MAX`를 둔다.
    pub show_time: u32,
    /// 적용 범위 기록: `None` 없음, 0 문서 전체, 1 새 구역으로.
    pub apply_to: Option<u32>,
    pub fill: PresentationFill,
}

impl Default for Presentation {
    /// 한글이 처음 만드는 프레젠테이션 구역: 흰 배경, 효과 없음, 문서 전체.
    fn default() -> Self {
        Self {
            effect: 0, sound: 0, invert_text: false, autoshow: false, show_time: u32::MAX, apply_to: Some(0),
            fill: PresentationFill {
                color: Some(PresentationColor { face: [255, 255, 255], hatch: [255, 255, 255], hatch_style: -1, alpha: 0 }),
                gradation: None, image: None,
            },
        }
    }
}

/// 설정과 함께 문서에 포함할 새 배경 그림이나 효과음.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresentationAsset {
    /// PNG 또는 JPEG 바이트와 확장자("png", "jpg").
    Picture { bytes: Vec<u8>, extension: String },
    /// WAV 바이트.
    Sound(Vec<u8>),
}

/// 화면 전환 효과의 이름, 한글 2024 프레젠테이션 설정의 [효과] 목록 순서(저장 번호와 같다).
pub const PRESENTATION_EFFECTS: [&str; 20] = [
    "(없음)", "왼쪽으로 펼치기", "오른쪽으로 펼치기", "위로 펼치기", "아래로 펼치기", "상자형으로 펼치기",
    "상자형으로 오므리기", "왼쪽 블라인드", "오른쪽 블라인드", "위쪽 블라인드", "아래쪽 블라인드", "수평 커튼 열기",
    "수평 커튼 닫기", "수직 커튼 열기", "수직 커튼 닫기", "왼쪽으로 가리기", "오른쪽으로 가리기", "위로 가리기",
    "아래로 가리기", "임의로 선택",
];
