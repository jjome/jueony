use super::*;
use crate::agent_review::SubdivisionCall;

#[path = "../tests/support/cell_subdivision_fixture.rs"]
mod fixture;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_subdivision_wire_test.rs"]
mod wire;

#[test]
fn native_agent_a051_subdivision_approval() {
    window_tabs_test::on_worker_desktop("native_agent_a051_subdivision_approval", || {
        let window = Window::create().unwrap();
        let owner = window.hwnd;
        let state = &window.state;
        state.enable_document_tabs(owner).unwrap();
        unsafe { let _ = ShowWindow(owner, SW_SHOW); }
        let scratch = tempfile::tempdir().unwrap();
        let bytes = fixture::fixture(3500, false);
        let mut reader = jueony_editor_native::open();
        let source = reader.open_document(&bytes).unwrap();
        let hwp = scratch.path().join("protected.hwp");
        std::fs::write(&hwp, reader.encode_document(source, DocumentFormat::Hwp).unwrap()).unwrap();
        assert!(state.create_document_tab(owner, Some(hwp)));
        window_tabs_test::click_table_cell(&window, 0, 0, false);
        assert!(state.preview.borrow().capture_agent_subdivision(2, 2).is_err());
        let (merged, version, cell) = crate::agent_review::split_primary_fixture();
        let path = scratch.path().join("merged.hwpx");
        let merged_bytes = merged.encode_document(version, DocumentFormat::Hwpx).unwrap();
        std::fs::write(&path, &merged_bytes).unwrap();
        assert!(state.create_document_tab(owner, Some(path.clone())));
        window_tabs_test::click_table_cell(&window, cell.row, cell.column, true);
        assert!(state.preview.borrow().capture_agent_subdivision(2, 2).is_err());
        assert!(std::fs::read(path).unwrap() == merged_bytes);
        for (case, rows, columns) in [("cancel", 2, 2), ("stale", 2, 2), ("one", 1, 2), ("two", 2, 1), ("both", 2, 2)] {
            let path = scratch.path().join(format!("{case}.hwpx"));
            std::fs::write(&path, &bytes).unwrap();
            assert!(state.create_document_tab(owner, Some(path.clone())));
            window_tabs_test::click_table_cell(&window, 0, 0, false);
            let captured = state.preview.borrow().body_cell_subdivision_target().unwrap();
            let capture = || state.preview.borrow().capture_agent_subdivision(rows, columns).unwrap();
            let duplicate = [SubdivisionCall { slot: 0 }, SubdivisionCall { slot: 0 }];
            assert!(state.model_session.prepare_subdivision(&state.preview.borrow(), capture(), Some(&duplicate)).is_err());
            let single = [SubdivisionCall { slot: 0 }];
            let calls = if case == "one" { None } else { Some(single.as_slice()) };
            REVIEW_ACTION.set(Some((case != "cancel", Instant::now() + Duration::from_secs(5))));
            assert_ne!(unsafe { SetTimer(Some(owner), 127, 25, Some(drive_bookmark_dialog)) }, 0);
            state.review_agent_subdivision(owner, capture(), calls);
            unsafe { let _ = KillTimer(Some(owner), 127); }
            assert!(REVIEW_ACTION.take().is_none());
            let [_, before, after] = OBSERVED.take().unwrap();
            assert!(before.contains("1행 1열"));
            assert!(after.contains(&format!("{rows}행 × {columns}열")));
            assert!(state.preview.borrow().is_current_version(captured.0));
            let mut message = MSG::default();
            let queued = unsafe { PeekMessageW(&mut message, Some(owner), AGENT_APPLY_MESSAGE, AGENT_APPLY_MESSAGE, PM_REMOVE) }.as_bool();
            assert_eq!(queued, case != "cancel");
            if case == "stale" { window_tabs_test::click_table_cell(&window, 0, 1, false); }
            if queued { unsafe { DispatchMessageW(&message); } }
            assert!(std::fs::read(&path).unwrap() == bytes);
            if matches!(case, "cancel" | "stale") {
                assert!(state.preview.borrow().is_current_version(captured.0));
                continue;
            }
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0.revision, captured.0.revision + 1);
            let copy = scratch.path().join(format!("{case}-copy.hwpx"));
            state.preview.borrow_mut().save_new_file(copy.clone()).unwrap();
            let saved = reader.open_file(copy).unwrap();
            assert_eq!(reader.cell_paragraph(saved, captured.1.paragraph).unwrap(), "한😀");
            let layout = reader.page_layout(saved, 0..1).unwrap();
            assert_eq!(layout.pages[0].table_cells.len() + layout.pages[0].merged_cells.len(), usize::from(rows * columns) + 3);
            menu(owner, MenuCommand::Undo);
            let undone = state.preview.borrow().page_with_version().unwrap().0;
            menu(owner, MenuCommand::Undo);
            assert!(state.preview.borrow().is_current_version(undone));
        }
    });
}

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_join_wire_test.rs"]
mod join_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_cell_alignment_wire_test.rs"]
mod cell_alignment_wire;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_cell_bold_wire_test.rs"]
mod cell_bold_wire;
#[path = "window_agent_cell_bold_test.rs"]
mod cell_bold_test;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_cell_padding_wire_test.rs"]
mod cell_padding_wire;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_row_height_wire_test.rs"]
mod row_height_wire;
#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_width_wire_test.rs"]
mod width_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_simple_row_wire_test.rs"]
mod row_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_simple_column_wire_test.rs"]
mod column_wire;


#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_empty_row_delete_wire_test.rs"]
mod row_delete_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_empty_column_delete_wire_test.rs"]
mod column_delete_wire;

#[cfg(feature = "model-loopback-tests")]
fn protect_grid_case(case: &str, scratch: &std::path::Path, path: &std::path::Path) -> Option<std::fs::Permissions> {
    match case {
        "readonly" | "readonly-late" => {
            let permissions = std::fs::metadata(path).unwrap().permissions();
            let mut readonly = permissions.clone();
            readonly.set_readonly(true);
            std::fs::set_permissions(path, readonly).unwrap();
            Some(permissions)
        }
        "identity" => {
            let displaced = path.with_extension(format!("{}.displaced", path.extension().unwrap().to_string_lossy()));
            std::fs::rename(path, &displaced).unwrap();
            std::fs::copy(displaced, path).unwrap();
            None
        }
        "workspace-late" => {
            use jueony_editor_native::workspaces::{FolderRelativePath, WorkspaceCommand, WorkspaceMutations, WorkspaceStore};
            let profile = scratch.join(format!("protected-{}", path.extension().unwrap().to_string_lossy()));
            std::fs::create_dir(&profile).unwrap();
            let mut store = WorkspaceStore::open(&profile).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 격자 보호" }).unwrap();
            let workspace = store.state().active_workspace().unwrap();
            store.set_work_root(workspace, path.parent()).unwrap();
            let root = store.state().workspace(workspace).unwrap().work_root().unwrap();
            let relative = FolderRelativePath::parse(std::path::Path::new(path.file_name().unwrap())).unwrap();
            WorkspaceMutations::for_workspace(root, store.directory(), workspace).unwrap()
                .protect_file(&relative, true).unwrap();
            FIXTURE.with_borrow_mut(|fixture| fixture.as_mut().unwrap().directory = profile);
            None
        }
        _ => None,
    }
}

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_rectangle_merge_wire_test.rs"]
mod rectangle_merge_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_nr12_window_test.rs"]
mod nr12_window;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_repeat_titles_wire_test.rs"]
mod repeat_titles_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_table_page_break_wire_test.rs"]
mod table_page_break_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_section_break_wire_test.rs"]
mod section_break_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_section_columns_wire_test.rs"]
mod section_columns_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_table_row_split_wire_test.rs"]
mod table_row_split_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_agent_nested_top_caption_wire_test.rs"]
mod nested_top_caption_wire;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_n005_agent_window_test.rs"]
mod n005_agent_window;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_n006_agent_window_test.rs"]
mod n006_agent_window;

#[cfg(feature = "model-loopback-tests")]
#[path = "window_g132_agent_window_test.rs"]
mod g132_agent_window;

#[path = "window_agent_cell_vertical_alignment_test.rs"]
mod cell_vertical_alignment_test;

#[path = "window_agent_cell_fill_test.rs"]
mod cell_fill_test;
