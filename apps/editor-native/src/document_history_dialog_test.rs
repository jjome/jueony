use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::Error,
};

#[test]
fn modal_selects_actual_git_hwp_and_hwpx() {
    std::thread::spawn(|| {
        use std::{ffi::c_void, ptr::null};
        use windows::Win32::Foundation::HANDLE;
        use windows::core::{BOOL, PCWSTR};
        windows::core::link!("user32.dll" "system" fn CreateDesktopW(
            name: PCWSTR, device: PCWSTR, mode: *const c_void, flags: u32,
            access: u32, attributes: *const c_void
        ) -> HANDLE);
        windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
        let name: Vec<_> = format!("Jueony-History-{}", std::process::id()).encode_utf16().chain([0]).collect();
        let desktop = unsafe { CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), null(), 0, 0x0087, null()) };
        assert!(!desktop.is_invalid(), "{}", Error::from_thread());
        assert!(unsafe { SetThreadDesktop(desktop) }.as_bool());
        exercise();
    }).join().unwrap();
}

fn exercise() {
    use std::cell::Cell;
    use windows::Win32::Foundation::{LRESULT, WPARAM};
    use windows::core::{PCWSTR, w};
    thread_local! { static ROW: Cell<isize> = const { Cell::new(0) }; }
    unsafe extern "system" fn owner_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_ENTERIDLE && w.0 == MSGF_DIALOGBOX as usize {
            let dlg = HWND(l.0 as _);
            let list = unsafe { GetDlgItem(Some(dlg), i32::from(super::ROWS)).unwrap() };
            let row = ROW.get();
            let count = unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0;
            let command = if row < 0 || count != 1 { IDCANCEL } else {
                unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(row as usize)), None); }
                IDOK
            };
            unsafe { SendMessageW(dlg, WM_COMMAND, Some(WPARAM(command.0 as usize)), None) };
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
        let class = w!("Jueony.HistoryDialog.Test");
        assert_ne!(RegisterClassW(&WNDCLASSW { hInstance: instance, lpszClassName: class,
            lpfnWndProc: Some(owner_proc), ..Default::default() }), 0);
        let owner = CreateWindowExW(WINDOW_EX_STYLE(0), class, PCWSTR::null(), WS_OVERLAPPEDWINDOW,
            0, 0, 400, 300, None, None, Some(instance), None).unwrap();
        use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange, open,
            workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore}};
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) = store.apply(WorkspaceCommand::CreateWorkspace {
            name: "업무",
        }).unwrap() else { panic!("workspace") };
        store.set_work_root(workspace, Some(&root)).unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let WorkspaceChange::WorkspaceCreated(neighbor) = store.apply(WorkspaceCommand::CreateWorkspace {
            name: "이웃 업무",
        }).unwrap() else { panic!("workspace") };
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        let mut other_store = WorkspaceStore::open(scratch.path()).unwrap();
        let mut editor = open();
        for (extension, format) in [("hwp", DocumentFormat::Hwp), ("hwpx", DocumentFormat::Hwpx)] {
            let source = root.join(format!("source.{extension}"));
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank,
                range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: extension,
            }).unwrap();
            editor.save_new_file(version, source.clone()).unwrap();
            editor.save_workspace_document(version, &mut store, workspace, "doc", "same").unwrap().history.unwrap();
            let expected = std::fs::read(&source).unwrap();
            ROW.set(0);
            let selected = super::choose_workspace_version(owner, &mut store, workspace, "doc", format, || true).unwrap();
            assert_eq!(selected.as_deref(), Some(expected.as_slice()));
            assert!(matches!(super::choose_workspace_version(owner, &mut store, workspace, "doc", format, || false),
                Err(super::ChooseError::Stale)));
            assert!(matches!(super::choose_workspace_version(owner, &mut store, workspace, "doc", format, || {
                other_store.apply(WorkspaceCommand::SwitchWorkspace { workspace: neighbor }).unwrap();
                true
            }), Err(super::ChooseError::Stale)));
            other_store.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            ROW.set(-1);
            assert!(super::choose_workspace_version(owner, &mut store, workspace, "doc", format, || panic!("cancel"))
                .unwrap().is_none());
            ROW.set(0);
            let reference = scratch.path().join("DocumentHistory")
                .join(format!("workspace-{}.git/refs/documents/646f63/{extension}/73616d65", workspace.get()));
            assert!(matches!(super::choose_workspace_version(owner, &mut store, workspace, "doc", format, || {
                std::fs::remove_file(reference).unwrap();
                true
            }), Err(super::ChooseError::Stale)));
            assert_eq!(std::fs::read(source).unwrap(), expected);
        }

        DestroyWindow(owner).unwrap();
        UnregisterClassW(class, Some(instance)).unwrap();
    }
}
