//! 하이퍼링크 이전·다음 (Ctrl+Q,B / Ctrl+Q,R): going back to where a followed link was, and on
//! to where it led.
//!
//! Hangul 2024, measured 12-14 through a private automation instance (HyperlinkJump,
//! HyperlinkBackward and HyperlinkForward):
//! - every followed link to a bookmark, in the same document or another one, adds a visit;
//!   이전 comes back to the start of the link (not to where in the link the click was) and
//!   다음 goes again to where the link led;
//! - there is no limit in sight: 40,000 visits were all walked back;
//! - a link followed after going back takes the place of the next visit and leaves the ones
//!   after it, so 다음 still reaches them;
//! - the places move with the text as it is edited;
//! - the history belongs to the program, not to one document: 이전 brings the visit's document
//!   to the front and opens its file again when it was closed; a closed document without a
//!   file sends the caret to the start of the front document with a notice;
//! - a web link Hangul did not open added nothing.
//!
//! Jueony keeps one history per window and leaves web and mail links out, since the caret
//! stays where it is when the browser opens them.

use super::*;
use std::path::{Path, PathBuf};

use jueony_editor_native::{DocumentId, DocumentSourceLocation, DocumentVersion, Paragraph, StoryPosition, TextChange};

use crate::document_tabs::DocumentTabId;
use crate::launch_arguments::LaunchPlace;

/// What Hangul says when a visit's place is gone.
const PLACE_GONE: &str = "연결된 책갈피나 개체를 찾을 수 없습니다. 문서의 처음으로 이동합니다.";

const DOCUMENT_START: StoryPosition = StoryPosition {
    paragraph: DocumentSourceLocation::Body(Paragraph { section: 0, index: 0 }),
    byte: 0,
};

/// One end of a followed link: its document (and that document's file, once it has one) and
/// the place in it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LinkPlace {
    pub(super) document: DocumentId,
    pub(super) path: Option<PathBuf>,
    pub(super) position: StoryPosition,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct LinkVisit {
    from: LinkPlace,
    to: LinkPlace,
}

/// The visits in the order they were made, and how many of them lie behind the caret.
#[derive(Default)]
pub(super) struct HyperlinkHistory {
    visits: Vec<LinkVisit>,
    index: usize,
    /// For each document: the revision and file the places were last brought up to.
    seen: Vec<(DocumentVersion, Option<PathBuf>)>,
}

impl HyperlinkHistory {
    /// A followed link. After going back it takes the place of the next visit, as in Hangul.
    pub(super) fn record(&mut self, from: LinkPlace, to: LinkPlace) {
        let visit = LinkVisit { from, to };
        match self.visits.get_mut(self.index) {
            Some(slot) => *slot = visit,
            None => self.visits.push(visit),
        }
        self.index += 1;
    }

    /// Whether 이전 (`back`) or 다음 has somewhere to go.
    pub(super) fn has(&self, back: bool) -> bool {
        if back { self.index > 0 } else { self.index < self.visits.len() }
    }

    /// Moves one visit back or on; returns that visit's number and the index to restore when
    /// the move cannot be made after all.
    pub(super) fn step(&mut self, back: bool) -> Option<(usize, usize)> {
        let before = self.index;
        let visit = if back { self.index.checked_sub(1)? } else { (self.index < self.visits.len()).then_some(self.index)? };
        self.index = if back { visit } else { visit + 1 };
        Some((visit, before))
    }

    pub(super) fn restore_index(&mut self, index: usize) {
        self.index = index.min(self.visits.len());
    }

    /// Where 이전 (`back`, the link's start) or 다음 (where it led) goes for visit `visit`.
    pub(super) fn place(&self, visit: usize, back: bool) -> Option<&LinkPlace> {
        self.visits.get(visit).map(|visit| if back { &visit.from } else { &visit.to })
    }

    /// Brings the places in `version.document` up to its current text and file. `changes_since`
    /// gives the text changes the document had after a revision.
    pub(super) fn observe(
        &mut self, version: DocumentVersion, path: Option<&Path>, changes_since: impl FnOnce(DocumentVersion) -> Vec<TextChange>,
    ) {
        let index = match self.seen.iter().position(|(seen, _)| seen.document == version.document) {
            Some(index) => index,
            None => {
                self.seen.push((version, path.map(Path::to_path_buf)));
                return;
            }
        };
        let (seen, known) = &mut self.seen[index];
        let moved = *seen != version;
        let renamed = known.as_deref() != path;
        if !moved && !renamed {
            return;
        }
        let changes = if moved { changes_since(std::mem::replace(seen, version)) } else { Vec::new() };
        if renamed {
            *known = path.map(Path::to_path_buf);
        }
        for place in self.visits.iter_mut().flat_map(|visit| [&mut visit.from, &mut visit.to]) {
            if place.document == version.document {
                place.position = changes.iter().fold(place.position, |position, change| change.map(position));
                if let Some(path) = path {
                    place.path = Some(path.to_path_buf());
                }
            }
        }
    }

    /// The document `old` (or whatever held `path`) is open again as `version`: its places go
    /// there.
    pub(super) fn reopened(&mut self, old: Option<DocumentId>, path: Option<&Path>, version: DocumentVersion) {
        for place in self.visits.iter_mut().flat_map(|visit| [&mut visit.from, &mut visit.to]) {
            let same_file = path.zip(place.path.as_deref()).is_some_and(|(path, held)| same_file(path, held));
            if Some(place.document) == old || same_file {
                place.document = version.document;
            }
        }
        if !self.seen.iter().any(|(seen, _)| seen.document == version.document) {
            self.seen.push((version, path.map(Path::to_path_buf)));
        }
    }
}

/// Whether two paths name the same file, as Windows compares them.
fn same_file(left: &Path, right: &Path) -> bool {
    let key = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
    left == right || key(left) == key(right)
}

/// The arguments another Jueony window gets for 새 창으로: the place (when there is one) and then
/// the document, as `launch_arguments` reads them.
pub(super) fn window_arguments(path: &Path, place: Option<&LaunchPlace>) -> Vec<std::ffi::OsString> {
    place.map(LaunchPlace::option).into_iter().chain([path.as_os_str().to_owned()]).collect()
}

/// 연결 문서 열기's 새 창으로: another Jueony window on the document at `path`, its caret on
/// `place`.
#[cfg(not(test))]
fn launch_window_on(path: &Path, place: Option<&LaunchPlace>) -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?).args(window_arguments(path, place)).spawn().map(drop)
}

#[cfg(test)]
thread_local! {
    /// The arguments tests asked another window for; a test run never starts another process.
    pub(super) static WINDOWS_ON: std::cell::RefCell<Vec<Vec<std::ffi::OsString>>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn launch_window_on(path: &Path, place: Option<&LaunchPlace>) -> std::io::Result<()> {
    WINDOWS_ON.with_borrow_mut(|asked| asked.push(window_arguments(path, place)));
    Ok(())
}

/// The `dwData` of the WM_COPYDATA a Jueony window sends the others for 새 창으로: "does one of
/// your tabs hold this document? Then show it there".
const SHOW_LINKED: usize = 0x4A4C_4E4B;

/// What another window answered a [`SHOW_LINKED`] request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum OtherWindow {
    /// It holds the document and shows it, its caret on the target.
    Shown,
    /// It holds the document but cannot change tabs now (a dialog is open).
    Busy,
    /// No other window holds it.
    Missing,
}

/// A request's answers on the wire: 1 shown, 2 busy, 0 not held.
const SHOWN: isize = 1;
const BUSY: isize = 2;

/// The request for another window: the document and the place, as [`window_arguments`] gives
/// them, each followed by a NUL.
pub(super) fn link_request(path: &Path, place: Option<&LaunchPlace>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    window_arguments(path, place).iter().flat_map(|argument| argument.encode_wide().chain([0])).collect()
}

/// The document and place a request asks for; none when it is no request for a document file.
pub(super) fn read_link_request(units: &[u16]) -> Option<(PathBuf, Option<LaunchPlace>)> {
    use std::os::windows::ffi::OsStringExt;
    let units = units.strip_suffix(&[0])?;
    let arguments = units.split(|unit| *unit == 0).map(std::ffi::OsString::from_wide);
    match crate::launch_arguments::parse_launch_arguments(arguments).ok()? {
        crate::launch_arguments::LaunchArguments::Open(path) => Some((path, None)),
        crate::launch_arguments::LaunchArguments::OpenAt(path, place) => Some((path, Some(place))),
        _ => None,
    }
}

/// Hangul 2024 (12-19) opened 새 창으로 in a new window of the same program and, once that window
/// was open, the same link brought it up instead of opening another. Jueony's windows are
/// processes of their own, so this one asks every other Jueony window whether it holds the
/// document.
#[cfg(not(test))]
fn show_in_other_window(own: HWND, path: &Path, place: Option<&LaunchPlace>) -> OtherWindow {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, EnumWindows, GetClassNameW, GetWindowThreadProcessId, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
    };
    unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> windows::core::BOOL {
        let mut class = [0u16; 64];
        let length = unsafe { GetClassNameW(window, &mut class) }.max(0) as usize;
        let ours: Vec<u16> = unsafe { super::WINDOW_CLASS.as_wide() }.to_vec();
        if class[..length] == ours[..] {
            unsafe { (*(found.0 as *mut Vec<HWND>)).push(window) };
        }
        true.into()
    }
    let mut windows: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut windows as *mut Vec<HWND> as isize)) };
    let request = link_request(path, place);
    let data = COPYDATASTRUCT { dwData: SHOW_LINKED, cbData: (request.len() * 2) as u32, lpData: request.as_ptr() as *mut _ };
    let mut busy = false;
    for window in windows.into_iter().filter(|window| *window != own) {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process as *mut u32)) };
        // The window that shows the document may come to the front.
        let _ = unsafe { AllowSetForegroundWindow(process) };
        let mut answer = 0usize;
        let sent = unsafe {
            SendMessageTimeoutW(window, WM_COPYDATA, WPARAM(own.0 as usize), LPARAM(&data as *const COPYDATASTRUCT as isize),
                SMTO_ABORTIFHUNG, 3000, Some(&mut answer as *mut usize))
        };
        if sent.0 == 0 {
            continue;
        }
        match answer as isize {
            SHOWN => return OtherWindow::Shown,
            BUSY => busy = true,
            _ => {}
        }
    }
    if busy { OtherWindow::Busy } else { OtherWindow::Missing }
}

#[cfg(test)]
fn show_in_other_window(_own: HWND, _path: &Path, _place: Option<&LaunchPlace>) -> OtherWindow {
    OtherWindow::Missing
}

thread_local! {
    /// A request another window made, waiting for [`show_linked_message`] to be shown.
    static PENDING_SHOW: std::cell::RefCell<Option<(PathBuf, Option<LaunchPlace>)>> = const { std::cell::RefCell::new(None) };
}

/// The message a window posts itself to show a document another window asked for, once the
/// asking window has its answer.
pub(super) fn show_linked_message() -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW;
    static MESSAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(windows::core::w!("JueonyShowLinkedDocument")) })
}

/// Whether a WM_COPYDATA's `lparam` is another window's request for 새 창으로.
pub(super) fn is_link_request(lparam: windows::Win32::Foundation::LPARAM) -> bool {
    let data = lparam.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT;
    !data.is_null() && unsafe { (*data).dwData } == SHOW_LINKED
}

/// How 연결 문서 열기 brings up a linked document that is not the front one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Opening {
    /// A tab of this window already holds it: that tab comes to the front.
    Tab,
    /// 현재 탭으로 (0): it takes the place of the front document, which is saved first if the
    /// user wants.
    CurrentTab,
    /// 새 탭으로 (1): a tab of its own beside the front document.
    NewTab,
    /// 새 창으로 (2): another Jueony window, its caret on the target.
    NewWindow,
}

/// How the document a link or 상호 참조 leads to comes up, for its 여는 방법 `open` (the link
/// command's fourth part or the reference's fifth) when `in_tab` says whether a tab of this
/// window holds it.
pub(super) fn opening(open: u8, in_tab: bool) -> Opening {
    match (in_tab, open) {
        (true, _) => Opening::Tab,
        (false, 0) => Opening::CurrentTab,
        (false, 2) => Opening::NewWindow,
        (false, _) => Opening::NewTab,
    }
}

/// Whether the other Jueony windows are asked for the document before it comes up `how`: for
/// all three 여는 방법 when no tab of this window holds it. Hangul runs its windows in one
/// program, which opens a document once, so a document open in another window is shown there
/// for 새 탭으로 and 현재 탭으로 as well as 새 창으로 (12-19; how Hangul brings it up for the first
/// two was not measured, its automation instance does not open linked documents).
pub(super) fn asks_other_windows(how: Opening) -> bool {
    how != Opening::Tab
}

/// How bringing up a linked file went.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Linked {
    /// It is the front document now.
    Front,
    /// Another window opens it.
    Elsewhere,
    /// It did not come up (the reason was told).
    Failed,
}

/// Where a link's address leads, as Hangul stores it: `?name` is a bookmark in the same
/// document, `file.hwp?name` a bookmark in another document (the file alone: its start).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum LinkTarget {
    /// A web or mail address, opened by the browser or mail program.
    Web,
    Bookmark(String),
    /// The start of the same document.
    Start,
    Document { path: PathBuf, bookmark: Option<String> },
    /// Anything else (another kind of file): not followed.
    Other,
}

/// What `uri` points at. A relative file is taken from `folder`, the linking document's.
pub(super) fn link_target(uri: &str, folder: Option<&Path>) -> LinkTarget {
    let lower = uri.to_ascii_lowercase();
    if ["http://", "https://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme)) {
        return LinkTarget::Web;
    }
    // 하이퍼링크's 문서의 처음 in the same document stores an empty target (Hangul 2024, 12-14).
    if uri.trim().is_empty() {
        return LinkTarget::Start;
    }
    let (file, name) = uri.split_once('?').unwrap_or((uri, ""));
    let name = name.trim();
    let bookmark = (!name.is_empty()).then(|| name.to_owned());
    let file = file.trim();
    if file.is_empty() {
        return bookmark.map_or(LinkTarget::Other, LinkTarget::Bookmark);
    }
    let path = Path::new(file);
    let hangul = path.extension().and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("hwp") || extension.eq_ignore_ascii_case("hwpx"));
    if !hangul {
        return LinkTarget::Other;
    }
    // Hangul 2024 writes a relative path as `.\sub\a.hwp` (12-15).
    let path = match folder {
        Some(folder) if path.is_relative() => crate::hyperlink_dialog::resolved_path(file, Some(folder)).unwrap_or_else(|| folder.join(path)),
        _ => path.to_path_buf(),
    };
    LinkTarget::Document { path, bookmark }
}

/// What Jueony says for a link it does not follow. Hangul 2024 (12-15) does not open a link to
/// another kind of file (기존 파일) by itself either: 하이퍼링크 이동 (`HyperlinkJump`) says running
/// an unchecked outside object or link is blocked for security, with 한 번 허용, 설정 변경 and
/// 취소. Jueony asks or opens as 문서 보안 설정 says (`open_linked_outside_file`); this is for links
/// to programs and to nothing it can open.
pub(super) fn unfollowed_link_notice(uri: &str) -> String {
    let file = uri.split_once('?').map_or(uri, |(file, _)| file).trim();
    if file.is_empty() {
        format!("{uri} 링크를 열 수 없습니다.")
    } else {
        format!("보안을 위해 다른 종류의 파일 링크는 실행하지 않습니다: {file}")
    }
}

/// 현재 탭으로's save question for the changed front document. Hangul 2024 (12-19) names its file
/// (`main0.hwpx를 저장할까요?`); a document without a file is a 빈 문서.
pub(super) fn link_save_question(file: Option<&Path>) -> String {
    let name = file.and_then(Path::file_name).map_or_else(|| "빈 문서".to_owned(), |name| name.to_string_lossy().into_owned());
    format!("{name}를 저장할까요?")
}

thread_local! {
    static LINK_HISTORY: std::cell::RefCell<HyperlinkHistory> = std::cell::RefCell::new(HyperlinkHistory::default());
}

/// Whether 하이퍼링크 이전 (`back`) or 다음 has a visit to go to, for greying the menu and buttons.
pub(super) fn hyperlink_history_has(back: bool) -> bool {
    LINK_HISTORY.with_borrow(|history| history.has(back))
}

/// Keeps the visits in the front document up to date; the message loop calls it with the
/// caret history.
pub(super) fn note_link_document(preview: &Preview) {
    LINK_HISTORY.with_borrow_mut(|history| {
        history.observe(preview.document_version(), preview.file_path(), |since| preview.text_changes_since(since));
    });
}

/// How bringing a visit's document to the front went.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Front {
    Ready,
    /// The document was closed and has no file to open again.
    Closed,
    /// Tabs cannot change now (a dialog, an AI request) or the file did not open.
    Blocked,
}

impl WindowState {
    fn note_front_link_document(&self) {
        if let Ok(preview) = self.preview.try_borrow() {
            note_link_document(&preview);
        }
    }

    /// A click on a link at page point (`x`, `y`): web and mail addresses open outside; a
    /// bookmark here or in another HWP document is gone to and the visit kept for 하이퍼링크
    /// 이전·다음. A 상호 참조 made with 하이퍼링크로 연결 goes to its target the same way. False
    /// when no link is there.
    pub(super) fn follow_hyperlink(&self, hwnd: HWND, x: f64, y: f64) -> bool {
        self.note_front_link_document();
        let visited = self.preview.try_borrow_mut().ok().and_then(|mut preview| {
            let document = preview.document_version().document;
            let path = preview.file_path().map(Path::to_path_buf);
            preview.visit_hyperlink_from_at(x, y).map(|(uri, position)| (uri, LinkPlace { document, path, position }))
        });
        let Some((uri, from)) = visited else { return self.follow_cross_reference(hwnd, x, y) };
        self.follow_text_link(hwnd, uri, from);
        true
    }

    /// Enter with the caret inside a link's text follows the link, as Hangul 2024 does (12-19);
    /// false when the caret is not inside one, and Enter splits the paragraph.
    pub(super) fn follow_link_at_caret(&self, hwnd: HWND) -> bool {
        self.note_front_link_document();
        let visited = self.preview.try_borrow_mut().ok().and_then(|mut preview| {
            let document = preview.document_version().document;
            let path = preview.file_path().map(Path::to_path_buf);
            preview.visit_hyperlink_at_caret().map(|(uri, position)| (uri, LinkPlace { document, path, position }))
        });
        let Some((uri, from)) = visited else { return false };
        self.follow_text_link(hwnd, uri, from);
        true
    }

    /// Ctrl+클릭 on a picture or drawing object that carries a link follows it, as Hangul 2024
    /// does (12-19, and its help); false when no such object is at page point (`x`, `y`).
    pub(super) fn follow_object_link(&self, hwnd: HWND, x: f64, y: f64) -> bool {
        self.note_front_link_document();
        let found = self.preview.try_borrow().ok().and_then(|preview| {
            let link = preview.object_link_at(x, y)?;
            let from = LinkPlace { document: preview.document_version().document, path: preview.file_path().map(Path::to_path_buf), position: link.from };
            Some((link, from))
        });
        let Some((link, from)) = found else { return false };
        self.follow_address(hwnd, link.uri, from, link.target_type, link.open);
        invalidate(hwnd);
        true
    }

    /// Follows the link on text that starts at `from`.
    fn follow_text_link(&self, hwnd: HWND, uri: String, from: LinkPlace) {
        let (target_type, open) = {
            let preview = self.preview.borrow();
            (preview.link_target_type_at(from.position), preview.link_open_at(from.position))
        };
        self.follow_address(hwnd, uri, from, target_type, open);
        invalidate(hwnd);
    }

    /// Goes where a link's address `uri` leads, with its 대상 종류 and 여는 방법.
    fn follow_address(&self, hwnd: HWND, uri: String, from: LinkPlace, target_type: u32, open: u8) {
        let folder = from.path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        match link_target(&uri, folder.as_deref()) {
            LinkTarget::Web => {
                if !self.security_allows(hwnd, crate::security_level::Act::WebLink, &uri) {
                    return;
                }
                let opened = super::window_google_account::launch_default_browser(hwnd, &uri);
                self.set_notice(hwnd, if opened { format!("{uri} 링크를 열었습니다.") } else { format!("{uri} 링크를 열 수 없습니다.") });
            }
            LinkTarget::Bookmark(name) => self.follow_into(hwnd, from, Some(name), target_type),
            LinkTarget::Start => self.follow_into(hwnd, from, None, target_type),
            LinkTarget::Document { path, bookmark } => {
                let place = bookmark.clone().map(|mark| LaunchPlace::Link { target_type, mark });
                match self.bring_linked_file(hwnd, &path, open, place) {
                    Linked::Front => self.follow_into(hwnd, from, bookmark, target_type),
                    Linked::Elsewhere | Linked::Failed => {}
                }
            }
            LinkTarget::Other => self.open_linked_outside_file(hwnd, &uri, folder.as_deref()),
        }
    }

    /// A click on a 하이퍼링크로 연결 상호 참조: the caret goes to its target, kept for 하이퍼링크
    /// 이전·다음 like a link's visit. False when no such reference is there.
    fn follow_cross_reference(&self, hwnd: HWND, x: f64, y: f64) -> bool {
        let found = self.preview.try_borrow().ok().and_then(|preview| {
            let document = preview.document_version().document;
            let path = preview.file_path().map(Path::to_path_buf);
            preview.linked_cross_reference_from_at(x, y).map(|(position, to)| (LinkPlace { document, path, position }, to))
        });
        let Some((from, to)) = found else { return false };
        let position = match to {
            crate::preview::ReferenceLead::Here(position) => position,
            crate::preview::ReferenceLead::Gone => {
                self.set_notice(hwnd, "참조 대상을 찾을 수 없습니다.");
                return true;
            }
            // A target in another document: that document comes up as 연결 문서 열기 says (its
            // tab when one holds it; else in this tab, a new tab or another window) and the
            // caret goes to the target.
            crate::preview::ReferenceLead::OtherDocument { path, at, open } => {
                let place = at.and_then(|at| match at.paragraph {
                    DocumentSourceLocation::Body(paragraph) => Some(LaunchPlace::Body { section: paragraph.section, index: paragraph.index, byte: at.byte }),
                    _ => None,
                });
                if self.bring_linked_file(hwnd, &path, open, place) == Linked::Front {
                    self.follow_into_place(hwnd, from, at);
                }
                invalidate(hwnd);
                return true;
            }
        };
        if !self.move_to_link_place(hwnd, position) {
            self.set_notice(hwnd, "참조 대상으로 캐럿을 옮길 수 없습니다.");
            return true;
        }
        self.note_front_link_document();
        let to = LinkPlace { document: from.document, path: from.path.clone(), position };
        LINK_HISTORY.with_borrow_mut(|history| history.record(from, to));
        self.refresh_chrome();
        invalidate(hwnd);
        true
    }

    /// Goes to `bookmark` (or the start) in the front document and keeps the visit from `from`.
    /// With 대상 종류 1 to 4 (`target_type`) the bookmark is `#` and the ID of an outline paragraph,
    /// table, picture or equation; Hangul 2024 (12-15) went to the start of the paragraph, or just
    /// before the object.
    fn follow_into(&self, hwnd: HWND, from: LinkPlace, bookmark: Option<String>, target_type: u32) {
        let target = bookmark.as_deref().and_then(|name| {
            let preview = self.preview.borrow();
            if target_type == 0 { preview.body_bookmark_story_position(name) } else { preview.link_place_story_position(target_type, name) }
        });
        let position = target.unwrap_or(DOCUMENT_START);
        if !self.move_to_link_place(hwnd, position) {
            return self.set_notice(hwnd, "연결된 위치로 캐럿을 옮길 수 없습니다.");
        }
        if bookmark.is_some() && target.is_none() {
            self.set_notice(hwnd, PLACE_GONE);
        }
        self.note_front_link_document();
        let to = {
            let preview = self.preview.borrow();
            LinkPlace { document: preview.document_version().document, path: preview.file_path().map(Path::to_path_buf), position }
        };
        LINK_HISTORY.with_borrow_mut(|history| history.record(from, to));
        self.refresh_chrome();
    }

    /// Brings up the linked document at `path` as 연결 문서 열기 `open` says: the front document
    /// when it is that file, else a tab holding it, else 현재 탭으로 (0) in place of the front
    /// document, 새 탭으로 (1) in a new tab, 새 창으로 (2) in another Jueony window whose caret goes
    /// to `place`. A document no tab of this window holds is first looked for in the other
    /// Jueony windows, whatever `open` says ([`asks_other_windows`]).
    fn bring_linked_file(&self, hwnd: HWND, path: &Path, open: u8, place: Option<LaunchPlace>) -> Linked {
        if self.preview.borrow().file_path().is_some_and(|held| same_file(held, path)) {
            return Linked::Front;
        }
        if !path.is_file() {
            self.set_notice(hwnd, format!("연결된 문서 {}을(를) 찾을 수 없습니다.", path.display()));
            return Linked::Failed;
        }
        let ready = |front| if front == Front::Ready { Linked::Front } else { Linked::Failed };
        let how = opening(open, self.link_tab(None, Some(path)).is_some());
        // A window that already holds the document shows it, as Hangul's own window did.
        if asks_other_windows(how) {
            match show_in_other_window(hwnd, path, place.as_ref()) {
                OtherWindow::Shown => {
                    self.set_notice(hwnd, "연결된 문서가 열린 창으로 갑니다.");
                    return Linked::Elsewhere;
                }
                OtherWindow::Busy => {
                    self.set_notice(hwnd, "연결된 문서가 열린 창이 지금은 문서를 보일 수 없습니다. 그 창의 대화 상자를 닫고 다시 누르세요.");
                    return Linked::Failed;
                }
                OtherWindow::Missing => {}
            }
        }
        match how {
            Opening::Tab | Opening::NewTab => ready(self.front_link_document(hwnd, None, Some(path))),
            Opening::CurrentTab => ready(self.replace_with_linked_file(hwnd, path)),
            Opening::NewWindow => match launch_window_on(path, place.as_ref()) {
                Ok(()) => {
                    self.set_notice(hwnd, "연결된 문서를 새 창에서 엽니다.");
                    Linked::Elsewhere
                }
                Err(_) => {
                    self.set_notice(hwnd, "새 창을 열 수 없습니다.");
                    Linked::Failed
                }
            },
        }
    }

    /// Another window's 새 창으로 request (WM_COPYDATA): when this window holds the document,
    /// it shows it (once the asking window has its answer) and answers 1; 2 when it holds the
    /// document but a dialog is open; 0 otherwise.
    pub(super) fn linked_document_request(&self, hwnd: HWND, lparam: windows::Win32::Foundation::LPARAM) -> isize {
        use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
        use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
        let data = unsafe { &*(lparam.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT) };
        if data.lpData.is_null() || data.cbData % 2 != 0 || data.cbData > 0x10000 {
            return 0;
        }
        let units = unsafe { std::slice::from_raw_parts(data.lpData as *const u16, data.cbData as usize / 2) };
        let Some((path, place)) = read_link_request(units) else { return 0 };
        let front = self.preview.try_borrow().ok().is_some_and(|preview| preview.file_path().is_some_and(|held| same_file(held, &path)));
        if !front && self.link_tab(None, Some(&path)).is_none() {
            return 0;
        }
        let message = show_linked_message();
        if self.file_prompt.get() || !unsafe { IsWindowEnabled(hwnd) }.as_bool() || message == 0 {
            return BUSY;
        }
        PENDING_SHOW.with_borrow_mut(|pending| *pending = Some((path, place)));
        if unsafe { PostMessageW(Some(hwnd), message, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0)) }.is_err() {
            PENDING_SHOW.with_borrow_mut(|pending| *pending = None);
            return BUSY;
        }
        SHOWN
    }

    /// Shows the document another window asked for: its tab comes to the front, the caret goes
    /// to the place, and this window comes up.
    pub(super) fn show_linked_request(&self, hwnd: HWND) {
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};
        let Some((path, place)) = PENDING_SHOW.with_borrow_mut(Option::take) else { return };
        let front = self.preview.borrow().file_path().is_some_and(|held| same_file(held, &path));
        if !front {
            let Some((tab, _)) = self.link_tab(None, Some(&path)) else { return };
            self.request_tab(hwnd, tab);
            if self.active_document_tab() != Some(tab) {
                return;
            }
        }
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        match place {
            Some(place) => self.go_to_launch_place(hwnd, &place),
            None => {
                self.refresh_chrome();
                invalidate(hwnd);
            }
        }
    }

    /// 현재 탭으로: the file at `path` takes the front document's place in its tab, after asking
    /// to save the front document's changes (Cancel keeps it). Hangul 2024 (12-19) asks only when
    /// the document was changed, in a box named 하이퍼링크 (저장·저장 안 함·취소, 저장 first).
    fn replace_with_linked_file(&self, hwnd: HWND, path: &Path) -> Front {
        let question = link_save_question(self.preview.borrow().file_path());
        let ask = |hwnd: HWND| super::window_link_save_box::ask(hwnd, &question);
        if self.file_prompt.get() || self.tab_change_blocked(hwnd) || !self.confirm_document_change_with(hwnd, ask) {
            return Front::Blocked;
        }
        let before = self.preview.borrow().document_version().document;
        self.open_document_path(hwnd, path.to_path_buf());
        let version = self.preview.borrow().document_version();
        if version.document == before {
            return Front::Blocked;
        }
        LINK_HISTORY.with_borrow_mut(|history| history.reopened(None, Some(path), version));
        Front::Ready
    }

    /// 새 창으로's other window: the caret goes to `place` in the document it opened, or to the
    /// start with Hangul's notice when the place is not there.
    pub(super) fn go_to_launch_place(&self, hwnd: HWND, place: &LaunchPlace) {
        let position = match place {
            LaunchPlace::Body { section, index, byte } => Some(StoryPosition {
                paragraph: DocumentSourceLocation::Body(Paragraph { section: *section, index: *index }), byte: *byte,
            }),
            LaunchPlace::Link { target_type, mark } => {
                let preview = self.preview.borrow();
                if *target_type == 0 { preview.body_bookmark_story_position(mark) } else { preview.link_place_story_position(*target_type, mark) }
            }
        };
        if !position.is_some_and(|position| self.move_to_link_place(hwnd, position)) {
            self.move_to_link_place(hwnd, DOCUMENT_START);
            self.set_notice(hwnd, PLACE_GONE);
        }
        self.refresh_chrome();
        invalidate(hwnd);
    }

    /// A click on a 하이퍼링크로 연결 상호 참조 to a target in another document, once that document
    /// is the front one: the caret goes to `at` (where the target stands in its file), or to the
    /// start with Hangul's notice when it is not there.
    fn follow_into_place(&self, hwnd: HWND, from: LinkPlace, at: Option<StoryPosition>) {
        let position = at.unwrap_or(DOCUMENT_START);
        if !self.move_to_link_place(hwnd, position) {
            return self.set_notice(hwnd, "참조 대상으로 캐럿을 옮길 수 없습니다.");
        }
        if at.is_none() {
            self.set_notice(hwnd, PLACE_GONE);
        }
        self.note_front_link_document();
        let to = {
            let preview = self.preview.borrow();
            LinkPlace { document: preview.document_version().document, path: preview.file_path().map(Path::to_path_buf), position }
        };
        LINK_HISTORY.with_borrow_mut(|history| history.record(from, to));
        self.refresh_chrome();
    }

    /// What 하이퍼링크 shows on its 한글 문서 tab: the front document's places and its folder (for
    /// relative paths).
    pub(super) fn hyperlink_places(&self) -> (jueony_editor_native::bookmark_editing::LinkPlaces, Option<PathBuf>) {
        let preview = self.preview.borrow();
        (preview.link_places(), preview.file_path().and_then(Path::parent).map(Path::to_path_buf))
    }

    /// Another Hangul file's places for 하이퍼링크's tree, read without opening the file.
    pub(super) fn read_link_places(&self, path: &Path) -> std::result::Result<jueony_editor_native::bookmark_editing::LinkPlaces, String> {
        self.preview.try_borrow().map_err(|_| "지금은 다른 문서를 읽을 수 없습니다.".to_owned())?.link_places_in_file(path)
    }

    /// 하이퍼링크's 새 문서 만들기: an empty document with 새 문서 기본값 at `path` (HWP for .hwp,
    /// otherwise HWPX), never over an existing file.
    pub(super) fn make_linked_document(&self, path: &Path) -> std::result::Result<(), String> {
        use std::io::Write;
        let format = if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("hwp")) {
            jueony_editor_native::DocumentFormat::Hwp
        } else {
            jueony_editor_native::DocumentFormat::Hwpx
        };
        let failed = || format!("새 문서 {}을(를) 만들 수 없습니다.", path.display());
        let defaults = self.new_document_defaults().map_err(|_| "새 문서 기본값을 읽을 수 없습니다.".to_owned())?;
        let bytes = Preview::new_with_defaults(defaults).and_then(|blank| blank.document_bytes(format)).map_err(|_| failed())?;
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|_| failed())?;
        file.write_all(&bytes).map_err(|_| failed())
    }

    /// 문서를 지금 편집: the new document opens in a tab of its own, as Hangul 2024 opened it (12-15).
    pub(super) fn edit_linked_document(&self, hwnd: HWND, path: &Path) {
        if self.tabs.borrow().is_none() || self.tab_change_blocked(hwnd) {
            return self.set_notice(hwnd, format!("새 문서 {}을(를) 만들었습니다. 문서 탭을 쓸 수 없어 열지 못했습니다.", path.display()));
        }
        if self.create_document_tab(hwnd, Some(path.to_path_buf())) {
            self.record_recent_document(hwnd);
        }
    }

    /// 하이퍼링크 이전 (`back`, Ctrl+Q,B) and 다음 (Ctrl+Q,R).
    pub(super) fn jump_hyperlink_history(&self, hwnd: HWND, back: bool) {
        if self.file_prompt.get() || self.tsf_is_composing() || !self.drain_tsf(hwnd, false) {
            return;
        }
        self.note_front_link_document();
        let Some((visit, before)) = LINK_HISTORY.with_borrow_mut(|history| history.step(back)) else {
            return self.set_notice(hwnd, if back { "되돌아갈 하이퍼링크 위치가 없습니다." } else { "다음 하이퍼링크 위치가 없습니다." });
        };
        let Some(place) = LINK_HISTORY.with_borrow(|history| history.place(visit, back).cloned()) else { return };
        match self.front_link_document(hwnd, Some(place.document), place.path.as_deref()) {
            Front::Blocked => return LINK_HISTORY.with_borrow_mut(|history| history.restore_index(before)),
            Front::Closed => {
                self.move_to_link_place(hwnd, DOCUMENT_START);
                self.set_notice(hwnd, PLACE_GONE);
            }
            Front::Ready => {
                // The front document's edits move the place first.
                self.note_front_link_document();
                let position = LINK_HISTORY.with_borrow(|history| history.place(visit, back).map(|place| place.position));
                if !position.is_some_and(|position| self.move_to_link_place(hwnd, position)) {
                    self.move_to_link_place(hwnd, DOCUMENT_START);
                    self.set_notice(hwnd, PLACE_GONE);
                }
            }
        }
        self.refresh_chrome();
        invalidate(hwnd);
    }

    /// Puts the caret on `position` in the front document and shows it; false when that place
    /// is no longer there.
    fn move_to_link_place(&self, hwnd: HWND, position: StoryPosition) -> bool {
        let destination = {
            let Ok(mut preview) = self.preview.try_borrow_mut() else { return false };
            let destination = preview.move_caret_to_story(position);
            if destination.is_some() {
                self.sync_active_tsf(&mut preview);
            }
            destination
        };
        let Some(destination) = destination else { return false };
        self.cancel_text_drag(hwnd);
        self.reveal_search_match(hwnd, destination.page_index, [destination; 2]);
        true
    }

    /// Brings `document` to the front: its own tab, a tab holding its file, or its file opened
    /// in a new tab.
    fn front_link_document(&self, hwnd: HWND, document: Option<DocumentId>, path: Option<&Path>) -> Front {
        if Some(self.preview.borrow().document_version().document) == document {
            return Front::Ready;
        }
        if let Some((tab, own)) = self.link_tab(document, path) {
            self.request_tab(hwnd, tab);
            if self.active_document_tab() != Some(tab) {
                return Front::Blocked;
            }
            if !own {
                let version = self.preview.borrow().document_version();
                LINK_HISTORY.with_borrow_mut(|history| history.reopened(document, path, version));
            }
            return Front::Ready;
        }
        let Some(path) = path.filter(|path| path.is_file()) else { return Front::Closed };
        if self.tabs.borrow().is_none() {
            self.set_notice(hwnd, "문서 탭을 쓸 수 없어 연결된 문서를 열 수 없습니다.");
            return Front::Blocked;
        }
        if self.file_prompt.get() || self.tab_change_blocked(hwnd) || !self.create_document_tab(hwnd, Some(path.to_path_buf())) {
            return Front::Blocked;
        }
        self.record_recent_document(hwnd);
        let version = self.preview.borrow().document_version();
        LINK_HISTORY.with_borrow_mut(|history| history.reopened(document, Some(path), version));
        Front::Ready
    }

    /// The tab whose document is `document`, or else one holding the file `path` (`false`).
    fn link_tab(&self, document: Option<DocumentId>, path: Option<&Path>) -> Option<(DocumentTabId, bool)> {
        let tabs = self.tabs.try_borrow().ok()?;
        let tabs = tabs.as_ref()?;
        let preview = self.preview.try_borrow().ok()?;
        let active = tabs.session.active();
        let mut by_file = None;
        for entry in tabs.session.entries() {
            let held = if entry.id == active { &*preview } else {
                let Some(parked) = tabs.session.parked_preview(entry.id) else { continue };
                parked
            };
            if Some(held.document_version().document) == document {
                return Some((entry.id, true));
            }
            if by_file.is_none() && path.zip(held.file_path()).is_some_and(|(path, held)| same_file(path, held)) {
                by_file = Some((entry.id, false));
            }
        }
        by_file
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> DocumentId {
        jueony_editor_native::open().create_document().unwrap().document
    }

    fn at(document: DocumentId, index: usize, byte: usize) -> LinkPlace {
        LinkPlace {
            document, path: None,
            position: StoryPosition { paragraph: DocumentSourceLocation::Body(Paragraph { section: 0, index }), byte },
        }
    }

    #[test]
    fn back_returns_to_each_link_start_and_forward_to_where_it_led() {
        let doc = document();
        let mut history = HyperlinkHistory::default();
        assert!(!history.has(true) && !history.has(false));
        // Hangul 12-14: links at paragraphs 2, 21 and 26 to bookmarks at 20, 25 and 28.
        for (from, to) in [(2, 20), (21, 25), (26, 28)] {
            history.record(at(doc, from, 0), at(doc, to, 2));
        }
        let mut walk = |back| history.step(back).map(|(visit, _)| history.place(visit, back).unwrap().position.paragraph);
        let paragraph = |index| Some(DocumentSourceLocation::Body(Paragraph { section: 0, index }));
        assert_eq!([walk(true), walk(true), walk(true), walk(true)], [paragraph(26), paragraph(21), paragraph(2), None]);
        assert_eq!([walk(false), walk(false), walk(false), walk(false)], [paragraph(20), paragraph(25), paragraph(28), None]);
    }

    #[test]
    fn a_link_followed_after_going_back_replaces_the_next_visit_and_keeps_the_rest() {
        let doc = document();
        let mut history = HyperlinkHistory::default();
        for (from, to) in [(2, 20), (21, 25), (26, 28)] {
            history.record(at(doc, from, 0), at(doc, to, 2));
        }
        history.step(true);
        history.step(true);
        // From paragraph 29 to the bookmark at 20, as measured: 다음 still reaches 28, and 이전
        // then walks 26, 29 and 2.
        history.record(at(doc, 29, 0), at(doc, 20, 2));
        assert!(history.has(false));
        let (visit, _) = history.step(false).unwrap();
        assert_eq!(history.place(visit, false), Some(&at(doc, 28, 2)));
        let mut backs = Vec::new();
        while let Some((visit, _)) = history.step(true) {
            backs.push(history.place(visit, true).unwrap().position.paragraph);
        }
        let paragraph = |index| DocumentSourceLocation::Body(Paragraph { section: 0, index });
        assert_eq!(backs, [paragraph(26), paragraph(29), paragraph(2)]);
    }

    #[test]
    fn the_history_has_no_limit_and_a_refused_step_is_undone() {
        let doc = document();
        let mut history = HyperlinkHistory::default();
        for _ in 0..40_000 {
            history.record(at(doc, 1, 0), at(doc, 2, 0));
        }
        let (_, before) = history.step(true).unwrap();
        history.restore_index(before);
        let mut count = 0;
        while history.step(true).is_some() {
            count += 1;
        }
        assert_eq!(count, 40_000);
    }

    #[test]
    fn places_move_with_edits_and_learn_the_file_once_saved() {
        use jueony_editor_native::{ReplaceText, TextPosition, TextRange};
        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        let first = Paragraph { section: 0, index: 0 };
        let text = editor.replace_text(ReplaceText { version: blank, range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "가나다" }).unwrap();
        let document = text.document;
        let mut history = HyperlinkHistory::default();
        history.observe(text, None, |_| unreachable!("a first look has nothing to catch up"));
        history.record(at(document, 0, "가".len()), at(document, 0, "가나".len()));
        // A paragraph break before the link carries both places to the next paragraph.
        let split = editor.split_paragraph(text, TextPosition { paragraph: first, byte: 0 }).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("links.hwp");
        history.observe(split.version, Some(file.as_path()), |since| editor.text_changes_since(since));
        let (visit, _) = history.step(true).unwrap();
        assert_eq!(history.place(visit, true), Some(&LinkPlace { path: Some(file.clone()), ..at(document, 1, "가".len()) }));
        assert_eq!(history.place(visit, false).unwrap().position, at(document, 1, "가나".len()).position);
        // Opened again in another tab, the places follow the file to the new document.
        let reopened = editor.create_document().unwrap();
        history.reopened(None, Some(file.with_file_name("LINKS.HWP").as_path()), reopened);
        assert_eq!(history.place(visit, true).unwrap().document, reopened.document);
    }

    /// 연결 문서 열기: a tab holding the document comes to the front whatever the choice; else
    /// 현재 탭으로 replaces the front document, 새 탭으로 opens a tab and 새 창으로 another window.
    #[test]
    fn how_a_linked_document_comes_up() {
        assert_eq!([0, 1, 2, 7].map(|open| opening(open, true)), [Opening::Tab; 4]);
        assert_eq!([0, 1, 2].map(|open| opening(open, false)), [Opening::CurrentTab, Opening::NewTab, Opening::NewWindow]);
        // Other windows are asked first for every 여는 방법, not only 새 창으로 (12-19).
        assert_eq!([0, 1, 2].map(|open| asks_other_windows(opening(open, false))), [true; 3]);
        assert!(!asks_other_windows(opening(1, true)));
    }

    /// Hangul 2024 (12-19, a window opened from the command line): a plain click follows a link,
    /// Ctrl+클릭 only puts the caret in it, and 현재 탭으로 on a changed document asks in a box
    /// named 하이퍼링크 whether to save the file it names.
    #[test]
    fn a_plain_click_follows_and_the_save_question_names_the_file() {
        const MK_LBUTTON: usize = 0x0001;
        assert!(super::super::window_pointer_drag::follows_link_on_click(MK_LBUTTON));
        assert!(!super::super::window_pointer_drag::follows_link_on_click(MK_LBUTTON | MK_CONTROL));
        assert!(!super::super::window_pointer_drag::follows_link_on_click(MK_LBUTTON | MK_SHIFT));
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(link_save_question(Some(&folder.path().join("main0.hwpx"))), "main0.hwpx를 저장할까요?");
        assert_eq!(link_save_question(None), "빈 문서를 저장할까요?");
    }

    /// 새 창으로's other window reads the place and the document back from its command line.
    #[test]
    fn another_window_is_told_where_the_target_is() {
        use crate::launch_arguments::{LaunchArguments, parse_launch_arguments};
        let folder = tempfile::tempdir().unwrap();
        let other = folder.path().join("other.hwpx");
        std::fs::write(&other, b"").unwrap();
        for place in [
            None,
            Some(LaunchPlace::Body { section: 0, index: 3, byte: 6 }),
            Some(LaunchPlace::Link { target_type: 0, mark: "갈피1".to_owned() }),
            Some(LaunchPlace::Link { target_type: 1, mark: "#199780100".to_owned() }),
        ] {
            WINDOWS_ON.with_borrow_mut(Vec::clear);
            launch_window_on(&other, place.as_ref()).unwrap();
            let asked = WINDOWS_ON.with_borrow(|asked| asked.clone());
            assert_eq!(asked.len(), 1);
            let expected = match place {
                Some(place) => LaunchArguments::OpenAt(other.clone(), place),
                None => LaunchArguments::Open(other.clone()),
            };
            assert_eq!(parse_launch_arguments(asked[0].clone()), Ok(expected));
        }
    }

    #[test]
    fn a_window_holding_the_document_is_asked_for_it_and_its_place() {
        let folder = tempfile::tempdir().unwrap();
        let other = folder.path().join("other.hwpx");
        std::fs::write(&other, b"").unwrap();
        for place in [
            None,
            Some(LaunchPlace::Body { section: 0, index: 3, byte: 6 }),
            Some(LaunchPlace::Link { target_type: 0, mark: "갈피1".to_owned() }),
        ] {
            let request = link_request(&other, place.as_ref());
            assert_eq!(request.last(), Some(&0));
            assert_eq!(read_link_request(&request), Some((other.clone(), place)));
        }
        // Anything else is no request.
        assert_eq!(read_link_request(&[]), None);
        assert_eq!(read_link_request(&"other.hwpx".encode_utf16().collect::<Vec<_>>()), None);
        let missing = folder.path().join("missing.hwpx");
        assert_eq!(read_link_request(&link_request(&missing, None)), None);
        let text = folder.path().join("a.txt");
        std::fs::write(&text, b"").unwrap();
        assert_eq!(read_link_request(&link_request(&text, None)), None);
        // A test run asks no other window.
        assert_eq!(show_in_other_window(HWND::default(), &other, None), OtherWindow::Missing);
    }

    #[test]
    fn object_links_follow_on_ctrl_click_and_text_links_on_a_plain_click() {
        use super::super::window_pointer_drag::{follows_object_link_on_click, link_pointer_wanted};
        const SHIFT: usize = 0x0004;
        const CONTROL: usize = 0x0008;
        assert!(follows_object_link_on_click(CONTROL));
        assert!(!follows_object_link_on_click(0));
        assert!(!follows_object_link_on_click(CONTROL | SHIFT));
        // The hand: over link text with no key held, over a linked object with Ctrl.
        assert!(link_pointer_wanted(0, || true, || false));
        assert!(!link_pointer_wanted(CONTROL, || true, || false));
        assert!(link_pointer_wanted(CONTROL, || false, || true));
        assert!(!link_pointer_wanted(0, || false, || true));
        assert!(!link_pointer_wanted(SHIFT, || true, || true));
    }

    /// Ctrl going down or up changes the pointer at once (12-19), once per press: auto-repeat
    /// and other keys do not.
    #[test]
    fn ctrl_down_and_up_refresh_the_pointer() {
        use super::super::window_pointer_drag::refreshes_link_pointer;
        use windows::Win32::UI::WindowsAndMessaging::{WM_KEYDOWN, WM_KEYUP};
        const CONTROL: usize = 0x11;
        const SHIFT: usize = 0x10;
        assert!(refreshes_link_pointer(WM_KEYDOWN, CONTROL, 1));
        assert!(refreshes_link_pointer(WM_KEYUP, CONTROL, 0xC000_0001_u32 as isize));
        assert!(refreshes_link_pointer(WM_KEYDOWN, SHIFT, 1));
        assert!(!refreshes_link_pointer(WM_KEYDOWN, CONTROL, 1 | (1 << 30)));
        assert!(!refreshes_link_pointer(WM_KEYDOWN, 0x41, 1));
        assert!(!refreshes_link_pointer(WM_KEYUP, 0x41, 0));
    }

    #[test]
    fn link_addresses_name_web_pages_bookmarks_and_hangul_documents() {
        let folder = tempfile::tempdir().unwrap();
        let other = folder.path().join("other.hwp");
        std::fs::write(&other, b"").unwrap();
        assert_eq!(link_target("https://example.com/a?b", None), LinkTarget::Web);
        assert_eq!(link_target("MAILTO:a@b.c", None), LinkTarget::Web);
        assert_eq!(link_target("?책갈피", None), LinkTarget::Bookmark("책갈피".to_owned()));
        assert_eq!(link_target("?", None), LinkTarget::Other);
        assert_eq!(link_target("", None), LinkTarget::Start);
        let absolute = format!("{}?bmX", other.display());
        assert_eq!(link_target(&absolute, None), LinkTarget::Document { path: other.clone(), bookmark: Some("bmX".to_owned()) });
        assert_eq!(link_target("other.hwp", Some(folder.path())), LinkTarget::Document { path: other.clone(), bookmark: None });
        assert_eq!(link_target("sub\\b.HWPX?x", Some(folder.path())),
            LinkTarget::Document { path: folder.path().join("sub\\b.HWPX"), bookmark: Some("x".to_owned()) });
        assert_eq!(link_target("notes.txt", Some(folder.path())), LinkTarget::Other);
        // 12-15: Hangul blocks a link to another kind of file for security until it is allowed;
        // Jueony does not run it and says so.
        assert_eq!(unfollowed_link_notice(r"C:\자료\notes.txt"), r"보안을 위해 다른 종류의 파일 링크는 실행하지 않습니다: C:\자료\notes.txt");
        assert_eq!(unfollowed_link_notice("?"), "? 링크를 열 수 없습니다.");
        // 12-15: Hangul's relative path, and an outline paragraph's or table's ID after the `?`.
        assert_eq!(link_target(".\\sub\\b.hwp?#199782630", Some(folder.path())),
            LinkTarget::Document { path: folder.path().join("sub").join("b.hwp"), bookmark: Some("#199782630".to_owned()) });
        assert_eq!(link_target("?#1273521928", None), LinkTarget::Bookmark("#1273521928".to_owned()));
        assert!(same_file(&other, &PathBuf::from(other.to_string_lossy().to_uppercase())));
    }
}
