//! 한글 2024 명령과 Jueony 네이티브 명령의 대응표 (N019).
//!
//! 행은 `docs/hangul-2024-feature-audit.csv`의 B001~B182와 같은 순서다. 각 행은
//! 네이티브 메뉴 명령, 키보드 접근 경로, 활성화 조건과 대응 범위를 기록한다.
//! 메뉴 줄, 빠른 메뉴와 대응표 창은 이 표를 함께 읽는다.

use crate::document_menu::MenuCommand;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HangulArea {
    File,
    Edit,
    View,
    Insert,
    Format,
    Page,
    Security,
    Review,
    Tools,
    Table,
    Shortcut,
}

impl HangulArea {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::File => "파일",
            Self::Edit => "편집",
            Self::View => "보기",
            Self::Insert => "입력",
            Self::Format => "서식",
            Self::Page => "쪽",
            Self::Security => "보안",
            Self::Review => "검토",
            Self::Tools => "도구",
            Self::Table => "표",
            Self::Shortcut => "단축키",
        }
    }
}

/// 한글에서 명령이 놓이는 문맥. 비교 자료의 `context` 열과 같다.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HangulContext {
    Document,
    Cells,
    Table,
    Object,
}

impl HangulContext {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Document => "",
            Self::Cells => "셀 블록",
            Self::Table => "표",
            Self::Object => "개체",
        }
    }
}

/// 네이티브 명령이 한글 명령을 덮는 범위.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Coverage {
    /// 같은 기능을 메뉴와 키보드로 실행한다.
    Full,
    /// 일부 범위만 실행한다. `note`가 빠진 범위를 적는다.
    Partial,
    /// 메뉴 항목 없이 키로만 실행한다.
    KeyOnly,
    /// 네이티브 기능이 없다. `note`가 이유를 적는다.
    None,
}

impl Coverage {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Full => "대응",
            Self::Partial => "부분",
            Self::KeyOnly => "키 전용",
            Self::None => "없음",
        }
    }
}

/// 명령을 실행할 수 있는 문서 상태.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Activation {
    /// 대화상자가 열려 있지 않으면 실행한다.
    Always,
    /// 보호되지 않은 문서에서 실행한다.
    Editable,
    /// 본문에 포커스가 있으면 읽기 전용 문서에서도 실행한다.
    BodyRead,
    /// 편집 가능한 본문 캐럿이나 선택에서 실행한다.
    BodyText,
    /// 편집 가능한 본문이나 글자를 받는 표 셀 캐럿에서 실행한다(셀 블록 제외).
    BodyTextOrCellCaret,
    /// 편집 가능한 본문 선택 범위가 있어야 한다.
    BodySelection,
    /// 표 셀 안에서 실행한다.
    TableCell,
    /// F5 셀 블록에서 실행한다.
    CellBlock,
    /// 그림, 수식, 글상자 같은 개체를 선택해야 한다.
    ObjectSelected,
    /// 네이티브 기능이 없어 실행하지 않는다.
    Unavailable,
}

impl Activation {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Always => "항상",
            Self::Editable => "편집 가능한 문서",
            Self::BodyRead => "본문 포커스",
            Self::BodyText => "편집 가능한 본문",
            Self::BodyTextOrCellCaret => "편집 가능한 본문·셀 캐럿",
            Self::BodySelection => "본문 선택 범위",
            Self::TableCell => "표 셀",
            Self::CellBlock => "셀 블록",
            Self::ObjectSelected => "개체 선택",
            Self::Unavailable => "실행 안 함",
        }
    }

    /// 같은 문서 상태에서 한글과 같은 유효성을 내는지 판정한다.
    pub(crate) const fn holds(self, facts: CommandFacts) -> bool {
        if facts.modal {
            return false;
        }
        match self {
            Self::Always => true,
            Self::Unavailable => false,
            Self::BodyRead => facts.body_text,
            Self::ObjectSelected => facts.object_selected && !facts.composing,
            Self::Editable => facts.editable && !facts.read_only_view && !facts.composing,
            Self::BodyText => facts.body_text && facts.editable && !facts.read_only_view && !facts.composing,
            Self::BodyTextOrCellCaret => {
                (facts.body_text || (facts.cell_caret && !facts.cell_block))
                    && facts.editable && !facts.read_only_view && !facts.composing
            }
            Self::BodySelection => {
                facts.body_selection && facts.body_text && facts.editable && !facts.read_only_view && !facts.composing
            }
            Self::TableCell => facts.table_cell && facts.editable && !facts.read_only_view && !facts.composing,
            Self::CellBlock => facts.cell_block && facts.editable && !facts.read_only_view && !facts.composing,
        }
    }
}

/// 활성화 판정에 쓰는 현재 문서 상태.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct CommandFacts {
    /// 파일·서식 대화상자나 문맥 메뉴가 열려 있다.
    pub(crate) modal: bool,
    /// 한글 입력 조합 중이다.
    pub(crate) composing: bool,
    /// 현재 문서가 업무 보호나 읽기 전용이 아니다.
    pub(crate) editable: bool,
    /// 여러 구역 읽기 선택이나 읽기 전용 개체 보기다.
    pub(crate) read_only_view: bool,
    /// 표, 개체가 아닌 일반 본문에 포커스가 있다.
    pub(crate) body_text: bool,
    /// 편집할 수 있는 본문 선택 범위가 있다.
    pub(crate) body_selection: bool,
    /// 표 셀에 캐럿이나 선택이 있다.
    pub(crate) table_cell: bool,
    /// 글자를 받는 표 셀 캐럿이 있다(셀 보기·셀 블록·병합 셀 선택이 아니다).
    pub(crate) cell_caret: bool,
    /// 최상위 표의 F5 셀 블록이다.
    pub(crate) cell_block: bool,
    /// 그림, 수식, 글상자나 사각형을 선택했다.
    pub(crate) object_selected: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct HangulCommand {
    /// 비교 자료의 B 번호.
    pub(crate) id: u16,
    pub(crate) area: HangulArea,
    pub(crate) name: &'static str,
    /// 한글 2024 기본 글자판의 단축키.
    pub(crate) hangul_keys: &'static str,
    pub(crate) context: HangulContext,
    /// 같은 기능을 실행하는 네이티브 메뉴 명령.
    pub(crate) commands: &'static [MenuCommand],
    /// 네이티브 키 또는 메뉴 위치.
    pub(crate) access: &'static str,
    pub(crate) activation: Activation,
    pub(crate) coverage: Coverage,
    pub(crate) note: &'static str,
}

use Activation as C;
use Coverage as V;
use HangulArea as A;
use HangulContext as X;
use MenuCommand as M;

const fn mapped(
    id: u16, area: HangulArea, name: &'static str, hangul_keys: &'static str, context: HangulContext,
    commands: &'static [MenuCommand], access: &'static str, activation: Activation, coverage: Coverage,
    note: &'static str,
) -> HangulCommand {
    HangulCommand { id, area, name, hangul_keys, context, commands, access, activation, coverage, note }
}

/// A row for a Hangul command Jueony does not have; every row has something now.
#[allow(dead_code)]
const fn missing(
    id: u16, area: HangulArea, name: &'static str, hangul_keys: &'static str, context: HangulContext,
    note: &'static str,
) -> HangulCommand {
    HangulCommand {
        id, area, name, hangul_keys, context, commands: &[], access: "",
        activation: Activation::Unavailable, coverage: Coverage::None, note,
    }
}

pub(crate) const HANGUL_COMMANDS: &[HangulCommand] = &[
    // 파일
    mapped(1, A::File, "새 문서", "Alt+N", X::Document, &[M::NewWindow, M::New], "Alt+N / Ctrl+N", C::Always, V::Full,
        "Alt+N은 한글처럼 새 창에 빈 문서를 연다. Ctrl+N은 지금 탭의 문서를 새 문서로 바꾼다."),
    mapped(2, A::File, "새 탭", "Ctrl+Alt+T", X::Document, &[M::NewTab], "Ctrl+Alt+T", C::Always, V::Full, ""),
    mapped(3, A::File, "문서마당", "Ctrl+Alt+N", X::Document, &[M::DocumentMadang, M::BusinessTemplates], "Ctrl+Alt+N", C::Always, V::Partial,
        "Jueony의 서식과 고른 업무의 기관 양식, 최근 문서, 내 서식 폴더의 파일로 새 문서를 연다. 한컴 서식 파일 꾸러미는 없다."),
    mapped(4, A::File, "문서 시작 도우미", "", X::Document, &[M::StartAssistant, M::ModelBodyDraft], "파일 메뉴",
        C::Always, V::Full, "빈 문서, Jueony 서식, 최근 문서를 한 창에서 고른다. 프로그램을 시작할 때 보이게 할 수 있다."),
    mapped(5, A::File, "불러오기", "Alt+O", X::Document, &[M::Open, M::OpenInNewTab], "Alt+O", C::Always, V::Full, ""),
    mapped(6, A::File, "최근 문서", "", X::Document, &[], "파일 > 최근 문서", C::Always, V::Full,
        "하위 메뉴 항목은 동적 ID 1600~1609를 쓴다."),
    mapped(7, A::File, "PDF 문서 변환", "", X::Document, &[M::ConvertPdf, M::ImportPdfCopy, M::ImportPdfOcrCopy], "파일 메뉴", C::Always, V::Full, ""),
    mapped(8, A::File, "그림 문서 변환", "", X::Document, &[M::ConvertPictures], "파일 메뉴", C::Always, V::Full, ""),
    mapped(9, A::File, "XML 탭·서식·문서 입출력", "", X::Document,
        &[M::XmlFormCreate, M::XmlFormMadang, M::XmlDocumentOpen, M::XmlDocumentSave, M::XmlValidate, M::XmlFieldCreate, M::XmlFieldRepeat,
            M::XmlFieldType, M::XmlFieldDelete, M::XmlGroupSet, M::XmlGroupRelease, M::XmlGroupShow, M::XmlGroupRepeat, M::XmlGroupDelete],
        "파일 > XML 문서", C::Always, V::Full, "스키마는 정한 XSD 부분만 검사한다."),
    mapped(10, A::File, "저장", "Alt+S / Ctrl+S", X::Document, &[M::Save], "Alt+S / Ctrl+S", C::Always, V::Full, ""),
    mapped(11, A::File, "다른 이름 저장", "Alt+V", X::Document, &[M::SaveAs, M::SaveBlock, M::SaveHangul97], "Alt+V / Ctrl+Shift+S", C::Always, V::Full, ""),
    mapped(12, A::File, "PDF 저장", "", X::Document, &[M::ExportPdf], "파일 메뉴", C::Always, V::Full, "범위, 그림 품질, 암호와 권한, 책갈피, 문서 정보, PDF 형식, 워터마크를 정한다."),
    mapped(13, A::File, "모바일 문서 저장", "", X::Document, &[M::SavePhoneCopy], "파일 메뉴", C::Always, V::Full, ""),
    mapped(14, A::File, "문서 정보", "Ctrl+Q,I / Ctrl+Q,D", X::Document, &[M::DocumentInfo], "Ctrl+Q,I / Ctrl+Q,D", C::Always, V::Partial,
        "일반·문서 요약·문서 통계·글꼴 정보·그림 정보·사용자 지정 탭이 있다. 요약의 태그는 없다."),
    mapped(15, A::File, "DAISY 문서", "", X::Document, &[M::DaisySave, M::DaisyStyles], "파일 > DAISY 문서", C::Always, V::Full, "DAISY 3 글만 저장한다. 소리는 넣지 않는다."),
    mapped(16, A::File, "CCL·공공누리 표시", "", X::Document, &[], "파일 > CCL 넣기 / 공공누리 넣기", C::BodyText, V::Partial,
        "한글의 CCL 넣기·공공누리 넣기 창에서 고른 조건의 표시를 캐럿 자리에 글자로 넣는다. 그림 표시는 없다."),
    mapped(17, A::File, "점자 변환", "", X::Document, &[M::BrailleDocument, M::BrailleSelection, M::BrailleSettings], "파일 > 점자로 바꾸기",
        C::Always, V::Full, ""),
    mapped(18, A::File, "한컴독스·메일·웹 보내기", "", X::Document, &[M::SendLetter, M::SendBrowser, M::SendWebFolder], "파일 > 보내기", C::Always, V::Partial,
        "편지는 사본을 첨부한 새 편지를 기본 메일 프로그램에서 열기만 하고 보내지 않는다. 웹 문서는 브라우저에서 열거나 그림 파일과 함께 고른 폴더에 저장한다. \
         한컴독스와 FTP 올리기는 없다."),
    mapped(19, A::File, "인쇄 미리 보기", "", X::Document, &[M::PrintPreview], "파일 메뉴", C::Always, V::Full, ""),
    mapped(20, A::File, "인쇄", "Alt+P / Ctrl+P", X::Document,
        &[M::Print, M::PrintWatermark, M::SavePagesAsPictures, M::PrintFit, M::PrintOrdered, M::PrintTwoUp, M::PrintFourUp], "Alt+P / Ctrl+P", C::Always, V::Full, ""),
    mapped(21, A::File, "문서 닫기", "Ctrl+F4", X::Document, &[M::CloseTab], "Ctrl+F4 / Ctrl+W", C::Always, V::Full, ""),
    mapped(22, A::File, "프로그램 종료", "Alt+X", X::Document, &[M::Close], "Alt+X / Alt+F4", C::Always, V::Full, ""),
    // 편집
    mapped(23, A::Edit, "되돌리기", "Ctrl+Z", X::Document, &[M::Undo], "Ctrl+Z", C::Editable, V::Full, ""),
    mapped(24, A::Edit, "다시 실행", "Ctrl+Shift+Z", X::Document, &[M::Redo], "Ctrl+Shift+Z", C::Editable, V::Full, ""),
    mapped(25, A::Edit, "잘라내기", "Ctrl+X / Shift+Delete", X::Document, &[M::Cut], "Ctrl+X / Shift+Delete", C::Editable, V::Full, ""),
    mapped(26, A::Edit, "복사", "Ctrl+C / Ctrl+Insert", X::Document, &[M::Copy], "Ctrl+C / Ctrl+Insert", C::Always, V::Full, ""),
    mapped(27, A::Edit, "붙이기", "Ctrl+V / Shift+Insert", X::Document, &[M::Paste], "Ctrl+V / Shift+Insert", C::Editable, V::Full, ""),
    mapped(28, A::Edit, "골라 붙이기", "Ctrl+Alt+V", X::Document, &[M::PasteChoice], "Ctrl+Alt+V", C::Editable, V::Full,
        "클립보드에 있는 형식(문서·HTML·서식 있는 문자열·텍스트·그림·OLE 개체)을 골라 붙인다."),
    mapped(29, A::Edit, "모양 복사", "Alt+C", X::Document, &[M::CaptureBodyFormat, M::ApplyBodyFormat], "Alt+C", C::Editable, V::Full,
        "선택이 없으면 모양(글자·문단·스타일·셀)을 복사하고, 선택이 있으면 붙인다."),
    mapped(30, A::Edit, "선택 내용 지우기", "Ctrl+E", X::Document, &[M::DeleteSelection], "Ctrl+E / Delete", C::Editable, V::Full, ""),
    mapped(31, A::Edit, "조판 부호 삭제", "", X::Document, &[M::RemoveControlCodes, M::RemoveFields], "편집 > 조판 부호 지우기", C::Editable, V::Full,
        "블록·고른 개체·문서 전체에서 고른 조판 부호를 한꺼번에 또는 하나씩 확인하며 지운다. 필드는 글을 남기거나 함께 지운다."),
    mapped(32, A::Edit, "전체 선택", "Ctrl+A", X::Document, &[M::SelectAllBody], "Ctrl+A", C::BodyRead, V::Full, ""),
    mapped(33, A::Edit, "찾기", "Ctrl+Q,F", X::Document, &[M::Find], "Ctrl+Q,F / Ctrl+F", C::Always, V::Full,
        "한글의 Ctrl+F(탐색 작업 창)를 찾기에 쓴다."),
    mapped(34, A::Edit, "바꾸기", "Ctrl+F2 / Ctrl+Q,A / Ctrl+H", X::Document, &[M::Replace], "Ctrl+F2 / Ctrl+Q,A / Ctrl+H",
        C::Editable, V::Full, ""),
    mapped(35, A::Edit, "다음 검색", "Ctrl+L", X::Document, &[M::FindNext], "Ctrl+L / Ctrl+Q,L", C::Always, V::Full,
        "Ctrl+Q,L은 반대 방향으로 찾는다."),
    mapped(36, A::Edit, "이동 대화상자", "Alt+G", X::Document, &[M::GoTo, M::BrowsePrevious, M::BrowseNext, M::FindBodyBookmark, M::PreviousPage, M::NextPage],
        "Alt+G / 편집·보기 메뉴 / Ctrl+PageUp / Ctrl+PageDown", C::Always, V::Full,
        "쪽·구역·줄·스타일·조판 부호·책갈피로 간다. 이동 막대의 이전·다음 찾아가기 단추는 고른 단위로 움직인다."),
    mapped(37, A::Edit, "글자 변환·정렬", "", X::Document, &[M::ConvertToHangul, M::ConvertCase, M::ConvertWidth, M::ConvertKana, M::ConvertChinese],
        "편집 > 글자 바꾸기 / 편집 탭", C::BodySelection, V::Partial,
        "본문 블록의 한글로 바꾸기(Alt+F9)·대문자/소문자·전각/반각·일어·간체/번체 바꾸기(Alt+Shift+F9)가 있다. 표 셀의 블록도 바꾼다. 정렬은 편집 > 정렬에 따로 있다."),
    mapped(38, A::Edit, "선택 개체 고치기", "Ctrl+N,K", X::Object,
        &[M::ResizePicture, M::InspectEquation, M::EditEquation, M::EditTextBox], "편집 > 고치기 / Ctrl+N,K / P / Shift+F10", C::ObjectSelected, V::Partial,
        "고른 개체·캐럿이 있는 표의 속성, 아니면 캐럿 자리나 그 앞의 덧말·각주·미주·머리말·꼬리말·책갈피·감추기·쪽 번호 위치·개체를 연다. 하이퍼링크·누름틀·날짜/시간 코드·필드 입력의 다른 필드·상호 참조·메일 머지 표시는 그 앞이나 안의 캐럿에서 하이퍼링크 고치기·필드 입력 고치기·날짜/시간·파일 이름 넣기·상호 참조 고치기·메일 머지 필드 넣기를 열고, 필드 뒤의 캐럿에서는 아무것도 열지 않는다. 글자 겹치기·색인 표시·숨은 설명은 그 값을 담은 창을, 계산식이 든 표 칸에서는 저장 수식 편집을 연다. 개체 선택 중의 Ctrl+N은 새 문서를 바로 열어 Ctrl+N,K 연속키가 없다."),
    mapped(39, A::Edit, "이전·다음 커서 위치", "Ctrl+= / Ctrl+Shift+=", X::Document,
        &[M::PreviousCaretPosition, M::NextCaretPosition], "Ctrl+= / Ctrl+Shift+=", C::BodyRead, V::Partial,
        "한글처럼 본문 캐럿이 바뀔 때마다(한 글자 이동·입력 포함) 앞 자리를 기록한다. 본문의 Ctrl+=는 화면 확대 대신 이 명령이다."),
    mapped(40, A::Edit, "문서 끼워넣기", "Ctrl+O", X::Document, &[M::InsertDocument], "Ctrl+O", C::Always, V::Partial,
        "HWP·HWPX 문서 하나를 고르고 글자 모양·문단 모양·스타일·쪽 모양 유지와 책갈피 넣기를 정해 넣는다."),
    // 보기
    mapped(41, A::View, "확대 축소", "", X::Document,
        &[M::SetZoomPercent, M::ZoomIn, M::ZoomOut, M::ActualSize, M::ZoomLock, M::PagesAuto, M::PagesSingle, M::PagesTwo, M::PagesFacing, M::PagesGrid],
        "Ctrl++ / Ctrl+- / 보기 > 확대/축소 / 보기 > 쪽 배열", C::Always, V::Full, ""),
    mapped(42, A::View, "쪽·폭 맞춤", "Ctrl+G,P / Ctrl+G,W", X::Document, &[M::FitPage, M::FitWidth],
        "Ctrl+G,P / Ctrl+G,W", C::Always, V::Full, ""),
    mapped(43, A::View, "조판 부호", "Ctrl+G,C", X::Document, &[], "보기 탭 / Ctrl+G 연속키", C::Always, V::Full, ""),
    mapped(44, A::View, "문단 부호", "Ctrl+G,T", X::Document, &[], "보기 탭 / Ctrl+G 연속키", C::Always, V::Full, ""),
    mapped(45, A::View, "투명 선", "", X::Document, &[], "보기 탭", C::Always, V::Full, ""),
    mapped(46, A::View, "쪽 윤곽", "Ctrl+G,L", X::Document, &[], "보기 탭 / Ctrl+G 연속키", C::Always, V::Full, ""),
    mapped(47, A::View, "교정 부호·그림 표시", "", X::Document, &[], "보기 탭", C::Always, V::Full, ""),
    mapped(48, A::View, "메모 표시·안내선", "", X::Document, &[], "보기 탭", C::Always, V::Full, ""),
    mapped(49, A::View, "한자 발음 표시", "", X::Document, &[M::ToggleHanjaReading, M::HanjaReadingSettings], "보기 탭 / 보기 > 한자 발음", C::Always, V::Full, ""),
    mapped(50, A::View, "격자 표시", "", X::Document, &[], "보기 탭", C::Always, V::Full, ""),
    mapped(51, A::View, "격자 설정", "", X::Document, &[M::GridSettings], "보기 > 격자 설정", C::Always, V::Full, ""),
    mapped(52, A::View, "개체 이동 안내선", "", X::Document, &[M::ToggleDrawingGuides, M::ToggleObjectGuides, M::ObjectGuideSettings],
        "보기 > 안내선", C::Always, V::Full, ""),
    mapped(53, A::View, "문서 보기 색", "", X::Document, &[], "보기 > 문서 보기 색", C::Always, V::Full,
        "컬러·회색조·고대비·어둡게·밝게·기본 테마·사용자 색으로 쪽을 그린다."),
    mapped(54, A::View, "기본 도구 상자", "Ctrl+F1", X::Document, &[M::ToggleBasicToolbar], "보기 메뉴", C::Always, V::Partial,
        "기본 아이콘 띠를 켜고 끈다. Ctrl+F1 키는 없다."),
    mapped(55, A::View, "서식 도구 상자", "", X::Document, &[M::ToggleFormatToolbar], "보기 메뉴", C::Always, V::Full, ""),
    mapped(56, A::View, "도구 상자 사용자 설정", "", X::Document, &[M::CustomizeToolbars, M::ToggleUserToolbar], "보기 메뉴", C::Always, V::Full, ""),
    mapped(57, A::View, "스타일 작업 창", "", X::Document, &[M::ParagraphStyle, M::CharacterStyle], "편집 메뉴 / Ctrl+1~0 / 보기 > 작업 창",
        C::BodyText, V::Full, ""),
    mapped(58, A::View, "탐색 작업 창", "Ctrl+F", X::Document, &[M::WorkspaceNavigationPane, M::PaneOutline, M::PanePages], "보기 > 작업 창 / 업무 메뉴", C::Always, V::Partial,
        "개요 보기와 쪽 모양 보기로 문서 안을 옮겨 다닌다. Ctrl+F는 찾기에 쓴다."),
    mapped(59, A::View, "책갈피·개요·클립보드 작업 창", "", X::Document,
        &[M::FindBodyBookmark, M::PreviousBodyBookmark, M::NextBodyBookmark, M::BodyBookmarks], "편집 메뉴 / 보기 > 작업 창", C::BodyRead, V::Full, ""),
    mapped(60, A::View, "번역·사전·스크립트 작업 창", "", X::Document,
        &[M::PaneOutline, M::PanePages, M::PaneClipboard, M::PaneStyles, M::PaneBookmarks, M::PaneObjects, M::PaneQuickRun, M::PaneDictionary, M::PaneSide],
        "보기 > 작업 창", C::Always, V::Partial,
        "작업 창은 개요·쪽 모양·클립보드·스타일·책갈피·개체 목록·빠른 실행·한자 사전이다. 번역은 작업 창 대신 도구 > 번역의 창에서 한다. 스크립트 작업 창은 없다."),
    mapped(61, A::View, "문서 탭·상황선·눈금자", "", X::Document,
        &[M::NextDocumentTab, M::PreviousDocumentTab, M::DocumentFocusView, M::ToggleHorizontalScrollBar, M::ToggleVerticalScrollBar,
            M::ToggleHorizontalRuler, M::ToggleVerticalRuler], "Ctrl+Tab / Ctrl+Shift+Tab / Ctrl+Shift+F6 / 보기 > 이동 막대/눈금자",
        C::Always, V::Full, ""),
    mapped(62, A::View, "편집 화면 분할", "Ctrl+W,H / Ctrl+W,V", X::Document,
        &[M::SplitNone, M::SplitHorizontal, M::SplitVertical, M::SplitBoth, M::NextSplitPane],
        "Ctrl+W,H / Ctrl+W,V / Ctrl+W,N / 보기 탭 / 세로 이동 막대 손잡이",
        C::Always, V::Partial,
        "Ctrl+W만 누르면 0.5초 뒤 탭을 닫는다."),
    mapped(63, A::View, "문서 창 배열", "Ctrl+W,M / Ctrl+G,Z", X::Document, &[M::MinimizeAllWindows, M::FullScreen],
        "Ctrl+W,M / Ctrl+G,Z / 보기 > 창 배열", C::Always, V::Partial,
        "모두 아이콘으로와 전체 화면이 있다. 창 배열 목록은 Jueony 창을 가로·세로·겹치게 놓는다."),
    // 입력
    mapped(64, A::Insert, "도형", "", X::Document,
        &[M::ShapeTextBox, M::ShapeVerticalTextBox, M::ShapeRectangle, M::ShapeEllipse, M::ShapeLine, M::ShapeArc,
            M::ShapePolygon, M::ShapeCurve, M::ShapeFreeLine, M::ShapeRoundRectangle, M::ShapePalette, M::DrawContinuously,
            M::ConnectorStraight, M::ConnectorStraightArrow, M::ConnectorStraightBoth, M::ConnectorBent, M::ConnectorBentArrow,
            M::ConnectorBentBoth, M::ConnectorCurved, M::ConnectorCurvedArrow, M::ConnectorCurvedBoth, M::ConnectorToStraight,
            M::ConnectorToBent, M::ConnectorToCurved, M::ConnectorNoArrow, M::ConnectorOneArrow, M::ConnectorTwoArrows,
            M::EditPolygonPoints, M::TogglePolygonClosed], "입력 > 도형 / 연결선", C::BodyText, V::Full,
        "끌어서 그린다. 도형 모음은 Jueony가 만든 다각형이다."),
    mapped(65, A::Insert, "그림", "Ctrl+N,I", X::Document, &[M::InsertPng, M::InsertPictureByDrag, M::ReplacePicture, M::SavePicture, M::SaveAllPictures,
        M::ReducePictures, M::EmbedPicture, M::RefreshLinkedPictures, M::PictureInformation, M::ResizePicture, M::DeletePicture], "Ctrl+N,I",
        C::BodyTextOrCellCaret, V::Partial, "PNG·JPEG·BMP·TIFF·GIF·WebP·SVG·WMF·EMF 파일을 여러 개 함께 넣거나 연결한다. 바꾸기·저장·용량 줄이기·연결 새로 고침이 있다."),
    mapped(66, A::Insert, "그리기마당·스크린샷·OCR", "", X::Document, &[M::DrawingGallery, M::RegisterDrawingPiece, M::SaveObjectAsPicture, M::InsertScreenShot,
        M::ImportPdfOcrCopy], "입력 > 그림 / 파일 메뉴", C::Always, V::Partial,
        "그리기마당은 주어니가 그린 조각과 사용자가 등록한 개체를 넣는다. 스크린 샷은 창 하나나 끌어서 고른 영역을 넣는다. OCR은 스캔 PDF 한 쪽만 된다."),
    mapped(67, A::Insert, "표 만들기", "Ctrl+N,T", X::Document, &[M::InsertTable, M::InsertTableGrid], "Ctrl+N,T / 편집·입력 탭", C::BodyTextOrCellCaret, V::Full, ""),
    mapped(68, A::Insert, "표 그리기·지우개", "", X::Document, &[M::DrawTable, M::EraseTable], "입력 > 표", C::Editable, V::Full,
        "쪽 위를 끌어 한 칸짜리 표를 그리고, 표 안을 끌어 줄·칸·대각선을 긋는다. 지우개는 선을 사이에 둔 두 셀을 합치거나 선을 없앤다."),
    mapped(69, A::Insert, "문자열-표 변환", "", X::Document,
        &[M::ConvertTabularText, M::ConvertTableToText], "입력 탭 / 표", C::Editable, V::Partial,
        "문자열을 표로·표를 문자열로 창은 한글과 같다. 한 쪽 본문의 문자열과 단순한 표만 바꾼다."),
    mapped(70, A::Insert, "차트 생성", "", X::Document, &[M::InsertChart, M::InsertChartFromTable, M::ChangeChartKind], "입력 > 차트", C::BodyTextOrCellCaret, V::Full, ""),
    mapped(71, A::Insert, "차트 데이터 편집", "", X::Object, &[M::EditChartData, M::ChartTurnRows, M::ChartParts, M::ChartDesign, M::ChartFormat, M::ChartSeries],
        "차트 탭 / 입력 > 차트 / 차트 두 번 누르기", C::ObjectSelected, V::Full, "표면형은 종류를 새로 고르지 않는 한 데이터와 서식만 고친다."),
    mapped(72, A::Insert, "글상자", "Ctrl+N,B", X::Document,
        &[M::ShapeTextBox, M::ShapeVerticalTextBox, M::EditTextBox, M::ViewTextBoxParagraphs], "Ctrl+N,B / Enter / P / F2",
        C::ObjectSelected, V::Partial, "Ctrl+N,B는 쪽 위를 끌어 가로 글상자를 그린다. 세로 글상자는 도형 메뉴로 넣는다."),
    mapped(73, A::Insert, "멀티미디어", "", X::Document, &[M::InsertVideo, M::InsertSound, M::PlayVideo], "입력 > 멀티미디어", C::BodyText, V::Full,
        "동영상은 파일을 포함하거나 연결하고 웹 태그도 넣는다. 소리는 아이콘 개체로 넣고, 소리 넣기 창에서 마이크로 녹음할 수 있다."),
    mapped(74, A::Insert, "수식", "Ctrl+N,M", X::Document, &[M::InsertEquation, M::EditEquation, M::DeleteEquation, M::InspectEquation],
        "Ctrl+N,M", C::BodyText, V::Full, ""),
    mapped(75, A::Insert, "글맵시", "", X::Document, &[M::InsertTextArt, M::EditTextArt, M::TextArtLeft, M::TextArtRight, M::TextArtCenter,
        M::TextArtJustify, M::TextArtDistribute, M::TextArtShadowNone, M::TextArtShadowApart, M::TextArtShadowJoined], "입력 > 글맵시 / 글맵시 탭", C::BodyText, V::Full, ""),
    mapped(76, A::Insert, "OLE 개체", "Ctrl+N,O", X::Document, &[M::InsertOleObject, M::EditOleObject, M::OleObjectProperties, M::OleLinks], "Ctrl+N,O", C::BodyTextOrCellCaret, V::Partial,
        "Windows 개체 삽입 창으로 새로 만들거나 파일로부터 만든 개체를 글자처럼 넣고, 아이콘으로 표시도 한다. 두 번 누르면 그 프로그램이 열어 고친 것을 되받고, 개체 속성은 크기만 바꾼다. 연결은 문서 형식에 담을 수 없어 끈다."),
    mapped(77, A::Insert, "필드", "Ctrl+K,E", X::Document, &[M::FieldInput, M::EditBodyInputField, M::FillBodyFormFields], "Ctrl+K,E",
        C::BodyTextOrCellCaret, V::Partial, "필드 입력 창은 누름틀·사용자 정보·문서 요약·작성한 날짜·파일 이름/경로를 넣는다. 필드 값은 넣을 때의 값이다."),
    mapped(78, A::Insert, "양식 개체", "", X::Document,
        &[M::InsertFormPushButton, M::InsertFormCheckBox, M::InsertFormComboBox, M::InsertFormRadioButton, M::InsertFormEdit,
            M::InsertFormListBox, M::InsertFormScrollBar, M::FormDesignMode, M::FormProperties, M::FormCharacterShape, M::FormRadioGroup],
        "입력 > 양식 개체", C::BodyText, V::Partial,
        "일곱 가지 양식 개체를 캐럿 자리에 넣고, 양식 편집 상태에서 골라 속성·글자 모양·라디오 그룹을 바꾼다. 명령 단추의 스크립트는 실행하지 않는다."),
    mapped(79, A::Insert, "캡션", "Ctrl+N,C", X::Object,
        &[M::CaptionBottom, M::CaptionTop, M::CaptionLeftTop, M::CaptionLeftMiddle, M::CaptionLeftBottom, M::CaptionRightTop, M::CaptionRightMiddle,
            M::CaptionRightBottom, M::CaptionNone, M::CaptionNumber, M::EditObjectCaption, M::EditFirstTableCaption],
        "Ctrl+N,C / 입력 > 캡션 넣기", C::ObjectSelected, V::Partial,
        "고른 개체나 캐럿이 있는 표의 여덟 자리에 자동 번호가 든 캡션을 넣고 옮기고 없앤다. 글은 편집 메뉴의 창으로 고친다."),
    mapped(80, A::Insert, "문단 띠", "Ctrl+N,L", X::Document, &[], "Ctrl+N,L / 입력 > 문단 띠", C::BodyText, V::Full,
        "한글처럼 문단 폭의 검은 띠(높이 1.06mm)를 문단 왼쪽 위에 넣는다."),
    mapped(81, A::Insert, "상용구", "", X::Document, &[M::RegisterCommonSnippet, M::InsertCommonSnippet, M::ManageCommonSnippets,
            M::ItemPageNumber, M::ItemPageCount, M::ItemPageOfCount, M::ItemAuthor, M::ItemTitle, M::ItemLastSavedBy, M::ItemCreated, M::ItemLastSaved,
            M::ItemLastPrinted, M::ItemFileName, M::ItemFilePath, M::ItemAuthorPageDate, M::InsertDocumentProperty],
        "입력 탭 > 상용구 / 입력 > 상용구 항목 / 편집 메뉴", C::BodyText, V::Full, ""),
    mapped(82, A::Insert, "글자 겹치기", "", X::Document, &[M::InputHelperOverlap], "입력 > 입력 도우미 > 글자 겹치기",
        C::BodyText, V::Partial, "본문에는 한글처럼 글자 겹치기 조판 부호로 넣는다(겹치기 종류 14가지, 글자 크기 조절, 모양 안에 글자 겹치기). 표 칸(합친 칸·표 안의 표)·글상자·머리말/꼬리말·각주/미주에도 조판 부호로 넣는다. 머리말/꼬리말·각주/미주는 따로 뜨는 편집 상자에서 고친다."),
    mapped(83, A::Insert, "로마자·외래어 표기", "", X::Document,
        &[M::RomanizeSelection, M::InputHelperLoanword, M::InputHelperRomanRegister], "입력 > 입력 도우미", C::BodyText, V::Partial,
        "로마자로 바꾸기는 등록한 표기를 먼저 쓰고 국어의 로마자 표기법으로 바꾼다. 외래어 표기는 사전 없이 사용자가 적은 한글 표기로 바꾸고 기억한다."),
    mapped(84, A::Insert, "표 자동 채우기", "A", X::Cells,
        &[M::FillTableIntegers, M::FillTableDatesDaily, M::FillTableDatesWeekly, M::FillTableDatesDayInterval,
            M::FillTableDatesMonthly, M::FillTableDatesYearly, M::FillTableFormulas, M::FillTableFormulaValues,
            M::FillTableCopies, M::AutoFillTable, M::AutoFillContents],
        "A / 편집 메뉴 / 셀 블록 빠른 메뉴", C::CellBlock, V::Full,
        "A는 요일·십간·십이지·월·가나다·ABC 같은 목록, 사용자 목록, 숫자와 날짜의 규칙을 찾아 채운다. 자동 채우기 내용 창에서 사용자 목록을 만든다."),
    mapped(85, A::Insert, "각주", "Ctrl+N,N", X::Document, &[M::AddFootnote, M::EditFootnote, M::PreviousFootnote, M::NextFootnote,
            M::PreviousNote, M::NextNote, M::DeleteNote, M::ConvertNote, M::ConvertFootnotes, M::ConvertEndnotes, M::ExchangeNotes, M::SaveNotes, M::RestoreNoteNumber],
        "Ctrl+N,N", C::BodyText, V::Full, ""),
    mapped(86, A::Insert, "미주", "Ctrl+N,E", X::Document,
        &[M::AddEndnote, M::EditEndnote, M::ViewBodyEndnote, M::ViewDirectCellEndnote, M::PreviousEndnote, M::NextEndnote],
        "Ctrl+N,E", C::BodyText, V::Full, ""),
    mapped(87, A::Insert, "각주·미주 모양", "", X::Document, &[M::NoteShape], "입력 > 주석 > 각주/미주 모양", C::Editable, V::Partial,
        "주석 모양 창(각주 모양·미주 모양 탭)에서 번호 모양·장식 문자·시작 번호·번호 매기기·구분선·여백·내용 번호 크기·위치를 바꿔 저장한다. 쪽마다 새로 시작은 구역 안에서 차례로 매기고, 단 각주 위치·각주 세로 위치·작게는 저장만 한다. 적용 범위 새 구역으로는 캐럿에서 구역을 나누고 새 구역에 두 탭의 모양을 쓴다. 대화 상자 설정은 구성에서 두 탭의 값을 이름으로 저장해 두고 목록에서 골라 채운다."),
    mapped(88, A::Insert, "날짜·시간·파일명", "", X::Document, &[M::InsertCalendarStampNow, M::InsertCalendarCode, M::InsertCalendarStamp], "Ctrl+K,D / Ctrl+K,C / Ctrl+K,F / 입력 탭", C::BodyTextOrCellCaret, V::Full,
        "날짜·시간은 문자열이나 코드로 넣는다. 파일 이름은 상용구 항목에 있다."),
    mapped(89, A::Insert, "덧말", "", X::Document, &[M::EditRuby, M::RemoveRuby], "입력 > 덧말 넣기 / 빠른 메뉴 / 편집 > 고치기 / 두 번 누르기", C::BodyText, V::Partial,
        "본문 문단과 표 칸에 덧말을 넣고, 빠른 메뉴·고치기(Ctrl+N,K)로 고치거나 지운다(두 번 누르기는 본문만). 덧말 바로 뒤 Backspace·바로 앞 Delete는 물은 뒤 본말과 함께 지운다. 넓은 덧말은 장평으로 좁힌다."),
    mapped(90, A::Insert, "문자표", "Ctrl+F10", X::Document, &[M::InsertSymbol], "Ctrl+F10", C::BodyText, V::Full, ""),
    mapped(91, A::Insert, "한자 입력", "F9", X::Document, &[M::ConvertHanja, M::RegisterHanjaWord, M::InputHanjaByRadical, M::InputHanjaByMeaning], "F9 / Ctrl+Alt+F9 / Ctrl+F9 / Ctrl+Shift+F9", C::BodyText, V::Partial,
        "Unihan 읽기로 한 글자씩 바꾸고, 등록한 낱말과 libhangul 사전 낱말도 바꾼다. 부수·총획수 입력과 새김 입력이 있다."),
    mapped(92, A::Insert, "메모", "", X::Document,
        &[M::InsertBodyMemo, M::EditBodyMemo, M::DeleteBodyMemo, M::FindBodyMemo, M::PreviousBodyMemo, M::NextBodyMemo,
            M::ToggleMemos, M::ToggleMemoGuides, M::ToggleMemoPane, M::MemoShapeDialog],
        "입력·편집 메뉴", C::BodyText, V::Partial,
        "블록이나 커서가 있는 낱말에 메모를 달고 쪽 옆 상자에서 바로 고친다. 메모에 다는 댓글은 없다."),
    mapped(93, A::Insert, "상호 참조", "Ctrl+K,R", X::Document, &[M::InsertCrossReference], "Ctrl+K,R / 입력 > 상호 참조",
        C::BodyText, V::Partial, "표·그림·수식·각주·미주·개요·책갈피를 가리키는 참조를 한글과 같은 필드로 넣고, 고치기로 종류·내용·대상을 바꾼다. 표 칸·글상자 안의 대상과 블록 책갈피(책갈피 내용), 새 번호를 따른 번호를 다루고, 열 때와 저장·인쇄 앞에서 보이는 글을 새로 고친다. 하이퍼링크로 연결(클릭으로 대상에 감)을 넣고 고친다. 다른 문서의 대상은 없다."),
    mapped(94, A::Insert, "책갈피", "Ctrl+K,B", X::Document,
        &[M::AddBodyBookmark, M::RenameBodyBookmark, M::DeleteBodyBookmark, M::FindBodyBookmark, M::PreviousBodyBookmark,
            M::NextBodyBookmark, M::BackBodyBookmark, M::ForwardBodyBookmark], "Ctrl+K,B", C::BodyText, V::Full,
        "Ctrl+K,B는 캐럿 위치에 책갈피를 추가한다."),
    mapped(95, A::Insert, "하이퍼링크", "Ctrl+K,H", X::Document, &[M::InsertHyperlink, M::HyperlinkBack, M::HyperlinkForward],
        "Ctrl+K,H / Ctrl+Q,B / Ctrl+Q,R", C::Always, V::Partial,
        "웹 주소 링크만 넣는다. 클릭은 웹·전자 우편 주소를 열고 같은 문서나 HWP 문서의 책갈피로 가며, 하이퍼링크 이전·다음으로 되짚는다."),
    // 서식
    mapped(96, A::Format, "글자 모양", "Alt+L", X::Document,
        &[M::CharacterShapeDialog, M::FontHangul, M::FontLatin, M::FontHanja, M::FontJapanese, M::FontOther, M::FontSymbol,
            M::FontUser, M::Bold, M::Italic, M::Underline, M::CharacterStyle, M::Strikethrough, M::CharacterBorder,
            M::HighlightText, M::HighlightColour, M::RemoveHighlight, M::PreviousHighlight, M::NextHighlight,
            M::TextColourBlack, M::TextColourRed, M::TextColourBlue, M::TextColourPurple, M::TextColourGreen, M::TextColourYellow,
            M::TextColourCyan, M::TextColourWhite], "Alt+L / 서식 탭 / Ctrl+M 연속키", C::Editable, V::Full,
        "글자 모양 창은 기본·확장·테두리/배경 탭이 있다. 글자 색·형광펜·취소선·글자 테두리는 바로 켜고 끈다."),
    mapped(97, A::Format, "문단 모양", "Alt+T", X::Document,
        &[M::ParagraphShapeDialog, M::ParagraphFirstLineIndent, M::ParagraphSpacingAfter, M::ParagraphTabs,
            M::ParagraphSolidBackground, M::ParagraphSolidBorder, M::SingleLineInput, M::KeepWithNextParagraph, M::ProtectParagraph,
            M::InsertLineTabs, M::RemoveLineTabs, M::ParagraphLeftToRight, M::ParagraphRightToLeft], "Alt+T / 서식 탭", C::Editable, V::Full,
        "문단 모양 창에서 확장, 탭 설정, 테두리/배경도 바꾼다. 한 줄로 입력·다음 문단과 함께·문단 보호는 바로 켜고 끈다."),
    mapped(98, A::Format, "스타일", "F6", X::Document,
        &[M::ParagraphStyle, M::ParagraphStyleRename, M::ParagraphStyleCreate, M::CharacterStyle, M::CharacterStyleCreate,
            M::UserStyleShortcuts, M::StyleMadang], "서식 탭 / 서식 > 스타일 / Ctrl+1~0", C::Editable, V::Partial,
        "서식 탭에 문서의 스타일 모음이 있다. F6은 채팅 구분선 포커스에 쓴다."),
    mapped(99, A::Format, "문단 번호", "Ctrl+K,N", X::Document,
        &[M::ToggleNumbering, M::NumberBulletDialog, M::ParagraphNumbering, M::CreateBasicNumbering, M::CloneBasicNumbering],
        "Ctrl+K,N / Ctrl+Shift+Insert / Alt+Shift+Insert", C::Editable, V::Full,
        "Ctrl+K,N은 글머리표 및 문단 번호 창을 문단 번호 탭으로 연다. Ctrl+Shift+Insert는 한글처럼 문단 번호를 바로 켜고 끄고, \
         Alt+Shift+Insert는 1부터 새 번호로 시작한다."),
    mapped(100, A::Format, "글머리표", "Ctrl+Shift+Delete", X::Document, &[M::ParagraphBullet, M::CreateBasicBullet, M::ToggleBullet, M::BulletDialog,
            M::TogglePictureBullet, M::PictureBulletDialog],
        "서식 탭 / Ctrl+Shift+Delete", C::Editable, V::Full, ""),
    mapped(101, A::Format, "개요 번호", "Ctrl+Insert", X::Document, &[M::ParagraphOutline], "편집 메뉴 / Ctrl+Insert", C::BodyText, V::Partial,
        "블록 없이 누른 Ctrl+Insert는 한글처럼 개요를 켜고 끈다(블록이 있으면 복사). 개요 번호 모양은 Ctrl+K,O."),
    mapped(102, A::Format, "단계 증가·감소", "Ctrl+Num- / Ctrl+Num+", X::Document, &[M::ParagraphOutline],
        "편집 메뉴 / Ctrl+Num- / Ctrl+Num+", C::BodyText, V::Partial,
        "문단 번호와 개요의 수준을 한 단계 올리고 내린다. 문단 번호는 7수준까지다(한글은 10수준)."),
    mapped(103, A::Format, "진하게·기울임·밑줄", "Ctrl+B / Ctrl+I / Ctrl+U", X::Document, &[M::Bold, M::Italic, M::Underline],
        "Ctrl+B / Ctrl+I / Ctrl+U", C::Editable, V::Full, ""),
    mapped(104, A::Format, "위·아래 첨자", "Alt+Shift+P / Alt+Shift+S", X::Document, &[M::BodySuperscript, M::BodySubscript],
        "Alt+Shift+P / Alt+Shift+S / Ctrl+Alt+A", C::Editable, V::Full, ""),
    mapped(105, A::Format, "보통 모양", "Alt+Shift+C", X::Document, &[M::NormalCharacterShape], "Alt+Shift+C",
        C::Editable, V::Partial, "블록의 글자 속성을 모두 끄고, 블록이 없으면 다음에 칠 글자에 적용한다."),
    mapped(106, A::Format, "크기·자간·장평 조정", "", X::Document, &[M::BodySizeLarger, M::BodySizeSmaller, M::NarrowerSpacing, M::WiderSpacing, M::NarrowerRatio, M::WiderRatio],
        "Ctrl+] / Ctrl+[ / Alt+Shift+E·R·N·W·J·K / 서식 탭", C::Editable, V::Full,
        "글자 크기, 글꼴 순환(Alt+Shift+F/G), 자간(Alt+Shift+N/W)과 장평(Alt+Shift+J/K)을 한 단계씩 바꾼다."),
    mapped(107, A::Format, "문단 정렬", "", X::Document,
        &[M::ParagraphLeft, M::ParagraphCenter, M::ParagraphRight, M::ParagraphJustify, M::ParagraphDistribute, M::ParagraphSplit],
        "편집 > 문단 정렬", C::Editable, V::Full,
        "표 셀과 셀 블록, 글상자에서도 여섯 정렬을 모두 쓴다."),
    mapped(108, A::Format, "빠른 내어쓰기", "Shift+Tab", X::Document, &[M::QuickHangingIndent], "Shift+Tab",
        C::BodyText, V::Partial, "캐럿 위치에 둘째 줄부터 맞춘다."),
    mapped(109, A::Format, "문단 여백·첫줄 빠른키", "", X::Document, &[M::ParagraphFirstLineIndent],
        "Ctrl+F5~F8 / Ctrl+Alt+F5~F8 / Ctrl+Shift+G·D·F·I", C::BodyText, V::Full, ""),
    mapped(110, A::Format, "스타일 번호 바로키", "Ctrl+1..0", X::Document, &[M::UserStyleShortcuts, M::ApplyStyle11, M::ApplyStyle12, M::ApplyStyle13,
        M::ApplyStyle14, M::ApplyStyle15, M::ApplyStyle16, M::ApplyStyle17, M::ApplyStyle18, M::ApplyStyle19, M::ApplyStyle20],
        "Ctrl+1~0 / Ctrl+Alt+1~0", C::BodyText, V::Full, "11번부터 20번까지는 Ctrl+Alt와 함께 누른다."),
    // 쪽
    mapped(111, A::Page, "편집 용지", "F7", X::Document, &[M::PageSetup, M::AllSectionsPageSetup, M::SectionRangePageSetup],
        "F7", C::Editable, V::Full, ""),
    mapped(112, A::Page, "글자 방향", "", X::Document,
        &[M::TextDirectionHorizontal, M::TextDirectionRotatedLatin, M::TextDirectionUprightLatin, M::TextDirectionSettings],
        "쪽 > 글자 방향", C::Editable, V::Partial,
        "구역(현재·새 구역·문서 전체·블록), 셀과 셀 블록, 글상자에 쓴다."),
    mapped(113, A::Page, "쪽 테두리·배경", "", X::Document,
        &[M::PageBorderDialog, M::SectionPageBorderPolicy, M::SectionSolidBackground, M::SectionOddBackground, M::SectionEvenBackground,
            M::SectionPngBackground, M::SectionPageGradient, M::SectionOddGradient, M::SectionEvenGradient], "쪽 > 쪽 테두리/배경",
        C::Editable, V::Partial, "한글과 같은 쪽 테두리/배경 창이 있다. 그림 효과·워터마크와 색·그림을 함께 채우기는 없다."),
    mapped(114, A::Page, "바탕쪽", "", X::Document, &[M::MasterPageEdit, M::MasterPageKinds, M::MasterPreviousSection, M::MasterNextSection,
        M::MasterPrevious, M::MasterNext, M::MasterDelete, M::MasterDeleteSection, M::MasterDeleteAll, M::MasterToFront, M::MasterHideFirst,
        M::MasterImport, M::MasterLinkPrevious, M::MasterOverlap, M::MasterNewSection, M::MasterShowMargins, M::StoryScreenClose,
        M::SectionMasterLine, M::SectionMasterPosition], "쪽 > 바탕쪽", C::Editable,
        V::Full, "현재 쪽의 바탕쪽을 그 자리에서 편집한다. 없으면 바탕쪽 창에서 종류와 적용 범위를 골라 만든다."),
    mapped(115, A::Page, "머리말·꼬리말", "Ctrl+N,H", X::Document,
        &[M::HeaderFooterDialog, M::EditHeader, M::EditFooter, M::CreateHeader, M::CreateFooter, M::DeleteHeader, M::DeleteFooter, M::CenterHeader,
            M::CenterFooter, M::BoldHeader, M::BoldFooter, M::HeaderFooterPrevious, M::HeaderFooterNext, M::HeaderFooterDelete], "Ctrl+N,H", C::BodyText, V::Full,
        "Ctrl+N,H는 머리말/꼬리말 창을 열고, 고른 자리에 이미 있으면 그것을 편집한다."),
    mapped(116, A::Page, "쪽 번호 매기기", "Ctrl+N,P", X::Document,
        &[M::PageNumberPlacement, M::InsertCurrentPageNumber, M::InsertPageCount, M::InsertPageNumberOfCount, M::InsertPageNumberDialog],
        "Ctrl+N,P / 쪽 > 쪽 번호 넣기", C::BodyText, V::Full, "쪽 번호 넣기는 커서 자리에 현재 쪽 번호와 전체 쪽수를 고른 모양으로 넣는다."),
    mapped(117, A::Page, "새 번호 시작", "", X::Document, &[M::InsertNewNumber], "쪽 > 새 번호로 시작", C::BodyText, V::Full,
        "새 번호로 시작 창에서 다시 매길 번호 종류와 시작 번호를 골라 캐럿 자리에 넣는다."),
    mapped(118, A::Page, "쪽 감추기", "Ctrl+N,S", X::Document, &[M::HideBodyPage], "Ctrl+N,S", C::BodyText, V::Full, ""),
    mapped(119, A::Page, "줄 번호", "", X::Document, &[M::SectionLineNumbers, M::LineNumbersShow, M::LineNumbersSkipParagraph],
        "쪽 > 줄 번호", C::Editable, V::Full, ""),
    mapped(120, A::Page, "쪽 나누기", "Ctrl+Enter / Ctrl+J", X::Document, &[M::InsertPageBreak], "Ctrl+Enter / Ctrl+J",
        C::BodyText, V::Full, ""),
    mapped(121, A::Page, "단 나누기", "Ctrl+Shift+Enter", X::Document, &[M::InsertColumnBreak], "Ctrl+Shift+Enter",
        C::BodyText, V::Full, ""),
    mapped(122, A::Page, "단 설정", "", X::Document,
        &[M::SectionColumnsDialog, M::SectionTwoColumns, M::SectionOneColumn, M::SectionThreeColumns, M::SectionLeftColumns,
            M::SectionRightColumns, M::MoveToLeftColumn, M::MoveToRightColumn],
        "쪽 > 단 / Ctrl+Alt+← / Ctrl+Alt+→", C::Editable, V::Full, ""),
    mapped(123, A::Page, "단 설정 나누기", "Ctrl+Alt+Enter", X::Document, &[M::InsertMultiColumnBreak, M::MultiColumnBreakDialog],
        "Ctrl+Alt+Enter / 편집 메뉴", C::BodyText, V::Partial,
        "Ctrl+Alt+Enter는 지금 단 설정 그대로 바로 나눈다. 너비가 다른 단 영역은 다단 설정 나누기 창에서 단 수·간격을 정한다."),
    mapped(124, A::Page, "구역 설정", "Ctrl+N,G", X::Document, &[M::SectionSettings, M::SectionDefaultTabs, M::SectionRangePageSetup],
        "Ctrl+N,G / 쪽 탭", C::Editable, V::Partial, "시작 쪽·개체 번호, 첫 쪽 감추기, 빈 줄 감추기, 단 사이·기본 탭 간격을 바꾼다. 선택한 문자열만 새 구역으로 만드는 범위는 없다."),
    mapped(125, A::Page, "구역 나누기", "Alt+Shift+Enter", X::Document,
        &[M::InsertSectionBreak, M::MergeBodySection, M::RemoveEmptySection], "Alt+Shift+Enter", C::BodyText, V::Full, ""),
    mapped(126, A::Page, "원고지·라벨", "", X::Document, &[M::ManuscriptDocument, M::LabelDocument, M::LabelAddPage], "쪽 탭",
        C::Always, V::Partial,
        "원고지와 라벨 문서를 만들고 라벨 쪽을 더한다. 용지는 한컴 목록 대신 Jueony의 흔한 크기 격자(라벨은 A4)를 쓴다."),
    mapped(127, A::Page, "쪽 삭제", "", X::Document, &[M::DeletePage, M::CopyPage, M::PastePage, M::RemoveBodyPage], "쪽 메뉴", C::Editable, V::Full, ""),
    // 보안
    mapped(128, A::Security, "문서 암호 설정·변경·해제", "", X::Document, &[M::ProtectOriginal, M::ChangeDocumentPassword, M::UnlockWriting, M::SavePasswordCopy], "보안 메뉴",
        C::Always, V::Partial,
        "열린 문서에 열기 암호와 쓰기 암호를 걸고, 바꾸고, 풀며 다음 저장에 적용한다. 쓰기 암호는 Jueony에서만 확인한다."),
    mapped(129, A::Security, "배포용 문서 저장·편집", "", X::Document, &[M::SaveDistribution, M::EditDistribution, M::ChangeDistributionPassword],
        "보안 메뉴", C::Always, V::Partial,
        "인쇄·복사 제한을 고른 HWP 배포용 문서를 만들고 읽기 전용으로 연다. 암호로 편집·변경·해제한다. HWPX 배포용 문서는 만들지 않는다."),
    mapped(130, A::Security, "개인정보 보호·해제", "", X::Document, &[M::PrivacyProtect, M::PrivacyProtectSelection, M::PrivacyRelease, M::PrivacyPasswordChange],
        "보안 > 개인 정보 보호", C::Editable, V::Partial,
        "전화번호·주민등록번호 같은 개인 정보를 찾아 암호로 가리고, 암호로 되돌리거나 암호를 바꾼다. 가린 원래 값은 암호화해 문서에 저장하므로 다시 연 뒤에도 풀 수 있다. 한글에서 보호한 것은 한글에서 푼다."),
    mapped(131, A::Security, "문서 보안 설정", "", X::Document, &[M::DocumentSecurityLevel], "보안 메뉴", C::Always, V::Full, ""),
    // 검토
    mapped(132, A::Review, "교정 부호·자료 연결", "", X::Document,
        &[M::ProofMarkClipping, M::ProofMarkChange, M::ProofMarkErase, M::ProofMarkAttach, M::ProofMarkLineAttach,
            M::ProofMarkSawtooth, M::ProofMarkThinking, M::ProofMarkPraise, M::ProofMarkLine, M::ProofMarkSpace,
            M::ProofMarkInsert, M::ProofMarkSymbol, M::ProofMarkLineBreak, M::ProofMarkLineSpace,
            M::ProofMarkMemo, M::ProofMarkLineLink, M::ProofMarkTransfer, M::ProofMarkLineTransfer,
            M::ProofMarkRightMove, M::ProofMarkLeftMove, M::ProofMarkDataLink, M::ToggleProofMarks],
        "검토 > 교정 부호", C::BodyText, V::Full, ""),
    mapped(133, A::Review, "변경 내용 추적·표시", "", X::Document,
        &[M::TrackChangesToggle, M::ShowOriginalText, M::ShowOriginalWithChanges, M::ShowFinalWithChanges, M::ShowFinalText,
            M::AcceptChangeAtCaret, M::RejectChangeAtCaret, M::AcceptTrackedChanges, M::RejectTrackedChanges,
            M::PreviousTrackedChange, M::NextTrackedChange, M::TrackShowText, M::TrackShowFormats, M::TrackShowNotes,
            M::TrackShowMemos, M::TrackUserName, M::TrackProtection, M::AcceptChangeNext, M::AcceptChangePrevious,
            M::RejectChangeNext, M::RejectChangePrevious, M::AcceptShownChanges, M::RejectShownChanges,
            M::CurrentDocumentHistory, M::CompareBody],
        "검토 > 변경 내용 추적", C::Always, V::Partial,
        "표의 줄·칸을 넣고 지운 것과 개체 속성을 바꾼 것은 기록하지 않는다. 검토자를 골라 보는 기능이 없다."),
    mapped(134, A::Review, "문서 이력", "", X::Document, &[M::DocumentVersions, M::CurrentDocumentHistory], "검토 > 문서 이력 관리", C::Always, V::Full, ""),
    mapped(135, A::Review, "문서 비교", "", X::Document, &[M::CompareDocuments, M::CompareBody], "검토 > 문서 비교", C::Always, V::Full, ""),
    mapped(136, A::Review, "메모 넣기·모양·표시", "", X::Document,
        &[M::InsertBodyMemo, M::EditBodyMemo, M::DeleteBodyMemo, M::FindBodyMemo, M::ToggleMemos, M::MemoShapeDialog], "검토 탭 / 메모 탭 / 검토 > 새 메모",
        C::BodyText, V::Full, "커서가 메모 안에 있으면 메모 탭이 나온다."),
    // 도구
    mapped(137, A::Tools, "맞춤법", "F8", X::Document, &[M::SpellingCheck], "도구 > 맞춤법", C::BodySelection, V::Partial,
        "맞춤법 사전 대신 AI 모델이 선택 범위의 맞춤법·띄어쓰기·문장 부호만 고친 안을 보이고 검토 뒤 바꾼다. F8 키와 사전 검사는 없다."),
    mapped(138, A::Tools, "한컴·한자·유의어 사전", "Shift+F6 / F12 / Shift+F9 / Ctrl+F12", X::Document,
        &[M::HancomDictionary, M::HanjaDictionary, M::Thesaurus, M::WordDictionary], "Shift+F6 / F12 / Shift+F9 / Ctrl+F12",
        C::Always, V::Partial, "한자 사전은 Unihan과 libhangul 자료로 찾는다. 국어·영어·유의어 사전 자료는 없어 그렇다고 알리고 한자 사전과 인터넷 사전을 연다."),
    mapped(139, A::Tools, "번역", "", X::Document,
        &[M::TranslateEnglish, M::TranslateKorean, M::TranslateJapanese, M::TranslateChinese, M::TranslateText, M::TranslateParagraph, M::TranslateDocument, M::TranslateCancel],
        "도구 > 번역", C::Always, V::Full, "연결한 AI 모델이 블록·문단·문서 전체를 고른 언어로 옮긴다. 보낼 내용을 먼저 확인하고, 이 문서에 넣을 때는 검토한 뒤 바꾸며, 문서 전체는 새 문서로 연다."),
    mapped(140, A::Tools, "빠른 교정·자동 실행", "Shift+F8", X::Document, &[], "도구 > 빠른 교정 / Shift+F8", C::Always, V::Partial,
        "빠른 교정 내용 창, 입력 중 자동 바꾸기와 효과음이 있다. 입력기 자동 실행은 Windows에 맡겨 흐리게 둔다."),
    mapped(141, A::Tools, "메일 머지", "Alt+M", X::Document, &[M::InsertMailMergeField, M::MakeMailMerge, M::FillBodyFormFields], "Ctrl+K,M / Alt+M", C::Editable, V::Partial,
        "이름으로 필드를 만들고, 한글 자료 파일이나 CSV 파일의 레코드마다 문서를 채워 화면이나 파일로 낸다. 주소록·DBF·프린터·메일 출력은 없다."),
    mapped(142, A::Tools, "스크립트 매크로", "Alt+Shift+H", X::Document, &[M::DefineKeyMacro, M::RunKeyMacro, M::PauseKeyMacro, M::StopKeyMacro, M::DocumentMacros, M::MacroSecurityLevel, M::MacroReplace, M::MacroLibrary],
        "Alt+Shift+H / Alt+Shift+L / Alt+Shift+X / Alt+1…0·-", C::Editable, V::Partial,
        "22칸의 매크로를 정의(키 기록)하고 스크립트로 보고 고치며 반복 실행, 일시 중지, 중지한다. 문서에 든 스크립트는 지원하는 명령만 쓸 때 실행한다. 한글 액션과 글자·문단 모양, 바꾸기, 표 만들기, 편집 용지 매개 변수는 알지만 파일을 다루는 액션은 받지 않는다."),
    mapped(143, A::Tools, "차례·색인", "", X::Document,
        &[M::MakeContents, M::RefreshContents, M::RefreshAllContents, M::MarkContentsTitle, M::HideContents, M::IndexMake, M::IndexMark],
        "도구 > 차례/색인 / Ctrl+K,T·S·U·A·I", C::BodyText, V::Partial,
        "개요·스타일·차례 코드와 표·그림·수식으로 차례를 필드나 글자로 만들고, 한글이 만든 차례 필드도 새로 고친다. \
         색인 표시는 이 세션에서 단 것만 색인으로 만든다."),
    mapped(144, A::Tools, "참고 문헌", "", X::Document, &[M::CitationAdd, M::CitationManage, M::CitationBibliography, M::CitationRefresh],
        "도구 > 참고 문헌", C::BodyText, V::Full,
        "인용과 참고 문헌 목록을 필드로 넣고, 스타일을 바꾸거나 새로 고치면 함께 바뀐다."),
    mapped(145, A::Tools, "문서 찾기", "", X::Document, &[], "도구 > 문서 찾기", C::Always, V::Partial,
        "고른 폴더의 문서를 본문 글자·제목·지은이·고친 날짜·종류·크기로 찾아 연다. 이 컴퓨터의 파일만 읽는다."),
    mapped(146, A::Tools, "개인 정보 변환", "", X::Document, &[M::PrivacyReplaceNow, M::PrivacyFindReplace],
        "도구 > 개인 정보 바꾸기", C::Editable, V::Full,
        "전화번호·카드 번호·전자 우편·주민등록번호 따위를 찾아 고른 문자로 가린다. 바로 바꾸기와 찾아서 바꾸기가 있다."),
    mapped(147, A::Tools, "프레젠테이션", "Ctrl+K,P", X::Document, &[M::RunPresentation, M::PresentationSettings, M::PresentationRange, M::PreviousPresentationSection, M::NextPresentationSection], "Ctrl+K,P / 도구 메뉴", C::Always, V::Partial,
        "프레젠테이션 구역을 만들지 묻고 설정 창(배경 화면·그러데이션 유형·화면 전환·효과음·자동 시연)과 범위 창(문서 전체·일부분)을 연 뒤 구역별 배경과 화면 전환, 펜, 왼쪽 가장자리의 슬라이드 미리 보기로 전체 화면에 보인다."),
    mapped(148, A::Tools, "글자판 설정", "Alt+F1 / Alt+F2", X::Document, &[M::ShowKeyboardLayout, M::ChangeKeyboardLayout, M::ToggleAutoKeyboard],
        "Alt+F1 / Alt+F2 / 도구 > 글자판", C::Always, V::Partial,
        "Windows 입력기나 Jueony의 글자판(두벌식, 두벌식 옛글, 세벌식 최종·390·순아래, 쿼티, 드보락, 콜맥, 러시아어, 그리스어, 일본어 로마자·가나, 기호 다섯 가지)을 쓴다. 나머지 나라 말과 한글 로마자 글자판은 없다."),
    mapped(149, A::Tools, "COM 추가 기능", "", X::Document, &[M::OptionalModules], "도구 > 추가 기능 설정", C::Always, V::Partial,
        "다른 프로그램의 추가 기능은 불러오지 않고 Jueony의 추가 기능만 켜고 끈다."),
    mapped(150, A::Tools, "사용자 설정", "", X::Document, &[M::CustomizeToolbars, M::UserStyleShortcuts], "보기·편집 메뉴",
        C::Always, V::Full, ""),
    mapped(151, A::Tools, "환경 설정", "", X::Document,
        &[M::Preferences, M::AutoRecoverySettings, M::NewDocumentPaperDefaults, M::NewDocumentFontDefaults, M::SaveStartupView],
        "도구 > 환경 설정 / 파일·보기 메뉴", C::Always, V::Partial,
        "환경 설정 창은 한글의 탭 배치를 따르고 최근 문서, 편집, 백업·자동 저장, 사용자 정보, 최근 글꼴, 새 문서 용지, 금칙 문자, \
         개체 붙이기를 바꾼다. 나머지 항목은 흐리게 둔다."),
    mapped(152, A::Tools, "스킨 설정", "", X::Document, &[], "도구 > 스킨 설정", C::Always, V::Partial,
        "밝게·연한 회색·어둡게·시스템 설정과 사용자 정의 스킨(편집 창 배경, 제목·메뉴 영역 색), 도구 상자 배경 그림을 고른다. \
         한컴 스킨 그림은 쓰지 않는다."),
    // 표
    mapped(153, A::Table, "셀 속성", "P", X::Cells,
        &[M::TableProperties, M::TableCellSize, M::TableCellPadding, M::TableDefaultPadding, M::TableOuterMargin],
        "P (표 선택·셀 블록) / 표 디자인·표 레이아웃 탭", C::TableCell, V::Full, ""),
    mapped(154, A::Table, "각 셀 테두리·배경", "L / C", X::Cells, &[M::CellLookEach, M::CellFillDialog, M::TableProperties], "L / C (셀 블록) / 입력 > 셀 테두리",
        C::TableCell, V::Full, ""),
    mapped(155, A::Table, "여러 셀 테두리·배경", "B / F", X::Cells, &[M::CellLookAsOne], "B (셀 블록) / 입력 > 셀 테두리", C::TableCell, V::Full, ""),
    mapped(156, A::Table, "표 나누기", "Ctrl+N,A", X::Table, &[M::SplitTableAtRow], "Ctrl+N,A / 편집 메뉴 / 셀 빠른 메뉴",
        C::TableCell, V::Partial, "일반 본문 표의 캐럿 행 위에서 나눈다. 표 셀의 Ctrl+N은 연속키로만 받는다."),
    mapped(157, A::Table, "표 붙이기", "Ctrl+N,Z", X::Table, &[M::JoinTableWithNext], "Ctrl+N,Z / 편집 메뉴 / 셀 빠른 메뉴",
        C::TableCell, V::Partial, "일반 본문 표를 바로 다음 표와 붙인다. 표 셀의 Ctrl+N은 연속키로만 받는다."),
    mapped(158, A::Table, "행·열 추가", "Alt+Insert", X::Table,
        &[M::InsertTableStrips, M::InsertRowAbove, M::InsertRowBelow, M::InsertColumnLeft, M::InsertColumnRight], "Alt+Insert", C::TableCell, V::Full,
        "Alt+Insert는 방향과 줄/칸 수를 고르는 줄/칸 추가하기 창을 연다."),
    mapped(159, A::Table, "행·열 삭제", "Alt+Delete", X::Table, &[M::DeleteTableStrips, M::DeleteTableRow, M::DeleteTableColumn, M::DeleteTableCells],
        "Alt+Delete / Ctrl+E (셀 블록)", C::TableCell, V::Full,
        "Alt+Delete는 줄/칸 지우기 창을 연다. 줄이나 칸 전체 블록의 Ctrl+E는 셀을 남길지 묻는다."),
    mapped(160, A::Table, "셀 분할", "S", X::Cells, &[M::SplitTableCells, M::SplitTableCell, M::SubdivideBodyCell], "S / 셀 빠른 메뉴", C::TableCell, V::Full,
        "S는 줄·칸 개수와 줄 높이를 같게 나누기, 셀을 합친 후 나누기를 고르는 셀 나누기 창을 연다."),
    mapped(161, A::Table, "셀 병합", "M", X::Cells, &[M::MarkMergeStart, M::MergeTableCells], "M / 셀 빠른 메뉴", C::TableCell, V::Full,
        "M은 최상위 표의 F5 셀 블록과 한 단계 중첩 표의 같은 행 블록을 병합한다."),
    mapped(162, A::Table, "높이·너비 균등", "H / W", X::Cells, &[M::EqualTableRows, M::EqualTableColumns, M::TallerTableRows, M::ShorterTableRows,
            M::WiderTableColumns, M::NarrowerTableColumns], "H / W / 화살표", C::CellBlock, V::Full,
        "셀 블록의 Ctrl·Alt·Shift+화살표와 셀 경계 끌기도 크기를 바꾼다."),
    mapped(163, A::Table, "표마당", "", X::Table, &[M::TableGallery], "표 디자인 탭 / 입력 > 표", C::TableCell, V::Full,
        "커서가 표 안에 있으면 표 디자인·표 레이아웃 탭이 나오고, 표 디자인 탭에 표 스타일 모음이 있다."),
    mapped(164, A::Table, "표 뒤집기", "T", X::Object, &[M::TableFlip], "T (표 선택) / 편집 > 표 뒤집기", C::Editable, V::Full,
        "표 뒤집기 창에서 세 가지 대칭과 세 가지 회전, 여백 뒤집기로 표를 바꾼다. 합친 셀도 된다."),
    mapped(165, A::Table, "블록 계산", "Ctrl+Shift+S / Ctrl+Shift+A / Ctrl+Shift+P", X::Cells,
        &[M::TableBlockSum, M::TableBlockAverage, M::TableBlockProduct, M::CalculateTableCell],
        "Ctrl+Shift+S·A·P (셀 블록) / 편집 메뉴", C::TableCell, V::Full, "셀 블록 밖에서 Ctrl+Shift+S는 새 이름 저장이다."),
    mapped(166, A::Table, "쉬운 계산식", "", X::Table, &[M::CalculateTableCell, M::FillTableFormulas, M::FillTableFormulaValues],
        "편집 메뉴 / 셀 빠른 메뉴", C::TableCell, V::Partial, "계산 창과 수식 채우기로 실행한다."),
    mapped(167, A::Table, "계산식", "Ctrl+N,F", X::Table, &[M::TableFormula, M::CalculateTableCell, M::EditStoredTableFormula, M::FillTableFormulas],
        "Ctrl+N,F / 편집 메뉴 / 셀 빠른 메뉴", C::TableCell, V::Partial,
        "Ctrl+N,F와 표 > 계산식은 한글과 같은 계산식 창(계산식·함수·쉬운 범위·형식·세 자리마다 쉼표, 설정)을 열어 캐럿 자리에 넣고, 고치기도 그 창으로 고친다. 잘못된 계산식은 넣지 않는다."),
    mapped(168, A::Table, "자릿점", "", X::Cells, &[M::InsertThousandsSeparators, M::RemoveThousandsSeparators],
        "표 단추 / 입력 > 표 / 편집 메뉴", C::CellBlock, V::Full, ""),
    // 단축키
    mapped(169, A::Shortcut, "첫 셀·셀 블록", "F5", X::Table, &[M::ToggleCellBlock, M::EditCellBlockFocus], "F5 / Enter",
        C::TableCell, V::Full, ""),
    mapped(170, A::Shortcut, "본문 블록 확대", "F3", X::Document, &[M::ExpandBlockSelection], "F3", C::BodyRead, V::Full, ""),
    mapped(171, A::Shortcut, "칸 전체 블록", "F7", X::Cells, &[M::SelectBlockColumns], "F7", C::CellBlock, V::Partial,
        "최상위 표 셀 블록에서 표시 중인 쪽의 칸 전체를 잡는다. 셀 블록 밖의 F7은 용지 설정이다."),
    mapped(172, A::Shortcut, "줄 전체 블록", "F8", X::Cells, &[M::SelectBlockRows], "F8", C::CellBlock, V::Partial,
        "최상위 표 셀 블록에서 표시 중인 쪽의 줄 전체를 잡는다."),
    mapped(173, A::Shortcut, "셀 이동·표 안 탭", "Tab / Shift+Tab / Ctrl+Tab", X::Table, &[], "Tab / Shift+Tab", C::TableCell,
        V::KeyOnly, "Ctrl+Tab은 문서 탭 전환에 쓴다."),
    mapped(174, A::Shortcut, "개체 속성", "P", X::Object, crate::object_commands::PROPERTIES, "P / 도형·그림 탭",
        C::ObjectSelected, V::Full, "개체를 고르면 도형이나 그림 탭이 나온다."),
    mapped(175, A::Shortcut, "개체 묶기·풀기", "G / U", X::Object, &[M::GroupObjects, M::UngroupObjects], "G / U",
        C::ObjectSelected, V::Partial,
        "개체 선택 상자나 Shift+클릭으로 고른 같은 쪽의 떠 있는 그리기 개체·그림을 묶고, 상자로 고른 묶음 하나를 한 단계 푼다. \
         다른 기준 위치를 가진 개체는 첫 개체의 기준 위치로 묶는다(한글은 새 그리기 속성의 기준을 따름)."),
    mapped(176, A::Shortcut, "개체 순서", "Shift+PageUp / Shift+PageDown", X::Object, crate::object_commands::PLACE,
        "Shift+PageUp / Shift+PageDown", C::ObjectSelected, V::Partial,
        "고른 본문 개체를 맨 앞·맨 뒤로 옮긴다. 한 단계씩 옮기기는 서식 메뉴에 있고, 표 안의 개체는 받지 않는다."),
    mapped(177, A::Shortcut, "개체 배치 앞·뒤", "Shift+Home / Shift+End", X::Object, &[M::ObjectWrapFront, M::ObjectWrapBehind],
        "Shift+Home / Shift+End, Ctrl+Shift+Home / Ctrl+Shift+End", C::ObjectSelected, V::Partial,
        "고른 본문 개체를 글 앞으로·글 뒤로 놓는다. 표 안의 개체는 받지 않는다."),
    mapped(178, A::Shortcut, "개체 크기·위치", "화살표 / Shift+화살표", X::Object, &[M::NextObject, M::PreviousObject], "화살표 / Shift+화살표", C::ObjectSelected,
        V::Full, "1mm씩, Ctrl과 함께면 0.1mm씩 바꾼다. Tab·Shift+Tab은 앞뒤 개체를 고른다."),
    mapped(179, A::Shortcut, "메뉴 키팁", "Alt / F10", X::Document, &[], "Alt / F10", C::Always, V::KeyOnly,
        "Alt나 F10만 누르면 탭마다 글자가 나온다. 글자는 그 메뉴를 열고, 화살표로 리본 단추를 옮겨 다니며 Enter로 실행하고 Esc로 끝낸다."),
    mapped(180, A::Shortcut, "빠른 메뉴", "Shift+F10", X::Document, &[], "Shift+F10 / 메뉴 키 / 오른쪽 단추", C::Always, V::KeyOnly,
        "본문, 표 셀, 셀 블록과 개체마다 다른 메뉴를 연다."),
    mapped(181, A::Shortcut, "문서 탭 순환", "Ctrl+Tab", X::Document, &[M::NextDocumentTab, M::PreviousDocumentTab],
        "Ctrl+Tab / Ctrl+Shift+Tab", C::Always, V::Full, ""),
    mapped(182, A::Shortcut, "특수 공백·하이픈", "", X::Document, &[], "Alt+Space / Ctrl+Alt+Space / Ctrl+Shift+-", C::BodyText,
        V::KeyOnly, ""),
];

/// 메뉴 명령을 덮는 첫 행의 활성화 조건.
pub(crate) fn activation_for(command: MenuCommand) -> Option<Activation> {
    HANGUL_COMMANDS.iter().find(|row| row.commands.contains(&command)).map(|row| row.activation)
}

/// 대응 범위별 행 수를 `[대응, 부분, 키 전용, 없음]` 순서로 센다.
pub(crate) fn coverage_counts() -> [usize; 4] {
    let mut counts = [0; 4];
    for row in HANGUL_COMMANDS {
        counts[match row.coverage {
            Coverage::Full => 0,
            Coverage::Partial => 1,
            Coverage::KeyOnly => 2,
            Coverage::None => 3,
        }] += 1;
    }
    counts
}

/// 대응표 창에 보여 줄 줄 단위 문자열.
pub(crate) fn command_map_text() -> String {
    use std::fmt::Write as _;

    let [full, partial, key_only, none] = coverage_counts();
    let mut text = format!(
        "한글 2024 명령 {}개 · 대응 {full} · 부분 {partial} · 키 전용 {key_only} · 없음 {none}\r\n",
        HANGUL_COMMANDS.len(),
    );
    let mut area = None;
    for row in HANGUL_COMMANDS {
        if area != Some(row.area) {
            area = Some(row.area);
            let _ = write!(text, "\r\n[{}]\r\n", row.area.label());
        }
        let keys = if row.hangul_keys.is_empty() { "-" } else { row.hangul_keys };
        let _ = write!(text, "B{:03} {} ({keys}", row.id, row.name);
        if !row.context.label().is_empty() {
            let _ = write!(text, " · {}", row.context.label());
        }
        let _ = write!(text, ") → {}", row.coverage.label());
        if !row.access.is_empty() {
            let _ = write!(text, " · {}", row.access);
        }
        if row.coverage != Coverage::None {
            let _ = write!(text, " · 조건: {}", row.activation.label());
        }
        if !row.note.is_empty() {
            let _ = write!(text, " · {}", row.note);
        }
        text.push_str("\r\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{LPARAM, WPARAM};

    #[test]
    fn n019_every_hangul_audit_row_is_listed_once_in_order() {
        assert_eq!(HANGUL_COMMANDS.len(), 182);
        for (index, row) in HANGUL_COMMANDS.iter().enumerate() {
            assert_eq!(usize::from(row.id), index + 1, "B{:03} is out of order", row.id);
            assert!(!row.name.is_empty());
        }
    }

    #[test]
    fn n019_mapped_rows_name_installed_menu_commands_and_a_keyboard_route() {
        for row in HANGUL_COMMANDS {
            for command in row.commands {
                assert_eq!(
                    MenuCommand::from_window_message(WPARAM(*command as usize), LPARAM(0)), Some(*command),
                    "B{:03} names {command:?}, which the menu bar does not install", row.id,
                );
            }
            match row.coverage {
                Coverage::Full | Coverage::Partial => {
                    assert!(!row.commands.is_empty() || !row.access.is_empty(), "B{:03} has no native entry", row.id);
                    assert!(!row.access.is_empty(), "B{:03} has no keyboard route", row.id);
                    assert_ne!(row.activation, Activation::Unavailable, "B{:03}", row.id);
                }
                Coverage::KeyOnly => {
                    assert!(row.commands.is_empty() && !row.access.is_empty(), "B{:03}", row.id);
                    assert_ne!(row.activation, Activation::Unavailable, "B{:03}", row.id);
                }
                Coverage::None => {
                    assert!(row.commands.is_empty() && row.access.is_empty(), "B{:03}", row.id);
                    assert_eq!(row.activation, Activation::Unavailable, "B{:03}", row.id);
                    assert!(!row.note.is_empty(), "B{:03} needs a reason", row.id);
                }
            }
            if row.coverage == Coverage::Partial {
                assert!(!row.note.is_empty(), "B{:03} needs the missing range", row.id);
            }
        }
    }

    #[test]
    fn n019_activation_follows_the_same_document_state() {
        let body = CommandFacts { editable: true, body_text: true, ..CommandFacts::default() };
        let selection = CommandFacts { body_selection: true, ..body };
        let cell = CommandFacts { editable: true, table_cell: true, cell_caret: true, ..CommandFacts::default() };
        let block = CommandFacts { cell_block: true, cell_caret: false, ..cell };
        let object = CommandFacts { editable: true, object_selected: true, ..CommandFacts::default() };
        let protected = CommandFacts { editable: false, ..selection };
        let read_only = CommandFacts { read_only_view: true, ..selection };
        let composing = CommandFacts { composing: true, ..selection };
        let modal = CommandFacts { modal: true, ..selection };

        let cases = [
            (Activation::Always, [true, true, true, true, true, true, true, true, false]),
            (Activation::Editable, [true, true, true, true, true, false, false, false, false]),
            (Activation::BodyRead, [true, true, false, false, false, true, true, true, false]),
            (Activation::BodyText, [true, true, false, false, false, false, false, false, false]),
            (Activation::BodyTextOrCellCaret, [true, true, true, false, false, false, false, false, false]),
            (Activation::BodySelection, [false, true, false, false, false, false, false, false, false]),
            (Activation::TableCell, [false, false, true, true, false, false, false, false, false]),
            (Activation::CellBlock, [false, false, false, true, false, false, false, false, false]),
            (Activation::ObjectSelected, [false, false, false, false, true, false, false, false, false]),
            (Activation::Unavailable, [false; 9]),
        ];
        let states = [body, selection, cell, block, object, protected, read_only, composing, modal];
        for (activation, expected) in cases {
            for (state, expected) in states.into_iter().zip(expected) {
                assert_eq!(activation.holds(state), expected, "{activation:?} in {state:?}");
            }
        }
    }

    #[test]
    fn n019_new_menu_ids_stay_in_the_reserved_range_and_are_installed() {
        let added = [
            MenuCommand::PasteChoice, MenuCommand::DeleteSelection, MenuCommand::FindNext, MenuCommand::ToggleCellBlock,
            MenuCommand::ExpandBlockSelection, MenuCommand::BodySuperscript, MenuCommand::BodySubscript,
            MenuCommand::BodySizeLarger, MenuCommand::BodySizeSmaller, MenuCommand::ZoomIn, MenuCommand::ZoomOut,
            MenuCommand::NextDocumentTab, MenuCommand::PreviousDocumentTab, MenuCommand::ShowShortcutMatrix,
            MenuCommand::ShowHangulCommandMap, MenuCommand::SelectBlockColumns, MenuCommand::SelectBlockRows,
            MenuCommand::QuickHangingIndent, MenuCommand::NormalCharacterShape, MenuCommand::InsertColumnBreak,
            MenuCommand::PreviousCaretPosition, MenuCommand::NextCaretPosition, MenuCommand::ToggleBasicToolbar,
            MenuCommand::ToggleFormatToolbar, MenuCommand::CustomizeToolbars, MenuCommand::InsertMultiColumnBreak,
        ];
        for (offset, command) in added.into_iter().enumerate() {
            assert_eq!(command as usize, 2160 + offset, "{command:?}");
            assert_eq!(MenuCommand::from_window_message(WPARAM(command as usize), LPARAM(0)), Some(command));
        }
    }

    #[test]
    fn page_dialog_menu_ids_stay_in_their_range_and_open_from_the_hangul_rows() {
        let added = [
            MenuCommand::MultiColumnBreakDialog, MenuCommand::HeaderFooterDialog, MenuCommand::SectionSettings,
            MenuCommand::NumberBulletDialog,
        ];
        for (offset, command) in added.into_iter().enumerate() {
            assert_eq!(command as usize, 2530 + offset, "{command:?}");
            assert_eq!(MenuCommand::from_window_message(WPARAM(command as usize), LPARAM(0)), Some(command));
            assert!(activation_for(command).is_some(), "{command:?} has no Hangul row");
        }
        // The menu titles carry the Hangul keys that now open them.
        assert_eq!(crate::document_menu::command_shortcut(MenuCommand::InsertMultiColumnBreak).as_deref(), Some("Ctrl+Alt+Enter"));
        assert_eq!(crate::document_menu::command_shortcut(MenuCommand::MultiColumnBreakDialog), None);
        assert_eq!(crate::document_menu::command_shortcut(MenuCommand::HeaderFooterDialog).as_deref(), Some("Ctrl+N,H"));
        assert_eq!(crate::document_menu::command_shortcut(MenuCommand::SectionSettings).as_deref(), Some("Ctrl+N,G"));
        assert_eq!(crate::document_menu::command_shortcut(MenuCommand::NumberBulletDialog).as_deref(), Some("Ctrl+K,N"));
    }

    #[test]
    fn features_jueony_now_has_are_not_listed_as_missing() {
        let row = |id: usize| &HANGUL_COMMANDS[id - 1];
        // Rows once listed as missing (or narrower) whose Hangul commands Jueony has since gained.
        for (id, command) in [
            (18, MenuCommand::SendLetter), (31, MenuCommand::RemoveControlCodes), (36, MenuCommand::GoTo), (59, MenuCommand::BodyBookmarks),
            (64, MenuCommand::ShapeRectangle), (70, MenuCommand::InsertChart), (72, MenuCommand::ShapeTextBox),
            (78, MenuCommand::InsertFormCheckBox), (82, MenuCommand::InputHelperOverlap), (83, MenuCommand::RomanizeSelection),
            (92, MenuCommand::InsertBodyMemo), (93, MenuCommand::InsertCrossReference), (96, MenuCommand::CharacterShapeDialog),
            (97, MenuCommand::ParagraphShapeDialog), (117, MenuCommand::InsertNewNumber), (126, MenuCommand::LabelDocument),
            (130, MenuCommand::PrivacyProtect), (132, MenuCommand::ProofMarkClipping), (133, MenuCommand::TrackChangesToggle),
            (136, MenuCommand::InsertBodyMemo), (137, MenuCommand::SpellingCheck), (139, MenuCommand::TranslateEnglish),
            (143, MenuCommand::MakeContents), (143, MenuCommand::IndexMake), (144, MenuCommand::CitationAdd),
            (146, MenuCommand::PrivacyFindReplace), (151, MenuCommand::Preferences), (153, MenuCommand::TableProperties),
            (154, MenuCommand::TableProperties), (164, MenuCommand::TableFlip),
        ] {
            assert_ne!(row(id).coverage, Coverage::None, "B{id:03}");
            assert!(row(id).commands.contains(&command), "B{id:03} should name {command:?}");
        }
        // Rows Jueony runs from a Hangul menu list rather than a menu command.
        for id in [16, 53, 80, 140, 145, 152] {
            assert_ne!(row(id).coverage, Coverage::None, "B{id:03}");
            assert!(!row(id).access.is_empty(), "B{id:03}");
        }
        // The chords the shortcut router now runs are not described as absent.
        for id in [62, 79, 80, 93, 156, 157, 167] {
            assert!(row(id).access.contains(row(id).hangul_keys.split(" / ").next().unwrap_or_default()), "B{id:03}");
        }
        for listed in HANGUL_COMMANDS.iter().filter(|listed| listed.id != 38) {
            assert!(!listed.note.contains("연속키가 없다"), "B{:03} still says its chord is missing", listed.id);
        }
    }

    #[test]
    fn n019_command_lookup_and_text_cover_every_row() {
        assert_eq!(activation_for(MenuCommand::InsertTable), Some(Activation::BodyTextOrCellCaret));
        assert_eq!(activation_for(MenuCommand::EqualTableRows), Some(Activation::CellBlock));
        assert_eq!(activation_for(MenuCommand::InsertThousandsSeparators), Some(Activation::CellBlock));
        assert_eq!(activation_for(MenuCommand::RemoveThousandsSeparators), Some(Activation::CellBlock));
        assert_eq!(activation_for(MenuCommand::ModelPrompt), None);
        assert_eq!(coverage_counts().iter().sum::<usize>(), HANGUL_COMMANDS.len());
        let text = command_map_text();
        for row in HANGUL_COMMANDS {
            assert!(text.contains(&format!("B{:03} {}", row.id, row.name)), "B{:03} is missing from the text", row.id);
        }
    }
}
