//! 격자 보기·격자 설정, 그리기 안내선, 개체 이동 안내선과 그 설정: what the page shows behind
//! or over the text, and where a dragged object is pulled to. Kept in the user's own settings.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED, CheckDlgButton, IsDlgButtonChecked};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowTextW, IDCANCEL, IDOK, SetWindowTextW, WM_CLOSE, WM_COMMAND,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, SPIN, c, field};

const FILE: &str = "object_grid.txt";
const DIPS_PER_MM: f64 = 96.0 / 25.4;

/// The grid and guide settings. Lengths are millimetres.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GridSettings {
    /// 0 점, 1 가로·세로 선, 2 가로 선, 3 세로 선.
    pub(crate) look: u8,
    pub(crate) across: f64,
    pub(crate) down: f64,
    /// 격자 기준 위치: from the paper's corner instead of the body's.
    pub(crate) from_paper: bool,
    /// 격자 위치: over the text instead of behind it.
    pub(crate) over_text: bool,
    /// 격자 이동 방식: 0 자유 이동, 1 격자 자석, 2 격자에만.
    pub(crate) movement: u8,
    /// How near an edge must come to be pulled, in millimetres.
    pub(crate) reach: f64,
    /// 개체 이동 안내선: the edges and middles of the body, of the paper and of other objects.
    pub(crate) guide_body: bool,
    pub(crate) guide_paper: bool,
    pub(crate) guide_objects: bool,
    pub(crate) guide_middles: bool,
    /// Whether the object guides pull, or are only shown.
    pub(crate) guide_pull: bool,
    pub(crate) guide_reach: f64,
    /// 그리기 안내선: (세로선, where from the paper's middle). The first two are Hangul's cross.
    pub(crate) lines: Vec<(bool, f64)>,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            look: 0, across: 6.0, down: 5.0, from_paper: false, over_text: false, movement: 0, reach: 2.0,
            guide_body: true, guide_paper: true, guide_objects: true, guide_middles: true, guide_pull: true, guide_reach: 1.5,
            lines: vec![(true, 0.0), (false, 0.0)],
        }
    }
}

thread_local! {
    static SETTINGS: RefCell<Option<GridSettings>> = const { RefCell::new(None) };
    static EDITED: RefCell<Option<GridSettings>> = const { RefCell::new(None) };
    static CHOSEN: Cell<bool> = const { Cell::new(false) };
}

fn parse(text: &str) -> GridSettings {
    let mut settings = GridSettings::default();
    let mut lines = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        let number = value.parse::<f64>().ok().filter(|number| number.is_finite());
        let on = value == "1";
        match key.trim() {
            "look" => settings.look = number.map_or(0, |look| look.clamp(0.0, 3.0) as u8),
            "across" => settings.across = number.map_or(6.0, |length| length.clamp(1.0, 100.0)),
            "down" => settings.down = number.map_or(5.0, |length| length.clamp(1.0, 100.0)),
            "from_paper" => settings.from_paper = on,
            "over_text" => settings.over_text = on,
            "movement" => settings.movement = number.map_or(0, |way| way.clamp(0.0, 2.0) as u8),
            "reach" => settings.reach = number.map_or(2.0, |length| length.clamp(0.1, 20.0)),
            "guide_body" => settings.guide_body = on,
            "guide_paper" => settings.guide_paper = on,
            "guide_objects" => settings.guide_objects = on,
            "guide_middles" => settings.guide_middles = on,
            "guide_pull" => settings.guide_pull = on,
            "guide_reach" => settings.guide_reach = number.map_or(1.5, |length| length.clamp(0.1, 20.0)),
            "line_x" | "line_y" => lines.extend(number.filter(|_| lines.len() < 32).map(|place| (key.trim() == "line_x", place))),
            _ => {}
        }
    }
    if !lines.is_empty() {
        settings.lines = lines;
    }
    settings
}

fn format(settings: &GridSettings) -> String {
    let on = |value: bool| u8::from(value);
    let mut text = format!(
        "look={}\nacross={}\ndown={}\nfrom_paper={}\nover_text={}\nmovement={}\nreach={}\nguide_body={}\nguide_paper={}\nguide_objects={}\nguide_middles={}\nguide_pull={}\nguide_reach={}\n",
        settings.look, settings.across, settings.down, on(settings.from_paper), on(settings.over_text), settings.movement, settings.reach,
        on(settings.guide_body), on(settings.guide_paper), on(settings.guide_objects), on(settings.guide_middles), on(settings.guide_pull),
        settings.guide_reach,
    );
    for (upright, place) in &settings.lines {
        text.push_str(&format!("{}={place}\n", if *upright { "line_x" } else { "line_y" }));
    }
    text
}

pub(crate) fn settings() -> GridSettings {
    SETTINGS.with_borrow_mut(|known| known.get_or_insert_with(|| {
        let saved = if cfg!(test) { None } else { crate::phrases::named_file(FILE).and_then(|path| std::fs::read_to_string(path).ok()) };
        saved.map_or_else(GridSettings::default, |text| parse(&text))
    }).clone())
}

/// Keeps `settings` for this and later runs; false when the file could not be written.
pub(crate) fn save(settings: GridSettings) -> bool {
    let text = format(&settings);
    SETTINGS.set(Some(settings));
    cfg!(test) || crate::phrases::named_file(FILE).is_some_and(|path| std::fs::write(path, text).is_ok())
}

/// A page as the grid sees it: the paper and, when known, the body, in page DIPs
/// (left, top, right, bottom).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sheet {
    pub(crate) paper: (f64, f64),
    pub(crate) body: Option<(f64, f64, f64, f64)>,
}

/// Where one 그리기 안내선 stands: (upright, page DIPs).
pub(crate) fn guide_place(line: (bool, f64), sheet: Sheet) -> (bool, f64) {
    let middle = if line.0 { sheet.paper.0 } else { sheet.paper.1 } / 2.0;
    (line.0, middle + line.1 * DIPS_PER_MM)
}

/// The grid's first crossing and its steps, in page DIPs.
pub(crate) fn grid_steps(settings: &GridSettings, sheet: Sheet) -> ((f64, f64), (f64, f64)) {
    let origin = match sheet.body {
        Some((left, top, _, _)) if !settings.from_paper => (left, top),
        _ => (0.0, 0.0),
    };
    (origin, (settings.across * DIPS_PER_MM, settings.down * DIPS_PER_MM))
}

/// How a dragged thing is pulled: the correction to add and the guide lines to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pull {
    pub(crate) dx: f64,
    pub(crate) dy: f64,
    /// (upright, place, from, to) in page DIPs.
    pub(crate) lines: Vec<(bool, f64, f64, f64)>,
}

/// One candidate place an edge may be pulled to: the place and the stretch its line is drawn over.
type Target = (f64, f64, f64);

fn nearest(edges: &[f64], targets: &[Target], reach: f64) -> Option<(f64, Target)> {
    edges.iter().flat_map(|edge| targets.iter().map(move |target| (target.0 - edge, *target)))
        .filter(|(away, _)| away.abs() <= reach)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

fn grid_pull(edges: &[f64], origin: f64, step: f64, reach: f64) -> Option<f64> {
    if step <= 0.0 {
        return None;
    }
    edges.iter().map(|edge| origin + ((edge - origin) / step).round() * step - edge)
        .filter(|away| away.abs() <= reach)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

/// Pulls the edges `xs` and `ys` of a dragged box to the guides and the grid that are shown.
/// `others` are the other objects' boxes (left, top, right, bottom); `zoom` keeps the pull no
/// stronger than a few pixels on the screen.
pub(crate) fn pull(xs: &[f64], ys: &[f64], sheet: Sheet, others: &[(f64, f64, f64, f64)], zoom: f64) -> Pull {
    let settings = settings();
    let mut pulled = Pull::default();
    let near = |millimetres: f64| (millimetres * DIPS_PER_MM).min(8.0 / zoom.max(0.05));
    let (mut upright, mut level): (Vec<Target>, Vec<Target>) = (Vec::new(), Vec::new());
    let drawing = crate::hangul_chrome::view_flag("그리기 안내선");
    if drawing {
        for line in &settings.lines {
            let (is_upright, place) = guide_place(*line, sheet);
            if is_upright { upright.push((place, place, place)) } else { level.push((place, place, place)) }
        }
    }
    let moving = crate::hangul_chrome::view_flag("개체 이동 안내선");
    if moving {
        let (width, height) = sheet.paper;
        let mut add = |(left, top, right, bottom): (f64, f64, f64, f64), middles: bool, edges: bool| {
            if edges {
                upright.extend([(left, top, bottom), (right, top, bottom)]);
                level.extend([(top, left, right), (bottom, left, right)]);
            }
            if middles {
                upright.push(((left + right) / 2.0, top, bottom));
                level.push(((top + bottom) / 2.0, left, right));
            }
        };
        if settings.guide_paper {
            add((0.0, 0.0, width, height), settings.guide_middles, false);
        }
        if let Some(body) = sheet.body.filter(|_| settings.guide_body) {
            add(body, settings.guide_middles, true);
        }
        if settings.guide_objects {
            for other in others {
                add(*other, settings.guide_middles, true);
            }
        }
    }
    let reach = near(settings.guide_reach);
    let x = nearest(xs, &upright, reach);
    let y = nearest(ys, &level, reach);
    let pulls = drawing || settings.guide_pull;
    let span = |edges: &[f64]| (edges.iter().copied().fold(f64::MAX, f64::min), edges.iter().copied().fold(f64::MIN, f64::max));
    if let Some((away, (place, from, to))) = x {
        pulled.dx = if pulls { away } else { 0.0 };
        let (low, high) = span(ys);
        pulled.lines.push((true, place, from.min(low), to.max(high)));
    }
    if let Some((away, (place, from, to))) = y {
        pulled.dy = if pulls { away } else { 0.0 };
        let (low, high) = span(xs);
        pulled.lines.push((false, place, from.min(low), to.max(high)));
    }
    if settings.movement > 0 && crate::hangul_chrome::view_flag("격자") {
        let ((left, top), (across, down)) = grid_steps(&settings, sheet);
        let (reach_x, reach_y) = if settings.movement == 2 { (across, down) } else { (near(settings.reach), near(settings.reach)) };
        if x.is_none() || !pulls {
            pulled.dx = grid_pull(&xs[..xs.len().min(1)], left, across, reach_x).unwrap_or(0.0);
        }
        if y.is_none() || !pulls {
            pulled.dy = grid_pull(&ys[..ys.len().min(1)], top, down, reach_y).unwrap_or(0.0);
        }
    }
    pulled
}

const OK: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const LOOK: u16 = 3700;
const ACROSS: u16 = 3710;
const DOWN: u16 = 3711;
const ORIGIN: u16 = 3712;
const PLACE: u16 = 3714;
const MOVEMENT: u16 = 3716;
const REACH: u16 = 3720;
const SHOW: u16 = 3730;

static GRID_LAYOUT: Layout = Layout { width: 426, height: 372, controls: &GRID_CONTROLS, decor: &[] };

static GRID_CONTROLS: [Control; 28] = [
    c(OK, Kind::DefaultButton, [334, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [334, 45, 80, 28], "취소"),
    c(SHOW, Kind::Check, [24, 18, 200, 20], "격자 보기(&S)"),
    c(0, Kind::Section, [24, 50, 290, 16], "격자 모양"),
    c(LOOK, Kind::Radio, [36, 74, 60, 20], "점(&P)"),
    c(LOOK + 1, Kind::Radio, [100, 74, 100, 20], "가로/세로 선(&L)"),
    c(LOOK + 2, Kind::Radio, [206, 74, 64, 20], "가로 선"),
    c(LOOK + 3, Kind::Radio, [272, 74, 64, 20], "세로 선"),
    c(0, Kind::Section, [24, 106, 290, 16], "격자 간격"),
    c(0, Kind::Label, [36, 132, 36, 20], "가로"),
    field(ACROSS, [76, 133, 50, 18], "mm"),
    c(ACROSS + SPIN, Kind::Spin, [157, 129, 15, 25], ""),
    c(0, Kind::Label, [186, 132, 36, 20], "세로"),
    field(DOWN, [224, 133, 50, 18], "mm"),
    c(DOWN + SPIN, Kind::Spin, [305, 129, 15, 25], ""),
    c(0, Kind::Section, [24, 166, 290, 16], "격자 기준 위치"),
    c(ORIGIN, Kind::Radio, [36, 190, 100, 20], "쪽(&G)"),
    c(ORIGIN + 1, Kind::Radio, [140, 190, 100, 20], "종이(&A)"),
    c(0, Kind::Section, [24, 222, 290, 16], "격자 위치"),
    c(PLACE, Kind::Radio, [36, 246, 100, 20], "글 뒤로(&B)"),
    c(PLACE + 1, Kind::Radio, [140, 246, 100, 20], "글 앞으로(&F)"),
    c(0, Kind::Section, [24, 278, 290, 16], "격자 이동 방식"),
    c(MOVEMENT, Kind::Radio, [36, 302, 90, 20], "자유 이동(&M)"),
    c(MOVEMENT + 1, Kind::Radio, [140, 302, 90, 20], "격자 자석(&N)"),
    c(MOVEMENT + 2, Kind::Radio, [244, 302, 90, 20], "격자에만(&O)"),
    c(0, Kind::Label, [36, 332, 92, 20], "자석 효과 범위"),
    field(REACH, [134, 333, 50, 18], "mm"),
    c(REACH + SPIN, Kind::Spin, [215, 329, 15, 25], ""),
];

const G_BODY: u16 = 3740;
const G_PAPER: u16 = 3741;
const G_OBJECTS: u16 = 3742;
const G_MIDDLES: u16 = 3743;
const G_PULL: u16 = 3744;
const G_REACH: u16 = 3745;

static GUIDE_LAYOUT: Layout = Layout { width: 396, height: 262, controls: &GUIDE_CONTROLS, decor: &[] };

static GUIDE_CONTROLS: [Control; 13] = [
    c(OK, Kind::DefaultButton, [304, 11, 80, 28], "설정(&D)"),
    c(CANCEL, Kind::Button, [304, 45, 80, 28], "취소"),
    c(SHOW, Kind::Check, [24, 18, 220, 20], "개체 이동 안내선 보기(&V)"),
    c(0, Kind::Section, [24, 50, 260, 16], "안내선을 보일 기준"),
    c(G_BODY, Kind::Check, [36, 74, 240, 20], "쪽 본문의 가장자리(&E)"),
    c(G_PAPER, Kind::Check, [36, 98, 240, 20], "종이의 가운데(&P)"),
    c(G_OBJECTS, Kind::Check, [36, 122, 240, 20], "다른 개체의 가장자리(&O)"),
    c(G_MIDDLES, Kind::Check, [36, 146, 240, 20], "본문과 다른 개체의 가운데(&C)"),
    c(0, Kind::Section, [24, 178, 260, 16], "이동 방식"),
    c(G_PULL, Kind::Check, [36, 202, 240, 20], "안내선에 맞추어 붙이기(&S)"),
    c(0, Kind::Label, [36, 230, 92, 20], "자석 효과 범위"),
    field(G_REACH, [134, 231, 50, 18], "mm"),
    c(G_REACH + SPIN, Kind::Spin, [215, 227, 15, 25], ""),
];

fn open(owner: HWND, title: &str, layout: &'static Layout, guides: bool) -> bool {
    EDITED.set(Some(settings()));
    CHOSEN.set(false);
    let template = hd::template(title, layout);
    if let Ok(instance) = unsafe { GetModuleHandleW(None) } {
        unsafe {
            DialogBoxIndirectParamW(
                Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner), Some(dialog_proc), LPARAM(isize::from(guides)),
            )
        };
    }
    let edited = EDITED.take();
    CHOSEN.get() && edited.is_some_and(save)
}

/// 격자 설정. True when 설정 was pressed and the settings are kept.
pub(crate) fn edit_grid(owner: HWND) -> bool {
    open(owner, "격자 설정", &GRID_LAYOUT, false)
}

/// 개체 이동 안내선 설정. True when 설정 was pressed and the settings are kept.
pub(crate) fn edit_guides(owner: HWND) -> bool {
    open(owner, "개체 이동 안내선 설정", &GUIDE_LAYOUT, true)
}

fn set_text(window: HWND, id: u16, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

/// The length typed in a field; None leaves the dialog open on it.
fn length(window: HWND, id: u16, low: f64, high: f64) -> Option<f64> {
    let control = unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()?;
    let mut buffer = [0_u16; 64];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    let value = String::from_utf16_lossy(&buffer[..read]).trim().trim_end_matches("mm").trim().parse::<f64>().ok()
        .filter(|value| (low..=high).contains(value));
    if value.is_none() {
        let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(control)) };
    }
    value
}

fn check(window: HWND, id: u16, on: bool) {
    let _ = unsafe { CheckDlgButton(window, i32::from(id), if on { BST_CHECKED } else { BST_UNCHECKED }) };
}

fn checked(window: HWND, id: u16) -> bool {
    unsafe { IsDlgButtonChecked(window, i32::from(id)) == BST_CHECKED.0 }
}

fn picked(window: HWND, first: u16, count: u16) -> u8 {
    (0..count).find(|index| checked(window, first + index)).unwrap_or(0) as u8
}

fn fill(window: HWND, guides: bool) {
    let Some(settings) = EDITED.with_borrow(Clone::clone) else { return };
    if guides {
        check(window, SHOW, crate::hangul_chrome::view_flag("개체 이동 안내선"));
        for (id, on) in [(G_BODY, settings.guide_body), (G_PAPER, settings.guide_paper), (G_OBJECTS, settings.guide_objects),
            (G_MIDDLES, settings.guide_middles), (G_PULL, settings.guide_pull)]
        {
            check(window, id, on);
        }
        set_text(window, G_REACH, &format!("{:.2}", settings.guide_reach));
        return;
    }
    check(window, SHOW, crate::hangul_chrome::view_flag("격자"));
    for index in 0..4 {
        check(window, LOOK + index, u16::from(settings.look) == index);
    }
    for index in 0..3 {
        check(window, MOVEMENT + index, u16::from(settings.movement) == index);
    }
    check(window, ORIGIN, !settings.from_paper);
    check(window, ORIGIN + 1, settings.from_paper);
    check(window, PLACE, !settings.over_text);
    check(window, PLACE + 1, settings.over_text);
    set_text(window, ACROSS, &format!("{:.2}", settings.across));
    set_text(window, DOWN, &format!("{:.2}", settings.down));
    set_text(window, REACH, &format!("{:.2}", settings.reach));
}

/// Takes the dialog's values; false keeps it open on a wrong length.
fn take(window: HWND) -> bool {
    let guides = unsafe { GetDlgItem(Some(window), i32::from(G_REACH)) }.is_ok();
    let Some(mut settings) = EDITED.with_borrow(Clone::clone) else { return true };
    if guides {
        let Some(reach) = length(window, G_REACH, 0.1, 20.0) else { return false };
        settings.guide_reach = reach;
        settings.guide_body = checked(window, G_BODY);
        settings.guide_paper = checked(window, G_PAPER);
        settings.guide_objects = checked(window, G_OBJECTS);
        settings.guide_middles = checked(window, G_MIDDLES);
        settings.guide_pull = checked(window, G_PULL);
    } else {
        let (Some(across), Some(down)) = (length(window, ACROSS, 1.0, 100.0), length(window, DOWN, 1.0, 100.0)) else { return false };
        let Some(reach) = length(window, REACH, 0.1, 20.0) else { return false };
        (settings.across, settings.down, settings.reach) = (across, down, reach);
        settings.look = picked(window, LOOK, 4);
        settings.movement = picked(window, MOVEMENT, 3);
        settings.from_paper = checked(window, ORIGIN + 1);
        settings.over_text = checked(window, PLACE + 1);
    }
    let flag = if guides { "개체 이동 안내선" } else { "격자" };
    if checked(window, SHOW) != crate::hangul_chrome::view_flag(flag) {
        crate::hangul_chrome::toggle_view_flag(flag);
    }
    EDITED.set(Some(settings));
    CHOSEN.set(true);
    true
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        let guides = parameter.0 != 0;
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, if guides { &GUIDE_LAYOUT } else { &GRID_LAYOUT });
        fill(window, guides);
        return 1;
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    let id = word.0 as u16;
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_COMMAND if (word.0 >> 16) as u16 == 0 => {
            // The four radio groups: the template makes one tab group, so each group is kept here.
            for (first, count) in [(LOOK, 4), (ORIGIN, 2), (PLACE, 2), (MOVEMENT, 3)] {
                if (first..first + count).contains(&id) {
                    for other in first..first + count {
                        check(window, other, other == id);
                    }
                    return 1;
                }
            }
            match id {
                OK => {
                    if take(window) {
                        let _ = unsafe { EndDialog(window, OK as isize) };
                    }
                    1
                }
                CANCEL => {
                    let _ = unsafe { EndDialog(window, CANCEL as isize) };
                    1
                }
                _ => 0,
            }
        }
        _ => 0,
    }
}
