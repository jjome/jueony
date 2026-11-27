use super::*;
use windows::Win32::UI::WindowsAndMessaging::{
    ES_READONLY, GWL_STYLE, GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetWindow, GetWindowTextW, IDOK,
    SendMessageW,
};

thread_local! {
    static OBSERVED: RefCell<Option<(bool, String)>> = const { RefCell::new(None) };
}

#[test]
#[ignore = "requires synthetic fixtures from the N016 wrapper ownership target"]
fn n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources() {
    window_tabs_test::on_ignored_worker_desktop(
        "n016_cell_endnote_menu_reads_current_owners_and_rejects_stale_sources", || {
            use jueony_editor_native::workspaces::WorkspaceCommand;
            let inputs = PathBuf::from(std::env::var_os("JUEONY_N016_CELL_ENDNOTE_FIXTURES").unwrap());
            let root = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(root.path(), ProfileArea::ViewPreferences).unwrap();
            let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut workspace = WorkspaceStore::open(&workspaces).unwrap();
            workspace.apply(WorkspaceCommand::CreateWorkspace { name: "다른 업무".into() }).unwrap();
            let other = workspace.state().active_workspace().unwrap();
            workspace.apply(WorkspaceCommand::CreateWorkspace { name: "셀 미주 업무".into() }).unwrap();
            let current = workspace.state().active_workspace().unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.enable_document_tabs(hwnd).unwrap();
            state.load_view_profile(profile);
            unsafe { let _ = ShowWindow(hwnd, SW_SHOW); }
            window.draw_initial_frame().unwrap();
            let command = |command: MenuCommand| unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(command as usize)), None);
            };
            let click = |x: f64, y: f64| {
                let (width, height) = state.document_viewport(hwnd).unwrap();
                let preview = state.preview.borrow();
                let view = state.view.get().page(width, height, preview.sheet());
                drop(preview);
                let scale = f64::from(dpi(hwnd)) / 96.0;
                let x = ((f64::from(view.left) + x * f64::from(view.zoom)) * scale).round() as i16;
                let y = ((f64::from(view.top) + y * f64::from(view.zoom)) * scale).round() as i16;
                let x = i32::from(x) + state.document_client_left(hwnd);
                let y = i32::from(y) + state.tab_height.get() as i32;
                let at = LPARAM(((y as isize) << 16) | ((x as isize) & 0xffff));
                unsafe { SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(at)); }
            };
            for ext in ["hwp", "hwpx"] {
                let bytes = std::fs::read(inputs.join(format!("cells-2.{ext}"))).unwrap();
                let single = std::fs::read(inputs.join(format!("cells-1.{ext}"))).unwrap();
                let points: Vec<[f64; 2]> = serde_json::from_slice(
                    &std::fs::read(inputs.join(format!("cells-2-{ext}.json"))).unwrap(),
                ).unwrap();
                assert_eq!(points.len(), 2);
                let path = root.path().join(format!("same-name.{ext}"));
                std::fs::write(&path, &bytes).unwrap();
                state.open_document_path(hwnd, path.clone());
                let before = state.preview.borrow().text_snapshot().unwrap().version;
                let mut cells = state.preview.borrow().page().unwrap().table_cells.clone();
                cells.sort_by_key(|cell| cell.column);
                assert_eq!(cells.len(), 2);
                let choose = |column: usize| {
                    command(MenuCommand::ViewDirectCellEndnote);
                    let bounds = cells[column].bounds;
                    click(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
                    assert_eq!(state.preview.borrow().notice(), Some("선택한 셀의 미주 본문을 클릭하세요."));
                };
                choose(0);
                click(points[1][0], points[1][1]);
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                for (column, [x, y]) in points.iter().enumerate() {
                    choose(column);
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 0x417, 30, Some(inspect)) }, 0);
                    click(*x, *y);
                    let _ = unsafe { KillTimer(Some(hwnd), 0x417) };
                    assert_eq!(OBSERVED.take(), Some((true, "같은미주".into())));
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, before);
                }
                let [x, y] = points[0];
                command(MenuCommand::ViewDirectCellEndnote);
                click(0.0, 0.0);
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                choose(0);
                workspace.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                click(x, y);
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                workspace.apply(WorkspaceCommand::SwitchWorkspace { workspace: current }).unwrap();
                choose(0);
                let other_path = root.path().join(format!("different.{ext}"));
                std::fs::write(&other_path, &single).unwrap();
                assert!(state.create_document_tab(hwnd, Some(other_path.clone())));
                click(x, y);
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                assert_eq!(std::fs::read(other_path).unwrap(), single);
                state.open_document_path(hwnd, path.clone());
                choose(0);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                let bound = state.preview.borrow().view_source().unwrap();
                let archived = root.path().join(format!("original-entry.{ext}"));
                let copied = root.path().join(format!("replacement-entry.{ext}"));
                std::fs::rename(&path, &archived).unwrap();
                std::fs::write(&path, &bytes).unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), std::fs::read(&archived).unwrap());
                assert!(matches!(state.preview.borrow().view_source(), Err(FileError::ExternalChange)));
                let original_anchor = {
                    let preview = state.preview.borrow();
                    let selected = preview.text_snapshot().unwrap();
                    (selected.version, selected.paragraph, selected.caret, selected.anchor)
                };
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x417, 30, Some(inspect)) }, 0);
                click(x, y);
                let _ = unsafe { KillTimer(Some(hwnd), 0x417) };
                assert_eq!(OBSERVED.take(), None);
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                let preview = state.preview.borrow();
                let selected = preview.text_snapshot().unwrap();
                assert_eq!((selected.version, selected.paragraph, selected.caret, selected.anchor), original_anchor);
                assert!(!preview.has_unsaved_changes());
                drop(preview);
                assert_eq!(std::fs::read(&path).unwrap(), bytes);
                assert_eq!(std::fs::read(&archived).unwrap(), bytes);

                // Restore the original file ID before testing a changed byte stream.
                std::fs::rename(&path, &copied).unwrap();
                std::fs::rename(&archived, &path).unwrap();
                assert_eq!(state.preview.borrow().view_source().unwrap(), bound);
                assert_eq!(std::fs::read(copied).unwrap(), bytes);
                choose(0);
                std::fs::write(&path, &single).unwrap();
                click(x, y);
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                assert_eq!(std::fs::read(path).unwrap(), single);
                assert!(!state.preview.borrow().has_unsaved_changes());
            }
        },
    );
}

unsafe extern "system" fn inspect(owner: HWND, _: u32, timer: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
    let mut text = [0u16; 64];
    let count = unsafe { GetWindowTextW(edit, &mut text) }.max(0) as usize;
    let read_only = unsafe { GetWindowLongPtrW(edit, GWL_STYLE) } & ES_READONLY as isize != 0;
    OBSERVED.set(Some((read_only, String::from_utf16_lossy(&text[..count]))));
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
    }
}
