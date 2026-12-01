use std::{
    cell::Cell, env,
    os::windows::ffi::OsStrExt,
    process::Command,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use super::*;
use windows::{
    Win32::{
        Foundation::{E_FAIL, LPARAM, WPARAM},
        System::Ole::IOleWindow,
        UI::{
            Shell::{
                FDE_OVERWRITE_RESPONSE, FDE_SHAREVIOLATION_RESPONSE, FDEOR_REFUSE, FDESVR_REFUSE,
                FOS_DONTADDTORECENT, IFileDialogEvents, IFileDialogEvents_Impl, IShellItem,
                SHCreateItemFromParsingName,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GW_OWNER, GetClassNameW, GetDlgItem, GetWindow, GetWindowTextW,
                GetWindowThreadProcessId, IDOK, PostMessageW, WINDOW_EX_STYLE, WM_COMMAND,
                WS_OVERLAPPEDWINDOW,
            },
        },
    },
    core::{GUID, Interface, PCWSTR, Ref, Result as WinResult, implement},
};

const CHILD_PATH: &str = "JUEONY_NATIVE_FILE_DIALOG_SMOKE_CHILD_PATH";
const OPEN_NAME: &str = "synthetic-open.hwp";
const SAVE_NAME: &str = "synthetic-save.hwpx";
const EXPORT_NAME: &str = "합성 업무.json";
const EXPORT: &[u8] = br#"{"format":"jueony-webview-workspace-export","exportVersion":1,"state":{"version":1,"activeWorkspaceId":null,"workspaces":[],"chats":[]}}"#;

#[cfg(feature = "native-isolated-desktop-tests")]
thread_local! {
    pub(crate) static WORKSPACE_FIRST_SAVE_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static WORKSPACE_FIRST_SAVE_RESULT: Cell<Option<Option<PathBuf>>> = const { Cell::new(None) };
    pub(crate) static PASSWORD_FILTER_EXPECTED: Cell<Option<DocumentFormat>> = const { Cell::new(None) };
    pub(crate) static AFTER_PASSWORD_COPY_SELECTION: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
    pub(crate) static AFTER_CELL_ENDNOTE_SAVE_SELECTION: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
    pub(crate) static DOCUMENT_OPEN_STAGE: Cell<&'static str> = const { Cell::new("idle") };
    pub(crate) static DOCUMENT_OPEN_REQUEST: Cell<Option<PathBuf>> = const { Cell::new(None) };
    pub(crate) static DOCUMENT_OPEN_CANCEL: Cell<bool> = const { Cell::new(false) };
    pub(crate) static FORM_SAVE_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static REVIEW_ATTACHMENT_REQUEST: Cell<Option<Vec<PathBuf>>> = const { Cell::new(None) };
    pub(crate) static REVIEW_ARCHIVE_REQUEST: Cell<Option<PathBuf>> = const { Cell::new(None) };
    pub(crate) static WORK_IMPORT_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static DOCX_SOURCE_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static PDF_SOURCE_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static PDF_SAVE_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static VIEW_BACKUP_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static STYLE_GALLERY_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static TEMPORARY_REFERENCE_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static LINKED_REFERENCE_REQUEST: Cell<Option<(PathBuf, bool)>> = const { Cell::new(None) };
    pub(crate) static REFERENCE_PICKER_OPENED: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
    pub(crate) static DOCUMENT_SAVE_FORMAT_REQUEST: Cell<Option<(DocumentFormat, DocumentFormat)>> = const { Cell::new(None) };
    pub(crate) static AFTER_DOCUMENT_SAVE_SELECTION: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
    pub(crate) static REENTER_SAVE_COMMAND: Cell<Option<usize>> = const { Cell::new(None) };
    /// The first failed check inside a hook below. The hooks run under the window procedure (an
    /// `extern "system"` frame), where a panic aborts the whole test binary instead of unwinding.
    /// A failed hook therefore reads as a cancelled dialog, and `on_test_desktop` fails the test
    /// with this message on its own thread.
    pub(crate) static HOOK_FAILURE: Cell<Option<String>> = const { Cell::new(None) };
}

/// Runs a hook body and turns a failed check into `fallback` plus a recorded [`HOOK_FAILURE`].
/// Window tests use it for their own timer callbacks, which are `extern "system"` frames too.
#[cfg(feature = "native-isolated-desktop-tests")]
pub(crate) fn contained<T>(hook: &str, fallback: T, body: impl FnOnce() -> T) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)) {
        Ok(value) => value,
        Err(panic) => {
            let message = panic.downcast_ref::<String>().map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("non-text panic");
            record_hook_failure(format!("{hook}: {message}"));
            fallback
        }
    }
}

/// Records a failed check made under the window procedure as [`HOOK_FAILURE`].
#[cfg(feature = "native-isolated-desktop-tests")]
pub(crate) fn record_hook_failure(failure: String) {
    eprintln!("modal test hook failed: {failure}");
    // Keep the first failure; a later one is usually its consequence.
    let first = HOOK_FAILURE.take().unwrap_or(failure);
    HOOK_FAILURE.set(Some(first));
}

/// The recorded hook failure, cleared.
#[cfg(feature = "native-isolated-desktop-tests")]
pub(crate) fn take_hook_failure() -> Option<String> {
    HOOK_FAILURE.take()
}

/// Timer id of [`ModalWatchdog`] on a test window.
#[cfg(feature = "native-isolated-desktop-tests")]
const WATCHDOG_TIMER: usize = 0xD06;
/// How long a dialog or menu may wait unanswered before [`ModalWatchdog`] closes it.
#[cfg(feature = "native-isolated-desktop-tests")]
const WATCHDOG_LIMIT: Duration = Duration::from_secs(20);

#[cfg(feature = "native-isolated-desktop-tests")]
thread_local! {
    /// The topmost unanswered dialog or menu the watchdog saw, since when, and its last tick.
    static WATCHDOG_STUCK: Cell<Option<(HWND, Instant, Instant)>> = const { Cell::new(None) };
    /// Describes, and gives up, the steps the test still expected when the watchdog fires.
    static WATCHDOG_CONTEXT: Cell<Option<fn() -> String>> = const { Cell::new(None) };
}

/// Closes whatever dialog or menu of a test window's thread nothing answers, so a failed step or
/// an unexpected message box (such as a file error after `open_document_path`) fails the test
/// with a reason instead of leaving its modal loop, and the rest of the binary, waiting forever.
///
/// A 250 ms timer on the window looks at the visible dialogs (`#32770`) and menus (`#32768`) of
/// its thread. When the topmost one stays for [`WATCHDOG_LIMIT`] it ends the menu, cancels every
/// dialog (through its Cancel button, or ends a yes/no question as cancelled) and records why in
/// [`HOOK_FAILURE`], which `run()`-style helpers and `on_test_desktop` report. The timer only
/// fires while the thread pumps messages, which in a window test means inside a modal loop.
#[cfg(feature = "native-isolated-desktop-tests")]
pub(crate) struct ModalWatchdog(HWND);

#[cfg(feature = "native-isolated-desktop-tests")]
impl ModalWatchdog {
    /// Watches the thread of `window`; `context` runs when the watchdog fires.
    pub(crate) fn start(window: HWND, context: fn() -> String) -> Self {
        WATCHDOG_STUCK.set(None);
        WATCHDOG_CONTEXT.set(Some(context));
        let timer = unsafe {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(window), WATCHDOG_TIMER, 250, Some(watch_modals))
        };
        assert_ne!(timer, 0, "the modal watchdog timer");
        Self(window)
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
impl Drop for ModalWatchdog {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(self.0), WATCHDOG_TIMER) };
        WATCHDOG_STUCK.set(None);
        WATCHDOG_CONTEXT.set(None);
    }
}

/// A visible dialog or menu owned by the thread of a test window.
#[cfg(feature = "native-isolated-desktop-tests")]
struct OpenModal {
    window: HWND,
    menu: bool,
    title: String,
}

/// The open dialogs and menus of `owner`'s thread, menus first, each class topmost first.
#[cfg(feature = "native-isolated-desktop-tests")]
fn open_modals(owner: HWND) -> Vec<OpenModal> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, IsWindowVisible};
    let thread = unsafe { GetWindowThreadProcessId(owner, None) };
    let mut open = Vec::new();
    for (class, menu) in [(windows::core::w!("#32768"), true), (windows::core::w!("#32770"), false)] {
        let mut after = None;
        while let Ok(window) = unsafe { FindWindowExW(None, after, class, PCWSTR::null()) } {
            after = Some(window);
            if unsafe { GetWindowThreadProcessId(window, None) } != thread || !unsafe { IsWindowVisible(window) }.as_bool() {
                continue;
            }
            let mut units = [0u16; 256];
            let count = unsafe { GetWindowTextW(window, &mut units) }.max(0) as usize;
            open.push(OpenModal { window, menu, title: String::from_utf16_lossy(&units[..count]) });
        }
    }
    open
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn dismiss_modals(open: &[OpenModal]) {
    use windows::Win32::UI::WindowsAndMessaging::{EndDialog, EndMenu, IDCANCEL};
    let _ = unsafe { EndMenu() };
    for modal in open.iter().filter(|modal| !modal.menu) {
        unsafe {
            if GetDlgItem(Some(modal.window), IDCANCEL.0).is_ok() {
                let _ = PostMessageW(Some(modal.window), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0));
            } else {
                let _ = EndDialog(modal.window, IDCANCEL.0 as isize);
            }
        }
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
unsafe extern "system" fn watch_modals(owner: HWND, _: u32, _: usize, _: u32) {
    contained("modal watchdog", (), || {
        let open = open_modals(owner);
        let Some(top) = open.first().map(|modal| modal.window) else {
            WATCHDOG_STUCK.set(None);
            return;
        };
        // The clock runs while one modal loop waits: a new topmost window, or a gap in the ticks
        // (the test ran outside any modal loop), starts it again.
        let now = Instant::now();
        let since = match WATCHDOG_STUCK.get() {
            Some((window, since, last)) if window == top && now - last < Duration::from_secs(2) => since,
            _ => now,
        };
        if now - since < WATCHDOG_LIMIT {
            WATCHDOG_STUCK.set(Some((top, since, now)));
            return;
        }
        WATCHDOG_STUCK.set(None);
        let context = WATCHDOG_CONTEXT.get().map(|context| context()).unwrap_or_default();
        let titles: Vec<_> = open.iter().map(|modal| modal.title.as_str()).collect();
        record_hook_failure(format!(
            "nothing answered {titles:?} for {} s; cancelled them. {context}", WATCHDOG_LIMIT.as_secs(),
        ));
        dismiss_modals(&open);
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn assert_password_save_filter(
    dialog: &IFileSaveDialog, filters: &[COMDLG_FILTERSPEC], extension: PCWSTR,
) {
    let Some(expected) = PASSWORD_FILTER_EXPECTED.take() else { return };
    contained("password save filter", (), || {
        let (pattern, expected_extension) = match expected {
            DocumentFormat::Hwp => ("*.hwp", "hwp"),
            DocumentFormat::Hwpx => ("*.hwpx", "hwpx"),
        };
        assert_eq!(filters.len(), 1);
        // These strings are static NUL-terminated Win32 filter metadata.
        unsafe {
            assert_eq!(filters[0].pszSpec.to_string().unwrap(), pattern);
            assert_eq!(extension.to_string().unwrap(), expected_extension);
            assert_eq!(dialog.GetFileTypeIndex().unwrap(), 1);
        }
    })
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn select_test_document_format(dialog: &IFileSaveDialog, initial: DocumentFormat) {
    let Some((expected, target)) = DOCUMENT_SAVE_FORMAT_REQUEST.take() else { return };
    contained("document save format", (), || {
        let filter = |format| match format { DocumentFormat::Hwp => 1, DocumentFormat::Hwpx => 2 };
        assert_eq!(initial, expected, "initial save dialog format");
        unsafe {
            assert_eq!(dialog.GetFileTypeIndex().unwrap(), filter(expected), "initial save dialog type index");
            dialog.SetFileTypeIndex(filter(target)).unwrap();
        }
    })
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn drive_view_backup(dialog: &IFileDialog, owner: HWND, path: &Path, cancel: bool) -> Option<PathBuf> {
    contained("file picker", None, || {
        let folder: Vec<u16> = path.parent().unwrap().as_os_str().encode_wide().chain([0]).collect();
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(folder.as_ptr()), None) }.unwrap();
        check_dialog(dialog, owner, Some(&item), path, cancel, selected_filesystem_path)
    })
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn drive_form_save(dialog: &IFileDialog, owner: HWND, path: &Path, cancel: bool) -> Option<PathBuf> {
    drive_save(dialog, owner, path, cancel, selected_path)
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn drive_filesystem_picker(dialog: &IFileDialog, owner: HWND, path: &Path, cancel: bool) -> Option<PathBuf> {
    drive_save(dialog, owner, path, cancel, selected_filesystem_path)
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn drive_review_attachments(dialog: &IFileOpenDialog, owner: HWND, paths: &[PathBuf]) -> Vec<PathBuf> {
    contained("review attachments", Vec::new(), || review_attachments(dialog, owner, paths))
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn review_attachments(dialog: &IFileOpenDialog, owner: HWND, paths: &[PathBuf]) -> Vec<PathBuf> {
    let parent = paths[0].parent().unwrap();
    assert!(paths.iter().all(|path| path.parent() == Some(parent)));
    let folder: Vec<u16> = parent.as_os_str().encode_wide().chain([0]).collect();
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(folder.as_ptr()), None) }.unwrap();
    let mut filename = Vec::new();
    for path in paths {
        if !filename.is_empty() { filename.push(u16::from(b' ')); }
        filename.push(u16::from(b'"'));
        filename.extend(path.file_name().unwrap().encode_wide());
        filename.push(u16::from(b'"'));
    }
    filename.push(0);
    let result = drive_selection(dialog, owner, Some(&item), &filename, false,
        || selected_review_attachments(dialog, owner)).unwrap();
    let canonical = |paths: &[PathBuf]| {
        let mut paths: Vec<_> = paths.iter().map(|path| fs::canonicalize(path).unwrap()).collect();
        paths.sort();
        paths
    };
    assert_eq!(canonical(&result), canonical(paths));
    result
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn drive_workspace_first_save(
    dialog: &IFileSaveDialog, owner: HWND, path: &Path, cancel: bool,
) -> Option<PathBuf> {
    contained("workspace first save", None, || check_dialog(dialog, owner, None, path, cancel, selected_path))
}

#[cfg(feature = "native-isolated-desktop-tests")]
pub(super) fn drive_pdf_save(dialog: &IFileDialog, owner: HWND, path: &Path, cancel: bool) -> Option<PathBuf> {
    drive_save(dialog, owner, path, cancel, selected_filesystem_path)
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn drive_save(
    dialog: &IFileDialog, owner: HWND, path: &Path, cancel: bool,
    select: fn(&IFileDialog, HWND) -> Result<Option<PathBuf>, FileDialogError>,
) -> Option<PathBuf> {
    contained("save or pick dialog", None, || {
        let folder: Vec<u16> = path.parent().unwrap().as_os_str().encode_wide().chain([0]).collect();
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(folder.as_ptr()), None) }.unwrap();
        check_dialog(dialog, owner, Some(&item), path, cancel, select)
    })
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn windows_dialog_cancel_and_absolute_paths() {
    if let Some(folder) = env::var_os(CHILD_PATH) {
        exercise_dialogs(Path::new(&folder));
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    fs::write(scratch.path().join(OPEN_NAME), b"synthetic file dialog test").unwrap();
    fs::write(scratch.path().join(EXPORT_NAME), EXPORT).unwrap();
    // Run the one modal test in this exact executable. A Show failure must not hold the build guard.
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "file_dialog::modal_test::windows_dialog_cancel_and_absolute_paths",
            "--ignored",
        ])
        .env(CHILD_PATH, scratch.path())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "Windows file dialog smoke failed: {status}");
            return;
        }
        if Instant::now() >= deadline {
            // Retain the handle returned by Command, never look up or terminate another process.
            child.kill().expect("could not terminate the test-owned child");
            panic!("Windows file dialog smoke timed out");
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn exercise_dialogs(scratch: &Path) {
    let _apartment = DialogApartment::enter().unwrap();
    let folder: Vec<u16> = scratch.as_os_str().encode_wide().chain([0]).collect();
    let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(folder.as_ptr()), None) }.unwrap();
    // A private, initially hidden top-level owner stays in this smoke process.
    let owner = OwnerWindow(unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Jueony file dialog smoke owner"),
            WS_OVERLAPPEDWINDOW, 0, 0, 160, 100, None, None, None, None,
        ).unwrap()
    });

    for cancel in [true, false] {
        check_dialog(
            &configured_open_dialog().unwrap(), owner.0, Some(&item), &scratch.join(OPEN_NAME), cancel, selected_path,
        );
        let save_path = scratch.join(SAVE_NAME);
        check_dialog(
            &configured_save_dialog(DocumentFormat::Hwpx).unwrap(), owner.0, Some(&item), &save_path, cancel, selected_path,
        );
        assert_eq!(new_destination(save_path.clone()).unwrap(), save_path);
        assert!(!save_path.exists());
        let export = scratch.join(EXPORT_NAME);
        if let Some(selected) = check_dialog(
            &configured_workspace_export_dialog().unwrap(), owner.0, Some(&item), &export, cancel,
            selected_filesystem_path,
        ) {
            let preview = jueony_editor_native::workspaces::WorkspaceStore::preview_legacy_profile(&selected).unwrap();
            assert!(preview.workspaces.is_empty());
        }
        assert_eq!(fs::read(&export).unwrap(), EXPORT);
    }
}

struct OwnerWindow(HWND);

impl Drop for OwnerWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

fn check_dialog(
    dialog: &IFileDialog, owner: HWND, folder: Option<&IShellItem>, path: &Path, cancel: bool,
    select: fn(&IFileDialog, HWND) -> Result<Option<PathBuf>, FileDialogError>,
) -> Option<PathBuf> {
    let filename: Vec<u16> = path.file_name().unwrap().encode_wide().chain([0]).collect();
    let result = drive_selection(dialog, owner, folder, &filename, cancel, || select(dialog, owner));
    if cancel {
        assert_eq!(result, None);
        None
    } else {
        let selected = result.unwrap();
        assert!(selected.is_absolute());
        assert_eq!(selected.file_name(), path.file_name());
        // The Shell can return canonical directory casing even when the caller's path used aliases.
        assert_eq!(
            fs::canonicalize(selected.parent().unwrap()).unwrap(),
            fs::canonicalize(path.parent().unwrap()).unwrap(),
        );
        Some(selected)
    }
}

fn drive_selection<T>(
    dialog: &IFileDialog, owner: HWND, folder: Option<&IShellItem>, filename: &[u16], cancel: bool,
    select: impl FnOnce() -> Result<Option<T>, FileDialogError>,
) -> Option<T> {
    unsafe {
        dialog.SetOptions(dialog.GetOptions().unwrap() | FOS_DONTADDTORECENT).unwrap();
        dialog.SetClientGuid(&GUID::from_u128(0x8c0e1d8d_2b09_4ce4_9551_aba6e731fc00)).unwrap();
        if let Some(folder) = folder {
            dialog.SetFolder(folder).unwrap();
        }
        dialog.SetFileName(PCWSTR(filename.as_ptr())).unwrap();
    }
    let folder_changed = Rc::new(Cell::new(false));
    let file_accepted = Rc::new(Cell::new(false));
    let driver: IFileDialogEvents = Driver {
        owner,
        cancel,
        folder_changed: folder_changed.clone(),
        file_accepted: file_accepted.clone(),
    }.into();
    let cookie = unsafe { dialog.Advise(&driver) }.unwrap();
    let result = select();
    unsafe {
        dialog.Unadvise(cookie).unwrap();
        // Some test hosts restrict Shell registry state. The smoke uses its own client GUID.
        let _ = dialog.ClearClientData();
    }
    assert!(folder_changed.get());
    assert_eq!(file_accepted.get(), !cancel);
    result.unwrap()
}

#[implement(IFileDialogEvents)]
struct Driver {
    owner: HWND,
    cancel: bool,
    folder_changed: Rc<Cell<bool>>,
    file_accepted: Rc<Cell<bool>>,
}

#[allow(non_snake_case)]
impl IFileDialogEvents_Impl for Driver_Impl {
    fn OnFolderChange(&self, source: Ref<IFileDialog>) -> WinResult<()> {
        if self.folder_changed.replace(true) {
            return Ok(());
        }
        let dialog = source.ok()?;
        let native: IOleWindow = dialog.cast()?;
        let hwnd = unsafe { native.GetWindow()? };
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process)) };
        if process != std::process::id() || unsafe { GetWindow(hwnd, GW_OWNER)? } != self.owner {
            return Err(Error::new(E_FAIL, "unexpected modal window owner"));
        }
        #[cfg(feature = "native-isolated-desktop-tests")]
        if DOCUMENT_OPEN_STAGE.get() == "shell-showing" {
            let mut class = [0u16; 32];
            let mut title = [0u16; 32];
            let class_length = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
            let title_length = unsafe { GetWindowTextW(hwnd, &mut title) }.max(0) as usize;
            let class_matches = class[..class_length].iter().copied().eq("#32770".encode_utf16());
            let title_matches = title[..title_length].iter().copied().eq("문서 열기".encode_utf16());
            eprintln!("protected-open shell-owner=true class-match={class_matches} title-match={title_matches}");
            DOCUMENT_OPEN_STAGE.set(if class_matches && title_matches { "shell-owned" } else { "shell-window-mismatch" });
        }
        #[cfg(feature = "native-isolated-desktop-tests")]
        if let Some(opened) = REFERENCE_PICKER_OPENED.take() {
            opened();
        }
        #[cfg(feature = "native-isolated-desktop-tests")]
        if let Some(command) = REENTER_SAVE_COMMAND.take() {
            unsafe {
                windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                    self.owner, WM_COMMAND, Some(WPARAM(command)), None,
                );
            }
        }
        if self.cancel {
            return unsafe { dialog.Close(HRESULT::from_win32(ERROR_CANCELLED.0)) };
        }
        let button = unsafe { GetDlgItem(Some(hwnd), IDOK.0)? };
        // The Shell performs its usual selection validation and invokes OnFileOk.
        unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(IDOK.0 as usize), LPARAM(button.0 as isize)) }
    }

    fn OnFileOk(&self, _: Ref<IFileDialog>) -> WinResult<()> {
        self.file_accepted.set(true);
        #[cfg(feature = "native-isolated-desktop-tests")]
        if DOCUMENT_OPEN_STAGE.get() == "shell-owned" { DOCUMENT_OPEN_STAGE.set("shell-accepted"); }
        Ok(())
    }

    fn OnFolderChanging(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<()> { Ok(()) }
    fn OnSelectionChange(&self, _: Ref<IFileDialog>) -> WinResult<()> { Ok(()) }
    fn OnTypeChange(&self, _: Ref<IFileDialog>) -> WinResult<()> { Ok(()) }

    fn OnShareViolation(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<FDE_SHAREVIOLATION_RESPONSE> {
        Ok(FDESVR_REFUSE)
    }

    fn OnOverwrite(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<FDE_OVERWRITE_RESPONSE> {
        Ok(FDEOR_REFUSE)
    }
}
