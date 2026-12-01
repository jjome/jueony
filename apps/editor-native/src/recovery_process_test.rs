use std::{
    env, ffi::c_void, fs,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

use jueony_editor_native::{DocumentFormat, DraftId, DraftRecovery, DraftSnapshot, FileError, Paragraph, ReplaceText, TextRange, open};
use windows::{
    Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_OWNER, GetClassNameW, GetDlgItem, GetWindow, GetWindowTextW,
        GetWindowThreadProcessId, PostMessageW, SW_SHOWNOACTIVATE, SendMessageW,
    },
    Win32::Foundation::HANDLE,
    core::{BOOL, Error, PCWSTR},
};

use super::{
    DispatchMessageW, GetMessageW, HWND, IDYES, LPARAM, MSG, ProfileArea, ProfileDirectory,
    RECOVERY_TIMER, ShowWindow, TranslateMessage, WM_CHAR, WM_COMMAND, WM_TIMER, WPARAM, Window,
    configure_dpi,
};

const TEST_NAME: &str = "window::recovery_process_test::forced_editor_exit_restores_both_native_formats";
#[cfg(feature = "native-isolated-desktop-tests")]
#[path = "recovery_merged_table_test.rs"]
mod recovery_merged_table_test;
#[cfg(feature = "native-isolated-desktop-tests")]
#[path = "recovery_claim_process_test.rs"]
mod recovery_claim_process_test;
#[cfg(feature = "native-isolated-desktop-tests")]
const MIXED_TEST_NAME: &str = "window::recovery_process_test::g035_mixed_drafts_reopen_in_the_owner_workspace";
const ROOT_ENV: &str = "JUEONY_RECOVERY_PROCESS_TEST_ROOT";
const ROLE_ENV: &str = "JUEONY_RECOVERY_PROCESS_TEST_ROLE";
const FORMAT_ENV: &str = "JUEONY_RECOVERY_PROCESS_TEST_FORMAT";
const DESKTOP_ENV: &str = "JUEONY_RECOVERY_PROCESS_TEST_DESKTOP";
const SCRATCH_PREFIX: &str = "jueony-recovery-process-";
const FIXTURE_MARKER: &str = "synthetic-recovery-profile";
const PUBLISHED_MARKER: &str = "verified-publication";
const SOURCE_CHANGED_MARKER: &str = "external-source-committed";
const CONFLICT_MARKER: &str = "verified-save-conflict";
#[cfg(feature = "native-isolated-desktop-tests")]
const UNVERIFIED_MARKER: &str = "published-without-readback";
const ORIGINAL: &str = "기존 원문";
const EXTERNAL: &str = "외부에서 저장한 원문";
const SHARING_ONLY_ENV: &str = "JUEONY_N044_RECOVER_AFTER_SHARING_DENIAL";
const INSERTED: &str = "자동 복구 한글🙂 ";
const RECOVERED: &str = "자동 복구 한글🙂 기존 원문";
const NEW_EDIT: &str = "!";
const BODY: Paragraph = Paragraph { section: 0, index: 0 };
const WAIT_LIMIT: Duration = Duration::from_secs(25);
const POLL_INTERVAL: Duration = Duration::from_millis(25);

#[cfg(feature = "native-isolated-desktop-tests")]
const G091_DELETE_ROOT: &str = "JUEONY_G091_DELETE_SYNTHETIC_ROOT";
#[cfg(feature = "native-isolated-desktop-tests")]
const G091_DELETE_PROBE: &str = "window::recovery_process_test::companion_delete_restart_probe";
#[cfg(feature = "native-isolated-desktop-tests")]
const G091_NEIGHBOR: &str = "보존할 다른 본문";

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
fn recovery_menu_discards_only_v3_target_with_unusable_companion() {
    super::window_tabs_test::on_worker_desktop("recovery_menu_discards_only_v3_target_with_unusable_companion", || {
        use jueony_editor_native::{BodyObjectAddress, DraftRecoveryMetadata, DraftSnapshot, DraftTextBoxSelection};
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        use sha2::{Digest, Sha256};
        let root = tempfile::Builder::new().prefix("jueony-g091-delete-").tempdir().unwrap();
        for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let home = root.path().join(ext);
            fs::create_dir(&home).unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(home.clone()));
            let profile = ProfileDirectory::from_local_app_data(&home, ProfileArea::Recovery).unwrap();
            let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "외부 합성 업무" }).unwrap();
            let other = workspaces.state().active_workspace().unwrap();
            let foreign_dir = profile.clone().scope_recovery().unwrap().ensure().unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "복구 검수 업무" }).unwrap();
            let workspace = workspaces.state().active_workspace().unwrap();
            let location = profile.scope_recovery().unwrap();
            let directory = location.ensure().unwrap();
            let store = DraftRecovery::open(&directory).unwrap();
            let mut editor = open();
            let input = home.join(format!("original.{ext}"));
            let original = write_fixture(&input, format);
            let version = editor.open_file(input.clone()).unwrap();
            let make = |name: &str, workspace_id| DraftSnapshot::capture(&editor, version, format).unwrap()
                .with_metadata(DraftRecoveryMetadata {
                    workspace_id: Some(workspace_id), display_name: name.into(), dirty: true, captured_at_ms: 1,
                });
            let mut neighbor_editor = open();
            let empty = neighbor_editor.create_document().unwrap();
            let neighbor_version = neighbor_editor.replace_text(ReplaceText {
                version: empty, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: G091_NEIGHBOR,
            }).unwrap();
            let neighbor = store.publish(None, &DraftSnapshot::capture(&neighbor_editor, neighbor_version, format).unwrap()
                .with_metadata(DraftRecoveryMetadata {
                    workspace_id: Some(workspace.get()), display_name: "다른 복구본".into(), dirty: true, captured_at_ms: 1,
                })).unwrap();
            let neighbor_path = fs::read_dir(&directory).unwrap().map(|item| item.unwrap().path())
                .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
            let neighbor_bytes = fs::read(&neighbor_path).unwrap();
            let neighbor_companion = neighbor_path.with_extension("selection-v4");
            fs::write(&neighbor_companion, b"neighbor selection sentinel").unwrap();
            thread::sleep(POLL_INTERVAL);
            let target = store.publish(None, &make("폐기 대상", workspace.get())).unwrap();
            assert_eq!(store.drafts().unwrap(), [target.clone(), neighbor.clone()]);
            let target_path = fs::read_dir(&directory).unwrap().map(|item| item.unwrap().path())
                .find(|path| *path != neighbor_path && path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
            let companion = target_path.with_extension("selection-v4");
            let foreign = DraftRecovery::open(&foreign_dir).unwrap();
            let selection = DraftTextBoxSelection::capture(BodyObjectAddress { anchor: BODY, control: 0 }, "합성", (0, 3));
            foreign.publish(None, &make("외부 선택", other.get()).with_text_box_selection(selection)).unwrap();
            let foreign_path = fs::read_dir(&foreign_dir).unwrap().map(|item| item.unwrap().path())
                .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
            let foreign_bytes = fs::read(&foreign_path).unwrap();
            let mut record = foreign_bytes.clone();
            let payload_len = u64::from_le_bytes(record[52..60].try_into().unwrap()) as usize;
            let offset = 92 + payload_len + 52;
            record[8..10].copy_from_slice(&4_u16.to_le_bytes());
            record.splice(offset..offset, 2_u32.to_le_bytes());
            let hash = Sha256::digest([&record[..60], &record[92..]].concat());
            record[60..92].copy_from_slice(&hash);
            fs::write(&companion, &record).unwrap();
            assert!(store.read(&target).unwrap().unwrap().captured_text_box_selection().is_none());
            if format == DocumentFormat::Hwp {
                record[60] ^= 1;
                fs::write(&companion, &record).unwrap();
            }
            let window = show_test_window();
            restore_g091_delete_fixture(&window, &location);
            assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, ORIGINAL);
            assert!(window.state.preview.borrow().selected_text_box_for_edit().is_err());
            // Since 869a19016 a restored draft stays owned by the window that opened it until the
            // document is replaced, so the manager refuses to discard it while it is open. Close the
            // restored document first; the discard below then acts on an unowned target.
            assert!(store.try_claim_restore(&target).unwrap().is_none(), "the restored draft is owned while open");
            window.state.preview.borrow_mut().new_document_with_defaults(Default::default()).unwrap();
            window.state.document_view.take();
            window.state.sync_active_tsf(&mut window.state.preview.borrow_mut());
            assert!(store.try_claim_restore(&target).unwrap().is_some(), "closing the document releases the draft");
            // Keep a concurrent reader open without FILE_SHARE_DELETE in the failure case.
            let held_reader = (format == DocumentFormat::Hwp)
                .then(|| fs::OpenOptions::new().read(true).share_mode(3).open(&companion).unwrap());
            assert_eq!(run_discard_menu_with_remaining(window.hwnd, true, 1), 4);
            assert_eq!(store.drafts().unwrap(), [neighbor]);
            assert!(!target_path.exists());
            if held_reader.is_some() {
                assert_eq!(fs::read(&companion).unwrap(), record);
            } else {
                assert!(!companion.exists());
            }
            drop(held_reader);
            assert_eq!(fs::read(&neighbor_path).unwrap(), neighbor_bytes);
            assert_eq!(fs::read(neighbor_companion).unwrap(), b"neighbor selection sentinel");
            assert_eq!(fs::read(foreign_path).unwrap(), foreign_bytes);
            assert_eq!(fs::read(input).unwrap(), original);
            drop(window);
            clear_g091_delete_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        let result = Command::new(env::current_exe().unwrap()).args(["--exact", G091_DELETE_PROBE, "--nocapture"])
            .env(G091_DELETE_ROOT, root.path()).output().unwrap();
        assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{} {}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
    });
}

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
fn companion_delete_restart_probe() {
    if env::var_os(G091_DELETE_ROOT).is_none() { return; }
    super::window_tabs_test::on_worker_desktop(G091_DELETE_PROBE, || {
        let root = PathBuf::from(env::var_os(G091_DELETE_ROOT).unwrap()).canonicalize().unwrap();
        assert_eq!(root.parent(), Some(env::temp_dir().canonicalize().unwrap().as_path()));
        assert!(root.file_name().unwrap().to_string_lossy().starts_with("jueony-g091-delete-"));
        for ext in ["hwp", "hwpx"] {
            let home = root.join(ext);
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(home.clone()));
            let profile = ProfileDirectory::from_local_app_data(&home, ProfileArea::Recovery).unwrap().scope_recovery().unwrap();
            let directory = profile.ensure().unwrap();
            let store = DraftRecovery::open(&directory).unwrap();
            let [id] = store.drafts().unwrap().try_into().unwrap();
            assert_eq!(store.read(&id).unwrap().unwrap().metadata().unwrap().display_name, "다른 복구본");
            assert_eq!(fs::read_dir(&directory).unwrap().filter_map(Result::ok)
                .filter(|item| item.path().extension().is_some_and(|ext| ext == "selection-v4")).count(),
                if ext == "hwp" { 2 } else { 1 });
            let window = show_test_window();
            restore_g091_delete_fixture(&window, &profile);
            assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, G091_NEIGHBOR);
            assert!(window.state.preview.borrow().selected_text_box_for_edit().is_err());
            drop(window);
            clear_g091_delete_quit();
        }
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn clear_g091_delete_quit() {
    use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, PM_REMOVE, WM_QUIT};
    let mut message = MSG::default();
    unsafe { let _ = PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE); }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn restore_g091_delete_fixture(window: &Window, location: &ProfileDirectory) {
    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
    unsafe extern "system" fn accept(owner: HWND, _: u32, timer: usize, _: u32) {
        if let Some((dialog, button)) = find_recovery_yes(owner, std::process::id()) {
            unsafe {
                let _ = KillTimer(Some(owner), timer);
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), Some(LPARAM(button.0 as isize)));
            }
        }
    }
    assert_ne!(unsafe { SetTimer(Some(window.hwnd), 0x399, 25, Some(accept)) }, 0);
    window.state.restore_on_startup_with(window.hwnd, Ok(location.clone()));
    let _ = unsafe { KillTimer(Some(window.hwnd), 0x399) };
}

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
fn save_as_rebinds_output_and_recovery_format_in_all_native_combinations() {
    super::window_tabs_test::on_test_desktop("OutputFormatBinding", |_| {
        use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, PM_REMOVE, WM_QUIT};
        for source in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for target in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                exercise_output_format_binding(source, target);
                let mut message = MSG::default();
                unsafe { let _ = PeekMessageW(&mut message, None, WM_QUIT, WM_QUIT, PM_REMOVE); }
            }
        }
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_output_format_binding(source_format: DocumentFormat, target_format: DocumentFormat) {
    use crate::file_dialog::modal_test::{
        AFTER_DOCUMENT_SAVE_SELECTION, DOCUMENT_OPEN_CANCEL, DOCUMENT_OPEN_REQUEST, DOCUMENT_OPEN_STAGE,
        DOCUMENT_SAVE_FORMAT_REQUEST, FORM_SAVE_REQUEST,
    };
    use jueony_editor_native::{CellParagraph, TextPosition};
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{GetFocus, SetActiveWindow, SetFocus, VK_O, VK_S, VK_V},
        WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, WINDOW_EX_STYLE, WM_SYSKEYDOWN, WS_CHILD, WS_VISIBLE},
    };
    use windows::core::w;

    let scratch = tempfile::tempdir().unwrap();
    let source = source_path(scratch.path(), source_format);
    let original = write_fixture(&source, source_format);
    let target = scratch.path().join(format!("새 출력.{}", extension(target_format)));
    let occupied = scratch.path().join(format!("기존 대상.{}", extension(target_format)));
    let recovered = scratch.path().join(format!("복구 출력.{}", extension(target_format)));
    let window = show_test_window();
    let hwnd = window.hwnd;
    let state = &window.state;
    state.open_document_path(hwnd, source.clone());
    let focus_canvas = || unsafe {
        let _ = SetActiveWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        assert_eq!(GetFocus(), hwnd);
    };
    let alt_key = |recipient, key: u16, repeat| {
        window.dispatch_message(&MSG {
            hwnd: recipient, message: WM_SYSKEYDOWN, wParam: WPARAM(usize::from(key)),
            lParam: LPARAM(1 | (1 << 29) | if repeat { super::PREVIOUS_KEY_STATE } else { 0 }),
            ..MSG::default()
        });
    };
    let alt_open = |recipient, repeat| alt_key(recipient, VK_O.0, repeat);
    let alt_save_as = |recipient, repeat| alt_key(recipient, VK_V.0, repeat);
    focus_canvas();

    let title = || {
        let mut name = [0_u16; 160];
        let length = unsafe { GetWindowTextW(hwnd, &mut name) } as usize;
        String::from_utf16_lossy(&name[..length])
    };
    let bound = |path: &Path, expected_format, dirty| {
        let preview = state.preview.borrow();
        assert_eq!(preview.file_path(), Some(path));
        assert_eq!(preview.preferred_format(), expected_format);
        assert_eq!(preview.has_unsaved_changes(), dirty);
        assert_eq!(title(), format!("{} — Jueony", path.file_name().unwrap().to_string_lossy()));
    };
    let choose = |initial, path: &Path, cancel| {
        DOCUMENT_SAVE_FORMAT_REQUEST.set(Some((initial, target_format)));
        FORM_SAVE_REQUEST.set(Some((path.to_path_buf(), cancel)));
    };
    let save_picker_pending = || {
        let request = FORM_SAVE_REQUEST.take();
        let pending = request.is_some();
        FORM_SAVE_REQUEST.set(request);
        pending
    };
    let read = |path: &Path, format: DocumentFormat| {
        let bytes = fs::read(path).unwrap();
        match format {
            DocumentFormat::Hwp => assert!(bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0])),
            DocumentFormat::Hwpx => assert!(bytes.starts_with(b"PK\x03\x04")),
        }
        let mut editor = open();
        let version = editor.open_document(&bytes).unwrap();
        editor.paragraph(version, BODY).unwrap().to_owned()
    };
    let open_sample = (source_format == target_format).then(|| {
        let format = if source_format == DocumentFormat::Hwp { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
        let path = scratch.path().join(format!("열기 대상.{}", extension(format)));
        let bytes = write_fixture(&path, format);
        let initial_document = state.preview.borrow().document_version().document;
        DOCUMENT_OPEN_REQUEST.set(Some(path.clone()));
        alt_open(hwnd, false);
        assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
        assert_eq!(DOCUMENT_OPEN_STAGE.replace("idle"), "shell-returned");
        bound(&path, format, false);
        assert_ne!(state.preview.borrow().document_version().document, initial_document);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().text, ORIGINAL);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(fs::read(&source).unwrap(), original);
        state.open_document_path(hwnd, source.clone());
        focus_canvas();
        path
    });
    let enter = |ch: char| unsafe {
        SendMessageW(hwnd, WM_CHAR, Some(WPARAM(ch as usize)), Some(LPARAM(1)));
    };
    let dirty_snapshot = || {
        let preview = state.preview.borrow();
        let text = preview.text_snapshot().unwrap();
        (text.version, text.text.to_owned())
    };
    enter('!');
    let first_edit = dirty_snapshot();
    assert_ne!(first_edit.1, ORIGINAL);
    bound(&source, source_format, true);
    if let Some(path) = &open_sample {
        DOCUMENT_OPEN_CANCEL.set(true);
        DOCUMENT_OPEN_REQUEST.set(Some(path.clone()));
        alt_open(hwnd, true);
        assert_eq!(DOCUMENT_OPEN_STAGE.get(), "idle", "a held Alt+O must not open a picker");
        alt_open(hwnd, false);
        assert!(DOCUMENT_OPEN_REQUEST.take().is_none());
        assert_eq!(DOCUMENT_OPEN_STAGE.replace("idle"), "shell-cancelled");
        bound(&source, source_format, true);
        assert_eq!(dirty_snapshot(), first_edit);
        assert_eq!(fs::read(&source).unwrap(), original);
        focus_canvas();
    }

    choose(source_format, &target, true);
    if source_format == DocumentFormat::Hwp && target_format == source_format {
        let field = unsafe { CreateWindowExW(WINDOW_EX_STYLE::default(), w!("EDIT"), w!(""),
            WS_CHILD | WS_VISIBLE, 8, 8, 120, 20, Some(hwnd), None, Some(window.instance), None) }.unwrap();
        unsafe { let _ = SetFocus(Some(field)); }
        assert_eq!(unsafe { GetFocus() }, field);
        DOCUMENT_OPEN_REQUEST.set(open_sample.clone());
        alt_open(field, false);
        assert_eq!(DOCUMENT_OPEN_REQUEST.take(), open_sample);
        assert_eq!(DOCUMENT_OPEN_STAGE.get(), "idle");
        alt_save_as(field, false);
        alt_key(field, VK_S.0, false);
        assert_eq!(unsafe { GetFocus() }, field);
        assert!(save_picker_pending(), "a focused child must keep its own key");
        assert_eq!(fs::read(&source).unwrap(), original);
        unsafe { DestroyWindow(field).unwrap(); }
        focus_canvas();
        #[cfg(feature = "model-loopback-tests")]
        {
            assert!(state.tsf.borrow().as_ref().unwrap().set_test_composition(true));
            DOCUMENT_OPEN_REQUEST.set(open_sample.clone());
            alt_open(hwnd, false);
            assert_eq!(DOCUMENT_OPEN_REQUEST.take(), open_sample);
            assert_eq!(DOCUMENT_OPEN_STAGE.get(), "idle");
            alt_save_as(hwnd, false);
            alt_key(hwnd, VK_S.0, false);
            assert!(state.tsf_is_composing());
            assert!(save_picker_pending(), "an active composition must not open Save As");
            assert_eq!(fs::read(&source).unwrap(), original, "Alt+S must preserve an active composition and its source");
            let _ = state.tsf.borrow().as_ref().unwrap().set_test_composition(false);
            assert!(!state.tsf_is_composing(), "the synthetic composition must end before retrying Alt+V");
        }
    }
    alt_save_as(hwnd, true);
    assert!(save_picker_pending(), "a held repeat must not open Save As");
    alt_save_as(hwnd, false);
    assert!(!save_picker_pending());
    assert!(!target.exists());
    bound(&source, source_format, true);
    assert_eq!(dirty_snapshot(), first_edit);

    fs::write(&occupied, b"occupied").unwrap();
    assert!(matches!(
        state.document_file_session().save(Some(occupied.clone())),
        Err(FileError::TargetExists),
    ));
    assert_eq!(fs::read(&occupied).unwrap(), b"occupied");
    bound(&source, source_format, true);
    assert_eq!(dirty_snapshot(), first_edit);
    assert_eq!(fs::read(&source).unwrap(), original);
    history_command(&window, super::MenuCommand::Undo);
    assert_eq!(dirty_snapshot().1, ORIGINAL);
    history_command(&window, super::MenuCommand::Redo);
    assert_eq!(dirty_snapshot().1, first_edit.1);
    bound(&source, source_format, true);

    focus_canvas();
    choose(source_format, &target, false);
    alt_save_as(hwnd, false);
    bound(&target, target_format, false);
    assert_eq!(read(&target, target_format), first_edit.1);

    enter('?');
    let second_edit = dirty_snapshot();
    assert_ne!(first_edit.1, second_edit.1);
    let draft = state.preview.borrow().recovery_snapshot(second_edit.0).unwrap();
    assert_eq!(draft.format(), target_format);
    focus_canvas();
    let unexpected = scratch.path().join(format!("불필요한 저장 창.{}", extension(target_format)));
    FORM_SAVE_REQUEST.set(Some((unexpected.clone(), true)));
    alt_key(hwnd, VK_S.0, true);
    bound(&target, target_format, true);
    assert_eq!(read(&target, target_format), first_edit.1, "an Alt+S repeat must not write");
    alt_key(hwnd, VK_S.0, false);
    assert!(FORM_SAVE_REQUEST.take().is_some(), "a bound Alt+S must not ask for another path");
    assert!(!unexpected.exists());
    bound(&target, target_format, false);
    assert_eq!(read(&target, target_format), second_edit.1);
    assert_eq!(fs::read(&source).unwrap(), original);

    state.preview.borrow_mut().restore_untitled(&draft).unwrap();
    state.sync_active_tsf(&mut state.preview.borrow_mut());
    state.refresh_file_view(hwnd);
    assert_eq!(title(), "Jueony");
    assert!(state.preview.borrow().file_path().is_none());
    assert_eq!(state.preview.borrow().preferred_format(), target_format);
    focus_canvas();
    choose(target_format, &recovered, false);
    alt_key(hwnd, VK_S.0, false);
    bound(&recovered, target_format, false);
    assert_eq!(read(&recovered, target_format), second_edit.1);
    assert_eq!(read(&target, target_format), second_edit.1);
    assert_eq!(fs::read(&source).unwrap(), original);

    if source_format == target_format {
        let table_path = scratch.path().join(format!("표.{}", extension(source_format)));
        let table_copy = scratch.path().join(format!("표 사본.{}", extension(source_format)));
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let table_version = editor.insert_table(blank, TextPosition { paragraph: BODY, byte: 0 }, 2, 2).unwrap();
        let table_bytes = editor.encode_document(table_version, source_format).unwrap();
        fs::write(&table_path, &table_bytes).unwrap();
        state.open_document_path(hwnd, table_path.clone());
        focus_canvas();
        window.draw_initial_frame().unwrap();
        super::window_tabs_test::click_table_cell(&window, 0, 0, false);
        assert!(state.preview.borrow().cell_has_focus());
        choose(source_format, &table_copy, false);
        alt_save_as(hwnd, false);
        bound(&table_copy, target_format, false);
        let reopened = editor.open_file(table_copy.clone()).unwrap();
        let tables = editor.tables(reopened, BODY).unwrap();
        assert_eq!(tables.len(), 1);
        let table = tables[0];
        focus_canvas();
        window.draw_initial_frame().unwrap();
        super::window_tabs_test::click_table_cell(&window, 0, 0, false);
        assert!(state.preview.borrow().cell_has_focus());
        enter('셀');
        bound(&table_copy, target_format, true);
        alt_key(hwnd, VK_S.0, false);
        bound(&table_copy, target_format, false);
        let saved = editor.open_file(table_copy).unwrap();
        assert_eq!(editor.cell_paragraph(saved, CellParagraph { table, row: 0, column: 0, paragraph: 0 }), Ok("셀"));
        assert_eq!(fs::read(&table_path).unwrap(), table_bytes);

        if source_format == DocumentFormat::Hwp {
            let stale_target = scratch.path().join("바뀐 저장 대상.hwp");
            let replacement = source.clone();
            choose(source_format, &stale_target, false);
            AFTER_DOCUMENT_SAVE_SELECTION.set(Some(Box::new(move || {
                let state = unsafe { &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const super::WindowState) };
                state.open_document_path(hwnd, replacement);
            })));
            focus_canvas();
            alt_save_as(hwnd, false);
            bound(&source, source_format, false);
            assert!(!stale_target.exists());
            assert_eq!(state.preview.borrow().notice(), Some("저장 대화상자를 열었을 때의 문서가 변경되었습니다. 다시 저장하세요."));
            assert_eq!(fs::read(&source).unwrap(), original);
        }
    }
    eprintln!("{source_format:?} -> {target_format:?}: Alt+V cancel and format choice, held repeats and Alt+S bound/first save passed");
}

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
fn readonly_complex_sources_open_and_save_as_without_changing_the_original() {
    super::window_tabs_test::on_test_desktop("ComplexReadOnlyHwp", |_| exercise_readonly_complex(DocumentFormat::Hwp));
    super::window_tabs_test::on_test_desktop("ComplexReadOnlyHwpx", |_| exercise_readonly_complex(DocumentFormat::Hwpx));
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_readonly_complex(format: DocumentFormat) {
    let scratch = tempfile::tempdir().unwrap();
    let fixture = include_bytes!("../tests/fixtures/nr17-multipage-nested.hwpx");
    let source = source_path(scratch.path(), format);
    let copy = restored_path(scratch.path(), format);
    let mut seed = open();
    let document = seed.open_document(fixture).unwrap();
    let original = match format {
        DocumentFormat::Hwp => seed.encode_document(document, format).unwrap(),
        DocumentFormat::Hwpx => fixture.to_vec(),
    };
    fs::write(&source, &original).unwrap();
    let window = show_test_window();
    let state = &window.state;
    with_readonly(&source, || {
        state.open_document_path(window.hwnd, source.clone());
        let before = complex_page_signature(&mut state.preview.borrow_mut());
        assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
        assert_eq!(state.preview.borrow_mut().save_file(), Err(FileError::PermissionDenied));
        assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
        state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
        assert!(fs::metadata(&source).unwrap().permissions().readonly());
        assert!(!fs::metadata(&copy).unwrap().permissions().readonly());
        assert_eq!(fs::read(&source).unwrap(), original);
        state.preview.borrow_mut().save_file().unwrap();
        let written = fs::read(&copy).unwrap();
        with_readonly(&copy, || {
            state.open_document_path(window.hwnd, source.clone());
            state.open_document_path(window.hwnd, copy.clone());
            let mut preview = state.preview.borrow_mut();
            assert_eq!(preview.file_path(), Some(copy.as_path()));
            assert_eq!(preview.preferred_format(), format);
            assert_eq!(complex_page_signature(&mut preview), before);
            assert_eq!(preview.save_file(), Err(FileError::PermissionDenied));
            assert!(fs::metadata(&copy).unwrap().permissions().readonly());
            assert_eq!(fs::read(&copy).unwrap(), written);
        });
        assert_eq!(fs::read(&source).unwrap(), original);
        assert!(fs::metadata(&source).unwrap().permissions().readonly());
    });
    eprintln!("{format:?}: app reopened both pages with matching font and object layouts, and preserved read-only source bytes");
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn with_readonly(path: &Path, exercise: impl FnOnce()) {
    let previous = fs::metadata(path).unwrap().permissions();
    let mut readonly = previous.clone();
    readonly.set_readonly(true);
    fs::set_permissions(path, readonly).unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(exercise));
    fs::set_permissions(path, previous).unwrap();
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn complex_page_signature(preview: &mut crate::preview::Preview) -> [String; 2] {
    use sha2::{Digest, Sha256};
    assert_eq!(preview.page_count().unwrap(), 2);
    std::array::from_fn(|index| {
        if index == 1 {
            assert!(preview.browse_page(crate::page::PageDirection::Next).unwrap());
        }
        let page = preview.page().unwrap();
        assert_eq!(page.index as usize, index);
        assert_eq!(page.tables.len(), if index == 0 { 2 } else { 1 });
        assert_eq!(page.pictures.len(), 1);
        assert!(page.text.iter().any(|run| !run.font_family.trim().is_empty()));
        let fonts: Vec<_> = page.text.iter().map(|run| {
            (&run.text, &run.font_family, run.font_size, run.font_weight)
        }).collect();
        let picture = &page.pictures[0];
        let png = Sha256::digest(&picture.png);
        format!("{fonts:?} {:?} {:?} {png:x}", page.tables, picture.bounds)
    })
}

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
fn failed_discard_keeps_both_open_tabs_and_undo_history() {
    let run = super::window_tabs_test::on_test_desktop;
    run("FailedDiscardHwpShare", |_| exercise_failed_discard(DocumentFormat::Hwp, false));
    run("FailedDiscardHwpxShare", |_| exercise_failed_discard(DocumentFormat::Hwpx, false));
    run("FailedDiscardHwpAcl", |_| exercise_failed_discard(DocumentFormat::Hwp, true));
    run("FailedDiscardHwpxAcl", |_| exercise_failed_discard(DocumentFormat::Hwpx, true));
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_failed_discard(format: DocumentFormat, acl: bool) {
    use jueony_editor_native::DraftSnapshot;
    use windows::Win32::UI::{Input::KeyboardAndMouse::VK_LEFT, WindowsAndMessaging::{IsWindow, KillTimer, SetTimer, WM_CLOSE}};

    let scratch = tempfile::tempdir().unwrap();
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
    let window = show_test_window();
    let state = &window.state;
    let hwnd = window.hwnd;
    state.enable_document_tabs(hwnd).unwrap();
    let first = source_path(scratch.path(), format);
    let second = restored_path(scratch.path(), format);
    let original = write_fixture(&first, format);
    let neighbor = write_fixture(&second, format);
    state.open_document_path(hwnd, first.clone());
    assert!(state.create_document_tab(hwnd, Some(second.clone())));
    for unit in "편집".encode_utf16() {
        unsafe { SendMessageW(hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
    }
    let before = state.preview.borrow().paragraph_snapshot().unwrap().text.to_owned();
    let original_revision = state.preview.borrow().text_snapshot().unwrap().version;
    assert_ne!(before, ORIGINAL);
    super::window_tabs_test::shortcut(state, hwnd, VK_LEFT.0, false, true);
    let selection = state.tsf.borrow().as_ref().unwrap().staging_view().1;
    assert!(selection.start < selection.end);
    let active_tab = state.active_document_tab().unwrap();
    let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::Recovery).unwrap();
    let directory = profile.ensure().unwrap();
    state.recovery.replace(Some(crate::auto_recovery::AutoRecovery::new(profile)));
    let store = DraftRecovery::open(&directory).unwrap();
    let mut editor = open();
    let version = editor.open_file(first.clone()).unwrap();
    let snapshot = DraftSnapshot::capture(&editor, version, format).unwrap();
    let id = store.publish(None, &snapshot).unwrap();
    let entry = fs::read_dir(&directory).unwrap().map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "snapshot")).unwrap();
    let bytes = fs::read(&entry).unwrap();
    // Windows can authorize deletion through either the entry or its parent.
    let denied = [(entry.as_path(), "*S-1-1-0:(DE)"), (directory.as_path(), "*S-1-1-0:(DC)")];
    let lock = if acl {
        for (path, rights) in denied { set_discard_acl(path, "/deny", rights); }
        None
    } else {
        // Permit reads and writes, but exclude FILE_SHARE_DELETE.
        Some(fs::OpenOptions::new().read(true).share_mode(3).open(&entry).unwrap())
    };
    let error_code = fs::remove_file(&entry).unwrap_err().raw_os_error();
    let failure_phase = run_discard_menu(hwnd, false);
    drop(lock);
    if acl {
        for (path, _) in denied { set_discard_acl(path, "/remove:d", "*S-1-1-0"); }
    }
    assert_eq!(failure_phase, 4, "discard failure status was not observed");
    assert_eq!(error_code, Some(if acl { 5 } else { 32 }));
    assert!(unsafe { IsWindow(Some(hwnd)).as_bool() });
    assert_eq!(store.drafts().unwrap(), vec![id]);
    assert_eq!(fs::read(&entry).unwrap(), bytes);

    let preview = state.preview.borrow();
    assert_eq!(state.active_document_tab(), Some(active_tab));
    assert_eq!(preview.file_path(), Some(second.as_path()));
    assert_eq!(preview.preferred_format(), format);
    assert_eq!(preview.paragraph_snapshot().unwrap().text, before);
    assert_eq!(preview.text_snapshot().unwrap().version, original_revision);
    assert!(preview.has_unsaved_changes());
    drop(preview);
    assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
    assert_eq!(fs::read(&first).unwrap(), original);
    assert_eq!(fs::read(&second).unwrap(), neighbor);
    assert_eq!(run_discard_menu(hwnd, true), 4, "discard success status was not observed");
    assert!(store.drafts().unwrap().is_empty());
    assert!(!entry.exists());
    assert_eq!(state.active_document_tab(), Some(active_tab));
    assert!(state.preview.borrow().has_unsaved_changes());
    assert_eq!(state.tsf.borrow().as_ref().unwrap().staging_view().1, selection);
    state.cycle_document_tab(hwnd, false);
    assert_eq!(state.preview.borrow().file_path(), Some(first.as_path()));
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, ORIGINAL);
    assert!(!state.preview.borrow().has_unsaved_changes());
    state.cycle_document_tab(hwnd, true);
    assert_eq!(state.preview.borrow().file_path(), Some(second.as_path()));
    state.run_edit_key(hwnd, |preview| preview.restore_history(false));
    state.run_edit_key(hwnd, |preview| preview.restore_history(false));
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, ORIGINAL);
    state.run_edit_key(hwnd, |preview| preview.restore_history(true));
    state.run_edit_key(hwnd, |preview| preview.restore_history(true));
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, before);
    assert!(state.preview.borrow().has_unsaved_changes());
    DISCARD_DRIVER.set((5, 0));
    let timer = unsafe { SetTimer(Some(hwnd), 126, 25, Some(drive_failed_discard)) };
    assert_ne!(timer, 0);
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    let _ = unsafe { KillTimer(Some(hwnd), timer) };
    assert_eq!(DISCARD_DRIVER.get().0, 6, "close confirmation was not answered");
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    assert_eq!(fs::read(first).unwrap(), original);
    assert_eq!(fs::read(second).unwrap(), neighbor);
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    eprintln!("{format:?}: Windows {error_code:?}, preserved dirty selection/history and bytes, retried discard and closed HWND");
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn n044_stale_discard_preserves_the_new_checkpoint_in_both_formats() {
    use jueony_editor_native::DraftSnapshot;
    use sha2::{Digest, Sha256};
    super::window_tabs_test::on_worker_desktop("n044_stale_discard_preserves_the_new_checkpoint_in_both_formats", || {
        for (format, before_confirm) in [
            (DocumentFormat::Hwp, true), (DocumentFormat::Hwp, false),
            (DocumentFormat::Hwpx, true), (DocumentFormat::Hwpx, false),
        ] {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path();
            crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
            let source = source_path(root, format);
            let original = write_fixture(&source, format);
            let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap();
            let directory = profile.ensure().unwrap();
            let store = DraftRecovery::open(&directory).unwrap();
            let mut editor = open();
            let initial = editor.open_file(source.clone()).unwrap();
            let capture = DraftSnapshot::capture(&editor, initial, format).unwrap();
            let neighbor = store.publish(None, &capture).unwrap();
            let paths = || fs::read_dir(&directory).unwrap().map(|item| item.unwrap().path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "snapshot")).collect::<Vec<_>>();
            let neighbor_path = paths().pop().unwrap();
            let neighbor_bytes = fs::read(&neighbor_path).unwrap();
            thread::sleep(POLL_INTERVAL);
            let target = store.publish(None, &capture).unwrap();
            assert_eq!(store.drafts().unwrap(), [target.clone(), neighbor.clone()]);
            let target_path = paths().into_iter().find(|path| *path != neighbor_path).unwrap();
            let before = fs::read(&target_path).unwrap();
            let draft_edit = editor.replace_text(ReplaceText {
                version: initial, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: INSERTED,
            }).unwrap();
            let newest = DraftSnapshot::capture(&editor, draft_edit, format).unwrap();
            let writer = DraftRecovery::open(&directory).unwrap();
            let advancing = target.clone();
            let publish = Box::new(move || writer.publish(Some(&advancing), &newest).is_ok());
            if before_confirm {
                DISCARD_BEFORE_CONFIRM.replace(Some(publish));
            } else {
                DISCARD_DURING_CONFIRM.replace(Some(publish));
            }

            let window = show_test_window();
            let state = &window.state;
            let hwnd = window.hwnd;
            state.enable_document_tabs(hwnd).unwrap();
            state.recovery.replace(Some(crate::auto_recovery::AutoRecovery::new(profile)));
            state.open_document_path(hwnd, source.clone());
            insert_new_edit(&window);
            let tab = state.active_document_tab();
            let revision = state.preview.borrow().dirty_version().unwrap();
            assert_eq!(run_discard_menu_with_remaining(hwnd, false, 2), 4);
            assert!(DISCARD_BEFORE_CONFIRM.take().is_none());
            assert!(DISCARD_DURING_CONFIRM.take().is_none());
            let after = fs::read(&target_path).unwrap();
            assert_ne!(before, after);
            let snapshot = store.read(&target).unwrap().unwrap();
            assert_eq!(snapshot.format(), format);
            let restored = snapshot.restore(&mut editor).unwrap();
            assert_eq!(editor.paragraph(restored, BODY), Ok(RECOVERED));
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().dirty_version(), Some(revision));
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, format!("{NEW_EDIT}{ORIGINAL}"));
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(fs::read(&neighbor_path).unwrap(), neighbor_bytes);
            eprintln!("{format:?}, before_confirm={before_confirm}: selected {:x}, retained {:x}, neighbor {:x}, source {:x}",
                Sha256::digest(&before), Sha256::digest(&after), Sha256::digest(&neighbor_bytes), Sha256::digest(&original));
            assert_eq!(run_discard_menu_with_remaining(hwnd, true, 1), 4);
            assert_eq!(store.drafts().unwrap(), [neighbor]);
            assert_eq!(fs::read(neighbor_path).unwrap(), neighbor_bytes);
            drop(window);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
        }
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn run_discard_menu(hwnd: HWND, succeeds: bool) -> u8 {
    run_discard_menu_with_remaining(hwnd, succeeds, usize::from(!succeeds) as isize)
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn run_discard_menu_with_remaining(hwnd: HWND, succeeds: bool, remaining: isize) -> u8 {
    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
    DISCARD_DRIVER.set((0, 0));
    DISCARD_MANAGER.set(HWND::default());
    DISCARD_SUCCEEDS.set(succeeds);
    let before = DISCARD_BEFORE_CONFIRM.with_borrow(Option::is_some);
    DISCARD_EXPIRES_BEFORE_CONFIRM.set(before);
    DISCARD_EXPECTS_EXPIRED.set(before || DISCARD_DURING_CONFIRM.with_borrow(Option::is_some));
    DISCARD_REMAINING.set(remaining);
    let timer = unsafe { SetTimer(Some(hwnd), 126, 25, Some(drive_failed_discard)) };
    assert_ne!(timer, 0);
    unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(super::MenuCommand::Recover as usize)), None); }
    let _ = unsafe { KillTimer(Some(hwnd), timer) };
    DISCARD_DRIVER.get().0
}
#[cfg(feature = "native-isolated-desktop-tests")]
fn set_discard_acl(path: &Path, command: &str, principal: &str) {
    let output = Command::new("icacls.exe")
        .arg(path).args([command, principal]).output().unwrap();
    assert!(output.status.success(), "icacls {command}: {}", String::from_utf8_lossy(&output.stderr));
}

#[cfg(feature = "native-isolated-desktop-tests")]
thread_local! {
    static DISCARD_DRIVER: std::cell::Cell<(u8, u16)> = const { std::cell::Cell::new((0, 0)) };
    static DISCARD_MANAGER: std::cell::Cell<HWND> = const { std::cell::Cell::new(HWND(std::ptr::null_mut())) };
    static DISCARD_SUCCEEDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DISCARD_REMAINING: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static DISCARD_DURING_CONFIRM: std::cell::RefCell<Option<Box<dyn FnOnce() -> bool>>> = const { std::cell::RefCell::new(None) };
    static DISCARD_BEFORE_CONFIRM: std::cell::RefCell<Option<Box<dyn FnOnce() -> bool>>> = const { std::cell::RefCell::new(None) };
    static DISCARD_EXPIRES_BEFORE_CONFIRM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static DISCARD_EXPECTS_EXPIRED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(feature = "native-isolated-desktop-tests")]
unsafe extern "system" fn drive_failed_discard(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_ENABLEDPOPUP, GetDlgItemTextW, IDCANCEL, KillTimer, LB_GETCOUNT, LB_SETCURSEL, LBN_SELCHANGE,
        IDNO, PostQuitMessage,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
    let (phase, ticks) = DISCARD_DRIVER.get();
    if ticks >= 400 {
        let _ = unsafe { KillTimer(Some(owner), timer) };
        unsafe { PostQuitMessage(1) };
        return;
    }
    DISCARD_DRIVER.set((phase, ticks + 1));
    let send = |hwnd, id| unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(id), LPARAM(0)) };
    let has_status = |manager, expected: &str| {
        let mut status = [0_u16; 128];
        let count = unsafe { GetDlgItemTextW(manager, 531, &mut status) } as usize;
        String::from_utf16_lossy(&status[..count]).contains(expected)
    };
    match phase {
        0 => {
            let Ok(manager) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
            if manager == owner { return; }
            let Ok(list) = (unsafe { GetDlgItem(Some(manager), 530) }) else { return };
            if unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) }.0 != 0 { return; }
            unsafe { SendMessageW(manager, WM_COMMAND, Some(WPARAM(530 | ((LBN_SELCHANGE as usize) << 16))), None) };
            if DISCARD_BEFORE_CONFIRM.take().is_none_or(|publish| publish()) && send(manager, 533).is_ok() {
                DISCARD_MANAGER.set(manager);
                DISCARD_DRIVER.set((1, ticks));
            }
        }
        1 => {
            let manager = DISCARD_MANAGER.get();
            if DISCARD_EXPIRES_BEFORE_CONFIRM.get() {
                if has_status(manager, "폐기 확인이 만료됐습니다") {
                    DISCARD_DRIVER.set((2, ticks));
                }
                return;
            }
            let Ok(confirm) = (unsafe { GetWindow(manager, GW_ENABLEDPOPUP) }) else { return };
            if confirm != manager && unsafe { GetDlgItem(Some(confirm), IDYES.0) }.is_ok()
                && DISCARD_DURING_CONFIRM.take().is_none_or(|publish| publish())
                && send(confirm, IDYES.0 as usize).is_ok()
            {
                DISCARD_DRIVER.set((2, ticks));
            }
        }
        2 => {
            let manager = DISCARD_MANAGER.get();
            let Ok(list) = (unsafe { GetDlgItem(Some(manager), 530) }) else { return };
            let message = if DISCARD_EXPECTS_EXPIRED.get() { "폐기 확인이 만료됐습니다" }
                else if DISCARD_SUCCEEDS.get() { "폐기했습니다" } else { "복구 항목은 보존했습니다" };
            if !has_status(manager, message)
                || unsafe { SendMessageW(list, LB_GETCOUNT, None, None) }.0 != DISCARD_REMAINING.get()
            { return; }
            if DISCARD_EXPECTS_EXPIRED.get() {
                if unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None) }.0 != 0 { return; }
                unsafe { SendMessageW(manager, WM_COMMAND, Some(WPARAM(530 | ((LBN_SELCHANGE as usize) << 16))), None) };
                let Ok(button) = (unsafe { GetDlgItem(Some(manager), 533) }) else { return };
                if !unsafe { IsWindowEnabled(button).as_bool() } && send(manager, 533).is_ok() {
                    DISCARD_DRIVER.set((3, ticks));
                }
            } else if send(manager, IDCANCEL.0 as usize).is_ok() {
                DISCARD_DRIVER.set((4, ticks));
            }
        }
        3 => {
            let manager = DISCARD_MANAGER.get();
            if has_status(manager, "새로 고침을 눌러 폐기할 복구 초안을")
                && send(manager, IDCANCEL.0 as usize).is_ok()
            {
                DISCARD_DRIVER.set((4, ticks));
            }
        }
        5 => {
            let Ok(confirm) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return; };
            if confirm != owner && unsafe { GetDlgItem(Some(confirm), IDNO.0) }.is_ok()
                && send(confirm, IDNO.0 as usize).is_ok()
            {
                DISCARD_DRIVER.set((6, ticks));
            }
        }
        _ => {}
    }
}

#[test]
#[ignore = "requires permission to create a private desktop in the Windows window station"]
fn forced_editor_exit_restores_both_native_formats() {
    if let Some(root) = env::var_os(ROOT_ENV) {
        let root = isolated_child_profile(Path::new(&root));
        let format = match env::var(FORMAT_ENV).as_deref() {
            Ok("hwp") => DocumentFormat::Hwp,
            Ok("hwpx") => DocumentFormat::Hwpx,
            _ => panic!("test child needs a synthetic document format"),
        };
        let desktop = env::var(DESKTOP_ENV).unwrap();
        join_test_desktop(&desktop);
        #[cfg(feature = "native-isolated-desktop-tests")]
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        match env::var(ROLE_ENV).as_deref() {
            Ok("writer") => run_writer(&root, format),
            #[cfg(feature = "native-isolated-desktop-tests")]
            Ok("unverified-writer") => run_writer(&root, format),
            #[cfg(feature = "native-isolated-desktop-tests")]
            Ok("explicit-reopen") => run_explicit_reopen(&root, format, false),
            #[cfg(feature = "native-isolated-desktop-tests")]
            Ok("reopen-replacement") => run_explicit_reopen(&root, format, true),
            Ok("restore") => run_restore(&root, format, &desktop),
            Ok("foreign") => run_foreign_workspace(&root, format),
            Ok("readback") => run_saved_copy_readback(&root, format),
            _ => panic!("test child needs an explicit recovery role"),
        }
        return;
    }

    on_recovery_process_desktop("ordinary", |desktop| {
        run_cases(desktop, &[DocumentFormat::Hwp, DocumentFormat::Hwpx], false)
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
#[ignore = "requires permission to create a private desktop in the Windows window station"]
fn n018_forced_exit_replaced_source_starts_with_fresh_history_in_both_formats() {
    on_recovery_process_desktop("replaced-source", |desktop| {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
            let root = scratch.path().canonicalize().unwrap();
            fs::write(root.join(FIXTURE_MARKER), root.file_name().unwrap().to_str().unwrap()).unwrap();
            let source = source_path(&root, format);
            let original = write_fixture(&source, format);
            let location = ProfileDirectory::from_local_app_data(&root, ProfileArea::Recovery).unwrap();
            let mut writer = TestChild::start(&root, format, "writer", desktop);
            wait_until(WAIT_LIMIT, || {
                assert!(writer.0.try_wait().unwrap().is_none(), "{format:?} writer exited early");
                root.join(PUBLISHED_MARKER).is_file().then_some(())
            }).expect("writer did not publish its crash checkpoint");
            let store = DraftRecovery::open(&location.existing().unwrap().unwrap()).unwrap();
            let draft = verify_published_snapshot(&store, format);
            let mut previously_bound = open();
            let version = previously_bound.open_file(source.clone()).unwrap();
            let original_origin = DraftSnapshot::capture(&previously_bound, version, format).unwrap().source_origin().unwrap();
            assert_eq!(store.read(&draft).unwrap().unwrap().source_origin(), Some(original_origin));

            writer.0.kill().unwrap();
            assert!(!writer.wait_for_exit(Duration::from_secs(5)).unwrap().success());
            assert_eq!(fs::read(&source).unwrap(), original);
            // Keep the old file alive under a different name, so the new file has a
            // different identity even though its name at startup and bytes match.
            let parked = root.join("old-source");
            fs::rename(&source, &parked).unwrap();
            fs::copy(&parked, &source).unwrap();
            let stale = DraftSnapshot::capture(&previously_bound, version, format).unwrap();
            assert!(stale.source_origin().is_none());
            let mut replacement = open();
            let replacement_version = replacement.open_file(source.clone()).unwrap();
            let replacement_origin = DraftSnapshot::capture(&replacement, replacement_version, format).unwrap().source_origin().unwrap();
            assert_ne!(replacement_origin, original_origin, "identical bytes at a new file ID must have a different origin");

            let mut reader = TestChild::start(&root, format, "reopen-replacement", desktop);
            let result = reader.wait_for_exit(WAIT_LIMIT).expect("replacement reopen blocked");
            assert!(result.success(), "{format:?} replacement reopen failed: {result}");
            assert_eq!(fs::read(&source).unwrap(), original);
            assert_eq!(fs::read(&parked).unwrap(), original);
            assert_eq!(verify_published_snapshot(&store, format), draft);
            assert_eq!(store.read(&draft).unwrap().unwrap().source_origin(), Some(original_origin));
        }
    });
}

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
#[ignore = "requires permission to create a private desktop in the Windows window station"]
fn g035_mixed_drafts_reopen_in_the_owner_workspace() {
    if let Some(root) = env::var_os(ROOT_ENV) {
        let root = isolated_child_profile(Path::new(&root));
        let desktop = env::var(DESKTOP_ENV).unwrap();
        join_test_desktop(&desktop);
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        match env::var(ROLE_ENV).as_deref() {
            Ok("foreign") => run_foreign_workspace(&root, DocumentFormat::Hwp),
            Ok("hwp") => restore_mixed_draft(&root, &desktop, DocumentFormat::Hwp),
            Ok("hwpx") => restore_mixed_draft(&root, &desktop, DocumentFormat::Hwpx),
            _ => panic!("unknown mixed draft role"),
        }
        return;
    }
    on_recovery_process_desktop("mixed", run_mixed_draft_cases);
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
#[ignore = "requires permission to create a private desktop in the Windows window station"]
fn n044_published_unverified_save_reopens_without_retry_after_crash() {
    on_recovery_process_desktop("unverified-hwpx", |desktop| run_cases(desktop, &[DocumentFormat::Hwpx], true));
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
#[ignore = "requires permission to create a private desktop in the Windows window station"]
fn n044_hwp_published_unverified_save_reopens_without_retry_after_crash() {
    on_recovery_process_desktop("unverified-hwp", |desktop| run_cases(desktop, &[DocumentFormat::Hwp], true));
}

fn on_recovery_process_desktop(case: &str, run: fn(&str)) {
    let desktop = format!("Jueony-Recovery-{}-{case}", std::process::id());
    let (handle, result) = thread::spawn(move || {
        let name: Vec<_> = desktop.encode_utf16().chain([0]).collect();
        // The spawned thread owns the private desktop and never switches the input desktop.
        let handle = unsafe {
            CreateDesktopW(PCWSTR(name.as_ptr()), PCWSTR::null(), std::ptr::null(), 0, DESKTOP_ACCESS, std::ptr::null())
        };
        assert!(!handle.is_invalid(), "CreateDesktopW: {}", Error::from_thread());
        (handle.0.addr(), std::panic::catch_unwind(|| run(&desktop)))
    }).join().unwrap();
    assert!(unsafe { CloseDesktop(HANDLE(handle as *mut c_void)) }.as_bool(), "CloseDesktop: {}", Error::from_thread());
    result.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

// DESKTOP_READOBJECTS | CREATEWINDOW | CREATEMENU | WRITEOBJECTS.
const DESKTOP_ACCESS: u32 = 0x0087;
windows::core::link!("user32.dll" "system" fn CreateDesktopW(name: PCWSTR, device: PCWSTR,
    mode: *const c_void, flags: u32, access: u32, attributes: *const c_void) -> HANDLE);
windows::core::link!("user32.dll" "system" fn OpenDesktopW(name: PCWSTR, flags: u32, inherit: BOOL, access: u32) -> HANDLE);
windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> BOOL);
windows::core::link!("user32.dll" "system" fn CloseDesktop(desktop: HANDLE) -> BOOL);

fn join_test_desktop(desktop: &str) {
    assert!(desktop.starts_with("Jueony-Recovery-"));
    let name: Vec<_> = desktop.encode_utf16().chain([0]).collect();
    let handle = unsafe { OpenDesktopW(PCWSTR(name.as_ptr()), 0, BOOL(0), DESKTOP_ACCESS) };
    assert!(!handle.is_invalid(), "OpenDesktopW: {}", Error::from_thread());
    // Keep the desktop handle associated with this thread until the test child exits.
    assert!(unsafe { SetThreadDesktop(handle) }.as_bool(), "SetThreadDesktop: {}", Error::from_thread());
}

fn run_cases(desktop: &str, formats: &[DocumentFormat], unverified: bool) {
    use sha2::{Digest, Sha256};
    for &format in formats {
        let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
        let root = scratch.path().canonicalize().unwrap();
        fs::write(root.join(FIXTURE_MARKER), root.file_name().unwrap().to_str().unwrap()).unwrap();
        let source = source_path(&root, format);
        let original = write_fixture(&source, format);
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::Recovery).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무" }).unwrap();
        let other_workspace = workspaces.state().active_workspace().unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "복구 업무" }).unwrap();
        let owner_workspace = workspaces.state().active_workspace().unwrap();
        let location = profile.clone().scope_recovery().unwrap();
        assert!(location.existing().unwrap().is_none());

        // The parent holds this Windows handle across the child's failed save and crash.
        let sharing_lock = (!unverified && env::var_os(SHARING_ONLY_ENV).is_some()).then(|| {
            fs::OpenOptions::new().read(true).share_mode(3).open(&source).unwrap()
        });
        let role = if unverified { "unverified-writer" } else { "writer" };
        let mut writer = TestChild::start(&root, format, role, desktop);
        wait_until(WAIT_LIMIT, || {
            if let Some(status) = writer.0.try_wait().unwrap() {
                panic!("{format:?} editor exited before it published a draft: {status}");
            }
            root.join(PUBLISHED_MARKER).is_file().then_some(())
        }).expect("editor did not publish the draft using the real Windows timer");
        let store = DraftRecovery::open(&location.existing().unwrap().unwrap()).unwrap();
        let draft = verify_published_snapshot(&store, format);
        let recorded_origin = store.read(&draft).unwrap().unwrap().source_origin().unwrap();
        let recovery_dir = location.existing().unwrap().unwrap();
        let checkpoint_files = || {
            let mut files: Vec<_> = fs::read_dir(&recovery_dir).unwrap().map(|entry| entry.unwrap().path())
                .filter(|path| path.is_file()).collect();
            files.sort();
            files.into_iter().map(|path| (path.clone(), fs::read(path).unwrap())).collect::<Vec<_>>()
        };
        let committed = checkpoint_files();
        assert!(!committed.is_empty());
        let other = tempfile::tempdir().unwrap();
        let other_location = ProfileDirectory::from_local_app_data(other.path(), ProfileArea::Recovery).unwrap();
        let isolated = DraftRecovery::open(&other_location.ensure().unwrap()).unwrap();
        assert!(isolated.drafts().unwrap().is_empty());
        #[cfg(feature = "native-isolated-desktop-tests")]
        if unverified {
            wait_until(WAIT_LIMIT, || {
                if let Some(status) = writer.0.try_wait().unwrap() {
                    panic!("writer exited before confirming unverified publication: {status}");
                }
                root.join(UNVERIFIED_MARKER).is_file().then_some(())
            }).expect("writer did not observe the real readback denial");
            let published = fs::read(&source).unwrap();
            assert_ne!(published, original);
            if format == DocumentFormat::Hwp {
                let cfb = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";
                assert!(original.starts_with(cfb) && published.starts_with(cfb), "bound HWP storage changed format");
            }
            assert_eq!(checkpoint_files(), committed);
            writer.0.kill().expect("force exit of the exact writer child");
            assert!(!writer.wait_for_exit(Duration::from_secs(5)).unwrap().success());

            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
            let foreign = profile.clone().scope_recovery().unwrap();
            assert!(DraftRecovery::open(&foreign.ensure().unwrap()).unwrap().drafts().unwrap().is_empty());
            let mut child = TestChild::start(&root, format, "foreign", desktop);
            assert!(child.wait_for_exit(WAIT_LIMIT).unwrap().success());
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner_workspace }).unwrap();
            let mut child = TestChild::start(&root, format, "explicit-reopen", desktop);
            assert!(child.wait_for_exit(WAIT_LIMIT).unwrap().success());
            assert_eq!(verify_published_snapshot(&store, format), draft);
            assert_eq!(checkpoint_files(), committed);
            assert_eq!(fs::read(&source).unwrap(), published);
            let mut snapshots = committed.iter()
                .filter(|(path, _)| path.extension().is_some_and(|extension| extension == "snapshot"));
            let (checkpoint, snapshot) = snapshots.next().expect("expected one preserved recovery snapshot");
            assert!(snapshots.next().is_none());
            assert!(checkpoint.is_file());
            eprintln!("{format:?}: original SHA-256 {:x}, published source SHA-256 {:x}, retained snapshot SHA-256 {:x}",
                Sha256::digest(&original), Sha256::digest(&published), Sha256::digest(snapshot));
            continue;
        }
        assert_eq!(fs::read(&source).unwrap(), original, "the locked save changed its source");
        eprintln!("{format:?}: timer published in the owner workspace; original SHA-256 {:x} unchanged", Sha256::digest(&original));

        let external_bytes = if sharing_lock.is_some() { original.clone() } else {
            let mut external = open();
            let opened = external.open_file(source.clone()).unwrap();
            let changed = external.replace_text(ReplaceText {
                version: opened,
                range: TextRange { paragraph: BODY, bytes: 0..ORIGINAL.len() },
                replacement: EXTERNAL,
            }).unwrap();
            external.save_document(changed).unwrap();
            let external_bytes = fs::read(&source).unwrap();
            assert_ne!(external_bytes, original);
            write_signal(&root, SOURCE_CHANGED_MARKER, b"external save verified");
            wait_until(WAIT_LIMIT, || {
                if let Some(status) = writer.0.try_wait().unwrap() {
                    panic!("{format:?} editor exited before rejecting the external change: {status}");
                }
                root.join(CONFLICT_MARKER).is_file().then_some(())
            }).expect("editor did not reject saving over the external change");
            external_bytes
        };
        writer.0.kill().expect("force exit of the exact editor child");
        let killed = writer.wait_for_exit(Duration::from_secs(5)).expect("terminated editor did not exit");
        assert!(!killed.success(), "writing editor exited normally instead of being terminated");
        drop(sharing_lock);
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: other_workspace }).unwrap();
        let foreign_location = profile.clone().scope_recovery().unwrap();
        let foreign = DraftRecovery::open(&foreign_location.ensure().unwrap()).unwrap();
        assert!(foreign.drafts().unwrap().is_empty());
        assert!(foreign.read(&draft).unwrap().is_none());
        let mut foreign_child = TestChild::start(&root, format, "foreign", desktop);
        let foreign_status = foreign_child.wait_for_exit(WAIT_LIMIT).expect("wrong-workspace startup blocked");
        assert!(foreign_status.success(), "{format:?} wrong-workspace startup failed: {foreign_status}");
        assert!(foreign.drafts().unwrap().is_empty());
        assert_eq!(checkpoint_files(), committed);
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: owner_workspace }).unwrap();

        assert_eq!(verify_published_snapshot(&store, format), draft);
        assert_eq!(store.read(&draft).unwrap().unwrap().source_origin(), Some(recorded_origin));
        assert_eq!(fs::read(&source).unwrap(), external_bytes, "the interrupted editor changed its source");

        let saved_copy = restored_path(&root, format);
        assert!(!saved_copy.exists());
        let mut reopened = TestChild::start(&root, format, "restore", desktop);
        let status = reopened.wait_for_exit(WAIT_LIMIT).expect("the restored editor did not complete");
        assert!(status.success(), "{format:?} restored editor assertions failed: {status}");
        let mut readback_child = TestChild::start(&root, format, "readback", desktop);
        let readback_status = readback_child.wait_for_exit(WAIT_LIMIT).expect("saved copy editor did not close");
        assert!(readback_status.success(), "{format:?} saved copy editor failed: {readback_status}");
        assert_eq!(verify_published_snapshot(&store, format), draft, "opening a draft replaced the stored item");
        assert!(isolated.drafts().unwrap().is_empty());
        assert!(isolated.read(&draft).unwrap().is_none());
        assert_eq!(checkpoint_files(), committed);
        assert_eq!(fs::read(&source).unwrap(), external_bytes, "startup recovery changed the original file");
        let mut readback = open();
        let saved = readback.open_file(saved_copy).unwrap();
        assert_eq!(readback.paragraph(saved, BODY).unwrap(), RECOVERED);
        eprintln!("{format:?}: writer PID {}, forced exit {killed}; foreign PID {}, restore PID {}, readback PID {} exited normally; source SHA-256 {:x}",
            writer.0.id(), foreign_child.0.id(), reopened.0.id(), readback_child.0.id(), Sha256::digest(&external_bytes));
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn mixed_body(format: DocumentFormat) -> &'static str {
    match format {
        DocumentFormat::Hwp => "바이너리 업무 초안",
        DocumentFormat::Hwpx => "패키지 업무 초안",
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn run_mixed_draft_cases(desktop: &str) {
    use jueony_editor_native::{DraftRecoveryMetadata, DraftSnapshot, workspaces::{WorkspaceCommand, WorkspaceStore}};

    let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    fs::write(root.join(FIXTURE_MARKER), root.file_name().unwrap().to_str().unwrap()).unwrap();
    let profile = ProfileDirectory::from_local_app_data(&root, ProfileArea::Recovery).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "이웃 업무" }).unwrap();
    let foreign = workspaces.state().active_workspace().unwrap();
    workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "초안 소유 업무" }).unwrap();
    let owner = workspaces.state().active_workspace().unwrap();
    let directory = profile.clone().scope_recovery().unwrap().ensure().unwrap();
    let store = DraftRecovery::open(&directory).unwrap();
    let sources = [DocumentFormat::Hwp, DocumentFormat::Hwpx].map(|format| {
        let path = source_path(&root, format);
        let original = write_fixture(&path, format);
        let mut editor = open();
        let version = editor.open_file(path.clone()).unwrap();
        let version = editor.replace_text(ReplaceText {
            version, range: TextRange { paragraph: BODY, bytes: 0..ORIGINAL.len() }, replacement: mixed_body(format),
        }).unwrap();
        let draft = DraftSnapshot::capture(&editor, version, format).unwrap().with_metadata(DraftRecoveryMetadata {
            workspace_id: Some(owner.get()), display_name: "합성 원본".into(), dirty: true, captured_at_ms: 1,
        });
        store.publish(None, &draft).unwrap();
        (path, original)
    });
    let draft_bytes = || {
        let mut records: Vec<_> = fs::read_dir(&directory).unwrap().map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "snapshot"))
            .map(|path| (path.clone(), fs::read(path).unwrap())).collect();
        records.sort();
        records
    };
    let before = draft_bytes();
    assert_eq!(before.len(), 2);
    for (workspace, role) in [(foreign, "foreign"), (owner, "hwp"), (owner, "hwpx")] {
        if workspaces.state().active_workspace() != Some(workspace) {
            workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
        }
        let mut child = TestChild(Command::new(env::current_exe().unwrap())
            .args(["--exact", MIXED_TEST_NAME, "--ignored", "--nocapture"])
            .env(ROOT_ENV, &root).env(DESKTOP_ENV, desktop).env(ROLE_ENV, role)
            .spawn().unwrap());
        assert!(child.wait_for_exit(WAIT_LIMIT).expect("mixed recovery child timed out").success(), "{role}");
        assert_eq!(draft_bytes(), before);
        for (path, original) in &sources {
            assert_eq!(&fs::read(path).unwrap(), original);
        }
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn restore_mixed_draft(root: &Path, desktop: &str, format: DocumentFormat) {
    use windows::Win32::UI::WindowsAndMessaging::{IDNO, IsWindow};

    let location = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap().scope_recovery().unwrap();
    let store = DraftRecovery::open(&location.existing().unwrap().unwrap()).unwrap();
    let ids = store.drafts().unwrap();
    assert_eq!(ids.len(), 2);
    let index = ids.iter().position(|id| store.read(id).unwrap().unwrap().format() == format).unwrap();
    let window = show_test_window();
    let (hwnd, state) = (window.hwnd, &window.state);
    state.enable_document_tabs(hwnd).unwrap();
    let recovery_tab = state.active_document_tab().unwrap();
    let owner_address = hwnd.0.addr();
    let desktop = desktop.to_owned();
    let driver = thread::spawn(move || {
        join_test_desktop(&desktop);
        let owner = HWND(owner_address as *mut c_void);
        let prompt = || wait_until(WAIT_LIMIT, || find_recovery_yes(owner, std::process::id())).unwrap();
        let (first, yes) = prompt();
        let (dialog, button) = if index == 0 {
            (first, yes)
        } else {
            let no = unsafe { GetDlgItem(Some(first), IDNO.0) }.unwrap();
            unsafe { PostMessageW(Some(first), WM_COMMAND, WPARAM(IDNO.0 as usize), LPARAM(no.0 as isize)) }.unwrap();
            wait_until(WAIT_LIMIT, || (!unsafe { IsWindow(Some(first)).as_bool() }).then_some(())).unwrap();
            prompt()
        };
        unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(IDYES.0 as usize), LPARAM(button.0 as isize)) }.unwrap();
    });
    state.restore_on_startup_with(hwnd, Ok(location));
    driver.join().unwrap();
    let verify_recovered = || {
        assert_eq!(state.active_document_tab(), Some(recovery_tab));
        let preview = state.preview.borrow();
        assert!(preview.has_unsaved_changes());
        assert!(preview.file_path().is_none());
        assert_eq!(preview.preferred_format(), format);
        assert_eq!(preview.paragraph_snapshot().unwrap().text, mixed_body(format));
    };
    verify_recovered();
    for source_format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let path = source_path(root, source_format);
        assert!(state.create_document_tab(hwnd, Some(path.clone())));
        {
            assert_ne!(state.active_document_tab(), Some(recovery_tab));
            let preview = state.preview.borrow();
            assert_eq!(preview.file_path(), Some(path.as_path()));
            assert_eq!(preview.preferred_format(), source_format);
            assert_eq!(preview.paragraph_snapshot().unwrap().text, ORIGINAL);
            assert!(!preview.has_unsaved_changes());
        }
        history_command(&window, super::MenuCommand::CloseTab);
        verify_recovered();
    }
}

fn isolated_child_profile(path: &Path) -> PathBuf {
    let root = path.canonicalize().unwrap();
    let temp = env::temp_dir().canonicalize().unwrap();
    let name = root.file_name().and_then(|name| name.to_str()).unwrap();
    assert_eq!(root.parent(), Some(temp.as_path()), "child rejects a non-temporary profile");
    assert!(name.starts_with(SCRATCH_PREFIX));
    assert_eq!(fs::read_to_string(root.join(FIXTURE_MARKER)).unwrap(), name);
    root
}

fn extension(format: DocumentFormat) -> &'static str {
    match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" }
}

fn source_path(root: &Path, format: DocumentFormat) -> PathBuf {
    root.join(format!("합성 원본.{}", extension(format)))
}

fn restored_path(root: &Path, format: DocumentFormat) -> PathBuf {
    root.join(format!("복원 사본.{}", extension(format)))
}

#[test]
#[cfg(feature = "native-isolated-desktop-tests")]
fn loss_notice_explains_the_rejection_and_same_format_save_as_works() {
    super::window_tabs_test::on_test_desktop("LossNotice", exercise_loss_notice);
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn reserved_textbox_alignment_save_as_refuses_loss_without_creating_a_copy() {
    super::window_tabs_test::on_test_desktop("TextboxAlignmentSaveAs", |_| {
        use jueony_editor_native::DocumentError;

        let window = show_test_window();
        let scratch = tempfile::tempdir().unwrap();
        let input = include_bytes!("../tests/fixtures/textbox-reserved-alignment.hwp");
        let source = scratch.path().join("원본.hwp");
        fs::write(&source, input).unwrap();
        let mut preview = window.state.preview.borrow_mut();
        preview.open_file(source.clone()).unwrap();
        let rejected = scratch.path().join("변환.hwpx");
        assert_eq!(preview.save_new_file(rejected.clone()), Err(FileError::Document(DocumentError::ContentLoss)));
        assert!(!rejected.exists());
        assert_eq!(preview.file_path(), Some(source.as_path()));
        let copy = scratch.path().join("같은 형식.hwp");
        preview.save_new_file(copy.clone()).unwrap();
        assert_eq!(fs::read(copy).unwrap(), input);
        assert_eq!(fs::read(source).unwrap(), input);
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_loss_notice(_: usize) {
    use jueony_editor_native::DocumentError;
    use windows::Win32::UI::WindowsAndMessaging::{
        KillTimer, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROCRET,
    };

    let window = show_test_window();
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("원본.hwpx");
    let input = include_bytes!("../tests/fixtures/nr17-multipage-nested-auto.hwpx");
    fs::write(&source, input).unwrap();
    let mut preview = window.state.preview.borrow_mut();
    preview.open_file(source.clone()).unwrap();

    let rejected = scratch.path().join("변환.hwp");
    let error = preview.save_new_file(rejected.clone()).unwrap_err();
    assert_eq!(error, FileError::Document(DocumentError::ContentLoss));
    let notice = super::file_error_message(error);
    assert_eq!(notice, "문서 내용이 손실될 수 있어 저장을 중단했습니다. 다른 형식으로 변환하려던 경우 현재 문서 형식으로 새 이름을 지정해 다시 시도하세요.");
    assert_ne!(notice, super::file_error_message(FileError::Document(DocumentError::EngineFailure)));
    assert!(!rejected.exists());
    assert_eq!(preview.file_path(), Some(source.as_path()));

    let occupied = scratch.path().join("기존 대상.hwp");
    let existing = b"protected existing file";
    fs::write(&occupied, existing).unwrap();
    assert_eq!(preview.save_new_file(occupied.clone()), Err(FileError::TargetExists));
    assert_eq!(fs::read(occupied).unwrap(), existing);
    drop(preview);

    let ui_thread = unsafe { GetWindowThreadProcessId(window.hwnd, None) };
    let hook = unsafe { SetWindowsHookExW(WH_CALLWNDPROCRET, Some(inspect_loss_dialog), None, ui_thread) }.unwrap();
    let timer = unsafe { SetTimer(Some(window.hwnd), 125, 25, Some(loss_dialog_timeout)) };
    assert_ne!(timer, 0);
    super::show_file_error(window.hwnd, notice);
    let _ = unsafe { KillTimer(Some(window.hwnd), timer) };
    unsafe { UnhookWindowsHookEx(hook) }.unwrap();
    let captions = LOSS_DIALOG_CAPTIONS.with(|captions| captions.take())
        .expect("the owned Jueony message box did not appear");
    assert!(captions.iter().any(|caption| caption == notice), "unexpected Win32 dialog captions: {captions:?}");

    let mut preview = window.state.preview.borrow_mut();
    let recovered = scratch.path().join("원본 형식 사본.hwpx");
    preview.save_new_file(recovered.clone()).unwrap();
    assert_eq!(preview.file_path(), Some(recovered.as_path()));
    assert_eq!(preview.preferred_format(), DocumentFormat::Hwpx);
    let mut reopened = open();
    let document = reopened.open_file(recovered).unwrap();
    let matches = reopened.find_nested_cell_text(document, "중첩 셀 🧩").unwrap();
    assert_eq!(matches.matches.len(), 1);
    assert_eq!(fs::read(source).unwrap(), input);
}

#[cfg(feature = "native-isolated-desktop-tests")]
thread_local! {
    static LOSS_DIALOG_CAPTIONS: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
    static LOSS_DIALOG_ATTEMPTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "native-isolated-desktop-tests")]
unsafe extern "system" fn loss_dialog_timeout(owner: HWND, _: u32, timer: usize, _: u32) {
    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostQuitMessage};
    let attempt = LOSS_DIALOG_ATTEMPTS.with(|count| {
        let next = count.get() + 1;
        count.set(next);
        next
    });
    if attempt >= 400 {
        let _ = unsafe { KillTimer(Some(owner), timer) };
        unsafe { PostQuitMessage(0) };
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
unsafe extern "system" fn inspect_loss_dialog(code: i32, sent: WPARAM, state: LPARAM) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, CWPRETSTRUCT, WM_INITDIALOG, WM_SHOWWINDOW};
    if code >= 0 && LOSS_DIALOG_CAPTIONS.with(|captions| captions.borrow().is_none()) {
        // This thread-local hook only observes the test's own Win32 window messages.
        let message = unsafe { &*(state.0 as *const CWPRETSTRUCT) };
        if matches!(message.message, WM_INITDIALOG | WM_SHOWWINDOW) && class_is(message.hwnd, "#32770") {
            read_loss_dialog(message.hwnd);
        }
    }
    unsafe { CallNextHookEx(None, code, sent, state) }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn read_loss_dialog(dialog: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_CHILD, GW_HWNDNEXT, WM_CLOSE};

    let mut title = [0_u16; 80];
    let count = unsafe { GetWindowTextW(dialog, &mut title) } as usize;
    if !title[..count].iter().copied().eq("Jueony".encode_utf16()) {
        return;
    }
    let mut child = unsafe { GetWindow(dialog, GW_CHILD) }.ok();
    let mut captions = Vec::new();
    while let Some(hwnd) = child {
        let mut text = [0_u16; 512];
        let count = unsafe { GetWindowTextW(hwnd, &mut text) } as usize;
        captions.push(String::from_utf16_lossy(&text[..count]));
        child = unsafe { GetWindow(hwnd, GW_HWNDNEXT) }.ok();
    }
    if !captions.iter().any(|caption| caption.contains("저장을 중단했습니다")) {
        return;
    }
    let posted = unsafe { PostMessageW(Some(dialog), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    if posted.is_ok() {
        LOSS_DIALOG_CAPTIONS.with(|value| value.replace(Some(captions)));
    }
}

fn write_fixture(path: &Path, format: DocumentFormat) -> Vec<u8> {
    let mut editor = open();
    let empty = editor.create_document().unwrap();
    let original = editor.replace_text(ReplaceText {
        version: empty,
        range: TextRange { paragraph: BODY, bytes: 0..0 },
        replacement: ORIGINAL,
    }).unwrap();
    let bytes = editor.encode_document(original, format).unwrap();
    fs::write(path, &bytes).unwrap();
    bytes
}

fn history_command(window: &Window, command: super::MenuCommand) {
    unsafe { SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None) };
}

fn assert_empty_history(window: &Window) {
    let snapshot = || {
        let preview = window.state.preview.borrow();
        let snapshot = preview.text_snapshot().unwrap();
        (snapshot.version, snapshot.caret, snapshot.anchor, snapshot.text.to_owned(),
            preview.file_path().map(Path::to_path_buf))
    };
    let before = snapshot();
    for action in [super::MenuCommand::Undo, super::MenuCommand::Redo] {
        history_command(window, action);
        assert_eq!(snapshot(), before);
        assert_eq!(window.state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
    }
}

fn insert_new_edit(window: &Window) {
    for unit in NEW_EDIT.encode_utf16() {
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
    }
}

fn run_writer(root: &Path, format: DocumentFormat) {
    let unverified = env::var(ROLE_ENV).as_deref() == Ok("unverified-writer");
    let window = show_test_window();
    let location = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap().scope_recovery().unwrap();
    window.state.restore_on_startup_with(window.hwnd, Ok(location.clone()));
    assert!(window.state.recovery.borrow().is_some(), "startup did not start the timer");
    {
        let mut preview = window.state.preview.borrow_mut();
        preview.open_file(source_path(root, format)).unwrap();
        assert_eq!(preview.paragraph_snapshot().unwrap().text, ORIGINAL);
        assert!(!preview.has_unsaved_changes());
        window.state.sync_active_tsf(&mut preview);
    }
    window.state.refresh_file_view(window.hwnd);
    for unit in INSERTED.encode_utf16() {
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(unit.into())), Some(LPARAM(1))) };
    }
    {
        let preview = window.state.preview.borrow();
        assert_eq!(preview.paragraph_snapshot().unwrap().text, RECOVERED);
        assert!(preview.has_unsaved_changes());
        assert_eq!(preview.preferred_format(), format);
    }
    history_command(&window, super::MenuCommand::Undo);
    assert_ne!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, RECOVERED);
    history_command(&window, super::MenuCommand::Redo);
    assert_eq!(window.state.preview.borrow().paragraph_snapshot().unwrap().text, RECOVERED);
    if !unverified && env::var_os(SHARING_ONLY_ENV).is_some() {
        let mut preview = window.state.preview.borrow_mut();
        let before = preview.dirty_version().unwrap();
        let result = preview.save_file();
        assert!(matches!(result, Err(FileError::PermissionDenied | FileError::WriteFailed)));
        assert_eq!(preview.dirty_version(), Some(before));
        assert_eq!(preview.paragraph_snapshot().unwrap().text, RECOVERED);
        eprintln!("{format:?}: external Windows share lock denied normal save before timer dispatch");
    }
    let mut recovery_ticks = 0;
    let mut published = false;
    let mut checked_conflict = false;
    let mut message = MSG::default();
    loop {
        let received = unsafe { GetMessageW(&mut message, None, 0, 0) }.0;
        assert!(received > 0, "writing editor left its message loop before force exit");
        let recovery_tick = message.hwnd == window.hwnd && message.message == WM_TIMER
            && message.wParam.0 == RECOVERY_TIMER;
        if !window.state.route_find_dialog(&message) && !window.state.route_tsf_key(&message) {
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        if recovery_tick && !published {
            recovery_ticks += 1;
            if let Some(directory) = location.existing().unwrap() {
                let store = DraftRecovery::open(&directory).unwrap();
                if !store.drafts().unwrap().is_empty() {
                    let draft = verify_published_snapshot(&store, format);
                    assert!(store.read(&draft).unwrap().unwrap().source_origin().is_some());
                    let entry = fs::read_dir(&directory).unwrap().map(|entry| entry.unwrap().path())
                        .find(|path| path.extension().is_some_and(|extension| extension == "snapshot")).unwrap();
                    // A draft of a saved document records its verified origin and the original's identity.
                    assert_eq!(&fs::read(entry).unwrap()[8..10], &jueony_editor_native::SCOPED_DRAFT_SCHEMA.to_le_bytes());
                    assert!(recovery_ticks >= 4, "recovery did not wait through the quiet period");
                    let source = source_path(root, format);
                    // Allow reads and writes while denying replacement of the bound file.
                    if !unverified && env::var_os(SHARING_ONLY_ENV).is_none() {
                        let lock = fs::OpenOptions::new().read(true).share_mode(3).open(&source).unwrap();
                        let mut preview = window.state.preview.borrow_mut();
                        assert!(matches!(preview.save_file(), Err(FileError::PermissionDenied | FileError::WriteFailed)));
                        assert_eq!(preview.file_path(), Some(source.as_path()));
                        assert!(preview.has_unsaved_changes());
                        drop(lock);
                    }
                    write_signal(root, PUBLISHED_MARKER, b"validated WM_TIMER draft");
                    published = true;
                }
            }
        }
        #[cfg(feature = "native-isolated-desktop-tests")]
        if recovery_tick && published && unverified && !checked_conflict {
            save_with_denied_readback(&window, root, format);
            checked_conflict = true;
        }
        if recovery_tick && published && !checked_conflict && root.join(SOURCE_CHANGED_MARKER).is_file() {
            let mut preview = window.state.preview.borrow_mut();
            assert_eq!(preview.save_file(), Err(FileError::ExternalChange));
            assert_eq!(preview.file_path(), Some(source_path(root, format).as_path()));
            assert_eq!(preview.paragraph_snapshot().unwrap().text, RECOVERED);
            assert!(preview.has_unsaved_changes());
            write_signal(root, CONFLICT_MARKER, b"stale binding rejected");
            checked_conflict = true;
        }
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn save_with_denied_readback(window: &Window, root: &Path, format: DocumentFormat) {
    use std::{cell::RefCell, rc::Rc};
    let source = source_path(root, format);
    let dirty = window.state.preview.borrow().dirty_version().unwrap();
    let bound_before = fs::read(&source).unwrap();
    let lock = Rc::new(RefCell::new(None));
    let retained = Rc::clone(&lock);
    let expected = source.clone();
    jueony_editor_native::observe_next_save_readback(move |path| {
        assert_eq!(path.canonicalize().unwrap(), expected.canonicalize().unwrap());
        *retained.borrow_mut() = Some(fs::OpenOptions::new().write(true).share_mode(7).open(path).unwrap());
    });
    assert_eq!(window.state.document_file_session().save(None).err(), Some(FileError::OutcomeUnknown));
    assert!(lock.borrow_mut().take().is_some(), "the native post-publish lock was never acquired");
    let published = fs::read(&source).unwrap();
    assert_ne!(published, bound_before);
    // A repeat request from the same binding must stop before a second publication.
    jueony_editor_native::observe_next_save_readback(|_| panic!("an unverified binding published a second time"));
    assert_eq!(window.state.document_file_session().save(None).err(), Some(FileError::OutcomeUnknown));
    assert_eq!(fs::read(&source).unwrap(), published);
    let preview = window.state.preview.borrow();
    assert_eq!(preview.dirty_version(), Some(dirty));
    assert_eq!(preview.file_path(), Some(source.as_path()));
    assert_eq!(preview.paragraph_snapshot().unwrap().text, RECOVERED);
    eprintln!("{format:?}: published, denied native readback, preserved the dirty revision and rejected repeat save");
    write_signal(root, UNVERIFIED_MARKER, b"published, failed readback, refused repeat");
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn run_explicit_reopen(root: &Path, format: DocumentFormat, replaced_source: bool) {
    use windows::Win32::UI::WindowsAndMessaging::IDCANCEL;
    let window = show_test_window();
    let state = &window.state;
    let hwnd = window.hwnd;
    let location = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap().scope_recovery().unwrap();
    let store = DraftRecovery::open(&location.existing().unwrap().unwrap()).unwrap();
    let draft = verify_published_snapshot(&store, format);
    state.enable_document_tabs(hwnd).unwrap();
    let owner_address = hwnd.0.addr();
    let desktop = env::var(DESKTOP_ENV).unwrap();
    let later = thread::spawn(move || {
        join_test_desktop(&desktop);
        let owner = HWND(owner_address as *mut c_void);
        let (dialog, _) = wait_until(WAIT_LIMIT - Duration::from_secs(5), || find_recovery_yes(owner, std::process::id()))
            .expect("owner restart did not offer the retained draft");
        let button = unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.unwrap();
        unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(button.0 as isize)) }.unwrap();
    });
    state.restore_on_startup_with(hwnd, Ok(location));
    later.join().unwrap();
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "");
    let source = source_path(root, format);
    state.open_document_path(hwnd, source.clone());
    {
        let preview = state.preview.borrow();
        assert_eq!(preview.file_path(), Some(source.as_path()));
        assert_eq!(preview.preferred_format(), format);
        assert_eq!(preview.paragraph_snapshot().unwrap().text,
            if replaced_source { ORIGINAL } else { RECOVERED });
        assert!(!preview.has_unsaved_changes());
    }
    if replaced_source {
        assert_empty_history(&window);
        insert_new_edit(&window);
        assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, format!("{NEW_EDIT}{ORIGINAL}"));
        history_command(&window, super::MenuCommand::Undo);
        assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, ORIGINAL);
        let undone = state.preview.borrow().text_snapshot().unwrap().version;
        history_command(&window, super::MenuCommand::Undo);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, undone);
        assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
        assert!(state.create_document_tab(hwnd, None));
        assert!(state.preview.borrow().file_path().is_none());
        assert_eq!(verify_published_snapshot(&store, format), draft);
        // The owning process exits without saving or discarding either document.
        return;
    }
    let opened_tab = state.active_document_tab().unwrap();
    assert!(state.create_document_tab(hwnd, None));
    assert_ne!(state.active_document_tab(), Some(opened_tab));
    assert!(state.preview.borrow().file_path().is_none());
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, "");
    assert_eq!(verify_published_snapshot(&store, format), draft);
    close_clean_window(&window);
}

fn run_foreign_workspace(root: &Path, format: DocumentFormat) {
    let window = show_test_window();
    let location = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap().scope_recovery().unwrap();
    window.state.restore_on_startup_with(window.hwnd, Ok(location));
    let preview = window.state.preview.borrow();
    assert!(!preview.has_unsaved_changes());
    assert!(preview.file_path().is_none());
    assert_eq!(preview.paragraph_snapshot().unwrap().text, "");
    assert!(!restored_path(root, format).exists());
    drop(preview);
    close_clean_window(&window);
}

fn close_clean_window(window: &Window) {
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, WM_CLOSE};
    unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn cancel_dirty_close(window: &Window) {
    use windows::Win32::UI::WindowsAndMessaging::{GW_ENABLEDPOPUP, IDCANCEL, IsWindow, KillTimer, SetTimer, WM_CLOSE};
    unsafe extern "system" fn cancel(owner: HWND, _: u32, timer: usize, _: u32) {
        if let Ok(dialog) = unsafe { GetWindow(owner, GW_ENABLEDPOPUP) } {
            if unsafe { GetWindow(dialog, GW_OWNER) }.ok() == Some(owner)
                && unsafe { GetDlgItem(Some(dialog), IDCANCEL.0) }.is_ok()
            {
                let _ = unsafe { KillTimer(Some(owner), timer) };
                let _ = unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0)) };
            }
        }
    }
    let hwnd = window.hwnd;
    assert_ne!(unsafe { SetTimer(Some(hwnd), 178, 25, Some(cancel)) }, 0);
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(unsafe { IsWindow(Some(hwnd)).as_bool() });
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn shell_path(path: &Path) -> PathBuf {
    let path = path.to_str().unwrap();
    PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(path))
}

fn run_saved_copy_readback(root: &Path, format: DocumentFormat) {
    let window = show_test_window();
    let copy = restored_path(root, format);
    window.state.open_document_path(window.hwnd, copy.clone());
    let preview = window.state.preview.borrow();
    assert_eq!(preview.file_path(), Some(copy.as_path()));
    assert_eq!(preview.preferred_format(), format);
    assert_eq!(preview.paragraph_snapshot().unwrap().text, RECOVERED);
    assert!(!preview.has_unsaved_changes());
    drop(preview);
    #[cfg(feature = "native-isolated-desktop-tests")]
    {
        let before = fs::read(&copy).unwrap();
        let output = root.join(format!("재시작 사본.{}", extension(format)));
        crate::file_dialog::modal_test::FORM_SAVE_REQUEST.set(Some((shell_path(&output), false)));
        history_command(&window, super::MenuCommand::SaveAs);
        assert_eq!(fs::read(&copy).unwrap(), before);
        let mut reader = open();
        let version = reader.open_file(output).unwrap();
        assert_eq!(reader.paragraph(version, BODY).unwrap(), RECOVERED);
        eprintln!("{format:?}: fresh HWND saved a separate name and preserved the recovered copy");
    }
    close_clean_window(&window);
}

fn run_restore(root: &Path, format: DocumentFormat, desktop: &str) {
    let window = show_test_window();
    let location = ProfileDirectory::from_local_app_data(root, ProfileArea::Recovery).unwrap().scope_recovery().unwrap();
    window.state.enable_document_tabs(window.hwnd).unwrap();
    let owner_address = window.hwnd.0.addr();
    let desktop = desktop.to_owned();
    let driver = thread::spawn(move || {
        join_test_desktop(&desktop);
        let owner = HWND(owner_address as *mut c_void);
        let (dialog, button) = wait_until(WAIT_LIMIT - Duration::from_secs(5), || {
            find_recovery_yes(owner, std::process::id())
        }).expect("the test editor did not create its owned startup recovery dialog");
        // Post directly to this test process's modal without using the input desktop.
        unsafe { PostMessageW(Some(dialog), WM_COMMAND, WPARAM(IDYES.0 as usize), LPARAM(button.0 as isize)) }.unwrap();
    });
    window.state.restore_on_startup_with(window.hwnd, Ok(location));
    driver.join().unwrap();

    let state = &window.state;
    let recovered_tab = state.active_document_tab().unwrap();
    let recovered_version = state.preview.borrow().text_snapshot().unwrap().version;
    assert_empty_history(&window);
    assert!(state.create_document_tab(window.hwnd, Some(source_path(root, format))));
    assert_ne!(state.active_document_tab(), Some(recovered_tab));
    let expected_source = if env::var_os(SHARING_ONLY_ENV).is_some() { ORIGINAL } else { EXTERNAL };
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, expected_source);
    assert_empty_history(&window);
    state.cycle_document_tab(window.hwnd, false);
    assert_eq!(state.active_document_tab(), Some(recovered_tab));
    assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, recovered_version);
    assert_empty_history(&window);

    insert_new_edit(&window);
    let edited = state.preview.borrow().paragraph_snapshot().unwrap().text.to_owned();
    assert_eq!(edited, format!("{NEW_EDIT}{RECOVERED}"));
    history_command(&window, super::MenuCommand::Undo);
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, RECOVERED);
    history_command(&window, super::MenuCommand::Redo);
    assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, edited);
    history_command(&window, super::MenuCommand::Undo);
    assert_eq!(state.active_document_tab(), Some(recovered_tab));

    let mut preview = state.preview.borrow_mut();
    assert!(preview.file_path().is_none(), "startup must restore a separate untitled document");
    assert!(preview.has_unsaved_changes());
    assert_eq!(preview.preferred_format(), format);
    assert_eq!(preview.paragraph_snapshot().unwrap().text, RECOVERED);
    let visible_text: String = preview.page().unwrap().text.iter().map(|run| run.text.as_str()).collect();
    assert_eq!(visible_text, RECOVERED);
    assert_eq!(preview.save_file(), Err(FileError::NoFileBinding));
    let copy = restored_path(root, format);
    drop(preview);
    #[cfg(feature = "native-isolated-desktop-tests")]
    {
        use crate::file_dialog::modal_test::{FORM_SAVE_REQUEST, REENTER_SAVE_COMMAND};
        use super::{MenuCommand, window_tabs_test::shortcut};
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_S;
        let shell_copy = shell_path(&copy);
        let before = state.preview.borrow().text_snapshot().unwrap().version;
        cancel_dirty_close(&window);
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, before);
        assert!(state.preview.borrow().has_unsaved_changes());
        FORM_SAVE_REQUEST.set(Some((shell_copy.clone(), true)));
        REENTER_SAVE_COMMAND.set(Some(MenuCommand::Save as usize));
        shortcut(state, window.hwnd, VK_S.0, true, false);
        assert!(FORM_SAVE_REQUEST.take().is_none(), "canceled Shell picker was not reached");
        assert!(REENTER_SAVE_COMMAND.take().is_none());
        assert!(!copy.exists());
        assert!(state.preview.borrow().has_unsaved_changes());
        assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, before);
        FORM_SAVE_REQUEST.set(Some((shell_copy, false)));
        shortcut(state, window.hwnd, VK_S.0, true, false);
        assert!(FORM_SAVE_REQUEST.take().is_none(), "accepted Shell picker was not reached");
        eprintln!("{format:?}: canceled dirty close, suppressed duplicate save, canceled and accepted owned Shell picker with Ctrl+S");
    }
    #[cfg(not(feature = "native-isolated-desktop-tests"))]
    state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
    assert_eq!(fs::canonicalize(state.preview.borrow().file_path().unwrap()).unwrap(), fs::canonicalize(&copy).unwrap());
    assert!(!state.preview.borrow().has_unsaved_changes());
    close_clean_window(&window);
}

fn show_test_window() -> Window {
    configure_dpi().unwrap();
    let window = Window::create().unwrap();
    let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
    window.draw_initial_frame().unwrap();
    window
}

fn verify_published_snapshot(store: &DraftRecovery, format: DocumentFormat) -> DraftId {
    let mut items = store.drafts().unwrap();
    assert_eq!(items.len(), 1, "each isolated profile should receive exactly one draft");
    let item = items.pop().unwrap();
    let snapshot = store.read(&item).unwrap().unwrap();
    assert_eq!(snapshot.format(), format);
    let mut verify = open();
    let document = snapshot.restore(&mut verify).unwrap();
    assert_eq!(verify.paragraph(document, BODY).unwrap(), RECOVERED);
    item
}

fn write_signal(root: &Path, filename: &str, bytes: &[u8]) {
    let temporary = root.join(format!("{filename}.tmp"));
    fs::write(&temporary, bytes).unwrap();
    fs::rename(temporary, root.join(filename)).unwrap();
}

pub(super) fn find_recovery_yes(owner: HWND, process: u32) -> Option<(HWND, HWND)> {
    let mut actual_process = 0;
    let thread = unsafe { GetWindowThreadProcessId(owner, Some(&mut actual_process)) };
    if thread == 0 || actual_process != process || !class_is(owner, "JueonyNativeWindow") {
        return None;
    }
    let mut probe = ModalProbe { owner, process, dialog: None };
    // Enumeration and the callback complete synchronously while this local record is alive.
    let _ = unsafe { EnumThreadWindows(thread, Some(recovery_dialog), LPARAM((&raw mut probe) as isize)) };
    let dialog = probe.dialog?;
    let button = unsafe { GetDlgItem(Some(dialog), IDYES.0) }.ok()?;
    Some((dialog, button))
}

struct ModalProbe {
    owner: HWND,
    process: u32,
    dialog: Option<HWND>,
}

unsafe extern "system" fn recovery_dialog(hwnd: HWND, state: LPARAM) -> BOOL {
    let probe = unsafe { &mut *(state.0 as *mut ModalProbe) };
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process)) };
    if thread != 0 && process == probe.process && unsafe { GetWindow(hwnd, GW_OWNER) }.ok() == Some(probe.owner)
        && class_is(hwnd, "#32770")
    {
        let mut title = [0; 80];
        let count = unsafe { GetWindowTextW(hwnd, &mut title) };
        if title.get(..count as usize).is_some_and(|text| text.iter().copied().eq("Jueony 자동 복구".encode_utf16())) {
            probe.dialog = Some(hwnd);
            return BOOL(0);
        }
    }
    BOOL(1)
}

fn class_is(hwnd: HWND, expected: &str) -> bool {
    let mut name = [0; 80];
    let count = unsafe { GetClassNameW(hwnd, &mut name) };
    name.get(..count as usize).is_some_and(|text| text.iter().copied().eq(expected.encode_utf16()))
}

fn wait_until<T>(duration: Duration, mut poll: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + duration;
    loop {
        if let Some(result) = poll() { return Some(result); }
        if Instant::now() >= deadline { return None; }
        thread::sleep(POLL_INTERVAL);
    }
}

struct TestChild(Child);

impl TestChild {
    fn start(root: &Path, format: DocumentFormat, role: &str, desktop: &str) -> Self {
        Self::start_for(TEST_NAME, root, format, role, desktop)
    }

    fn start_for(test: &str, root: &Path, format: DocumentFormat, role: &str, desktop: &str) -> Self {
        Self(Command::new(env::current_exe().unwrap())
            .args(["--exact", test, "--ignored", "--nocapture"])
            .env(ROOT_ENV, root)
            .env(FORMAT_ENV, extension(format))
            .env(ROLE_ENV, role)
            .env(DESKTOP_ENV, desktop)
            .spawn().unwrap())
    }

    fn wait_for_exit(&mut self, limit: Duration) -> Option<ExitStatus> {
        wait_until(limit, || self.0.try_wait().unwrap())
    }
}

impl Drop for TestChild {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            // This retained handle belongs to the phase executable just spawned above.
            let _ = self.0.kill();
            let _ = wait_until(Duration::from_secs(5), || self.0.try_wait().ok().flatten());
        }
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
const SAVED_HISTORY_ROOT: &str = "JUEONY_N018_SYNTHETIC_SAVED_ROOT";
#[cfg(feature = "native-isolated-desktop-tests")]
const SAVED_HISTORY_EXTERNAL: &str = "JUEONY_N018_SYNTHETIC_EXTERNAL_REPLACEMENT";
#[cfg(feature = "native-isolated-desktop-tests")]
const SAVED_HISTORY_PROBE: &str = "window::recovery_process_test::saved_history_restart_probe";

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn n018_saved_cell_history_starts_empty_after_cold_restart() {
    run_n018_history_processes(
        "window::recovery_process_test::n018_saved_cell_history_starts_empty_after_cold_restart",
        "JUEONY_N018_SYNTHETIC_CELL_HISTORY_ROOT", "JUEONY_N018_SYNTHETIC_CELL_HISTORY_ROLE",
        || exercise_n018_child("JUEONY_N018_SYNTHETIC_CELL_HISTORY_ROOT", "JUEONY_N018_SYNTHETIC_CELL_HISTORY_ROLE",
            exercise_n018_cell_history),
    );
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn n018_saved_footnote_history_starts_empty_after_cold_restart() {
    run_n018_history_processes(
        "window::recovery_process_test::n018_saved_footnote_history_starts_empty_after_cold_restart",
        "JUEONY_N018_SYNTHETIC_FOOTNOTE_HISTORY_ROOT", "JUEONY_N018_SYNTHETIC_FOOTNOTE_HISTORY_ROLE",
        || exercise_n018_child("JUEONY_N018_SYNTHETIC_FOOTNOTE_HISTORY_ROOT", "JUEONY_N018_SYNTHETIC_FOOTNOTE_HISTORY_ROLE",
            exercise_n018_footnote_history),
    );
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn run_n018_history_processes(
    exact: &'static str, root_env: &'static str, role_env: &'static str, child: fn(),
) {
    if env::var_os(root_env).is_some() {
        super::window_tabs_test::on_worker_desktop(exact, child);
        return;
    }
    let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    fs::write(root.join(FIXTURE_MARKER), root.file_name().unwrap().to_str().unwrap()).unwrap();
    for role in ["writer", "reader"] {
        let result = Command::new(env::current_exe().unwrap()).args(["--exact", exact, "--nocapture"])
            .env(root_env, &root).env(role_env, role).output().unwrap();
        let stdout = String::from_utf8_lossy(&result.stdout);
        assert!(result.status.success() && stdout.contains("1 passed"), "{role}: {stdout} {}",
            String::from_utf8_lossy(&result.stderr));
    }
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_n018_child(root_env: &str, role_env: &str, exercise: fn(&Path, bool)) {
    let directory = env::var_os(root_env).expect("synthetic history root");
    let root = isolated_child_profile(Path::new(&directory));
    let writer = match env::var(role_env).unwrap().as_str() {
        "writer" => true,
        "reader" => false,
        _ => panic!("unknown synthetic role"),
    };
    exercise(&root, writer);
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_n018_footnote_history(root: &Path, writer: bool) {
    use super::{MenuCommand, window_footnote_test::drive_edited_story_selection};
    use jueony_editor_native::{DocumentSourceLocation, note_editing::BodyNoteKind};
    use windows::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, SetFocus};

    let pid = root.join("footnote-history-writer-pid");
    if writer {
        fs::write(&pid, std::process::id().to_string()).unwrap();
    } else {
        assert_ne!(fs::read_to_string(&pid).unwrap().parse::<u32>().unwrap(), std::process::id());
    }
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let window = show_test_window();
    let state = &window.state;
    state.enable_document_tabs(window.hwnd).unwrap();
    let mut editor = open();
    for (format, fixture) in [
        (DocumentFormat::Hwp, include_bytes!("../tests/fixtures/win32-body-footnote.hwp").as_slice()),
        (DocumentFormat::Hwpx, include_bytes!("../tests/fixtures/win32-body-footnote.hwpx").as_slice()),
    ] {
        let path = root.join(format!("footnote-history.{}", extension(format)));
        if writer {
            fs::write(&path, fixture).unwrap();
        }
        let original = editor.open_document(fixture).unwrap();
        let owners = editor.body_notes(original, BODY).unwrap();
        let owner = owners.iter().copied().find(|owner| owner.kind == BodyNoteKind::Footnote).unwrap();
        let neighbor = owners.iter().copied().find(|address| *address != owner).unwrap();
        let marker = editor.body_note_return_position(original, owner).unwrap();
        let initial = editor.body_note_text(original, owner).unwrap().to_owned();
        let neighbor_text = editor.body_note_text(original, neighbor).unwrap().to_owned();
        let expected = if writer { initial.clone() } else { initial.replacen('각', "한", 1) };
        let baseline = fs::read(&path).unwrap();
        let verify_saved = |editor: &mut jueony_editor_native::Jueony, bytes: &[u8], text: &str| {
            let opened = editor.open_document(bytes).unwrap();
            assert_eq!(editor.paragraph(opened, BODY), Ok("가😀나다"));
            assert_eq!(editor.body_notes(opened, BODY).unwrap(), owners);
            assert_eq!(editor.body_note_return_position(opened, owner), Ok(marker));
            assert_eq!(editor.body_note_text(opened, owner), Ok(text));
            assert_eq!(editor.body_note_text(opened, neighbor), Ok(neighbor_text.as_str()));
        };
        verify_saved(&mut editor, &baseline, &expected);
        state.open_document_path(window.hwnd, path.clone());
        window.draw_initial_frame().unwrap();
        unsafe {
            let _ = SetActiveWindow(window.hwnd);
            let _ = SetFocus(Some(window.hwnd));
        }
        {
            let mut preview = state.preview.borrow_mut();
            preview.return_from_story(marker);
            state.sync_active_tsf(&mut preview);
        }
        let read = || {
            let preview = state.preview.borrow();
            let anchor = preview.text_snapshot().unwrap();
            assert_eq!(anchor.paragraph, DocumentSourceLocation::Body(BODY));
            assert_eq!(anchor.caret, marker.byte);
            let (version, current_owner, text) = preview.body_note_for_edit(BodyNoteKind::Footnote).unwrap().unwrap();
            assert_eq!(current_owner, owner);
            (version, text)
        };
        let (before, text) = read();
        assert_eq!(text, expected);
        for command in [MenuCommand::Undo, MenuCommand::Redo] {
            history_command(&window, command);
            assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
            assert_eq!(read(), (before, expected.clone()));
        }
        let previous = if writer { '각' } else { '한' };
        let replacement = if writer { "한" } else { "새" };
        let index = expected[..expected.find(previous).unwrap()].encode_utf16().count();
        let changed = expected.replacen(previous, replacement, 1);
        drive_edited_story_selection(&window, &changed, (index, index + 1), || {
            history_command(&window, MenuCommand::EditFootnote);
        });
        let (version, text) = read();
        assert_eq!((version.revision, text), (before.revision + 1, changed.clone()));
        for (command, text) in [(MenuCommand::Undo, &expected), (MenuCommand::Redo, &changed)] {
            history_command(&window, command);
            let latest = read();
            assert_eq!(&latest.1, text);
            history_command(&window, command);
            assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
            assert_eq!(read(), latest);
        }
        assert_eq!(fs::read(&path).unwrap(), baseline);
        if writer {
            history_command(&window, MenuCommand::Save);
            verify_saved(&mut editor, &fs::read(&path).unwrap(), &changed);
        } else {
            let copy = root.join(format!("new-footnote-history.{}", extension(format)));
            state.document_file_session().save(Some(copy.clone())).unwrap();
            verify_saved(&mut editor, &fs::read(copy).unwrap(), &changed);
            assert_eq!(fs::read(path).unwrap(), baseline);
        }
        assert!(!state.preview.borrow().has_unsaved_changes());
    }
    close_clean_window(&window);
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

#[cfg(feature = "native-isolated-desktop-tests")]
fn exercise_n018_cell_history(root: &Path, writer: bool) {
    use super::{MenuCommand, window_tabs_test::{click_owned_table_cell, shortcut}};
    use jueony_editor_native::{CellParagraph, CellTextRange, DocumentSourceLocation, ReplaceCellText, TextPosition};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT};

    let pid = root.join("cell-history-writer-pid");
    if writer {
        fs::write(&pid, std::process::id().to_string()).unwrap();
    } else {
        assert_ne!(fs::read_to_string(&pid).unwrap().parse::<u32>().unwrap(), std::process::id());
    }
    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let window = show_test_window();
    let state = &window.state;
    state.enable_document_tabs(window.hwnd).unwrap();
    let mut editor = open();
    let saved_contents = |editor: &mut jueony_editor_native::Jueony, bytes: &[u8]| {
        let document = editor.open_document(bytes).unwrap();
        let owner = Paragraph { section: 0, index: 1 };
        let table = editor.tables(document, owner).unwrap()[0];
        assert_eq!(editor.paragraph(document, BODY).unwrap(), "본문");
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        assert_eq!(editor.cell_paragraph(document, CellParagraph { column: 1, ..cell }).unwrap(), "이웃");
        (cell, editor.cell_paragraph(document, cell).unwrap().to_owned())
    };
    for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
        let path = root.join(format!("cell-history.{}", extension(format)));
        if writer {
            let empty = editor.create_document().unwrap();
            let body = editor.replace_text(ReplaceText {
                version: empty, range: TextRange { paragraph: BODY, bytes: 0..0 }, replacement: "본문",
            }).unwrap();
            let split = editor.split_paragraph(body, TextPosition { paragraph: BODY, byte: "본문".len() }).unwrap();
            let mut version = editor.insert_table(split.version, split.caret, 1, 2).unwrap();
            let table = editor.tables(version, split.caret.paragraph).unwrap()[0];
            for (column, text) in [(0, "가나"), (1, "이웃")] {
                version = editor.replace_cell_text(ReplaceCellText {
                    version,
                    range: CellTextRange { paragraph: CellParagraph { table, row: 0, column, paragraph: 0 }, bytes: 0..0 },
                    replacement: text,
                }).unwrap().version;
            }
            fs::write(&path, editor.encode_document(version, format).unwrap()).unwrap();
        }
        let baseline = fs::read(&path).unwrap();
        let (cell, expected) = saved_contents(&mut editor, &baseline);
        assert_eq!(expected, if writer { "가나" } else { "한나" });
        state.open_document_path(window.hwnd, path.clone());
        window.draw_initial_frame().unwrap();
        let read = || {
            click_owned_table_cell(&window, cell.table, cell.row, cell.column);
            let preview = state.preview.borrow();
            let snapshot = preview.tsf_text_snapshot().unwrap();
            assert_eq!(snapshot.paragraph, DocumentSourceLocation::Cell(cell));
            (snapshot.version, snapshot.text.to_owned())
        };
        let (before, text) = read();
        assert_eq!(text, expected);
        for command in [MenuCommand::Undo, MenuCommand::Redo] {
            history_command(&window, command);
            assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
            assert_eq!(read(), (before, expected.clone()));
        }
        for _ in 0..2 { shortcut(state, window.hwnd, VK_LEFT.0, false, false); }
        shortcut(state, window.hwnd, VK_RIGHT.0, false, true);
        {
            let preview = state.preview.borrow();
            let selected = preview.tsf_text_snapshot().unwrap();
            assert_eq!(selected.paragraph, DocumentSourceLocation::Cell(cell));
            assert_eq!((selected.anchor, selected.caret), (Some(0), 3));
            assert_eq!(&selected.text[..selected.caret], &expected[..3]);
        }
        let entered = if writer { '한' } else { '새' };
        let changed = format!("{entered}나");
        unsafe { SendMessageW(window.hwnd, WM_CHAR, Some(WPARAM(entered as usize)), Some(LPARAM(1))); }
        let (edited, text) = read();
        assert_eq!(edited.revision, before.revision + 1);
        assert_eq!(text, changed);
        history_command(&window, MenuCommand::Undo);
        let undone = read();
        assert_eq!(undone.1, expected);
        history_command(&window, MenuCommand::Undo);
        assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
        assert_eq!(read(), undone);
        history_command(&window, MenuCommand::Redo);
        let redone = read();
        assert_eq!(redone.1, changed);
        history_command(&window, MenuCommand::Redo);
        assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));
        assert_eq!(read(), redone);

        assert_eq!(fs::read(&path).unwrap(), baseline);
        if writer {
            history_command(&window, MenuCommand::Save);
            let saved = fs::read(&path).unwrap();
            assert_ne!(saved, baseline);
            assert_eq!(saved_contents(&mut editor, &saved), (cell, changed));
        } else {
            let copy = root.join(format!("new-cell-history.{}", extension(format)));
            state.document_file_session().save(Some(copy.clone())).unwrap();
            assert_eq!(saved_contents(&mut editor, &fs::read(copy).unwrap()), (cell, changed));
            assert_eq!(fs::read(path).unwrap(), baseline);
        }
        assert!(!state.preview.borrow().has_unsaved_changes());
    }
    close_clean_window(&window);
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn saved_history_restart_starts_empty_in_both_formats() {
    super::window_tabs_test::on_worker_desktop("saved_history_restart_starts_empty_in_both_formats", || {
        use super::MenuCommand;
        use windows::Win32::UI::WindowsAndMessaging::{IsWindow, WM_CLOSE};

        let scratch = tempfile::Builder::new().prefix(SCRATCH_PREFIX).tempdir().unwrap();
        let root = scratch.path().canonicalize().unwrap();
        fs::write(root.join(FIXTURE_MARKER), root.file_name().unwrap().to_str().unwrap()).unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspaces).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "새 업무".into() }).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "저장 업무".into() }).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(window.hwnd).unwrap();
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let mut targets = Vec::new();

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let source = source_path(&root, format);
            let original = write_fixture(&source, format);
            if format == DocumentFormat::Hwp {
                state.open_document_path(window.hwnd, source.clone());
            } else {
                assert!(state.create_document_tab(window.hwnd, Some(source.clone())));
            }
            let tab = state.active_document_tab().unwrap();
            let original_version = state.preview.borrow().text_snapshot().unwrap().version;
            insert_new_edit(&window);
            let copy = restored_path(&root, format);
            assert!(state.document_file_session().save(Some(copy.clone())).is_ok());
            assert_eq!(state.active_document_tab(), Some(tab));
            assert_eq!(state.preview.borrow().file_path(), Some(copy.as_path()));
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(state.preview.borrow().text_snapshot().unwrap().version.document, original_version.document);

            history_command(&window, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, ORIGINAL);
            history_command(&window, MenuCommand::Redo);
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, format!("{NEW_EDIT}{ORIGINAL}"));
            history_command(&window, MenuCommand::Save);
            assert!(!state.preview.borrow().has_unsaved_changes());
            targets.push((copy.clone(), fs::read(copy).unwrap()));
            assert_eq!(fs::read(source).unwrap(), original);
        }

        unsafe { SendMessageW(window.hwnd, WM_CLOSE, None, None); }
        assert!(!unsafe { IsWindow(Some(window.hwnd)).as_bool() });
        drop(window);
        let run_child = |external: bool| {
            let result = Command::new(env::current_exe().unwrap())
                .args(["--exact", SAVED_HISTORY_PROBE, "--nocapture"])
                .env(SAVED_HISTORY_ROOT, &root)
                .env(SAVED_HISTORY_EXTERNAL, if external { "1" } else { "0" })
                .output().unwrap();
            let stdout = String::from_utf8_lossy(&result.stdout);
            assert!(result.status.success() && stdout.contains("1 passed"),
                "{stdout} {}", String::from_utf8_lossy(&result.stderr));
        };
        run_child(false);
        let mut replacements = Vec::new();
        for (format, (path, saved)) in [DocumentFormat::Hwp, DocumentFormat::Hwpx].into_iter().zip(targets) {
            assert_eq!(fs::read(&path).unwrap(), saved);
            let parked = root.join(format!("before-restart.{}", extension(format)));
            fs::rename(&path, &parked).unwrap();
            let replacement = write_fixture(&path, format);
            assert_ne!(replacement, saved);
            replacements.push((path, replacement, parked, saved));
        }
        run_child(true);
        for (path, replacement, parked, saved) in replacements {
            assert_eq!(fs::read(path).unwrap(), replacement);
            assert_eq!(fs::read(parked).unwrap(), saved);
        }
    });
}

#[cfg(feature = "native-isolated-desktop-tests")]
#[test]
fn saved_history_restart_probe() {
    if env::var_os(SAVED_HISTORY_ROOT).is_none() { return; }
    super::window_tabs_test::on_worker_desktop(SAVED_HISTORY_PROBE, || {
        let root = isolated_child_profile(Path::new(&env::var_os(SAVED_HISTORY_ROOT).unwrap()));
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.clone()));
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let workspace_dir = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
        let mut workspaces = WorkspaceStore::open(&workspace_dir).unwrap();
        let saved_workspace = workspaces.state().active_workspace().unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
        state.enable_document_tabs(window.hwnd).unwrap();
        let _ = unsafe { ShowWindow(window.hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let first = restored_path(&root, DocumentFormat::Hwp);
        let second = restored_path(&root, DocumentFormat::Hwpx);
        if matches!(env::var(SAVED_HISTORY_EXTERNAL).as_deref(), Ok("1")) {
            for (format, path) in [(DocumentFormat::Hwp, first), (DocumentFormat::Hwpx, second)] {
                state.open_document_path(window.hwnd, path.clone());
                {
                    let preview = state.preview.borrow();
                    assert_eq!(preview.file_path(), Some(path.as_path()));
                    assert_eq!(preview.preferred_format(), format);
                    assert_eq!(preview.paragraph_snapshot().unwrap().text, ORIGINAL);
                    assert!(!preview.has_unsaved_changes());
                }
                assert_empty_history(&window);
            }
            close_clean_window(&window);
            crate::profile_directory::MACRO_TEST_PROFILE.set(None);
            return;
        }
        state.open_document_path(window.hwnd, first.clone());
        let first_tab = state.active_document_tab().unwrap();
        assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, format!("{NEW_EDIT}{ORIGINAL}"));
        assert_empty_history(&window);
        assert!(state.create_document_tab(window.hwnd, Some(second.clone())));
        let second_tab = state.active_document_tab().unwrap();
        assert_ne!(first_tab, second_tab);
        assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, format!("{NEW_EDIT}{ORIGINAL}"));
        assert_empty_history(&window);
        state.cycle_document_tab(window.hwnd, false);
        assert_eq!(state.active_document_tab(), Some(first_tab));
        assert_eq!(state.preview.borrow().file_path(), Some(first.as_path()));
        assert_empty_history(&window);
        state.cycle_document_tab(window.hwnd, true);
        assert_eq!(state.active_document_tab(), Some(second_tab));
        assert_eq!(state.preview.borrow().file_path(), Some(second.as_path()));
        assert_empty_history(&window);
        let foreign = workspaces.state().workspaces().iter()
            .find(|workspace| workspace.id() != saved_workspace).unwrap().id();
        workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace: foreign }).unwrap();
        for (format, path) in [(DocumentFormat::Hwp, first), (DocumentFormat::Hwpx, second)] {
            let saved = fs::read(&path).unwrap();
            state.open_document_path(window.hwnd, path.clone());
            let original_fingerprint = state.preview.borrow().view_source().unwrap().1;
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, format!("{NEW_EDIT}{ORIGINAL}"));
            assert_empty_history(&window);

            let parked = root.join(format!("parked.{}", extension(format)));
            fs::rename(&path, &parked).unwrap();
            let replaced = write_fixture(&path, format);
            assert!(replaced != saved);
            state.open_document_path(window.hwnd, path.clone());
            assert_ne!(state.preview.borrow().view_source().unwrap().1, original_fingerprint);
            assert_eq!(state.preview.borrow().paragraph_snapshot().unwrap().text, ORIGINAL);
            assert_empty_history(&window);
            assert_eq!(fs::read(&path).unwrap(), replaced);
            fs::remove_file(&path).unwrap();
            fs::rename(&parked, &path).unwrap();
            assert_eq!(fs::read(path).unwrap(), saved);
        }
        close_clean_window(&window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}
