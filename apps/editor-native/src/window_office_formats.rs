//! 다른 이름으로 저장하기 in other programs' formats, 블록 저장, 모바일 최적화 문서로 저장하기, 한글 97 문서로
//! 저장하기, PDF·그림을 오피스 문서로 변환하기, and 불러오기 of those formats.
use super::*;
use crate::security_password_dialog::{Ask, one_password};
use jueony_editor_native::office_formats::{self, Converted, OfficeFormat};
use jueony_editor_native::{CopyPart, DocumentFormat};
use std::io::{Read, Write};
use windows::Win32::UI::WindowsAndMessaging::{HCURSOR, IDC_WAIT, IDOK, LoadCursorW, MB_OKCANCEL, SetCursor};

/// The largest file read from another program.
const MOST: u64 = 512 * 1024 * 1024;
/// A phone's page: 90 by 160 mm with 6 mm around the text.
const PHONE: CopyPart = CopyPart::Phone { width: 25_512, height: 45_354, margin: 1701 };
const KEPT: &str = "편집 중인 문서는 원래 파일에 그대로 연결되어 있습니다.";
pub(super) const NOT_MADE: &str = "문서를 이 형식으로 만들 수 없습니다.";

pub(super) type Made<T> = std::result::Result<T, &'static str>;

fn read_file(path: &Path) -> Made<Vec<u8>> {
    let file = std::fs::File::open(path).map_err(|_| "파일을 열 수 없습니다.")?;
    if file.metadata().map_or(true, |data| data.len() > MOST) {
        return Err("파일이 너무 커서 읽을 수 없습니다.");
    }
    let mut bytes = Vec::new();
    file.take(MOST).read_to_end(&mut bytes).map_err(|_| "파일을 읽을 수 없습니다.")?;
    Ok(bytes)
}

/// Writes a file that is not there yet; one that is stays as it is.
fn write_new(path: &Path, bytes: &[u8]) -> Made<()> {
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            "같은 이름의 파일이 이미 있습니다. 다른 이름을 고르세요."
        } else {
            "파일을 만들 수 없습니다. 폴더의 쓰기 권한을 확인하세요."
        }
    })?;
    if file.write_all(bytes).and_then(|()| file.sync_all()).is_err() {
        drop(file);
        // A part of a file is of no use.
        let _ = std::fs::remove_file(path);
        return Err("파일을 끝까지 쓰지 못했습니다. 디스크의 빈 자리를 확인하세요.");
    }
    Ok(())
}

/// Makes a file from the document on a thread of its own; Err(None) after 취소, which is told.
pub(super) fn convert_apart<T: Send + 'static>(
    state: &WindowState, hwnd: HWND, text: &str, work: impl FnOnce() -> Made<T> + Send + 'static,
) -> std::result::Result<T, Option<&'static str>> {
    let held = state.file_prompt.replace(true);
    let outcome = crate::long_work::run(hwnd, "문서 변환", text, move |_| work());
    state.file_prompt.set(held);
    match outcome {
        Ok(Ok(made)) => Ok(made),
        Ok(Err(message)) => Err(Some(message)),
        Err(stopped) => {
            state.set_notice(hwnd, stopped.notice());
            Err(None)
        }
    }
}

/// The pointer shows that the window is at work until this is dropped.
struct Busy(HCURSOR);

impl Busy {
    fn new() -> Self {
        Self(unsafe { SetCursor(LoadCursorW(None, IDC_WAIT).ok()) })
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        unsafe { SetCursor(Some(self.0)) };
    }
}

/// Tells what the format cannot hold, as Hangul does before it saves; true to go on.
fn accept_losses(hwnd: HWND, format: OfficeFormat, losses: &[&str]) -> bool {
    let mut message = String::new();
    if format == OfficeFormat::Doc {
        message.push_str("이 파일은 이름만 *.doc이고 내용은 서식 있는 문자열(RTF)입니다. Word는 그대로 열지만 Word 97-2003의 이진 문서는 아닙니다.\n\n");
    }
    if !losses.is_empty() {
        message.push_str(&format!("{} 형식으로 저장하면 다음 내용은 빠지거나 모양이 바뀝니다.\n\n", format.label()));
        for loss in losses {
            message.push_str(&format!("· {loss}\n"));
        }
        message.push('\n');
    }
    if message.is_empty() {
        return true;
    }
    message.push_str("계속 저장할까요?");
    let message: Vec<u16> = message.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("다른 이름으로 저장하기"), MB_OKCANCEL | MB_ICONINFORMATION) == IDOK }
}

pub(super) fn losses_notice(losses: &[&str]) -> String {
    if losses.is_empty() { String::new() } else { format!(" 그대로 옮기지 못한 것: {}.", losses.join(", ")) }
}

impl WindowState {
    /// Whether a plain copy may leave this document: never from a 배포용 문서, and from one with an
    /// 열기 암호 only once the user knows the copy has none.
    pub(super) fn plain_copy_allowed(&self, hwnd: HWND) -> bool {
        let protection = self.preview.borrow().protection();
        if protection.distribution.is_some() {
            show_file_error(hwnd, "배포용 문서는 다른 파일로 저장할 수 없습니다.");
            return false;
        }
        !protection.open_password || unsafe {
            MessageBoxW(Some(hwnd), w!("이 문서에는 암호가 걸려 있지만, 새로 만드는 파일에는 암호가 걸리지 않습니다.\n\n계속 저장할까요?"),
                w!("다른 이름으로 저장하기"), MB_OKCANCEL | MB_ICONINFORMATION) == IDOK
        }
    }

    /// 다른 이름으로 저장하기 in another format: a copy; the document keeps its own file.
    pub(super) fn save_office_copy(&self, hwnd: HWND, path: &Path, format: OfficeFormat) -> bool {
        if !self.plain_copy_allowed(hwnd) {
            return false;
        }
        let source = self.preview.borrow().conversion_work();
        let Some((job, title)) = source else {
            show_file_error(hwnd, NOT_MADE);
            return false;
        };
        let made = convert_apart(self, hwnd, &format!("{} 형식으로 바꾸는 중입니다.", format.label()), move || {
            office_formats::export(&job().ok_or(NOT_MADE)?, &title, format)
        });
        let made = match made {
            Ok(made) => Ok(made),
            Err(Some(message)) => Err(message),
            Err(None) => return false,
        };
        self.write_office_copy(hwnd, path, format, made, KEPT)
    }

    fn write_office_copy(&self, hwnd: HWND, path: &Path, format: OfficeFormat, made: Made<Converted>, more: &str) -> bool {
        let made = match made {
            Ok(made) => made,
            Err(message) => {
                show_file_error(hwnd, message);
                return false;
            }
        };
        if !accept_losses(hwnd, format, &made.losses) {
            return false;
        }
        match write_new(path, &made.bytes) {
            Ok(()) => {
                self.set_notice(hwnd, format!("{}(으)로 저장했습니다. {more}", format.label()));
                true
            }
            Err(message) => {
                show_file_error(hwnd, message);
                false
            }
        }
    }

    /// 한글 97 문서로 저장하기.
    pub(super) fn save_hwp97_copy(&self, hwnd: HWND) {
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        match file_dialog::office_formats::save_hwp97(hwnd) {
            Ok(Some(path)) => {
                self.save_office_copy(hwnd, &path, OfficeFormat::Hwp97);
            }
            Ok(None) => {}
            Err(error) => show_file_error(hwnd, &error.to_string()),
        }
        self.end_file_prompt(hwnd);
    }

    /// 블록 저장: the selected text, cells or object as a file of its own.
    pub(super) fn save_selected_block(&self, hwnd: HWND) {
        if !self.plain_copy_allowed(hwnd) {
            return;
        }
        let (part, piece) = {
            let preview = self.preview.borrow();
            let part = preview.selected_part();
            let piece = if part.is_none() { preview.selected_piece() } else { None };
            (part.or_else(|| piece.is_some().then_some(CopyPart::Piece)), piece)
        };
        let Some(part) = part else {
            return self.set_notice(hwnd, "저장할 블록을 먼저 잡으세요. 본문과 셀의 글자, 셀 블록, 그림과 글상자를 저장할 수 있습니다.");
        };
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let version = self.preview.borrow().document_version();
        let chosen = file_dialog::office_formats::save_block(hwnd);
        let current = self.preview.borrow().is_current_version(version);
        match chosen {
            Ok(Some(_)) if !current => self.set_notice(hwnd, "저장 대화상자를 열었을 때의 문서가 변경되었습니다. 다시 저장하세요."),
            Ok(Some((path, format))) => self.write_block(hwnd, &path, &part, piece, format),
            Ok(None) => {}
            Err(error) => show_file_error(hwnd, &error.to_string()),
        }
        self.end_file_prompt(hwnd);
    }

    fn write_block(&self, hwnd: HWND, path: &Path, part: &CopyPart, piece: Option<Vec<u8>>, format: Option<OfficeFormat>) {
        const DONE: &str = "고른 블록만 담았습니다.";
        let native = match format {
            None if file_dialog::document_format(path) == Some(DocumentFormat::Hwp) => DocumentFormat::Hwp,
            _ => DocumentFormat::Hwpx,
        };
        const NO_BLOCK: &str = "고른 블록을 따로 저장할 수 없습니다.";
        let source = self.preview.borrow().conversion_work();
        let Some((job, title)) = source else { return show_file_error(hwnd, NO_BLOCK) };
        let part = part.clone();
        let made = convert_apart(self, hwnd, "블록을 저장하는 중입니다.", move || {
            let source = match piece {
                Some(piece) => piece,
                None => job().ok_or(NO_BLOCK)?,
            };
            let bytes = jueony_editor_native::document_copy(&source, &part, native).ok_or(NO_BLOCK)?;
            match format {
                Some(format) => office_formats::export(&bytes, &title, format),
                None => Ok(Converted { bytes, losses: Vec::new() }),
            }
        });
        let made = match made {
            Ok(made) => made,
            Err(Some(message)) => return show_file_error(hwnd, message),
            Err(None) => return,
        };
        if let Some(format) = format {
            self.write_office_copy(hwnd, path, format, Ok(made), DONE);
            return;
        }
        match write_new(path, &made.bytes) {
            Ok(()) => self.set_notice(hwnd, format!("블록을 저장했습니다. {DONE}")),
            Err(message) => show_file_error(hwnd, message),
        }
    }

    /// 모바일 최적화 문서로 저장하기: a copy on a page the size of a phone.
    pub(super) fn save_phone_copy(&self, hwnd: HWND) {
        if !self.plain_copy_allowed(hwnd) {
            return;
        }
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        match file_dialog::office_formats::save_phone_copy(hwnd) {
            Ok(Some(path)) => {
                let format = file_dialog::document_format(&path).unwrap_or(DocumentFormat::Hwpx);
                const NO_PHONE: &str = "이 문서는 모바일 화면에 맞출 수 없습니다.";
                let source = self.preview.borrow().conversion_work();
                let made = match source {
                    Some((job, _)) => convert_apart(self, hwnd, "모바일 화면에 맞추는 중입니다.", move || {
                        jueony_editor_native::document_copy(&job().ok_or(NO_PHONE)?, &PHONE, format).ok_or(NO_PHONE)
                    }),
                    None => Err(Some(NO_PHONE)),
                };
                match made.and_then(|bytes| write_new(&path, &bytes).map_err(Some)) {
                    Ok(()) => self.set_notice(hwnd, format!("휴대 전화 화면 크기의 한 단 문서로 저장했습니다. {KEPT}")),
                    Err(Some(message)) => show_file_error(hwnd, message),
                    Err(None) => {}
                }
            }
            Ok(None) => {}
            Err(error) => show_file_error(hwnd, &error.to_string()),
        }
        self.end_file_prompt(hwnd);
    }

    /// PDF를 오피스 문서로 변환하기.
    pub(super) fn convert_pdf(&self, hwnd: HWND) {
        self.convert_files(
            hwnd, || file_dialog::open_pdf_import(hwnd).map(|path| path.map(|path| vec![path])),
            |files, title, word, password| office_formats::convert_pdf(&files[0], title, word, password),
        );
    }

    /// 그림을 오피스 문서로 변환하기.
    pub(super) fn convert_pictures(&self, hwnd: HWND) {
        self.convert_files(
            hwnd, || file_dialog::office_formats::open_pictures(hwnd),
            |files, title, word, _| office_formats::convert_pictures(files, title, word),
        );
    }

    fn convert_files(
        &self, hwnd: HWND, choose: impl FnOnce() -> std::result::Result<Option<Vec<PathBuf>>, file_dialog::FileDialogError>,
        convert: fn(&[Vec<u8>], &str, bool, &str) -> Made<Converted>,
    ) {
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let saved = (|| -> std::result::Result<Option<(PathBuf, Vec<&'static str>)>, String> {
            let Some(sources) = choose().map_err(|error| error.to_string())?.filter(|sources| !sources.is_empty()) else { return Ok(None) };
            let Some(target) = file_dialog::office_formats::save_converted(hwnd).map_err(|error| error.to_string())? else { return Ok(None) };
            let title = target.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            let word = OfficeFormat::of(&target) == Some(OfficeFormat::Docx);
            let mut password = zeroize::Zeroizing::new(String::new());
            let made = loop {
                let (sources, title, typed) = (sources.clone(), title.clone(), password.clone());
                let made = convert_apart(self, hwnd, "파일을 바꾸는 중입니다.", move || {
                    let files = sources.iter().map(|source| read_file(source)).collect::<Made<Vec<_>>>()?;
                    convert(&files, &title, word, &typed)
                });
                // A locked PDF asks for its password until it opens or the user gives up.
                let ask = match made {
                    Ok(made) => break made,
                    Err(Some(office_formats::NEEDS_PASSWORD)) => Ask::Pdf { again: !password.is_empty() },
                    Err(Some(office_formats::NEEDS_OWNER)) => Ask::PdfOwner,
                    Err(Some(message)) => return Err(message.to_owned()),
                    Err(None) => return Ok(None),
                };
                match one_password(hwnd, ask) {
                    Some(typed) => password = typed,
                    None => return Ok(None),
                }
            };
            write_new(&target, &made.bytes)?;
            Ok(Some((target, made.losses)))
        })();
        self.end_file_prompt(hwnd);
        match saved {
            Ok(Some((target, losses))) => {
                let told = format!("변환한 문서를 저장했습니다: {}.{}", target.display(), losses_notice(&losses));
                if file_dialog::document_format(&target).is_some() && self.create_document_tab(hwnd, Some(target)) {
                    self.record_recent_document(hwnd);
                }
                self.set_notice(hwnd, told);
            }
            Ok(None) => {}
            Err(message) => show_file_error(hwnd, &message),
        }
    }

    /// Opens a document of another program, or of Hangul 97, as a new untitled one in a tab of its
    /// own. False when `path` is not such a document and opens as any other.
    pub(super) fn open_office_document(&self, hwnd: HWND, path: &Path) -> bool {
        let format = OfficeFormat::of(path);
        let older = format.is_none() && file_dialog::document_format(path) == Some(DocumentFormat::Hwp) && {
            let mut head = [0u8; 32];
            std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut head)).is_ok() && office_formats::is_hwp97(&head)
        };
        let source_shown = format == Some(OfficeFormat::Html) && crate::phrases::preference(crate::phrases::HTML_WITH_SOURCE);
        if !older && (matches!(format, None | Some(OfficeFormat::Text)) || source_shown) {
            return false;
        }
        // HTML 읽기 › 지정: the code chosen there goes before what the page says.
        let code = crate::phrases::html_read_code().filter(|_| format == Some(OfficeFormat::Html));
        let source = path.to_path_buf();
        let made = convert_apart(self, hwnd, "다른 프로그램의 문서를 읽는 중입니다.", move || {
            let mut bytes = read_file(&source)?;
            if let Some(code) = code
                && let Some((text, _)) = crate::text_import::decode(&bytes, code)
            {
                bytes = format!("\u{FEFF}{text}").into_bytes();
            }
            if older {
                let hwpx = jueony_editor_native::document_copy(&bytes, &CopyPart::Whole, DocumentFormat::Hwpx);
                Ok(Converted { bytes: hwpx.ok_or("한글 97 문서를 읽을 수 없습니다. 암호가 걸렸거나 손상된 문서입니다.")?, losses: Vec::new() })
            } else {
                office_formats::import(&bytes, &source)
            }
        });
        let opened = match made {
            Ok(made) => {
                let _busy = Busy::new();
                Preview::new_converted(&made.bytes).map(|preview| (preview, made.losses)).map_err(|_| "바꾼 문서를 열 수 없습니다.")
            }
            Err(Some(message)) => Err(message),
            Err(None) => return true,
        };
        match opened {
            Ok((preview, losses)) => {
                if self.publish_document_tab(hwnd, preview) {
                    let label = format.unwrap_or(OfficeFormat::Hwp97).label();
                    self.set_notice(hwnd, format!("{label}를 새 문서로 열었습니다. 원래 파일은 바뀌지 않으며, 저장하면 새 이름을 묻습니다.{}", losses_notice(&losses)));
                }
            }
            Err(message) => show_file_error(hwnd, message),
        }
        true
    }
}
