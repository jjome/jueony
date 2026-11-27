use super::{
    GWLP_USERDATA, GetWindowLongPtrW, HWND, IsWindow, KillTimer, SetTimer, ShowWindow, WM_CLOSE,
    Window, WindowState,
};
use crate::{
    document_tabs::DocumentTabId,
    model_dialog::{SYNTHETIC_CONNECTION_TITLE, confirm_synthetic_connection},
    profile_directory::{ProfileArea, ProfileDirectory},
};
use jueony_editor_native::workspaces::{WorkspaceCommand, WorkspaceId, WorkspaceStore};
use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{
        EnumThreadWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowTextW,
        GetWindowThreadProcessId, IDCANCEL, IDOK, PostQuitMessage, SW_SHOWNOACTIVATE, SendMessageW,
        WM_COMMAND,
    },
};
use windows::core::BOOL;

#[derive(PartialEq, Eq)]
struct OwnerScope {
    tab: Option<DocumentTabId>,
    tab_epoch: u64,
    workspace: Option<(Option<WorkspaceId>, u64)>,
}

pub(super) struct PendingConnection {
    scope: OwnerScope,
    completion: Rc<()>,
}

impl WindowState {
    fn connection_scope(&self, hwnd: HWND) -> Option<OwnerScope> {
        let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Self;
        if !std::ptr::eq(self, state) {
            return None;
        }
        Some(OwnerScope {
            tab: self.active_document_tab(),
            tab_epoch: self.manual_model_tab_epoch.get(),
            workspace: self.formatting_workspace().ok()?,
        })
    }

    fn start_synthetic_connection(
        &self, hwnd: HWND, synthetic_registration: bool, open_browser_stub: impl FnOnce(),
    ) -> Option<Rc<()>> {
        if !synthetic_registration || self.synthetic_connection.borrow().is_some() {
            return None;
        }
        let scope = self.connection_scope(hwnd)?;
        if !confirm_synthetic_connection(hwnd).expect("owned synthetic consent dialog")
            || self.connection_scope(hwnd).as_ref() != Some(&scope)
            || self.synthetic_connection.borrow().is_some()
        {
            return None;
        }
        let completion = Rc::new(());
        self.synthetic_connection.replace(Some(PendingConnection {
            scope,
            completion: Rc::clone(&completion),
        }));
        open_browser_stub();
        Some(completion)
    }

    fn finish_synthetic_connection(&self, hwnd: HWND, completion: &Rc<()>, save_stub: impl FnOnce()) {
        let matches_session = self.synthetic_connection.borrow().as_ref()
            .is_some_and(|pending| Rc::ptr_eq(&pending.completion, completion));
        if matches_session {
            let pending = self.synthetic_connection.take().unwrap();
            if self.connection_scope(hwnd).as_ref() == Some(&pending.scope) {
                save_stub();
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ConsentDrive {
    Waiting { accept: bool, deadline: Instant },
    Answered,
    TimedOut,
    TargetMissingOrAmbiguous,
}

thread_local! {
    static CONSENT: Cell<Option<ConsentDrive>> = const { Cell::new(None) };
}

fn find_synthetic_dialog(owner: HWND) -> Option<HWND> {
    #[derive(Default)]
    struct Search {
        owner: HWND,
        found: Option<HWND>,
        ambiguous: bool,
    }

    unsafe extern "system" fn visit(popup: HWND, context: LPARAM) -> BOOL {
        // EnumThreadWindows calls this synchronously with the live stack-local search.
        let search = unsafe { &mut *(context.0 as *mut Search) };
        if popup == search.owner || unsafe { GetWindow(popup, GW_OWNER) }.ok() != Some(search.owner) {
            return true.into();
        }
        let mut class = [0; 32];
        let count = unsafe { GetClassNameW(popup, &mut class) }.max(0) as usize;
        if !class[..count].iter().copied().eq("#32770".encode_utf16()) {
            return true.into();
        }
        let mut title = [0; 128];
        let count = unsafe { GetWindowTextW(popup, &mut title) }.max(0) as usize;
        if title[..count].iter().copied().eq(SYNTHETIC_CONNECTION_TITLE.encode_utf16()) {
            search.ambiguous = search.found.replace(popup).is_some();
        }
        (!search.ambiguous).into()
    }

    let mut search = Search { owner, ..Search::default() };
    let thread = unsafe { GetWindowThreadProcessId(owner, None) };
    if thread == 0 {
        return None;
    }
    let enumerated = unsafe {
        EnumThreadWindows(thread, Some(visit), LPARAM((&raw mut search) as isize))
    };
    if !enumerated.as_bool() || search.ambiguous {
        return None;
    }
    search.found
}

unsafe extern "system" fn answer_consent(owner: HWND, _: u32, timer: usize, _: u32) {
    let Some(ConsentDrive::Waiting { accept, deadline }) = CONSENT.get() else { return };
    let dialog = find_synthetic_dialog(owner);
    let timed_out = Instant::now() >= deadline;
    if dialog.is_none() && !timed_out {
        return;
    }
    unsafe {
        let _ = KillTimer(Some(owner), timer);
        if let Some(dialog) = dialog {
            CONSENT.set(Some(if timed_out { ConsentDrive::TimedOut } else { ConsentDrive::Answered }));
            let command = if accept && !timed_out { IDOK } else { IDCANCEL };
            SendMessageW(dialog, WM_COMMAND, Some(WPARAM(command.0 as usize)), None);
        } else {
            // Unwind the modal loop on this isolated fixture thread without commanding a popup.
            CONSENT.set(Some(ConsentDrive::TargetMissingOrAmbiguous));
            PostQuitMessage(1);
        }
    }
}

#[test]
fn n024_synthetic_connection_follows_win32_owner() {
    super::window_tabs_test::on_worker_desktop("n024_synthetic_connection_follows_win32_owner", || {
        let scratch = tempfile::tempdir().unwrap();
        let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
        let directory = profile.with_area(ProfileArea::Workspaces).ensure().unwrap();
        let mut store = WorkspaceStore::open(&directory).unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "N024 first" }).unwrap();
        let first = store.state().active_workspace().unwrap();
        store.apply(WorkspaceCommand::CreateWorkspace { name: "N024 second" }).unwrap();
        let second = store.state().active_workspace().unwrap();
        assert_ne!(first, second);

        let window = Window::create().unwrap();
        let (hwnd, state) = (window.hwnd, &window.state);
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        state.load_view_profile(profile);
        state.enable_document_tabs(hwnd).unwrap();
        let first_tab = state.active_document_tab().unwrap();
        assert!(state.create_document_tab(hwnd, None));
        let second_tab = state.active_document_tab().unwrap();
        assert_ne!(first_tab, second_tab);

        let browser_calls = Cell::new(0);
        let save_calls = Cell::new(0);
        let open = || browser_calls.set(browser_calls.get() + 1);
        let save = || save_calls.set(save_calls.get() + 1);
        assert!(state.start_synthetic_connection(hwnd, false, open).is_none());
        assert!(state.synthetic_connection.borrow().is_none());
        assert_eq!((browser_calls.get(), save_calls.get()), (0, 0));

        let drive = |accept, deadline| {
            assert!(CONSENT.replace(Some(ConsentDrive::Waiting { accept, deadline })).is_none());
            let timer = unsafe { SetTimer(Some(hwnd), 24024, 10, Some(answer_consent)) };
            assert_ne!(timer, 0);
            let completion = state.start_synthetic_connection(hwnd, true, open);
            let _ = unsafe { KillTimer(Some(hwnd), timer) };
            (completion, CONSENT.take())
        };
        let start = |accept| {
            let (completion, outcome) = drive(accept, Instant::now() + Duration::from_secs(5));
            assert!(matches!(outcome, Some(ConsentDrive::Answered)), "synthetic consent driver: {outcome:?}");
            completion
        };
        let (expired, outcome) = drive(true, Instant::now());
        assert!(matches!(outcome, Some(ConsentDrive::TimedOut)), "synthetic consent driver: {outcome:?}");
        assert!(expired.is_none());
        assert!(unsafe { IsWindow(Some(hwnd)) }.as_bool());
        assert!(start(false).is_none());
        assert!(state.synthetic_connection.borrow().is_none());
        assert_eq!((browser_calls.get(), save_calls.get()), (0, 0));

        // A return to the same tab or workspace must still retire the old completion.
        let completion = start(true).unwrap();
        assert_eq!((browser_calls.get(), save_calls.get()), (1, 0));
        state.cycle_document_tab(hwnd, false);
        assert_eq!(state.active_document_tab(), Some(first_tab));
        state.cycle_document_tab(hwnd, false);
        assert_eq!(state.active_document_tab(), Some(second_tab));
        state.finish_synthetic_connection(hwnd, &completion, save);
        assert_eq!((browser_calls.get(), save_calls.get()), (1, 0));

        let completion = start(true).unwrap();
        let before = state.formatting_workspace().unwrap().unwrap();
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: first }).unwrap();
        assert_eq!(state.formatting_workspace().unwrap().unwrap().0, Some(first));
        store.apply(WorkspaceCommand::SwitchWorkspace { workspace: second }).unwrap();
        let after = state.formatting_workspace().unwrap().unwrap();
        assert_eq!(after.0, before.0);
        assert_ne!(after.1, before.1);
        state.finish_synthetic_connection(hwnd, &completion, save);
        assert_eq!((browser_calls.get(), save_calls.get()), (2, 0));

        let stale = completion;
        let current = start(true).unwrap();
        state.finish_synthetic_connection(hwnd, &stale, save);
        assert_eq!((browser_calls.get(), save_calls.get()), (3, 0));
        state.finish_synthetic_connection(hwnd, &current, save);
        state.finish_synthetic_connection(hwnd, &current, save);
        assert_eq!((browser_calls.get(), save_calls.get()), (3, 1));

        let late = start(true).unwrap();
        unsafe { SendMessageW(hwnd, WM_CLOSE, None, None) };
        assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
        assert!(state.synthetic_connection.borrow().is_none());
        state.finish_synthetic_connection(hwnd, &late, save);
        assert_eq!((browser_calls.get(), save_calls.get()), (4, 1));
    });
}
