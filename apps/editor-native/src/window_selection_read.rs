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
            return self.confirm_local_nested_read(hwnd, workspace_session_fixture());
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
    use crate::window::{Window, window_tabs_test::on_test_desktop};
    use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceStore};
    use windows::Win32::{
        Foundation::WPARAM,
        UI::WindowsAndMessaging::{FindWindowExW, GetWindow, GetWindowTextW, GW_ENABLEDPOPUP, GW_OWNER,
            IDCANCEL, KillTimer, SendMessageW, SetTimer, ShowWindow, SW_SHOWNOACTIVATE, WM_COMMAND},
    };
    use std::cell::Cell;

    thread_local! {
        static SHOWN: Cell<bool> = const { Cell::new(false) };
    }

    unsafe extern "system" fn drive(owner: HWND, _: u32, timer: usize, _: u32) {
        let Ok(dialog) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if unsafe { GetWindow(dialog, GW_OWNER) }.ok() != Some(owner) { return; }
        let mut title = [0; 64];
        let length = unsafe { GetWindowTextW(dialog, &mut title) };
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        let button = match title.as_str() {
            "중첩 셀 읽기 확인" if timer == 6001 => IDCANCEL,
            "중첩 셀 읽기 확인" => IDOK,
            "중첩 셀 읽기 결과" => {
                SHOWN.set(unsafe { FindWindowExW(Some(dialog), None, w!("Static"), w!("왼쪽")) }.is_ok());
                IDOK
            }
            _ => return,
        };
        if timer == 6001 || title == "중첩 셀 읽기 결과" {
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
            let file = temp.path().join("nested.hwpx");
            let bytes = include_bytes!("../tests/fixtures/g132-nested-span.hwpx");
            std::fs::write(&file, bytes).unwrap();
            let window = Window::create().unwrap();
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOWNOACTIVATE); }
            window.draw_initial_frame().unwrap();
            window.state.open_document_path(window.hwnd, file.clone());
            let bounds = window.state.preview.borrow().page().unwrap().text.iter()
                .find(|run| run.text == "왼쪽").unwrap().bounds;
            assert!(window.state.preview.borrow_mut().begin_text_drag(
                bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0,
            ).is_some());
            assert!(window.state.preview.borrow().has_nested_read_selection());
            let stamp = || window.state.preview.borrow().page_with_version().unwrap().0;
            let original = stamp();
            SHOWN.set(false);
            for timer in [6001, 6002] {
                unsafe { assert_ne!(SetTimer(Some(window.hwnd), timer, 15, Some(drive)), 0); }
                window.state.confirm_local_nested_read(window.hwnd, Some(work.clone()));
                unsafe { let _ = KillTimer(Some(window.hwnd), timer); }
                assert_eq!(SHOWN.get(), timer == 6002);
                assert_eq!(stamp(), original);
            }
            assert_eq!(std::fs::read(file).unwrap(), bytes.as_slice());
        });
    }
}
