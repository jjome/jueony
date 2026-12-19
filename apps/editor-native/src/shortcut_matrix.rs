//! 본문·표·특수 영역의 단축키 동작표 (N021).
//!
//! 각 행은 한 단축키가 편집 영역마다 어떻게 처리되는지 기록한다. 단축키 일람 창과
//! 검수 시험이 같은 표를 읽는다.

use crate::document_menu::MenuCommand;

/// 단축키를 받는 편집 영역.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum KeyArea {
    /// 일반 본문의 캐럿이나 선택.
    Body,
    /// 표 셀 안의 캐럿.
    TableCell,
    /// F5 셀 블록.
    CellBlock,
    /// 그림, 수식, 글상자, 사각형 선택.
    Object,
    /// F2로 들어간 글상자 캐럿 편집.
    TextBoxCaret,
    /// 여러 구역 읽기 선택과 읽기 전용 개체 보기.
    ReadOnlyView,
    /// 머리말·꼬리말·각주·미주·캡션·메모를 편집하는 창.
    StoryDialog,
}

pub(crate) const KEY_AREAS: [KeyArea; 7] = [
    KeyArea::Body, KeyArea::TableCell, KeyArea::CellBlock, KeyArea::Object,
    KeyArea::TextBoxCaret, KeyArea::ReadOnlyView, KeyArea::StoryDialog,
];

impl KeyArea {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Body => "본문",
            Self::TableCell => "표 셀",
            Self::CellBlock => "셀 블록",
            Self::Object => "개체 선택",
            Self::TextBoxCaret => "글상자 캐럿",
            Self::ReadOnlyView => "읽기 선택",
            Self::StoryDialog => "머리말·각주 창",
        }
    }
}

/// 한 영역에서 단축키가 내는 결과.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum KeyEffect {
    /// 명령을 실행한다. 대상이 지원 범위 밖이면 명령이 알림을 낸다.
    Runs,
    /// 키를 받지 않거나 받아도 문서를 바꾸지 않는다.
    Refuses,
    /// 명령으로 받지 않고 글자 입력이나 Windows 기본 동작으로 넘긴다.
    Passes,
    /// 창의 입력란이 같은 동작을 직접 처리한다.
    Control,
}

impl KeyEffect {
    pub(crate) const fn mark(self) -> &'static str {
        match self {
            Self::Runs => "실행",
            Self::Refuses => "거절",
            Self::Passes => "입력",
            Self::Control => "입력란",
        }
    }
}

/// 한글 2024 기본 글자판과의 관계.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HangulParity {
    /// 한글과 같은 키가 같은 기능을 실행한다.
    Same,
    /// 한글에는 없는 Jueony 키다.
    JueonyOnly,
    /// 한글에서는 같은 키가 다른 기능이다. `note`가 차이를 적는다.
    Differs,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShortcutRow {
    pub(crate) keys: &'static str,
    pub(crate) action: &'static str,
    /// 같은 기능의 메뉴 명령. 메뉴 없이 키로만 실행하면 `None`.
    pub(crate) command: Option<MenuCommand>,
    pub(crate) parity: HangulParity,
    /// `KEY_AREAS` 순서의 영역별 결과.
    pub(crate) effects: [KeyEffect; 7],
    pub(crate) note: &'static str,
}

impl ShortcutRow {
    #[cfg(test)]
    pub(crate) fn effect(&self, area: KeyArea) -> KeyEffect {
        self.effects[KEY_AREAS.iter().position(|candidate| *candidate == area).unwrap_or(0)]
    }
}

const R: KeyEffect = KeyEffect::Runs;
const X: KeyEffect = KeyEffect::Refuses;
const P: KeyEffect = KeyEffect::Passes;
const D: KeyEffect = KeyEffect::Control;

use HangulParity::{Differs, JueonyOnly, Same};
use MenuCommand as M;

const fn row(
    keys: &'static str, action: &'static str, command: Option<MenuCommand>, parity: HangulParity,
    effects: [KeyEffect; 7], note: &'static str,
) -> ShortcutRow {
    ShortcutRow { keys, action, command, parity, effects, note }
}

/// 열 순서: 본문, 표 셀, 셀 블록, 개체 선택, 글상자 캐럿, 읽기 선택, 머리말·각주 창.
pub(crate) const SHORTCUT_MATRIX: &[ShortcutRow] = &[
    // 파일과 창
    row("Alt+N", "새 문서(새 창)", Some(M::NewWindow), Same, [R, R, R, R, X, R, X],
        "한글처럼 지금 창은 그대로 두고 새 Jueony 창에 빈 문서를 연다."),
    row("Ctrl+N", "현재 탭에 새 문서", Some(M::New), Differs, [R, R, R, R, X, R, X],
        "한글의 Ctrl+N은 연속키의 앞 키다. Jueony는 0.5초 안에 둘째 키가 없으면 현재 탭의 문서를 새 문서로 바꾼다(저장 여부를 묻는다)."),
    row("Ctrl+Alt+T", "새 문서 탭", Some(M::NewTab), Same, [R, R, R, R, X, R, X], "Ctrl+T는 한글처럼 한 단어 지우기다."),
    row("Alt+O", "열기", Some(M::Open), Same, [R, R, R, R, X, R, X], ""),
    row("Ctrl+O", "문서 끼워 넣기", Some(M::InsertDocument), Same, [R, X, X, X, X, X, X], "구역이 하나이고 본문·표·그림만 있는 HWP·HWPX 문서를 캐럿 자리에 넣는다."),
    row("Alt+S / Ctrl+S", "저장", Some(M::Save), Same, [R, R, R, R, R, R, X], ""),
    row("Alt+V / Ctrl+Shift+S", "새 이름으로 저장", Some(M::SaveAs), Same, [R, R, R, R, R, R, X],
        "표 셀 미주 읽기 창은 Alt+V를 따로 받는다."),
    row("Alt+P / Ctrl+P", "인쇄", Some(M::Print), Same, [R, R, R, R, X, R, X], ""),
    row("Ctrl+F4", "현재 문서 탭 닫기", Some(M::CloseTab), Same, [R, R, R, R, X, R, X], ""),
    row("Ctrl+W", "현재 문서 탭 닫기", Some(M::CloseTab), Differs, [R, R, R, R, X, R, X],
        "한글의 Ctrl+W는 연속키의 앞 키다(Ctrl+W,M 모두 아이콘으로). Jueony는 0.5초 안에 둘째 키가 없으면 탭을 닫는다."),
    row("Ctrl+W,M", "모두 아이콘으로", Some(M::MinimizeAllWindows), Same, [R, R, R, R, X, R, X],
        "Alt+N으로 연 다른 Jueony 창도 함께 작업 표시줄로 내린다."),
    row("Ctrl+W,H / Ctrl+W,V", "편집 화면 가로로·세로로 나누기", Some(M::SplitHorizontal), Same, [R, R, R, R, X, R, X],
        "나뉜 화면은 휠로 따로 스크롤한다. 나뉜 화면 사이 이동(Ctrl+W,N)은 아직 없다."),
    row("Alt+X", "창 닫기", Some(M::Close), Same, [R, R, R, R, P, R, X], ""),
    row("F7", "용지 설정 · 셀 블록에서 칸 전체 블록", Some(M::PageSetup), Same, [R, R, R, R, X, X, X],
        "최상위 표 셀 블록에서는 칸 전체 블록(F7)으로 쓴다."),
    row("F8", "셀 블록에서 줄 전체 블록", Some(M::SelectBlockRows), Same, [X, X, R, X, X, X, X], ""),
    row("F9", "한자로 바꾸기", Some(M::ConvertHanja), Same, [R, X, X, X, X, X, X],
        "캐럿 앞 낱말(등록 단어, 사전 낱말)을 먼저, 없으면 한 글자를 바꾼다. 바꿀 것이 없으면 한글처럼 오류 상자를 띄운다."),
    row("Alt+F9", "한글로 바꾸기", Some(M::ConvertToHangul), Same, [R, X, X, X, X, X, X],
        "본문 블록의 한자를 한글로(또는 漢字(한글)로), 구결을 한글로 바꾼다. 음이 여럿인 한자는 한글처럼 하나씩 물어본다."),
    row("Alt+Shift+F9", "간체/번체 바꾸기", Some(M::ConvertChinese), Same, [R, X, X, X, X, X, X],
        "본문 블록의 중국어 간체를 번체로, 또는 번체를 간체로 한 글자씩 바꾼다(Windows 변환에 한글과 다른 글자를 고쳐 씀)."),
    row("Alt+Shift+H", "스크립트 매크로 정의", Some(M::DefineKeyMacro), Same, [R, X, X, X, X, X, X],
        "22칸 가운데 하나를 골라 그 뒤 누르는 키를 Alt+Shift+X까지 기록한다(키 매크로)."),
    row("Alt+Shift+L", "매크로 실행", Some(M::RunKeyMacro), Same, [R, X, X, X, X, X, X],
        "고른 칸을 반복 횟수만큼 실행한다. Alt+1…0·-, Alt+Shift+1…0·-는 그 칸을 바로 실행한다."),
    row("Alt+Shift+X", "스크립트 매크로 중지", Some(M::StopKeyMacro), Same, [R, X, X, X, X, X, X], "정의 중인 매크로를 끝내고 저장한다."),
    row("Ctrl+N,O", "OLE 개체 삽입", Some(M::InsertOleObject), Same, [R, X, X, X, X, X, X],
        "한글처럼 Windows 개체 삽입 창을 띄우고, 만든 개체를 캐럿 자리에 글자처럼 넣는다."),
    row("Ctrl+K,M", "메일 머지 필드 넣기", Some(M::InsertMailMergeField), Same, [R, X, X, X, X, X, X],
        "한글처럼 주소록 필드 선택하기·필드 만들기 두 탭에서 주소록 필드나 이름으로 필드를 넣고 {{이름}}을 보인다."),
    row("Alt+M", "메일 머지 만들기", Some(M::MakeMailMerge), Same, [R, X, X, X, X, X, X],
        "한글 자료 파일이나 CSV 파일의 레코드마다 문서를 채워 화면(새 문서)이나 HWPX 파일로 낸다."),
    row("Ctrl+F9", "한자 부수/총획수로 입력", Some(M::InputHanjaByRadical), Same, [R, X, X, X, X, X, X],
        "부수와 나머지 획수, 또는 총획수로 한자를 찾아 넣는다(Unihan 자료)."),
    row("Ctrl+Shift+F9", "한자 새김 입력", Some(M::InputHanjaByMeaning), Same, [R, X, X, X, X, X, X],
        "하늘천처럼 뜻과 음을 붙여 써서 한자를 넣는다(libhangul 자료)."),
    row("Ctrl+Alt+F9", "한자 단어 등록", Some(M::RegisterHanjaWord), Same, [R, X, X, X, X, X, X],
        "캐럿 앞 한글 낱말과 한자를 등록하고 한자로 바꾸기가 쓸 바꾸기 방식을 정한다."),
    // 편집
    row("Ctrl+Z", "실행 취소", Some(M::Undo), Same, [R, R, R, R, R, X, D], ""),
    row("Ctrl+Shift+Z", "다시 실행", Some(M::Redo), Same, [R, R, R, R, X, X, X], ""),
    row("Ctrl+X / Shift+Delete", "잘라내기", Some(M::Cut), Same, [R, R, R, R, X, X, D], ""),
    row("Ctrl+C / Ctrl+Insert", "복사", Some(M::Copy), Same, [R, R, R, R, X, R, D],
        "셀 블록은 표 전체 선택만 복사한다. 블록이나 개체 없이 본문에서 누른 Ctrl+Insert는 한글처럼 개요 적용/해제다."),
    row("Ctrl+V / Shift+Insert", "붙여넣기", Some(M::Paste), Same, [R, R, X, R, X, X, D], ""),
    row("Ctrl+Alt+V", "골라 붙이기", Some(M::PasteChoice), Same, [R, X, X, X, X, X, X],
        "한글처럼 클립보드가 비어 있으면 창을 열지 않는다."),
    row("Ctrl+E / Delete", "지우기", Some(M::DeleteSelection), Same, [R, R, R, R, R, X, D],
        "글상자 캐럿과 입력란은 Delete만 받는다. 블록 없이 누른 Ctrl+E는 한글처럼 아무것도 지우지 않는다."),
    row("Alt+Y", "줄 뒤 지우기", None, Same, [R, X, X, X, X, X, D], ""),
    row("Ctrl+Y", "한 줄 지우기", None, Same, [R, X, X, X, X, X, X],
        "캐럿이 있는 줄을 문단 나눔째 지우고 아랫줄의 처음에 캐럿을 둔다. 마지막 줄은 글자만 지운다. 다시 실행은 Ctrl+Shift+Z다."),
    row("Alt+Shift+← / Alt+Shift+→", "낱말 이동(문단 나눔 포함)", None, Same, [R, X, X, X, X, X, D], ""),
    row("Alt+Shift+↑ / Alt+Shift+↓", "문단 위·아래로 이동", None, Same, [R, X, X, X, X, X, X],
        "옮긴 문단을 블록으로 남긴다. 문단의 글자를 바꿔 넣으므로 문단 모양은 제자리에 남는다."),
    row("Shift+Enter", "강제 줄 나누기", None, Same, [R, X, X, X, X, X, D], "같은 문단 안에서 줄을 바꾼다."),
    row("F4", "칸 단위 블록", None, Same, [R, X, X, X, X, X, X],
        "캐럿에서 사각형 블록을 시작한다. ←→로 넓히고 ↑↓로 다음 줄까지 늘리며, Delete·Backspace는 줄마다 블록 부분만 지우고 Alt+C는 복사한 모양을 붙인다."),
    row("왼쪽 Shift+SpaceBar", "한/영 자판 전환", None, Same, [R, X, X, X, X, X, X],
        "한국어 입력기일 때 Jueony 입력에만 한글·영문 모드를 바꾼다. 오른쪽 Shift+SpaceBar(3, 4 글자판)는 Windows가 앱별 배열 전환을 주지 않아 빈칸을 넣는다."),
    row("Alt+Shift+Z / Ctrl+Shift+W / Alt+Shift+A / Ctrl+Shift+Q", "줄 간격 넓게·좁게(10%)", None, Same, [R, X, X, X, X, X, X],
        "0%~500% 안에서 바꾼다. 업무와 채팅 관리는 메뉴로 연다."),
    row("Ctrl+Backspace / Ctrl+Delete / Ctrl+T", "앞·뒤 낱말 지우기", None, Same, [R, R, X, X, X, X, D],
        "Ctrl+T는 한글의 한 단어 지우기로 Ctrl+Delete와 같다. 블록이 있으면 블록을 지운다."),
    row("Ctrl+A", "전체 선택", Some(M::SelectAllBody), Same, [R, X, X, X, X, R, D], ""),
    row("F3", "블록 설정·확대", Some(M::ExpandBlockSelection), Same, [R, R, X, X, X, X, X], "한글처럼 처음에는 블록을 시작하고, 다시 누르면 낱말, 문단, 문서 전체 순서로 넓힌다."),
    row("F5", "셀 블록", Some(M::ToggleCellBlock), Same, [X, R, R, X, X, X, X], ""),
    row("Esc", "블록·개체 선택·읽기 선택 해제", None, Same, [R, P, P, R, R, R, D], ""),
    row("Ctrl+Q,F / Ctrl+F", "찾기", Some(M::Find), Same, [R, R, R, R, X, R, X],
        "Ctrl+Q,F는 찾기 창을, Ctrl+F는 한글의 탐색 작업 창처럼 오른쪽 찾기 창을 연다."),
    row("Ctrl+F2 / Ctrl+Q,A / Ctrl+H", "바꾸기", Some(M::Replace), Same, [R, R, R, R, X, X, X], ""),
    row("Ctrl+L / Ctrl+Q,L", "다음 찾기", Some(M::FindNext), Same, [R, R, R, R, X, X, X], "Ctrl+Q,L은 반대 방향으로 찾는다."),
    // 글자와 문단
    row("Ctrl+B / Ctrl+I / Ctrl+U", "굵게·기울임·밑줄", Some(M::Bold), Same, [R, R, X, X, X, X, X], ""),
    row("Alt+Shift+P / Alt+Shift+S", "위 첨자·아래 첨자", Some(M::BodySuperscript), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+Alt+A", "첨자 순환", None, JueonyOnly, [R, X, X, X, X, X, X], ""),
    row("Ctrl+] / Ctrl+[ / Alt+Shift+E / Alt+Shift+R", "글자 크게·작게", Some(M::BodySizeLarger), Same, [R, X, X, X, X, X, X], ""),
    row("Alt+Shift+F / Alt+Shift+G", "다음·이전 글꼴", None, Same, [R, X, X, X, X, X, X], ""),
    row("Alt+Shift+C", "보통 모양", Some(M::NormalCharacterShape), Same, [R, X, X, X, X, X, X],
        "한 문단 선택의 진하게·기울임·밑줄·취소선·첨자를 끈다."),
    row("Alt+C", "모양 복사·적용", Some(M::CaptureBodyFormat), Same, [R, X, X, X, P, X, X],
        "선택이 없으면 복사하고, 선택이 있으면 적용 확인을 연다."),
    row("Ctrl+1~0", "문단 스타일 적용", Some(M::ParagraphStyle), Same, [R, X, X, X, X, X, X],
        "읽기 선택에서는 Ctrl+0과 Ctrl+1이 쪽 맞춤과 실제 크기다."),
    row("Ctrl+Shift+L / Ctrl+Shift+C / Ctrl+Shift+R / Ctrl+Shift+M / Ctrl+Shift+T", "왼쪽·가운데·오른쪽·양쪽·배분 정렬", Some(M::ParagraphLeft), Same, [R, R, X, X, X, X, X],
        "AI 요청과 수정 제안은 메뉴로 연다. AI 요청이 진행 중이면 Ctrl+Shift+M은 그 요청을 취소한다. 표 셀은 캐럿이 있는 셀의 첫 문단에 왼쪽·가운데·오른쪽만 적용하고 양쪽·배분은 알림만 낸다."),
    row("Ctrl+F5~F8 / Ctrl+Alt+F5~F8 / Ctrl+Shift+E·G·D·F·O·I", "문단 여백·첫 줄", None, Same, [R, R, X, X, X, X, X],
        "PDF 내보내기는 메뉴로 연다."),
    row("Ctrl+K,N", "문단 번호 모양", Some(M::NumberBulletDialog), Same, [R, X, X, X, X, X, X],
        "글머리표 및 문단 번호 창을 문단 번호 탭으로 연다."),
    // 입력
    row("Ctrl+N,T", "표 만들기 · 셀 안에서 표 안에 표 만들기", Some(M::InsertTable), Same, [R, R, X, X, X, X, X],
        "셀 안에서는 한글처럼 표 만들기 창을 열고, 캐럿 자리에서 셀 문단을 나눠 새 표를 그 사이에 넣는다(빈 셀은 표 뒤에 빈 문단). 본문 밖의 Ctrl+N은 새 문서를 바로 연다."),
    row("Ctrl+N,I", "PNG 그림 넣기", Some(M::InsertPng), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+N,M", "수식", Some(M::InsertEquation), Same, [R, X, X, X, X, X, X], "한글처럼 수식 편집기 창을 연다."),
    row("Ctrl+N,N", "각주 넣기", Some(M::AddFootnote), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+N,E", "미주 넣기", Some(M::AddEndnote), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+N,P", "쪽 번호 매기기", Some(M::PageNumberPlacement), Same, [R, X, X, X, X, X, X],
        "한글처럼 고른 번호 위치에 포커스를 두고, 1초 뒤 이름 없는 위치 단추의 이름(예: 가운데 아래)을 풍선 도움말로 보인다."),
    row("Ctrl+N,S", "현재 쪽 감추기", Some(M::HideBodyPage), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+N,H", "머리말/꼬리말", Some(M::HeaderFooterDialog), Same, [R, X, X, X, X, X, X],
        "머리말/꼬리말 창을 연다. 고른 자리에 이미 있으면 그것을 편집한다."),
    row("Ctrl+K,B", "책갈피 추가", Some(M::AddBodyBookmark), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+K,1~0", "위치 기억(쉬운 책갈피)", None, Same, [R, R, X, X, X, X, X],
        "캐럿이 있는 문단을 열 칸 가운데 하나에 기억하고 문단 앞에 표시를 그린다. 같은 문단에서 다시 누르면 지운다. 문서는 바뀌지 않고, 저장한 문서에서만 기억한다."),
    row("Ctrl+Q,1~0", "기억된 위치로(쉬운 책갈피)", None, Same, [R, R, X, X, X, X, X],
        "기억한 문단의 처음으로 캐럿을 옮긴다. 다른 탭의 문서면 그 탭으로, 열려 있지 않으면 새 탭에 연다."),
    row("Ctrl+K,D", "날짜/시간 문자열", Some(M::InsertCalendarStampNow), Same, [R, X, X, X, X, X, X],
        "마지막으로 고른 날짜/시간 형식으로 바로 넣는다."),
    row("Ctrl+K,C", "날짜/시간 코드", Some(M::InsertCalendarCode), Same, [R, X, X, X, X, X, X],
        "마지막으로 고른 날짜/시간 형식으로 날짜 코드(DATE 필드)를 바로 넣는다."),
    row("Ctrl+K,F", "날짜/시간 형식", Some(M::InsertCalendarStamp), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+K,H", "하이퍼링크", Some(M::InsertHyperlink), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+Q,B / Ctrl+Q,R", "하이퍼링크 이전·다음", Some(M::HyperlinkBack), Same, [R, X, X, X, X, X, X],
        "한글처럼 따라간 링크마다 링크의 시작과 간 자리를 기록해 되짚는다. 다른 문서의 자리면 그 탭으로 가고, 닫힌 문서는 파일을 다시 연다."),
    row("Ctrl+K,R", "상호 참조", Some(M::InsertCrossReference), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+K,E", "필드 입력", Some(M::FieldInput), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+K,O", "개요 번호 모양", None, Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+K,U / Ctrl+K,A", "차례 새로 고침", Some(M::RefreshContents), Same, [R, X, X, X, X, X, X], "Ctrl+K,A는 모든 차례를 새로 고친다."),
    row("Ctrl+K,T", "제목 차례 표시", Some(M::MarkContentsTitle), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+K,S", "차례 숨기기", Some(M::HideContents), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+K,I", "색인 표시", Some(M::IndexMark), Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+N,G", "구역 설정", Some(M::SectionSettings), Same, [R, X, X, X, X, X, X],
        "캐럿이 있는 구역의 구역 설정 창을 연다."),
    row("Ctrl+N,L", "문단 띠", None, Same, [R, X, X, X, X, X, X], ""),
    row("Ctrl+N,B", "글상자", Some(M::ShapeTextBox), Same, [R, X, X, X, X, X, X],
        "쪽 위를 끌어 그린 크기의 가로 글상자를 넣는다. Esc로 그만둔다."),
    row("Ctrl+N,C", "캡션 넣기", None, Same, [X, R, X, R, X, X, X],
        "고른 그림·수식·글상자·사각형이나 캐럿이 있는 표 아래에 한글의 기본 캡션을 넣는다. 대상이 없으면 알린다."),
    row("Ctrl+Q,I / Ctrl+Q,D", "문서 정보", Some(M::DocumentInfo), Same, [R, X, X, X, X, X, X],
        "일반·문서 요약·문서 통계·글꼴 정보·그림 정보·사용자 지정 탭을 연다. 업무의 버전 이력은 메뉴로 연다."),
    row("Ctrl+N,D", "호환 문서", Some(M::CompatibleDocument), JueonyOnly, [R, X, X, X, X, X, X],
        "한글 2024 도움말의 단축키 일람에는 주석으로만 남아 있고, 12-11 키 대조에서 한글 2024는 이 키로 창을 열지 않았으며 호환 문서 창은 기본 메뉴에 없다(사용자 지정 명령 목록의 파일 묶음에만 있음). Jueony는 이 키와 파일 메뉴로 한글과 같은 호환 문서 창을 연다."),
    row("Ctrl+Alt+N", "문서마당", Some(M::DocumentMadang), Same, [R, X, X, X, X, X, X],
        "Jueony의 서식(빈 문서, 공문 연습 양식)과 고른 업무의 기관 양식을 새 문서로 연다. 한컴 서식 파일은 없다."),
    row("Ctrl+F3", "상용구 내용", Some(M::InputHelperPhrases), Same, [R, X, X, X, X, X, X], ""),
    row("Alt+I", "상용구 등록·실행", Some(M::ExpandPhrase), Same, [R, X, X, X, X, X, X],
        "블록(F3)이 있으면 글자 상용구 등록 창을 연다(준말은 블록의 첫 글자, 설명은 블록). 블록이 없으면 캐럿 앞 준말을 본말로 바꾸고, \
         맞는 준말이 없으면 아무것도 하지 않는다. 글자 속성 유지(본문 상용구)는 없다."),
    row("Ctrl+Shift+Insert / Ctrl+Shift+Delete", "문단 번호·글머리표 적용/해제", None, Same, [R, X, X, X, X, X, X],
        "창 없이 바로 켜고 끈다. 블록이면 블록의 문단마다 적용한다. 번호는 위쪽 번호 문단의 목록을 잇고, 없으면 1.로 새로 시작한다. \
         글머리표는 위쪽 글머리표나 ●를 쓴다. 다른 목록이나 개요가 있던 문단은 그것을 바꾼다."),
    row("Alt+Shift+Insert", "문단 번호 새 번호로 시작", None, Same, [R, X, X, X, X, X, X],
        "캐럿 문단의 번호를 새 정의로 복사해 1부터 다시 매긴다. 번호가 없던 문단은 1.로 시작한다."),
    row("블록 없는 Ctrl+Insert", "개요 적용/해제", None, Same, [R, X, X, X, X, X, X],
        "블록이나 개체를 고른 때는 복사하기다. 번호·글머리표가 있던 문단은 개요로 바꾼다."),
    row("Ctrl+Num+ / Ctrl+Num-", "한 수준 감소·증가(문단 번호·개요)", None, Same, [R, X, X, X, X, X, X],
        "문단 번호는 1~7수준, 개요는 구역 개요 정의의 수준 안에서 바꾼다. 읽기 선택에서는 화면 확대·축소다."),
    row("Alt+G", "찾아가기", Some(M::GoTo), Same, [R, X, X, X, X, X, X], "쪽·구역·줄·스타일·조판 부호·책갈피로 간다."),
    row("Ctrl+F10", "문자표", Some(M::InsertSymbol), Same, [R, R, X, X, X, X, X], ""),
    row("Shift+Alt+F10", "코드 값을 문자로(한중일 통합 확장 한자-B 포함)", None, Same, [R, X, X, X, X, X, X],
        "캐럿 앞 16진 코드를 그 문자로 바꾼다(20000 → U+20000). 100000~10FFFF는 여섯 자리, 10000 이상은 다섯 자리, \
         그 밖에는 끝의 네 자리까지 읽는다. 코드가 없거나 제어 문자이면 캐럿 앞 문자를 코드로 바꾼다. 한 번에 되돌린다."),
    row("Alt+Space / Ctrl+Alt+Space / Ctrl+Shift+-", "고정폭 빈칸·묶음 빈칸·줄 끝 하이픈", None, Same, [R, R, X, X, X, X, X], ""),
    row("Ctrl+Enter / Ctrl+J", "쪽 나누기", Some(M::InsertPageBreak), Same, [R, X, X, X, X, X, X], ""),
    row("Alt+Shift+Enter", "구역 나누기", Some(M::InsertSectionBreak), Same, [R, X, X, X, P, X, X], ""),
    row("Ctrl+Shift+Enter", "단 나누기", Some(M::InsertColumnBreak), Same, [R, X, X, X, X, X, X],
        "다단으로 설정한 구역에서만 나눈다."),
    row("Ctrl+Alt+Enter", "단 설정 나누기", Some(M::InsertMultiColumnBreak), Same, [R, X, X, X, X, X, X],
        "묻지 않고 지금 단 설정 그대로 캐럿 뒤에 새 단 영역을 연다. 단 수·간격을 바꾸려면 편집 메뉴의 다단 설정 나누기를 쓴다."),
    // 이동과 선택
    row("← / → / Shift+← / Shift+→", "글자 이동·선택", None, Same, [R, R, R, R, R, R, D],
        "셀 블록에서는 블록을 옮기거나 넓힌다. 글자처럼 놓인 PNG를 고르면 Shift+화살표가 크기를 1mm씩 바꾸고, \
         떠 있는 PNG를 고르면 ←·→가 1mm씩 옮긴다."),
    row("↑ / ↓", "한 줄 위·아래로 · 블록 줄 확장", None, Same, [R, R, R, R, X, R, D],
        "본문 캐럿은 같은 가로 위치의 위·아래 줄로 가고, Shift를 함께 누르면 블록을 넓힌다. \
         본문 블록(F3)에서는 줄 단위로 넓히고 셀 블록에서는 블록을 옮긴다. 떠 있는 PNG를 고르면 1mm씩 옮긴다."),
    row("Home / End", "줄 처음·끝", None, Same, [R, P, P, P, X, X, D], ""),
    row("Shift+Home / Shift+End", "줄 처음·끝까지 선택 / 개체 맨 앞·맨 뒤로", None, Same, [R, X, X, R, X, R, D],
        "떠 있는 PNG를 고르면 같은 구역의 도형·그림 사이에서 맨 앞·맨 뒤로 보낸다."),
    row("Shift+PageUp / Shift+PageDown", "개체 앞으로·뒤로", None, Same, [P, P, P, R, X, P, D],
        "떠 있는 PNG를 고른 때만 받는다. 그 밖에는 기존 키 처리에 넘긴다."),
    row("Ctrl+Shift+Home / Ctrl+Shift+End", "문서나 셀 문단의 처음·끝까지 선택 / 개체 글 앞·글 뒤로", None, Same,
        [R, R, X, R, X, R, D],
        "표 셀에서는 그 셀 문단 밖으로 나가지 않는다. 떠 있는 PNG를 고르면 글 앞·글 뒤 배치로 바꾼다."),
    row("Ctrl+Home / Ctrl+End", "화면의 첫 줄·끝 줄", None, Same, [R, X, X, X, X, X, D], "한글처럼 캐럿의 가로 위치를 지킨다."),
    row("Alt+Home / Alt+End", "문단 처음·끝", None, Same, [R, P, P, P, P, P, X], ""),
    row("Ctrl+↑ / Ctrl+↓", "이전·다음 문단", None, Same, [R, P, P, P, X, P, D], ""),
    row("Ctrl+← / Ctrl+→ / Ctrl+Shift+← / Ctrl+Shift+→", "낱말 이동·선택", None, Same, [R, P, P, P, X, P, D], ""),
    row("Ctrl+PageUp / Ctrl+PageDown / Alt+PageUp / Alt+PageDown", "문서의 처음·끝 · 이전·다음 쪽 처음", Some(M::PreviousPage), Same, [R, R, R, R, X, R, X],
        "본문 캐럿이 문서의 처음·끝이나 앞·뒤 쪽의 처음으로 간다. 캐럿을 옮길 수 없으면 쪽만 넘긴다."),
    row("PageUp / PageDown", "한 화면 위·아래로", None, Same, [R, R, R, R, X, R, D], "본문 캐럿이 화면에 보이는 줄 수만큼 움직인다."),
    row("Ctrl+= / Ctrl+Shift+=", "이전·다음 커서 위치", Some(M::PreviousCaretPosition), Same, [R, X, X, X, X, X, X],
        "한글처럼 본문 캐럿이 바뀔 때마다 앞 자리를 기록한다. 읽기 선택에서는 Ctrl+=가 화면 확대다."),
    // 보기와 탭
    row("Ctrl+-", "화면 축소", Some(M::ZoomOut), JueonyOnly, [R, R, R, R, X, R, X],
        "화면 확대는 Ctrl+휠과 보기 메뉴로 한다. 본문의 Ctrl+=는 이전 커서 위치, Ctrl+Num +/-는 한 수준 감소·증가다."),
    row("Ctrl+G,P / Ctrl+G,W", "쪽 맞춤·폭 맞춤", Some(M::FitPage), Same, [R, R, R, R, X, R, X], ""),
    row("Ctrl+G,N", "표 셀 다음 각주 보기", Some(M::NextCellFootnote), JueonyOnly, [R, R, X, X, X, X, X],
        "같은 셀의 다음 각주를 읽기 전용으로 열고, 마지막 다음에는 그 셀의 첫 각주로 돌아간다."),
    row("Ctrl+Tab / Ctrl+Shift+Tab", "다음·이전 문서 탭", Some(M::NextDocumentTab), Same, [R, R, R, R, X, R, X], ""),
    row("Ctrl+Shift+F6", "문서 집중 보기", Some(M::DocumentFocusView), JueonyOnly, [R, R, R, R, X, R, X], ""),
    row("Ctrl+G,Z", "전체 화면", Some(M::FullScreen), Same, [R, R, R, R, X, R, X],
        "제목 줄·메뉴·도구 상자를 숨기고 화면을 채운다. 문서 탭 줄과 상황 선은 남는다. 같은 키나 전체 화면 닫기 단추로 돌아온다."),
    row("Ctrl+K,P", "프레젠테이션 실행", Some(M::RunPresentation), Same, [R, R, R, R, X, R, X],
        "프레젠테이션 구역이 없으면 만들지 묻고 프레젠테이션 설정 창을 연 뒤, 구역별 배경·화면 전환·자동 시연과 펜으로 전체 화면에 보인다. Esc로 끝낸다."),
    row("Shift+F6 / F12", "한컴 사전", Some(M::HancomDictionary), Same, [R, R, R, R, X, R, X],
        "국어·영어 사전 자료가 없어 그렇다고 알리고 한자 사전과 인터넷 사전을 연다."),
    row("Shift+F9", "한자 사전", Some(M::HanjaDictionary), Same, [R, R, R, R, X, R, X],
        "Unihan과 libhangul 자료로 한자의 읽기·새김·부수와 한자어를 찾는다."),
    row("Ctrl+F12", "유의어/반의어 사전", Some(M::Thesaurus), Same, [R, R, R, R, X, R, X], "유의어 자료가 없어 그렇다고 알린다."),
    row("Alt+F1", "글자판 보기", Some(M::ShowKeyboardLayout), Same, [R, R, R, R, X, R, X],
        "지금 Windows 입력기의 글쇠 배열을 그린다. 한국어는 두벌식이다."),
    row("Alt+F2", "글자판 바꾸기", Some(M::ChangeKeyboardLayout), Same, [R, R, R, R, X, R, X],
        "설치된 Windows 입력기 가운데서 고르고 Jueony에만 적용한다."),
    row("F6", "채팅 구분선으로 포커스", None, Differs, [R, R, R, R, X, R, X], "한글의 F6은 스타일 창이다."),
    row("Ctrl+Shift+F7", "참고 자료 목록으로 포커스", None, JueonyOnly, [R, R, R, R, X, R, X], ""),
    // 표
    row("Tab / Shift+Tab", "다음·이전 셀 · 본문 빠른 내어쓰기", Some(M::QuickHangingIndent), Same, [R, R, P, P, X, X, D],
        "본문 Shift+Tab은 첫 줄 캐럿 위치에서 둘째 줄부터 내어 쓴다."),
    row("Enter", "셀 블록의 현재 셀 편집·글상자 편집", Some(M::EditCellBlockFocus), Same, [P, P, R, R, X, X, D], ""),
    row("H / W", "행 높이·열 너비 같게", Some(M::EqualTableRows), Same, [P, P, R, P, P, X, D], ""),
    row("M", "셀 병합", Some(M::MergeTableCells), Same, [P, P, R, P, P, X, D],
        "최상위 표 F5 블록과 한 단계 중첩 표의 같은 행 블록을 병합한다."),
    row("S", "셀 나누기", Some(M::SplitTableCells), Same, [P, P, R, P, P, X, D], "줄·칸 개수를 고르는 창을 연다."),
    row("A", "표 자동 채우기", Some(M::AutoFillTable), Same, [P, P, R, P, P, X, D], ""),
    row("Ctrl·Alt·Shift+화살표", "셀 크기 조절", None, Same, [P, P, R, P, P, X, D],
        "Ctrl은 표 크기까지, Alt는 이웃 줄·칸과, Shift는 고른 셀만 바꾼다."),
    row("Ctrl+Shift+A / Ctrl+Shift+P", "블록 평균·블록 곱", Some(M::TableBlockAverage), Same, [P, P, R, P, P, X, D],
        "셀 블록의 Ctrl+Shift+S는 블록 합계다."),
    row("Alt+Insert", "줄/칸 추가하기", Some(M::InsertTableStrips), Same, [P, R, R, P, P, X, X], "방향과 줄/칸 수를 고르는 창을 연다."),
    row("Alt+Delete", "줄/칸 지우기", Some(M::DeleteTableStrips), Same, [P, R, R, P, P, X, X], "줄과 칸을 고르는 창을 연다."),
    // 개체와 빠른 메뉴
    row("P", "개체 속성", Some(M::ResizePicture), Same, [P, P, P, R, P, X, D], ""),
    row("F2", "글상자 캐럿 편집", None, JueonyOnly, [P, P, P, R, R, X, X], ""),
    row("Shift+F10 / 메뉴 키", "빠른 메뉴", None, Same, [R, R, R, R, X, R, D], ""),
];

/// 단축키 일람 창에 보여 줄 줄 단위 문자열.
pub(crate) fn shortcut_matrix_text() -> String {
    use std::fmt::Write as _;

    let mut text = String::from("영역 순서: ");
    for (index, area) in KEY_AREAS.iter().enumerate() {
        if index != 0 {
            text.push_str(" / ");
        }
        text.push_str(area.label());
    }
    text.push_str("\r\n실행: 명령 실행 · 거절: 문서를 바꾸지 않음 · 입력: 글자 입력이나 Windows 기본 동작 · 입력란: 창의 입력란이 처리\r\n\r\n");
    for row in SHORTCUT_MATRIX {
        let _ = write!(text, "{} — {}", row.keys, row.action);
        if row.command.is_some() {
            text.push_str(" · 메뉴 있음");
        }
        text.push_str(match row.parity {
            HangulParity::Same => "",
            HangulParity::JueonyOnly => " · Jueony 전용",
            HangulParity::Differs => " · 한글과 다름",
        });
        text.push_str("\r\n    ");
        for (index, effect) in row.effects.iter().enumerate() {
            if index != 0 {
                text.push_str(" / ");
            }
            text.push_str(effect.mark());
        }
        if !row.note.is_empty() {
            let _ = write!(text, "\r\n    {}", row.note);
        }
        text.push_str("\r\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use windows::Win32::Foundation::{LPARAM, WPARAM};

    #[test]
    fn n021_matrix_rows_are_unique_and_name_installed_commands() {
        let mut keys = HashSet::new();
        for row in SHORTCUT_MATRIX {
            assert!(!row.keys.is_empty() && !row.action.is_empty());
            for key in row.keys.split(" / ") {
                assert!(keys.insert(key), "{key} is listed twice");
            }
            if let Some(command) = row.command {
                assert_eq!(
                    MenuCommand::from_window_message(WPARAM(command as usize), LPARAM(0)), Some(command),
                    "{} names {command:?}, which the menu bar does not install", row.keys,
                );
            }
            assert!(row.effects.contains(&KeyEffect::Runs), "{} runs nowhere", row.keys);
            if row.parity == HangulParity::Differs {
                assert!(!row.note.is_empty(), "{} needs the Hangul difference", row.keys);
            }
        }
    }

    #[test]
    fn n021_special_areas_never_run_document_structure_shortcuts() {
        // 표 안에 표 만들기: Ctrl+N,T makes a table in a cell too, as in Hangul, and nowhere else.
        let table = SHORTCUT_MATRIX.iter().find(|row| row.keys == "Ctrl+N,T").expect("Ctrl+N,T");
        assert_eq!(table.effect(KeyArea::TableCell), KeyEffect::Runs);
        for area in [KeyArea::CellBlock, KeyArea::Object, KeyArea::ReadOnlyView, KeyArea::StoryDialog] {
            assert_ne!(table.effect(area), KeyEffect::Runs, "Ctrl+N,T must not run in {area:?}");
        }
        let structural = [
            "Ctrl+N,I", "Ctrl+N,M", "Ctrl+N,N", "Ctrl+N,E", "Ctrl+N,P", "Ctrl+N,S", "Ctrl+N,H",
            "Ctrl+Enter / Ctrl+J", "Alt+Shift+Enter", "Ctrl+K,N", "Ctrl+K,B", "Ctrl+K,D",
            "Ctrl+Shift+Enter", "Ctrl+Alt+Enter",
        ];
        for keys in structural {
            let row = SHORTCUT_MATRIX.iter().find(|row| row.keys == keys).unwrap_or_else(|| panic!("{keys} is missing"));
            assert_eq!(row.effect(KeyArea::Body), KeyEffect::Runs, "{keys}");
            for area in [KeyArea::TableCell, KeyArea::CellBlock, KeyArea::Object, KeyArea::ReadOnlyView, KeyArea::StoryDialog] {
                assert_ne!(row.effect(area), KeyEffect::Runs, "{keys} must not run in {area:?}");
            }
        }
    }

    #[test]
    fn n021_cell_block_letters_stay_text_outside_the_block() {
        for keys in ["H / W", "M", "S"] {
            let row = SHORTCUT_MATRIX.iter().find(|row| row.keys == keys).unwrap();
            assert_eq!(row.effect(KeyArea::CellBlock), KeyEffect::Runs);
            for area in [KeyArea::Body, KeyArea::TableCell, KeyArea::TextBoxCaret] {
                assert_eq!(row.effect(area), KeyEffect::Passes, "{keys} in {area:?}");
            }
        }
    }

    fn row_of(keys: &str) -> &'static ShortcutRow {
        SHORTCUT_MATRIX.iter().find(|row| row.keys.split(" / ").any(|key| key == keys))
            .unwrap_or_else(|| panic!("{keys} is missing"))
    }

    #[test]
    fn hangul_file_keys_open_hanguls_windows() {
        for (keys, command) in [
            ("Alt+N", MenuCommand::NewWindow),
            ("Ctrl+Q,I", MenuCommand::DocumentInfo),
            ("Ctrl+Q,D", MenuCommand::DocumentInfo),
            ("Ctrl+Alt+N", MenuCommand::DocumentMadang),
            ("Ctrl+Alt+V", MenuCommand::PasteChoice),
        ] {
            let row = row_of(keys);
            assert_eq!(row.command, Some(command), "{keys}");
            assert_eq!(row.parity, HangulParity::Same, "{keys} behaves as in Hangul");
        }
        assert_eq!(row_of("Ctrl+N").command, Some(MenuCommand::New), "Ctrl+N keeps the current window's 새 문서");
        assert_eq!(row_of("Ctrl+Alt+T").command, Some(MenuCommand::NewTab));
    }

    #[test]
    fn hangul_paragraph_keys_are_not_jueony_features() {
        // 왼쪽 여백 줄이기, 첫 줄 내어쓰기, 줄 간격 넓게, 양쪽 정렬 in Hangul 2024.
        assert!(row_of("Ctrl+Shift+E·G·D·F·O·I").action.contains("문단 여백"));
        assert!(row_of("Ctrl+Shift+W").action.contains("줄 간격"));
        assert_eq!(row_of("Ctrl+Shift+M").command, Some(MenuCommand::ParagraphLeft));
        for keys in ["Ctrl+Shift+E·G·D·F·O·I", "Ctrl+Shift+W", "Ctrl+Shift+M"] {
            assert_eq!(row_of(keys).parity, HangulParity::Same, "{keys}");
        }
        for row in SHORTCUT_MATRIX {
            for jueony in [MenuCommand::ExportPdf, MenuCommand::Open, MenuCommand::Workspaces, MenuCommand::ModelOpenAi] {
                assert!(row.command != Some(jueony) || !row.keys.contains("Ctrl+Shift+"), "{} still opens {jueony:?}", row.keys);
            }
        }
    }

    #[test]
    fn hangul_delete_and_list_keys_are_not_jueony_features() {
        // 한 단어 지우기 (Ctrl+T), 한 줄 지우기 (Ctrl+Y), 개요 적용/해제 (Ctrl+Insert without a block),
        // 한 수준 감소·증가 (Ctrl+Num + / -) and the three list keys, as in Hangul 2024.
        assert!(row_of("Ctrl+T").action.contains("낱말 지우기"));
        assert_eq!(row_of("Ctrl+Y").action, "한 줄 지우기");
        assert_eq!(row_of("블록 없는 Ctrl+Insert").action, "개요 적용/해제");
        assert!(row_of("Ctrl+Num+").action.starts_with("한 수준"));
        assert!(row_of("Ctrl+Shift+Insert").action.contains("적용/해제"));
        assert_eq!(row_of("Alt+Shift+Insert").action, "문단 번호 새 번호로 시작");
        for keys in ["Ctrl+T", "Ctrl+Y", "Ctrl+Num+", "Ctrl+Num-", "Ctrl+Shift+Insert", "Ctrl+Shift+Delete", "Alt+Shift+Insert"] {
            let row = row_of(keys);
            assert_eq!(row.parity, HangulParity::Same, "{keys}");
            assert_ne!(row.command, Some(MenuCommand::CreateBasicNumbering), "{keys} acts straight away, without a window");
            assert_eq!(row.effect(KeyArea::Body), KeyEffect::Runs, "{keys}");
        }
        // The Jueony features those keys had stay on other keys and the menus.
        assert_eq!(row_of("Ctrl+Alt+T").command, Some(MenuCommand::NewTab));
        assert_eq!(row_of("Ctrl+Shift+Z").command, Some(MenuCommand::Redo));
        assert_eq!(row_of("Ctrl+C").command, Some(MenuCommand::Copy));
        assert_eq!(row_of("Ctrl+-").command, Some(MenuCommand::ZoomOut));
        for row in SHORTCUT_MATRIX {
            for jueony in [MenuCommand::NewTab, MenuCommand::Redo, MenuCommand::ZoomIn, MenuCommand::ZoomOut] {
                for key in ["Ctrl+T", "Ctrl+Y", "Ctrl+Num+", "Ctrl+Num-"] {
                    assert!(row.command != Some(jueony) || !row.keys.split(" / ").any(|listed| listed == key),
                        "{key} still runs {jueony:?}");
                }
            }
        }
    }

    #[test]
    fn n021_text_lists_every_row_and_area() {
        let text = shortcut_matrix_text();
        for area in KEY_AREAS {
            assert!(text.contains(area.label()));
        }
        for row in SHORTCUT_MATRIX {
            assert!(text.contains(row.keys) && text.contains(row.action), "{} is missing", row.keys);
        }
    }
}
