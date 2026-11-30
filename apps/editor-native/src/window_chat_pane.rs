#[cfg(test)]
use std::io::Write;

use windows::{
    Win32::{
        Foundation::{LRESULT, POINT},
        Graphics::{Direct2D::Common::D2D_SIZE_U, Gdi::ClientToScreen},
        UI::{
            Input::KeyboardAndMouse::{
                GetActiveWindow, GetCapture, IsWindowEnabled, ReleaseCapture, SetCapture, VK_END, VK_ESCAPE, VK_F6, VK_HOME,
                VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                CheckMenuItem, DestroyWindow, SetWindowTextW, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GetMenu, GetParent,
                GetWindowTextLengthW, IDC_SIZEWE, IsChild, IsWindowVisible, LoadCursorW, MA_NOACTIVATEANDEAT,
                MF_BYCOMMAND, MF_CHECKED, MF_UNCHECKED,
                SB_BOTTOM, SW_HIDE, SW_SHOWNOACTIVATE, SendMessageW, SetCursor, WM_CANCELMODE,
                WM_CAPTURECHANGED, WM_CHAR, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_NCDESTROY,
                WM_MOUSEACTIVATE, WM_SETCURSOR, WM_VSCROLL, WS_BORDER, WS_CHILD, WS_TABSTOP, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

use super::*;
use workspace_layout::{unscale, workspace_layout, MAX_RIGHT_DIP as MAX_WIDTH, MIN_RIGHT_DIP as MIN_WIDTH};
pub(super) use workspace_layout::scale;
use crate::work_document_tree::WorkDocumentTree;
use jueony_editor_native::view_preferences::{ChatPaneViewSnapshot, ChatPaneWidthSnapshot, ViewPreferencesError};
use super::window_history_summary::HistorySummaryPane;
use windows::Win32::{
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    UI::{Accessibility::{CAccPropServices, IAccPropServices, PROPID_ACC_NAME}, WindowsAndMessaging::OBJID_CLIENT},
};

const CHAT_SPLITTER_SUBCLASS: usize = 2;
const CHAT_SPLITTER_NAME: PCWSTR = w!("AI 채팅 영역 너비 조절");

fn annotate_chat_splitter(hwnd: HWND, name: Option<PCWSTR>) {
    let Ok(_apartment) = crate::file_dialog::DialogApartment::enter() else { return };
    let Ok(service) = (unsafe { CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER) })
        else { return };
    unsafe {
        if let Some(name) = name {
            let _ = service.SetHwndPropStr(hwnd, OBJID_CLIENT.0 as u32, 0, PROPID_ACC_NAME, name);
        } else {
            let _ = service.ClearHwndProps(hwnd, OBJID_CLIENT.0 as u32, 0, &[PROPID_ACC_NAME]);
        }
    }
}

#[path = "window_work_tree.rs"]
mod work_tree;

#[path = "workspace_reference_pane.rs"]
mod reference_pane;
use reference_pane::{ReferenceId, ReferencePane};

#[path = "workspace_layout.rs"]
mod workspace_layout;

const WORKSPACE_BUTTON_ID: usize = 1704;
const HISTORY_BUTTON_ID: usize = 1706;
const WIDTH_FILE: &str = "chat-pane-width-v1.txt";
#[cfg(test)]
const VIEW_FILE: &str = "chat-pane-view-v1.txt";
const DEFAULT_WIDTH: i32 = 360;

#[derive(Clone, Copy)]
struct Controls {
    splitter: HWND,
    transcript: HWND,
}

#[derive(Clone, Copy)]
struct Drag {
    start: i32,
    width: i32,
    saved: i32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct PaneView {
    requested: bool,
    focused: bool,
}

impl PaneView {
    fn parse(value: &str) -> Self {
        match value.trim() {
            "shown" => Self { requested: true, focused: false },
            "focus" => Self { requested: false, focused: true },
            "focus-and-restore" => Self { requested: true, focused: true },
            _ => Self::default(),
        }
    }

    fn setting(self) -> &'static str {
        match (self.requested, self.focused) {
            (false, false) => "hidden",
            (true, false) => "shown",
            (false, true) => "focus",
            (true, true) => "focus-and-restore",
        }
    }
}

pub(super) struct ChatPane {
    pub(super) history_summary: HistorySummaryPane,
    controls: Cell<Option<Controls>>,
    workspace_button: Cell<Option<HWND>>,
    history_button: Cell<Option<HWND>>,
    work_tree: RefCell<Option<WorkDocumentTree>>,
    reference_pane: RefCell<Option<ReferencePane>>,
    width: Cell<i32>,
    drag: Cell<Option<Drag>>,
    drag_width_snapshot: RefCell<Option<ChatPaneWidthSnapshot>>,
    view: Cell<PaneView>,
    saved_view: RefCell<Option<ChatPaneViewSnapshot>>,
}

impl Default for ChatPane {
    fn default() -> Self {
        Self {
            history_summary: HistorySummaryPane::default(),
            controls: Cell::new(None), workspace_button: Cell::new(None), history_button: Cell::new(None),
            width: Cell::new(DEFAULT_WIDTH),
            work_tree: RefCell::new(None), reference_pane: RefCell::new(None),
            drag: Cell::new(None), drag_width_snapshot: RefCell::default(), view: Cell::default(), saved_view: RefCell::default(),
        }
    }
}

impl WindowState {
    pub(super) fn document_client_size(&self, owner: HWND) -> Option<D2D_SIZE_U> {
        let mut size = client_size(owner)?;
        let layout = self.chat_pane.layout(size.width, dpi(owner));
        size.width = layout.document.len() as u32;
        Some(size)
    }

    pub(super) fn document_client_left(&self, owner: HWND) -> i32 {
        client_size(owner).map_or(0, |size| self.chat_pane.layout(size.width, dpi(owner)).document.start)
    }

    pub(super) fn toggle_workspace_pane(&self, owner: HWND) {
        if !self.can_change_pane_view(owner) {
            return;
        }
        if let Some(button) = self.chat_pane.workspace_button.take() {
            self.remove_work_document_tree(owner);
            self.chat_pane.reference_pane.take();
            for control in [Some(button), self.chat_pane.history_button.take()].into_iter().flatten() {
                if unsafe { GetFocus() } == control {
                    let _ = unsafe { SetFocus(Some(owner)) };
                }
                let _ = unsafe { DestroyWindow(control) };
            }
        } else {
            let button = unsafe {
                CreateWindowExW(Default::default(), w!("BUTTON"), w!("업무 관리"), WS_CHILD | WS_TABSTOP,
                    0, 0, 0, 0, Some(owner), Some(HMENU(WORKSPACE_BUTTON_ID as *mut _)), None, None)
            };
            match button {
                Ok(button) => {
                    self.chat_pane.workspace_button.set(Some(button));
                    let history = unsafe {
                        CreateWindowExW(Default::default(), w!("BUTTON"), w!("현재 문서 버전 이력"),
                            WS_CHILD | WS_TABSTOP, 0, 0, 0, 0, Some(owner),
                            Some(HMENU(HISTORY_BUTTON_ID as *mut _)), None, None)
                    };
                    match history {
                        Ok(history) => self.chat_pane.history_button.set(Some(history)),
                        Err(error) => self.set_notice(owner, error.to_string()),
                    }
                    self.create_work_document_tree(owner);
                    match ReferencePane::create(owner) {
                        Ok(pane) => { self.chat_pane.reference_pane.replace(Some(pane)); }
                        Err(error) => self.set_notice(owner, error.to_string()),
                    }
                    self.refresh_workspace_pane_label();
                }
                Err(error) => self.set_notice(owner, error.to_string()),
            }
        }
        self.cancel_text_drag(owner);
        self.clear_tsf_viewport();
        self.layout_chat_pane(owner);
        self.save_workspace_pane_view();
    }

    pub(super) fn workspace_pane_shown(&self) -> bool {
        self.chat_pane.workspace_button.get().is_some()
    }

    pub(super) fn workspace_pane_command(&self, owner: HWND, word: WPARAM, parameter: LPARAM) -> bool {
        if self.chat_pane.reference_pane.borrow().as_ref()
            .is_some_and(|pane| pane.handles_activation(word, parameter))
        {
            self.manage_selected_reference(owner);
            return true;
        }
        if word.0 == HISTORY_BUTTON_ID
            && self.chat_pane.history_button.get().is_some_and(|button| button.0 as isize == parameter.0)
        {
            self.open_current_document_history(owner);
            return true;
        }
        if word.0 != WORKSPACE_BUTTON_ID
            || !self.chat_pane.workspace_button.get().is_some_and(|button| button.0 as isize == parameter.0)
        {
            return false;
        }
        self.open_workspaces(owner);
        true
    }

    pub(super) fn focus_reference_pane(&self) -> bool {
        self.reference_pane_focus_available()
            && self.chat_pane.reference_pane.borrow().as_ref().is_some_and(ReferencePane::focus)
    }

    pub(super) fn reference_focus_key(&self, message: u32, input: WPARAM) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_F7, VK_MENU, VK_SHIFT};
        message == WM_KEYDOWN && input.0 == usize::from(VK_F7.0)
            && pressed(VK_CONTROL.0) && pressed(VK_SHIFT.0) && !pressed(VK_MENU.0)
            && self.chat_pane.reference_pane.borrow().as_ref().is_some_and(ReferencePane::is_visible)
    }

    pub(super) fn reference_pane_focus_available(&self) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing()
            && self.chat_pane.reference_pane.borrow().as_ref().is_some_and(ReferencePane::is_visible)
    }

    pub(super) fn open_selected_workspace_reference(&self, owner: HWND) {
        let target = self.chat_pane.reference_pane.borrow().as_ref()
            .filter(|pane| pane.is_visible()).and_then(ReferencePane::selected_target);
        let Some((workspace, revision, target)) = target else {
            return self.set_notice(owner, "업무 패널에서 참고 폴더 또는 연결 HWP·HWPX 파일을 선택하세요.");
        };
        let request_tab = self.active_document_tab();
        if request_tab.is_none() || !self.begin_file_prompt(owner) {
            return;
        }
        let result = (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
            let mut session = WorkspaceSession::existing(workspace_session_fixture())?
                .filter(|session| session.active_workspace_id() == Some(workspace)
                    && session.store().state().revision() == revision)
                .ok_or("참고 자료 연결이나 현재 업무가 변경됐습니다. 목록에서 다시 선택하세요.")?;
            let (path, bytes, _hold) = match target {
                ReferenceId::File(id) => {
                    let path = session.store().state().workspace(workspace)
                        .and_then(|scope| scope.linked_reference_files().iter().find(|file| file.id() == id))
                        .ok_or("현재 업무에서 선택한 참고 파일을 찾을 수 없습니다.")?.path().to_owned();
                    let (bytes, _, hold) = session.store_mut().read_reference_file_held(workspace, id)?;
                    (path, bytes, hold)
                }
                ReferenceId::Folder(folder) => {
                    let Some(path) = crate::reference_selection_dialog::pick_workspace_reference_document(
                        owner, session.store(), workspace, folder,
                    )? else { return Ok(()) };
                    session.store_mut().refresh()?;
                    if session.active_workspace_id() != Some(workspace) || session.store().state().revision() != revision
                        || self.active_document_tab() != request_tab
                    {
                        return Err("원본을 고르는 동안 업무 또는 탭이 바뀌었습니다.".into());
                    }
                    let (bytes, _, hold) = session.store().read_linked_original_held(workspace, folder, &path)?;
                    (path.as_path().to_owned(), bytes, hold)
                }
            };
            let name = path.file_name().and_then(|name| name.to_str())
                .ok_or("참고 원본 파일명을 확인할 수 없습니다.")?.to_owned();
            let extension = path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase);
            let valid_format = match extension.as_deref() {
                Some("hwp") => bytes.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"),
                Some("hwpx") => bytes.starts_with(b"PK\x03\x04"),
                _ => false,
            };
            if !valid_format {
                return Err("지원되는 연결 HWP·HWPX 원본이 아닙니다.".into());
            }
            let preview = Preview::new_read_only_reference(&bytes, name)
                .map_err(|_| "참고 원본을 읽기 전용으로 열 수 없습니다.")?;
            session.store_mut().refresh()?;
            if self.active_document_tab() != request_tab || session.active_workspace_id() != Some(workspace)
                || session.store().state().revision() != revision
            {
                return Err("원본을 여는 동안 업무 또는 탭이 바뀌었습니다.".into());
            }
            if !self.publish_document_tab(owner, preview) {
                return Err("참고 원본 탭을 열 수 없습니다.".into());
            }
            Ok(())
        })();
        self.end_file_prompt(owner);
        if let Err(error) = result {
            self.set_notice(owner, error.to_string());
        }
    }

    fn manage_selected_reference(&self, owner: HWND) {
        let target = self.chat_pane.reference_pane.borrow().as_ref().and_then(ReferencePane::selected_target);
        let Some((workspace, revision, id)) = target else { return };
        if !self.begin_file_prompt(owner) {
            return;
        }
        let result = WorkspaceSession::existing(workspace_session_fixture()).and_then(|session| {
            let Some(mut session) = session.filter(|session| session.active_workspace_id() == Some(workspace)
                && session.store().state().revision() == revision) else {
                return Err("참고 자료 연결이나 현재 업무가 변경됐습니다. 목록에서 다시 선택하세요.".into());
            };
            match id {
                ReferenceId::File(file) => crate::workspace_dialog::manage_reference_file(owner, session.store_mut(), workspace, file),
                ReferenceId::Folder(folder) => crate::workspace_dialog::manage_reference_folder(owner, session.store_mut(), workspace, folder),
            }.map_err(Into::into)
        });
        if let Err(error) = result {
            self.set_notice(owner, error.to_string());
        }
        self.refresh_workspace_pane_label();
        self.end_file_prompt(owner);
    }

    pub(super) fn refresh_workspace_pane_label(&self) {
        let button = self.chat_pane.workspace_button.get();
        if button.is_none() && self.reference_search_return.borrow().is_none() { return; }
        let session = WorkspaceSession::existing(workspace_session_fixture());
        let current = session.as_ref().ok().and_then(|session| session.as_ref());
        self.discard_stale_reference_registration(current.map(WorkspaceSession::store));
        let Some(button) = button else { return };
        self.reload_work_document_tree(current);
        if let Some(pane) = self.chat_pane.reference_pane.borrow_mut().as_mut() {
            let store = session.as_ref().ok().and_then(|session| session.as_ref()).map(WorkspaceSession::store);
            let _ = pane.reload(store);
        }
        let label = match session {
            Ok(Some(session)) => session.active_chat().map_or_else(
                || "업무 관리".to_owned(), |(workspace, _)| format!("업무 관리 · {}", workspace.name()),
            ),
            Ok(None) => "업무 관리".to_owned(),
            Err(_) => "업무 관리 · 읽기 실패".to_owned(),
        };
        let text: Vec<_> = label.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(button, PCWSTR(text.as_ptr())) };
    }

    fn layout_workspace_pane(&self, owner: HWND) {
        let Some(size) = client_size(owner) else { return };
        let dpi = dpi(owner);
        let layout = self.chat_pane.layout(size.width, dpi);
        if let Some(accessibility) = self.accessibility.borrow().as_ref() {
            accessibility.set_document_left(layout.document.start);
        }
        let Some(button) = self.chat_pane.workspace_button.get() else { return };
        let mut top = 0;
        let history = self.chat_pane.history_button.get();
        for (control, height) in [(Some(button), 44), (history, 30)] {
            let Some(control) = control else { continue };
            let height = scale(height, dpi);
            if layout.left.is_empty() || top + height > size.height as i32 {
                if unsafe { GetFocus() } == control {
                    let _ = unsafe { SetFocus(Some(owner)) };
                }
                let _ = unsafe { ShowWindow(control, SW_HIDE) };
            } else {
                let _ = unsafe { SetWindowPos(control, None, 0, top, layout.left.len() as i32, height,
                    SWP_NOACTIVATE | SWP_NOZORDER) };
                let _ = unsafe { ShowWindow(control, SW_SHOWNOACTIVATE) };
            }
            top += height;
        }
        let height = size.height as i32;
        let width = layout.left.len() as i32;
        let mut tree_end = height;
        if let Some(pane) = self.chat_pane.reference_pane.borrow().as_ref() {
            let reference_height = workspace_layout::reference_pane_height(height - top, dpi);
            tree_end -= reference_height;
            pane.layout(width, tree_end, reference_height, scale(20, dpi));
        }
        self.layout_work_document_tree(owner, width, top, tree_end);
    }

    pub(super) fn layout_chat_pane(&self, owner: HWND) {
        self.layout_workspace_pane(owner);
        self.resize_document_tabs(owner);
        let summary_height = client_size(owner).map_or(0, |size| {
            let dpi = dpi(owner);
            let layout = self.chat_pane.layout(size.width, dpi);
            let height = size.height as i32;
            self.chat_pane.history_summary.layout(
                owner, layout.right, height, dpi, self.chat_pane.controls.get().is_some(),
            )
        });
        if let (Some(size), Some(controls)) = (client_size(owner), self.chat_pane.controls.get()) {
            if let Some((width, handle)) = self.chat_pane.extent(size.width, dpi(owner)) {
                let left = size.width as i32 - width - handle;
                let height = size.height as i32;
                for (window, x, y, control_width) in [
                    (controls.splitter, left, 0, handle),
                    (controls.transcript, left + handle, summary_height, width),
                ] {
                    unsafe {
                        let _ = SetWindowPos(window, None, x, y, control_width, height - y, SWP_NOACTIVATE | SWP_NOZORDER);
                        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
                    }
                }
            } else {
                // Width suppression can hide a splitter that still owns mouse capture.
                if let Some(drag) = self.chat_pane.drag.take() {
                    self.chat_pane.drag_width_snapshot.take();
                    self.chat_pane.width.set(drag.saved);
                }
                if unsafe { GetCapture() } == controls.splitter {
                    let _ = unsafe { ReleaseCapture() };
                }
                self.return_focus_from_chat(owner, controls);
                for window in [controls.splitter, controls.transcript] {
                    unsafe { let _ = ShowWindow(window, SW_HIDE); }
                }
            }
        }
        invalidate(owner);
    }

    pub(super) fn toggle_chat_pane(&self, owner: HWND) {
        if !self.can_change_pane_view(owner) {
            return;
        }
        let previous = self.chat_pane.view.get();
        let requested = previous.focused || self.chat_pane.controls.get().is_none();
        self.chat_pane.view.set(PaneView { requested, focused: false });
        if requested {
            if let Err(error) = self.open_chat_pane(owner) {
                self.chat_pane.view.set(previous);
                self.set_notice(owner, error.to_string());
                return;
            }
            if !self.focus_chat_splitter(owner) {
                self.set_notice(owner, "문서 옆 채팅 기록을 보려면 창을 넓히세요.");
            }
        } else {
            self.close_chat_pane(owner);
        }
        self.update_focus_menu(owner);
        self.save_pane_view(owner);
    }

    pub(super) fn toggle_document_focus(&self, owner: HWND) {
        if !self.can_change_pane_view(owner) {
            return;
        }
        let mut view = self.chat_pane.view.get();
        view.focused = !view.focused;
        self.chat_pane.view.set(view);
        if view.focused {
            self.finish_chat_drag(owner, false);
            if self.chat_pane.controls.get().is_some_and(|controls| unsafe { GetCapture() } == controls.splitter) {
                let _ = unsafe { ReleaseCapture() };
            }
        }
        self.refresh_requested_chat_pane(owner);
        self.update_focus_menu(owner);
        self.save_pane_view(owner);
    }

    fn can_change_pane_view(&self, owner: HWND) -> bool {
        !self.file_prompt.get() && !self.tsf_is_composing() && self.drain_tsf(owner, false)
            && !self.tsf_is_composing()
    }

    pub(super) fn restore_chat_pane_view(&self, owner: HWND) {
        if let Some(profile) = self.view_profile.borrow().as_ref() {
            self.observe_chat_pane_view(profile);
        }
        let view = self.chat_pane.saved_view.borrow().as_ref()
            .map_or_else(PaneView::default, |snapshot| PaneView::parse(snapshot.value()));
        self.chat_pane.view.set(view);
        self.refresh_requested_chat_pane(owner);
        self.update_focus_menu(owner);
    }

    pub(super) fn refresh_requested_chat_pane(&self, owner: HWND) {
        let view = self.chat_pane.view.get();
        if view.requested && !view.focused && !self.file_prompt.get() && !self.tsf_is_composing() {
            let _ = self.open_chat_pane(owner);
        }
        self.layout_chat_pane(owner);
    }

    fn update_focus_menu(&self, owner: HWND) {
        let checked = if self.chat_pane.view.get().focused { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { CheckMenuItem(GetMenu(owner), MenuCommand::DocumentFocusView as u32, (MF_BYCOMMAND | checked).0); }
    }

    fn open_chat_pane(&self, owner: HWND) -> std::result::Result<(), Box<dyn std::error::Error>> {
        if self.chat_pane.controls.get().is_some() {
            self.layout_chat_pane(owner);
            return Ok(());
        }
        let session = WorkspaceSession::existing(workspace_session_fixture())?;
        let (workspace, thread) = session.as_ref().and_then(WorkspaceSession::active_chat)
            .ok_or("기록을 볼 업무 채팅을 먼저 선택하세요.")?;
        let chat = workspace.threads().iter().find(|chat| chat.id() == thread)
            .ok_or("선택한 업무에서 해당 채팅을 찾을 수 없습니다.")?;
        let (transcript, _) = crate::workspace_chat_view::recent_transcript(chat);
        let mut text: Vec<_> = format!("{} · {}\r\n\r\n", workspace.name(), chat.title()).encode_utf16().collect();
        text.extend(transcript);
        let width = self.read_chat_setting(WIDTH_FILE).and_then(|value| value.trim().parse::<i32>().ok());
        self.chat_pane.width.set(width.unwrap_or(DEFAULT_WIDTH).clamp(MIN_WIDTH, MAX_WIDTH));
        let controls = Controls::create(owner, self, &text)?;
        self.chat_pane.controls.set(Some(controls));
        self.layout_chat_pane(owner);
        unsafe { SendMessageW(controls.transcript, WM_VSCROLL, Some(WPARAM(SB_BOTTOM.0 as usize)), None); }
        Ok(())
    }

    pub(super) fn close_chat_pane(&self, owner: HWND) {
        if let Some(controls) = self.chat_pane.controls.take() {
            self.finish_chat_drag(owner, false);
            self.return_focus_from_chat(owner, controls);
            unsafe {
                let _ = DestroyWindow(controls.splitter);
                let _ = DestroyWindow(controls.transcript);
            }
            self.layout_chat_pane(owner);
        }
    }

    fn return_focus_from_chat(&self, owner: HWND, controls: Controls) {
        let focus = unsafe { GetFocus() };
        if focus == controls.splitter || focus == controls.transcript {
            let _ = unsafe { SetFocus(Some(owner)) };
        }
    }

    pub(super) fn focused_recovery_chat_transcript(&self, owner: HWND) -> Option<HWND> {
        let transcript = self.chat_pane.transcript_window()?;
        (unsafe { GetFocus() } == transcript && self.is_live_chat_transcript(owner, transcript)).then_some(transcript)
    }

    pub(super) fn restore_recovery_chat_transcript_focus(&self, owner: HWND, previous: Option<HWND>) {
        if let Some(transcript) = previous
            && self.is_live_chat_transcript(owner, transcript) && unsafe { GetFocus() } != transcript
        {
            let _ = unsafe { SetFocus(Some(transcript)) };
        }
    }

    fn is_live_chat_transcript(&self, owner: HWND, transcript: HWND) -> bool {
        self.chat_pane.transcript_window() == Some(transcript) && unsafe {
            GetActiveWindow() == owner && IsChild(owner, transcript).as_bool()
                && IsWindowVisible(transcript).as_bool() && IsWindowEnabled(transcript).as_bool()
        }
    }

    pub(super) fn focus_chat_splitter(&self, owner: HWND) -> bool {
        let Some(controls) = self.chat_pane.controls.get() else { return false };
        if self.file_prompt.get() || self.tsf_is_composing()
            || client_size(owner).and_then(|size| self.chat_pane.extent(size.width, dpi(owner))).is_none()
        {
            return false;
        }
        self.cancel_text_drag(owner);
        let _ = unsafe { SetFocus(Some(controls.splitter)) };
        true
    }

    fn change_chat_width(&self, owner: HWND, width: i32) {
        self.chat_pane.width.set(width.clamp(MIN_WIDTH, MAX_WIDTH));
        self.layout_chat_pane(owner);
    }

    fn chat_width_snapshot(&self) -> Option<ChatPaneWidthSnapshot> {
        let profile = self.view_profile.borrow();
        let Some(profile) = profile.as_ref() else { return Some(ChatPaneWidthSnapshot::default()) };
        let Some(directory) = profile.existing().ok()? else { return Some(ChatPaneWidthSnapshot::default()) };
        ViewPreferencesStore::open(&directory).ok()?.load_chat_pane_width_snapshot().ok()
    }

    fn save_chat_width(&self, owner: HWND, expected: Option<&ChatPaneWidthSnapshot>) {
        let save = || -> std::result::Result<(), Box<dyn std::error::Error>> {
            let profile = self.view_profile.borrow();
            let Some(profile) = profile.as_ref() else { return Ok(()) };
            let store = ViewPreferencesStore::open(&profile.ensure()?)?;
            store.save_chat_pane_width(self.chat_pane.width.get(), expected)?;
            Ok(())
        };
        if let Err(error) = save() {
            self.set_notice(owner, format!("채팅 영역 너비는 현재 창에만 적용했습니다. {error}"));
        }
    }

    fn save_observed_chat_width(&self, owner: HWND, snapshot: Option<&ChatPaneWidthSnapshot>) {
        if let Some(snapshot) = snapshot {
            self.save_chat_width(owner, Some(snapshot));
        } else {
            self.set_notice(owner, "채팅 영역 너비는 현재 창에만 적용했습니다. 저장된 너비를 확인할 수 없습니다.");
        }
    }

    pub(super) fn observe_chat_pane_view(&self, profile: &ProfileDirectory) {
        let snapshot = (|| -> std::result::Result<_, Box<dyn std::error::Error>> {
            let Some(directory) = profile.existing()? else { return Ok(ChatPaneViewSnapshot::default()) };
            Ok(ViewPreferencesStore::open(&directory)?.load_chat_pane_view()?)
        })();
        self.chat_pane.saved_view.replace(snapshot.ok());
    }

    fn save_pane_view(&self, owner: HWND) {
        let save = || -> std::result::Result<(), Box<dyn std::error::Error>> {
            let profile = self.view_profile.borrow();
            let Some(profile) = profile.as_ref() else { return Ok(()) };
            let mut snapshot = self.chat_pane.saved_view.borrow_mut();
            let expected = snapshot.as_ref().ok_or(ViewPreferencesError::CorruptSnapshot)?;
            let store = ViewPreferencesStore::open(&profile.ensure()?)?;
            *snapshot = Some(store.save_chat_pane_view(expected, self.chat_pane.view.get().setting())?);
            Ok(())
        };
        if let Err(error) = save() {
            self.set_notice(owner, format!("채팅 표시 설정은 현재 창에만 적용했습니다. {error}"));
        }
    }

    fn read_chat_setting(&self, file: &str) -> Option<String> {
        let profile = self.view_profile.borrow();
        let path = profile.as_ref()?.existing().ok().flatten()?.join(file);
        std::fs::read_to_string(path).ok()
    }

    fn finish_chat_drag(&self, owner: HWND, commit: bool) {
        let Some(drag) = self.chat_pane.drag.take() else { return };
        let snapshot = self.chat_pane.drag_width_snapshot.take();
        if commit {
            self.save_observed_chat_width(owner, snapshot.as_ref());
        } else {
            self.change_chat_width(owner, drag.saved);
        }
    }
}

impl ChatPane {
    pub(super) fn transcript_window(&self) -> Option<HWND> {
        self.controls.get().map(|controls| controls.transcript)
    }

    fn limits(&self, width: u32, dpi: u32) -> Option<i32> {
        self.layout(width, dpi).right_limit_dip
    }

    fn extent(&self, width: u32, dpi: u32) -> Option<(i32, i32)> {
        let layout = self.layout(width, dpi);
        layout.right_limit_dip?;
        Some((layout.right.end - layout.right.start, layout.right_handle.end - layout.right_handle.start))
    }

    fn layout(&self, width: u32, dpi: u32) -> workspace_layout::WorkspaceLayout {
        let right = (self.controls.get().is_some() || self.history_summary.present()).then(|| self.width.get());
        workspace_layout(width as i32, dpi, self.workspace_button.get().is_some(), right, self.view.get().focused)
    }
}
impl Controls {
    fn create(owner: HWND, state: &WindowState, transcript: &[u16]) -> Result<Self> {
        let make = |class: PCWSTR, label: PCWSTR, style| unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), class, label,
                style | WS_CHILD | WS_TABSTOP, 0, 0, 0, 0, Some(owner), None, None, None)
        };
        let splitter = make(w!("BUTTON"), w!("↔"), Default::default())?;
        let edit = make(w!("EDIT"), PCWSTR(transcript.as_ptr()),
            WS_BORDER | WS_VSCROLL | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32));
        let edit = match edit {
            Ok(edit) => edit,
            Err(error) => {
                unsafe { let _ = DestroyWindow(splitter); }
                return Err(error);
            }
        };
        if unsafe { GetWindowTextLengthW(edit) } as usize != transcript.len() - 1 {
            unsafe {
                let _ = DestroyWindow(edit);
                let _ = DestroyWindow(splitter);
            }
            return Err(Error::new(windows::Win32::Foundation::E_FAIL, "채팅 기록을 화면에 표시할 수 없습니다."));
        }
        for (child, id) in [(splitter, CHAT_SPLITTER_SUBCLASS), (edit, 1)] {
            if !unsafe { SetWindowSubclass(child, Some(pane_proc), id, state as *const WindowState as usize) }.as_bool() {
                unsafe {
                    let _ = DestroyWindow(edit);
                    let _ = DestroyWindow(splitter);
                }
                return Err(Error::from_thread());
            }
        }
        annotate_chat_splitter(splitter, Some(CHAT_SPLITTER_NAME));
        Ok(Self { splitter, transcript: edit })
    }
}

unsafe extern "system" fn pane_proc(
    child: HWND, message: u32, word: WPARAM, parameter: LPARAM, id: usize, data: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        if id == CHAT_SPLITTER_SUBCLASS {
            annotate_chat_splitter(child, None);
        }
        unsafe { let _ = RemoveWindowSubclass(child, Some(pane_proc), id); }
        return unsafe { DefSubclassProc(child, message, word, parameter) };
    }
    // Both children are owned by the Window whose state stays alive through their destruction.
    let state = unsafe { &*(data as *const WindowState) };
    if let (Ok(owner), Some(controls)) = (unsafe { GetParent(child) }, state.chat_pane.controls.get()) {
        if message == WM_MOUSEACTIVATE && (state.file_prompt.get() || state.tsf_is_composing()) {
            return LRESULT(MA_NOACTIVATEANDEAT as isize);
        }
        if message == WM_LBUTTONDOWN && (state.file_prompt.get() || state.tsf_is_composing()) {
            return LRESULT(0);
        }
        if child == controls.splitter && splitter_message(state, owner, child, message, word, parameter) {
            return LRESULT(1);
        }
        let key = word.0 as u16;
        if message == WM_KEYDOWN && key == VK_F6.0 && pressed(VK_CONTROL.0) && pressed(VK_SHIFT.0) {
            unsafe { SendMessageW(owner, message, Some(word), Some(parameter)); }
            return LRESULT(1);
        }
        if message == WM_KEYDOWN && key == VK_TAB.0 && pressed(VK_CONTROL.0) {
            unsafe {
                let _ = SetFocus(Some(owner));
                SendMessageW(owner, message, Some(word), Some(parameter));
            }
            return LRESULT(1);
        }
        if message == WM_KEYDOWN && (key == VK_F6.0 || key == VK_ESCAPE.0 || key == VK_TAB.0) {
            let target = if child == controls.splitter && key == VK_TAB.0 {
                controls.transcript
            } else if child == controls.transcript && key != VK_ESCAPE.0 {
                controls.splitter
            } else {
                owner
            };
            let _ = unsafe { SetFocus(Some(target)) };
            return LRESULT(1);
        }
    }
    unsafe { DefSubclassProc(child, message, word, parameter) }
}

fn splitter_message(
    state: &WindowState, owner: HWND, child: HWND, message: u32, word: WPARAM, parameter: LPARAM,
) -> bool {
    let pane = &state.chat_pane;
    let scale_dpi = dpi(owner);
    let limits = || client_size(owner).and_then(|size| pane.limits(size.width, scale_dpi));
    let screen_x = || {
        let mut point = POINT { x: parameter.0 as i16 as i32, y: 0 };
        unsafe { ClientToScreen(child, &mut point) }.as_bool().then_some(point.x)
    };
    match message {
        WM_SETCURSOR => {
            if let Ok(cursor) = unsafe { LoadCursorW(None, IDC_SIZEWE) } {
                unsafe { SetCursor(Some(cursor)); }
            }
            true
        }
        WM_LBUTTONDOWN => {
            if let (Some(limit), Some(start)) = (limits(), screen_x()) {
                let _ = unsafe { SetFocus(Some(child)) };
                let saved = pane.width.get();
                pane.drag_width_snapshot.replace(state.chat_width_snapshot());
                pane.drag.set(Some(Drag { start, width: saved.min(limit), saved }));
                unsafe { SetCapture(child); }
            }
            true
        }
        WM_MOUSEMOVE | WM_LBUTTONUP if pane.drag.get().is_some() => {
            if let (Some(drag), Some(x), Some(limit)) = (pane.drag.get(), screen_x(), limits()) {
                if x != drag.start {
                    state.change_chat_width(owner, (drag.width + unscale(drag.start - x, scale_dpi)).min(limit));
                } else {
                    state.change_chat_width(owner, drag.saved);
                }
            }
            if message == WM_LBUTTONUP {
                state.finish_chat_drag(owner, true);
                let _ = unsafe { ReleaseCapture() };
            }
            true
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => {
            state.finish_chat_drag(owner, false);
            if message == WM_CANCELMODE && unsafe { GetCapture() } == child {
                let _ = unsafe { ReleaseCapture() };
            }
            true
        }
        WM_LBUTTONDBLCLK => {
            state.change_chat_width(owner, DEFAULT_WIDTH);
            state.save_chat_width(owner, None);
            true
        }
        WM_KEYDOWN => {
            let key = word.0 as u16;
            if key == VK_ESCAPE.0 && pane.drag.get().is_some() {
                state.finish_chat_drag(owner, false);
                let _ = unsafe { ReleaseCapture() };
                return true;
            }
            let Some(limit) = limits() else { return false };
            let current = pane.width.get().min(limit);
            let step = if pressed(VK_SHIFT.0) { 40 } else { 10 };
            let width = match key {
                key if key == VK_LEFT.0 => (current + step).min(limit),
                key if key == VK_RIGHT.0 => current - step,
                key if key == VK_HOME.0 => MIN_WIDTH,
                key if key == VK_END.0 => limit,
                key if key == VK_RETURN.0 => DEFAULT_WIDTH,
                _ => return false,
            };
            let reset = key == VK_RETURN.0;
            let expected = if reset { None } else { state.chat_width_snapshot() };
            state.change_chat_width(owner, width);
            if reset {
                state.save_chat_width(owner, None);
            } else {
                state.save_observed_chat_width(owner, expected.as_ref());
            }
            true
        }
        WM_CHAR => true,
        _ => false,
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::{DocumentFormat, Paragraph, ReplaceText, TextRange};
    use jueony_editor_native::workspaces::WorkspaceCommand;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, SetKeyboardState};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, GetWindowTextW, IsWindowVisible};

    fn accessible_client(hwnd: HWND) -> (String, i32, i32) {
        use windows::core::Interface;
        use windows::Win32::{
            System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_I4, VariantToInt32},
            UI::Accessibility::{AccessibleObjectFromWindow, IAccessible},
        };
        let _apartment = crate::file_dialog::DialogApartment::enter().unwrap();
        let mut raw = std::ptr::null_mut();
        let child = VARIANT { Anonymous: VARIANT_0 { Anonymous: std::mem::ManuallyDrop::new(VARIANT_0_0 {
            vt: VT_I4, Anonymous: VARIANT_0_0_0 { lVal: 0 }, ..Default::default()
        }) } };
        unsafe {
            AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw).unwrap();
            assert!(!raw.is_null());
            let accessible = IAccessible::from_raw(raw);
            let name = accessible.get_accName(&child).unwrap_or_default().to_string();
            let role = VariantToInt32(&accessible.get_accRole(&child).unwrap()).unwrap();
            let state = VariantToInt32(&accessible.get_accState(&child).unwrap()).unwrap();
            (name, role, state)
        }
    }

    #[test]
    fn native_workspace_pane_keeps_document_coordinates_aligned() {
        window_tabs_test::on_worker_desktop("native_workspace_pane_keeps_document_coordinates_aligned", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
            let window = Window::create().unwrap();
            let owner = window.hwnd;
            let state = &window.state;
            resize(owner, 1050);
            state.enable_document_tabs(owner).unwrap();
            unsafe {
                let _ = ShowWindow(owner, SW_SHOW);
                let _ = SetFocus(Some(owner));
                SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::WorkspaceNavigationPane as usize)), None);
            }
            let left = state.document_client_left(owner);
            assert_eq!(left, scale(240, dpi(owner)));
            let layout = state.chat_pane.layout(client_size(owner).unwrap().width, dpi(owner));
            assert_eq!(layout.document.start, left);
            assert!(state.update_pointer(owner, LPARAM(2 | (100 << 16)), |_, _, _| Some(())).is_none());
            let (width, height) = state.document_viewport(owner).unwrap();
            let page = state.view.get().page(width, height, state.preview.borrow().sheet());
            let ratio = dpi(owner) as f32 / 96.0;
            let x = left + (((page.left + page.right) / 2.0) * ratio) as i32;
            let y = state.tab_height.get() as i32 + (((page.top + page.bottom) / 2.0) * ratio) as i32;
            let position = LPARAM(((y as u16 as isize) << 16) | x as u16 as isize);
            let hit = state.update_pointer(owner, position, |_, x, y| Some((x, y))).unwrap();
            let sheet = state.preview.borrow().sheet();
            assert!((hit.0 - f64::from(sheet.width) / 2.0).abs() < 5.0);
            assert!((hit.1 - f64::from(sheet.height) / 2.0).abs() < 5.0);
            window.draw_initial_frame().unwrap();
            let mut origin = POINT::default();
            assert!(unsafe { ClientToScreen(owner, &mut origin) }.as_bool());
            let viewport = state.tsf.borrow().as_ref().unwrap().geometry_snapshot().0.unwrap();
            assert_eq!(viewport.left, origin.x + left);
            let proxy = state.accessibility.borrow().as_ref().unwrap().hwnd();
            let mut rect = RECT::default();
            unsafe { GetWindowRect(proxy, &mut rect).unwrap() };
            assert_eq!(rect.left, origin.x + left + 1);
            resize(owner, 450);
            assert_eq!(state.document_client_left(owner), 0);
            resize(owner, 1050);
            assert_eq!(state.document_client_left(owner), left);
            focus_menu(owner);
            assert_eq!(state.document_client_left(owner), 0);
            focus_menu(owner);
            assert_eq!(state.document_client_left(owner), left);
            crate::profile_directory::MACRO_TEST_PROFILE.replace(None);
        });
    }

    const PROFILE: &str = "JUEONY_G013_RESTART_PROFILE";
    const CASE: &str = "native_chat_pane_width_keyboard_mouse_and_restart";
    const RESTART: &str = "native_chat_pane_width_restart_probe";
    const FOCUS_PROFILE: &str = "JUEONY_G015_RESTART_PROFILE";
    const FOCUS_CASE: &str = "native_document_focus_view_preserves_both_formats_and_restarts";
    const FOCUS_RESTART: &str = "native_document_focus_view_restart_probe";

    fn key(window: HWND, key: u16) {
        unsafe { SendMessageW(window, WM_KEYDOWN, Some(WPARAM(key.into())), Some(LPARAM(1))); }
    }

    fn menu(owner: HWND) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::WorkspaceChatPane as usize)), None); }
    }

    fn focus_menu(owner: HWND) {
        unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::DocumentFocusView as usize)), None); }
    }

    fn focus_shortcut(window: HWND) {
        let mut saved = [0; 256];
        unsafe {
            GetKeyboardState(&mut saved).unwrap();
            let mut pressed = saved;
            pressed[VK_CONTROL.0 as usize] = 0x80;
            pressed[VK_SHIFT.0 as usize] = 0x80;
            SetKeyboardState(&pressed).unwrap();
            key(window, VK_F6.0);
            SetKeyboardState(&saved).unwrap();
        }
    }

    fn focused_menu(owner: HWND) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::GetMenuState;
        let state = unsafe { GetMenuState(GetMenu(owner), MenuCommand::DocumentFocusView as u32, MF_BYCOMMAND) };
        assert_ne!(state, u32::MAX);
        state & MF_CHECKED.0 != 0
    }

    fn resize(owner: HWND, width: i32) {
        let dpi = dpi(owner);
        unsafe {
            SetWindowPos(owner, None, 0, 0, scale(width, dpi), scale(740, dpi), SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
        }
    }

    fn send_current_dpi(owner: HWND) {
        use windows::Win32::UI::WindowsAndMessaging::WM_DPICHANGED;
        let mut suggested = RECT::default();
        unsafe { GetWindowRect(owner, &mut suggested).unwrap(); }
        let dpi = dpi(owner) as usize;
        unsafe {
            SendMessageW(owner, WM_DPICHANGED, Some(WPARAM(dpi | (dpi << 16))),
                Some(LPARAM(&suggested as *const RECT as isize)));
        }
    }

    #[test]
    fn n023_narrow_dpi_releases_hidden_chat_splitter_capture() {
        window_tabs_test::on_worker_desktop("n023_narrow_dpi_releases_hidden_chat_splitter_capture", || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
            let workspace = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            WorkspaceStore::open(&workspace).unwrap()
                .apply(WorkspaceCommand::CreateWorkspace { name: "합성 좁은 창".into() }).unwrap();
            let active_chat = || {
                WorkspaceSession::existing(workspace_session_fixture())
                    .map(|session| session.and_then(|session| {
                        session.active_chat().map(|(workspace, thread)| (workspace.id(), thread))
                    }))
            };
            assert!(matches!(active_chat(), Ok(Some(_))), "chat menu has no active synthetic chat: {:?}", active_chat());
            let width_file = profile.ensure().unwrap().join(WIDTH_FILE);
            std::fs::write(&width_file, b"360\n").unwrap();
            let window = Window::create().unwrap();
            let (owner, state) = (window.hwnd, &window.state);
            state.load_view_profile(profile);
            unsafe {
                let _ = ShowWindow(owner, SW_SHOW);
                let _ = SetActiveWindow(owner);
                let _ = SetFocus(Some(owner));
            }
            resize(owner, 1100);
            unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::WorkspaceNavigationPane as usize)), None); }
            menu(owner);
            let splitter = state.chat_pane.controls.get().unwrap_or_else(|| {
                panic!("chat menu created no controls: chat={:?}, view={}, notice={:?}, viewport_px={:?}, dpi={}, prompt={}, composing={}",
                    active_chat(), state.chat_pane.view.get().setting(), state.preview.borrow().notice(),
                    client_size(owner).map(|size| size.width), dpi(owner), state.file_prompt.get(), state.tsf_is_composing());
            }).splitter;
            let tree = state.chat_pane.work_tree.borrow().as_ref().unwrap().hwnd();
            use windows::Win32::UI::{
                Accessibility::{ROLE_SYSTEM_OUTLINE, ROLE_SYSTEM_PUSHBUTTON},
                WindowsAndMessaging::STATE_SYSTEM_FOCUSED,
            };
            assert_eq!(accessible_client(tree).1, ROLE_SYSTEM_OUTLINE as i32);
            let version = state.preview.borrow().document_version();
            for dpi in [96, 144, 192] {
                TEST_WINDOW_DPI.set(Some((owner, dpi)));
                resize(owner, 1100);
                send_current_dpi(owner);
                assert!(state.document_client_left(owner) > 0);
                assert!(unsafe { IsWindowVisible(splitter) }.as_bool());
                key(owner, VK_F6.0);
                assert_eq!(unsafe { GetFocus() }, splitter);
                let (name, role, flags) = accessible_client(splitter);
                assert_eq!(name, "AI 채팅 영역 너비 조절");
                assert_eq!(role, ROLE_SYSTEM_PUSHBUTTON as i32);
                // The worker desktop is not the input desktop. The stock MSAA
                // proxy need not report foreground focus there.
                let tree_flags = accessible_client(tree).2;
                println!("N023 {dpi} DPI: Win32 focus on splitter; MSAA focused splitter={}, tree={}",
                    flags & STATE_SYSTEM_FOCUSED as i32 != 0, tree_flags & STATE_SYSTEM_FOCUSED as i32 != 0);
                let send = |message, x: i16| unsafe {
                    SendMessageW(splitter, message, Some(WPARAM(1)), Some(LPARAM(x as u16 as isize)));
                };
                send(WM_LBUTTONDOWN, 12);
                assert_eq!(unsafe { GetCapture() }, splitter);
                send(WM_MOUSEMOVE, 12 - scale(40, dpi) as i16);
                assert!(state.chat_pane.width.get() > 360);
                resize(owner, 700);
                assert!(state.document_client_left(owner) > 0);
                assert!(!unsafe { IsWindowVisible(splitter) }.as_bool());
                assert_ne!(unsafe { GetCapture() }, splitter);
                assert_eq!(unsafe { GetFocus() }, owner);
                assert!(state.chat_pane.drag.get().is_none());
                send(WM_LBUTTONUP, 12);
                assert_eq!(std::fs::read(&width_file).unwrap(), b"360\n");
                resize(owner, 1100);
                assert!(unsafe { IsWindowVisible(splitter) }.as_bool());
                assert_eq!(state.chat_pane.width.get(), 360);
                key(owner, VK_F6.0);
                assert_eq!(unsafe { GetFocus() }, splitter);
                key(splitter, VK_ESCAPE.0);
                assert_eq!(unsafe { GetFocus() }, owner);
                assert_eq!(state.preview.borrow().document_version(), version);
            }
            TEST_WINDOW_DPI.take();
            drop(window);
            crate::profile_directory::MACRO_TEST_PROFILE.take();
        });
    }

    #[test]
    fn native_chat_pane_width_stale_drag_reproduction() {
        window_tabs_test::on_test_desktop("R08StaleDrag", |desktop| {
            use windows::Win32::Foundation::HANDLE;
            windows::core::link!("user32.dll" "system" fn SetThreadDesktop(desktop: HANDLE) -> windows::core::BOOL);
            assert!(unsafe { SetThreadDesktop(HANDLE(desktop as _)) }.as_bool());
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path();
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(root.to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
            let workspaces = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            WorkspaceStore::open(&workspaces).unwrap()
                .apply(WorkspaceCommand::CreateWorkspace { name: "합성 너비 검사" }).unwrap();
            let path = profile.ensure().unwrap().join(WIDTH_FILE);
            std::fs::write(&path, b"360\n").unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.load_view_profile(profile);
            resize(owner, 1050);
            unsafe {
                let _ = ShowWindow(owner, SW_SHOW);
                let _ = SetActiveWindow(owner);
                let _ = SetFocus(Some(owner));
            }
            menu(owner);
            let splitter = state.chat_pane.controls.get().unwrap().splitter;
            let send = |message, x: i16| unsafe {
                SendMessageW(splitter, message, Some(WPARAM(1)), Some(LPARAM(x as u16 as isize)));
            };
            send(WM_LBUTTONDOWN, 12);
            assert_eq!(unsafe { GetCapture() }, splitter);
            send(WM_MOUSEMOVE, 12 - scale(70, dpi(owner)) as i16);
            assert!(state.chat_pane.width.get() > 360);
            let mut stage = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
            stage.write_all(b"310\n").unwrap();
            stage.as_file().sync_all().unwrap();
            stage.persist(&path).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), b"310\n");

            send(WM_LBUTTONUP, 12);
            let local = state.chat_pane.width.get();
            let saved = std::fs::read_to_string(&path).unwrap();
            assert!(local > 360);
            println!("R08 HWND: peer width 310, delayed local release {local}, durable width {}", saved.trim());
            assert_eq!(saved, "310\n", "a stale mouse capture replaced a newer durable width");
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("현재 창에만"));

            send(WM_LBUTTONDOWN, 12);
            send(WM_MOUSEMOVE, 12 - scale(20, dpi(owner)) as i16);
            key(splitter, VK_ESCAPE.0);
            assert_eq!(state.chat_pane.width.get(), local);
            assert_eq!(std::fs::read(&path).unwrap(), b"310\n");

            std::fs::write(&path, b"damaged\xff").unwrap();
            send(WM_LBUTTONDOWN, 12);
            send(WM_LBUTTONUP, 12);
            assert_eq!(std::fs::read(&path).unwrap(), b"damaged\xff");
            key(splitter, VK_HOME.0);
            assert_eq!(state.chat_pane.width.get(), MIN_WIDTH);
            assert_eq!(std::fs::read(&path).unwrap(), b"damaged\xff");
            assert!(state.preview.borrow().notice().unwrap_or_default().contains("현재 창에만"));
            key(splitter, VK_LEFT.0);
            assert!(state.chat_pane.width.get() > MIN_WIDTH);
            assert_eq!(std::fs::read(&path).unwrap(), b"damaged\xff");
            key(splitter, VK_RETURN.0);
            assert_eq!(std::fs::read(&path).unwrap(), b"360\n");
        });
    }

    #[test]
    fn native_chat_pane_width_keyboard_mouse_and_restart() {
        window_tabs_test::on_worker_desktop(CASE, || {
            let scratch = tempfile::tempdir().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(scratch.path().to_owned()));
            let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            let mut store = WorkspaceStore::open(&workspaces).unwrap();
            store.apply(WorkspaceCommand::CreateWorkspace { name: "격리 너비 검수" }).unwrap();
            let workspace_snapshot = workspaces.join("workspaces.json");
            let workspace_bytes = std::fs::read(&workspace_snapshot).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
            state.enable_document_tabs(owner).unwrap();
            resize(owner, 1050);
            unsafe {
                let _ = ShowWindow(owner, SW_SHOW);
                let _ = SetActiveWindow(owner);
                let _ = SetFocus(Some(owner));
            }
            let version = state.preview.borrow().page_with_version().unwrap().0;
            let tab = state.active_document_tab();
            assert!(state.create_document_tab(owner, None));
            let other_tab = state.active_document_tab();
            assert_ne!(tab, other_tab);
            window_tabs_test::shortcut(state, owner, VK_TAB.0, true, false);
            assert_eq!(state.active_document_tab(), tab);
            let full = client_size(owner).unwrap().width;

            menu(owner);
            let controls = state.chat_pane.controls.get().unwrap();
            assert_eq!(unsafe { GetFocus() }, controls.splitter);
            let mut transcript = [0; 128];
            let length = unsafe { GetWindowTextW(controls.transcript, &mut transcript) };
            assert!(String::from_utf16_lossy(&transcript[..length as usize]).contains("격리 너비 검수"));
            let mut rect = RECT::default();
            unsafe { GetWindowRect(controls.transcript, &mut rect).unwrap(); }
            assert_eq!(rect.right - rect.left, scale(DEFAULT_WIDTH, dpi(owner)));
            assert!(state.document_client_size(owner).unwrap().width < full);
            window.draw_initial_frame().unwrap();
            key(controls.splitter, VK_LEFT.0);
            assert_eq!(state.chat_pane.width.get(), DEFAULT_WIDTH + 10);
            key(controls.splitter, VK_HOME.0);
            assert_eq!(state.chat_pane.width.get(), MIN_WIDTH);
            key(controls.splitter, VK_END.0);
            assert!(state.chat_pane.width.get() > DEFAULT_WIDTH);
            key(controls.splitter, VK_RETURN.0);
            assert_eq!(state.chat_pane.width.get(), DEFAULT_WIDTH);

            let drag = |message, x: i16| unsafe {
                SendMessageW(controls.splitter, message, Some(WPARAM(1)), Some(LPARAM(x as u16 as isize)));
            };
            let delta = scale(70, dpi(owner)) as i16;
            drag(WM_LBUTTONDOWN, 12);
            assert_eq!(unsafe { GetCapture() }, controls.splitter);
            drag(WM_MOUSEMOVE, 12 - delta);
            assert!(state.chat_pane.width.get() > DEFAULT_WIDTH);
            key(controls.splitter, VK_ESCAPE.0);
            assert_eq!(state.chat_pane.width.get(), DEFAULT_WIDTH);
            drag(WM_LBUTTONDOWN, 12);
            drag(WM_MOUSEMOVE, 12 - delta);
            drag(WM_LBUTTONUP, 12);
            let desired = state.chat_pane.width.get();
            assert!(desired > DEFAULT_WIDTH);
            let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap().existing().unwrap().unwrap();
            assert_eq!(std::fs::read_to_string(profile.join(WIDTH_FILE)).unwrap().trim(), desired.to_string());

            resize(owner, 430);
            send_current_dpi(owner);
            assert!(!unsafe { IsWindowVisible(controls.splitter).as_bool() });
            assert_eq!(state.document_client_size(owner).unwrap().width, client_size(owner).unwrap().width);
            resize(owner, 1050);
            assert!(unsafe { IsWindowVisible(controls.splitter).as_bool() });
            assert_eq!(state.chat_pane.width.get(), desired);
            assert_eq!(unsafe { GetFocus() }, owner);
            send_current_dpi(owner);
            assert!(state.focus_chat_splitter(owner));
            focus_menu(owner);
            assert!(focused_menu(owner));
            assert_eq!(unsafe { GetFocus() }, owner);
            assert_eq!(state.document_client_size(owner).unwrap().width, client_size(owner).unwrap().width);
            send_current_dpi(owner);
            focus_menu(owner);
            assert!(!focused_menu(owner));
            assert_eq!(unsafe { GetFocus() }, owner);
            unsafe { GetWindowRect(controls.transcript, &mut rect).unwrap(); }
            assert_eq!(rect.right - rect.left, scale(desired, dpi(owner)));
            key(owner, VK_F6.0);
            assert_eq!(unsafe { GetFocus() }, controls.splitter);
            let mut keyboard = [0; 256];
            unsafe {
                GetKeyboardState(&mut keyboard).unwrap();
                let mut control = keyboard;
                control[VK_CONTROL.0 as usize] = 0x80;
                SetKeyboardState(&control).unwrap();
                key(controls.splitter, VK_TAB.0);
                SetKeyboardState(&keyboard).unwrap();
            }
            assert_eq!(state.active_document_tab(), other_tab);
            window_tabs_test::shortcut(state, owner, VK_TAB.0, true, true);
            assert_eq!(state.active_document_tab(), tab);
            key(owner, VK_F6.0);
            key(controls.splitter, VK_TAB.0);
            assert_eq!(unsafe { GetFocus() }, controls.transcript);
            key(controls.transcript, VK_ESCAPE.0);
            assert_eq!(unsafe { GetFocus() }, owner);
            state.file_prompt.set(true);
            key(owner, VK_F6.0);
            assert_eq!(unsafe { GetFocus() }, owner);
            state.file_prompt.set(false);
            assert_eq!(state.active_document_tab(), tab);
            assert_eq!(state.preview.borrow().page_with_version().unwrap().0, version);
            assert!(!state.preview.borrow().has_unsaved_changes());
            menu(owner);
            assert!(state.chat_pane.controls.get().is_none());
            drop(window);

            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([RESTART, "--test-threads=1", "--nocapture"])
                .env(PROFILE, scratch.path())
                .env("JUEONY_G013_RESTART_WIDTH", desired.to_string())
                .output().unwrap();
            let output = String::from_utf8_lossy(&child.stdout);
            assert!(child.status.success() && output.contains("1 passed"),
                "{output} {}", String::from_utf8_lossy(&child.stderr));
            assert_eq!(std::fs::read(workspace_snapshot).unwrap(), workspace_bytes);
        });
    }

    #[test]
    fn native_chat_pane_width_restart_probe() {
        if std::env::var_os(PROFILE).is_none() {
            return;
        }
        window_tabs_test::on_worker_desktop(RESTART, || {
            let root = PathBuf::from(std::env::var_os(PROFILE).unwrap());
            let desired: i32 = std::env::var("JUEONY_G013_RESTART_WIDTH").unwrap().parse().unwrap();
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(root));
            let window = Window::create().unwrap();
            window.state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
            resize(window.hwnd, 1050);
            unsafe { let _ = ShowWindow(window.hwnd, SW_SHOW); }
            menu(window.hwnd);
            let controls = window.state.chat_pane.controls.get().unwrap();
            let mut rect = RECT::default();
            unsafe { GetWindowRect(controls.transcript, &mut rect).unwrap(); }
            assert_eq!(rect.right - rect.left, scale(desired, dpi(window.hwnd)));
            unsafe { SendMessageW(controls.splitter, WM_LBUTTONDBLCLK, Some(WPARAM(1)), Some(LPARAM(12))); }
            assert_eq!(window.state.chat_pane.width.get(), DEFAULT_WIDTH);
        });
    }

    #[test]
    fn native_document_focus_view_preserves_both_formats_and_restarts() {
        window_tabs_test::on_worker_desktop(FOCUS_CASE, || {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path();
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(root.to_owned()));
            let workspaces = ProfileDirectory::for_current_user(ProfileArea::Workspaces).unwrap().ensure().unwrap();
            WorkspaceStore::open(&workspaces).unwrap()
                .apply(WorkspaceCommand::CreateWorkspace { name: "집중 보기 합성 업무" }).unwrap();
            let mut editor = jueony_editor_native::open();
            let blank = editor.create_document().unwrap();
            let version = editor.replace_text(ReplaceText {
                version: blank, range: TextRange { paragraph: Paragraph { section: 0, index: 0 }, bytes: 0..0 },
                replacement: "본문 가😀나다",
            }).unwrap();
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
            state.enable_document_tabs(owner).unwrap();
            resize(owner, 1050);
            unsafe {
                let _ = ShowWindow(owner, SW_SHOW);
                let _ = SetActiveWindow(owner);
                let _ = SetFocus(Some(owner));
            }
            let files = [(DocumentFormat::Hwp, "focus.hwp"), (DocumentFormat::Hwpx, "focus.hwpx")]
                .map(|(format, name)| {
                    let path = root.join(name);
                    let bytes = editor.encode_document(version, format).unwrap();
                    std::fs::write(&path, &bytes).unwrap();
                    (path, bytes)
                });
            state.open_document_path(owner, files[0].0.clone());
            assert!(state.create_document_tab(owner, Some(files[1].0.clone())));
            let full = client_size(owner).unwrap().width;
            menu(owner);
            let controls = state.chat_pane.controls.get().unwrap();
            key(controls.splitter, VK_LEFT.0);
            let width = state.chat_pane.width.get();
            assert_eq!(width, DEFAULT_WIDTH + 10);
            let tsf_width = || {
                window.draw_initial_frame().unwrap();
                let viewport = state.tsf.borrow().as_ref().unwrap().geometry_snapshot().0.unwrap();
                (viewport.right - viewport.left) as u32
            };
            for _ in 0..2 {
                let tab = state.active_document_tab();
                unsafe { let _ = SetFocus(Some(owner)); }
                key(owner, VK_RIGHT.0);
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                let before = (snapshot.version, snapshot.paragraph, snapshot.caret);
                drop(preview);
                assert!(state.focus_chat_splitter(owner));
                focus_shortcut(controls.splitter);
                assert!(focused_menu(owner));
                assert_eq!(state.document_client_size(owner).unwrap().width, full);
                assert_eq!(tsf_width(), full);
                assert_eq!(unsafe { GetFocus() }, owner);
                assert!(!unsafe { IsWindowVisible(controls.transcript).as_bool() });
                state.file_prompt.set(true);
                focus_shortcut(owner);
                assert!(focused_menu(owner));
                state.file_prompt.set(false);
                focus_menu(owner);
                assert!(!focused_menu(owner));
                assert_eq!(unsafe { GetFocus() }, owner);
                assert!(unsafe { IsWindowVisible(controls.transcript).as_bool() });
                assert_eq!(tsf_width(), state.document_client_size(owner).unwrap().width);
                assert_eq!(state.chat_pane.width.get(), width);
                assert_eq!(state.active_document_tab(), tab);
                let preview = state.preview.borrow();
                let snapshot = preview.text_snapshot().unwrap();
                assert_eq!((snapshot.version, snapshot.paragraph, snapshot.caret), before);
                assert!(!preview.has_unsaved_changes());
                drop(preview);
                window.draw_initial_frame().unwrap();
                window_tabs_test::shortcut(state, owner, VK_TAB.0, true, false);
                assert_ne!(state.active_document_tab(), tab);
            }
            focus_menu(owner);
            assert!(focused_menu(owner));
            drop(window);

            for expected in ["focus-and-restore", "shown"] {
                let child = std::process::Command::new(std::env::current_exe().unwrap())
                    .args([FOCUS_RESTART, "--test-threads=1", "--nocapture"])
                    .env(FOCUS_PROFILE, root)
                    .env("JUEONY_G015_RESTART_EXPECTED", expected)
                    .output().unwrap();
                let output = String::from_utf8_lossy(&child.stdout);
                assert!(child.status.success() && output.contains("1 passed"),
                    "{output} {}", String::from_utf8_lossy(&child.stderr));
            }
            for (path, bytes) in files {
                assert_eq!(std::fs::read(path).unwrap(), bytes);
            }
        });
    }

    #[test]
    fn native_document_focus_view_restart_probe() {
        if std::env::var_os(FOCUS_PROFILE).is_none() {
            return;
        }
        window_tabs_test::on_worker_desktop(FOCUS_RESTART, || {
            let root = PathBuf::from(std::env::var_os(FOCUS_PROFILE).unwrap());
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(root.clone()));
            let window = Window::create().unwrap();
            let owner = window.hwnd;
            let state = &window.state;
            state.load_view_profile(ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap());
            resize(owner, 1050);
            unsafe {
                let _ = ShowWindow(owner, SW_SHOW);
                let _ = SetActiveWindow(owner);
                let _ = SetFocus(Some(owner));
            }
            state.open_document_path(owner, root.join("focus.hwp"));
            state.restore_chat_pane_view(owner);
            let expected = std::env::var("JUEONY_G015_RESTART_EXPECTED").unwrap();
            assert_eq!(state.chat_pane.view.get().setting(), expected);
            assert_eq!(unsafe { GetFocus() }, owner);
            if expected == "focus-and-restore" {
                assert!(focused_menu(owner));
                assert!(state.chat_pane.controls.get().is_none());
                focus_menu(owner);
            }
            assert!(!focused_menu(owner));
            let controls = state.chat_pane.controls.get().unwrap();
            let mut rect = RECT::default();
            unsafe { GetWindowRect(controls.transcript, &mut rect).unwrap(); }
            assert_eq!(rect.right - rect.left, scale(DEFAULT_WIDTH + 10, dpi(owner)));
            assert_eq!(unsafe { GetFocus() }, owner);
        });
    }

    #[test]
    fn native_chat_pane_view_rejects_older_window_and_preserves_corruption() {
        window_tabs_test::on_worker_desktop("native_chat_pane_view_rejects_older_window_and_preserves_corruption", || {
            const PEER_PROFILE: &str = "JUEONY_TEST_CHAT_VIEW_PEER_PROFILE";
            if let Some(root) = std::env::var_os(PEER_PROFILE) {
                let profile = ProfileDirectory::from_local_app_data(std::path::Path::new(&root), ProfileArea::ViewPreferences).unwrap();
                let peer = Window::create().unwrap();
                peer.state.load_view_profile(profile);
                peer.state.restore_chat_pane_view(peer.hwnd);
                assert!(focused_menu(peer.hwnd));
                focus_menu(peer.hwnd);
                assert!(!focused_menu(peer.hwnd));
                return;
            }
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let older = Window::create().unwrap();
            older.state.load_view_profile(profile.clone());
            older.state.restore_chat_pane_view(older.hwnd);
            assert!(profile.existing().unwrap().is_none());
            focus_menu(older.hwnd);
            let path = profile.existing().unwrap().unwrap().join(VIEW_FILE);
            assert_eq!(std::fs::read(&path).unwrap(), b"focus\n");

            // Each process owns its registered Win32 window class.
            let peer = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["native_chat_pane_view_rejects_older_window_and_preserves_corruption", "--test-threads=1", "--nocapture"])
                .env(PEER_PROFILE, scratch.path()).output().unwrap();
            assert!(peer.status.success(), "{:?}", String::from_utf8_lossy(&peer.stderr));
            assert_eq!(std::fs::read(&path).unwrap(), b"hidden\n");

            focus_menu(older.hwnd);
            focus_menu(older.hwnd);
            assert!(focused_menu(older.hwnd));
            assert_eq!(std::fs::read(&path).unwrap(), b"hidden\n");
            assert!(older.state.preview.borrow().notice().unwrap_or_default().contains("현재 창에만"));

            std::fs::write(&path, b"damaged\xff").unwrap();
            older.state.restore_chat_pane_view(older.hwnd);
            assert!(!focused_menu(older.hwnd));
            focus_menu(older.hwnd);
            assert!(focused_menu(older.hwnd));
            assert_eq!(std::fs::read(&path).unwrap(), b"damaged\xff");
            assert!(older.state.preview.borrow().notice().unwrap_or_default().contains("현재 창에만"));
        });
    }

    #[test]
    fn g111_tab_close_does_not_publish_zoom_after_a_workspace_switch() {
        use jueony_editor_native::view_preferences::{ViewPreferences, ViewPreferencesStore};

        window_tabs_test::on_worker_desktop("g111_tab_close_does_not_publish_zoom_after_a_workspace_switch", || {
            let scratch = tempfile::tempdir().unwrap();
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let settings = profile.ensure().unwrap();
            let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut workspaces = WorkspaceStore::open(&directory).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "첫 업무".into() }).unwrap();
            let first = workspaces.state().active_workspace().unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "둘째 업무".into() }).unwrap();
            let second = workspaces.state().active_workspace().unwrap();
            let switch = |workspaces: &mut WorkspaceStore, workspace| {
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            };
            switch(&mut workspaces, first);
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.load_view_profile(profile);
            state.enable_document_tabs(owner).unwrap();
            resize(owner, 1050);
            let bytes = include_bytes!("../tests/fixtures/win32-point-memo.hwpx");
            let paths = ["first", "second"].map(|folder| {
                let folder = scratch.path().join(folder);
                std::fs::create_dir(&folder).unwrap();
                let path = folder.join("source.hwpx");
                std::fs::write(&path, bytes).unwrap();
                path
            });
            let store = |workspace, path: &std::path::Path| {
                ViewPreferencesStore::open_document(&settings, workspace, &path.canonicalize().unwrap()).unwrap()
            };
            for (index, (path, view)) in paths.iter().zip([ViewPreferences::FitWidth, ViewPreferences::ActualSize]).enumerate() {
                if index == 1 {
                    unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::NewTab as usize)), None); }
                }
                state.open_document_path(owner, path.clone());
                state.view.set(crate::page::View::from_preference(view));
                state.persist_document_view();
                assert_eq!(store(first, path).load().unwrap().document_state().unwrap().view, view);
            }
            switch(&mut workspaces, second);
            state.view.set(crate::page::View::from_preference(ViewPreferences::FitPage));
            unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
            assert_eq!(state.preview.borrow().file_path(), Some(paths[0].as_path()));
            assert_eq!(store(first, &paths[1]).load().unwrap().document_state().unwrap().view, ViewPreferences::ActualSize);
            assert!(store(second, &paths[1]).load().unwrap().document_state().is_none());

            switch(&mut workspaces, first);
            unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::NewTab as usize)), None); }
            state.open_document_path(owner, paths[1].clone());
            assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
            state.view.set(crate::page::View::from_preference(ViewPreferences::FitPage));
            unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::CloseTab as usize)), None); }
            assert_eq!(store(first, &paths[1]).load().unwrap().document_state().unwrap().view, ViewPreferences::FitPage);
            assert_eq!(store(first, &paths[0]).load().unwrap().document_state().unwrap().view, ViewPreferences::FitWidth);
            for path in paths { assert_eq!(std::fs::read(path).unwrap(), bytes.as_slice()); }
        });
    }

    #[test]
    fn native_document_focus_view_keeps_workspace_views_and_pdf_separate() {
        use jueony_editor_native::view_preferences::{ViewPreferences, ViewPreferencesStore, ZoomPercent};

        window_tabs_test::on_worker_desktop("native_document_focus_view_keeps_workspace_views_and_pdf_separate", || {
            let scratch = tempfile::tempdir().unwrap();
            let root = scratch.path();
            crate::profile_directory::MACRO_TEST_PROFILE.replace(Some(root.to_owned()));
            let profile = ProfileDirectory::for_current_user(ProfileArea::ViewPreferences).unwrap();
            let workspace_path = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
            let mut workspaces = WorkspaceStore::open(&workspace_path).unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "첫 업무".into() }).unwrap();
            let first_workspace = workspaces.state().active_workspace().unwrap();
            workspaces.apply(WorkspaceCommand::CreateWorkspace { name: "둘째 업무".into() }).unwrap();
            let second_workspace = workspaces.state().active_workspace().unwrap();
            let profile_dir = profile.ensure().unwrap();
            let pane_file = profile_dir.join(VIEW_FILE);
            let width_file = profile_dir.join(WIDTH_FILE);
            let startup = ViewPreferencesStore::open(&profile_dir).unwrap();
            let never_saved = startup.load().unwrap();
            assert!(never_saved.value().is_none());
            let files = [
                ("hwp", include_bytes!("../tests/fixtures/win32-point-memo.hwp").as_slice()),
                ("hwpx", include_bytes!("../tests/fixtures/win32-point-memo.hwpx").as_slice()),
            ].map(|(extension, bytes)| {
                let path = root.join(format!("views.{extension}"));
                std::fs::write(&path, bytes).unwrap();
                (path, bytes)
            });
            let switch = |workspaces: &mut WorkspaceStore, workspace| {
                workspaces.apply(WorkspaceCommand::SwitchWorkspace { workspace }).unwrap();
            };
            let preference = |value| ViewPreferences::Percent(ZoomPercent::new(value).unwrap());
            let cases = [
                (first_workspace, [ViewPreferences::FitWidth, preference(175)]),
                (second_workspace, [preference(85), ViewPreferences::ActualSize]),
            ];
            let window = Window::create().unwrap();
            let state = &window.state;
            let owner = window.hwnd;
            state.load_view_profile(profile.clone());
            state.restore_chat_pane_view(owner);
            resize(owner, 1050);
            assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);
            assert_eq!(state.chat_pane.view.get().setting(), "hidden");
            assert!(!pane_file.exists());
            for (workspace, preferences) in cases {
                switch(&mut workspaces, workspace);
                for (index, (path, _)) in files.iter().enumerate() {
                    state.open_document_path(owner, path.clone());
                    assert_eq!(state.view.get().preference(), ViewPreferences::FitPage);
                    state.view.set(crate::page::View::from_preference(preferences[index]));
                    state.persist_document_view();
                }
            }
            assert!(startup.load().unwrap().value().is_none());
            unsafe { SendMessageW(owner, WM_COMMAND, Some(WPARAM(MenuCommand::SaveStartupView as usize)), None); }
            assert_eq!(startup.load().unwrap().value(), Some(ViewPreferences::ActualSize));
            menu(owner);
            focus_menu(owner);
            assert!(focused_menu(owner));
            assert_eq!(std::fs::read_to_string(&pane_file).unwrap().trim(), "focus-and-restore");
            assert!(!width_file.exists());
            drop(window);

            let fresh = Window::create().unwrap();
            let state = &fresh.state;
            let owner = fresh.hwnd;
            state.load_view_profile(profile.clone());
            state.restore_chat_pane_view(owner);
            assert!(focused_menu(owner));
            assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
            for (workspace, preferences) in cases {
                switch(&mut workspaces, workspace);
                for (index, (path, bytes)) in files.iter().enumerate() {
                    state.open_document_path(owner, path.clone());
                    assert_eq!(state.view.get().preference(), preferences[index]);
                    assert!(!state.preview.borrow().has_unsaved_changes());
                    if workspace == first_workspace {
                        let focused = root.join(format!("focused-{index}.pdf"));
                        let shown = root.join(format!("shown-{index}.pdf"));
                        state.preview.borrow_mut().export_pdf(focused.clone()).unwrap();
                        focus_menu(owner);
                        assert!(!focused_menu(owner));
                        assert_eq!(state.chat_pane.view.get().setting(), "shown");
                        state.preview.borrow_mut().export_pdf(shown.clone()).unwrap();
                        let pdf = std::fs::read(focused).unwrap();
                        assert!(pdf.starts_with(b"%PDF-"));
                        assert_eq!(std::fs::read(shown).unwrap(), pdf);
                        focus_menu(owner);
                    }
                    assert_eq!(std::fs::read(path).unwrap(), *bytes);
                }
            }
            std::fs::remove_file(&pane_file).unwrap();
            state.restore_chat_pane_view(owner);
            assert!(!focused_menu(owner));
            assert_eq!(state.chat_pane.view.get().setting(), "hidden");
            assert!(!pane_file.exists() && !width_file.exists());
            assert_eq!(state.view.get().preference(), ViewPreferences::ActualSize);
            assert_eq!(startup.load().unwrap().value(), Some(ViewPreferences::ActualSize));
        });
    }
}
