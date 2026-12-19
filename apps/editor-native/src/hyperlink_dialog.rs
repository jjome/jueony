//! Hangul 2024's 하이퍼링크 dialog: the text to show, a description, and what it links to on
//! three tabs: a web address, an existing file or a new document; a place in a Hangul document
//! (this one or another file, chosen in a tree of its bookmarks, outline paragraphs, tables,
//! pictures and equations, opened in the current tab, a new tab or a new window); or an e-mail
//! address with a subject. 하이퍼링크 고치기 (고치기 on a link) is the same dialog with the link's
//! values and 고치기, 취소 and 링크 지우기 buttons.
//!
//! The dialog hands back what Hangul's dialog stores: a plain web address, or the link command
//! `대상[|설명];종류;대상 종류;여는 방법;` that Hangul 2024 wrote for each kind (12-14 and 12-15, a
//! private automation instance driving the dialog): `http\://www.example.com|설명말;1;0;0;`,
//! `mailto\:a@example.com\?subject=제목;2;0;0;`, `?책1;0;0;0;` (문서의 처음: `;0;0;0;`), an outline
//! paragraph, table, picture or equation as `#` and its ID with 대상 종류 1 to 4
//! (`?#199778315;0;1;0;`), another document as `C\:\a\b.hwp?책1;0;0;2;` or, after 절대 경로↔상대
//! 경로, `.\sub\b.hwp?책1;0;0;0;` (the path's `\` is not marked), and an existing file as
//! `C\:\a\b.txt;3;0;0;`. 새 문서 만들기 makes an empty document where its save dialog says and
//! links to it as an existing file.

use std::cell::{Cell, RefCell};
use std::path::{Component, Path, PathBuf};

use jueony_editor_native::bookmark_editing::{
    LINK_TO_BOOKMARK, LINK_TO_EQUATION, LINK_TO_OUTLINE, LINK_TO_PICTURE, LINK_TO_TABLE, LinkPlace, LinkPlaces,
};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    CheckRadioButton, HTREEITEM, ICC_TREEVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, IsDlgButtonChecked,
    NMHDR, TVE_EXPAND, TVGN_CARET, TVI_LAST, TVI_ROOT, TVIF_PARAM, TVIF_TEXT, TVINSERTSTRUCTW,
    TVINSERTSTRUCTW_0, TVITEMW, TVM_DELETEITEM, TVM_EXPAND, TVM_GETITEMW, TVM_GETNEXTITEM, TVM_INSERTITEMW,
    TVM_SELECTITEM, TVN_SELCHANGEDW, TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT, TVS_SHOWSELALWAYS, WC_TREEVIEWW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DLGTEMPLATE, DestroyWindow, DialogBoxIndirectParamW, EndDialog, GetDlgItem, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, HMENU, IDCANCEL, IDOK, SW_HIDE, SW_SHOW, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_LONG_PTR_INDEX, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_GETFONT, WM_INITDIALOG, WM_LBUTTONDOWN, WM_SETFONT, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, PWSTR};

use crate::hangul_dialog::{self as hd, Control, Decor, Kind, Layout, c};

const INSERT: u16 = IDOK.0 as u16;
const CANCEL: u16 = IDCANCEL.0 as u16;
const DISPLAY: u16 = 1800;
const DESCRIPTION: u16 = 1801;
const WEB: u16 = 1802;
const ADDRESS: u16 = 1803;
const FILE: u16 = 1804;
const FILE_PATH: u16 = 1805;
const FILE_RELATIVE: u16 = 1806;
const NEW_DOCUMENT: u16 = 1807;
const NEW_PATH: u16 = 1808;
const EDIT_NOW: u16 = 1809;
const NEW_RELATIVE: u16 = 1810;
const STATUS: u16 = 1811;
const PLACES: u16 = 1821;
const DOCUMENT_FILE: u16 = 1823;
const DOCUMENT_BROWSE: u16 = 1824;
const DOCUMENT_RELATIVE: u16 = 1825;
const OPEN_HERE: u16 = 1827;
const OPEN_WINDOW: u16 = 1829;
const MAIL: u16 = 1831;
const SUBJECT: u16 = 1833;
/// 찾아보기 beside 기존 파일 and beside 새 문서 만들기's name.
const FILE_BROWSE: u16 = 2805;
const NEW_BROWSE: u16 = 2806;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);

/// What the 파일 이름 box holds for the document being edited, as in Hangul.
const THIS_DOCUMENT: &str = "[현재 문서]";
/// The first place under 책갈피.
const DOCUMENT_START: &str = "문서의 처음";
/// The tree's branches under the document, as Hangul 2024 names them.
const BRANCHES: [(u32, &str); 5] =
    [(LINK_TO_BOOKMARK, "책갈피"), (LINK_TO_OUTLINE, "개요"), (LINK_TO_TABLE, "표"), (LINK_TO_PICTURE, "그림"), (LINK_TO_EQUATION, "수식")];

/// Controls shown on each tab, by ID range (with the web tab's two 찾아보기).
const WEB_TAB: std::ops::RangeInclusive<u16> = 1802..=1810;
const DOCUMENT_TAB: std::ops::RangeInclusive<u16> = 1820..=1829;
const MAIL_TAB: std::ops::RangeInclusive<u16> = 1830..=1839;

// Positions follow Hangul 2024's 하이퍼링크 (446 x 573 with its title bar), read from its
// accessibility tree and window captures.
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

const CONTROL_COUNT: usize = 35;
static EDIT_CONTROLS: [Control; CONTROL_COUNT + 1] = edit_controls();

const fn edit_controls() -> [Control; CONTROL_COUNT + 1] {
    let mut out = [CONTROLS_BASE[0]; CONTROL_COUNT + 1];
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
    out[CONTROL_COUNT] = c(REMOVE, Kind::Button, [340, 93, 93, 28], "링크 지우기(&X)");
    out
}

static CONTROLS: [Control; CONTROL_COUNT] = CONTROLS_BASE;

const CONTROLS_BASE: [Control; CONTROL_COUNT] = [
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
    c(FILE_RELATIVE, Kind::Button, [54, 259, 120, 22], "절대 경로↔상대 경로"),
    c(NEW_DOCUMENT, Kind::Radio, [33, 293, 110, 20], "새 문서 만들기"),
    // The name comes from the save dialog behind 찾아보기, as in Hangul.
    c(NEW_PATH, Kind::Field, [54, 315, 237, 21], ""),
    c(EDIT_NOW, Kind::Check, [54, 343, 160, 20], "문서를 지금 편집"),
    c(NEW_RELATIVE, Kind::Button, [54, 369, 120, 22], "절대 경로↔상대 경로"),
    c(1820, Kind::Label, [33, 157, 60, 20], "파일 이름"),
    // Hangul's box takes a typed file name; [현재 문서] is the document being edited.
    c(DOCUMENT_FILE, Kind::Field, [33, 186, 261, 21], ""),
    c(DOCUMENT_BROWSE, Kind::Button, [300, 186, 24, 23], "..."),
    // A list box in the template; the dialog puts its tree in its place.
    c(PLACES, Kind::List, [31, 214, 295, 218], ""),
    c(DOCUMENT_RELATIVE, Kind::Button, [33, 436, 124, 24], "절대 경로↔상대 경로"),
    c(1826, Kind::Section, [35, 466, 290, 16], "연결 문서 열기"),
    c(OPEN_HERE, Kind::Radio, [45, 487, 90, 20], "현재 탭으로"),
    c(1828, Kind::Radio, [136, 487, 78, 20], "새 탭으로"),
    c(OPEN_WINDOW, Kind::Radio, [216, 487, 78, 20], "새 창으로"),
    c(1830, Kind::Label, [33, 157, 120, 20], "전자 우편 주소"),
    c(MAIL, Kind::Field, [38, 189, 281, 18], ""),
    c(1832, Kind::Label, [33, 217, 120, 20], "제목"),
    c(SUBJECT, Kind::Field, [38, 249, 281, 18], ""),
    c(1834, Kind::Label, [33, 277, 200, 20], "최근 사용한 전자 우편 주소"),
    hd::off(1835, Kind::List, [31, 304, 295, 177], ""),
    hd::off(1836, Kind::Button, [33, 485, 24, 24], "×"),
    c(STATUS, Kind::Status, [16, 520, 420, 18], ""),
    c(FILE_BROWSE, Kind::Button, [297, 231, 24, 23], "..."),
    c(NEW_BROWSE, Kind::Button, [297, 315, 24, 23], "..."),
];

/// What 넣기 returns: the text to show, what to store (a web address or a Hangul link command),
/// how to name the target in a notice, and for 새 문서 만들기 the file to make and whether to
/// open it (문서를 지금 편집).
pub(crate) struct HyperlinkChoice {
    pub(crate) display: String,
    pub(crate) address: String,
    pub(crate) label: String,
    pub(crate) new_document: Option<(PathBuf, bool)>,
    /// The text goes in front of the selected text, which stays unlinked
    /// ([`goes_ahead_of_selection`]).
    pub(crate) ahead: bool,
}

/// What 하이퍼링크 고치기 returns: the link's new text and address, or 링크 지우기.
pub(crate) enum HyperlinkEdit {
    Change(HyperlinkChoice),
    Remove,
}

/// A Hangul link command taken apart: the target (escapes undone, without the description),
/// 설명할 문자열, 종류 (0 한글 문서, 1 웹 주소, 2 전자 우편, 3 기존 파일), 대상 종류 (0 책갈피,
/// 1 개요, 2 표, 3 그림, 4 수식) and 여는 방법 (0 현재 탭, 1 새 탭, 2 새 창).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct LinkParts {
    pub(crate) target: String,
    pub(crate) description: String,
    pub(crate) kind: u32,
    pub(crate) target_type: u32,
    pub(crate) open: u32,
}

/// What Hangul 2024's dialog marks with `\`: on web targets `\ : ; ? # |`, on e-mail addresses
/// the same but `#`, and on file paths the same but `\` (12-15: `C\:\Users\a.hwp`).
const WEB_ESCAPES: &[char] = &['\\', ':', ';', '?', '#', '|'];
const MAIL_ESCAPES: &[char] = &['\\', ':', ';', '?', '|'];
const PATH_ESCAPES: &[char] = &[':', ';', '?', '#', '|'];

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
            0 => {
                // `#ID` of an outline paragraph, table, picture or equation goes unmarked.
                let mark_escapes: &[char] = if (1..=4).contains(&self.target_type) { &[] } else { WEB_ESCAPES };
                match self.target.split_once('?') {
                    Some((file, mark)) => format!("{}?{}", escape(file, PATH_ESCAPES), escape(mark, mark_escapes)),
                    None => escape(&self.target, PATH_ESCAPES),
                }
            }
            3 => escape(&self.target, PATH_ESCAPES),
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

    /// Reads what 고치기 shows for a link: a Hangul link command, or a plain web address. A `\`
    /// marks only the characters Hangul marks; elsewhere (a path's `\`) it is itself.
    pub(crate) fn parse(address: &str) -> Self {
        let mut parts = vec![String::new()];
        let mut bar = None;
        let mut chars = address.chars().peekable();
        let mut broken = false;
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => match chars.peek() {
                    Some(next) if WEB_ESCAPES.contains(next) => {
                        let next = *next;
                        chars.next();
                        parts.last_mut().map_or((), |part| part.push(next));
                    }
                    Some(_) => parts.last_mut().map_or((), |part| part.push(ch)),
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
                let branch = BRANCHES.iter().find(|(kind, _)| *kind == self.target_type).map_or("책갈피", |(_, name)| name);
                if mark.is_empty() { format!("{file}의 처음") } else { format!("{file}의 {branch} {mark}") }
            }
            _ => self.target.clone(),
        }
    }
}

/// A row of the 한글 문서 tree: a branch, or a place with its 대상 종류 and what the link stores
/// after `?` (None when the place cannot be linked).
#[derive(Clone, Debug, Eq, PartialEq)]
enum Row {
    Branch,
    Place { target_type: u32, mark: Option<String>, label: String },
}

/// What the tree shows: the document's name and its rows, each with its parent's index (None
/// for the root) and whether it starts open.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Tree {
    rows: Vec<(Option<usize>, String, Row, bool)>,
}

/// Where a place the document no longer has stands (it is never gone to from the dialog).
const NOWHERE: jueony_editor_native::TextPosition =
    jueony_editor_native::TextPosition { paragraph: jueony_editor_native::Paragraph { section: 0, index: 0 }, byte: 0 };

/// The tree for `places` under `root`. Hangul 2024 opens the document and 책갈피 for the current
/// document and every branch for another one (12-15). `chosen` (대상 종류 and mark) is added to its
/// branch when the document no longer has it.
fn tree_rows(root: &str, places: &LinkPlaces, other: bool, chosen: Option<(u32, &str)>) -> Tree {
    let mut tree = Tree::default();
    tree.rows.push((None, root.to_owned(), Row::Branch, true));
    for (target_type, name) in BRANCHES {
        let branch = tree.rows.len();
        tree.rows.push((Some(0), name.to_owned(), Row::Branch, other || target_type == LINK_TO_BOOKMARK));
        if target_type == LINK_TO_BOOKMARK {
            let start = Row::Place { target_type, mark: Some(String::new()), label: DOCUMENT_START.to_owned() };
            tree.rows.push((Some(branch), DOCUMENT_START.to_owned(), start, false));
        }
        let mut list: Vec<LinkPlace> = places.of_type(target_type).to_vec();
        if let Some((_, mark)) = chosen.filter(|(kind, mark)| *kind == target_type && !mark.is_empty()) {
            if !list.iter().any(|place| place.target.as_deref() == Some(mark)) {
                list.push(LinkPlace { label: mark.to_owned(), level: 0, target: Some(mark.to_owned()), position: NOWHERE });
            }
        }
        // Outline paragraphs nest under the nearest shallower one before them.
        let mut open: Vec<(u8, usize)> = Vec::new();
        for place in list {
            while open.last().is_some_and(|(level, _)| *level >= place.level) {
                open.pop();
            }
            let parent = open.last().map_or(branch, |(_, row)| *row);
            let row = tree.rows.len();
            let item = Row::Place { target_type, mark: place.target.clone(), label: place.label.clone() };
            tree.rows.push((Some(parent), place.label.clone(), item, true));
            if target_type == LINK_TO_OUTLINE {
                open.push((place.level, row));
            }
        }
    }
    tree
}

impl Tree {
    /// The row for `chosen`, or 문서의 처음.
    fn row_of(&self, chosen: Option<(u32, &str)>) -> usize {
        let (target_type, mark) = chosen.unwrap_or((LINK_TO_BOOKMARK, ""));
        self.rows.iter().position(|(_, _, row, _)| matches!(row,
            Row::Place { target_type: kind, mark: Some(held), .. } if *kind == target_type && held == mark))
            .unwrap_or(2)
    }
}

/// Reads another Hangul file's tree for the dialog.
pub(crate) type PlaceReader<'a> = &'a dyn Fn(&Path) -> Result<LinkPlaces, String>;

struct State<'a> {
    display: String,
    /// The link being edited (하이퍼링크 고치기); None for 넣기.
    address: Option<LinkParts>,
    /// This document's places.
    here: LinkPlaces,
    /// This document's folder, for relative paths; None until it is saved.
    folder: Option<PathBuf>,
    read: PlaceReader<'a>,
    tree: Cell<HWND>,
    /// The rows behind the tree's items (the item's lParam is the index).
    rows: RefCell<Vec<Row>>,
    /// The 파일 이름 text the tree was read for.
    loaded: RefCell<String>,
    /// The label the dialog last put in 표시할 문자열.
    shown_label: RefCell<String>,
    /// 새 문서 만들기's file, as its save dialog gave it.
    new_document: RefCell<Option<PathBuf>>,
    tab: Cell<usize>,
    result: RefCell<Option<HyperlinkChoice>>,
    removed: Cell<bool>,
}

fn show<'a>(owner: HWND, display: &str, address: Option<&str>, here: &LinkPlaces, folder: Option<&Path>, read: PlaceReader<'a>) -> Option<State<'a>> {
    let state = State {
        display: display.to_owned(),
        address: address.map(LinkParts::parse),
        here: here.clone(),
        folder: folder.map(Path::to_path_buf),
        read,
        tree: Cell::new(HWND::default()),
        rows: RefCell::new(Vec::new()),
        loaded: RefCell::new(String::new()),
        shown_label: RefCell::new(String::new()),
        new_document: RefCell::new(None),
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

/// Shows 하이퍼링크 with `display` prefilled (the selected text), this document's places in the
/// 한글 문서 tree and `folder` (this document's) for relative paths; `read` reads another file's
/// places. Returns what to link.
pub(crate) fn choose_hyperlink(owner: HWND, display: &str, here: &LinkPlaces, folder: Option<&Path>, read: PlaceReader<'_>) -> Option<HyperlinkChoice> {
    show(owner, display, None, here, folder, read)?.result.into_inner()
}

/// Shows 하이퍼링크 고치기 for a link showing `display` and leading to `address` (a web
/// address or a Hangul link command).
pub(crate) fn edit_hyperlink(
    owner: HWND, display: &str, address: &str, here: &LinkPlaces, folder: Option<&Path>, read: PlaceReader<'_>,
) -> Option<HyperlinkEdit> {
    let state = show(owner, display, Some(address), here, folder, read)?;
    if state.removed.get() {
        return Some(HyperlinkEdit::Remove);
    }
    state.result.into_inner().map(HyperlinkEdit::Change)
}

/// The command a link on an object stores for what the dialog returned (`address`): always the
/// whole link command, also for a plain web address (`http\://…;1;0;0;`), as Hangul 2024 writes
/// an object's `href` and CTRL_DATA (12-19).
pub(crate) fn object_link_command(address: &str) -> String {
    LinkParts::parse(address).command()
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

/// A path the dialog shows, made whole: a relative one (Hangul writes `.\sub\a.hwp`) is taken
/// from this document's `folder`.
pub(crate) fn resolved_path(text: &str, folder: Option<&Path>) -> Option<PathBuf> {
    let path = Path::new(text.trim());
    if path.is_absolute() {
        return Some(path.to_path_buf());
    }
    let mut whole = folder?.to_path_buf();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                whole.pop();
            }
            Component::Normal(name) => whole.push(name),
            _ => return None,
        }
    }
    Some(whole)
}

/// 절대 경로↔상대 경로: an absolute path becomes relative to this document's folder the way Hangul
/// 2024 writes it (`.\sub\a.hwp`, 12-15), and a relative one absolute.
pub(crate) fn switched_path(text: &str, folder: Option<&Path>) -> Result<String, &'static str> {
    let Some(folder) = folder else { return Err("현재 문서를 저장한 뒤에 상대 경로를 쓸 수 있습니다.") };
    let path = Path::new(text.trim());
    if !path.is_absolute() {
        return resolved_path(text, Some(folder)).map(|path| path.display().to_string()).ok_or("경로를 바꿀 수 없습니다.");
    }
    let key = |part: Component| part.as_os_str().to_string_lossy().to_lowercase();
    let from: Vec<Component> = folder.components().collect();
    let to: Vec<Component> = path.components().collect();
    let shared = from.iter().zip(&to).take_while(|(left, right)| key(**left) == key(**right)).count();
    if shared == 0 || !matches!(to.first(), Some(Component::Prefix(_))) && shared < 2 {
        return Err("다른 드라이브의 파일은 상대 경로로 바꿀 수 없습니다.");
    }
    let mut parts: Vec<String> = if shared == from.len() { vec![".".to_owned()] } else { vec!["..".to_owned(); from.len() - shared] };
    parts.extend(to[shared..].iter().map(|part| part.as_os_str().to_string_lossy().into_owned()));
    Ok(parts.join("\\"))
}

/// The 연결 대상 of each tab, from what is typed: `tab`, which target is chosen on the first, the
/// 한글 문서 file box, the chosen place and 여는 방법, and the description.
#[derive(Clone, Debug, Default)]
struct Typed {
    tab: usize,
    file: bool,
    new_document: bool,
    address: String,
    file_path: String,
    new_path: String,
    document: String,
    /// The chosen place's 대상 종류 and mark; None for 문서의 처음.
    place: Option<(u32, String)>,
    /// Why the chosen row cannot be linked (a branch, or another file's place without an ID).
    unlinkable: Option<&'static str>,
    open: u32,
    mail: String,
    subject: String,
    description: String,
}

/// What to store for `typed`, or the message that says what is missing.
fn link_for(typed: &Typed) -> Result<LinkParts, &'static str> {
    let description = typed.description.trim().to_owned();
    match typed.tab {
        0 if typed.new_document => {
            let path = typed.new_path.trim();
            if path.is_empty() {
                return Err("찾아보기로 새 문서의 이름과 위치를 정하세요.");
            }
            // Hangul 2024 (12-15) stores the new document as an existing file.
            Ok(LinkParts { target: path.to_owned(), description, kind: 3, ..LinkParts::default() })
        }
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
            if let Some(reason) = typed.unlinkable {
                return Err(reason);
            }
            let file = typed.document.trim();
            let here = file.is_empty() || file == THIS_DOCUMENT;
            let (target_type, mark) = typed.place.clone().unwrap_or((LINK_TO_BOOKMARK, String::new()));
            if file.chars().chain(mark.chars()).any(char::is_control) {
                return Err("파일 이름이나 책갈피 이름에 쓸 수 없는 글자가 있습니다.");
            }
            let mut target = if here { String::new() } else { file.to_owned() };
            if !mark.is_empty() {
                target.push('?');
                target.push_str(&mark);
            }
            // The document being edited is opened where it is; 연결 문서 열기 is for other files.
            let open = if here { 0 } else { typed.open };
            Ok(LinkParts { target, description, kind: 0, target_type, open })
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

fn state(window: HWND) -> Option<&'static State<'static>> {
    unsafe { (GetWindowLongPtrW(window, STATE) as *const State<'static>).as_ref() }
}

fn control(window: HWND, id: u16) -> Option<HWND> {
    unsafe { GetDlgItem(Some(window), i32::from(id)) }.ok()
}

fn text(window: HWND, id: u16) -> String {
    let Some(control) = control(window, id) else { return String::new() };
    let length = unsafe { GetWindowTextLengthW(control) }.max(0) as usize;
    let mut buffer = vec![0_u16; length + 1];
    let read = unsafe { GetWindowTextW(control, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..read])
}

fn set_text(window: HWND, id: u16, value: &str) {
    if let Some(control) = control(window, id) {
        let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(control, PCWSTR(wide.as_ptr())) };
    }
}

fn checked(window: HWND, id: u16) -> bool {
    let state = unsafe { IsDlgButtonChecked(window, i32::from(id)) };
    state == 1
}

fn enable(window: HWND, id: u16, on: bool) {
    if let Some(control) = control(window, id) {
        let _ = unsafe { EnableWindow(control, on) };
    }
}

fn tab_of(id: u16) -> Option<usize> {
    if WEB_TAB.contains(&id) || matches!(id, FILE_BROWSE | NEW_BROWSE) {
        Some(0)
    } else if DOCUMENT_TAB.contains(&id) {
        Some(1)
    } else if MAIL_TAB.contains(&id) {
        Some(2)
    } else {
        None
    }
}

fn show_tab(window: HWND, tab: usize) {
    for id in WEB_TAB.chain(DOCUMENT_TAB).chain(MAIL_TAB).chain([FILE_BROWSE, NEW_BROWSE]) {
        if let Some(control) = control(window, id) {
            let _ = unsafe { ShowWindow(control, if tab_of(id) == Some(tab) { SW_SHOW } else { SW_HIDE }) };
        }
    }
    set_text(window, STATUS, "");
}

fn switch_tab(window: HWND, state: &State, tab: usize) {
    state.tab.set(tab);
    hd::set_active_tab(window, tab);
    show_tab(window, tab);
    follow_inputs(window, state);
    // Hangul puts the chosen place's name in 표시할 문자열 when its tab comes up.
    take_label(window, state);
}

fn send(window: HWND, message: u32, word: usize, parameter: isize) -> isize {
    unsafe { SendMessageW(window, message, Some(WPARAM(word)), Some(LPARAM(parameter))) }.0
}

/// Puts a tree view where the template's list box is, with the dialog's font.
fn make_tree(window: HWND, state: &State) {
    let Some(list) = control(window, PLACES) else { return };
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(list, &mut rect) }.is_err() {
        return;
    }
    let mut corners = [POINT { x: rect.left, y: rect.top }, POINT { x: rect.right, y: rect.bottom }];
    unsafe { MapWindowPoints(None, Some(window), &mut corners) };
    let item_height = send(list, 0x01A1, 0, 0); // LB_GETITEMHEIGHT
    let _ = unsafe { DestroyWindow(list) };
    let classes = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_TREEVIEW_CLASSES };
    let _ = unsafe { InitCommonControlsEx(&classes) };
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT | TVS_SHOWSELALWAYS);
    let Ok(tree) = (unsafe { CreateWindowExW(
        WINDOW_EX_STYLE::default(), WC_TREEVIEWW, PCWSTR::null(), style,
        corners[0].x, corners[0].y, corners[1].x - corners[0].x, corners[1].y - corners[0].y,
        Some(window), Some(HMENU(usize::from(PLACES) as *mut _)), None, None,
    ) }) else { return };
    if let Some(field) = control(window, DISPLAY) {
        send(tree, WM_SETFONT, send(field, WM_GETFONT, 0, 0) as usize, 0);
    }
    if item_height > 0 {
        send(tree, 0x111B, item_height as usize, 0); // TVM_SETITEMHEIGHT
    }
    state.tree.set(tree);
}

/// Shows `tree` in the dialog's tree view, `chosen` (or 문서의 처음) selected.
fn show_tree(state: &State, tree: &Tree, chosen: Option<(u32, &str)>) {
    let view = state.tree.get();
    send(view, TVM_DELETEITEM, 0, TVI_ROOT.0);
    let mut handles: Vec<isize> = Vec::with_capacity(tree.rows.len());
    for (index, (parent, label, _, _)) in tree.rows.iter().enumerate() {
        let mut wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
        let item = TVITEMW { mask: TVIF_TEXT | TVIF_PARAM, pszText: PWSTR(wide.as_mut_ptr()), lParam: LPARAM(index as isize), ..Default::default() };
        let parent = parent.and_then(|parent| handles.get(parent).copied()).map_or(TVI_ROOT, HTREEITEM);
        let insert = TVINSERTSTRUCTW { hParent: parent, hInsertAfter: TVI_LAST, Anonymous: TVINSERTSTRUCTW_0 { item } };
        handles.push(send(view, TVM_INSERTITEMW, 0, (&insert as *const TVINSERTSTRUCTW) as isize));
    }
    *state.rows.borrow_mut() = tree.rows.iter().map(|(_, _, row, _)| row.clone()).collect();
    // Children first, so each branch opens with its rows in place.
    for (index, (_, _, _, open)) in tree.rows.iter().enumerate().rev() {
        if *open {
            send(view, TVM_EXPAND, TVE_EXPAND.0 as usize, handles[index]);
        }
    }
    let row = tree.row_of(chosen);
    // The chosen place's branches open so it shows.
    let mut parent = tree.rows.get(row).and_then(|(parent, ..)| *parent);
    while let Some(index) = parent {
        send(view, TVM_EXPAND, TVE_EXPAND.0 as usize, handles[index]);
        parent = tree.rows[index].0;
    }
    if let Some(handle) = handles.get(row) {
        send(view, TVM_SELECTITEM, TVGN_CARET as usize, *handle);
    }
}

/// Reads the tree for the 파일 이름 box: this document, or another file (relative to this
/// document's folder).
fn load_places(window: HWND, state: &State, chosen: Option<(u32, &str)>) {
    let file = text(window, DOCUMENT_FILE).trim().to_owned();
    *state.loaded.borrow_mut() = file.clone();
    if file.is_empty() || file == THIS_DOCUMENT {
        return show_tree(state, &tree_rows(THIS_DOCUMENT, &state.here, false, chosen), chosen);
    }
    let name = Path::new(&file).file_name().map_or(file.clone(), |name| name.to_string_lossy().into_owned());
    let root = format!("문서[{name}]");
    let read = match resolved_path(&file, state.folder.as_deref()) {
        Some(path) => (state.read)(&path),
        None => Err("현재 문서를 저장하지 않아 상대 경로의 문서를 찾을 수 없습니다.".to_owned()),
    };
    match read {
        Ok(places) => show_tree(state, &tree_rows(&root, &places, true, chosen), chosen),
        Err(message) => {
            show_tree(state, &tree_rows(&root, &LinkPlaces::default(), true, chosen), chosen);
            set_text(window, STATUS, &message);
        }
    }
}

/// The row under the tree's selection.
fn chosen_row(state: &State) -> Option<Row> {
    let view = state.tree.get();
    let item = send(view, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
    if item == 0 {
        return None;
    }
    let mut info = TVITEMW { mask: TVIF_PARAM, hItem: HTREEITEM(item), ..Default::default() };
    if send(view, TVM_GETITEMW, 0, (&mut info as *mut TVITEMW) as isize) == 0 {
        return None;
    }
    state.rows.borrow().get(info.lParam.0 as usize).cloned()
}

/// A place chosen in the tree goes in 표시할 문자열 as Hangul 2024 puts it there, even over the
/// selected text the box opened with (12-15). 하이퍼링크 고치기 keeps the link's own text.
fn take_label(window: HWND, state: &State) {
    if state.tab.get() != 1 {
        return;
    }
    let Some(Row::Place { label, .. }) = chosen_row(state) else { return };
    let shown = text(window, DISPLAY);
    if state.address.is_some() && !shown.trim().is_empty() && shown != *state.shown_label.borrow() {
        return;
    }
    set_text(window, DISPLAY, &label);
    *state.shown_label.borrow_mut() = label;
}

/// Whether 넣기 puts `display` in as new text in front of the selected text, which stays as it
/// was: Hangul 2024 (12-15) did so with the name of the place chosen on the 한글 문서 tab
/// (`placed`) when text was selected. Other text replaces the selection, as Hangul's
/// `InsertHyperlink` does with its own (12-17).
pub(crate) fn goes_ahead_of_selection(tab: usize, selected: &str, display: &str, placed: &str) -> bool {
    tab == 1 && !selected.is_empty() && !placed.is_empty() && display == placed && display != selected
}

fn typed(window: HWND, state: &State) -> Typed {
    let open = (OPEN_HERE..=OPEN_WINDOW).position(|id| checked(window, id)).unwrap_or(0) as u32;
    let (place, unlinkable) = match chosen_row(state) {
        Some(Row::Place { target_type, mark: Some(mark), .. }) => ((!mark.is_empty()).then_some((target_type, mark)), None),
        Some(Row::Place { mark: None, .. }) => (None, Some("이 곳에는 문서에 저장된 식별자가 없어 다른 문서에서 연결할 수 없습니다.")),
        Some(Row::Branch) => (None, Some("연결할 책갈피나 개체를 목록에서 고르세요.")),
        None => (None, None),
    };
    Typed {
        tab: state.tab.get(),
        file: checked(window, FILE),
        new_document: checked(window, NEW_DOCUMENT),
        address: text(window, ADDRESS),
        file_path: text(window, FILE_PATH),
        new_path: text(window, NEW_PATH),
        document: text(window, DOCUMENT_FILE),
        place,
        unlinkable,
        open,
        mail: text(window, MAIL),
        subject: text(window, SUBJECT),
        description: text(window, DESCRIPTION),
    }
}

fn accept(window: HWND, state: &State) {
    // A file name typed but not yet read: read it first, and link to the place chosen there.
    if state.tab.get() == 1 && text(window, DOCUMENT_FILE).trim() != state.loaded.borrow().as_str() {
        load_places(window, state, None);
    }
    let typed = typed(window, state);
    match link_for(&typed) {
        Ok(link) => {
            let new_document = (typed.tab == 0 && typed.new_document)
                .then(|| state.new_document.borrow().clone().or_else(|| resolved_path(&typed.new_path, state.folder.as_deref())))
                .flatten()
                .map(|path| (path, checked(window, EDIT_NOW)));
            let display = text(window, DISPLAY);
            // The place name the 한글 문서 tab put there does not name a link made on another tab.
            let placed = typed.tab != 1 && display == *state.shown_label.borrow();
            let display = if !display.trim().is_empty() && !placed {
                display
            } else if let Some((path, _)) = &new_document {
                path.file_name().map_or_else(|| link.label(), |name| name.to_string_lossy().into_owned())
            } else {
                link.label()
            };
            // A notice names a place as the tree shows it (표 1, 1.첫 개요).
            let label = match (typed.tab, chosen_row(state)) {
                (1, Some(Row::Place { label, mark: Some(mark), .. })) if !mark.is_empty() => {
                    let file = typed.document.trim();
                    let file = if file.is_empty() || file == THIS_DOCUMENT { "현재 문서" } else { file };
                    format!("{file}의 {label}")
                }
                _ => link.label(),
            };
            let ahead = goes_ahead_of_selection(typed.tab, &state.display, &display, &state.shown_label.borrow());
            *state.result.borrow_mut() = Some(HyperlinkChoice { display, address: link.address(), label, new_document, ahead });
            let _ = unsafe { EndDialog(window, INSERT as isize) };
        }
        Err(message) => set_text(window, STATUS, message),
    }
}

/// 넣기 follows whether the chosen target has what it needs; each target's fields follow its
/// radio, and 연결 문서 열기 and 절대 경로↔상대 경로 whether the 한글 문서 is another file, as in
/// Hangul.
fn follow_inputs(window: HWND, state: &State) {
    let filled = |id: u16| control(window, id).is_some_and(|field| unsafe { GetWindowTextLengthW(field) } > 0);
    let (file, new_document) = (checked(window, FILE), checked(window, NEW_DOCUMENT));
    let ready = match state.tab.get() {
        0 if file => filled(FILE_PATH),
        0 if new_document => filled(NEW_PATH),
        0 => filled(ADDRESS),
        1 => true,
        _ => filled(MAIL),
    };
    enable(window, INSERT, ready);
    enable(window, ADDRESS, !file && !new_document);
    for id in [FILE_PATH, FILE_BROWSE, FILE_RELATIVE] {
        enable(window, id, file);
    }
    for id in [NEW_BROWSE, EDIT_NOW, NEW_RELATIVE] {
        enable(window, id, new_document);
    }
    let document = text(window, DOCUMENT_FILE);
    let other = !document.trim().is_empty() && document.trim() != THIS_DOCUMENT;
    for id in (OPEN_HERE..=OPEN_WINDOW).chain([DOCUMENT_RELATIVE]) {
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
            load_places(window, state, Some((link.target_type, mark)));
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

/// 절대 경로↔상대 경로 on the path box `id`.
fn switch_path(window: HWND, state: &State, id: u16) {
    match switched_path(&text(window, id), state.folder.as_deref()) {
        Ok(path) => {
            set_text(window, id, &path);
            if id == DOCUMENT_FILE {
                *state.loaded.borrow_mut() = path;
            }
        }
        Err(message) => set_text(window, STATUS, message),
    }
}

/// The 찾아보기 buttons: a Hangul document for the 한글 문서 tab, any file for 기존 파일, and
/// where 새 문서 만들기 puts its new document.
fn browse(window: HWND, state: &State, id: u16) {
    let chosen = match id {
        DOCUMENT_BROWSE => crate::file_dialog::open_linked_document(window),
        FILE_BROWSE => crate::file_dialog::open_linked_file(window),
        _ => crate::file_dialog::save_linked_new_document(window),
    };
    match chosen {
        Ok(Some(path)) => {
            let shown = path.display().to_string();
            match id {
                DOCUMENT_BROWSE => {
                    set_text(window, DOCUMENT_FILE, &shown);
                    load_places(window, state, None);
                    take_label(window, state);
                }
                FILE_BROWSE => set_text(window, FILE_PATH, &shown),
                _ => {
                    set_text(window, NEW_PATH, &shown);
                    *state.new_document.borrow_mut() = Some(path);
                }
            }
            follow_inputs(window, state);
        }
        Ok(None) => {}
        Err(error) => set_text(window, STATUS, &error.to_string()),
    }
}

unsafe extern "system" fn dialog_proc(window: HWND, message: u32, word: WPARAM, parameter: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(window, STATE, parameter.0) };
        let owner = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(window) }.ok();
        hd::place(window, owner, state(window).map_or(&LAYOUT, layout));
        let _ = unsafe { CheckRadioButton(window, i32::from(WEB), i32::from(NEW_DOCUMENT), i32::from(WEB)) };
        let _ = unsafe { CheckRadioButton(window, i32::from(OPEN_HERE), i32::from(OPEN_WINDOW), i32::from(OPEN_HERE)) };
        // Hangul 2024 opens a new document for editing unless this is cleared (12-15).
        send(control(window, EDIT_NOW).unwrap_or_default(), 0x00F1, 1, 0); // BM_SETCHECK
        send(control(window, NEW_PATH).unwrap_or_default(), 0x00CF, 1, 0); // EM_SETREADONLY
        set_text(window, DOCUMENT_FILE, THIS_DOCUMENT);
        let mut tab = 0;
        if let Some(state) = state(window) {
            make_tree(window, state);
            set_text(window, DISPLAY, &state.display);
            match &state.address {
                Some(link) if link.kind == 0 => tab = show_link(window, state, link),
                Some(link) => {
                    tab = show_link(window, state, link);
                    load_places(window, state, None);
                }
                None => load_places(window, state, None),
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
        if let Some(field) = control(window, first) {
            let _ = unsafe { SetFocus(Some(field)) };
        }
        return 0;
    }
    let Some(state) = state(window) else { return 0 };
    if let Some(result) = hd::handle(window, message, word, parameter) {
        return result;
    }
    const WM_NOTIFY: u32 = 0x004E;
    if message == WM_NOTIFY {
        let header = unsafe { &*(parameter.0 as *const NMHDR) };
        if header.hwndFrom == state.tree.get() && header.code == TVN_SELCHANGEDW {
            take_label(window, state);
            set_text(window, STATUS, "");
        }
        return 0;
    }
    let (id, code) = (word.0 as u16, (word.0 >> 16) as u16);
    // EN_CHANGE in a field 넣기 or 연결 문서 열기 depend on.
    if message == WM_COMMAND && code == 0x0300 && matches!(id, ADDRESS | FILE_PATH | NEW_PATH | MAIL | DOCUMENT_FILE) {
        follow_inputs(window, state);
        return 0;
    }
    // EN_KILLFOCUS: a typed file name is read when the box is left.
    if message == WM_COMMAND && code == 0x0200 && id == DOCUMENT_FILE {
        if text(window, DOCUMENT_FILE).trim() != state.loaded.borrow().as_str() {
            load_places(window, state, None);
        }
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
        WM_COMMAND => match (id, code) {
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
            (id @ (DOCUMENT_BROWSE | FILE_BROWSE | NEW_BROWSE), 0) => {
                browse(window, state, id);
                1
            }
            (FILE_RELATIVE, 0) => {
                switch_path(window, state, FILE_PATH);
                1
            }
            (NEW_RELATIVE, 0) => {
                switch_path(window, state, NEW_PATH);
                1
            }
            (DOCUMENT_RELATIVE, 0) => {
                switch_path(window, state, DOCUMENT_FILE);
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

    /// An object's link keeps the whole command, as Hangul 2024 writes it (12-19).
    #[test]
    fn an_object_link_stores_the_whole_command() {
        assert_eq!(object_link_command("http://example.com/a"), "http\\://example.com/a;1;0;0;");
        assert_eq!(object_link_command("?갈피2;0;0;0;"), "?갈피2;0;0;0;");
        assert_eq!(object_link_command("C\\:\\a\\t.hwp?책1;0;0;2;"), "C\\:\\a\\t.hwp?책1;0;0;2;");
        assert_eq!(object_link_command("mailto\\:b@example.com;2;0;0;"), "mailto\\:b@example.com;2;0;0;");
    }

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
        assert_eq!(find(STATUS).rect[2], 407);
        // 넣기 keeps its own layout.
        assert_eq!(CONTROLS[0].text, "넣기(&D)");
        // Every target can be typed or browsed now, 새 문서 만들기 and both path switches included.
        for id in [
            FILE_PATH, FILE_RELATIVE, FILE_BROWSE, NEW_PATH, NEW_BROWSE, EDIT_NOW, NEW_RELATIVE, DOCUMENT_FILE, DOCUMENT_BROWSE,
            PLACES, DOCUMENT_RELATIVE, OPEN_HERE, MAIL, SUBJECT,
        ] {
            assert!(find(id).enabled, "{id}");
        }
        // Each tab's controls, the browse buttons beside their boxes on the first.
        assert_eq!([tab_of(FILE_BROWSE), tab_of(NEW_BROWSE), tab_of(DOCUMENT_BROWSE), tab_of(MAIL)], [Some(0), Some(0), Some(1), Some(2)]);
        assert_eq!(find(FILE_BROWSE).rect, [297, 231, 24, 23]);
        assert_eq!(find(NEW_BROWSE).rect, [297, 315, 24, 23]);
    }

    #[test]
    fn bare_hosts_get_http_and_other_schemes_are_refused() {
        assert_eq!(normalized_address(" www.example.com ").as_deref(), Some("http://www.example.com"));
        assert_eq!(normalized_address("HTTPS://a.b/c").as_deref(), Some("HTTPS://a.b/c"));
        assert_eq!(normalized_address("ftp://a.b"), None);
        assert_eq!(normalized_address("a b"), None);
        assert_eq!(normalized_address(""), None);
    }

    /// The commands Hangul 2024's dialog stored for what was chosen in it (12-14 and 12-15).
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
        let mark = Typed { tab: 1, document: THIS_DOCUMENT.into(), place: Some((LINK_TO_BOOKMARK, "책1".into())), open: 2, ..Typed::default() };
        assert_eq!(link_for(&mark).unwrap().address(), "?책1;0;0;0;", "this document opens where it is");
        let start = Typed { tab: 1, document: THIS_DOCUMENT.into(), ..Typed::default() };
        assert_eq!(link_for(&start).unwrap().address(), ";0;0;0;");
        // 12-15: an outline paragraph, a table, a picture and an equation by their IDs.
        for (target_type, id, command) in [
            (LINK_TO_OUTLINE, "#199780100", "?#199780100;0;1;0;"), (LINK_TO_TABLE, "#1273521928", "?#1273521928;0;2;0;"),
            (LINK_TO_PICTURE, "#1273521931", "?#1273521931;0;3;0;"), (LINK_TO_EQUATION, "#1273521930", "?#1273521930;0;4;0;"),
        ] {
            let typed = Typed { tab: 1, document: THIS_DOCUMENT.into(), place: Some((target_type, id.into())), ..Typed::default() };
            assert_eq!(link_for(&typed).unwrap().address(), command);
        }
        // Another document: the path's \ goes unmarked, absolute or relative.
        let other = Typed { tab: 1, document: "C:\\Users\\a\\sub\\other.hwp".into(), place: Some((LINK_TO_OUTLINE, "#199782630".into())), open: 2, ..Typed::default() };
        assert_eq!(link_for(&other).unwrap().address(), "C\\:\\Users\\a\\sub\\other.hwp?#199782630;0;1;2;");
        let relative = Typed { tab: 1, document: ".\\sub\\other.hwp".into(), place: Some((LINK_TO_BOOKMARK, "다른책".into())), ..Typed::default() };
        assert_eq!(link_for(&relative).unwrap().address(), ".\\sub\\other.hwp?다른책;0;0;0;");
        let file = Typed { file: true, file_path: "C:\\a\\t.txt".into(), ..Typed::default() };
        assert_eq!(link_for(&file).unwrap().address(), "C\\:\\a\\t.txt;3;0;0;");
        // 새 문서 만들기 is stored as an existing file.
        let made = Typed { new_document: true, new_path: "C:\\Users\\a\\made.hwpx".into(), ..Typed::default() };
        assert_eq!(link_for(&made).unwrap().address(), "C\\:\\Users\\a\\made.hwpx;3;0;0;");
        for refused in [
            Typed { address: "ftp://x".into(), ..Typed::default() },
            Typed { file: true, ..Typed::default() },
            Typed { new_document: true, address: "x".into(), ..Typed::default() },
            Typed { tab: 1, unlinkable: Some("branch"), ..Typed::default() },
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
            ";0;0;0;", "C\\:\\a\\t.hwp?책1;0;0;2;", "C\\:\\a\\t.txt;3;0;0;", "?#199780100;0;1;0;", ".\\sub\\other.hwp?다른책;0;0;0;",
        ] {
            assert_eq!(LinkParts::parse(address).address(), address);
        }
        let web = LinkParts::parse("http\\://www.example.com|설명말;1;0;0;");
        assert_eq!((web.target.as_str(), web.description.as_str(), web.kind), ("http://www.example.com", "설명말", 1));
        assert_eq!(LinkParts::parse("https://example.com/a?b"), LinkParts { target: "https://example.com/a?b".into(), kind: 1, ..LinkParts::default() });
        let mail = LinkParts::parse("mailto\\:a@example.com\\?subject=제목;2;0;0;");
        assert_eq!(mail_parts(&mail.target), ("a@example.com".to_owned(), "제목".to_owned()));
        // Hangul's unmarked path and a marked one read the same.
        for command in ["C\\:\\a\\t.hwp?책1;0;0;2;", "C\\:\\\\a\\\\t.hwp?책1;0;0;2;"] {
            let other = LinkParts::parse(command);
            assert_eq!((other.target.as_str(), other.open), ("C:\\a\\t.hwp?책1", 2), "{command}");
        }
        assert_eq!(LinkParts::parse("C\\:\\a\\t.hwp?책1;0;0;2;").label(), "C:\\a\\t.hwp의 책갈피 책1");
        assert_eq!(LinkParts::parse("?#1273521928;0;2;0;").label(), "현재 문서의 표 #1273521928");
        assert_eq!(LinkParts::parse(";0;0;0;").label(), "현재 문서의 처음");
    }

    fn place(label: &str, level: u8, target: Option<&str>) -> LinkPlace {
        LinkPlace { label: label.into(), level, target: target.map(str::to_owned), position: NOWHERE }
    }

    /// Hangul 2024's tree (12-15): the document, 책갈피 with 문서의 처음 first, outline paragraphs
    /// nested by level, then 표, 그림 and 수식; this document opens 책갈피 only, another file
    /// every branch.
    #[test]
    fn the_tree_follows_hangul_s() {
        let places = LinkPlaces {
            bookmarks: vec![place("책1", 0, Some("책1"))],
            outlines: vec![place("1.첫 개요", 0, Some("#1")), place("가.둘째 개요", 1, Some("#2")), place("2.셋째", 0, None)],
            tables: vec![place("표 1", 0, Some("#7"))],
            pictures: vec![],
            equations: vec![place("수식 1", 0, Some("#9"))],
        };
        let tree = tree_rows(THIS_DOCUMENT, &places, false, None);
        let shown: Vec<(Option<usize>, &str, bool)> = tree.rows.iter().map(|(parent, label, _, open)| (*parent, label.as_str(), *open)).collect();
        assert_eq!(shown, [
            (None, "[현재 문서]", true), (Some(0), "책갈피", true), (Some(1), "문서의 처음", false), (Some(1), "책1", true),
            (Some(0), "개요", false), (Some(4), "1.첫 개요", true), (Some(5), "가.둘째 개요", true), (Some(4), "2.셋째", true),
            (Some(0), "표", false), (Some(8), "표 1", true), (Some(0), "그림", false), (Some(0), "수식", false), (Some(11), "수식 1", true),
        ]);
        assert_eq!(tree.rows[6].2, Row::Place { target_type: LINK_TO_OUTLINE, mark: Some("#2".into()), label: "가.둘째 개요".into() });
        assert_eq!(tree.rows[7].2, Row::Place { target_type: LINK_TO_OUTLINE, mark: None, label: "2.셋째".into() });
        assert_eq!(tree.row_of(None), 2);
        assert_eq!(tree.row_of(Some((LINK_TO_TABLE, "#7"))), 9);
        let other = tree_rows("문서[other.hwp]", &places, true, None);
        assert!(other.rows.iter().all(|(_, _, row, open)| *open || !matches!(row, Row::Branch)));
        // A link to a bookmark this document no longer has keeps it in the list.
        let gone = tree_rows(THIS_DOCUMENT, &places, false, Some((LINK_TO_BOOKMARK, "옛책")));
        assert_eq!(gone.rows[gone.row_of(Some((LINK_TO_BOOKMARK, "옛책")))].1, "옛책");
    }

    /// 절대 경로↔상대 경로 writes what Hangul 2024 wrote (`.\sub\other.hwp`, 12-15) and back.
    #[test]
    fn paths_switch_between_absolute_and_relative() {
        let folder = Path::new("C:\\Docs\\work");
        assert_eq!(switched_path("C:\\Docs\\work\\sub\\other.hwp", Some(folder)).unwrap(), ".\\sub\\other.hwp");
        assert_eq!(switched_path("c:\\docs\\WORK\\other.hwp", Some(folder)).unwrap(), ".\\other.hwp");
        assert_eq!(switched_path("C:\\Docs\\x\\a.hwp", Some(folder)).unwrap(), "..\\x\\a.hwp");
        assert_eq!(switched_path(".\\sub\\other.hwp", Some(folder)).unwrap(), "C:\\Docs\\work\\sub\\other.hwp");
        assert_eq!(switched_path("..\\x\\a.hwp", Some(folder)).unwrap(), "C:\\Docs\\x\\a.hwp");
        assert!(switched_path("D:\\a.hwp", Some(folder)).is_err());
        assert!(switched_path("C:\\a.hwp", None).is_err(), "an unsaved document has no folder");
        assert_eq!(resolved_path(".\\sub\\other.hwp", Some(folder)), Some(PathBuf::from("C:\\Docs\\work\\sub\\other.hwp")));
        assert_eq!(resolved_path("other.hwp", None), None);
        assert_eq!(resolved_path("C:\\a.hwp", None), Some(PathBuf::from("C:\\a.hwp")));
    }
}
