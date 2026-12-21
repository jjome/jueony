use std::path::PathBuf;
use crate::preview::{Preview, TableFillKind};
use jueony_editor_native::TableDateStep;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        AppendMenuW, CreateMenu, CreatePopupMenu, DeleteMenu, DestroyMenu, GetMenuItemCount, GetPropW, GetSubMenu, HMENU,
        EnableMenuItem, MF_BYCOMMAND, MF_BYPOSITION, MF_ENABLED, MF_GRAYED, MF_POPUP, MF_STRING, RemovePropW, SetPropW,
    },
};
use windows::Win32::Foundation::HANDLE;
use windows::core::{PCWSTR, Result, w};

#[repr(u16)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MenuCommand {
    New = 1000,
    Open,
    Save,
    SaveAs,
    ExportPdf,
    Print,
    Recover,
    Close,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Bold,
    Italic,
    Underline,
    Find,
    Replace,
    PreviousPage,
    NextPage,
    FitPage,
    ActualSize,
    Workspaces,
    ModelPrompt,
    ModelOpenAi,
    ModelClaude,
    ModelGemini,
    ModelHyperClova,
    ModelRewrite,
    PageSetup,
    InsertPng,
    ModelWithReference,
    WorkspaceChat,
    InsertTable,
    MacroReplace,
    CompareBody,
    InsertRowAbove,
    InsertRowBelow,
    MacroLibrary,
    EditHeader,
    EditFooter,
    PrintPreview,
    ParagraphLeft,
    ParagraphCenter,
    ParagraphRight,
    ParagraphJustify,
    ParagraphDistribute,
    ParagraphSplit,
    CreateHeader,
    CreateFooter,
    InsertSymbol,
    SaveStartupView,
    InsertColumnLeft,
    InsertColumnRight,
    PrintTwoUp,
    PrintFourUp,
    NewTab,
    OpenInNewTab,
    CloseTab,
    InsertPageBreak,
    MarkMergeStart,
    MergeTableCells,
    SplitTableCell,
    PrintOrdered,
    SectionDefaultTabs,
    ParagraphTabs,
    FillTableIntegers,
    FillTableDatesDaily,
    FillTableDatesMonthly,
    FillTableDatesYearly,
    CalculateTableCell,
    FillTableFormulas,
    InsertSectionBreak = 1500,
    FontHangul = 1501,
    FontLatin,
    FontHanja,
    FontJapanese,
    FontOther,
    FontSymbol,
    FontUser,
    MergeBodySection = 1508,
    RemoveEmptySection = 1593,
    RemoveBodyPage = 1620,
    CaptureBodyPageText = 1621,
    PasteBodyPageText = 1622,
    /// Hangul's 쪽 복사하기, 쪽 붙이기 and 쪽 지우기: whole pages with their tables, pictures and notes.
    CopyPage = 10200,
    PastePage = 10201,
    DeletePage = 10202,
    HideBodyPage = 1623,
    PasteBodyPageWeight = 1624,
    CaptureInlinePng = 1625,
    PasteInlinePng = 1626,
    CapturePngBodyPage = 1627,
    AppendPngBodyPage = 1628,
    ParagraphStyle = 1509,
    ParagraphStyleRename = 1582,
    DeleteUnusedParagraphStyle = 1922,
    ParagraphStyleAlignment = 1852,
    ParagraphStyleNext = 1908,
    UserStyleShortcuts = 1637,
    PreviewStyleGallery = 1701,
    ImportStyleGallery = 1899,
    ApplyStyleGalleryShortcuts = 1705,
    ParagraphBothMarginKeys = 1706,
    CharacterStyleDefinition = 1707,
    CharacterStyleCreate = 1902,
    CharacterStyleRename = 1916,
    DeleteUnusedCharacterStyle = 1934,
    CharacterStyle = 1575,
    ParagraphFirstLineIndent = 1510,
    SectionTwoColumns = 1511,
    ParagraphSpacingAfter = 1512,
    EditObjectCaption = 1513,
    EditFirstTableCaption = 1861,
    SectionOneColumn = 1514,
    ParagraphStyleCreate = 1515,
    ResizePicture = 1516,
    DeletePicture = 1942,
    /// 그림 바꾸기: another file in the chosen picture's frame.
    ReplacePicture = 11400,
    /// 삽입 그림 저장하기.
    SavePicture = 11401,
    /// 모든 삽입 그림 저장하기.
    SaveAllPictures = 11402,
    /// 용량 줄이기 설정.
    ReducePictures = 11403,
    /// 연결 그림 새로 고침.
    RefreshLinkedPictures = 11404,
    /// 그림 정보: the pictures with their links.
    PictureInformation = 11405,
    /// 스크린 샷.
    InsertScreenShot = 11406,
    /// 그리기마당.
    DrawingGallery = 11407,
    /// 그리기마당에 등록.
    RegisterDrawingPiece = 11408,
    /// 그림 파일로 저장: the chosen object as a picture file.
    SaveObjectAsPicture = 11409,
    /// 동영상 넣기.
    InsertVideo = 11410,
    /// 소리 넣기.
    InsertSound = 11411,
    /// 동영상 재생.
    PlayVideo = 11412,
    /// 편집 › OLE 연결.
    OleLinks = 11413,
    /// 문서에 포함 on a linked picture.
    EmbedPicture = 11414,
    SectionColumnsDialog = 1517,
    SectionMasterLine = 1518,
    EditFootnote = 1550,
    EditEndnote = 1551,
    ViewBodyEndnote = 1900,
    ViewDirectCellEndnote = 1862,
    PreviousEndnote = 1552,
    NextEndnote = 1553,
    EditBodyInputField = 1557,
    InspectEquation = 1519,
    SectionSolidBackground = 1520,
    SectionOddBackground = 1525,
    SectionEvenBackground = 1526,
    ParagraphStyleImport = 1521,
    EditTextBox = 1522,
    ViewTextBoxParagraphs = 1838,
    AuditCells = 1523,
    EditCellBlockFocus = 1931,
    ResetStartupView = 1929,
    ExportStartupView = 1527,
    ImportStartupView = 1528,
    RenameBodyBookmark = 1554,
    DeleteBodyBookmark = 1555,
    AddBodyBookmark = 1556,
    ParagraphNumbering = 1524,
    ParagraphOutline = 1594,
    CreateBasicNumbering = 1595,
    CloneBasicNumbering = 1598,
    EditBodyMemo = 1558,
    ParagraphBullet = 1529,
    CreateBasicBullet = 1592,
    ParagraphSolidBackground = 1612,
    ParagraphSolidBorder = 1613,
    ExportParagraphStyle = 1530,
    ExportPortableParagraphStyles = 1886,
    ExportPortableParagraphStyleBundle = 1928,
    ImportPortableParagraphStyles = 1887,
    ExportParagraphOutlineBinding = 1893,
    ImportParagraphOutlineBinding = 1894,
    TablePagination = 1548,
    AllSectionsPageSetup = 1549,
    DeleteBodyMemo = 1559,
    FindBodyMemo = 1560,
    /// 모든 메모 표시, 메모 안내선 표시, 메모 내용 보기 and 메모 모양.
    ToggleMemos = 11100,
    ToggleMemoGuides = 11101,
    ToggleMemoPane = 11102,
    MemoShapeDialog = 11103,
    PreviousBodyMemo = 1561,
    NextBodyMemo = 1562,
    PreviousFootnote = 1563,
    NextFootnote = 1564,
    /// 이전/다음 주석 of either kind, 주석 지우기, 각주/미주 변환, 주석 저장하기 and 번호 다시 삽입.
    PreviousNote = 11120,
    NextNote = 11121,
    DeleteNote = 11122,
    ConvertNote = 11123,
    ConvertFootnotes = 11124,
    ConvertEndnotes = 11125,
    ExchangeNotes = 11126,
    SaveNotes = 11127,
    RestoreNoteNumber = 11128,
    AddEndnote = 1935,
    AddFootnote = 1565,
    SectionLineNumbers = 1566,
    FindBodyBookmark = 1567,
    PreviousBodyBookmark = 1568,
    NextBodyBookmark = 1569,
    BackBodyBookmark = 1570,
    ForwardBodyBookmark = 1571,
    SectionPageBorderPolicy = 1572,
    TableCellSize = 1573,
    SectionMasterPosition = 1574,
    SectionOddGradient = 1576,
    SectionEvenGradient = 1577,
    TableCellPadding = 1578,
    SectionPageGradient = 1579,
    DeleteHeader = 1580,
    DeleteFooter = 1581,
    TableOuterMargin = 1820,
    PageNumberPlacement = 1822,
    TableDefaultPadding = 1583,
    CenterHeader = 1584,
    CenterFooter = 1585,
    WorkspaceChatPane = 1586,
    BoldFooter = 1587,
    BoldHeader = 1588,
    DocumentFocusView = 1589,
    SectionRangePageSetup = 1590,
    SectionPngBackground = 1591,
    EqualTableColumns = 1596,
    EqualTableRows = 1597,
    ModelBookmark = 1599,
    ModelBookmarkRename = 1610,
    ModelBookmarkDelete = 1611,
    ModelSplitPrimary = 1614,
    ModelSimpleCellText = 1811,
    ModelSimpleCellTextWithExcel = 1853,
    ModelReplacePrimary = 1615,
    ModelReplacePrimaryChar = 1649,
    ModelSubdivideThirds = 1825,
    ModelSubdivideVerticalThirds = 1827,
    ModelSubdivideBoundedGrid = 1831,
    ModelSubdivideChosenGrid = 1967,
    ModelSubdivideWide = 1634,
    ModelSubdivideTall = 1635,
    ModelSubdivideGrid = 1636,
    ModelRectangleMerge = 1656,
    ModelRepeatTitles = 1661,
    ModelNumberingClone = 1662,
    ModelBodyDraft = 1663,
    ModelTablePageBreak = 1665,
    ModelSectionBreak = 1666,
    ModelSectionMerge = 1667,
    ModelRemoveEmptySection = 1864,
    PasteBodyPagePaper = 1668,
    AgentCreateHeader = 1669,
    AgentCreateFooter = 1670,
    ModelCreateHeader = 1865,
    ModelCreateFooter = 1866,
    ModelDeleteHeader = 1867,
    ModelDeleteFooter = 1868,
    AgentDeleteHeader = 1671,
    AgentDeleteFooter = 1672,
    AgentCreateBasicNumbering = 1673,
    AgentClearParagraphNumbering = 1675,
    AgentParagraphTabs = 1676,
    ModelCitationRewrite = 1677,
    AgentParagraphBackground = 1678,
    AgentParagraphBorder = 1679,
    AgentCreateBasicBullet = 1674,
    ModelJoinTables = 1798,
    /// G047: equal column widths over a full-height block through the Agent.
    ModelEqualColumns = 1976,
    /// G048: the width of the selected column in millimetres through the Agent.
    ModelColumnWidthMm = 1977,
    /// G049: equal row heights over a full-width block through the Agent.
    ModelEqualRows = 1978,
    /// 블록 저장, 한글 97 문서로 저장하기, 모바일 최적화 문서로 저장하기, PDF·그림을 오피스 문서로 변환하기.
    SaveBlock = 11300,
    SaveHangul97 = 11301,
    SavePhoneCopy = 11302,
    ConvertPdf = 11303,
    ConvertPictures = 11304,
    ImportDocxCopy = 1801,
    SavePasswordCopy = 1851,
    // R05: 열린 평문 원본을 같은 경로의 암호 원본으로 바꾼다.
    ProtectOriginal = 1854,
    /// 보안 › 문서 암호 변경/해제 of the open document.
    ChangeDocumentPassword = 11600,
    /// 배포용 문서로 저장, 배포용 문서 편집 and 배포용 문서 암호 변경/해제.
    SaveDistribution = 11601,
    EditDistribution = 11602,
    ChangeDistributionPassword = 11603,
    /// 문서 보안 설정: the 보안 수준 of opened documents.
    DocumentSecurityLevel = 11604,
    /// 쓰기 암호 입력: a document opened read-only for want of its 쓰기 암호 becomes editable.
    UnlockWriting = 11609,
    // R05: 원본을 확인할 수 없어 멈춘 암호 전환 기록을 보고 버리거나 둔다.
    ResolveInterruptedConversions = 1855,
    ImportPdfCopy = 1802,
    ImportPdfOcrCopy = 1803,
    DeleteOpenAiKey = 1804,
    DeleteClaudeKey = 1805,
    DeleteGeminiKey = 1806,
    DeleteHyperClovaKey = 1807,
    ImportLegacyModelKeys = 1971,
    ReopenPreviousTabs = 1972,
    ViewCellFootnote = 1973,
    NextCellFootnote = 1974,
    ViewTextBoxFootnote = 1975,
    ConnectGeminiGoogleAccount = 2241,
    DisconnectGeminiGoogleAccount = 2242,
    ConnectChatGptAccount = 2243,
    DisconnectChatGptAccount = 2244,
    ModelOpenAiCompatible = 1819,
    ModelReadSeed = 1828,
    ModelReadParagraph = 1830,
    ModelReviewReadParagraph = 1833,
    ModelEditReadParagraph = 1836,
    AgentCellFill = 1818,
    AgentCellVerticalAlignment = 1817,
    ModelCellAlignment = 1816,
    ModelCellBold = 1815,
    AgentCellBold = 1814,
    ModelCellPadding = 1813,
    ModelRowHeight = 1812,
    ModelCellWidth = 1642,
    ModelInsertRepeatedBodyRow = 1821,
    ModelInsertSimpleRow = 1645,
    ModelDeleteRepeatedBodyRow = 1823,
    ModelDeleteVerticalMergeRow = 1846,
    ModelDeleteEmptyFirstTitleRow = 1847,
    ModelDeleteEmptyLastTitleRow = 1849,
    ModelInsertVerticalMergeRow = 1842,
    ModelInsertFirstRepeatedTitleRow = 1848,
    ModelInsertLastRepeatedTitleRow = 1850,
    ModelDeleteEmptyRow = 1651,
    ModelDeleteEmptyColumn = 1652,
    ModelInsertSimpleColumn = 1646,
    ReadSelection = 1700,
    ModelReadSuggestion = 1654,
    ModelAgentLoop = 2131,
    ModelAgentRunRecord = 2132,
    ModelCharacterStyleDefinition = 2133,
    ModelStyleImport = 2141,
    ModelBasicDraftAgent = 2310,
    ModelReferenceQuestion = 2311,
    ModelFormAgent = 2320,
    ModelGalleryImport = 2142,
    ModelStyleOrder = 2143,
    ModelStyleShortcut = 2144,
    ModelStyleShortcutUndo = 2145,
    ModelAgentRecipe = 2134,
    ReplaceNestedWord = 1797,
    ReplaceNestedTopCaption = 1826,
    DeleteNestedTopCaption = 1843,
    CreateNestedBottomCaption = 1937,
    InsertEquation = 1921,
    CreateNestedTopCaption = 1932,
    DeleteNestedBottomCaption = 1933,
    EditEquation = 1940,
    DeleteEquation = 1941,
    ReplaceNestedBottomCaption = 1834,
    ReplaceNestedSideCaption = 1839,
    ModelPageHide = 1650,
    ModelLineNumbers = 1639,
    ModelSolidBackground = 1640,
    ModelMasterLine = 1643,
    ModelDeleteMasterLine = 1644,
    ModelHeaderFooterAlignment = 1647,
    ModelHeaderFooterBold = 1653,
    ModelHeaderFooterText = 1658,
    ModelSectionTabs = 1659,
    ModelMonthFill = 1824,
    ModelFormulaFill = 1837,
    ModelStoredSum = 1845,
    ModelStoredFormulaEdit = 2290,
    ModelCopyFill = 2291,
    ModelDateIntervalFill = 1841,
    ModelLayoutAudit = 1660,
    ModelCombinedLayoutAudit = 1844,
    ModelStyleRename = 1641,
    ModelStyleCreate = 1655,
    ModelBodyParagraphInsert = 1664,
    ModelNextStyle = 1648,
    ModelApplyStyle = 1680,
    ModelBlankTable = 1681,
    ModelAssignTitles = 1693,
    ModelSectionColumns = 1690,
    ModelNestedTopCaption = 1832,
    ModelNestedBottomCaption = 1835,
    ModelNestedSideCaption = 1840,
    ModelCreateNestedTopCaption = 1961,
    ModelCreateNestedBottomCaption = 1962,
    ModelDeleteNestedTopCaption = 1963,
    ModelDeleteNestedBottomCaption = 1964,
    ReadDeepNestedCell = 1965,
    ReplaceDeepNestedWord = 1966,
    ModelNestedCellText = 1968,
    ModelNestedSpanMerge = 1969,
    ModelNestedSpanSplit = 1980,
    ModelTableRowSplit = 1692,
    ModelSectionPaper = 1691,
    ModelSectionPageBorder = 1694,
    ModelSectionGradient = 1695,
    ModelSectionPaperRange = 1696,
    ModelMasterPosition = 1697,
    ModelCreateBasicNumbering = 1683,
    ModelCreateBasicBullet = 1682,
    ModelChangeStoredList = 1684,
    ModelBodyWeight = 1685,
    ModelBodyParagraphFormat = 1686,
    ModelParagraphOutline = 1657,
    ModelBodyCandidates = 1702,
    WorkspaceNavigationPane = 1703,
    OpenWorkspaceReference = 1930,
    RefreshWorkspaceDocuments = 1936,
    DeleteTableRow = 1751,
    DeleteTableColumn = 1752,
    EditMergedPrimaryParagraph = 1753,
    /// 문자열을 표로 (opens Hangul's dialog).
    ConvertTabularText = 1754,
    /// 표를 문자열로 (opens Hangul's dialog).
    ConvertTableToText = 1755,
    JoinTableWithNext = 1782,
    SplitTableAtRow = 1781,
    SubdivideBodyCell = 1780,
    FitWidth = 1760,
    SetZoomPercent = 1860,
    AutoRecoverySettings = 1869,
    InsertCalendarStamp = 1870,
    ExportReviewBundle = 1871,
    OpenReviewBundle = 1872,
    ArchiveReviewBundle = 1873,
    FillTableDatesWeekly = 1874,
    FillTableDatesDayInterval = 1909,
    FillTableCopies = 2240,
    DeleteVerticalMergeEmptyRow = 1910,
    InsertVerticalMergeEmptyRow = 1911,
    InsertTrailingRepeatedTitleRow = 1912,
    DeleteTrailingEmptyRepeatedTitleRow = 1913,
    FillTableFormulaValues = 1876,
    SaveHwpSumCopy = 1879,
    OpenReviewBundleAttachment = 1880,
    FillBodyFormFields = 1882,
    BusinessTemplates = 1960,
    NewDocumentPaperDefaults = 1875,
    ExportNewDocumentDefaults = 1877,
    ImportNewDocumentDefaults = 1878,
    NewDocumentFontDefaults = 1881,
    // NR-16 N019·N021: 키로만 실행하던 기능의 메뉴 항목과 대응표 창. 2160~2179를 쓴다.
    PasteChoice = 2160,
    DeleteSelection = 2161,
    FindNext = 2162,
    ToggleCellBlock = 2163,
    ExpandBlockSelection = 2164,
    BodySuperscript = 2165,
    BodySubscript = 2166,
    BodySizeLarger = 2167,
    BodySizeSmaller = 2168,
    ZoomIn = 2169,
    ZoomOut = 2170,
    ScrollLineUp = 2193,
    ScrollLineDown = 2194,
    RecalcPageCount = 2195,
    NextDocumentTab = 2171,
    PreviousDocumentTab = 2172,
    ShowShortcutMatrix = 2173,
    ShowHangulCommandMap = 2174,
    SelectBlockColumns = 2175,
    SelectBlockRows = 2176,
    QuickHangingIndent = 2177,
    NormalCharacterShape = 2178,
    /// 서식's direct commands (window_text_format.rs), 10400 to 10449.
    HighlightText = 10400,
    RemoveHighlight = 10401,
    HighlightColour = 10402,
    PreviousHighlight = 10403,
    NextHighlight = 10404,
    NarrowerSpacing = 10405,
    WiderSpacing = 10406,
    NarrowerRatio = 10407,
    WiderRatio = 10408,
    CharacterBorder = 10409,
    Strikethrough = 10410,
    TextColourBlack = 10411,
    TextColourRed = 10412,
    TextColourBlue = 10413,
    TextColourPurple = 10414,
    TextColourGreen = 10415,
    TextColourYellow = 10416,
    TextColourCyan = 10417,
    TextColourWhite = 10418,
    SingleLineInput = 10420,
    KeepWithNextParagraph = 10421,
    ProtectParagraph = 10422,
    ToggleNumbering = 10423,
    ToggleBullet = 10424,
    TogglePictureBullet = 10425,
    BulletDialog = 10426,
    PictureBulletDialog = 10427,
    InsertLineTabs = 10428,
    RemoveLineTabs = 10429,
    StyleMadang = 10430,
    InsertTableGrid = 10431,
    ApplyStyle11 = 10440,
    ApplyStyle12 = 10441,
    ApplyStyle13 = 10442,
    ApplyStyle14 = 10443,
    ApplyStyle15 = 10444,
    ApplyStyle16 = 10445,
    ApplyStyle17 = 10446,
    ApplyStyle18 = 10447,
    ApplyStyle19 = 10448,
    ApplyStyle20 = 10449,
    InsertColumnBreak = 2179,
    PreviousCaretPosition = 2180,
    NextCaretPosition = 2181,
    ToggleBasicToolbar = 2182,
    ToggleFormatToolbar = 2183,
    CustomizeToolbars = 2184,
    InsertMultiColumnBreak = 2185,
    ModelShowRequestFailure = 2186,
    ShowProductLicense = 2187,
    ShowThirdPartyNotices = 2188,
    ShowEngineNotices = 2189,
    ShowSvg2PdfNotices = 2190,
    ShowRustCrateNotices = 2191,
    ShowRustLibraryNotices = 2192,
    RegisterCommonSnippet = 1883,
    InsertCommonSnippet = 1884,
    ManageCommonSnippets = 1885,
    ExportCommonSnippets = 1895,
    ImportCommonSnippets = 1896,
    CheckLocalModelConnection = 1888,
    ModelEditLocalReadParagraph = 1889,
    ModelShowReadRangeResult = 1890,
    ModelLocalLayoutAudit = 1891,
    ModelLocalCellRead = 1892,
    ModelLocalBodyRead = 1903,
    ModelReopenLocalSummary = 1904,
    ModelClearLocalSummary = 1905,
    ResumeReferenceSearch = 1917,
    EditStoredTableFormula = 1918,
    EditMergedPrimaryFieldText = 1919,
    ModelUndoReadRangeEdit = 1906,
    ModelLocalCombinedLayoutAudit = 1897,
    SelectAllBody = 1898,
    PrintFit = 1950,
    CurrentDocumentHistory = 1920,
    CaptureBodyFormat = 1741,
    ApplyBodyFormat = 1742,
    /// Hangul's 글자 모양 dialog (Alt+L).
    CharacterShapeDialog = 2400,
    /// Hangul's 문단 모양 dialog (Alt+T).
    ParagraphShapeDialog = 2401,
    /// Hangul's 누름틀 넣기: an empty input field at the caret.
    InsertInputField = 2402,
    /// Hangul's 새 메모: a memo at the caret.
    InsertBodyMemo = 2403,
    /// Hangul's 번역 into English, Korean, Japanese and Chinese through the AI model.
    TranslateEnglish = 2404,
    TranslateKorean = 2405,
    TranslateJapanese = 2406,
    TranslateChinese = 2407,
    /// 번역...: the range, the languages and where the result goes; the two after it start with
    /// 문단 and 문서 전체. 번역 취소 stops the one under way.
    TranslateText = 12400,
    TranslateParagraph = 12401,
    TranslateDocument = 12402,
    TranslateCancel = 12403,
    /// Hangul's 맞춤법 through the AI model.
    SpellingCheck = 2408,
    /// Hangul's 차트: a new chart from the 차트 dialog.
    InsertChart = 2409,
    /// The chosen 차트 and 글맵시 (`window_chart_art.rs`); a row of presets is numbered on end.
    InsertChartFromTable = 11900,
    EditChartData = 11901,
    ChartTurnRows = 11902,
    ChangeChartKind = 11903,
    ChartParts = 11904,
    ChartDesign = 11905,
    ChartFormat = 11906,
    ChartSeries = 11907,
    ChartTitle = 11910,
    ChartAxisTitles = 11911,
    ChartLabels = 11912,
    ChartGridLines = 11913,
    ChartLegendNone = 11914,
    ChartLegendRight = 11915,
    ChartLegendLeft = 11916,
    ChartLegendTop = 11917,
    ChartLegendBottom = 11918,
    ChartDataTable = 11919,
    ChartLayout1 = 11920,
    ChartLayout2 = 11921,
    ChartLayout3 = 11922,
    ChartLayout4 = 11923,
    ChartLayout5 = 11924,
    ChartLayout6 = 11925,
    ChartLayout7 = 11926,
    ChartLayout8 = 11927,
    ChartColours1 = 11930,
    ChartColours2 = 11931,
    ChartColours3 = 11932,
    ChartColours4 = 11933,
    ChartColours5 = 11934,
    ChartColours6 = 11935,
    ChartColours7 = 11936,
    ChartColours8 = 11937,
    ChartColours9 = 11938,
    ChartStyle1 = 11940,
    ChartStyle2 = 11941,
    ChartStyle3 = 11942,
    ChartStyle4 = 11943,
    ChartStyle5 = 11944,
    ChartStyle6 = 11945,
    ChartStyle7 = 11946,
    ChartStyle8 = 11947,
    InsertTextArt = 11960,
    EditTextArt = 11961,
    TextArtLeft = 11962,
    TextArtRight = 11963,
    TextArtCenter = 11964,
    TextArtJustify = 11965,
    TextArtDistribute = 11966,
    TextArtShadowNone = 11967,
    TextArtShadowApart = 11968,
    TextArtShadowJoined = 11969,
    /// 검토 > 변경 내용 추적 and its views and 적용 / 적용 안 함.
    TrackChangesToggle = 2410,
    AcceptTrackedChanges = 2411,
    RejectTrackedChanges = 2412,
    ShowOriginalText = 2413,
    ShowFinalWithChanges = 2414,
    ShowFinalText = 2415,
    AcceptChangeAtCaret = 2416,
    RejectChangeAtCaret = 2417,
    PreviousTrackedChange = 2418,
    NextTrackedChange = 2419,
    /// 변경 내용 보기: 삽입 및 삭제, 서식, 안내문에 표시 and 메모, each on its own.
    TrackShowText = 11200,
    TrackShowFormats = 11201,
    TrackShowNotes = 11202,
    TrackShowMemos = 11222,
    /// 사용자 이름 변경 and 변경 내용 보호.
    TrackUserName = 11203,
    TrackProtection = 11204,
    /// 적용하고 다음/이전으로 이동, 적용 안 하고 다음/이전으로 이동.
    AcceptChangeNext = 11205,
    AcceptChangePrevious = 11206,
    RejectChangeNext = 11207,
    RejectChangePrevious = 11208,
    /// 표시된 변경 내용 모두 적용 and 적용 안 함.
    AcceptShownChanges = 11209,
    RejectShownChanges = 11210,
    /// Posted by the window to itself when a document is not in the chosen view.
    TrackSyncView = 11219,
    /// 문서 이력 관리: the versions kept inside the document.
    DocumentVersions = 11220,
    /// 문서 비교: two documents side by side.
    CompareDocuments = 11221,
    /// Hangul's 양식 개체 menu: 명령 단추, 선택 상자, 콤보 상자, 라디오 단추, 입력 상자.
    InsertFormPushButton = 2420,
    InsertFormCheckBox = 2421,
    InsertFormComboBox = 2422,
    InsertFormRadioButton = 2423,
    InsertFormEdit = 2424,
    /// 목록 상자, 스크롤 막대, 양식 편집 상태, 양식 개체 속성, 양식 글자 모양 and 라디오 그룹 묶기.
    InsertFormListBox = 11110,
    InsertFormScrollBar = 11111,
    FormDesignMode = 11112,
    FormProperties = 11113,
    FormCharacterShape = 11114,
    FormRadioGroup = 11115,
    /// Hangul's 하이퍼링크 (Ctrl+K,H): links the selection or new text to a web address.
    InsertHyperlink = 2425,
    /// Hangul's 새 번호로 시작: restarts a numbering at the caret.
    InsertNewNumber = 2426,
    /// Hangul's 조판 부호 지우기: removes chosen control codes.
    RemoveControlCodes = 2427,
    /// 필드 지우기: fields with or without their text.
    RemoveFields = 11810,
    /// Hangul's 개체 선택 and 개체 보호 menus.
    SelectObjectMode = 2428,
    ProtectObject = 2429,
    ReleaseProtectedObjects = 2430,
    /// Hangul's 한자 입력 (F9) and 한자 발음 표시.
    ConvertHanja = 2431,
    ToggleHanjaReading = 2432,
    /// Hangul's 입력 도우미 menu: 로마자로 바꾸기 and the items not offered yet.
    RomanizeSelection = 2433,
    InputHelperPhrases = 2434,
    /// Hangul's 상용구 항목 and 문서 속성 삽입.
    ItemPageNumber = 11820,
    ItemPageCount = 11821,
    ItemPageOfCount = 11822,
    ItemAuthor = 11823,
    ItemTitle = 11824,
    ItemLastSavedBy = 11825,
    ItemCreated = 11826,
    ItemLastSaved = 11827,
    ItemLastPrinted = 11828,
    ItemFileName = 11829,
    ItemFilePath = 11830,
    ItemAuthorPageDate = 11831,
    InsertDocumentProperty = 11835,
    InputHelperOverlap = 2435,
    InputHelperLoanword = 2436,
    InputHelperRomanRegister = 2437,
    /// Alt+I: the 상용구 준말 before the caret becomes its 본말.
    ExpandPhrase = 2438,
    /// Hangul's 덧말 고치기 and 덧말 지우기 (the 본말 stays) for the 덧말 beside the caret, from the
    /// quick menu.
    EditRuby = 2680,
    RemoveRuby = 2681,
    /// Hangul's 개인 정보 바꾸기 menu.
    PrivacyReplaceNow = 2439,
    PrivacyFindReplace = 2440,
    /// Hangul's 제목 차례 menu.
    MakeContents = 2441,
    RefreshContents = 2442,
    /// 모든 차례 새로 고침 (Ctrl+K,A).
    RefreshAllContents = 11811,
    MarkContentsTitle = 2443,
    HideContents = 2444,
    /// Hangul's 상호 참조.
    InsertCrossReference = 2445,
    /// Hangul's 인용 menu and 참고 문헌 목록.
    CitationAdd = 2446,
    CitationManage = 2447,
    CitationBibliography = 2448,
    /// 참고 문헌 새로 고침.
    CitationRefresh = 11812,
    /// Hangul's 색인 menu.
    IndexMake = 2449,
    IndexMark = 2450,
    /// Hangul's 보안 tab: 개인 정보 찾아서 보호, 보호 해제 and 보호 암호 변경.
    PrivacyProtect = 2451,
    /// 선택 글자 보호.
    PrivacyProtectSelection = 11605,
    PrivacyRelease = 2452,
    PrivacyPasswordChange = 2453,
    /// 낱말 사전 (Hangul: 한컴 사전).
    WordDictionary = 2454,
    /// Hangul.s 라벨 menu.
    LabelDocument = 2455,
    LabelAddPage = 2456,
    /// Hangul's 도형 gallery; only the shapes Jueony can draw are available.
    ShapeTextBox = 2457,
    ShapeVerticalTextBox = 2458,
    ShapeRectangle = 2459,
    ShapeEllipse = 2460,
    ShapeLine = 2461,
    ShapeArc = 2462,
    ShapePolygon = 2463,
    ShapeCurve = 2464,
    /// The rest of Hangul's 도형 tools, each drawn by dragging, and what changes a drawn one.
    ShapeFreeLine = 10800,
    ShapeRoundRectangle = 10801,
    ShapePalette = 10802,
    DrawContinuously = 10803,
    ConnectorStraight = 10804,
    ConnectorStraightArrow = 10805,
    ConnectorStraightBoth = 10806,
    ConnectorBent = 10807,
    ConnectorBentArrow = 10808,
    ConnectorBentBoth = 10809,
    ConnectorCurved = 10810,
    ConnectorCurvedArrow = 10811,
    ConnectorCurvedBoth = 10812,
    ConnectorToStraight = 10813,
    ConnectorToBent = 10814,
    ConnectorToCurved = 10815,
    ConnectorNoArrow = 10816,
    ConnectorOneArrow = 10817,
    ConnectorTwoArrows = 10818,
    EditPolygonPoints = 10820,
    TogglePolygonClosed = 10821,
    NextObject = 10822,
    PreviousObject = 10823,
    GridSettings = 10824,
    ToggleDrawingGuides = 10826,
    ToggleObjectGuides = 10827,
    ObjectGuideSettings = 10828,
    /// 그림 넣기 with 마우스로 크기 지정.
    InsertPictureByDrag = 10830,
    /// Hangul's 교정 부호 marks that wrap selected text, in Jueony's engine order.
    ProofMarkClipping = 2465,
    ProofMarkChange = 2466,
    ProofMarkErase = 2467,
    ProofMarkAttach = 2468,
    ProofMarkLineAttach = 2469,
    ProofMarkSawtooth = 2470,
    ProofMarkThinking = 2471,
    ProofMarkPraise = 2472,
    ProofMarkLine = 2473,
    ProofMarkSpace = 2474,
    ProofMarkInsert = 2475,
    ProofMarkSymbol = 2476,
    ProofMarkLineBreak = 2477,
    ProofMarkLineSpace = 2478,
    /// The marks with two parts, 자리 옮김표, 줄 이음표, 메모 고침표 and 자료 연결 (engine kinds 14 to 20).
    ProofMarkMemo = 11211,
    ProofMarkLineLink = 11212,
    ProofMarkTransfer = 11213,
    ProofMarkLineTransfer = 11214,
    ProofMarkRightMove = 11215,
    ProofMarkLeftMove = 11216,
    ProofMarkDataLink = 11217,
    /// 보기 > 교정 부호.
    ToggleProofMarks = 11218,
    /// Hangul's 편집 화면 나누기 menu.
    SplitNone = 2479,
    SplitHorizontal = 2480,
    SplitVertical = 2481,
    SplitBoth = 2482,
    /// 나눈 화면 이동 (Ctrl+W,N): the next pane of 편집 화면 나누기.
    NextSplitPane = 11706,
    /// 화면 잠금 and 쪽 배열 (보기 > 확대/축소).
    ZoomLock = 11700,
    PagesSingle = 11701,
    PagesTwo = 11702,
    PagesFacing = 11703,
    PagesGrid = 11704,
    PagesAuto = 11705,
    /// 이동 막대 and 눈금자, each by itself.
    ToggleHorizontalScrollBar = 11707,
    ToggleVerticalScrollBar = 11708,
    ToggleHorizontalRuler = 11709,
    ToggleVerticalRuler = 11710,
    /// 작업 창: each list docked beside the document, and the side they are on.
    PaneOutline = 11711,
    PanePages = 11712,
    PaneClipboard = 11713,
    PaneStyles = 11714,
    PaneBookmarks = 11715,
    PaneObjects = 11716,
    PaneQuickRun = 11717,
    PaneDictionary = 11718,
    PaneSide = 11719,
    /// 한자 발음 표시 설정.
    HanjaReadingSettings = 11730,
    /// The first tool bar made in 사용자 설정.
    ToggleUserToolbar = 11731,
    /// 글자판 자동 변경: a word typed with 한/영 the wrong way round is typed again the right way.
    ToggleAutoKeyboard = 11740,
    /// 추가 기능 설정.
    OptionalModules = 11750,
    ManuscriptDocument = 2483,
    /// 쪽 탭의 세로·가로: turn the current section's paper without the dialog.
    PagePortrait = 2484,
    PageLandscape = 2485,
    /// 쪽 여백 목록; 사용자 정의 opens 편집 용지.
    PageMarginsBasic = 10300,
    PageMarginsNarrow = 10301,
    PageMarginsNormal = 10302,
    PageMarginsWide = 10303,
    PageMarginsCustom = 10304,
    /// 단 목록's 셋, 왼쪽 and 오른쪽 (하나 and 둘 are `SectionOneColumn` and `SectionTwoColumns`).
    SectionThreeColumns = 10305,
    SectionLeftColumns = 10306,
    SectionRightColumns = 10307,
    /// 줄 번호 표시 and 현재 문단 건너뜀 (줄 번호 설정 is `SectionLineNumbers`).
    LineNumbersShow = 10308,
    LineNumbersSkipParagraph = 10309,
    /// 왼쪽 단으로 이동 (Ctrl+Alt+←), 오른쪽 단으로 이동 (Ctrl+Alt+→).
    MoveToLeftColumn = 10310,
    MoveToRightColumn = 10311,
    /// 쪽 번호 넣기 at the caret: 현재 쪽 번호, 전체 쪽수, 현재 쪽/전체 쪽수, and the dialog with the shapes.
    InsertCurrentPageNumber = 10312,
    InsertPageCount = 10313,
    InsertPageNumberOfCount = 10314,
    InsertPageNumberDialog = 10315,
    /// 검토 탭의 원본 및 변경 내용 보기.
    ShowOriginalWithChanges = 2486,
    /// 표마당: a look for the whole table.
    TableGallery = 2487,
    /// 정렬: the selected paragraphs in order.
    SortParagraphs = 2488,
    /// 책갈피: the dialog with the name, the list, 넣기 and 이동.
    BodyBookmarks = 2489,
    /// 환경 설정: the whole dialog, as 도구's ribbon opens it.
    Preferences = 2490,
    /// 문서 연결: the document this one goes on into when printed.
    DocumentLink = 2491,
    /// 파일 › XML 문서.
    XmlFormCreate = 12000,
    XmlFormMadang = 12001,
    XmlDocumentOpen = 12002,
    XmlDocumentSave = 12003,
    XmlValidate = 12004,
    XmlFieldCreate = 12005,
    XmlFieldRepeat = 12006,
    XmlFieldType = 12007,
    XmlFieldDelete = 12008,
    XmlGroupSet = 12009,
    XmlGroupRelease = 12010,
    XmlGroupShow = 12011,
    XmlGroupRepeat = 12012,
    XmlGroupDelete = 12013,
    /// 파일 › 점자로 바꾸기: 문서 전체, 선택 글자 and 설정.
    BrailleDocument = 12020,
    BrailleSelection = 12021,
    BrailleSettings = 12022,
    /// 파일 › DAISY 문서: DAISY로 저장하기 and DAISY 스타일 가져오기.
    DaisySave = 12030,
    DaisyStyles = 12031,
    /// 파일 › 보내기: 편지로 보내기, 웹 브라우저로 보내기 and 웹 서버로 올리기 (`window_send`).
    SendLetter = 12040,
    SendBrowser = 12041,
    SendWebFolder = 12042,
    /// 찾아가기 (Alt+G): a page, section, line, style, 조판 부호 or bookmark.
    GoTo = 2492,
    /// The scroll bar's 이전·다음 찾아가기 buttons and what they move by.
    BrowsePrevious = 11800,
    BrowseNext = 11801,
    BrowseByPage = 11802,
    BrowseBySection = 11803,
    BrowseByLine = 11804,
    BrowseByStyle = 11805,
    BrowseByCode = 11806,
    BrowseByBookmark = 11807,
    /// 표/셀 속성: the table's margins, caption, fill, page breaks and padding.
    TableProperties = 2493,
    /// 셀 테두리: the line last chosen on the cells' edges ([`crate::cell_menu`]).
    CellBorderAll = 10500,
    CellBorderOutside = 10501,
    CellBorderInside = 10502,
    CellBorderInsideHorizontal = 10503,
    CellBorderInsideVertical = 10504,
    CellBorderTop = 10505,
    CellBorderBottom = 10506,
    CellBorderLeft = 10507,
    CellBorderRight = 10508,
    CellDiagonalDown = 10509,
    CellDiagonalUp = 10510,
    CellBorderNone = 10511,
    CellLineKind = 10512,
    CellLineWidth = 10513,
    CellLineColour = 10514,
    /// 셀 테두리/배경: 각 셀마다 적용 (L), 하나의 셀처럼 적용 (B) and its 배경 tab (C).
    CellLookEach = 10515,
    CellLookAsOne = 10516,
    CellFillDialog = 10517,
    CellFillColour = 10518,
    CellFillNone = 10519,
    CellShadeMore = 10520,
    CellShadeLess = 10521,
    /// 셀 정렬.
    CellAlignTopLeft = 10522,
    CellAlignTopCentre = 10523,
    CellAlignTopRight = 10524,
    CellAlignMiddleLeft = 10525,
    CellAlignMiddleCentre = 10526,
    CellAlignMiddleRight = 10527,
    CellAlignBottomLeft = 10528,
    CellAlignBottomCentre = 10529,
    CellAlignBottomRight = 10530,
    CellVerticalTop = 10531,
    CellVerticalMiddle = 10532,
    CellVerticalBottom = 10533,
    /// 셀 안 여백 and 표 바깥 여백 presets and dialogs.
    CellMarginNone = 10534,
    CellMarginNarrow = 10535,
    CellMarginNormal = 10536,
    CellMarginWide = 10537,
    CellMarginDialog = 10538,
    TableInnerMarginDialog = 10539,
    TableMarginNone = 10540,
    TableMarginNarrow = 10541,
    TableMarginNormal = 10542,
    TableMarginWide = 10543,
    TableMarginDialog = 10544,
    /// 캡션 넣기 at its eight places, 캡션 없음 and 캡션 번호 넣기.
    CaptionTop = 10545,
    CaptionBottom = 10546,
    CaptionLeftTop = 10547,
    CaptionLeftMiddle = 10548,
    CaptionLeftBottom = 10549,
    CaptionRightTop = 10550,
    CaptionRightMiddle = 10551,
    CaptionRightBottom = 10552,
    CaptionNone = 10553,
    CaptionNumber = 10554,
    /// 표 뒤집기: mirror or turn the table.
    TableFlip = 2494,
    /// 줄/칸 추가하기 (Alt+Insert) and 줄/칸 지우기 (Alt+Delete).
    InsertTableStrips = 10600,
    DeleteTableStrips = 10601,
    /// 셀 지우기 (Ctrl+E on a block): the contents, or the cells with them.
    DeleteTableCells = 10602,
    /// 셀 나누기 (S): the window with rows, columns and Hangul's two choices.
    SplitTableCells = 10603,
    /// 블록 합계·평균·곱 (Ctrl+Shift+S·A·P on a cell block).
    TableBlockSum = 10604,
    TableBlockAverage = 10605,
    TableBlockProduct = 10606,
    /// 표 그리기 and 표 지우개: on until Esc or the command again.
    DrawTable = 10607,
    EraseTable = 10608,
    /// 표 자동 채우기 (A) and 자동 채우기 내용.
    AutoFillTable = 10609,
    AutoFillContents = 10610,
    /// 블록 계산 on selected text.
    TextBlockSum = 10611,
    TextBlockAverage = 10612,
    /// 줄 높이·칸 너비 늘이기·줄이기 (Ctrl+arrow on a cell block).
    TallerTableRows = 10613,
    ShorterTableRows = 10614,
    WiderTableColumns = 10615,
    NarrowerTableColumns = 10616,
    /// 문서 끼워 넣기 (Ctrl+O): another HWP or HWPX file's body goes in at the caret.
    InsertDocument = 2495,
    /// 한자 단어 등록 (Ctrl+Alt+F9): the user's Hangul → Hanja words for 한자로 바꾸기.
    RegisterHanjaWord = 2496,
    /// 한자 부수/총획수로 입력 (Ctrl+F9).
    InputHanjaByRadical = 2500,
    /// 한자 새김 입력 (Ctrl+Shift+F9).
    InputHanjaByMeaning = 2501,
    /// 메일 머지 필드 넣기 (Ctrl+K,M).
    InsertMailMergeField = 2497,
    /// 메일 머지 만들기 (Alt+M).
    MakeMailMerge = 2498,
    /// OLE 개체 삽입 (Ctrl+N,O): Windows' 개체 삽입 dialog.
    InsertOleObject = 2499,
    /// OLE 개체 편집 (두 번 누르기): the chosen OLE object opens in its program.
    EditOleObject = 2540,
    /// 개체 속성 of the chosen OLE object: its size.
    OleObjectProperties = 2541,
    /// 스크립트 매크로 정의 (Alt+Shift+H): start recording a keyboard macro into a slot.
    DefineKeyMacro = 2502,
    /// 매크로 실행 (Alt+Shift+L).
    RunKeyMacro = 2503,
    /// 스크립트 매크로 중지 (Alt+Shift+X): end the macro being recorded.
    StopKeyMacro = 2504,
    /// 스크립트 매크로 일시 중지, and going on again.
    PauseKeyMacro = 11606,
    /// 스크립트 매크로 보안 설정.
    MacroSecurityLevel = 11607,
    /// The scripts the open document carries.
    DocumentMacros = 11608,
    /// 새 문서 (Alt+N): a blank document in a new Jueony window, as Hangul opens one.
    NewWindow = 2510,
    /// 문서 정보 (Ctrl+Q,I · Ctrl+Q,D): 일반, 문서 요약 and 문서 통계.
    DocumentInfo = 2511,
    /// 워터마크: 인쇄 on its 워터마크 tab.
    PrintWatermark = 11500,
    /// 그림으로 저장하기: pages as PNG, JPEG, BMP, GIF or TIFF files.
    SavePagesAsPictures = 11501,
    /// 저장 설정: 환경 설정's 파일 values on their own.
    SaveSettings = 11502,
    /// 문서 시작 도우미.
    StartAssistant = 11503,
    /// 도움말 (F1): Jueony's own help pages.
    HelpPages = 11504,
    /// Jueony 정보: version, build, engine and notices.
    AboutJueony = 11505,
    /// 문서마당 (Ctrl+Alt+N): Jueony's templates and the active 업무's 기관 양식.
    DocumentMadang = 2512,
    /// 날짜/시간 문자열 (Ctrl+K,D): today in the last 날짜/시간 형식, with no dialog.
    InsertCalendarStampNow = 2520,
    /// 날짜/시간 코드 (Ctrl+K,C): a date code field in the last 날짜/시간 형식, with no dialog.
    InsertCalendarCode = 2522,
    /// 필드 입력 (Ctrl+K,E): the dialog with the 누름틀, 사용자 정보, 문서 요약, 작성한 날짜 and
    /// 파일 이름/경로 tabs.
    FieldInput = 2521,
    /// 다단 설정 나누기 창: 새 단 영역의 단 수와 간격을 묻고 캐럿 뒤를 나눈다. Ctrl+Alt+Enter는
    /// 한글처럼 묻지 않고 지금 단 설정 그대로 나눈다(`InsertMultiColumnBreak`).
    MultiColumnBreakDialog = 2530,
    /// 머리말/꼬리말 (Ctrl+N,H): 한글의 머리말/꼬리말 창. 만들 자리에 이미 있으면 그것을 편집한다.
    HeaderFooterDialog = 2531,
    /// 구역 설정 (Ctrl+N,G): 캐럿이 있는 구역의 시작 번호·간격·감추기.
    SectionSettings = 2532,
    /// 글자 방향: 가로쓰기, 세로쓰기(영문 눕힘), 세로쓰기(영문 세움) of the cells, the text box or the
    /// section the caret is in, and the window with 적용 범위.
    TextDirectionHorizontal = 11000,
    TextDirectionRotatedLatin = 11001,
    TextDirectionUprightLatin = 11002,
    TextDirectionSettings = 11003,
    /// 문단 번호 모양 (Ctrl+K,N): 글머리표 및 문단 번호 창을 문단 번호 탭으로 연다.
    NumberBulletDialog = 2533,
    /// 왼쪽에서 오른쪽 and 오른쪽에서 왼쪽: the direction the caret paragraph is written in. Shown with
    /// 환경 설정's RTL 언어 글자 방향 변경 옵션 표시.
    ParagraphLeftToRight = 2534,
    ParagraphRightToLeft = 2535,
    /// 전체 화면 (Ctrl+G,Z): the title row, menu row and toolbox give way to the document; the
    /// same key or the floating 전체 화면 닫기 button brings them back.
    FullScreen = 2610,
    /// 모두 아이콘으로 (Ctrl+W,M): every Jueony document window is minimized to the taskbar.
    MinimizeAllWindows = 2611,
    /// 프레젠테이션 실행 (Ctrl+K,P): the pages full screen, one at a time; Esc ends it.
    RunPresentation = 2612,
    /// 한자 사전 (Shift+F9): look a Hanja or a Hangul word up in the shipped Hanja tables.
    HanjaDictionary = 2613,
    /// 한컴 사전 (Shift+F6 · F12): Hangul's own dictionary program; Jueony has no dictionary data,
    /// so the window says so and offers the Hanja and Internet dictionaries.
    HancomDictionary = 2614,
    /// 유의어/반의어 사전 (Ctrl+F12): the same window with the thesaurus pane.
    Thesaurus = 2615,
    /// 글자판 보기 (Alt+F1): the keys of the current input layout.
    ShowKeyboardLayout = 2616,
    /// 글자판 바꾸기 (Alt+F2): choose among the input layouts Windows has, for Jueony only.
    ChangeKeyboardLayout = 2617,
    /// 프레젠테이션 설정: the caret section's background, 화면 전환 and 자동 시연, kept in the document.
    PresentationSettings = 2618,
    /// 프레젠테이션 범위: which sections the show goes through (문서 전체 or 일부분).
    PresentationRange = 2619,
    /// 앞 구역 and 뒤 구역 프레젠테이션 설정: the caret goes to the section before or after it that
    /// holds 프레젠테이션 설정.
    PreviousPresentationSection = 12350,
    NextPresentationSection = 12351,
    /// 글자 바꾸기 (편집 메뉴): 대문자/소문자, 전각/반각 and 일어 바꾸기 over the block.
    ConvertCase = 2620,
    ConvertWidth = 2621,
    ConvertKana = 2622,
    /// 한글로 바꾸기 (Alt+F9, 편집 > 글자 바꾸기): the Hanja (and 구결) of the block as Hangul.
    ConvertToHangul = 2623,
    /// 간체/번체 바꾸기 (Alt+Shift+F9, 편집 > 글자 바꾸기): the Chinese ideographs of the block as
    /// traditional or simplified.
    ConvertChinese = 2760,
    /// 하이퍼링크 이전 (Ctrl+Q,B): back to the start of the last followed link.
    HyperlinkBack = 2660,
    /// 하이퍼링크 다음 (Ctrl+Q,R): on to where that link led.
    HyperlinkForward = 2661,
    /// 자릿점 넣기 (표 > 1,000단위 구분 쉼표): a comma after every three digits of the numbers in
    /// a cell block.
    InsertThousandsSeparators = 2731,
    /// 자릿점 빼기: the commas inside the numbers of a cell block go.
    RemoveThousandsSeparators = 2732,
    /// 호환 문서 (Ctrl+N,D): the program the document keeps compatible with (한글 문서 or MS 워드).
    CompatibleDocument = 2733,
    /// 각주/미주 모양 (입력 > 주석): Hangul 2024's 주석 모양 dialog for the caret section.
    NoteShape = 2734,
    /// 개체 묶기 (G) and 개체 풀기 (U) on 개체 선택's chosen objects.
    GroupObjects = 2662,
    UngroupObjects = 2663,
    /// 개체 속성, 선, 채우기, 그림자, 글상자, 회전, 배치, 맞춤 and 그림 commands (`object_commands`).
    ObjectProperties = 10700,
    ObjectLineProperties = 10701,
    ObjectFillProperties = 10702,
    ObjectShadowProperties = 10703,
    ObjectTextBoxProperties = 10704,
    PictureEffectProperties = 10705,
    ObjectLineColour = 10706,
    ObjectLineWidth = 10707,
    ObjectLineKind = 10708,
    ObjectArrowKind = 10709,
    ObjectFillColour = 10711,
    ObjectNoFill = 10712,
    ObjectShadeLighter = 10713,
    ObjectShadeDarker = 10714,
    ObjectPattern = 10715,
    ObjectGradation = 10716,
    ObjectShadowKind = 10717,
    ObjectShadowLeft = 10718,
    ObjectShadowRight = 10719,
    ObjectShadowUp = 10720,
    ObjectShadowDown = 10721,
    ObjectShadowColour = 10722,
    TextBoxMargins = 10723,
    TextBoxAlignTop = 10724,
    TextBoxAlignMiddle = 10725,
    TextBoxAlignBottom = 10726,
    ObjectSizeProtect = 10728,
    ObjectDescription = 10729,
    ObjectRotateLeft = 10730,
    ObjectRotateRight = 10731,
    ObjectRotateAngle = 10732,
    ObjectFlipHorizontal = 10733,
    ObjectFlipVertical = 10734,
    ObjectSkewLeft = 10735,
    ObjectSkewRight = 10736,
    ObjectSkewUp = 10737,
    ObjectSkewDown = 10738,
    ObjectTurnReset = 10739,
    ObjectTreatAsChar = 10740,
    ObjectWrapSquare = 10741,
    ObjectWrapTopBottom = 10742,
    ObjectWrapFront = 10743,
    ObjectWrapBehind = 10744,
    ObjectForward = 10745,
    ObjectToFront = 10746,
    ObjectBackward = 10747,
    ObjectToBack = 10748,
    ObjectSameWidth = 10750,
    ObjectSameHeight = 10751,
    ObjectSameSize = 10752,
    ObjectAlignTop = 10753,
    ObjectAlignMiddle = 10754,
    ObjectAlignBottom = 10755,
    ObjectAlignLeft = 10756,
    ObjectAlignCenter = 10757,
    ObjectAlignRight = 10758,
    ObjectSpreadAcross = 10759,
    ObjectSpreadDown = 10760,
    CopyObjectLook = 10761,
    PasteObjectLook = 10762,
    SetNewObjectLook = 10763,
    ResetNewObjectLook = 10764,
    ShapeAddText = 10765,
    RemoveTextBox = 10766,
    LinkTextBoxes = 10767,
    UnlinkTextBoxes = 10768,
    PreviousTextBox = 10769,
    NextTextBox = 10770,
    PictureCrop = 10775,
    PictureOriginal = 10776,
    PictureBrightness = 10777,
    PictureContrast = 10778,
    PictureGrayscale = 10779,
    PictureBlackWhite = 10780,
    PictureWatermark = 10781,
    PictureTransparency = 10782,
    PictureShadow = 10783,
    PictureReflection = 10784,
    PictureGlow = 10785,
    PictureSoftEdge = 10786,
    PictureMargins = 10787,
    PictureStyle = 10788,
    /// 계산식 (표 > 계산식, Ctrl+N,F): Hangul 2024's 계산식 window for the caret cell, which also
    /// opens on 고치기 in a cell holding a 계산식.
    TableFormula = 2820,
    /// 숨은 설명 닫기 (also Shift+Esc) and 숨은 설명 지우기: the 숨은 설명 tab's two commands on
    /// the comment's editing screen (Hangul 2024).
    CloseHiddenComment = 4784,
    DeleteHiddenComment = 4785,
    /// 쪽 테두리/배경 (쪽 > 쪽 테두리/배경): Hangul 2024's dialog for the caret section.
    PageBorderDialog = 4700,
    /// 숨은 설명 (입력 > 주석 > 숨은 설명): a new 숨은 설명 at the caret, opened on its editing
    /// screen (Hangul 2024's `Comment`).
    InsertHiddenComment = 4870,
    /// 바탕쪽 and 머리말/꼬리말 edited on the page, and 쪽 번호 넣기 (`window_story_screens`).
    MasterPageEdit = 10900,
    MasterPageKinds = 10901,
    MasterKindBoth = 10902,
    MasterKindOdd = 10903,
    MasterKindEven = 10904,
    MasterKindLast = 10905,
    MasterKindPage = 10906,
    MasterPreviousSection = 10907,
    MasterNextSection = 10908,
    MasterPrevious = 10909,
    MasterNext = 10910,
    MasterDelete = 10911,
    MasterDeleteSection = 10912,
    MasterDeleteAll = 10913,
    MasterToFront = 10914,
    MasterHideFirst = 10915,
    MasterImport = 10916,
    MasterLinkPrevious = 10917,
    MasterOverlap = 10918,
    MasterNewSection = 10919,
    MasterShowMargins = 10920,
    StoryScreenClose = 10921,
    HeaderFooterPrevious = 10922,
    HeaderFooterNext = 10923,
    HeaderFooterDelete = 10924,
    InsertPageNumberField = 10925,
    InsertPageCountField = 10926,
}

type MenuItems = &'static [(MenuCommand, PCWSTR)];
const RECENT_FIRST: usize = 1600;
pub(crate) const RECENT_COUNT: usize = 10;

const ALIGNMENT_ITEMS: MenuItems = &[
    (MenuCommand::ParagraphLeft, w!("왼쪽 정렬")),
    (MenuCommand::ParagraphCenter, w!("가운데 정렬")),
    (MenuCommand::ParagraphRight, w!("오른쪽 정렬")),
    (MenuCommand::ParagraphJustify, w!("양쪽 정렬")),
    (MenuCommand::ParagraphDistribute, w!("배분 정렬")),
    (MenuCommand::ParagraphSplit, w!("나눔 정렬")),
];

const FONT_ITEMS: MenuItems = &[
    (MenuCommand::FontHangul, w!("한글")),
    (MenuCommand::FontLatin, w!("라틴")),
    (MenuCommand::FontHanja, w!("한자")),
    (MenuCommand::FontJapanese, w!("일본어")),
    (MenuCommand::FontOther, w!("기타")),
    (MenuCommand::FontSymbol, w!("기호")),
    (MenuCommand::FontUser, w!("사용자")),
];

const MENUS: &[(PCWSTR, MenuItems)] = &[
    (w!("파일(&F)"), &[
        (MenuCommand::NewWindow, w!("새 창에 새 문서\tAlt+N")),
        (MenuCommand::New, w!("새 문서\tCtrl+N")),
        (MenuCommand::DocumentMadang, w!("문서마당…\tCtrl+Alt+N")),
        (MenuCommand::StartAssistant, w!("문서 시작 도우미…")),
        (MenuCommand::Open, w!("열기\tAlt+O")),
        (MenuCommand::NewTab, w!("새 문서 탭\tCtrl+Alt+T")),
        (MenuCommand::OpenInNewTab, w!("새 탭에서 열기")),
        (MenuCommand::Save, w!("저장\tCtrl+S")),
        (MenuCommand::SaveAs, w!("새 이름으로 저장\tCtrl+Shift+S")),
        (MenuCommand::SaveBlock, w!("블록 저장…")),
        (MenuCommand::SavePhoneCopy, w!("모바일 최적화 문서로 저장…")),
        (MenuCommand::SaveHangul97, w!("한글 97 문서로 저장…")),
        (MenuCommand::ConvertPdf, w!("PDF를 오피스 문서로 변환…")),
        (MenuCommand::ConvertPictures, w!("그림을 오피스 문서로 변환…")),
        (MenuCommand::CurrentDocumentHistory, w!("현재 문서의 버전 이력…")),
        (MenuCommand::DocumentInfo, w!("문서 정보…\tCtrl+Q,I")),
        (MenuCommand::CompatibleDocument, w!("호환 문서…\tCtrl+N,D")),
        (MenuCommand::SavePasswordCopy, w!("암호 사본 저장…")),
        (MenuCommand::ProtectOriginal, w!("문서 암호 설정(&W)...")),
        (MenuCommand::ChangeDocumentPassword, w!("문서 암호 변경/해제(&R)...")),
        (MenuCommand::UnlockWriting, w!("쓰기 암호 입력(&K)...")),
        (MenuCommand::SaveDistribution, w!("배포용 문서로 저장(&B)...")),
        (MenuCommand::EditDistribution, w!("배포용 문서 편집(&I)...")),
        (MenuCommand::ChangeDistributionPassword, w!("배포용 문서 암호 변경/해제(&H)...")),
        (MenuCommand::DocumentSecurityLevel, w!("문서 보안 설정(&S)...")),
        (MenuCommand::ImportDocxCopy, w!("Word 문서를 HWPX 텍스트 사본으로 가져오기…")),
        (MenuCommand::ImportPdfCopy, w!("PDF를 HWPX 텍스트 사본으로 가져오기…")),
        (MenuCommand::ImportPdfOcrCopy, w!("스캔 PDF 한 쪽을 OCR로 가져오기…")),
        (MenuCommand::PageSetup, w!("용지 설정\tF7")),
        (MenuCommand::NewDocumentPaperDefaults, w!("새 문서 용지 기본값…")),
        (MenuCommand::NewDocumentFontDefaults, w!("새 문서 글꼴 기본값…")),
        (MenuCommand::ExportNewDocumentDefaults, w!("새 문서 기본값 백업…")),
        (MenuCommand::ImportNewDocumentDefaults, w!("새 문서 기본값 가져오기…")),
        (MenuCommand::ExportCommonSnippets, w!("상용구 백업…")),
        (MenuCommand::ImportCommonSnippets, w!("상용구 가져오기…")),
        (MenuCommand::AllSectionsPageSetup, w!("전체 구역 용지 설정...")),
        (MenuCommand::SectionRangePageSetup, w!("선택 구역 범위 용지 설정...")),
        (MenuCommand::SectionSettings, w!("구역 설정...\tCtrl+N,G")),
        (MenuCommand::TextDirectionHorizontal, w!("글자 방향: 가로쓰기")),
        (MenuCommand::TextDirectionRotatedLatin, w!("글자 방향: 세로쓰기(영문 눕힘)")),
        (MenuCommand::TextDirectionUprightLatin, w!("글자 방향: 세로쓰기(영문 세움)")),
        (MenuCommand::TextDirectionSettings, w!("글자 방향 설정(&C)...")),
        (MenuCommand::PageBorderDialog, w!("쪽 테두리/배경...")),
        (MenuCommand::SectionPageBorderPolicy, w!("현재 구역 쪽 테두리 범위...")),
        (MenuCommand::PageNumberPlacement, w!("쪽 번호 위치...\tCtrl+N,P")),
        (MenuCommand::SectionLineNumbers, w!("줄 번호 설정(&S)...")),
        (MenuCommand::SectionDefaultTabs, w!("구역 기본 탭 간격")),
        (MenuCommand::MasterPageEdit, w!("바탕쪽...")),
        (MenuCommand::MasterPageKinds, w!("바탕쪽 종류...")),
        (MenuCommand::MasterKindBoth, w!("양쪽 바탕쪽")),
        (MenuCommand::MasterKindOdd, w!("홀수 쪽 바탕쪽")),
        (MenuCommand::MasterKindEven, w!("짝수 쪽 바탕쪽")),
        (MenuCommand::MasterKindLast, w!("구역 마지막 쪽 바탕쪽")),
        (MenuCommand::MasterKindPage, w!("구역 임의 쪽 바탕쪽...")),
        (MenuCommand::MasterPreviousSection, w!("이전 구역으로")),
        (MenuCommand::MasterNextSection, w!("이후 구역으로")),
        (MenuCommand::MasterPrevious, w!("이전 바탕쪽")),
        (MenuCommand::MasterNext, w!("이후 바탕쪽")),
        (MenuCommand::MasterDelete, w!("바탕쪽 지우기...")),
        (MenuCommand::MasterDeleteSection, w!("현재 구역의 바탕쪽 지우기...")),
        (MenuCommand::MasterDeleteAll, w!("문서 전체의 바탕쪽 지우기...")),
        (MenuCommand::MasterToFront, w!("인쇄 시 맨 위로")),
        (MenuCommand::MasterHideFirst, w!("첫 쪽 제외")),
        (MenuCommand::MasterImport, w!("바탕쪽 가져오기...")),
        (MenuCommand::MasterLinkPrevious, w!("앞 구역 바탕쪽 연결")),
        (MenuCommand::MasterOverlap, w!("기존 바탕쪽과 겹치게")),
        (MenuCommand::MasterNewSection, w!("새 구역 만들기...")),
        (MenuCommand::MasterShowMargins, w!("여백 보기")),
        (MenuCommand::StoryScreenClose, w!("바탕쪽·머리말·꼬리말 편집 닫기\tShift+Esc")),
        (MenuCommand::HeaderFooterPrevious, w!("이전 머리말/꼬리말")),
        (MenuCommand::HeaderFooterNext, w!("다음 머리말/꼬리말")),
        (MenuCommand::HeaderFooterDelete, w!("편집 중인 머리말/꼬리말 지우기")),
        (MenuCommand::InsertPageNumberField, w!("쪽 번호 넣기")),
        (MenuCommand::InsertPageCountField, w!("전체 쪽수 넣기")),
        (MenuCommand::RecalcPageCount, w!("쪽 번호 재계산")),
        (MenuCommand::SectionMasterLine, w!("양쪽 공통 바탕쪽 문구...")),
        (MenuCommand::SectionMasterPosition, w!("양쪽 공통 바탕쪽 위치...")),
        (MenuCommand::SectionSolidBackground, w!("구역 단색 배경...")),
        (MenuCommand::SectionOddBackground, w!("홀수 쪽 단색 배경...")),
        (MenuCommand::SectionEvenBackground, w!("짝수 쪽 단색 배경...")),
        (MenuCommand::SectionPngBackground, w!("구역 첫 쪽 PNG 배경...")),
        (MenuCommand::SectionPageGradient, w!("구역 두 색 그러데이션...")),
        (MenuCommand::SectionOddGradient, w!("홀수 쪽 두 색 그러데이션...")),
        (MenuCommand::SectionEvenGradient, w!("짝수 쪽 두 색 그러데이션...")),
        (MenuCommand::SectionTwoColumns, w!("둘(&2)")),
        (MenuCommand::SectionOneColumn, w!("하나(&1)")),
        (MenuCommand::SectionColumnsDialog, w!("구역 단 설정...")),
        (MenuCommand::ExportPdf, w!("PDF 내보내기")),
        (MenuCommand::SavePagesAsPictures, w!("그림으로 저장하기…")),
        (MenuCommand::SaveSettings, w!("저장 설정…")),
        (MenuCommand::FillBodyFormFields, w!("기관 양식 항목 채우기...")),
        (MenuCommand::ExportReviewBundle, w!("문서 검토 묶음 저장...")),
        (MenuCommand::OpenReviewBundle, w!("문서 검토 묶음 열기...")),
        (MenuCommand::OpenReviewBundleAttachment, w!("검토 묶음 붙임 열기...")),
        (MenuCommand::ArchiveReviewBundle, w!("문서 검토 묶음 보관...")),
        (MenuCommand::PrintPreview, w!("인쇄 미리보기")),
        (MenuCommand::PrintWatermark, w!("인쇄 워터마크…")),
        (MenuCommand::Print, w!("인쇄\tCtrl+P")),
        (MenuCommand::PrintFit, w!("인쇄 가능 영역에 맞춰 인쇄…")),
        (MenuCommand::PrintOrdered, w!("쪽 순서 지정 인쇄")),
        (MenuCommand::PrintTwoUp, w!("2쪽씩 모아 인쇄")),
        (MenuCommand::PrintFourUp, w!("4쪽씩 모아 인쇄")),
        (MenuCommand::Recover, w!("자동 복구본 관리")),
        (MenuCommand::AutoRecoverySettings, w!("자동 복구 저장 설정...")),
        (MenuCommand::ResolveInterruptedConversions, w!("중단된 암호 전환 기록 정리…")),
        (MenuCommand::AuditCells, w!("쪽의 표 셀 검사")),
        (MenuCommand::CompareBody, w!("문서 본문·일반 표 비교")),
        (MenuCommand::CloseTab, w!("현재 문서 탭 닫기\tCtrl+W")),
        (MenuCommand::Close, w!("창 닫기")),
    ]),
    (w!("편집(&E)"), &[
        (MenuCommand::Undo, w!("실행 취소\tCtrl+Z")),
        (MenuCommand::Redo, w!("다시 실행\tCtrl+Shift+Z")),
        (MenuCommand::Cut, w!("잘라내기\tCtrl+X / Shift+Delete")),
        (MenuCommand::CaptureBodyFormat, w!("본문 모양 복사")),
        (MenuCommand::ApplyBodyFormat, w!("복사한 본문 모양 적용...")),
        (MenuCommand::Copy, w!("복사\tCtrl+C")),
        (MenuCommand::SelectAllBody, w!("전체 선택\tCtrl+A")),
        (MenuCommand::ExpandBlockSelection, w!("블록 확대\tF3")),
        (MenuCommand::ReadSelection, w!("선택 범위 읽기 확인")),
        (MenuCommand::ReplaceNestedWord, w!("중첩 셀 한 줄 바꾸기…")),
        (MenuCommand::ReadDeepNestedCell, w!("깊은 중첩 셀 경로 확인·읽기…")),
        (MenuCommand::ReplaceDeepNestedWord, w!("깊은 중첩 셀 한 줄 바꾸기…")),
        (MenuCommand::ReplaceNestedTopCaption, w!("중첩 표 위쪽 캡션 바꾸기…")),
        (MenuCommand::CreateNestedTopCaption, w!("중첩 표 위쪽 캡션 추가…")),
        (MenuCommand::DeleteNestedTopCaption, w!("중첩 표 위쪽 캡션 삭제…")),
        (MenuCommand::DeleteNestedBottomCaption, w!("중첩 표 아래쪽 캡션 삭제…")),
        (MenuCommand::CreateNestedBottomCaption, w!("중첩 표 아래쪽 캡션 추가…")),
        (MenuCommand::ReplaceNestedBottomCaption, w!("중첩 표 아래쪽 캡션 바꾸기…")),
        (MenuCommand::ReplaceNestedSideCaption, w!("중첩 표 왼쪽·오른쪽 캡션 바꾸기…")),
        (MenuCommand::Paste, w!("붙여넣기\tCtrl+V")),
        (MenuCommand::PasteChoice, w!("골라 붙이기…\tCtrl+Alt+V")),
        (MenuCommand::DeleteSelection, w!("지우기\tCtrl+E / Delete")),
        (MenuCommand::RegisterCommonSnippet, w!("선택 본문을 상용구로 등록…")),
        (MenuCommand::InsertCommonSnippet, w!("상용구 넣기…")),
        (MenuCommand::ManageCommonSnippets, w!("상용구 편집·삭제…")),
        (MenuCommand::Bold, w!("굵게\tCtrl+B")),
        (MenuCommand::Italic, w!("기울임\tCtrl+I")),
        (MenuCommand::Underline, w!("밑줄\tCtrl+U")),
        (MenuCommand::BodySuperscript, w!("위 첨자\tAlt+Shift+P")),
        (MenuCommand::BodySubscript, w!("아래 첨자\tAlt+Shift+S")),
        (MenuCommand::BodySizeLarger, w!("글자 크게\tCtrl+] / Alt+Shift+E")),
        (MenuCommand::BodySizeSmaller, w!("글자 작게\tCtrl+[ / Alt+Shift+R")),
        (MenuCommand::NormalCharacterShape, w!("보통 모양\tAlt+Shift+C")),
        (MenuCommand::HighlightText, w!("형광펜 칠하기")),
        (MenuCommand::RemoveHighlight, w!("형광펜 지우기")),
        (MenuCommand::HighlightColour, w!("형광펜 색…")),
        (MenuCommand::PreviousHighlight, w!("이전 형광펜")),
        (MenuCommand::NextHighlight, w!("다음 형광펜")),
        (MenuCommand::NarrowerSpacing, w!("자간 좁게\tAlt+Shift+N")),
        (MenuCommand::WiderSpacing, w!("자간 넓게\tAlt+Shift+W")),
        (MenuCommand::NarrowerRatio, w!("장평 좁게\tAlt+Shift+J")),
        (MenuCommand::WiderRatio, w!("장평 넓게\tAlt+Shift+K")),
        (MenuCommand::CharacterBorder, w!("글자 테두리")),
        (MenuCommand::Strikethrough, w!("취소선")),
        (MenuCommand::TextColourBlack, w!("글자 색 검정\tCtrl+M,K")),
        (MenuCommand::TextColourRed, w!("글자 색 빨강\tCtrl+M,R")),
        (MenuCommand::TextColourBlue, w!("글자 색 파랑\tCtrl+M,B")),
        (MenuCommand::TextColourPurple, w!("글자 색 자주\tCtrl+M,D")),
        (MenuCommand::TextColourGreen, w!("글자 색 초록\tCtrl+M,G")),
        (MenuCommand::TextColourYellow, w!("글자 색 노랑\tCtrl+M,Y")),
        (MenuCommand::TextColourCyan, w!("글자 색 청록\tCtrl+M,C")),
        (MenuCommand::TextColourWhite, w!("글자 색 흰색\tCtrl+M,W")),
        (MenuCommand::SingleLineInput, w!("한 줄로 입력")),
        (MenuCommand::KeepWithNextParagraph, w!("다음 문단과 함께")),
        (MenuCommand::ProtectParagraph, w!("문단 보호")),
        (MenuCommand::ParagraphLeftToRight, w!("문단 방향: 왼쪽에서 오른쪽")),
        (MenuCommand::ParagraphRightToLeft, w!("문단 방향: 오른쪽에서 왼쪽")),
        (MenuCommand::ToggleNumbering, w!("문단 번호 적용/해제\tCtrl+Shift+Insert")),
        (MenuCommand::ToggleBullet, w!("글머리표 적용/해제\tCtrl+Shift+Delete")),
        (MenuCommand::TogglePictureBullet, w!("그림 글머리표 적용/해제")),
        (MenuCommand::BulletDialog, w!("글머리표 모양…")),
        (MenuCommand::PictureBulletDialog, w!("그림 글머리표 모양…")),
        (MenuCommand::InsertLineTabs, w!("탭 넣기")),
        (MenuCommand::RemoveLineTabs, w!("탭 빼기")),
        (MenuCommand::StyleMadang, w!("스타일마당…")),
        (MenuCommand::ApplyStyle11, w!("11번째 스타일 적용\tCtrl+Alt+1")),
        (MenuCommand::ApplyStyle12, w!("12번째 스타일 적용\tCtrl+Alt+2")),
        (MenuCommand::ApplyStyle13, w!("13번째 스타일 적용\tCtrl+Alt+3")),
        (MenuCommand::ApplyStyle14, w!("14번째 스타일 적용\tCtrl+Alt+4")),
        (MenuCommand::ApplyStyle15, w!("15번째 스타일 적용\tCtrl+Alt+5")),
        (MenuCommand::ApplyStyle16, w!("16번째 스타일 적용\tCtrl+Alt+6")),
        (MenuCommand::ApplyStyle17, w!("17번째 스타일 적용\tCtrl+Alt+7")),
        (MenuCommand::ApplyStyle18, w!("18번째 스타일 적용\tCtrl+Alt+8")),
        (MenuCommand::ApplyStyle19, w!("19번째 스타일 적용\tCtrl+Alt+9")),
        (MenuCommand::ApplyStyle20, w!("20번째 스타일 적용\tCtrl+Alt+0")),
        (MenuCommand::CharacterShapeDialog, w!("글자 모양...\tAlt+L")),
        (MenuCommand::ParagraphShapeDialog, w!("문단 모양...\tAlt+T")),
        (MenuCommand::ParagraphStyle, w!("문단 스타일 적용")),
        (MenuCommand::ParagraphStyleRename, w!("문단 스타일 관리…")),
        (MenuCommand::DeleteUnusedParagraphStyle, w!("미사용 문단 스타일 삭제…")),
        (MenuCommand::ParagraphStyleAlignment, w!("문단 스타일 정의 정렬…")),
        (MenuCommand::ParagraphStyleNext, w!("다음 문단 스타일 설정…")),
        (MenuCommand::UserStyleShortcuts, w!("사용자 스타일 번호 배정…")),
        (MenuCommand::PreviewStyleGallery, w!("기관 스타일 프로필 미리보기…")),
        (MenuCommand::ImportStyleGallery, w!("기관 문단 스타일 가져오기…")),
        (MenuCommand::ApplyStyleGalleryShortcuts, w!("기관 프로필 번호 선언 적용…")),
        (MenuCommand::CharacterStyleCreate, w!("새 글자 스타일")),
        (MenuCommand::CharacterStyleRename, w!("글자 스타일 이름 변경…")),
        (MenuCommand::CharacterStyleDefinition, w!("글자 스타일 정의 편집…")),
        (MenuCommand::DeleteUnusedCharacterStyle, w!("미사용 글자 스타일 삭제…")),
        (MenuCommand::CharacterStyle, w!("글자 스타일 적용")),
        (MenuCommand::ParagraphStyleCreate, w!("새 문단 스타일")),
        (MenuCommand::ParagraphStyleImport, w!("문단·글자 스타일 가져오기")),
        (MenuCommand::ExportParagraphStyle, w!("문단·글자 스타일 사본 내보내기...")),
        (MenuCommand::ExportPortableParagraphStyles, w!("스타일 내보내기 (.json)…")),
        (MenuCommand::ExportPortableParagraphStyleBundle, w!("문단 스타일 묶음 내보내기 (.json)…")),
        (MenuCommand::ImportPortableParagraphStyles, w!("스타일 가져오기 (.json)…")),
        (MenuCommand::NumberBulletDialog, w!("문단 번호 모양...\tCtrl+K,N")),
        (MenuCommand::ParagraphNumbering, w!("문단 번호 설정...")),
        (MenuCommand::CreateBasicNumbering, w!("새 기본 문단 번호…")),
        (MenuCommand::CloneBasicNumbering, w!("기본 문단 번호 모양 복제…")),
        (MenuCommand::ParagraphOutline, w!("문단 개요 수준…")),
        (MenuCommand::ExportParagraphOutlineBinding, w!("문단 개요 연결 내보내기 (.json)…")),
        (MenuCommand::ImportParagraphOutlineBinding, w!("문단 개요 연결 가져오기 (.json)…")),
        (MenuCommand::ParagraphBullet, w!("문단 글머리표")),
        (MenuCommand::ParagraphSolidBackground, w!("문단 단색 배경…")),
        (MenuCommand::ParagraphSolidBorder, w!("문단 실선 테두리…")),
        (MenuCommand::CreateBasicBullet, w!("새 기본 글머리표…")),
        (MenuCommand::ParagraphFirstLineIndent, w!("첫 줄 10pt 들여쓰기")),
        (MenuCommand::ParagraphSpacingAfter, w!("문단 뒤 6pt 간격")),
        (MenuCommand::ParagraphBothMarginKeys, w!("문단 양쪽 여백 키 방향 (Ctrl+F7/F8)…")),
        (MenuCommand::ParagraphTabs, w!("문단 탭 위치")),
        (MenuCommand::QuickHangingIndent, w!("빠른 내어쓰기\tShift+Tab")),
        (MenuCommand::Find, w!("찾기…\tCtrl+Q,F")),
        (MenuCommand::Replace, w!("본문 바꾸기\tCtrl+F2 / Ctrl+Q,A / Ctrl+H")),
        (MenuCommand::FindNext, w!("다음 찾기\tCtrl+L")),
        (MenuCommand::GoTo, w!("찾아가기...\tAlt+G")),
        (MenuCommand::BrowsePrevious, w!("이전 찾아가기")),
        (MenuCommand::BrowseNext, w!("다음 찾아가기")),
        (MenuCommand::BrowseByPage, w!("쪽 단위로 찾아가기")),
        (MenuCommand::BrowseBySection, w!("구역 단위로 찾아가기")),
        (MenuCommand::BrowseByLine, w!("줄 단위로 찾아가기")),
        (MenuCommand::BrowseByStyle, w!("스타일로 찾아가기...")),
        (MenuCommand::BrowseByCode, w!("조판 부호로 찾아가기...")),
        (MenuCommand::BrowseByBookmark, w!("책갈피로 찾아가기")),
        (MenuCommand::PreviousCaretPosition, w!("이전 커서 위치\tCtrl+=")),
        (MenuCommand::NextCaretPosition, w!("다음 커서 위치\tCtrl+Shift+=")),
        (MenuCommand::InsertSymbol, w!("특수 문자 넣기")),
        (MenuCommand::InsertCalendarStampNow, w!("날짜/시간 문자열\tCtrl+K,D")),
        (MenuCommand::InsertCalendarCode, w!("날짜/시간 코드\tCtrl+K,C")),
        (MenuCommand::InsertCalendarStamp, w!("날짜/시간 형식…\tCtrl+K,F")),
        (MenuCommand::InsertPageBreak, w!("쪽 나누기")),
        (MenuCommand::InsertSectionBreak, w!("구역 나누기")),
        (MenuCommand::MergeBodySection, w!("이전 구역과 합치기")),
        // 쪽 나누기·구역 나누기·이전 구역과 합치기는 붙어 있어야 한다(구역 합치기 Win32 시험).
        (MenuCommand::InsertColumnBreak, w!("단 나누기\tCtrl+Shift+Enter")),
        (MenuCommand::InsertMultiColumnBreak, w!("단 설정 나누기\tCtrl+Alt+Enter")),
        (MenuCommand::MultiColumnBreakDialog, w!("다단 설정 나누기…")),
        (MenuCommand::RemoveEmptySection, w!("현재 빈 구역 삭제...")),
        (MenuCommand::CopyPage, w!("쪽 복사하기")),
        (MenuCommand::PastePage, w!("쪽 붙이기")),
        (MenuCommand::DeletePage, w!("쪽 지우기")),
        (MenuCommand::RemoveBodyPage, w!("현재 본문 쪽 삭제...")),
        (MenuCommand::HideBodyPage, w!("현재 쪽 감추기 설정…")),
        (MenuCommand::CaptureBodyPageText, w!("현재 쪽 본문 텍스트 복사 (앱 전용)")),
        (MenuCommand::PasteBodyPageText, w!("쪽 본문 텍스트 붙여넣기 (앱 전용)...")),
        (MenuCommand::PasteBodyPagePaper, w!("원본 용지 유지 붙이기 (앱 전용)...")),
        (MenuCommand::PasteBodyPageWeight, w!("쪽 본문 붙여넣기 (앱 전용, 굵기 유지)...")),
        (MenuCommand::CaptureInlinePng, w!("선택한 본문 PNG 복사 (앱 전용)")),
        (MenuCommand::PasteInlinePng, w!("본문 PNG 붙여넣기 (앱 전용)...")),
        (MenuCommand::CapturePngBodyPage, w!("현재 본문 쪽 복사 (텍스트와 PNG)")),
        (MenuCommand::AppendPngBodyPage, w!("본문과 PNG를 문서 끝에 새 쪽으로 붙이기...")),
        (MenuCommand::InsertDocument, w!("문서 끼워 넣기...\tCtrl+O")),
        (MenuCommand::InsertPng, w!("그림 넣기(&I)...\tCtrl+N,I")),
        (MenuCommand::DrawingGallery, w!("그리기마당(&C)...")),
        (MenuCommand::InsertScreenShot, w!("스크린 샷(&N)...")),
        (MenuCommand::ReplacePicture, w!("그림 바꾸기(&R)...")),
        (MenuCommand::SavePicture, w!("삽입 그림 저장하기(&S)...")),
        (MenuCommand::SaveAllPictures, w!("모든 삽입 그림 저장하기(&A)...")),
        (MenuCommand::ReducePictures, w!("용량 줄이기 설정(&D)...")),
        (MenuCommand::EmbedPicture, w!("문서에 포함(&E)")),
        (MenuCommand::RefreshLinkedPictures, w!("연결 그림 새로 고침(&F)")),
        (MenuCommand::PictureInformation, w!("그림 정보(&T)...")),
        (MenuCommand::RegisterDrawingPiece, w!("그리기마당에 등록(&G)...")),
        (MenuCommand::SaveObjectAsPicture, w!("그림 파일로 저장(&V)...")),
        (MenuCommand::InsertVideo, w!("동영상(&M)...")),
        (MenuCommand::InsertSound, w!("소리(&U)...")),
        (MenuCommand::PlayVideo, w!("동영상 재생(&P)")),
        (MenuCommand::OleLinks, w!("OLE 연결(&L)...")),
        (MenuCommand::ResizePicture, w!("그림 크기 속성")),
        (MenuCommand::DeletePicture, w!("선택 그림 삭제…")),
        (MenuCommand::InsertEquation, w!("수식…\tCtrl+N,M")),
        (MenuCommand::InspectEquation, w!("선택 수식 정보")),
        (MenuCommand::EditEquation, w!("선택 수식 편집…")),
        (MenuCommand::DeleteEquation, w!("선택 수식 삭제…")),
        (MenuCommand::InsertTable, w!("표 만들기")),
        (MenuCommand::InsertTableGrid, w!("표 만들기 (줄×칸 고르기)")),
        (MenuCommand::ConvertTabularText, w!("문자열을 표로...")),
        (MenuCommand::ConvertTableToText, w!("표를 문자열로...")),
        (MenuCommand::SubdivideBodyCell, w!("셀을 지정한 행·열로 나누기…")),
        (MenuCommand::EditObjectCaption, w!("개체 캡션 마지막 문단 편집")),
        (MenuCommand::EditFirstTableCaption, w!("표 캡션 첫 문단 편집")),
        (MenuCommand::EditTextBox, w!("글상자 편집")),
        (MenuCommand::ViewTextBoxParagraphs, w!("글상자 문단 보기")),
        (MenuCommand::MarkMergeStart, w!("병합 시작 셀 지정")),
        (MenuCommand::MergeTableCells, w!("셀 병합")),
        (MenuCommand::TableProperties, w!("표/셀 속성(&Q)...")),
        (MenuCommand::TableFlip, w!("표 뒤집기...")),
        (MenuCommand::DrawTable, w!("표 그리기")),
        (MenuCommand::EraseTable, w!("표 지우개")),
        (MenuCommand::InsertTableStrips, w!("줄/칸 추가하기...\tAlt+Insert")),
        (MenuCommand::DeleteTableStrips, w!("줄/칸 지우기...\tAlt+Delete")),
        (MenuCommand::DeleteTableCells, w!("셀 지우기")),
        (MenuCommand::SplitTableCells, w!("셀 나누기(S)...")),
        (MenuCommand::TallerTableRows, w!("줄 높이 늘이기")),
        (MenuCommand::ShorterTableRows, w!("줄 높이 줄이기")),
        (MenuCommand::WiderTableColumns, w!("칸 너비 늘이기")),
        (MenuCommand::NarrowerTableColumns, w!("칸 너비 줄이기")),
        (MenuCommand::TableBlockSum, w!("블록 합계")),
        (MenuCommand::TableBlockAverage, w!("블록 평균")),
        (MenuCommand::TableBlockProduct, w!("블록 곱")),
        (MenuCommand::AutoFillTable, w!("표 자동 채우기")),
        (MenuCommand::AutoFillContents, w!("자동 채우기 내용...")),
        (MenuCommand::TablePagination, w!("표 제목행 및 쪽 나눔...")),
        (MenuCommand::TableCellSize, w!("표·셀 크기 (열 너비·행 높이)…")),
        (MenuCommand::ToggleCellBlock, w!("셀 블록\tF5")),
        (MenuCommand::SelectBlockColumns, w!("칸 전체 블록\tF7")),
        (MenuCommand::SelectBlockRows, w!("줄 전체 블록\tF8")),
        (MenuCommand::EditCellBlockFocus, w!("셀 블록의 현재 셀 편집	Enter")),
        (MenuCommand::EqualTableColumns, w!("선택한 열 너비 같게")),
        (MenuCommand::EqualTableRows, w!("선택한 행 높이 같게")),
        (MenuCommand::TableCellPadding, w!("셀 안 여백…")),
        (MenuCommand::TableOuterMargin, w!("표 바깥 여백…")),
        (MenuCommand::TableDefaultPadding, w!("표 기본 안 여백…")),
        (MenuCommand::TableFormula, w!("계산식(&F)...\tCtrl+N,F")),
        (MenuCommand::CalculateTableCell, w!("표 계산...")),
        (MenuCommand::EditStoredTableFormula, w!("저장 수식과 표시 형식 편집…")),
        (MenuCommand::InsertThousandsSeparators, w!("자릿점 넣기")),
        (MenuCommand::RemoveThousandsSeparators, w!("자릿점 빼기")),
        (MenuCommand::SaveHwpSumCopy, w!("HWP 수식 갱신 사본 저장...")),
        (MenuCommand::FillTableFormulas, w!("수식 채우기...")),
        (MenuCommand::FillTableFormulaValues, w!("계산값 채우기...")),
        (MenuCommand::FillTableIntegers, w!("정수 채우기...")),
        (MenuCommand::FillTableCopies, w!("같은 값 채우기…")),
        (MenuCommand::FillTableDatesDaily, w!("날짜 채우기 (하루씩)...")),
        (MenuCommand::FillTableDatesWeekly, w!("날짜 채우기 (한 주씩)...")),
        (MenuCommand::FillTableDatesDayInterval, w!("날짜 채우기 (일·주·월·년 간격 지정)…")),
        (MenuCommand::FillTableDatesMonthly, w!("날짜 채우기 (한 달씩)...")),
        (MenuCommand::FillTableDatesYearly, w!("날짜 채우기 (한 해씩)...")),
        (MenuCommand::SplitTableCell, w!("셀 나누기")),
        (MenuCommand::InsertRowAbove, w!("표 위에 행 넣기")),
        (MenuCommand::InsertRowBelow, w!("표 아래에 행 넣기")),
        (MenuCommand::InsertColumnLeft, w!("표 왼쪽에 열 넣기")),
        (MenuCommand::InsertColumnRight, w!("표 오른쪽에 열 넣기")),
        (MenuCommand::JoinTableWithNext, w!("다음 표 붙이기…")),
        (MenuCommand::SplitTableAtRow, w!("선택한 행 위에서 표 나누기")),
        (MenuCommand::DeleteTableRow, w!("선택한 행 삭제")),
        (MenuCommand::DeleteVerticalMergeEmptyRow, w!("세로 병합 표 가운데 빈 행 삭제…")),
        (MenuCommand::InsertVerticalMergeEmptyRow, w!("세로 병합을 유지하며 빈 행 추가…")),
        (MenuCommand::InsertTrailingRepeatedTitleRow, w!("마지막 반복 제목 뒤에 빈 제목 행 추가…")),
        (MenuCommand::DeleteTrailingEmptyRepeatedTitleRow, w!("마지막 빈 반복 제목 행 삭제…")),
        (MenuCommand::DeleteTableColumn, w!("선택한 열 삭제")),
        (MenuCommand::EditMergedPrimaryParagraph, w!("병합 셀 문단 교체…")),
        (MenuCommand::EditMergedPrimaryFieldText, w!("병합 셀의 누름틀 밖 문구 교체…")),
        (MenuCommand::AddFootnote, w!("새 각주 삽입\tCtrl+N,N")),
        (MenuCommand::AddEndnote, w!("새 미주 삽입\tCtrl+N,E")),
        (MenuCommand::EditFootnote, w!("캐럿 위치의 각주 편집")),
        (MenuCommand::EditEndnote, w!("캐럿 위치의 미주 편집")),
        (MenuCommand::NoteShape, w!("각주/미주 모양...")),
        (MenuCommand::ViewBodyEndnote, w!("캐럿 위치의 미주 첫 문단 보기")),
        (MenuCommand::ViewDirectCellEndnote, w!("표 셀 미주 읽기")),
        (MenuCommand::ViewCellFootnote, w!("표 셀 각주 보기")),
        (MenuCommand::NextCellFootnote, w!("표 셀 다음 각주 보기\tCtrl+G,N")),
        (MenuCommand::ViewTextBoxFootnote, w!("글상자 각주 보기")),
        (MenuCommand::FieldInput, w!("필드 입력…\tCtrl+K,E")),
        (MenuCommand::InsertInputField, w!("누름틀 넣기")),
        (MenuCommand::EditBodyInputField, w!("캐럿 위치의 누름틀 편집")),
        (MenuCommand::PreviousEndnote, w!("이전 미주로 이동")),
        (MenuCommand::NextEndnote, w!("다음 미주로 이동")),
        (MenuCommand::PreviousFootnote, w!("이전 각주로 이동")),
        (MenuCommand::NextFootnote, w!("다음 각주로 이동")),
        (MenuCommand::PreviousNote, w!("이전 주석")),
        (MenuCommand::NextNote, w!("다음 주석")),
        (MenuCommand::DeleteNote, w!("주석 지우기")),
        (MenuCommand::ConvertNote, w!("이 주석을 각주/미주로 바꾸기")),
        (MenuCommand::ConvertFootnotes, w!("모든 각주를 미주로 바꾸기")),
        (MenuCommand::ConvertEndnotes, w!("모든 미주를 각주로 바꾸기")),
        (MenuCommand::ExchangeNotes, w!("각주와 미주 서로 바꾸기")),
        (MenuCommand::RestoreNoteNumber, w!("번호 다시 삽입")),
        (MenuCommand::SaveNotes, w!("주석 저장하기...")),
        (MenuCommand::RenameBodyBookmark, w!("캐럿 위치의 책갈피 이름 바꾸기")),
        (MenuCommand::DeleteBodyBookmark, w!("캐럿 위치의 책갈피 삭제")),
        (MenuCommand::AddBodyBookmark, w!("캐럿 위치에 책갈피 추가")),
        (MenuCommand::FindBodyBookmark, w!("책갈피 이름으로 이동...")),
        (MenuCommand::PreviousBodyBookmark, w!("이전 책갈피로 이동")),
        (MenuCommand::NextBodyBookmark, w!("다음 책갈피로 이동")),
        (MenuCommand::BackBodyBookmark, w!("책갈피 이동 기록 뒤로")),
        (MenuCommand::ForwardBodyBookmark, w!("책갈피 이동 기록 앞으로")),
        (MenuCommand::InsertBodyMemo, w!("새 메모")),
        (MenuCommand::TranslateEnglish, w!("영어로 번역")),
        (MenuCommand::TranslateKorean, w!("한국어로 번역")),
        (MenuCommand::TranslateJapanese, w!("일본어로 번역")),
        (MenuCommand::TranslateChinese, w!("중국어로 번역")),
        (MenuCommand::TranslateText, w!("번역(&T)...")),
        (MenuCommand::TranslateParagraph, w!("문단 번역(&P)...")),
        (MenuCommand::TranslateDocument, w!("문서 전체 번역(&D)...")),
        (MenuCommand::TranslateCancel, w!("번역 취소(&C)")),
        (MenuCommand::SpellingCheck, w!("맞춤법 검사")),
        (MenuCommand::InsertChart, w!("차트 만들기(&C)...")),
        (MenuCommand::InsertChartFromTable, w!("표 내용으로 차트 만들기(&T)...")),
        (MenuCommand::EditChartData, w!("차트 데이터 편집(&D)...")),
        (MenuCommand::ChartTurnRows, w!("행/열 전환(&R)")),
        (MenuCommand::ChangeChartKind, w!("차트 종류 변경(&K)...")),
        (MenuCommand::ChartParts, w!("차트 구성 요소(&E)...")),
        (MenuCommand::ChartDesign, w!("차트 레이아웃과 스타일(&L)...")),
        (MenuCommand::ChartFormat, w!("차트 요소 서식(&F)...")),
        (MenuCommand::ChartSeries, w!("차트 계열과 추세선(&S)...")),
        (MenuCommand::ChartTitle, w!("차트 제목 보이기/감추기")),
        (MenuCommand::ChartAxisTitles, w!("축 제목 보이기/감추기")),
        (MenuCommand::ChartLabels, w!("데이터 레이블 보이기/감추기")),
        (MenuCommand::ChartGridLines, w!("값 축 눈금선 보이기/감추기")),
        (MenuCommand::ChartLegendNone, w!("범례 없음")),
        (MenuCommand::ChartLegendRight, w!("범례 오른쪽")),
        (MenuCommand::ChartLegendLeft, w!("범례 왼쪽")),
        (MenuCommand::ChartLegendTop, w!("범례 위쪽")),
        (MenuCommand::ChartLegendBottom, w!("범례 아래쪽")),
        (MenuCommand::ChartDataTable, w!("데이터 표 보이기/감추기")),
        (MenuCommand::ChartLayout1, w!("차트 레이아웃: 제목, 오른쪽 범례")),
        (MenuCommand::ChartLayout2, w!("차트 레이아웃: 제목, 아래쪽 범례")),
        (MenuCommand::ChartLayout3, w!("차트 레이아웃: 제목, 위쪽 범례, 값")),
        (MenuCommand::ChartLayout4, w!("차트 레이아웃: 제목과 축 제목, 오른쪽 범례")),
        (MenuCommand::ChartLayout5, w!("차트 레이아웃: 축 제목, 아래쪽 범례")),
        (MenuCommand::ChartLayout6, w!("차트 레이아웃: 제목과 값만")),
        (MenuCommand::ChartLayout7, w!("차트 레이아웃: 범례만")),
        (MenuCommand::ChartLayout8, w!("차트 레이아웃: 차트만")),
        (MenuCommand::ChartColours1, w!("차트 색: 기본")),
        (MenuCommand::ChartColours2, w!("차트 색: 바다")),
        (MenuCommand::ChartColours3, w!("차트 색: 숲")),
        (MenuCommand::ChartColours4, w!("차트 색: 노을")),
        (MenuCommand::ChartColours5, w!("차트 색: 들꽃")),
        (MenuCommand::ChartColours6, w!("차트 색: 먹")),
        (MenuCommand::ChartColours7, w!("차트 색: 파랑 단계")),
        (MenuCommand::ChartColours8, w!("차트 색: 초록 단계")),
        (MenuCommand::ChartColours9, w!("차트 색: 사탕")),
        (MenuCommand::ChartStyle1, w!("차트 스타일: 기본")),
        (MenuCommand::ChartStyle2, w!("차트 스타일: 깔끔하게")),
        (MenuCommand::ChartStyle3, w!("차트 스타일: 회색 바탕")),
        (MenuCommand::ChartStyle4, w!("차트 스타일: 어두운 바탕")),
        (MenuCommand::ChartStyle5, w!("차트 스타일: 종이")),
        (MenuCommand::ChartStyle6, w!("차트 스타일: 점선 눈금")),
        (MenuCommand::ChartStyle7, w!("차트 스타일: 옅은 파랑")),
        (MenuCommand::ChartStyle8, w!("차트 스타일: 굵은 글자")),
        (MenuCommand::InsertTextArt, w!("글맵시 넣기(&W)...")),
        (MenuCommand::EditTextArt, w!("글맵시 고치기(&M)...")),
        (MenuCommand::TextArtLeft, w!("글맵시 왼쪽 정렬")),
        (MenuCommand::TextArtRight, w!("글맵시 오른쪽 정렬")),
        (MenuCommand::TextArtCenter, w!("글맵시 가운데 정렬")),
        (MenuCommand::TextArtJustify, w!("글맵시 양쪽 정렬")),
        (MenuCommand::TextArtDistribute, w!("글맵시 배분 정렬")),
        (MenuCommand::TextArtShadowNone, w!("글맵시 그림자 없음")),
        (MenuCommand::TextArtShadowApart, w!("글맵시 비연속 그림자")),
        (MenuCommand::TextArtShadowJoined, w!("글맵시 연속 그림자")),
        (MenuCommand::TrackChangesToggle, w!("변경 내용 추적")),
        (MenuCommand::AcceptTrackedChanges, w!("변경 내용 모두 적용")),
        (MenuCommand::RejectTrackedChanges, w!("변경 내용 모두 적용 안 함")),
        (MenuCommand::ShowOriginalText, w!("원본")),
        (MenuCommand::ShowFinalWithChanges, w!("최종본 및 변경 내용")),
        (MenuCommand::ShowFinalText, w!("최종본")),
        (MenuCommand::TrackShowText, w!("삽입 및 삭제(&I)")),
        (MenuCommand::TrackShowFormats, w!("서식(&F)")),
        (MenuCommand::TrackShowNotes, w!("안내문에 표시(&N)")),
        (MenuCommand::TrackShowMemos, w!("메모(&M)")),
        (MenuCommand::TrackUserName, w!("사용자 이름 변경(&U)...")),
        (MenuCommand::TrackProtection, w!("변경 내용 보호(&P)...")),
        (MenuCommand::AcceptChangeNext, w!("적용하고 다음으로 이동")),
        (MenuCommand::AcceptChangePrevious, w!("적용하고 이전으로 이동")),
        (MenuCommand::RejectChangeNext, w!("적용 안 하고 다음으로 이동")),
        (MenuCommand::RejectChangePrevious, w!("적용 안 하고 이전으로 이동")),
        (MenuCommand::AcceptShownChanges, w!("표시된 변경 내용 모두 적용")),
        (MenuCommand::RejectShownChanges, w!("표시된 변경 내용 모두 적용 안 함")),
        (MenuCommand::DocumentVersions, w!("문서 이력 관리(&V)...")),
        (MenuCommand::CompareDocuments, w!("문서 비교(&D)...")),
        (MenuCommand::AcceptChangeAtCaret, w!("변경 내용 적용")),
        (MenuCommand::RejectChangeAtCaret, w!("변경 내용 적용 안 함")),
        (MenuCommand::PreviousTrackedChange, w!("이전 변경 내용")),
        (MenuCommand::NextTrackedChange, w!("다음 변경 내용")),
        (MenuCommand::InsertFormPushButton, w!("명령 단추")),
        (MenuCommand::InsertFormCheckBox, w!("선택 상자")),
        (MenuCommand::InsertFormComboBox, w!("콤보 상자")),
        (MenuCommand::InsertFormRadioButton, w!("라디오 단추")),
        (MenuCommand::InsertFormEdit, w!("입력 상자")),
        (MenuCommand::InsertFormListBox, w!("목록 상자")),
        (MenuCommand::InsertFormScrollBar, w!("스크롤 막대")),
        (MenuCommand::FormDesignMode, w!("양식 편집 상태")),
        (MenuCommand::FormProperties, w!("양식 개체 속성...")),
        (MenuCommand::FormCharacterShape, w!("양식 글자 모양...")),
        (MenuCommand::FormRadioGroup, w!("라디오 그룹 묶기")),
        (MenuCommand::InsertHyperlink, w!("하이퍼링크...")),
        (MenuCommand::HyperlinkBack, w!("하이퍼링크 이전\tCtrl+Q,B")),
        (MenuCommand::HyperlinkForward, w!("하이퍼링크 다음\tCtrl+Q,R")),
        (MenuCommand::InsertNewNumber, w!("새 번호로 시작...")),
        (MenuCommand::RemoveControlCodes, w!("조판 부호 지우기...")),
        (MenuCommand::RemoveFields, w!("필드 지우기...")),
        (MenuCommand::EditRuby, w!("덧말 고치기(&E)...")),
        (MenuCommand::RemoveRuby, w!("덧말 지우기(&J)")),
        (MenuCommand::InsertHiddenComment, w!("숨은 설명")),
        (MenuCommand::CloseHiddenComment, w!("숨은 설명 닫기")),
        (MenuCommand::DeleteHiddenComment, w!("숨은 설명 지우기")),
        (MenuCommand::ConvertCase, w!("대문자/소문자 바꾸기(&L)...")),
        (MenuCommand::ConvertWidth, w!("전각/반각 바꾸기(&M)...")),
        (MenuCommand::ConvertKana, w!("일어 바꾸기(&J)...")),
        (MenuCommand::ConvertToHangul, w!("한글로 바꾸기(&K)...\tAlt+F9")),
        (MenuCommand::ConvertChinese, w!("간체/번체 바꾸기(&C)...\tAlt+Shift+F9")),
        (MenuCommand::SelectObjectMode, w!("개체 선택(&C)")),
        (MenuCommand::ProtectObject, w!("개체 보호하기(&K)")),
        (MenuCommand::ReleaseProtectedObjects, w!("모든 보호 개체 해제하기(&C)")),
        (MenuCommand::GroupObjects, w!("개체 묶기(&G)\tG")),
        (MenuCommand::UngroupObjects, w!("개체 풀기(&U)\tU")),
        (MenuCommand::ConvertHanja, w!("한자로 바꾸기...	F9")),
        (MenuCommand::RegisterHanjaWord, w!("한자 단어 등록...\tCtrl+Alt+F9")),
        (MenuCommand::InputHanjaByRadical, w!("한자 부수/총획수로 입력...\tCtrl+F9")),
        (MenuCommand::InputHanjaByMeaning, w!("한자 새김 입력...\tCtrl+Shift+F9")),
        (MenuCommand::InsertMailMergeField, w!("메일 머지 필드 넣기(&I)...\tCtrl+K,M")),
        (MenuCommand::MakeMailMerge, w!("메일 머지 만들기(&M)...\tAlt+M")),
        (MenuCommand::InsertOleObject, w!("OLE 개체(&O)...\tCtrl+N,O")),
        (MenuCommand::EditOleObject, w!("OLE 개체 편집(&E)")),
        (MenuCommand::OleObjectProperties, w!("OLE 개체 속성(&P)...")),
        (MenuCommand::DefineKeyMacro, w!("스크립트 매크로 정의(&D)...\tAlt+Shift+H")),
        (MenuCommand::RunKeyMacro, w!("매크로 실행(&R)...\tAlt+Shift+L")),
        (MenuCommand::StopKeyMacro, w!("스크립트 매크로 중지(&S)\tAlt+Shift+X")),
        (MenuCommand::PauseKeyMacro, w!("스크립트 매크로 일시 중지(&P)")),
        (MenuCommand::DocumentMacros, w!("문서에 든 매크로(&M)...")),
        (MenuCommand::MacroSecurityLevel, w!("스크립트 매크로 보안 설정(&U)...")),
        (MenuCommand::ToggleHanjaReading, w!("한자 발음 표시(&H)")),
        (MenuCommand::InputHelperPhrases, w!("상용구(&Q)...")),
        (MenuCommand::ItemPageNumber, w!("현재 쪽 번호")),
        (MenuCommand::ItemPageCount, w!("전체 쪽수")),
        (MenuCommand::ItemPageOfCount, w!("현재 쪽/전체 쪽수")),
        (MenuCommand::ItemAuthor, w!("만든 사람")),
        (MenuCommand::ItemTitle, w!("문서 제목")),
        (MenuCommand::ItemLastSavedBy, w!("마지막 저장한 사람")),
        (MenuCommand::ItemCreated, w!("만든 날짜")),
        (MenuCommand::ItemLastSaved, w!("마지막 저장한 날짜")),
        (MenuCommand::ItemLastPrinted, w!("마지막 인쇄한 날짜")),
        (MenuCommand::ItemFileName, w!("파일 이름")),
        (MenuCommand::ItemFilePath, w!("파일 이름과 경로")),
        (MenuCommand::ItemAuthorPageDate, w!("만든 사람, 현재 쪽, 작성 날짜")),
        (MenuCommand::InsertDocumentProperty, w!("문서 속성 삽입...")),
        (MenuCommand::InputHelperOverlap, w!("글자 겹치기(&W)...")),
        (MenuCommand::InputHelperLoanword, w!("외래어 표기(&G)...")),
        (MenuCommand::RomanizeSelection, w!("로마자로 바꾸기(&R)...")),
        (MenuCommand::InputHelperRomanRegister, w!("로마자 등록(&I)...")),
        (MenuCommand::ExpandPhrase, w!("상용구 넣기	Alt+I")),
        (MenuCommand::PrivacyReplaceNow, w!("바로 바꾸기(&A)")),
        (MenuCommand::PrivacyFindReplace, w!("찾아서 바꾸기(&S)...")),
        (MenuCommand::MakeContents, w!("차례 만들기(&T)...")),
        (MenuCommand::RefreshContents, w!("차례 새로 고침(&R)\tCtrl+K,U")),
        (MenuCommand::RefreshAllContents, w!("모든 차례 새로 고침(&A)\tCtrl+K,A")),
        (MenuCommand::MarkContentsTitle, w!("제목 차례 표시(&C)	Ctrl+K,T")),
        (MenuCommand::HideContents, w!("차례 숨기기(&H)	Ctrl+K,S")),
        (MenuCommand::InsertCrossReference, w!("상호 참조...")),
        (MenuCommand::CitationAdd, w!("참고 문헌 추가하기(&A)...")),
        (MenuCommand::CitationManage, w!("참고 문헌 관리(&M)...")),
        (MenuCommand::CitationBibliography, w!("참고 문헌 목록 넣기")),
        (MenuCommand::CitationRefresh, w!("참고 문헌 새로 고침(&R)")),
        (MenuCommand::IndexMake, w!("색인 만들기(&M)...")),
        (MenuCommand::IndexMark, w!("색인 표시(&I)...	Ctrl+K,I")),
        (MenuCommand::PrivacyProtect, w!("개인 정보 찾아서 보호(&P)...")),
        (MenuCommand::PrivacyProtectSelection, w!("선택 글자 보호(&T)...")),
        (MenuCommand::PrivacyRelease, w!("개인 정보 보호 해제(&R)...")),
        (MenuCommand::PrivacyPasswordChange, w!("개인 정보 보호 암호 변경(&C)...")),
        (MenuCommand::WordDictionary, w!("낱말 사전(&D)...")),
        (MenuCommand::HancomDictionary, w!("한컴 사전...\tF12")),
        (MenuCommand::HanjaDictionary, w!("한자 사전...\tShift+F9")),
        (MenuCommand::Thesaurus, w!("유의어/반의어 사전...\tCtrl+F12")),
        (MenuCommand::RunPresentation, w!("프레젠테이션 실행\tCtrl+K,P")),
        (MenuCommand::PresentationSettings, w!("프레젠테이션 설정...")),
        (MenuCommand::PresentationRange, w!("프레젠테이션 범위...")),
        (MenuCommand::PreviousPresentationSection, w!("앞 구역 프레젠테이션 설정")),
        (MenuCommand::NextPresentationSection, w!("뒤 구역 프레젠테이션 설정")),
        (MenuCommand::ChangeKeyboardLayout, w!("글자판 바꾸기...\tAlt+F2")),
        (MenuCommand::ShowKeyboardLayout, w!("글자판 보기\tAlt+F1")),
        (MenuCommand::LabelDocument, w!("라벨 문서 만들기(&L)...")),
        (MenuCommand::LabelAddPage, w!("라벨 새 쪽 추가하기(&I)")),
        (MenuCommand::ShapeTextBox, w!("가로 글상자")),
        (MenuCommand::ShapeVerticalTextBox, w!("세로 글상자")),
        (MenuCommand::ShapeRectangle, w!("직사각형")),
        (MenuCommand::ShapeEllipse, w!("타원")),
        (MenuCommand::ShapeLine, w!("직선")),
        (MenuCommand::ShapeArc, w!("호")),
        (MenuCommand::ShapePolygon, w!("다각형")),
        (MenuCommand::ShapeCurve, w!("곡선")),
        (MenuCommand::ShapeFreeLine, w!("자유선")),
        (MenuCommand::ShapeRoundRectangle, w!("모서리가 둥근 직사각형")),
        (MenuCommand::ShapePalette, w!("다른 그리기 개체(&O)...")),
        (MenuCommand::DrawContinuously, w!("연속해서 그리기(&R)")),
        (MenuCommand::ConnectorStraight, w!("직선 연결선")),
        (MenuCommand::ConnectorStraightArrow, w!("직선 화살표 연결선")),
        (MenuCommand::ConnectorStraightBoth, w!("직선 양쪽 화살표 연결선")),
        (MenuCommand::ConnectorBent, w!("꺾인 연결선")),
        (MenuCommand::ConnectorBentArrow, w!("꺾인 화살표 연결선")),
        (MenuCommand::ConnectorBentBoth, w!("꺾인 양쪽 화살표 연결선")),
        (MenuCommand::ConnectorCurved, w!("구부러진 연결선")),
        (MenuCommand::ConnectorCurvedArrow, w!("구부러진 화살표 연결선")),
        (MenuCommand::ConnectorCurvedBoth, w!("구부러진 양쪽 화살표 연결선")),
        (MenuCommand::ConnectorToStraight, w!("직선 연결선으로 바꾸기")),
        (MenuCommand::ConnectorToBent, w!("꺾인 연결선으로 바꾸기")),
        (MenuCommand::ConnectorToCurved, w!("구부러진 연결선으로 바꾸기")),
        (MenuCommand::ConnectorNoArrow, w!("연결선 화살표 없음")),
        (MenuCommand::ConnectorOneArrow, w!("연결선 끝 화살표")),
        (MenuCommand::ConnectorTwoArrows, w!("연결선 양쪽 화살표")),
        (MenuCommand::EditPolygonPoints, w!("다각형 편집(&E)")),
        (MenuCommand::TogglePolygonClosed, w!("다각형 열기/닫기(&T)")),
        (MenuCommand::NextObject, w!("뒤 개체로(&N)\tTab")),
        (MenuCommand::PreviousObject, w!("앞 개체로(&P)\tShift+Tab")),
        (MenuCommand::GridSettings, w!("격자 설정(&G)...")),
        (MenuCommand::ToggleDrawingGuides, w!("그리기 안내선 보기(&G)")),
        (MenuCommand::ToggleObjectGuides, w!("개체 이동 안내선 보기(&V)")),
        (MenuCommand::ObjectGuideSettings, w!("개체 이동 안내선 설정(&D)...")),
        (MenuCommand::InsertPictureByDrag, w!("그림 넣기 - 마우스로 크기 지정...")),
        (MenuCommand::ProofMarkClipping, w!("뺌표")),
        (MenuCommand::ProofMarkChange, w!("고침표...")),
        (MenuCommand::ProofMarkErase, w!("지움표")),
        (MenuCommand::ProofMarkAttach, w!("붙임표")),
        (MenuCommand::ProofMarkLineAttach, w!("줄 붙임표")),
        (MenuCommand::ProofMarkSawtooth, w!("톱니표")),
        (MenuCommand::ProofMarkThinking, w!("생각표")),
        (MenuCommand::ProofMarkPraise, w!("칭찬표")),
        (MenuCommand::ProofMarkLine, w!("줄표")),
        (MenuCommand::ProofMarkSpace, w!("띄움표")),
        (MenuCommand::ProofMarkInsert, w!("넣음표...")),
        (MenuCommand::ProofMarkSymbol, w!("부호 넣음표...")),
        (MenuCommand::ProofMarkLineBreak, w!("줄 바꿈표")),
        (MenuCommand::ProofMarkLineSpace, w!("줄 비움표")),
        (MenuCommand::ProofMarkMemo, w!("메모 고침표...")),
        (MenuCommand::ProofMarkLineLink, w!("줄 이음표")),
        (MenuCommand::ProofMarkTransfer, w!("자리 바꿈표")),
        (MenuCommand::ProofMarkLineTransfer, w!("줄 서로 바꿈표")),
        (MenuCommand::ProofMarkRightMove, w!("오른 자리 옮김표...")),
        (MenuCommand::ProofMarkLeftMove, w!("왼 자리 옮김표...")),
        (MenuCommand::ProofMarkDataLink, w!("자료 연결...")),
        (MenuCommand::ToggleProofMarks, w!("교정 부호 보기")),
        (MenuCommand::SplitNone, w!("나누지 않음(&N)")),
        (MenuCommand::SplitHorizontal, w!("가로로 나누기(&H)")),
        (MenuCommand::SplitVertical, w!("세로로 나누기(&V)")),
        (MenuCommand::SplitBoth, w!("가로 세로 나누기(&B)")),
        (MenuCommand::ManuscriptDocument, w!("원고지(&M)...")),
        (MenuCommand::PageMarginsBasic, w!("기본(&B)")),
        (MenuCommand::PageMarginsNarrow, w!("좁게(&N)")),
        (MenuCommand::PageMarginsNormal, w!("보통(&M)")),
        (MenuCommand::PageMarginsWide, w!("넓게(&W)")),
        (MenuCommand::PageMarginsCustom, w!("쪽 여백 설정(&A)...")),
        (MenuCommand::SectionThreeColumns, w!("셋(&3)")),
        (MenuCommand::SectionLeftColumns, w!("왼쪽(&L)")),
        (MenuCommand::SectionRightColumns, w!("오른쪽(&R)")),
        (MenuCommand::LineNumbersShow, w!("줄 번호 표시(&L)")),
        (MenuCommand::LineNumbersSkipParagraph, w!("현재 문단 건너뜀(&P)")),
        (MenuCommand::MoveToLeftColumn, w!("왼쪽 단으로 이동\tCtrl+Alt+←")),
        (MenuCommand::MoveToRightColumn, w!("오른쪽 단으로 이동\tCtrl+Alt+→")),
        (MenuCommand::InsertCurrentPageNumber, w!("현재 쪽 번호(&P)")),
        (MenuCommand::InsertPageCount, w!("전체 쪽수(&T)")),
        (MenuCommand::InsertPageNumberOfCount, w!("현재 쪽/전체 쪽수(&O)")),
        (MenuCommand::InsertPageNumberDialog, w!("쪽 번호 넣기(&I)...")),
        (MenuCommand::PagePortrait, w!("세로(&P)")),
        (MenuCommand::PageLandscape, w!("가로(&L)")),
        (MenuCommand::ShowOriginalWithChanges, w!("원본 및 변경 내용(&W)")),
        (MenuCommand::TableGallery, w!("표마당(&A)...")),
        (MenuCommand::SortParagraphs, w!("정렬(&B)...")),
        (MenuCommand::TextBlockSum, w!("블록 계산: 블록 합계...")),
        (MenuCommand::TextBlockAverage, w!("블록 계산: 블록 평균...")),
        (MenuCommand::BodyBookmarks, w!("책갈피(&B)...")),
        (MenuCommand::Preferences, w!("환경 설정(&U)...")),
        (MenuCommand::DocumentLink, w!("문서 연결(&N)...")),
        (MenuCommand::XmlFormCreate, w!("XML 서식 만들기(&C)...")),
        (MenuCommand::XmlFormMadang, w!("XML 서식마당(&F)...")),
        (MenuCommand::XmlDocumentOpen, w!("XML 문서 열기(&O)...")),
        (MenuCommand::XmlDocumentSave, w!("XML 문서로 저장하기(&S)...")),
        (MenuCommand::XmlValidate, w!("유효성 검사(&V)...")),
        (MenuCommand::XmlFieldCreate, w!("XML 필드 생성(&N)...")),
        (MenuCommand::XmlFieldRepeat, w!("XML 필드 반복(&R)")),
        (MenuCommand::XmlFieldType, w!("XML 필드 종류 바꾸기(&T)...")),
        (MenuCommand::XmlFieldDelete, w!("XML 필드 삭제(&D)...")),
        (MenuCommand::XmlGroupSet, w!("필드 그룹 설정(&G)...")),
        (MenuCommand::XmlGroupRelease, w!("필드 그룹 해제(&U)...")),
        (MenuCommand::XmlGroupShow, w!("필드 그룹 표시(&H)...")),
        (MenuCommand::XmlGroupRepeat, w!("필드 그룹 반복(&E)")),
        (MenuCommand::XmlGroupDelete, w!("필드 그룹 삭제(&L)...")),
        (MenuCommand::BrailleDocument, w!("점자로 바꾸기: 문서 전체(&A)")),
        (MenuCommand::BrailleSelection, w!("점자로 바꾸기: 선택 글자(&S)")),
        (MenuCommand::BrailleSettings, w!("점자로 바꾸기 설정(&O)...")),
        (MenuCommand::DaisySave, w!("DAISY로 저장하기(&S)...")),
        (MenuCommand::DaisyStyles, w!("DAISY 스타일 가져오기(&I)")),
        (MenuCommand::SendLetter, w!("편지로 보내기(&M)...")),
        (MenuCommand::SendBrowser, w!("웹 브라우저로 보내기(&B)")),
        (MenuCommand::SendWebFolder, w!("웹 서버로 올리기(&W)...")),
        (MenuCommand::EditBodyMemo, w!("캐럿 위치의 메모 편집")),
        (MenuCommand::DeleteBodyMemo, w!("캐럿 위치의 메모 삭제")),
        (MenuCommand::FindBodyMemo, w!("본문 메모 찾기")),
        (MenuCommand::PreviousBodyMemo, w!("이전 본문 메모로 이동")),
        (MenuCommand::NextBodyMemo, w!("다음 본문 메모로 이동")),
        (MenuCommand::ToggleMemos, w!("모든 메모 표시")),
        (MenuCommand::ToggleMemoGuides, w!("메모 안내선 표시")),
        (MenuCommand::ToggleMemoPane, w!("메모 내용 보기")),
        (MenuCommand::MemoShapeDialog, w!("메모 모양...")),
        (MenuCommand::HeaderFooterDialog, w!("머리말/꼬리말...\tCtrl+N,H")),
        (MenuCommand::EditHeader, w!("머리말 편집")),
        (MenuCommand::EditFooter, w!("꼬리말 편집")),
        (MenuCommand::CreateHeader, w!("머리말 만들기")),
        (MenuCommand::CreateFooter, w!("꼬리말 만들기")),
        (MenuCommand::DeleteHeader, w!("현재 구역 머리말 삭제...")),
        (MenuCommand::DeleteFooter, w!("현재 구역 꼬리말 삭제...")),
        (MenuCommand::CenterHeader, w!("표시된 머리말 가운데 정렬...")),
        (MenuCommand::CenterFooter, w!("표시된 꼬리말 가운데 정렬...")),
        (MenuCommand::BoldHeader, w!("표시된 머리말 굵게...")),
        (MenuCommand::BoldFooter, w!("표시된 꼬리말 굵게...")),
    ]),
    (w!("보기(&V)"), &[
        (MenuCommand::PreviousPage, w!("이전 쪽\tCtrl+PageUp")),
        (MenuCommand::NextPage, w!("다음 쪽\tCtrl+PageDown")),
        (MenuCommand::FitPage, w!("쪽 맞춤")),
        (MenuCommand::FitWidth, w!("폭 맞춤")),
        (MenuCommand::ActualSize, w!("실제 크기")),
        (MenuCommand::ZoomIn, w!("화면 확대")),
        (MenuCommand::ZoomOut, w!("화면 축소\tCtrl+-")),
        (MenuCommand::SetZoomPercent, w!("확대율 지정…")),
        (MenuCommand::ScrollLineUp, w!("화면 위로 굴리기")),
        (MenuCommand::ScrollLineDown, w!("화면 아래로 굴리기")),
        (MenuCommand::DocumentFocusView, w!("문서 집중 보기\tCtrl+Shift+F6")),
        (MenuCommand::FullScreen, w!("전체 화면\tCtrl+G,Z")),
        (MenuCommand::MinimizeAllWindows, w!("모두 아이콘으로\tCtrl+W,M")),
        (MenuCommand::NextDocumentTab, w!("다음 문서 탭\tCtrl+Tab")),
        (MenuCommand::PreviousDocumentTab, w!("이전 문서 탭\tCtrl+Shift+Tab")),
        (MenuCommand::ToggleBasicToolbar, w!("기본 도구 상자")),
        (MenuCommand::ToggleFormatToolbar, w!("서식 도구 상자")),
        (MenuCommand::ToggleUserToolbar, w!("사용자 도구 상자")),
        (MenuCommand::CustomizeToolbars, w!("사용자 설정…")),
        (MenuCommand::ZoomLock, w!("화면 잠금(&L)")),
        (MenuCommand::PagesAuto, w!("쪽 배열 자동(&A)")),
        (MenuCommand::PagesSingle, w!("한 쪽(&1)")),
        (MenuCommand::PagesTwo, w!("두 쪽(&2)")),
        (MenuCommand::PagesFacing, w!("맞쪽(&F)")),
        (MenuCommand::PagesGrid, w!("여러 쪽(&M)...")),
        (MenuCommand::NextSplitPane, w!("나눈 화면 이동(&M)\tCtrl+W,N")),
        (MenuCommand::ToggleHorizontalScrollBar, w!("가로 이동 막대(&H)")),
        (MenuCommand::ToggleVerticalScrollBar, w!("세로 이동 막대(&V)")),
        (MenuCommand::ToggleHorizontalRuler, w!("가로 눈금자(&R)")),
        (MenuCommand::ToggleVerticalRuler, w!("세로 눈금자(&L)")),
        (MenuCommand::PaneOutline, w!("개요 보기(&O)")),
        (MenuCommand::PanePages, w!("쪽 모양 보기(&P)")),
        (MenuCommand::PaneClipboard, w!("클립보드(&C)")),
        (MenuCommand::PaneStyles, w!("스타일 작업 창(&S)")),
        (MenuCommand::PaneBookmarks, w!("책갈피 작업 창(&B)")),
        (MenuCommand::PaneObjects, w!("개체 목록(&J)")),
        (MenuCommand::PaneQuickRun, w!("빠른 실행(&Q)")),
        (MenuCommand::PaneDictionary, w!("한자 사전 작업 창(&D)")),
        (MenuCommand::PaneSide, w!("작업 창을 왼쪽에 놓기(&L)")),
        (MenuCommand::HanjaReadingSettings, w!("한자 발음 표시 설정(&S)...")),
        (MenuCommand::ToggleAutoKeyboard, w!("글자판 자동 변경(&A)")),
        (MenuCommand::OptionalModules, w!("추가 기능 설정(&A)...")),
        (MenuCommand::ShowShortcutMatrix, w!("단축키 일람…")),
        (MenuCommand::ShowHangulCommandMap, w!("한글 명령 대응표…")),
        (MenuCommand::SaveStartupView, w!("현재 배율을 시작 보기로 저장")),
        (MenuCommand::ResetStartupView, w!("시작 보기를 쪽 맞춤으로 복원")),
        (MenuCommand::ExportStartupView, w!("시작 보기 백업")),
        (MenuCommand::ImportStartupView, w!("시작 보기 가져오기")),
    ]),
    (w!("업무(&W)"), &[
        (MenuCommand::Workspaces, w!("업무와 채팅 관리")),
        (MenuCommand::WorkspaceChat, w!("현재 채팅 기록")),
        (MenuCommand::WorkspaceNavigationPane, w!("업무 패널")),
        (MenuCommand::RefreshWorkspaceDocuments, w!("작업 문서 목록 새로 고침")),
        (MenuCommand::ReopenPreviousTabs, w!("이전에 열었던 문서 다시 열기")),
        (MenuCommand::OpenWorkspaceReference, w!("선택한 참고 원본 읽기 전용으로 열기…")),
        (MenuCommand::WorkspaceChatPane, w!("문서 옆 채팅 기록")),
        (MenuCommand::MacroReplace, w!("본문 반복 치환")),
        (MenuCommand::MacroLibrary, w!("업무 반복 치환 정의")),
        (MenuCommand::BusinessTemplates, w!("기관 양식 업무 템플릿...")),
    ]),
    (w!("AI(&A)"), &[
        (MenuCommand::ModelPrompt, w!("AI 요청 열기")),
        (MenuCommand::ModelShowRequestFailure, w!("요청 오류 상세 보기(&D)…")),
        (MenuCommand::ModelOpenAi, w!("OpenAI 요청")),
        (MenuCommand::ModelClaude, w!("Claude 요청")),
        (MenuCommand::ModelGemini, w!("Gemini 요청")),
        (MenuCommand::ModelHyperClova, w!("HyperCLOVA X 요청")),
        (MenuCommand::ModelOpenAiCompatible, w!("OpenAI 호환 로컬 요청…")),
        (MenuCommand::CheckLocalModelConnection, w!("로컬 모델 연결 확인…")),
        (MenuCommand::ModelReadSeed, w!("본문 문단 주소 로컬 요청…")),
        (MenuCommand::ModelReadParagraph, w!("승인 목록의 본문 한 문단 읽기…")),
        (MenuCommand::ModelReviewReadParagraph, w!("읽은 본문에서 선택 범위 검토…")),
        (MenuCommand::ModelEditReadParagraph, w!("읽은 본문의 선택 구간 교체 제안…")),
        (MenuCommand::ModelEditLocalReadParagraph, w!("읽은 선택 구간의 로컬 교체 제안…")),
        (MenuCommand::ModelShowReadRangeResult, w!("최근 승인 편집 결과…")),
        (MenuCommand::ModelUndoReadRangeEdit, w!("최근 승인한 본문 교체 되돌리기")),
        (MenuCommand::DeleteOpenAiKey, w!("OpenAI 저장 키 삭제…")),
        (MenuCommand::DeleteClaudeKey, w!("Claude 저장 키 삭제…")),
        (MenuCommand::DeleteGeminiKey, w!("Gemini 저장 키 삭제…")),
        (MenuCommand::DeleteHyperClovaKey, w!("HyperCLOVA X 저장 키 삭제…")),
        (MenuCommand::ImportLegacyModelKeys, w!("이전 편집기의 모델 키 가져오기…")),
        (MenuCommand::ConnectGeminiGoogleAccount, w!("Gemini Google 계정 연결…")),
        (MenuCommand::DisconnectGeminiGoogleAccount, w!("Gemini Google 계정 연결 해제…")),
        (MenuCommand::ConnectChatGptAccount, w!("ChatGPT 계정 연결…")),
        (MenuCommand::DisconnectChatGptAccount, w!("ChatGPT 계정 연결 해제…")),
        (MenuCommand::ModelRewrite, w!("선택 본문 수정 제안")),
        (MenuCommand::ModelBookmark, w!("OpenAI 점 책갈피 제안…")),
        (MenuCommand::ModelBookmarkRename, w!("OpenAI 점 책갈피 이름 변경 제안…")),
        (MenuCommand::ModelBookmarkDelete, w!("OpenAI 점 책갈피 삭제 제안…")),
        (MenuCommand::ModelSplitPrimary, w!("OpenAI 병합 셀 분할 제안…")),
        (MenuCommand::ModelBodyCandidates, w!("OpenAI 선택 본문 후보 비교…")),
        (MenuCommand::ModelBodyDraft, w!("OpenAI 새 문서 본문 초안…")),
        (MenuCommand::ModelReadSuggestion, w!("OpenAI 선택 본문 읽기 제안…")),
        (MenuCommand::ModelAgentLoop, w!("AI로 선택 범위 읽고 고치기(단계 실행)…")),
        (MenuCommand::ModelAgentRunRecord, w!("최근 AI 실행 기록…")),
        (MenuCommand::ModelAgentRecipe, w!("AI로 업무 반복 명령 고르기…")),
        (MenuCommand::ModelCharacterStyleDefinition, w!("OpenAI 글자 스타일 정의 변경 제안…")),
        (MenuCommand::ModelStyleImport, w!("OpenAI 다른 문서의 문단 스타일 가져오기 제안…")),
        (MenuCommand::ModelBasicDraftAgent, w!("OpenAI 공문·계획·결과 보고 기본 초안 채우기…")),
        (MenuCommand::ModelFormAgent, w!("AI로 열린 문서의 기관 양식 항목 채우기(OpenAI·로컬)…")),
        (MenuCommand::ModelReferenceQuestion, w!("OpenAI 첨부 참고 파일로 질문하기…")),
        (MenuCommand::ModelGalleryImport, w!("OpenAI 기관 스타일마당 항목 가져오기 제안…")),
        (MenuCommand::ModelStyleOrder, w!("OpenAI 문단 스타일 순서 이동 제안…")),
        (MenuCommand::ModelStyleShortcut, w!("OpenAI 스타일 번호키(Ctrl+1~0) 재할당 제안…")),
        (MenuCommand::ModelStyleShortcutUndo, w!("AI 스타일 번호키 재할당 되돌리기")),
        (MenuCommand::ModelLayoutAudit, w!("OpenAI 현재 쪽 표 넘침 읽기 제안…")),
        (MenuCommand::ModelLocalLayoutAudit, w!("로컬 모델로 현재 쪽 표 넘침 제안…")),
        (MenuCommand::ModelLocalCellRead, w!("로컬 모델로 선택한 셀 문구 요약…")),
        (MenuCommand::ModelLocalBodyRead, w!("로컬 모델로 선택한 본문 요약…")),
        (MenuCommand::ModelReopenLocalSummary, w!("최근 승인한 로컬 요약 다시 보기…")),
        (MenuCommand::ModelClearLocalSummary, w!("최근 승인한 로컬 요약 지우기")),
        (MenuCommand::ModelCombinedLayoutAudit, w!("OpenAI 선택 본문과 표 배치 읽기 제안…")),
        (MenuCommand::ModelLocalCombinedLayoutAudit, w!("로컬 모델로 선택 본문과 표 넘침 제안…")),
        (MenuCommand::ModelSubdivideThirds, w!("OpenAI HWP/HWPX 셀 가로 3등분 제안…")),
        (MenuCommand::ModelSubdivideVerticalThirds, w!("OpenAI HWPX 셀 세로 3등분 제안…")),
        (MenuCommand::ModelSubdivideBoundedGrid, w!("OpenAI 셀 행·열 지정 분할 제안…")),
        (MenuCommand::ModelSubdivideChosenGrid, w!("OpenAI 셀 격자 분할 제안…")),
        (MenuCommand::ModelSubdivideWide, w!("OpenAI 비병합 셀 1×2 분할 제안…")),
        (MenuCommand::ModelSubdivideTall, w!("OpenAI 비병합 셀 2×1 분할 제안…")),
        (MenuCommand::ModelInsertRepeatedBodyRow, w!("OpenAI 반복 제목 뒤 첫 본문 행 앞에 빈 행 추가 제안…")),
        (MenuCommand::ModelInsertSimpleRow, w!("OpenAI 아래에 빈 행 추가 제안…")),
        (MenuCommand::ModelDeleteRepeatedBodyRow, w!("OpenAI 반복 제목 뒤 첫 본문 행 삭제 제안…")),
        (MenuCommand::ModelDeleteVerticalMergeRow, w!("OpenAI 세로 병합 표의 가운데 빈 행 삭제 제안…")),
        (MenuCommand::ModelDeleteEmptyFirstTitleRow, w!("OpenAI 반복 제목 표의 첫 빈 제목 행 삭제 제안…")),
        (MenuCommand::ModelDeleteEmptyLastTitleRow, w!("OpenAI 반복 제목 표의 마지막 빈 제목 행 삭제 제안…")),
        (MenuCommand::ModelInsertVerticalMergeRow, w!("OpenAI 세로 병합을 유지하며 행 추가 제안…")),
        (MenuCommand::ModelInsertFirstRepeatedTitleRow, w!("OpenAI 반복 제목 맨 위에 빈 제목 행 추가 제안…")),
        (MenuCommand::ModelInsertLastRepeatedTitleRow, w!("OpenAI 선택한 마지막 제목 또는 첫 본문 행 앞에 빈 제목 행 추가 제안…")),
        (MenuCommand::ModelDeleteEmptyRow, w!("OpenAI 선택한 빈 행 삭제 제안…")),
        (MenuCommand::ModelDeleteEmptyColumn, w!("OpenAI 선택한 빈 열 삭제 제안…")),
        (MenuCommand::ModelInsertSimpleColumn, w!("OpenAI 오른쪽에 빈 열 추가 제안…")),
        (MenuCommand::AgentCellFill, w!("현재 셀 배경색 변경 검토…")),
        (MenuCommand::AgentCellVerticalAlignment, w!("현재 셀 세로 정렬 변경 검토…")),
        (MenuCommand::ModelCellAlignment, w!("OpenAI 셀 문단 가로 정렬 제안…")),
        (MenuCommand::ModelCellBold, w!("OpenAI 셀 글자 서식 변경 제안…")),
        (MenuCommand::AgentCellBold, w!("현재 셀 글자 굵기 변경 검토…")),
        (MenuCommand::ModelCellPadding, w!("OpenAI 셀 안 여백 변경 제안…")),
        (MenuCommand::ModelRowHeight, w!("OpenAI 행 높이 변경 제안…")),
        (MenuCommand::ModelCellWidth, w!("OpenAI 열 너비 변경 제안…")),
        (MenuCommand::ModelRectangleMerge, w!("OpenAI 사각 셀 병합 제안…")),
        (MenuCommand::ModelRepeatTitles, w!("OpenAI 제목행 반복 변경 제안…")),
        (MenuCommand::ModelAssignTitles, w!("OpenAI 연속 제목행 지정 제안…")),
        (MenuCommand::ModelNestedTopCaption, w!("OpenAI 중첩 표 위쪽 캡션 바꾸기 제안…")),
        (MenuCommand::ModelNestedBottomCaption, w!("OpenAI 중첩 표 아래쪽 캡션 바꾸기 제안…")),
        (MenuCommand::ModelNestedSideCaption, w!("OpenAI 중첩 표 왼쪽·오른쪽 캡션 바꾸기 제안…")),
        (MenuCommand::ModelCreateNestedTopCaption, w!("OpenAI 중첩 표 위쪽 캡션 추가 제안…")),
        (MenuCommand::ModelCreateNestedBottomCaption, w!("OpenAI 중첩 표 아래쪽 캡션 추가 제안…")),
        (MenuCommand::ModelDeleteNestedTopCaption, w!("OpenAI 중첩 표 위쪽 캡션 삭제 제안…")),
        (MenuCommand::ModelDeleteNestedBottomCaption, w!("OpenAI 중첩 표 아래쪽 캡션 삭제 제안…")),
        (MenuCommand::ModelNestedCellText, w!("OpenAI 중첩 셀 한 줄 바꾸기 제안…")),
        (MenuCommand::ModelNestedSpanMerge, w!("OpenAI 중첩 표 한 행 셀 병합 제안…")),
        (MenuCommand::ModelNestedSpanSplit, w!("OpenAI 중첩 표 병합 셀 나누기 제안…")),
        (MenuCommand::ModelTableRowSplit, w!("OpenAI 행 경계에서 표 나누기 제안…")),
        (MenuCommand::ModelSectionColumns, w!("OpenAI 구역 단 설정 제안…")),
        (MenuCommand::ModelSectionBreak, w!("OpenAI 본문 구역 나누기 제안…")),
        (MenuCommand::ModelTablePageBreak, w!("OpenAI 표 쪽 나눔 모드 변경 제안…")),
        (MenuCommand::ModelJoinTables, w!("OpenAI 다음 표 붙이기 제안…")),
        (MenuCommand::ModelEqualColumns, w!("OpenAI 표 열 너비 같게 제안…")),
        (MenuCommand::ModelColumnWidthMm, w!("OpenAI 표 열 너비(mm) 지정 제안…")),
        (MenuCommand::ModelEqualRows, w!("OpenAI 표 행 높이 같게 제안…")),
        (MenuCommand::ModelFormulaFill, w!("OpenAI 선택 표의 수식 채우기 제안…")),
        (MenuCommand::ModelStoredSum, w!("OpenAI 선택 또는 왼쪽 셀의 저장 수식 갱신 제안…")),
        (MenuCommand::ModelStoredFormulaEdit, w!("OpenAI 선택 또는 왼쪽 셀의 저장 수식·표시 형식 변경 제안…")),
        (MenuCommand::ModelMonthFill, w!("OpenAI 선택 표의 한 달 간격 날짜 채우기 제안…")),
        (MenuCommand::ModelDateIntervalFill, w!("OpenAI 선택 표의 하루·한 주·1년 간격 날짜 채우기 제안…")),
        (MenuCommand::ModelCopyFill, w!("OpenAI 선택 표의 같은 값 채우기 제안…")),
        (MenuCommand::ModelSectionTabs, w!("OpenAI 현재 구역 기본 탭 간격 제안…")),
        (MenuCommand::ModelSectionPaper, w!("OpenAI 현재 구역 용지 설정 제안…")),
        (MenuCommand::ModelSectionPageBorder, w!("OpenAI 현재 구역 쪽 테두리 범위 제안…")),
        (MenuCommand::ModelSectionGradient, w!("OpenAI 구역 두 색 그러데이션 제안…")),
        (MenuCommand::ModelSectionPaperRange, w!("OpenAI 구역 범위 용지 설정 제안…")),
        (MenuCommand::ModelMasterPosition, w!("OpenAI 한 줄 바탕쪽 위치 제안…")),
        (MenuCommand::ModelSectionMerge, w!("OpenAI 이전 구역과 합치기 제안…")),
        (MenuCommand::ModelRemoveEmptySection, w!("OpenAI 빈 본문 구역 삭제 제안…")),
        (MenuCommand::ModelCreateHeader, w!("OpenAI 빈 머리말 만들기 제안…")),
        (MenuCommand::ModelCreateFooter, w!("OpenAI 빈 꼬리말 만들기 제안…")),
        (MenuCommand::AgentCreateHeader, w!("빈 머리말 만들기 검토…")),
        (MenuCommand::AgentCreateFooter, w!("빈 꼬리말 만들기 검토…")),
        (MenuCommand::ModelDeleteHeader, w!("OpenAI 직접 선언 머리말 삭제 제안…")),
        (MenuCommand::ModelDeleteFooter, w!("OpenAI 직접 선언 꼬리말 삭제 제안…")),
        (MenuCommand::AgentDeleteHeader, w!("머리말 직접 선언 삭제 검토…")),
        (MenuCommand::AgentDeleteFooter, w!("꼬리말 직접 선언 삭제 검토…")),
        (MenuCommand::ModelPageHide, w!("OpenAI 현재 쪽 감추기 제안…")),
        (MenuCommand::ModelLineNumbers, w!("OpenAI 본문 줄 번호 적용 제안…")),
        (MenuCommand::ModelSolidBackground, w!("OpenAI 구역 단색 배경 제안…")),
        (MenuCommand::ModelMasterLine, w!("OpenAI 한 줄 바탕쪽 제안…")),
        (MenuCommand::ModelDeleteMasterLine, w!("OpenAI 한 줄 바탕쪽 삭제 제안…")),
        (MenuCommand::ModelHeaderFooterAlignment, w!("OpenAI 머리말·꼬리말 가운데 정렬 제안…")),
        (MenuCommand::ModelHeaderFooterBold, w!("OpenAI 머리말·꼬리말 굵게 제안…")),
        (MenuCommand::ModelHeaderFooterText, w!("OpenAI 머리말·꼬리말 한 줄 치환 제안…")),
        (MenuCommand::ModelStyleRename, w!("OpenAI 문단 스타일 이름 변경 제안…")),
        (MenuCommand::ModelStyleCreate, w!("OpenAI 문단 스타일 생성 제안…")),
        (MenuCommand::ModelBodyParagraphInsert, w!("OpenAI 본문 여러 문단 삽입 제안…")),
        (MenuCommand::ModelBlankTable, w!("OpenAI 빈 표 만들기 제안…")),
        (MenuCommand::ModelNextStyle, w!("OpenAI 다음 문단 스타일 제안…")),
        (MenuCommand::ModelApplyStyle, w!("OpenAI 기존 문단 스타일 적용 제안…")),
        (MenuCommand::ModelParagraphOutline, w!("OpenAI 문단 개요 수준 제안…")),
        (MenuCommand::ModelNumberingClone, w!("OpenAI 문단 번호 모양 복제 제안…")),
        (MenuCommand::AgentCreateBasicNumbering, w!("새 기본 문단 번호 검토…")),
        (MenuCommand::AgentClearParagraphNumbering, w!("현재 문단 번호 해제 검토…")),
        (MenuCommand::AgentParagraphTabs, w!("현재 문단 탭 설정 검토…")),
        (MenuCommand::AgentParagraphBackground, w!("현재 문단 단색 배경 검토…")),
        (MenuCommand::AgentParagraphBorder, w!("현재 문단 실선 테두리 검토…")),
        (MenuCommand::AgentCreateBasicBullet, w!("새 기본 글머리표 검토…")),
        (MenuCommand::ModelCreateBasicNumbering, w!("OpenAI 새 기본 문단 번호 제안…")),
        (MenuCommand::ModelCreateBasicBullet, w!("OpenAI 새 기본 글머리표 제안…")),
        (MenuCommand::ModelBodyWeight, w!("OpenAI 선택 본문 글자 서식 제안…")),
        (MenuCommand::ModelBodyParagraphFormat, w!("OpenAI 본문 문단 서식 제안…")),
        (MenuCommand::ModelChangeStoredList, w!("OpenAI 저장된 문단 목록 적용·해제 제안…")),
        (MenuCommand::ModelSubdivideGrid, w!("OpenAI 비병합 셀 2×2 분할 제안…")),
        (MenuCommand::ModelReplacePrimaryChar, w!("OpenAI 병합 셀 한 글자 교체 제안…")),
        (MenuCommand::ModelSimpleCellText, w!("OpenAI 선택 셀 문구 교체 제안…")),
        (MenuCommand::ModelSimpleCellTextWithExcel, w!("OpenAI Excel 인용으로 선택 셀 교체 제안…")),
        (MenuCommand::ModelReplacePrimary, w!("OpenAI 병합 셀 문구 교체 제안…")),
        (MenuCommand::ModelWithReference, w!("참고 자료와 AI 요청")),
        (MenuCommand::ResumeReferenceSearch, w!("원래 요청 탭에서 참고 검색 다시 시작…")),
        (MenuCommand::ModelCitationRewrite, w!("OpenAI 인용으로 선택 본문 바꾸기…")),
    ]),
    (w!("도움말(&H)"), &[
        (MenuCommand::HelpPages, w!("도움말…\tF1")),
        (MenuCommand::AboutJueony, w!("Jueony 정보…")),
        (MenuCommand::ShowProductLicense, w!("Jueony 이용허락…")),
        (MenuCommand::ShowThirdPartyNotices, w!("제3자 소프트웨어 고지…")),
        (MenuCommand::ShowEngineNotices, w!("rhwp 엔진 라이선스와 고지…")),
        (MenuCommand::ShowSvg2PdfNotices, w!("svg2pdf 라이선스와 고지…")),
        (MenuCommand::ShowRustCrateNotices, w!("Rust 구성요소(crate) 고지…")),
        (MenuCommand::ShowRustLibraryNotices, w!("Rust 표준 라이브러리 고지…")),
    ]),
];

impl MenuCommand {
    pub(crate) fn font_language(self) -> Option<usize> {
        FONT_ITEMS.iter().position(|(command, _)| *command == self)
    }

    pub(crate) fn set_available(self, menu: HMENU, available: bool) {
        let flags = MF_BYCOMMAND | if available { MF_ENABLED } else { MF_GRAYED };
        let _ = unsafe { EnableMenuItem(menu, self as u32, flags) };
    }

    pub(crate) fn from_window_message(wparam: WPARAM, lparam: LPARAM) -> Option<Self> {
        if lparam.0 != 0 || wparam.0 > usize::from(u16::MAX) {
            return None;
        }
        // Only the window itself sends this one; no menu lists it.
        if wparam.0 == MenuCommand::TrackSyncView as usize {
            return Some(MenuCommand::TrackSyncView);
        }
        MENUS.iter().flat_map(|(_, items)| items.iter()).chain(ALIGNMENT_ITEMS).chain(FONT_ITEMS).chain(crate::cell_menu::items()).chain(crate::object_commands::ITEMS).find_map(|(command, _)| {
            (*command as usize == wparam.0).then_some(*command)
        })
    }
}

/// The command title shown in the classic menu table, with any shortcut after the tab removed.
pub(crate) fn command_title(command: MenuCommand) -> Option<String> {
    MENUS.iter().flat_map(|(_, items)| items.iter()).chain(ALIGNMENT_ITEMS).chain(FONT_ITEMS).chain(crate::cell_menu::items()).chain(crate::object_commands::ITEMS)
        .find(|(candidate, _)| *candidate == command)
        .and_then(|(_, title)| unsafe { title.to_string() }.ok())
        .map(|title| title.split('\t').next().unwrap_or_default().to_owned())
}

/// The shortcut text after the tab of a classic menu title, if any.
pub(crate) fn command_shortcut(command: MenuCommand) -> Option<String> {
    let own = MENUS.iter().flat_map(|(_, items)| items.iter()).chain(crate::cell_menu::items()).chain(crate::object_commands::ITEMS)
        .find(|(candidate, _)| *candidate == command)
        .and_then(|(_, title)| unsafe { title.to_string() }.ok())
        .and_then(|title| title.split_once('\t').map(|(_, keys)| keys.to_owned()));
    // 사용자 설정 may have given it another key.
    crate::customize::shortcut_text(command as u16, own)
}

/// The commands of one classic top-level menu, in menu order.
pub(crate) fn menu_items(index: usize) -> &'static [(MenuCommand, PCWSTR)] {
    MENUS.get(index).map_or(&[], |(_, items)| items)
}

/// The classic heading of one top-level menu without its mnemonic mark.
pub(crate) fn menu_heading(index: usize) -> Option<String> {
    let (heading, _) = MENUS.get(index)?;
    let heading = unsafe { heading.to_string() }.ok()?;
    Some(heading.split("(&").next().unwrap_or_default().to_owned())
}

pub(crate) const MENU_COUNT: usize = MENUS.len();

const DOCUMENT_MENU_PROPERTY: PCWSTR = w!("JueonyDocumentMenu");

/// The editor keeps its classic menu as command data behind the Hangul-style ribbon. The handle is
/// stored on the window instead of being shown as a Win32 menu bar.
pub(crate) fn document_menu(hwnd: HWND) -> HMENU {
    HMENU(unsafe { GetPropW(hwnd, DOCUMENT_MENU_PROPERTY) }.0)
}

/// Destroys the stored classic menu during window teardown.
pub(crate) fn release_document_menu(hwnd: HWND) {
    if let Ok(handle) = unsafe { RemovePropW(hwnd, DOCUMENT_MENU_PROPERTY) } {
        if !handle.0.is_null() {
            let _ = unsafe { DestroyMenu(HMENU(handle.0)) };
        }
    }
}

pub(crate) fn edit_popup(hwnd: HWND, popup: WPARAM) -> Option<HMENU> {
    let menu = unsafe { GetSubMenu(document_menu(hwnd), 1) };
    (!menu.0.is_null() && menu.0.addr() == popup.0).then_some(menu)
}

pub(crate) fn refresh_font_submenu(menu: HMENU, available: [bool; 7]) {
    // The font submenu follows the edit commands and the alignment submenu.
    let position = MENUS[1].1.len() as u32 + 1;
    let fonts = unsafe { GetSubMenu(menu, position as i32) };
    if fonts.0.is_null() { return; }
    let flags = MF_BYPOSITION | if available.contains(&true) { MF_ENABLED } else { MF_GRAYED };
    let _ = unsafe { EnableMenuItem(menu, position, flags) };
    for ((command, _), enabled) in FONT_ITEMS.iter().zip(available) {
        command.set_available(fonts, enabled);
    }
}

pub(crate) fn refresh_edit_popup(menu: HMENU, preview: Option<&Preview>, allows_active_edit: impl FnOnce() -> bool) {
    let (undo, redo) = preview.map_or((false, false), Preview::history_menu_availability);
    let has_calculation_target = preview.is_some_and(|preview| preview.calculation_target().is_some());
    let allows_edit = (undo || redo || has_calculation_target) && allows_active_edit();
    MenuCommand::Undo.set_available(menu, undo && allows_edit);
    MenuCommand::Redo.set_available(menu, redo && allows_edit);

    MenuCommand::Cut.set_available(menu, preview.is_none_or(|preview| preview.can_cut_selected_body_span() || preview.clip_source().is_some()));
    MenuCommand::SelectAllBody.set_available(menu, preview.is_some_and(Preview::can_select_all_body));
    MenuCommand::ProtectObject.set_available(menu, preview.is_some_and(|preview| preview.focused_object().is_some()));
    MenuCommand::RomanizeSelection.set_available(menu, preview.is_some_and(|preview| preview.selected_body_text().is_some_and(|text| crate::romanize::has_hangul(&text))));
    MenuCommand::PrivacyReplaceNow.set_available(menu, preview.is_some_and(|preview| preview.selected_body_text().is_some()));
    for command in [MenuCommand::ProofMarkClipping, MenuCommand::ProofMarkChange, MenuCommand::ProofMarkErase,
        MenuCommand::ProofMarkAttach, MenuCommand::ProofMarkLineAttach, MenuCommand::ProofMarkSawtooth,
        MenuCommand::ProofMarkThinking, MenuCommand::ProofMarkPraise, MenuCommand::ProofMarkLine,
        MenuCommand::ProofMarkMemo, MenuCommand::ProofMarkLineLink, MenuCommand::ProofMarkTransfer,
        MenuCommand::ProofMarkLineTransfer, MenuCommand::ProofMarkRightMove, MenuCommand::ProofMarkLeftMove,
        MenuCommand::ProofMarkDataLink] {
        command.set_available(menu, preview.is_some_and(|preview| preview.selected_body_text().is_some()));
    }
    for command in [MenuCommand::RefreshContents, MenuCommand::RefreshAllContents, MenuCommand::MarkContentsTitle, MenuCommand::HideContents] {
        command.set_available(menu, preview.is_some());
    }
    for command in [MenuCommand::InputHelperOverlap, MenuCommand::InputHelperLoanword, MenuCommand::InputHelperRomanRegister] {
        command.set_available(menu, preview.is_some());
    }
    MenuCommand::InsertPageBreak.set_available(menu, preview.is_some_and(Preview::can_insert_page_break));
    let calendar = preview.is_some_and(|preview| preview.calendar_stamp_target().is_ok());
    MenuCommand::InsertCalendarStamp.set_available(menu, calendar);
    MenuCommand::InsertCalendarStampNow.set_available(menu, calendar);
    MenuCommand::InsertCalendarCode.set_available(menu, calendar);
    MenuCommand::ParagraphStyleNext.set_available(menu, preview.is_some_and(|preview| {
        preview.current_style_rename_id().is_some()
    }));
    MenuCommand::CharacterStyleCreate.set_available(menu, preview.is_some_and(|preview| {
        preview.body_character_style_source().is_ok()
    }));
    MenuCommand::CharacterStyle.set_available(menu, preview.is_some_and(|preview| {
        preview.capture_character_style_selection().is_ok()
    }));
    MenuCommand::ViewTextBoxParagraphs.set_available(menu, preview.is_some_and(|preview| {
        preview.selected_text_box_paragraphs().is_some() || preview.selected_cell_text_box_view().is_some()
            || preview.selected_deep_group_text_box_view().is_some()
    }));
    MenuCommand::EditCellBlockFocus.set_available(menu,
        allows_edit && preview.is_some_and(Preview::can_edit_direct_cell_block_focus));
    MenuCommand::MarkMergeStart.set_available(menu, preview.is_some_and(Preview::cell_has_focus));
    MenuCommand::MergeTableCells.set_available(menu, preview.is_some_and(|preview| preview.can_edit_table_span(false)));
    let formula_fill_available = preview.is_some_and(|preview| preview.formula_fill_target().is_some());
    MenuCommand::FillTableFormulas.set_available(menu, formula_fill_available);
    MenuCommand::FillTableFormulaValues.set_available(menu, formula_fill_available);
    let calculation_available = has_calculation_target && allows_edit;
    MenuCommand::CalculateTableCell.set_available(menu, calculation_available);
    MenuCommand::TableFormula.set_available(menu, allows_edit && preview.is_some_and(|preview| preview.caret_cell_formula().is_some()));
    MenuCommand::EditStoredTableFormula.set_available(menu, calculation_available);
    MenuCommand::SaveHwpSumCopy.set_available(menu, calculation_available && preview.is_some_and(|preview| {
        preview.preferred_format() == jueony_editor_native::DocumentFormat::Hwp
            && !preview.has_unsaved_changes()
    }));
    MenuCommand::FillTableIntegers.set_available(menu, preview.is_some_and(|preview| preview.can_fill_table(TableFillKind::Integers)));
    MenuCommand::FillTableCopies.set_available(menu, preview.is_some_and(|preview| preview.can_fill_table(TableFillKind::Copies)));
    let date_available = preview.is_some_and(|preview| preview.can_fill_table(TableFillKind::Dates(TableDateStep::Days(1))));
    for command in [MenuCommand::FillTableDatesDaily, MenuCommand::FillTableDatesWeekly, MenuCommand::FillTableDatesDayInterval,
        MenuCommand::FillTableDatesMonthly, MenuCommand::FillTableDatesYearly] {
        command.set_available(menu, date_available);
    }
    MenuCommand::SplitTableCell.set_available(menu, preview.is_some_and(|preview| preview.can_edit_table_span(true)));
    MenuCommand::TablePagination.set_available(menu, preview.is_some_and(|preview| preview.table_pagination_target().is_some()));
    MenuCommand::TableCellSize.set_available(menu, preview.is_some_and(|preview| preview.table_cell_size_target().is_some()));
    let table_target = preview.and_then(Preview::table_op_target).filter(|_| allows_edit);
    let several_cells = table_target.as_ref().is_some_and(|target| target.block && target.several());
    MenuCommand::EqualTableColumns.set_available(menu, several_cells);
    MenuCommand::EqualTableRows.set_available(menu, several_cells);
    MenuCommand::AutoFillTable.set_available(menu, several_cells);
    for command in [MenuCommand::InsertTableStrips, MenuCommand::DeleteTableStrips, MenuCommand::SplitTableCells, MenuCommand::TallerTableRows,
        MenuCommand::ShorterTableRows, MenuCommand::WiderTableColumns, MenuCommand::NarrowerTableColumns] {
        command.set_available(menu, table_target.is_some());
    }
    for command in [MenuCommand::DeleteTableCells, MenuCommand::TableBlockSum, MenuCommand::TableBlockAverage, MenuCommand::TableBlockProduct] {
        command.set_available(menu, table_target.as_ref().is_some_and(|target| target.block));
    }
    let text_selected = preview.is_some_and(|preview| preview.selected_text_to_add_up().is_some());
    MenuCommand::TextBlockSum.set_available(menu, text_selected);
    MenuCommand::TextBlockAverage.set_available(menu, text_selected);
    let separators_available = allows_edit && preview.is_some_and(|preview| preview.thousands_separator_target().is_some());
    MenuCommand::InsertThousandsSeparators.set_available(menu, separators_available);
    MenuCommand::RemoveThousandsSeparators.set_available(menu, separators_available);
    MenuCommand::JoinTableWithNext.set_available(menu, preview.is_some_and(|preview| preview.next_table_join_target().is_some()));
    MenuCommand::SplitTableAtRow.set_available(menu, preview.is_some_and(|preview| preview.manual_table_row_split_target().is_some()));
    MenuCommand::DeleteTableRow.set_available(menu, preview.is_some_and(|preview| preview.can_delete_table_strip(true)));
    MenuCommand::DeleteTableColumn.set_available(menu, preview.is_some_and(|preview| preview.can_delete_table_strip(false)));
    MenuCommand::EditMergedPrimaryParagraph.set_available(menu, preview.is_some_and(|preview| preview.merged_paragraph_target().is_some()));
    MenuCommand::EditMergedPrimaryFieldText.set_available(menu, preview.is_some_and(|preview| preview.merged_paragraph_target().is_some()));
    crate::cell_menu::refresh(menu, preview, true);
}

struct OwnedMenu(HMENU);

impl Drop for OwnedMenu {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

fn create_menu_bar() -> Result<(OwnedMenu, HMENU)> {
    let menu = OwnedMenu(unsafe { CreateMenu()? });
    let recent = OwnedMenu(unsafe { CreatePopupMenu()? });
    populate_recent_menu(recent.0, &[])?;
    let recent_handle = recent.0;
    let mut recent = Some(recent);
    for (index, (heading, commands)) in MENUS.iter().enumerate() {
        let popup = OwnedMenu(unsafe { CreatePopupMenu()? });
        for (command, title) in *commands {
            unsafe { AppendMenuW(popup.0, MF_STRING, *command as usize, *title)? };
        }
        if index == 0 {
            if let Some(recent) = recent.take() {
                unsafe { AppendMenuW(popup.0, MF_POPUP, recent.0.0 as usize, w!("최근 문서"))? };
                std::mem::forget(recent);
            }
        }
        if index == 1 {
            let alignment = OwnedMenu(unsafe { CreatePopupMenu()? });
            for (command, title) in ALIGNMENT_ITEMS {
                unsafe { AppendMenuW(alignment.0, MF_STRING, *command as usize, *title)? };
            }
            unsafe { AppendMenuW(popup.0, MF_POPUP, alignment.0.0 as usize, w!("문단 정렬"))? };
            std::mem::forget(alignment);
            let fonts = OwnedMenu(unsafe { CreatePopupMenu()? });
            for (command, title) in FONT_ITEMS {
                unsafe { AppendMenuW(fonts.0, MF_STRING | MF_GRAYED, *command as usize, *title)? };
            }
            unsafe { AppendMenuW(popup.0, MF_POPUP | MF_GRAYED, fonts.0.0 as usize, w!("글꼴 선택"))? };
            std::mem::forget(fonts);
            for (title, items) in crate::cell_menu::SUBMENUS {
                let part = OwnedMenu(unsafe { CreatePopupMenu()? });
                for (command, title) in *items {
                    unsafe { AppendMenuW(part.0, MF_STRING, *command as usize, *title)? };
                }
                unsafe { AppendMenuW(popup.0, MF_POPUP, part.0.0 as usize, *title)? };
                std::mem::forget(part);
            }
        }
        unsafe { AppendMenuW(menu.0, MF_POPUP, popup.0.0 as usize, *heading)? };
        std::mem::forget(popup);
    }
    Ok((menu, recent_handle))
}

pub(crate) fn install_document_menu(hwnd: HWND) -> Result<HMENU> {
    let (menu, recent) = create_menu_bar()?;
    // The stored menu is released by release_document_menu when the window is destroyed.
    unsafe { SetPropW(hwnd, DOCUMENT_MENU_PROPERTY, Some(HANDLE(menu.0.0)))? };
    std::mem::forget(menu);
    Ok(recent)
}

pub(crate) fn recent_menu_index(wparam: WPARAM, lparam: LPARAM) -> Option<usize> {
    if lparam.0 != 0 {
        return None;
    }
    wparam.0.checked_sub(RECENT_FIRST).filter(|index| *index < RECENT_COUNT)
}

pub(crate) fn populate_recent_menu(menu: HMENU, paths: &[PathBuf]) -> Result<()> {
    let old_count = unsafe { GetMenuItemCount(Some(menu)) };
    for offset in (0..old_count).rev() {
        unsafe { DeleteMenu(menu, offset as u32, MF_BYPOSITION)? };
    }
    if paths.is_empty() {
        unsafe { AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w!("최근 문서가 없습니다"))? };
    }
    for (offset, path) in paths.iter().take(crate::phrases::recent_shown().min(RECENT_COUNT)).enumerate() {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
        let parent = path.parent().map(|parent| parent.display().to_string()).unwrap_or_default();
        let tail: String = parent.chars().rev().take(48).collect::<Vec<_>>().into_iter().rev().collect();
        let prefix = if tail.len() < parent.len() { "…" } else { "" };
        let label = format!("{name}  ({prefix}{tail})").replace('&', "&&");
        let label: Vec<_> = label.encode_utf16().chain([0]).collect();
        unsafe { AppendMenuW(menu, MF_STRING, RECENT_FIRST + offset, PCWSTR(label.as_ptr()))? };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemID, GetSubMenu};

    /// G012: each top-level menu opens from the keyboard through its own Alt mnemonic, and every
    /// command item shows a name. A shortcut after the tab is never empty. (A shortcut label may
    /// repeat across contexts: F7 is page setup in the body and the whole-column block in a cell.)
    #[test]
    fn g012_top_level_menus_have_distinct_keyboard_mnemonics_and_named_items() {
        let text = |value: PCWSTR| unsafe { value.to_string() }.unwrap();
        let mut letters = HashSet::new();
        for (heading, items) in MENUS {
            let heading = text(*heading);
            let marks: Vec<_> = heading.match_indices('&').collect();
            assert_eq!(marks.len(), 1, "{heading}: one mnemonic");
            let letter = heading[marks[0].0 + 1..].chars().next().unwrap();
            assert!(letter.is_ascii_uppercase(), "{heading}: an ASCII letter follows the mnemonic mark");
            assert!(letters.insert(letter), "{heading}: mnemonic {letter} is already used by another menu");
            for (command, title) in items.iter() {
                let title = text(*title);
                let (name, keys) = title.split_once('\t').unwrap_or((title.as_str(), "x"));
                assert!(!name.trim().is_empty(), "{command:?} shows a name");
                assert!(!keys.trim().is_empty(), "{command:?} advertises an empty shortcut");
            }
        }
        assert_eq!(letters.len(), MENUS.len());
        for (command, title) in ALIGNMENT_ITEMS.iter().chain(FONT_ITEMS) {
            assert!(!text(*title).trim().is_empty(), "{command:?} shows a name");
        }
    }

    /// N047: the Help menu is last and each notice item decodes to its own command.
    #[test]
    fn n047_help_menu_lists_every_notice_view_last() {
        let (heading, items) = MENUS.last().unwrap();
        assert_eq!(unsafe { heading.to_string() }.unwrap(), "도움말(&H)");
        let expected = [
            MenuCommand::HelpPages, MenuCommand::AboutJueony,
            MenuCommand::ShowProductLicense, MenuCommand::ShowThirdPartyNotices, MenuCommand::ShowEngineNotices,
            MenuCommand::ShowSvg2PdfNotices, MenuCommand::ShowRustCrateNotices, MenuCommand::ShowRustLibraryNotices,
        ];
        assert_eq!(items.iter().map(|(command, _)| *command).collect::<Vec<_>>(), expected);
        assert_eq!(expected.len(), crate::license_notices::NoticeView::ALL.len() + 2);
        for command in expected {
            assert_eq!(MenuCommand::from_window_message(WPARAM(command as usize), LPARAM(0)), Some(command));
        }
    }

    /// A021 agent: the provider's empty header and footer creation is
    /// published on the AI menu just before the local creation review, and its
    /// IDs decode to the provider commands.
    #[test]
    fn a021_agent_creation_menu_items_are_installed_beside_the_local_review() {
        let (menu, _recent) = create_menu_bar().unwrap();
        let (group, items) = MENUS.iter().enumerate()
            .find_map(|(group, (_, items))| {
                items.iter().any(|(command, _)| *command == MenuCommand::ModelCreateHeader).then_some((group, *items))
            })
            .expect("a menu lists the provider creation");
        let popup = unsafe { GetSubMenu(menu.0, group as i32) };
        let at = items.iter().position(|(command, _)| *command == MenuCommand::ModelCreateHeader).unwrap();
        let expected = [
            (MenuCommand::ModelCreateHeader, 1865, "OpenAI 빈 머리말 만들기 제안…"),
            (MenuCommand::ModelCreateFooter, 1866, "OpenAI 빈 꼬리말 만들기 제안…"),
            (MenuCommand::AgentCreateHeader, 1669, "빈 머리말 만들기 검토…"),
        ];
        for (offset, (command, id, label)) in expected.into_iter().enumerate() {
            let (listed, text) = items[at + offset];
            assert_eq!(listed, command);
            assert_eq!(unsafe { text.to_string() }.unwrap(), label);
            assert_eq!(unsafe { GetMenuItemID(popup, (at + offset) as i32) }, id);
            assert_eq!(MenuCommand::from_window_message(WPARAM(id as usize), LPARAM(0)), Some(command));
        }
    }

    /// Hangul 2024's 새 문서 (Alt+N, new window), 문서 정보 and 문서마당 have their own ids in
    /// 2510–2519 and advertise Hangul's keys; Ctrl+N stays on the current window's 새 문서.
    #[test]
    fn hangul_file_commands_advertise_hanguls_keys() {
        for (command, id, keys) in [
            (MenuCommand::NewWindow, Some(2510), "Alt+N"),
            (MenuCommand::DocumentInfo, Some(2511), "Ctrl+Q,I"),
            (MenuCommand::DocumentMadang, Some(2512), "Ctrl+Alt+N"),
            (MenuCommand::New, None, "Ctrl+N"),
        ] {
            if let Some(id) = id {
                assert_eq!(command as usize, id, "{command:?}");
            }
            assert_eq!(MenuCommand::from_window_message(WPARAM(command as usize), LPARAM(0)), Some(command));
            assert_eq!(command_shortcut(command).as_deref(), Some(keys), "{command:?}");
        }
    }

    #[test]
    fn win32_menu_ids_match_only_genuine_menu_commands() {
        let (menu, recent) = create_menu_bar().unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(menu.0)) }, MENUS.len() as i32);
        let mut ids = HashSet::new();
        for (group, (_, items)) in MENUS.iter().enumerate() {
            let popup = unsafe { GetSubMenu(menu.0, group as i32) };
            let submenus = match group { 0 => 1, 1 => 2 + crate::cell_menu::SUBMENUS.len(), _ => 0 };
            assert_eq!(unsafe { GetMenuItemCount(Some(popup)) }, (items.len() + submenus) as i32);
            for (index, (command, _)) in items.iter().enumerate() {
                let id = unsafe { GetMenuItemID(popup, index as i32) } as usize;
                assert!(ids.insert(id));
                assert_eq!(MenuCommand::from_window_message(WPARAM(id), LPARAM(0)), Some(*command));
                assert!(MenuCommand::from_window_message(WPARAM(id), LPARAM(1)).is_none());
                assert!(MenuCommand::from_window_message(WPARAM(id | (1 << 16)), LPARAM(0)).is_none());
            }
            if group == 1 {
                let alignment = unsafe { GetSubMenu(popup, items.len() as i32) };
                assert_eq!(unsafe { GetMenuItemCount(Some(alignment)) }, ALIGNMENT_ITEMS.len() as i32);
                for (index, (command, _)) in ALIGNMENT_ITEMS.iter().enumerate() {
                    let id = unsafe { GetMenuItemID(alignment, index as i32) } as usize;
                    assert!(ids.insert(id));
                    assert_eq!(MenuCommand::from_window_message(WPARAM(id), LPARAM(0)), Some(*command));
                }
                let fonts = unsafe { GetSubMenu(popup, items.len() as i32 + 1) };
                assert_eq!(unsafe { GetMenuItemCount(Some(fonts)) }, FONT_ITEMS.len() as i32);
                for (language, (command, _)) in FONT_ITEMS.iter().enumerate() {
                    let id = unsafe { GetMenuItemID(fonts, language as i32) } as usize;
                    assert_eq!(id, 1501 + language);
                    assert!(ids.insert(id));
                    assert_eq!(MenuCommand::from_window_message(WPARAM(id), LPARAM(0)), Some(*command));
                    assert_eq!(command.font_language(), Some(language));
                }
            }
        }
        assert!(!ids.contains(&900));
        for id in [1865, 1866, 1867, 1868] {
            assert!(ids.contains(&id), "A021 creation and A022 deletion menu ID {id} must be installed");
        }
        assert!(MenuCommand::from_window_message(WPARAM(900), LPARAM(0)).is_none());
        for (id, command) in [
            (1016, MenuCommand::Find),
            (1017, MenuCommand::Replace),
            (1070, MenuCommand::CalculateTableCell),
            (1918, MenuCommand::EditStoredTableFormula),
            (1500, MenuCommand::InsertSectionBreak),
            (1575, MenuCommand::CharacterStyle),
            (1582, MenuCommand::ParagraphStyleRename),
            (1852, MenuCommand::ParagraphStyleAlignment),
            (1637, MenuCommand::UserStyleShortcuts),
            (1701, MenuCommand::PreviewStyleGallery),
            (1516, MenuCommand::ResizePicture),
            (1517, MenuCommand::SectionColumnsDialog),
            (1518, MenuCommand::SectionMasterLine),
            (1521, MenuCommand::ParagraphStyleImport),
            (1522, MenuCommand::EditTextBox),
            (1838, MenuCommand::ViewTextBoxParagraphs),
            (1523, MenuCommand::AuditCells),
            (1524, MenuCommand::ParagraphNumbering),
            (1594, MenuCommand::ParagraphOutline),
            (1595, MenuCommand::CreateBasicNumbering),
            (1598, MenuCommand::CloneBasicNumbering),
            (1525, MenuCommand::SectionOddBackground),
            (1526, MenuCommand::SectionEvenBackground),
            (1527, MenuCommand::ExportStartupView),
            (1528, MenuCommand::ImportStartupView),
            (1529, MenuCommand::ParagraphBullet),
            (1592, MenuCommand::CreateBasicBullet),
            (1593, MenuCommand::RemoveEmptySection),
            (1620, MenuCommand::RemoveBodyPage),
            (1621, MenuCommand::CaptureBodyPageText),
            (1622, MenuCommand::PasteBodyPageText),
            (1623, MenuCommand::HideBodyPage),
            (1624, MenuCommand::PasteBodyPageWeight),
            (1625, MenuCommand::CaptureInlinePng),
            (1626, MenuCommand::PasteInlinePng),
            (1627, MenuCommand::CapturePngBodyPage),
            (1628, MenuCommand::AppendPngBodyPage),
            (1612, MenuCommand::ParagraphSolidBackground),
            (1613, MenuCommand::ParagraphSolidBorder),
            (1530, MenuCommand::ExportParagraphStyle),
            (1886, MenuCommand::ExportPortableParagraphStyles),
            (1887, MenuCommand::ImportPortableParagraphStyles),
            (1888, MenuCommand::CheckLocalModelConnection),
            (1889, MenuCommand::ModelEditLocalReadParagraph),
            (1890, MenuCommand::ModelShowReadRangeResult),
            (1906, MenuCommand::ModelUndoReadRangeEdit),
            (1891, MenuCommand::ModelLocalLayoutAudit),
            (1892, MenuCommand::ModelLocalCellRead),
            (1903, MenuCommand::ModelLocalBodyRead),
            (1904, MenuCommand::ModelReopenLocalSummary),
            (1905, MenuCommand::ModelClearLocalSummary),
            (1897, MenuCommand::ModelLocalCombinedLayoutAudit),
            (1893, MenuCommand::ExportParagraphOutlineBinding),
            (1894, MenuCommand::ImportParagraphOutlineBinding),
            (1548, MenuCommand::TablePagination),
            (1549, MenuCommand::AllSectionsPageSetup),
            (1558, MenuCommand::EditBodyMemo),
            (1559, MenuCommand::DeleteBodyMemo),
            (1565, MenuCommand::AddFootnote),
            (1566, MenuCommand::SectionLineNumbers),
            (1567, MenuCommand::FindBodyBookmark),
            (1572, MenuCommand::SectionPageBorderPolicy),
            (1573, MenuCommand::TableCellSize),
            (1596, MenuCommand::EqualTableColumns),
            (1597, MenuCommand::EqualTableRows),
            (1599, MenuCommand::ModelBookmark),
            (1610, MenuCommand::ModelBookmarkRename),
            (1611, MenuCommand::ModelBookmarkDelete),
            (1614, MenuCommand::ModelSplitPrimary),
            (1811, MenuCommand::ModelSimpleCellText),
            (1853, MenuCommand::ModelSimpleCellTextWithExcel),
            (1615, MenuCommand::ModelReplacePrimary),
            (1649, MenuCommand::ModelReplacePrimaryChar),
            (1825, MenuCommand::ModelSubdivideThirds),
            (1827, MenuCommand::ModelSubdivideVerticalThirds),
            (1831, MenuCommand::ModelSubdivideBoundedGrid),
            (1967, MenuCommand::ModelSubdivideChosenGrid),
            (1634, MenuCommand::ModelSubdivideWide),
            (1635, MenuCommand::ModelSubdivideTall),
            (1636, MenuCommand::ModelSubdivideGrid),
            (1656, MenuCommand::ModelRectangleMerge),
            (1661, MenuCommand::ModelRepeatTitles),
            (1662, MenuCommand::ModelNumberingClone),
            (1663, MenuCommand::ModelBodyDraft),
            (1665, MenuCommand::ModelTablePageBreak),
            (1666, MenuCommand::ModelSectionBreak),
            (1690, MenuCommand::ModelSectionColumns),
            (1832, MenuCommand::ModelNestedTopCaption),
            (1835, MenuCommand::ModelNestedBottomCaption),
            (1840, MenuCommand::ModelNestedSideCaption),
            (1961, MenuCommand::ModelCreateNestedTopCaption),
            (1962, MenuCommand::ModelCreateNestedBottomCaption),
            (1963, MenuCommand::ModelDeleteNestedTopCaption),
            (1964, MenuCommand::ModelDeleteNestedBottomCaption),
            (1965, MenuCommand::ReadDeepNestedCell),
            (1966, MenuCommand::ReplaceDeepNestedWord),
            (1968, MenuCommand::ModelNestedCellText),
            (1969, MenuCommand::ModelNestedSpanMerge),
            (1980, MenuCommand::ModelNestedSpanSplit),
            (1937, MenuCommand::CreateNestedBottomCaption),
            (1932, MenuCommand::CreateNestedTopCaption),
            (1933, MenuCommand::DeleteNestedBottomCaption),
            (1692, MenuCommand::ModelTableRowSplit),
            (1667, MenuCommand::ModelSectionMerge),
            (1864, MenuCommand::ModelRemoveEmptySection),
            (1668, MenuCommand::PasteBodyPagePaper),
            (1669, MenuCommand::AgentCreateHeader),
            (1670, MenuCommand::AgentCreateFooter),
            (1865, MenuCommand::ModelCreateHeader),
            (1866, MenuCommand::ModelCreateFooter),
            (1867, MenuCommand::ModelDeleteHeader),
            (1868, MenuCommand::ModelDeleteFooter),
            (1671, MenuCommand::AgentDeleteHeader),
            (1672, MenuCommand::AgentDeleteFooter),
            (1673, MenuCommand::AgentCreateBasicNumbering),
            (1675, MenuCommand::AgentClearParagraphNumbering),
            (1676, MenuCommand::AgentParagraphTabs),
            (1677, MenuCommand::ModelCitationRewrite),
            (1678, MenuCommand::AgentParagraphBackground),
            (1679, MenuCommand::AgentParagraphBorder),
            (1674, MenuCommand::AgentCreateBasicBullet),
            (1798, MenuCommand::ModelJoinTables),
            (1976, MenuCommand::ModelEqualColumns),
            (1977, MenuCommand::ModelColumnWidthMm),
            (1978, MenuCommand::ModelEqualRows),
            (11300, MenuCommand::SaveBlock),
            (11301, MenuCommand::SaveHangul97),
            (11302, MenuCommand::SavePhoneCopy),
            (12040, MenuCommand::SendLetter),
            (12041, MenuCommand::SendBrowser),
            (12042, MenuCommand::SendWebFolder),
            (11303, MenuCommand::ConvertPdf),
            (11304, MenuCommand::ConvertPictures),
            (1801, MenuCommand::ImportDocxCopy),
            (1851, MenuCommand::SavePasswordCopy),
            (1854, MenuCommand::ProtectOriginal),
            (1855, MenuCommand::ResolveInterruptedConversions),
            (1802, MenuCommand::ImportPdfCopy),
            (1803, MenuCommand::ImportPdfOcrCopy),
            (1804, MenuCommand::DeleteOpenAiKey),
            (1805, MenuCommand::DeleteClaudeKey),
            (1806, MenuCommand::DeleteGeminiKey),
            (1807, MenuCommand::DeleteHyperClovaKey),
            (1971, MenuCommand::ImportLegacyModelKeys),
            (1972, MenuCommand::ReopenPreviousTabs),
            (1973, MenuCommand::ViewCellFootnote),
            (1974, MenuCommand::NextCellFootnote),
            (1975, MenuCommand::ViewTextBoxFootnote),
            (2241, MenuCommand::ConnectGeminiGoogleAccount),
            (2242, MenuCommand::DisconnectGeminiGoogleAccount),
            (2243, MenuCommand::ConnectChatGptAccount),
            (2244, MenuCommand::DisconnectChatGptAccount),
            (1818, MenuCommand::AgentCellFill),
            (1817, MenuCommand::AgentCellVerticalAlignment),
            (1816, MenuCommand::ModelCellAlignment),
            (1815, MenuCommand::ModelCellBold),
            (1814, MenuCommand::AgentCellBold),
            (1813, MenuCommand::ModelCellPadding),
            (1812, MenuCommand::ModelRowHeight),
            (1642, MenuCommand::ModelCellWidth),
            (1821, MenuCommand::ModelInsertRepeatedBodyRow),
            (1645, MenuCommand::ModelInsertSimpleRow),
            (1823, MenuCommand::ModelDeleteRepeatedBodyRow),
            (1846, MenuCommand::ModelDeleteVerticalMergeRow),
            (1847, MenuCommand::ModelDeleteEmptyFirstTitleRow),
            (1849, MenuCommand::ModelDeleteEmptyLastTitleRow),
            (1842, MenuCommand::ModelInsertVerticalMergeRow),
            (1848, MenuCommand::ModelInsertFirstRepeatedTitleRow),
            (1850, MenuCommand::ModelInsertLastRepeatedTitleRow),
            (1651, MenuCommand::ModelDeleteEmptyRow),
            (1652, MenuCommand::ModelDeleteEmptyColumn),
            (1646, MenuCommand::ModelInsertSimpleColumn),
            (1700, MenuCommand::ReadSelection),
            (1654, MenuCommand::ModelReadSuggestion),
            (2131, MenuCommand::ModelAgentLoop),
            (2132, MenuCommand::ModelAgentRunRecord),
            (2133, MenuCommand::ModelCharacterStyleDefinition),
            (2141, MenuCommand::ModelStyleImport),
            (2310, MenuCommand::ModelBasicDraftAgent),
            (2311, MenuCommand::ModelReferenceQuestion),
            (2320, MenuCommand::ModelFormAgent),
            (2142, MenuCommand::ModelGalleryImport),
            (2143, MenuCommand::ModelStyleOrder),
            (2144, MenuCommand::ModelStyleShortcut),
            (2145, MenuCommand::ModelStyleShortcutUndo),
            (2134, MenuCommand::ModelAgentRecipe),
            (1797, MenuCommand::ReplaceNestedWord),
            (1826, MenuCommand::ReplaceNestedTopCaption),
            (1843, MenuCommand::DeleteNestedTopCaption),
            (1834, MenuCommand::ReplaceNestedBottomCaption),
            (1839, MenuCommand::ReplaceNestedSideCaption),
            (1650, MenuCommand::ModelPageHide),
            (1639, MenuCommand::ModelLineNumbers),
            (1640, MenuCommand::ModelSolidBackground),
            (1643, MenuCommand::ModelMasterLine),
            (1644, MenuCommand::ModelDeleteMasterLine),
            (1647, MenuCommand::ModelHeaderFooterAlignment),
            (1653, MenuCommand::ModelHeaderFooterBold),
            (1658, MenuCommand::ModelHeaderFooterText),
            (1659, MenuCommand::ModelSectionTabs),
            (1824, MenuCommand::ModelMonthFill),
            (1837, MenuCommand::ModelFormulaFill),
            (1845, MenuCommand::ModelStoredSum),
            (1841, MenuCommand::ModelDateIntervalFill),
            (1660, MenuCommand::ModelLayoutAudit),
            (1641, MenuCommand::ModelStyleRename),
            (1655, MenuCommand::ModelStyleCreate),
            (1664, MenuCommand::ModelBodyParagraphInsert),
            (1648, MenuCommand::ModelNextStyle),
            (1680, MenuCommand::ModelApplyStyle),
            (1681, MenuCommand::ModelBlankTable),
            (1693, MenuCommand::ModelAssignTitles),
            (1691, MenuCommand::ModelSectionPaper),
            (1683, MenuCommand::ModelCreateBasicNumbering),
            (1682, MenuCommand::ModelCreateBasicBullet),
            (1684, MenuCommand::ModelChangeStoredList),
            (1685, MenuCommand::ModelBodyWeight),
            (1686, MenuCommand::ModelBodyParagraphFormat),
            (1657, MenuCommand::ModelParagraphOutline),
            (1702, MenuCommand::ModelBodyCandidates),
            (1703, MenuCommand::WorkspaceNavigationPane),
            (1751, MenuCommand::DeleteTableRow),
            (1910, MenuCommand::DeleteVerticalMergeEmptyRow),
            (1911, MenuCommand::InsertVerticalMergeEmptyRow),
            (1912, MenuCommand::InsertTrailingRepeatedTitleRow),
            (1913, MenuCommand::DeleteTrailingEmptyRepeatedTitleRow),
            (1752, MenuCommand::DeleteTableColumn),
            (1753, MenuCommand::EditMergedPrimaryParagraph),
            (1919, MenuCommand::EditMergedPrimaryFieldText),
            (1754, MenuCommand::ConvertTabularText),
            (1755, MenuCommand::ConvertTableToText),
            (1782, MenuCommand::JoinTableWithNext),
            (1781, MenuCommand::SplitTableAtRow),
            (1780, MenuCommand::SubdivideBodyCell),
            (1574, MenuCommand::SectionMasterPosition),
            (1578, MenuCommand::TableCellPadding),
            (1576, MenuCommand::SectionOddGradient),
            (1577, MenuCommand::SectionEvenGradient),
            (1579, MenuCommand::SectionPageGradient),
            (1580, MenuCommand::DeleteHeader),
            (1581, MenuCommand::DeleteFooter),
            (1820, MenuCommand::TableOuterMargin),
            (1822, MenuCommand::PageNumberPlacement),
            (1583, MenuCommand::TableDefaultPadding),
            (1584, MenuCommand::CenterHeader),
            (1585, MenuCommand::CenterFooter),
            (1586, MenuCommand::WorkspaceChatPane),
            (1587, MenuCommand::BoldFooter),
            (1588, MenuCommand::BoldHeader),
            (1589, MenuCommand::DocumentFocusView),
            (1590, MenuCommand::SectionRangePageSetup),
            (1591, MenuCommand::SectionPngBackground),
            (1694, MenuCommand::ModelSectionPageBorder),
            (1695, MenuCommand::ModelSectionGradient),
            (1696, MenuCommand::ModelSectionPaperRange),
            (1697, MenuCommand::ModelMasterPosition),
            (1741, MenuCommand::CaptureBodyFormat),
            (1742, MenuCommand::ApplyBodyFormat),
        ] {
            assert!(ids.contains(&id), "expected installed menu ID {id}");
            assert_eq!(MenuCommand::from_window_message(WPARAM(id), LPARAM(0)), Some(command));
        }
        assert!(MenuCommand::from_window_message(WPARAM(0), LPARAM(0)).is_none());
        let recent_paths = [PathBuf::from(r"C:\회의 A&B\보고서.hwp"), PathBuf::from(r"D:\초안\보고서.hwpx")];
        populate_recent_menu(recent, &recent_paths).unwrap();
        assert_eq!(unsafe { GetMenuItemCount(Some(recent)) }, 2);
        let first = unsafe { GetMenuItemID(recent, 0) } as usize;
        assert_eq!(recent_menu_index(WPARAM(first), LPARAM(0)), Some(0));
        assert_eq!(recent_menu_index(WPARAM(first), LPARAM(1)), None);
    }
}
