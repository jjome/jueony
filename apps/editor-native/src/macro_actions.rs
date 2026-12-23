//! What a macro script can ask of Hangul's actions: the names `HAction.Run` takes with the Jueony
//! command or key each one is, and the parameter sets `HAction.Execute` takes. An action that opens,
//! saves, prints or sends a file, or starts a program, has no entry here, so a script cannot use one.

use jueony_editor_native::search::SearchOptions;
use jueony_editor_native::{PageLength, PageOrientation, SectionPageSetup};

use super::{Step, parse_key};
use crate::dialog_presets::{self as presets, Values};
use crate::document_menu::MenuCommand as M;
use crate::preview::{CharacterShape, ParagraphShape};

/// Hangul's actions that are Jueony commands.
const COMMANDS: &[(&str, M)] = &[
    // 편집.
    ("Undo", M::Undo), ("Redo", M::Redo), ("Cut", M::Cut), ("Copy", M::Copy), ("Paste", M::Paste), ("PasteSpecial", M::PasteChoice),
    ("SelectAll", M::SelectAllBody), ("Select", M::ExpandBlockSelection), ("Erase", M::DeleteSelection), ("DeleteCtrls", M::RemoveControlCodes),
    ("FindDlg", M::Find), ("ReplaceDlg", M::Replace), ("RepeatFind", M::FindNext), ("Goto", M::GoTo), ("ShapeCopyPaste", M::CaptureBodyFormat),
    ("ConvertCase", M::ConvertCase), ("ConvertFullHalfWidth", M::ConvertWidth), ("ConvertHiraGata", M::ConvertKana),
    ("ConvertJianFan", M::ConvertChinese), ("ConvertToHangul", M::ConvertToHangul), ("InputHanja", M::ConvertHanja),
    ("InputHanjaBusu", M::InputHanjaByRadical), ("InputHanjaMean", M::InputHanjaByMeaning),
    // 글자.
    ("CharShape", M::CharacterShapeDialog), ("CharShapeBold", M::Bold), ("CharShapeItalic", M::Italic), ("CharShapeUnderline", M::Underline),
    ("CharShapeCenterline", M::Strikethrough), ("CharShapeSuperscript", M::BodySuperscript), ("CharShapeSubscript", M::BodySubscript),
    ("CharShapeNormal", M::NormalCharacterShape), ("CharShapeHeightIncrease", M::BodySizeLarger), ("CharShapeHeightDecrease", M::BodySizeSmaller),
    ("CharShapeSpacingIncrease", M::WiderSpacing), ("CharShapeSpacingDecrease", M::NarrowerSpacing),
    ("CharShapeWidthIncrease", M::WiderRatio), ("CharShapeWidthDecrease", M::NarrowerRatio),
    ("CharShapeTextColorBlack", M::TextColourBlack), ("CharShapeTextColorRed", M::TextColourRed), ("CharShapeTextColorBlue", M::TextColourBlue),
    ("CharShapeTextColorViolet", M::TextColourPurple), ("CharShapeTextColorGreen", M::TextColourGreen),
    ("CharShapeTextColorYellow", M::TextColourYellow), ("CharShapeTextColorBluish", M::TextColourCyan), ("CharShapeTextColorWhite", M::TextColourWhite),
    ("MarkPenShape", M::HighlightText), ("MarkPenDelete", M::RemoveHighlight), ("MarkPenNext", M::NextHighlight), ("MarkPenPrev", M::PreviousHighlight),
    // 문단.
    ("ParagraphShape", M::ParagraphShapeDialog), ("ParagraphShapeAlignLeft", M::ParagraphLeft), ("ParagraphShapeAlignCenter", M::ParagraphCenter),
    ("ParagraphShapeAlignRight", M::ParagraphRight), ("ParagraphShapeAlignJustify", M::ParagraphJustify),
    ("ParagraphShapeAlignDistribute", M::ParagraphDistribute), ("ParagraphShapeAlignDivision", M::ParagraphSplit),
    ("ParagraphShapeSingleRow", M::SingleLineInput), ("ParagraphShapeWithNext", M::KeepWithNextParagraph), ("ParagraphShapeProtect", M::ProtectParagraph),
    ("ParagraphShapeIndentAtCaret", M::QuickHangingIndent), ("ParaNumberBullet", M::NumberBulletDialog), ("PutParaNumber", M::ToggleNumbering),
    ("PutBullet", M::ToggleBullet), ("Style", M::ParagraphStyle),
    // 쪽.
    ("BreakPage", M::InsertPageBreak), ("BreakColumn", M::InsertColumnBreak), ("BreakSection", M::InsertSectionBreak),
    ("BreakColDef", M::InsertMultiColumnBreak), ("MultiColumn", M::SectionColumnsDialog), ("PageSetup", M::PageSetup),
    ("PageNumPos", M::PageNumberPlacement), ("PageHiding", M::HideBodyPage), ("HeaderFooter", M::HeaderFooterDialog),
    ("HeaderFooterDelete", M::HeaderFooterDelete), ("HeaderFooterToPrev", M::HeaderFooterPrevious), ("HeaderFooterToNext", M::HeaderFooterNext),
    ("MasterPage", M::MasterPageEdit), ("PageBorder", M::PageBorderDialog), ("NewNumber", M::InsertNewNumber), ("CopyPage", M::CopyPage),
    ("PastePage", M::PastePage), ("DeletePage", M::DeletePage), ("InsertPageNum", M::InsertCurrentPageNumber),
    ("InsertCpNo", M::InsertCurrentPageNumber), ("InsertTpNo", M::InsertPageCount), ("InsertCpTpNo", M::InsertPageNumberOfCount),
    // 입력.
    ("TableCreate", M::InsertTable), ("InsertFootnote", M::AddFootnote), ("InsertEndnote", M::AddEndnote), ("NoteToNext", M::NextNote),
    ("NoteToPrev", M::PreviousNote), ("NoteDelete", M::DeleteNote), ("Comment", M::InsertHiddenComment), ("CommentDelete", M::DeleteHiddenComment),
    ("InsertFieldMemo", M::InsertBodyMemo), ("EditFieldMemo", M::EditBodyMemo), ("DeleteFieldMemo", M::DeleteBodyMemo),
    ("MemoToNext", M::NextBodyMemo), ("MemoToPrev", M::PreviousBodyMemo), ("EquationCreate", M::InsertEquation),
    ("InsertCrossReference", M::InsertCrossReference), ("Bookmark", M::BodyBookmarks), ("InsertHyperlink", M::InsertHyperlink),
    ("InsertChart", M::InsertChart), ("InsertStringDateTime", M::InsertCalendarStampNow),
    ("InsertFieldDateTime", M::InsertCalendarCode), ("InputDateStyle", M::InsertCalendarStamp), ("InputCodeTable", M::InsertSymbol), ("ComposeChars", M::InputHelperOverlap),
    ("InsertFieldTemplate", M::FieldInput), ("MailMergeInsert", M::InsertMailMergeField), ("MakeContents", M::MakeContents),
    ("MarkTitle", M::MarkContentsTitle), ("IndexMark", M::IndexMark), ("MakeIndex", M::IndexMake),
    ("DrawObjCreatorLine", M::ShapeLine), ("DrawObjCreatorRectangle", M::ShapeRectangle), ("DrawObjCreatorEllipse", M::ShapeEllipse),
    ("DrawObjCreatorArc", M::ShapeArc), ("DrawObjCreatorPolygon", M::ShapePolygon), ("DrawObjCreatorCurve", M::ShapeCurve),
    ("DrawObjCreatorTextBox", M::ShapeTextBox), ("DrawObjCreatorFreeDrawing", M::ShapeFreeLine),
    // 표.
    ("TableInsertUpperRow", M::InsertRowAbove), ("TableInsertLowerRow", M::InsertRowBelow), ("TableInsertLeftColumn", M::InsertColumnLeft),
    ("TableInsertRightColumn", M::InsertColumnRight), ("TableInsertRowColumn", M::InsertTableStrips), ("TableDeleteRow", M::DeleteTableRow),
    ("TableDeleteColumn", M::DeleteTableColumn), ("TableDeleteRowColumn", M::DeleteTableStrips), ("TableDeleteCell", M::DeleteTableCells),
    ("TableMergeCell", M::MergeTableCells), ("TableSplitCell", M::SplitTableCells), ("TableDistributeCellHeight", M::EqualTableRows),
    ("TableDistributeCellWidth", M::EqualTableColumns), ("TableCellBlock", M::ToggleCellBlock), ("TableCellBlockCol", M::SelectBlockColumns),
    ("TableCellBlockRow", M::SelectBlockRows), ("TablePropertyDialog", M::TableProperties), ("TableSplitTable", M::SplitTableAtRow),
    ("TableMergeTable", M::JoinTableWithNext), ("TableSwap", M::TableFlip), ("TableFormula", M::TableFormula), ("TableAutoFill", M::AutoFillTable),
    ("TableAutoFillDlg", M::AutoFillContents), ("TableDrawPen", M::DrawTable), ("TableEraser", M::EraseTable),
    ("TableStringToTable", M::ConvertTabularText), ("TableTableToString", M::ConvertTableToText),
    ("TableInsertComma", M::InsertThousandsSeparators), ("TableDeleteComma", M::RemoveThousandsSeparators),
    ("TableCellBorderAll", M::CellBorderAll), ("TableCellBorderOutside", M::CellBorderOutside), ("TableCellBorderInside", M::CellBorderInside),
    ("TableCellBorderInsideHorz", M::CellBorderInsideHorizontal), ("TableCellBorderInsideVert", M::CellBorderInsideVertical),
    ("TableCellBorderTop", M::CellBorderTop), ("TableCellBorderBottom", M::CellBorderBottom), ("TableCellBorderLeft", M::CellBorderLeft),
    ("TableCellBorderRight", M::CellBorderRight), ("TableCellBorderNo", M::CellBorderNone), ("TableCellBorderDiagonalDown", M::CellDiagonalDown),
    ("TableCellBorderDiagonalUp", M::CellDiagonalUp), ("TableCellShadeInc", M::CellShadeMore), ("TableCellShadeDec", M::CellShadeLess),
    ("TableCellAlignLeftTop", M::CellAlignTopLeft), ("TableCellAlignCenterTop", M::CellAlignTopCentre), ("TableCellAlignRightTop", M::CellAlignTopRight),
    ("TableCellAlignLeftCenter", M::CellAlignMiddleLeft), ("TableCellAlignCenterCenter", M::CellAlignMiddleCentre),
    ("TableCellAlignRightCenter", M::CellAlignMiddleRight), ("TableCellAlignLeftBottom", M::CellAlignBottomLeft),
    ("TableCellAlignCenterBottom", M::CellAlignBottomCentre), ("TableCellAlignRightBottom", M::CellAlignBottomRight),
    ("TableVAlignTop", M::CellVerticalTop), ("TableVAlignCenter", M::CellVerticalMiddle), ("TableVAlignBottom", M::CellVerticalBottom),
    // 개체.
    ("ShapeObjDialog", M::ObjectProperties), ("ShapeObjBringToFront", M::ObjectToFront), ("ShapeObjSendToBack", M::ObjectToBack),
    ("ShapeObjBringForward", M::ObjectForward), ("ShapeObjSendBack", M::ObjectBackward), ("ShapeObjBringInFrontOfText", M::ObjectWrapFront),
    ("ShapeObjCtrlSendBehindText", M::ObjectWrapBehind), ("ShapeObjWrapSquare", M::ObjectWrapSquare), ("ShapeObjWrapTopAndBottom", M::ObjectWrapTopBottom),
    ("ShapeObjAlignTop", M::ObjectAlignTop), ("ShapeObjAlignMiddle", M::ObjectAlignMiddle), ("ShapeObjAlignBottom", M::ObjectAlignBottom),
    ("ShapeObjAlignLeft", M::ObjectAlignLeft), ("ShapeObjAlignCenter", M::ObjectAlignCenter), ("ShapeObjAlignRight", M::ObjectAlignRight),
    ("ShapeObjAlignWidth", M::ObjectSameWidth), ("ShapeObjAlignHeight", M::ObjectSameHeight), ("ShapeObjAlignSize", M::ObjectSameSize),
    ("ShapeObjAlignHorzSpacing", M::ObjectSpreadAcross), ("ShapeObjAlignVertSpacing", M::ObjectSpreadDown),
    ("ShapeObjHorzFlip", M::ObjectFlipHorizontal), ("ShapeObjVertFlip", M::ObjectFlipVertical), ("ShapeObjRightAngleRotater", M::ObjectRotateRight),
    ("ShapeObjRightAngleRotaterAnticlockwise", M::ObjectRotateLeft), ("ShapeObjGroup", M::GroupObjects), ("ShapeObjUngroup", M::UngroupObjects),
    ("ShapeObjNextObject", M::NextObject), ("ShapeObjPrevObject", M::PreviousObject), ("ShapeObjLock", M::ProtectObject),
    ("ShapeObjUnlockAll", M::ReleaseProtectedObjects), ("ShapeObjAttachTextBox", M::ShapeAddText), ("ShapeObjDetachTextBox", M::RemoveTextBox),
    ("ShapeObjAttachCaption", M::CaptionBottom), ("ShapeObjDetachCaption", M::CaptionNone), ("ShapeObjInsertCaptionNum", M::CaptionNumber),
    // 검토와 보기.
    ("TrackChangeApply", M::AcceptChangeAtCaret), ("TrackChangeCancel", M::RejectChangeAtCaret), ("TrackChangeApplyAll", M::AcceptTrackedChanges),
    ("TrackChangeCancelAll", M::RejectTrackedChanges), ("TrackChangeNext", M::NextTrackedChange), ("TrackChangePrev", M::PreviousTrackedChange),
    ("TrackChangeApplyNext", M::AcceptChangeNext), ("TrackChangeApplyPrev", M::AcceptChangePrevious), ("TrackChangeCancelNext", M::RejectChangeNext),
    ("TrackChangeCancelPrev", M::RejectChangePrevious), ("ViewZoomFitPage", M::FitPage), ("ViewZoomFitWidth", M::FitWidth),
    ("ViewZoomNormal", M::ActualSize), ("MoveScrollUp", M::ScrollLineUp), ("MoveScrollDown", M::ScrollLineDown), ("RecalcPageCount", M::RecalcPageCount), ("SplitAll", M::SplitBoth), ("SplitHorz", M::SplitHorizontal), ("SplitVert", M::SplitVertical),
    ("NoSplit", M::SplitNone),
];

/// Hangul's actions that are a key in Jueony too.
const KEYS: &[(&str, &str)] = &[
    ("MoveLeft", "Left"), ("MoveRight", "Right"), ("MoveUp", "Up"), ("MoveLineUp", "Up"), ("MoveDown", "Down"), ("MoveLineDown", "Down"),
    ("MoveNextChar", "Right"), ("MovePrevChar", "Left"), ("MoveLineBegin", "Home"), ("MoveLineEnd", "End"), ("MovePageUp", "PageUp"),
    ("MovePageDown", "PageDown"), ("MovePrevWord", "Ctrl+Left"), ("MoveNextWord", "Ctrl+Right"), ("MoveParaBegin", "Alt+Home"),
    ("MoveParaEnd", "Alt+End"), ("MovePrevParaBegin", "Ctrl+Up"), ("MoveNextParaBegin", "Ctrl+Down"), ("MoveDocBegin", "Ctrl+PageUp"),
    ("MoveTopLevelBegin", "Ctrl+PageUp"), ("MoveDocEnd", "Ctrl+PageDown"), ("MoveTopLevelEnd", "Ctrl+PageDown"),
    ("MoveViewBegin", "Ctrl+Home"), ("MoveViewEnd", "Ctrl+End"), ("MoveSelLeft", "Shift+Left"), ("MoveSelRight", "Shift+Right"),
    ("MoveSelUp", "Shift+Up"), ("MoveSelDown", "Shift+Down"), ("MoveSelLineUp", "Shift+Up"), ("MoveSelLineDown", "Shift+Down"),
    ("MoveSelNextChar", "Shift+Right"), ("MoveSelPrevChar", "Shift+Left"), ("MoveSelLineBegin", "Shift+Home"), ("MoveSelLineEnd", "Shift+End"),
    ("MoveSelPageUp", "Shift+PageUp"), ("MoveSelPageDown", "Shift+PageDown"), ("MoveSelPrevWord", "Ctrl+Shift+Left"),
    ("MoveSelNextWord", "Ctrl+Shift+Right"), ("MoveSelDocBegin", "Ctrl+Shift+PageUp"), ("MoveSelTopLevelBegin", "Ctrl+Shift+PageUp"),
    ("MoveSelDocEnd", "Ctrl+Shift+PageDown"), ("MoveSelTopLevelEnd", "Ctrl+Shift+PageDown"), ("TableRightCell", "Tab"), ("TableLeftCell", "Shift+Tab"),
    ("SelectColumn", "F4"), ("BreakPara", "Enter"), ("BreakLine", "Shift+Enter"), ("Delete", "Delete"), ("DeleteBack", "BackSpace"),
    ("DeleteWord", "Ctrl+T"), ("DeleteWordBack", "Ctrl+BackSpace"), ("DeleteLine", "Ctrl+Y"), ("DeleteLineEnd", "Alt+Y"), ("InsertTab", "Tab"),
    ("InsertSpace", "Space"), ("Cancel", "Esc"), ("Close", "Shift+Esc"), ("CloseEx", "Shift+Esc"),
    ("ParagraphShapeIncreaseLineSpacing", "Alt+Shift+Z"), ("ParagraphShapeDecreaseLineSpacing", "Alt+Shift+A"),
    ("PutOutlineNumber", "Ctrl+Insert"), ("ParaNumberBulletLevelDown", "Ctrl+NumPlus"), ("ParaNumberBulletLevelUp", "Ctrl+NumMinus"),
    ("PutNewParaNumber", "Alt+Shift+Insert"), ("StyleShortcut1", "Ctrl+1"), ("StyleShortcut2", "Ctrl+2"), ("StyleShortcut3", "Ctrl+3"),
    ("StyleShortcut4", "Ctrl+4"), ("StyleShortcut5", "Ctrl+5"), ("StyleShortcut6", "Ctrl+6"), ("StyleShortcut7", "Ctrl+7"),
    ("StyleShortcut8", "Ctrl+8"), ("StyleShortcut9", "Ctrl+9"), ("StyleShortcut10", "Ctrl+0"),
];

/// What `HAction.Run(name)` does, for the actions of Hangul that Jueony has an equal for.
pub(super) fn action(name: &str) -> Option<Step> {
    if let Some((_, command)) = COMMANDS.iter().find(|(known, _)| *known == name) {
        return Some(Step::Command(*command));
    }
    let (_, key) = KEYS.iter().find(|(known, _)| *known == name)?;
    parse_key(key).map(Step::Key)
}

/// The languages of 글자 모양's seven slots, as the items' names end.
const LANGUAGES: [&str; 7] = ["Hangul", "Latin", "Hanja", "Japanese", "Other", "Symbol", "User"];

/// The parameter sets a script can fill in, with the items that change something and those only
/// taken because Hangul records them.
const SETS: &[(&str, &[&str], &[&str])] = &[
    ("HInsertText", &["Text"], &[]),
    ("HCharShape", &[
        "Height", "Bold", "Italic", "UnderlineType", "UnderlineShape", "UnderlineColor", "StrikeOutType", "StrikeOutShape", "StrikeOutColor",
        "SuperScript", "SubScript", "TextColor", "ShadeColor", "OutLineType", "ShadowType", "ShadowColor", "ShadowOffsetX", "ShadowOffsetY",
        "DiacSymMark", "UseKerning", "Emboss", "Engrave",
    ], &["SmallCaps", "UseFontSpace"]),
    ("HParaShape", &[
        "AlignType", "LeftMargin", "RightMargin", "Indentation", "PrevSpacing", "NextSpacing", "LineSpacingType", "LineSpacing", "BreakLatinWord",
        "BreakNonLatinWord", "Condense", "SnapToGrid", "WidowOrphan", "KeepWithNext", "KeepLinesTogether", "PagebreakBefore", "TextAlignment",
        "FontLineHeight", "AutoSpaceEAsianEng", "AutoSpaceEAsianNum", "LineWrap",
    ], &["Checked", "SuppressLineNum", "TailType"]),
    ("HFindReplace", &[
        "FindString", "ReplaceString", "Direction", "MatchCase", "WholeWordOnly", "SeveralWords", "UseWildCards", "FindJaso", "HanjaFromHangul",
        "AutoSpell",
    ], &["AllWordForms", "IgnoreMessage", "IgnoreFindString", "IgnoreReplaceString", "FindType", "ReplaceMode", "FindStyle", "ReplaceStyle", "FindRegExp"]),
    ("HTableCreation", &[
        "Rows", "Cols", "WidthType", "HeightType", "WidthValue", "HeightValue", "TableProperties.TreatAsChar", "TableProperties.Width",
    ], &["TableProperties.Height"]),
    ("HSecDef", &[
        "PageDef.PaperWidth", "PageDef.PaperHeight", "PageDef.Landscape", "PageDef.LeftMargin", "PageDef.RightMargin", "PageDef.TopMargin",
        "PageDef.BottomMargin", "PageDef.HeaderLen", "PageDef.FooterLen", "PageDef.GutterLen",
    ], &["PageDef.GutterType", "ApplyClass", "ApplyTo"]),
];

/// The actions `HAction.Execute` runs with a parameter set, and which one.
const ACTION_SETS: [(&str, &str); 10] = [
    ("InsertText", "HInsertText"), ("CharShape", "HCharShape"), ("ParagraphShape", "HParaShape"), ("AllReplace", "HFindReplace"),
    ("ExecReplace", "HFindReplace"), ("RepeatFind", "HFindReplace"), ("ForwardFind", "HFindReplace"), ("BackwardFind", "HFindReplace"),
    ("TableCreate", "HTableCreation"), ("PageSetup", "HSecDef"),
];

/// The parameter set `action` is executed with.
pub(super) fn set_of(action: &str) -> Option<&'static str> {
    ACTION_SETS.iter().find(|(known, _)| *known == action).map(|(_, set)| *set)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Member {
    /// A parameter set, a part of one, or something that can be called on it.
    Object,
    /// An item, which has a value.
    Item,
}

/// What `HParameterSet. …` names.
pub(super) fn member(path: &str) -> Option<Member> {
    let rest = path.strip_prefix("HParameterSet.")?;
    let (set, item) = rest.split_once('.').unwrap_or((rest, ""));
    let (_, used, taken) = SETS.iter().find(|(known, ..)| *known == set)?;
    if matches!(item, "" | "HSet" | "HSet.SetItem") {
        return Some(Member::Object);
    }
    // The widths and heights of single columns and rows are taken and not used.
    if set == "HTableCreation" && matches!(item, "CreateItemArray" | "ColWidth.SetItem" | "RowHeight.SetItem") {
        return Some(Member::Object);
    }
    let spoken = set == "HCharShape" && ["FaceName", "FontType", "Size", "Ratio", "Spacing", "Offset"].iter()
        .any(|kind| item.strip_prefix(kind).is_some_and(|language| LANGUAGES.contains(&language)));
    let mut items = used.iter().chain(taken.iter());
    if spoken || items.clone().any(|known| *known == item) {
        return Some(Member::Item);
    }
    items.any(|known| known.strip_prefix(item).is_some_and(|rest| rest.starts_with('.'))).then_some(Member::Object)
}

/// Looking for a text, or putting another in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Search {
    pub(crate) find: String,
    /// The text to put there, and whether everywhere at once; none only looks.
    pub(crate) replace: Option<(String, bool)>,
    pub(crate) backward: bool,
    pub(crate) options: SearchOptions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NewTable {
    pub(crate) rows: u16,
    pub(crate) columns: u16,
    /// In HWPUNIT; none fits the column.
    pub(crate) width: Option<u32>,
    pub(crate) height: Option<u32>,
    pub(crate) treat_as_char: bool,
}

fn number(items: &Values, key: &str) -> Option<i64> {
    presets::parsed::<f64>(items, key).filter(|number| number.is_finite()).map(|number| number.round() as i64)
}

fn flag(items: &Values, key: &str) -> Option<bool> {
    number(items, key).map(|number| number != 0)
}

/// What executing `action` with the `items` a script gave its parameter set does.
pub(super) fn execute(action: &str, items: Values) -> Result<Step, String> {
    Ok(match action {
        "CharShape" => Step::CharacterShape(items),
        "ParagraphShape" => {
            if number(&items, "LineSpacingType").is_some_and(|kind| kind != 0) {
                return Err("줄 간격은 글자에 따라(%)만 지원합니다.".to_owned());
            }
            Step::ParagraphShape(items)
        }
        "PageSetup" => Step::PageSetup(items),
        "TableCreate" => {
            let count = |key: &str| number(&items, key).and_then(|count| u16::try_from(count).ok()).filter(|count| *count > 0);
            let (Some(rows), Some(columns)) = (count("Rows"), count("Cols")) else {
                return Err("표의 줄 수(Rows)와 칸 수(Cols)를 정하세요.".to_owned());
            };
            let length = |key: &str| number(&items, key).and_then(|length| u32::try_from(length).ok()).filter(|length| *length > 0);
            // 2 is 임의 값 for the width, 1 for the height; otherwise the table fits its column and text.
            let width = if number(&items, "WidthType") == Some(2) { length("WidthValue").or_else(|| length("TableProperties.Width")) } else { None };
            let height = if number(&items, "HeightType") == Some(1) { length("HeightValue") } else { None };
            Step::Table(NewTable { rows, columns, width, height, treat_as_char: flag(&items, "TableProperties.TreatAsChar").unwrap_or(false) })
        }
        "AllReplace" | "ExecReplace" | "RepeatFind" | "ForwardFind" | "BackwardFind" => {
            let text = |key: &str| presets::value(&items, key).unwrap_or_default().to_owned();
            let find = text("FindString");
            if find.is_empty() {
                return Err("찾을 내용(FindString)을 정하세요.".to_owned());
            }
            let on = |key: &str| flag(&items, key).unwrap_or(false);
            Step::Search(Search {
                find,
                replace: action.ends_with("Replace").then(|| (text("ReplaceString"), action == "AllReplace")),
                backward: action == "BackwardFind" || (action != "ForwardFind" && number(&items, "Direction") == Some(1)),
                options: SearchOptions {
                    match_case: on("MatchCase"), whole_word: on("WholeWordOnly"), multiple_words: on("SeveralWords"), wildcards: on("UseWildCards"),
                    ignore_spaces: false, hanja_by_reading: on("HanjaFromHangul"), by_jamo: on("FindJaso"), correct_particles: on("AutoSpell"),
                    expression: false,
                },
            })
        }
        _ => return Err(format!("지원하지 않는 액션입니다: {action}")),
    })
}

/// Puts `value` in place of what `values` has for `key`.
fn change(values: &mut Values, key: &str, value: impl ToString) {
    match values.iter_mut().find(|(known, _)| known == key) {
        Some((_, kept)) => *kept = value.to_string(),
        None => presets::put(values, key, value),
    }
}

/// Hangul's colour number (red in the lowest byte) as a saved set writes it; none for no colour.
fn colour(value: i64) -> Option<String> {
    let value = u32::try_from(value).ok().filter(|value| *value <= 0x00FF_FFFF)?;
    Some(format!("{:02X}{:02X}{:02X}", value & 0xFF, (value >> 8) & 0xFF, (value >> 16) & 0xFF))
}

/// `now` with the items a script gave 글자 모양. A value the dialog would refuse changes nothing.
pub(crate) fn character_shape(items: &Values, now: &CharacterShape, fonts: &[Vec<(u16, String)>]) -> CharacterShape {
    use crate::character_shape_dialog::{preset_shape, preset_values};
    let mut values = preset_values(now, fonts);
    if let Some(height) = number(items, "Height") {
        change(&mut values, "size", height);
    }
    for (item, key) in [
        ("Bold", "bold"), ("Italic", "italic"), ("UnderlineType", "underline"), ("StrikeOutType", "strike"), ("UseKerning", "kerning"),
        ("Emboss", "emboss"), ("Engrave", "engrave"),
    ] {
        if let Some(on) = flag(items, item) {
            change(&mut values, key, on);
        }
    }
    // Hangul 2024: UnderlineType 1 is 아래쪽 and 3 is 위쪽.
    if let Some(kind) = number(items, "UnderlineType") {
        change(&mut values, "underline_top", kind == 3);
    }
    for (item, key) in [
        ("UnderlineShape", "underline_shape"), ("StrikeOutShape", "strike_shape"), ("OutLineType", "outline"), ("ShadowType", "shadow"),
        ("ShadowOffsetX", "shadow_x"), ("ShadowOffsetY", "shadow_y"), ("DiacSymMark", "emphasis"),
    ] {
        if let Some(step) = number(items, item) {
            change(&mut values, key, step);
        }
    }
    for (item, key) in [
        ("TextColor", "color"), ("UnderlineColor", "underline_color"), ("StrikeOutColor", "strike_color"), ("ShadowColor", "shadow_color"), ("ShadeColor", "shade"),
    ] {
        // No 음영 색 is kept as white.
        let chosen = number(items, item).and_then(|value| colour(value).or_else(|| (key == "shade").then(|| "FFFFFF".to_owned())));
        if let Some(chosen) = chosen {
            change(&mut values, key, chosen);
        }
    }
    match (flag(items, "SuperScript"), flag(items, "SubScript")) {
        (Some(true), _) => change(&mut values, "script", 1),
        (_, Some(true)) => change(&mut values, "script", 2),
        (None, None) => {}
        _ => change(&mut values, "script", 0),
    }
    for (kind, key) in [("Ratio", "ratios"), ("Spacing", "spacings"), ("Size", "relative_sizes"), ("Offset", "offsets")] {
        let mut list: Vec<String> = presets::value(&values, key).unwrap_or_default().split(',').map(str::to_owned).collect();
        for (slot, language) in LANGUAGES.iter().enumerate() {
            if let (Some(value), Some(kept)) = (number(items, &format!("{kind}{language}")), list.get_mut(slot)) {
                *kept = value.to_string();
            }
        }
        change(&mut values, key, list.join(","));
    }
    for (slot, name) in face_names(items).into_iter().enumerate() {
        if let Some(name) = name {
            change(&mut values, &format!("font.{slot}"), name);
        }
    }
    preset_shape(&values, now, fonts)
}

/// The font a script gave each language.
pub(crate) fn face_names(items: &Values) -> [Option<&str>; 7] {
    LANGUAGES.map(|language| presets::value(items, &format!("FaceName{language}")).filter(|name| !name.is_empty()))
}

/// `now` with the items a script gave 문단 모양.
pub(crate) fn paragraph_shape(items: &Values, now: &ParagraphShape) -> ParagraphShape {
    use crate::paragraph_shape_dialog::{preset_shape, preset_values};
    let mut values = preset_values(now);
    // Hangul counts 양쪽, 왼쪽, 오른쪽, 가운데, 배분, 나눔; a saved set has 가운데 before 오른쪽.
    let place = number(items, "AlignType").and_then(|kind| [0, 1, 3, 2, 4, 5].get(usize::try_from(kind).ok()?).copied());
    if let Some(place) = place {
        change(&mut values, "alignment", place);
    }
    for (item, key) in [
        ("LeftMargin", "margin_left"), ("RightMargin", "margin_right"), ("Indentation", "indent"), ("PrevSpacing", "spacing_before"),
        ("NextSpacing", "spacing_after"), ("LineSpacing", "line_spacing"), ("BreakLatinWord", "english"), ("TextAlignment", "vertical_align"),
    ] {
        if let Some(value) = number(items, item) {
            change(&mut values, key, value);
        }
    }
    if let Some(less) = number(items, "Condense") {
        change(&mut values, "minimum_space", 100_i64.saturating_sub(less));
    }
    if let Some(by_letter) = flag(items, "BreakNonLatinWord") {
        change(&mut values, "korean_by_word", !by_letter);
    }
    for (item, key) in [
        ("SnapToGrid", "grid"), ("WidowOrphan", "widow_orphan"), ("KeepWithNext", "keep_with_next"), ("KeepLinesTogether", "keep_lines"),
        ("PagebreakBefore", "page_break_before"), ("LineWrap", "single_line"), ("AutoSpaceEAsianEng", "auto_space_korean_english"),
        ("AutoSpaceEAsianNum", "auto_space_korean_number"), ("FontLineHeight", "font_line_height"),
    ] {
        if let Some(on) = flag(items, item) {
            change(&mut values, key, on);
        }
    }
    preset_shape(&values, now)
}

/// `now` with the items a script gave 편집 용지, whose lengths are in HWPUNIT.
pub(crate) fn page_setup(items: &Values, now: SectionPageSetup) -> SectionPageSetup {
    let length = |key: &str, now: PageLength| {
        number(items, &format!("PageDef.{key}")).and_then(|length| u32::try_from(length).ok()).map_or(now, PageLength)
    };
    let mut setup = now;
    setup.paper_width = length("PaperWidth", now.paper_width);
    setup.paper_height = length("PaperHeight", now.paper_height);
    setup.margins.left = length("LeftMargin", now.margins.left);
    setup.margins.right = length("RightMargin", now.margins.right);
    setup.margins.top = length("TopMargin", now.margins.top);
    setup.margins.bottom = length("BottomMargin", now.margins.bottom);
    setup.margins.header = length("HeaderLen", now.margins.header);
    setup.margins.footer = length("FooterLen", now.margins.footer);
    setup.margins.gutter = length("GutterLen", now.margins.gutter);
    if let Some(landscape) = flag(items, "PageDef.Landscape") {
        setup.orientation = if landscape { PageOrientation::Landscape } else { PageOrientation::Portrait };
    }
    setup
}

/// The number Hangul's `function("name")` gives, for the names its recorded macros use; none for a
/// function or a name that is not known.
pub(super) fn constant(function: &str, name: &str) -> Option<usize> {
    const STROKES: &[&str] = &["Solid", "Dash", "Dot", "DashDot", "DashDotDot", "LongDash", "Circle", "DoubleSlim", "SlimThick", "ThickSlim", "SlimThickSlim"];
    let names: &[&str] = match function {
        "HwpUnderlineType" => &["None", "Bottom", "Center", "Top"],
        "HwpUnderlineShape" | "HwpStrikeOutShape" => STROKES,
        "HwpStrikeOutType" => &["None", "Continuous"],
        "HwpOutlineType" => &["None", "Solid", "Dot", "Thick", "Dash", "DashDot", "DashDotDot"],
        "HwpShadowType" => &["None", "Drop", "Cont"],
        "HAlign" => &["Justify", "Left", "Right", "Center", "Distributive", "DistributiveSpace"],
        "TextAlign" => &["Font", "Top", "Center", "Bottom"],
        "FindDir" => &["Forward", "Backward", "AllDoc"],
        "FontType" => &["DontCare", "TTF", "HFT"],
        "LineSpacingMethod" => &["Percent", "Fixed", "BetweenLines", "AtLeast"],
        "BreakWordLatin" => &["KeepWord", "Hyphenation", "BreakWord"],
        _ => return None,
    };
    names.iter().position(|known| *known == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{LPARAM, WPARAM};

    fn items(list: &[(&str, &str)]) -> Values {
        list.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect()
    }

    #[test]
    fn every_action_runs_a_command_or_a_key() {
        for (place, (name, command)) in COMMANDS.iter().enumerate() {
            assert!(M::from_window_message(WPARAM(*command as usize), LPARAM(0)).is_some(), "{name} posts no command");
            assert!(COMMANDS[..place].iter().all(|(other, _)| other != name) && KEYS.iter().all(|(other, _)| other != name), "{name} twice");
        }
        for (name, key) in KEYS {
            assert!(parse_key(key).is_some(), "{name}: {key}");
        }
        // Nothing that reaches files, printers, programs or the network.
        for name in ["FileOpen", "FileSave", "FileSaveAs", "FileQuit", "Print", "PrintToImage", "InsertFile", "HwpWeb", "ScriptMacro"] {
            assert_eq!(action(name), None, "{name}");
        }
    }

    #[test]
    fn parameter_sets_know_their_items() {
        assert_eq!(member("HParameterSet.HCharShape"), Some(Member::Object));
        assert_eq!(member("HParameterSet.HCharShape.FaceNameHangul"), Some(Member::Item));
        assert_eq!(member("HParameterSet.HSecDef.PageDef"), Some(Member::Object));
        assert_eq!(member("HParameterSet.HSecDef.PageDef.LeftMargin"), Some(Member::Item));
        assert_eq!((member("HParameterSet.HFileOpenSave.filename"), member("HParameterSet.HCharShape.Nothing"), member("HAction")), (None, None, None));
    }

    #[test]
    fn executed_sets_become_steps() {
        assert_eq!(execute("TableCreate", items(&[("Rows", "3"), ("Cols", "2"), ("WidthType", "2"), ("WidthValue", "20000")])),
            Ok(Step::Table(NewTable { rows: 3, columns: 2, width: Some(20_000), height: None, treat_as_char: false })));
        assert!(execute("TableCreate", items(&[("Rows", "3")])).is_err() && execute("AllReplace", Values::new()).is_err());
        assert!(execute("ParagraphShape", items(&[("LineSpacingType", "1")])).is_err());
        let Ok(Step::Search(search)) = execute("AllReplace", items(&[("FindString", "가"), ("ReplaceString", "나"), ("MatchCase", "1")])) else { panic!() };
        assert_eq!((search.find.as_str(), search.replace, search.backward), ("가", Some(("나".to_owned(), true)), false));
        assert!(search.options.match_case && !search.options.wildcards);
        assert_eq!(colour(0x0000FF).as_deref(), Some("FF0000"));
        assert_eq!((colour(0xFFFF_FFFF), constant("HAlign", "Center"), constant("HAlign", "Middle")), (None, Some(3), None));
    }

    #[test]
    fn page_items_change_only_what_the_script_set() {
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let now = editor.section_page_setup(blank, 0).unwrap();
        let setup = page_setup(&items(&[("PageDef.LeftMargin", "5668"), ("PageDef.Landscape", "1")]), now);
        assert_eq!((setup.margins.left, setup.orientation), (PageLength(5668), PageOrientation::Landscape));
        assert_eq!((setup.paper_width, setup.margins.right), (now.paper_width, now.margins.right));
    }
}
