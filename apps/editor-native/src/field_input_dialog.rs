//! Hangul 2024's 필드 입력 dialog (Ctrl+K,E): 누름틀, 사용자 정보, 문서 요약, 작성한 날짜 and
//! 파일 이름/경로 tabs. Each tab names one field kind; 넣기 returns the field with the type and
//! command Hangul 2024 writes for it.

use std::cell::{Cell, RefCell};

use jueony_editor_native::FieldInputSpec;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL, LB_SETCURSEL, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const EDITABLE: u16 = 2600;
const GUIDE: u16 = 2601;
const MEMO: u16 = 2602;
const NAME: u16 = 2603;
const USER_LIST: u16 = 2611;
const SUMMARY_LIST: u16 = 2621;
const NATION: u16 = 2631;
const DATE_LIST: u16 = 2633;
const FILE_ONLY: u16 = 2641;
const FILE_NAME: u16 = 2642;
const WITH_PATH: u16 = 2643;
const FULL_PATH: u16 = 2644;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// Controls shown on each tab, by ID range (labels take IDs in the same range).
const TABS: [std::ops::RangeInclusive<u16>; 5] = [2601..=2609, 2610..=2619, 2620..=2629, 2630..=2639, 2640..=2649];
const TAB_LABELS: [&str; 5] = ["누름틀", "사용자 정보", "문서 요약", "작성한 날짜", "파일 이름/경로"];

// Positions follow Hangul 2024's 필드 입력 (client 550 x 614), read from its accessibility tree.
static LAYOUT: Layout = Layout {
    width: 550,
    height: 600,
    controls: &CONTROLS,
    decor: &[Decor::Tabs { x: 26, y: 50, labels: &TAB_LABELS }, Decor::Frame([16, 71, 429, 488])],
};

/// 필드 입력 고치기 (12-14, Hangul 2024's 고치기 on a 누름틀, 사용자 정보, 문서 요약 or 작성한 날짜
/// field): the same window with the field's tab alone and 고치기 for 넣기. A 파일 이름/경로 field
/// opens it as "파일 이름 넣기", its 양식 모드에서 편집 가능 under the 형식 radios.
static EDIT_LAYOUTS: [Layout; 5] = [
    Layout { width: 550, height: 600, controls: &EDIT_CONTROLS, decor: &[Decor::Tabs { x: 26, y: 50, labels: &[TAB_LABELS[0]] }, Decor::Frame([16, 71, 429, 488])] },
    Layout { width: 550, height: 600, controls: &EDIT_CONTROLS, decor: &[Decor::Tabs { x: 26, y: 50, labels: &[TAB_LABELS[1]] }, Decor::Frame([16, 71, 429, 488])] },
    Layout { width: 550, height: 600, controls: &EDIT_CONTROLS, decor: &[Decor::Tabs { x: 26, y: 50, labels: &[TAB_LABELS[2]] }, Decor::Frame([16, 71, 429, 488])] },
    Layout { width: 550, height: 600, controls: &EDIT_CONTROLS, decor: &[Decor::Tabs { x: 26, y: 50, labels: &[TAB_LABELS[3]] }, Decor::Frame([16, 71, 429, 488])] },
    Layout { width: 550, height: 600, controls: &PATH_EDIT_CONTROLS, decor: &[Decor::Tabs { x: 26, y: 50, labels: &[TAB_LABELS[4]] }, Decor::Frame([16, 71, 429, 488])] },
];

static EDIT_CONTROLS: [Control; 21] = {
    let mut controls = CONTROLS_BASE;
    controls[1] = c(INSERT, Kind::DefaultButton, [457, 42, 80, 28], "고치기(&D)");
    controls
};

static PATH_EDIT_CONTROLS: [Control; 21] = {
    let mut controls = EDIT_CONTROLS;
    controls[0] = c(EDITABLE, Kind::Check, [33, 221, 200, 18], "양식 모드에서 편집 가능");
    controls
};

static CONTROLS: [Control; 21] = CONTROLS_BASE;

const CONTROLS_BASE: [Control; 21] = [
    c(EDITABLE, Kind::Check, [33, 524, 200, 18], "양식 모드에서 편집 가능"),
    c(INSERT, Kind::DefaultButton, [457, 42, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [457, 76, 80, 28], "취소"),
    c(2604, Kind::Label, [33, 88, 120, 24], "입력할 내용의 안내문"),
    c(GUIDE, Kind::Field, [33, 118, 395, 24], ""),
    c(2605, Kind::Label, [33, 148, 80, 24], "메모 내용"),
    c(MEMO, Kind::Field, [33, 178, 395, 280], ""),
    c(2606, Kind::Label, [33, 464, 80, 24], "필드 이름"),
    c(NAME, Kind::Field, [33, 494, 395, 24], ""),
    c(2610, Kind::Label, [33, 88, 100, 24], "개인 정보 목록"),
    c(USER_LIST, Kind::List, [30, 115, 401, 406], ""),
    c(2620, Kind::Label, [33, 88, 100, 24], "문서 요약 목록"),
    c(SUMMARY_LIST, Kind::List, [30, 115, 401, 406], ""),
    c(2630, Kind::Label, [33, 88, 50, 24], "국가 선택"),
    c(NATION, Kind::Combo, [86, 88, 342, 24], ""),
    c(2632, Kind::Label, [33, 118, 100, 24], "날짜 형식 목록"),
    c(DATE_LIST, Kind::List, [30, 145, 401, 376], ""),
    c(FILE_ONLY, Kind::Radio, [45, 110, 120, 18], "파일 이름만"),
    off(FILE_NAME, Kind::Field, [65, 131, 348, 24], ""),
    c(WITH_PATH, Kind::Radio, [45, 164, 120, 18], "경로 포함"),
    off(FULL_PATH, Kind::Field, [65, 185, 348, 24], ""),
];

/// 사용자 정보: each entry and the command Hangul 2024 writes for it.
pub(crate) const USER_INFO: [(&str, &str); 12] = [
    ("사용자 이름", "$UserName"), ("회사 이름", "$Company"), ("부서 이름", "$Department"), ("직책 이름", "$Position"),
    ("전화번호(회사)", "$OfficeTelephone"), ("팩스 번호", "$Fax"), ("전화번호(집)", "$HomeTelephone"),
    ("핸드폰 번호", "$Mobilephone"), ("전자 우편1", "$Email1"), ("전자 우편2", "$Email2"), ("홈페이지", "$Homepage"),
    ("기타", "$Etc"),
];

/// 문서 요약: each entry and the command Hangul 2024 writes for it.
pub(crate) const SUMMARY: [(&str, &str); 6] = [
    ("제목", "$title"), ("주제", "$subject"), ("지은이", "$author"), ("날짜", "$date"), ("키워드", "$keyword"),
    ("기타", "$etc"),
];

/// 작성한 날짜's formats, in Hangul 2024's order: (command, 날짜 형식) as Hangul writes them.
pub(crate) const DATE_FORMATS: [(&str, &str); 15] = [
    (r"\:1년 2월 3일;0;", "YYYY년 M월 D일"),
    (r"\:1년 2월 3일 (6);0;", "YYYY년 M월 D일 (E)"),
    (r"\:!년 2월 3일;0;", "YY년 M월 D일"),
    (r"\:1. 2. 3.;0;", "YYYY. M. D."),
    (r"\:!/02/03;0;", "YY/MM/DD"),
    (r"\:!-2-3 7 4\:05;0;", "YY-M-D a h:mm"),
    (r"\:!-2-3 4\:05 +;0;", "YY-M-D h:mm A"),
    (r"\:1年 2月 3日;0;", "YYYY年 M月 D日"),
    (r"\:1年 2月 3日 (~9);0;", "YYYY年 M月 D日 (g)"),
    (r"\:1年 2月 3日 (~6);0;", "YYYY年 M月 D日 (G)"),
    (r"\:!年 2月 3日;0;", "YY年 M月 D日"),
    (r"D\:;0;", "N"),
    (r"d\:;0;", "n"),
    (r"T\:;0;", "T"),
    (r"t\:;0;", "t"),
];

/// The day and time a date format shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub(crate) year: u16,
    pub(crate) month: u16,
    pub(crate) day: u16,
    /// 0 is Sunday.
    pub(crate) weekday: u16,
    pub(crate) hour: u16,
    pub(crate) minute: u16,
}

impl From<SYSTEMTIME> for Moment {
    fn from(time: SYSTEMTIME) -> Self {
        Self { year: time.wYear, month: time.wMonth, day: time.wDay, weekday: time.wDayOfWeek % 7, hour: time.wHour, minute: time.wMinute }
    }
}

/// `moment` in date format `index` of [`DATE_FORMATS`], as Hangul shows it.
pub(crate) fn format_date(index: usize, moment: Moment) -> String {
    let Moment { year, month, day, weekday, hour, minute } = moment;
    let short = year % 100;
    let weekday = usize::from(weekday);
    let korean = ["일", "월", "화", "수", "목", "금", "토"][weekday];
    let chinese = ["日", "一", "二", "三", "四", "五", "六"][weekday];
    let japanese = ["日", "月", "火", "水", "木", "金", "土"][weekday];
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    let morning = hour < 12;
    match index {
        0 => format!("{year}년 {month}월 {day}일"),
        1 => format!("{year}년 {month}월 {day}일 ({korean})"),
        2 => format!("{short:02}년 {month}월 {day}일"),
        3 => format!("{year}. {month}. {day}."),
        4 => format!("{short:02}/{month:02}/{day:02}"),
        5 => format!("{short:02}-{month}-{day} {} {twelve}:{minute:02}", if morning { "오전" } else { "오후" }),
        6 => format!("{short:02}-{month}-{day} {twelve}:{minute:02} {}", if morning { "A.M." } else { "P.M." }),
        7 => format!("{year}年 {month}月 {day}日"),
        8 => format!("{year}年 {month}月 {day}日 ({chinese})"),
        9 => format!("{year}年 {month}月 {day}日 ({japanese})"),
        10 => format!("{short:02}年 {month}月 {day}日"),
        11 => format!("{year}년 {month}월 {day}일 {korean}요일"),
        12 => format!("{year:04}-{month:02}-{day:02}"),
        13 => format!("{hour}:{minute:02}"),
        _ => format!("{} {twelve}:{minute:02}", if morning { "오전" } else { "오후" }),
    }
}

/// The file the 파일 이름/경로 tab names: its name alone and with its folder.
#[derive(Clone, Debug, Default)]
pub(crate) struct FileNames {
    pub(crate) name: String,
    pub(crate) path: String,
}

/// What the dialog's tabs and fields held when 넣기 was pressed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Entries {
    pub(crate) tab: usize,
    pub(crate) guide: String,
    pub(crate) memo: String,
    pub(crate) name: String,
    pub(crate) user: Option<usize>,
    pub(crate) summary: Option<usize>,
    pub(crate) date: Option<usize>,
    /// 파일 이름/경로's 경로 포함 rather than 파일 이름만.
    pub(crate) with_path: bool,
}

/// 파일 이름/경로's commands as Hangul 2024 writes them (Command and Format alike): `$F` for
/// 파일 이름만 and `$P$F` for 경로 포함, which shows the whole path.
pub(crate) const FILE_NAME_ONLY: &str = "$F";
pub(crate) const FILE_WITH_PATH: &str = "$P$F";

/// The field 넣기 puts in for `entries`, or None when the tab has nothing chosen.
pub(crate) fn chosen_field(entries: &Entries, moment: Moment, files: &FileNames) -> Option<FieldInputSpec> {
    Some(match entries.tab {
        0 => FieldInputSpec::ClickHere {
            guide: entries.guide.trim().to_owned(), memo: entries.memo.clone(), name: entries.name.trim().to_owned(),
        },
        1 => FieldInputSpec::UserInfo { command: USER_INFO.get(entries.user?)?.1.to_owned(), shown: String::new() },
        2 => FieldInputSpec::Summary { command: SUMMARY.get(entries.summary?)?.1.to_owned(), shown: String::new() },
        3 => {
            let index = entries.date?;
            let (command, format) = DATE_FORMATS.get(index)?;
            FieldInputSpec::DocDate { command: (*command).to_owned(), format: (*format).to_owned(), shown: format_date(index, moment) }
        }
        _ if entries.with_path => FieldInputSpec::Path { command: FILE_WITH_PATH.to_owned(), shown: files.path.clone() },
        _ => FieldInputSpec::Path { command: FILE_NAME_ONLY.to_owned(), shown: files.name.clone() },
    })
}

/// The guide a new 누름틀 shows, as in Hangul 2024.
pub(crate) const DEFAULT_GUIDE: &str = "이곳을 마우스로 누르고 내용을 입력하세요.";

/// What 고치기 opens 필드 입력 with: the field's tab alone, holding its values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Edit {
    pub(crate) tab: usize,
    pub(crate) guide: String,
    pub(crate) memo: String,
    pub(crate) name: String,
    /// The chosen entry of the tab's list.
    pub(crate) row: Option<usize>,
    pub(crate) with_path: bool,
    pub(crate) editable: bool,
}

impl Edit {
    /// The tab and entry Hangul 2024 shows for `field` (12-14: the entry its command names, or the
    /// first when none does). None for a 날짜/시간 코드, which opens the 날짜/시간 window.
    pub(crate) fn for_field(field: &FieldInputSpec, editable: bool) -> Option<Self> {
        fn row<'a>(mut commands: impl Iterator<Item = &'a str>, command: &str) -> Option<usize> {
            Some(commands.position(|known| known == command).unwrap_or(0))
        }
        Some(match field {
            FieldInputSpec::ClickHere { guide, memo, name } => {
                Self { tab: 0, guide: guide.clone(), memo: memo.clone(), name: name.clone(), editable, ..Self::default() }
            }
            FieldInputSpec::UserInfo { command, .. } => {
                Self { tab: 1, row: row(USER_INFO.iter().map(|entry| entry.1), command.as_str()), editable, ..Self::default() }
            }
            FieldInputSpec::Summary { command, .. } => {
                Self { tab: 2, row: row(SUMMARY.iter().map(|entry| entry.1), command.as_str()), editable, ..Self::default() }
            }
            FieldInputSpec::DocDate { command, .. } => {
                Self { tab: 3, row: row(DATE_FORMATS.iter().map(|entry| entry.0), command.as_str()), editable, ..Self::default() }
            }
            FieldInputSpec::Path { command, .. } => Self { tab: 4, with_path: command == FILE_WITH_PATH, editable, ..Self::default() },
            FieldInputSpec::Date { .. } => return None,
        })
    }

    /// Hangul 2024's title: 파일 이름/경로 opens as 파일 이름 넣기.
    fn title(&self) -> &'static str {
        if self.tab == 4 { "파일 이름 넣기" } else { "필드 입력 고치기" }
    }
}

struct State {
    moment: Moment,
    files: FileNames,
    tab: Cell<usize>,
    /// 고치기: the field's tab and values.
    edit: Option<Edit>,
    result: RefCell<Option<(FieldInputSpec, bool)>>,
}

/// Shows 필드 입력; returns the field to put in and whether it is 양식 모드에서 편집 가능.
pub(crate) fn choose_field(owner: HWND, now: SYSTEMTIME, files: FileNames) -> Option<(FieldInputSpec, bool)> {
    show_for(owner, State { moment: now.into(), files, tab: Cell::new(0), edit: None, result: RefCell::new(None) })
}

/// Shows 필드 입력 고치기 for a 누름틀 with its 안내문, 메모 내용, 필드 이름 and 양식 모드에서 편집 가능;
/// returns the 누름틀 as changed and whether it is editable in 양식 모드.
pub(crate) fn edit_click_here(owner: HWND, guide: &str, memo: &str, name: &str, editable: bool) -> Option<(FieldInputSpec, bool)> {
    let moment = Moment { year: 2000, month: 1, day: 1, weekday: 6, hour: 0, minute: 0 };
    let field = FieldInputSpec::ClickHere { guide: guide.to_owned(), memo: memo.to_owned(), name: name.to_owned() };
    show_for(owner, State { moment, files: FileNames::default(), tab: Cell::new(0), edit: Edit::for_field(&field, editable), result: RefCell::new(None) })
}

/// 고치기 on a 사용자 정보, 문서 요약, 작성한 날짜 or 파일 이름/경로 field: 필드 입력 고치기 (파일 이름
/// 넣기 for a file name) with that tab alone and its entry chosen. Returns the field as changed,
/// its text shown for `now` and `files` as 넣기 would, and 양식 모드에서 편집 가능.
pub(crate) fn edit_field(owner: HWND, field: &FieldInputSpec, editable: bool, now: SYSTEMTIME, files: FileNames) -> Option<(FieldInputSpec, bool)> {
    let edit = Edit::for_field(field, editable)?;
    let tab = edit.tab;
    show_for(owner, State { moment: now.into(), files, tab: Cell::new(tab), edit: Some(edit), result: RefCell::new(None) })
}

/// 환경 설정's 사용자 정보 field (`phrases::USER_INFO`) each 사용자 정보 entry shows, in `USER_INFO`'s
/// order: the list has 부서 이름 before 직책 이름, 환경 설정 the other way round.
const USER_INFO_FIELDS: [u16; 12] = [3202, 3204, 3208, 3206, 3210, 3212, 3214, 3216, 3218, 3220, 3222, 3224];

/// 문서 정보 › 문서 요약's value (제목, 주제, 지은이, 키워드, 설명, 날짜) each 문서 요약 command shows.
const SUMMARY_VALUES: [(&str, usize); 6] =
    [("$title", 0), ("$subject", 1), ("$author", 2), ("$keyword", 3), ("$etc", 4), ("$date", 5)];

/// One line of at most 1024 characters, as a field's text must be: a line break or tab becomes
/// a space.
fn one_line(value: &str) -> String {
    value.trim().chars().map(|unit| if unit.is_control() { ' ' } else { unit }).take(1024).collect()
}

/// `field` showing its item's value, as Hangul 2024 puts it in (12-15): a new 문서 요약 field
/// showed the document's 제목, 주제, 지은이, 날짜, 키워드 or 기타 at once, and a 사용자 정보 field
/// 환경 설정's 사용자 정보 (nothing while that is empty). `user` reads a typed 사용자 정보 value by
/// its 환경 설정 id; `summary` is the document's 문서 요약.
pub(crate) fn with_item_value(field: FieldInputSpec, user: impl Fn(u16) -> String, summary: Option<&[String; 6]>) -> FieldInputSpec {
    match field {
        FieldInputSpec::UserInfo { command, .. } => {
            let id = USER_INFO.iter().position(|entry| entry.1 == command).map(|row| USER_INFO_FIELDS[row]);
            let shown = id.map(|id| one_line(&user(id))).unwrap_or_default();
            FieldInputSpec::UserInfo { command, shown }
        }
        FieldInputSpec::Summary { command, .. } => {
            let value = SUMMARY_VALUES.iter().find(|entry| entry.0 == command).and_then(|entry| summary.map(|values| &values[entry.1]));
            let shown = value.map(|value| one_line(value)).unwrap_or_default();
            FieldInputSpec::Summary { command, shown }
        }
        other => other,
    }
}

/// Each 사용자 정보 command and the text its field shows for 환경 설정's 사용자 정보 (`user` reads a
/// typed value by its 환경 설정 id), on one line as 넣기 puts it in.
pub(crate) fn user_info_values(user: impl Fn(u16) -> String) -> Vec<(String, String)> {
    USER_INFO.iter().zip(USER_INFO_FIELDS).map(|(entry, id)| (entry.1.to_owned(), one_line(&user(id)))).collect()
}

/// The field 고치기 writes: `chosen`, but with `old`'s text when the command stayed (Jueony has
/// no file's 작성한 날짜 to show anew). A 사용자 정보 or 문서 요약 field changed to another item
/// comes here already showing that item's value (`with_item_value`), as in Hangul 2024 (12-15:
/// 지은이 changed to 주제 showed the document's 주제).
pub(crate) fn keep_shown(old: &FieldInputSpec, chosen: FieldInputSpec) -> FieldInputSpec {
    use FieldInputSpec as F;
    match (old, chosen) {
        (F::UserInfo { command: was, shown }, F::UserInfo { command, .. }) if *was == command => F::UserInfo { command, shown: shown.clone() },
        (F::Summary { command: was, shown }, F::Summary { command, .. }) if *was == command => F::Summary { command, shown: shown.clone() },
        (F::DocDate { command: was, format: old_format, shown }, F::DocDate { command, .. }) if *was == command => {
            F::DocDate { command, format: old_format.clone(), shown: shown.clone() }
        }
        (F::Path { command: was, shown }, F::Path { command, .. }) if *was == command => F::Path { command, shown: shown.clone() },
        (_, chosen) => chosen,
    }
}

fn show_for(owner: HWND, state: State) -> Option<(FieldInputSpec, bool)> {
    let template = match &state.edit {
        Some(edit) => hd::template(edit.title(), &EDIT_LAYOUTS[edit.tab]),
        None => hd::template("필드 입력", &LAYOUT),
    };
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.result.into_inner()
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn text(window: HWND, id: u16) -> String {
    let Ok(control) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn fill_list(window: HWND, id: u16, entries: impl IntoIterator<Item = String>) {
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(id)) }) else { return };
    for entry in entries {
        let wide: Vec<u16> = entry.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) };
}

fn list_selection(window: HWND, id: u16) -> Option<usize> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()
}

fn show_tab(window: HWND, tab: usize) {
    for (index, ids) in TABS.into_iter().enumerate() {
        for id in ids {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { ShowWindow(control, if index == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
}

fn entries(window: HWND, tab: usize) -> Entries {
    Entries {
        tab,
        guide: text(window, GUIDE),
        memo: text(window, MEMO),
        name: text(window, NAME),
        user: list_selection(window, USER_LIST),
        summary: list_selection(window, SUMMARY_LIST),
        date: list_selection(window, DATE_LIST),
        with_path: unsafe { IsDlgButtonChecked(window, i32::from(WITH_PATH)) } == 1,
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        let editing = state(window).and_then(|state| state.edit.as_ref());
        hd::place(window, owner, editing.map_or(&LAYOUT, |edit| &EDIT_LAYOUTS[edit.tab]));
        match editing {
            Some(edit) => {
                set_text(window, GUIDE, &edit.guide);
                set_text(window, MEMO, &edit.memo);
                set_text(window, NAME, &edit.name);
                let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(window, i32::from(EDITABLE), windows::Win32::UI::Controls::DLG_BUTTON_CHECK_STATE(u32::from(edit.editable))) };
            }
            None => set_text(window, GUIDE, DEFAULT_GUIDE),
        }
        fill_list(window, USER_LIST, USER_INFO.iter().map(|(label, _)| (*label).to_owned()));
        fill_list(window, SUMMARY_LIST, SUMMARY.iter().map(|(label, _)| (*label).to_owned()));
        hd::fill_combo(window, NATION, &["대한민국"], 0);
        if let Some(state) = state(window) {
            fill_list(window, DATE_LIST, (0..DATE_FORMATS.len()).map(|index| format_date(index, state.moment)));
            set_text(window, FILE_NAME, &state.files.name);
            set_text(window, FULL_PATH, &state.files.path);
        }
        let with_path = editing.is_some_and(|edit| edit.with_path);
        let _ = unsafe { CheckRadioButton(window, i32::from(FILE_ONLY), i32::from(WITH_PATH), i32::from(if with_path { WITH_PATH } else { FILE_ONLY })) };
        let tab = editing.map_or(0, |edit| edit.tab);
        let list = [None, Some(USER_LIST), Some(SUMMARY_LIST), Some(DATE_LIST), None][tab];
        if let (Some(list), Some(row)) = (list, editing.and_then(|edit| edit.row)) {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(list)) } {
                unsafe { SendMessageW(control, LB_SETCURSEL, Some(WPARAM(row)), None) };
            }
        }
        show_tab(window, tab);
        let first = list.unwrap_or(if tab == 4 { if with_path { WITH_PATH } else { FILE_ONLY } } else { GUIDE });
        if let Ok(field) = unsafe { GetDlgItem(Some(window), i32::from(first)) } {
            let _ = unsafe { SetFocus(Some(field)) };
        }
        return 0;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            // 고치기 shows one tab: the field keeps its kind.
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get() && state.edit.is_none()) {
                state.tab.set(tab);
                hd::set_active_tab(window, tab);
                show_tab(window, tab);
            }
            1
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            (id @ (FILE_ONLY | WITH_PATH), 0) => {
                let _ = unsafe { CheckRadioButton(window, i32::from(FILE_ONLY), i32::from(WITH_PATH), i32::from(id)) };
                1
            }
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
                1
            }
            // 넣기, or a double click on a list entry.
            (INSERT, 0) | (USER_LIST | SUMMARY_LIST | DATE_LIST, 2) => {
                let editable = unsafe { IsDlgButtonChecked(window, i32::from(EDITABLE)) } == 1;
                if let Some(field) = chosen_field(&entries(window, state.tab.get()), state.moment, &state.files) {
                    *state.result.borrow_mut() = Some((field, editable));
                    let _ = unsafe { EndDialog(window, INSERT as isize) };
                }
                1
            }
            _ => 0,
        },
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Saturday 12 December 2026, 15:24, as Hangul 2024 showed each format.
    const SATURDAY: Moment = Moment { year: 2026, month: 12, day: 12, weekday: 6, hour: 15, minute: 24 };

    #[test]
    fn every_date_format_shows_what_hangul_shows() {
        let shown: Vec<String> = (0..DATE_FORMATS.len()).map(|index| format_date(index, SATURDAY)).collect();
        assert_eq!(shown, [
            "2026년 12월 12일", "2026년 12월 12일 (토)", "26년 12월 12일", "2026. 12. 12.", "26/12/12",
            "26-12-12 오후 3:24", "26-12-12 3:24 P.M.", "2026年 12月 12日", "2026年 12月 12日 (六)",
            "2026年 12月 12日 (土)", "26年 12月 12日", "2026년 12월 12일 토요일", "2026-12-12", "15:24", "오후 3:24",
        ]);
        let morning = Moment { year: 2007, month: 3, day: 4, weekday: 0, hour: 0, minute: 5 };
        assert_eq!(format_date(4, morning), "07/03/04");
        assert_eq!(format_date(5, morning), "07-3-4 오전 12:05");
        assert_eq!(format_date(6, morning), "07-3-4 12:05 A.M.");
        assert_eq!(format_date(11, morning), "2007년 3월 4일 일요일");
    }

    #[test]
    fn each_tab_chooses_its_field_with_hangul_s_command() {
        let files = FileNames { name: "보고서.hwpx".into(), path: r"C:\문서\보고서.hwpx".into() };
        let base = Entries { guide: " 이름 ".into(), memo: "메모".into(), name: " 성명 ".into(), user: Some(1), summary: Some(2), date: Some(12), ..Entries::default() };
        let pick = |tab: usize| chosen_field(&Entries { tab, ..base.clone() }, SATURDAY, &files);
        assert_eq!(pick(0), Some(FieldInputSpec::ClickHere { guide: "이름".into(), memo: "메모".into(), name: "성명".into() }));
        assert_eq!(pick(1), Some(FieldInputSpec::UserInfo { command: "$Company".into(), shown: String::new() }));
        assert_eq!(pick(2), Some(FieldInputSpec::Summary { command: "$author".into(), shown: String::new() }));
        assert_eq!(pick(3), Some(FieldInputSpec::DocDate {
            command: r"d\:;0;".into(), format: "n".into(), shown: "2026-12-12".into(),
        }));
        assert_eq!(pick(4), Some(FieldInputSpec::Path { command: "$F".into(), shown: "보고서.hwpx".into() }));
        // 경로 포함: Hangul 2024 wrote Command and Format `$P$F` and showed the whole path.
        assert_eq!(chosen_field(&Entries { tab: 4, with_path: true, ..base.clone() }, SATURDAY, &files), Some(FieldInputSpec::Path {
            command: "$P$F".into(), shown: r"C:\문서\보고서.hwpx".into(),
        }));
        assert_eq!(chosen_field(&Entries { tab: 3, date: None, ..base.clone() }, SATURDAY, &files), None);
    }

    /// 필드 입력 고치기: the same controls, 고치기 for 넣기, and the 누름틀 tab alone.
    #[test]
    fn the_edit_layout_is_the_click_here_tab_with_a_modify_button() {
        let ids = |controls: &[Control]| controls.iter().map(|control| control.id).collect::<Vec<u16>>();
        assert_eq!(ids(&EDIT_CONTROLS), ids(&CONTROLS));
        let button = EDIT_CONTROLS.iter().find(|control| control.id == INSERT).unwrap();
        assert_eq!((button.text, button.rect), ("고치기(&D)", [457, 42, 80, 28]));
        assert!(matches!(EDIT_LAYOUTS[0].decor[0], Decor::Tabs { labels: ["누름틀"], .. }));
        let entries = Entries { tab: 0, guide: "새 안내 ".into(), memo: "메모".into(), name: "이름2".into(), ..Entries::default() };
        assert_eq!(chosen_field(&entries, SATURDAY, &FileNames::default()),
            Some(FieldInputSpec::ClickHere { guide: "새 안내".into(), memo: "메모".into(), name: "이름2".into() }));
    }

    /// Hangul 2024 (12-14): 고치기 on each field opens its tab alone with the entry its command
    /// names; 파일 이름/경로 opens as 파일 이름 넣기 with 양식 모드 under the 형식 radios.
    #[test]
    fn modify_opens_the_field_s_own_tab_with_its_entry() {
        let user = FieldInputSpec::UserInfo { command: "$Company".into(), shown: String::new() };
        let edit = Edit::for_field(&user, true).unwrap();
        assert_eq!((edit.tab, edit.row, edit.editable, edit.title()), (1, Some(1), true, "필드 입력 고치기"));
        let summary = FieldInputSpec::Summary { command: "$author".into(), shown: "jjome".into() };
        assert_eq!(Edit::for_field(&summary, false).map(|edit| (edit.tab, edit.row)), Some((2, Some(2))));
        // Hangul's own field from 필드 입력 with no command chose the first entry.
        let empty = FieldInputSpec::Summary { command: String::new(), shown: String::new() };
        assert_eq!(Edit::for_field(&empty, false).and_then(|edit| edit.row), Some(0));
        let made = FieldInputSpec::DocDate { command: DATE_FORMATS[3].0.into(), format: DATE_FORMATS[3].1.into(), shown: String::new() };
        assert_eq!(Edit::for_field(&made, true).map(|edit| (edit.tab, edit.row)), Some((3, Some(3))));
        let path = FieldInputSpec::Path { command: "$P$F".into(), shown: String::new() };
        let edit = Edit::for_field(&path, true).unwrap();
        assert_eq!((edit.tab, edit.with_path, edit.title()), (4, true, "파일 이름 넣기"));
        let code = FieldInputSpec::Date { command: ":1년 2월 3일".into(), format: String::new(), shown: String::new() };
        assert_eq!(Edit::for_field(&code, false), None, "a date code opens the 날짜/시간 window");
        for (tab, layout) in EDIT_LAYOUTS.iter().enumerate() {
            assert!(matches!(layout.decor[0], Decor::Tabs { labels: [label], .. } if *label == TAB_LABELS[tab]));
            let button = layout.controls.iter().find(|control| control.id == INSERT).unwrap();
            assert_eq!(button.text, "고치기(&D)");
            let editable = layout.controls.iter().find(|control| control.id == EDITABLE).unwrap();
            assert_eq!(editable.rect[1], if tab == 4 { 221 } else { 524 });
        }
        // 고치기 gives the field back as 넣기 would put it in, keeping the shown text when the
        // command stays.
        let entries = Entries { tab: 2, summary: Some(1), ..Entries::default() };
        let changed = chosen_field(&entries, SATURDAY, &FileNames::default()).unwrap();
        assert_eq!(keep_shown(&summary, changed.clone()), FieldInputSpec::Summary { command: "$subject".into(), shown: String::new() });
        // Hangul 2024 (12-15): the changed field shows the new item's value.
        let values = ["제목값", "주제값", "지은이값", "키워드값", "기타값", "날짜값"].map(str::to_owned);
        let filled = with_item_value(changed, |_| String::new(), Some(&values));
        assert_eq!(keep_shown(&summary, filled), FieldInputSpec::Summary { command: "$subject".into(), shown: "주제값".into() });
        let same = chosen_field(&Entries { tab: 2, summary: Some(2), ..Entries::default() }, SATURDAY, &FileNames::default()).unwrap();
        assert_eq!(keep_shown(&summary, same), summary);
        let dated = FieldInputSpec::DocDate { command: DATE_FORMATS[0].0.into(), format: DATE_FORMATS[0].1.into(), shown: "2020년 1월 2일".into() };
        let today = chosen_field(&Entries { tab: 3, date: Some(0), ..Entries::default() }, SATURDAY, &FileNames::default()).unwrap();
        assert_eq!(keep_shown(&dated, today), dated);
    }

    /// Hangul 2024 (12-15): a new 문서 요약 field shows the document's value for its item and a
    /// 사용자 정보 field 환경 설정's value.
    #[test]
    fn a_new_field_shows_its_item_s_value() {
        let values = ["제목값", "주제값", "지은이값", "키워드값", "첫 줄\n둘째\t줄", "날짜값"].map(str::to_owned);
        let summary = |command: &str| match with_item_value(FieldInputSpec::Summary { command: command.into(), shown: String::new() }, |_| String::new(), Some(&values)) {
            FieldInputSpec::Summary { shown, .. } => shown,
            other => panic!("{other:?}"),
        };
        assert_eq!(SUMMARY.map(|entry| summary(entry.1)), ["제목값", "주제값", "지은이값", "날짜값", "키워드값", "첫 줄 둘째 줄"].map(str::to_owned));
        assert_eq!(with_item_value(FieldInputSpec::Summary { command: "$title".into(), shown: "옛".into() }, |_| String::new(), None),
            FieldInputSpec::Summary { command: "$title".into(), shown: String::new() });
        // 환경 설정 keeps 직책 이름 (3206) before 부서 이름 (3208); the list has them the other way.
        let user = |command: &str| match with_item_value(FieldInputSpec::UserInfo { command: command.into(), shown: String::new() }, |id| format!(" 값{id} "), None) {
            FieldInputSpec::UserInfo { shown, .. } => shown,
            other => panic!("{other:?}"),
        };
        let mut ids = USER_INFO_FIELDS;
        ids.sort_unstable();
        assert_eq!(ids, crate::phrases::USER_INFO, "every 환경 설정 field once");
        assert_eq!((user("$UserName"), user("$Department"), user("$Position"), user("$Etc"), user("$Unknown")),
            ("값3202".to_owned(), "값3208".to_owned(), "값3206".to_owned(), "값3224".to_owned(), String::new()));
        // 환경 설정 changed later: every 사용자 정보 command with its value, empty ones too.
        let all = user_info_values(|id| if id == 3202 { " 시험\n사용자 ".to_owned() } else { String::new() });
        assert_eq!(all.len(), 12);
        assert_eq!(all[0], ("$UserName".to_owned(), "시험 사용자".to_owned()));
        assert_eq!(all[2], ("$Department".to_owned(), String::new()));
        // The other kinds stay as they are.
        let path = FieldInputSpec::Path { command: "$F".into(), shown: "a.hwp".into() };
        assert_eq!(with_item_value(path.clone(), |_| "x".into(), Some(&values)), path);
    }

    #[test]
    fn the_layout_lists_hangul_s_tabs_and_every_control_once() {
        assert_eq!(TAB_LABELS, ["누름틀", "사용자 정보", "문서 요약", "작성한 날짜", "파일 이름/경로"]);
        let mut ids: Vec<u16> = CONTROLS.iter().map(|control| control.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), CONTROLS.len());
        assert!(CONTROLS.iter().any(|control| control.id == EDITABLE));
        // Every tab's controls are in its ID range, so switching tabs shows exactly them.
        for control in CONTROLS.iter().filter(|control| ![INSERT, CANCEL, EDITABLE].contains(&control.id)) {
            assert!(TABS.iter().any(|range| range.contains(&control.id)), "{}", control.text);
        }
    }
}
