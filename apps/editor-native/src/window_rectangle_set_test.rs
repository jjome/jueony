use super::*;

/// Six eligible direct rectangles on the first page: three at 18000 and three at 26000 HWPUNIT.
/// Synthesized from `direct-body-rectangle-triple.hwpx` by repeating its rectangles one row lower.
const SIX_RECTANGLES: &[u8] = include_bytes!("../tests/fixtures/direct-body-rectangle-six.hwpx");

fn set_highlights(window: &Window) -> Vec<jueony_editor_native::BodyObjectAddress> {
    window.state.preview.borrow().rectangle_set_highlights()
}

#[test]
fn n015_rectangle_set_ctrl_click_tracks_order_without_edit_focus() {
    on_worker_desktop("n015_rectangle_set_ctrl_click_tracks_order_without_edit_focus", || {
        use jueony_editor_native::{DocumentFormat, open};

        let scratch = tempfile::tempdir().unwrap();
        let mut editor = open();
        let seed = editor.open_document(SIX_RECTANGLES).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, name) in [(DocumentFormat::Hwp, "six.hwp"), (DocumentFormat::Hwpx, "six.hwpx")] {
            let path = scratch.path().join(name);
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let set = state.preview.borrow().page().unwrap().basic_rectangle_set.clone();
            assert_eq!(set.len(), 6, "{format:?}");
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert!(page.basic_rectangle.is_none() && page.basic_rectangle_pair.is_none()
                    && page.basic_rectangle_triple.is_none(), "{format:?}");
            }
            picture_boundary_click(&window, set[5].bounds, false);
            assert_eq!(set_highlights(&window), [set[5].owner], "{format:?}");
            for index in [0, 3, 1] {
                picture_boundary_click(&window, set[index].bounds, true);
            }
            assert_eq!(set_highlights(&window), [set[5].owner, set[0].owner, set[3].owner, set[1].owner], "{format:?}");
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [None; 3]);
            assert_eq!(state.preview.borrow().rectangle_pair_highlights(), [None; 2]);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            assert!(state.preview.borrow().has_rectangle_focus(), "{format:?}");
            // Ctrl+click on a selected rectangle removes only that rectangle.
            picture_boundary_click(&window, set[0].bounds, true);
            assert_eq!(set_highlights(&window), [set[5].owner, set[3].owner, set[1].owner], "{format:?}");
            // A plain click starts a new one-rectangle selection.
            picture_boundary_click(&window, set[2].bounds, false);
            assert_eq!(set_highlights(&window), [set[2].owner], "{format:?}");
            assert!(state.create_document_tab(hwnd, None));
            state.change_tab_during_test_prompt(hwnd);
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            state.close_active_tab(hwnd);
            assert!(!state.preview.borrow().has_unsaved_changes(), "{format:?}");
            assert_eq!(std::fs::read(path).unwrap(), bytes);
        }
    });
}

#[test]
fn n015_rectangle_set_reopens_click_order_in_both_formats() {
    on_worker_desktop("n015_rectangle_set_reopens_click_order_in_both_formats", || {
        use jueony_editor_native::{DocumentFormat, open};
        use jueony_editor_native::workspaces::WorkspaceCommand;

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "사각형 여섯 개" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(SIX_RECTANGLES).unwrap();
        let triple = editor.open_document(include_bytes!("../tests/fixtures/direct-body-rectangle-triple.hwpx")).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("six.{extension}"));
            let neighbor = scratch.path().join(format!("neighbor.{extension}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            let replacement = editor.encode_document(triple, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            std::fs::write(&neighbor, &bytes).unwrap();
            state.open_document_path(hwnd, path.clone());
            let set = state.preview.borrow().page().unwrap().basic_rectangle_set.clone();
            assert_eq!(set.len(), 6, "{format:?}");
            let order = [4, 0, 5, 2].map(|index: usize| set[index].owner);
            picture_boundary_click(&window, set[4].bounds, false);
            for index in [0, 5, 2] {
                picture_boundary_click(&window, set[index].bounds, true);
            }
            assert_eq!(set_highlights(&window), order, "{format:?}");

            // Reopening the clean file restores the exact click order and the active rectangle.
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), order, "{format:?}");
            assert_eq!(state.preview.borrow().rectangle_triple_highlights(), [None; 3]);
            assert!(state.visible_selected_rectangle(hwnd, &state.preview.borrow()).is_none());
            assert!(!state.preview.borrow().has_unsaved_changes(), "{format:?}");

            // Removing one rectangle replaces the saved order.
            picture_boundary_click(&window, set[0].bounds, true);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), [set[4].owner, set[5].owner, set[2].owner], "{format:?}");

            // The same bytes at another path belong to another view record.
            state.open_document_path(hwnd, neighbor.clone());
            assert_eq!(state.preview.borrow().page().unwrap().basic_rectangle_set.len(), 6, "{format:?}");
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), [set[4].owner, set[5].owner, set[2].owner], "{format:?}");

            // A body click clears the record, so the next open restores nothing.
            let body = state.preview.borrow().page().unwrap().text[0].bounds;
            picture_boundary_click(&window, body, false);
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            state.open_document_path(hwnd, path.clone());
            assert!(set_highlights(&window).is_empty(), "{format:?}");

            // Other saved bytes at the same path never receive the earlier order.
            picture_boundary_click(&window, set[1].bounds, false);
            picture_boundary_click(&window, set[3].bounds, true);
            state.open_document_path(hwnd, neighbor.clone());
            std::fs::write(&path, &replacement).unwrap();
            state.open_document_path(hwnd, path.clone());
            {
                let preview = state.preview.borrow();
                let page = preview.page().unwrap();
                assert!(page.basic_rectangle_set.is_empty() && page.basic_rectangle_triple.is_some(), "{format:?}");
                assert!(!preview.has_rectangle_focus(), "{format:?}");
            }
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            assert_eq!(std::fs::read(&path).unwrap(), replacement);
            assert_eq!(std::fs::read(&neighbor).unwrap(), bytes);
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}

fn rectangle_set_records(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(".rectangle-set.json")) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn n015_stale_rectangle_set_does_not_override_a_later_body_caret() {
    on_worker_desktop("n015_stale_rectangle_set_does_not_override_a_later_body_caret", || {
        use jueony_editor_native::{DocumentFormat, open};
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use std::os::windows::fs::OpenOptionsExt;

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "해제 실패" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(SIX_RECTANGLES).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("stale.{extension}"));
            let other = scratch.path().join(format!("other.{extension}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            std::fs::write(&other, &bytes).unwrap();
            let before = rectangle_set_records(scratch.path());
            state.open_document_path(hwnd, path.clone());
            let set = state.preview.borrow().page().unwrap().basic_rectangle_set.clone();
            picture_boundary_click(&window, set[3].bounds, false);
            picture_boundary_click(&window, set[1].bounds, true);
            state.open_document_path(hwnd, path.clone());
            assert_eq!(set_highlights(&window), [set[3].owner, set[1].owner], "{format:?}");
            let added: Vec<_> = rectangle_set_records(scratch.path()).into_iter()
                .filter(|record| !before.contains(record)).collect();
            let [record] = added.as_slice() else { panic!("{format:?}: one new record, got {added:?}") };
            let selected = std::fs::read(record).unwrap();

            // Click after the last character of the body run so the caret leaves byte 0.
            let run = state.preview.borrow().page().unwrap().text[0].bounds;
            let tail = jueony_editor_native::PageRect { x: run.x + run.width * 0.8, width: run.width * 0.2, ..run };
            picture_boundary_click(&window, tail, false);
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            // A reader that denies replacement makes the clearing write fail during the transition.
            let lock = std::fs::OpenOptions::new().read(true).share_mode(1).open(record).unwrap();
            state.open_document_path(hwnd, other.clone());
            drop(lock);
            assert_eq!(std::fs::read(record).unwrap(), selected, "{format:?}");

            state.open_document_path(hwnd, path.clone());
            assert!(set_highlights(&window).is_empty(), "{format:?}: stale order replaced the saved caret");
            assert!(!state.preview.borrow().has_rectangle_focus(), "{format:?}");
            // The next transition clears the stale record.
            state.open_document_path(hwnd, other.clone());
            state.open_document_path(hwnd, path.clone());
            assert!(set_highlights(&window).is_empty(), "{format:?}");
            assert_ne!(std::fs::read(record).unwrap(), selected, "{format:?}");
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}
