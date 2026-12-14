//! Hangul 2024's 하이퍼링크 dialog: the text to show, a description, and what it links to on
//! three tabs: a web address or an existing file, a place in a Hangul document (this one or
//! another file: 문서의 처음 or a bookmark, opened in the current tab, a new tab or a new window),
//! or an e-mail address with a subject. 하이퍼링크 고치기 (고치기 on a link) is the same dialog
//! with the link's values and 고치기, 취소 and 링크 지우기 buttons.
//!
//! The dialog hands back what Hangul's dialog stores: a plain web address, or the link command
//! `대상[|설명];종류;대상 종류;여는 방법;` that Hangul 2024 wrote for each kind (12-14, a private
//! automation instance driving the dialog): `http\://www.example.com|설명말;1;0;0;`,
//! `mailto\:a@example.com\?subject=제목;2;0;0;`, `?책1;0;0;0;` (문서의 처음: `;0;0;0;`),
//! `C\:\\a\\b.hwp?책1;0;0;2;` and, for an existing file, `C\:\\a\\b.txt;3;0;0;`.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{CheckRadioButton, IsDlgButtonChecked};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    DLGTEMPLATE, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IDCANCEL, IDOK, LB_ADDSTRING, LB_GETCURSEL, LB_SETCURSEL, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, WINDOW_LONG_PTR_INDEX, WM_CLOSE, WM_COMMAND, WM_INITDIALOG, WM_LBUTTONDOWN,
};
use windows::core::PCWSTR;

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c, off};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const DISPLAY: u16 = 1800;
const DESCRIPTION: u16 = 1801;
const WEB: u16 = 1802;
const ADDRESS: u16 = 1803;
const FILE: u16 = 1804;
const FILE_PATH: u16 = 1805;
const NEW_DOCUMENT: u16 = 1807;
const STATUS: u16 = 1811;
const PLACES: u16 = 1821;
const DOCUMENT_FILE: u16 = 1823;
const OPEN_HERE: u16 = 1827;
const OPEN_WINDOW: u16 = 1829;
const MAIL: u16 = 1831;
const SUBJECT: u16 = 1833;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// What the 파일 이름 box holds for the document being edited, as in Hangul.
const THIS_DOCUMENT: &str = "[현재 문서]";
/// The first place in the 한글 문서 list.
const DOCUMENT_START: &str = "문서의 처음";

/// Controls shown on each tab, by ID range.
const WEB_TAB: std::ops::RangeInclusive<u16> = 1802..=1810;
const DOCUMENT_TAB: std::ops::RangeInclusive<u16> = 1820..=1829;
const MAIL_TAB: std::ops::RangeInclusive<u16> = 1830..=1839;

// Positions follow Hangul 2024's 하이퍼링크 (446 x 573 with its title bar), read from its
// accessibility tree.
static LAYOUT: Layout = Layout {
    width: 444,
    height: 542,
    controls: &CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 113, labels: &["웹 주소/파일", "HWP 문서", "전자 우편"] },
        Decor::Frame([16, 129, 325, 387]),
    ],
};

/// 하이퍼링크 고치기 (12-14, read from Hangul 2024's accessibility tree): the same window with
/// 고치기, 취소 and 링크 지우기 in a wider column, and the fields to their left 13 pixels narrower.
static EDIT_LAYOUT: Layout = Layout {
    width: 444,
    height: 542,
    controls: &EDIT_CONTROLS,
    decor: &[
        Decor::Tabs { x: 26, y: 113, labels: &["웹 주소/파일", "HWP 문서", "전자 우편"] },
        Decor::Frame([16, 129, 312, 387]),
    ],
};

const REMOVE: u16 = 1812;

static EDIT_CONTROLS: [Control; 34] = edit_controls();

const fn edit_controls() -> [Control; 34] {
    let mut out = [CONTROLS_BASE[0]; 34];
    let mut index = 0;
    while index < CONTROLS_BASE.len() {
        out[index] = CONTROLS_BASE[index];
        index += 1;
    }
    out[0] = c(INSERT, Kind::DefaultButton, [340, 11, 93, 28], "고치기(&D)");
    out[1] = c(CANCEL, Kind::Button, [340, 45, 93, 28], "취소");
    // 표시할 문자열, 설명할 문자열, 연결 대상 and the address.
    out[3].rect[2] = 230;
    out[5].rect[2] = 230;
    out[6].rect[2] = 312;
    out[8].rect[2] = 247;
    out[32].rect[2] = 407;
    out[33] = c(REMOVE, Kind::Button, [340, 93, 93, 28], "링크 지우기(&X)");
    out
}

static CONTROLS: [Control; 33] = CONTROLS_BASE;

const CONTROLS_BASE: [Control; 33] = [
    c(INSERT, Kind::DefaultButton, [353, 11, 80, 28], "넣기(&D)"),
    c(CANCEL, Kind::Button, [353, 45, 80, 28], "취소"),
    c(0, Kind::Label, [16, 19, 74, 21], "표시할 문자열"),
    c(DISPLAY, Kind::Field, [98, 19, 243, 21], ""),
    c(0, Kind::Label, [16, 49, 74, 21], "설명할 문자열"),
    c(DESCRIPTION, Kind::Field, [98, 49, 243, 21], ""),
    c(0, Kind::Section, [16, 87, 325, 16], "연결 대상"),
    c(WEB, Kind::Radio, [33, 155, 90, 20], "웹 주소"),
    c(ADDRESS, Kind::Field, [54, 177, 260, 21], ""),
    c(FILE, Kind::Radio, [33, 209, 90, 20], "기존 파일"),
    c(FILE_PATH, Kind::Field, [54, 231, 237, 21], ""),
    off(1806, Kind::Button, [54, 259, 120, 22], "절대 경로↔상대 경로"),
    c(NEW_DOCUMENT, Kind::Radio, [33, 293, 110, 20], "새 문서 만들기"),
    off(1808, Kind::Field, [54, 315, 237, 21], ""),
    off(1809, Kind::Check, [54, 343, 160, 20], "문서를 지금 편집"),
    off(1810, Kind::Button, [54, 369, 120, 22], "절대 경로↔상대 경로"),
    c(1820, Kind::Label, [33, 157, 60, 20], "파일 이름"),
    // Hangul's box takes a typed file name; [현재 문서] is the document being edited.
    c(DOCUMENT_FILE, Kind::Field, [33, 186, 261, 21], ""),
    off(1824, Kind::Button, [300, 186, 24, 23], "..."),
    c(PLACES, Kind::List, [31, 214, 295, 218], ""),
    off(1825, Kind::Button, [33, 436, 124, 24], "절대 경로↔상대 경로"),
    c(1826, Kind::Section, [35, 466, 290, 16], "연결 문서 열기"),
    c(OPEN_HERE, Kind::Radio, [45, 487, 90, 20], "현재 탭으로"),
    c(1828, Kind::Radio, [136, 487, 78, 20], "새 탭으로"),
    c(OPEN_WINDOW, Kind::Radio, [216, 487, 78, 20], "새 창으로"),
    c(1830, Kind::Label, [33, 157, 120, 20], "전자 우편 주소"),
    c(MAIL, Kind::Field, [38, 189, 281, 18], ""),
    c(1832, Kind::Label, [33, 217, 120, 20], "제목"),
    c(SUBJECT, Kind::Field, [38, 249, 281, 18], ""),
    c(1834, Kind::Label, [33, 277, 200, 20], "최근 사용한 전자 우편 주소"),
    off(1835, Kind::List, [31, 304, 295, 177], ""),
    off(1836, Kind::Button, [33, 485, 24, 24], "×"),
    c(STATUS, Kind::Status, [16, 520, 420, 18], ""),
];

/// What 넣기 returns: the text to show, what to store (a web address or a Hangul link command)
/// and how to name the target in a notice.
pub(crate) struct HyperlinkChoice {
    pub(crate) display: String,
    pub(crate) address: String,
    pub(crate) label: String,
}

/// What 하이퍼링크 고치기 returns: the link's new text and address, or 링크 지우기.
pub(crate) enum HyperlinkEdit {
    Change(HyperlinkChoice),
    Remove,
}

/// A Hangul link command taken apart: the target (escapes undone, without the description),
/// 설명할 문자열, 종류 (0 한글 문서, 1 웹 주소, 2 전자 우편, 3 기존 파일), 대상 종류 (0 책갈피) and
/// 여는 방법 (0 현재 탭, 1 새 탭, 2 새 창).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct LinkParts {
    pub(crate) target: String,
    pub(crate) description: String,
    pub(crate) kind: u32,
    pub(crate) target_type: u32,
    pub(crate) open: u32,
}

/// What Hangul 2024's dialog marks with `\`: on web, file and document targets `\ : ; ? # |`,
/// on e-mail addresses the same but `#`.
const WEB_ESCAPES: &[char] = &['\\', ':', ';', '?', '#', '|'];
const MAIL_ESCAPES: &[char] = &['\\', ':', ';', '?', '|'];

fn escape(text: &str, escapes: &[char]) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        if escapes.contains(&ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

impl LinkParts {
    /// The command Hangul's dialog stores. An e-mail link carries its description after the
    /// address, marked like the rest of it, as Hangul 2024 writes it.
    pub(crate) fn command(&self) -> String {
        let mut out = match self.kind {
            2 => {
                let mut whole = self.target.clone();
                if !self.description.is_empty() {
                    whole.push('|');
                    whole.push_str(&self.description);
                }
                escape(&whole, MAIL_ESCAPES)
            }
            0 => match self.target.split_once('?') {
                Some((file, mark)) => format!("{}?{}", escape(file, WEB_ESCAPES), escape(mark, WEB_ESCAPES)),
                None => escape(&self.target, WEB_ESCAPES),
            },
            _ => escape(&self.target, WEB_ESCAPES),
        };
        if self.kind != 2 && !self.description.is_empty() {
            out.push('|');
            out.push_str(&escape(&self.description, WEB_ESCAPES));
        }
        out.push_str(&format!(";{};{};{};", self.kind, self.target_type, self.open));
        out
    }

    /// What the dialog hands back: a web link with no description as its plain address (the
    /// engine stores it the same way), anything else as its command.
    pub(crate) fn address(&self) -> String {
        if self.kind == 1 && self.description.is_empty() && self.target_type == 0 && self.open == 0 {
            self.target.clone()
        } else {
            self.command()
        }
    }

    /// Reads what 고치기 shows for a link: a Hangul link command, or a plain web address.
    pub(crate) fn parse(address: &str) -> Self {
        let mut parts = vec![String::new()];
        let mut bar = None;
        let mut chars = address.chars();
        let mut broken = false;
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => match chars.next() {
                    Some(next) => parts.last_mut().map_or((), |part| part.push(next)),
                    None => broken = true,
                },
                ';' => parts.push(String::new()),
                '|' if parts.len() == 1 && bar.is_none() => bar = Some(parts[0].len()),
                _ => parts.last_mut().map_or((), |part| part.push(ch)),
            }
        }
        let number = |text: &str| (!text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit())).then(|| text.parse::<u32>().ok()).flatten();
        let numbers = (parts.len() == 5 && parts[4].is_empty() && !broken)
            .then(|| Some((number(&parts[1])?, number(&parts[2])?, number(&parts[3])?)))
            .flatten();
        let Some((kind, target_type, open)) = numbers else {
            return Self { target: address.to_owned(), kind: 1, ..Self::default() };
        };
        let mut target = std::mem::take(&mut parts[0]);
        let description = bar.map(|at| target.split_off(at)).unwrap_or_default();
        Self { target, description, kind, target_type, open }
    }

    /// How a notice names the target.
    fn label(&self) -> String {
        match self.kind {
            0 => {
                let (file, mark) = self.target.split_once('?').unwrap_or((self.target.as_str(), ""));
                let file = if file.is_empty() { "현재 문서" } else { file };
                if mark.is_empty() { format!("{file}의 처음") } else { format!("{file}의 책갈피 {mark}") }
            }
            _ => self.target.clone(),
        }
    }
}

struct State {
    display: String,
    /// The link being edited (하이퍼링크 고치기); None for 넣기.
    address: Option<LinkParts>,
    /// The document's bookmarks, for the 한글 문서 list.
    bookmarks: Vec<String>,
    /// The places the list shows after 문서의 처음.
    places: RefCell<Vec<String>>,
    tab: Cell<usize>,
    result: RefCell<Option<HyperlinkChoice>>,
    removed: Cell<bool>,
}

fn show(owner: HWND, display: &str, address: Option<&str>, bookmarks: &[String]) -> Option<State> {
    let state = State {
        display: display.to_owned(),
        address: address.map(LinkParts::parse),
        bookmarks: bookmarks.to_vec(),
        places: RefCell::new(Vec::new()),
        tab: Cell::new(0),
        result: RefCell::new(None),
        removed: Cell::new(false),
    };
    let template = if address.is_some() { hd::template("하이퍼링크 고치기", &EDIT_LAYOUT) } else { hd::template("하이퍼링크", &LAYOUT) };
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    unsafe {
        DialogBoxIndirectParamW(
            Some(HINSTANCE(instance.0)), template.as_ptr().cast::<DLGTEMPLATE>(), Some(owner),
            Some(dialog_proc), LPARAM((&state as *const State) as isize),
        )
    };
    Some(state)
}

/// Shows 하이퍼링크 with `display` prefilled (the selected text) and the document's `bookmarks`
/// in the 한글 문서 list; returns what to link.
pub(crate) fn choose_hyperlink(owner: HWND, display: &str, bookmarks: &[String]) -> Option<HyperlinkChoice> {
    show(owner, display, None, bookmarks)?.result.into_inner()
}

/// Shows 하이퍼링크 고치기 for a link showing `display` and leading to `address` (a web
/// address or a Hangul link command).
pub(crate) fn edit_hyperlink(owner: HWND, display: &str, address: &str, bookmarks: &[String]) -> Option<HyperlinkEdit> {
    let state = show(owner, display, Some(address), bookmarks)?;
    if state.removed.get() {
        return Some(HyperlinkEdit::Remove);
    }
    state.result.into_inner().map(HyperlinkEdit::Change)
}

fn layout(state: &State) -> &'static Layout {
    if state.address.is_some() { &EDIT_LAYOUT } else { &LAYOUT }
}

/// A web address as Hangul accepts it: a bare host gets http:// in front.
pub(crate) fn normalized_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(text.to_owned())
    } else if text.contains("://") {
        None
    } else {
        Some(format!("http://{text}"))
    }
}

/// The e-mail address and subject of a `mailto:` target.
fn mail_parts(target: &str) -> (String, String) {
    let rest = target.get(..7).filter(|scheme| scheme.eq_ignore_ascii_case("mailto:")).map_or(target, |_| &target[7..]);
    match rest.split_once("?subject=") {
        Some((address, subject)) => (address.to_owned(), subject.to_owned()),
        None => (rest.to_owned(), String::new()),
    }
}

/// The 연결 대상 of each tab, from what is typed: `tab`, whether 기존 파일 is chosen on the
/// first, the 한글 문서 file box, the chosen place and 여는 방법, and the description.
#[derive(Clone, Debug, Default)]
struct Typed {
    tab: usize,
    file: bool,
    new_document: bool,
    address: String,
    file_path: String,
    document: String,
    place: Option<String>,
    open: u32,
    mail: String,
    subject: String,
    description: String,
}

/// What to store for `typed`, or the message that says what is missing.
fn link_for(typed: &Typed) -> Result<LinkParts, &'static str> {
    let description = typed.description.trim().to_owned();
    match typed.tab {
        0 if typed.new_document => Err("새 문서를 만들어 연결하는 기능은 아직 Jueony에 없습니다."),
        0 if typed.file => {
            let path = typed.file_path.trim();
            if path.is_empty() || path.chars().any(char::is_control) {
                return Err("연결할 파일의 경로를 입력하세요.");
            }
            Ok(LinkParts { target: path.to_owned(), description, kind: 3, ..LinkParts::default() })
        }
        0 => {
            let target = normalized_address(&typed.address).ok_or("http:// 또는 https:// 웹 주소를 입력하세요.")?;
            Ok(LinkParts { target, description, kind: 1, ..LinkParts::default() })
        }
        1 => {
            let file = typed.document.trim();
            let here = file.is_empty() || file == THIS_DOCUMENT;
            let mark = typed.place.as_deref().unwrap_or("");
            if file.chars().chain(mark.chars()).any(char::is_control) {
                return Err("파일 이름이나 책갈피 이름에 쓸 수 없는 글자가 있습니다.");
            }
            let mut target = if here { String::new() } else { file.to_owned() };
            if !mark.is_empty() {
                target.push('?');
                target.push_str(mark);
            }
            // The document being edited is opened where it is; 연결 문서 열기 is for other files.
            let open = if here { 0 } else { typed.open };
            Ok(LinkParts { target, description, kind: 0, target_type: 0, open })
        }
        _ => {
            let mail = typed.mail.trim();
            if mail.is_empty() || mail.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
                return Err("전자 우편 주소를 입력하세요.");
            }
            let subject = typed.subject.trim();
            let mut target = format!("mailto:{mail}");
            if !subject.is_empty() {
                target.push_str("?subject=");
                target.push_str(subject);
            }
            Ok(LinkParts { target, description, kind: 2, ..LinkParts::default() })
        }
    }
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

fn checked(window: HWND, id: u16) -> bool {
    let state = unsafe { IsDlgButtonChecked(window, i32::from(id)) };
    state == 1
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn show_tab(window: HWND, tab: usize) {
    for (index, ids) in [WEB_TAB, DOCUMENT_TAB, MAIL_TAB].into_iter().enumerate() {
        for id in ids {
            if let Ok(control) = unsafe { GetDlgItem(Some(window), i32::from(id)) } {
                let _ = unsafe { ShowWindow(control, if index == tab { SW_SHOW } else { SW_HIDE }) };
            }
        }
    }
    set_text(window, STATUS, "");
}

fn switch_tab(window: HWND, state: &State, tab: usize) {
    state.tab.set(tab);
    hd::set_active_tab(window, tab);
    show_tab(window, tab);
    follow_inputs(window, state);
}

/// Fills the 한글 문서 list: 문서의 처음, then the bookmarks (and the link's own bookmark when
/// this document no longer has it), choosing `chosen`.
fn fill_places(window: HWND, state: &State, chosen: Option<&str>) {
    let mut places = state.bookmarks.clone();
    if let Some(mark) = chosen.filter(|mark| !mark.is_empty() && !places.iter().any(|place| place == mark)) {
        places.push(mark.to_owned());
    }
    let Ok(list) = (unsafe { GetDlgItem(Some(window), i32::from(PLACES)) }) else { return };
    for label in std::iter::once(DOCUMENT_START).chain(places.iter().map(String::as_str)) {
        let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        unsafe { SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize))) };
    }
    let row = chosen.and_then(|mark| places.iter().position(|place| place == mark)).map_or(0, |row| row + 1);
    unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row)), None) };
    *state.places.borrow_mut() = places;
}

fn chosen_place(window: HWND, state: &State) -> Option<String> {
    let list = unsafe { GetDlgItem(Some(window), i32::from(PLACES)) }.ok()?;
    let row = usize::try_from(unsafe { SendMessageW(list, LB_GETCURSEL, None, None) }.0).ok()?;
    row.checked_sub(1).and_then(|index| state.places.borrow().get(index).cloned())
}

fn typed(window: HWND, state: &State) -> Typed {
    let open = (OPEN_HERE..=OPEN_WINDOW).position(|id| checked(window, id)).unwrap_or(0) as u32;
    Typed {
        tab: state.tab.get(),
        file: checked(window, FILE),
        new_document: checked(window, NEW_DOCUMENT),
        address: text(window, ADDRESS),
        file_path: text(window, FILE_PATH),
        document: text(window, DOCUMENT_FILE),
        place: chosen_place(window, state),
        open,
        mail: text(window, MAIL),
        subject: text(window, SUBJECT),
        description: text(window, DESCRIPTION),
    }
}

fn accept(window: HWND, state: &State) {
    match link_for(&typed(window, state)) {
        Ok(link) => {
            let display = text(window, DISPLAY);
            let display = if display.trim().is_empty() { link.label() } else { display };
            *state.result.borrow_mut() = Some(HyperlinkChoice { display, address: link.address(), label: link.label() });
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        Err(message) => set_text(window, STATUS, message),
    }
}

/// 넣기 follows whether the chosen target has what it needs, and 연결 문서 열기 whether the
/// 한글 문서 is another file, as in Hangul.
fn follow_inputs(window: HWND, state: &State) {
    let filled = |id: u16| unsafe { GetDlgItem(Some(window), i32::from(id)) }.is_ok_and(|field| unsafe { GetWindowTextLengthW(field) } > 0);
    let ready = match state.tab.get() {
        0 if checked(window, FILE) => filled(FILE_PATH),
        0 => filled(ADDRESS),
        1 => true,
        _ => filled(MAIL),
    };
    enable(window, INSERT, ready);
    let document = text(window, DOCUMENT_FILE);
    let other = !document.trim().is_empty() && document.trim() != THIS_DOCUMENT;
    for id in OPEN_HERE..=OPEN_WINDOW {
        enable(window, id, other);
    }
}

/// Puts the edited link's values in their tab.
fn show_link(window: HWND, state: &State, link: &LinkParts) -> usize {
    set_text(window, DESCRIPTION, &link.description);
    match link.kind {
        0 => {
            let (file, mark) = link.target.split_once('?').unwrap_or((link.target.as_str(), ""));
            set_text(window, DOCUMENT_FILE, if file.is_empty() { THIS_DOCUMENT } else { file });
            fill_places(window, state, Some(mark));
            let open = OPEN_HERE + link.open.min(2) as u16;
            let _ = unsafe { CheckRadioButton(window, i32::from(OPEN_HERE), i32::from(OPEN_WINDOW), i32::from(open)) };
            1
        }
        2 => {
            let (mail, subject) = mail_parts(&link.target);
            set_text(window, MAIL, &mail);
            set_text(window, SUBJECT, &subject);
            2
        }
        3 => {
            set_text(window, FILE_PATH, &link.target);
            let _ = unsafe { CheckRadioButton(window, i32::from(WEB), i32::from(NEW_DOCUMENT), i32::from(FILE)) };
            0
        }
        _ => {
            set_text(window, ADDRESS, &link.target);
            0
        }
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, state(window).map_or(&LAYOUT, layout));
        let _ = unsafe { CheckRadioButton(window, i32::from(WEB), i32::from(NEW_DOCUMENT), i32::from(WEB)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(OPEN_HERE), i32::from(OPEN_WINDOW), i32::from(OPEN_HERE)) };
        set_text(window, DOCUMENT_FILE, THIS_DOCUMENT);
        let mut tab = 0;
        if let Some(state) = state(window) {
            set_text(window, DISPLAY, &state.display);
            match &state.address {
                Some(link) => tab = show_link(window, state, link),
                None => fill_places(window, state, None),
            }
            if state.address.as_ref().is_some_and(|link| link.kind != 0) {
                fill_places(window, state, None);
            }
            switch_tab(window, state, tab);
        }
        if tab != 0 {
            hd::set_active_tab(window, tab);
        }
        // Start where the address goes when the text is already chosen, as Hangul does.
        let first = if state(window).is_some_and(|state| !state.display.is_empty()) {
            match tab { 1 => PLACES, 2 => MAIL, _ => ADDRESS }
        } else {
            DISPLAY
        };
        if let Ok(field) = unsafe { GetDlgItem(Some(window), i32::from(first)) } {
            let _ = unsafe { SetFocus(Some(field)) };
        }
        return 0;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    // EN_CHANGE in a field 넣기 or 연결 문서 열기 depend on.
    if message == WM_COMMAND && (word.0 >> 16) as u16 == 0x0300 && matches!(word.0 as u16, ADDRESS | FILE_PATH | MAIL | DOCUMENT_FILE) {
        follow_inputs(window, state);
        return 0;
    }
    match message {
        WM_CLOSE => {
            let _ = unsafe { EndDialog(window, CANCEL as isize) };
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((parameter.0 & 0xFFFF) as i16 as i32, ((parameter.0 >> 16) & 0xFFFF) as i16 as i32);
            if let Some(tab) = hd::tab_at(window, x, y).filter(|&tab| tab != state.tab.get()) {
                switch_tab(window, state, tab);
            }
            1
        }
        WM_COMMAND => match (word.0 as u16, (word.0 >> 16) as u16) {
            // The three targets sit apart, so their radios are grouped here.
            (id @ (WEB | FILE | NEW_DOCUMENT), 0) => {
                let _ = unsafe { CheckRadioButton(window, i32::from(WEB), i32::from(NEW_DOCUMENT), i32::from(id)) };
                follow_inputs(window, state);
                1
            }
            (id @ OPEN_HERE..=OPEN_WINDOW, 0) => {
                let _ = unsafe { CheckRadioButton(window, i32::from(OPEN_HERE), i32::from(OPEN_WINDOW), i32::from(id)) };
                1
            }
            (CANCEL, 0) => {
                let _ = unsafe { EndDialog(window, CANCEL as isize) };
                1
            }
            (INSERT, 0) => {
                accept(window, state);
                1
            }
            (REMOVE, 0) if state.address.is_some() => {
                state.removed.set(true);
                let _ = unsafe { EndDialog(window, REMOVE as isize) };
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

    #[test]
    fn the_edit_layout_has_hangul_s_buttons_and_every_control_once() {
        let mut ids: Vec<u16> = EDIT_CONTROLS.iter().map(|control| control.id).filter(|id| *id != 0).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
        assert_eq!(CONTROLS.len() + 1, EDIT_CONTROLS.len());
        let find = |id: u16| EDIT_CONTROLS.iter().find(|control| control.id == id).unwrap();
        assert_eq!((find(INSERT).text, find(INSERT).rect), ("고치기(&D)", [340, 11, 93, 28]));
        assert_eq!((find(CANCEL).text, find(CANCEL).rect), ("취소", [340, 45, 93, 28]));
        assert_eq!((find(REMOVE).text, find(REMOVE).rect), ("링크 지우기(&X)", [340, 93, 93, 28]));
        assert_eq!([find(DISPLAY).rect[2], find(DESCRIPTION).rect[2], find(ADDRESS).rect[2]], [230, 230, 247]);
        // 넣기 keeps its own layout.
        assert_eq!(CONTROLS[0].text, "넣기(&D)");
        // Every target can be typed now: file path, document file, its places and e-mail.
        for id in [FILE_PATH, DOCUMENT_FILE, PLACES, OPEN_HERE, MAIL, SUBJECT] {
            assert!(find(id).enabled, "{id}");
        }
    }

    #[test]
    fn bare_hosts_get_http_and_other_schemes_are_refused() {
        assert_eq!(normalized_address(" www.example.com ").as_deref(), Some("http://www.example.com"));
        assert_eq!(normalized_address("HTTPS://a.b/c").as_deref(), Some("HTTPS://a.b/c"));
        assert_eq!(normalized_address("ftp://a.b"), None);
        assert_eq!(normalized_address("a b"), None);
        assert_eq!(normalized_address(""), None);
    }

    /// The commands Hangul 2024's dialog stored for what was typed in it (12-14).
    #[test]
    fn each_tab_makes_the_command_hangul_s_dialog_made() {
        let web = Typed { address: "www.example.com".into(), description: "설명말".into(), ..Typed::default() };
        assert_eq!(link_for(&web).unwrap().address(), "http\\://www.example.com|설명말;1;0;0;");
        let plain = Typed { address: "https://example.com/a?b=1#c;d|e".into(), ..Typed::default() };
        // A plain web address goes as it is; the engine stores it as Hangul's dialog did.
        assert_eq!(link_for(&plain).unwrap().address(), "https://example.com/a?b=1#c;d|e");
        assert_eq!(link_for(&plain).unwrap().command(), "https\\://example.com/a\\?b=1\\#c\\;d\\|e;1;0;0;");
        let mail = Typed { tab: 2, mail: "a@example.com".into(), subject: "제목 말;#:".into(), ..Typed::default() };
        assert_eq!(link_for(&mail).unwrap().address(), "mailto\\:a@example.com\\?subject=제목 말\\;#\\:;2;0;0;");
        let bare = Typed { tab: 2, mail: "b@example.com".into(), ..Typed::default() };
        assert_eq!(link_for(&bare).unwrap().address(), "mailto\\:b@example.com;2;0;0;");
        // Hangul writes an e-mail link's description after its subject, marked with the rest.
        let described = Typed { tab: 2, mail: "c@example.com".into(), subject: "s|".into(), description: "설명;|:".into(), ..Typed::default() };
        assert_eq!(link_for(&described).unwrap().address(), "mailto\\:c@example.com\\?subject=s\\|\\|설명\\;\\|\\:;2;0;0;");
        let mark = Typed { tab: 1, document: THIS_DOCUMENT.into(), place: Some("책1".into()), open: 2, ..Typed::default() };
        assert_eq!(link_for(&mark).unwrap().address(), "?책1;0;0;0;", "this document opens where it is");
        let start = Typed { tab: 1, document: THIS_DOCUMENT.into(), ..Typed::default() };
        assert_eq!(link_for(&start).unwrap().address(), ";0;0;0;");
        let other = Typed { tab: 1, document: "C:\\a\\t.hwp".into(), place: Some("책1".into()), open: 2, ..Typed::default() };
        assert_eq!(link_for(&other).unwrap().address(), "C\\:\\\\a\\\\t.hwp?책1;0;0;2;");
        let file = Typed { file: true, file_path: "C:\\a\\t.txt".into(), ..Typed::default() };
        assert_eq!(link_for(&file).unwrap().address(), "C\\:\\\\a\\\\t.txt;3;0;0;");
        for refused in [
            Typed { address: "ftp://x".into(), ..Typed::default() },
            Typed { file: true, ..Typed::default() },
            Typed { new_document: true, address: "x".into(), ..Typed::default() },
            Typed { tab: 2, ..Typed::default() },
            Typed { tab: 2, mail: "a b@c".into(), ..Typed::default() },
        ] {
            assert!(link_for(&refused).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn edited_links_come_apart_into_what_each_tab_shows() {
        for address in [
            "http\\://www.example.com|설명말;1;0;0;", "mailto\\:a@example.com\\?subject=제목 말\\;#\\:;2;0;0;", "?책1;0;0;0;",
            ";0;0;0;", "C\\:\\\\a\\\\t.hwp?책1;0;0;2;", "C\\:\\\\a\\\\t.txt;3;0;0;",
        ] {
            assert_eq!(LinkParts::parse(address).address(), address);
        }
        let web = LinkParts::parse("http\\://www.example.com|설명말;1;0;0;");
        assert_eq!((web.target.as_str(), web.description.as_str(), web.kind), ("http://www.example.com", "설명말", 1));
        assert_eq!(LinkParts::parse("https://example.com/a?b"), LinkParts { target: "https://example.com/a?b".into(), kind: 1, ..LinkParts::default() });
        let mail = LinkParts::parse("mailto\\:a@example.com\\?subject=제목;2;0;0;");
        assert_eq!(mail_parts(&mail.target), ("a@example.com".to_owned(), "제목".to_owned()));
        let other = LinkParts::parse("C\\:\\\\a\\\\t.hwp?책1;0;0;2;");
        assert_eq!((other.target.as_str(), other.open), ("C:\\a\\t.hwp?책1", 2));
        assert_eq!(other.label(), "C:\\a\\t.hwp의 책갈피 책1");
        assert_eq!(LinkParts::parse(";0;0;0;").label(), "현재 문서의 처음");
    }
}
