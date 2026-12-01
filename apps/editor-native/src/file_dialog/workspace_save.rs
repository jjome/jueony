use std::{os::windows::ffi::OsStrExt, path::{Path, PathBuf}};

use jueony_editor_native::workspaces::{
    FolderRelativePath, ResolvedWorkspaceDirectory, WorkspaceId, WorkspaceRootError, WorkspaceStore,
};
use windows::Win32::UI::Shell::SHCreateItemFromParsingName;

use super::{
    DialogApartment, DocumentFormat, FileDialogError, HWND, IFileSaveDialog, PCWSTR,
    configured_save_dialog, save_new_document, show_new_document_dialog,
};

struct StartScope {
    profile: PathBuf,
    workspace: WorkspaceId,
    revision: u64,
}

impl StartScope {
    fn prepare(profile: &Path) -> Result<Option<(Self, ResolvedWorkspaceDirectory)>, FileDialogError> {
        let store = WorkspaceStore::open(profile).map_err(|_| FileDialogError::WorkspaceSaveFolderUnavailable)?;
        let Some(workspace) = store.state().active_workspace() else { return Ok(None) };
        if store.state().workspace(workspace).and_then(|workspace| workspace.work_root()).is_none() {
            return Ok(None);
        }
        let root = store.resolve_work_root_directory(workspace, &FolderRelativePath::root())
            .map_err(|_| FileDialogError::WorkspaceSaveFolderUnavailable)?;
        let scope = Self { profile: store.directory().to_owned(), workspace, revision: store.state().revision() };
        Ok(Some((scope, root)))
    }
}

/// Shows the initial-save dialog for an unbound document and scopes the eventual write.
/// Callers must keep their own document/tab revision check in the write callback.
pub(crate) fn save_first_workspace_document<T>(
    owner: HWND, format: DocumentFormat, workspace_profile: Option<&Path>,
    write: impl FnOnce(PathBuf) -> T,
) -> Result<Option<T>, FileDialogError> {
    let start = workspace_profile.map(StartScope::prepare).transpose()?.flatten();
    let Some((scope, initial_root)) = start else {
        return save_new_document(owner, format).map(|target| target.map(write));
    };
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some(target) = super::modal_test::WORKSPACE_FIRST_SAVE_RESULT.take() {
        drop(initial_root);
        return target.map(|path| write_checked(scope, path, write)).transpose();
    }
    let _apartment = DialogApartment::enter()?;
    let dialog = configured_save_dialog(format)?;
    set_start_folder(&dialog, initial_root.path())?;
    drop(initial_root);
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    super::modal_test::select_test_document_format(&dialog, format);
    let target = select_destination(&dialog, owner)?;
    target.map(|path| write_checked(scope, path, write)).transpose()
}

fn select_destination(dialog: &IFileSaveDialog, owner: HWND) -> Result<Option<PathBuf>, FileDialogError> {
    #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
    if let Some((path, cancel)) = super::modal_test::WORKSPACE_FIRST_SAVE_REQUEST.take() {
        return super::modal_test::drive_workspace_first_save(dialog, owner, &path, cancel)
            .map(super::new_destination).transpose();
    }
    show_new_document_dialog(dialog, owner)
}

fn set_start_folder(dialog: &IFileSaveDialog, root: &Path) -> Result<(), FileDialogError> {
    let units: Vec<_> = root.as_os_str().encode_wide().collect();
    // The store returns verbatim local paths; the Shell expects drive spelling.
    let drive_path = units.strip_prefix(&[92, 92, 63, 92]).unwrap_or(&units);
    let path: Vec<_> = drive_path.iter().copied().chain([0]).collect();
    let item: windows::Win32::UI::Shell::IShellItem =
        unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)? };
    // SetFolder takes precedence over the Shell's last-used folder for this dialog.
    unsafe { dialog.SetFolder(&item)? };
    Ok(())
}

fn write_checked<T>(scope: StartScope, path: PathBuf, write: impl FnOnce(PathBuf) -> T) -> Result<T, FileDialogError> {
    let mut store = WorkspaceStore::open(&scope.profile).map_err(|_| FileDialogError::WorkspaceSaveScopeChanged)?;
    let _workspace = store.guard_workspace_activation(scope.workspace.get(), scope.revision)
        .map_err(|_| FileDialogError::WorkspaceSaveScopeChanged)?;
    let parent = path.parent().ok_or(FileDialogError::InvalidWorkspaceSaveDestination)?;
    let name = path.file_name().ok_or(FileDialogError::InvalidWorkspaceSaveDestination)?;
    let name = FolderRelativePath::parse(Path::new(name))
        .map_err(|_| FileDialogError::InvalidWorkspaceSaveDestination)?;
    let held = store.resolve_work_root_save_parent(scope.workspace, parent).map_err(|error| match error {
        WorkspaceRootError::IdentityChanged | WorkspaceRootError::NotAssigned | WorkspaceRootError::Store(_) =>
            FileDialogError::WorkspaceSaveScopeChanged,
        WorkspaceRootError::OutsideRoot | WorkspaceRootError::Folder(_) =>
            FileDialogError::InvalidWorkspaceSaveDestination,
    })?;
    let path = super::new_destination(held.path().join(name.as_path()))?;
    Ok(write(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::workspaces::WorkspaceCommand;
    use std::{cell::Cell, fs};

    fn workspace(store: &mut WorkspaceStore, name: &str) -> WorkspaceId {
        store.apply(WorkspaceCommand::CreateWorkspace { name }).unwrap();
        store.state().active_workspace().unwrap()
    }

    #[test]
    fn first_workspace_save_rejects_changed_work_and_moved_root_before_write() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("original");
        for path in [&profile, &root] { fs::create_dir(path).unwrap(); }
        let mut store = WorkspaceStore::open(&profile).unwrap();
        assert!(StartScope::prepare(&profile).unwrap().is_none());
        let first = workspace(&mut store, "원래 업무");
        let second = workspace(&mut store, "다른 업무");
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
        store.set_work_root(first, Some(&root)).unwrap();
        let target = root.join("must-not-exist.hwpx");
        let next = || {
            let (scope, checked) = StartScope::prepare(&profile).unwrap().unwrap();
            drop(checked);
            scope
        };
        let untouched = Cell::new(true);
        let write = |_| untouched.set(false);
        let switched = next();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
        assert!(matches!(write_checked(switched, target.clone(), write), Err(FileDialogError::WorkspaceSaveScopeChanged)));
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
        let relocated = next();
        let moved = scratch.path().join("moved");
        fs::rename(&root, &moved).unwrap();
        fs::create_dir(&root).unwrap();
        assert!(matches!(write_checked(relocated, target.clone(), write), Err(FileDialogError::WorkspaceSaveScopeChanged)));
        assert!(matches!(StartScope::prepare(&profile), Err(FileDialogError::WorkspaceSaveFolderUnavailable)));
        assert!(untouched.get() && !target.exists() && !moved.join("must-not-exist.hwpx").exists());
    }

    #[test]
    fn guarded_first_save_refuses_outside_reparse_and_moved_parent() {
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let root = scratch.path().join("work");
        let child = root.join("child");
        let outside = scratch.path().join("work-other");
        let moved = scratch.path().join("moved");
        for path in [&profile, &root, &child, &outside] { fs::create_dir(path).unwrap(); }
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let id = workspace(&mut store, "작업 폴더 경계");
        store.set_work_root(id, Some(&root)).unwrap();
        let next = || {
            let (scope, checked) = StartScope::prepare(&profile).unwrap().unwrap();
            drop(checked);
            scope
        };
        let reject = |target| {
            assert!(matches!(
                write_checked(next(), target, |_| panic!("invalid destination reached the writer")),
                Err(FileDialogError::InvalidWorkspaceSaveDestination)
            ));
        };
        reject(outside.join("outside.hwpx"));

        let alias = root.join("junction");
        let output = std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/j"])
            .arg(&alias).arg(&outside).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        reject(alias.join("redirected.hwp"));
        fs::remove_dir(&alias).unwrap();

        let child_target = child.join("child.hwpx");
        write_checked(next(), child_target.clone(), |checked| {
            assert!(fs::rename(&child, &moved).is_err(), "checked parent must stay pinned during write");
            fs::OpenOptions::new().write(true).create_new(true).open(checked).unwrap();
        }).unwrap();
        fs::rename(&child, &moved).unwrap();
        reject(child.join("late.hwpx"));
        assert!(moved.join("child.hwpx").is_file());
        assert!(!moved.join("late.hwpx").exists());
        assert_eq!(outside.read_dir().unwrap().count(), 0);
    }

    #[cfg(feature = "native-isolated-desktop-tests")]
    #[test]
    fn first_workspace_save_starts_in_active_root_for_both_formats() {
        use std::ffi::c_void;
        use windows::Win32::{
            Foundation::HANDLE,
            UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP},
        };
        use windows::core::{BOOL, w};
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
            mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
        windows::core::link!("user32.dll" "system" fn GetThreadDesktop(thread: u32) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);
        windows::core::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> u32);

        let prior = unsafe { GetThreadDesktop(GetCurrentThreadId()) };
        let name: Vec<_> = format!("Jueony-WorkRootSave-{}", std::process::id()).encode_utf16().chain([0]).collect();
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(),
            std::ptr::null(), 0, 0x0087, std::ptr::null()) };
        assert!(!desktop.is_invalid() && unsafe { SetThreadDesktop(desktop) }.as_bool());
        let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("첫 저장 검사"),
            WS_POPUP, 0, 0, 200, 100, None, None, None, None) }.unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let profile = scratch.path().join("profile");
        let alpha = scratch.path().join("첫 폴더");
        let beta = scratch.path().join("둘째 폴더");
        for path in [&profile, &alpha, &beta] { fs::create_dir(path).unwrap(); }
        let mut store = WorkspaceStore::open(&profile).unwrap();
        let first = workspace(&mut store, "첫 업무");
        store.set_work_root(first, Some(&alpha)).unwrap();
        let second = workspace(&mut store, "둘째 업무");
        store.set_work_root(second, Some(&beta)).unwrap();

        let mut editor = jueony_editor_native::open();
        let blank = editor.create_document().unwrap();
        for (id, root, format, file) in [(first, &alpha, DocumentFormat::Hwp, "new.hwp"),
            (second, &beta, DocumentFormat::Hwpx, "new.hwpx")]
        {
            store.apply(WorkspaceCommand::SwitchWorkspace { workspace: id }).unwrap();
            let target = root.join(file);
            super::super::modal_test::WORKSPACE_FIRST_SAVE_REQUEST.set(Some((target.clone(), true)));
            assert!(save_first_workspace_document(owner, format, Some(&profile), |_| panic!("cancel must not write"))
                .unwrap().is_none());
            // A failed hook check also reads as a cancel; it must not pass as one.
            assert_eq!(super::super::modal_test::take_hook_failure(), None);
            let bytes = editor.encode_document(blank, format).unwrap();
            super::super::modal_test::WORKSPACE_FIRST_SAVE_REQUEST.set(Some((target.clone(), false)));
            let saved = save_first_workspace_document(owner, format, Some(&profile), |path| {
                use std::io::Write;
                fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap().write_all(&bytes).unwrap();
                path
            }).unwrap().unwrap();
            assert_eq!(super::super::modal_test::take_hook_failure(), None);
            assert_eq!(fs::canonicalize(saved).unwrap(), fs::canonicalize(&target).unwrap());
            assert_eq!(fs::read(&target).unwrap(), bytes);
            editor.open_document(&bytes).unwrap();
        }
        assert!(!alpha.join("new.hwpx").exists() && !beta.join("new.hwp").exists());
        unsafe {
            DestroyWindow(owner).unwrap();
            if !SetThreadDesktop(prior).as_bool() || !CloseDesktop(desktop).as_bool() {
                assert_eq!(windows::core::Error::from_thread().code().0 as u32, 0x8007_00AA);
            }
        }
    }
}
