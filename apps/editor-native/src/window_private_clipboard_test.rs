use super::*;
use crate::clipboard::WindowsClipboard;
use std::ffi::c_void;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::core::{BOOL, PWSTR};

const STATION: &str = "JUEONY_CLIP_TEST_STATION";
const EXCHANGE: &str = "JUEONY_CLIP_TEST_EXCHANGE";
const PAYLOAD: &str = "교환🚀";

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

struct PeerProcess(HANDLE);

impl Drop for PeerProcess {
    fn drop(&mut self) {
        unsafe {
            if WaitForSingleObject(self.0, 0) != 0 {
                let _ = TerminateProcess(self.0, 1);
            }
            let _ = CloseHandle(self.0);
        }
    }
}

fn start_peer(station: &str) -> PeerProcess {
    let exe = std::env::current_exe().unwrap();
    let path = wide(exe.to_str().unwrap());
    let mut command = wide(&format!("\"{}\" --ignored native_private_clipboard_peer --nocapture --test-threads=1", exe.display()));
    let mut desktop = wide(&format!("{station}\\Exchange"));
    let startup = StartupInfo {
        size: size_of::<StartupInfo>() as u32, desktop: PWSTR(desktop.as_mut_ptr()), ..Default::default()
    };
    let mut process = ProcessInfo::default();
    unsafe {
        assert!(CreateProcessW(PCWSTR(path.as_ptr()), PWSTR(command.as_mut_ptr()), std::ptr::null(),
            std::ptr::null(), BOOL(0), 0, std::ptr::null(), PCWSTR::null(), &startup, &mut process).as_bool(),
            "{}", Error::from_thread());
        CloseHandle(process.thread).unwrap();
    }
    PeerProcess(process.process)
}

#[test]
#[ignore = "requires a private Win32 window station"]
fn native_private_clipboard_roundtrip() {
    let folder = tempfile::tempdir().unwrap();
    let station = format!("JueonyClipboard-{}", std::process::id());
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "native_private_clipboard_editor", "--nocapture", "--test-threads=1"])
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
    let peer = start_peer(station);
    let window = Window::create().unwrap();
    let hwnd = window.hwnd;
    let state = &window.state;
    let mut editor = open();
    let original = ["앞🙂", "중간 한글", "끝뒤"];
    let blank = editor.create_document().unwrap();
    let version = editor.paste_body(blank, at(0, 0), at(0, 0), &original.join("\n")).unwrap().version;
    for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
        let path = folder.join(format!("clipboard.{extension}"));
        let bytes = editor.encode_document(version, format).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let reopened = editor.open_document(&bytes).unwrap();
        state.open_document_path(hwnd, path.clone());
        let start = editor.caret_rect(reopened, at(0, "앞".len())).unwrap();
        let end = editor.caret_rect(reopened, at(2, "끝".len())).unwrap();
        {
            // This station has no display. Prepare the same directional span through Preview.
            let mut preview = state.preview.borrow_mut();
            let drag = preview.begin_text_drag(end.x, end.y + end.height / 2.0).unwrap();
            assert!(preview.extend_text_drag(drag, start.x, start.y + start.height / 2.0));
            assert!(preview.has_body_span());
            state.sync_active_tsf(&mut preview);
        }
        let command = |command: MenuCommand| unsafe {
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
        };
        wait_for(&folder.join(format!("{extension}.ready")));
        command(MenuCommand::Paste);
        assert_saved(&window, &mut editor, &path, &["앞교환🚀뒤"]);
        for _ in PAYLOAD.chars() {
            window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, true);
        }
        command(MenuCommand::Copy);
        assert_eq!(unsafe { GetClipboardOwner() }, hwnd);
        std::fs::write(folder.join(format!("{extension}.copied")), []).unwrap();
        wait_for(&folder.join(format!("{extension}.verified")));
        command(MenuCommand::Undo);
        assert_saved(&window, &mut editor, &path, &original);
        println!("{extension}: separate process supplied CF_UNICODETEXT, editor copied it back, paste and Undo re-opened");
    }
    assert_eq!(unsafe { WaitForSingleObject(peer.0, 5_000) }, 0);
    let mut code = 1;
    assert!(unsafe { GetExitCodeProcess(peer.0, &mut code) }.as_bool());
    assert_eq!(code, 0);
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
        clipboard.write(PAYLOAD).unwrap();
        std::fs::write(folder.join(format!("{extension}.ready")), []).unwrap();
        wait_for(&folder.join(format!("{extension}.copied")));
        assert_ne!(unsafe { GetClipboardOwner() }, owner.0);
        assert_eq!(clipboard.read().unwrap().as_deref(), Some(PAYLOAD));
        std::fs::write(folder.join(format!("{extension}.verified")), []).unwrap();
    }
}
