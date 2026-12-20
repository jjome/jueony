//! 파일 › 보내기: the windows of 편지로 보내기 and 웹 서버로 올리기, the temporary folders their copies
//! go to, and the letter opened in the user's own mail program. Nothing is sent from here: the
//! mail program shows a new letter with the copy attached, and the user sends it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{IDOK, IDYES, IsWindow, MB_ICONINFORMATION, MB_OK, MB_YESNO, MessageBoxW};
use windows::core::{PCWSTR, w};

use crate::hangul_dialog::{Control, Kind, Layout, c, field};
use crate::mail_merge_mail::{self, MailError};
use crate::picture_form::{self as form, Form};

/// What the copy attached to a letter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SendFormat {
    Hwp,
    Hwpx,
    Pdf,
}

impl SendFormat {
    const ALL: [Self; 3] = [Self::Hwp, Self::Hwpx, Self::Pdf];

    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Hwp => "hwp",
            Self::Hwpx => "hwpx",
            Self::Pdf => "pdf",
        }
    }

    fn named(extension: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.extension() == extension)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LetterChoice {
    pub(crate) format: SendFormat,
    /// The attached file's name without its extension.
    pub(crate) name: String,
}

/// The name typed for a file of `extension`, without that extension; None when Windows would not
/// take it.
pub(crate) fn typed_name(text: &str, extension: &str) -> Option<String> {
    let text = text.trim();
    let ending = format!(".{extension}");
    let name = if text.to_ascii_lowercase().ends_with(&ending) { &text[..text.len() - ending.len()] } else { text };
    let device = name.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
    let numbered = |prefix: &str| device.strip_prefix(prefix).is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit());
    let refused = name.is_empty() || name.chars().count() > 120 || name.ends_with(['.', ' '])
        || name.chars().any(|ch| ch.is_control() || matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        || matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT");
    (!refused).then(|| name.to_owned())
}

const OK: u16 = IDOK.0 as u16;
const NAME: u16 = 12_410;
const HWP: u16 = 12_411;
const HWPX: u16 = 12_412;
const PDF: u16 = 12_413;
const FOLDER: u16 = 12_414;
const BROWSE: u16 = 12_415;

const MAIL_FORMAT: &str = "send.mail.format";
const WEB_FOLDER: &str = "send.web.folder";
const BAD_NAME: &str = "파일 이름을 확인하세요. \\ / : * ? \" < > | 는 쓸 수 없습니다.";

static LETTER_LAYOUT: Layout = Layout { width: 480, height: 190, controls: &LETTER_CONTROLS, decor: &[] };
static LETTER_CONTROLS: [Control; 9] = [
    c(OK, Kind::DefaultButton, [376, 11, 92, 28], "편지 쓰기(&D)"),
    c(2, Kind::Button, [376, 45, 92, 28], "취소"),
    c(0, Kind::Label, [16, 18, 78, 20], "파일 이름"),
    field(NAME, [98, 18, 256, 22], ""),
    c(0, Kind::Label, [16, 54, 78, 20], "파일 형식"),
    c(HWP, Kind::Radio, [98, 54, 74, 20], "HWP(&H)"),
    c(HWPX, Kind::Radio, [178, 54, 80, 20], "HWPX(&X)"),
    c(PDF, Kind::Radio, [264, 54, 74, 20], "PDF(&P)"),
    c(0, Kind::Status, [16, 92, 440, 60],
        "지금 문서의 사본을 첨부한 새 편지를 메일 프로그램에서 엽니다. 받는 사람을 적고 보내는 일은 메일 프로그램에서 직접 합니다."),
];

/// 편지로 보내기: the attached copy's name and format.
pub(crate) fn choose_letter(owner: HWND, name: &str, current: SendFormat) -> Option<LetterChoice> {
    let outcome: RefCell<Option<LetterChoice>> = RefCell::new(None);
    let start = SendFormat::named(&crate::own_settings::text(MAIL_FORMAT)).unwrap_or(current);
    let open = |window: HWND| {
        form::set_text(window, NAME, name);
        for (id, format) in [HWP, HWPX, PDF].into_iter().zip(SendFormat::ALL) {
            form::set_checked(window, id, format == start);
        }
    };
    let command = |window: HWND, id: u16, code: u16| {
        if (id, code) != (OK, 0) {
            return false;
        }
        let format = if form::checked(window, HWP) {
            SendFormat::Hwp
        } else if form::checked(window, PDF) {
            SendFormat::Pdf
        } else {
            SendFormat::Hwpx
        };
        match typed_name(&form::text(window, NAME), format.extension()) {
            Some(name) => {
                crate::own_settings::save(&[(MAIL_FORMAT, format.extension().to_owned())]);
                *outcome.borrow_mut() = Some(LetterChoice { format, name });
                form::close(window, OK);
            }
            None => tell(window, BAD_NAME),
        }
        true
    };
    form::run(owner, &Form { title: "편지로 보내기", layout: &LETTER_LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    outcome.into_inner()
}

static WEB_LAYOUT: Layout = Layout { width: 480, height: 190, controls: &WEB_CONTROLS, decor: &[] };
static WEB_CONTROLS: [Control; 8] = [
    c(OK, Kind::DefaultButton, [386, 11, 82, 28], "저장(&D)"),
    c(2, Kind::Button, [386, 45, 82, 28], "취소"),
    c(0, Kind::Label, [16, 18, 78, 20], "올릴 폴더"),
    field(FOLDER, [98, 18, 236, 22], ""),
    c(BROWSE, Kind::Button, [342, 17, 32, 24], "..."),
    c(0, Kind::Label, [16, 54, 78, 20], "파일 이름"),
    field(NAME, [98, 54, 236, 22], ""),
    c(0, Kind::Status, [16, 92, 440, 60],
        "문서를 웹 문서(HTML)로, 그림은 따로 파일로 저장합니다. 웹 서버의 폴더를 네트워크 드라이브로 연결해 두면 바로 올라갑니다."),
];

/// 웹 서버로 올리기: the folder and the page's name without `.html`.
pub(crate) fn choose_web_folder(owner: HWND, name: &str) -> Option<(PathBuf, String)> {
    let outcome: RefCell<Option<(PathBuf, String)>> = RefCell::new(None);
    let open = |window: HWND| {
        form::set_text(window, FOLDER, &crate::own_settings::text(WEB_FOLDER));
        form::set_text(window, NAME, &format!("{name}.html"));
    };
    let command = |window: HWND, id: u16, code: u16| {
        match (id, code) {
            (BROWSE, 0) => match crate::folder_picker::pick_work_destination(window, w!("웹 문서를 저장할 폴더 선택")) {
                Ok(Some(folder)) => form::set_text(window, FOLDER, &folder.to_string_lossy()),
                Ok(None) => {}
                Err(error) => tell(window, &error.to_string()),
            },
            (OK, 0) => {
                let folder = PathBuf::from(form::text(window, FOLDER).trim());
                if !folder.is_absolute() || !folder.is_dir() {
                    tell(window, "올릴 폴더를 고르세요. 서버의 폴더라면 연결되어 있는지 확인하세요.");
                    return true;
                }
                let Some(name) = typed_name(&form::text(window, NAME), "html") else {
                    tell(window, BAD_NAME);
                    return true;
                };
                if folder.join(format!("{name}.html")).exists()
                    && !form::confirm(window, "웹 서버로 올리기", &format!("{name}.html 파일이 이미 있습니다. 새 문서로 바꿀까요?"))
                {
                    return true;
                }
                crate::own_settings::save(&[(WEB_FOLDER, folder.to_string_lossy().into_owned())]);
                *outcome.borrow_mut() = Some((folder, name));
                form::close(window, OK);
            }
            _ => return false,
        }
        true
    };
    form::run(owner, &Form { title: "웹 서버로 올리기", layout: &WEB_LAYOUT, open: &open, command: &command, draw: &|_, _| false });
    outcome.into_inner()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn tell(owner: HWND, message: &str) {
    let message = wide(message);
    unsafe { MessageBoxW(Some(owner), PCWSTR(message.as_ptr()), w!("Jueony"), MB_OK | MB_ICONINFORMATION) };
}

/// Temporary folders are named after the process that made them, so a later start can tell which
/// ones nobody uses any more.
const PREFIX: &str = "jueony-send-";

/// A new empty folder under the temporary folder, removed when dropped unless it is kept.
pub(crate) fn temporary_folder() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new().prefix(&format!("{PREFIX}{}-", std::process::id())).tempdir()
}

/// The process a temporary folder of this kind was made by.
fn maker(folder_name: &str) -> Option<u32> {
    folder_name.strip_prefix(PREFIX)?.split_once('-')?.0.parse().ok()
}

fn is_running(process: u32) -> bool {
    windows::core::link!("kernel32.dll" "system" fn OpenProcess(access: u32, inherit: i32, process: u32) -> *mut core::ffi::c_void);
    windows::core::link!("kernel32.dll" "system" fn GetExitCodeProcess(process: *mut core::ffi::c_void, code: *mut u32) -> i32);
    windows::core::link!("kernel32.dll" "system" fn CloseHandle(handle: *mut core::ffi::c_void) -> i32);
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    const ERROR_INVALID_PARAMETER: i32 = 87;
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process) };
    if handle.is_null() {
        // Only this error says there is no such process; one that may not be asked is running.
        return std::io::Error::last_os_error().raw_os_error() != Some(ERROR_INVALID_PARAMETER);
    }
    let mut code = 0;
    let read = unsafe { GetExitCodeProcess(handle, &mut code) };
    unsafe { CloseHandle(handle) };
    read == 0 || code == STILL_ACTIVE
}

/// At the start: removes the copies of earlier runs.
pub(crate) fn clean_left_behind() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for entry in entries.flatten() {
        let Some(process) = entry.file_name().to_str().and_then(maker) else { continue };
        // A link is not followed: its file type is no folder's.
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !is_running(process) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Letters open in the mail program, which some programs show from inside this process.
static LETTERS: AtomicUsize = AtomicUsize::new(0);

struct OpenLetter;

impl OpenLetter {
    fn new() -> Self {
        LETTERS.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for OpenLetter {
    fn drop(&mut self) {
        LETTERS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// After the window is closed: a letter still being written is not cut off.
pub(crate) fn wait_for_letters() {
    while LETTERS.load(Ordering::SeqCst) > 0 {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Opens a new letter with `copy` attached, on a thread of its own; the window stays usable while
/// the letter is written. A mail program that cannot open one is told about there.
pub(crate) fn open_letter(owner: HWND, subject: String, copy: PathBuf) -> std::io::Result<()> {
    let open = OpenLetter::new();
    let owner = owner.0 as usize;
    std::thread::Builder::new().name("jueony-letter".to_owned()).spawn(move || {
        windows::core::link!("user32.dll" "system" fn AllowSetForegroundWindow(process: u32) -> i32);
        const ASFW_ANY: u32 = u32::MAX;
        let _open = open;
        let _apartment = crate::file_dialog::DialogApartment::enter().ok();
        // The letter comes up in front of this window.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let reason = match mail_merge_mail::compose(&subject, &copy) {
            Ok(()) | Err(MailError::Cancelled) => return,
            Err(MailError::Unavailable) => NO_MAIL_PROGRAM.to_owned(),
            Err(MailError::Failed(code)) => format!("메일 프로그램이 새 편지를 열지 못했습니다(MAPI 오류 {code})."),
        };
        offer_copy(HWND(owner as *mut core::ffi::c_void), &reason, &copy);
    }).map(drop)
}

pub(crate) const NO_MAIL_PROGRAM: &str = "이 컴퓨터에 편지를 쓸 수 있는 기본 메일 프로그램이 없습니다. 웹 메일을 쓴다면 저장한 사본을 직접 첨부하세요.";

/// Says why no letter came up and offers the saved copy in Explorer.
pub(crate) fn offer_copy(owner: HWND, reason: &str, copy: &Path) {
    let question = wide(&format!("{reason}\n\n첨부할 사본은 저장해 두었습니다. 탐색기에서 볼까요?\nJueony를 끝냈다가 다시 시작하면 이 사본은 지워집니다."));
    let owner = unsafe { IsWindow(Some(owner)) }.as_bool().then_some(owner);
    let answer = unsafe { MessageBoxW(owner, PCWSTR(question.as_ptr()), w!("편지로 보내기"), MB_YESNO | MB_ICONINFORMATION) };
    if answer == IDYES {
        show_in_explorer(copy);
    }
}

fn show_in_explorer(path: &Path) {
    use std::os::windows::process::CommandExt;
    let Some(windows) = std::env::var_os("SystemRoot").map(PathBuf::from) else { return };
    let _ = std::process::Command::new(windows.join("explorer.exe")).raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_name_loses_its_extension_and_must_be_a_file_name() {
        assert_eq!(typed_name(" 보고서.HWPX ", "hwpx").as_deref(), Some("보고서"));
        assert_eq!(typed_name("보고서.hwp", "pdf").as_deref(), Some("보고서.hwp"));
        assert_eq!(typed_name("company", "pdf").as_deref(), Some("company"));
        for refused in ["", ".pdf", "a/b", "a:b", "끝.", "nul", "COM1.pdf", "con.txt"] {
            assert_eq!(typed_name(refused, "pdf"), None, "{refused:?}");
        }
    }

    #[test]
    fn a_temporary_folder_names_the_process_that_made_it() {
        let folder = temporary_folder().unwrap();
        let name = folder.path().file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(maker(&name), Some(std::process::id()));
        assert!(is_running(std::process::id()));
        for other in ["jueony-send-", "jueony-video-12", "jueony-send-x-1"] {
            assert_eq!(maker(other), None, "{other}");
        }
    }

    #[test]
    fn formats_are_kept_by_their_extension() {
        for format in SendFormat::ALL {
            assert_eq!(SendFormat::named(format.extension()), Some(format));
        }
        assert_eq!(SendFormat::named(""), None);
    }
}
