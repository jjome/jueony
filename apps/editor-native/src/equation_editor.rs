//! Hangul 2024's 수식 편집기 (Ctrl+N,M, and editing a chosen equation): two tool bars of
//! templates and symbols, the equation above and its script below, and 넣기 (or Shift+Esc).
//! Positions follow Hangul's window (1000 x 600 with its title bar), read through UI Automation
//! on 2026-12-12. Hangul edits the equation itself in the upper pane; Jueony edits the script and
//! shows the equation above it as readable text, because its page renderer only draws a few
//! equation shapes.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DEFAULT_CHARSET, DT_LEFT, DT_NOPREFIX, DT_WORDBREAK, DeleteObject, DrawTextW, FillRect,
    GetStockObject, HBRUSH, HGDIOBJ, InvalidateRect, LOGFONTW, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DLGTEMPLATE, DestroyMenu, DialogBoxIndirectParamW, EndDialog, GetDlgItem,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextW, IDCANCEL, IDOK, MF_STRING, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, TPM_RETURNCMD, TrackPopupMenu, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_DRAWITEM,
    WM_INITDIALOG,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, field, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const SCRIPT: u16 = 2700;
const PREVIEW: u16 = 2701;
const COMMAND: u16 = 2702;
const ZOOM: u16 = 2703;
const ZOOM_OUT: u16 = 2704;
const ZOOM_IN: u16 = 2705;
const PREVIOUS: u16 = 2706;
const NEXT: u16 = 2707;
/// Tool bar buttons: the index into `TOOLS` is the id less `TOOL`.
const TOOL: u16 = 2720;
const EN_CHANGE: u16 = 0x0300;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// The 화면 확대 steps, in percent.
const ZOOMS: [u16; 6] = [100, 150, 200, 250, 300, 400];
const ZOOM_LABELS: [&str; 6] = ["100%", "150%", "200%", "250%", "300%", "400%"];
const DEFAULT_ZOOM: usize = 2;

/// What a tool bar button puts into the script: one template, or a menu of them.
enum Tool {
    Insert(&'static str),
    Menu(&'static [(&'static str, &'static str)]),
}

/// Tool bar buttons in Hangul's order: (name, what it inserts). Scripts follow Hangul's
/// equation language; `{}` marks a box to fill, and the caret goes into the first one.
static TOOLS: [(&str, Tool); 22] = [
    ("첨자", Tool::Menu(&[("위첨자  A^{}", "^{}"), ("아래첨자  A_{}", "_{}"), ("위아래 첨자  A^{}_{}", "^{}_{}"), ("왼쪽 위첨자  LSUP", "{} LSUP {}"), ("왼쪽 아래첨자  LSUB", "{} LSUB {}")])),
    ("장식 기호", Tool::Menu(&[("hat", "hat {}"), ("check", "check {}"), ("tilde", "tilde {}"), ("acute", "acute {}"), ("grave", "grave {}"), ("dot", "dot {}"), ("ddot", "ddot {}"), ("bar", "bar {}"), ("vec", "vec {}"), ("dyad", "dyad {}"), ("under", "under {}"), ("arch", "arch {}")])),
    ("분수", Tool::Insert("{} over {}")),
    ("근호", Tool::Insert("sqrt {}")),
    ("합", Tool::Menu(&[("∑  sum", "sum from {} to {}"), ("∏  prod", "prod from {} to {}"), ("∐  coprod", "coprod from {} to {}"), ("⋃  bigcup", "bigcup from {} to {}"), ("⋂  bigcap", "bigcap from {} to {}"), ("⨁  bigoplus", "bigoplus from {} to {}"), ("⨂  bigotimes", "bigotimes from {} to {}")])),
    ("적분", Tool::Menu(&[("∫  int", "int from {} to {}"), ("∬  dint", "dint from {} to {}"), ("∭  tint", "tint from {} to {}"), ("∮  oint", "oint from {} to {}"), ("∯  odint", "odint from {} to {}"), ("∰  otint", "otint from {} to {}")])),
    ("극한", Tool::Menu(&[("lim", "lim from {}"), ("Lim", "Lim from {}"), ("lim  {} -> {}", "lim from {{} -> {}}")])),
    ("세로 나눗셈", Tool::Insert("LONGDIV {} {} {}")),
    ("최소공배수/최대공약수", Tool::Insert("LADDER {}")),
    ("2진수로 변환", Tool::Insert("SLADDER {}")),
    ("상호 관계", Tool::Menu(&[("→ 위아래 글자", "rel {->} {} {}"), ("← 위아래 글자", "rel {<-} {} {}"), ("⇒ 위아래 글자", "rel {=>} {} {}"), ("= 위 글자", "buildrel {} {=}")])),
    ("괄호", Tool::Menu(&[("( )", "left ( {} right )"), ("[ ]", "left [ {} right ]"), ("{ }", "left lbrace {} right rbrace"), ("< >", "left < {} right >"), ("| |", "left | {} right |"), ("‖ ‖", "left DLINE {} right DLINE")])),
    ("경우", Tool::Insert("cases{{} & {} # {} & {}}")),
    ("세로 쌓기", Tool::Insert("pile{{} # {}}")),
    ("행렬", Tool::Menu(&[("행렬", "matrix{{} & {} # {} & {}}"), ("( ) 행렬", "pmatrix{{} & {} # {} & {}}"), ("[ ] 행렬", "bmatrix{{} & {} # {} & {}}"), ("| | 행렬", "dmatrix{{} & {} # {} & {}}")])),
    ("줄 맞춤", Tool::Insert("&")),
    ("줄 바꿈", Tool::Insert(" # ")),
    ("그리스 대문자", Tool::Menu(&GREEK_CAPITALS)),
    ("그리스 소문자", Tool::Menu(&GREEK_SMALL)),
    ("그리스 기호", Tool::Menu(&[("ϑ  vartheta", "vartheta"), ("ϖ  varpi", "varpi"), ("ς  varsigma", "varsigma"), ("ϕ  varphi", "varphi"), ("ϵ  varepsilon", "varepsilon"), ("ϱ  varrho", "varrho"), ("ℏ  hbar", "hbar"), ("ℓ  ell", "ell")])),
    ("합, 집합 기호", Tool::Menu(&[("∪  cup", " cup "), ("∩  cap", " cap "), ("⊂  subset", " subset "), ("⊃  supset", " supset "), ("⊆  subseteq", " subseteq "), ("⊇  supseteq", " supseteq "), ("∈  in", " in "), ("∉  notin", " notin "), ("∅  emptyset", "emptyset")])),
    ("연산, 논리 기호", Tool::Menu(&[("±  +-", " +- "), ("∓  -+", " -+ "), ("×  times", " times "), ("÷  div", " div "), ("·  cdot", " cdot "), ("≠  !=", " != "), ("≤  <=", " <= "), ("≥  >=", " >= "), ("≈  approx", " approx "), ("≡  equiv", " equiv "), ("∝  propto", " propto "), ("¬  lnot", " lnot "), ("∧  wedge", " wedge "), ("∨  vee", " vee ")])),
];

/// Tool bar buttons after `TOOLS`: 화살표 and 기타 기호.
static MORE_TOOLS: [(&str, Tool); 2] = [
    ("화살표", Tool::Menu(&[("→  ->", " -> "), ("←  <-", " <- "), ("↔  <->", " <-> "), ("⇒  =>", " => "), ("⇐  LEFTARROW", " LEFTARROW "), ("⇔  <=>", " <=> "), ("↑  uparrow", " uparrow "), ("↓  downarrow", " downarrow "), ("↦  mapsto", " mapsto ")])),
    ("기타 기호", Tool::Menu(&[("∞  inf", "inf"), ("∂  partial", "partial"), ("∇  nabla", "nabla"), ("∴  therefore", " therefore "), ("∵  because", " because "), ("∠  angle", "angle "), ("°  deg", "deg"), ("′  prime", "prime"), ("…  cdots", " cdots "), ("∀  forall", "forall "), ("∃  exist", "exist ")])),
];

static GREEK_CAPITALS: [(&str, &str); 24] = [
    ("Α  ALPHA", "ALPHA"), ("Β  BETA", "BETA"), ("Γ  GAMMA", "GAMMA"), ("Δ  DELTA", "DELTA"), ("Ε  EPSILON", "EPSILON"), ("Ζ  ZETA", "ZETA"),
    ("Η  ETA", "ETA"), ("Θ  THETA", "THETA"), ("Ι  IOTA", "IOTA"), ("Κ  KAPPA", "KAPPA"), ("Λ  LAMBDA", "LAMBDA"), ("Μ  MU", "MU"),
    ("Ν  NU", "NU"), ("Ξ  XI", "XI"), ("Ο  OMICRON", "OMICRON"), ("Π  PI", "PI"), ("Ρ  RHO", "RHO"), ("Σ  SIGMA", "SIGMA"),
    ("Τ  TAU", "TAU"), ("Υ  UPSILON", "UPSILON"), ("Φ  PHI", "PHI"), ("Χ  CHI", "CHI"), ("Ψ  PSI", "PSI"), ("Ω  OMEGA", "OMEGA"),
];

static GREEK_SMALL: [(&str, &str); 24] = [
    ("α  alpha", "alpha"), ("β  beta", "beta"), ("γ  gamma", "gamma"), ("δ  delta", "delta"), ("ε  epsilon", "epsilon"), ("ζ  zeta", "zeta"),
    ("η  eta", "eta"), ("θ  theta", "theta"), ("ι  iota", "iota"), ("κ  kappa", "kappa"), ("λ  lambda", "lambda"), ("μ  mu", "mu"),
    ("ν  nu", "nu"), ("ξ  xi", "xi"), ("ο  omicron", "omicron"), ("π  pi", "pi"), ("ρ  rho", "rho"), ("σ  sigma", "sigma"),
    ("τ  tau", "tau"), ("υ  upsilon", "upsilon"), ("φ  phi", "phi"), ("χ  chi", "chi"), ("ψ  psi", "psi"), ("ω  omega", "omega"),
];

/// Where each tool bar button sits, in the order of `TOOLS` then `MORE_TOOLS`. Positions are
/// Hangul's, less its title bar and edge.
const TOOL_RECTS: [[i32; 4]; 24] = [
    [18, 6, 40, 24], [62, 6, 40, 24], [106, 6, 24, 24], [134, 6, 24, 24], [162, 6, 40, 24], [206, 6, 40, 24],
    [250, 6, 40, 24], [309, 6, 24, 24], [337, 6, 24, 24], [365, 6, 24, 24], [408, 6, 40, 24], [452, 6, 40, 24],
    [496, 6, 24, 24], [524, 6, 24, 24], [552, 6, 40, 24], [611, 6, 24, 24], [639, 6, 24, 24],
    [18, 38, 40, 24], [62, 38, 40, 24], [106, 38, 40, 24], [150, 38, 40, 24], [194, 38, 40, 24],
    [238, 38, 40, 24], [282, 38, 40, 24],
];

/// Short captions for the tool bar buttons (Hangul draws icons; Jueony writes what they make).
const TOOL_CAPTIONS: [&str; 24] = [
    "A₁▾", "Â▾", "a/b", "√", "∑▾", "∫▾", "lim▾", "÷", "공", "2진", "⇄▾", "( )▾", "{", "⋮", "▦▾", "&", "↵",
    "Α▾", "α▾", "ϑ▾", "∪▾", "±▾", "→▾", "∞▾",
];

const fn tool(index: usize) -> Control {
    // The three Hangul tools for school arithmetic need its own layout of long division.
    let enabled = !matches!(index, 7 | 8 | 9);
    Control { enabled, ..c(TOOL + index as u16, Kind::Button, TOOL_RECTS[index], TOOL_CAPTIONS[index]) }
}

static LAYOUT: Layout = Layout {
    width: 998,
    height: 568,
    controls: &CONTROLS,
    decor: &[Decor::Rule([0, 33, 998]), Decor::Rule([0, 65, 998]), Decor::Rule([0, 412, 998])],
};

static CONTROLS: [Control; 43] = [
    tool(0), tool(1), tool(2), tool(3), tool(4), tool(5), tool(6), tool(7), tool(8), tool(9), tool(10), tool(11),
    tool(12), tool(13), tool(14), tool(15), tool(16),
    c(PREVIOUS, Kind::Button, [682, 6, 24, 24], "←"),
    c(NEXT, Kind::Button, [710, 6, 24, 24], "→"),
    // Hangul converts to and from other equation formats here.
    off(2708, Kind::Button, [753, 6, 40, 24], "형식▾"),
    c(INSERT, Kind::DefaultButton, [812, 6, 44, 24], "넣기"),
    tool(17), tool(18), tool(19), tool(20), tool(21), tool(22), tool(23),
    field(COMMAND, [345, 41, 91, 18], ""),
    // Jueony keeps no equation macros, and its insertion takes the script with the document's
    // equation font, size and colour.
    off(2709, Kind::Button, [444, 38, 40, 24], "매크로▾"),
    off(2710, Kind::Button, [488, 38, 24, 24], "※"),
    off(2711, Kind::Button, [531, 38, 24, 24], "a"),
    off(2712, Kind::Button, [559, 38, 24, 24], "≡"),
    off(2713, Kind::Combo, [602, 38, 95, 24], ""),
    off(2714, Kind::Combo, [701, 38, 91, 24], ""),
    off(2715, Kind::Button, [796, 38, 40, 24], "가▾"),
    c(ZOOM, Kind::Combo, [840, 38, 91, 24], ""),
    c(PREVIEW, Kind::OwnerStatic, [2, 68, 994, 342], ""),
    c(SCRIPT, Kind::TextArea, [8, 419, 982, 84], ""),
    off(2716, Kind::Check, [793, 512, 112, 18], "명령어 자동 완성"),
    c(ZOOM_OUT, Kind::Button, [912, 509, 24, 24], "−"),
    c(ZOOM_IN, Kind::Button, [938, 509, 24, 24], "+"),
    c(0, Kind::Status, [8, 512, 760, 40], "아래 칸에 수식 스크립트를 입력합니다. 넣기 단추나 Shift+Esc로 본문에 넣습니다."),
];

struct State {
    script: RefCell<String>,
    zoom: Cell<usize>,
    chosen: RefCell<Option<String>>,
}

/// Opens 수식 편집기 with `script`; returns the script to insert when 넣기 (or Shift+Esc) is
/// pressed with something in it.
pub(crate) fn edit(owner: HWND, script: &str) -> Option<String> {
    let state = State { script: RefCell::new(script.to_owned()), zoom: Cell::new(DEFAULT_ZOOM), chosen: RefCell::new(None) };
    let template = hd::template("수식 편집기", &LAYOUT);
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    state.chosen.take()
}

/// The script as the document stores it: one line, with `#` for Hangul's line breaks typed as
/// they are and the edit box's own line ends turned into spaces.
pub(crate) fn single_line(script: &str) -> String {
    script.split(['\r', '\n', '\t']).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ").trim().to_owned()
}

/// Inserting `template` at `at` (UTF-16 units): the new text and where the caret goes, inside
/// the first empty box or after the template.
pub(crate) fn insert_template(text: &str, at: usize, end: usize, template: &str) -> (String, usize) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (at, end) = (at.min(units.len()), end.min(units.len()).max(at.min(units.len())));
    let mut joined = String::from_utf16_lossy(&units[..at]);
    joined.push_str(template);
    joined.push_str(&String::from_utf16_lossy(&units[end..]));
    let inserted: Vec<u16> = template.encode_utf16().collect();
    let caret = inserted.windows(2).position(|pair| pair == [u16::from(b'{'), u16::from(b'}')])
        .map_or(at + inserted.len(), |box_at| at + box_at + 1);
    (joined, caret)
}

/// 이전 항목 / 다음 항목: the caret inside the empty box before or after `caret`.
pub(crate) fn neighbour_box(text: &str, caret: usize, forward: bool) -> Option<usize> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let boxes = units.windows(2).enumerate()
        .filter(|(_, pair)| *pair == [u16::from(b'{'), u16::from(b'}')]).map(|(index, _)| index + 1);
    if forward {
        boxes.into_iter().find(|inside| *inside > caret)
    } else {
        boxes.into_iter().filter(|inside| *inside < caret).last()
    }
}

/// The equation above the script, written out with the symbols the script names: Greek letters,
/// operators, arrows, √ and fractions as a/b, superscripts after ^ and subscripts after _.
pub(crate) fn readable(script: &str) -> String {
    let mut out = String::new();
    let mut chars = script.chars().peekable();
    // Pending script position for the next atom: 1 superscript, 2 subscript.
    let mut position = 0_u8;
    while let Some(ch) = chars.next() {
        if ch.is_ascii_alphabetic() {
            let mut word = String::from(ch);
            while let Some(next) = chars.peek().copied().filter(char::is_ascii_alphabetic) {
                word.push(next);
                chars.next();
            }
            let shown = symbol(&word).map_or(word.clone(), str::to_owned);
            push_atom(&mut out, &shown, &mut position);
            continue;
        }
        // Two- and three-character operators.
        let mut operator = String::from(ch);
        for _ in 0..2 {
            let Some(next) = chars.peek().copied() else { break };
            let mut longer = operator.clone();
            longer.push(next);
            if OPERATORS.iter().any(|(name, _)| name.starts_with(longer.as_str())) {
                operator = longer;
                chars.next();
            } else {
                break;
            }
        }
        if let Some((_, shown)) = OPERATORS.iter().find(|(name, _)| *name == operator) {
            push_atom(&mut out, shown, &mut position);
            continue;
        }
        for ch in operator.chars() {
            match ch {
                '^' => position = 1,
                '_' => position = 2,
                '{' | '}' | '&' => {}
                '#' => out.push('\n'),
                '`' | '~' => out.push(' '),
                ' ' => {
                    if !out.ends_with(' ') && !out.is_empty() {
                        out.push(' ');
                    }
                }
                other => push_atom(&mut out, &other.to_string(), &mut position),
            }
        }
    }
    out.trim().to_owned()
}

static OPERATORS: [(&str, &str); 11] = [
    ("+-", "±"), ("-+", "∓"), ("!=", "≠"), ("<=", "≤"), (">=", "≥"), ("->", "→"), ("<-", "←"), ("<->", "↔"),
    ("=>", "⇒"), ("<=>", "⇔"), ("==", "≡"),
];

fn push_atom(out: &mut String, shown: &str, position: &mut u8) {
    match *position {
        1 => out.extend(shown.chars().map(|ch| superscript(ch).unwrap_or(ch))),
        2 => out.extend(shown.chars().map(|ch| subscript(ch).unwrap_or(ch))),
        _ => out.push_str(shown),
    }
    *position = 0;
}

fn superscript(ch: char) -> Option<char> {
    let index = "0123456789+-=()n".find(ch)?;
    "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿ".chars().nth(index)
}

fn subscript(ch: char) -> Option<char> {
    let index = "0123456789+-=()".find(ch)?;
    "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎".chars().nth(index)
}

/// What a script word shows as; `None` keeps the word (a variable or a function name).
fn symbol(word: &str) -> Option<&'static str> {
    if let Some(&(label, _)) = GREEK_SMALL.iter().chain(GREEK_CAPITALS.iter()).find(|(_, script)| *script == word) {
        return label.split("  ").next();
    }
    Some(match word {
        "over" => "/",
        "sqrt" | "root" => "√",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "approx" => "≈",
        "equiv" => "≡",
        "propto" => "∝",
        "inf" | "infinity" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "sum" => "∑",
        "prod" => "∏",
        "coprod" => "∐",
        "int" => "∫",
        "dint" => "∬",
        "tint" => "∭",
        "oint" => "∮",
        "cup" | "bigcup" => "∪",
        "cap" | "bigcap" => "∩",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "in" => "∈",
        "notin" => "∉",
        "emptyset" => "∅",
        "therefore" => "∴",
        "because" => "∵",
        "angle" => "∠",
        "deg" => "°",
        "prime" => "′",
        "cdots" => "⋯",
        "forall" => "∀",
        "exist" => "∃",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "mapsto" => "↦",
        "LEFTARROW" => "⇐",
        "lnot" => "¬",
        "wedge" => "∧",
        "vee" => "∨",
        "vartheta" => "ϑ",
        "varpi" => "ϖ",
        "varsigma" => "ς",
        "varphi" => "ϕ",
        "varepsilon" => "ϵ",
        "varrho" => "ϱ",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "lbrace" => "{",
        "rbrace" => "}",
        "DLINE" => "‖",
        // Layout words that show nothing themselves.
        "left" | "right" | "from" | "to" | "rm" | "it" | "bold" | "hat" | "bar" | "vec" | "dot" | "ddot" | "tilde"
        | "check" | "acute" | "grave" | "dyad" | "under" | "arch" | "matrix" | "pmatrix" | "bmatrix" | "dmatrix"
        | "cases" | "pile" | "rel" | "buildrel" | "LSUP" | "LSUB" => "",
        _ => return None,
    })
}

fn state(window: HWND) -> Option<&'static State> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State).as_ref() }
}

fn control(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn text_of(window: HWND, id: u16) -> String {
    let Some(control) = control(window, id) else { return String::new() };
    let mut buffer = vec![0_u16; 16_384];
    let length = unsafe { GetWindowTextW(control, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..length])
}

fn set_text(window: HWND, id: u16, text: &str) {
    if let Some(control) = control(window, id) {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn selection(edit: HWND) -> (usize, usize) {
    let (mut start, mut end) = (0_u32, 0_u32);
    // EM_GETSEL
    unsafe { SendMessageW(edit, 0x00B0, Some(WPARAM(&raw mut start as usize)), Some(LPARAM(&raw mut end as isize))) };
    (start as usize, end as usize)
}

fn set_caret(edit: HWND, at: usize) {
    // EM_SETSEL, EM_SCROLLCARET
    unsafe { SendMessageW(edit, 0x00B1, Some(WPARAM(at)), Some(LPARAM(at as isize))) };
    unsafe { SendMessageW(edit, 0x00B7, None, None) };
    let _ = unsafe { SetFocus(Some(edit)) };
}

fn insert(window: HWND, template: &str) {
    let Some(edit) = control(window, SCRIPT) else { return };
    let (start, end) = selection(edit);
    let (text, caret) = insert_template(&text_of(window, SCRIPT), start, end, template);
    set_text(window, SCRIPT, &text);
    set_caret(edit, caret);
}

fn run_tool(window: HWND, index: usize) {
    let Some((_, tool)) = TOOLS.iter().chain(MORE_TOOLS.iter()).nth(index) else { return };
    match tool {
        Tool::Insert(template) => insert(window, template),
        Tool::Menu(entries) => {
            let Some(button) = control(window, TOOL + index as u16) else { return };
            let mut rect = RECT::default();
            let _ = unsafe { GetWindowRect(button, &mut rect) };
            let Ok(menu) = (unsafe { CreatePopupMenu() }) else { return };
            for (position, (label, _)) in entries.iter().enumerate() {
                let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
                let _ = unsafe { AppendMenuW(menu, MF_STRING, position + 1, PCWSTR(wide.as_ptr())) };
            }
            let picked = unsafe { TrackPopupMenu(menu, TPM_RETURNCMD, rect.left, rect.bottom, None, window, None) }.0 as usize;
            let _ = unsafe { DestroyMenu(menu) };
            if let Some((_, template)) = picked.checked_sub(1).and_then(|position| entries.get(position)) {
                insert(window, template);
            }
        }
    }
}

fn set_zoom(window: HWND, state: &State, index: usize) {
    let index = index.min(ZOOMS.len() - 1);
    state.zoom.set(index);
    hd::fill_combo(window, ZOOM, &ZOOM_LABELS, index);
    for (id, enabled) in [(ZOOM_OUT, index > 0), (ZOOM_IN, index + 1 < ZOOMS.len())] {
        if let Some(button) = control(window, id) {
            let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(button, enabled) };
        }
    }
    if let Some(preview) = control(window, PREVIEW) {
        let _ = unsafe { InvalidateRect(Some(preview), None, true) };
    }
}

/// The equation of `script` as the page draws it, its letters `size` pixels high.
fn drawn(script: &str, size: i32) -> Option<crate::picture_files::Pixels> {
    use jueony_editor_native::picture_edits::{equation_svg, svg_to_png};
    if script.trim().is_empty() {
        return None;
    }
    let (svg, (width, height)) = equation_svg(script, f64::from(size))?;
    crate::picture_files::Pixels::decode(&svg_to_png(svg.as_bytes(), width, height)?)
}

fn draw_pixels(hdc: windows::Win32::Graphics::Gdi::HDC, left: i32, top: i32, picture: &crate::picture_files::Pixels) {
    use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, SRCCOPY, StretchDIBits};
    let (width, height) = (picture.width as i32, picture.height as i32);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32,
            biCompression: BI_RGB.0, ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        StretchDIBits(hdc, left, top, width, height, 0, 0, width, height, Some(picture.bgra.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
    }
}

/// The upper pane: the equation as the page draws it at the 화면 확대 size, or as readable text
/// when it cannot be drawn.
fn draw_preview(window: HWND, item: &DRAWITEMSTRUCT, state: &State) {
    let hdc = item.hDC;
    let rect = item.rcItem;
    let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
    unsafe {
        FillRect(hdc, &rect, HBRUSH(GetStockObject(WHITE_BRUSH).0));
        // 10 pt equations at the chosen zoom.
        let size = 10 * dpi * i32::from(ZOOMS[state.zoom.get()]) / 72 / 100;
        if let Some(picture) = drawn(&state.script.borrow(), size) {
            let inset = 10 * dpi / 96;
            return draw_pixels(hdc, rect.left + inset, rect.top + inset, &picture);
        }
        let mut font = LOGFONTW { lfHeight: -size, lfCharSet: DEFAULT_CHARSET, ..Default::default() };
        for (out, unit) in font.lfFaceName.iter_mut().zip("Cambria Math".encode_utf16()) {
            *out = unit;
        }
        let handle = CreateFontIndirectW(&font);
        let old = SelectObject(hdc, HGDIOBJ(handle.0));
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x0000_0000));
        let inset = 10 * dpi / 96;
        let mut area = RECT { left: rect.left + inset, top: rect.top + inset, right: rect.right - inset, bottom: rect.bottom - inset };
        let mut text: Vec<u16> = readable(&state.script.borrow()).encode_utf16().collect();
        if !text.is_empty() {
            DrawTextW(hdc, &mut text, &mut area, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);
        }
        SelectObject(hdc, old);
        let _ = DeleteObject(HGDIOBJ(handle.0));
    }
}

fn accept(window: HWND, state: &State) {
    let script = single_line(&text_of(window, SCRIPT));
    if script.is_empty() {
        // Hangul's 넣기 with nothing typed just closes.
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return;
    }
    *state.chosen.borrow_mut() = Some(script);
    let _ = unsafe { EndDialog(window, INSERT as isize) };
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            let script = state.script.borrow().clone();
            set_text(window, SCRIPT, &script);
            set_zoom(window, state, state.zoom.get());
        }
        hd::fill_combo(window, 2713, &["수식 글꼴"], 0);
        hd::fill_combo(window, 2714, &["10"], 0);
        if let Some(edit) = control(window, SCRIPT) {
            // After `place` queued its own focus move, so the script keeps the caret.
            const WM_NEXTDLGCTL: u32 = 0x0028;
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(window), WM_NEXTDLGCTL, WPARAM(edit.0 as usize), LPARAM(1))
            };
            let end = text_of(window, SCRIPT).encode_utf16().count();
            set_caret(edit, end);
        }
        return 0;
    }
    let Some(state) = state(window) else { return 0 };
    if message == WM_DRAWITEM {
        let item = unsafe { &*(parameter.0 as *const DRAWITEMSTRUCT) };
        if item.CtlID as u16 == PREVIEW {
            draw_preview(window, item, state);
            return 1;
        }
    }
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    // A multi-line edit box answers Esc with WM_CLOSE; Shift+Esc still means 넣기.
    if message == WM_CLOSE {
        if unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0 {
            accept(window, state);
        } else {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        return 1;
    }
    if message != WM_COMMAND {
        return 0;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    match (id, code) {
        (SCRIPT, EN_CHANGE) => {
            *state.script.borrow_mut() = text_of(window, SCRIPT);
            if let Some(preview) = control(window, PREVIEW) {
                let _ = unsafe { InvalidateRect(Some(preview), None, true) };
            }
        }
        // Enter in 명령어 입력 puts the command into the script; elsewhere it is 넣기.
        (INSERT, 0) if control(window, COMMAND).is_some_and(|field| unsafe { GetFocus() } == field) => {
            let command = text_of(window, COMMAND).trim().to_owned();
            if !command.is_empty() {
                insert(window, &format!("{command} "));
                set_text(window, COMMAND, "");
            }
        }
        (INSERT, 0) => accept(window, state),
        // Shift+Esc ends editing with 넣기, as in Hangul; Esc alone closes.
        (CANCEL, 0) if unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0 => accept(window, state),
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        (PREVIOUS | NEXT, 0) => {
            if let Some(edit) = control(window, SCRIPT) {
                let (start, _) = selection(edit);
                if let Some(at) = neighbour_box(&text_of(window, SCRIPT), start, id == NEXT) {
                    set_caret(edit, at);
                }
            }
        }
        (ZOOM_OUT, 0) => set_zoom(window, state, state.zoom.get().saturating_sub(1)),
        (ZOOM_IN, 0) => set_zoom(window, state, state.zoom.get() + 1),
        // CBN_SELCHANGE
        (ZOOM, 1) => set_zoom(window, state, hd::combo_selection(window, ZOOM).unwrap_or(DEFAULT_ZOOM)),
        (id, 0) if (TOOL..TOOL + TOOL_RECTS.len() as u16).contains(&id) => run_tool(window, usize::from(id - TOOL)),
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{CONTROLS, MORE_TOOLS, TOOL_CAPTIONS, TOOL_RECTS, TOOLS, insert_template, neighbour_box, readable, single_line};

    #[test]
    fn templates_put_the_caret_in_the_first_box() {
        assert_eq!(insert_template("x=", 2, 2, "{} over {}"), ("x={} over {}".to_owned(), 3));
        // A selection is replaced.
        assert_eq!(insert_template("a b", 0, 1, "sqrt {}"), ("sqrt {} b".to_owned(), 6));
        // No box: the caret follows the template.
        assert_eq!(insert_template("a", 1, 1, " times "), ("a times ".to_owned(), 8));
        assert_eq!(neighbour_box("{} over {}", 0, true), Some(1));
        assert_eq!(neighbour_box("{} over {}", 1, true), Some(9));
        assert_eq!(neighbour_box("{} over {}", 9, false), Some(1));
        assert_eq!(neighbour_box("{} over {}", 1, false), None);
    }

    #[test]
    fn the_preview_writes_the_symbols_out() {
        assert_eq!(readable("alpha + beta"), "α + β");
        assert_eq!(readable("{a} over {b}"), "a / b");
        assert_eq!(readable("x^2 + y_1"), "x² + y₁");
        assert_eq!(readable("sqrt {x} != inf"), "√ x ≠ ∞");
        assert_eq!(readable("a <= b -> c"), "a ≤ b → c");
        assert_eq!(readable("a # b"), "a \n b");
        assert_eq!(single_line("a over b\r\n# c\t"), "a over b # c");
    }

    #[test]
    fn every_tool_has_a_place_and_a_caption() {
        assert_eq!(TOOLS.len() + MORE_TOOLS.len(), TOOL_RECTS.len());
        assert_eq!(TOOL_CAPTIONS.len(), TOOL_RECTS.len());
        let ids: Vec<u16> = CONTROLS.iter().map(|control| control.id).filter(|id| *id != 0).collect();
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "control ids are unique");
    }
}
