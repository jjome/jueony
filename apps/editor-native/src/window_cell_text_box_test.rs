use super::*;
use crate::window::window_footnote_test::exercise_story_modal_selection;

/// `object-stories.hwpx` with its text box moved into the first paragraph of its table's only cell.
const CELL_TEXT_BOX: &[u8] = include_bytes!("../tests/fixtures/cell-text-box.hwpx");

#[test]
fn n014_cell_text_box_view_reopens_confirmed_selection_in_both_formats() {
    on_worker_desktop("n014_cell_text_box_view_reopens_confirmed_selection_in_both_formats", || {
        use jueony_editor_native::workspaces::WorkspaceCommand;
        use jueony_editor_native::{DocumentFormat, open};

        let scratch = tempfile::tempdir().unwrap();
        crate::profile_directory::MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        WorkspaceStore::open(&profile.with_area(ProfileArea::Workspaces).ensure().unwrap()).unwrap()
            .apply(WorkspaceCommand::CreateWorkspace { name: "표 셀 글상자" }).unwrap();
        let mut editor = open();
        let seed = editor.open_document(CELL_TEXT_BOX).unwrap();
        let window = Window::create().unwrap();
        let state = &window.state;
        let hwnd = window.hwnd;
        state.enable_document_tabs(hwnd).unwrap();
        state.load_view_profile(profile);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        window.draw_initial_frame().unwrap();
        // UTF-16 units in the dialog: from after the emoji back to the start of "가😀다".
        let units = (3, 0);
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let path = scratch.path().join(format!("cell.{extension}"));
            let bytes = editor.encode_document(seed, format).unwrap();
            std::fs::write(&path, &bytes).unwrap();
            let select = || {
                let item = {
                    let preview = state.preview.borrow();
                    let page = preview.page().unwrap();
                    assert!(page.text_boxes.is_empty(), "{format:?}");
                    let [item] = page.cell_text_boxes.as_slice() else { panic!("{format:?}: one cell text box") };
                    *item
                };
                picture_boundary_click(&window, item.bounds, false);
                assert_eq!(state.preview.borrow().selected_cell_text_box_view(), Some((item.owner, "가😀다".to_owned())));
                assert!(state.preview.borrow().has_rectangle_focus(), "{format:?}: body input stays guarded");
                assert!(edit_menu_enabled(hwnd, MenuCommand::ViewTextBoxParagraphs), "{format:?}");
            };
            let view = |input, accept| {
                select();
                exercise_story_modal_selection(&window, MenuCommand::ViewTextBoxParagraphs, input, accept)
            };
            state.open_document_path(hwnd, path.clone());
            assert_eq!(view(Some(units), false), units, "{format:?}");
            assert_eq!(view(None, false), (0, 0), "{format:?}: a cancelled view keeps no selection");
            assert_eq!(view(Some(units), true), units, "{format:?}");

            state.open_document_path(hwnd, path.clone());
            assert!(state.preview.borrow().selected_cell_text_box_view().is_none(), "{format:?}: no object reselected on open");
            assert_eq!(view(None, false), units, "{format:?}: reopened selection");
            assert!(!state.preview.borrow().has_unsaved_changes());
            assert_eq!(std::fs::read(&path).unwrap(), bytes, "{format:?}");
        }
        drop(window);
        crate::profile_directory::MACRO_TEST_PROFILE.set(None);
    });
}
