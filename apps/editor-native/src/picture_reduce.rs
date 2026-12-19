//! 용량 줄이기 설정: fewer pixels for the document's pictures: the part 자르기 left, the size they
//! have on the page, or a chosen number of dots an inch.

use std::cell::Cell;

use jueony_editor_native::picture_edits::{DocumentPicture, PictureStorageChange};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::hangul_dialog::{Control, Kind, Layout, c, field};
use crate::picture_files::Pixels;
use crate::picture_form::{self as form, Form};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReduceSettings {
    /// 잘라낸 그림 영역 지우기.
    pub(crate) drop_cropped: bool,
    /// 삽입한 그림 크기에 맞춰 줄이기: 96 dots an inch at the size on the page.
    pub(crate) fit_page: bool,
    /// 설정한 해상도(dpi)로 변경하기.
    pub(crate) dpi: Option<u32>,
    /// TIFF 그림을 PNG 형식으로 변경하기.
    pub(crate) tiff_to_png: bool,
    /// 그림 삽입할 때 적용.
    pub(crate) on_insert: bool,
    /// 저장할 때 모든 그림에 적용.
    pub(crate) on_save: bool,
}

impl Default for ReduceSettings {
    fn default() -> Self {
        Self { drop_cropped: true, fit_page: false, dpi: Some(220), tiff_to_png: false, on_insert: false, on_save: false }
    }
}

impl ReduceSettings {
    fn line(self) -> String {
        format!(
            "{} {} {} {} {} {}",
            u8::from(self.drop_cropped), u8::from(self.fit_page), self.dpi.unwrap_or(0), u8::from(self.tiff_to_png),
            u8::from(self.on_insert), u8::from(self.on_save),
        )
    }

    fn parse(line: &str) -> Option<Self> {
        let values: Vec<u32> = line.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
        let [drop, fit, dpi, tiff, insert, save] = values.as_slice() else { return None };
        Some(Self {
            drop_cropped: *drop != 0, fit_page: *fit != 0, dpi: (36..=2400).contains(dpi).then_some(*dpi), tiff_to_png: *tiff != 0,
            on_insert: *insert != 0, on_save: *save != 0,
        })
    }

    pub(crate) fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        crate::phrases::named_file("picture-size.txt").and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|line| Self::parse(&line)).unwrap_or_default()
    }

    fn save(self) -> bool {
        crate::phrases::named_file("picture-size.txt").is_some_and(|path| std::fs::write(path, self.line()).is_ok())
    }
}

/// Which pictures 확인 reduces now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReduceNow {
    Chosen,
    All,
    /// Only the settings were kept.
    Nothing,
}

const CHOSEN: u16 = 11401;
const ALL: u16 = 11402;
const ON_INSERT: u16 = 11403;
const ON_SAVE: u16 = 11404;
const CROPPED: u16 = 11405;
const FIT: u16 = 11406;
const DPI: u16 = 11407;
const DPI_VALUE: u16 = 11408;
const TIFF: u16 = 11409;
const OK: u16 = IDOK.0 as u16;

static LAYOUT: Layout = Layout { width: 440, height: 300, controls: &CONTROLS, decor: &[] };
static CONTROLS: [Control; 13] = [
    c(OK, Kind::DefaultButton, [349, 11, 80, 28], "확인(&D)"),
    c(2, Kind::Button, [349, 45, 80, 28], "취소"),
    c(0, Kind::Section, [16, 16, 320, 16], "용량 줄이기"),
    c(CHOSEN, Kind::Check, [28, 38, 300, 20], "선택한 그림에 지금 적용(&S)"),
    c(ALL, Kind::Check, [28, 60, 300, 20], "문서의 모든 그림에 지금 적용(&A)"),
    c(ON_INSERT, Kind::Check, [28, 82, 300, 20], "그림 삽입할 때 적용(&I)"),
    c(ON_SAVE, Kind::Check, [28, 104, 300, 20], "저장할 때 모든 그림에 적용(&V)"),
    c(0, Kind::Section, [16, 136, 320, 16], "선택 사항"),
    c(CROPPED, Kind::Check, [28, 158, 300, 20], "잘라낸 그림 영역 지우기(&C)"),
    c(FIT, Kind::Check, [28, 180, 300, 20], "삽입한 그림 크기에 맞춰 줄이기(&F)"),
    c(DPI, Kind::Check, [28, 202, 220, 20], "설정한 해상도(dpi)로 변경하기(&R)"),
    field(DPI_VALUE, [252, 202, 70, 22], "dpi"),
    c(TIFF, Kind::Check, [28, 226, 320, 20], "TIFF 그림을 PNG 형식으로 변경하기(&P)"),
];

/// Shows 용량 줄이기 설정; keeps the settings and says what to reduce now.
pub(crate) fn choose(owner: HWND, picture_chosen: bool) -> Option<(ReduceSettings, ReduceNow)> {
    let outcome: Cell<Option<(ReduceSettings, ReduceNow)>> = Cell::new(None);
    let start = ReduceSettings::load();
    let open = |window: HWND| {
        form::set_checked(window, CHOSEN, picture_chosen);
        form::enable(window, CHOSEN, picture_chosen);
        form::set_checked(window, ON_INSERT, start.on_insert);
        form::set_checked(window, ON_SAVE, start.on_save);
        form::set_checked(window, CROPPED, start.drop_cropped);
        form::set_checked(window, FIT, start.fit_page);
        form::set_checked(window, DPI, start.dpi.is_some());
        form::set_checked(window, TIFF, start.tiff_to_png);
        form::set_text(window, DPI_VALUE, &start.dpi.unwrap_or(220).to_string());
    };
    let command = |window: HWND, id: u16, code: u16| {
        if (id, code) != (OK, 0) {
            return false;
        }
        let dpi = form::text(window, DPI_VALUE).trim().parse::<u32>().ok().filter(|dpi| (36..=2400).contains(dpi));
        if form::checked(window, DPI) && dpi.is_none() {
            let _ = form_notice(window);
            return true;
        }
        let settings = ReduceSettings {
            drop_cropped: form::checked(window, CROPPED), fit_page: form::checked(window, FIT),
            dpi: dpi.filter(|_| form::checked(window, DPI)), tiff_to_png: form::checked(window, TIFF),
            on_insert: form::checked(window, ON_INSERT), on_save: form::checked(window, ON_SAVE),
        };
        let now = if form::checked(window, ALL) { ReduceNow::All }
            else if form::checked(window, CHOSEN) { ReduceNow::Chosen }
            else { ReduceNow::Nothing };
        outcome.set(Some((settings, now)));
        form::close(window, OK);
        true
    };
    form::run(owner, &Form { title: "용량 줄이기 설정", layout: &LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    let chosen = outcome.get()?;
    chosen.0.save();
    Some(chosen)
}

fn form_notice(window: HWND) -> windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_RESULT {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
    unsafe {
        MessageBoxW(Some(window), windows::core::w!("해상도는 36에서 2400 사이의 정수로 입력하세요."), windows::core::w!("용량 줄이기 설정"),
            MB_OK | MB_ICONINFORMATION)
    }
}

/// The part of a picture 자르기 shows, in its own pixels: left, top, width, height.
fn shown_part(crop: Option<([i32; 4], (u32, u32))>, pixels: (u32, u32)) -> Option<(u32, u32, u32, u32)> {
    let ([left, top, right, bottom], whole) = crop?;
    let whole = if whole.0 == 0 || whole.1 == 0 { (pixels.0 * 75, pixels.1 * 75) } else { whole };
    let at = |value: i32, whole: u32, side: u32| (f64::from(value.max(0)) * f64::from(side) / f64::from(whole)).round().min(f64::from(side)) as u32;
    let (x0, x1) = (at(left, whole.0, pixels.0), at(right, whole.0, pixels.0));
    let (y0, y1) = (at(top, whole.1, pixels.1), at(bottom, whole.1, pixels.1));
    (x1 > x0 && y1 > y0 && (x0, y0, x1, y1) != (0, 0, pixels.0, pixels.1)).then_some((x0, y0, x1 - x0, y1 - y0))
}

/// The change that makes one stored picture smaller, where it does. `uses` are every picture
/// drawn from this binary item: what any of them shows is kept, at the largest size they have.
pub(crate) fn reduce(uses: &[&DocumentPicture], bytes: &[u8], settings: ReduceSettings) -> Option<PictureStorageChange> {
    let first = uses.first()?;
    if first.link.is_some() {
        return None;
    }
    let tiff = matches!(first.extension.to_ascii_lowercase().as_str(), "tif" | "tiff");
    let kept_kind = match first.extension.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "jpg",
        "bmp" => "bmp",
        "png" | "gif" => "png",
        "tif" | "tiff" if settings.tiff_to_png => "png",
        _ => return None,
    };
    // An animated GIF would lose its motion.
    if first.extension.eq_ignore_ascii_case("gif") && bytes.windows(3).filter(|part| part == b"\x21\xF9\x04").count() > 1 {
        return None;
    }
    let picture = Pixels::decode(bytes)?;
    let old_pixels = (picture.width, picture.height);
    // One picture's crop can go; pictures that share the item may show other parts of it.
    let part = (settings.drop_cropped && uses.len() == 1).then(|| shown_part(first.crop, old_pixels)).flatten();
    let cropped = part.is_some();
    let picture = match part {
        Some((left, top, width, height)) => picture.cropped(left, top, width, height)?,
        None => picture,
    };
    let mut scale = 1.0_f64;
    for limit in [settings.fit_page.then_some(96), settings.dpi].into_iter().flatten() {
        // The finest any use needs: the pixels its shown part has on the page at that density.
        let need = uses.iter().map(|one| {
            let shown = if cropped { (picture.width, picture.height) } else {
                shown_part(one.crop, old_pixels).map_or(old_pixels, |(_, _, width, height)| (width, height))
            };
            let wanted = |length: u32| f64::from(length) / 7200.0 * f64::from(limit);
            (wanted(one.size.0) / f64::from(shown.0)).max(wanted(one.size.1) / f64::from(shown.1))
        }).fold(0.0, f64::max);
        scale = scale.min(need);
    }
    let side = |value: u32| ((f64::from(value) * scale).ceil() as u32).clamp(1, value);
    let picture = if scale < 0.98 { picture.scaled(side(picture.width), side(picture.height))? } else { picture };
    if !cropped && scale >= 0.98 && !(tiff && settings.tiff_to_png) {
        return None;
    }
    let new = match kept_kind {
        "jpg" => picture.jpeg(0.85)?,
        "bmp" => picture.bmp(),
        _ => picture.png()?,
    };
    // Only a smaller file is worth the loss; a changed format is asked for as it is.
    if new.len() >= bytes.len() && !tiff {
        return None;
    }
    Some(PictureStorageChange::Resample {
        asset: first.asset, bytes: new, extension: kept_kind.to_owned(), old_pixels, pixels: (picture.width, picture.height), cropped,
    })
}

/// 그림 삽입할 때 적용 on a picture about to go in at `size` on the page.
pub(crate) fn reduce_new(file: jueony_editor_native::picture_edits::PictureFile, size: (u32, u32)) -> jueony_editor_native::picture_edits::PictureFile {
    let settings = ReduceSettings::load();
    if !settings.on_insert || file.link.is_some() || crate::phrases::preference(crate::phrases::KEEP_FINE_PICTURES) {
        return file;
    }
    let one = DocumentPicture {
        asset: 1, extension: file.extension.clone(), bytes: file.bytes.len(), link: None,
        anchor: jueony_editor_native::Paragraph { section: 0, index: 0 }, owner: None, size, crop: None, video: None,
    };
    match reduce(&[&one], &file.bytes, settings) {
        Some(PictureStorageChange::Resample { bytes, extension, pixels, .. }) => {
            jueony_editor_native::picture_edits::PictureFile { bytes, extension, pixels, link: None }
        }
        _ => file,
    }
}

/// "1.2 MB" for a notice.
pub(crate) fn size_text(bytes: usize) -> String {
    if bytes >= 1024 * 1024 { format!("{:.1}MB", bytes as f64 / 1024.0 / 1024.0) } else { format!("{}KB", bytes.div_ceil(1024)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_keep_their_line() {
        let settings = ReduceSettings { dpi: None, on_save: true, ..ReduceSettings::default() };
        assert_eq!(ReduceSettings::parse(&settings.line()), Some(settings));
        assert_eq!(ReduceSettings::parse("1 2"), None);
    }

    #[test]
    fn a_crop_gives_its_part_in_pixels() {
        assert_eq!(shown_part(Some(([0, 0, 7500, 7500], (7500, 7500))), (100, 100)), None);
        assert_eq!(shown_part(Some(([750, 0, 7500, 3750], (0, 0))), (100, 100)), Some((10, 0, 90, 50)));
    }
}
