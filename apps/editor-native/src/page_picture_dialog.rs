//! 그림으로 저장하기: pages of the document as PNG, JPEG, BMP, GIF or TIFF files, one a page, at a
//! chosen resolution and colour. A single page takes the name as typed; several take it with the
//! page number after it ("보고서_001.png").

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDOK};

use crate::form_dialog::{self as form, Form, Reply};
use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, SPIN, c, field};
use crate::own_settings as kept;
use crate::wic_encode::{PictureColours, PictureFormat};

const SAVE: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const ALL: u16 = 4101;
const CURRENT: u16 = 4102;
const SOME: u16 = 4103;
const RANGE: u16 = 4104;
const FORMAT: u16 = 4111;
const DPI: u16 = 4113;
const COLOURS: u16 = 4115;
const QUALITY: u16 = 4117;
const FOLDER: u16 = 4121;
const BROWSE: u16 = 4122;
const NAME: u16 = 4124;
const SAMPLE: u16 = 4125;
const MARK: u16 = 4126;
const TITLE: &str = "그림으로 저장하기";
const RESOLUTIONS: [(&str, u32); 6] = [
    ("72 dpi", 72), ("96 dpi (화면)", 96), ("150 dpi", 150), ("200 dpi", 200), ("300 dpi (인쇄)", 300), ("600 dpi", 600),
];

static LAYOUT: Layout = Layout { width: 484, height: 372, controls: &CONTROLS, decor: &[Decor::Frame([12, 12, 366, 348])] };

static CONTROLS: [Control; 25] = [
    c(SAVE, Kind::DefaultButton, [392, 12, 80, 28], "저장(&D)"),
    c(CANCEL, Kind::Button, [392, 46, 80, 28], "취소"),
    c(4100, Kind::Section, [26, 24, 340, 16], "저장 범위"),
    c(ALL, Kind::Radio, [36, 46, 90, 20], "문서 전체"),
    c(CURRENT, Kind::Radio, [136, 46, 80, 20], "현재 쪽"),
    c(SOME, Kind::Radio, [36, 72, 70, 20], "일부분"),
    field(RANGE, [112, 73, 110, 18], ""),
    c(4105, Kind::Label, [236, 71, 130, 22], "예) 1,3,5-7"),
    c(4110, Kind::Section, [26, 106, 340, 16], "그림 형식"),
    c(4112, Kind::Label, [36, 130, 70, 22], "파일 형식"),
    c(FORMAT, Kind::Combo, [112, 130, 180, 23], ""),
    c(4114, Kind::Label, [36, 160, 70, 22], "해상도"),
    c(DPI, Kind::Combo, [112, 160, 180, 23], ""),
    c(4116, Kind::Label, [36, 190, 70, 22], "색"),
    c(COLOURS, Kind::Combo, [112, 190, 90, 23], ""),
    c(4118, Kind::Label, [212, 190, 62, 22], "JPEG 품질"),
    field(QUALITY, [280, 193, 54, 18], "%"),
    c(QUALITY + SPIN, Kind::Spin, [340, 190, 15, 24], ""),
    c(4120, Kind::Section, [26, 228, 340, 16], "저장 위치"),
    c(4123, Kind::Label, [36, 252, 70, 22], "폴더"),
    field(FOLDER, [112, 255, 216, 18], ""),
    c(BROWSE, Kind::Button, [336, 251, 28, 24], "..."),
    c(4119, Kind::Label, [36, 282, 70, 22], "파일 이름"),
    field(NAME, [112, 285, 246, 18], ""),
    c(SAMPLE, Kind::Label, [112, 306, 250, 20], ""),
];

static MARKED: [Control; 26] = {
    let mut all = [c(MARK, Kind::Check, [36, 330, 200, 20], "인쇄 워터마크 함께 넣기"); 26];
    let mut index = 0;
    while index < CONTROLS.len() {
        all[index] = CONTROLS[index];
        index += 1;
    }
    all
};

static MARKED_LAYOUT: Layout = Layout { width: 484, height: 372, controls: &MARKED, decor: LAYOUT.decor };

/// What 저장 was pressed with.
#[derive(Clone)]
pub(crate) struct PictureSaveOptions {
    /// Counted from 0.
    pub(crate) pages: Vec<u32>,
    format: PictureFormat,
    colours: PictureColours,
    dpi: u32,
    quality: u8,
    folder: PathBuf,
    name: String,
    pub(crate) mark: bool,
}

/// The file of `page` (counted from 0) when `several` are saved from a document of `count` pages.
fn file_name(name: &str, extension: &str, page: u32, count: u32, several: bool) -> String {
    if !several {
        return format!("{name}.{extension}");
    }
    let digits = count.to_string().len().max(3);
    format!("{name}_{:0digits$}.{extension}", page + 1)
}

fn show_sample(window: HWND, count: u32) {
    let format = PictureFormat::ALL[hd::combo_selection(window, FORMAT).unwrap_or(0).min(4)];
    let name = form::text(window, NAME);
    let single = form::ticked(window, CURRENT) || count == 1;
    let sample = file_name(name.trim(), format.extension(), 0, count, !single);
    form::set_text(window, SAMPLE, &if single { format!("저장할 파일: {sample}") } else { format!("저장할 파일: {sample}, …") });
    form::enable(window, QUALITY, format == PictureFormat::Jpeg);
}

/// Asks how to save; `folder` and `name` are where the document is and what it is called.
pub(crate) fn ask(owner: HWND, count: u32, current: u32, folder: &Path, name: &str) -> Option<PictureSaveOptions> {
    let chosen: RefCell<Option<PictureSaveOptions>> = RefCell::new(None);
    let has_mark = crate::print_watermark::current().is_some();
    form::run(owner, &Form {
        title: TITLE,
        layout: if has_mark { &MARKED_LAYOUT } else { &LAYOUT },
        tabs: &[],
        start: &|window| {
            let index = |key, start: usize, most: usize| {
                kept::number(key).and_then(|value| usize::try_from(value).ok()).filter(|value| *value < most).unwrap_or(start)
            };
            form::choose(window, ALL, SOME, ALL);
            hd::fill_combo(window, FORMAT, &PictureFormat::LABELS, index("picture.format", 0, 5));
            hd::fill_combo(window, DPI, &RESOLUTIONS.map(|(name, _)| name), index("picture.dpi", 2, RESOLUTIONS.len()));
            hd::fill_combo(window, COLOURS, &PictureColours::LABELS, index("picture.colours", 0, 3));
            form::set_text(window, QUALITY, &kept::number("picture.quality").filter(|value| (1..=100).contains(value)).unwrap_or(90).to_string());
            form::set_text(window, FOLDER, &folder.to_string_lossy());
            form::set_text(window, NAME, name);
            form::tick(window, MARK, has_mark);
            show_sample(window, count);
        },
        command: &|window, id, code| match (id, code) {
            (RANGE, 0x0300) => {
                if !form::text(window, RANGE).is_empty() {
                    form::choose(window, ALL, SOME, SOME);
                    show_sample(window, count);
                }
                Reply::Done
            }
            (NAME, 0x0300) | (FORMAT, 1) | (ALL | CURRENT | SOME, 0) => {
                show_sample(window, count);
                Reply::Done
            }
            (BROWSE, 0) => {
                if let Ok(Some(folder)) = crate::folder_picker::pick_folder(window) {
                    form::set_text(window, FOLDER, &folder.to_string_lossy());
                }
                Reply::Done
            }
            (SAVE, 0) => match read(window, count, current) {
                Ok(options) => {
                    chosen.replace(Some(options));
                    Reply::Close(1)
                }
                Err(message) => {
                    form::warn(window, TITLE, &message);
                    Reply::Done
                }
            },
            _ => Reply::Pass,
        },
    });
    chosen.into_inner()
}

fn read(window: HWND, count: u32, current: u32) -> Result<PictureSaveOptions, String> {
    let pages = if form::ticked(window, CURRENT) {
        vec![current.min(count - 1)]
    } else if form::ticked(window, SOME) {
        crate::hangul_print_dialog::parse_list(&form::text(window, RANGE), count, false)
            .ok_or("일부분에 문서에 있는 쪽 번호나 범위를 입력하세요. 예) 1,3,5-7")?
    } else {
        (0..count).collect()
    };
    let index = |id, most: usize| hd::combo_selection(window, id).unwrap_or(0).min(most - 1);
    let (format, dpi, colours) = (index(FORMAT, 5), index(DPI, RESOLUTIONS.len()), index(COLOURS, 3));
    let quality = form::number(window, QUALITY).filter(|value| (1..=100).contains(value)).ok_or("JPEG 품질에 1~100 사이의 수를 입력하세요.")? as u8;
    let folder = PathBuf::from(form::text(window, FOLDER).trim());
    if !folder.is_absolute() || !folder.is_dir() {
        return Err("그림을 저장할 폴더를 고르세요.".to_owned());
    }
    let name = form::text(window, NAME).trim().to_owned();
    if name.is_empty() || name.ends_with('.') || name.chars().any(|unit| unit.is_control() || "\\/:*?\"<>|".contains(unit)) {
        return Err("파일 이름에 쓸 수 없는 문자가 있습니다.".to_owned());
    }
    let options = PictureSaveOptions {
        pages, format: PictureFormat::ALL[format], colours: PictureColours::ALL[colours], dpi: RESOLUTIONS[dpi].1, quality, folder, name,
        mark: form::ticked(window, MARK),
    };
    let taken = options.files(count).into_iter().find(|path| path.exists());
    if let Some(path) = taken {
        let file = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        return Err(format!("폴더에 이미 {file} 파일이 있습니다. 파일 이름이나 폴더를 바꾸세요."));
    }
    kept::save(&[
        ("picture.format", format.to_string()), ("picture.dpi", dpi.to_string()), ("picture.colours", colours.to_string()),
        ("picture.quality", quality.to_string()),
    ]);
    Ok(options)
}

impl PictureSaveOptions {
    fn files(&self, count: u32) -> Vec<PathBuf> {
        let several = self.pages.len() > 1;
        self.pages.iter().map(|page| self.folder.join(file_name(&self.name, self.format.extension(), *page, count, several))).collect()
    }

    /// Draws each page of `pdf` (which holds `self.pages` in order) and writes its file. Returns
    /// how many were written. Runs on its own thread; `progress` may stop it between two pages.
    pub(crate) fn write(&self, pdf: &[u8], count: u32, progress: &crate::long_work::Progress) -> Result<usize, String> {
        let files = self.files(count);
        let work = || -> Result<usize, String> {
            let mut failure = None;
            let mut written = 0;
            let drawn = crate::print_raster::render_pages(pdf, 0..self.pages.len() as u32, self.dpi, |page| {
                let saved = crate::wic_encode::encode(
                    self.format, self.colours, page.width, page.height, &page.bgrx, f64::from(self.dpi), self.quality,
                ).map_err(|error| format!("{}쪽을 그림으로 바꾸지 못했습니다. {error}", self.pages[page.index as usize] + 1))
                    .and_then(|bytes| write_new(&files[page.index as usize], &bytes));
                match saved {
                    Ok(()) => {
                        written += 1;
                        progress.step(written as u32, self.pages.len() as u32);
                        progress.tell(format!("{}쪽 가운데 {written}쪽을 그림으로 저장했습니다.", self.pages.len()));
                        if progress.stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
                    }
                    Err(error) => {
                        failure = Some(error);
                        ControlFlow::Break(())
                    }
                }
            });
            match (failure, drawn) {
                (Some(error), _) => Err(error),
                (None, Err(error)) => Err(format!("쪽을 그릴 수 없습니다. ({error:?})")),
                (None, Ok(())) => Ok(written),
            }
        };
        std::thread::scope(|scope| scope.spawn(work).join().unwrap_or_else(|_| Err("그림으로 저장하지 못했습니다.".to_owned())))
    }
}

/// Writes a file that must not exist yet.
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut file| file.write_all(bytes))
        .map_err(|error| format!("{} 파일을 쓸 수 없습니다. {error}", path.display()))
}
