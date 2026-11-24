use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::{IDOK, MB_DEFBUTTON2, MB_OKCANCEL, MessageBoxW}},
    core::{PCWSTR, w},
};
use std::path::PathBuf;
use super::{WindowState, WorkspaceSession, workspace_session_fixture};

impl WindowState {
    pub(super) fn confirm_local_selection_read(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        if self.preview.borrow().has_nested_read_selection() {
            let directory = workspace_session_fixture();
            #[cfg(all(test, feature = "native-isolated-desktop-tests"))]
            let directory = tests::WORKSPACE.with_borrow(|path| path.clone()).or(directory);
            return self.confirm_local_nested_read(hwnd, directory);
        }
        let prepared = self.preview.borrow().review_local_selection_read();
        let Some((review, description)) = prepared else {
            self.set_notice(hwnd, "한 본문 문단에서 1~4,000자를 선택하세요.");
            return;
        };
        if description.contains('\0') {
            self.set_notice(hwnd, "이 본문 범위를 표시할 수 없습니다.");
            return;
        }
        self.file_prompt.set(true);
        let approved = review.respond(show(hwnd, w!("문서 읽기 승인"), &description));
        if let Some(approval) = approved {
            let result = self.preview.borrow().finish_local_selection_read(approval);
            match result {
                Some(text) => { show(hwnd, w!("문서 읽기 결과"), &text); }
                None => self.set_notice(hwnd, "문서나 선택이 바뀌었습니다. 다시 선택하세요."),
            }
        }
        self.file_prompt.set(false);
    }

    fn confirm_local_nested_read(&self, hwnd: HWND, directory: Option<PathBuf>) {
        let live_scope = || {
            let session = WorkspaceSession::existing(directory.clone()).ok()??;
            let (workspace, thread) = session.active_chat()?;
            Some((workspace.id(), thread))
        };
        let Some((workspace, thread)) = live_scope() else {
            return self.set_notice(hwnd, "중첩 셀을 읽으려면 먼저 업무와 대화를 선택하세요.");
        };
        let tab = self.active_document_tab();
        let target = self.preview.borrow().capture_nested_table_read(workspace, thread);
        let Ok(target) = target else {
            return self.set_notice(hwnd, "한 단계 중첩 표의 지원되는 셀 문단에 캐럿을 놓으세요.");
        };
        self.file_prompt.set(true);
        let accepted = show(hwnd, w!("중첩 셀 읽기 확인"), &target.description());
        if accepted {
            let text = live_scope().filter(|_| self.active_document_tab() == tab && !self.tsf_is_composing())
                .and_then(|(workspace, thread)| {
                    self.preview.borrow().read_nested_table_target(&target, workspace, thread).ok()
                        .filter(|text| !text.contains('\0') && text.chars().take(4001).count() <= 4000)
                        .map(str::to_owned)
                });
            match text {
                Some(text) => { show(hwnd, w!("중첩 셀 읽기 결과"), &text); }
                None => self.set_notice(hwnd, "업무·문서·선택이 바뀌었거나 표시할 수 없는 셀입니다."),
            }
        }
        self.file_prompt.set(false);
    }
}

fn show(owner: HWND, title: PCWSTR, text: &str) -> bool {
    let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
    unsafe { MessageBoxW(Some(owner), PCWSTR(wide.as_ptr()), title, MB_OKCANCEL | MB_DEFBUTTON2) == IDOK }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::window::{Window, WindowState, dpi, window_tabs_test::on_test_desktop};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{FindWindowExW, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER,
            GWLP_USERDATA, GetWindowLongPtrW, IDCANCEL, KillTimer, MSG, PM_REMOVE, PeekMessageW, SendMessageW, SetTimer, ShowWindow, SW_SHOWNOACTIVATE, WM_COMMAND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_QUIT},
    };
    use std::cell::{Cell, RefCell};

    thread_local! {
        static SHOWN: Cell<bool> = const { Cell::new(false) };
        static LOCATION: Cell<bool> = const { Cell::new(false) };
        static CHANGED: Cell<bool> = const { Cell::new(false) };
        pub(super) static WORKSPACE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
        let mut title = [0; 64];
        let length = unsafe { GetWindowTextW(dialog, &mut title) };
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        let button = match title.as_str() {
            "중첩 셀 읽기 확인" => {
                let mut current = None;
                while let Ok(child) = unsafe { FindWindowExW(Some(dialog), current, w!("Static"), PCWSTR::null()) } {
                    let mut text = [0; 512];
                    let size = unsafe { GetWindowTextW(child, &mut text) };
                    let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
                    if ["부모 셀", "부모 문단", "선택 셀", "읽기 전용"].iter().all(|part| text.contains(part)) {
                        LOCATION.set(true);
                    }
                    current = Some(child);
                }
                if timer == 6003 {
                    CHANGED.set(WORKSPACE.with_borrow(|path| path.as_deref()
                        .and_then(|path| WorkspaceStore::open(path).ok())
                        .is_some_and(|mut store| store.apply(WorkspaceCommand::CreateWorkspace { name: "다른 합성 업무" }).is_ok())));
                } else if timer == 6004 {
                    let state = unsafe { (GetWindowLongPtrW(owner, GWLP_USERDATA) as *const WindowState).as_ref() };
                    CHANGED.set(state.is_some_and(|state| state.preview.borrow_mut().advance_nested_read_test_revision().is_ok()));
                }
                if timer == 6001 { IDCANCEL } else { IDOK }
            }
            "중첩 셀 읽기 결과" => {
                SHOWN.set(unsafe { FindWindowExW(Some(dialog), None, w!("Static"), w!("왼쪽")) }.is_ok());
                IDOK
            }
            _ => return,
        };
        if timer != 6002 || title == "중첩 셀 읽기 결과" {
            unsafe { let _ = KillTimer(Some(owner), timer); }
        }
        unsafe { SendMessageW(dialog, WM_COMMAND, Some(WPARAM(button.0 as usize)), None); }
    }

    #[test]
    fn native_n006_nested_cell_read_displays_only_after_confirmation() {
        on_test_desktop("N006NestedRead", |_| {
            let temp = tempfile::tempdir().unwrap();
            let work = temp.path().join("workspaces");
            std::fs::create_dir(&work).unwrap();
            let mut store = WorkspaceStore::open(&work).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "합성 업무" }).unwrap();
            drop(store);
            let fixture = include_bytes!("../tests/fixtures/g132-nested-span.hwpx");
            let mut reader = jueony_editor_native::open();
            let seed = reader.open_document(fixture).unwrap();
            let hwp = reader.encode_document(seed, jueony_editor_native::DocumentFormat::Hwp).unwrap();
            WORKSPACE.set(Some(work));
            // Destroying an app window posts WM_QUIT. Keep one HWND for the two
            // inputs so a previous iteration cannot terminate a modal loop.
            let window = Window::create().unwrap();
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            let mut hwpx_address = None;
            for (ext, bytes) in [("hwpx", fixture.as_slice()), ("hwp", hwp.as_slice())] {
                let file = temp.path().join(format!("nested.{ext}"));
                std::fs::write(&file, bytes).unwrap();
                window.state.open_document_path(window.hwnd, file.clone());
                let (width, height) = window.state.document_viewport(window.hwnd).unwrap();
                let point = {
                    let preview = window.state.preview.borrow();
                    let rect = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
                    let view = window.state.view.get().page(width, height, preview.sheet());
                    let pixels = f64::from(dpi(window.hwnd)) / 96.0;
                    let x = (f64::from(view.left) + (rect.x + rect.width / 2.0) * f64::from(view.zoom)) * pixels;
                    let y = (f64::from(view.top) + (rect.y + rect.height / 2.0) * f64::from(view.zoom)) * pixels;
                    LPARAM(((y.round() as isize + window.state.tab_height.get() as isize) << 16) | x.round() as isize)
                };
                unsafe {
                    SendMessageW(window.hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(point));
                    SendMessageW(window.hwnd, WM_LBUTTONUP, None, Some(point));
                }
                assert!(window.state.preview.borrow().has_nested_read_selection());
                let stamp = || window.state.preview.borrow().page_with_version().unwrap().0;
                let original = stamp();
                let (workspace, thread) = WORKSPACE.with_borrow(|path| {
                    let session = WorkspaceSession::existing(path.clone()).unwrap().unwrap();
                    let (workspace, thread) = session.active_chat().unwrap();
                    (workspace.id(), thread)
                });
                let target = window.state.preview.borrow().capture_nested_table_read(workspace, thread).unwrap();
                let address = target.selected_address();
                assert_eq!(address.path.len(), 2);
                let reopened = reader.open_file(file.clone()).unwrap();
                assert_eq!(reader.nested_cell_text(reopened, address), Ok("왼쪽"));
                assert_eq!(window.state.preview.borrow().read_nested_table_target(&target, workspace, thread), Ok("왼쪽"));
                if ext == "hwpx" {
                    hwpx_address = Some(address.clone());
                } else {
                    assert_eq!(Some(address), hwpx_address.as_ref());
                }
                for timer in [6001, 6002, 6003, 6004] {
                    SHOWN.set(false);
                    LOCATION.set(false);
                    CHANGED.set(false);
                    unsafe {
                        assert_ne!(SetTimer(Some(window.hwnd), timer, 15, Some(drive)), 0);
                        SendMessageW(window.hwnd, WM_COMMAND, Some(WPARAM(1700)), None);
                        let _ = KillTimer(Some(window.hwnd), timer);
                    }
                    assert!(LOCATION.get(), "{ext} timer {timer}");
                    assert_eq!(SHOWN.get(), timer == 6002);
                    assert_eq!(CHANGED.get(), timer >= 6003);
                    assert_eq!(stamp() == original, timer != 6004);
                }
                assert_eq!(std::fs::read(file).unwrap(), bytes);
            }
            drop(window);
            let mut quit = MSG::default();
            assert!(unsafe { PeekMessageW(&mut quit, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool());
            assert_eq!(quit.message, WM_QUIT);
            WORKSPACE.take();
        });
    }
}
