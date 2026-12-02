use std::fmt;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_ALLNONSTORAGEITEMS, FOS_CREATEPROMPT,
    FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
    FOS_NODEREFERENCELINKS, FOS_NOVALIDATE, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
    IFileDialog, IFileOpenDialog,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
use windows::core::{Error, GUID, PCWSTR, w};

use crate::file_dialog::{DialogApartment, FileDialogError, selected_filesystem_path};

const IMAGE_PICKER_CLIENT: GUID = GUID::from_u128(0x7414bf74_1e44_45c1_8a83_683bb48b1b72);
const PNG_FILTER: [COMDLG_FILTERSPEC; 1] = [
    COMDLG_FILTERSPEC { pszName: w!("PNG 그림 (*.png)"), pszSpec: w!("*.png") },
];
// NR-23 4차: the inline picture command also takes the formats the engine paints.
const PICTURE_FILTER: [COMDLG_FILTERSPEC; 1] = [COMDLG_FILTERSPEC {
    pszName: w!("그림 (*.png;*.jpg;*.jpeg;*.bmp;*.tif;*.tiff)"),
    pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.tif;*.tiff"),
}];
const PICTURE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "bmp", "tif", "tiff"];
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_CDROM: u32 = 5;
const DRIVE_RAMDISK: u32 = 6;

#[derive(Debug)]
pub(crate) enum ImageFileDialogError {
    InvalidOwner,
    NonLocalPath,
    UnsupportedExtension,
    Dialog(FileDialogError),
    UnsupportedPictureExtension,
}

impl From<FileDialogError> for ImageFileDialogError {
    fn from(error: FileDialogError) -> Self {
        Self::Dialog(error)
    }
}

impl From<Error> for ImageFileDialogError {
    fn from(error: Error) -> Self {
        Self::Dialog(FileDialogError::Windows(error))
    }
}

impl fmt::Display for ImageFileDialogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOwner => output.write_str("현재 편집기 창에서 그림 선택을 열 수 없습니다."),
            Self::NonLocalPath => output.write_str("로컬 Windows 드라이브에 있는 PNG 그림을 선택하세요."),
            Self::UnsupportedExtension => output.write_str("확장자가 .png인 그림을 선택하세요."),
            Self::Dialog(error) => write!(output, "{error}"),
            Self::UnsupportedPictureExtension => output.write_str("확장자가 .png·.jpg·.jpeg·.bmp·.tif·.tiff인 그림을 선택하세요."),
        }
    }
}

impl std::error::Error for ImageFileDialogError {}

/// Uses the owning UI thread to choose one existing PNG path. Cancelling returns `None`.
pub(crate) fn open_png(owner: HWND) -> Result<Option<PathBuf>, ImageFileDialogError> {
    validate_owner(owner)?;
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_picker(&PNG_FILTER, w!("삽입할 PNG 그림 선택"))?;
    selected_png(&dialog, owner)
}

/// NR-23 4차: chooses one existing local PNG, JPEG, BMP or TIFF path for an inline picture.
/// Cancelling returns `None`.
pub(crate) fn open_picture(owner: HWND) -> Result<Option<PathBuf>, ImageFileDialogError> {
    validate_owner(owner)?;
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_picker(&PICTURE_FILTER, w!("삽입할 그림 선택"))?;
    let path = selected_filesystem_path(&dialog, owner)?;
    if let Some(path) = &path {
        validate_picture_path(path)?;
    }
    Ok(path)
}

fn validate_owner(owner: HWND) -> Result<(), ImageFileDialogError> {
    windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut process)) };
    if thread != 0 && thread == unsafe { GetCurrentThreadId() } && process == std::process::id() {
        Ok(())
    } else {
        Err(ImageFileDialogError::InvalidOwner)
    }
}

fn configured_picker(filter: &[COMDLG_FILTERSPEC], title: PCWSTR) -> Result<IFileOpenDialog, ImageFileDialogError> {
    let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)? };
    unsafe {
        dialog.SetClientGuid(&IMAGE_PICKER_CLIENT)?;
        let options = dialog.GetOptions()?
            & !(FOS_ALLOWMULTISELECT | FOS_ALLNONSTORAGEITEMS | FOS_CREATEPROMPT | FOS_NOVALIDATE | FOS_PICKFOLDERS);
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST
            | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT | FOS_NODEREFERENCELINKS)?;
        dialog.SetFileTypes(filter)?;
        dialog.SetFileTypeIndex(1)?;
        dialog.SetTitle(title)?;
        dialog.SetOkButtonLabel(w!("선택"))?;
    }
    Ok(dialog)
}

fn selected_png(dialog: &IFileDialog, owner: HWND) -> Result<Option<PathBuf>, ImageFileDialogError> {
    let path = selected_filesystem_path(dialog, owner)?;
    if let Some(path) = &path {
        validate_png_path(path)?;
    }
    Ok(path)
}

fn validate_png_path(path: &Path) -> Result<(), ImageFileDialogError> {
    if drive_letter(path).is_some() && !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("png")) {
        return Err(ImageFileDialogError::UnsupportedExtension);
    }
    validate_local_drive(path)
}

fn validate_picture_path(path: &Path) -> Result<(), ImageFileDialogError> {
    let supported = path.extension().and_then(|extension| extension.to_str())
        .is_some_and(|extension| PICTURE_EXTENSIONS.iter().any(|known| extension.eq_ignore_ascii_case(known)));
    if drive_letter(path).is_some() && !supported {
        return Err(ImageFileDialogError::UnsupportedPictureExtension);
    }
    validate_local_drive(path)
}

fn validate_local_drive(path: &Path) -> Result<(), ImageFileDialogError> {
    let Some(drive) = drive_letter(path) else { return Err(ImageFileDialogError::NonLocalPath) };
    windows::core::link!("kernel32.dll" "system" fn GetDriveTypeW(root: PCWSTR) -> u32);
    let root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
    // Query the volume kind without reading or opening the selected image.
    let kind = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    if matches!(kind, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_CDROM | DRIVE_RAMDISK) {
        Ok(())
    } else {
        Err(ImageFileDialogError::NonLocalPath)
    }
}

fn drive_letter(path: &Path) -> Option<u8> {
    if !path.is_absolute() {
        return None;
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else { return None };
    match prefix.kind() {
        Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => Some(drive),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;
    use std::os::windows::ffi::OsStrExt;
    use std::process::Command;
    use std::rc::Rc;
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};
    use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL, ERROR_CANCELLED, LPARAM, WPARAM};
    use windows::Win32::System::Ole::IOleWindow;
    use windows::Win32::UI::Shell::{
        FDE_OVERWRITE_RESPONSE, FDE_SHAREVIOLATION_RESPONSE, FDEOR_REFUSE, FDESVR_REFUSE,
        IFileDialogEvents, IFileDialogEvents_Impl, IShellItem, SHCreateItemFromParsingName,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GW_OWNER, GetDlgItem, GetWindow, IDOK, PostMessageW,
        WINDOW_EX_STYLE, WM_COMMAND, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{HRESULT, Interface, Ref, Result as WinResult, implement};

    const CHILD_DIR: &str = "JUEONY_IMAGE_FILE_DIALOG_TEST_DIRECTORY";
    const IMAGE: &str = "합성 그림 📝.PNG";
    const OTHER: &str = "합성 자료.txt";
    const PNG: &[u8] = &[
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13,
        73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2,
        0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84,
        120, 156, 99, 48, 41, 155, 2, 0, 2, 32, 1, 63, 212, 17,
        101, 144, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    #[test]
    fn validates_local_absolute_paths_and_a_case_insensitive_png_extension() {
        let scratch = tempfile::tempdir().unwrap();
        assert!(validate_png_path(&scratch.path().join(IMAGE)).is_ok());
        assert!(matches!(
            validate_png_path(&scratch.path().join("사진.png.jpg")), Err(ImageFileDialogError::UnsupportedExtension)
        ));
        assert!(matches!(
            validate_png_path(&scratch.path().join(OTHER)), Err(ImageFileDialogError::UnsupportedExtension)
        ));
        for value in [r"\\server\shared\image.png", r"\\?\UNC\server\shared\image.png", r"C:image.png", "image.png"] {
            assert!(matches!(validate_png_path(Path::new(value)), Err(ImageFileDialogError::NonLocalPath)), "{value:?}");
        }
        assert!(matches!(open_png(HWND::default()), Err(ImageFileDialogError::InvalidOwner)));
    }

    /// NR-23 4차: the picture command takes PNG, JPEG, BMP and TIFF names in any letter case.
    #[test]
    fn validates_local_absolute_paths_and_picture_extensions() {
        let scratch = tempfile::tempdir().unwrap();
        for name in [IMAGE, "사진.JPG", "사진.jpeg", "도면.bmp", "스캔.TIF", "스캔.tiff"] {
            assert!(validate_picture_path(&scratch.path().join(name)).is_ok(), "{name}");
        }
        for name in [OTHER, "움직임.gif", "사진.jpg.txt", "확장자 없음"] {
            assert!(matches!(
                validate_picture_path(&scratch.path().join(name)), Err(ImageFileDialogError::UnsupportedPictureExtension)
            ), "{name}");
        }
        for value in [r"\server\shared\image.jpg", r"C:image.bmp", "image.tif"] {
            assert!(matches!(validate_picture_path(Path::new(value)), Err(ImageFileDialogError::NonLocalPath)), "{value:?}");
        }
        assert!(matches!(open_picture(HWND::default()), Err(ImageFileDialogError::InvalidOwner)));
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn native_picker_filters_png_cancels_and_returns_an_existing_local_file() {
        if let Some(directory) = env::var_os(CHILD_DIR) {
            exercise_dialogs(Path::new(&directory), |_| {});
            return;
        }
        let scratch = tempfile::tempdir().unwrap();
        fs::write(scratch.path().join(IMAGE), PNG).unwrap();
        fs::write(scratch.path().join(OTHER), b"synthetic non-PNG file").unwrap();
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--exact", "image_file_dialog::tests::native_picker_filters_png_cancels_and_returns_an_existing_local_file", "--ignored"])
            .env(CHILD_DIR, scratch.path()).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(35);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "image picker child failed: {status}");
                break;
            }
            if Instant::now() >= deadline {
                child.kill().expect("terminate the test-owned child");
                let _ = child.wait();
                panic!("image file dialog smoke timed out");
            }
            thread::sleep(Duration::from_millis(25));
        }
        assert_eq!(fs::read(scratch.path().join(IMAGE)).unwrap(), PNG);
        assert_eq!(fs::read(scratch.path().join(OTHER)).unwrap(), b"synthetic non-PNG file");
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    pub(crate) fn exercise_synthetic_png_picker(verified: impl FnMut(bool)) {
        let scratch = tempfile::tempdir().unwrap();
        fs::write(scratch.path().join(IMAGE), PNG).unwrap();
        fs::write(scratch.path().join(OTHER), b"synthetic non-PNG file").unwrap();
        exercise_dialogs(scratch.path(), verified);
    }

    fn exercise_dialogs(directory: &Path, mut verified: impl FnMut(bool)) {
        let _apartment = DialogApartment::enter().unwrap();
        let owner = Owner::new().unwrap();
        let initial_directory = env::current_dir().unwrap();
        validate_owner(owner.0).unwrap();
        let source: Vec<_> = directory.as_os_str().encode_wide().chain([0]).collect();
        let folder: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(source.as_ptr()), None) }.unwrap();
        let filename: Vec<_> = IMAGE.encode_utf16().chain([0]).collect();
        for cancel in [true, false] {
            let dialog = configured_picker(&PNG_FILTER, w!("삽입할 PNG 그림 선택")).unwrap();
            unsafe {
                let options = dialog.GetOptions().unwrap();
                assert_eq!(options & (FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST), FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST);
                assert_eq!(options & (FOS_PICKFOLDERS | FOS_ALLOWMULTISELECT), Default::default());
                assert_eq!(dialog.GetFileTypeIndex().unwrap(), 1);
                // The test keeps all Shell state in its own client namespace.
                dialog.SetClientGuid(&GUID::from_u128(0xa2d88b40_ce73_47b8_9305_73f549f3d6b2)).unwrap();
                dialog.SetFolder(&folder).unwrap();
                dialog.SetFileName(PCWSTR(filename.as_ptr())).unwrap();
            }
            let shown = Rc::new(Cell::new(false));
            let admitted = Rc::new(Cell::new(false));
            let driver: IFileDialogEvents = Driver {
                owner: owner.0, cancel, shown: shown.clone(), admitted: admitted.clone(),
            }.into();
            let cookie = unsafe { dialog.Advise(&driver) }.unwrap();
            let result = selected_png(&dialog, owner.0).unwrap();
            unsafe {
                dialog.Unadvise(cookie).unwrap();
                let _ = dialog.ClearClientData();
            }
            assert!(shown.get(), "expected an actual owned native file picker");
            assert_eq!(admitted.get(), !cancel);
            assert_eq!(env::current_dir().unwrap(), initial_directory);
            if cancel {
                assert!(result.is_none());
            } else {
                let returned = fs::canonicalize(result.unwrap()).unwrap();
                assert_eq!(returned, fs::canonicalize(directory.join(IMAGE)).unwrap());
            }
            verified(cancel);
        }
    }

    struct Owner(HWND);

    impl Owner {
        fn new() -> WinResult<Self> {
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Jueony image picker fixture"),
                    WS_OVERLAPPEDWINDOW, 20, 20, 310, 230, None, None, None, None,
                ).map(Self)
            }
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
        shown: Rc<Cell<bool>>,
        admitted: Rc<Cell<bool>>,
    }

    #[allow(non_snake_case)]
    impl IFileDialogEvents_Impl for Driver_Impl {
        fn OnFolderChange(&self, source: Ref<IFileDialog>) -> WinResult<()> {
            if self.shown.replace(true) {
                return Ok(());
            }
            let dialog = source.ok()?;
            let native: IOleWindow = dialog.cast()?;
            let hwnd = unsafe { native.GetWindow()? };
            if validate_owner(hwnd).is_err() || unsafe { GetWindow(hwnd, GW_OWNER)? } != self.owner {
                let _ = unsafe { dialog.Close(E_ACCESSDENIED) };
                return Err(Error::new(E_FAIL, "unexpected image picker owner"));
            }
            if self.cancel {
                return unsafe { dialog.Close(HRESULT::from_win32(ERROR_CANCELLED.0)) };
            }
            let button = unsafe { GetDlgItem(Some(hwnd), IDOK.0)? };
            unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(IDOK.0 as usize), LPARAM(button.0 as isize)) }
        }

        fn OnFileOk(&self, _: Ref<IFileDialog>) -> WinResult<()> {
            self.admitted.set(true);
            Ok(())
        }

        fn OnFolderChanging(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<()> { Ok(()) }
        fn OnSelectionChange(&self, _: Ref<IFileDialog>) -> WinResult<()> { Ok(()) }
        fn OnTypeChange(&self, _: Ref<IFileDialog>) -> WinResult<()> { Ok(()) }

        fn OnShareViolation(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<FDE_SHAREVIOLATION_RESPONSE> { Ok(FDESVR_REFUSE) }
        fn OnOverwrite(&self, _: Ref<IFileDialog>, _: Ref<IShellItem>) -> WinResult<FDE_OVERWRITE_RESPONSE> { Ok(FDEOR_REFUSE) }
    }
}
