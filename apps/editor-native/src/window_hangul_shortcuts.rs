//! 한글 기본 글자판에서 빠져 있던 단축키 (N021).
//!
//! 새 단축키는 기존 메뉴 명령으로만 이어진다. 대상·보호·조합 검사는 그 명령이 맡는다.
//! 영역별 동작은 `shortcut_matrix.rs`의 표와 같다.

use super::*;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_F1, VK_F2, VK_F4, VK_F6, VK_F7, VK_F8, VK_F9, VK_F10, VK_F12, VK_G, VK_I, VK_INSERT, VK_J, VK_K, VK_L, VK_LCONTROL, VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU,
};
use windows::Win32::UI::WindowsAndMessaging::{WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP};
use jueony_editor_native::{DocumentId, StoryPosition, TextChange};
use jueony_editor_native::floating_picture_editing::FloatingPictureEdit;

const CHORD_MS: u32 = 500;
const LEAD_N: u16 = VK_N.0;
const LEAD_K: u16 = VK_K.0;
const LEAD_G: u16 = VK_G.0;
/// Ctrl+M: 글자 색 (Ctrl+M,R 빨강 …).
const LEAD_M: u16 = VK_M.0;
const LEAD_Q: u16 = windows::Win32::UI::Input::KeyboardAndMouse::VK_Q.0;
/// Ctrl+W: Hangul's 창 lead (Ctrl+W,M 모두 아이콘으로). Alone it keeps Jueony's 탭 닫기, run when
/// no second key follows within the chord time.
const LEAD_W: u16 = windows::Win32::UI::Input::KeyboardAndMouse::VK_W.0;
pub(super) const CLOSE_TAB_CHORD_TIMER: usize = 0x4A57_2610;

/// 한 번에 누르는 한글 단축키가 가리키는 동작.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum HangulAlias {
    /// 기존 메뉴 명령을 그대로 실행한다.
    Menu(MenuCommand),
    /// 선택이 없으면 모양을 복사하고, 있으면 적용 확인을 연다.
    FormatCopy,
    /// 행·열 추가 메뉴를 연다.
    InsertStrip,
    /// 행·열 삭제 메뉴를 연다.
    DeleteStrip,
    /// 셀 블록을 병합한다.
    BlockMerge,
    /// 선택한 병합 셀이나 한 칸 블록의 병합 셀을 나눈다.
    BlockSplit,
    /// 본문 첫 줄의 빠른 내어쓰기(Shift+Tab). 표 셀에서는 이전 셀 이동으로 남긴다.
    QuickIndent,
    /// 다단 구역의 단 나누기(Ctrl+Shift+Enter).
    ColumnBreak,
    /// 캐럿 뒤를 새 단 영역으로 나눈다(Ctrl+Alt+Enter).
    MultiColumnBreak,
    /// 이전(`true`)·다음 커서 위치(Ctrl+= / Ctrl+Shift+=).
    CaretHistory(bool),
    /// 최상위 셀 블록을 칸 전체(`true`, F7)·줄 전체(F8)로 넓힌다.
    BlockLine(bool),
    /// 선택한 그림의 너비·높이를 한 단계 바꾼다(Shift+화살표).
    ObjectResize(i8, i8),
    /// 줄 뒤 지우기(Alt+Y).
    DeleteToLineEnd,
    /// 한 줄 지우기(Ctrl+Y).
    DeleteLine,
    /// 개요 적용/해제(Ctrl+Insert). 블록이나 개체를 골랐으면 한글처럼 복사하기로 남는다.
    OutlineToggle,
    /// 한 수준 증가(-1, Ctrl+Num -)·감소(1, Ctrl+Num +): 문단 번호나 개요의 수준.
    ListLevel(i8),
    /// 문단 번호(Ctrl+Shift+Insert)·글머리표(Ctrl+Shift+Delete) 적용/해제.
    ListToggle(crate::preview::BodyList),
    /// 문단 번호 새 번호로 시작(Alt+Shift+Insert).
    RestartNumbering,
    /// 캐럿 앞 코드 값을 문자로, 문자를 코드 값으로 바꾼다(Shift+Alt+F10, 확장 한자-B 포함).
    CodeToCharacter,
    /// 문단 위·아래로 이동(Alt+Shift+↑ / Alt+Shift+↓).
    MoveParagraph(bool),
    /// 줄 간격 넓게·좁게(Alt+Shift+Z / Alt+Shift+A·Ctrl+Shift+Q): 퍼센트 한 단계.
    LineSpacing(i8),
    /// 고른 떠 있는 그림의 이동(화살표)·순서(Shift+PageUp/PageDown·Shift+Home/End)·
    /// 글 앞뒤(Ctrl+Shift+Home/End). 그림을 고르지 않았으면 기존 키 동작에 맡긴다.
    FloatingObject(FloatingPictureEdit),
}

/// 화살표 한 번에 떠 있는 개체를 옮기는 거리(1mm, HWPUNIT).
const OBJECT_MOVE_STEP: i32 = 283;

pub(super) fn hangul_alias(message: u32, key: u16, control: bool, alt: bool, shift: bool) -> Option<HangulAlias> {
    let system = message == WM_SYSKEYDOWN;
    if message != WM_KEYDOWN && !system {
        return None;
    }
    Some(match (control, alt, shift) {
        (true, false, false) if key == VK_F4.0 => HangulAlias::Menu(MenuCommand::CloseTab),
        // 문서 끼워 넣기 (Ctrl+O), as in Hangul; 불러오기 is Alt+O.
        (true, false, false) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_O.0 => HangulAlias::Menu(MenuCommand::InsertDocument),
        (true, false, false) if key == VK_E.0 => HangulAlias::Menu(MenuCommand::DeleteSelection),
        (true, false, false) if key == VK_J.0 => HangulAlias::Menu(MenuCommand::InsertPageBreak),
        (true, false, false) if key == VK_F10.0 => HangulAlias::Menu(MenuCommand::InsertSymbol),
        (true, true, false) if key == VK_T.0 => HangulAlias::Menu(MenuCommand::NewTab),
        // 문단 번호 적용/해제(Ctrl+Shift+Insert), 문단 번호 새 번호로 시작(Alt+Shift+Insert),
        // 글머리표 적용/해제(Ctrl+Shift+Delete): 한글처럼 창 없이 바로 켜고 끈다.
        (true, false, true) if key == VK_INSERT.0 => HangulAlias::ListToggle(crate::preview::BodyList::Numbering),
        (false, true, true) if system && key == VK_INSERT.0 => HangulAlias::RestartNumbering,
        (true, false, true) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_DELETE.0 => {
            HangulAlias::ListToggle(crate::preview::BodyList::Bullet)
        }
        // 한 줄 지우기(Ctrl+Y), 개요 적용/해제(Ctrl+Insert), 한 수준 감소(Ctrl+Num +)·증가(Ctrl+Num -), as in
        // Hangul. 다시 실행 is Ctrl+Shift+Z; 화면 확대·축소 keeps Ctrl+-, the wheel and the 보기 menu.
        (true, false, false) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_Y.0 => HangulAlias::DeleteLine,
        (true, false, false) if key == VK_INSERT.0 => HangulAlias::OutlineToggle,
        (true, false, false) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_ADD.0 => HangulAlias::ListLevel(1),
        (true, false, false) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_SUBTRACT.0 => HangulAlias::ListLevel(-1),
        // 문서마당(Ctrl+Alt+N)과 상용구 내용 보기(Ctrl+F3): 한글 메뉴의 같은 행이 여는 창
        (true, true, false) if key == VK_N.0 => HangulAlias::Menu(MenuCommand::DocumentMadang),
        (true, false, false) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F3.0 => {
            HangulAlias::Menu(MenuCommand::InputHelperPhrases)
        }
        (true, false, true) if key == VK_L.0 => HangulAlias::Menu(MenuCommand::ParagraphLeft),
        (true, false, true) if key == VK_C.0 => HangulAlias::Menu(MenuCommand::ParagraphCenter),
        (true, false, true) if key == VK_T.0 => HangulAlias::Menu(MenuCommand::ParagraphDistribute),
        // 양쪽 정렬(Ctrl+Shift+M), 오른쪽 정렬(Ctrl+Shift+R), 줄 간격 넓게(Ctrl+Shift+W): 한글과 같은 키.
        // AI 요청, 수정 제안, 업무와 채팅 관리는 메뉴로 연다.
        (true, false, true) if key == VK_M.0 => HangulAlias::Menu(MenuCommand::ParagraphJustify),
        (true, false, true) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_R.0 => HangulAlias::Menu(MenuCommand::ParagraphRight),
        (true, false, true) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_W.0 => HangulAlias::LineSpacing(10),
        (false, true, false) if system && key == VK_X.0 => HangulAlias::Menu(MenuCommand::Close),
        (false, true, false) if system && key == VK_M.0 => HangulAlias::Menu(MenuCommand::MakeMailMerge),
        (false, true, false) if system && key == VK_L.0 => HangulAlias::Menu(MenuCommand::CharacterShapeDialog),
        (false, true, false) if system && key == VK_G.0 => HangulAlias::Menu(MenuCommand::GoTo),
        (false, true, false) if system && key == windows::Win32::UI::Input::KeyboardAndMouse::VK_Y.0 => HangulAlias::DeleteToLineEnd,
        (false, true, true) if system && key == VK_UP.0 => HangulAlias::MoveParagraph(false),
        (false, true, true) if system && key == VK_DOWN.0 => HangulAlias::MoveParagraph(true),
        (false, true, false) if system && key == VK_I.0 => HangulAlias::Menu(MenuCommand::ExpandPhrase),
        (false, true, true) if system && key == VK_F10.0 => HangulAlias::CodeToCharacter,
        (false, true, false) if system && key == VK_T.0 => HangulAlias::Menu(MenuCommand::ParagraphShapeDialog),
        (false, true, false) if system && key == VK_C.0 => HangulAlias::FormatCopy,
        (false, true, false) if system && key == VK_INSERT.0 => HangulAlias::InsertStrip,
        (false, true, false) if system && key == VK_DELETE.0 => HangulAlias::DeleteStrip,
        (false, true, true) if system && key == VK_RETURN.0 => HangulAlias::Menu(MenuCommand::InsertSectionBreak),
        (false, true, true) if system && key == VK_C.0 => HangulAlias::Menu(MenuCommand::NormalCharacterShape),
        // 자간 좁게·넓게, 장평 좁게·넓게 and 스타일 11~20.
        (false, true, true) if system && key == VK_N.0 => HangulAlias::Menu(MenuCommand::NarrowerSpacing),
        (false, true, true) if system && key == LEAD_W => HangulAlias::Menu(MenuCommand::WiderSpacing),
        (false, true, true) if system && key == VK_J.0 => HangulAlias::Menu(MenuCommand::NarrowerRatio),
        (false, true, true) if system && key == VK_K.0 => HangulAlias::Menu(MenuCommand::WiderRatio),
        (true, true, false) if (0x30..=0x39).contains(&key) => {
            HangulAlias::Menu(super::window_text_format::LATER_STYLES[usize::from((key - 0x30 + 9) % 10)])
        }
        (false, true, true) if system && key == windows::Win32::UI::Input::KeyboardAndMouse::VK_Z.0 => HangulAlias::LineSpacing(10),
        (false, true, true) if system && key == windows::Win32::UI::Input::KeyboardAndMouse::VK_A.0 => HangulAlias::LineSpacing(-10),
        (true, false, true) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_Q.0 => HangulAlias::LineSpacing(-10),
        (true, false, true) if key == VK_RETURN.0 => HangulAlias::ColumnBreak,
        (true, true, false) if key == VK_RETURN.0 => HangulAlias::MultiColumnBreak,
        (true, true, false) if key == VK_LEFT.0 => HangulAlias::Menu(MenuCommand::MoveToLeftColumn),
        (true, true, false) if key == VK_RIGHT.0 => HangulAlias::Menu(MenuCommand::MoveToRightColumn),
        (true, false, false) if key == VK_OEM_PLUS.0 => HangulAlias::CaretHistory(true),
        (true, false, true) if key == VK_OEM_PLUS.0 => HangulAlias::CaretHistory(false),
        (false, false, true) if !system && key == VK_TAB.0 => HangulAlias::QuickIndent,
        (false, false, false) if !system && key == VK_M.0 => HangulAlias::BlockMerge,
        (false, false, false) if !system && key == VK_S.0 => HangulAlias::BlockSplit,
        (false, false, false) if !system && key == VK_F7.0 => HangulAlias::BlockLine(true),
        (false, false, false) if !system && key == VK_F8.0 => HangulAlias::BlockLine(false),
        (false, false, true) if !system && key == VK_LEFT.0 => HangulAlias::ObjectResize(-1, 0),
        (false, false, true) if !system && key == VK_RIGHT.0 => HangulAlias::ObjectResize(1, 0),
        (false, false, true) if !system && key == VK_UP.0 => HangulAlias::ObjectResize(0, -1),
        (false, false, true) if !system && key == VK_DOWN.0 => HangulAlias::ObjectResize(0, 1),
        (false, false, false) if !system && key == VK_LEFT.0 =>
            HangulAlias::FloatingObject(FloatingPictureEdit::Move(-OBJECT_MOVE_STEP, 0)),
        (false, false, false) if !system && key == VK_RIGHT.0 =>
            HangulAlias::FloatingObject(FloatingPictureEdit::Move(OBJECT_MOVE_STEP, 0)),
        (false, false, false) if !system && key == VK_UP.0 =>
            HangulAlias::FloatingObject(FloatingPictureEdit::Move(0, -OBJECT_MOVE_STEP)),
        (false, false, false) if !system && key == VK_DOWN.0 =>
            HangulAlias::FloatingObject(FloatingPictureEdit::Move(0, OBJECT_MOVE_STEP)),
        (false, false, true) if !system && key == VK_PRIOR.0 => HangulAlias::FloatingObject(FloatingPictureEdit::Forward),
        (false, false, true) if !system && key == VK_NEXT.0 => HangulAlias::FloatingObject(FloatingPictureEdit::Backward),
        (false, false, true) if !system && key == VK_HOME.0 => HangulAlias::FloatingObject(FloatingPictureEdit::Front),
        (false, false, true) if !system && key == VK_END.0 => HangulAlias::FloatingObject(FloatingPictureEdit::Back),
        (true, false, true) if key == VK_HOME.0 => HangulAlias::FloatingObject(FloatingPictureEdit::OverText(true)),
        (true, false, true) if key == VK_END.0 => HangulAlias::FloatingObject(FloatingPictureEdit::OverText(false)),
        // 한자 사전 (Shift+F9), 한컴 사전 (Shift+F6 · F12), 유의어/반의어 사전 (Ctrl+F12),
        // 글자판 보기 (Alt+F1) and 글자판 바꾸기 (Alt+F2), as in Hangul.
        (false, false, true) if !system && key == VK_F9.0 => HangulAlias::Menu(MenuCommand::HanjaDictionary),
        (false, false, true) if !system && key == VK_F6.0 => HangulAlias::Menu(MenuCommand::HancomDictionary),
        (false, false, false) if !system && key == VK_F12.0 => HangulAlias::Menu(MenuCommand::HancomDictionary),
        (true, false, false) if key == VK_F12.0 => HangulAlias::Menu(MenuCommand::Thesaurus),
        (false, false, false) if !system && key == VK_F1.0 => HangulAlias::Menu(MenuCommand::HelpPages),
        (false, true, false) if system && key == VK_F1.0 => HangulAlias::Menu(MenuCommand::ShowKeyboardLayout),
        (false, true, false) if system && key == VK_F2.0 => HangulAlias::Menu(MenuCommand::ChangeKeyboardLayout),
        // 한글로 바꾸기 (Alt+F9) and 간체/번체 바꾸기 (Alt+Shift+F9), as in Hangul.
        (false, true, false) if system && key == VK_F9.0 => HangulAlias::Menu(MenuCommand::ConvertToHangul),
        (false, true, true) if system && key == VK_F9.0 => HangulAlias::Menu(MenuCommand::ConvertChinese),
        _ => return None,
    })
}

/// 연속키의 둘째 키가 가리키는 동작.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ChordAction {
    Menu(MenuCommand),
    /// 보기 탭의 표시 전환(조판 부호·문단 부호·쪽 윤곽).
    ViewToggle(&'static str),
    /// 한글 메뉴의 목록 행(개요 번호 모양, 문단 띠처럼 메뉴 명령이 아닌 행)을 실행한다.
    List(usize),
    /// 한글 단축키 일람에 있지만 Jueony에 아직 없는 기능. 둘째 키를 글자로 넘기지 않고 알린다.
    Missing(&'static str),
    /// 캡션 넣기 (고른 개체나 캐럿이 있는 표). 대상이 없으면 알린다.
    TableCaption,
    /// 표 안에 표 만들기 (셀 안의 Ctrl+N,T).
    TableInCell,
    /// 쉬운 책갈피: 위치 기억(Ctrl+K,1~0, `go`가 거짓)과 기억된 위치로(Ctrl+Q,1~0). 0은 열째 칸이다.
    QuickBookmark { slot: usize, go: bool },
}

/// 한글 도움말의 단축키 일람에 있는 연속키 가운데 Jueony에 없는 기능.
fn missing_chord(lead: u16, key: u16) -> Option<&'static str> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_D, VK_R};
    Some(match (lead, key) {
        // 필드 반복 생성 구간 반복(R)·삭제(D): XML 서식 문서의 부분 편집 모드에만 있다.
        (LEAD_G, key) if key == VK_R.0 || key == VK_D.0 => "필드 그룹",

        _ => return None,
    })
}

/// 기존 연속키(Ctrl+N의 E·I·M·N·P·T, Ctrl+K의 D, Ctrl+Q의 F·A·L)는 원래 처리기에 남긴다.
/// 나머지는 한글 2024 도움말의 단축키 일람에서 같은 메뉴 행이 가리키는 Jueony 명령으로 잇는다.
pub(super) fn chord_action(lead: u16, key: u16) -> Option<ChordAction> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_D, VK_E, VK_H as H, VK_O, VK_R, VK_U};
    Some(match (lead, key) {
        (LEAD_N, key) if key == VK_S.0 => ChordAction::Menu(MenuCommand::HideBodyPage),
        (LEAD_N, key) if key == VK_H.0 => ChordAction::Menu(MenuCommand::HeaderFooterDialog),
        // 구역 설정, 문단 띠, 글상자
        (LEAD_N, key) if key == VK_G.0 => ChordAction::Menu(MenuCommand::SectionSettings),
        // 표 나누기, 표 붙이기, 계산식
        (LEAD_N, key) if key == VK_A.0 => ChordAction::Menu(MenuCommand::SplitTableAtRow),
        (LEAD_N, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_Z.0 => ChordAction::Menu(MenuCommand::JoinTableWithNext),
        (LEAD_N, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F.0 => ChordAction::Menu(MenuCommand::TableFormula),
        // 고치기: 편집 > 고치기와 같은 목록 행
        (LEAD_N, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_K.0 => ChordAction::List(super::window_chrome::LIST_EDIT_OBJECT),
        (LEAD_N, key) if key == VK_L.0 => ChordAction::List(super::window_chrome::LIST_PARAGRAPH_BAND),
        (LEAD_N, key) if key == VK_B.0 => ChordAction::Menu(MenuCommand::ShapeTextBox),
        // 호환 문서 (도움말 단축키 일람의 파일 행)
        (LEAD_N, key) if key == VK_D.0 => ChordAction::Menu(MenuCommand::CompatibleDocument),
        (LEAD_N, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_O.0 => ChordAction::Menu(MenuCommand::InsertOleObject),
        // 캡션 넣기: the chosen object or the table holding the caret; without one it says so.
        (LEAD_N, key) if key == VK_C.0 => ChordAction::TableCaption,
        (LEAD_K, key) if key == VK_N.0 => ChordAction::Menu(MenuCommand::NumberBulletDialog),
        (LEAD_K, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_M.0 => ChordAction::Menu(MenuCommand::InsertMailMergeField),
        (LEAD_K, key) if key == VK_B.0 => ChordAction::Menu(MenuCommand::AddBodyBookmark),
        // 쉬운 책갈피: 위치 기억(Ctrl+K,1~0)과 기억된 위치로(Ctrl+Q,1~0)
        (LEAD_K | LEAD_Q, key) if crate::quick_bookmarks::slot_for_key(key).is_some() => ChordAction::QuickBookmark {
            slot: crate::quick_bookmarks::slot_for_key(key).unwrap_or_default(), go: lead == LEAD_Q,
        },
        // 하이퍼링크, 상호 참조, 필드 입력(누름틀), 개요 번호 모양
        (LEAD_K, key) if key == H.0 => ChordAction::Menu(MenuCommand::InsertHyperlink),
        (LEAD_K, key) if key == VK_R.0 => ChordAction::Menu(MenuCommand::InsertCrossReference),
        (LEAD_K, key) if key == VK_E.0 => ChordAction::Menu(MenuCommand::FieldInput),
        (LEAD_K, key) if key == VK_O.0 => ChordAction::List(super::window_chrome::LIST_OUTLINE_SHAPE),
        // 차례 새로 고침·모든 차례 새로 고침, 제목 차례 표시, 차례 숨기기, 색인 표시 달기
        (LEAD_K, key) if key == VK_U.0 => ChordAction::Menu(MenuCommand::RefreshContents),
        (LEAD_K, key) if key == VK_A.0 => ChordAction::Menu(MenuCommand::RefreshAllContents),
        (LEAD_K, key) if key == VK_T.0 => ChordAction::Menu(MenuCommand::MarkContentsTitle),
        (LEAD_K, key) if key == VK_S.0 => ChordAction::Menu(MenuCommand::HideContents),
        (LEAD_K, key) if key == VK_I.0 => ChordAction::Menu(MenuCommand::IndexMark),
        // 날짜/시간 코드: 마지막 날짜/시간 형식으로 날짜 코드를 바로 넣는다
        (LEAD_K, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_C.0 => ChordAction::Menu(MenuCommand::InsertCalendarCode),
        // 날짜/시간 형식: 형식을 고르는 날짜·시간 창
        (LEAD_K, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_F.0 => ChordAction::Menu(MenuCommand::InsertCalendarStamp),
        // 문서 정보(Ctrl+Q,I와 Ctrl+Q,D): 한글 메뉴의 문서 정보 행과 같은 명령
        (LEAD_Q, key) if key == VK_I.0 || key == VK_D.0 => ChordAction::Menu(MenuCommand::DocumentInfo),
        // 하이퍼링크 이전(Ctrl+Q,B)·다음(Ctrl+Q,R)
        (LEAD_Q, key) if key == VK_B.0 => ChordAction::Menu(MenuCommand::HyperlinkBack),
        (LEAD_Q, key) if key == VK_R.0 => ChordAction::Menu(MenuCommand::HyperlinkForward),
        // 화면 확대 100%
        (LEAD_G, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_Q.0 => ChordAction::Menu(MenuCommand::ActualSize),
        // 전체 화면, 프레젠테이션 실행 and 모두 아이콘으로.
        (LEAD_G, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_Z.0 => ChordAction::Menu(MenuCommand::FullScreen),
        (LEAD_K, key) if key == VK_P.0 => ChordAction::Menu(MenuCommand::RunPresentation),
        (LEAD_W, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_M.0 => ChordAction::Menu(MenuCommand::MinimizeAllWindows),
        // 편집 화면 나누기: 가로로 나누기(Ctrl+W,H)·세로로 나누기(Ctrl+W,V).
        (LEAD_W, key) if key == H.0 => ChordAction::Menu(MenuCommand::SplitHorizontal),
        (LEAD_W, key) if key == windows::Win32::UI::Input::KeyboardAndMouse::VK_V.0 => ChordAction::Menu(MenuCommand::SplitVertical),
        (LEAD_W, key) if key == VK_N.0 => ChordAction::Menu(MenuCommand::NextSplitPane),
        (lead, key) if missing_chord(lead, key).is_some() => ChordAction::Missing(missing_chord(lead, key).unwrap_or_default()),
        (LEAD_M, key) => {
            let (_, command) = super::window_text_format::COLOUR_KEYS.iter().find(|(letter, _)| u16::from(*letter) == key)?;
            ChordAction::Menu(*command)
        }
        (LEAD_G, key) if key == VK_P.0 => ChordAction::Menu(MenuCommand::FitPage),
        (LEAD_G, key) if key == VK_W.0 => ChordAction::Menu(MenuCommand::FitWidth),
        (LEAD_G, key) if key == VK_N.0 => ChordAction::Menu(MenuCommand::NextCellFootnote),
        (LEAD_G, key) if key == VK_C.0 => ChordAction::ViewToggle("조판 부호"),
        (LEAD_G, key) if key == VK_T.0 => ChordAction::ViewToggle("문단 부호"),
        (LEAD_G, key) if key == VK_L.0 => ChordAction::ViewToggle("쪽 윤곽"),
        _ => return None,
    })
}

/// What the built-in shortcut of `keys` does, for 사용자 설정 to say before it is given away.
pub(super) fn built_in_shortcut(keys: crate::customize::Keys) -> Option<String> {
    let first = keys.first;
    let command_name = |command: MenuCommand| crate::customize::item_name(command as u16);
    if let Some(second) = keys.second {
        if !first.leads_built_in() {
            return None;
        }
        return match chord_action(first.key, second)? {
            ChordAction::Menu(command) => Some(command_name(command)),
            ChordAction::ViewToggle(label) => Some(label.to_owned()),
            ChordAction::List(_) => Some("메뉴의 목록".to_owned()),
            ChordAction::Missing(_) => None,
            ChordAction::TableCaption => Some("캡션 넣기".to_owned()),
            ChordAction::TableInCell => Some("표 만들기".to_owned()),
            ChordAction::QuickBookmark { go: false, .. } => Some("쉬운 책갈피 기억".to_owned()),
            ChordAction::QuickBookmark { go: true, .. } => Some("쉬운 책갈피로 이동".to_owned()),
        };
    }
    let message = if first.alt && !first.ctrl { WM_SYSKEYDOWN } else { WM_KEYDOWN };
    match hangul_alias(message, first.key, first.ctrl, first.alt, first.shift)? {
        HangulAlias::Menu(command) => Some(command_name(command)),
        _ => Some("한글 기본 단축키".to_owned()),
    }
}

#[derive(Clone, Copy)]
struct HangulChord {
    owner: isize,
    lead: u16,
    key_time: u32,
    started: Instant,
    tab_epoch: u64,
    version: DocumentVersion,
    chosen: Option<u16>,
}

impl HangulChord {
    fn expired(self, key_time: u32) -> bool {
        chord_expired(self.key_time, self.started, key_time)
    }
}

/// Windows 메시지 시각으로 키 간격을 잰다. 시각이 없는 합성 메시지는 실제 경과 시간을 쓴다.
fn chord_expired(lead_time: u32, started: Instant, key_time: u32) -> bool {
    if lead_time == 0 || key_time == 0 {
        started.elapsed() >= Duration::from_millis(u64::from(CHORD_MS))
    } else {
        key_time.wrapping_sub(lead_time) >= CHORD_MS
    }
}

thread_local! {
    // 창은 한 UI 스레드에서만 키를 받는다. 창 핸들을 함께 기록해 다른 창의 대기 상태와 섞지 않는다.
    static HANGUL_CHORD: Cell<Option<HangulChord>> = const { Cell::new(None) };
    // Ctrl+W waiting for a second key: the window and the tab epoch whose tab it would close.
    static PENDING_CLOSE_TAB: Cell<Option<(isize, u64)>> = const { Cell::new(None) };
}

/// 포커스 이동이나 메뉴 진입 때 대기 중인 연속키를 버린다.
pub(super) fn cancel_hangul_chord() {
    HANGUL_CHORD.set(None);
}

/// 커서 위치 이력의 한 지점: 본문 또는 표 셀 문단의 자리.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CaretMark {
    owner: isize,
    document: DocumentId,
    position: StoryPosition,
}

/// 메시지를 처리하기 전에 본 캐럿: 그 문서의 판과 블록이 있었는지.
#[derive(Clone, Copy, Debug)]
struct ObservedCaret {
    mark: CaretMark,
    version: DocumentVersion,
    block: bool,
}

/// 한글의 이전·다음 커서 위치(B039). 한글 2024처럼(12-13 실제 키로 측정) 캐럿이 바뀔 때마다
/// 바뀌기 전 자리를 기록한다: 한 글자·한 줄 이동, 글자 입력, 줄 처음·끝, 블록을 넓히는 이동,
/// 표 셀 안의 자리도 하나씩 쌓이고, Ctrl+=는 그 자리를 하나씩 되짚는다. 기록한 자리는 글자를
/// 넣고 지우고 문단을 나누고 붙이고 되돌릴 때 글과 함께 옮겨진다(`TextChange::map`).
#[derive(Default)]
pub(super) struct CaretHistory {
    last: Option<CaretMark>,
    /// `last`에 블록이 있었는지.
    last_block: bool,
    back: Vec<CaretMark>,
    forward: Vec<CaretMark>,
    /// 문서마다 기록한 자리를 어느 판까지 옮겨 두었는지.
    seen: Vec<DocumentVersion>,
    /// 앞 메시지가 블록 없는 Delete(`true`)나 Backspace(`false`)였는지.
    deleting: Option<bool>,
}

/// 한글 2024는 앞 자리를 127개까지 되짚는다(12-13: → 150번 뒤 Ctrl+=가 127번째에서 멈춤).
const CARET_HISTORY_LIMIT: usize = 127;

impl CaretHistory {
    /// 메시지를 처리하기 전의 캐럿을 본다. 기록한 자리를 앞 메시지의 편집에 맞춰 옮긴 뒤, 앞 메시지가
    /// 캐럿을 옮겼으면(거리와 상관없이) 옮기기 전 위치를 쌓는다. `changes_since`는 그 문서가 어느
    /// 판 뒤에 받은 글자 변경을 돌려준다.
    fn observe(&mut self, current: Option<ObservedCaret>, changes_since: impl FnOnce(DocumentVersion) -> Vec<TextChange>) {
        let deleting = self.deleting.take();
        let Some(current) = current else { return };
        let document = current.mark.document;
        let changes = match self.seen.iter().position(|seen| seen.document == document) {
            Some(index) if self.seen[index] == current.version => Vec::new(),
            Some(index) => changes_since(std::mem::replace(&mut self.seen[index], current.version)),
            None => {
                self.seen.push(current.version);
                Vec::new()
            }
        };
        self.follow(document, &changes);
        if let Some(last) = self.last.filter(|last| last.owner == current.mark.owner && last.document == document) {
            let repeat = if last.position != current.mark.position {
                1
            } else {
                // 한글 2024는 블록 없이 Delete·Backspace로 지운 자리를 두 번 기록한다(Delete로 문단을
                // 붙이면 네 번). 그래서 지운 뒤 처음 두 번의 Ctrl+=는 그 자리에 머문다.
                match (deleting, changes.as_slice()) {
                    (Some(forward), [change]) if !self.last_block && change.inserted_end == change.start
                        && change.removed_end != change.start && change.start == last.position =>
                    {
                        if forward && change.removed_breaks_first { 4 } else { 2 }
                    }
                    _ => 0,
                }
            };
            for _ in 0..repeat {
                self.back.push(last);
                if self.back.len() > CARET_HISTORY_LIMIT {
                    self.back.remove(0);
                }
            }
            if repeat != 0 {
                self.forward.clear();
            }
        }
        self.last = Some(current.mark);
        self.last_block = current.block;
    }

    /// 이번 메시지가 블록 없이 글자를 지우는 Delete·Backspace인지 적어 둔다. 다음 `observe`가 쓴다.
    fn note_key(&mut self, deleting: Option<bool>) {
        self.deleting = deleting;
    }

    /// 같은 문서의 기록한 자리를 글자 변경에 맞춰 옮긴다.
    fn follow(&mut self, document: DocumentId, changes: &[TextChange]) {
        if changes.is_empty() {
            return;
        }
        for mark in self.back.iter_mut().chain(self.forward.iter_mut()).chain(self.last.iter_mut()) {
            if mark.document == document {
                mark.position = changes.iter().fold(mark.position, |position, change| change.map(position));
            }
        }
    }

    /// 같은 창·문서의 이전(`back`) 또는 다음 위치를 꺼내고 현재 위치를 반대쪽에 쌓는다.
    fn step(&mut self, current: CaretMark, back: bool) -> Option<CaretMark> {
        let (from, to) = if back { (&mut self.back, &mut self.forward) } else { (&mut self.forward, &mut self.back) };
        let index = from.iter().rposition(|mark| mark.owner == current.owner && mark.document == current.document)?;
        let target = from.remove(index);
        to.push(current);
        self.last = Some(target);
        self.last_block = false;
        Some(target)
    }

}

thread_local! {
    static CARET_HISTORY: std::cell::RefCell<CaretHistory> = std::cell::RefCell::new(CaretHistory::default());
}

/// 같은 문서의 이전(`back`) 또는 다음 커서 위치가 있는지 본다. 메뉴 활성 상태에 쓴다.
pub(super) fn caret_history_has(document: DocumentId, back: bool) -> bool {
    CARET_HISTORY.with_borrow(|history| {
        let marks = if back { &history.back } else { &history.forward };
        marks.iter().any(|mark| mark.document == document)
    })
}

impl WindowState {
    /// 메시지 루프가 다른 키 처리보다 먼저 부른다. 받은 키만 `true`를 돌려준다.
    pub(super) fn route_hangul_shortcut(&self, hwnd: HWND, message: &MSG) -> bool {
        if message.hwnd == hwnd && matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN | WM_LBUTTONDOWN | WM_COMMAND) {
            self.observe_caret(hwnd, message);
        }
        if message.hwnd != hwnd || !matches!(message.message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP) {
            return false;
        }
        let handled = self.route_hangul_chord(hwnd, message) || self.route_hangul_alias(hwnd, message);
        if handled {
            // 받은 키는 기존 찾기·쪽 번호·날짜 연속키의 둘째 키가 아니다.
            self.find_prefix.set(None);
            if message.message != WM_KEYUP {
                self.cancel_page_number_prefix(hwnd);
                self.cancel_calendar_prefix();
            }
        }
        handled
    }

    /// 커서 위치 이력에 이번 메시지 전의 캐럿과 그 사이의 글자 변경을 알린다.
    fn observe_caret(&self, hwnd: HWND, message: &MSG) {
        let key = message.wParam.0 as u16;
        let deleting = (message.message == WM_KEYDOWN && (key == VK_DELETE.0 || key == VK_BACK.0)
            && !pressed(VK_CONTROL.0) && !pressed(VK_MENU.0) && !pressed(VK_SHIFT.0))
            .then_some(key == VK_DELETE.0);
        let Ok(preview) = self.preview.try_borrow() else {
            return CARET_HISTORY.with_borrow_mut(|history| history.note_key(None));
        };
        let current = preview.caret_history_mark().map(|(version, position, block)| ObservedCaret {
            mark: CaretMark { owner: hwnd.0 as isize, document: version.document, position }, version, block,
        });
        CARET_HISTORY.with_borrow_mut(|history| {
            history.observe(current, |since| preview.text_changes_since(since));
            history.note_key(deleting);
        });
        super::window_hyperlink_history::note_link_document(&preview);
    }

    fn caret_mark(&self, hwnd: HWND) -> Option<CaretMark> {
        let preview = self.preview.try_borrow().ok()?;
        let (version, position, _) = preview.caret_history_mark()?;
        Some(CaretMark { owner: hwnd.0 as isize, document: version.document, position })
    }

    /// Ctrl+= / Ctrl+Shift+=: 기록한 이전·다음 본문 위치로 캐럿을 옮기고 화면에 보인다.
    pub(super) fn jump_caret_history(&self, hwnd: HWND, back: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        let Some(current) = self.caret_mark(hwnd) else {
            return self.set_notice(hwnd, "본문에서 커서 위치 이력을 사용하세요.");
        };
        loop {
            let Some(target) = CARET_HISTORY.with_borrow_mut(|history| history.step(current, back)) else {
                return self.set_notice(hwnd, if back { "이전 커서 위치가 없습니다." } else { "다음 커서 위치가 없습니다." });
            };
            let destination = {
                let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
                let destination = preview.move_caret_to_story(target.position);
                if destination.is_some() {
                    self.sync_active_tsf(&mut preview);
                }
                destination
            };
            // 문서가 바뀌어 사라진 위치는 건너뛴다.
            let Some(destination) = destination else {
                CARET_HISTORY.with_borrow_mut(|history| {
                    let stack = if back { &mut history.forward } else { &mut history.back };
                    stack.pop();
                    history.last = Some(current);
                });
                continue;
            };
            self.cancel_text_drag(hwnd);
            self.reveal_search_match(hwnd, destination.page_index, [destination; 2]);
            invalidate(hwnd);
            return;
        }
    }

    /// Shift+화살표: 선택한 글자처럼 놓인 PNG를 1mm씩 줄이거나 늘린다. 한 번에 한 편집이다.
    fn nudge_selected_picture(&self, hwnd: HWND, dx: i8, dy: i8) {
        const STEP: i32 = 283;
        if self.tsf_is_composing() {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 그림 크기는 바꿀 수 없습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if preview.nudge_selected_picture(i32::from(dx) * STEP, i32::from(dy) * STEP).is_err() {
                preview.show_notice("선택한 그림의 크기를 더 바꿀 수 없습니다.");
            }
        });
    }

    fn edit_selected_floating_picture(&self, hwnd: HWND, edit: FloatingPictureEdit) {
        if self.tsf_is_composing() {
            return;
        }
        if !self.active_document_allows_cell_edit() {
            return self.set_notice(hwnd, "보호된 문서의 그림은 옮기거나 순서를 바꿀 수 없습니다.");
        }
        self.run_edit_key(hwnd, |preview| {
            if preview.edit_selected_floating_picture(edit).is_err() {
                preview.show_notice(match edit {
                    FloatingPictureEdit::Move(..) => "선택한 그림을 더 옮길 수 없습니다.",
                    FloatingPictureEdit::OverText(_) => "선택한 그림의 글 앞뒤 배치를 바꿀 수 없습니다.",
                    _ => "선택한 그림의 순서를 바꿀 수 없습니다.",
                });
            }
        });
    }

    /// The chord's action here: in a table cell Ctrl+N,T (표 안에 표 만들기) is taken too, since no
    /// other handler waits for it there.
    fn chord_for(&self, lead: u16, key: u16) -> Option<ChordAction> {
        chord_action(lead, key).or_else(|| {
            let in_cell = self.preview.try_borrow().is_ok_and(|preview| preview.cell_has_focus() || preview.cell_view_active());
            (in_cell && lead == LEAD_N && key == VK_T.0).then_some(ChordAction::TableInCell)
        })
    }

    /// Ctrl+W's wait ended without M (the timer, or another key): close the tab it was pressed
    /// on, as Jueony's Ctrl+W always did. A tab switch in between cancels it.
    pub(super) fn expire_close_tab_chord(&self, hwnd: HWND) {
        let owner = hwnd.0 as isize;
        let Some((pending_owner, epoch)) = PENDING_CLOSE_TAB.get() else { return };
        if pending_owner != owner {
            return;
        }
        PENDING_CLOSE_TAB.set(None);
        let _ = unsafe { KillTimer(Some(hwnd), CLOSE_TAB_CHORD_TIMER) };
        if let Some(chord) = HANGUL_CHORD.get().filter(|chord| chord.owner == owner && chord.lead == LEAD_W) {
            if chord.chosen.is_none() {
                HANGUL_CHORD.set(None);
            }
        }
        if self.manual_model_tab_epoch.get() == epoch && !self.file_prompt.get() {
            self.menu_command(hwnd, WPARAM(MenuCommand::CloseTab as usize), LPARAM(0));
        }
    }

    /// Ends every wait for the second key of a built-in shortcut, with nothing run: a shortcut of
    /// 사용자 설정 took the keys.
    pub(super) fn cancel_waiting_shortcuts(&self, hwnd: HWND) {
        cancel_hangul_chord();
        if PENDING_CLOSE_TAB.get().is_some_and(|(owner, _)| owner == hwnd.0 as isize) {
            PENDING_CLOSE_TAB.set(None);
            let _ = unsafe { KillTimer(Some(hwnd), CLOSE_TAB_CHORD_TIMER) };
        }
        self.find_prefix.set(None);
        self.cancel_page_number_prefix(hwnd);
        self.cancel_calendar_prefix();
    }

    fn hangul_shortcut_ready(&self, hwnd: HWND) -> bool {
        self.canvas_context_ready(hwnd) && !self.file_prompt.get() && self.paint_error.get().is_none()
    }

    fn hangul_chord_current(&self, hwnd: HWND, chord: HangulChord) -> bool {
        self.hangul_shortcut_ready(hwnd) && self.manual_model_tab_epoch.get() == chord.tab_epoch
            && self.preview.try_borrow().is_ok_and(|preview| preview.document_version() == chord.version)
    }

    fn route_hangul_chord(&self, hwnd: HWND, message: &MSG) -> bool {
        let key = message.wParam.0 as u16;
        let owner = hwnd.0 as isize;
        let pending = HANGUL_CHORD.get().filter(|chord| chord.owner == owner);
        match message.message {
            WM_KEYDOWN => self.hangul_chord_keydown(hwnd, key, message.lParam.0, message.time, pending),
            WM_KEYUP => {
                let Some(chord) = pending.filter(|chord| chord.chosen == Some(key)) else { return false };
                HANGUL_CHORD.set(None);
                if self.hangul_chord_current(hwnd, chord) && self.drain_tsf(hwnd, false) {
                    match self.chord_for(chord.lead, key) {
                        Some(ChordAction::Menu(command)) => {
                            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
                        }
                        Some(ChordAction::Missing(label)) => {
                            self.set_notice(hwnd, format!("‘{label}’ 기능은 아직 Jueony에 없습니다."));
                        }
                        Some(ChordAction::TableInCell) => self.insert_table_in_cell(hwnd),
                        Some(ChordAction::QuickBookmark { slot, go: false }) => self.toggle_quick_bookmark(hwnd, slot),
                        Some(ChordAction::QuickBookmark { slot, go: true }) => self.go_quick_bookmark(hwnd, slot),
                        Some(ChordAction::TableCaption) => self.run_edit_key(hwnd, |preview| {
                            // A cell view edits the cell, not its table: no caption from there.
                            if preview.cell_view_active() || preview.insert_caption().is_err() {
                                preview.show_notice("캡션을 넣을 개체가 없습니다. 개체를 고르지 않았거나, 이미 캡션이 있거나 보호된 개체입니다.");
                            }
                        }),
                        Some(ChordAction::List(id)) => {
                            self.run_chrome_choice(hwnd, hwnd, windows::Win32::Foundation::POINT::default(), id);
                        }
                        Some(ChordAction::ViewToggle(label)) => {
                            crate::hangul_chrome::toggle_view_flag(label);
                            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
                            self.refresh_chrome();
                        }
                        None => {}
                    }
                }
                true
            }
            _ => {
                // Alt 조합은 연속키의 둘째 키가 아니다.
                if pending.is_some() {
                    HANGUL_CHORD.set(None);
                }
                false
            }
        }
    }

    fn hangul_chord_keydown(
        &self, hwnd: HWND, key: u16, flags: isize, key_time: u32, pending: Option<HangulChord>,
    ) -> bool {
        let control = pressed(VK_CONTROL.0);
        let modified = pressed(VK_SHIFT.0) || pressed(VK_MENU.0) || flags & (1 << 29) != 0;
        let repeated = flags & PREVIOUS_KEY_STATE != 0;
        let lead = control && !modified && [LEAD_N, LEAD_K, LEAD_G, LEAD_Q, LEAD_W, LEAD_M].contains(&key);

        if let Some(chord) = pending {
            if chord.chosen == Some(key) && repeated {
                // 명령은 키를 뗄 때 실행한다. 그 사이의 자동 반복은 글자로 넘기지 않는다.
                return true;
            }
            if chord.chosen.is_none() {
                if [VK_CONTROL.0, VK_LCONTROL.0, VK_RCONTROL.0].contains(&key) {
                    return false;
                }
                if lead && key == chord.lead && repeated {
                    return chord.lead == LEAD_G || chord.lead == LEAD_W || chord.lead == LEAD_M;
                }
                if !control && !modified && !repeated && !chord.expired(key_time)
                    && self.chord_for(chord.lead, key).is_some() && self.hangul_chord_current(hwnd, chord)
                {
                    HANGUL_CHORD.set(Some(HangulChord { chosen: Some(key), ..chord }));
                    if chord.lead == LEAD_W {
                        PENDING_CLOSE_TAB.set(None);
                        let _ = unsafe { KillTimer(Some(hwnd), CLOSE_TAB_CHORD_TIMER) };
                    }
                    // 같은 첫 키를 기다리던 기존 연속키가 만료되면서 새 문서를 열지 않게 한다.
                    self.find_prefix.set(None);
                    self.cancel_page_number_prefix(hwnd);
                    self.cancel_calendar_prefix();
                    return true;
                }
            }
            HANGUL_CHORD.set(None);
        }
        // Another key, or Ctrl+W pressed again, ends the wait: a pending Ctrl+W was 탭 닫기 after all.
        if !(lead && key == LEAD_W && repeated) {
            self.expire_close_tab_chord(hwnd);
        }
        if !lead || repeated || !self.hangul_shortcut_ready(hwnd) {
            return false;
        }
        let Some(version) = self.preview.try_borrow().ok().map(|preview| preview.document_version()) else { return false };
        HANGUL_CHORD.set(Some(HangulChord {
            owner: hwnd.0 as isize, lead: key, key_time, started: Instant::now(),
            tab_epoch: self.manual_model_tab_epoch.get(), version, chosen: None,
        }));
        if key == LEAD_W {
            if unsafe { SetTimer(Some(hwnd), CLOSE_TAB_CHORD_TIMER, CHORD_MS, None) } == 0 {
                // Without the timer nothing would close the tab; leave Ctrl+W to its own handler.
                HANGUL_CHORD.set(None);
                return false;
            }
            PENDING_CLOSE_TAB.set(Some((hwnd.0 as isize, self.manual_model_tab_epoch.get())));
            return true;
        }
        // Ctrl+N과 Ctrl+K는 기존 처리기가 이어서 받는다. Ctrl+G는 다른 뜻이 없어 여기서 끝낸다.
        // 표 셀 안에서는 Ctrl+N을 기다리는 처리기가 없어 새 문서가 열리므로, 한글처럼 연속키로만 받는다.
        // 표를 고른 상태도 같다(Ctrl+N,C 캡션 넣기).
        key == LEAD_G || key == LEAD_M || (key == LEAD_N && self.preview.try_borrow().is_ok_and(|preview| {
            preview.cell_has_focus() || preview.cell_view_active() || preview.boxed_table().is_some()
        }))
    }

    fn route_hangul_alias(&self, hwnd: HWND, message: &MSG) -> bool {
        if !matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            return false;
        }
        // Keys of a chosen object, a drag under way or a drawing tool come first.
        if message.message == WM_KEYDOWN && message.hwnd == hwnd && self.object_key(hwnd, message.wParam, message.lParam) {
            return true;
        }
        let control = pressed(VK_CONTROL.0);
        let alt = pressed(VK_MENU.0) || message.lParam.0 & (1 << 29) != 0;
        if control && alt && pressed(VK_RMENU.0) {
            // AltGr는 글자 입력이다.
            return false;
        }
        let key = message.wParam.0 as u16;
        let Some(alias) = hangul_alias(message.message, key, control, alt, pressed(VK_SHIFT.0)) else { return false };
        if !self.hangul_shortcut_ready(hwnd) || !self.document_read_input_ready() {
            return false;
        }
        // 진행 중인 AI 요청이 있으면 Ctrl+Shift+M은 그 요청을 취소하는 키로 남는다.
        if control && key == VK_M.0 && (self.model_session.has_request() || self.model_session.has_review()) {
            return false;
        }
        if let HangulAlias::ObjectResize(dx, dy) = alias {
            // 그림을 고르지 않았으면 Shift+화살표는 기존 선택 확장이다. 자동 반복은 계속 조절한다.
            if !self.preview.try_borrow().is_ok_and(|preview| preview.can_nudge_selected_picture()) {
                return false;
            }
            self.nudge_selected_picture(hwnd, dx, dy);
            return true;
        }
        if let HangulAlias::MoveParagraph(down) = alias {
            if message.lParam.0 & PREVIOUS_KEY_STATE == 0 && !self.tsf_is_composing() {
                self.run_edit_key(hwnd, |preview| {
                    match preview.move_body_paragraph_text(down) {
                        Ok(true) => {}
                        Ok(false) => preview.show_notice(if down { "마지막 문단입니다." } else { "첫 문단입니다." }),
                        Err(_) => preview.show_notice("이 문단은 옮길 수 없습니다. 표나 개체가 없는 본문 문단에서 쓰세요."),
                    }
                });
            }
            return true;
        }
        if alias == HangulAlias::DeleteToLineEnd {
            if !self.tsf_is_composing() {
                self.run_edit_key(hwnd, Preview::delete_to_line_end);
            }
            return true;
        }
        if alias == HangulAlias::DeleteLine {
            // Held down, the key goes on deleting lines, as in Hangul.
            if !self.tsf_is_composing() && self.active_document_allows_cell_edit() {
                self.run_edit_key(hwnd, Preview::delete_line);
            }
            return true;
        }
        if matches!(alias, HangulAlias::OutlineToggle | HangulAlias::ListLevel(_) | HangulAlias::ListToggle(_) | HangulAlias::RestartNumbering) {
            let Ok((read_only, bare)) = self.preview.try_borrow().map(|preview| {
                (preview.has_read_only_direct_objects(), preview.list_key_bare_caret())
            }) else { return false };
            // 읽기 선택 keeps its copy and zoom keys; a block or object makes Ctrl+Insert 복사하기.
            if read_only || (alias == HangulAlias::OutlineToggle && !bare) {
                return false;
            }
            let first = message.lParam.0 & PREVIOUS_KEY_STATE == 0;
            if !self.active_document_allows_cell_edit() {
                if first {
                    self.set_notice(hwnd, "보호된 문서의 문단 모양은 바꿀 수 없습니다.");
                }
                return true;
            }
            match alias {
                // Held down, the level keys keep stepping; the 적용/해제 keys act once per press.
                HangulAlias::ListLevel(step) => self.step_paragraph_outline(hwnd, step),
                HangulAlias::OutlineToggle if first => self.step_paragraph_outline(hwnd, 0),
                HangulAlias::ListToggle(list) if first => self.toggle_paragraph_list(hwnd, list),
                HangulAlias::RestartNumbering if first => self.restart_paragraph_numbering(hwnd),
                _ => {}
            }
            return true;
        }
        if alias == HangulAlias::CodeToCharacter {
            // Held down, the key would swap back and forth; Hangul acts once per press.
            if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
                self.swap_character_code(hwnd);
            }
            return true;
        }
        if let HangulAlias::LineSpacing(delta) = alias {
            // Held down, the key keeps stepping, as in Hangul.
            self.run_body_format_shortcut(hwnd, |preview| {
                match preview.step_body_line_spacing(i32::from(delta)) {
                    Ok(true) => {}
                    Ok(false) => preview.show_notice("줄 간격이 조절 한계(0%~500%)에 있습니다."),
                    Err(_) => preview.show_notice("이 위치의 줄 간격은 바꿀 수 없습니다."),
                }
            });
            return true;
        }
        if let HangulAlias::FloatingObject(edit) = alias {
            // 맨 앞·뒤 (Shift+PageUp/PageDown) and 글 앞·뒤 (Shift+Home/End) for any chosen object.
            let placing = match edit {
                FloatingPictureEdit::Forward => Some(MenuCommand::ObjectToFront),
                FloatingPictureEdit::Backward => Some(MenuCommand::ObjectToBack),
                FloatingPictureEdit::Front => Some(MenuCommand::ObjectWrapFront),
                FloatingPictureEdit::Back => Some(MenuCommand::ObjectWrapBehind),
                _ => None,
            }.filter(|_| self.preview.try_borrow().is_ok_and(|preview| preview.has_chosen_object()));
            if let Some(command) = placing {
                if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
                    self.run_object_command(hwnd, command);
                }
                return true;
            }
            // 떠 있는 그림을 고르지 않았으면 화살표·Shift+PageUp·Shift+Home 등은 기존 캐럿·선택 키다.
            if !self.preview.try_borrow().is_ok_and(|preview| preview.can_edit_selected_floating_picture()) {
                return false;
            }
            self.edit_selected_floating_picture(hwnd, edit);
            return true;
        }
        let Some(command) = self.hangul_alias_command(alias) else { return false };
        if message.lParam.0 & PREVIOUS_KEY_STATE == 0 {
            self.menu_command(hwnd, WPARAM(command as usize), LPARAM(0));
        }
        true
    }

    /// 현재 문서 상태에서 이 키를 받을 때의 대표 명령. `None`이면 키를 받지 않는다.
    fn hangul_alias_command(&self, alias: HangulAlias) -> Option<MenuCommand> {
        let preview = self.preview.try_borrow().ok()?;
        let read_only_view = preview.has_read_only_body_span() || preview.has_read_only_direct_objects();
        let command = match alias {
            HangulAlias::Menu(command) => command,
            HangulAlias::FormatCopy if preview.has_ctrl_t_body_selection() => MenuCommand::ApplyBodyFormat,
            HangulAlias::FormatCopy => MenuCommand::CaptureBodyFormat,
            HangulAlias::InsertStrip if preview.table_op_target().is_some() => MenuCommand::InsertTableStrips,
            HangulAlias::DeleteStrip if preview.table_op_target().is_some() => MenuCommand::DeleteTableStrips,
            // 글자를 받는 셀 캐럿에서는 M과 S를 명령으로 받지 않는다. 병합은 캐럿이 없는 셀 블록,
            // 나누기는 병합 셀 선택이나 최상위 한 칸 블록에서만 받는다.
            HangulAlias::BlockMerge
                if preview.cell_view_active() && !preview.cell_has_focus() && preview.can_edit_table_span(false) =>
                    MenuCommand::MergeTableCells,
            HangulAlias::BlockSplit
                if !preview.cell_has_focus() && (preview.table_block_active() || preview.chosen_merged_cell().is_some()) =>
                    MenuCommand::SplitTableCells,
            // In a cell Shift+Tab goes to the cell before, unless 환경 설정 leaves Tab to the text.
            HangulAlias::QuickIndent if preview.can_quick_hanging_indent()
                && !(preview.cell_has_focus() && crate::phrases::preference(crate::phrases::TABLE_TAB)) => MenuCommand::QuickHangingIndent,
            HangulAlias::ColumnBreak if !preview.cell_has_focus() && !preview.cell_view_active() =>
                MenuCommand::InsertColumnBreak,
            HangulAlias::MultiColumnBreak if !preview.cell_has_focus() && !preview.cell_view_active() =>
                MenuCommand::InsertMultiColumnBreak,
            HangulAlias::CaretHistory(back) if !read_only_view => {
                if back { MenuCommand::PreviousCaretPosition } else { MenuCommand::NextCaretPosition }
            }
            HangulAlias::BlockLine(columns) if preview.direct_cell_block_for_size_shortcut() => {
                if columns { MenuCommand::SelectBlockColumns } else { MenuCommand::SelectBlockRows }
            }
            _ => return None,
        };
        // 읽기 선택에서는 선택과 무관한 명령만 받는다. 나머지 키는 기존 처리기가 막는다.
        let formats = preview.has_read_only_body_span() && super::window_read_only_section::formats_selection(command);
        (!read_only_view || formats || independent_section_selection_menu(command)).then_some(command)
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
#[path = "window_hangul_shortcuts_test.rs"]
mod tests;

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn n021_hangul_alias_keys_resolve_only_with_exact_modifiers() {
        let down = WM_KEYDOWN;
        let system = WM_SYSKEYDOWN;
        assert_eq!(hangul_alias(down, VK_F4.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::CloseTab)));
        assert_eq!(hangul_alias(down, VK_E.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::DeleteSelection)));
        assert_eq!(hangul_alias(down, VK_J.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::InsertPageBreak)));
        assert_eq!(hangul_alias(down, VK_F10.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::InsertSymbol)));
        assert_eq!(hangul_alias(system, VK_F10.0, true, false, false), Some(HangulAlias::Menu(MenuCommand::InsertSymbol)));
        assert_eq!(hangul_alias(down, VK_T.0, true, true, false), Some(HangulAlias::Menu(MenuCommand::NewTab)));
        assert_eq!(hangul_alias(down, VK_L.0, true, false, true), Some(HangulAlias::Menu(MenuCommand::ParagraphLeft)));
        assert_eq!(hangul_alias(down, VK_C.0, true, false, true), Some(HangulAlias::Menu(MenuCommand::ParagraphCenter)));
        assert_eq!(hangul_alias(down, VK_T.0, true, false, true), Some(HangulAlias::Menu(MenuCommand::ParagraphDistribute)));
        assert_eq!(hangul_alias(system, VK_X.0, false, true, false), Some(HangulAlias::Menu(MenuCommand::Close)));
        assert_eq!(hangul_alias(system, VK_C.0, false, true, false), Some(HangulAlias::FormatCopy));
        assert_eq!(hangul_alias(system, VK_INSERT.0, false, true, false), Some(HangulAlias::InsertStrip));
        assert_eq!(hangul_alias(system, VK_DELETE.0, false, true, false), Some(HangulAlias::DeleteStrip));
        assert_eq!(hangul_alias(system, VK_RETURN.0, false, true, true), Some(HangulAlias::Menu(MenuCommand::InsertSectionBreak)));
        assert_eq!(hangul_alias(down, VK_M.0, false, false, false), Some(HangulAlias::BlockMerge));
        assert_eq!(hangul_alias(down, VK_S.0, false, false, false), Some(HangulAlias::BlockSplit));
        // 2차: 빠른 내어쓰기, 보통 모양, 단 나누기, 커서 위치 이력, 칸·줄 전체 블록.
        assert_eq!(hangul_alias(down, VK_TAB.0, false, false, true), Some(HangulAlias::QuickIndent));
        assert_eq!(hangul_alias(system, VK_C.0, false, true, true), Some(HangulAlias::Menu(MenuCommand::NormalCharacterShape)));
        assert_eq!(hangul_alias(down, VK_RETURN.0, true, false, true), Some(HangulAlias::ColumnBreak));
        // 3차: 다단 설정 나누기.
        assert_eq!(hangul_alias(down, VK_RETURN.0, true, true, false), Some(HangulAlias::MultiColumnBreak));
        assert_eq!(hangul_alias(down, VK_RETURN.0, true, true, true), None);
        assert_eq!(hangul_alias(down, VK_OEM_PLUS.0, true, false, false), Some(HangulAlias::CaretHistory(true)));
        assert_eq!(hangul_alias(down, VK_OEM_PLUS.0, true, false, true), Some(HangulAlias::CaretHistory(false)));
        assert_eq!(hangul_alias(down, VK_F7.0, false, false, false), Some(HangulAlias::BlockLine(true)));
        assert_eq!(hangul_alias(down, VK_F8.0, false, false, false), Some(HangulAlias::BlockLine(false)));
        assert_eq!(hangul_alias(down, VK_LEFT.0, false, false, true), Some(HangulAlias::ObjectResize(-1, 0)));
        assert_eq!(hangul_alias(down, VK_DOWN.0, false, false, true), Some(HangulAlias::ObjectResize(0, 1)));
        // 3차: 떠 있는 그림 키. 그림을 고르지 않았으면 라우터가 기존 캐럿·선택 키로 돌려준다.
        let floating = |edit| Some(HangulAlias::FloatingObject(edit));
        assert_eq!(hangul_alias(down, VK_LEFT.0, false, false, false), floating(FloatingPictureEdit::Move(-283, 0)));
        assert_eq!(hangul_alias(down, VK_DOWN.0, false, false, false), floating(FloatingPictureEdit::Move(0, 283)));
        assert_eq!(hangul_alias(down, VK_PRIOR.0, false, false, true), floating(FloatingPictureEdit::Forward));
        assert_eq!(hangul_alias(down, VK_NEXT.0, false, false, true), floating(FloatingPictureEdit::Backward));
        assert_eq!(hangul_alias(down, VK_HOME.0, false, false, true), floating(FloatingPictureEdit::Front));
        assert_eq!(hangul_alias(down, VK_END.0, false, false, true), floating(FloatingPictureEdit::Back));
        assert_eq!(hangul_alias(down, VK_HOME.0, true, false, true), floating(FloatingPictureEdit::OverText(true)));
        assert_eq!(hangul_alias(down, VK_END.0, true, false, true), floating(FloatingPictureEdit::OverText(false)));
        assert_eq!(hangul_alias(down, VK_HOME.0, false, false, false), None, "plain Home stays a caret key");
        assert_eq!(hangul_alias(down, VK_PRIOR.0, false, false, false), None, "plain PageUp stays a view key");
        assert_eq!(hangul_alias(system, VK_LEFT.0, false, true, false), None, "Alt+arrows are not object keys");
        assert_eq!(hangul_alias(down, VK_TAB.0, false, false, false), None, "plain Tab stays with the cell and text paths");
        assert_eq!(hangul_alias(down, VK_TAB.0, true, false, true), None, "Ctrl+Shift+Tab switches document tabs");
        assert_eq!(hangul_alias(down, VK_F7.0, true, false, false), None);
        // Hangul's 한 수준 감소 (Ctrl+Num +) and 증가 (Ctrl+Num -); Ctrl+- (not the numpad) keeps zooming out.
        assert_eq!(hangul_alias(down, windows::Win32::UI::Input::KeyboardAndMouse::VK_ADD.0, true, false, false), Some(HangulAlias::ListLevel(1)));
        assert_eq!(hangul_alias(down, windows::Win32::UI::Input::KeyboardAndMouse::VK_SUBTRACT.0, true, false, false), Some(HangulAlias::ListLevel(-1)));
        assert_eq!(hangul_alias(down, windows::Win32::UI::Input::KeyboardAndMouse::VK_OEM_MINUS.0, true, false, false), None);
        assert_eq!(hangul_alias(down, windows::Win32::UI::Input::KeyboardAndMouse::VK_ADD.0, true, true, false), None);

        // 기존 단축키와 글자 입력은 그대로 둔다.
        assert_eq!(hangul_alias(down, VK_T.0, true, false, false), None);
        assert_eq!(hangul_alias(down, VK_E.0, true, false, true), None);
        assert_eq!(hangul_alias(down, VK_C.0, true, false, false), None);
        assert_eq!(hangul_alias(down, VK_X.0, true, false, false), None);
        assert_eq!(hangul_alias(down, VK_X.0, false, true, false), None);
        assert_eq!(hangul_alias(system, VK_M.0, false, true, false), Some(HangulAlias::Menu(MenuCommand::MakeMailMerge)));
        // 상용구(Alt+I)와 코드 값 바꾸기(Shift+Alt+F10). Shift+F10은 빠른 메뉴, F10은 메뉴 키팁으로 남는다.
        assert_eq!(hangul_alias(system, VK_I.0, false, true, false), Some(HangulAlias::Menu(MenuCommand::ExpandPhrase)));
        assert_eq!(hangul_alias(system, VK_F10.0, false, true, true), Some(HangulAlias::CodeToCharacter));
        assert_eq!(hangul_alias(system, VK_F10.0, false, false, true), None);
        assert_eq!(hangul_alias(system, VK_F10.0, false, false, false), None);
        assert_eq!(hangul_alias(system, VK_S.0, false, true, false), None);
        assert_eq!(hangul_alias(down, VK_RETURN.0, true, false, false), None);
        assert_eq!(hangul_alias(WM_KEYUP, VK_F4.0, true, false, false), None);
    }

    #[test]
    fn n021_chord_second_keys_leave_existing_prefix_keys_alone() {
        assert_eq!(chord_action(LEAD_N, VK_S.0), Some(ChordAction::Menu(MenuCommand::HideBodyPage)));
        assert_eq!(chord_action(LEAD_N, VK_H.0), Some(ChordAction::Menu(MenuCommand::HeaderFooterDialog)));
        assert_eq!(chord_action(LEAD_N, VK_G.0), Some(ChordAction::Menu(MenuCommand::SectionSettings)));
        assert_eq!(chord_action(LEAD_K, VK_N.0), Some(ChordAction::Menu(MenuCommand::NumberBulletDialog)));
        assert_eq!(chord_action(LEAD_K, VK_B.0), Some(ChordAction::Menu(MenuCommand::AddBodyBookmark)));
        assert_eq!(chord_action(LEAD_G, VK_P.0), Some(ChordAction::Menu(MenuCommand::FitPage)));
        assert_eq!(chord_action(LEAD_G, VK_W.0), Some(ChordAction::Menu(MenuCommand::FitWidth)));
        assert_eq!(chord_action(LEAD_G, VK_N.0), Some(ChordAction::Menu(MenuCommand::NextCellFootnote)));
        assert_eq!(chord_action(LEAD_G, VK_C.0), Some(ChordAction::ViewToggle("조판 부호")));
        assert_eq!(chord_action(LEAD_G, VK_T.0), Some(ChordAction::ViewToggle("문단 부호")));
        assert_eq!(chord_action(LEAD_G, VK_L.0), Some(ChordAction::ViewToggle("쪽 윤곽")));
        for existing in [VK_E.0, VK_I.0, VK_M.0, VK_N.0, VK_P.0, VK_T.0] {
            assert_eq!(chord_action(LEAD_N, existing), None);
        }
        assert_eq!(chord_action(LEAD_K, windows::Win32::UI::Input::KeyboardAndMouse::VK_D.0), None);
        assert_eq!(chord_action(LEAD_G, VK_S.0), None);
    }

    #[test]
    fn hangul_help_chords_reach_the_commands_their_menu_rows_run() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_B, VK_D, VK_E, VK_F, VK_H, VK_L, VK_O, VK_R, VK_S, VK_T, VK_U};
        let menu = |command| Some(ChordAction::Menu(command));
        assert_eq!(chord_action(LEAD_N, VK_G.0), menu(MenuCommand::SectionSettings));
        assert_eq!(chord_action(LEAD_N, VK_L.0), Some(ChordAction::List(super::super::window_chrome::LIST_PARAGRAPH_BAND)));
        assert_eq!(chord_action(LEAD_N, VK_B.0), menu(MenuCommand::ShapeTextBox));
        assert_eq!(chord_action(LEAD_N, VK_D.0), menu(MenuCommand::CompatibleDocument));
        assert_eq!(chord_action(LEAD_K, VK_H.0), menu(MenuCommand::InsertHyperlink));
        assert_eq!(chord_action(LEAD_K, VK_R.0), menu(MenuCommand::InsertCrossReference));
        assert_eq!(chord_action(LEAD_K, VK_E.0), menu(MenuCommand::FieldInput));
        assert_eq!(chord_action(LEAD_K, VK_O.0), Some(ChordAction::List(super::super::window_chrome::LIST_OUTLINE_SHAPE)));
        assert_eq!(chord_action(LEAD_K, VK_U.0), menu(MenuCommand::RefreshContents));
        assert_eq!(chord_action(LEAD_K, VK_A.0), menu(MenuCommand::RefreshAllContents));
        // The menu labels already promised these three.
        assert_eq!(chord_action(LEAD_K, VK_T.0), menu(MenuCommand::MarkContentsTitle));
        assert_eq!(chord_action(LEAD_K, VK_S.0), menu(MenuCommand::HideContents));
        assert_eq!(chord_action(LEAD_K, VK_I.0), menu(MenuCommand::IndexMark));
        assert_eq!(chord_action(LEAD_K, VK_F.0), menu(MenuCommand::InsertCalendarStamp));
        // 계산식 (Ctrl+N,F) opens Hangul 2024's 계산식 window.
        assert_eq!(chord_action(LEAD_N, VK_F.0), menu(MenuCommand::TableFormula));
        assert_eq!(chord_action(LEAD_Q, VK_I.0), menu(MenuCommand::DocumentInfo));
        // Documented chords Jueony lacks are taken, so their second key is never typed as text.
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_1, VK_C, VK_K, VK_M, VK_Z};
        assert_eq!(chord_action(LEAD_K, VK_C.0), menu(MenuCommand::InsertCalendarCode));
        // 쉬운 책갈피: Ctrl+K,1~0 위치 기억, Ctrl+Q,1~0 기억된 위치로. 0은 열째 칸이다.
        assert_eq!(chord_action(LEAD_K, VK_1.0), Some(ChordAction::QuickBookmark { slot: 0, go: false }));
        assert_eq!(chord_action(LEAD_Q, VK_1.0), Some(ChordAction::QuickBookmark { slot: 0, go: true }));
        assert_eq!(chord_action(LEAD_K, windows::Win32::UI::Input::KeyboardAndMouse::VK_0.0), Some(ChordAction::QuickBookmark { slot: 9, go: false }));
        assert_eq!(chord_action(LEAD_Q, windows::Win32::UI::Input::KeyboardAndMouse::VK_9.0), Some(ChordAction::QuickBookmark { slot: 8, go: true }));
        assert_eq!(chord_action(LEAD_N, VK_1.0), None, "Ctrl+N,1 is not a quick bookmark");
        assert_eq!(chord_action(LEAD_Q, VK_B.0), menu(MenuCommand::HyperlinkBack));
        assert_eq!(chord_action(LEAD_Q, VK_R.0), menu(MenuCommand::HyperlinkForward));
        // 캡션 넣기 is a feature now, with or without a target (no target gives a notice, not "missing").
        assert_eq!(chord_action(LEAD_N, VK_C.0), Some(ChordAction::TableCaption));
        // Features Jueony has since gained are never reported as missing.
        for (lead, key) in [(LEAD_N, VK_C.0), (LEAD_Q, VK_B.0), (LEAD_Q, VK_R.0), (LEAD_N, VK_L.0), (LEAD_K, VK_R.0)] {
            assert_eq!(missing_chord(lead, key), None, "{lead:#x},{key:#x} is a Jueony feature now");
            assert!(!matches!(chord_action(lead, key), Some(ChordAction::Missing(_)) | None), "{lead:#x},{key:#x}");
        }
        assert_eq!(chord_action(LEAD_N, VK_K.0), Some(ChordAction::List(super::super::window_chrome::LIST_EDIT_OBJECT)));
        assert_eq!(chord_action(LEAD_K, VK_M.0), menu(MenuCommand::InsertMailMergeField));
        assert_eq!(chord_action(LEAD_G, VK_Z.0), menu(MenuCommand::FullScreen));
        assert_eq!(chord_action(LEAD_G, windows::Win32::UI::Input::KeyboardAndMouse::VK_Q.0), menu(MenuCommand::ActualSize));
        let system = WM_SYSKEYDOWN;
        assert_eq!(hangul_alias(system, VK_Z.0, false, true, true), Some(HangulAlias::LineSpacing(10)));
        assert_eq!(hangul_alias(system, VK_A.0, false, true, true), Some(HangulAlias::LineSpacing(-10)));
        assert_eq!(hangul_alias(WM_KEYDOWN, windows::Win32::UI::Input::KeyboardAndMouse::VK_Q.0, true, false, true),
            Some(HangulAlias::LineSpacing(-10)));
        assert_eq!(hangul_alias(system, windows::Win32::UI::Input::KeyboardAndMouse::VK_G.0, false, true, false),
            Some(HangulAlias::Menu(MenuCommand::GoTo)));
        assert_eq!(hangul_alias(system, windows::Win32::UI::Input::KeyboardAndMouse::VK_Y.0, false, true, false),
            Some(HangulAlias::DeleteToLineEnd));
        // 문단 번호·글머리표 적용/해제 and 새 번호로 시작 act straight away, as in Hangul.
        use crate::preview::BodyList;
        assert_eq!(hangul_alias(WM_KEYDOWN, VK_INSERT.0, true, false, true), Some(HangulAlias::ListToggle(BodyList::Numbering)));
        assert_eq!(hangul_alias(system, VK_INSERT.0, false, true, true), Some(HangulAlias::RestartNumbering));
        assert_eq!(hangul_alias(WM_KEYDOWN, VK_DELETE.0, true, false, true), Some(HangulAlias::ListToggle(BodyList::Bullet)));
        // Ctrl+Insert is 개요 적용/해제; the router leaves it to 복사하기 when a block or object is chosen.
        assert_eq!(hangul_alias(WM_KEYDOWN, VK_INSERT.0, true, false, false), Some(HangulAlias::OutlineToggle));
        // 한 줄 지우기 (Ctrl+Y); 다시 실행 is Ctrl+Shift+Z, which stays with the history key.
        assert_eq!(hangul_alias(WM_KEYDOWN, windows::Win32::UI::Input::KeyboardAndMouse::VK_Y.0, true, false, false), Some(HangulAlias::DeleteLine));
        assert_eq!(hangul_alias(WM_KEYDOWN, VK_Z.0, true, false, true), None);
        assert_eq!(hangul_alias(system, VK_UP.0, false, true, true), Some(HangulAlias::MoveParagraph(false)));
        assert_eq!(hangul_alias(system, VK_DOWN.0, false, true, true), Some(HangulAlias::MoveParagraph(true)));
        assert_eq!(chord_action(LEAD_Q, VK_D.0), menu(MenuCommand::DocumentInfo));
        // Ctrl+Q,F·A·L stay with the find prefix.
        for find in [VK_F.0, VK_A.0, VK_L.0] {
            assert_eq!(chord_action(LEAD_Q, find), None);
        }
        let down = WM_KEYDOWN;
        assert_eq!(hangul_alias(down, VK_N.0, true, true, false), Some(HangulAlias::Menu(MenuCommand::DocumentMadang)));
        assert_eq!(hangul_alias(down, windows::Win32::UI::Input::KeyboardAndMouse::VK_F3.0, true, false, false),
            Some(HangulAlias::Menu(MenuCommand::InputHelperPhrases)));
        assert_eq!(hangul_alias(down, windows::Win32::UI::Input::KeyboardAndMouse::VK_F3.0, false, false, false), None,
            "plain F3 stays the block key");
    }

    #[test]
    fn hangul_view_and_dictionary_keys_reach_their_windows() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_M, VK_P, VK_Z};
        let menu = |command| Some(ChordAction::Menu(command));
        assert_eq!(chord_action(LEAD_G, VK_Z.0), menu(MenuCommand::FullScreen));
        assert_eq!(chord_action(LEAD_K, VK_P.0), menu(MenuCommand::RunPresentation));
        assert_eq!(chord_action(LEAD_W, VK_M.0), menu(MenuCommand::MinimizeAllWindows));
        assert_eq!(chord_action(LEAD_W, VK_N.0), menu(MenuCommand::NextSplitPane));
        // 편집 화면 나누기: 가로로 나누기 (Ctrl+W,H) and 세로로 나누기 (Ctrl+W,V), as Hangul's help lists them.
        assert_eq!(chord_action(LEAD_W, windows::Win32::UI::Input::KeyboardAndMouse::VK_H.0), menu(MenuCommand::SplitHorizontal));
        assert_eq!(chord_action(LEAD_W, windows::Win32::UI::Input::KeyboardAndMouse::VK_V.0), menu(MenuCommand::SplitVertical));
        // 필드 그룹 (Ctrl+G,R / Ctrl+G,D) belongs to XML 서식 documents, which Jueony does not have.
        assert_eq!(chord_action(LEAD_G, windows::Win32::UI::Input::KeyboardAndMouse::VK_R.0), Some(ChordAction::Missing("필드 그룹")));
        assert_eq!(chord_action(LEAD_G, windows::Win32::UI::Input::KeyboardAndMouse::VK_D.0), Some(ChordAction::Missing("필드 그룹")));
        assert_eq!(chord_action(LEAD_W, VK_S.0), None, "Ctrl+W then another key closes the tab and types the key");
        let alias = |command| Some(HangulAlias::Menu(command));
        let (down, system) = (WM_KEYDOWN, WM_SYSKEYDOWN);
        assert_eq!(hangul_alias(down, VK_F9.0, false, false, true), alias(MenuCommand::HanjaDictionary));
        assert_eq!(hangul_alias(down, VK_F6.0, false, false, true), alias(MenuCommand::HancomDictionary));
        assert_eq!(hangul_alias(down, VK_F12.0, false, false, false), alias(MenuCommand::HancomDictionary));
        assert_eq!(hangul_alias(down, VK_F12.0, true, false, false), alias(MenuCommand::Thesaurus));
        assert_eq!(hangul_alias(system, VK_F1.0, false, true, false), alias(MenuCommand::ShowKeyboardLayout));
        assert_eq!(hangul_alias(system, VK_F2.0, false, true, false), alias(MenuCommand::ChangeKeyboardLayout));
        assert_eq!(hangul_alias(system, VK_F9.0, false, true, false), alias(MenuCommand::ConvertToHangul));
        assert_eq!(hangul_alias(system, VK_F9.0, false, true, true), alias(MenuCommand::ConvertChinese));
        assert_eq!(MenuCommand::from_window_message(WPARAM(MenuCommand::ConvertChinese as usize), LPARAM(0)), Some(MenuCommand::ConvertChinese));
        assert!((2760..=2764).contains(&(MenuCommand::ConvertChinese as usize)));
        assert!(crate::hangul_command_map::activation_for(MenuCommand::ConvertChinese).is_some());
        // The neighbouring keys keep their meaning: F9 한자로 바꾸기, F6 스타일, Ctrl+Shift+F6 문서 집중 보기.
        assert_eq!(hangul_alias(down, VK_F9.0, false, false, false), None);
        assert_eq!(hangul_alias(down, VK_F6.0, false, false, false), None);
        assert_eq!(hangul_alias(down, VK_F6.0, true, false, true), None);
        assert_eq!(hangul_alias(down, VK_F9.0, true, false, true), None);
        for command in [
            MenuCommand::FullScreen, MenuCommand::MinimizeAllWindows, MenuCommand::RunPresentation, MenuCommand::HanjaDictionary,
            MenuCommand::HancomDictionary, MenuCommand::Thesaurus, MenuCommand::ShowKeyboardLayout, MenuCommand::ChangeKeyboardLayout,
            MenuCommand::ConvertToHangul,
        ] {
            assert!((2610..=2629).contains(&(command as usize)), "{command:?} is outside its id range");
            assert_eq!(MenuCommand::from_window_message(WPARAM(command as usize), LPARAM(0)), Some(command));
            assert!(crate::hangul_command_map::activation_for(command).is_some(), "{command:?} has no Hangul row");
        }
    }

    #[test]
    fn n021_caret_history_records_every_caret_change_and_walks_both_directions() {
        let document = jueony_editor_native::open().create_document().unwrap().document;
        let version = DocumentVersion { document, revision: 0 };
        let at = |section, index, byte| CaretMark {
            owner: 1, document,
            position: StoryPosition {
                paragraph: jueony_editor_native::DocumentSourceLocation::Body(jueony_editor_native::Paragraph { section, index }),
                byte,
            },
        };
        let seen = |mark| Some(ObservedCaret { mark, version, block: false });
        let none = |_| Vec::new();
        // 한글 2024(12-13): ↓ 세 번 뒤 Ctrl+=는 한 줄씩 되짚는다(1→2→3→4, 다시 3, 2, 1).
        let mut history = CaretHistory::default();
        for index in 1..=4 {
            history.observe(seen(at(0, index, 2)), none);
        }
        let mut current = at(0, 4, 2);
        for expected in [3, 2, 1] {
            current = history.step(current, true).unwrap();
            assert_eq!(current, at(0, expected, 2));
            history.observe(seen(current), none);
        }
        assert_eq!(history.step(current, true), None);
        assert_eq!(history.step(current, false), Some(at(0, 2, 2)), "Ctrl+Shift+= walks forward one step");

        // 글자 입력도 하나씩 기록한다(1,2에서 세 글자 → 되짚기 1,4, 1,3, 1,2). 같은 자리는 쌓지 않는다.
        let mut history = CaretHistory::default();
        for byte in [2, 2, 3, 4, 5] {
            history.observe(seen(at(0, 1, byte)), none);
        }
        assert_eq!(history.back, [at(0, 1, 2), at(0, 1, 3), at(0, 1, 4)]);

        let mut history = CaretHistory::default();
        history.observe(seen(at(0, 1, 0)), none);
        history.observe(seen(at(0, 9, 2)), none);
        history.observe(seen(at(1, 0, 0)), none);
        assert_eq!(history.back, [at(0, 1, 0), at(0, 9, 2)]);
        let current = at(1, 0, 0);
        assert_eq!(history.step(current, true), Some(at(0, 9, 2)));
        assert_eq!(history.forward, [current]);
        assert_eq!(history.step(at(0, 9, 2), false), Some(current));
        let other = CaretMark { owner: 2, ..current };
        assert_eq!(history.step(other, true), None, "another window has its own positions");
        history.observe(seen(at(0, 20, 0)), none);
        assert!(history.forward.is_empty(), "a new jump clears the forward list");
        for index in 0..(CARET_HISTORY_LIMIT + 8) {
            history.observe(seen(at(2, index * 3, 0)), none);
        }
        assert_eq!(history.back.len(), CARET_HISTORY_LIMIT);
    }

    /// A document's journal for `CaretHistory::observe`: the changes made after a revision.
    struct Journal(Vec<(u64, TextChange)>);

    impl Journal {
        fn since(&self, since: DocumentVersion) -> Vec<TextChange> {
            self.0.iter().filter(|(revision, _)| *revision > since.revision).map(|(_, change)| *change).collect()
        }
    }

    #[test]
    fn n021_caret_history_follows_edits_as_hangul_does() {
        use jueony_editor_native::{CellParagraph, DocumentSourceLocation, Paragraph, TableAddress};
        let document = jueony_editor_native::open().create_document().unwrap().document;
        let body = |index, byte| StoryPosition { paragraph: DocumentSourceLocation::Body(Paragraph { section: 0, index }), byte };
        let at = |index, byte| CaretMark { owner: 1, document, position: body(index, byte) };
        let seen = |mark, revision| Some(ObservedCaret { mark, version: DocumentVersion { document, revision }, block: false });
        let typed = |index, byte, length| TextChange::in_paragraph(body(index, 0).paragraph, byte..byte, length);
        let deleted = |index, bytes: std::ops::Range<usize>| TextChange::in_paragraph(body(index, 0).paragraph, bytes, 0);
        let join = |index, length| TextChange {
            start: body(index, length), removed_end: body(index + 1, 0), inserted_end: body(index, length),
            removed_breaks_first: true, inserted_breaks_first: false,
        };
        let backs = |history: &CaretHistory| history.back.iter().rev().map(|mark| mark.position).collect::<Vec<_>>();

        // 한글 2024(12-13, 실제 키): 3,5와 1,8을 기록하고 Home 뒤 "12"를 치면 Ctrl+=는 1,1, 1,0, 1,10(옮겨진 1,8), 3,5.
        let mut journal = Journal(Vec::new());
        let mut history = CaretHistory::default();
        for (mark, revision) in [(at(3, 5), 0), (at(1, 8), 0), (at(1, 0), 0)] {
            history.observe(seen(mark, revision), |since| journal.since(since));
        }
        journal.0.push((1, typed(1, 0, 1)));
        history.observe(seen(at(1, 1), 1), |since| journal.since(since));
        journal.0.push((2, typed(1, 1, 1)));
        history.observe(seen(at(1, 2), 2), |since| journal.since(since));
        assert_eq!(backs(&history), [body(1, 1), body(1, 0), body(1, 10), body(3, 5)]);
        // 되돌리면(두 글자를 다시 지우면) 1,10은 1,8로, 1,1은 1,0으로 돌아간다.
        journal.0.push((3, typed(1, 0, 2).inverse()));
        history.observe(seen(at(1, 0), 3), |since| journal.since(since));
        assert_eq!(backs(&history), [body(1, 0), body(1, 0), body(1, 8), body(3, 5)]);

        // Home 뒤 블록 없는 Delete: 1,8은 1,7로, 지운 자리는 두 번 쌓인다(Ctrl+= 1,0, 1,0, 1,7, 3,5).
        let mut journal = Journal(Vec::new());
        let mut history = CaretHistory::default();
        for mark in [at(3, 5), at(1, 8), at(1, 0)] {
            history.observe(seen(mark, 0), |since| journal.since(since));
        }
        history.note_key(Some(true));
        journal.0.push((1, deleted(1, 0..1)));
        history.observe(seen(at(1, 0), 1), |since| journal.since(since));
        assert_eq!(backs(&history), [body(1, 0), body(1, 0), body(1, 7), body(3, 5)]);

        // 1,10에서 Delete로 다음 문단을 붙이면 네 번, 2,0에서 Backspace로 붙이면 두 번 쌓인다. 2,6은 1,16으로.
        for (forward, caret, count) in [(true, at(1, 10), 4), (false, at(2, 0), 2)] {
            let mut journal = Journal(Vec::new());
            let mut history = CaretHistory::default();
            for mark in [at(2, 6), at(1, 8), caret] {
                history.observe(seen(mark, 0), |since| journal.since(since));
            }
            history.note_key(Some(forward));
            journal.0.push((1, join(1, 10)));
            history.observe(seen(at(1, 10), 1), |since| journal.since(since));
            let mut expected = vec![body(1, 10); count];
            expected.extend([body(1, 8), body(1, 16)]);
            assert_eq!(backs(&history)[..count + 2].to_vec(), expected, "forward {forward}");
        }

        // Enter는 자리를 쌓지 않고, 나눈 자리 뒤는 새 문단으로 간다(1,8 → 2,4).
        let mut journal = Journal(Vec::new());
        let mut history = CaretHistory::default();
        for mark in [at(1, 8), at(1, 4)] {
            history.observe(seen(mark, 0), |since| journal.since(since));
        }
        journal.0.push((1, TextChange {
            start: body(1, 4), removed_end: body(1, 4), inserted_end: body(2, 0),
            removed_breaks_first: false, inserted_breaks_first: true,
        }));
        history.observe(seen(at(2, 0), 1), |since| journal.since(since));
        assert_eq!(backs(&history), [body(2, 4)]);

        // 블록(1,3~2,3)을 지우면 아무것도 쌓지 않고 3,5는 2,5로 간다.
        let mut journal = Journal(Vec::new());
        let mut history = CaretHistory::default();
        history.observe(seen(at(3, 5), 0), |since| journal.since(since));
        history.observe(Some(ObservedCaret { mark: at(2, 3), version: DocumentVersion { document, revision: 0 }, block: true }), |since| journal.since(since));
        history.note_key(Some(true));
        journal.0.push((1, TextChange {
            start: body(1, 3), removed_end: body(2, 3), inserted_end: body(1, 3),
            removed_breaks_first: false, inserted_breaks_first: false,
        }));
        history.observe(seen(at(1, 3), 1), |since| journal.since(since));
        assert_eq!(backs(&history), [body(2, 5)]);

        // 표 셀 안의 자리도 쌓이고 그 셀의 입력을 따라간다(한글: 셀에서 5, 6을 치면 2,0,4·2,0,5가 쌓인다).
        let table = TableAddress { anchor: Paragraph { section: 0, index: 2 }, control: 0 };
        let cell = |byte| StoryPosition {
            paragraph: DocumentSourceLocation::Cell(CellParagraph { table, row: 0, column: 0, paragraph: 0 }), byte,
        };
        let in_cell = |byte| CaretMark { owner: 1, document, position: cell(byte) };
        let mut journal = Journal(Vec::new());
        let mut history = CaretHistory::default();
        for mark in [at(1, 8), in_cell(4), in_cell(2)] {
            history.observe(seen(mark, 0), |since| journal.since(since));
        }
        journal.0.push((1, TextChange::in_paragraph(cell(0).paragraph, 2..2, 1)));
        history.observe(seen(in_cell(3), 1), |since| journal.since(since));
        assert_eq!(backs(&history), [cell(2), cell(5), body(1, 8)]);
    }

    #[test]
    fn n021_chord_expires_by_message_time_across_the_tick_wrap() {
        let started = Instant::now();
        let lead = u32::MAX - 100;
        assert!(!chord_expired(lead, started, u32::MAX));
        assert!(!chord_expired(lead, started, 398));
        assert!(chord_expired(lead, started, 399));
        // 시각 없는 합성 메시지는 방금 시작한 대기를 만료하지 않는다.
        assert!(!chord_expired(0, started, 1_000));
        assert!(chord_expired(0, started - Duration::from_millis(u64::from(CHORD_MS)), 1_000));
    }
}
