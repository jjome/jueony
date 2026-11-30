use std::fmt;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_ALLNONSTORAGEITEMS, FOS_CREATEPROMPT, FOS_DONTADDTORECENT,
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_NODEREFERENCELINKS,
    FOS_NOVALIDATE, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileDialog, IFileOpenDialog,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::core::{Error, GUID, w};

use crate::file_dialog::{DialogApartment, FileDialogError, selected_filesystem_path};

const PICKER_CLIENT: GUID = GUID::from_u128(0x53f3a703_32e5_4203_8b1f_0f273a62a18e);

#[derive(Debug)]
pub(crate) enum FolderPickerError {
    InvalidOwner,
    InvalidDrivePath,
    Dialog(FileDialogError),
}

impl From<Error> for FolderPickerError {
    fn from(error: Error) -> Self {
        Self::Dialog(FileDialogError::Windows(error))
    }
}

impl From<FileDialogError> for FolderPickerError {
    fn from(error: FileDialogError) -> Self {
        Self::Dialog(error)
    }
}

impl fmt::Display for FolderPickerError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOwner => output.write_str("현재 편집기 창에서 폴더 선택을 열 수 없습니다."),
            Self::InvalidDrivePath => output.write_str("Windows 드라이브에 있는 폴더를 선택하세요."),
            Self::Dialog(error) => write!(output, "{error}"),
        }
    }
}

impl std::error::Error for FolderPickerError {}

/// Chooses an existing folder on the supplied window's thread. Cancellation returns `None`.
pub(crate) fn pick_folder(owner: HWND) -> Result<Option<PathBuf>, FolderPickerError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = LINKED_FOLDER_REQUEST.take() {
        return tests::drive_owned_picker(owner, &path, cancel);
    }
    pick_with_title(owner, w!("업무에 연결할 폴더 선택"))
}

pub(crate) fn pick_work_root(owner: HWND) -> Result<Option<PathBuf>, FolderPickerError> {
    pick_with_title(owner, w!("업무 작업 폴더 선택"))
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
thread_local! {
    pub(crate) static MOVE_DESTINATION: std::cell::Cell<Option<(PathBuf, bool)>> = const { std::cell::Cell::new(None) };
    pub(crate) static LINKED_FOLDER_REQUEST: std::cell::Cell<Option<(PathBuf, bool)>> = const { std::cell::Cell::new(None) };
    pub(crate) static REVIEW_ARCHIVE_FOLDER: std::cell::Cell<Option<(PathBuf, bool)>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn pick_review_archive_folder(owner: HWND) -> Result<Option<PathBuf>, FolderPickerError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = REVIEW_ARCHIVE_FOLDER.take() {
        return tests::drive_owned_picker(owner, &path, cancel);
    }
    pick_with_title(owner, w!("검토 묶음 보관 폴더 선택"))
}

pub(crate) fn pick_work_destination(owner: HWND, title: windows::core::PCWSTR) -> Result<Option<PathBuf>, FolderPickerError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = MOVE_DESTINATION.take() {
        return tests::drive_owned_picker(owner, &path, cancel);
    }
    pick_with_title(owner, title)
}

fn pick_with_title(owner: HWND, title: windows::core::PCWSTR) -> Result<Option<PathBuf>, FolderPickerError> {
    validate_owner(owner)?;
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_picker(title)?;
    selected_folder(&dialog, owner)
}

fn validate_owner(owner: HWND) -> Result<(), FolderPickerError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread != 0 && thread == unsafe { GetCurrentThreadId() } && process == std::process::id() {
        Ok(())
    } else {
        Err(FolderPickerError::InvalidOwner)
    }
}

fn configured_picker(title: windows::core::PCWSTR) -> Result<IFileOpenDialog, FolderPickerError> {
    let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
    unsafe {
        dialog.SetClientGuid(&PICKER_CLIENT)?;
        let options = dialog.GetOptions()?
            & !(FOS_ALLOWMULTISELECT | FOS_ALLNONSTORAGEITEMS | FOS_CREATEPROMPT | FOS_NOVALIDATE);
        dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST
            | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_NODEREFERENCELINKS | FOS_DONTADDTORECENT)?;
        dialog.SetTitle(title)?;
        dialog.SetOkButtonLabel(w!("폴더 선택"))?;
    }
    Ok(dialog)
}

fn selected_folder(dialog: &IFileDialog, owner: HWND) -> Result<Option<PathBuf>, FolderPickerError> {
    let path = selected_filesystem_path(dialog, owner)?;
    if path.as_deref().is_some_and(|path| !is_drive_path(path)) {
        return Err(FolderPickerError::InvalidDrivePath);
    }
    Ok(path)
}

fn is_drive_path(path: &Path) -> bool {
    path.is_absolute()
        && matches!(path.components().next(), Some(Component::Prefix(prefix))
            if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;
    use std::os::windows::ffi::OsStrExt;
    use std::process::Command;
    use std::rc::Rc;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};
    use windows::Win32::Foundation::{E_FAIL, ERROR_CANCELLED, LPARAM, WPARAM};
    use windows::Win32::System::Ole::IOleWindow;
    use windows::Win32::UI::Shell::{
        FDE_OVERWRITE_RESPONSE, FDE_SHAREVIOLATION_RESPONSE, FDEOR_REFUSE, FDESVR_REFUSE,
        IFileDialogEvents, IFileDialogEvents_Impl, IShellItem, SHCreateItemFromParsingName,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GW_OWNER, GetDlgItem, GetWindow, IDOK, PostMessageW,
        WINDOW_EX_STYLE, WM_COMMAND, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{HRESULT, Interface, PCWSTR, Ref, Result as WinResult, implement};

    const CHILD_DIRECTORY: &str = "JUEONY_FOLDER_PICKER_SMOKE_DIRECTORY";

    #[test]
    fn accepts_only_absolute_windows_drive_spelling() {
        for path in [r"C:\자료", r"\\?\C:\자료"] {
            assert!(is_drive_path(Path::new(path)));
        }
        for path in [r"\자료", r"C:자료", r"\\server\자료", r"\\?\UNC\server\자료", r"\\.\C:"] {
            assert!(!is_drive_path(Path::new(path)), "{path:?}");
        }
    }

    #[test]
    fn rejects_missing_or_foreign_thread_owner_before_show() {
        assert!(matches!(pick_folder(HWND::default()), Err(FolderPickerError::InvalidOwner)));
        thread::scope(|scope| {
            let (published, received) = mpsc::channel();
            let (release, released) = mpsc::channel();
            scope.spawn(move || {
                let owner = Owner::new().unwrap();
                published.send(owner.0.0.addr()).unwrap();
                released.recv().unwrap();
            });
            let owner = HWND(std::ptr::without_provenance_mut(received.recv().unwrap()));
            let result = pick_folder(owner);
            release.send(()).unwrap();
            assert!(matches!(result, Err(FolderPickerError::InvalidOwner)));
        });
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_owned_picker_cancels_and_selects_an_existing_folder() {
        if let Some(directory) = env::var_os(CHILD_DIRECTORY) {
            exercise_dialogs(Path::new(&directory));
            return;
        }
        let scratch = tempfile::tempdir().unwrap();
        let folder = scratch.path().join("연결 폴더 📝");
        fs::create_dir(&folder).unwrap();
        let marker = folder.join("원본.txt");
        fs::write(&marker, b"original folder content").unwrap();
        let mut child = Command::new(env::current_exe().unwrap()).args([
            "--exact", "folder_picker::tests::native_owned_picker_cancels_and_selects_an_existing_folder",
            "--ignored",
        ]).env(CHILD_DIRECTORY, &folder).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(35);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "folder picker child failed: {status}");
                break;
            }
            if Instant::now() >= deadline {
                child.kill().expect("terminate the test-owned child");
                let _ = child.wait();
                panic!("folder picker test timed out");
            }
            thread::sleep(Duration::from_millis(25));
        }
        assert_eq!(fs::read(marker).unwrap(), b"original folder content");
    }

    fn exercise_dialogs(directory: &Path) {
        let cwd = env::current_dir().unwrap();
        let owner = Owner::new().unwrap();
        for cancel in [true, false] {
            let selected = drive_owned_picker(owner.0, directory, cancel).unwrap();
            if cancel {
                assert_eq!(selected, None);
            } else {
                let selected = selected.unwrap();
                assert!(is_drive_path(&selected));
                assert_eq!(fs::canonicalize(selected).unwrap(), fs::canonicalize(directory).unwrap());
            }
            assert_eq!(env::current_dir().unwrap(), cwd);
        }
    }

    pub(crate) fn drive_owned_picker(
        owner: HWND, directory: &Path, cancel: bool,
    ) -> Result<Option<PathBuf>, FolderPickerError> {
        let _apartment = DialogApartment::enter()?;
        validate_owner(owner)?;
        let path: Vec<_> = directory.as_os_str().encode_wide().chain([0]).collect();
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }?;
        let dialog = configured_picker(w!("업무 작업 폴더 선택"))?;
        unsafe {
            let options = dialog.GetOptions()?;
            assert_eq!(options & FOS_PICKFOLDERS, FOS_PICKFOLDERS);
            assert_eq!(options & FOS_ALLOWMULTISELECT, Default::default());
            dialog.SetClientGuid(&GUID::from_u128(0x659932a3_87a8_4037_89c9_d517d47f8822))?;
            dialog.SetFolder(&item)?;
        }
        let seen = Rc::new(Cell::new(false));
        let accepted = Rc::new(Cell::new(false));
        let driver: IFileDialogEvents = Driver {
            owner, cancel, seen: seen.clone(), accepted: accepted.clone(),
        }.into();
        let cookie = unsafe { dialog.Advise(&driver) }?;
        let result = selected_folder(&dialog, owner);
        unsafe {
            dialog.Unadvise(cookie)?;
            let _ = dialog.ClearClientData();
        }
        assert!(seen.get(), "expected an actual owned Shell dialog");
        assert_eq!(accepted.get(), !cancel);
        result
    }

    struct Owner(HWND);

    impl Owner {
        fn new() -> WinResult<Self> {
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Jueony folder picker probe"),
                    WS_OVERLAPPEDWINDOW, 20, 20, 300, 220, None, None, None, None,
                )?
            };
            Ok(Self(hwnd))
        }
    }

    impl Drop for Owner {
        fn drop(&mut self) {
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    #[implement(IFileDialogEvents)]
    struct Driver {
        owner: HWND,
        cancel: bool,
        seen: Rc<Cell<bool>>,
        accepted: Rc<Cell<bool>>,
    }

    #[allow(non_snake_case)]
    impl IFileDialogEvents_Impl for Driver_Impl {
        fn OnFolderChange(&self, source: Ref<IFileDialog>) -> WinResult<()> {
            if self.seen.replace(true) {
                return Ok(());
            }
            let dialog = source.ok()?;
            let native: IOleWindow = dialog.cast()?;
            let hwnd = unsafe { native.GetWindow()? };
            if validate_owner(hwnd).is_err() || unsafe { GetWindow(hwnd, GW_OWNER)? } != self.owner {
                return Err(Error::new(E_FAIL, "unexpected folder picker owner"));
            }
            #[cfg(feature = "native-isolated-desktop-tests")]
            if let Some(opened) = crate::file_dialog::REFERENCE_PICKER_OPENED.take() {
                opened();
            }
            if self.cancel {
                return unsafe { dialog.Close(HRESULT::from_win32(ERROR_CANCELLED.0)) };
            }
            let button = unsafe { GetDlgItem(Some(hwnd), IDOK.0)? };
            unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(IDOK.0 as usize), LPARAM(button.0 as isize)) }
        }

        fn OnFileOk(&self, _: Ref<IFileDialog>) -> WinResult<()> {
            self.accepted.set(true);
            Ok(())
        }

        fn OnFolderChanging(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<()> { Ok(()) }
        fn OnSelectionChange(&self, _: Ref<IFileDialog>) -> WinResult<()> { Ok(()) }
        fn OnTypeChange(&self, _: Ref<IFileDialog>) -> WinResult<()> { Ok(()) }

        fn OnShareViolation(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<FDE_SHAREVIOLATION_RESPONSE> { Ok(FDESVR_REFUSE) }
        fn OnOverwrite(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<FDE_OVERWRITE_RESPONSE> { Ok(FDEOR_REFUSE) }
    }
}
