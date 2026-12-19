//! 저장 설정: the choices every save follows, the same values as 환경 설정's 파일 tab.

use std::cell::RefCell;

use jueony_editor_native::view_preferences::AutoRecoverySchedule;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};

use crate::form_dialog::{self as form, Form, Reply};
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};
use crate::phrases;

const SET: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const BACKUP_FOLDER_PICK: u16 = 4221;
const COMPANION_FOLDER_PICK: u16 = 4222;
const ALWAYS: u16 = 4223;
const MINUTES: u16 = 4224;
const IDLE: u16 = 4225;
const SECONDS: u16 = 4226;
const TITLE: &str = "저장 설정";
/// The ticks shared with 환경 설정, under its own IDs.
const TICKS: [u16; 9] = [
    phrases::BACKUP, phrases::PREVIEW_IMAGE, phrases::COMPRESS, phrases::REMOVE_PERSONAL, phrases::NEW_SAVE_PASSWORD,
    phrases::TEMP_SAVE_NOTICE, phrases::FINAL_COPY, phrases::HTML_TYPE, phrases::SIM_SAVE,
];

static LAYOUT: Layout = Layout { width: 524, height: 440, controls: &CONTROLS, decor: &[Decor::Frame([12, 12, 406, 416])] };

static CONTROLS: [Control; 31] = [
    c(SET, Kind::DefaultButton, [432, 12, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [432, 46, 80, 28], "취소"),
    c(4200, Kind::Section, [26, 24, 380, 16], "저장"),
    c(phrases::BACKUP, Kind::Check, [36, 46, 110, 20], "백업 파일 만듦"),
    c(4201, Kind::Label, [150, 46, 56, 20], "저장 경로"),
    field(phrases::BACKUP_FOLDER, [212, 47, 154, 18], ""),
    c(BACKUP_FOLDER_PICK, Kind::Button, [376, 44, 28, 24], "..."),
    c(phrases::PREVIEW_IMAGE, Kind::Check, [36, 72, 170, 20], "미리 보기 이미지 저장"),
    c(phrases::COMPRESS, Kind::Check, [212, 72, 190, 20], "한글 문서(*.hwp) 압축 저장"),
    c(phrases::REMOVE_PERSONAL, Kind::Check, [36, 96, 370, 20], "저장할 때 개인 정보(지은이·마지막 저장한 사람) 지우기"),
    c(phrases::NEW_SAVE_PASSWORD, Kind::Check, [36, 120, 370, 20], "새 문서를 저장할 때 문서 암호 설정"),
    c(phrases::TEMP_SAVE_NOTICE, Kind::Check, [36, 144, 370, 20], "임시 폴더에 저장할 때 안내문 띄우기"),
    c(phrases::FINAL_COPY, Kind::Check, [36, 168, 370, 20], "변경 내용 저장 시 최종본 함께 저장"),
    c(4202, Kind::Section, [26, 202, 380, 16], "파일 형식"),
    c(4203, Kind::Label, [36, 225, 130, 22], "다음 형식으로 파일 저장"),
    c(phrases::SAVE_FORMAT, Kind::Combo, [186, 224, 218, 23], ""),
    c(phrases::HTML_TYPE, Kind::Check, [36, 252, 370, 20], "저장 파일 형식에 인터넷 문서(*.htm) 추가"),
    c(phrases::SIM_SAVE, Kind::Check, [36, 278, 80, 20], "동시 저장"),
    c(phrases::SIM_SAVE_FORMAT, Kind::Combo, [120, 276, 160, 23], ""),
    c(phrases::SIM_SAVE_PLACE, Kind::Combo, [286, 276, 118, 23], ""),
    c(4204, Kind::Label, [56, 305, 60, 22], "저장 경로"),
    field(phrases::SIM_SAVE_FOLDER, [124, 308, 242, 18], ""),
    c(COMPANION_FOLDER_PICK, Kind::Button, [376, 305, 28, 24], "..."),
    c(4205, Kind::Section, [26, 342, 380, 16], "복구용 임시 파일 자동 저장"),
    c(ALWAYS, Kind::Check, [36, 366, 120, 20], "무조건 자동 저장"),
    field(MINUTES, [160, 367, 40, 18], ""),
    c(4206, Kind::Label, [208, 366, 20, 20], "분"),
    c(IDLE, Kind::Check, [240, 366, 110, 20], "쉴 때 자동 저장"),
    field(SECONDS, [352, 367, 34, 18], ""),
    c(4207, Kind::Label, [392, 366, 16, 20], "초"),
    c(4208, Kind::Label, [36, 394, 370, 20], "이 값은 환경 설정의 파일 탭과 같습니다."),
];

fn enable_dependants(window: HWND) {
    form::enable(window, phrases::BACKUP_FOLDER, form::ticked(window, phrases::BACKUP));
    form::enable(window, MINUTES, form::ticked(window, ALWAYS));
    form::enable(window, SECONDS, form::ticked(window, IDLE));
    let companion = form::ticked(window, phrases::SIM_SAVE);
    for id in [phrases::SIM_SAVE_FORMAT, phrases::SIM_SAVE_PLACE, phrases::SIM_SAVE_FOLDER] {
        form::enable(window, id, companion);
    }
}

/// Shows 저장 설정 over the window's `schedule`. `None` when cancelled, else the schedule chosen.
pub(crate) fn show(owner: HWND, schedule: AutoRecoverySchedule) -> Option<AutoRecoverySchedule> {
    let chosen = RefCell::new(None);
    form::run(owner, &Form {
        title: TITLE,
        layout: &LAYOUT,
        tabs: &[],
        start: &|window| {
            for id in TICKS.into_iter() {
                form::tick(window, id, phrases::preference(id));
            }
            for id in [phrases::BACKUP_FOLDER, phrases::SIM_SAVE_FOLDER] {
                form::set_text(window, id, &phrases::preference_text(id));
            }
            for (id, names) in [
                (phrases::SAVE_FORMAT, &phrases::SAVE_FORMATS[..]), (phrases::SIM_SAVE_FORMAT, &phrases::SIM_SAVE_FORMATS[..]),
                (phrases::SIM_SAVE_PLACE, &phrases::SIM_SAVE_PLACES[..]),
            ] {
                let index = phrases::preference_text(id).trim().parse::<usize>().ok().filter(|index| *index < names.len()).unwrap_or(0);
                hd::fill_combo(window, id, names, index);
            }
            form::tick(window, ALWAYS, schedule.enabled() && schedule.periodic_minutes().is_some());
            form::tick(window, IDLE, schedule.enabled() && schedule.idle_seconds().is_some());
            form::set_text(window, MINUTES, &schedule.periodic_minutes().unwrap_or(10).to_string());
            form::set_text(window, SECONDS, &schedule.idle_seconds().unwrap_or(AutoRecoverySchedule::NATIVE_IDLE_SECONDS).to_string());
            enable_dependants(window);
        },
        command: &|window, id, code| match (id, code) {
            (phrases::BACKUP | phrases::SIM_SAVE | ALWAYS | IDLE, 0) => {
                enable_dependants(window);
                Reply::Done
            }
            (BACKUP_FOLDER_PICK | COMPANION_FOLDER_PICK, 0) => {
                if let Ok(Some(folder)) = crate::folder_picker::pick_folder(window) {
                    let target = if id == BACKUP_FOLDER_PICK { phrases::BACKUP_FOLDER } else { phrases::SIM_SAVE_FOLDER };
                    form::set_text(window, target, &folder.to_string_lossy());
                }
                Reply::Done
            }
            (SET, 0) => match save(window) {
                Ok(schedule) => {
                    chosen.replace(Some(schedule));
                    Reply::Close(1)
                }
                Err(message) => {
                    form::warn(window, TITLE, message);
                    Reply::Done
                }
            },
            _ => Reply::Pass,
        },
    });
    chosen.into_inner()
}

fn save(window: HWND) -> Result<AutoRecoverySchedule, &'static str> {
    let (always, idle) = (form::ticked(window, ALWAYS), form::ticked(window, IDLE));
    let value = |id| form::number(window, id).and_then(|value| u16::try_from(value).ok());
    let minutes = if always {
        Some(value(MINUTES).filter(|minutes| (1..=120).contains(minutes)).ok_or("무조건 자동 저장은 1~120분 사이로 입력하세요.")?)
    } else {
        None
    };
    let seconds = if idle {
        Some(value(SECONDS).filter(|seconds| *seconds == AutoRecoverySchedule::NATIVE_IDLE_SECONDS || (5..=600).contains(seconds))
            .ok_or("쉴 때 자동 저장은 3초나 5~600초 사이로 입력하세요.")?)
    } else {
        None
    };
    let schedule = AutoRecoverySchedule::new(always || idle, minutes, seconds).ok_or("자동 저장 시간을 확인하세요.")?;
    let mut texts: Vec<(u16, String)> = [phrases::BACKUP_FOLDER, phrases::SIM_SAVE_FOLDER].into_iter()
        .map(|id| (id, form::text(window, id).trim().to_owned())).collect();
    for id in [phrases::SAVE_FORMAT, phrases::SIM_SAVE_FORMAT, phrases::SIM_SAVE_PLACE] {
        texts.push((id, hd::combo_selection(window, id).unwrap_or(0).to_string()));
    }
    let ticks: Vec<(u16, bool)> = TICKS.into_iter().map(|id| (id, form::ticked(window, id))).collect();
    if !phrases::update_preferences(&ticks, &texts) {
        return Err("저장 설정을 파일에 쓸 수 없습니다.");
    }
    Ok(schedule)
}
