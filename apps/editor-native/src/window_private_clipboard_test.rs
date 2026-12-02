use super::*;
use crate::clipboard::{PasteInput, WindowsClipboard};
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::core::{BOOL, PWSTR};

const STATION: &str = "JUEONY_CLIP_TEST_STATION";
const EXCHANGE: &str = "JUEONY_CLIP_TEST_EXCHANGE";
const BODY_PAYLOAD: &str = "교환🚀";
const CELL_PAYLOAD: &str = "셀 교환🧩";
const RICH_PAYLOAD: &str = "가🚀나";
const EDITOR: &str = "window::body_span_paste_test::private_clipboard::native_private_clipboard_editor";
const PEER: &str = "window::body_span_paste_test::private_clipboard::native_private_clipboard_peer";

windows::core::link!("user32.dll" "system" fn CreateWindowStationW(name: PCWSTR, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
windows::core::link!("user32.dll" "system" fn SetProcessWindowStation(station: HANDLE) -> BOOL);
windows::core::link!("user32.dll" "system" fn GetProcessWindowStation() -> HANDLE);
windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR, mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
windows::core::link!("user32.dll" "system" fn GetUserObjectInformationW(object: HANDLE, index: i32, buffer: *mut c_void, length: u32, required: *mut u32) -> BOOL);
windows::core::link!("user32.dll" "system" fn GetClipboardOwner() -> HWND);
windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
windows::core::link!("kernel32.dll" "system" fn WaitForSingleObject(handle: HANDLE, timeout: u32) -> u32);
windows::core::link!("kernel32.dll" "system" fn TerminateProcess(handle: HANDLE, code: u32) -> BOOL);
windows::core::link!("kernel32.dll" "system" fn GetExitCodeProcess(handle: HANDLE, code: *mut u32) -> BOOL);
windows::core::link!("kernel32.dll" "system" fn CreateProcessW(
    application: PCWSTR, command: PWSTR, process_attributes: *const c_void,
    thread_attributes: *const c_void, inherit: BOOL, flags: u32,
    environment: *const c_void, working_directory: PCWSTR, startup: *const StartupInfo,
    process: *mut ProcessInfo,
) -> BOOL);

#[repr(C)]
#[derive(Default)]
struct StartupInfo {
    size: u32,
    reserved: PWSTR,
    desktop: PWSTR,
    title: PWSTR,
    position: [u32; 2],
    size_pixels: [u32; 2],
    character_cells: [u32; 2],
    fill: u32,
    flags: u32,
    show: u16,
    reserved_bytes: u16,
    reserved_data: *mut u8,
    standard_handles: [HANDLE; 3],
}

#[repr(C)]
#[derive(Default)]
struct ProcessInfo {
    process: HANDLE,
    thread: HANDLE,
    process_id: u32,
    thread_id: u32,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn object_name(object: HANDLE) -> String {
    let mut name = [0u16; 256];
    let mut required = 0;
    assert!(unsafe { GetUserObjectInformationW(object, 2, name.as_mut_ptr().cast(), 512, &mut required) }.as_bool(), "{}", Error::from_thread());
    String::from_utf16(&name[..name.iter().position(|&unit| unit == 0).unwrap()]).unwrap()
}

fn verify_desktop(station: &str) {
    let current = unsafe { GetProcessWindowStation() };
    assert_eq!(object_name(current), station);
    // UOI_FLAGS returns USEROBJECTFLAGS. WSF_VISIBLE marks an interactive station.
    let mut flags = [0u32; 3];
    let mut required = 0;
    assert!(unsafe { GetUserObjectInformationW(current, 1, flags.as_mut_ptr().cast(), 12, &mut required) }.as_bool());
    assert_eq!(flags[2] & 1, 0, "the clipboard station must be noninteractive");
    assert_eq!(object_name(unsafe { GetThreadDesktop(GetCurrentThreadId()) }), "Exchange");
}

fn wait_for(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !path.is_file() {
        assert!(Instant::now() < deadline, "timed out waiting for {}", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

struct PeerProcess(HANDLE, u32);

impl PeerProcess {
    fn wait_success(&self, timeout_ms: u32) {
        assert_eq!(unsafe { WaitForSingleObject(self.0, timeout_ms) }, 0, "child {} did not finish", self.1);
        let mut code = 1;
        assert!(unsafe { GetExitCodeProcess(self.0, &mut code) }.as_bool());
        assert_eq!(code, 0, "child {} failed", self.1);
    }
}

impl Drop for PeerProcess {
    fn drop(&mut self) {
        unsafe {
            if WaitForSingleObject(self.0, 0) != 0 {
                if TerminateProcess(self.0, 1).as_bool() {
                    let _ = WaitForSingleObject(self.0, 5_000);
                }
            }
            let _ = CloseHandle(self.0);
        }
    }
}

fn start_desktop_test(desktop: &str, arguments: &str, directory: Option<&Path>, flags: u32) -> PeerProcess {
    let exe = std::env::current_exe().unwrap();
    let path = wide(exe.to_str().unwrap());
    let mut command = wide(&format!("\"{}\" {arguments}", exe.display()));
    let directory = directory.map(|path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>());
    let mut desktop = wide(desktop);
    let startup = StartupInfo {
        size: size_of::<StartupInfo>() as u32, desktop: PWSTR(desktop.as_mut_ptr()), ..Default::default()
    };
    let mut process = ProcessInfo::default();
    unsafe {
        assert!(CreateProcessW(PCWSTR(path.as_ptr()), PWSTR(command.as_mut_ptr()), std::ptr::null(),
            std::ptr::null(), BOOL(0), flags, std::ptr::null(),
            directory.as_ref().map_or(PCWSTR::null(), |path| PCWSTR(path.as_ptr())), &startup, &mut process).as_bool(),
            "{}", Error::from_thread());
        CloseHandle(process.thread).unwrap();
    }
    PeerProcess(process.process, process.process_id)
}

fn start_peer(station: &str) -> PeerProcess {
    start_desktop_test(&format!("{station}\\Exchange"), &format!("--exact {PEER} --ignored --nocapture --test-threads=1"), None, 0)
}

/// The full startup-desktop name, or the name used by this thread when checking a child.
pub(in crate::window) fn desktop_path(desktop: Option<HANDLE>) -> String {
    let desktop = desktop.unwrap_or_else(|| unsafe { GetThreadDesktop(GetCurrentThreadId()) });
    format!("{}\\{}", object_name(unsafe { GetProcessWindowStation() }), object_name(desktop))
}

/// Starts libtest on this desktop before Shell initialization. No console output or handles are inherited.
pub(in crate::window) fn run_exact_on_startup_desktop(desktop: &str, test: &str, directory: &Path) -> u32 {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let child = start_desktop_test(desktop, &format!("--exact {test} --test-threads=1"), Some(directory), CREATE_NO_WINDOW);
    child.wait_success(35_000);
    child.1
}

#[test]
#[ignore = "requires a private Win32 window station"]
fn native_private_clipboard_roundtrip() {
    let folder = tempfile::tempdir().unwrap();
    let station = format!("JueonyClipboard-{}", std::process::id());
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", EDITOR, "--ignored", "--nocapture", "--test-threads=1"])
        .env(STATION, station).env(EXCHANGE, folder.path()).output().unwrap();
    print!("{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
#[ignore = "worker for the private clipboard roundtrip"]
fn native_private_clipboard_editor() {
    let station = enter_private_clipboard_station();
    let folder = std::path::PathBuf::from(std::env::var_os(EXCHANGE).unwrap());
    exercise_text_clipboard(&station, &folder);
}

pub(in crate::window) fn enter_private_clipboard_station() -> String {
    let station = std::env::var(STATION).unwrap();
    assert!(station.strip_prefix("JueonyClipboard-").is_some_and(|id| id.parse::<u32>().is_ok()));
    let name = wide(&station);
    let desktop = wide("Exchange");
    // This dedicated worker never touches a clipboard before checking its station.
    const CWF_CREATE_ONLY: u32 = 1;
    let object = unsafe { CreateWindowStationW(PCWSTR(name.as_ptr()), CWF_CREATE_ONLY, 0x000f_037f, std::ptr::null()) };
    assert!(!object.is_invalid(), "CreateWindowStationW: {}", Error::from_thread());
    assert!(unsafe { SetProcessWindowStation(object) }.as_bool(), "{}", Error::from_thread());
    let desktop = unsafe { CreateDesktopW(PCWSTR(desktop.as_ptr()), PCWSTR::null(), std::ptr::null(), 0, 0x0087, std::ptr::null()) };
    assert!(!desktop.is_invalid(), "{}", Error::from_thread());
    assert!(unsafe { SetThreadDesktop(desktop) }.as_bool(), "{}", Error::from_thread());
    verify_desktop(&station);
    station
}

fn exercise_text_clipboard(station: &str, folder: &Path) {
    use jueony_editor_native::{CellTextPosition, CellTextRange, DocumentSourceLocation, ReplaceCellText};

    let peer = start_peer(station);
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(folder.to_owned()));
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    let mut editor = open();
    let original = ["앞🙂", "중간 한글", "끝뒤"];
    let blank = editor.create_document().unwrap();
    let body = editor.paste_body(blank, at(0, 0), at(0, 0), &original.join("\n")).unwrap().version;
    let blank = editor.create_document().unwrap();
    let table = editor.insert_table(blank, at(0, 0), 1, 2).unwrap();
    let cells: Vec<_> = editor.source_locations(table).unwrap().filter_map(|source| match source {
        DocumentSourceLocation::Cell(cell) => Some(cell),
        _ => None,
    }).collect();
    let [cell, neighbor] = cells.as_slice() else { panic!("exactly two direct editable cells are required") };
    let (cell, neighbor) = (*cell, *neighbor);
    assert_eq!((cell.table, cell.row, cell.column), (neighbor.table, 0, 0));
    assert_eq!((neighbor.row, neighbor.column), (0, 1));
    let table = editor.replace_cell_text(ReplaceCellText {
        version: table, range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "한🙂글",
    }).unwrap().version;
    let pristine_neighbor = "이웃 셀🧪";
    let table = editor.replace_cell_text(ReplaceCellText {
        version: table, range: CellTextRange { paragraph: neighbor, bytes: 0..0 }, replacement: pristine_neighbor,
    }).unwrap().version;

    let command = |command: MenuCommand| unsafe {
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
    };
    let current = || state.preview.borrow().document_version();
    let select_last = |key: &str, payload: &str| {
        for _ in payload.chars() {
            window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, true);
        }
        let preview = state.preview.borrow();
        let selection = preview.text_snapshot().unwrap();
        let anchor = selection.anchor.expect("the pasted payload must have a selection anchor");
        let range = selection.caret.min(anchor)..selection.caret.max(anchor);
        assert_eq!(selection.text.get(range), Some(payload), "{key}: exact payload selection before copy and cut");
    };
    let saved_copy = |editor: &mut Jueony, format: DocumentFormat, name: &str| {
        let bytes = {
            let preview = state.preview.borrow();
            preview.reference_editor().encode_document(preview.document_version(), format).unwrap()
        };
        let path = folder.join(name);
        std::fs::write(&path, &bytes).unwrap();
        editor.open_file(path).unwrap()
    };

    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let key = format!("body-{extension}");
        let path = folder.join(format!("{key}.{extension}"));
        let bytes = editor.encode_document(body, format).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        state.open_document_path(hwnd, path.clone());
        let start = editor.caret_rect(reopened, at(0, "앞".len())).unwrap();
        let end = editor.caret_rect(reopened, at(2, "끝".len())).unwrap();
        {
            let mut preview = state.preview.borrow_mut();
            let drag = preview.begin_text_drag(end.x, end.y + end.height / 2.0).unwrap();
            assert!(preview.extend_text_drag(drag, start.x, start.y + start.height / 2.0));
            assert!(preview.has_body_span());
            state.sync_active_tsf(&mut preview);
        }
        let baseline = current();
        wait_for(&exchange_marker(folder, &key, "ready"));
        command(MenuCommand::Paste);
        let pasted = current();
        assert_eq!(pasted.revision, baseline.revision + 1, "{key}: {:?}", state.preview.borrow().notice());
        let saved = saved_copy(&mut editor, format, &format!("{key}-pasted.{extension}"));
        assert_eq!(editor.paragraph(saved, at(0, 0).paragraph), Ok("앞교환🚀뒤"));
        assert!(editor.paragraph(saved, at(1, 0).paragraph).is_err());
        select_last(&key, BODY_PAYLOAD);
        copy_and_cut_roundtrip(folder, &key, hwnd, &command, &current);
        let saved = saved_copy(&mut editor, format, &format!("{key}-cut.{extension}"));
        assert_eq!(editor.paragraph(saved, at(0, 0).paragraph), Ok("앞뒤"));
        command(MenuCommand::Undo);
        let saved = saved_copy(&mut editor, format, &format!("{key}-undo-cut.{extension}"));
        assert_eq!(editor.paragraph(saved, at(0, 0).paragraph), Ok("앞교환🚀뒤"));
        command(MenuCommand::Undo);
        let saved = saved_copy(&mut editor, format, &format!("{key}-undo-paste.{extension}"));
        for (index, value) in original.iter().enumerate() {
            assert_eq!(editor.paragraph(saved, at(index, 0).paragraph), Ok(*value));
        }
        assert!(editor.paragraph(saved, at(original.len(), 0).paragraph).is_err());
        let undone = current();
        command(MenuCommand::Undo);
        assert_eq!(current(), undone, "copy must not add an Undo step");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);

        // The other process now owns HTML Format and CF_UNICODETEXT with the
        // same text. Only choosing HTML can yield a bold rocket after reopen.
        {
            let mut preview = state.preview.borrow_mut();
            preview.return_from_story(at(0, original[0].len()));
            state.sync_active_tsf(&mut preview);
        }
        select_last(&key, "🙂");
        wait_for(&exchange_marker(folder, &key, "html-ready"));
        assert_ne!(unsafe { GetClipboardOwner() }, hwnd);
        let before_html = current();
        command(MenuCommand::Paste);
        assert_eq!(current().revision, before_html.revision + 1, "{key}: {:?}", state.preview.borrow().notice());
        let rich = saved_copy(&mut editor, format, &format!("{key}-html-pasted.{extension}"));
        assert_eq!(editor.paragraph(rich, at(0, 0).paragraph), Ok("앞가🚀나"));
        use jueony_editor_native::FontWeight::{Bold, Regular};
        for (prefix, expected) in [("", Regular), ("앞", Regular), ("앞가", Bold), ("앞가🚀", Regular)] {
            assert_eq!(editor.body_character_format_at(rich, at(0, prefix.len())).unwrap().weight, expected);
        }
        command(MenuCommand::Undo);
        let restored = saved_copy(&mut editor, format, &format!("{key}-html-undone.{extension}"));
        for (index, expected) in original.iter().enumerate() {
            assert_eq!(editor.paragraph(restored, at(index, 0).paragraph), Ok(*expected));
        }
        assert_eq!(editor.body_character_format_at(restored, at(0, "앞".len())).unwrap().weight, Regular);
        let undone = current();
        command(MenuCommand::Undo);
        assert_eq!(current(), undone);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        std::fs::write(exchange_marker(folder, &key, "html-verified"), []).unwrap();
        println!("{extension}: peer HTML Format paste preserved mixed weights after reopen and one Undo");

        let key = format!("cell-{extension}");
        let path = folder.join(format!("{key}.{extension}"));
        let bytes = editor.encode_document(table, format).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        state.open_document_path(hwnd, path.clone());
        let at_cell = |byte| editor.cell_caret_rect(reopened, CellTextPosition { paragraph: cell, byte }).unwrap();
        let (start, end) = (at_cell("한".len()), at_cell("한🙂".len()));
        {
            let mut preview = state.preview.borrow_mut();
            let drag = preview.begin_text_drag(end.x, end.y + end.height / 2.0).unwrap();
            assert!(preview.extend_text_drag(drag, start.x, start.y + start.height / 2.0));
            let selected = preview.text_snapshot().unwrap();
            assert_eq!((selected.paragraph, selected.caret, selected.anchor),
                (DocumentSourceLocation::Cell(cell), "한".len(), Some("한🙂".len())));
            state.sync_active_tsf(&mut preview);
        }
        let baseline = current();
        wait_for(&exchange_marker(folder, &key, "ready"));
        command(MenuCommand::Paste);
        let pasted = current();
        assert_eq!(pasted.revision, baseline.revision + 1, "{key}: {:?}", state.preview.borrow().notice());
        let check_cell = |editor: &mut Jueony, step: &str, expected| {
            let saved = saved_copy(editor, format, &format!("{key}-{step}.{extension}"));
            assert_eq!(editor.cell_paragraph(saved, cell), Ok(expected));
            assert_eq!(editor.cell_paragraph(saved, neighbor), Ok(pristine_neighbor), "{key}/{step}: sibling cell");
        };
        check_cell(&mut editor, "pasted", "한셀 교환🧩글");
        select_last(&key, CELL_PAYLOAD);
        copy_and_cut_roundtrip(folder, &key, hwnd, &command, &current);
        check_cell(&mut editor, "cut", "한글");
        command(MenuCommand::Undo);
        check_cell(&mut editor, "undo-cut", "한셀 교환🧩글");
        command(MenuCommand::Undo);
        check_cell(&mut editor, "undo-paste", "한🙂글");
        let undone = current();
        command(MenuCommand::Undo);
        assert_eq!(current(), undone);
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        println!("{extension}: independent clipboard peer, body span and direct cell paste, Unicode copy, Unicode/HTML cut, independent Undo and original file protection");
    }
    peer.wait_success(5_000);
    #[cfg(feature = "model-loopback-tests")]
    super::super::window_model_agent_test::verify_private_failure_copy(hwnd);
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

fn exchange_marker(folder: &Path, key: &str, stage: &str) -> PathBuf {
    folder.join(format!("{key}.{stage}"))
}

fn copy_and_cut_roundtrip(
    folder: &Path, key: &str, hwnd: HWND,
    command: &impl Fn(MenuCommand), current: &impl Fn() -> jueony_editor_native::DocumentVersion,
) {
    let before = current();
    command(MenuCommand::Copy);
    assert_eq!(current(), before);
    assert_eq!(unsafe { GetClipboardOwner() }, hwnd);
    std::fs::write(exchange_marker(folder, key, "copied"), []).unwrap();
    wait_for(&exchange_marker(folder, key, "copy-verified"));

    command(MenuCommand::Cut);
    assert_eq!(current().revision, before.revision + 1);
    assert_eq!(unsafe { GetClipboardOwner() }, hwnd);
    std::fs::write(exchange_marker(folder, key, "cut"), []).unwrap();
    wait_for(&exchange_marker(folder, key, "cut-verified"));
}

#[test]
#[ignore = "second GUI process for the private clipboard roundtrip"]
fn native_private_clipboard_peer() {
    let station = std::env::var(STATION).unwrap();
    let folder = std::path::PathBuf::from(std::env::var_os(EXCHANGE).unwrap());
    verify_desktop(&station);
    let owner = FocusPeer(unsafe {
        CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Clipboard exchange peer"),
            WS_OVERLAPPEDWINDOW, 0, 0, 200, 100, None, None, None, None)
    }.unwrap());
    let mut clipboard = WindowsClipboard(owner.0);
    for extension in ["hwp", "hwpx"] {
        for (scope, payload) in [("body", BODY_PAYLOAD), ("cell", CELL_PAYLOAD)] {
            let key = format!("{scope}-{extension}");
            clipboard.write(payload).unwrap();
            std::fs::write(exchange_marker(&folder, &key, "ready"), []).unwrap();
            wait_for(&exchange_marker(&folder, &key, "copied"));
            assert_ne!(unsafe { GetClipboardOwner() }, owner.0);
            assert_eq!(clipboard.read().unwrap().as_deref(), Some(payload));
            std::fs::write(exchange_marker(&folder, &key, "copy-verified"), []).unwrap();
            wait_for(&exchange_marker(&folder, &key, "cut"));
            assert_ne!(unsafe { GetClipboardOwner() }, owner.0);
            assert_eq!(clipboard.read().unwrap().as_deref(), Some(payload));
            let PasteInput::Html(runs) = clipboard.read_paste().unwrap() else {
                panic!("cut publishes a Confirmed HTML Format alongside CF_UNICODETEXT");
            };
            assert_eq!(runs, vec![(payload.to_owned(), false)]);
            std::fs::write(exchange_marker(&folder, &key, "cut-verified"), []).unwrap();
            if scope == "body" {
                let bold = "가".len().."가🚀".len();
                clipboard.write_confirmed_text_cut(RICH_PAYLOAD, &[bold]).unwrap();
                assert_eq!(unsafe { GetClipboardOwner() }, owner.0);
                std::fs::write(exchange_marker(&folder, &key, "html-ready"), []).unwrap();
                wait_for(&exchange_marker(&folder, &key, "html-verified"));
            }
        }
    }
}
