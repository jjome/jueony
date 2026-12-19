//! What each ribbon tab holds: its groups, buttons and lists in Hangul 2024's order. The eight fixed
//! tabs come first; the others show only while they apply (an object chosen, a table, a 바탕쪽 being
//! edited and so on).

use crate::document_menu::MenuCommand;

use super::context_commands as context;
use super::icons::Icon;
use super::ribbon::Action;

/// Ribbon tab names after 파일, in Hangul 2024 order.
pub(crate) const TABS: [&str; 8] = ["편집", "보기", "입력", "서식", "쪽", "보안", "검토", "도구"];
/// The letters that open the tabs' menus after Alt; 파일 is F.
pub(crate) const TAB_KEYS: [char; 8] = ['E', 'U', 'D', 'J', 'W', 'R', 'H', 'K'];

/// The 숨은 설명 tab, shown first in the tab row while 숨은 설명's editing screen is open (Hangul
/// 2024, 12-15): 숨은 설명 지우기 and 닫기.
pub(crate) const HIDDEN_COMMENT_TAB: usize = 100;
// The other tabs that come and go stand after 도구.
pub(crate) const SHAPE_TAB: usize = 101;
pub(crate) const PICTURE_TAB: usize = 102;
pub(crate) const TABLE_DESIGN_TAB: usize = 103;
pub(crate) const TABLE_LAYOUT_TAB: usize = 104;
pub(crate) const CHART_TAB: usize = 105;
pub(crate) const TEXT_ART_TAB: usize = 106;
pub(crate) const HEADER_FOOTER_TAB: usize = 107;
pub(crate) const MASTER_TAB: usize = 108;
pub(crate) const NOTE_TAB: usize = 109;
pub(crate) const MEMO_TAB: usize = 110;
pub(crate) const FORM_TAB: usize = 111;
pub(crate) const XML_TAB: usize = 112;

pub(crate) fn context_tab_name(tab: usize) -> &'static str {
    match tab {
        HIDDEN_COMMENT_TAB => "숨은 설명",
        SHAPE_TAB => "도형",
        PICTURE_TAB => "그림",
        TABLE_DESIGN_TAB => "표 디자인",
        TABLE_LAYOUT_TAB => "표 레이아웃",
        CHART_TAB => "차트",
        TEXT_ART_TAB => "글맵시",
        HEADER_FOOTER_TAB => "머리말/꼬리말",
        MASTER_TAB => "바탕쪽",
        NOTE_TAB => "주석",
        MEMO_TAB => "메모",
        FORM_TAB => "양식 개체",
        _ => "XML",
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Act {
    Cmd(MenuCommand),
    /// A button that only opens its list; greyed while the list has nothing that can run.
    Menu(&'static [MenuCommand]),
    /// Hangul's split button: the icon runs the command, the label and arrow open the list.
    Split(MenuCommand, &'static [MenuCommand]),
    /// A 보기 check box; the label names the flag.
    View,
    /// A chrome action such as the line spacing list.
    Do(Action),
    /// A split button whose icon runs a chrome action.
    DoSplit(Action, &'static [MenuCommand]),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Large {
    pub(crate) icon: Icon,
    pub(crate) label: &'static str,
    pub(crate) act: Act,
    pub(crate) arrow: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Small {
    pub(crate) icon: Option<Icon>,
    pub(crate) label: &'static str,
    pub(crate) act: Act,
    pub(crate) arrow: bool,
    /// A check box of 보기.
    pub(crate) check: bool,
}

/// A strip of looks to press: the paragraph's style, a table's design, an object's style.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Gallery {
    ParagraphStyles,
    TableDesigns,
    ShapeStyles,
    PictureStyles,
    ChartStyles,
}

pub(crate) const GALLERY_COUNT: usize = 5;

impl Gallery {
    pub(crate) fn index(self) -> usize {
        match self {
            Self::ParagraphStyles => 0,
            Self::TableDesigns => 1,
            Self::ShapeStyles => 2,
            Self::PictureStyles => 3,
            Self::ChartStyles => 4,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::ParagraphStyles => "스타일",
            Self::TableDesigns => "표 스타일",
            Self::ShapeStyles => "도형 스타일",
            Self::PictureStyles => "그림 스타일",
            Self::ChartStyles => "차트 스타일",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Self::ParagraphStyles => Icon::Style,
            Self::TableDesigns => Icon::TableDesign,
            Self::ShapeStyles => Icon::Shape,
            Self::PictureStyles => Icon::Picture,
            Self::ChartStyles => Icon::Chart,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Item {
    Large(Large),
    Stack(&'static [Small]),
    /// The shape gallery of 입력 and 도형.
    Shapes,
    Gallery(Gallery),
    /// The 서식 tab's character format block (two rows).
    CharacterBlock,
    Sep,
}

const fn l(icon: Icon, label: &'static str, act: Act) -> Item {
    Item::Large(Large { icon, label, act, arrow: false })
}
const fn la(icon: Icon, label: &'static str, act: Act) -> Item {
    Item::Large(Large { icon, label, act, arrow: true })
}
const fn s(icon: Icon, label: &'static str, act: Act) -> Small {
    Small { icon: Some(icon), label, act, arrow: false, check: false }
}
const fn sa(icon: Icon, label: &'static str, act: Act) -> Small {
    Small { icon: Some(icon), label, act, arrow: true, check: false }
}
const fn chk(label: &'static str) -> Small {
    Small { icon: None, label, act: Act::View, arrow: false, check: true }
}

use Act::{Cmd, Do, DoSplit, Menu, Split};
use MenuCommand as M;

// Lists shared by several buttons.
const PASTE: &[M] = &[M::Paste, M::PasteChoice];
const FORMAT_COPY: &[M] = &[M::CaptureBodyFormat, M::ApplyBodyFormat];
const CLEAR_MARKS: &[M] = &[M::RemoveControlCodes, M::RemoveFields];
const STYLE: &[M] = &[M::ParagraphStyle, M::CharacterStyle, M::StyleMadang, M::ParagraphStyleCreate, M::ParagraphStyleRename,
    M::CharacterStyleCreate, M::CharacterStyleRename, M::ParagraphStyleImport, M::ExportParagraphStyle, M::UserStyleShortcuts];
const MARGIN: &[M] = &[M::PageMarginsBasic, M::PageMarginsNarrow, M::PageMarginsNormal, M::PageMarginsWide, M::PageMarginsCustom];
const PAPER: &[M] = &[M::PageSetup, M::AllSectionsPageSetup, M::SectionRangePageSetup];
const COLUMNS: &[M] = &[M::SectionOneColumn, M::SectionTwoColumns, M::SectionThreeColumns, M::SectionLeftColumns, M::SectionRightColumns,
    M::SectionColumnsDialog, M::MoveToLeftColumn, M::MoveToRightColumn];
pub(crate) const SHAPES: &[M] = &[M::ShapeTextBox, M::ShapeVerticalTextBox, M::ShapeRectangle, M::ShapeRoundRectangle, M::ShapeEllipse, M::ShapeLine,
    M::ShapeArc, M::ShapePolygon, M::ShapeCurve, M::ShapeFreeLine, M::ConnectorStraight, M::ConnectorStraightArrow, M::ConnectorStraightBoth,
    M::ConnectorBent, M::ConnectorBentArrow, M::ConnectorBentBoth, M::ConnectorCurved, M::ConnectorCurvedArrow, M::ConnectorCurvedBoth,
    M::ShapePalette, M::DrawContinuously];
/// The shape gallery's fifteen cells, row by row.
pub(crate) const SHAPE_CELLS: [M; 15] = [
    M::ShapeTextBox, M::ShapeRectangle, M::ShapeEllipse, M::ShapeLine, M::ShapeRoundRectangle,
    M::ShapeArc, M::ShapePolygon, M::ShapeCurve, M::ShapeFreeLine, M::ShapeVerticalTextBox,
    M::ConnectorStraight, M::ConnectorStraightArrow, M::ConnectorBent, M::ConnectorBentArrow, M::ConnectorCurved,
];
const PICTURE: &[M] = &[M::InsertPng, M::InsertPictureByDrag, M::DrawingGallery, M::InsertScreenShot, M::SaveAllPictures, M::ReducePictures,
    M::RefreshLinkedPictures, M::PictureInformation, M::ResizePicture, M::DeletePicture];
const TABLE: &[M] = &[M::InsertTableGrid, M::InsertTable, M::DrawTable, M::EraseTable, M::TableGallery, M::ConvertTabularText, M::ConvertTableToText,
    M::TableCellSize, M::TablePagination, M::TableFormula, M::CalculateTableCell, M::InsertThousandsSeparators, M::RemoveThousandsSeparators];
const SELECT: &[M] = &[M::SelectObjectMode, M::SelectAllBody, M::NextObject, M::PreviousObject, M::GroupObjects, M::UngroupObjects];
const PROTECT: &[M] = &[M::ProtectObject, M::ReleaseProtectedObjects];
const FIND: &[M] = &[M::Find, M::Replace, M::FindNext, M::PreviousCaretPosition, M::NextCaretPosition, M::MacroReplace];
const BROWSE: &[M] = &[M::GoTo, M::BrowsePrevious, M::BrowseNext, M::BrowseByPage, M::BrowseBySection, M::BrowseByLine, M::BrowseByStyle,
    M::BrowseByCode, M::BrowseByBookmark];
/// Hangul's 글자 바꾸기 button: 한자로 바꾸기 first, then 한글로 바꾸기 and the block conversions.
const CHANGE_TEXT: &[M] = &[M::ConvertHanja, M::ConvertToHangul, M::ConvertCase, M::ConvertWidth, M::ConvertKana, M::ConvertChinese];
const EQUATION: &[M] = &[M::InsertEquation, M::EditEquation, M::InspectEquation, M::DeleteEquation];
const OLE: &[M] = &[M::InsertOleObject, M::EditOleObject, M::OleObjectProperties, M::OleLinks];
const MEDIA: &[M] = &[M::InsertVideo, M::InsertSound, M::PlayVideo];
const FORMS: &[M] = &[M::InsertFormPushButton, M::InsertFormCheckBox, M::InsertFormComboBox, M::InsertFormListBox, M::InsertFormRadioButton,
    M::InsertFormEdit, M::InsertFormScrollBar, M::FormDesignMode, M::FormProperties, M::FormCharacterShape, M::FormRadioGroup];
const FIELD: &[M] = &[M::InsertInputField, M::EditBodyInputField, M::FieldInput, M::FillBodyFormFields];
const CAPTION: &[M] = &[M::CaptionTop, M::CaptionBottom, M::CaptionLeftTop, M::CaptionLeftMiddle, M::CaptionLeftBottom, M::CaptionRightTop,
    M::CaptionRightMiddle, M::CaptionRightBottom, M::CaptionNone, M::CaptionNumber, M::EditObjectCaption];
const FOOTNOTE: &[M] = &[M::AddFootnote, M::EditFootnote, M::PreviousFootnote, M::NextFootnote, M::ConvertFootnotes, M::SaveNotes, M::NoteShape];
const ENDNOTE: &[M] = &[M::AddEndnote, M::EditEndnote, M::PreviousEndnote, M::NextEndnote, M::ConvertEndnotes, M::SaveNotes, M::NoteShape];
const MEMO: &[M] = &[M::InsertBodyMemo, M::EditBodyMemo, M::FindBodyMemo, M::PreviousBodyMemo, M::NextBodyMemo, M::DeleteBodyMemo, M::ToggleMemos,
    M::ToggleMemoGuides, M::ToggleMemoPane, M::MemoShapeDialog];
const BOOKMARK: &[M] = &[M::BodyBookmarks, M::AddBodyBookmark, M::FindBodyBookmark, M::RenameBodyBookmark, M::DeleteBodyBookmark,
    M::PreviousBodyBookmark, M::NextBodyBookmark];
const PROOF: &[M] = &[M::ProofMarkClipping, M::ProofMarkChange, M::ProofMarkErase, M::ProofMarkAttach, M::ProofMarkLineAttach, M::ProofMarkSawtooth,
    M::ProofMarkThinking, M::ProofMarkPraise, M::ProofMarkLine, M::ProofMarkSpace, M::ProofMarkInsert, M::ProofMarkSymbol, M::ProofMarkLineBreak,
    M::ProofMarkLineSpace, M::ProofMarkMemo, M::ProofMarkLineLink, M::ProofMarkTransfer, M::ProofMarkLineTransfer, M::ProofMarkRightMove,
    M::ProofMarkLeftMove, M::ProofMarkDataLink, M::ToggleProofMarks];
const STOCK: &[M] = &[M::ItemPageNumber, M::ItemPageCount, M::ItemPageOfCount, M::ItemAuthor, M::ItemTitle, M::ItemLastSavedBy, M::ItemCreated,
    M::ItemLastSaved, M::ItemLastPrinted, M::ItemFileName, M::ItemFilePath, M::ItemAuthorPageDate, M::InsertCommonSnippet, M::RegisterCommonSnippet,
    M::ManageCommonSnippets];
const DATES: &[M] = &[M::InsertCalendarStampNow, M::InsertCalendarCode, M::InsertCalendarStamp];
const HANJA: &[M] = &[M::ConvertHanja, M::RegisterHanjaWord, M::InputHanjaByRadical, M::InputHanjaByMeaning];
const HEADER: &[M] = &[M::HeaderFooterDialog, M::CreateHeader, M::EditHeader, M::CenterHeader, M::BoldHeader, M::DeleteHeader];
const FOOTER: &[M] = &[M::HeaderFooterDialog, M::CreateFooter, M::EditFooter, M::CenterFooter, M::BoldFooter, M::DeleteFooter];
const PAGE_NUMBER: &[M] = &[M::PageNumberPlacement, M::InsertCurrentPageNumber, M::InsertPageCount, M::InsertPageNumberOfCount, M::InsertPageNumberDialog];
const LINE_NUMBERS: &[M] = &[M::LineNumbersShow, M::LineNumbersSkipParagraph, M::SectionLineNumbers];
const NUMBERING: &[M] = &[M::ToggleNumbering, M::NumberBulletDialog, M::ParagraphNumbering, M::CreateBasicNumbering, M::CloneBasicNumbering];
const BULLETS: &[M] = &[M::ToggleBullet, M::BulletDialog, M::TogglePictureBullet, M::PictureBulletDialog, M::ParagraphBullet, M::CreateBasicBullet];
const HIGHLIGHT: &[M] = &[M::HighlightText, M::HighlightColour, M::PreviousHighlight, M::NextHighlight, M::RemoveHighlight];
const PARAGRAPH: &[M] = &[M::SingleLineInput, M::KeepWithNextParagraph, M::ProtectParagraph, M::QuickHangingIndent, M::ParagraphTabs];
const ALIGN: &[M] = &[M::ParagraphJustify, M::ParagraphLeft, M::ParagraphCenter, M::ParagraphRight,
    M::ParagraphDistribute, M::ParagraphSplit];
const TEXT_COLOURS: &[M] = &[M::TextColourBlack, M::TextColourRed, M::TextColourBlue, M::TextColourPurple, M::TextColourGreen, M::TextColourYellow,
    M::TextColourCyan, M::TextColourWhite];
const MACRO: &[M] = &[M::DefineKeyMacro, M::RunKeyMacro, M::PauseKeyMacro, M::StopKeyMacro, M::DocumentMacros, M::MacroSecurityLevel,
    M::MacroLibrary, M::MacroReplace, M::BusinessTemplates];
pub(crate) const SAVE: &[M] = &[M::Save, M::SaveAs, M::SaveBlock, M::ExportPdf, M::SavePagesAsPictures, M::SaveDistribution, M::SaveHangul97,
    M::SavePhoneCopy, M::SaveSettings];
pub(crate) const NEW: &[M] = &[M::NewWindow, M::NewTab, M::New, M::DocumentMadang, M::StartAssistant];
pub(crate) const OPEN: &[M] = &[M::Open, M::OpenInNewTab, M::ReopenPreviousTabs];
const ASSISTANT: &[M] = &[M::ModelPrompt, M::ModelRewrite, M::ModelAgentLoop, M::ModelWithReference];
const PANES: &[M] = &[M::PaneOutline, M::PanePages, M::PaneClipboard, M::PaneStyles, M::PaneBookmarks, M::PaneObjects, M::PaneQuickRun,
    M::PaneDictionary, M::PaneSide, M::WorkspaceNavigationPane, M::WorkspaceChatPane, M::DocumentFocusView];

const EDIT: &[Item] = &[
    l(Icon::Cut, "오려\n두기", Cmd(M::Cut)),
    l(Icon::Copy, "복사하기", Cmd(M::Copy)),
    la(Icon::Paste, "붙이기", Split(M::Paste, PASTE)),
    la(Icon::FormatPainter, "모양\n복사", Split(M::CaptureBodyFormat, FORMAT_COPY)),
    la(Icon::ClearMarks, "조판 부호\n지우기", Split(M::RemoveControlCodes, CLEAR_MARKS)),
    Item::Sep,
    l(Icon::CharShape, "글자\n모양", Cmd(M::CharacterShapeDialog)),
    l(Icon::ParaShape, "문단\n모양", Cmd(M::ParagraphShapeDialog)),
    la(Icon::Style, "스타일", Split(M::ParagraphStyle, STYLE)),
    Item::Sep,
    l(Icon::Portrait, "세로", Cmd(M::PagePortrait)),
    l(Icon::Landscape, "가로", Cmd(M::PageLandscape)),
    la(Icon::PageMargin, "쪽\n여백", Menu(MARGIN)),
    l(Icon::MasterPage, "바탕쪽", Cmd(M::MasterPageEdit)),
    la(Icon::Columns, "단", Split(M::SectionColumnsDialog, COLUMNS)),
    Item::Sep,
    la(Icon::Shape, "도형", Menu(SHAPES)),
    la(Icon::Picture, "그림", Split(M::InsertPng, PICTURE)),
    la(Icon::Table, "표", Split(M::InsertTable, TABLE)),
    la(Icon::Chart, "차트", Split(M::InsertChart, context::CHART_INSERT)),
    Item::Sep,
    la(Icon::SelectObject, "개체\n선택", Split(M::SelectObjectMode, SELECT)),
    la(Icon::ProtectObject, "개체\n보호", Menu(PROTECT)),
    Item::Sep,
    la(Icon::Find, "찾기", Split(M::Find, FIND)),
    la(Icon::NextItem, "찾아가기", Split(M::GoTo, BROWSE)),
    la(Icon::Replace, "글자\n바꾸기", Split(M::ConvertHanja, CHANGE_TEXT)),
    l(Icon::Sort, "정렬", Cmd(M::SortParagraphs)),
];

const VIEW_MARKS: &[Small] = &[chk("문단 부호"), chk("조판 부호"), chk("교정 부호")];
const VIEW_OBJECTS: &[Small] = &[chk("그림"), chk("투명 선"), chk("메모")];
const VIEW_MEMOS: &[Small] = &[chk("메모 안내선"), chk("메모 내용")];
const VIEW_BARS: &[Small] = &[chk("상황 선"), chk("문서 탭"), chk("눈금자")];
const VIEW_FIT: &[Small] = &[s(Icon::FitPage, "쪽 맞춤", Cmd(M::FitPage)), s(Icon::FitWidth, "폭 맞춤", Cmd(M::FitWidth)),
    s(Icon::ZoomLock, "화면 잠금", Cmd(M::ZoomLock))];

const VIEW: &[Item] = &[
    l(Icon::PageOutline, "쪽\n윤곽", Do(Action::ViewToggle("쪽 윤곽"))),
    Item::Sep,
    la(Icon::DocumentColor, "문서\n보기 색", Do(Action::DocumentColourList)),
    Item::Sep,
    Item::Stack(VIEW_MARKS),
    Item::Stack(VIEW_OBJECTS),
    Item::Stack(VIEW_MEMOS),
    Item::Sep,
    Item::Stack(VIEW_BARS),
    la(Icon::FormScroll, "이동 막대/\n눈금자", Menu(&[M::ToggleHorizontalScrollBar, M::ToggleVerticalScrollBar, M::ToggleHorizontalRuler, M::ToggleVerticalRuler])),
    la(Icon::Toolbars, "도구\n상자", Menu(&[M::ToggleBasicToolbar, M::ToggleFormatToolbar, M::ToggleUserToolbar, M::CustomizeToolbars])),
    la(Icon::Grid, "격자", DoSplit(Action::ViewToggle("격자"), &[M::GridSettings])),
    la(Icon::Guides, "안내선", Do(Action::GuideList)),
    Item::Sep,
    la(Icon::HanjaShow, "한자\n발음 표시", Split(M::ToggleHanjaReading, &[M::ToggleHanjaReading, M::HanjaReadingSettings])),
    Item::Sep,
    la(Icon::TaskPane, "작업\n창", Menu(PANES)),
    Item::Sep,
    la(Icon::SplitView, "편집 화면\n나누기", Menu(&[M::SplitNone, M::SplitHorizontal, M::SplitVertical, M::SplitBoth, M::NextSplitPane])),
    la(Icon::Arrange, "창\n배열", Do(Action::ArrangeList)),
    la(Icon::SwitchWindow, "창\n전환", Do(Action::WindowList)),
    Item::Sep,
    la(Icon::Pages, "쪽\n배열", Menu(&[M::PagesAuto, M::PagesSingle, M::PagesTwo, M::PagesFacing, M::PagesGrid])),
    Item::Sep,
    l(Icon::ZoomOut, "축소", Cmd(M::ZoomOut)),
    l(Icon::ZoomIn, "확대", Cmd(M::ZoomIn)),
    Item::Sep,
    l(Icon::Zoom100, "100%", Cmd(M::ActualSize)),
    Item::Stack(VIEW_FIT),
];

const INSERT_HELP: &[Small] = &[
    sa(Icon::InputHelper, "입력 도우미", Menu(&[M::InputHelperPhrases, M::InputHelperOverlap, M::InputHelperLoanword, M::RomanizeSelection, M::InputHelperRomanRegister])),
    sa(Icon::Hanja, "한자 입력", Menu(HANJA)),
];
const INSERT_STOCK: &[Small] = &[sa(Icon::Phrase, "상용구", Menu(STOCK)), sa(Icon::Calendar, "날짜/시간", Menu(DATES)),
    s(Icon::Info, "문서 속성", Cmd(M::InsertDocumentProperty))];
// 하이퍼링크 이전·다음, beside 하이퍼링크 as in Hangul 2024's 입력 tab.
const INSERT_LINKS: &[Small] = &[s(Icon::PreviousChange, "", Cmd(M::HyperlinkBack)), s(Icon::NextChange, "", Cmd(M::HyperlinkForward))];

const INSERT: &[Item] = &[
    Item::Shapes,
    Item::Sep,
    la(Icon::Picture, "그림", Split(M::InsertPng, PICTURE)),
    la(Icon::Table, "표", Split(M::InsertTable, TABLE)),
    la(Icon::Chart, "차트", Split(M::InsertChart, context::CHART_INSERT)),
    l(Icon::Glyph, "글맵시", Cmd(M::InsertTextArt)),
    la(Icon::Equation, "수식", Split(M::InsertEquation, EQUATION)),
    la(Icon::Ole, "OLE\n개체", Split(M::InsertOleObject, OLE)),
    la(Icon::Video, "멀티\n미디어", Split(M::InsertVideo, MEDIA)),
    Item::Sep,
    la(Icon::FormObject, "양식\n개체", Menu(FORMS)),
    la(Icon::Field, "누름틀", Split(M::InsertInputField, FIELD)),
    la(Icon::Caption, "캡션", Menu(CAPTION)),
    Item::Sep,
    la(Icon::Footnote, "각주", Split(M::AddFootnote, FOOTNOTE)),
    la(Icon::Endnote, "미주", Split(M::AddEndnote, ENDNOTE)),
    la(Icon::Memo, "메모", Split(M::InsertBodyMemo, MEMO)),
    la(Icon::ProofMark, "교정\n부호", Menu(PROOF)),
    l(Icon::ObjectNote, "숨은\n설명", Cmd(M::InsertHiddenComment)),
    Item::Sep,
    la(Icon::Bookmark, "책갈피", Split(M::BodyBookmarks, BOOKMARK)),
    l(Icon::CrossRef, "상호\n참조", Cmd(M::InsertCrossReference)),
    Item::Sep,
    l(Icon::Hyperlink, "하이퍼링크", Cmd(M::InsertHyperlink)),
    Item::Stack(INSERT_LINKS),
    Item::Sep,
    l(Icon::Symbol, "문자표", Cmd(M::InsertSymbol)),
    Item::Stack(INSERT_HELP),
    Item::Stack(INSERT_STOCK),
    Item::Sep,
    l(Icon::Import, "문서\n끼워 넣기", Cmd(M::InsertDocument)),
];

const FORMAT_INDENT: &[Small] = &[
    s(Icon::IndentMore, "", Cmd(M::ParagraphFirstLineIndent)),
    s(Icon::IndentLess, "", Cmd(M::QuickHangingIndent)),
];
const FORMAT_LISTS: &[Small] = &[
    sa(Icon::Numbering, "", Split(M::ToggleNumbering, NUMBERING)),
    sa(Icon::Bullets, "", Split(M::ToggleBullet, BULLETS)),
];
const FORMAT_SPACING: &[Small] = &[
    s(Icon::LineSpacing, "", Do(Action::LineSpacingList)),
    s(Icon::LineSpacing, "", Cmd(M::ParagraphSpacingAfter)),
];
const FORMAT_STYLE_TOOLS: &[Small] = &[s(Icon::StyleAdd, "", Cmd(M::ParagraphStyleCreate)), s(Icon::Open, "", Cmd(M::ParagraphStyleImport))];
const FORMAT_SIZES: &[Small] = &[
    sa(Icon::CharSpacing, "자간", Menu(&[M::NarrowerSpacing, M::WiderSpacing])),
    sa(Icon::CharWidth, "장평", Menu(&[M::NarrowerRatio, M::WiderRatio])),
    sa(Icon::CharShape, "크기", Menu(&[M::BodySizeLarger, M::BodySizeSmaller, M::NormalCharacterShape])),
];
const FORMAT_MARKS: &[Small] = &[
    sa(Icon::Highlight, "형광펜", Split(M::HighlightText, HIGHLIGHT)),
    sa(Icon::FontColor, "글자 색", Menu(TEXT_COLOURS)),
    s(Icon::CharBorder, "글자 테두리", Cmd(M::CharacterBorder)),
];
const FORMAT_TABS: &[Small] = &[s(Icon::LineTabs, "탭 넣기", Cmd(M::InsertLineTabs)), s(Icon::IndentLess, "탭 빼기", Cmd(M::RemoveLineTabs))];

const FORMAT: &[Item] = &[
    Item::Gallery(Gallery::ParagraphStyles),
    Item::Stack(FORMAT_STYLE_TOOLS),
    l(Icon::StyleMadang, "스타일\n마당", Cmd(M::StyleMadang)),
    Item::Sep,
    l(Icon::CharShape, "글자\n모양", Cmd(M::CharacterShapeDialog)),
    Item::CharacterBlock,
    Item::Sep,
    Item::Stack(FORMAT_SIZES),
    Item::Stack(FORMAT_MARKS),
    Item::Sep,
    l(Icon::ParaShape, "문단\n모양", Cmd(M::ParagraphShapeDialog)),
    la(Icon::ParaAlign, "문단\n정렬", Menu(ALIGN)),
    Item::Stack(FORMAT_INDENT),
    Item::Sep,
    l(Icon::Outline, "개요", Cmd(M::ParagraphOutline)),
    Item::Stack(FORMAT_LISTS),
    Item::Sep,
    Item::Stack(FORMAT_SPACING),
    la(Icon::ParagraphOptions, "문단\n설정", Menu(PARAGRAPH)),
    Item::Stack(FORMAT_TABS),
];

const PAGE_COPIES: &[Small] = &[s(Icon::PageCopy, "쪽 복사하기", Cmd(M::CopyPage)), s(Icon::PagePaste, "쪽 붙이기", Cmd(M::PastePage)),
    s(Icon::EraseBreak, "쪽 지우기", Cmd(M::DeletePage))];

const PAGE: &[Item] = &[
    la(Icon::EditPaper, "편집\n용지", Split(M::PageSetup, PAPER)),
    l(Icon::Portrait, "세로", Cmd(M::PagePortrait)),
    l(Icon::Landscape, "가로", Cmd(M::PageLandscape)),
    la(Icon::PageMargin, "쪽\n여백", Menu(MARGIN)),
    Item::Sep,
    la(Icon::TextDirection, "글자\n방향", Do(Action::TextDirectionList)),
    Item::Sep,
    l(Icon::MasterPage, "바탕쪽", Cmd(M::MasterPageEdit)),
    la(Icon::Header, "머리말", Split(M::HeaderFooterDialog, HEADER)),
    la(Icon::Footer, "꼬리말", Split(M::HeaderFooterDialog, FOOTER)),
    l(Icon::PageBorder, "쪽 테두리/\n배경", Cmd(M::PageBorderDialog)),
    la(Icon::PageNumber, "쪽 번호\n매기기", Split(M::PageNumberPlacement, PAGE_NUMBER)),
    l(Icon::NewNumber, "새 번호로\n시작", Cmd(M::InsertNewNumber)),
    l(Icon::HidePage, "현재 쪽만\n감추기", Cmd(M::HideBodyPage)),
    la(Icon::LineNumbers, "줄\n번호", Menu(LINE_NUMBERS)),
    Item::Sep,
    l(Icon::PageBreak, "쪽\n나누기", Cmd(M::InsertPageBreak)),
    l(Icon::ColumnBreak, "단\n나누기", Cmd(M::InsertColumnBreak)),
    Item::Stack(PAGE_COPIES),
    Item::Sep,
    la(Icon::ColumnSetting, "단", Split(M::SectionColumnsDialog, COLUMNS)),
    l(Icon::ColumnSetBreak, "단 설정\n나누기", Cmd(M::InsertMultiColumnBreak)),
    Item::Sep,
    l(Icon::SectionSetting, "구역\n설정", Cmd(M::SectionSettings)),
    la(Icon::SectionBreak, "구역\n나누기", Split(M::InsertSectionBreak, &[M::InsertSectionBreak, M::MergeBodySection, M::RemoveEmptySection])),
    Item::Sep,
    la(Icon::Label, "라벨", Menu(&[M::LabelDocument, M::LabelAddPage])),
    l(Icon::Manuscript, "원고지", Cmd(M::ManuscriptDocument)),
];

const SECURITY: &[Item] = &[
    l(Icon::Password, "문서\n암호 설정", Cmd(M::ProtectOriginal)),
    l(Icon::PasswordChange, "문서 암호\n변경/해제", Cmd(M::ChangeDocumentPassword)),
    l(Icon::EditBox, "쓰기\n암호 입력", Cmd(M::UnlockWriting)),
    Item::Sep,
    l(Icon::Distribute, "배포용\n문서로 저장", Cmd(M::SaveDistribution)),
    l(Icon::DistributeEdit, "배포용\n문서 편집", Cmd(M::EditDistribution)),
    l(Icon::DistributePassword, "배포용 문서\n암호 변경/해제", Cmd(M::ChangeDistributionPassword)),
    Item::Sep,
    l(Icon::ProtectText, "선택\n글자 보호", Cmd(M::PrivacyProtectSelection)),
    l(Icon::PrivacyFind, "개인 정보\n찾아서 보호", Cmd(M::PrivacyProtect)),
    l(Icon::PrivacyRelease, "개인 정보\n보호 해제", Cmd(M::PrivacyRelease)),
    l(Icon::PrivacyPassword, "개인 정보\n보호 암호 변경", Cmd(M::PrivacyPasswordChange)),
    Item::Sep,
    l(Icon::DocumentSecurity, "문서\n보안 설정", Cmd(M::DocumentSecurityLevel)),
];

const REVIEW_STEPS: &[Small] = &[s(Icon::PreviousChange, "", Cmd(M::PreviousTrackedChange)), s(Icon::NextChange, "", Cmd(M::NextTrackedChange))];

const REVIEW: &[Item] = &[
    la(Icon::ProofMark, "교정\n부호", Menu(PROOF)),
    l(Icon::Link, "자료\n연결", Cmd(M::ProofMarkDataLink)),
    Item::Sep,
    l(Icon::History, "문서\n이력 관리", Cmd(M::DocumentVersions)),
    l(Icon::Compare, "문서\n비교", Cmd(M::CompareDocuments)),
    Item::Sep,
    la(Icon::TrackChanges, "변경\n내용 추적", Split(M::TrackChangesToggle, &[M::TrackChangesToggle, M::TrackUserName, M::TrackProtection])),
    l(Icon::ShowChanges, "안내문에\n표시", Cmd(M::TrackShowNotes)),
    la(Icon::ViewChanges, "변경\n내용 보기", Menu(&[M::ShowOriginalText, M::ShowOriginalWithChanges, M::ShowFinalWithChanges, M::ShowFinalText,
        M::TrackShowText, M::TrackShowFormats, M::TrackShowNotes, M::TrackShowMemos])),
    Item::Sep,
    l(Icon::Original, "원본", Cmd(M::ShowOriginalText)),
    l(Icon::OriginalChanges, "원본 및\n변경 내용", Cmd(M::ShowOriginalWithChanges)),
    l(Icon::FinalChanges, "최종본 및\n변경 내용", Cmd(M::ShowFinalWithChanges)),
    l(Icon::Final, "최종본", Cmd(M::ShowFinalText)),
    Item::Sep,
    la(Icon::Apply, "적용", Split(M::AcceptChangeAtCaret, &[M::AcceptChangeAtCaret, M::AcceptChangeNext, M::AcceptChangePrevious,
        M::AcceptShownChanges, M::AcceptTrackedChanges])),
    la(Icon::Reject, "적용\n안 함", Split(M::RejectChangeAtCaret, &[M::RejectChangeAtCaret, M::RejectChangeNext, M::RejectChangePrevious,
        M::RejectShownChanges, M::RejectTrackedChanges])),
    Item::Stack(REVIEW_STEPS),
    Item::Sep,
    l(Icon::NewMemo, "새\n메모", Cmd(M::InsertBodyMemo)),
    la(Icon::MemoMenu, "메모", Menu(MEMO)),
    l(Icon::MemoPane, "메모\n모양", Cmd(M::MemoShapeDialog)),
];

const TOOLS_CITE: &[Small] = &[s(Icon::Contents, "참고 문헌", Cmd(M::CitationBibliography)), sa(Icon::Style, "인용 스타일", Do(Action::CitationStyleList)),
    s(Icon::Redo, "새로 고침", Cmd(M::CitationRefresh))];

const TOOLS: &[Item] = &[
    la(Icon::Index, "색인", Menu(&[M::IndexMake, M::IndexMark])),
    la(Icon::Contents, "제목\n차례", Menu(&[M::MakeContents, M::RefreshContents, M::RefreshAllContents, M::MarkContentsTitle, M::HideContents])),
    Item::Sep,
    la(Icon::Citation, "인용", Menu(&[M::CitationAdd, M::CitationManage])),
    Item::Stack(TOOLS_CITE),
    Item::Sep,
    la(Icon::BlockCalc, "블록\n계산", Menu(&[M::TextBlockSum, M::TextBlockAverage, M::TableBlockSum, M::TableBlockAverage, M::TableBlockProduct,
        M::CalculateTableCell])),
    Item::Sep,
    la(Icon::Macro, "스크립트\n매크로", Menu(MACRO)),
    Item::Sep,
    l(Icon::Spelling, "맞춤법", Cmd(M::SpellingCheck)),
    la(Icon::QuickCorrect, "빠른\n교정", Do(Action::QuickCorrectList)),
    la(Icon::Dictionary, "사전", Split(M::HancomDictionary, &[M::HancomDictionary, M::HanjaDictionary, M::Thesaurus, M::WordDictionary])),
    Item::Sep,
    la(Icon::Translate, "번역", Split(M::TranslateText, &[M::TranslateText, M::TranslateParagraph, M::TranslateDocument, M::TranslateCancel, M::TranslateEnglish, M::TranslateKorean, M::TranslateJapanese, M::TranslateChinese])),
    Item::Sep,
    la(Icon::MailMerge, "메일\n머지", Menu(&[M::InsertMailMergeField, M::MakeMailMerge, M::FillBodyFormFields])),
    la(Icon::Presentation, "프레젠테이션", Split(M::RunPresentation, &[M::RunPresentation, M::PresentationSettings, M::PreviousPresentationSection, M::NextPresentationSection, M::PresentationRange])),
    Item::Sep,
    la(Icon::Keyboard, "글자판", Menu(&[M::ChangeKeyboardLayout, M::ShowKeyboardLayout, M::ToggleAutoKeyboard, M::ShowShortcutMatrix])),
    l(Icon::AddIn, "추가\n기능", Cmd(M::OptionalModules)),
    l(Icon::UserSettings, "사용자\n설정", Cmd(M::CustomizeToolbars)),
    l(Icon::Preferences, "환경\n설정", Cmd(M::Preferences)),
    Item::Sep,
    la(Icon::PrivacyChange, "개인 정보\n바꾸기", Menu(&[M::PrivacyReplaceNow, M::PrivacyFindReplace])),
    l(Icon::Asset, "업무\n관리", Cmd(M::Workspaces)),
    la(Icon::Assistant, "AI\n도우미", Menu(ASSISTANT)),
];

const HIDDEN_COMMENT: &[Item] = &[
    l(Icon::ClearMarks, "숨은 설명\n지우기", Cmd(M::DeleteHiddenComment)),
    l(Icon::Original, "닫기", Cmd(M::CloseHiddenComment)),
];

// Parts the 도형, 그림, 차트 and 글맵시 tabs share.
const LINES: &[Small] = &[sa(Icon::LineColour, "선 색", Cmd(M::ObjectLineColour)), sa(Icon::LineWidth, "선 굵기", Cmd(M::ObjectLineWidth)),
    sa(Icon::LineKind, "선 종류", Cmd(M::ObjectLineKind))];
const SHADE: &[Small] = &[s(Icon::ShadeUp, "음영 증가", Cmd(M::ObjectShadeDarker)), s(Icon::ShadeDown, "음영 감소", Cmd(M::ObjectShadeLighter))];
const WRAP_IN: &[Small] = &[s(Icon::AsCharacter, "글자처럼 취급", Cmd(M::ObjectTreatAsChar)), s(Icon::WrapSquare, "어울림", Cmd(M::ObjectWrapSquare)),
    s(Icon::WrapTopBottom, "자리 차지", Cmd(M::ObjectWrapTopBottom))];
const WRAP_OVER: &[Small] = &[s(Icon::InFront, "글 앞으로", Cmd(M::ObjectWrapFront)), s(Icon::BehindText, "글 뒤로", Cmd(M::ObjectWrapBehind)),
    s(Icon::TableSize, "크기 고정", Cmd(M::ObjectSizeProtect))];
const ORDER: &[Small] = &[sa(Icon::Forward, "앞으로", Split(M::ObjectForward, &[M::ObjectForward, M::ObjectToFront])),
    sa(Icon::Backward, "뒤로", Split(M::ObjectBackward, &[M::ObjectBackward, M::ObjectToBack])),
    sa(Icon::GroupObjects, "그룹", Menu(&[M::GroupObjects, M::UngroupObjects]))];
const OBJECT_REST: &[Small] = &[sa(Icon::Caption, "캡션", Menu(CAPTION)), sa(Icon::ProtectObject, "개체 보호", Menu(PROTECT)),
    s(Icon::ObjectNote, "개체 설명문", Cmd(M::ObjectDescription))];

const SHAPE_EDIT: &[Small] = &[s(Icon::PolygonEdit, "다각형 편집", Cmd(M::EditPolygonPoints)), s(Icon::Shape, "열기/닫기", Cmd(M::TogglePolygonClosed)),
    sa(Icon::Connector, "연결선 변경", Menu(&[M::ConnectorToStraight, M::ConnectorToBent, M::ConnectorToCurved, M::ConnectorNoArrow,
        M::ConnectorOneArrow, M::ConnectorTwoArrows]))];
const SHAPE_KEEP: &[Small] = &[sa(Icon::Arrowhead, "화살표 모양", Cmd(M::ObjectArrowKind)), s(Icon::Phrase, "그리기마당에 등록", Cmd(M::RegisterDrawingPiece)),
    s(Icon::SaveAs, "그림 파일로 저장", Cmd(M::SaveObjectAsPicture))];
const OBJECT_LOOK: &[M] = &[M::CopyObjectLook, M::PasteObjectLook, M::SetNewObjectLook, M::ResetNewObjectLook];
const FILL: &[M] = &[M::ObjectFillColour, M::ObjectNoFill, M::ObjectPattern, M::ObjectGradation, M::ObjectFillProperties];

const SHAPE: &[Item] = &[
    Item::Shapes,
    Item::Sep,
    Item::Gallery(Gallery::ShapeStyles),
    la(Icon::ObjectProperties, "도형\n속성", Split(M::ObjectProperties, &[M::ObjectProperties, M::ObjectLineProperties, M::ObjectFillProperties,
        M::ObjectShadowProperties, M::ObjectTextBoxProperties])),
    Item::Stack(SHAPE_EDIT),
    Item::Sep,
    la(Icon::ObjectLook, "개체 모양\n복사", Split(M::CopyObjectLook, OBJECT_LOOK)),
    Item::Stack(LINES),
    Item::Stack(SHAPE_KEEP),
    la(Icon::FillColour, "채우기", Split(M::ObjectFillColour, FILL)),
    Item::Stack(SHADE),
    la(Icon::ObjectShadow, "그림자", Menu(crate::object_commands::SHADOW)),
    Item::Sep,
    la(Icon::TextBox, "글상자", Menu(crate::object_commands::TEXT_BOX)),
    la(Icon::TextDirection, "글자\n방향", Do(Action::TextDirectionList)),
    Item::Sep,
    Item::Stack(WRAP_IN),
    Item::Stack(WRAP_OVER),
    Item::Stack(ORDER),
    la(Icon::AlignObjects, "맞춤", Menu(crate::object_commands::ALIGN)),
    la(Icon::TurnObject, "회전", Menu(crate::object_commands::TURN)),
    Item::Stack(OBJECT_REST),
];

const PICTURE_TONES: &[Small] = &[sa(Icon::Brightness, "밝기", Cmd(M::PictureBrightness)), sa(Icon::Contrast, "대비", Cmd(M::PictureContrast)),
    sa(Icon::Tone, "색조 조정", Menu(&[M::PictureGrayscale, M::PictureBlackWhite, M::PictureWatermark, M::PictureTransparency]))];
const PICTURE_EFFECTS: &[Small] = &[sa(Icon::ObjectShadow, "그림자", Cmd(M::PictureShadow)), sa(Icon::Reflection, "반사", Cmd(M::PictureReflection)),
    sa(Icon::Glow, "네온", Cmd(M::PictureGlow))];
const PICTURE_EDGES: &[Small] = &[sa(Icon::SoftEdge, "옅은 테두리", Cmd(M::PictureSoftEdge)), sa(Icon::PictureMargin, "여백", Cmd(M::PictureMargins)),
    s(Icon::Preferences, "효과 속성", Cmd(M::PictureEffectProperties))];
const PICTURE_FILES: &[M] = &[M::ReplacePicture, M::SavePicture, M::SaveAllPictures, M::SaveObjectAsPicture, M::EmbedPicture, M::RefreshLinkedPictures,
    M::PictureInformation, M::RegisterDrawingPiece, M::PlayVideo];

const PICTURES: &[Item] = &[
    la(Icon::Picture, "그림\n넣기", Split(M::InsertPng, PICTURE)),
    Item::Sep,
    Item::Gallery(Gallery::PictureStyles),
    l(Icon::ObjectProperties, "그림\n속성", Cmd(M::ObjectProperties)),
    la(Icon::ReplacePicture, "바꾸기/\n저장", Split(M::ReplacePicture, PICTURE_FILES)),
    Item::Sep,
    l(Icon::Crop, "자르기", Cmd(M::PictureCrop)),
    l(Icon::PictureReset, "원래\n그림으로", Cmd(M::PictureOriginal)),
    Item::Stack(PICTURE_TONES),
    Item::Stack(LINES),
    Item::Stack(PICTURE_EFFECTS),
    Item::Stack(PICTURE_EDGES),
    l(Icon::ReducePicture, "줄이기", Cmd(M::ReducePictures)),
    Item::Sep,
    Item::Stack(WRAP_IN),
    Item::Stack(WRAP_OVER),
    Item::Stack(ORDER),
    la(Icon::AlignObjects, "맞춤", Menu(crate::object_commands::ALIGN)),
    la(Icon::TurnObject, "회전", Menu(crate::object_commands::TURN)),
    Item::Stack(OBJECT_REST),
];

const BORDERS: &[M] = &[M::CellBorderAll, M::CellBorderOutside, M::CellBorderInside, M::CellBorderInsideHorizontal, M::CellBorderInsideVertical,
    M::CellBorderTop, M::CellBorderBottom, M::CellBorderLeft, M::CellBorderRight, M::CellDiagonalDown, M::CellDiagonalUp, M::CellBorderNone];
const BORDER_LINES: &[Small] = &[sa(Icon::LineKind, "테두리 종류", Cmd(M::CellLineKind)), sa(Icon::LineWidth, "테두리 굵기", Cmd(M::CellLineWidth)),
    sa(Icon::LineColour, "테두리 색", Cmd(M::CellLineColour))];
const CELL_FILLS: &[M] = &[M::CellFillColour, M::CellFillNone, M::CellShadeMore, M::CellShadeLess, M::CellFillDialog];
const CELL_SHADES: &[Small] = &[s(Icon::ShadeUp, "셀 음영 증가", Cmd(M::CellShadeMore)), s(Icon::ShadeDown, "셀 음영 감소", Cmd(M::CellShadeLess)),
    s(Icon::ClearMarks, "셀 음영 없음", Cmd(M::CellFillNone))];
const CELL_LOOKS: &[M] = &[M::CellLookEach, M::CellLookAsOne, M::CellFillDialog];

const TABLE_DESIGN: &[Item] = &[
    Item::Gallery(Gallery::TableDesigns),
    l(Icon::TableDesign, "표마당", Cmd(M::TableGallery)),
    Item::Sep,
    la(Icon::CellFill, "셀\n배경", Split(M::CellFillColour, CELL_FILLS)),
    Item::Stack(CELL_SHADES),
    Item::Sep,
    la(Icon::CellBorder, "테두리", Menu(BORDERS)),
    Item::Stack(BORDER_LINES),
    la(Icon::ObjectLook, "셀 테두리/\n배경", Menu(CELL_LOOKS)),
    Item::Sep,
    l(Icon::DrawTable, "표\n그리기", Cmd(M::DrawTable)),
    l(Icon::EraseTable, "표\n지우개", Cmd(M::EraseTable)),
    Item::Sep,
    l(Icon::ObjectProperties, "표/셀\n속성", Cmd(M::TableProperties)),
];

const TABLE_ROWS: &[Small] = &[s(Icon::RowAbove, "위에 줄 추가", Cmd(M::InsertRowAbove)), s(Icon::RowBelow, "아래에 줄 추가", Cmd(M::InsertRowBelow)),
    s(Icon::DeleteStrip, "줄 지우기", Cmd(M::DeleteTableRow))];
const TABLE_COLUMNS: &[Small] = &[s(Icon::ColumnLeft, "왼쪽에 칸 추가", Cmd(M::InsertColumnLeft)), s(Icon::ColumnRight, "오른쪽에 칸 추가", Cmd(M::InsertColumnRight)),
    s(Icon::DeleteStrip, "칸 지우기", Cmd(M::DeleteTableColumn))];
const TABLE_EQUAL: &[Small] = &[s(Icon::EqualHeight, "셀 높이를 같게", Cmd(M::EqualTableRows)), s(Icon::EqualWidth, "셀 너비를 같게", Cmd(M::EqualTableColumns)),
    sa(Icon::TableSize, "크기 조절", Menu(&[M::TallerTableRows, M::ShorterTableRows, M::WiderTableColumns, M::NarrowerTableColumns, M::TableCellSize]))];
const TABLE_PARTS: &[Small] = &[s(Icon::SplitTable, "표 나누기", Cmd(M::SplitTableAtRow)), s(Icon::JoinTable, "표 붙이기", Cmd(M::JoinTableWithNext)),
    s(Icon::FlipTable, "표 뒤집기", Cmd(M::TableFlip))];
const TABLE_SUMS: &[Small] = &[sa(Icon::BlockCalc, "블록 계산식", Menu(&[M::TableBlockSum, M::TableBlockAverage, M::TableBlockProduct])),
    sa(Icon::BlockCalc, "쉬운 계산식", Menu(&[M::CalculateTableCell, M::FillTableFormulas, M::FillTableFormulaValues, M::EditStoredTableFormula])),
    sa(Icon::Thousands, "자릿점", Menu(&[M::InsertThousandsSeparators, M::RemoveThousandsSeparators]))];
const TABLE_FILLS: &[M] = &[M::AutoFillTable, M::AutoFillContents, M::FillTableIntegers, M::FillTableCopies, M::FillTableDatesDaily, M::FillTableDatesWeekly,
    M::FillTableDatesDayInterval, M::FillTableDatesMonthly, M::FillTableDatesYearly];
const CELL_ALIGNS: &[M] = &[M::CellAlignTopLeft, M::CellAlignTopCentre, M::CellAlignTopRight, M::CellAlignMiddleLeft, M::CellAlignMiddleCentre,
    M::CellAlignMiddleRight, M::CellAlignBottomLeft, M::CellAlignBottomCentre, M::CellAlignBottomRight];
const CELL_VERTICALS: &[Small] = &[s(Icon::RowAbove, "위쪽 정렬", Cmd(M::CellVerticalTop)), s(Icon::CellAlign, "중간 정렬", Cmd(M::CellVerticalMiddle)),
    s(Icon::RowBelow, "아래쪽 정렬", Cmd(M::CellVerticalBottom))];
const TABLE_MARGINS: &[M] = &[M::CellMarginNone, M::CellMarginNarrow, M::CellMarginNormal, M::CellMarginWide, M::CellMarginDialog, M::TableInnerMarginDialog,
    M::TableMarginNone, M::TableMarginNarrow, M::TableMarginNormal, M::TableMarginWide, M::TableMarginDialog];
const TABLE_TEXT: &[Small] = &[s(Icon::ParaAlign, "표를 문자열로", Cmd(M::ConvertTableToText)), s(Icon::Table, "문자열을 표로", Cmd(M::ConvertTabularText)),
    s(Icon::Sort, "정렬", Cmd(M::SortParagraphs))];

const TABLE_LAYOUT: &[Item] = &[
    l(Icon::ObjectProperties, "표/셀\n속성", Cmd(M::TableProperties)),
    Item::Sep,
    l(Icon::ColumnRight, "줄/칸\n추가", Cmd(M::InsertTableStrips)),
    la(Icon::DeleteStrip, "줄/칸\n지우기", Split(M::DeleteTableStrips, &[M::DeleteTableStrips, M::DeleteTableRow, M::DeleteTableColumn, M::DeleteTableCells])),
    Item::Stack(TABLE_ROWS),
    Item::Stack(TABLE_COLUMNS),
    Item::Sep,
    la(Icon::SplitCell, "셀\n나누기", Split(M::SplitTableCells, &[M::SplitTableCells, M::SplitTableCell])),
    l(Icon::MergeCell, "셀\n합치기", Cmd(M::MergeTableCells)),
    Item::Stack(TABLE_EQUAL),
    Item::Stack(TABLE_PARTS),
    Item::Sep,
    l(Icon::Formula, "계산식", Cmd(M::TableFormula)),
    Item::Stack(TABLE_SUMS),
    la(Icon::AutoFill, "채우기", Split(M::AutoFillTable, TABLE_FILLS)),
    Item::Sep,
    la(Icon::CellAlign, "내용\n정렬", Menu(CELL_ALIGNS)),
    Item::Stack(CELL_VERTICALS),
    la(Icon::TextDirection, "글자\n방향", Do(Action::TextDirectionList)),
    la(Icon::PictureMargin, "표·셀\n여백", Menu(TABLE_MARGINS)),
    la(Icon::Caption, "캡션", Menu(CAPTION)),
    Item::Sep,
    l(Icon::TableBreak, "나눔", Cmd(M::TablePagination)),
    Item::Stack(TABLE_TEXT),
];

const CHART: &[Item] = &[
    l(Icon::Chart, "차트\n종류 변경", Cmd(M::ChangeChartKind)),
    la(Icon::ShapeGallery, "차트\n구성 추가", Split(M::ChartParts, context::CHART_PARTS)),
    la(Icon::ViewPage, "차트\n레이아웃", Split(M::ChartDesign, context::CHART_LAYOUTS)),
    la(Icon::DocumentColor, "계열색\n바꾸기", Menu(context::CHART_COLOURS)),
    Item::Gallery(Gallery::ChartStyles),
    Item::Sep,
    l(Icon::FlipTable, "행/열\n전환", Cmd(M::ChartTurnRows)),
    l(Icon::Table, "차트\n데이터 편집", Cmd(M::EditChartData)),
    l(Icon::ObjectLook, "선택 영역\n서식", Cmd(M::ChartFormat)),
    Item::Sep,
    l(Icon::ObjectProperties, "개체\n속성", Cmd(M::ObjectProperties)),
    Item::Stack(WRAP_IN),
    Item::Stack(WRAP_OVER),
    Item::Stack(ORDER),
    la(Icon::AlignObjects, "맞춤", Menu(crate::object_commands::ALIGN)),
    Item::Stack(OBJECT_REST),
];

const TEXT_ART: &[Item] = &[
    l(Icon::Glyph, "새\n글맵시", Cmd(M::InsertTextArt)),
    Item::Sep,
    l(Icon::EditBox, "내용\n편집", Cmd(M::EditTextArt)),
    la(Icon::ParaAlign, "문단\n정렬", Menu(context::TEXT_ART_ALIGN)),
    la(Icon::ObjectShadow, "그림자\n모양", Menu(context::TEXT_ART_SHADOW)),
    Item::Sep,
    l(Icon::ObjectProperties, "개체\n속성", Cmd(M::ObjectProperties)),
    Item::Stack(WRAP_IN),
    Item::Stack(WRAP_OVER),
    Item::Stack(ORDER),
    la(Icon::AlignObjects, "맞춤", Menu(crate::object_commands::ALIGN)),
    la(Icon::TurnObject, "회전", Menu(crate::object_commands::TURN)),
    Item::Stack(OBJECT_REST),
];

const PAGE_FIELDS: &[Small] = &[s(Icon::PageNumber, "쪽 번호 넣기", Cmd(M::InsertPageNumberField)), s(Icon::NewNumber, "전체 쪽수 넣기", Cmd(M::InsertPageCountField))];

const HEADER_FOOTER: &[Item] = &[
    l(Icon::PreviousItem, "이전", Cmd(M::HeaderFooterPrevious)),
    l(Icon::NextItem, "다음", Cmd(M::HeaderFooterNext)),
    l(Icon::DeleteItem, "지우기", Cmd(M::HeaderFooterDelete)),
    Item::Sep,
    Item::Stack(PAGE_FIELDS),
    Item::Sep,
    l(Icon::PageMargin, "여백\n보기", Cmd(M::MasterShowMargins)),
    Item::Sep,
    l(Icon::CloseScreen, "닫기", Cmd(M::StoryScreenClose)),
];

const MASTER_KINDS: &[Small] = &[s(Icon::MasterBoth, "양쪽", Cmd(M::MasterKindBoth)), s(Icon::MasterOdd, "홀수 쪽", Cmd(M::MasterKindOdd)),
    s(Icon::MasterEven, "짝수 쪽", Cmd(M::MasterKindEven))];
const MASTER_PAGES: &[Small] = &[s(Icon::MasterLast, "구역 마지막 쪽", Cmd(M::MasterKindLast)), s(Icon::MasterPage1, "구역 임의 쪽", Cmd(M::MasterKindPage))];
const MASTER_SECTIONS: &[Small] = &[s(Icon::PreviousItem, "이전 구역으로", Cmd(M::MasterPreviousSection)), s(Icon::NextItem, "이후 구역으로", Cmd(M::MasterNextSection)),
    s(Icon::SectionBreak, "새 구역 만들기", Cmd(M::MasterNewSection))];
const MASTER_OPTIONS: &[Small] = &[s(Icon::InFront, "인쇄 시 맨 위로", Cmd(M::MasterToFront)), s(Icon::HidePage, "첫 쪽 제외", Cmd(M::MasterHideFirst)),
    s(Icon::Overlap, "겹치게 하기", Cmd(M::MasterOverlap))];
const MASTER_VIEW: &[Small] = &[s(Icon::PageMargin, "여백 보기", Cmd(M::MasterShowMargins)), s(Icon::Grid, "격자 보기", Do(Action::ViewToggle("격자")))];

const MASTER: &[Item] = &[
    l(Icon::MasterPage, "바탕쪽\n종류", Cmd(M::MasterPageKinds)),
    Item::Stack(MASTER_KINDS),
    Item::Stack(MASTER_PAGES),
    Item::Sep,
    Item::Stack(MASTER_SECTIONS),
    l(Icon::PreviousItem, "이전\n바탕쪽", Cmd(M::MasterPrevious)),
    l(Icon::NextItem, "이후\n바탕쪽", Cmd(M::MasterNext)),
    Item::Sep,
    la(Icon::DeleteItem, "바탕쪽\n지우기", Split(M::MasterDelete, &[M::MasterDelete, M::MasterDeleteSection, M::MasterDeleteAll])),
    Item::Stack(MASTER_OPTIONS),
    Item::Sep,
    l(Icon::Import, "바탕쪽\n가져오기", Cmd(M::MasterImport)),
    l(Icon::Link, "앞 구역\n바탕쪽 연결", Cmd(M::MasterLinkPrevious)),
    Item::Sep,
    Item::Stack(MASTER_VIEW),
    Item::Stack(PAGE_FIELDS),
    la(Icon::Field, "바탕쪽\n문구", Menu(&[M::SectionMasterLine, M::SectionMasterPosition])),
    Item::Sep,
    l(Icon::CloseScreen, "닫기", Cmd(M::StoryScreenClose)),
];

const NOTE_CONVERT: &[Small] = &[s(Icon::Endnote, "모든 각주를 미주로", Cmd(M::ConvertFootnotes)), s(Icon::Footnote, "모든 미주를 각주로", Cmd(M::ConvertEndnotes)),
    s(Icon::ConvertNotes, "각주와 미주 서로 바꾸기", Cmd(M::ExchangeNotes))];
const NOTE: &[Item] = &[
    la(Icon::Footnote, "각주", Split(M::AddFootnote, FOOTNOTE)),
    la(Icon::Endnote, "미주", Split(M::AddEndnote, ENDNOTE)),
    Item::Sep,
    l(Icon::Preferences, "각주/미주\n모양", Cmd(M::NoteShape)),
    Item::Sep,
    l(Icon::PreviousItem, "이전\n주석으로", Cmd(M::PreviousNote)),
    l(Icon::NextItem, "다음\n주석으로", Cmd(M::NextNote)),
    Item::Sep,
    l(Icon::DeleteItem, "주석\n지우기", Cmd(M::DeleteNote)),
    l(Icon::SaveAs, "주석\n저장하기", Cmd(M::SaveNotes)),
    Item::Sep,
    l(Icon::ConvertNotes, "각주↔미주", Cmd(M::ConvertNote)),
    Item::Stack(NOTE_CONVERT),
    Item::Sep,
    l(Icon::NewNumber, "번호\n다시 삽입", Cmd(M::RestoreNoteNumber)),
];

const MEMO_SHOW: &[Small] = &[s(Icon::Memo, "모든 메모 표시", Cmd(M::ToggleMemos)), s(Icon::MemoGuide, "메모 안내선 표시", Cmd(M::ToggleMemoGuides)),
    s(Icon::MemoPane, "메모 내용 보기", Cmd(M::ToggleMemoPane))];
const MEMOS: &[Item] = &[
    l(Icon::NewMemo, "새\n메모", Cmd(M::InsertBodyMemo)),
    l(Icon::EditBox, "메모\n편집", Cmd(M::EditBodyMemo)),
    l(Icon::DeleteItem, "메모\n지우기", Cmd(M::DeleteBodyMemo)),
    Item::Sep,
    Item::Stack(MEMO_SHOW),
    l(Icon::Preferences, "메모\n모양", Cmd(M::MemoShapeDialog)),
    Item::Sep,
    l(Icon::PreviousItem, "이전", Cmd(M::PreviousBodyMemo)),
    l(Icon::NextItem, "다음", Cmd(M::NextBodyMemo)),
    l(Icon::Find, "메모\n찾기", Cmd(M::FindBodyMemo)),
];

const FORM: &[Item] = &[
    l(Icon::PushButton, "명령\n단추", Cmd(M::InsertFormPushButton)),
    l(Icon::CheckBox, "선택\n상자", Cmd(M::InsertFormCheckBox)),
    l(Icon::ComboBox, "콤보\n상자", Cmd(M::InsertFormComboBox)),
    l(Icon::ListBox, "목록\n상자", Cmd(M::InsertFormListBox)),
    l(Icon::RadioButton, "라디오\n단추", Cmd(M::InsertFormRadioButton)),
    l(Icon::EditBox, "입력\n상자", Cmd(M::InsertFormEdit)),
    l(Icon::FormScroll, "스크롤\n막대", Cmd(M::InsertFormScrollBar)),
    Item::Sep,
    l(Icon::FormDesign, "양식\n편집 상태", Cmd(M::FormDesignMode)),
    l(Icon::ObjectProperties, "개체\n속성", Cmd(M::FormProperties)),
    l(Icon::CharShape, "글자\n모양", Cmd(M::FormCharacterShape)),
    l(Icon::RadioGroup, "라디오\n그룹 묶기", Cmd(M::FormRadioGroup)),
];

const XML: &[Item] = &[
    l(Icon::XmlDocument, "XML 서식\n만들기", Cmd(M::XmlFormCreate)),
    l(Icon::StyleMadang, "XML\n서식마당", Cmd(M::XmlFormMadang)),
    Item::Sep,
    l(Icon::Open, "XML 문서\n불러오기", Cmd(M::XmlDocumentOpen)),
    l(Icon::SaveAs, "XML 문서\n저장하기", Cmd(M::XmlDocumentSave)),
    l(Icon::Validate, "유효성\n검사하기", Cmd(M::XmlValidate)),
    Item::Sep,
    l(Icon::XmlField, "필드\n생성하기", Cmd(M::XmlFieldCreate)),
    l(Icon::PageCopy, "필드\n반복하기", Cmd(M::XmlFieldRepeat)),
    l(Icon::ComboBox, "필드 종류\n바꾸기", Cmd(M::XmlFieldType)),
    l(Icon::DeleteItem, "필드\n삭제하기", Cmd(M::XmlFieldDelete)),
    Item::Sep,
    l(Icon::XmlGroup, "필드 그룹\n설정하기", Cmd(M::XmlGroupSet)),
    l(Icon::SplitCell, "필드 그룹\n해제하기", Cmd(M::XmlGroupRelease)),
    l(Icon::Find, "필드 그룹\n표시하기", Cmd(M::XmlGroupShow)),
    l(Icon::PageCopy, "필드 그룹\n반복하기", Cmd(M::XmlGroupRepeat)),
    l(Icon::DeleteItem, "필드 그룹\n삭제하기", Cmd(M::XmlGroupDelete)),
];

pub(crate) fn tab_items(tab: usize) -> &'static [Item] {
    match tab {
        HIDDEN_COMMENT_TAB => HIDDEN_COMMENT,
        SHAPE_TAB => SHAPE,
        PICTURE_TAB => PICTURES,
        TABLE_DESIGN_TAB => TABLE_DESIGN,
        TABLE_LAYOUT_TAB => TABLE_LAYOUT,
        CHART_TAB => CHART,
        TEXT_ART_TAB => TEXT_ART,
        HEADER_FOOTER_TAB => HEADER_FOOTER,
        MASTER_TAB => MASTER,
        NOTE_TAB => NOTE,
        MEMO_TAB => MEMOS,
        FORM_TAB => FORM,
        XML_TAB => XML,
        0 => EDIT,
        1 => VIEW,
        2 => INSERT,
        3 => FORMAT,
        4 => PAGE,
        5 => SECURITY,
        6 => REVIEW,
        _ => TOOLS,
    }
}

/// The groups of a tab: what stands between two separators.
pub(crate) fn tab_groups(tab: usize) -> Vec<&'static [Item]> {
    tab_items(tab).split(|item| matches!(item, Item::Sep)).filter(|group| !group.is_empty()).collect()
}

/// The first icon and name of a group, for the one button it folds into when the window is narrow.
pub(crate) fn group_face(group: &[Item]) -> (Icon, &'static str) {
    for item in group {
        match item {
            Item::Large(large) => return (large.icon, large.label),
            Item::Gallery(gallery) => return (gallery.icon(), gallery.name()),
            Item::Shapes => return (Icon::Shape, "도형"),
            Item::CharacterBlock => return (Icon::CharShape, "글자\n서식"),
            Item::Stack(rows) => {
                if let Some(row) = rows.iter().find(|row| !row.label.is_empty()) {
                    return (row.icon.unwrap_or(Icon::ViewPage), row.label);
                }
            }
            Item::Sep => {}
        }
    }
    (Icon::ViewPage, "명령")
}

/// Everything a folded group holds, as the rows of its menu. A row without a label takes its
/// command's title.
pub(crate) fn group_rows(group: &[Item]) -> Vec<(&'static str, Act)> {
    let mut rows = Vec::new();
    for item in group {
        match *item {
            Item::Large(large) => rows.push((large.label, large.act)),
            Item::Stack(stack) => rows.extend(stack.iter().map(|row| (row.label, row.act))),
            Item::Shapes => rows.push(("도형", Menu(SHAPES))),
            Item::Gallery(gallery) => rows.push((gallery.name(), Do(Action::GalleryList(gallery)))),
            Item::CharacterBlock => rows.extend([
                ("글꼴 언어", Do(Action::FontLanguageList)), ("글꼴", Do(Action::FontList)), ("글자 크기", Do(Action::SizeList)),
                ("", Cmd(M::Bold)), ("", Cmd(M::Italic)), ("", Cmd(M::Underline)), ("", Cmd(M::Strikethrough)),
                ("", Cmd(M::BodySuperscript)), ("", Cmd(M::BodySubscript)),
                ("형광펜", Do(Action::HighlightList)), ("글자 색", Do(Action::ColorList)),
            ]),
            Item::Sep => {}
        }
    }
    rows
}
