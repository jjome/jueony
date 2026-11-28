use windows::Win32::UI::Controls::EM_GETSEL;
use super::*;
use windows::Win32::UI::WindowsAndMessaging::{
    ES_READONLY, GWL_STYLE, GW_ENABLEDPOPUP, GW_OWNER, GetCaretPos, GetDlgItem, GetWindow, GetWindowTextW, IDOK,
    SendMessageW, IDCANCEL, GetDlgCtrlID, WM_NEXTDLGCTL,
};

thread_local! {
    static EXPECT_INITIAL: Cell<Option<(u32, u32)>> = const { Cell::new(None) };
    static CANCEL_READ: Cell<bool> = const { Cell::new(false) };
    static ALT_SAVE: Cell<bool> = const { Cell::new(false) };
    static ALT_SAVE_STATUS: RefCell<Option<AltSaveObservation>> = const { RefCell::new(None) };
    static EXPECT_REOPENED_REVERSE: Cell<bool> = const { Cell::new(false) };
    static OBSERVED: RefCell<Option<(bool, String)>> = const { RefCell::new(None) };
}

#[derive(Debug)]
struct AltSaveObservation {
    focused: bool,
    range: (u32, u32),
    reverse: bool,
    notice: Option<String>,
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
                    assert_eq!(state.preview.borrow().notice(), Some("표 셀 미주 선택 범위를 확인했습니다."));
                    assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, before);
                    choose(column);
                    EXPECT_INITIAL.set(Some((0, "같은미주".encode_utf16().count() as u32)));
                    CANCEL_READ.set(true);
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 0x417, 30, Some(inspect)) }, 0);
                    click(*x, *y);
                    let _ = unsafe { KillTimer(Some(hwnd), 0x417) };
                    assert_eq!(OBSERVED.take(), Some((true, "같은미주".into())));
                }
                choose(0);
                CANCEL_READ.set(true);
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x417, 30, Some(inspect)) }, 0);
                click(points[0][0], points[0][1]);
                let _ = unsafe { KillTimer(Some(hwnd), 0x417) };
                assert_eq!(OBSERVED.take(), Some((true, "같은미주".into())));
                assert_ne!(state.preview.borrow().notice(), Some("표 셀 미주 선택 범위를 확인했습니다."));
                assert_eq!(state.preview.borrow().text_snapshot().unwrap().version, before);
                let [x, y] = points[0];
                command(MenuCommand::ViewDirectCellEndnote);
                click(0.0, 0.0);
                assert_eq!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                choose(0);
                workspace.apply(WorkspaceCommand::SwitchWorkspace { workspace: other }).unwrap();
                click(x, y);
                assert!(state.cell_endnote_read.borrow().is_none());
                assert_ne!(state.preview.borrow().notice(), Some("현재 문서에서 표 셀 미주를 하나로 확인할 수 없습니다."));
                workspace.apply(WorkspaceCommand::SwitchWorkspace { workspace: current }).unwrap();
                choose(0);
                let other_path = root.path().join(format!("different.{ext}"));
                std::fs::write(&other_path, &single).unwrap();
                assert!(state.create_document_tab(hwnd, Some(other_path.clone())));
                assert!(state.cell_endnote_read.borrow().is_none());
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

                use crate::file_dialog::modal_test::{AFTER_CELL_ENDNOTE_SAVE_SELECTION, FORM_SAVE_REQUEST};
                let source = root.path().join(format!("save-source.{ext}"));
                let copy = root.path().join(format!("save-copy.{ext}"));
                std::fs::write(&source, &bytes).unwrap();
                state.open_document_path(hwnd, source.clone());
                let saved_revision = state.preview.borrow().document_version();
                let save_from_note = || {
                    choose(0);
                    ALT_SAVE.set(true);
                    assert_ne!(unsafe { SetTimer(Some(hwnd), 0x417, 30, Some(inspect)) }, 0);
                    click(x, y);
                    let _ = unsafe { KillTimer(Some(hwnd), 0x417) };
                    assert_eq!(OBSERVED.take(), Some((true, "같은미주".into())));
                    assert_eq!(state.preview.borrow().document_version(), saved_revision);
                    assert!(FORM_SAVE_REQUEST.take().is_none(), "{ext}: Alt+V did not open the native picker");
                    let observed = ALT_SAVE_STATUS.take().expect("Alt+V did not return to the note inspector");
                    assert!(observed.focused && observed.range == (0, 4) && observed.reverse,
                        "{ext}: Save As must preserve the focused reverse selection: {observed:?}");
                    observed.notice.expect("the note did not return a Save As status")
                };

                FORM_SAVE_REQUEST.set(Some((copy.clone(), true)));
                assert_eq!(save_from_note(), "다른 이름으로 저장을 취소했습니다.");
                assert!(!copy.exists());
                assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
                let archived = root.path().join(format!("save-identity.{ext}"));
                let source_at_picker = source.clone();
                let archived_at_picker = archived.clone();
                let bytes_at_picker = bytes.clone();
                AFTER_CELL_ENDNOTE_SAVE_SELECTION.set(Some(Box::new(move || {
                    std::fs::rename(&source_at_picker, &archived_at_picker).unwrap();
                    std::fs::write(&source_at_picker, bytes_at_picker).unwrap();
                })));
                FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
                assert!(save_from_note().contains("원본이 바뀌었습니다"));
                assert!(!copy.exists());
                assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
                let replaced = root.path().join(format!("save-replaced.{ext}"));
                std::fs::rename(&source, &replaced).unwrap();
                std::fs::rename(archived, &source).unwrap();
                assert_eq!(std::fs::read(replaced).unwrap(), bytes);

                let claim = copy.clone();
                AFTER_CELL_ENDNOTE_SAVE_SELECTION.set(Some(Box::new(move || {
                    std::fs::write(claim, b"occupied").unwrap();
                })));
                FORM_SAVE_REQUEST.set(Some((copy.clone(), false)));
                assert_ne!(save_from_note(), "다른 이름으로 저장하고 미주 선택 범위를 기억했습니다.");
                assert_eq!(std::fs::read(&copy).unwrap(), b"occupied");
                assert_eq!(state.preview.borrow().file_path(), Some(source.as_path()));
                let output = root.path().join(format!("save-completed.{ext}"));
                FORM_SAVE_REQUEST.set(Some((output.clone(), false)));
                assert_eq!(save_from_note(), "다른 이름으로 저장하고 미주 선택 범위를 기억했습니다.");
                assert_eq!(state.preview.borrow().file_path(), Some(output.as_path()));
                assert_eq!(std::fs::read(source).unwrap(), bytes);

                state.open_document_path(hwnd, output);
                assert_ne!(state.preview.borrow().document_version().document, saved_revision.document);
                choose(0);
                EXPECT_INITIAL.set(Some((0, "같은미주".encode_utf16().count() as u32)));
                EXPECT_REOPENED_REVERSE.set(true);
                CANCEL_READ.set(true);
                assert_ne!(unsafe { SetTimer(Some(hwnd), 0x417, 30, Some(inspect)) }, 0);
                click(x, y);
                let _ = unsafe { KillTimer(Some(hwnd), 0x417) };
                assert_eq!(OBSERVED.take(), Some((true, "같은미주".into())));
                println!("{ext}: Alt+V retained the live note through cancel, stale source and occupied-destination rejection; saved the directed range in the reopened copy");
            }
        },
    );
}

unsafe extern "system" fn inspect(owner: HWND, _: u32, timer: usize, _: u32) {
    let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
    if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
    let Ok(edit) = (unsafe { GetDlgItem(Some(dialog), 610) }) else { return };
    // The native child picker also pumps the owner's queued window messages.
    let _ = unsafe { KillTimer(Some(owner), timer) };
    let mut text = [0u16; 64];
    let count = unsafe { GetWindowTextW(edit, &mut text) }.max(0) as usize;
    let read_only = unsafe { GetWindowLongPtrW(edit, GWL_STYLE) } & ES_READONLY as isize != 0;
    unsafe { let _ = SetFocus(Some(edit)); }
    if let Some(expected) = EXPECT_INITIAL.take() {
        let (mut lo, mut hi) = (0u32, 0u32);
        unsafe {
            SendMessageW(edit, EM_GETSEL, Some(WPARAM((&raw mut lo) as usize)),
                Some(LPARAM((&raw mut hi) as isize)));
        }
        let reverse = !EXPECT_REOPENED_REVERSE.replace(false) || caret_is_at_leading_end(edit, lo);
        if (lo, hi) != expected || !reverse {
            CANCEL_READ.set(false);
            unsafe {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None);
            }
            return;
        }
    }
    crate::story_dialog::restore_reverse_directed_selection(edit, count, 0);
    if ALT_SAVE.replace(false) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_MENU, VK_SHIFT, VK_V};
        use windows::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN;
        let mut previous = [0; 256];
        unsafe { GetKeyboardState(&mut previous).unwrap() };
        let mut alt = previous;
        alt[usize::from(VK_CONTROL.0)] = 0;
        alt[usize::from(VK_SHIFT.0)] = 0;
        alt[usize::from(VK_MENU.0)] = 0x80;
        unsafe {
            SetKeyboardState(&alt).unwrap();
            SendMessageW(edit, WM_SYSKEYDOWN, Some(WPARAM(VK_V.0.into())), Some(LPARAM(1 | (1 << 29))));
            SetKeyboardState(&previous).unwrap();
        }
        let mut lo = 0u32;
        let mut hi = 0u32;
        unsafe { SendMessageW(edit, EM_GETSEL, Some(WPARAM((&raw mut lo) as usize)), Some(LPARAM((&raw mut hi) as isize))); }
        let notice = unsafe { GetDlgItem(Some(dialog), 611) }.ok().map(|label| {
            let mut notice = [0u16; 124];
            let count = unsafe { GetWindowTextW(label, &mut notice) }.max(0) as usize;
            String::from_utf16_lossy(&notice[..count])
        });
        ALT_SAVE_STATUS.set(Some(AltSaveObservation {
            focused: unsafe { GetFocus() } == edit, range: (lo, hi), reverse: caret_is_at_leading_end(edit, lo), notice,
        }));
        CANCEL_READ.set(true);
    }
    let cancel = CANCEL_READ.replace(false);
    if !cancel {
        // WM_NEXTDLGCTL is the dialog's Tab navigation operation.
        unsafe { SendMessageW(dialog, WM_NEXTDLGCTL, Some(WPARAM(0)), Some(LPARAM(0))); }
        if unsafe { GetDlgCtrlID(GetFocus()) } != IDOK.0 {
            unsafe {
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(IDCANCEL.0 as usize)), None);
            }
            return;
        }
    }
    OBSERVED.set(Some((read_only, String::from_utf16_lossy(&text[..count]))));
    unsafe {
        let command = if cancel { IDCANCEL } else { IDOK };
        SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
    }
}

fn caret_is_at_leading_end(edit: HWND, unit: u32) -> bool {
    use windows::Win32::UI::Controls::EM_POSFROMCHAR;
    let mut caret = POINT::default();
    let leading = unsafe { SendMessageW(edit, EM_POSFROMCHAR, Some(WPARAM(unit as usize)), None) }.0;
    leading != -1 && unsafe { GetCaretPos(&mut caret) }.is_ok() && (caret.x - i32::from(leading as i16)).abs() <= 2
}
