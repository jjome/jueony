//! PDF로 저장하기: 저장 범위, 그림 품질, 형식, 열기 암호와 사용 권한, 책갈피, 문서 정보 and 워터마크,
//! asked before the file name, and the work they ask for on the engine's PDF.

use std::cell::RefCell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};

use crate::form_dialog::{self as form, Form, Reply};
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field};
use crate::own_settings as kept;
use crate::pdf_finish::{PdfBookmark, PdfFile, PdfInformation};
use crate::pdf_lock::PdfLock;
use crate::print_watermark::MarkSetting;

const SAVE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const ALL: u16 = 4001;
const CURRENT: u16 = 4002;
const SECTION: u16 = 4003;
const SOME: u16 = 4004;
const RANGE: u16 = 4005;
const QUALITY: u16 = 4011;
const VERSION: u16 = 4013;
const OPEN_LOCK: u16 = 4021;
const OPEN_PASSWORD: u16 = 4022;
const RIGHTS_LOCK: u16 = 4023;
const RIGHTS_PASSWORD: u16 = 4024;
/// 인쇄, 내용 복사, 문서 변경 and 주석 달기.
const RIGHTS: [u16; 4] = [4025, 4026, 4027, 4028];
const BOOKMARKS: u16 = 4031;
const SHOW_BOOKMARKS: u16 = 4032;
const INFORMATION: u16 = 4033;
const MARK: u16 = 4034;
const MARK_SETTINGS: u16 = 4035;

const QUALITIES: [&str; 4] = ["원본 그대로", "고품질 (JPEG 90%)", "보통 (JPEG 75%, A4 기준 150 dpi)", "작은 파일 (JPEG 50%, A4 기준 96 dpi)"];
const VERSIONS: [(&str, &str); 5] = [
    ("PDF 1.7 (Acrobat 8 이상)", "1.7"), ("PDF 1.6 (Acrobat 7 이상)", "1.6"), ("PDF 1.5 (Acrobat 6 이상)", "1.5"),
    ("PDF 1.4 (Acrobat 5 이상)", "1.4"), ("PDF/A-2b (장기 보존용)", "1.7"),
];
const ARCHIVE: usize = 4;

static LAYOUT: Layout = Layout { width: 484, height: 500, controls: &CONTROLS, decor: &[Decor::Frame([12, 12, 366, 476])] };

static CONTROLS: [Control; 29] = [
    c(SAVE, Kind::DefaultButton, [392, 12, 80, 28], "저장(&D)..."),
    c(CANCEL, Kind::Button, [392, 46, 80, 28], "취소"),
    c(4000, Kind::Section, [26, 24, 340, 16], "저장 범위"),
    c(ALL, Kind::Radio, [36, 46, 90, 20], "문서 전체"),
    c(CURRENT, Kind::Radio, [136, 46, 80, 20], "현재 쪽"),
    c(SECTION, Kind::Radio, [226, 46, 90, 20], "현재 구역"),
    c(SOME, Kind::Radio, [36, 72, 70, 20], "일부분"),
    field(RANGE, [112, 73, 110, 18], ""),
    c(4006, Kind::Label, [236, 71, 130, 22], "예) 1,3,5-7"),
    c(4010, Kind::Section, [26, 106, 340, 16], "형식"),
    c(4012, Kind::Label, [36, 130, 70, 22], "그림 품질"),
    c(QUALITY, Kind::Combo, [112, 130, 250, 23], ""),
    c(4014, Kind::Label, [36, 160, 70, 22], "PDF 형식"),
    c(VERSION, Kind::Combo, [112, 160, 250, 23], ""),
    c(4020, Kind::Section, [26, 198, 340, 16], "보안"),
    c(OPEN_LOCK, Kind::Check, [36, 222, 120, 20], "문서 열기 암호"),
    field(OPEN_PASSWORD, [166, 223, 190, 18], ""),
    c(RIGHTS_LOCK, Kind::Check, [36, 252, 120, 20], "사용 권한 암호"),
    field(RIGHTS_PASSWORD, [166, 253, 190, 18], ""),
    c(RIGHTS[0], Kind::Check, [56, 280, 70, 20], "인쇄"),
    c(RIGHTS[1], Kind::Check, [136, 280, 90, 20], "내용 복사"),
    c(RIGHTS[2], Kind::Check, [236, 280, 100, 20], "문서 변경"),
    c(RIGHTS[3], Kind::Check, [56, 304, 120, 20], "주석 달기"),
    c(4030, Kind::Section, [26, 338, 340, 16], "추가 정보"),
    c(BOOKMARKS, Kind::Check, [36, 362, 230, 20], "개요 문단으로 책갈피 만들기"),
    c(SHOW_BOOKMARKS, Kind::Check, [56, 386, 230, 20], "문서를 열 때 책갈피 보이기"),
    c(INFORMATION, Kind::Check, [36, 410, 280, 20], "문서 요약(제목·지은이·주제·키워드) 넣기"),
    c(MARK, Kind::Check, [36, 434, 120, 20], "워터마크 넣기"),
    c(MARK_SETTINGS, Kind::Button, [166, 432, 100, 24], "워터마크..."),
];

/// What 저장 was pressed with.
pub(crate) struct PdfSaveOptions {
    /// The document's pages to save, counted from 0.
    pub(crate) pages: Vec<u32>,
    quality: usize,
    version: usize,
    lock: Option<PdfLock>,
    pub(crate) bookmarks: bool,
    show_bookmarks: bool,
    pub(crate) information: bool,
    pub(crate) mark: Option<MarkSetting>,
}

impl PdfSaveOptions {
    /// The whole document as the engine makes it.
    pub(crate) fn plain(pages: u32) -> Self {
        Self {
            pages: (0..pages).collect(), quality: 0, version: 0, lock: None, bookmarks: false, show_bookmarks: false,
            information: false, mark: None,
        }
    }
}

fn enable_dependants(window: HWND) {
    let archive = hd::combo_selection(window, VERSION) == Some(ARCHIVE);
    // PDF/A allows no encryption.
    form::enable(window, OPEN_LOCK, !archive);
    form::enable(window, RIGHTS_LOCK, !archive);
    form::enable(window, OPEN_PASSWORD, !archive && form::ticked(window, OPEN_LOCK));
    let rights = !archive && form::ticked(window, RIGHTS_LOCK);
    form::enable(window, RIGHTS_PASSWORD, rights);
    for id in RIGHTS {
        form::enable(window, id, rights);
    }
    form::enable(window, SHOW_BOOKMARKS, form::ticked(window, BOOKMARKS));
}

/// Asks how to save; `None` when cancelled.
pub(crate) fn ask(owner: HWND, count: u32, current: u32, section: Option<std::ops::Range<u32>>) -> Option<PdfSaveOptions> {
    let chosen: RefCell<Option<PdfSaveOptions>> = RefCell::new(None);
    let has_section = section.is_some();
    form::run(owner, &Form {
        title: "PDF로 저장하기",
        layout: &LAYOUT,
        tabs: &[],
        start: &|window| {
            form::choose(window, ALL, SOME, ALL);
            form::enable(window, SECTION, has_section);
            let index = |key, most: usize| kept::number(key).and_then(|value| usize::try_from(value).ok()).filter(|value| *value < most).unwrap_or(0);
            hd::fill_combo(window, QUALITY, &QUALITIES, index("pdf.quality", QUALITIES.len()));
            hd::fill_combo(window, VERSION, &VERSIONS.map(|(name, _)| name), index("pdf.version", VERSIONS.len()));
            form::hide_characters(window, OPEN_PASSWORD);
            form::hide_characters(window, RIGHTS_PASSWORD);
            for id in RIGHTS {
                form::tick(window, id, true);
            }
            form::tick(window, BOOKMARKS, kept::switch("pdf.bookmarks", true));
            form::tick(window, SHOW_BOOKMARKS, kept::switch("pdf.show_bookmarks", false));
            form::tick(window, INFORMATION, kept::switch("pdf.information", true));
            form::tick(window, MARK, crate::print_watermark::current().is_some());
            enable_dependants(window);
        },
        command: &|window, id, code| match (id, code) {
            (RANGE, 0x0300) if !form::text(window, RANGE).is_empty() => {
                form::choose(window, ALL, SOME, SOME);
                Reply::Done
            }
            (VERSION, 1) | (OPEN_LOCK | RIGHTS_LOCK | BOOKMARKS, 0) => {
                enable_dependants(window);
                Reply::Done
            }
            (MARK_SETTINGS, 0) => {
                if crate::hangul_print_dialog::watermark_settings(window) {
                    form::tick(window, MARK, crate::print_watermark::current().is_some());
                }
                Reply::Done
            }
            (SAVE, 0) => match read(window, count, current, section.clone()) {
                Ok(options) => {
                    chosen.replace(Some(options));
                    Reply::Close(1)
                }
                Err(message) => {
                    form::warn(window, "PDF로 저장하기", message);
                    Reply::Done
                }
            },
            _ => Reply::Pass,
        },
    });
    chosen.into_inner()
}

fn read(window: HWND, count: u32, current: u32, section: Option<std::ops::Range<u32>>) -> Result<PdfSaveOptions, &'static str> {
    let pages = if form::ticked(window, CURRENT) {
        vec![current.min(count - 1)]
    } else if form::ticked(window, SECTION) {
        section.map_or_else(|| (0..count).collect(), Iterator::collect)
    } else if form::ticked(window, SOME) {
        crate::hangul_print_dialog::parse_list(&form::text(window, RANGE), count, false)
            .ok_or("일부분에 문서에 있는 쪽 번호나 범위를 입력하세요. 예) 1,3,5-7")?
    } else {
        (0..count).collect()
    };
    let version = hd::combo_selection(window, VERSION).unwrap_or(0).min(VERSIONS.len() - 1);
    let quality = hd::combo_selection(window, QUALITY).unwrap_or(0).min(QUALITIES.len() - 1);
    let (opens, limits) = (form::ticked(window, OPEN_LOCK), form::ticked(window, RIGHTS_LOCK));
    let lock = if version != ARCHIVE && (opens || limits) {
        let password = |on: bool, id| if on { form::text(window, id) } else { String::new() };
        let (open, owner) = (password(opens, OPEN_PASSWORD), password(limits, RIGHTS_PASSWORD));
        if opens && open.is_empty() {
            return Err("문서 열기 암호를 입력하세요.");
        }
        if limits && owner.is_empty() {
            return Err("사용 권한 암호를 입력하세요.");
        }
        if opens && open == owner {
            return Err("문서 열기 암호와 사용 권한 암호를 다르게 정하세요.");
        }
        let [print, copy, change, annotate] = RIGHTS.map(|id| !limits || form::ticked(window, id));
        Some(PdfLock { open, owner, print, copy, change, annotate })
    } else {
        None
    };
    let mark = form::ticked(window, MARK).then(crate::print_watermark::current);
    if matches!(mark, Some(None)) {
        return Err("워터마크... 단추로 넣을 워터마크를 먼저 정하세요.");
    }
    let options = PdfSaveOptions {
        pages, quality, version, lock, bookmarks: form::ticked(window, BOOKMARKS), show_bookmarks: form::ticked(window, SHOW_BOOKMARKS),
        information: form::ticked(window, INFORMATION), mark: mark.flatten(),
    };
    let switch = |on: bool| u8::from(on).to_string();
    kept::save(&[
        ("pdf.quality", quality.to_string()), ("pdf.version", version.to_string()), ("pdf.bookmarks", switch(options.bookmarks)),
        ("pdf.show_bookmarks", switch(options.show_bookmarks)), ("pdf.information", switch(options.information)),
    ]);
    Ok(options)
}

/// This moment in UTC, for the PDF's dates.
fn moment() -> [u16; 6] {
    windows::core::link!("kernel32.dll" "system" fn GetSystemTime(time: *mut windows::Win32::Foundation::SYSTEMTIME) -> ());
    let mut time = windows::Win32::Foundation::SYSTEMTIME::default();
    unsafe { GetSystemTime(&mut time) };
    [time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond]
}

/// The engine's PDF of `options.pages` with everything asked for. `summary` is 제목, 주제,
/// 지은이, 키워드; `body` each saved page's body area. Runs on its own thread, as pictures need.
pub(crate) fn finish(
    pdf: Vec<u8>, options: &PdfSaveOptions, summary: [String; 4], bookmarks: &[PdfBookmark], body: &[[f32; 4]],
) -> Result<Vec<u8>, String> {
    let archive = options.version == ARCHIVE;
    let work = || -> Result<Vec<u8>, String> {
        let mut file = PdfFile::parse(&pdf)?;
        match options.quality {
            1 => file.reduce_pictures(90, 0)?,
            2 => file.reduce_pictures(75, 1754)?,
            3 => file.reduce_pictures(50, 1123)?,
            _ => {}
        }
        if let Some(mark) = &options.mark {
            crate::print_watermark::stamp(&mut file, mark, body)?;
        }
        if options.bookmarks {
            file.add_bookmarks(bookmarks, options.show_bookmarks)?;
        }
        let [title, subject, author, keywords] = summary;
        let information = if options.information {
            PdfInformation { title, author, subject, keywords, moment: moment() }
        } else {
            PdfInformation { moment: moment(), ..PdfInformation::default() }
        };
        file.set_information(&information, archive)?;
        file.set_version(VERSIONS[options.version].1);
        if archive {
            file.mark_archive()?;
        }
        file.finish(options.lock.as_ref())
    };
    std::thread::scope(|scope| scope.spawn(work).join().unwrap_or_else(|_| Err("PDF를 만들지 못했습니다.".to_owned())))
}
