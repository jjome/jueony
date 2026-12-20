//! Hangul 2024's 환경 설정 dialog, tab for tab. The choices Jueony acts on can be changed: 최근 문서 and
//! its count, 첫 줄로 커서 이동, <Tab>으로 셀 이동, 확인하고 끝내기, 백업 파일, 자동 저장, 사용자 정보,
//! 최근에 사용한 글꼴, 새 문서's 용지 and 제목 표시줄 경로, 금칙 문자, and 개체's 그림(메타 파일) 형식으로
//! 개체 붙이기 (OLE objects other programs copy). OLE Client 동작 지원 stays greyed: Hangul's help says it
//! is about Hangul running as an object inside another program, and Jueony is no OLE server.
//! 최근 문서 and 불러오기 have a third choice Hangul lacks, in place of the open document, because that is
//! what Jueony does until one is chosen. The rest are shown where Hangul has them, greyed. The control table below is generated from
//! Hangul's measured layout.

use std::cell::Cell;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GW_CHILD, GW_HWNDNEXT, GetDlgCtrlID, GetWindow, GetWindowLongPtrW, IDCANCEL,
    IDOK, SW_HIDE, SW_SHOW, SetWindowLongPtrW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG,
    WM_LBUTTONDOWN,
};

use jueony_editor_native::view_preferences::AutoRecoverySchedule;
use jueony_editor_native::{PageLength, PageMargins, PageOrientation, SectionPageSetup};
use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, GetWindowTextW, MB_ICONWARNING, MessageBoxW, SetWindowTextW, WM_DRAWITEM};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const RECOVERY: u16 = 3990;
/// 매크로와 상용구 파일's folder field.
const DATA_FOLDER: u16 = 3133;
/// What 단위 표시 shows before a unit is chosen: 밀리미터.
const UNIT_UNSET_SHOWS: usize = 1;
/// Tab `n` holds ids `FIRST + 100 * n ..`.
const FIRST: u16 = 3000;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

// Positions follow Hangul 2024's 환경 설정 (673 x 654 with its title bar).
static LAYOUT: Layout = Layout {
    width: 671,
    height: 623,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 11, labels: &["편집", "파일", "일반", "글꼴", "새 문서", "코드 형식", "개체", "기타"] }, Decor::Frame([16, 40, 552, 567])],
};

/// Opening in place of the document shown, beside Hangul's 새 창으로 and 현재 창에 새 탭으로.
const RECENT_HERE: u16 = 3090;
const OPEN_HERE: u16 = 3091;
/// The three places of each setting, in the order `phrases::open_target` numbers the first two.
const OPEN_PLACES: [(u16, [u16; 3]); 2] = [
    (crate::phrases::RECENT_TARGET, [3001, 3002, RECENT_HERE]), (crate::phrases::OPEN_TARGET, [3008, 3009, OPEN_HERE]),
];

static CONTROLS: [Control; 235] = [
    c(SET, Kind::DefaultButton, [580, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [580, 45, 80, 28], "취소"),
    c(RECOVERY, Kind::Button, [580, 93, 80, 28], "자동 복구..."),
    c(3000, Kind::Section, [35, 57, 517, 16], "최근 문서"),
    c(3001, Kind::Radio, [45, 78, 82, 20], "새 창으로"),
    c(3002, Kind::Radio, [125, 78, 132, 20], "현재 창에 새 탭으로"),
    c(RECENT_HERE, Kind::Radio, [262, 78, 122, 20], "지금 문서 자리에"),
    c(3003, Kind::Check, [45, 105, 179, 20], "파일 메뉴에 최근 문서 보이기"),
    field(3004, [221, 106, 81, 18], ""),
    c(3005, Kind::Check, [45, 132, 218, 20], "최근 문서 목록에 임시 폴더 문서 표시"),
    c(3006, Kind::Check, [45, 156, 165, 20], "모든 오피스 문서 표시"),
    c(3007, Kind::Section, [35, 184, 247, 16], "불러오기"),
    c(3008, Kind::Radio, [45, 205, 82, 20], "새 창으로"),
    c(3009, Kind::Radio, [125, 205, 132, 20], "현재 창에 새 탭으로"),
    // The row is full, so this one stands on the heading's rule.
    c(OPEN_HERE, Kind::Radio, [160, 182, 122, 20], "지금 문서 자리에"),
    c(3010, Kind::Check, [45, 229, 232, 20], "문서를 불러올 때 문서 첫 줄로 커서 이동"),
    c(3011, Kind::Section, [303, 184, 249, 16], "붙이기"),
    c(3012, Kind::Check, [313, 205, 143, 20], "붙이기 옵션 단추 표시"),
    c(3013, Kind::Section, [35, 257, 517, 16], "편집"),
    c(3014, Kind::Check, [45, 278, 254, 20], "개요 번호 삽입 문단에 개요 스타일 자동 적용"),
    c(3015, Kind::Check, [297, 278, 176, 20], "표 안에서 <Tab>으로 셀 이동"),
    c(3016, Kind::Check, [45, 302, 232, 20], "마우스로 두 번 누르기 한 곳에 입력 가능"),
    c(3017, Kind::Check, [297, 302, 115, 20], "확인하고 끝내기"),
    off(3018, Kind::Check, [45, 326, 142, 20], "OLE Client 동작 지원"),
    off(3019, Kind::Check, [297, 326, 129, 20], "맞춤법 도우미 작동"),
    c(3020, Kind::Check, [45, 350, 82, 20], "삽입 잠금"),
    c(3021, Kind::Check, [297, 350, 129, 20], "스크립트 실행 확인"),
    c(3022, Kind::Check, [45, 374, 205, 20], "RTL 언어 글자 방향 변경 옵션 표시"),
    c(3023, Kind::Label, [45, 401, 57, 20], "시작 설정"),
    c(3024, Kind::Combo, [98, 399, 250, 23], ""),
    c(3025, Kind::Section, [35, 432, 517, 16], "하이퍼링크 글자 모양"),
    c(3026, Kind::Label, [45, 456, 32, 20], "글꼴"),
    c(3027, Kind::Combo, [112, 454, 200, 23], ""),
    c(3028, Kind::Label, [45, 486, 46, 20], "음영 색"),
    c(3029, Kind::Combo, [112, 484, 91, 23], ""),
    c(3030, Kind::Check, [209, 486, 57, 20], "밑줄"),
    c(3031, Kind::Label, [45, 516, 71, 20], "열어 본 링크"),
    c(3032, Kind::Combo, [112, 514, 91, 23], ""),
    c(3033, Kind::Label, [209, 516, 107, 20], "열어 보지 않은 링크"),
    c(3034, Kind::Combo, [312, 514, 91, 23], ""),
    c(3035, Kind::Check, [45, 543, 107, 20], "문서 전체 적용"),
    c(3100, Kind::Section, [35, 57, 517, 16], "저장"),
    c(3101, Kind::Check, [45, 81, 107, 20], "백업 파일 만듦"),
    c(3102, Kind::Label, [150, 81, 57, 20], "저장 경로"),
    field(3103, [208, 82, 220, 18], ""),
    c(3104, Kind::Button, [439, 79, 24, 24], "..."),
    c(3105, Kind::Button, [469, 79, 70, 24], "처음 값으로"),
    c(3106, Kind::Check, [45, 108, 207, 20], "새 문서를 저장할 때 문서 암호 설정"),
    c(3107, Kind::Check, [250, 108, 215, 20], "임시 폴더에 저장할 때 안내문 띄우기"),
    c(3108, Kind::Check, [45, 132, 207, 20], "변경 내용 저장 시 최종본 함께 저장"),
    c(3109, Kind::Check, [250, 132, 143, 20], "미리 보기 이미지 저장"),
    c(3110, Kind::Check, [45, 156, 174, 20], "한글 문서(*.hwp) 압축 저장"),
    c(crate::phrases::REMOVE_PERSONAL, Kind::Check, [250, 156, 290, 20], "저장할 때 개인 정보(지은이 등) 지우기"),
    c(crate::phrases::BACKGROUND_SAVE, Kind::Check, [45, 180, 238, 20], "한글 표준 문서(*.hwpx) 백그라운드 저장"),
    c(3112, Kind::Check, [45, 204, 329, 20], "문서를 저장할 때 보호하지 않은 개인 정보 검색"),
    c(3113, Kind::Check, [45, 231, 245, 20], "저장 파일 형식에 인터넷 문서(*.htm) 추가"),
    c(crate::phrases::HTML_SAVE_KIND, Kind::Combo, [288, 229, 150, 23], ""),
    c(3115, Kind::Check, [45, 258, 82, 20], "동시 저장"),
    c(3116, Kind::Combo, [65, 280, 244, 23], ""),
    c(3117, Kind::Combo, [315, 280, 150, 23], ""),
    c(3118, Kind::Label, [65, 312, 57, 20], "저장 경로"),
    field(3119, [123, 313, 181, 18], ""),
    c(3120, Kind::Button, [315, 310, 24, 24], "..."),
    c(3121, Kind::Button, [345, 310, 70, 24], "처음 값으로"),
    c(3122, Kind::Label, [45, 345, 129, 20], "다음 형식으로 파일 저장"),
    c(3123, Kind::Combo, [170, 343, 200, 23], ""),
    c(3124, Kind::Section, [35, 376, 517, 16], "복구용 임시 파일 자동 저장"),
    c(3125, Kind::Check, [45, 400, 118, 20], "무조건 자동 저장"),
    field(3126, [166, 401, 81, 18], ""),
    c(3127, Kind::Label, [258, 400, 21, 20], "분"),
    c(3128, Kind::Check, [289, 400, 110, 20], "쉴 때 자동 저장"),
    field(3129, [402, 401, 81, 18], ""),
    c(3130, Kind::Label, [494, 400, 21, 20], "초"),
    c(3131, Kind::Section, [35, 431, 517, 16], "파일 위치 지정"),
    c(3132, Kind::Label, [45, 455, 115, 20], "매크로와 상용구 파일"),
    Control { enabled: true, ..field(3133, [161, 456, 267, 18], "") },
    c(3134, Kind::Button, [439, 453, 24, 24], "..."),
    c(3135, Kind::Button, [469, 453, 70, 24], "처음 값으로"),
    c(3136, Kind::Label, [45, 485, 57, 20], "바탕 문서"),
    Control { enabled: true, ..field(3137, [161, 486, 267, 18], "") },
    c(3138, Kind::Button, [439, 483, 24, 24], "..."),
    c(3139, Kind::Button, [469, 483, 70, 24], "처음 값으로"),
    c(3140, Kind::Section, [35, 516, 517, 16], "사용자 정의 데이터"),
    c(3141, Kind::Button, [45, 538, 165, 24], "사용자 정의 데이터 불러오기"),
    c(3142, Kind::Button, [216, 538, 165, 24], "사용자 정의 데이터 저장하기"),
    c(3143, Kind::Label, [45, 577, 504, 20], "사용자 정의 데이터는  매크로, 상용구, 빠른 교정, 입력 자동 명령 데이터, 로마자 등록 데이터  등입니다."),
    c(3200, Kind::Section, [35, 57, 517, 16], "사용자 정보"),
    c(3201, Kind::Label, [45, 81, 68, 20], "사용자 이름"),
    field(3202, [132, 82, 161, 18], ""),
    c(3203, Kind::Label, [304, 81, 57, 20], "회사 이름"),
    field(3204, [373, 82, 161, 18], ""),
    c(3205, Kind::Label, [45, 111, 57, 20], "직책 이름"),
    field(3206, [132, 112, 161, 18], ""),
    c(3207, Kind::Label, [304, 111, 57, 20], "부서 이름"),
    field(3208, [373, 112, 161, 18], ""),
    c(3209, Kind::Label, [45, 141, 86, 20], "전화번호[회사]"),
    field(3210, [132, 142, 161, 18], ""),
    c(3211, Kind::Label, [304, 141, 54, 20], "팩스번호"),
    field(3212, [373, 142, 161, 18], ""),
    c(3213, Kind::Label, [45, 171, 75, 20], "전화번호[집]"),
    field(3214, [132, 172, 161, 18], ""),
    c(3215, Kind::Label, [304, 171, 68, 20], "핸드폰 번호"),
    field(3216, [373, 172, 161, 18], ""),
    c(3217, Kind::Label, [45, 201, 64, 20], "전자 우편1"),
    field(3218, [132, 202, 402, 18], ""),
    c(3219, Kind::Label, [45, 231, 64, 20], "전자 우편2"),
    field(3220, [132, 232, 402, 18], ""),
    c(3221, Kind::Label, [45, 261, 54, 20], "홈페이지"),
    field(3222, [132, 262, 402, 18], ""),
    c(3223, Kind::Label, [45, 291, 32, 20], "기타"),
    field(3224, [132, 292, 402, 18], ""),
    c(3225, Kind::Section, [35, 322, 517, 16], "금칙 문자 설정"),
    c(3226, Kind::Radio, [45, 343, 118, 20], "기본 값으로 설정"),
    c(3227, Kind::Radio, [45, 367, 93, 20], "사용자 설정"),
    c(3228, Kind::Label, [65, 394, 85, 20], "줄 앞 금칙 문자"),
    Control { enabled: true, ..field(3229, [151, 395, 383, 18], "") },
    c(3230, Kind::Label, [65, 424, 85, 20], "줄 뒤 금칙 문자"),
    Control { enabled: true, ..field(3231, [151, 425, 383, 18], "") },
    c(APPLY_LINE_RULES, Kind::Check, [45, 451, 182, 20], "현재 설정 값을 새 문서에 적용"),
    c(3233, Kind::Label, [45, 485, 504, 20], "[줄 앞/뒤 금칙 문자]를 변경하고 [현재 설정 값을 새 문서에 적용]을 선택하면 현재 문서와 바탕 문서에 금칙 문자를 적용해 주고 이 항목은 자동으로 꺼집니다."),
    c(3300, Kind::Section, [35, 57, 517, 16], "글꼴 보기"),
    c(3301, Kind::Check, [45, 78, 204, 20], "서식 도구 상자에서 글꼴 미리 보기"),
    c(RECENT_FONTS, Kind::Check, [45, 105, 165, 20], "최근에 사용한 글꼴 보이기"),
    field(RECENT_FONT_COUNT, [207, 106, 81, 18], ""),
    c(3304, Kind::Check, [45, 132, 176, 20], "화면 글꼴을 뚜렷하게 보이기"),
    c(3305, Kind::Section, [35, 160, 517, 16], "글꼴 목록"),
    c(3306, Kind::Radio, [45, 181, 129, 20], "단일 목록으로 표시"),
    c(3307, Kind::Radio, [45, 205, 129, 20], "탭별 목록으로 표시"),
    c(3308, Kind::Button, [65, 227, 96, 24], "글꼴 목록 설정"),
    c(3309, Kind::Button, [167, 227, 70, 24], "처음 값으로"),
    c(3310, Kind::Check, [65, 256, 132, 20], "오피스 글꼴 우선 표시"),
    c(3311, Kind::Section, [35, 287, 517, 16], "대표 글꼴 등록"),
    c(3312, Kind::Check, [45, 308, 386, 20], "영문 글꼴을 대표 글꼴로 자동 등록 (글을 끝내고 다시 실행할 때 적용)"),
    c(3313, Kind::Button, [45, 333, 118, 24], "대표 글꼴 등록하기"),
    c(3314, Kind::Section, [35, 366, 517, 16], "글꼴 호환성"),
    off(3315, Kind::Check, [45, 387, 158, 20], "글 전용 HFT 글꼴 사용"),
    c(3316, Kind::Button, [45, 412, 59, 24], "글꼴 검색"),
    c(3317, Kind::Section, [35, 445, 517, 16], "주의 글꼴"),
    c(3318, Kind::Check, [45, 466, 107, 20], "주의 글꼴 알림"),
    c(3400, Kind::Section, [35, 57, 517, 16], "용지 종류"),
    c(3401, Kind::Label, [45, 81, 32, 20], "종류"),
    c(3402, Kind::Combo, [73, 79, 300, 23], ""),
    c(3403, Kind::Label, [45, 111, 21, 20], "폭"),
    field(3404, [78, 112, 81, 18], ""),
    c(3405, Kind::Label, [184, 111, 32, 20], "길이"),
    field(3406, [217, 112, 81, 18], ""),
    c(3407, Kind::Section, [35, 142, 197, 16], "용지 방향"),
    c(3408, Kind::OwnerButton, [45, 164, 84, 26], "세로"),
    c(3409, Kind::OwnerButton, [135, 164, 84, 26], "가로"),
    c(3410, Kind::Section, [253, 142, 299, 16], "제본"),
    c(3411, Kind::OwnerButton, [263, 164, 84, 26], "한쪽"),
    c(3412, Kind::OwnerButton, [353, 164, 84, 26], "맞쪽"),
    c(3413, Kind::OwnerButton, [443, 164, 84, 26], "위로"),
    c(3414, Kind::Section, [35, 237, 517, 16], "용지 여백"),
    c(3415, Kind::Label, [238, 261, 32, 20], "위쪽"),
    field(3416, [271, 262, 81, 18], "mm"),
    c(3417, Kind::Label, [227, 291, 43, 20], "머리말"),
    field(3418, [271, 292, 81, 18], "mm"),
    c(3419, Kind::Label, [189, 339, 32, 20], "왼쪽"),
    field(3420, [125, 370, 81, 18], "mm"),
    c(3421, Kind::Label, [189, 399, 32, 20], "제본"),
    field(3422, [125, 430, 81, 18], "mm"),
    c(3423, Kind::Label, [373, 339, 43, 20], "오른쪽"),
    field(3424, [378, 370, 81, 18], "mm"),
    c(3425, Kind::Label, [227, 477, 43, 20], "꼬리말"),
    field(3426, [271, 478, 81, 18], "mm"),
    c(3427, Kind::Label, [227, 507, 43, 20], "아래쪽"),
    field(3428, [271, 508, 81, 18], "mm"),
    c(3500, Kind::Section, [35, 57, 231, 16], "텍스트 읽기"),
    c(3501, Kind::Radio, [45, 78, 57, 20], "지정"),
    c(3502, Kind::Combo, [103, 79, 150, 23], ""),
    c(3503, Kind::Radio, [45, 108, 96, 20], "판단 후 확인"),
    c(3504, Kind::Check, [45, 132, 82, 20], "문단 단위"),
    c(3505, Kind::Section, [287, 57, 265, 16], "텍스트 저장"),
    c(3506, Kind::Radio, [297, 78, 57, 20], "지정"),
    c(3507, Kind::Combo, [355, 79, 150, 23], ""),
    c(3508, Kind::Radio, [297, 108, 96, 20], "판단 후 확인"),
    c(3509, Kind::Check, [297, 132, 93, 20], "줄바꿈 유지"),
    c(3510, Kind::Section, [35, 160, 517, 16], "HTML 읽기"),
    c(3511, Kind::Radio, [45, 181, 57, 20], "지정"),
    c(3512, Kind::Combo, [103, 182, 150, 23], ""),
    c(3513, Kind::Radio, [45, 211, 82, 20], "자동 판단"),
    c(3514, Kind::Radio, [45, 235, 96, 20], "판단 후 확인"),
    c(3515, Kind::Check, [45, 259, 118, 20], "소스와 함께 읽기"),
    c(3516, Kind::Section, [35, 287, 231, 16], "클립보드로부터 붙이기"),
    off(3517, Kind::Label, [45, 311, 32, 20], "지정"),
    off(3518, Kind::Combo, [73, 309, 150, 23], ""),
    c(3519, Kind::Check, [45, 338, 179, 20], "HTML 문서 붙이기 형식 지정"),
    c(3520, Kind::Combo, [45, 363, 200, 23], ""),
    c(3521, Kind::Section, [287, 287, 265, 16], "클립보드로 복사하기"),
    off(3522, Kind::Label, [297, 311, 32, 20], "지정"),
    off(3523, Kind::Combo, [325, 309, 150, 23], ""),
    c(3524, Kind::Section, [35, 396, 517, 16], "편지로 보내기"),
    off(3525, Kind::Radio, [45, 417, 57, 20], "지정"),
    off(3526, Kind::Combo, [103, 418, 150, 23], ""),
    off(3527, Kind::Radio, [45, 447, 96, 20], "판단 후 확인"),
    c(3600, Kind::Section, [35, 57, 517, 16], "선택"),
    c(3601, Kind::Check, [45, 78, 201, 20], "일부분 선택만으로 개체 전체 선택"),
    c(3602, Kind::Section, [35, 106, 517, 16], "표 위치"),
    c(3603, Kind::Label, [45, 130, 79, 20], "본문과의 배치"),
    c(3604, Kind::OwnerButton, [45, 158, 40, 26], "어울림"),
    c(3605, Kind::OwnerButton, [91, 158, 40, 26], "자리 차지"),
    c(3606, Kind::OwnerButton, [137, 158, 40, 26], "글 앞으로"),
    c(3607, Kind::OwnerButton, [183, 158, 40, 26], "글 뒤로"),
    c(3608, Kind::Label, [229, 160, 57, 20], "본문 위치"),
    c(3609, Kind::Combo, [282, 158, 91, 23], ""),
    c(3610, Kind::Label, [45, 206, 32, 20], "가로"),
    c(3611, Kind::Combo, [73, 204, 91, 23], ""),
    c(3612, Kind::Label, [170, 206, 32, 20], "세로"),
    c(3613, Kind::Combo, [198, 204, 91, 23], ""),
    c(3614, Kind::Section, [35, 237, 517, 16], "그림 개체"),
    c(crate::phrases::KEEP_FINE_PICTURES, Kind::Check, [45, 258, 146, 20], "고화질 그림 압축 안 함"),
    off(3616, Kind::Button, [45, 283, 92, 24], "WMF 그림 보정"),
    off(3617, Kind::Label, [45, 315, 504, 20], "(이전 판 글 문서에 포함된 WMF 그림 중 비정상적으로 표시되는 그림에 대한 보정을 실행합니다. 정상적으로 표시된 WMF 그림에 영향을 줄 수 있으므로 보정 후 문서에 포함된 WMF 그림의 보정 상태를 확인해야합니다.)"),
    c(3618, Kind::Section, [35, 374, 517, 16], "붙이기"),
    c(3619, Kind::Check, [45, 395, 222, 20], "그림(메타 파일) 형식으로 개체 붙이기"),
    c(3700, Kind::Section, [35, 57, 517, 16], "검색"),
    c(3701, Kind::Button, [45, 79, 107, 24], "검색 기록 지우기"),
    off(3702, Kind::Button, [158, 79, 82, 24], "실시간 검색"),
    c(3703, Kind::Section, [35, 112, 517, 16], "표시"),
    off(3704, Kind::Check, [45, 133, 210, 20], "글 2002 방식으로 조판 부호 표시"),
    c(3705, Kind::Check, [45, 157, 220, 20], "세로 눈금자에 문단 시작/끝 기호 표시"),
    c(3706, Kind::Check, [45, 181, 168, 20], "도구 상자 풍선 도움말 표시"),
    c(3707, Kind::Check, [45, 205, 248, 20], "편집 영역에서 마우스로 가리키면 설명 표시"),
    c(3708, Kind::Check, [59, 229, 118, 20], "개체 설명문 표시"),
    c(crate::phrases::EASY_HELP, Kind::Check, [45, 253, 118, 20], "간편 도움말 표시"),
    c(3710, Kind::Check, [45, 277, 118, 20], "입력기 언어 표시"),
    c(3711, Kind::Check, [45, 301, 179, 20], "제목 표시줄에 파일 경로 표시"),
    c(3712, Kind::Label, [45, 328, 57, 20], "단위 표시"),
    c(3713, Kind::Combo, [98, 326, 150, 23], ""),
    c(3714, Kind::Section, [35, 359, 517, 16], "기타"),
    off(3715, Kind::Label, [45, 383, 80, 20], "PDF 드라이버"),
    off(3716, Kind::Combo, [121, 381, 250, 23], ""),
    off(3717, Kind::Check, [45, 413, 154, 20], "사용성 데이터 수집 동의 : "),
    off(3718, Kind::Button, [197, 411, 57, 24], "자세히..."),
];

/// The values 환경 설정 shows that the window keeps: 새 문서's paper and 자동 저장.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PreferenceOffer {
    pub(crate) paper: SectionPageSetup,
    pub(crate) recovery: AutoRecoverySchedule,
    /// 최근에 사용한 글꼴 보이기 and how many, 1 to 5.
    pub(crate) recent_fonts: (bool, u8),
}

/// What 설정 changed among those, and whether 자동 복구 was asked for.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PreferenceChoice {
    pub(crate) recovery_dialog: bool,
    /// 검색 기록 지우기.
    pub(crate) clear_search: bool,
    pub(crate) paper: Option<SectionPageSetup>,
    pub(crate) recovery: Option<AutoRecoverySchedule>,
    /// 최근에 사용한 글꼴: `Some(None)` hides them, `Some(Some(n))` shows n.
    pub(crate) recent_fonts: Option<Option<u8>>,
    /// 하이퍼링크 글자 모양's 문서 전체 적용: every link in the document takes the chosen look.
    pub(crate) restyle_links: bool,
    /// 금칙 문자's 현재 설정 값을 새 문서에 적용: the 바탕 문서 takes the lists too.
    pub(crate) line_rules_to_template: bool,
    /// 대표 글꼴 등록하기: the document's block gives the representative fonts.
    pub(crate) register_representative: bool,
}

/// 용지 종류 as listed, with width and length in millimetres; the last is 사용자 정의.
const PAPERS: [(&str, f64, f64); 7] = [
    ("A4 (국배판) [210 × 297 mm]", 210.0, 297.0), ("A3 [297 × 420 mm]", 297.0, 420.0), ("A5 [148 × 210 mm]", 148.0, 210.0),
    ("B4 [257 × 364 mm]", 257.0, 364.0), ("B5 [182 × 257 mm]", 182.0, 257.0), ("Letter [216 × 279 mm]", 215.9, 279.4),
    ("사용자 정의", 0.0, 0.0),
];
/// 용지 여백's fields in [`PageMargins`] order: 왼쪽, 오른쪽, 위쪽, 아래쪽, 머리말, 꼬리말, 제본.
const MARGINS: [u16; 7] = [3420, 3424, 3416, 3428, 3418, 3426, 3422];
/// 현재 설정 값을 새 문서에 적용; it is off again the next time 환경 설정 opens.
const APPLY_LINE_RULES: u16 = 3232;
const PAPER_KIND: u16 = 3402;
const PAPER_WIDTH: u16 = 3404;
const PAPER_LENGTH: u16 = 3406;
const PORTRAIT: u16 = 3408;
const LANDSCAPE: u16 = 3409;
/// 제본: 한쪽, 맞쪽, 위로.
const BINDINGS: [u16; 3] = [3411, 3412, 3413];
const ALWAYS_SAVE: u16 = 3125;
const ALWAYS_MINUTES: u16 = 3126;
const IDLE_SAVE: u16 = 3128;
const IDLE_SECONDS: u16 = 3129;
const UNITS_PER_MM: f64 = 7200.0 / 25.4;
const RECENT_FONTS: u16 = 3302;
const RECENT_FONT_COUNT: u16 = 3303;

struct State {
    tab: Cell<usize>,
    offer: PreferenceOffer,
    choice: Cell<PreferenceChoice>,
    landscape: Cell<bool>,
    /// The pressed 제본, as an index into [`BINDINGS`].
    binding: Cell<u16>,
    /// 표 위치's pressed 본문과의 배치, as an index into [`TABLE_WRAPS`].
    table_wrap: Cell<u8>,
    /// 글꼴 목록 설정's own list (name and fonts), kept until 설정.
    font_list: std::cell::RefCell<(String, Vec<String>)>,
}

/// 개체 › 표 위치: 본문과의 배치 (어울림, 자리 차지, 글 앞으로, 글 뒤로), 가로 and 세로.
const TABLE_WRAPS: [u16; 4] = [3604, 3605, 3606, 3607];
const TABLE_ACROSS: u16 = 3611;
const TABLE_DOWN: u16 = 3613;
/// What 표 위치 shows before one is chosen: 자리 차지, 왼쪽, 위.
const TABLE_POSITION_START: [u8; 3] = [1, 0, 0];

/// Shows 환경 설정 on the window's `offer`; returns what 설정 changed and whether 자동 복구
/// was chosen, to go on to those settings.
pub(crate) fn show(owner: HWND, offer: PreferenceOffer) -> PreferenceChoice {
    let state = State {
        tab: Cell::new(0), offer, choice: Cell::new(PreferenceChoice::default()),
        landscape: Cell::new(offer.paper.orientation == PageOrientation::Landscape),
        binding: Cell::new(match crate::phrases::new_document_binding() {
            Some(jueony_editor_native::PageBinding::Facing) => 1,
            Some(jueony_editor_native::PageBinding::Top) => 2,
            _ => 0,
        }),
        table_wrap: Cell::new(crate::phrases::table_position().unwrap_or(TABLE_POSITION_START)[0]),
        font_list: std::cell::RefCell::new(crate::phrases::user_font_list()
            .unwrap_or_else(|| (crate::phrases::FONT_USER_LIST_DEFAULT_NAME.to_owned(), Vec::new()))),
    };
    let template = hd::template("환경 설정", &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return PreferenceChoice::default() };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.choice.get()
}

fn mm_text(length: PageLength) -> String {
    format!("{:.1}", f64::from(length.0) / UNITS_PER_MM)
}

fn mm_value(window: HWND, id: u16, range: std::ops::RangeInclusive<f64>) -> Option<PageLength> {
    text(window, id).trim().trim_end_matches("mm").trim().parse::<f64>().ok()
        .filter(|mm| mm.is_finite() && range.contains(mm)).map(|mm| PageLength((mm * UNITS_PER_MM).round() as u32))
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let mut buffer = [0_u16; 512];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn ticked(window: HWND, id: u16) -> bool {
    (unsafe { IsDlgButtonChecked(window, i32::from(id)) }) == BST_CHECKED.0
}

fn tick(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(control, on) };
    }
}

fn repaint(window: HWND, id: u16) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { windows::Win32::Graphics::Gdi::InvalidateRect(Some(control), None, true) };
    }
}

/// The 용지 종류 matching a portrait size, or 사용자 정의.
fn paper_kind(width: PageLength, length: PageLength) -> usize {
    let near = |units: u32, mm: f64| (f64::from(units) / UNITS_PER_MM - mm).abs() < 0.6;
    PAPERS.iter().position(|(_, w, h)| near(width.0, *w) && near(length.0, *h)).unwrap_or(PAPERS.len() - 1)
}

/// Fills the values the window keeps and the typed ones Jueony stores.
fn initialize_values(window: HWND, state: &State) {
    set_text(window, crate::phrases::RECENT_SHOWN, &crate::phrases::recent_shown().to_string());
    set_text(window, crate::phrases::BACKUP_FOLDER, &crate::phrases::preference_text(crate::phrases::BACKUP_FOLDER));
    for id in crate::phrases::USER_INFO {
        set_text(window, id, &crate::phrases::preference_text(id));
    }
    for (id, places) in OPEN_PLACES {
        let chosen = match crate::phrases::open_target(id) { 1 => places[0], 2 => places[1], _ => places[2] };
        crate::simple_dialog::choose(window, &places, chosen);
    }
    // 코드 형식 › 텍스트 읽기: 지정 with its code, or 판단 후 확인.
    let fixed = crate::phrases::preference_text(crate::phrases::TEXT_READ_FIXED).trim() == "1";
    let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3501, 3503, if fixed { 3501 } else { 3503 }) };
    let code = crate::phrases::preference_text(crate::phrases::TEXT_READ_CODE).trim().parse::<usize>().ok()
        .filter(|code| *code < crate::text_import::TEXT_CODES.len()).unwrap_or(0);
    hd::fill_combo(window, crate::phrases::TEXT_READ_CODE, &crate::text_import::TEXT_CODES, code);
    let kind = usize::from(crate::phrases::preference_text(crate::phrases::HTML_SAVE_KIND).trim() == "1");
    hd::fill_combo(window, crate::phrases::HTML_SAVE_KIND, &crate::phrases::HTML_SAVE_KINDS, kind);
    // HTML 문서 붙이기 형식 지정's choice.
    let kind = usize::from(crate::phrases::preference_text(crate::phrases::HTML_PASTE_KIND).trim() == "1");
    hd::fill_combo(window, crate::phrases::HTML_PASTE_KIND, &crate::phrases::HTML_PASTE_KINDS, kind);
    // HTML 읽기: 지정 with its code, 자동 판단 or 판단 후 확인.
    let reading = crate::phrases::preference_text(crate::phrases::HTML_READ_FIXED);
    let chosen = match reading.trim() { "1" => 3511, "2" => 3514, _ => 3513 };
    let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3511, 3514, chosen) };
    let code = crate::phrases::preference_text(crate::phrases::HTML_READ_CODE).trim().parse::<usize>().ok()
        .filter(|code| *code < crate::text_import::TEXT_CODES.len()).unwrap_or(0);
    hd::fill_combo(window, crate::phrases::HTML_READ_CODE, &crate::text_import::TEXT_CODES, code);
    // 텍스트 저장: 지정 with its code, or 판단 후 확인.
    let fixed = crate::phrases::preference_text(crate::phrases::TEXT_SAVE_FIXED).trim() == "1";
    let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3506, 3508, if fixed { 3506 } else { 3508 }) };
    let code = crate::phrases::preference_text(crate::phrases::TEXT_SAVE_CODE).trim().parse::<usize>().ok()
        .filter(|code| *code < crate::text_import::TEXT_CODES.len()).unwrap_or(0);
    hd::fill_combo(window, crate::phrases::TEXT_SAVE_CODE, &crate::text_import::TEXT_CODES, code);
    // 동시 저장: 형식, where, and 저장 경로.
    for (id, names) in [(crate::phrases::SIM_SAVE_FORMAT, &crate::phrases::SIM_SAVE_FORMATS[..]), (crate::phrases::SIM_SAVE_PLACE, &crate::phrases::SIM_SAVE_PLACES[..]), (crate::phrases::SAVE_FORMAT, &crate::phrases::SAVE_FORMATS[..])] {
        let chosen = crate::phrases::preference_text(id).trim().parse::<usize>().ok().filter(|&index| index < names.len()).unwrap_or(0);
        hd::fill_combo(window, id, names, chosen);
    }
    set_text(window, crate::phrases::SIM_SAVE_FOLDER, &crate::phrases::preference_text(crate::phrases::SIM_SAVE_FOLDER));
    set_text(window, crate::phrases::TEMPLATE_DOCUMENT, &crate::phrases::preference_text(crate::phrases::TEMPLATE_DOCUMENT));
    set_text(window, DATA_FOLDER, &crate::phrases::moved_data_folder());
    // 금칙 문자 설정: 기본 값 or 사용자 설정, with the lists the latter uses.
    let custom_rules = crate::phrases::preference_text(crate::phrases::LINE_RULES_CUSTOM).trim() == "1";
    let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3226, 3227, if custom_rules { 3227 } else { 3226 }) };
    let (line_start, line_end) = crate::phrases::line_break_lists();
    set_text(window, crate::phrases::LINE_START_CHARS, &line_start);
    set_text(window, crate::phrases::LINE_END_CHARS, &line_end);
    // 글꼴 목록: 단일 목록 or 탭별 목록.
    let tabs = crate::phrases::font_list_tabs();
    let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3306, 3307, if tabs { 3307 } else { 3306 }) };
    // 하이퍼링크 글자 모양: 음영 색 and 열어 보지 않은 링크's colour.
    for (id, names) in [
        (crate::phrases::LINK_SHADE, crate::phrases::LINK_SHADES.map(|(name, _)| name)),
        (crate::phrases::LINK_COLOUR, crate::phrases::LINK_COLOURS.map(|(name, _)| name)),
    ] {
        let chosen = crate::phrases::preference_text(id).trim().parse::<usize>().ok().filter(|&index| index < names.len()).unwrap_or(0);
        hd::fill_combo(window, id, &names, chosen);
    }
    let visited = crate::phrases::preference_text(crate::phrases::LINK_VISITED_COLOUR).trim().parse::<usize>().ok()
        .filter(|&index| index < crate::phrases::LINK_COLOURS.len()).unwrap_or(crate::phrases::LINK_VISITED_DEFAULT);
    hd::fill_combo(window, crate::phrases::LINK_VISITED_COLOUR, &crate::phrases::LINK_COLOURS.map(|(name, _)| name), visited);
    // 글꼴: the text's own font, or any installed one.
    let fonts = link_fonts();
    let names: Vec<&str> = fonts.iter().map(String::as_str).collect();
    let kept = crate::phrases::hyperlink_font().and_then(|font| fonts.iter().position(|name| *name == font)).unwrap_or(0);
    hd::fill_combo(window, crate::phrases::LINK_FONT, &names, kept);
    let [_, across, down] = crate::phrases::table_position().unwrap_or(TABLE_POSITION_START);
    hd::fill_combo(window, TABLE_ACROSS, &["왼쪽", "가운데", "오른쪽"], usize::from(across));
    hd::fill_combo(window, TABLE_DOWN, &["위", "가운데", "아래"], usize::from(down));
    hd::fill_combo(window, crate::phrases::START_SETTING, &crate::phrases::START_SETTINGS, crate::phrases::start_setting());
    // 단위 표시: the rulers' unit.
    // Until a unit is chosen the combo shows 밀리미터, and dialogs keep their own units.
    let unit = crate::phrases::shown_unit().unwrap_or(UNIT_UNSET_SHOWS);
    hd::fill_combo(window, crate::phrases::UNIT_SHOWN, &crate::phrases::UNITS.map(|(name, _, _)| name), unit);
    // 본문 위치 beside an 어울림 table.
    let flow = crate::phrases::table_text_flow().map_or(0, usize::from);
    hd::fill_combo(window, crate::phrases::TABLE_TEXT_FLOW, &crate::phrases::TABLE_TEXT_FLOWS, flow);
    let paper = state.offer.paper;
    let names: Vec<&str> = PAPERS.iter().map(|(name, _, _)| *name).collect();
    hd::fill_combo(window, PAPER_KIND, &names, paper_kind(paper.paper_width, paper.paper_height));
    set_text(window, PAPER_WIDTH, &mm_text(paper.paper_width));
    set_text(window, PAPER_LENGTH, &mm_text(paper.paper_height));
    let margins = paper.margins;
    for (id, value) in MARGINS.iter().zip([margins.left, margins.right, margins.top, margins.bottom, margins.header, margins.footer, margins.gutter]) {
        set_text(window, *id, &mm_text(value));
    }
    let schedule = state.offer.recovery;
    tick(window, ALWAYS_SAVE, schedule.enabled() && schedule.periodic_minutes().is_some());
    tick(window, IDLE_SAVE, schedule.enabled() && schedule.idle_seconds().is_some());
    set_text(window, ALWAYS_MINUTES, &schedule.periodic_minutes().unwrap_or(10).to_string());
    set_text(window, IDLE_SECONDS, &schedule.idle_seconds().unwrap_or(AutoRecoverySchedule::NATIVE_IDLE_SECONDS).to_string());
    let (shown, count) = state.offer.recent_fonts;
    tick(window, RECENT_FONTS, shown);
    set_text(window, RECENT_FONT_COUNT, &count.clamp(1, 5).to_string());
    enable(window, RECENT_FONT_COUNT, shown);
    enable_saving(window);
}

fn enable_saving(window: HWND) {
    enable(window, ALWAYS_MINUTES, ticked(window, ALWAYS_SAVE));
    enable(window, IDLE_SECONDS, ticked(window, IDLE_SAVE));
}

/// Reads every value on 설정; a value out of range names its field.
fn read_values(window: HWND, state: &State) -> Result<(), &'static str> {
    let recent = text(window, crate::phrases::RECENT_SHOWN).trim().parse::<usize>().ok().filter(|count| (1..=10).contains(count))
        .ok_or("최근 문서는 1~10개 사이로 입력하세요.")?;
    let width = mm_value(window, PAPER_WIDTH, 10.0..=1000.0).ok_or("용지 폭에 10~1000 mm 사이의 값을 입력하세요.")?;
    let length = mm_value(window, PAPER_LENGTH, 10.0..=1000.0).ok_or("용지 길이에 10~1000 mm 사이의 값을 입력하세요.")?;
    let mut values = [PageLength(0); 7];
    for (value, id) in values.iter_mut().zip(MARGINS) {
        *value = mm_value(window, id, 0.0..=300.0).ok_or("용지 여백에 0~300 mm 사이의 값을 입력하세요.")?;
    }
    let [left, right, top, bottom, header, footer, gutter] = values;
    let orientation = if state.landscape.get() { PageOrientation::Landscape } else { PageOrientation::Portrait };
    let paper = SectionPageSetup {
        paper_width: width, paper_height: length, orientation,
        margins: PageMargins { left, right, top, bottom, header, footer, gutter },
    };
    let (across, down) = if state.landscape.get() { (length, width) } else { (width, length) };
    if left.0 + right.0 + gutter.0 + 10 >= across.0 || top.0 + bottom.0 + header.0 + footer.0 + 10 >= down.0 {
        return Err("용지 여백이 용지보다 큽니다.");
    }
    let always = ticked(window, ALWAYS_SAVE);
    let idle = ticked(window, IDLE_SAVE);
    let minutes = text(window, ALWAYS_MINUTES).trim().parse::<u16>().ok();
    let seconds = text(window, IDLE_SECONDS).trim().parse::<u16>().ok();
    let schedule = AutoRecoverySchedule::new(
        always || idle,
        if always { Some(minutes.filter(|minutes| (1..=120).contains(minutes)).ok_or("무조건 자동 저장은 1~120분 사이로 입력하세요.")?) } else { None },
        if idle {
            Some(seconds.filter(|seconds| *seconds == AutoRecoverySchedule::NATIVE_IDLE_SECONDS || (5..=600).contains(seconds))
                .ok_or("쉴 때 자동 저장은 3초나 5~600초 사이로 입력하세요.")?)
        } else {
            None
        },
    ).ok_or("자동 저장 설정을 확인하세요.")?;
    let shown = ticked(window, RECENT_FONTS);
    let count = text(window, RECENT_FONT_COUNT).trim().parse::<u8>().ok().filter(|count| (1..=5).contains(count))
        .ok_or("최근에 사용한 글꼴은 1~5개 사이로 입력하세요.")?;
    let mut texts = vec![(crate::phrases::RECENT_SHOWN, recent.to_string())];
    texts.extend(crate::phrases::USER_INFO.map(|id| (id, text(window, id).trim().to_owned())));
    texts.push((crate::phrases::BACKUP_FOLDER, text(window, crate::phrases::BACKUP_FOLDER).trim().to_owned()));
    texts.push((crate::phrases::BINDING, state.binding.get().to_string()));
    texts.push((crate::phrases::SIM_SAVE_FOLDER, text(window, crate::phrases::SIM_SAVE_FOLDER).trim().to_owned()));
    texts.push((crate::phrases::TEMPLATE_DOCUMENT, text(window, crate::phrases::TEMPLATE_DOCUMENT).trim().to_owned()));
    texts.push((crate::phrases::FONT_LIST_TABS, if ticked(window, 3307) { "1" } else { "0" }.to_owned()));
    let (list_name, list_fonts) = state.font_list.borrow().clone();
    texts.push((crate::phrases::FONT_USER_LIST, crate::phrases::format_user_font_list(&list_name, &list_fonts)));
    texts.push((crate::phrases::LINE_RULES_CUSTOM, if ticked(window, 3227) { "1" } else { "0" }.to_owned()));
    for (id, default) in [(crate::phrases::LINE_START_CHARS, crate::phrases::DEFAULT_LINE_START), (crate::phrases::LINE_END_CHARS, crate::phrases::DEFAULT_LINE_END)] {
        // A list left as the built-in one is not stored, so a later Jueony's own list applies.
        let typed = text(window, id).trim().to_owned();
        texts.push((id, if typed == default { String::new() } else { typed }));
    }
    texts.push((crate::phrases::TEXT_READ_FIXED, if ticked(window, 3501) { "1" } else { "0" }.to_owned()));
    texts.push((crate::phrases::TEXT_READ_CODE, hd::combo_selection(window, crate::phrases::TEXT_READ_CODE).unwrap_or(0).to_string()));
    texts.push((crate::phrases::HTML_SAVE_KIND, hd::combo_selection(window, crate::phrases::HTML_SAVE_KIND).unwrap_or(0).min(1).to_string()));
    texts.push((crate::phrases::HTML_PASTE_KIND, hd::combo_selection(window, crate::phrases::HTML_PASTE_KIND).unwrap_or(0).min(1).to_string()));
    texts.push((crate::phrases::HTML_READ_FIXED, if ticked(window, 3511) { "1" } else if ticked(window, 3514) { "2" } else { "0" }.to_owned()));
    texts.push((crate::phrases::HTML_READ_CODE, hd::combo_selection(window, crate::phrases::HTML_READ_CODE).unwrap_or(0).to_string()));
    texts.push((crate::phrases::TEXT_SAVE_FIXED, if ticked(window, 3506) { "1" } else { "0" }.to_owned()));
    texts.push((crate::phrases::TEXT_SAVE_CODE, hd::combo_selection(window, crate::phrases::TEXT_SAVE_CODE).unwrap_or(0).to_string()));
    texts.push((crate::phrases::START_SETTING, hd::combo_selection(window, crate::phrases::START_SETTING).unwrap_or(0).to_string()));
    // 단위 표시 is stored once chosen; left on what it showed unset, dialogs keep their units.
    let unit = hd::combo_selection(window, crate::phrases::UNIT_SHOWN).unwrap_or(UNIT_UNSET_SHOWS);
    if crate::phrases::shown_unit().is_some() || unit != UNIT_UNSET_SHOWS {
        texts.push((crate::phrases::UNIT_SHOWN, unit.to_string()));
    }
    for id in [crate::phrases::LINK_SHADE, crate::phrases::LINK_COLOUR, crate::phrases::LINK_VISITED_COLOUR, crate::phrases::SIM_SAVE_FORMAT, crate::phrases::SIM_SAVE_PLACE, crate::phrases::SAVE_FORMAT] {
        texts.push((id, hd::combo_selection(window, id).unwrap_or(0).to_string()));
    }
    // 새 창으로 (1), 현재 창에 새 탭으로 (2) or in place (0).
    for (id, places) in OPEN_PLACES {
        let target = if ticked(window, places[0]) { "1" } else if ticked(window, places[1]) { "2" } else { "0" };
        texts.push((id, target.to_owned()));
    }
    // 표 위치 is kept once it was chosen; left alone, new tables stay as the engine makes them.
    let combo = |id| hd::combo_selection(window, id).and_then(|index| u8::try_from(index).ok()).unwrap_or(0);
    let position = [state.table_wrap.get(), combo(TABLE_ACROSS), combo(TABLE_DOWN)];
    // 본문 위치 is kept once moved off 양쪽, like 표 위치.
    let flow = combo(crate::phrases::TABLE_TEXT_FLOW);
    if flow != 0 || crate::phrases::table_text_flow().is_some() {
        texts.push((crate::phrases::TABLE_TEXT_FLOW, flow.to_string()));
    }
    let kept = crate::phrases::table_position();
    if kept.is_some() || position != TABLE_POSITION_START {
        texts.push((crate::phrases::TABLE_POSITION, position.map(|value| value.to_string()).join(",")));
    }
    let font = hd::combo_selection(window, crate::phrases::LINK_FONT).filter(|&index| index > 0)
        .and_then(|index| link_fonts().get(index).cloned()).unwrap_or_default();
    texts.push((crate::phrases::LINK_FONT, font));
    // 매크로와 상용구 파일: the data files move before this dialog writes its own values there.
    let location = text(window, DATA_FOLDER).trim().to_owned();
    if location != crate::phrases::moved_data_folder() {
        let folder = (!location.is_empty()).then(|| std::path::PathBuf::from(&location));
        if folder.as_ref().is_some_and(|folder| !folder.is_dir()) {
            return Err("매크로와 상용구 파일에 있는 폴더를 고르세요.");
        }
        crate::phrases::move_user_data(folder.as_deref()).map_err(|_| "사용자 정의 데이터를 새 폴더로 옮길 수 없습니다.")?;
    }
    crate::phrases::save_preference_texts(&texts);
    let mut choice = state.choice.get();
    choice.paper = (paper != state.offer.paper).then_some(paper);
    choice.recovery = (schedule != state.offer.recovery).then_some(schedule);
    choice.restyle_links = ticked(window, 3035);
    choice.line_rules_to_template = ticked(window, APPLY_LINE_RULES);
    let (was_shown, was_count) = state.offer.recent_fonts;
    choice.recent_fonts = (shown != was_shown || (shown && count != was_count)).then_some(shown.then_some(count));
    state.choice.set(choice);
    Ok(())
}

/// 세로 and 가로: a white tile with its name, grey while chosen.
/// Draws one 본문과의 배치 button as a small picture of its own: grey text lines around (어울림),
/// above and below (자리 차지), under (글 앞으로) or over (글 뒤로) a blue table box.
fn draw_table_wrap(item: &windows::Win32::UI::Controls::DRAWITEMSTRUCT, kind: usize, chosen: bool) {
    use windows::Win32::Foundation::{COLORREF, RECT};
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, FrameRect, HGDIOBJ};
    let area = item.rcItem;
    let fill = |rect: RECT, colour: u32| unsafe {
        let brush = CreateSolidBrush(COLORREF(colour));
        FillRect(item.hDC, &rect, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    };
    let frame = |rect: RECT, colour: u32| unsafe {
        let brush = CreateSolidBrush(COLORREF(colour));
        FrameRect(item.hDC, &rect, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    };
    fill(area, if chosen { 0x00DF_DFE0 } else { 0x00FF_FFFF });
    frame(area, if chosen { 0x00AA_AAAA } else { 0x00CC_CCCC });
    let (left, top) = (area.left + 7, area.top + 5);
    let (right, bottom) = (area.right - 7, area.bottom - 5);
    let rows = (0..5).map(|row| top + row * (bottom - top) / 4).collect::<Vec<_>>();
    let table = RECT { left: left + 2, top: rows[1] - 1, right: left + 14, bottom: rows[3] + 1 };
    let line = |y: i32, from: i32, to: i32| fill(RECT { left: from, top: y, right: to, bottom: y + 1 }, 0x0099_9999);
    let draw_table = || {
        fill(table, 0x00F3_D9B8);
        frame(table, 0x00C0_7A2E);
    };
    match kind {
        0 => {
            draw_table();
            for (index, &y) in rows.iter().enumerate() {
                line(y, if (1..=3).contains(&index) { table.right + 3 } else { left }, right);
            }
        }
        1 => {
            draw_table();
            for &y in [rows[0], rows[4]].iter() {
                line(y, left, right);
            }
        }
        2 => {
            for &y in &rows {
                line(y, left, right);
            }
            draw_table();
        }
        _ => {
            draw_table();
            for &y in &rows {
                line(y, left, right);
            }
        }
    }
}

/// Draws 용지 방향's and 제본's pressed-or-not buttons with their own names.
fn draw_orientation(item: &windows::Win32::UI::Controls::DRAWITEMSTRUCT, chosen: bool) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::{
        CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, FillRect, FrameRect, HGDIOBJ,
        SetBkMode, SetTextColor, TRANSPARENT,
    };
    let name = match item.CtlID as u16 {
        PORTRAIT => "세로",
        LANDSCAPE => "가로",
        3411 => "한쪽",
        3412 => "맞쪽",
        _ => "위로",
    };
    unsafe {
        let face = CreateSolidBrush(COLORREF(if chosen { 0x00DF_DFE0 } else { 0x00FF_FFFF }));
        FillRect(item.hDC, &item.rcItem, face);
        let _ = DeleteObject(HGDIOBJ(face.0));
        let edge = CreateSolidBrush(COLORREF(if chosen { 0x00AA_AAAA } else { 0x00CC_CCCC }));
        FrameRect(item.hDC, &item.rcItem, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, COLORREF(0x0022_2222));
        let mut wide: Vec<u16> = name.encode_utf16().collect();
        let mut area = item.rcItem;
        DrawTextW(item.hDC, &mut wide, &mut area, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }
}

fn show_tab(window: HWND, tab: usize) {
    let mut child = unsafe { GetWindow(window, GW_CHILD) };
    while let Ok(control) = child {
        let id = unsafe { GetDlgCtrlID(control) } as u16;
        if (FIRST..RECOVERY).contains(&id) {
            let page = usize::from((id - FIRST) / 100);
            let _ = unsafe { ShowWindow(control, if page == tab { SW_SHOW } else { SW_HIDE }) };
        }
        child = unsafe { GetWindow(control, GW_HWNDNEXT) };
    }
    hd::set_active_tab(window, tab);
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        for (id, _) in crate::phrases::PREFERENCES {
            let state = if crate::phrases::preference(id) { BST_CHECKED } else { BST_UNCHECKED };
            let _ = unsafe { CheckDlgButton(window, i32::from(id), state) };
        }
        initialize_values(window, state_of(window));
        show_tab(window, 0);
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const windows::Win32::UI::Controls::DRAWITEMSTRUCT) };
        if matches!(item.CtlID as u16, PORTRAIT | LANDSCAPE) {
            draw_orientation(item, state.landscape.get() == (item.CtlID as u16 == LANDSCAPE));
            return 1;
        }
        if let Some(index) = BINDINGS.iter().position(|&id| id == item.CtlID as u16) {
            draw_orientation(item, usize::from(state.binding.get()) == index);
            return 1;
        }
        if let Some(index) = TABLE_WRAPS.iter().position(|&id| id == item.CtlID as u16) {
            draw_table_wrap(item, index, usize::from(state.table_wrap.get()) == index);
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                state.tab.set(tab);
                show_tab(window, tab);
            }
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (SET | CANCEL, 0) => {
                if word.0 as u16 == SET {
                    if let Err(message) = read_values(window, state) {
                        let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                        unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("환경 설정"), MB_ICONWARNING) };
                        return 1;
                    }
                    let kept = crate::phrases::PREFERENCES.map(|(id, _)| (id, unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0));
                    crate::phrases::save_preferences(&kept);
                }
                let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
            }
            // 대표 글꼴 등록하기: 설정 first, then the window registers the block's fonts.
            (3313, 0) => {
                if let Err(message) = read_values(window, state) {
                    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("환경 설정"), MB_ICONWARNING) };
                    return 1;
                }
                let kept = crate::phrases::PREFERENCES.map(|(id, _)| (id, unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0));
                crate::phrases::save_preferences(&kept);
                state.choice.set(PreferenceChoice { register_representative: true, ..state.choice.get() });
                let _ = unsafe { EndDialog(window, SET as isize) };
            }
            (RECOVERY, 0) => {
                state.choice.set(PreferenceChoice { recovery_dialog: true, ..state.choice.get() });
                let _ = unsafe { EndDialog(window, SET as isize) };
            }
            // 검색 기록 지우기 is done when the dialog closes, whichever way.
            (3701, 0) => {
                state.choice.set(PreferenceChoice { clear_search: true, ..state.choice.get() });
                enable(window, 3701, false);
            }
            (PORTRAIT | LANDSCAPE, 0) => {
                state.landscape.set(word.0 as u16 == LANDSCAPE);
                repaint(window, PORTRAIT);
                repaint(window, LANDSCAPE);
            }
            (id @ (3501 | 3503), 0) => {
                let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3501, 3503, i32::from(id)) };
            }
            (id @ (3511 | 3513 | 3514), 0) => {
                let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3511, 3514, i32::from(id)) };
            }
            (id @ (3306 | 3307), 0) => {
                let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3306, 3307, i32::from(id)) };
            }
            (id @ (3226 | 3227), 0) => {
                let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3226, 3227, i32::from(id)) };
            }
            // 글꼴 목록 설정: a named list of often used fonts, saved with 설정.
            (3308, 0) => {
                let (name, fonts) = state.font_list.borrow().clone();
                if let Some(list) = crate::font_list_dialog::show(window, &name, &fonts) {
                    *state.font_list.borrow_mut() = list;
                }
            }
            // 글꼴 검색: finds installed fonts by name.
            (3316, 0) => crate::font_search_dialog::show(window),
            // 글꼴 목록's 처음 값으로: back to one list.
            (3309, 0) => {
                let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3306, 3307, 3306) };
                state.font_list.borrow_mut().1.clear();
            }
            (id @ (3506 | 3508), 0) => {
                let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(window, 3506, 3508, i32::from(id)) };
            }
            (id @ (3001 | 3002 | RECENT_HERE | 3008 | 3009 | OPEN_HERE), 0) => {
                for (_, places) in OPEN_PLACES {
                    if places.contains(&id) {
                        crate::simple_dialog::choose(window, &places, id);
                    }
                }
            }
            (3604..=3607, 0) => {
                state.table_wrap.set((word.0 as u16 - 3604) as u8);
                for id in TABLE_WRAPS {
                    repaint(window, id);
                }
            }
            (3411..=3413, 0) => {
                state.binding.set(word.0 as u16 - 3411);
                for id in BINDINGS {
                    repaint(window, id);
                }
            }
            (ALWAYS_SAVE | IDLE_SAVE, 0) => enable_saving(window),
            (RECENT_FONTS, 0) => enable(window, RECENT_FONT_COUNT, ticked(window, RECENT_FONTS)),
            // 백업 파일's 저장 경로: ... picks a folder, 처음 값으로 keeps backups beside the document.
            (3104, 0) => {
                if let Ok(Some(folder)) = crate::folder_picker::pick_folder(window) {
                    set_text(window, crate::phrases::BACKUP_FOLDER, &folder.to_string_lossy());
                }
            }
            (3105, 0) => set_text(window, crate::phrases::BACKUP_FOLDER, ""),
            // 매크로와 상용구 파일: ... picks the folder for Jueony's data files, 처음 값으로 keeps
            // them in the profile folder.
            (3134, 0) => {
                if let Ok(Some(folder)) = crate::folder_picker::pick_folder(window) {
                    set_text(window, DATA_FOLDER, &folder.to_string_lossy());
                }
            }
            (3135, 0) => set_text(window, DATA_FOLDER, ""),
            // 사용자 정의 데이터: 저장하기 copies Jueony's data files to a folder; 불러오기 copies
            // them back and closes 환경 설정 so its own values do not overwrite what came in.
            (3141 | 3142, 0) => {
                let saving = word.0 as u16 == 3142;
                if let (Ok(Some(folder)), Some(data)) = (crate::folder_picker::pick_folder(window), crate::phrases::user_data_folder()) {
                    let (from, to) = if saving { (data, folder) } else { (folder, data) };
                    let message = match crate::phrases::copy_user_data(&from, &to) {
                        Ok(count) if saving => format!("사용자 정의 데이터 파일 {count}개를 저장했습니다."),
                        Ok(count) => format!("사용자 정의 데이터 파일 {count}개를 불러왔습니다. Jueony를 다시 시작하면 적용됩니다."),
                        Err(_) => "사용자 정의 데이터를 옮길 수 없습니다.".to_owned(),
                    };
                    let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
                    unsafe { MessageBoxW(Some(window), PCWSTR(wide.as_ptr()), w!("환경 설정"), MB_ICONWARNING) };
                    if !saving {
                        let _ = unsafe { EndDialog(window, CANCEL as isize) };
                    }
                }
            }
            // 동시 저장's 저장 경로: ... picks a folder, 처음 값으로 empties it.
            (3120, 0) => {
                if let Ok(Some(folder)) = crate::folder_picker::pick_folder(window) {
                    set_text(window, crate::phrases::SIM_SAVE_FOLDER, &folder.to_string_lossy());
                }
            }
            (3121, 0) => set_text(window, crate::phrases::SIM_SAVE_FOLDER, ""),
            // 바탕 문서: ... picks a document file, 처음 값으로 goes back to a blank new document.
            (3138, 0) => {
                if let Ok(Some(path)) = crate::file_dialog::open_document(window) {
                    set_text(window, crate::phrases::TEMPLATE_DOCUMENT, &path.to_string_lossy());
                }
            }
            (3139, 0) => set_text(window, crate::phrases::TEMPLATE_DOCUMENT, ""),
            // CBN_SELCHANGE: a listed paper fills in its size.
            (PAPER_KIND, 1) => {
                if let Some((_, width, length)) = hd::combo_selection(window, PAPER_KIND).and_then(|index| PAPERS.get(index)).filter(|paper| paper.1 > 0.0) {
                    set_text(window, PAPER_WIDTH, &format!("{width:.1}"));
                    set_text(window, PAPER_LENGTH, &format!("{length:.1}"));
                }
            }
            _ => return 0,
        },
        _ => return 0,
    }
    1
}

fn state_of(window: HWND) -> &'static State {
    unsafe { &*(GetWindowLongPtrW(window, STATE) as *const State) }
}

/// 하이퍼링크 글자 모양's 글꼴 list: keep the text's font, then every installed font.
fn link_fonts() -> Vec<String> {
    std::iter::once(crate::phrases::LINK_FONT_KEEP.to_owned()).chain(crate::font_check::installed_families()).collect()
}
