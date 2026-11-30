//! G091: forced-exit recovery of the edit selection in the last paragraph of a two-paragraph
//! direct Rectangle text box. A writer process edits the box, publishes the draft and is
//! killed; a separate probe process restores it from the recovery prompt.
use super::*;

const STORY_ROOT: &str = "JUEONY_G091_STORY_ROOT";
const STORY_FORMAT: &str = "JUEONY_G091_STORY_FORMAT";
const STORY_WRITER: &str = "window::window_tabs_test::window_table_caption_test::story_draft_restart_test::two_paragraph_story_crash_writer";
const STORY_PROBE: &str = "window::window_tabs_test::window_table_caption_test::story_draft_restart_test::two_paragraph_story_restart_probe";
const FIRST: &str = "가😀다";

fn story_fixture(format: DocumentFormat) -> Vec<u8> {
    let seed = add_second_text_box_paragraph(text_box_fixtures()[1].2, "나😀끝");
    let mut editor = jueony_editor_native::open();
    let version = editor.open_document(&seed).unwrap();
    editor.encode_document(version, format).unwrap()
}

fn source_digest(bytes: &[u8]) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).to_vec()
}

fn story_range(ext: &str) -> (usize, usize) {
    if ext == "hwp" { (3, 0) } else { (0, 3) }
}

#[test]
fn g091_two_paragraph_text_box_selection_survives_forced_restart() {
    let root = tempfile::tempdir().unwrap();
    for (_, ext, _) in text_box_fixtures() {
        let writer = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", STORY_WRITER, "--nocapture"])
            .env(STORY_ROOT, root.path()).env(STORY_FORMAT, ext)
            .env(DESKTOP_TEST_CHILD, "1")
            .spawn().unwrap();
        interrupt_after_view_publication(writer, &root.path().join(ext).join("ready"), "two-paragraph Rectangle draft");
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", STORY_PROBE, "--nocapture"])
        .env(STORY_ROOT, root.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success() && stdout.contains("1 passed"), "{stdout} {stderr}");
    eprint!("{stderr}");
}

#[test]
fn two_paragraph_story_crash_writer() {
    if std::env::var_os(STORY_ROOT).is_none() { return; }
    on_caption_desktop(STORY_WRITER, || {
        use jueony_editor_native::DraftRecovery;
        use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
        let root = PathBuf::from(std::env::var_os(STORY_ROOT).unwrap());
        let requested = std::env::var(STORY_FORMAT).unwrap();
        let (format, ext, _) = text_box_fixtures().into_iter().find(|(_, ext, _)| *ext == requested).unwrap();
        let bytes = story_fixture(format);
        let profile_root = root.join(ext);
        std::fs::create_dir(&profile_root).unwrap();
        let profile = ProfileDirectory::from_local_app_data(&profile_root, ProfileArea::Recovery).unwrap();
        let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "두 문단 글상자 복구" }).unwrap();
        let location = profile.clone().scope_recovery().unwrap();
        let window = Window::create().unwrap();
        let hwnd = window.hwnd;
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        let source = profile_root.join(format!("source.{ext}"));
        std::fs::write(&source, &bytes).unwrap();
        window.state.open_document_path(hwnd, source.clone());
        let item = {
            let preview = window.state.preview.borrow();
            let [item] = preview.page().unwrap().text_boxes.as_slice() else { panic!("{ext}: one direct text box") };
            assert!(item.restorable_second_paragraph && !item.restorable_selection, "{ext}: {item:?}");
            *item
        };
        let owner = select_text_box_item(&window, item);
        let range = story_range(ext);
        let edited = crate::window::window_footnote_test::drive_edited_story_selection(&window, DRAFT_BOX_TEXT, range, || {
            assert!(window.state.route_object_properties_key(hwnd, &properties_key(hwnd, 1)));
        });
        assert_eq!(edited, range, "{ext}");
        let dirty = {
            let preview = window.state.preview.borrow();
            let selection = preview.selected_text_box_for_edit().unwrap();
            assert_eq!((selection.owner(), selection.paragraph_index(), selection.original.as_str()), (owner, 1, DRAFT_BOX_TEXT));
            let dirty = preview.dirty_version().unwrap();
            let snapshot = preview.recovery_snapshot(dirty).unwrap();
            let recorded = snapshot.text_box_selection().expect("the story draft carries the edit selection");
            assert_eq!(recorded.owner(), owner);
            assert!(recorded.restore_story(owner, &[FIRST, DRAFT_BOX_TEXT]).is_some(), "{ext}");
            assert!(recorded.restore(owner, DRAFT_BOX_TEXT).is_none(), "{ext}: not a one-paragraph digest");
            dirty
        };
        let store = DraftRecovery::open(&location.ensure().unwrap()).unwrap();
        window.state.start_recovery_timer(hwnd, location.clone());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        loop {
            unsafe { SendMessageW(hwnd, WM_TIMER, Some(WPARAM(RECOVERY_TIMER)), None) };
            if let Some(id) = store.drafts().unwrap().into_iter().next() {
                let stored = store.read(&id).unwrap().unwrap();
                if stored.text_box_selection().is_some_and(|selection| selection.owner() == owner) {
                    assert!(stored.has_verified_integrity_envelope());
                    break;
                }
            }
            assert!(std::time::Instant::now() < deadline, "{ext}: the dirty story was not published");
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(window.state.preview.borrow().dirty_version(), Some(dirty));
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        std::fs::write(profile_root.join("source.sha256"), source_digest(&bytes)).unwrap();
        std::fs::write(profile_root.join("ready"), std::process::id().to_le_bytes()).unwrap();
        loop { std::thread::park(); }
    });
}

#[test]
fn two_paragraph_story_restart_probe() {
    if std::env::var_os(STORY_ROOT).is_none() { return; }
    on_caption_desktop(STORY_PROBE, || {
        use jueony_editor_native::{BodyObjectStory, DraftRecovery};
        unsafe extern "system" fn accept(owner: HWND, _: u32, timer: usize, _: u32) {
            if let Some((dialog, button)) = crate::window::recovery_process_test::find_recovery_yes(owner, std::process::id()) {
                unsafe {
                    let _ = KillTimer(Some(owner), timer);
                    SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDYES.0 as usize)), Some(LPARAM(button.0 as isize)));
                }
            }
        }
        let root = PathBuf::from(std::env::var_os(STORY_ROOT).unwrap());
        for (format, ext, _) in text_box_fixtures() {
            let profile_root = root.join(ext);
            let profile = ProfileDirectory::from_local_app_data(&profile_root, ProfileArea::Recovery).unwrap();
            let location = profile.clone().scope_recovery().unwrap();
            let store = DraftRecovery::open(&location.ensure().unwrap()).unwrap();
            let [id] = store.drafts().unwrap().try_into().unwrap();
            let snapshot = store.read(&id).unwrap().unwrap();
            assert!(snapshot.has_verified_integrity_envelope(), "{ext}");
            let owner = snapshot.text_box_selection().unwrap().owner();

            let window = Window::create().unwrap();
            let hwnd = window.hwnd;
            let state = &window.state;
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            assert_ne!(unsafe { SetTimer(Some(hwnd), 0x392, 25, Some(accept)) }, 0);
            state.restore_on_startup_with(hwnd, Ok(location));
            let _ = unsafe { KillTimer(Some(hwnd), 0x392) };
            {
                let preview = state.preview.borrow();
                assert!(preview.has_unsaved_changes() && preview.file_path().is_none(), "{ext}");
                assert_eq!(preview.preferred_format(), format);
                let selection = preview.selected_text_box_for_edit().unwrap();
                assert_eq!((selection.owner(), selection.paragraph_index(), selection.original.as_str()),
                    (owner, 1, DRAFT_BOX_TEXT), "{ext}");
            }
            // The edit dialog opens with the range left by the killed process.
            unsafe { let _ = SetFocus(Some(hwnd)); }
            assert_eq!(textbox_p_range(&window, None, false), story_range(ext), "{ext}");
            // A new process starts without the earlier edit history.
            command(hwnd, MenuCommand::Undo);
            assert_eq!(state.preview.borrow().notice(), Some("이동할 편집 이력이 없습니다."));

            // A verified draft whose first paragraph differs restores the document without the selection.
            let changed = {
                let mut editor = jueony_editor_native::open();
                let version = snapshot.restore(&mut editor).unwrap();
                let version = editor.replace_body_object_text(jueony_editor_native::ReplaceBodyObjectText {
                    version, owner, story: BodyObjectStory::TextBox, paragraph: 0, bytes: 0..FIRST.len(), replacement: "다른",
                }).unwrap();
                jueony_editor_native::DraftSnapshot::capture(&editor, version, format).unwrap()
                    .with_text_box_selection(snapshot.text_box_selection())
            };
            let other_drafts = tempfile::tempdir().unwrap();
            let other_store = DraftRecovery::open(other_drafts.path()).unwrap();
            let changed_id = other_store.publish(None, &changed).unwrap();
            let changed = other_store.read(&changed_id).unwrap().unwrap();
            assert!(changed.has_verified_integrity_envelope() && changed.text_box_selection().is_some(), "{ext}");
            state.preview.borrow_mut().restore_untitled(&changed).unwrap();
            assert!(state.preview.borrow().selected_text_box_for_edit().is_err(), "{ext}: stale story selection");
            assert_eq!(store.drafts().unwrap(), [id], "{ext}");
            let source = std::fs::read(profile_root.join(format!("source.{ext}"))).unwrap();
            assert_eq!(source_digest(&source), std::fs::read(profile_root.join("source.sha256")).unwrap(), "{ext}");
            eprintln!("{ext}: two-paragraph Rectangle selection restored after a forced exit; changed story rejected");
            drop(window);
            clear_quit();
        }
    });
}
