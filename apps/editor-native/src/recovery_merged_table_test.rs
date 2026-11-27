use super::*;
use crate::window::{MenuCommand, window_tabs_test::{click_table_cell, edit_menu_enabled}};
use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};

const CASE: &str = "window::recovery_process_test::recovery_merged_table_test::g035_merged_table_recovers_after_forced_exit";

#[test]
#[ignore = "requires permission to create a private desktop in the Windows window station"]
fn g035_merged_table_recovers_after_forced_exit() {
    if let Some(root) = env::var_os(ROOT_ENV) {
        let root = isolated_child_profile(Path::new(&root));
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        let desktop = env::var(DESKTOP_ENV).unwrap();
        join_test_desktop(&desktop);
        let format = match env::var(FORMAT_ENV).as_deref() {
            Ok("hwp") => DocumentFormat::Hwp,
            Ok("hwpx") => DocumentFormat::Hwpx,
            _ => panic!("missing fixture format"),
        };
        match env::var(ROLE_ENV).as_deref() {
            Ok("writer") => merge_and_publish(&root, format),
            Ok("restore") => restore_merged_table(&root, format, &desktop),
            Ok("foreign") => run_foreign_workspace(&root, format),
            _ => panic!("missing child role"),
        }
        return;
    }
    on_recovery_process_desktop("merged-table", run_cases);
}

fn run_cases(desktop: &str) {
    let mut editor = open();
    let seed = editor.open_document(include_bytes!("../tests/fixtures/narrow-table.hwpx")).unwrap();
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
        let root = scratch.path().canonicalize().unwrap();
        fs::write(root.join(FIXTURE_MARKER), root.file_name().unwrap().to_str().unwrap()).unwrap();
        let source = source_path(&root, format);
        let original = editor.encode_document(seed, format).unwrap();
        fs::write(&source, &original).unwrap();
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::Recovery).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "이웃 업무" }).unwrap();
        let foreign = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "병합 업무" }).unwrap();
        let owner = workspaces.state().active_workspace().unwrap();
        let location = profile.clone().scope_recovery().unwrap();
        let mut writer = TestChild::start_for(CASE, &root, format, "writer", desktop);
        wait_until(WAIT_LIMIT, || {
            assert!(writer.0.try_wait().unwrap().is_none(), "writer exited before recovery checkpoint");
            root.join(PUBLISHED_MARKER).is_file().then_some(())
        }).expect("the real recovery timer must publish");
        writer.0.kill().unwrap();
        assert!(!writer.wait_for_exit(WAIT_LIMIT).unwrap().success());

        let directory = location.existing().unwrap().unwrap();
        let store = DraftRecovery::open(&directory).unwrap();
        let [id]: [DraftId; 1] = store.drafts().unwrap().try_into().expect("one owner draft");
        let draft = store.read(&id).unwrap().unwrap();
        let metadata = draft.metadata().unwrap();
        assert!(metadata.dirty && draft.has_verified_integrity_envelope());
        assert_eq!(metadata.workspace_id, Some(owner.get()));
        assert_eq!(draft.format(), format);
        let record = fs::read_dir(&directory).unwrap().map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
        let checkpoint = fs::read(&record).unwrap();
        for (workspace, role) in [(foreign, "foreign"), (owner, "restore")] {
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            if workspace == foreign {
                let foreign_directory = profile.clone().scope_recovery().unwrap().ensure().unwrap();
                let foreign_store = DraftRecovery::open(&foreign_directory).unwrap();
                assert!(foreign_store.read(&id).unwrap().is_none());
            }
            let mut child = TestChild::start_for(CASE, &root, format, role, desktop);
            assert!(child.wait_for_exit(WAIT_LIMIT).unwrap().success(), "{format:?} {role}");
            assert_eq!(store.drafts().unwrap(), [id.clone()]);
            assert_eq!(fs::read(&record).unwrap(), checkpoint);
            assert_eq!(fs::read(&source).unwrap(), original);
        }
        eprintln!("{format:?}: timer, forced exit, foreign denial and restored merged table passed");
    }
}

fn assert_merged_table(window: &Window) {
    let preview = window.state.preview.borrow();
    let page = preview.page().unwrap();
    assert_eq!(page.table_cells.len(), 2);
    let [merged] = page.merged_cells.as_slice() else { panic!("expected exactly one merged region") };
    assert_eq!((merged.row, merged.column), (0, 0));
    assert!(page.table_cells.iter().all(|cell| cell.table == merged.table && cell.row == 1));
}

fn merge_and_publish(root: &Path, format: DocumentFormat) {
    let window = show_test_window();
    let (hwnd, state) = (window.hwnd, &window.state);
    state.enable_document_tabs(hwnd).unwrap();
    state.restore_on_startup(hwnd);
    let source = source_path(root, format);
    state.open_document_path(hwnd, source.clone());
    assert_eq!(state.preview.borrow().page().unwrap().table_cells.len(), 4);
    click_table_cell(&window, 0, 1, false);
    history_command(&window, MenuCommand::MarkMergeStart);
    click_table_cell(&window, 0, 0, false);
    assert!(edit_menu_enabled(hwnd, MenuCommand::MergeTableCells));
    history_command(&window, MenuCommand::MergeTableCells);
    assert_merged_table(&window);
    assert!(state.preview.borrow().has_unsaved_changes());
    assert!(edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
    let location = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap().scope_recovery().unwrap();
    let mut published = false;
    let mut message = MSG::default();
    loop {
        assert!(unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0);
        let tick = message.hwnd == hwnd && message.message == WM_TIMER && message.wParam.0 == RECOVERY_TIMER;
        unsafe { DispatchMessageW(&message); }
        if tick && !published
            && let Some(directory) = location.existing().unwrap()
            && !DraftRecovery::open(&directory).unwrap().drafts().unwrap().is_empty()
        {
            write_signal(root, PUBLISHED_MARKER, b"verified merged table checkpoint");
            published = true;
        }
    }
}

fn restore_merged_table(root: &Path, format: DocumentFormat, desktop: &str) {
    let window = show_test_window();
    let (hwnd, state) = (window.hwnd, &window.state);
    state.enable_document_tabs(hwnd).unwrap();
    let tab = state.active_document_tab();
    let raw_owner = hwnd.0.addr();
    let desktop = desktop.to_owned();
    let driver = thread::spawn(move || {
        join_test_desktop(&desktop);
        let owner = HWND(raw_owner as *mut c_void);
        let (dialog, button) = wait_until(WAIT_LIMIT, || find_recovery_yes(owner, std::process::id())).unwrap();
        unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(IDYES.0 as usize), LPARAM(button.0 as isize)) }.unwrap();
    });
    state.restore_on_startup(hwnd);
    driver.join().unwrap();
    assert_eq!(state.active_document_tab(), tab);
    {
        let preview = state.preview.borrow();
        assert!(preview.has_unsaved_changes());
        assert!(preview.file_path().is_none());
        assert_eq!(preview.preferred_format(), format);
    }
    assert_merged_table(&window);
    // Draft snapshots carry document content, but no table selection token.
    assert!(!edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
    click_table_cell(&window, 0, 0, true);
    assert!(edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
    assert!(state.create_document_tab(hwnd, Some(source_path(root, format))));
    assert_eq!(state.preview.borrow().page().unwrap().table_cells.len(), 4);
    assert!(!state.preview.borrow().has_unsaved_changes());
    assert!(!edit_menu_enabled(hwnd, MenuCommand::SplitTableCell));
}
