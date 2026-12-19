//! 그리기마당: Jueony's own plain outlines by 꾸러미, and what the person registered, 그리기 조각
//! (objects of a document, kept as small HWPX files) and 클립아트 (picture files).

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use jueony_editor_native::picture_edits::DrawingPiece;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::IDOK;

use crate::hangul_dialog::{Control, Kind, Layout, c, field};
use crate::picture_files::{self, Pixels};
use crate::picture_form::{self as form, Form};

type Points = Vec<(f64, f64)>;

struct Outline {
    group: &'static str,
    name: &'static str,
    /// The usual size, in millimetres.
    size: (u32, u32),
    fill: [u8; 3],
    points: fn() -> Points,
}

/// A regular polygon or star: `corners` points out, with the inner ones at `inner` of the radius.
fn star(corners: usize, inner: f64) -> Points {
    let steps = if inner < 1.0 { corners * 2 } else { corners };
    let raw: Points = (0..steps).map(|index| {
        let radius = if inner < 1.0 && index % 2 == 1 { inner } else { 1.0 };
        let angle = std::f64::consts::TAU * index as f64 / steps as f64 - std::f64::consts::FRAC_PI_2;
        (radius * angle.cos(), radius * angle.sin())
    }).collect();
    fitted(raw)
}

/// Stretches points to fill the unit box.
fn fitted(raw: Points) -> Points {
    let edge = |pick: fn(&(f64, f64)) -> f64, better: fn(f64, f64) -> f64| raw.iter().map(pick).reduce(better).unwrap_or(0.0);
    let (left, right) = (edge(|p| p.0, f64::min), edge(|p| p.0, f64::max));
    let (top, bottom) = (edge(|p| p.1, f64::min), edge(|p| p.1, f64::max));
    let (width, height) = ((right - left).max(1e-9), (bottom - top).max(1e-9));
    raw.iter().map(|(x, y)| (((x - left) / width).clamp(0.0, 1.0), ((y - top) / height).clamp(0.0, 1.0))).collect()
}

/// Points along an ellipse from `start` to `end`, in turns.
fn arc(centre: (f64, f64), radius: (f64, f64), start: f64, end: f64, steps: usize) -> Points {
    (0..=steps).map(|index| {
        let angle = std::f64::consts::TAU * (start + (end - start) * index as f64 / steps as f64);
        ((centre.0 + radius.0 * angle.cos()).clamp(0.0, 1.0), (centre.1 + radius.1 * angle.sin()).clamp(0.0, 1.0))
    }).collect()
}

fn heart() -> Points {
    fitted((0..72).map(|index| {
        let t = std::f64::consts::TAU * f64::from(index) / 72.0;
        (16.0 * t.sin().powi(3), -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()))
    }).collect())
}

fn cloud() -> Points {
    let bumps = [((0.25, 0.65), 0.22), ((0.32, 0.35), 0.24), ((0.62, 0.3), 0.27), ((0.8, 0.6), 0.24), ((0.5, 0.75), 0.24)];
    // The outermost bump in each direction from the middle.
    fitted((0..120).map(|index| {
        let angle = std::f64::consts::TAU * f64::from(index) / 120.0;
        let (dx, dy) = (angle.cos(), angle.sin());
        let reach = bumps.iter().filter_map(|((x, y), radius): &((f64, f64), f64)| {
            let (ox, oy) = (x - 0.5, y - 0.5);
            let along = ox * dx + oy * dy;
            let aside = ox * ox + oy * oy - along * along;
            (aside < radius * radius).then(|| along + (radius * radius - aside).sqrt())
        }).fold(0.15, f64::max);
        (0.5 + reach * dx, 0.5 + reach * dy)
    }).collect())
}

fn speech_round() -> Points {
    let mut points = arc((0.5, 0.4), (0.5, 0.4), 0.33, 1.2, 60);
    points.push((0.2, 1.0));
    points
}

fn rounded(radius_x: f64, radius_y: f64) -> Points {
    let mut points = arc((1.0 - radius_x, radius_y), (radius_x, radius_y), 0.75, 1.0, 12);
    points.extend(arc((1.0 - radius_x, 1.0 - radius_y), (radius_x, radius_y), 0.0, 0.25, 12));
    points.extend(arc((radius_x, 1.0 - radius_y), (radius_x, radius_y), 0.25, 0.5, 12));
    points.extend(arc((radius_x, radius_y), (radius_x, radius_y), 0.5, 0.75, 12));
    points
}

const BLUE: [u8; 3] = [200, 221, 242];
const GREEN: [u8; 3] = [208, 232, 205];
const YELLOW: [u8; 3] = [255, 231, 153];
const RED: [u8; 3] = [246, 178, 178];
const GREY: [u8; 3] = [235, 235, 235];

static OUTLINES: [Outline; 34] = [
    Outline { group: "기본 도형", name: "이등변 삼각형", size: (30, 26), fill: BLUE, points: || vec![(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)] },
    Outline { group: "기본 도형", name: "직각 삼각형", size: (30, 26), fill: BLUE, points: || vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)] },
    Outline { group: "기본 도형", name: "마름모", size: (30, 30), fill: BLUE, points: || vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)] },
    Outline { group: "기본 도형", name: "평행사변형", size: (40, 24), fill: BLUE, points: || vec![(0.25, 0.0), (1.0, 0.0), (0.75, 1.0), (0.0, 1.0)] },
    Outline { group: "기본 도형", name: "사다리꼴", size: (40, 24), fill: BLUE, points: || vec![(0.22, 0.0), (0.78, 0.0), (1.0, 1.0), (0.0, 1.0)] },
    Outline { group: "기본 도형", name: "오각형", size: (30, 29), fill: BLUE, points: || star(5, 1.0) },
    Outline { group: "기본 도형", name: "육각형", size: (34, 30), fill: BLUE,
        points: || vec![(0.25, 0.0), (0.75, 0.0), (1.0, 0.5), (0.75, 1.0), (0.25, 1.0), (0.0, 0.5)] },
    Outline { group: "기본 도형", name: "팔각형", size: (30, 30), fill: BLUE,
        points: || vec![(0.3, 0.0), (0.7, 0.0), (1.0, 0.3), (1.0, 0.7), (0.7, 1.0), (0.3, 1.0), (0.0, 0.7), (0.0, 0.3)] },
    Outline { group: "기본 도형", name: "둥근 사각형", size: (40, 24), fill: BLUE, points: || rounded(0.12, 0.2) },
    Outline { group: "기본 도형", name: "십자형", size: (30, 30), fill: BLUE,
        points: || vec![(0.33, 0.0), (0.67, 0.0), (0.67, 0.33), (1.0, 0.33), (1.0, 0.67), (0.67, 0.67), (0.67, 1.0), (0.33, 1.0), (0.33, 0.67),
            (0.0, 0.67), (0.0, 0.33), (0.33, 0.33)] },
    Outline { group: "기본 도형", name: "기역자형", size: (30, 30), fill: BLUE,
        points: || vec![(0.0, 0.0), (0.35, 0.0), (0.35, 0.65), (1.0, 0.65), (1.0, 1.0), (0.0, 1.0)] },
    Outline { group: "기본 도형", name: "반원", size: (36, 18), fill: BLUE, points: || arc((0.5, 1.0), (0.5, 1.0), 0.5, 1.0, 48) },
    Outline { group: "화살표", name: "오른쪽 화살표", size: (40, 24), fill: GREEN,
        points: || vec![(0.0, 0.28), (0.62, 0.28), (0.62, 0.0), (1.0, 0.5), (0.62, 1.0), (0.62, 0.72), (0.0, 0.72)] },
    Outline { group: "화살표", name: "왼쪽 화살표", size: (40, 24), fill: GREEN,
        points: || vec![(1.0, 0.28), (0.38, 0.28), (0.38, 0.0), (0.0, 0.5), (0.38, 1.0), (0.38, 0.72), (1.0, 0.72)] },
    Outline { group: "화살표", name: "위쪽 화살표", size: (24, 40), fill: GREEN,
        points: || vec![(0.28, 1.0), (0.28, 0.38), (0.0, 0.38), (0.5, 0.0), (1.0, 0.38), (0.72, 0.38), (0.72, 1.0)] },
    Outline { group: "화살표", name: "아래쪽 화살표", size: (24, 40), fill: GREEN,
        points: || vec![(0.28, 0.0), (0.28, 0.62), (0.0, 0.62), (0.5, 1.0), (1.0, 0.62), (0.72, 0.62), (0.72, 0.0)] },
    Outline { group: "화살표", name: "양쪽 화살표", size: (50, 22), fill: GREEN,
        points: || vec![(0.0, 0.5), (0.24, 0.0), (0.24, 0.28), (0.76, 0.28), (0.76, 0.0), (1.0, 0.5), (0.76, 1.0), (0.76, 0.72), (0.24, 0.72), (0.24, 1.0)] },
    Outline { group: "화살표", name: "꺾쇠 화살표", size: (40, 24), fill: GREEN,
        points: || vec![(0.0, 0.0), (0.7, 0.0), (1.0, 0.5), (0.7, 1.0), (0.0, 1.0), (0.3, 0.5)] },
    Outline { group: "화살표", name: "오각 화살표", size: (40, 24), fill: GREEN, points: || vec![(0.0, 0.0), (0.7, 0.0), (1.0, 0.5), (0.7, 1.0), (0.0, 1.0)] },
    Outline { group: "화살표", name: "굽은 화살표", size: (34, 34), fill: GREEN,
        points: || vec![(0.0, 1.0), (0.0, 0.2), (0.6, 0.2), (0.6, 0.0), (1.0, 0.32), (0.6, 0.64), (0.6, 0.44), (0.26, 0.44), (0.26, 1.0)] },
    Outline { group: "별과 말풍선", name: "별 4각", size: (30, 30), fill: YELLOW, points: || star(4, 0.4) },
    Outline { group: "별과 말풍선", name: "별 5각", size: (30, 29), fill: YELLOW, points: || star(5, 0.382) },
    Outline { group: "별과 말풍선", name: "별 6각", size: (28, 32), fill: YELLOW, points: || star(6, 0.577) },
    Outline { group: "별과 말풍선", name: "별 12각", size: (32, 32), fill: YELLOW, points: || star(12, 0.7) },
    Outline { group: "별과 말풍선", name: "폭발", size: (36, 32), fill: YELLOW, points: || star(16, 0.55) },
    Outline { group: "별과 말풍선", name: "사각 말풍선", size: (40, 30), fill: GREY,
        points: || vec![(0.0, 0.0), (1.0, 0.0), (1.0, 0.75), (0.42, 0.75), (0.2, 1.0), (0.22, 0.75), (0.0, 0.75)] },
    Outline { group: "별과 말풍선", name: "둥근 말풍선", size: (40, 30), fill: GREY, points: speech_round },
    Outline { group: "별과 말풍선", name: "구름", size: (40, 28), fill: GREY, points: cloud },
    Outline { group: "별과 말풍선", name: "하트", size: (30, 27), fill: RED, points: heart },
    Outline { group: "순서도", name: "처리", size: (40, 22), fill: GREY, points: || vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] },
    Outline { group: "순서도", name: "판단", size: (40, 26), fill: GREY, points: || vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)] },
    Outline { group: "순서도", name: "시작과 끝", size: (40, 18), fill: GREY, points: || rounded(0.225, 0.5) },
    Outline { group: "순서도", name: "수동 입력", size: (40, 22), fill: GREY, points: || vec![(0.0, 0.25), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] },
    Outline { group: "순서도", name: "문서", size: (40, 26), fill: GREY, points: || {
        let mut points = vec![(0.0, 0.0), (1.0, 0.0)];
        points.extend((0..=32).map(|index| {
            let x = 1.0 - f64::from(index) / 32.0;
            (x, 0.88 + 0.1 * (std::f64::consts::TAU * x).sin())
        }));
        points
    } },
];

const MILLIMETRE: f64 = 7200.0 / 25.4;

fn piece(outline: &Outline) -> DrawingPiece {
    let length = |value: u32| (f64::from(value) * MILLIMETRE).round() as u32;
    DrawingPiece {
        points: (outline.points)(), fill: Some(outline.fill), line: [70, 70, 70], line_width: 34,
        size: (length(outline.size.0), length(outline.size.1)), paper_offset: (0, 0),
    }
}

fn outline_svg(outline: &Outline) -> String {
    let (width, height) = (outline.size.0 * 6, outline.size.1 * 6);
    let points: Vec<String> = (outline.points)().iter()
        .map(|(x, y)| format!("{:.2},{:.2}", x * f64::from(width) + 3.0, y * f64::from(height) + 3.0)).collect();
    let [red, green, blue] = outline.fill;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\"><polygon points=\"{}\" fill=\"rgb({red},{green},{blue})\" stroke=\"#464646\" stroke-width=\"1.5\"/></svg>",
        width + 6, height + 6, points.join(" "),
    )
}

/// What 넣기 in the gallery gives.
#[derive(Clone, Debug)]
pub(crate) enum GalleryChoice {
    Outline(DrawingPiece),
    /// A registered 그리기 조각.
    Piece(Vec<u8>),
    /// A registered 클립아트 picture.
    ClipArt(PathBuf),
}

const PIECES: &str = "내 그리기 조각";
const CLIPART: &str = "내 클립아트";

/// Where registered objects are kept, beside Jueony's other data files.
fn folder(group: &str) -> Option<PathBuf> {
    let name = if group == PIECES { "pieces" } else { "clipart" };
    Some(crate::phrases::user_data_folder()?.join("drawing-gallery").join(name))
}

#[derive(Clone)]
enum Entry {
    Own(usize),
    File(PathBuf),
}

fn entry_name(entry: &Entry) -> String {
    match entry {
        Entry::Own(index) => OUTLINES[*index].name.to_owned(),
        Entry::File(path) => path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
    }
}

fn entries(group: &str) -> Vec<Entry> {
    if group != PIECES && group != CLIPART {
        return OUTLINES.iter().enumerate().filter(|(_, outline)| outline.group == group).map(|(index, _)| Entry::Own(index)).collect();
    }
    let Some(folder) = folder(group) else { return Vec::new() };
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder).map(|found| found.flatten().map(|file| file.path()).filter(|path| {
        if group == PIECES { picture_files::extension(path) == "hwpx" } else { picture_files::is_picture(path) }
    }).collect()).unwrap_or_default();
    files.sort();
    files.into_iter().map(Entry::File).collect()
}

fn groups() -> Vec<&'static str> {
    let mut groups: Vec<&'static str> = Vec::new();
    for outline in &OUTLINES {
        if !groups.contains(&outline.group) {
            groups.push(outline.group);
        }
    }
    groups.extend([PIECES, CLIPART]);
    groups
}

fn thumbnail_path(piece: &Path) -> PathBuf {
    piece.with_extension("thumb")
}

fn preview(entry: &Entry) -> Option<Pixels> {
    let drawn = |svg: &str| {
        let ((width, height), _) = jueony_editor_native::picture_edits::svg_outlines(svg.as_bytes())?;
        Pixels::decode(&jueony_editor_native::picture_edits::svg_to_png(svg.as_bytes(), width as u32, height as u32)?)
    };
    match entry {
        Entry::Own(index) => drawn(&outline_svg(&OUTLINES[*index])),
        Entry::File(path) if picture_files::extension(path) == "hwpx" => Pixels::decode(&std::fs::read(thumbnail_path(path)).ok()?),
        Entry::File(path) => {
            let file = picture_files::load_picture(path, false).ok()?;
            match file.extension.as_str() {
                "svg" => drawn(std::str::from_utf8(&file.bytes).ok()?),
                "wmf" | "emf" => Pixels::decode(&jueony_editor_native::metafile_file_png(&file.bytes, file.pixels.0.min(600), file.pixels.1.min(600))?),
                _ => Pixels::decode(&file.bytes),
            }
        }
    }
}

const OK: u16 = IDOK.0 as u16;
const GROUPS: u16 = 11480;
const ITEMS: u16 = 11481;
const PREVIEW: u16 = 11482;
const SEARCH: u16 = 11483;
const FIND: u16 = 11484;
const RENAME: u16 = 11485;
const DELETE: u16 = 11486;
const NEW_NAME: u16 = 11487;
static LAYOUT: Layout = Layout { width: 600, height: 400, controls: &CONTROLS, decor: &[] };
static CONTROLS: [Control; 13] = [
    c(OK, Kind::DefaultButton, [506, 11, 82, 28], "넣기(&D)"),
    c(2, Kind::Button, [506, 45, 82, 28], "닫기"),
    c(0, Kind::Label, [16, 16, 64, 20], "찾을 파일"),
    field(SEARCH, [84, 15, 180, 22], ""),
    c(FIND, Kind::Button, [272, 14, 60, 24], "찾기(&F)"),
    c(0, Kind::Label, [16, 48, 150, 20], "선택할 꾸러미"),
    c(GROUPS, Kind::List, [16, 70, 150, 260], ""),
    c(0, Kind::Label, [178, 48, 150, 20], "개체 목록"),
    c(ITEMS, Kind::List, [178, 70, 150, 260], ""),
    c(PREVIEW, Kind::OwnerStatic, [340, 70, 248, 260], ""),
    field(NEW_NAME, [178, 346, 150, 22], ""),
    c(RENAME, Kind::Button, [340, 344, 118, 26], "개체 이름 바꾸기(&R)"),
    c(DELETE, Kind::Button, [466, 344, 118, 26], "개체 지우기(&E)"),
];

/// Shows 그리기마당.
pub(crate) fn choose(owner: HWND) -> Option<GalleryChoice> {
    let groups = groups();
    let shown: RefCell<Vec<Entry>> = RefCell::new(Vec::new());
    let picture: RefCell<Option<Pixels>> = RefCell::new(None);
    let outcome: RefCell<Option<GalleryChoice>> = RefCell::new(None);
    let group: Cell<usize> = Cell::new(0);
    let chosen = |window: HWND| form::list_row(window, ITEMS).and_then(|row| shown.borrow().get(row).cloned());
    let show_item = |window: HWND| {
        let entry = chosen(window);
        *picture.borrow_mut() = entry.as_ref().and_then(preview);
        let own = matches!(entry, Some(Entry::File(_)));
        for id in [RENAME, DELETE, NEW_NAME] {
            form::enable(window, id, own);
        }
        form::enable(window, OK, entry.is_some());
        form::set_text(window, NEW_NAME, &entry.filter(|_| own).map(|entry| entry_name(&entry)).unwrap_or_default());
        form::repaint(window, PREVIEW);
    };
    let show_list = |window: HWND, list: Vec<Entry>| {
        let names: Vec<String> = list.iter().map(entry_name).collect();
        *shown.borrow_mut() = list;
        form::fill_list(window, ITEMS, &names, Some(0));
        show_item(window);
    };
    let open = |window: HWND| {
        let names: Vec<String> = groups.iter().map(|name| (*name).to_owned()).collect();
        form::fill_list(window, GROUPS, &names, Some(0));
        show_list(window, entries(groups[0]));
    };
    let command = |window: HWND, id: u16, code: u16| {
        match (id, code) {
            (GROUPS, 1) => {
                if let Some(row) = form::list_row(window, GROUPS).filter(|row| *row < groups.len()) {
                    group.set(row);
                    show_list(window, entries(groups[row]));
                }
            }
            (ITEMS, 1) => show_item(window),
            (FIND, 0) => {
                let wanted = form::text(window, SEARCH).trim().to_lowercase();
                let found = groups.iter().flat_map(|name| entries(name))
                    .filter(|entry| wanted.is_empty() || entry_name(entry).to_lowercase().contains(&wanted)).collect();
                show_list(window, found);
            }
            (RENAME, 0) => {
                if let Some(Entry::File(path)) = chosen(window)
                    && let Some(name) = file_name(&form::text(window, NEW_NAME))
                {
                    let new = path.with_file_name(format!("{name}.{}", picture_files::extension(&path)));
                    if new != path && !new.exists() && std::fs::rename(&path, &new).is_ok() {
                        let _ = std::fs::rename(thumbnail_path(&path), thumbnail_path(&new));
                        show_list(window, entries(groups[group.get()]));
                    }
                }
            }
            (DELETE, 0) => {
                if let Some(Entry::File(path)) = chosen(window)
                    && form::confirm(window, "개체 지우기", "등록한 개체와 그 파일을 지웁니다. 되돌릴 수 없습니다. 지울까요?")
                    && std::fs::remove_file(&path).is_ok()
                {
                    let _ = std::fs::remove_file(thumbnail_path(&path));
                    show_list(window, entries(groups[group.get()]));
                }
            }
            (OK, 0) | (ITEMS, 2) => {
                let choice = match chosen(window) {
                    Some(Entry::Own(index)) => Some(GalleryChoice::Outline(piece(&OUTLINES[index]))),
                    Some(Entry::File(path)) if picture_files::extension(&path) == "hwpx" => std::fs::read(&path).ok().map(GalleryChoice::Piece),
                    Some(Entry::File(path)) => Some(GalleryChoice::ClipArt(path)),
                    None => None,
                };
                if choice.is_some() {
                    *outcome.borrow_mut() = choice;
                    form::close(window, OK);
                }
            }
            _ => return false,
        }
        true
    };
    let draw = |_: HWND, item: &DRAWITEMSTRUCT| {
        if item.CtlID as u16 != PREVIEW {
            return false;
        }
        form::draw_fitted(item, picture.borrow().as_ref());
        true
    };
    form::run(owner, &Form { title: "그리기마당", layout: &LAYOUT, open: &open, command: &command, draw: &draw });
    outcome.into_inner()
}

/// A name that can be a file's: no path and none of the characters Windows refuses.
fn file_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().filter(|ch| !ch.is_control() && !r#"\/:*?"<>|"#.contains(*ch)).take(80).collect();
    let name = name.trim_end_matches(['.', ' ']).to_owned();
    (!name.is_empty()).then_some(name)
}

fn free_path(folder: &Path, name: &str, extension: &str) -> PathBuf {
    let plain = folder.join(format!("{name}.{extension}"));
    if !plain.exists() {
        return plain;
    }
    (2..).map(|number| folder.join(format!("{name} {number}.{extension}"))).find(|path| !path.exists()).unwrap_or(plain)
}

/// 그리기마당에 등록 of a drawn object, with its small picture for the list.
pub(crate) fn register_piece(name: &str, piece: &[u8], thumbnail: Option<&[u8]>) -> Result<(), String> {
    register(PIECES, name, "hwpx", piece, thumbnail)
}

/// 그리기마당에 등록 of a picture.
pub(crate) fn register_clipart(name: &str, extension: &str, bytes: &[u8]) -> Result<(), String> {
    register(CLIPART, name, extension, bytes, None)
}

fn register(group: &str, name: &str, extension: &str, bytes: &[u8], thumbnail: Option<&[u8]>) -> Result<(), String> {
    let name = file_name(name).ok_or("등록할 이름을 입력하세요.")?;
    let folder = folder(group).ok_or("그리기마당 폴더를 쓸 수 없습니다.")?;
    let failed = |_| "그리기마당에 저장할 수 없습니다.".to_owned();
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let path = free_path(&folder, &name, extension);
    std::fs::write(&path, bytes).map_err(failed)?;
    if let Some(thumbnail) = thumbnail {
        let _ = std::fs::write(thumbnail_path(&path), thumbnail);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_outline_fits_its_box() {
        for outline in &OUTLINES {
            let points = (outline.points)();
            assert!(points.len() >= 3, "{}", outline.name);
            assert!(points.iter().all(|(x, y)| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y)), "{}", outline.name);
        }
        assert_eq!(groups().len(), 6);
        assert_eq!(file_name(" a/b:c. ").as_deref(), Some("abc"));
        assert_eq!(file_name("///"), None);
    }
}
