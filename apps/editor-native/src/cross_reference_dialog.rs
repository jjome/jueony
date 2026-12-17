//! Hangul 2024's 상호 참조 dialog: what kind of thing to refer to, what to say about it, and
//! which one, picked from a tree of the document's 표, 그림, 수식, 각주, 미주, 개요 headings and
//! 책갈피. 넣기 puts in a reference field; 상호 참조 고치기 changes one to any kind, content and
//! target. 파일's "..." picks another Hangul file, whose targets the tree then lists (12-18).
//!
//! With another file picked (Hangul 2024, 12-18, its dialog read through UI Automation and
//! driven by keys): 절대 경로↔상대 경로 turns on and writes the path from this document's folder
//! (`.\sub\other.hwpx`; pressed again, the whole path in small letters), and 연결 문서 열기
//! (현재 탭으로, 새 탭으로, 새 창으로) turns on while 하이퍼링크로 연결 is on, 현재 탭으로 chosen
//! at first. With 하이퍼링크로 연결 off the three show none chosen, and turned on again they show
//! the one chosen before. The reference's command keeps it as its fifth part.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    HTREEITEM, ICC_TREEVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, NM_DBLCLK, NMHDR, TVE_EXPAND,
    TVGN_CARET, TVI_LAST, TVI_ROOT, TVIF_PARAM, TVIF_TEXT, TVINSERTSTRUCTW, TVINSERTSTRUCTW_0, TVITEMW, TVM_DELETEITEM,
    TVM_EXPAND, TVM_GETITEMW, TVM_GETNEXTITEM, TVM_INSERTITEMW, TVM_SELECTITEM, TVN_SELCHANGEDW, TVS_HASBUTTONS,
    TVS_HASLINES, TVS_LINESATROOT, TVS_SHOWSELALWAYS, WC_TREEVIEWW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DLGTEMPLATE, DestroyWindow, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW,
    GetWindowRect, HMENU, IDCANCEL, IDOK, SendMessageW, SetWindowLongPtrW, SetWindowTextW, WINDOW_EX_STYLE,
    WINDOW_LONG_PTR_INDEX, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_GETFONT, WM_INITDIALOG, WM_NOTIFY, WM_SETFONT,
    WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, PWSTR};

use crate::hangul_dialog::{self as hd, Control, Kind, Layout, c, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const FILE: u16 = 2500;
const KIND: u16 = 2501;
const CONTENT: u16 = 2502;
const LIST: u16 = 2503;
const STATUS: u16 = 2504;
const BROWSE: u16 = 2505;
/// 파일's first entry, as Hangul 2024 names it.
const THIS_DOCUMENT: &str = "[현재 문서]";
const LINK: u16 = 4900;
/// 연결 문서 열기: 현재 탭으로, 새 탭으로, 새 창으로 (the command's fifth part 0, 1, 2).
const OPEN_HERE: u16 = 4910;
const OPEN_TAB: u16 = 4911;
const OPEN_WINDOW: u16 = 4912;
const RELATIVE: u16 = 4913;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// Hangul's kinds in its order.
pub(crate) const KINDS: [&str; 7] = ["표", "그림", "수식", "각주", "미주", "개요", "책갈피"];

// Positions follow Hangul 2024's 상호 참조 (543 x 545 with its title bar).
static LAYOUT: Layout = Layout { width: 541, height: 514, controls: &CONTROLS, decor: &[] };

static CONTROLS: [Control; 18] = [
    c(INSERT, Kind::DefaultButton, [450, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [450, 45, 80, 28], "취소"),
    c(0, Kind::Label, [30, 26, 72, 20], "파일"),
    c(FILE, Kind::Combo, [108, 24, 286, 23], ""),
    c(BROWSE, Kind::Button, [400, 24, 24, 23], "..."),
    off(RELATIVE, Kind::Button, [108, 54, 124, 24], "절대 경로↔상대 경로(&P)"),
    c(0, Kind::Label, [30, 86, 78, 20], "참조 대상 종류"),
    c(KIND, Kind::Combo, [108, 84, 316, 23], ""),
    c(0, Kind::Label, [30, 116, 78, 20], "참조 내용"),
    c(CONTENT, Kind::Combo, [108, 114, 316, 23], ""),
    c(0, Kind::Label, [30, 146, 120, 20], "참조 대상 선택"),
    // A tree view takes this list's place when the dialog opens.
    c(LIST, Kind::List, [28, 172, 398, 248], ""),
    c(LINK, Kind::Check, [30, 423, 150, 20], "하이퍼링크로 연결(&H)"),
    c(0, Kind::Section, [32, 448, 393, 16], "연결 문서 열기"),
    off(OPEN_HERE, Kind::Radio, [42, 469, 90, 20], "현재 탭으로(&U)"),
    off(OPEN_TAB, Kind::Radio, [133, 469, 78, 20], "새 탭으로(&N)"),
    off(OPEN_WINDOW, Kind::Radio, [213, 469, 78, 20], "새 창으로(&W)"),
    c(STATUS, Kind::Status, [30, 492, 400, 18], ""),
];

/// One thing that can be referred to: its tree row, the command's target and what each
/// 참조 내용 shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) target: String,
    pub(crate) label: String,
    pub(crate) page: u32,
    pub(crate) number: String,
    pub(crate) text: String,
    pub(crate) above: bool,
    /// A 블록 책갈피: listed under its own row, and the only target with 책갈피 내용.
    pub(crate) block: bool,
}

/// What a 참조 내용 shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Page,
    Number,
    Text,
    UpDown,
}

/// The 참조 내용 entries for a kind as Hangul 2024 lists them (12-15): the label, the code its
/// command writes and what the reference shows. A 각주 writes 위/아래 as 2, a 책갈피 as 3; a 미주
/// has no 위/아래. 책갈피 내용 (2, the text a 블록 책갈피 spans) stands before 책갈피 이름 while a
/// 블록 책갈피 is chosen, and before anything is chosen in a document that has one (`blocks`);
/// choosing a plain 책갈피 takes it away (12-16).
fn contents(kind: usize, blocks: bool) -> Vec<(String, u8, Shows)> {
    let name = KINDS[kind.min(6)];
    // 이 after a final consonant (그림이), 가 otherwise (표가).
    let has_final = name.chars().last().is_some_and(|ch| (u32::from(ch).wrapping_sub(0xAC00)) % 28 != 0);
    let page = format!("{name}{} 있는 쪽 번호", if has_final { "이" } else { "가" });
    let number = format!("{name} 번호");
    let updown = "위/아래".to_owned();
    match kind {
        0..=2 => vec![(page, 0, Shows::Page), (number, 1, Shows::Number), ("캡션 내용".into(), 2, Shows::Text), (updown, 3, Shows::UpDown)],
        3 => vec![(page, 0, Shows::Page), (number, 1, Shows::Number), (updown, 2, Shows::UpDown)],
        4 => vec![(page, 0, Shows::Page), (number, 1, Shows::Number)],
        5 => vec![(page, 0, Shows::Page), (number, 1, Shows::Number), ("개요 내용".into(), 2, Shows::Text), (updown, 3, Shows::UpDown)],
        _ if blocks => vec![
            (page, 0, Shows::Page), ("책갈피 내용".into(), 2, Shows::Text), ("책갈피 이름".into(), 1, Shows::Number), (updown, 3, Shows::UpDown),
        ],
        _ => vec![(page, 0, Shows::Page), ("책갈피 이름".into(), 1, Shows::Number), (updown, 3, Shows::UpDown)],
    }
}

/// The entry to choose when the 책갈피 list gains or loses 책갈피 내용: the same content, or
/// 책갈피 이름 in place of 책갈피 내용 (Hangul 2024's help).
fn entry_after_switch(entry: usize, was: bool, blocks: bool) -> usize {
    let code = contents(6, was).get(entry).map_or(0, |(_, code, _)| *code);
    let list = contents(6, blocks);
    list.iter().position(|(_, now, _)| *now == code).or_else(|| list.iter().position(|(_, now, _)| *now == 1)).unwrap_or(0)
}

/// The text a reference shows: the target's page, number, text, or 위/아래.
fn reference_text(target: &Target, shows: Shows) -> String {
    match shows {
        Shows::Page => target.page.to_string(),
        Shows::Number => target.number.clone(),
        Shows::Text => target.text.clone(),
        Shows::UpDown => if target.above { "위".to_owned() } else { "아래".to_owned() },
    }
}

/// What 넣기 (or 고치기's 넣기) puts in: 참조 대상 종류, 참조 내용 code, target and the text shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reference {
    pub(crate) kind: u8,
    pub(crate) content: u8,
    pub(crate) target: String,
    pub(crate) shown: String,
    /// 하이퍼링크로 연결: Ctrl+클릭 on the reference goes to its target.
    pub(crate) link: bool,
    /// 연결 문서 열기: 0 현재 탭으로, 1 새 탭으로, 2 새 창으로.
    pub(crate) open: u8,
}

/// The reference to `target` for the `content`th entry of the kind's list. 책갈피 내용 of a
/// plain 책갈피 is its 책갈피 이름 (Hangul 2024's help).
fn reference(kind: usize, content: usize, target: &Target, blocks: bool, link: bool, open: u8) -> Option<Reference> {
    let (_, code, shows) = contents(kind, blocks).into_iter().nth(content)?;
    let (code, shows) = if kind == 6 && code == 2 && !target.block { (1, Shows::Number) } else { (code, shows) };
    Some(Reference { kind: kind as u8, content: code, target: target.target.clone(), shown: reference_text(target, shows), link, open })
}

/// Reads what another Hangul file offers, by kind, each target named by the path, `?` and the
/// target there; or why it cannot.
pub(crate) type LoadFile<'a> = &'a dyn Fn(&Path) -> Result<Vec<Vec<Target>>, String>;

struct State<'a> {
    /// What the tree lists now: this document's, or the other document's 파일 picked.
    targets: RefCell<Vec<Vec<Target>>>,
    /// This document's targets ([현재 문서]).
    here: Vec<Vec<Target>>,
    /// The other document 파일 picked (Hangul 2024 puts in references to it, 12-17), and its
    /// targets.
    file: RefCell<Option<(PathBuf, Vec<Vec<Target>>)>>,
    load: LoadFile<'a>,
    kind: Cell<usize>,
    /// 고치기: the 참조 내용 entry and the target to choose at the start.
    edit: Option<(usize, String)>,
    /// Whether 참조 내용 lists 책갈피 내용 now.
    blocks: Cell<bool>,
    tree: Cell<HWND>,
    /// 하이퍼링크로 연결 at the start: off for a new reference (Hangul 2024's help), the
    /// reference's own for 고치기.
    link: bool,
    /// 연결 문서 열기 chosen (0 현재 탭으로 at first, or the reference's own); kept while the
    /// radios are off, as Hangul shows the one chosen before when they come back.
    open: Cell<u8>,
    /// The folder of this document's file, which 절대 경로↔상대 경로 writes paths from.
    folder: Option<PathBuf>,
    /// What 파일 shows for the other document: its whole path, or the one from `folder`
    /// (`.\sub\other.hwpx`) once 절대 경로↔상대 경로 is pressed; the reference names it so.
    shown_path: RefCell<Option<String>>,
    result: RefCell<Option<Reference>>,
}

fn run(owner: HWND, title: &str, state: &State) {
    let template = hd::template(title, &LAYOUT);
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((state as *const State) as isize),
        )
    };
}

/// A reference to another document names its file in front of a `?`.
fn file_of(target: &str) -> Option<&str> {
    target.rfind('?').map(|at| &target[..at])
}

/// The target a reference names: a target listed from another file (named by its whole path)
/// takes the path 파일 shows (`shown`), whole or from this document's folder.
fn written_target(target: &str, shown: Option<&str>) -> String {
    match (target.rfind('?'), shown) {
        (Some(at), Some(shown)) => format!("{shown}?{}", &target[at + 1..]),
        _ => target.to_owned(),
    }
}

/// 절대 경로↔상대 경로 on what 파일 shows: a whole path becomes one from `folder`
/// (`.\sub\other.hwpx`), and one from `folder` the whole path in small letters, as Hangul 2024
/// showed it (12-18).
fn switched_file(shown: &str, folder: Option<&Path>) -> Result<String, &'static str> {
    let switched = crate::hyperlink_dialog::switched_path(shown, folder)?;
    Ok(if Path::new(shown.trim()).is_absolute() { switched } else { switched.to_lowercase() })
}

/// 상호 참조 고치기 (Hangul 2024: the same window, the reference's kind, content and target
/// chosen, 넣기). `targets[kind]` lists what each kind can refer to; the reference has `kind`
/// and `content` (Hangul's codes), names `target`, links (`link`) and opens (`open`) as it
/// says. A target in another document named from this document's `folder` is read from there.
#[allow(clippy::too_many_arguments)]
pub(crate) fn edit_reference(
    owner: HWND, targets: Vec<Vec<Target>>, kind: u8, content: u8, target: &str, link: bool, open: u8, folder: Option<&Path>,
    load: LoadFile<'_>,
) -> Option<Reference> {
    let kind = usize::from(kind).min(KINDS.len() - 1);
    // A reference to another document opens with its file picked, read again; the tree names
    // its targets by the whole path.
    let named = file_of(target);
    let whole = named.and_then(|path| crate::hyperlink_dialog::resolved_path(path, folder));
    let file = whole.and_then(|path| (load)(&path).ok().map(|list| (path, list)));
    let chosen = match (&file, named) {
        (Some((path, _)), Some(named)) => format!("{}{}", path.display(), &target[named.len()..]),
        _ => target.to_owned(),
    };
    let shown = file.as_ref().map_or(&targets, |(_, list)| list);
    let blocks = shown.get(kind).is_some_and(|list| list.iter().any(|item| item.block && item.target == chosen));
    let entry = contents(kind, blocks).iter().position(|(_, code, _)| *code == content).unwrap_or(0);
    let shown_path = file.as_ref().and(named).map(str::to_owned);
    let state = State {
        targets: RefCell::new(shown.clone()), here: targets.clone(), file: RefCell::new(file), load,
        kind: Cell::new(kind), edit: Some((entry, chosen)), blocks: Cell::new(blocks), tree: Cell::new(HWND::default()), link,
        open: Cell::new(open.min(2)), folder: folder.map(Path::to_path_buf), shown_path: RefCell::new(shown_path), result: RefCell::new(None),
    };
    run(owner, "상호 참조 고치기", &state);
    state.result.into_inner()
}

/// Shows 상호 참조 with the targets of each kind (`targets[kind]`); returns the reference to
/// put in. Its 파일 can pick another Hangul file, which `load` reads; `folder` is this
/// document's, for 절대 경로↔상대 경로.
pub(crate) fn choose_reference(owner: HWND, targets: Vec<Vec<Target>>, folder: Option<&Path>, load: LoadFile<'_>) -> Option<Reference> {
    // Hangul opens on the first kind the document has.
    let kind = targets.iter().position(|list| !list.is_empty()).unwrap_or(0);
    let blocks = has_blocks(&targets);
    let state = State {
        targets: RefCell::new(targets.clone()), here: targets, file: RefCell::new(None), load,
        kind: Cell::new(kind), edit: None, blocks: Cell::new(blocks), tree: Cell::new(HWND::default()), link: false,
        open: Cell::new(0), folder: folder.map(Path::to_path_buf), shown_path: RefCell::new(None), result: RefCell::new(None),
    };
    run(owner, "상호 참조", &state);
    state.result.into_inner()
}

fn has_blocks(targets: &[Vec<Target>]) -> bool {
    targets.get(6).is_some_and(|list| list.iter().any(|item| item.block))
}

fn state(window: HWND) -> Option<&'static State<'static>> {
    // The dialog is modal: its state outlives every message it gets.
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State<'static>).as_ref() }
}

fn set_status(window: HWND, value: &str) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(STATUS)) } {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn fill_contents(window: HWND, kind: usize, blocks: bool, selected: usize) {
    const CB_RESETCONTENT: u32 = 0x014B;
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(CONTENT)) } {
        unsafe { SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    let names: Vec<String> = contents(kind, blocks).into_iter().map(|(name, _, _)| name).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    hd::fill_combo(window, CONTENT, &names, selected.min(names.len() - 1));
}

fn send(tree: HWND, message: u32, word: usize, parameter: isize) -> isize {
    unsafe { SendMessageW(tree, message, Some(WPARAM(word)), Some(LPARAM(parameter))) }.0
}

/// Adds a tree row; `token` is the target's index plus one, 0 for a heading row.
fn insert_row(tree: HWND, parent: HTREEITEM, label: &str, token: isize) -> HTREEITEM {
    let mut text: Vec<u16> = label.encode_utf16().chain([0]).collect();
    let item = TVITEMW { mask: TVIF_TEXT | TVIF_PARAM, pszText: PWSTR(text.as_mut_ptr()), lParam: LPARAM(token), ..Default::default() };
    let insert = TVINSERTSTRUCTW { hParent: parent, hInsertAfter: TVI_LAST, Anonymous: TVINSERTSTRUCTW_0 { item } };
    HTREEITEM(send(tree, TVM_INSERTITEMW, 0, (&insert as *const TVINSERTSTRUCTW) as isize))
}

/// The tree of the kind's targets under its name (책갈피 under 보통 책갈피 and 블록 책갈피), all
/// open, as Hangul shows it; selects the row naming `chosen`.
fn fill_tree(window: HWND, state: &State, chosen: Option<&str>) {
    let tree = state.tree.get();
    let kind = state.kind.get();
    send(tree, TVM_DELETEITEM, 0, TVI_ROOT.0);
    let targets = state.targets.borrow();
    let targets = targets.get(kind).map_or(&[][..], Vec::as_slice);
    if targets.is_empty() {
        set_status(window, &format!("이 문서에는 참조할 {}이(가) 없습니다.", KINDS[kind]));
        return;
    }
    set_status(window, "");
    let root = insert_row(tree, TVI_ROOT, KINDS[kind], 0);
    let parent = if kind == 6 { insert_row(tree, root, "보통 책갈피", 0) } else { root };
    let blocks = if kind == 6 { insert_row(tree, root, "블록 책갈피", 0) } else { root };
    let mut select = None;
    for (index, target) in targets.iter().enumerate() {
        let row = insert_row(tree, if target.block { blocks } else { parent }, &target.label, index as isize + 1);
        if chosen == Some(target.target.as_str()) {
            select = Some(row);
        }
    }
    for row in [root, parent, blocks] {
        send(tree, TVM_EXPAND, TVE_EXPAND.0 as usize, row.0);
    }
    if let Some(row) = select {
        send(tree, TVM_SELECTITEM, TVGN_CARET as usize, row.0);
    }
}

/// The target of the selected tree row, if it is one (not a heading row).
fn selected_target(state: &State) -> Option<Target> {
    let tree = state.tree.get();
    let row = send(tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
    if row == 0 {
        return None;
    }
    let mut item = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(row), ..Default::default() };
    if send(tree, TVM_GETITEMW, 0, (&mut item as *mut TVITEMW) as isize) == 0 {
        return None;
    }
    let index = usize::try_from(item.lParam.0).ok()?.checked_sub(1)?;
    state.targets.borrow().get(state.kind.get())?.get(index).cloned()
}

/// Puts a tree view where the list stands.
fn make_tree(window: HWND) -> HWND {
    let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_TREEVIEW_CLASSES };
    let _ = unsafe { InitCommonControlsEx(&classes) };
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(LIST)) }) else { return HWND::default() };
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(list, &mut rect) };
    let mut corners = [POINT { x: rect.left, y: rect.top }, POINT { x: rect.right, y: rect.bottom }];
    unsafe { MapWindowPoints(None, Some(window), &mut corners) };
    let font = send(list, WM_GETFONT, 0, 0);
    let _ = unsafe { DestroyWindow(list) };
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT | TVS_SHOWSELALWAYS);
    let tree = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(), WC_TREEVIEWW, PCWSTR::null(), style,
            corners[0].x, corners[0].y, corners[1].x - corners[0].x, corners[1].y - corners[0].y,
            Some(window), Some(HMENU(usize::from(LIST) as *mut _)), None, None,
        )
    }.unwrap_or_default();
    send(tree, WM_SETFONT, font as usize, 0);
    tree
}

fn control_checked(window: HWND, id: u16) -> bool {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.is_ok_and(|check| send(check, 0x00F0, 0, 0) == 1) // BM_GETCHECK
}

/// Whether 파일 names the other document picked rather than [현재 문서].
fn other_file(window: HWND, state: &State) -> bool {
    state.file.borrow().is_some() && hd::combo_selection(window, FILE).unwrap_or(0) == 1
}

/// The 연결 문서 열기 radio for `open`.
fn open_radio(open: u8) -> u16 {
    [OPEN_HERE, OPEN_TAB, OPEN_WINDOW][usize::from(open.min(2))]
}

/// Which controls are on, as Hangul 2024 shows them (12-18): 절대 경로↔상대 경로 with another
/// file in 파일, 연결 문서 열기 with another file and 하이퍼링크로 연결; off, its radios show none
/// chosen, and on again the one chosen before.
fn follow_controls(window: HWND, state: &State) {
    let other = other_file(window, state);
    let open = other && control_checked(window, LINK);
    enable(window, RELATIVE, other);
    let chosen = open_radio(state.open.get());
    for id in [OPEN_HERE, OPEN_TAB, OPEN_WINDOW] {
        enable(window, id, open);
        if let Ok(radio) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
            send(radio, 0x00F1, usize::from(open && id == chosen), 0); // BM_SETCHECK
        }
    }
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn choose(window: HWND, state: &State) {
    let Some(target) = selected_target(state) else {
        set_status(window, "참조할 대상을 목록에서 고르세요.");
        return;
    };
    let content = hd::combo_selection(window, CONTENT).unwrap_or(0);
    let link = control_checked(window, LINK);
    let Some(mut chosen) = reference(state.kind.get(), content, &target, state.blocks.get(), link, state.open.get()) else { return };
    if other_file(window, state) {
        chosen.target = written_target(&chosen.target, state.shown_path.borrow().as_deref());
    }
    *state.result.borrow_mut() = Some(chosen);
    let _ = unsafe { EndDialog(window, INSERT as isize) };
}

/// 파일's list: [현재 문서] and, once picked, the other document's path as it is shown, whole
/// or from this document's folder (chosen when `other`).
fn fill_files(window: HWND, state: &State, other: bool) {
    const CB_RESETCONTENT: u32 = 0x014B;
    if let Ok(combo) = unsafe { GetDlgItem(Some(window), i32::from(FILE)) } {
        unsafe { SendMessageW(combo, CB_RESETCONTENT, None, None) };
    }
    let path = state.file.borrow().as_ref().map(|(path, _)| path.display().to_string());
    let path = state.shown_path.borrow().clone().or(path);
    let mut names = vec![THIS_DOCUMENT];
    names.extend(path.as_deref());
    hd::fill_combo(window, FILE, &names, usize::from(other && names.len() > 1));
    follow_controls(window, state);
}

/// Lists this document's targets, or the other document's (`other`), keeping the kind; the
/// row naming `chosen` is selected.
fn show_file(window: HWND, state: &State, other: bool, chosen: Option<&str>, entry: usize) {
    let targets = match &*state.file.borrow() {
        Some((_, list)) if other => list.clone(),
        _ => state.here.clone(),
    };
    state.blocks.set(match chosen {
        Some(chosen) => targets.get(state.kind.get()).is_some_and(|list| list.iter().any(|item| item.block && item.target == chosen)),
        None => has_blocks(&targets),
    });
    *state.targets.borrow_mut() = targets;
    fill_contents(window, state.kind.get(), state.blocks.get(), entry);
    fill_tree(window, state, chosen);
    follow_controls(window, state);
}

/// 파일's "..." (파일 선택): a Hangul file, whose targets the tree then lists.
fn browse(window: HWND, state: &State) {
    match crate::file_dialog::open_referenced_document(window) {
        Ok(Some(path)) => match (state.load)(&path) {
            Ok(targets) => {
                *state.shown_path.borrow_mut() = Some(path.display().to_string());
                *state.file.borrow_mut() = Some((path, targets));
                fill_files(window, state, true);
                show_file(window, state, true, None, 0);
            }
            Err(message) => set_status(window, &message),
        },
        Ok(None) => {}
        Err(error) => set_status(window, &error.to_string()),
    }
}

/// 절대 경로↔상대 경로: 파일 shows the other document's path the other way.
fn switch_path(window: HWND, state: &State) {
    let Some(shown) = state.shown_path.borrow().clone() else { return };
    match switched_file(&shown, state.folder.as_deref()) {
        Ok(path) => {
            *state.shown_path.borrow_mut() = Some(path);
            fill_files(window, state, true);
        }
        Err(message) => set_status(window, message),
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, &LAYOUT);
        if let Some(state) = state(window) {
            if state.link {
                if let Ok(check) = unsafe { GetDlgItem(Some(window), i32::from(LINK)) } {
                    send(check, 0x00F1, 1, 0); // BM_SETCHECK
                }
            }
            fill_files(window, state, state.file.borrow().is_some());
            state.tree.set(make_tree(window));
            hd::fill_combo(window, KIND, &KINDS, state.kind.get());
            let (entry, chosen) = match &state.edit {
                Some((entry, target)) => (*entry, Some(target.as_str())),
                None => (0, None),
            };
            fill_contents(window, state.kind.get(), state.blocks.get(), entry);
            fill_tree(window, state, chosen);
        }
        return 1;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    if message == WM_CLOSE {
        let _ = unsafe { EndDialog(window, CANCEL as isize) };
        return 1;
    }
    if message == WM_NOTIFY {
        let header = unsafe { (parameter.0 as *const NMHDR).as_ref() };
        // A double click on a target puts it in, as 넣기 does.
        if header.is_some_and(|header| header.idFrom == usize::from(LIST) && header.code == NM_DBLCLK) && selected_target(state).is_some() {
            choose(window, state);
            return 1;
        }
        // 책갈피 내용 goes when a plain 책갈피 is chosen and comes back with a 블록 책갈피.
        if header.is_some_and(|header| header.idFrom == usize::from(LIST) && header.code == TVN_SELCHANGEDW) && state.kind.get() == 6 {
            if let Some(blocks) = selected_target(state).map(|target| target.block).filter(|blocks| *blocks != state.blocks.get()) {
                let entry = entry_after_switch(hd::combo_selection(window, CONTENT).unwrap_or(0), state.blocks.get(), blocks);
                state.blocks.set(blocks);
                fill_contents(window, 6, blocks, entry);
            }
        }
        return 0;
    }
    if message != WM_COMMAND {
        return 0;
    }
    match (word.0 as u16, (word.0 >> 16) as u16) {
        (CANCEL, 0) => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
        }
        // CBN_SELCHANGE on the kind list: its contents and targets.
        (KIND, 1) => {
            state.kind.set(hd::combo_selection(window, KIND).unwrap_or(0).min(KINDS.len() - 1));
            state.blocks.set(has_blocks(&state.targets.borrow()));
            fill_contents(window, state.kind.get(), state.blocks.get(), 0);
            fill_tree(window, state, None);
        }
        // CBN_SELCHANGE on 파일: [현재 문서] or the other document picked.
        (FILE, 1) => {
            let other = hd::combo_selection(window, FILE).unwrap_or(0) == 1;
            show_file(window, state, other, None, 0);
        }
        (BROWSE, 0) => browse(window, state),
        (RELATIVE, 0) => switch_path(window, state),
        (LINK, 0) => follow_controls(window, state),
        (id @ (OPEN_HERE | OPEN_TAB | OPEN_WINDOW), 0) => {
            state.open.set((id - OPEN_HERE) as u8);
            follow_controls(window, state);
        }
        (INSERT, 0) => choose(window, state),
        _ => return 0,
    }
    1
}


#[cfg(test)]
mod tests {
    use super::*;

    fn target(target: &str) -> Target {
        Target { target: target.into(), label: "표 1 표글".into(), page: 3, number: "1".into(), text: "표 1 표글".into(), above: true, block: false }
    }

    /// 참조 내용 writes Hangul 2024's codes for each kind (12-15) and shows what the reference
    /// shows there: a 표's page, number, caption and 위/아래; a 각주's 위/아래 as 2; a 책갈피's
    /// 위/아래 as 3; a 미주's page and number alone.
    #[test]
    fn each_kind_writes_hangul_s_codes_and_shows_its_text() {
        let table = target("#1273530408");
        let made = |kind: usize, content: usize| reference(kind, content, &table, false, false, 0);
        assert_eq!(made(0, 0), Some(Reference { kind: 0, content: 0, target: "#1273530408".into(), shown: "3".into(), link: false, open: 0 }));
        assert_eq!(made(0, 1).map(|made| made.shown), Some("1".into()));
        assert_eq!(made(0, 2).map(|made| (made.content, made.shown)), Some((2, "표 1 표글".into())));
        assert_eq!(made(0, 3).map(|made| (made.content, made.shown)), Some((3, "위".into())));
        assert_eq!(made(3, 2).map(|made| (made.content, made.shown)), Some((2, "위".into())), "a 각주's 위/아래");
        assert_eq!(made(4, 2), None, "a 미주 has no third entry");
        let bookmark = Target { target: "갈피1".into(), label: "갈피1".into(), page: 2, number: "갈피1".into(), text: "갈피1".into(), above: false, block: false };
        let marks: Vec<_> = (0..3).filter_map(|content| reference(6, content, &bookmark, false, false, 0)).map(|made| (made.content, made.shown)).collect();
        assert_eq!(marks, [(0, "2".to_owned()), (1, "갈피1".to_owned()), (3, "아래".to_owned())]);
        // With a 블록 책갈피 chosen the list is 쪽 번호, 책갈피 내용, 책갈피 이름, 위/아래 (12-16):
        // the 블록 책갈피 shows the text it spans, a plain 책갈피 its name instead.
        let block = Target { target: "덩이".into(), label: "덩이".into(), page: 1, number: "덩이".into(), text: "블록".into(), above: true, block: true };
        let marks: Vec<_> = (0..5).filter_map(|content| reference(6, content, &block, true, false, 0)).map(|made| (made.content, made.shown)).collect();
        assert_eq!(marks, [(0, "1".to_owned()), (2, "블록".to_owned()), (1, "덩이".to_owned()), (3, "위".to_owned())]);
        let marks: Vec<_> = (0..5).filter_map(|content| reference(6, content, &bookmark, true, false, 0)).map(|made| (made.content, made.shown)).collect();
        assert_eq!(marks, [(0, "2".to_owned()), (1, "갈피1".to_owned()), (1, "갈피1".to_owned()), (3, "아래".to_owned())]);
    }

    /// Choosing a plain 책갈피 turns 책갈피 내용 into 책갈피 이름 and keeps the other contents;
    /// choosing a 블록 책갈피 keeps what was chosen (Hangul 2024, 12-16, and its help).
    #[test]
    fn bookmark_contents_follow_the_bookmark_chosen() {
        assert_eq!((0..4).map(|entry| entry_after_switch(entry, true, false)).collect::<Vec<_>>(), [0, 1, 1, 2]);
        assert_eq!((0..3).map(|entry| entry_after_switch(entry, false, true)).collect::<Vec<_>>(), [0, 2, 3]);
    }

    /// A target 파일 listed from another document keeps its path in the reference, and 고치기
    /// finds that file again from it.
    #[test]
    fn a_target_in_another_file_keeps_its_path() {
        let other = target("C:\\자료\\other.hwpx?#201650243");
        assert_eq!(reference(5, 2, &other, false, false, 0).map(|made| made.target), Some("C:\\자료\\other.hwpx?#201650243".to_owned()));
        assert_eq!(file_of("C:\\자료\\other.hwpx?갈피1"), Some("C:\\자료\\other.hwpx"));
        assert_eq!(file_of("갈피1"), None);
    }

    /// 절대 경로↔상대 경로 and 연결 문서 열기 as Hangul 2024 showed and wrote them (12-18): the
    /// whole path becomes `.\sub\other.hwpx` from this document's folder and comes back in small
    /// letters; the reference then names its target by the path shown, and keeps 새 창으로 as 2.
    #[test]
    fn a_path_from_this_document_s_folder_names_the_target_and_the_way_it_opens_stays() {
        let folder = Path::new("C:\\자료\\본문");
        let whole = "C:\\자료\\본문\\sub\\other.hwpx";
        assert_eq!(switched_file(whole, Some(folder)).as_deref(), Ok(".\\sub\\other.hwpx"));
        assert_eq!(switched_file(".\\sub\\other.hwpx", Some(folder)).as_deref(), Ok("c:\\자료\\본문\\sub\\other.hwpx"));
        assert_eq!(switched_file("C:\\자료\\other.hwpx", Some(folder)).as_deref(), Ok("..\\other.hwpx"));
        assert!(switched_file(whole, None).is_err(), "a document without a file has no folder");
        let listed = target(&format!("{whole}?갈피1"));
        let made = reference(6, 1, &listed, false, true, 2).unwrap();
        assert_eq!((made.link, made.open), (true, 2));
        assert_eq!(written_target(&made.target, Some(".\\sub\\other.hwpx")), ".\\sub\\other.hwpx?갈피1");
        assert_eq!(written_target(&made.target, None), made.target);
        assert_eq!(written_target("갈피1", Some(".\\sub\\other.hwpx")), "갈피1");
        assert_eq!([0, 1, 2, 7].map(open_radio), [OPEN_HERE, OPEN_TAB, OPEN_WINDOW, OPEN_WINDOW]);
        assert_eq!(crate::file_dialog::REFERENCED_DOCUMENT_TITLE, "참조할 한글 문서");
    }

    /// The 참조 내용 names Hangul 2024 lists for each kind (12-15).
    #[test]
    fn each_kind_lists_hangul_s_contents() {
        let names = |kind: usize| contents(kind, false).into_iter().map(|(name, _, _)| name).collect::<Vec<_>>().join(" / ");
        assert_eq!(names(0), "표가 있는 쪽 번호 / 표 번호 / 캡션 내용 / 위/아래");
        assert_eq!(names(1), "그림이 있는 쪽 번호 / 그림 번호 / 캡션 내용 / 위/아래");
        assert_eq!(names(2), "수식이 있는 쪽 번호 / 수식 번호 / 캡션 내용 / 위/아래");
        assert_eq!(names(3), "각주가 있는 쪽 번호 / 각주 번호 / 위/아래");
        assert_eq!(names(4), "미주가 있는 쪽 번호 / 미주 번호");
        assert_eq!(names(5), "개요가 있는 쪽 번호 / 개요 번호 / 개요 내용 / 위/아래");
        assert_eq!(names(6), "책갈피가 있는 쪽 번호 / 책갈피 이름 / 위/아래");
        let block: Vec<String> = contents(6, true).into_iter().map(|(name, _, _)| name).collect();
        assert_eq!(block.join(" / "), "책갈피가 있는 쪽 번호 / 책갈피 내용 / 책갈피 이름 / 위/아래");
    }
}
