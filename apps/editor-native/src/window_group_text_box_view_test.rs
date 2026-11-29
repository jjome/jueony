use super::*;
use jueony_editor_native::{view_preferences::text_box_view::GroupTextBoxView, workspaces::WorkspaceCommand};

const ROOT: &str = "JUEONY_N014_GROUP_TEXT_BOX_RESTART_ROOT";
const REPLACED: &str = "JUEONY_N014_GROUP_TEXT_BOX_REPLACED";
const PREFIX: &str = "n014-group-text-box-";
const TEST: &str = "window::window_tabs_test::group_text_box_view_test::n014_group_child_range_and_caret_restore_after_cold_restart_in_both_formats";
const TEXT: &str = "그룹🙂 표시";

#[test]
#[ignore = "run with the preserved B145 group fixtures"]
fn n014_group_child_range_and_caret_restore_after_cold_restart_in_both_formats() {
    on_ignored_worker_desktop(TEST, || {
        if let Some(root) = std::env::var_os(ROOT) {
            let root = PathBuf::from(root).canonicalize().unwrap();
            assert_eq!(root.parent(), Some(std::env::temp_dir().canonicalize().unwrap().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(PREFIX));
            exercise_group_text_box_view(&root, true, std::env::var_os(REPLACED).is_some());
            return;
        }
        let fixtures = PathBuf::from(std::env::var_os("JUEONY_N014_FIXTURE_DIR").unwrap());
        let scratch = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
        let mut originals = Vec::new();
        for ext in ["hwp", "hwpx"] {
            for child in [0, 1] {
                let file = format!("n014-group-child-{child}.{ext}");
                let fixture = fixtures.join(&file);
                let copy = scratch.path().join(file);
                let bytes = std::fs::read(&fixture).unwrap();
                std::fs::write(&copy, &bytes).unwrap();
                originals.push((fixture, copy, bytes));
            }
        }
        exercise_group_text_box_view(scratch.path(), false, false);
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--ignored", "--test-threads=1", "--nocapture"])
            .env(ROOT, scratch.path()).env_remove(REPLACED).output().unwrap();
        let stdout = String::from_utf8_lossy(&child.stdout);
        assert!(child.status.success() && stdout.contains("1 passed"), "{stdout} {}", String::from_utf8_lossy(&child.stderr));
        print!("{stdout}");
        for (_, copy, bytes) in &originals {
            let displaced = copy.with_extension(format!("{}.original", copy.extension().unwrap().to_str().unwrap()));
            std::fs::rename(copy, &displaced).unwrap();
            std::fs::write(copy, bytes).unwrap();
            assert_eq!(std::fs::read(displaced).unwrap(), *bytes);
        }
        let replacement = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TEST, "--ignored", "--test-threads=1", "--nocapture"])
            .env(ROOT, scratch.path()).env(REPLACED, "1").output().unwrap();
        let stdout = String::from_utf8_lossy(&replacement.stdout);
        assert!(replacement.status.success() && stdout.contains("1 passed")
            && stdout.matches("same-byte replacement refused").count() == 4,
            "{stdout} {}", String::from_utf8_lossy(&replacement.stderr));
        print!("{stdout}");
        for (fixture, copy, bytes) in originals {
            assert_eq!(std::fs::read(fixture).unwrap(), bytes);
            assert_eq!(std::fs::read(copy).unwrap(), bytes);
        }
    });
}

fn exercise_group_text_box_view(root: &std::path::Path, restarted: bool, replaced: bool) {
    use crate::window::window_footnote_test::exercise_story_modal_selection;

    crate::profile_directory::MACRO_TEST_PROFILE.set(Some(root.to_owned()));
    let profile = ProfileDirectory::from_local_app_data(root, ProfileArea::ViewPreferences).unwrap();
    let mut workspaces = WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap();
    if !restarted {
        workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "그룹 글상자 문단" }).unwrap();
    }
    let workspace = workspaces.state().active_workspace().unwrap();
    let views = profile.ensure().unwrap();
    let window = Window::create().unwrap();
    let (hwnd, state) = (window.hwnd, &window.state);
    state.enable_document_tabs(hwnd).unwrap();
    state.load_view_profile(profile);
    unsafe { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); }
    window.draw_initial_frame().unwrap();
    for ext in ["hwp", "hwpx"] {
        for (child, range, utf8) in [(0, (4, 1), (10, 3)), (1, (4, 4), (10, 10))] {
            let case = format!("{ext} child {child}, restarted={restarted}");
            let path = root.join(format!("n014-group-child-{child}.{ext}"));
            let bytes = std::fs::read(&path).unwrap();
            state.open_document_path(hwnd, path.clone());
            unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
            window.draw_initial_frame().unwrap();
            let (hit, baseline, source) = {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                let run = page.text.iter().find(|run| run.text == TEXT).expect("visible complete child paragraph");
                let b = run.bounds;
                let (hit, text) = preview.direct_group_text_view(b.x + b.width / 2.0, b.y + b.height / 2.0).expect("supported read-only group child");
                assert_eq!((hit.child, hit.utf16.clone(), hit.bounds, text.as_str()), (child, 0..7, b, TEXT));
                let snapshot = (preview.document_version(), page.clone(), preview.body_insertion().ok());
                (hit, snapshot, preview.verified_view_source().unwrap())
            };
            let store = ViewPreferencesStore::open_document(&views, workspace, &source.path).unwrap();
            let fingerprint = store.cell_fingerprint_for_content(source.content).unwrap();
            let select = || {
                unsafe { let _ = SetActiveWindow(hwnd); let _ = SetFocus(Some(hwnd)); }
                assert_eq!(unsafe { GetFocus() }, hwnd, "{case}: focus before group click");
                window.draw_initial_frame().unwrap();
                let (relative, _, _) = super::window_table_caption_test::point_for_bounds(&window, hit.bounds);
                // point_for_bounds is document-client relative. With an active workspace
                // the main window may also contain a left navigation pane.
                let left = state.document_client_left(hwnd);
                let point = LPARAM(relative.0 + left as isize);
                let frame_hit = state.with_pointer(hwnd, point, |preview, x, y| {
                    Some((x, y, state.group_hit_in_painted_frame(hwnd, preview, x, y)))
                }).unwrap_or_else(|| panic!("{case}: pointer outside document client, left={left}, bounds={:?}", hit.bounds));
                assert!(matches!(frame_hit.2.as_ref().map(|selected| &selected.hit),
                    Some(GroupTextHit::Direct(current)) if current == &hit),
                    "{case}: no exact frame hit at ({}, {}), page {:?}, left={left}, bounds={:?}",
                    frame_hit.0, frame_hit.1, state.group_paint_frame.get().map(|frame| frame.page), hit.bounds);
                unsafe {
                    SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(MK_LBUTTON)), Some(point));
                    SendMessageW(hwnd, WM_LBUTTONUP, None, Some(point));
                }
                assert!(state.group_text_highlight.borrow().is_some(), "{case}: group click did not publish its highlight");
                window.draw_initial_frame().unwrap();
                assert!(matches!(state.group_text_highlight.borrow().as_ref().map(|selected| &selected.hit),
                    Some(GroupTextHit::Direct(current)) if current == &hit), "{case}: redraw rejected selected group owner");
                assert!(state.story_writes_suspended.get(), "{case}: group input guard");
                assert!(edit_menu_enabled(hwnd, MenuCommand::ViewTextBoxParagraphs), "{case}: read-only menu");
            };
            let read = |input, accept| {
                select();
                let observed = exercise_story_modal_selection(&window, MenuCommand::ViewTextBoxParagraphs, input, accept);
                assert_eq!(unsafe { GetFocus() }, hwnd);
                assert!(state.group_text_highlight.borrow().is_none());
                assert!(!state.story_writes_suspended.get());
                observed
            };
            if !restarted {
                assert!(store.load_group_text_box_view().unwrap().value().is_none());
                assert_eq!(read(Some(range), false), range);
                assert!(store.load_group_text_box_view().unwrap().value().is_none());
                assert_eq!(read(Some(range), true), range);
            }
            let saved = store.load_group_text_box_view().unwrap().value().expect("checked group selection");
            let expected = (!replaced).then_some(utf8);
            assert_eq!(saved.restore(fingerprint, source.generation, 0, &hit, TEXT), expected);
            if replaced {
                assert_eq!(GroupTextBoxView::capture(fingerprint, source.generation, 0, &hit, TEXT, utf8)
                    .unwrap().restore(fingerprint, source.generation, 0, &hit, TEXT), Some(utf8));
            }
            assert!(GroupTextBoxView::capture(fingerprint, source.generation, 0, &hit, TEXT, (7, 0)).is_none());
            assert_eq!(saved.restore(fingerprint, source.generation, 0, &jueony_editor_native::DirectGroupTextHit {
                child: 1 - child, ..hit.clone()
            }, TEXT), None);
            let mut moved = hit.clone();
            moved.bounds.x += 1.0;
            assert_eq!(saved.restore(fingerprint, source.generation, 0, &moved, TEXT), None);
            assert_eq!(saved.restore(fingerprint, source.generation, 1, &hit, TEXT), None);
            assert_eq!(read(None, false), if replaced { (0, 0) } else { range });
            assert_eq!(store.load_group_text_box_view().unwrap().value(), Some(saved));
            let mut preview = state.preview.borrow_mut();
            assert_eq!((preview.document_version(), preview.page().unwrap().clone(), preview.body_insertion().ok()), baseline);
            assert!(!preview.has_unsaved_changes());
            assert_eq!(preview.test_read_loop_undo(), Err(DocumentError::HistoryUnavailable));
            drop(preview);
            assert_eq!(std::fs::read(path).unwrap(), bytes);
            let result = if replaced { "same-byte replacement refused" } else if restarted { "restored" } else { "saved" };
            println!("{ext} child {child}: {result} {range:?}");
        }
    }
    unsafe { SendMessageW(hwnd, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(hwnd)).as_bool() });
    crate::profile_directory::MACRO_TEST_PROFILE.set(None);
}
