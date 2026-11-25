use std::{
    cell::RefCell,
    env,
    ffi::OsStr,
    io::{self, Read},
    os::windows::{ffi::OsStrExt, fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread::{self, JoinHandle},
};

use jueony_editor_native::pdf_ocr_copy::Request;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

const TEXT: i32 = 620;
const TIMER: usize = 1;
const STATE: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX((size_of::<isize>() * 2) as i32);
const UI_ERROR: &str = "PDF OCR 검토 창을 사용할 수 없습니다.";
const WORKER_ERROR: &str = "동봉된 PDF OCR 도구의 응답을 확인할 수 없습니다.";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_REPLY: usize = 384 * 1024;
const MAX_DIAGNOSTICS: usize = 8 * 1024;
static WORKER_ACTIVE: AtomicBool = AtomicBool::new(false);

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
pub(crate) fn worker_active() -> bool {
    WORKER_ACTIVE.load(Ordering::Acquire)
}

pub(crate) enum ImportError {
    Window(&'static str),
    Worker(String),
}

#[derive(Clone)]
struct Job {
    executable: PathBuf,
    source: PathBuf,
    target: PathBuf,
    page: String,
    language: String,
}

impl Job {
    fn run(&self, approval: Option<&str>) -> Result<Vec<u8>, ImportError> {
        // Windows OCR may leave process-wide state after WinRT objects are released.
        // Keep that lifetime in the packaged CLI, at its fixed sibling path.
        let mut command = Command::new(&self.executable);
        command.creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null())
            .stdout(Stdio::piped()).stderr(Stdio::piped());
        if approval.is_some() {
            command.args(["import-pdf-ocr", "--accept-ocr-loss"]).arg(&self.source).arg(&self.target);
        } else {
            command.arg("review-pdf-ocr").arg(&self.source);
        }
        command.arg(&self.page).arg(&self.language);
        if let Some(digest) = approval { command.arg(digest); }
        let mut child = command.spawn().map_err(|_| ImportError::Window("동봉된 PDF OCR 도구를 실행할 수 없습니다."))?;
        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ImportError::Window(WORKER_ERROR));
        };
        let (stdout, stderr) = thread::scope(|scope| {
            let diagnostics = scope.spawn(|| read_bounded(stderr, MAX_DIAGNOSTICS));
            (read_bounded(stdout, MAX_REPLY), diagnostics.join())
        });
        if stdout.is_err() || !matches!(&stderr, Ok(Ok(_))) {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|_| ImportError::Window(WORKER_ERROR))?;
        let stdout = stdout.map_err(|_| ImportError::Window(WORKER_ERROR))?;
        let stderr = stderr.ok().and_then(Result::ok).ok_or(ImportError::Window(WORKER_ERROR))?;
        if status.success() {
            return Ok(stdout);
        }
        let error = String::from_utf8_lossy(&stderr);
        let message = error.trim();
        if message.is_empty() {
            Err(ImportError::Window("PDF OCR 작업이 완료되지 않았습니다."))
        } else {
            Err(ImportError::Worker(message.into()))
        }
    }
}

fn read_bounded(source: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    source.take((limit + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "OCR worker output limit"));
    }
    Ok(bytes)
}

#[derive(Deserialize)]
struct Reviewed {
    page: u32,
    language: String,
    source_sha256: String,
    text_sha256: String,
    plan_sha256: String,
    recognized_text: String,
}

impl Reviewed {
    fn load(job: &Job) -> Result<Self, ImportError> {
        let reply: Self = serde_json::from_slice(&job.run(None)?)
            .map_err(|_| ImportError::Window(WORKER_ERROR))?;
        let hex = |digest: &str| digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit());
        if job.page.parse::<u32>().ok() != Some(reply.page)
            || !reply.language.eq_ignore_ascii_case(&job.language)
            || !hex(&reply.plan_sha256) || !hex(&reply.source_sha256)
            || reply.recognized_text.trim().is_empty() || reply.recognized_text.len() > 128 * 1024
            || format!("{:x}", Sha256::digest(reply.recognized_text.as_bytes())) != reply.text_sha256
        {
            return Err(ImportError::Window(WORKER_ERROR));
        }
        Ok(reply)
    }
}

enum Stage {
    Reading(Worker<Reviewed>),
    Reviewing { digest: String, displayed: Vec<u16> },
    Saving(Worker<()>),
    Finished,
}

struct Dialog {
    job: Job,
    stage: Stage,
    result: Option<Result<bool, ImportError>>,
}

pub(crate) fn import(
    owner: HWND, source: &Path, target: &Path, page: &str, language: &str,
) -> Result<bool, ImportError> {
    if page.len() > 10 || source.as_os_str().encode_wide().count() + target.as_os_str().encode_wide().count() > 16_000 {
        return Err(ImportError::Window("PDF OCR에 전달할 경로 또는 쪽 번호가 너무 깁니다."));
    }
    Request::parse(source.as_os_str(), OsStr::new(page), OsStr::new(language))
        .map_err(|_| ImportError::Window("올바른 쪽 번호와 Windows OCR 언어 태그를 입력하세요."))?;
    let executable = env::current_exe()
        .ok().and_then(|path| path.parent().map(|path| path.join("jueony-doc.exe")))
        .filter(|path| path.symlink_metadata().is_ok_and(|metadata| {
            metadata.is_file() && metadata.file_attributes() & 0x400 == 0
        }))
        .ok_or(ImportError::Window("편집기와 같은 폴더의 PDF OCR 도구(jueony-doc.exe)를 찾을 수 없습니다."))?;
    let job = Job { executable, source: source.into(), target: target.into(), page: page.into(), language: language.into() };
    let review = worker({
        let job = job.clone();
        move || Reviewed::load(&job)
    })?;
    let state = RefCell::new(Dialog {
        job, stage: Stage::Reading(review), result: None,
    });
    let template = template();
    let module = unsafe { GetModuleHandleW(None) }.map_err(|_| ImportError::Window(UI_ERROR))?;
    unsafe {
        DialogBoxIndirectParamW(Some(HINSTANCE(module.0)), template.as_ptr().cast(), Some(owner),
            Some(dialog), LPARAM((&state as *const RefCell<Dialog>) as isize));
    }
    state.into_inner().result.unwrap_or(Err(ImportError::Window(UI_ERROR)))
}

fn worker<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T, ImportError> + Send + 'static,
) -> Result<Worker<T>, ImportError> {
    // Cancelling a read closes its dialog immediately. Do not let repeated
    // cancellations queue more raster work while Windows finishes that read.
    if WORKER_ACTIVE.swap(true, Ordering::AcqRel) {
        return Err(ImportError::Window("이전 PDF OCR 작업이 아직 끝나지 않았습니다."));
    }
    struct WorkerSlot;
    impl Drop for WorkerSlot {
        fn drop(&mut self) { WORKER_ACTIVE.store(false, Ordering::Release); }
    }
    let slot = WorkerSlot;
    thread::Builder::new().name("jueony-pdf-ocr".into()).spawn(move || {
        let _slot = slot;
        operation()
    }).map(|thread| Worker(Some(thread))).map_err(|_| ImportError::Window("PDF OCR 작업을 시작할 수 없습니다."))
}

struct Worker<T>(Option<JoinHandle<Result<T, ImportError>>>);

impl<T> Worker<T> {
    fn poll(&mut self) -> Option<Result<T, ImportError>> {
        if !self.0.as_ref()?.is_finished() { return None; }
        Some(self.0.take()?.join().unwrap_or(Err(ImportError::Window(UI_ERROR))))
    }
}

unsafe extern "system" fn dialog(hwnd: HWND, message: u32, word: WPARAM, data: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(hwnd, STATE, data.0) };
    }
    let ptr = unsafe { GetWindowLongPtrW(hwnd, STATE) } as *const RefCell<Dialog>;
    let Some(state) = (unsafe { ptr.as_ref() }) else { return 0 };
    let Ok(mut state) = state.try_borrow_mut() else { return 0 };
    match message {
        WM_INITDIALOG => {
            if unsafe { SetTimer(Some(hwnd), TIMER, 50, None) } == 0 {
                finish(hwnd, &mut state, Err(ImportError::Window(UI_ERROR)));
            }
        }
        WM_TIMER if word.0 == TIMER => poll(hwnd, &mut state),
        WM_CLOSE => cancel(hwnd, &mut state),
        WM_COMMAND if word.0 == IDCANCEL.0 as usize => cancel(hwnd, &mut state),
        WM_COMMAND if word.0 == IDOK.0 as usize => approve(hwnd, &mut state, data),
        _ => return 0,
    }
    1
}

fn poll(hwnd: HWND, state: &mut Dialog) {
    match &mut state.stage {
        Stage::Reading(worker) => match worker.poll() {
            Some(Ok(review)) => {
                if let Err(error) = display_review(hwnd, state, review) {
                    finish(hwnd, state, Err(error));
                }
            }
            Some(Err(error)) => finish(hwnd, state, Err(error)),
            None => {}
        },
        Stage::Saving(worker) => {
            if let Some(result) = worker.poll() {
                finish(hwnd, state, result.map(|()| true));
            }
        }
        _ => {}
    }
}

fn display_review(hwnd: HWND, state: &mut Dialog, review: Reviewed) -> Result<(), ImportError> {
    let message = format!(
        "원본: {}\r\n새 HWPX 사본: {}\r\n쪽: {}    언어: {}\r\n원본 SHA-256: {}\r\n인식 텍스트 SHA-256: {}\r\n검토 계획 SHA-256: {}\r\n\r\nOCR은 글자를 빠뜨리거나 잘못 읽고 순서를 바꿀 수 있습니다. 선택한 쪽의 텍스트만 다시 조판하며 이미지, 서식, 표, 링크, 주석은 보존되지 않습니다.\r\n\r\n인식 텍스트\r\n{}",
        state.job.source.display(), state.job.target.display(), review.page, review.language,
        review.source_sha256, review.text_sha256, review.plan_sha256, review.recognized_text.replace('\n', "\r\n"),
    );
    let displayed: Vec<_> = message.encode_utf16().chain([0]).collect();
    if displayed[..displayed.len() - 1].contains(&0) {
        return Err(ImportError::Window(UI_ERROR));
    }
    unsafe { SetDlgItemTextW(hwnd, TEXT, PCWSTR(displayed.as_ptr())) }
        .map_err(|_| ImportError::Window(UI_ERROR))?;
    let approve = control(hwnd, IDOK.0)?;
    if !matches_display(hwnd, &displayed) {
        return Err(ImportError::Window(UI_ERROR));
    }
    state.stage = Stage::Reviewing { digest: review.plan_sha256, displayed };
    unsafe { let _ = EnableWindow(approve, true); }
    Ok(())
}

fn approve(hwnd: HWND, state: &mut Dialog, data: LPARAM) {
    let Stage::Reviewing { digest, displayed } = &state.stage else { return };
    let result = (|| {
        let button = control(hwnd, IDOK.0)?;
        if button.0 as isize != data.0 || !matches_display(hwnd, displayed) { return Ok(None); }
        let cancel = control(hwnd, IDCANCEL.0)?;
        let job = state.job.clone();
        let digest = digest.clone();
        unsafe {
            SetDlgItemTextW(hwnd, TEXT, w!("검토한 계획을 다시 확인하고 새 사본을 저장하는 중…"))
                .map_err(|_| ImportError::Window(UI_ERROR))?;
            let _ = EnableWindow(button, false);
            let _ = EnableWindow(cancel, false);
        }
        worker(move || job.run(Some(&digest)).map(|_| ())).map(Some)
    })();
    match result {
        Ok(Some(saving)) => state.stage = Stage::Saving(saving),
        Ok(None) => {}
        Err(error) => finish(hwnd, state, Err(error)),
    }
}

fn control(hwnd: HWND, id: i32) -> Result<HWND, ImportError> {
    unsafe { GetDlgItem(Some(hwnd), id) }.map_err(|_| ImportError::Window(UI_ERROR))
}

fn matches_display(hwnd: HWND, expected: &[u16]) -> bool {
    let Ok(edit) = control(hwnd, TEXT) else { return false };
    let len = expected.len() as i32 - 1;
    if unsafe { GetWindowTextLengthW(edit) } != len { return false; }
    let mut current = vec![0; expected.len()];
    unsafe { GetWindowTextW(edit, &mut current) == len && current == expected }
}

fn cancel(hwnd: HWND, state: &mut Dialog) {
    if !matches!(&state.stage, Stage::Saving(_)) {
        finish(hwnd, state, Ok(false));
    }
}

fn finish(hwnd: HWND, state: &mut Dialog, result: Result<bool, ImportError>) {
    state.stage = Stage::Finished;
    state.result = Some(result);
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER);
        let _ = EndDialog(hwnd, 0);
    }
}

fn template() -> Vec<u32> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0 | (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32;
    let mut units = vec![style as u16, (style >> 16) as u16, 0, 0, 3, 0, 0, 338, 193, 0, 0];
    units.extend("스캔 PDF OCR 검토".encode_utf16().chain([0, 9]));
    units.extend("Segoe UI".encode_utf16().chain([0]));
    let tab = WS_TABSTOP.0;
    for (id, class, bounds, style, caption) in [
        (TEXT, 0x81, [8, 8, 322, 152], tab | WS_BORDER.0 | WS_VSCROLL.0 | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32, "페이지를 인식하는 중…"),
        (IDCANCEL.0, 0x80, [266, 169, 64, 16], tab | BS_DEFPUSHBUTTON as u32, "취소"),
        (IDOK.0, 0x80, [181, 169, 76, 16], tab | WS_DISABLED.0, "승인하고 저장"),
    ] {
        if units.len() % 2 != 0 { units.push(0); }
        let style = style | (WS_CHILD | WS_VISIBLE).0;
        units.extend([style as u16, (style >> 16) as u16, 0, 0]);
        units.extend(bounds);
        units.extend([id as u16, 0xffff, class]);
        units.extend(caption.encode_utf16().chain([0, 0]));
    }
    units.chunks(2).map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16)).collect()
}
