//! Window tests for the dialogs of batches 13 and 14, each opened in a real editor window on the
//! isolated desktop through its menu command or 고치기 and answered as a user would: 책갈피 이름
//! 바꾸기, 계산식, 메일 머지 필드 넣기 (both tabs), 상호 참조 and 하이퍼링크 with their trees, 덧말
//! at a cell caret, 주석 모양's 새 구역으로, 고치기 on a 날짜/시간 코드 and a 필드 입력 field, and
//! the edit boxes' context menu with 글자 바꾸기.
//!
//! Every test opens its dialogs over an editor window that hangs off the bottom right corner of
//! the work area, where a dialog centred over its owner would leave the screen (N023), and checks
//! that each dialog stays inside the work area and that its 확인 changes the document as one undo
//! step. Each wait has a three second limit: a dialog that does not open, or one that stays open
//! after its answer, fails the test (and is cancelled) instead of hanging it.

use super::*;
use std::collections::VecDeque;
use std::time::Duration;

use jueony_editor_native::{FieldInputSpec, ModifyData, ModifyKind, Paragraph};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Controls::{HTREEITEM, TVGN_CARET, TVGN_CHILD, TVGN_NEXT, TVGN_ROOT, TVIF_TEXT, TVITEMW, TVM_GETITEMW, TVM_GETNEXTITEM, TVM_SELECTITEM};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    CB_GETCOUNT, CB_GETCURSEL, CB_GETLBTEXT, CB_GETLBTEXTLEN, CB_SETCURSEL, EndMenu, FindWindowExW, GetDlgCtrlID, GetDlgItem, GetMenuItemCount,
    GetMenuState, GetMenuStringW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK,
    IsWindowVisible, LB_GETCOUNT, LB_GETCURSEL, LB_GETTEXT, LB_GETTEXTLEN, LB_SETCURSEL, MF_BYPOSITION, PostMessageW,
    SW_SHOWNOACTIVATE, SendMessageW,
};

use super::window_chrome::{LIST_EDIT_OBJECT, LIST_RUBY};
use super::window_tabs_test::{click_table_cell, on_worker_desktop};

type Outcome<T = ()> = std::result::Result<T, String>;

const TIMER: usize = 0x2875;
/// How long a step waits for its dialog or menu, and a finished run for its windows to close.
const WAIT: Duration = Duration::from_secs(3);
const OK: u16 = IDOK.0 as u16;

/// One answer of a run, given in the order the windows are expected.
enum Step {
    /// The enabled dialog with this title on the editor's thread (not one waiting behind another
    /// dialog or a menu).
    Dialog(&'static str, Box<dyn FnOnce(HWND) -> Outcome>),
    /// The open context menu: the editor window to post keys to, and the menu.
    Menu(Box<dyn FnOnce(HWND, HMENU) -> Outcome>),
}

impl Step {
    fn name(&self) -> String {
        match self {
            Step::Dialog(title, _) => format!("the dialog {title:?}"),
            Step::Menu(_) => "a context menu".to_owned(),
        }
    }
}

/// A dialog as its step found it.
#[derive(Clone, Debug)]
struct Seen {
    title: String,
    rect: RECT,
    work: RECT,
    /// Whether the editor held its modal (file prompt) state.
    modal: bool,
}

struct Drive {
    steps: VecDeque<Step>,
    deadline: Instant,
    seen: Vec<Seen>,
    failure: Option<String>,
    /// An answer is running; a tick that arrives meanwhile leaves it alone.
    answering: bool,
}

thread_local! {
    static DRIVE: RefCell<Option<Drive>> = const { RefCell::new(None) };
}

/// The visible top-level windows of `class` (`#32770` dialogs, `#32768` menus) on `owner`'s
/// thread, topmost first, with their titles.
fn thread_windows(owner: HWND, class: PCWSTR) -> Vec<(HWND, String)> {
    let thread = unsafe { GetWindowThreadProcessId(owner, None) };
    let mut found = Vec::new();
    let mut after = None;
    while let Ok(window) = unsafe { FindWindowExW(None, after, class, PCWSTR::null()) } {
        after = Some(window);
        if unsafe { GetWindowThreadProcessId(window, None) } == thread && unsafe { IsWindowVisible(window) }.as_bool() {
            found.push((window, window_text(window)));
        }
    }
    found
}

fn work_area(window: HWND) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    assert!(unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool());
    info.rcWork
}

/// Cancels whatever the editor's thread still has open, the topmost first.
fn close_everything(owner: HWND) {
    if !thread_windows(owner, w!("#32768")).is_empty() {
        let _ = unsafe { EndMenu() };
    }
    for (dialog, _) in thread_windows(owner, w!("#32770")) {
        if unsafe { IsWindowEnabled(dialog) }.as_bool() {
            unsafe {
                let _ = PostMessageW(Some(dialog), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0));
                let _ = PostMessageW(Some(dialog), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

unsafe extern "system" fn tick(owner: HWND, _: u32, _: usize, _: u32) {
    let dialogs = thread_windows(owner, w!("#32770"));
    let menus = thread_windows(owner, w!("#32768"));
    let modal = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() }
        .is_some_and(|state| state.file_prompt.get());
    let found = DRIVE.with_borrow_mut(|drive| {
        let drive = drive.as_mut()?;
        if drive.answering {
            return None;
        }
        let window = match drive.steps.front() {
            Some(Step::Dialog(title, _)) if menus.is_empty() => dialogs.iter()
                .find(|(window, name)| name.as_str() == *title && unsafe { IsWindowEnabled(*window) }.as_bool()).map(|(window, _)| *window),
            Some(Step::Menu(_)) => menus.first().map(|(window, _)| *window),
            _ => None,
        };
        let Some(window) = window else {
            // Nothing to answer. That is an error once a step has waited its time, or once the
            // run is over and something still stands open.
            let open = !dialogs.is_empty() || !menus.is_empty();
            if (open || !drive.steps.is_empty()) && Instant::now() >= drive.deadline {
                let titles: Vec<&str> = dialogs.iter().map(|(_, title)| title.as_str()).collect();
                let reason = match drive.steps.front() {
                    Some(step) => format!("{} did not open within {WAIT:?}", step.name()),
                    None => format!("the last answer left a window open for {WAIT:?}"),
                };
                drive.failure.get_or_insert(format!("{reason}; open dialogs {titles:?}, {} menus", menus.len()));
                drive.steps.clear();
                close_everything(owner);
            }
            return None;
        };
        drive.answering = true;
        if let Some(Step::Dialog(..)) = drive.steps.front() {
            let mut rect = RECT::default();
            let _ = unsafe { GetWindowRect(window, &mut rect) };
            drive.seen.push(Seen { title: window_text(window), rect, work: work_area(window), modal });
        }
        drive.steps.pop_front().map(|step| (step, window))
    });
    let Some((step, window)) = found else { return };
    let outcome = match step {
        Step::Dialog(_, answer) => answer(window),
        Step::Menu(answer) => {
            const MN_GETHMENU: u32 = 0x01E1;
            let menu = HMENU(send(window, MN_GETHMENU, 0, 0) as *mut c_void);
            if menu.0.is_null() { Err("the open menu gave no handle".to_owned()) } else { answer(owner, menu) }
        }
    };
    DRIVE.with_borrow_mut(|drive| {
        let Some(drive) = drive.as_mut() else { return };
        drive.answering = false;
        drive.deadline = Instant::now() + WAIT;
        if let Err(failure) = outcome {
            drive.failure.get_or_insert(failure);
            drive.steps.clear();
            close_everything(owner);
        }
    });
}

/// Runs `open`, which opens the windows `steps` answer in turn, and returns the dialogs seen.
/// Panics when a step was not reached or failed, when a window stayed open, or when a titled
/// dialog left the work area.
fn drive(hwnd: HWND, steps: Vec<Step>, open: impl FnOnce()) -> Vec<Seen> {
    DRIVE.set(Some(Drive { steps: steps.into(), deadline: Instant::now() + WAIT, seen: Vec::new(), failure: None, answering: false }));
    assert_ne!(unsafe { SetTimer(Some(hwnd), TIMER, 50, Some(tick)) }, 0);
    open();
    let _ = unsafe { KillTimer(Some(hwnd), TIMER) };
    let drive = DRIVE.take().expect("the run's state");
    let notice = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState).as_ref() }
        .and_then(|state| state.preview.try_borrow().ok().and_then(|preview| preview.notice().map(str::to_owned)));
    if let Some(failure) = drive.failure {
        panic!("{failure}; notice {notice:?}; dialogs seen {:?}", drive.seen);
    }
    if let Some(step) = drive.steps.front() {
        panic!("{} never opened ({} answers left); notice {notice:?}; dialogs seen {:?}", step.name(), drive.steps.len(), drive.seen);
    }
    for seen in drive.seen.iter().filter(|seen| !seen.title.is_empty()) {
        let (rect, work) = (seen.rect, seen.work);
        assert!(rect.left < rect.right && rect.top < rect.bottom, "{seen:?}");
        assert!(rect.left >= work.left && rect.top >= work.top && rect.right <= work.right && rect.bottom <= work.bottom,
            "{} left the work area: {rect:?} in {work:?}", seen.title);
    }
    drive.seen
}

fn dialog(title: &'static str, answer: impl FnOnce(HWND) -> Outcome + 'static) -> Step {
    Step::Dialog(title, Box::new(answer))
}

fn send(window: HWND, message: u32, word: usize, data: isize) -> isize {
    unsafe { SendMessageW(window, message, Some(WPARAM(word)), Some(LPARAM(data))) }.0
}

fn window_text(window: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(window) }.max(0) as usize;
    let mut units = vec![0u16; length + 1];
    let read = unsafe { GetWindowTextW(window, &mut units) }.max(0) as usize;
    String::from_utf16_lossy(&units[..read])
}

fn control(dialog: HWND, id: u16) -> Outcome<HWND> {
    unsafe { GetDlgItem(Some(dialog), i32::from(id)) }.map_err(|_| format!("{:?} has no control {id}", window_text(dialog)))
}

fn text(dialog: HWND, id: u16) -> Outcome<String> {
    Ok(window_text(control(dialog, id)?))
}

fn shown(dialog: HWND, id: u16) -> Outcome<bool> {
    Ok(unsafe { IsWindowVisible(control(dialog, id)?) }.as_bool())
}

fn enabled(dialog: HWND, id: u16) -> Outcome<bool> {
    Ok(unsafe { IsWindowEnabled(control(dialog, id)?) }.as_bool())
}

/// The control a user could reach: shown and enabled.
fn usable(dialog: HWND, id: u16) -> Outcome<HWND> {
    let found = control(dialog, id)?;
    if unsafe { IsWindowVisible(found) }.as_bool() && unsafe { IsWindowEnabled(found) }.as_bool() {
        Ok(found)
    } else {
        Err(format!("control {id} of {:?} is hidden or greyed", window_text(dialog)))
    }
}

/// Types `value` in place of a field's text; the field tells its dialog (EN_CHANGE) itself.
fn set_text(dialog: HWND, id: u16, value: &str) -> Outcome {
    let field = usable(dialog, id)?;
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { SetWindowTextW(field, PCWSTR(wide.as_ptr())) }.map_err(|error| error.to_string())
}

fn notify(dialog: HWND, id: u16, code: u16) -> Outcome {
    let source = control(dialog, id)?;
    send(dialog, WM_COMMAND, usize::from(id) | usize::from(code) << 16, source.0 as isize);
    Ok(())
}

/// Presses a button that is shown and enabled. The press is posted, so a message box or dialog it
/// opens is answered by the next step.
fn press(dialog: HWND, id: u16) -> Outcome {
    let button = usable(dialog, id)?;
    unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(usize::from(id)), LPARAM(button.0 as isize)) }.map_err(|error| error.to_string())
}

/// Presses a button and comes back once the dialog has handled it (for a press that keeps the
/// dialog open and opens nothing).
fn press_now(dialog: HWND, id: u16) -> Outcome {
    let button = usable(dialog, id)?;
    send(dialog, WM_COMMAND, usize::from(id), button.0 as isize);
    Ok(())
}

/// The shown children of `parent` with the window class `class`, in their order.
fn children(parent: HWND, class: PCWSTR) -> Vec<HWND> {
    let mut found = Vec::new();
    let mut after = None;
    while let Ok(child) = unsafe { FindWindowExW(Some(parent), after, class, PCWSTR::null()) } {
        after = Some(child);
        if unsafe { IsWindowVisible(child) }.as_bool() {
            found.push(child);
        }
    }
    found
}

/// What a message box says.
fn message_text(message: HWND) -> String {
    children(message, w!("Static")).into_iter().map(window_text).find(|text| !text.is_empty()).unwrap_or_default()
}

/// Presses a message box's first button (the 확인 of a box with that button alone).
fn press_message_button(message: HWND) -> Outcome {
    let button = children(message, w!("Button")).into_iter().next().ok_or("the message box has no button")?;
    let id = unsafe { GetDlgCtrlID(button) };
    unsafe { PostMessageW(Some(message), WM_COMMAND, WPARAM(id as usize), LPARAM(button.0 as isize)) }.map_err(|error| error.to_string())
}

/// The rows of a list box, or of a combo box's list.
fn rows(dialog: HWND, id: u16, combo: bool) -> Outcome<Vec<String>> {
    let list = control(dialog, id)?;
    let (count, length, get) = if combo { (CB_GETCOUNT, CB_GETLBTEXTLEN, CB_GETLBTEXT) } else { (LB_GETCOUNT, LB_GETTEXTLEN, LB_GETTEXT) };
    Ok((0..send(list, count, 0, 0).max(0) as usize).map(|row| {
        let units = send(list, length, row, 0).max(0) as usize;
        let mut buffer = vec![0u16; units + 1];
        let copied = send(list, get, row, buffer.as_mut_ptr() as isize).max(0) as usize;
        String::from_utf16_lossy(&buffer[..copied.min(units)])
    }).collect())
}

fn selection(dialog: HWND, id: u16, combo: bool) -> Outcome<Option<usize>> {
    Ok(usize::try_from(send(control(dialog, id)?, if combo { CB_GETCURSEL } else { LB_GETCURSEL }, 0, 0)).ok())
}

/// Chooses a row as a click on it would: the selection, then LBN_SELCHANGE or CBN_SELCHANGE.
fn choose(dialog: HWND, id: u16, row: usize, combo: bool) -> Outcome {
    let list = usable(dialog, id)?;
    if send(list, if combo { CB_SETCURSEL } else { LB_SETCURSEL }, row, 0) != row as isize {
        return Err(format!("control {id} of {:?} has no row {row}", window_text(dialog)));
    }
    notify(dialog, id, 1)
}

/// The tree's rows from the top: depth, label and item.
fn tree_rows(tree: HWND) -> Vec<(usize, String, isize)> {
    fn walk(tree: HWND, mut item: isize, depth: usize, rows: &mut Vec<(usize, String, isize)>) {
        while item != 0 {
            let mut units = [0u16; 260];
            let mut info = TVITEMW {
                mask: TVIF_TEXT, hItem: HTREEITEM(item), pszText: windows::core::PWSTR(units.as_mut_ptr()), cchTextMax: 259, ..Default::default()
            };
            send(tree, TVM_GETITEMW, 0, (&mut info as *mut TVITEMW) as isize);
            let length = units.iter().position(|unit| *unit == 0).unwrap_or(0);
            rows.push((depth, String::from_utf16_lossy(&units[..length]), item));
            walk(tree, send(tree, TVM_GETNEXTITEM, TVGN_CHILD as usize, item), depth + 1, rows);
            item = send(tree, TVM_GETNEXTITEM, TVGN_NEXT as usize, item);
        }
    }
    let mut rows = Vec::new();
    walk(tree, send(tree, TVM_GETNEXTITEM, TVGN_ROOT as usize, 0), 0, &mut rows);
    rows
}

/// The tree as text, one row a label with a `>` for each level under the top.
fn tree_outline(tree: HWND) -> Vec<String> {
    tree_rows(tree).into_iter().map(|(depth, label, _)| format!("{}{label}", ">".repeat(depth))).collect()
}

fn tree_selection(tree: HWND) -> Option<String> {
    let chosen = send(tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
    tree_rows(tree).into_iter().find(|(_, _, item)| *item == chosen && chosen != 0).map(|(_, label, _)| label)
}

/// Chooses the tree row with this label, as a click on it would.
fn choose_tree_row(tree: HWND, label: &str) -> Outcome {
    let (_, _, item) = tree_rows(tree).into_iter().find(|(_, found, _)| found == label)
        .ok_or_else(|| format!("the tree has no row {label:?}: {:?}", tree_outline(tree)))?;
    send(tree, TVM_SELECTITEM, TVGN_CARET as usize, item);
    Ok(())
}

/// Clicks the dialog's tab label `tab`.
fn click_tab(dialog: HWND, tab: usize) -> Outcome {
    let mut client = RECT::default();
    unsafe { GetClientRect(dialog, &mut client) }.map_err(|error| error.to_string())?;
    for y in (0..client.bottom).step_by(4) {
        for x in (0..client.right).step_by(4) {
            if crate::hangul_dialog::tab_at(dialog, x, y) == Some(tab) {
                send(dialog, WM_LBUTTONDOWN, 1, ((y as isize) << 16) | x as isize);
                return Ok(());
            }
        }
    }
    Err(format!("{:?} has no tab {tab}", window_text(dialog)))
}

/// An editor window on the isolated desktop. With `corner` its middle stands near the bottom
/// right corner of the work area, so that a dialog centred over it would hang off the screen.
fn editor_window(corner: bool) -> Window {
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    if corner {
        let work = work_area(hwnd);
        let (width, height) = (900.min(work.right - work.left), 700.min(work.bottom - work.top));
        unsafe {
            SetWindowPos(hwnd, None, work.right - width / 2 - 60, work.bottom - height / 2 - 60, width, height, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
        }
    }
    window.draw_initial_frame().unwrap();
    unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
    window
}

fn command(hwnd: HWND, command: MenuCommand) {
    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), Some(LPARAM(0))) };
}

/// 고치기 (Ctrl+N,K, 편집 > 고치기) as its menu row runs it.
fn modify(state: &WindowState, hwnd: HWND) {
    state.run_chrome_choice(hwnd, hwnd, POINT::default(), LIST_EDIT_OBJECT);
}

fn type_text(state: &WindowState, text: &str) {
    let mut preview = state.preview.borrow_mut();
    for unit in text.encode_utf16() {
        assert!(preview.committed_unit(unit), "typing {text:?}");
    }
    state.sync_active_tsf(&mut preview);
}

/// The text of the paragraph (or cell paragraph) holding the caret.
fn caret_text(state: &WindowState) -> String {
    state.preview.borrow().text_snapshot().unwrap().text.to_string()
}

fn revision(state: &WindowState) -> u64 {
    state.preview.borrow().document_version().revision
}

/// Puts the body caret at `byte` of `paragraph`; false when there is no such place.
fn place_caret(state: &WindowState, paragraph: Paragraph, byte: usize) -> bool {
    let mut preview = state.preview.borrow_mut();
    let placed = preview.place_body_caret(TextPosition { paragraph, byte });
    state.sync_active_tsf(&mut preview);
    placed
}

/// The text of the body paragraph `paragraph`, with the caret left at its start.
fn paragraph_text(state: &WindowState, paragraph: Paragraph) -> String {
    assert!(place_caret(state, paragraph, 0), "{paragraph:?}");
    caret_text(state)
}

/// Puts the body caret at `byte` of `paragraph` and returns what 고치기 finds there.
fn modify_target_at(state: &WindowState, paragraph: Paragraph, byte: usize) -> Option<jueony_editor_native::ModifyTarget> {
    assert!(place_caret(state, paragraph, byte), "{paragraph:?} has no byte {byte}");
    state.preview.borrow().modify_target()
}

/// The first table of the saved document at `path`: the reader that opened it, its version and
/// the first paragraph of the cell at (`row`, `column`).
fn saved_cell(state: &WindowState, path: &Path, row: u16, column: u16) -> (jueony_editor_native::Jueony, DocumentVersion, jueony_editor_native::CellParagraph) {
    state.preview.borrow_mut().save_file().unwrap();
    let mut reader = jueony_editor_native::open();
    let version = reader.open_document(&std::fs::read(path).unwrap()).unwrap();
    let table = reader.tables(version, Paragraph { section: 0, index: 0 }).unwrap()[0];
    (reader, version, jueony_editor_native::CellParagraph { table, row, column, paragraph: 0 })
}

/// A document with one table of `rows` by `columns` at its start and `cells` (row, column, text)
/// typed in, saved as `name`.
fn table_document(folder: &Path, name: &str, rows: u16, columns: u16, cells: &[(u16, u16, &str)]) -> PathBuf {
    let mut fixture = jueony_editor_native::open();
    let blank = fixture.create_document().unwrap();
    let anchor = Paragraph { section: 0, index: 0 };
    let mut version = fixture.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, rows, columns).unwrap();
    let table = fixture.tables(version, anchor).unwrap()[0];
    for &(row, column, replacement) in cells {
        let paragraph = jueony_editor_native::CellParagraph { table, row, column, paragraph: 0 };
        version = fixture.replace_cell_text(jueony_editor_native::ReplaceCellText {
            version, range: jueony_editor_native::CellTextRange { paragraph, bytes: 0..0 }, replacement,
        }).unwrap().version;
    }
    let path = folder.join(name);
    fixture.save_new_file(version, path.clone()).unwrap();
    path
}

/// Hangul 2024's own document with a 표, 그림, 수식, 각주, 미주, 개요 heading and 책갈피 (the
/// wrapper's 상호 참조 fixture), opened from a file, the caret at the end of its last paragraph
/// `끝 문단`. Returns that paragraph.
fn open_reference_document(window: &Window, folder: &Path) -> Paragraph {
    const LAST: &str = "끝 문단";
    let bytes = include_bytes!("../../../engine/rhwp-wrap/tests/fixtures/hangul-cross-reference.hwpx");
    let path = folder.join("references.hwpx");
    std::fs::write(&path, bytes).unwrap();
    let mut reader = jueony_editor_native::open();
    let version = reader.open_document(bytes).unwrap();
    let last = (0..).map(|index| Paragraph { section: 0, index })
        .take_while(|paragraph| reader.paragraph(version, *paragraph).is_ok()).last().unwrap();
    assert_eq!(reader.paragraph(version, last), Ok(LAST));
    window.state.open_document_path(window.hwnd, path);
    assert!(place_caret(&window.state, last, LAST.len()));
    assert_eq!(caret_text(&window.state), LAST);
    last
}

/// 책갈피 이름 바꾸기 (고치기 on a 책갈피): the name comes chosen in the field, 확인 is off while
/// the field is empty, another bookmark's name is refused with a message and the dialog stays,
/// and a new name (its spaces kept) renames the bookmark as one undo step.
#[test]
fn bookmark_rename_dialog_refuses_a_taken_name_and_renames_as_one_undo_step() {
    on_worker_desktop("bookmark_rename_dialog_refuses_a_taken_name_and_renames_as_one_undo_step", || {
        const NEW_NAME: u16 = 2795;
        const TITLE: &str = "책갈피 이름 바꾸기";
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        // 갈피1 between 앞 and 뒤, and 갈피2 in the next paragraph.
        let scratch = tempfile::tempdir().unwrap();
        let body = Paragraph { section: 0, index: 0 };
        let path = scratch.path().join("bookmarks.hwpx");
        {
            use jueony_editor_native::{DocumentFormat, ReplaceText, TextRange};
            let mut fixture = jueony_editor_native::open();
            let blank = fixture.create_document().unwrap();
            let typed = fixture.replace_text(ReplaceText { version: blank, range: TextRange { paragraph: body, bytes: 0..0 }, replacement: "앞뒤이웃 본문" }).unwrap();
            let split = fixture.split_paragraph(typed, TextPosition { paragraph: body, byte: "앞뒤".len() }).unwrap();
            let one = fixture.add_body_bookmark(split.version, TextPosition { paragraph: body, byte: "앞".len() }, "갈피1").unwrap();
            let two = fixture.add_body_bookmark(one.version, TextPosition { paragraph: split.caret.paragraph, byte: "이".len() }, "갈피2").unwrap();
            std::fs::write(&path, fixture.encode_document(two.version, DocumentFormat::Hwpx).unwrap()).unwrap();
        }
        state.open_document_path(hwnd, path);
        let at_bookmark = || modify_target_at(state, body, "앞".len()).expect("the 책갈피 at the caret");
        let target = at_bookmark();
        assert_eq!(target.kind, ModifyKind::Bookmark);
        let name = || match state.preview.borrow().modify_data(target) {
            Some(ModifyData::Bookmark { name, .. }) => name,
            other => panic!("not a 책갈피: {other:?}"),
        };
        assert_eq!(name(), "갈피1");

        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let (first, refusal, second) = (notes.clone(), notes.clone(), notes.clone());
        let seen = drive(hwnd, vec![
            dialog(TITLE, move |dialog| {
                first.borrow_mut().push(format!("opens with {:?}, 확인 {}", text(dialog, NEW_NAME)?, enabled(dialog, OK)?));
                set_text(dialog, NEW_NAME, "")?;
                first.borrow_mut().push(format!("empty: 확인 {}", enabled(dialog, OK)?));
                set_text(dialog, NEW_NAME, "갈피2")?;
                press(dialog, OK)
            }),
            dialog("Jueony", move |message| {
                refusal.borrow_mut().push(message_text(message));
                press_message_button(message)
            }),
            dialog(TITLE, move |dialog| {
                second.borrow_mut().push(format!("after the refusal {:?}", text(dialog, NEW_NAME)?));
                set_text(dialog, NEW_NAME, " 새 갈피 ")?;
                press(dialog, OK)
            }),
        ], || modify(state, hwnd));
        assert_eq!(*notes.borrow(), ["opens with \"갈피1\", 확인 true", "empty: 확인 false",
            "같은 이름의 책갈피가 이미 등록되어 있습니다.\n다른 이름으로 지정하세요.", "after the refusal \"갈피2\""]);
        assert_eq!(seen.iter().map(|seen| seen.title.as_str()).collect::<Vec<_>>(), [TITLE, "Jueony", TITLE]);
        assert!(seen.iter().all(|seen| seen.modal));
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(name(), " 새 갈피 ", "the spaces are kept, as in Hangul");
        assert_eq!(paragraph_text(state, body), "앞뒤");
        command(hwnd, MenuCommand::Undo);
        assert_eq!(name(), "갈피1", "one undo step");
        command(hwnd, MenuCommand::Redo);
        assert_eq!(name(), " 새 갈피 ");

        // 취소 and the bookmark's own name change nothing.
        let after = revision(state);
        at_bookmark();
        drive(hwnd, vec![dialog(TITLE, |dialog| press(dialog, IDCANCEL.0 as u16))], || modify(state, hwnd));
        at_bookmark();
        drive(hwnd, vec![dialog(TITLE, |dialog| press(dialog, OK))], || modify(state, hwnd));
        assert_eq!((revision(state), name().as_str()), (after, " 새 갈피 "));
    });
}

/// 계산식 (표 > 계산식 and 고치기 in a cell holding one): a new formula starts as `=`, a 함수 and a
/// 쉬운 범위 chosen from their open lists go into it, an empty formula keeps the window open, and
/// 설정 stores the formula with its 형식 as one undo step; 고치기 opens with the stored values.
#[test]
fn formula_dialog_puts_a_formula_in_the_caret_cell_and_modify_changes_it() {
    on_worker_desktop("formula_dialog_puts_a_formula_in_the_caret_cell_and_modify_changes_it", || {
        const COMMA: u16 = 2820;
        const FORMULA: u16 = 2821;
        const FUNCTIONS: u16 = 2822;
        const RANGES: u16 = 2823;
        const FORMATS: u16 = 2824;
        const TITLE: &str = "계산식";
        let scratch = tempfile::tempdir().unwrap();
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        let path = table_document(scratch.path(), "formula.hwpx", 1, 3, &[(0, 0, "1"), (0, 1, "2")]);
        state.open_document_path(hwnd, path.clone());
        // The third cell's 계산식 (formula, stored format, value shown), read back from the saved
        // file: a cell holding only a 계산식 keeps no caret after 되돌리기 or a click.
        let stored = || {
            let (reader, version, cell) = saved_cell(state, &path, 0, 2);
            reader.cell_formula(version, cell).unwrap().map(|found| (found.formula, found.format, found.value))
        };
        let formula = |formula: &str, format: &str, value: &str| Some((formula.to_owned(), format.to_owned(), value.to_owned()));
        click_table_cell(&window, 0, 2, false);
        assert!(matches!(state.preview.borrow().caret_cell_formula(), Some(None)), "the caret is in a plain cell without a 계산식");
        assert_eq!(stored(), None);

        // A choice from the open list of 함수 or 쉬운 범위: CBN_DROPDOWN, the row, CBN_SELENDOK, CBN_CLOSEUP.
        fn pick(dialog: HWND, id: u16, row: usize) -> Outcome {
            let combo = usable(dialog, id)?;
            notify(dialog, id, 7)?;
            send(combo, CB_SETCURSEL, row, 0);
            notify(dialog, id, 9)?;
            notify(dialog, id, 8)
        }
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let seen = drive(hwnd, vec![dialog(TITLE, move |dialog| {
            log.borrow_mut().push(format!("new: {:?}, 형식 {:?}", text(dialog, FORMULA)?, selection(dialog, FORMATS, true)?));
            log.borrow_mut().push(format!("{} 함수, {} 쉬운 범위, {} 형식", rows(dialog, FUNCTIONS, true)?.len(),
                rows(dialog, RANGES, true)?.len(), rows(dialog, FORMATS, true)?.len()));
            // `=` alone would be put in as Hangul 2024 does (잘못된 계산식, `finished_formula`'s
            // tests), so the window is not pressed before a function is chosen.
            pick(dialog, FUNCTIONS, 0)?;
            log.borrow_mut().push(text(dialog, FORMULA)?);
            pick(dialog, RANGES, 0)?;
            log.borrow_mut().push(text(dialog, FORMULA)?);
            choose(dialog, FORMATS, 1, true)?;
            let _ = unsafe { windows::Win32::UI::Controls::CheckDlgButton(dialog, i32::from(COMMA), windows::Win32::UI::Controls::BST_UNCHECKED) };
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::TableFormula));
        assert_eq!(*notes.borrow(), ["new: \"=\", 형식 Some(0)", "25 함수, 4 쉬운 범위, 6 형식", "SUM()", "SUM(LEFT)"]);
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(stored(), formula("=SUM(LEFT)", "%.0f", "3"), "notice {:?}", state.preview.borrow().notice());
        // 되돌리기 works from the cell that now holds only the 계산식 (it was refused as a lost
        // composition until 12-16).
        command(hwnd, MenuCommand::Undo);
        assert_eq!(stored(), None, "one undo step; notice {:?}", state.preview.borrow().notice());

        // Typed in again; the caret stays in the cell, and 고치기 there opens the same window with
        // the field's formula, 형식 and 쉼표.
        click_table_cell(&window, 0, 2, false);
        drive(hwnd, vec![dialog(TITLE, |dialog| {
            set_text(dialog, FORMULA, "=SUM(LEFT)")?;
            choose(dialog, FORMATS, 1, true)?;
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::TableFormula));
        assert_eq!(stored(), formula("=SUM(LEFT)", "%.0f", "3"), "notice {:?}", state.preview.borrow().notice());
        assert!(state.preview.borrow().caret_cell_formula().flatten().is_some(), "the caret stays in the cell of the new 계산식");
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        drive(hwnd, vec![dialog(TITLE, move |dialog| {
            let comma = unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(dialog, i32::from(COMMA)) };
            log.borrow_mut().push(format!("{:?}, 형식 {:?}, 쉼표 {comma}", text(dialog, FORMULA)?, selection(dialog, FORMATS, true)?));
            set_text(dialog, FORMULA, "=SUM(LEFT)*2")?;
            choose(dialog, FORMATS, 3, true)?;
            press(dialog, OK)
        })], || modify(state, hwnd));
        assert_eq!(*notes.borrow(), ["\"=SUM(LEFT)\", 형식 Some(1), 쉼표 0"]);
        assert_eq!(stored(), formula("=SUM(LEFT)*2", "%.2f", "6.00"), "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(stored(), formula("=SUM(LEFT)", "%.0f", "3"), "one undo step");
    });
}

/// 메일 머지 필드 넣기 (Ctrl+K,M): 주소록 필드 선택하기 puts in the chosen address book field and
/// 필드 만들기 a typed name, each as one undo step; the window opens again on the tab last used,
/// and 고치기 on the field opens the same window with its name.
#[test]
fn mail_merge_field_dialog_puts_in_a_field_from_each_tab_and_modify_renames_it() {
    on_worker_desktop("mail_merge_field_dialog_puts_in_a_field_from_each_tab_and_modify_renames_it", || {
        const NAME: u16 = 2301;
        const NAMES: u16 = 2302;
        const ADDRESS: u16 = 2303;
        const TITLE: &str = "메일 머지 필드 넣기";
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        type_text(state, "앞");
        let paragraph = Paragraph { section: 0, index: 0 };
        let fields = || state.preview.borrow().mail_merge_fields();
        let address = jueony_editor_native::mail_merge_address_fields();
        assert!(address.len() > 2);

        // 주소록 필드 선택하기, the first tab: the address book's fields; the second one goes in.
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let seen = drive(hwnd, vec![dialog(TITLE, move |dialog| {
            log.borrow_mut().push(format!("주소록 {} 이름 {} 넣기 {}", shown(dialog, ADDRESS)?, shown(dialog, NAME)?, enabled(dialog, OK)?));
            log.borrow_mut().push(rows(dialog, ADDRESS, false)?.join("/"));
            choose(dialog, ADDRESS, 1, false)?;
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::InsertMailMergeField));
        assert_eq!(notes.borrow()[0], "주소록 true 이름 false 넣기 true");
        assert_eq!(notes.borrow()[1], address.iter().map(|(label, _)| *label).collect::<Vec<_>>().join("/"));
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(fields().len(), 1, "notice {:?}", state.preview.borrow().notice());
        let with_field = paragraph_text(state, paragraph);
        assert!(with_field.starts_with("앞") && with_field.len() > "앞".len(), "{with_field:?}");
        command(hwnd, MenuCommand::Undo);
        assert_eq!((fields(), paragraph_text(state, paragraph)), (Vec::new(), "앞".to_owned()), "one undo step");
        assert!(place_caret(state, paragraph, "앞".len()));

        // 필드 만들기, the second tab: 넣기 waits for a name.
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        drive(hwnd, vec![dialog(TITLE, move |dialog| {
            log.borrow_mut().push(format!("opens on 주소록 {}", shown(dialog, ADDRESS)?));
            click_tab(dialog, 1)?;
            log.borrow_mut().push(format!("주소록 {} 이름 {} 넣기 {}", shown(dialog, ADDRESS)?, shown(dialog, NAME)?, enabled(dialog, OK)?));
            set_text(dialog, NAME, "회사")?;
            log.borrow_mut().push(format!("넣기 {}", enabled(dialog, OK)?));
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::InsertMailMergeField));
        assert_eq!(*notes.borrow(), ["opens on 주소록 true", "주소록 false 이름 true 넣기 false", "넣기 true"]);
        assert_eq!((fields(), paragraph_text(state, paragraph)), (vec!["회사".to_owned()], "앞{{회사}}".to_owned()));
        command(hwnd, MenuCommand::Undo);
        assert_eq!((fields(), paragraph_text(state, paragraph)), (Vec::new(), "앞".to_owned()), "one undo step");
        command(hwnd, MenuCommand::Redo);
        assert_eq!(fields(), ["회사"]);

        // 고치기 right before the field: the same window, on the tab last used, with its name.
        let target = modify_target_at(state, paragraph, "앞".len()).expect("the 메일 머지 표시 at the caret");
        assert_eq!(target.kind, ModifyKind::MailMerge);
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        drive(hwnd, vec![dialog(TITLE, move |dialog| {
            log.borrow_mut().push(format!("이름 {} {:?}, 목록 {:?}", shown(dialog, NAME)?, text(dialog, NAME)?, rows(dialog, NAMES, false)?));
            // A name picked in the list goes to the field.
            set_text(dialog, NAME, "")?;
            choose(dialog, NAMES, 0, false)?;
            log.borrow_mut().push(text(dialog, NAME)?);
            set_text(dialog, NAME, "부서")?;
            press(dialog, OK)
        })], || modify(state, hwnd));
        assert_eq!(*notes.borrow(), ["이름 true \"회사\", 목록 [\"회사\"]", "회사"]);
        assert_eq!(fields(), ["부서"], "notice {:?}", state.preview.borrow().notice());
        assert_eq!(paragraph_text(state, paragraph), "앞{{부서}}");
        command(hwnd, MenuCommand::Undo);
        assert_eq!((fields(), paragraph_text(state, paragraph)), (vec!["회사".to_owned()], "앞{{회사}}".to_owned()), "one undo step");
    });
}

/// 상호 참조 (Ctrl+K,R) on Hangul's own document: the tree lists each kind's targets under its
/// name (책갈피 under 보통 책갈피), 넣기 with a heading row chosen keeps the window open, and a
/// chosen target goes in as one undo step. 상호 참조 고치기 opens on the reference's kind, content
/// and target and changes all three as one undo step.
#[test]
fn cross_reference_dialog_lists_targets_in_its_tree_and_modify_changes_the_reference() {
    on_worker_desktop("cross_reference_dialog_lists_targets_in_its_tree_and_modify_changes_the_reference", || {
        const KIND: u16 = 2501;
        const CONTENT: u16 = 2502;
        const TREE: u16 = 2503;
        const STATUS: u16 = 2504;
        const LAST: &str = "끝 문단";
        let scratch = tempfile::tempdir().unwrap();
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        let last = open_reference_document(&window, scratch.path());

        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let seen = drive(hwnd, vec![dialog("상호 참조", move |dialog| {
            let tree = control(dialog, TREE)?;
            log.borrow_mut().push(format!("{:?} {:?}", selection(dialog, KIND, true)?, tree_outline(tree)));
            log.borrow_mut().push(rows(dialog, KIND, true)?.join("/"));
            choose(dialog, KIND, 6, true)?;
            log.borrow_mut().push(format!("{:?} {:?}", rows(dialog, CONTENT, true)?, tree_outline(tree)));
            // A heading row is not a target: 넣기 says so and the window stays.
            choose_tree_row(tree, "보통 책갈피")?;
            press_now(dialog, OK)?;
            log.borrow_mut().push(format!("{} {:?}", unsafe { IsWindowVisible(dialog) }.as_bool(), text(dialog, STATUS)?));
            choose_tree_row(tree, "갈피1")?;
            choose(dialog, CONTENT, 1, true)?;
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::InsertCrossReference));
        assert_eq!(*notes.borrow(), [
            "Some(0) [\"표\", \">표 1 표글\", \">표 2\"]",
            "표/그림/수식/각주/미주/개요/책갈피",
            "[\"책갈피가 있는 쪽 번호\", \"책갈피 이름\", \"위/아래\"] [\"책갈피\", \">보통 책갈피\", \">>갈피1\", \">블록 책갈피\"]",
            "true \"참조할 대상을 목록에서 고르세요.\"",
        ]);
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(paragraph_text(state, last), "끝 문단갈피1", "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(paragraph_text(state, last), LAST, "one undo step");
        command(hwnd, MenuCommand::Redo);
        assert_eq!(paragraph_text(state, last), "끝 문단갈피1");

        // 고치기 right before the reference.
        let target = modify_target_at(state, last, LAST.len()).expect("the 상호 참조 at the caret");
        assert_eq!(target.kind, ModifyKind::CrossReference);
        assert_eq!(state.preview.borrow().modify_data(target),
            Some(ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into(), link: false, open: 0 }));
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        drive(hwnd, vec![dialog("상호 참조 고치기", move |dialog| {
            let tree = control(dialog, TREE)?;
            log.borrow_mut().push(format!("{:?} {:?} {:?}", selection(dialog, KIND, true)?, selection(dialog, CONTENT, true)?, tree_selection(tree)));
            choose(dialog, KIND, 5, true)?;
            log.borrow_mut().push(format!("{:?} {:?}", tree_outline(tree), tree_selection(tree)));
            choose_tree_row(tree, "1.첫 제목")?;
            choose(dialog, CONTENT, 1, true)?;
            press(dialog, OK)
        })], || modify(state, hwnd));
        assert_eq!(*notes.borrow(), ["Some(6) Some(1) Some(\"갈피1\")", "[\"개요\", \">1.첫 제목\"] None"]);
        assert_eq!(paragraph_text(state, last), "끝 문단1.", "notice {:?}", state.preview.borrow().notice());
        let target = modify_target_at(state, last, LAST.len()).expect("the changed 상호 참조");
        assert!(matches!(state.preview.borrow().modify_data(target),
            Some(ModifyData::CrossReference { kind: 5, content: 1, shown, .. }) if shown == "1."));
        command(hwnd, MenuCommand::Undo);
        assert_eq!(paragraph_text(state, last), "끝 문단갈피1", "one undo step");
    });
}

/// 하이퍼링크 (Ctrl+K,H) on Hangul's own document: a web address, a place chosen in the 한글 문서
/// tree (책갈피, 개요, 표, 그림, 수식 under [현재 문서]) and an e-mail address each go in as one
/// undo step; 하이퍼링크 고치기 opens on the link's own tab with its values, changes it as one
/// undo step, and 링크 지우기 takes the link away.
#[test]
fn hyperlink_dialog_links_from_each_tab_and_modify_changes_and_removes_the_link() {
    on_worker_desktop("hyperlink_dialog_links_from_each_tab_and_modify_changes_and_removes_the_link", || {
        const DISPLAY: u16 = 1800;
        const ADDRESS: u16 = 1803;
        const STATUS: u16 = 1811;
        const REMOVE: u16 = 1812;
        const PLACES: u16 = 1821;
        const OPEN_HERE: u16 = 1827;
        const MAIL: u16 = 1831;
        const SUBJECT: u16 = 1833;
        const LAST: &str = "끝 문단";
        let scratch = tempfile::tempdir().unwrap();
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        let last = open_reference_document(&window, scratch.path());
        // The link 고치기 finds from inside the text put in after `끝 문단` (after its first
        // letter, three bytes of Hangul); the caret stays there.
        let link = || {
            if !place_caret(state, last, LAST.len() + "가".len()) {
                return None;
            }
            let target = state.preview.borrow().modify_target()?;
            (target.kind == ModifyKind::Hyperlink).then(|| state.preview.borrow().modify_data(target)).flatten().map(|data| match data {
                ModifyData::Hyperlink { text, uri } => (text, uri),
                other => panic!("not a link: {other:?}"),
            })
        };
        let undo_to_plain = || {
            command(hwnd, MenuCommand::Undo);
            assert_eq!(paragraph_text(state, last), LAST, "one undo step");
            assert!(place_caret(state, last, LAST.len()));
        };

        // 웹 주소/파일: 넣기 waits for an address.
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let seen = drive(hwnd, vec![dialog("하이퍼링크", move |dialog| {
            log.borrow_mut().push(format!("주소 {} 나무 {} 우편 {} 넣기 {}", shown(dialog, ADDRESS)?, shown(dialog, PLACES)?, shown(dialog, MAIL)?, enabled(dialog, OK)?));
            set_text(dialog, DISPLAY, "누리집")?;
            set_text(dialog, ADDRESS, "https://example.com/a")?;
            log.borrow_mut().push(format!("넣기 {}", enabled(dialog, OK)?));
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::InsertHyperlink));
        assert_eq!(*notes.borrow(), ["주소 true 나무 false 우편 false 넣기 false", "넣기 true"]);
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(paragraph_text(state, last), "끝 문단누리집", "notice {:?}", state.preview.borrow().notice());
        assert_eq!(link(), Some(("누리집".to_owned(), "https://example.com/a".to_owned())));
        undo_to_plain();

        // HWP 문서: the tree of this document; a chosen place names the link.
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let outline: Rc<RefCell<Vec<String>>> = Rc::default();
        let (log, tree_log) = (notes.clone(), outline.clone());
        drive(hwnd, vec![dialog("하이퍼링크", move |dialog| {
            click_tab(dialog, 1)?;
            let tree = control(dialog, PLACES)?;
            log.borrow_mut().push(format!("주소 {} 나무 {} 넣기 {} 열기 {}", shown(dialog, ADDRESS)?, shown(dialog, PLACES)?, enabled(dialog, OK)?, enabled(dialog, OPEN_HERE)?));
            *tree_log.borrow_mut() = tree_outline(tree);
            log.borrow_mut().push(format!("{:?} {:?}", tree_selection(tree), text(dialog, DISPLAY)?));
            // A branch is not a place: 넣기 says so and the window stays.
            choose_tree_row(tree, "개요")?;
            press_now(dialog, OK)?;
            log.borrow_mut().push(format!("{} {:?}", unsafe { IsWindowVisible(dialog) }.as_bool(), text(dialog, STATUS)?));
            choose_tree_row(tree, "갈피1")?;
            log.borrow_mut().push(text(dialog, DISPLAY)?);
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::InsertHyperlink));
        assert_eq!(*notes.borrow(), [
            "주소 false 나무 true 넣기 true 열기 false",
            "Some(\"문서의 처음\") \"문서의 처음\"",
            "true \"연결할 책갈피나 개체를 목록에서 고르세요.\"",
            "갈피1",
        ]);
        {
            let outline = outline.borrow();
            assert_eq!(outline[..4], ["[현재 문서]", ">책갈피", ">>문서의 처음", ">>갈피1"], "{outline:?}");
            // Each of the other branches, with at least one place of this document under it.
            for branch in [">개요", ">표", ">그림", ">수식"] {
                let at = outline.iter().position(|row| row == branch).unwrap_or_else(|| panic!("no {branch} in {outline:?}"));
                assert!(outline.get(at + 1).is_some_and(|row| row.starts_with(">>")), "{branch} is empty in {outline:?}");
            }
        }
        assert_eq!(link(), Some(("갈피1".to_owned(), "?갈피1;0;0;0;".to_owned())), "notice {:?}", state.preview.borrow().notice());
        undo_to_plain();

        // 전자 우편: 넣기 waits for an address.
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        drive(hwnd, vec![dialog("하이퍼링크", move |dialog| {
            click_tab(dialog, 2)?;
            log.borrow_mut().push(format!("나무 {} 우편 {} 넣기 {}", shown(dialog, PLACES)?, shown(dialog, MAIL)?, enabled(dialog, OK)?));
            set_text(dialog, DISPLAY, "우편")?;
            set_text(dialog, MAIL, "a@example.com")?;
            set_text(dialog, SUBJECT, "제목")?;
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::InsertHyperlink));
        assert_eq!(*notes.borrow(), ["나무 false 우편 true 넣기 false"]);
        let (shown_text, uri) = link().unwrap_or_else(|| panic!("no mail link; notice {:?}", state.preview.borrow().notice()));
        assert_eq!(shown_text, "우편");
        assert!(uri.starts_with("mailto") && uri.contains("a@example.com") && uri.contains("subject=제목") && uri.ends_with(";2;0;0;"), "{uri}");

        // 하이퍼링크 고치기 from inside the link: its own tab and values; 고치기 is one undo step.
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let seen = drive(hwnd, vec![dialog("하이퍼링크 고치기", move |dialog| {
            log.borrow_mut().push(format!("우편 {} {:?} {:?} {:?} 지우기 {}", shown(dialog, MAIL)?, text(dialog, DISPLAY)?, text(dialog, MAIL)?,
                text(dialog, SUBJECT)?, enabled(dialog, REMOVE)?));
            set_text(dialog, SUBJECT, "새 제목")?;
            press(dialog, OK)
        })], || modify(state, hwnd));
        assert_eq!(*notes.borrow(), ["우편 true \"우편\" \"a@example.com\" \"제목\" 지우기 true"]);
        assert!(seen[0].modal);
        assert!(link().is_some_and(|(_, uri)| uri.contains("subject=새 제목")), "{:?}; notice {:?}", link(), state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(link(), Some((shown_text, uri)), "one undo step");

        // 링크 지우기 leaves the text without its link, as one undo step.
        drive(hwnd, vec![dialog("하이퍼링크 고치기", |dialog| press(dialog, REMOVE))], || modify(state, hwnd));
        assert_eq!((link(), paragraph_text(state, last)), (None, "끝 문단우편".to_owned()));
        command(hwnd, MenuCommand::Undo);
        assert!(link().is_some(), "one undo step");
    });
}

/// 덧말 넣기 at a table cell's caret (입력 > 덧말 넣기): 넣기 waits for both texts and puts the
/// 덧말 in the cell as one undo step; 덧말 고치기 opens 덧말 편집 with its values and moves it under
/// its 본말, and 덧말 지움 leaves the 본말 as text, each as one undo step.
#[test]
fn ruby_dialog_puts_a_ruby_at_a_cell_caret_and_edits_it() {
    on_worker_desktop("ruby_dialog_puts_a_ruby_at_a_cell_caret_and_edits_it", || {
        const MAIN: u16 = 2990;
        const RUBY: u16 = 2991;
        const BELOW: u16 = 2993;
        const STYLE: u16 = 2994;
        const REMOVE: u16 = 2995;
        let scratch = tempfile::tempdir().unwrap();
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        let path = table_document(scratch.path(), "ruby.hwpx", 1, 2, &[(0, 0, "앞")]);
        state.open_document_path(hwnd, path.clone());
        // The second cell's 덧말 (본말, 덧말, 아래) and its text, read back from the saved file.
        let stored = || {
            let (reader, version, cell) = saved_cell(state, &path, 0, 1);
            let rubies: Vec<_> = reader.cell_rubies(version, cell).unwrap().into_iter().map(|(_, ruby)| (ruby.main, ruby.ruby, ruby.below)).collect();
            (rubies, reader.cell_paragraph(version, cell).unwrap().to_owned())
        };
        let ruby = |text: &str, below: bool| ("漢字".to_owned(), text.to_owned(), below);
        click_table_cell(&window, 0, 1, false);
        assert_eq!((caret_text(state), state.preview.borrow().ruby_at_caret()), (String::new(), None));
        assert_eq!(stored(), (Vec::new(), String::new()));

        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let insert = move |dialog: HWND| {
            log.borrow_mut().push(format!("{:?} {:?} 넣기 {} 스타일 {:?}", text(dialog, MAIN)?, text(dialog, RUBY)?, enabled(dialog, OK)?,
                rows(dialog, STYLE, true)?.first()));
            set_text(dialog, MAIN, "漢字")?;
            log.borrow_mut().push(format!("넣기 {}", enabled(dialog, OK)?));
            set_text(dialog, RUBY, "한자")?;
            log.borrow_mut().push(format!("넣기 {}", enabled(dialog, OK)?));
            press(dialog, OK)
        };
        let seen = drive(hwnd, vec![dialog("덧말 넣기", insert.clone())], || state.run_chrome_choice(hwnd, hwnd, POINT::default(), LIST_RUBY));
        assert_eq!(*notes.borrow(), ["\"\" \"\" 넣기 false 스타일 Some(\"(없음)\")", "넣기 false", "넣기 true"]);
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(stored(), (vec![ruby("한자", false)], String::new()), "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(stored(), (Vec::new(), String::new()), "one undo step");

        // Put in again, the caret is right after the 덧말: 덧말 고치기 (the quick menu's row) opens
        // 덧말 편집 for it.
        click_table_cell(&window, 0, 1, false);
        drive(hwnd, vec![dialog("덧말 넣기", insert)], || state.run_chrome_choice(hwnd, hwnd, POINT::default(), LIST_RUBY));
        assert_eq!(state.preview.borrow().ruby_at_caret().map(|found| found.ruby), Some("한자".to_owned()));
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        drive(hwnd, vec![dialog("덧말 편집", move |dialog| {
            log.borrow_mut().push(format!("{:?} {:?} 고치기 {} 지움 {}", text(dialog, MAIN)?, text(dialog, RUBY)?, enabled(dialog, OK)?, enabled(dialog, REMOVE)?));
            press_now(dialog, BELOW)?;
            set_text(dialog, RUBY, "한자음")?;
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::EditRuby));
        assert_eq!(*notes.borrow(), ["\"漢字\" \"한자\" 고치기 true 지움 true"]);
        assert_eq!(stored(), (vec![ruby("한자음", true)], String::new()), "notice {:?}", state.preview.borrow().notice());

        // 덧말 지움 keeps the 본말 as text.
        drive(hwnd, vec![dialog("덧말 편집", |dialog| press(dialog, REMOVE))], || command(hwnd, MenuCommand::EditRuby));
        assert_eq!(stored(), (Vec::new(), "漢字".to_owned()), "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(stored(), (vec![ruby("한자음", true)], String::new()), "지움 is one undo step");
        command(hwnd, MenuCommand::Undo);
        assert_eq!(stored(), (vec![ruby("한자", false)], String::new()), "고치기 is one undo step");
    });
}

/// 주석 모양 (각주/미주 모양): 적용 범위 is one choice for both tabs, and 새 구역으로 splits the
/// section at the caret and gives the new section the shapes, as one undo step.
#[test]
fn note_shape_dialog_applies_to_a_new_section_as_one_undo_step() {
    on_worker_desktop("note_shape_dialog_applies_to_a_new_section_as_one_undo_step", || {
        const FOOT: u16 = 4400;
        const END: u16 = 4600;
        const NUMBER: u16 = 0;
        const SCOPE: u16 = 25;
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        type_text(state, "가나다라");
        let first = Paragraph { section: 0, index: 0 };
        assert!(place_caret(state, first, "가나".len()));
        let shapes = || state.preview.borrow().note_shapes().expect("the caret section's shapes");
        let (footnote, endnote, section, sections) = shapes();
        assert_eq!((section, sections), (0, 1));

        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let seen = drive(hwnd, vec![dialog("주석 모양", move |dialog| {
            log.borrow_mut().push(format!("{:?} {:?}", rows(dialog, FOOT + SCOPE, true)?, selection(dialog, FOOT + SCOPE, true)?));
            log.borrow_mut().push(format!("각주 {} 미주 {}", shown(dialog, FOOT + NUMBER)?, shown(dialog, END + NUMBER)?));
            // 미주 모양's tab, a new 번호 모양 there, and 새 구역으로 chosen on it.
            click_tab(dialog, 1)?;
            log.borrow_mut().push(format!("각주 {} 미주 {}", shown(dialog, FOOT + NUMBER)?, shown(dialog, END + NUMBER)?));
            choose(dialog, END + NUMBER, 1, true)?;
            choose(dialog, END + SCOPE, 1, true)?;
            // The other tab shows the same 적용 범위; its 번호 모양 changes too.
            click_tab(dialog, 0)?;
            log.borrow_mut().push(format!("{:?}", selection(dialog, FOOT + SCOPE, true)?));
            choose(dialog, FOOT + NUMBER, 2, true)?;
            press(dialog, OK)
        })], || command(hwnd, MenuCommand::NoteShape));
        assert_eq!(*notes.borrow(), ["[\"문서 전체\", \"새 구역으로\"] Some(0)", "각주 true 미주 false", "각주 false 미주 true", "Some(1)"]);
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(state.preview.borrow().notice(), Some("새 구역에 주석 모양을 적용했습니다."));
        let (new_footnote, new_endnote, section, sections) = shapes();
        assert_eq!((section, sections), (1, 2), "the caret is in the new section");
        assert_eq!(new_footnote.number_format, crate::note_shape_dialog::shape_of(2, None).0);
        assert_eq!(new_endnote.number_format, crate::note_shape_dialog::shape_of(1, None).0);
        assert_ne!((new_footnote.number_format, new_endnote.number_format), (footnote.number_format, endnote.number_format));
        assert_eq!(caret_text(state), "다라");
        // The first section keeps its text before the caret and its shapes.
        assert_eq!((paragraph_text(state, first), shapes()), ("가나".to_owned(), (footnote.clone(), endnote.clone(), 0, 2)));
        command(hwnd, MenuCommand::Undo);
        assert_eq!((paragraph_text(state, first), shapes()), ("가나다라".to_owned(), (footnote, endnote, 0, 1)), "one undo step");
    });
}

/// 고치기 on a 날짜/시간 코드 opens 날짜/시간 on the code's row with 코드로 넣기; another row changes
/// the code and 문자열로 넣기 leaves the date as text, each as one undo step.
#[test]
fn modify_opens_the_date_window_for_a_date_code() {
    on_worker_desktop("modify_opens_the_date_window_for_a_date_code", || {
        use crate::field_input_dialog::DATE_FORMATS;
        const ROWS: u16 = 611;
        const AS_TEXT: u16 = 612;
        const AS_CODE: u16 = 613;
        const SHOWN: &str = "앞 2026년 12월 14일";
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        let paragraph = Paragraph { section: 0, index: 0 };
        type_text(state, "앞 ");
        let (first_command, first_format) = DATE_FORMATS[0];
        let code = FieldInputSpec::Date { command: first_command.into(), format: first_format.into(), shown: SHOWN["앞 ".len()..].into() };
        state.preview.borrow_mut().insert_field_input(&code, false).unwrap();
        // The command of the 날짜/시간 코드 right after `앞 `, with the caret left before it.
        let code_command = || {
            let target = modify_target_at(state, paragraph, "앞 ".len()).filter(|target| target.kind == ModifyKind::FieldInput)?;
            match state.preview.borrow().modify_data(target) {
                Some(ModifyData::Field { field: FieldInputSpec::Date { command, .. }, .. }) => Some(command),
                _ => None,
            }
        };
        assert_eq!((code_command().as_deref(), paragraph_text(state, paragraph).as_str()), (Some(first_command), SHOWN));

        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        fn checked(dialog: HWND, id: u16) -> bool {
            unsafe { windows::Win32::UI::Controls::IsDlgButtonChecked(dialog, i32::from(id)) == 1 }
        }
        assert!(code_command().is_some());
        let seen = drive(hwnd, vec![dialog("날짜/시간", move |dialog| {
            log.borrow_mut().push(format!("{} rows, row {:?}, 코드 {} 문자열 {}", rows(dialog, ROWS, false)?.len(), selection(dialog, ROWS, false)?,
                checked(dialog, AS_CODE), checked(dialog, AS_TEXT)));
            choose(dialog, ROWS, 1, false)?;
            press(dialog, OK)
        })], || modify(state, hwnd));
        assert_eq!(*notes.borrow(), [format!("{} rows, row Some(0), 코드 true 문자열 false", DATE_FORMATS.len())]);
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(code_command().as_deref(), Some(DATE_FORMATS[1].0), "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!((code_command().as_deref(), paragraph_text(state, paragraph).as_str()), (Some(first_command), SHOWN), "one undo step");

        // 문자열로 넣기: the code becomes today's date as plain text.
        assert!(code_command().is_some());
        drive(hwnd, vec![dialog("날짜/시간", |dialog| {
            let _ = unsafe { windows::Win32::UI::Controls::CheckRadioButton(dialog, i32::from(AS_TEXT), i32::from(AS_CODE), i32::from(AS_TEXT)) };
            press(dialog, OK)
        })], || modify(state, hwnd));
        assert_eq!(code_command(), None, "no code is left; notice {:?}", state.preview.borrow().notice());
        let today = paragraph_text(state, paragraph);
        assert!(today.starts_with("앞 ") && today.ends_with('일') && today.contains('년'), "{today}");
        command(hwnd, MenuCommand::Undo);
        assert_eq!((code_command().as_deref(), paragraph_text(state, paragraph).as_str()), (Some(first_command), SHOWN), "one undo step");
    });
}

/// 고치기 on a 문서 요약 field opens 필드 입력 고치기 on its entry; another entry changes the field
/// as one undo step.
#[test]
fn modify_opens_field_input_for_a_summary_field() {
    on_worker_desktop("modify_opens_field_input_for_a_summary_field", || {
        use crate::field_input_dialog::SUMMARY;
        const SUMMARY_LIST: u16 = 2621;
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        let paragraph = Paragraph { section: 0, index: 0 };
        type_text(state, "앞 ");
        let summary = FieldInputSpec::Summary { command: SUMMARY[0].1.into(), shown: "요약".into() };
        state.preview.borrow_mut().insert_field_input(&summary, false).unwrap();
        // The command of the 문서 요약 field right after `앞 `, with the caret left before it.
        let field_command = || {
            let target = modify_target_at(state, paragraph, "앞 ".len()).filter(|target| target.kind == ModifyKind::FieldInput)?;
            match state.preview.borrow().modify_data(target) {
                Some(ModifyData::Field { field: FieldInputSpec::Summary { command, .. }, .. }) => Some(command),
                _ => None,
            }
        };
        assert_eq!(field_command().as_deref(), Some(SUMMARY[0].1));

        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let log = notes.clone();
        let seen = drive(hwnd, vec![dialog("필드 입력 고치기", move |dialog| {
            log.borrow_mut().push(format!("{:?} {:?}", rows(dialog, SUMMARY_LIST, false)?, selection(dialog, SUMMARY_LIST, false)?));
            choose(dialog, SUMMARY_LIST, 2, false)?;
            press(dialog, OK)
        })], || modify(state, hwnd));
        assert_eq!(*notes.borrow(), [format!("{:?} Some(0)", SUMMARY.map(|(label, _)| label))]);
        assert!(seen[0].modal);
        assert_eq!(unsafe { GetFocus() }, hwnd);
        assert_eq!(field_command().as_deref(), Some(SUMMARY[2].1), "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(field_command().as_deref(), Some(SUMMARY[0].1), "one undo step");
    });
}

/// What a context menu step read: each row's label and whether it can be chosen.
fn menu_rows(menu: HMENU) -> Vec<(String, bool)> {
    const GREYED: u32 = 0x3;
    (0..unsafe { GetMenuItemCount(Some(menu)) }.max(0) as u32).filter_map(|position| {
        let mut units = [0u16; 128];
        let length = unsafe { GetMenuStringW(menu, position, Some(&mut units), MF_BYPOSITION) }.max(0) as usize;
        let state = unsafe { GetMenuState(menu, position, MF_BYPOSITION) };
        (length > 0).then(|| (String::from_utf16_lossy(&units[..length]), state & GREYED == 0))
    }).collect()
}

/// The answers for one 글자 바꾸기 from an edit box's context menu: `prepare` the box's edit
/// control `edit_id` and open its menu from the keyboard, choose the row with `mnemonic`, press
/// 바꾸기 in `conversion`, then read the box's text and block into `notes` and close the box with
/// 확인 (Enter).
fn conversion_steps(
    title: &'static str, edit_id: u16, prepare: fn(HWND) -> Outcome, mnemonic: char, conversion: &'static str, notes: &Rc<RefCell<Vec<String>>>,
) -> Vec<Step> {
    const EM_GETSEL: u32 = 0x00B0;
    let (menu_log, box_log) = (notes.clone(), notes.clone());
    vec![
        dialog(title, move |dialog| {
            let edit = usable(dialog, edit_id)?;
            prepare(edit)?;
            // The menu key: WM_CONTEXTMENU from the keyboard opens the menu at the caret.
            unsafe { PostMessageW(Some(edit), WM_CONTEXTMENU, WPARAM(edit.0 as usize), LPARAM(-1)) }.map_err(|error| error.to_string())
        }),
        Step::Menu(Box::new(move |owner, menu| {
            menu_log.borrow_mut().push(format!("{:?}", menu_rows(menu)));
            unsafe { PostMessageW(Some(owner), WM_CHAR, WPARAM(mnemonic as usize), LPARAM(1)) }.map_err(|error| error.to_string())
        })),
        dialog(conversion, |dialog| press(dialog, OK)),
        dialog(title, move |dialog| {
            let edit = usable(dialog, edit_id)?;
            let (mut start, mut end) = (0u32, 0u32);
            send(edit, EM_GETSEL, (&mut start as *mut u32) as usize, (&mut end as *mut u32) as isize);
            box_log.borrow_mut().push(format!("{:?} {start}..{end}", window_text(edit)));
            unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(usize::from(OK)), LPARAM(0)) }.map_err(|error| error.to_string())
        }),
    ]
}

/// The edit boxes' context menu with a block chosen and nothing to undo.
const MENU_WITH_BLOCK: &str = "[(\"되돌리기(&U)\", false), (\"오려 두기(&T)\", true), (\"복사하기(&C)\", true), (\"붙이기(&P)\", true), \
    (\"지우기(&D)\", true), (\"모두 선택(&A)\", true), (\"한자로 바꾸기(&H)...\\tF9\", true), (\"한글로 바꾸기(&K)...\\tAlt+F9\", true), \
    (\"대문자/소문자 바꾸기(&L)...\", true), (\"전각/반각 바꾸기(&W)...\", true), \
    (\"일어 바꾸기(&J)...\", true), (\"간체/번체 바꾸기(&S)...\\tAlt+Shift+F9\", true)]";

/// The 머리말 box's menu: the same, then 글자 겹치기 and 숨은 설명 after a separator.
const HEADER_MENU_WITH_BLOCK: &str = "[(\"되돌리기(&U)\", false), (\"오려 두기(&T)\", true), (\"복사하기(&C)\", true), (\"붙이기(&P)\", true), \
    (\"지우기(&D)\", true), (\"모두 선택(&A)\", true), (\"한자로 바꾸기(&H)...\\tF9\", true), (\"한글로 바꾸기(&K)...\\tAlt+F9\", true), \
    (\"대문자/소문자 바꾸기(&L)...\", true), (\"전각/반각 바꾸기(&W)...\", true), \
    (\"일어 바꾸기(&J)...\", true), (\"간체/번체 바꾸기(&S)...\\tAlt+Shift+F9\", true), (\"글자 겹치기(&O)...\", true), (\"숨은 설명(&M)\", true)]";

/// The 머리말 box laid over the page: its context menu offers 글자 바꾸기 on the box's block, the
/// box stays open behind the menu and the 바꾸기 window, and what it then applies is one undo step.
#[test]
fn header_box_context_menu_converts_its_block_as_one_undo_step() {
    on_worker_desktop("header_box_context_menu_converts_its_block_as_one_undo_step", || {
        use jueony_editor_native::HeaderFooterTemplate;
        const EM_SETSEL: u32 = 0x00B1;
        let window = editor_window(false);
        let (hwnd, state) = (window.hwnd, &window.state);
        {
            let mut preview = state.preview.borrow_mut();
            let target = preview.header_footer_target();
            preview.create_header_footer(target, HeaderFooterKind::Header, HeaderFooterPages::All, HeaderFooterTemplate::Empty).unwrap();
            let (version, address, original) = preview.header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap();
            assert_eq!(preview.apply_header_footer_text(version, address, &original, "head abc"), Ok(true));
        }
        state.refresh_file_view(hwnd);
        window.draw_initial_frame().unwrap();
        let header = || state.preview.borrow().header_footer_for_edit(HeaderFooterKind::Header).unwrap().unwrap().2;
        assert_eq!(header(), "head abc");
        assert!(state.header_band_screen_rect(hwnd, false).is_some(), "a one-line 머리말 is edited on the page");

        fn choose_block(edit: HWND) -> Outcome {
            if window_text(edit) != "head abc" {
                return Err(format!("the box opened with {:?}", window_text(edit)));
            }
            send(edit, EM_SETSEL, 5, 8);
            Ok(())
        }
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        // The box has no title; its edit control is 100.
        let seen = drive(hwnd, conversion_steps("", 100, choose_block, 'l', "대문자/소문자 바꾸기", &notes), || command(hwnd, MenuCommand::EditHeader));
        assert_eq!(*notes.borrow(), [HEADER_MENU_WITH_BLOCK, "\"head ABC\" 5..8"]);
        assert_eq!(seen.iter().map(|seen| seen.title.as_str()).collect::<Vec<_>>(), ["", "대문자/소문자 바꾸기", ""]);
        assert_eq!(header(), "head ABC", "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(header(), "head abc", "one undo step");
    });
}

/// The 글상자 edit window (story_dialog): the same context menu on its edit box; 일어 바꾸기 turns
/// the block's ひらがな into カタカナ, and 확인 applies the box's text as one undo step.
#[test]
fn text_box_edit_window_context_menu_converts_its_block_as_one_undo_step() {
    on_worker_desktop("text_box_edit_window_context_menu_converts_its_block_as_one_undo_step", || {
        const EM_SETSEL: u32 = 0x00B1;
        const TITLE: &str = "글상자 마지막 문단 편집";
        let window = editor_window(true);
        let (hwnd, state) = (window.hwnd, &window.state);
        state.preview.borrow_mut().insert_drawn_text_box((120.0, 160.0), (320.0, 240.0)).unwrap();
        state.refresh_file_view(hwnd);
        // The UTF-16 length of the text in the page's one text box: of the chosen box's text, or
        // else of the runs the page drew for it.
        let units = || {
            let preview = state.preview.borrow();
            preview.selected_text_box_for_edit().ok().map(|capture| capture.original.encode_utf16().count() as u32)
                .or_else(|| preview.page()?.text_boxes.first()?.story_runs.map(|runs| runs.utf16_len))
        };
        assert_eq!(units(), Some(0));

        fn type_and_choose(edit: HWND) -> Outcome {
            let wide: Vec<u16> = "ひらがな box".encode_utf16().chain([0]).collect();
            unsafe { SetWindowTextW(edit, PCWSTR(wide.as_ptr())) }.map_err(|error| error.to_string())?;
            send(edit, EM_SETSEL, 0, 4);
            Ok(())
        }
        let notes: Rc<RefCell<Vec<String>>> = Rc::default();
        let seen = drive(hwnd, conversion_steps(TITLE, crate::story_dialog::EDIT, type_and_choose, 'j', "일어 바꾸기", &notes),
            || command(hwnd, MenuCommand::EditTextBox));
        assert_eq!(*notes.borrow(), [MENU_WITH_BLOCK, "\"ヒラガナ box\" 0..4"]);
        assert_eq!(seen.iter().map(|seen| seen.title.as_str()).collect::<Vec<_>>(), [TITLE, "일어 바꾸기", TITLE]);
        assert_eq!(units(), Some("ヒラガナ box".encode_utf16().count() as u32), "notice {:?}", state.preview.borrow().notice());
        command(hwnd, MenuCommand::Undo);
        assert_eq!(units(), Some(0), "one undo step");
    });
}
