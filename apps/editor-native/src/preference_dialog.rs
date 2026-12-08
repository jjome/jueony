//! Hangul 2024's 환경 설정 dialog, tab for tab. Jueony keeps only the automatic recovery
//! settings of all these, so the rest are shown where Hangul has them, greyed, and
//! 자동 복구 goes on to the settings that work. The control table below is generated from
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

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const RECOVERY: u16 = 3990;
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

static CONTROLS: [Control; 232] = [
    c(SET, Kind::DefaultButton, [580, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [580, 45, 80, 28], "취소"),
    c(RECOVERY, Kind::Button, [580, 93, 80, 28], "자동 복구..."),
    c(3000, Kind::Section, [35, 57, 517, 16], "최근 문서"),
    off(3001, Kind::Radio, [45, 78, 82, 20], "새 창으로"),
    off(3002, Kind::Radio, [125, 78, 132, 20], "현재 창에 새 탭으로"),
    c(3003, Kind::Check, [45, 105, 179, 20], "파일 메뉴에 최근 문서 보이기"),
    Control { enabled: false, ..field(3004, [221, 106, 81, 18], "") },
    off(3005, Kind::Check, [45, 132, 218, 20], "최근 문서 목록에 임시 폴더 문서 표시"),
    off(3006, Kind::Check, [45, 156, 165, 20], "모든 오피스 문서 표시"),
    c(3007, Kind::Section, [35, 184, 247, 16], "불러오기"),
    off(3008, Kind::Radio, [45, 205, 82, 20], "새 창으로"),
    off(3009, Kind::Radio, [125, 205, 132, 20], "현재 창에 새 탭으로"),
    off(3010, Kind::Check, [45, 229, 232, 20], "문서를 불러올 때 문서 첫 줄로 커서 이동"),
    c(3011, Kind::Section, [303, 184, 249, 16], "붙이기"),
    off(3012, Kind::Check, [313, 205, 143, 20], "붙이기 옵션 단추 표시"),
    c(3013, Kind::Section, [35, 257, 517, 16], "편집"),
    off(3014, Kind::Check, [45, 278, 254, 20], "개요 번호 삽입 문단에 개요 스타일 자동 적용"),
    off(3015, Kind::Check, [297, 278, 176, 20], "표 안에서 <Tab>으로 셀 이동"),
    off(3016, Kind::Check, [45, 302, 232, 20], "마우스로 두 번 누르기 한 곳에 입력 가능"),
    c(3017, Kind::Check, [297, 302, 115, 20], "확인하고 끝내기"),
    off(3018, Kind::Check, [45, 326, 142, 20], "OLE Client 동작 지원"),
    off(3019, Kind::Check, [297, 326, 129, 20], "맞춤법 도우미 작동"),
    off(3020, Kind::Check, [45, 350, 82, 20], "삽입 잠금"),
    off(3021, Kind::Check, [297, 350, 129, 20], "스크립트 실행 확인"),
    off(3022, Kind::Check, [45, 374, 205, 20], "RTL 언어 글자 방향 변경 옵션 표시"),
    off(3023, Kind::Label, [45, 401, 57, 20], "시작 설정"),
    off(3024, Kind::Combo, [98, 399, 250, 23], ""),
    c(3025, Kind::Section, [35, 432, 517, 16], "하이퍼링크 글자 모양"),
    off(3026, Kind::Label, [45, 456, 32, 20], "글꼴"),
    off(3027, Kind::Combo, [112, 454, 200, 23], ""),
    off(3028, Kind::Label, [45, 486, 46, 20], "음영 색"),
    off(3029, Kind::Combo, [112, 484, 91, 23], ""),
    off(3030, Kind::Check, [209, 486, 57, 20], "밑줄"),
    off(3031, Kind::Label, [45, 516, 71, 20], "열어 본 링크"),
    off(3032, Kind::Combo, [112, 514, 91, 23], ""),
    off(3033, Kind::Label, [209, 516, 107, 20], "열어 보지 않은 링크"),
    off(3034, Kind::Combo, [312, 514, 91, 23], ""),
    off(3035, Kind::Check, [45, 543, 107, 20], "문서 전체 적용"),
    c(3100, Kind::Section, [35, 57, 517, 16], "저장"),
    off(3101, Kind::Check, [45, 81, 107, 20], "백업 파일 만듦"),
    off(3102, Kind::Label, [150, 81, 57, 20], "저장 경로"),
    Control { enabled: false, ..field(3103, [208, 82, 220, 18], "") },
    off(3104, Kind::Button, [439, 79, 24, 24], "..."),
    off(3105, Kind::Button, [469, 79, 70, 24], "처음 값으로"),
    off(3106, Kind::Check, [45, 108, 207, 20], "새 문서를 저장할 때 문서 암호 설정"),
    off(3107, Kind::Check, [250, 108, 215, 20], "임시 폴더에 저장할 때 안내문 띄우기"),
    off(3108, Kind::Check, [45, 132, 207, 20], "변경 내용 저장 시 최종본 함께 저장"),
    off(3109, Kind::Check, [250, 132, 143, 20], "미리 보기 이미지 저장"),
    off(3110, Kind::Check, [45, 156, 174, 20], "한글 문서(*.hwp) 압축 저장"),
    off(3111, Kind::Check, [45, 180, 238, 20], "한글 표준 문서(*.hwpx) 백그라운드 저장 : "),
    off(3112, Kind::Check, [45, 204, 329, 20], "개인 정보 보호가 동작 중인 문서를 저장할 때 개인 정보 검색"),
    off(3113, Kind::Check, [45, 231, 245, 20], "저장 파일 형식에 인터넷 문서(*.htm) 추가"),
    off(3114, Kind::Combo, [288, 229, 150, 23], ""),
    off(3115, Kind::Check, [45, 258, 82, 20], "동시 저장"),
    off(3116, Kind::Combo, [65, 280, 244, 23], ""),
    off(3117, Kind::Combo, [315, 280, 150, 23], ""),
    off(3118, Kind::Label, [65, 312, 57, 20], "저장 경로"),
    Control { enabled: false, ..field(3119, [123, 313, 181, 18], "") },
    off(3120, Kind::Button, [315, 310, 24, 24], "..."),
    off(3121, Kind::Button, [345, 310, 70, 24], "처음 값으로"),
    off(3122, Kind::Label, [45, 345, 129, 20], "다음 형식으로 파일 저장"),
    off(3123, Kind::Combo, [170, 343, 200, 23], ""),
    c(3124, Kind::Section, [35, 376, 517, 16], "복구용 임시 파일 자동 저장"),
    off(3125, Kind::Check, [45, 400, 118, 20], "무조건 자동 저장"),
    Control { enabled: false, ..field(3126, [166, 401, 81, 18], "") },
    off(3127, Kind::Label, [258, 400, 21, 20], "분"),
    off(3128, Kind::Check, [289, 400, 110, 20], "쉴 때 자동 저장"),
    Control { enabled: false, ..field(3129, [402, 401, 81, 18], "") },
    off(3130, Kind::Label, [494, 400, 21, 20], "초"),
    c(3131, Kind::Section, [35, 431, 517, 16], "파일 위치 지정"),
    off(3132, Kind::Label, [45, 455, 115, 20], "매크로와 상용구 파일"),
    Control { enabled: false, ..field(3133, [161, 456, 267, 18], "") },
    off(3134, Kind::Button, [439, 453, 24, 24], "..."),
    off(3135, Kind::Button, [469, 453, 70, 24], "처음 값으로"),
    off(3136, Kind::Label, [45, 485, 57, 20], "바탕 문서"),
    Control { enabled: false, ..field(3137, [161, 486, 267, 18], "") },
    off(3138, Kind::Button, [439, 483, 24, 24], "..."),
    off(3139, Kind::Button, [469, 483, 70, 24], "처음 값으로"),
    c(3140, Kind::Section, [35, 516, 517, 16], "사용자 정의 데이터"),
    off(3141, Kind::Button, [45, 538, 165, 24], "사용자 정의 데이터 불러오기"),
    off(3142, Kind::Button, [216, 538, 165, 24], "사용자 정의 데이터 저장하기"),
    off(3143, Kind::Label, [45, 577, 504, 20], "사용자 정의 데이터는  매크로, 상용구, 빠른 교정, 입력 자동 명령 데이터, 로마자 등록 데이터  등입니다."),
    c(3200, Kind::Section, [35, 57, 517, 16], "사용자 정보"),
    off(3201, Kind::Label, [45, 81, 68, 20], "사용자 이름"),
    Control { enabled: false, ..field(3202, [132, 82, 161, 18], "") },
    off(3203, Kind::Label, [304, 81, 57, 20], "회사 이름"),
    Control { enabled: false, ..field(3204, [373, 82, 161, 18], "") },
    off(3205, Kind::Label, [45, 111, 57, 20], "직책 이름"),
    Control { enabled: false, ..field(3206, [132, 112, 161, 18], "") },
    off(3207, Kind::Label, [304, 111, 57, 20], "부서 이름"),
    Control { enabled: false, ..field(3208, [373, 112, 161, 18], "") },
    off(3209, Kind::Label, [45, 141, 86, 20], "전화번호[회사]"),
    Control { enabled: false, ..field(3210, [132, 142, 161, 18], "") },
    off(3211, Kind::Label, [304, 141, 54, 20], "팩스번호"),
    Control { enabled: false, ..field(3212, [373, 142, 161, 18], "") },
    off(3213, Kind::Label, [45, 171, 75, 20], "전화번호[집]"),
    Control { enabled: false, ..field(3214, [132, 172, 161, 18], "") },
    off(3215, Kind::Label, [304, 171, 68, 20], "핸드폰 번호"),
    Control { enabled: false, ..field(3216, [373, 172, 161, 18], "") },
    off(3217, Kind::Label, [45, 201, 64, 20], "전자 우편1"),
    Control { enabled: false, ..field(3218, [132, 202, 402, 18], "") },
    off(3219, Kind::Label, [45, 231, 64, 20], "전자 우편2"),
    Control { enabled: false, ..field(3220, [132, 232, 402, 18], "") },
    off(3221, Kind::Label, [45, 261, 54, 20], "홈페이지"),
    Control { enabled: false, ..field(3222, [132, 262, 402, 18], "") },
    off(3223, Kind::Label, [45, 291, 32, 20], "기타"),
    Control { enabled: false, ..field(3224, [132, 292, 402, 18], "") },
    c(3225, Kind::Section, [35, 322, 517, 16], "금칙 문자 설정"),
    off(3226, Kind::Radio, [45, 343, 118, 20], "기본 값으로 설정"),
    off(3227, Kind::Radio, [45, 367, 93, 20], "사용자 설정"),
    off(3228, Kind::Label, [65, 394, 85, 20], "줄 앞 금칙 문자"),
    Control { enabled: false, ..field(3229, [151, 395, 383, 18], "") },
    off(3230, Kind::Label, [65, 424, 85, 20], "줄 뒤 금칙 문자"),
    Control { enabled: false, ..field(3231, [151, 425, 383, 18], "") },
    off(3232, Kind::Check, [45, 451, 182, 20], "현재 설정 값을 새 문서에 적용"),
    off(3233, Kind::Label, [45, 485, 504, 20], "[줄 앞/뒤 금칙 문자]를 변경하고 [현재 설정 값을 새 문서에 적용]을 선택하면 현재 문서와 바탕 문서에 금칙 문자를 적용해 주고 이 항목은 자동으로 꺼집니다."),
    c(3300, Kind::Section, [35, 57, 517, 16], "글꼴 보기"),
    off(3301, Kind::Check, [45, 78, 204, 20], "서식 도구 상자에서 글꼴 미리 보기"),
    off(3302, Kind::Check, [45, 105, 165, 20], "최근에 사용한 글꼴 보이기"),
    Control { enabled: false, ..field(3303, [207, 106, 81, 18], "") },
    off(3304, Kind::Check, [45, 132, 176, 20], "화면 글꼴을 뚜렷하게 보이기"),
    c(3305, Kind::Section, [35, 160, 517, 16], "글꼴 목록"),
    off(3306, Kind::Radio, [45, 181, 129, 20], "단일 목록으로 표시"),
    off(3307, Kind::Radio, [45, 205, 129, 20], "탭별 목록으로 표시"),
    off(3308, Kind::Button, [65, 227, 96, 24], "글꼴 목록 설정"),
    off(3309, Kind::Button, [167, 227, 70, 24], "처음 값으로"),
    off(3310, Kind::Check, [65, 256, 132, 20], "오피스 글꼴 우선 표시"),
    c(3311, Kind::Section, [35, 287, 517, 16], "대표 글꼴 등록"),
    off(3312, Kind::Check, [45, 308, 386, 20], "영문 글꼴을 대표 글꼴로 자동 등록 (글을 끝내고 다시 실행할 때 적용)"),
    off(3313, Kind::Button, [45, 333, 118, 24], "대표 글꼴 등록하기"),
    c(3314, Kind::Section, [35, 366, 517, 16], "글꼴 호환성"),
    off(3315, Kind::Check, [45, 387, 158, 20], "글 전용 HFT 글꼴 사용"),
    off(3316, Kind::Button, [45, 412, 59, 24], "글꼴 검색"),
    c(3317, Kind::Section, [35, 445, 517, 16], "주의 글꼴"),
    off(3318, Kind::Check, [45, 466, 107, 20], "주의 글꼴 알림"),
    c(3400, Kind::Section, [35, 57, 517, 16], "용지 종류"),
    off(3401, Kind::Label, [45, 81, 32, 20], "종류"),
    off(3402, Kind::Combo, [73, 79, 300, 23], ""),
    off(3403, Kind::Label, [45, 111, 21, 20], "폭"),
    Control { enabled: false, ..field(3404, [78, 112, 81, 18], "") },
    off(3405, Kind::Label, [184, 111, 32, 20], "길이"),
    Control { enabled: false, ..field(3406, [217, 112, 81, 18], "") },
    c(3407, Kind::Section, [35, 142, 197, 16], "용지 방향"),
    off(3408, Kind::Button, [45, 164, 84, 26], "세로"),
    off(3409, Kind::Button, [135, 164, 84, 26], "가로"),
    c(3410, Kind::Section, [253, 142, 299, 16], "제본"),
    off(3411, Kind::Button, [263, 164, 84, 26], "한쪽"),
    off(3412, Kind::Button, [353, 164, 84, 26], "맞쪽"),
    off(3413, Kind::Button, [443, 164, 84, 26], "위로"),
    c(3414, Kind::Section, [35, 237, 517, 16], "용지 여백"),
    off(3415, Kind::Label, [238, 261, 32, 20], "위쪽"),
    Control { enabled: false, ..field(3416, [271, 262, 81, 18], "") },
    off(3417, Kind::Label, [227, 291, 43, 20], "머리말"),
    Control { enabled: false, ..field(3418, [271, 292, 81, 18], "") },
    off(3419, Kind::Label, [189, 339, 32, 20], "왼쪽"),
    Control { enabled: false, ..field(3420, [125, 370, 81, 18], "") },
    off(3421, Kind::Label, [189, 399, 32, 20], "제본"),
    Control { enabled: false, ..field(3422, [125, 430, 81, 18], "") },
    off(3423, Kind::Label, [373, 339, 43, 20], "오른쪽"),
    Control { enabled: false, ..field(3424, [378, 370, 81, 18], "") },
    off(3425, Kind::Label, [227, 477, 43, 20], "꼬리말"),
    Control { enabled: false, ..field(3426, [271, 478, 81, 18], "") },
    off(3427, Kind::Label, [227, 507, 43, 20], "아래쪽"),
    Control { enabled: false, ..field(3428, [271, 508, 81, 18], "") },
    c(3500, Kind::Section, [35, 57, 231, 16], "텍스트 읽기"),
    off(3501, Kind::Radio, [45, 78, 57, 20], "지정"),
    off(3502, Kind::Combo, [103, 79, 150, 23], ""),
    off(3503, Kind::Radio, [45, 108, 96, 20], "판단 후 확인"),
    off(3504, Kind::Check, [45, 132, 82, 20], "문단 단위"),
    c(3505, Kind::Section, [287, 57, 265, 16], "텍스트 저장"),
    off(3506, Kind::Radio, [297, 78, 57, 20], "지정"),
    off(3507, Kind::Combo, [355, 79, 150, 23], ""),
    off(3508, Kind::Radio, [297, 108, 96, 20], "판단 후 확인"),
    off(3509, Kind::Check, [297, 132, 93, 20], "줄바꿈 유지"),
    c(3510, Kind::Section, [35, 160, 517, 16], "HTML 읽기"),
    off(3511, Kind::Radio, [45, 181, 57, 20], "지정"),
    off(3512, Kind::Combo, [103, 182, 150, 23], ""),
    off(3513, Kind::Radio, [45, 211, 82, 20], "자동 판단"),
    off(3514, Kind::Radio, [45, 235, 96, 20], "판단 후 확인"),
    off(3515, Kind::Check, [45, 259, 118, 20], "소스와 함께 읽기"),
    c(3516, Kind::Section, [35, 287, 231, 16], "클립보드로부터 붙이기"),
    off(3517, Kind::Label, [45, 311, 32, 20], "지정"),
    off(3518, Kind::Combo, [73, 309, 150, 23], ""),
    off(3519, Kind::Check, [45, 338, 179, 20], "HTML 문서 붙이기 형식 지정"),
    off(3520, Kind::Combo, [45, 363, 200, 23], ""),
    c(3521, Kind::Section, [287, 287, 265, 16], "클립보드로 복사하기"),
    off(3522, Kind::Label, [297, 311, 32, 20], "지정"),
    off(3523, Kind::Combo, [325, 309, 150, 23], ""),
    c(3524, Kind::Section, [35, 396, 517, 16], "편지로 보내기"),
    off(3525, Kind::Radio, [45, 417, 57, 20], "지정"),
    off(3526, Kind::Combo, [103, 418, 150, 23], ""),
    off(3527, Kind::Radio, [45, 447, 96, 20], "판단 후 확인"),
    c(3600, Kind::Section, [35, 57, 517, 16], "선택"),
    off(3601, Kind::Check, [45, 78, 201, 20], "일부분 선택만으로 개체 전체 선택"),
    c(3602, Kind::Section, [35, 106, 517, 16], "표 위치"),
    off(3603, Kind::Label, [45, 130, 79, 20], "본문과의 배치"),
    off(3604, Kind::Button, [45, 158, 40, 26], "어울림"),
    off(3605, Kind::Button, [91, 158, 40, 26], "자리 차지"),
    off(3606, Kind::Button, [137, 158, 40, 26], "글 앞으로"),
    off(3607, Kind::Button, [183, 158, 40, 26], "글 뒤로"),
    off(3608, Kind::Label, [229, 160, 57, 20], "본문 위치"),
    off(3609, Kind::Combo, [282, 158, 91, 23], ""),
    off(3610, Kind::Label, [45, 206, 32, 20], "가로"),
    off(3611, Kind::Combo, [73, 204, 91, 23], ""),
    off(3612, Kind::Label, [170, 206, 32, 20], "세로"),
    off(3613, Kind::Combo, [198, 204, 91, 23], ""),
    c(3614, Kind::Section, [35, 237, 517, 16], "그림 개체"),
    off(3615, Kind::Check, [45, 258, 146, 20], "고화질 그림 압축 안 함"),
    off(3616, Kind::Button, [45, 283, 92, 24], "WMF 그림 보정"),
    off(3617, Kind::Label, [45, 315, 504, 20], "(이전 판 글 문서에 포함된 WMF 그림 중 비정상적으로 표시되는 그림에 대한 보정을 실행합니다. 정상적으로 표시된 WMF 그림에 영향을 줄 수 있으므로 보정 후 문서에 포함된 WMF 그림의 보정 상태를 확인해야합니다.)"),
    c(3618, Kind::Section, [35, 374, 517, 16], "붙이기"),
    off(3619, Kind::Check, [45, 395, 222, 20], "그림(메타 파일) 형식으로 개체 붙이기"),
    c(3700, Kind::Section, [35, 57, 517, 16], "검색"),
    off(3701, Kind::Button, [45, 79, 107, 24], "검색 기록 지우기"),
    off(3702, Kind::Button, [158, 79, 82, 24], "실시간 검색"),
    c(3703, Kind::Section, [35, 112, 517, 16], "표시"),
    off(3704, Kind::Check, [45, 133, 210, 20], "글 2002 방식으로 조판 부호 표시"),
    off(3705, Kind::Check, [45, 157, 220, 20], "세로 눈금자에 문단 시작/끝 기호 표시"),
    off(3706, Kind::Check, [45, 181, 168, 20], "도구 상자 풍선 도움말 표시"),
    off(3707, Kind::Check, [45, 205, 248, 20], "편집 영역에서 마우스로 가리키면 설명 표시"),
    off(3708, Kind::Check, [59, 229, 118, 20], "개체 설명문 표시"),
    off(3709, Kind::Check, [45, 253, 118, 20], "간편 도움말 표시"),
    off(3710, Kind::Check, [45, 277, 118, 20], "입력기 언어 표시"),
    c(3711, Kind::Check, [45, 301, 179, 20], "제목 표시줄에 파일 경로 표시"),
    off(3712, Kind::Label, [45, 328, 57, 20], "단위 표시"),
    off(3713, Kind::Combo, [98, 326, 150, 23], ""),
    c(3714, Kind::Section, [35, 359, 517, 16], "기타"),
    off(3715, Kind::Label, [45, 383, 80, 20], "PDF 드라이버"),
    off(3716, Kind::Combo, [121, 381, 250, 23], ""),
    off(3717, Kind::Check, [45, 413, 154, 20], "사용성 데이터 수집 동의 : "),
    off(3718, Kind::Button, [197, 411, 57, 24], "자세히..."),
];

struct State {
    tab: Cell<usize>,
    recovery: Cell<bool>,
}

/// Shows 환경 설정; returns whether 자동 복구 was chosen, to go on to those settings.
pub(crate) fn show(owner: HWND) -> bool {
    let state = State { tab: Cell::new(0), recovery: Cell::new(false) };
    let template = hd::template("환경 설정", &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return false };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.recovery.get()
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
        show_tab(window, 0);
        return 1;
    }
    let Some(state) = (unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }) else { return 0 };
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
                    let kept = crate::phrases::PREFERENCES.map(|(id, _)| (id, unsafe { IsDlgButtonChecked(window, i32::from(id)) } == BST_CHECKED.0));
                    crate::phrases::save_preferences(&kept);
                }
                let _ = unsafe { EndDialog(window, (word.0 as u16) as isize) };
            }
            (RECOVERY, 0) => {
                state.recovery.set(true);
                let _ = unsafe { EndDialog(window, SET as isize) };
            }
            _ => return 0,
        },
        _ => return 0,
    }
    1
}
