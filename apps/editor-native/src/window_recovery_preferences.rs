use super::{HWND, ProfileArea, ProfileDirectory, ViewPreferencesStore, WindowState};

#[path = "recovery_preferences_dialog.rs"]
mod dialog;

fn load(profile: &ProfileDirectory) -> Result<bool, Box<dyn std::error::Error>> {
    let Some(directory) = profile.existing()? else { return Ok(true); };
    let store = ViewPreferencesStore::open(&directory)?;
    Ok(store.load_auto_recovery_setting()?.enabled())
}

impl WindowState {
    pub(super) fn load_auto_recovery_settings(&self, hwnd: HWND, recovery: &ProfileDirectory) {
        let profile = recovery.with_area(ProfileArea::ViewPreferences);
        match load(&profile) {
            Ok(enabled) => self.auto_recovery_enabled.set(enabled),
            Err(_) => {
                self.auto_recovery_enabled.set(false);
                self.set_notice(hwnd, "자동 복구 설정을 읽을 수 없어 새 자동 저장을 중지했습니다.");
            }
        }
    }

    pub(super) fn change_auto_recovery_settings(&self, hwnd: HWND) {
        let profile = self.recovery.borrow().as_ref()
            .map(|recovery| recovery.location().with_area(ProfileArea::ViewPreferences))
            .or_else(|| self.view_profile.borrow().clone());
        let opened = || -> Result<_, Box<dyn std::error::Error>> {
            let directory = profile.as_ref().ok_or(crate::profile_directory::ProfileError::InvalidDirectory)?.ensure()?;
            let store = ViewPreferencesStore::open(&directory)?;
            let expected = store.load_auto_recovery_setting()?;
            Ok((store, expected))
        };
        let Ok((store, expected)) = opened() else {
            self.auto_recovery_enabled.set(false);
            return self.set_notice(hwnd, "자동 복구 설정을 읽을 수 없어 새 자동 저장을 중지했습니다.");
        };

        let enabled = match dialog::choose(hwnd, expected.enabled()) {
            Ok(Some(enabled)) => enabled,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "자동 복구 설정 창을 열 수 없습니다."),
        };
        if store.save_auto_recovery_setting(&expected, enabled).is_err() {
            let current = store.load_auto_recovery_setting().is_ok_and(|setting| setting.enabled());
            self.auto_recovery_enabled.set(current);
            return self.set_notice(hwnd, "자동 복구 설정을 저장하지 못했습니다. 설정을 다시 확인하세요.");
        }
        self.auto_recovery_enabled.set(enabled);
        self.set_notice(hwnd, if enabled { "자동 복구 저장을 사용합니다." } else { "새 자동 복구 저장을 중지했습니다." });
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use crate::window::{MenuCommand, Window, window_tabs_test::on_worker_desktop};
    use jueony_editor_native::{DraftRecovery, Paragraph};
    use std::{cell::Cell, sync::mpsc, time::{Duration, Instant}};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetActiveWindow, SetFocus, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_TAB},
            WindowsAndMessaging::{
                BM_GETCHECK, GW_ENABLEDPOPUP, GW_OWNER, GetDlgItem, GetNextDlgTabItem, GetWindow, GetWindowTextW,
                IDCANCEL, IDOK, IsDialogMessageW, KillTimer, MSG, SW_SHOWNOACTIVATE, SendMessageW, SetTimer,
                ShowWindow, WM_CLOSE, WM_COMMAND, WM_KEYDOWN, WM_KEYUP,
            },
        },
    };

    #[derive(Clone, Copy)]
    struct Toggle {
        checked: bool,
        accept: bool,
        deadline: Instant,
    }

    thread_local! {
        static TOGGLE: Cell<Option<Toggle>> = const { Cell::new(None) };
        static KEYBOARD_OK: Cell<bool> = const { Cell::new(false) };
    }

    fn toggle_dialog(window: &Window, checked: bool, accept: bool) {
        let (hwnd, state) = (window.hwnd, &window.state);
        let tab = state.active_document_tab();
        let version = state.preview.borrow().document_version();
        unsafe {
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        TOGGLE.set(Some(Toggle { checked, accept, deadline: Instant::now() + Duration::from_secs(6) }));
        KEYBOARD_OK.set(false);
        let timer = unsafe { SetTimer(Some(hwnd), 0x62c, 25, Some(drive_toggle)) };
        assert_ne!(timer, 0);
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::AutoRecoverySettings as usize)), None); }
        let _ = unsafe { KillTimer(Some(hwnd), timer) };
        assert!(TOGGLE.take().is_none() && KEYBOARD_OK.replace(false), "owned checkbox and keyboard navigation");
        assert!(unsafe { IsWindowEnabled(hwnd) }.as_bool());
        assert_eq!(state.active_document_tab(), tab);
        assert_eq!(state.preview.borrow().document_version(), version);
    }

    unsafe extern "system" fn drive_toggle(owner: HWND, _: u32, timer: usize, _: u32) {
        let Some(toggle) = TOGGLE.get() else { return };
        let Ok(popup) = (unsafe { GetWindow(owner, GW_ENABLEDPOPUP) }) else { return };
        if popup == owner || unsafe { GetWindow(popup, GW_OWNER) }.ok() != Some(owner) { return; }
        let ours = window_text(popup) == dialog::TITLE;
        if !ours && Instant::now() < toggle.deadline { return; }
        TOGGLE.take();
        let _ = unsafe { KillTimer(Some(owner), timer) };
        let verified = ours && exercise_keyboard(owner, popup, toggle);
        KEYBOARD_OK.set(verified);
        if !verified {
            unsafe { SendMessageW(popup, WM_CLOSE, None, None); }
        }
    }

    fn exercise_keyboard(owner: HWND, popup: HWND, toggle: Toggle) -> bool {
        let (Ok(check), Ok(ok), Ok(cancel)) = (unsafe {
            (GetDlgItem(Some(popup), dialog::ENABLED), GetDlgItem(Some(popup), IDOK.0), GetDlgItem(Some(popup), IDCANCEL.0))
        }) else { return false };
        let checked = || unsafe { SendMessageW(check, BM_GETCHECK, None, None) }.0;
        if unsafe { IsWindowEnabled(owner) }.as_bool() || unsafe { GetFocus() } != check
            || window_text(check) != "자동 복구본 저장 사용"
            || window_text(ok) != "확인" || window_text(cancel) != "취소"
            || checked() != isize::from(u8::from(toggle.checked))
        {
            return false;
        }
        for message in [WM_KEYDOWN, WM_KEYUP] {
            if !dialog_key(popup, check, message, VK_SPACE.0) {
                let flags = key_flags(message);
                unsafe { SendMessageW(check, message, Some(WPARAM(usize::from(VK_SPACE.0))), Some(flags)); }
            }
        }
        if checked() != isize::from(u8::from(!toggle.checked))
            || unsafe { GetNextDlgTabItem(popup, Some(check), false) }.ok() != Some(ok)
            || !dialog_key(popup, check, WM_KEYDOWN, VK_TAB.0)
            || unsafe { GetFocus() } != ok
        {
            return false;
        }
        if toggle.accept {
            return dialog_key(popup, ok, WM_KEYDOWN, VK_RETURN.0);
        }
        unsafe { GetNextDlgTabItem(popup, Some(ok), false) }.ok() == Some(cancel)
            && dialog_key(popup, ok, WM_KEYDOWN, VK_TAB.0)
            && unsafe { GetFocus() } == cancel
            && dialog_key(popup, cancel, WM_KEYDOWN, VK_ESCAPE.0)
    }

    fn key_flags(message: u32) -> LPARAM {
        LPARAM(if message == WM_KEYUP { 0xc000_0001u32 as isize } else { 1 })
    }

    fn dialog_key(dialog: HWND, control: HWND, message: u32, key: u16) -> bool {
        let event = MSG { hwnd: control, message, wParam: WPARAM(key.into()), lParam: key_flags(message), ..MSG::default() };
        unsafe { IsDialogMessageW(dialog, &event) }.as_bool()
    }

    fn window_text(hwnd: HWND) -> String {
        let mut data = [0; 64];
        let len = unsafe { GetWindowTextW(hwnd, &mut data) }.max(0) as usize;
        String::from_utf16_lossy(&data[..len])
    }

    fn await_recovery(mut poll: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(6);
        while !poll() {
            assert!(Instant::now() < deadline, "automatic recovery did not finish");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn n017_native_recovery_setting_keeps_pending_and_parked_drafts() {
        on_worker_desktop("n017_native_recovery_setting_keeps_pending_and_parked_drafts", || {
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let location = profile.with_area(ProfileArea::Recovery).scope_recovery().unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.load_view_profile(profile.clone());
            state.enable_document_tabs(hwnd).unwrap();
            let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            window.draw_initial_frame().unwrap();
            state.start_recovery_timer(hwnd, location.clone());
            assert!(state.auto_recovery_enabled.get());
            let store = ViewPreferencesStore::open(&profile.ensure().unwrap()).unwrap();

            assert!(state.preview.borrow_mut().insert_character('가'));
            let version = state.preview.borrow().dirty_version().unwrap();
            let (reached_tx, reached_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel::<()>();
            state.recovery.borrow_mut().as_mut().unwrap().after_v3 = Some(Box::new(move || {
                reached_tx.send(()).unwrap();
                let _ = release_rx.recv_timeout(Duration::from_secs(10));
            }));
            let start = Instant::now();
            state.poll_auto_recovery_at(hwnd, start);
            state.poll_auto_recovery_at(hwnd, start + Duration::from_millis(2999));
            assert!(reached_rx.try_recv().is_err(), "default quiet period is 3 seconds");
            state.poll_auto_recovery_at(hwnd, start + Duration::from_secs(3));
            reached_rx.recv_timeout(Duration::from_secs(6)).unwrap();

            toggle_dialog(&window, true, false);
            assert!(state.auto_recovery_enabled.get());
            assert!(!profile.ensure().unwrap().join("auto-recovery.json").exists());
            toggle_dialog(&window, true, true);
            assert!(!state.auto_recovery_enabled.get());
            assert!(!store.load_auto_recovery_setting().unwrap().enabled());
            assert_eq!(state.preview.borrow().dirty_version(), Some(version));
            release_tx.send(()).unwrap();
            let after = start + Duration::from_secs(4);
            await_recovery(|| {
                state.poll_auto_recovery_at(hwnd, after);
                state.recovery.borrow().as_ref().unwrap().has_published(version)
            });

            let drafts = DraftRecovery::open(&location.existing().unwrap().unwrap()).unwrap();
            let [existing]: [_; 1] = drafts.drafts().unwrap().try_into().unwrap();
            let read = |draft: &jueony_editor_native::DraftId| {
                let mut editor = jueony_editor_native::open();
                let snapshot = drafts.read(draft).unwrap().unwrap();
                let reopened = snapshot.restore(&mut editor).unwrap();
                editor.paragraph(reopened, Paragraph { section: 0, index: 0 }).unwrap().to_owned()
            };
            assert_eq!(read(&existing), "가");

            assert!(state.preview.borrow_mut().insert_character('나'));
            assert!(state.create_document_tab(hwnd, None));
            assert!(state.preview.borrow_mut().insert_character('다'));
            let active = state.preview.borrow().dirty_version().unwrap();
            let disabled_at = start + Duration::from_secs(40);
            state.poll_auto_recovery_at(hwnd, disabled_at);
            state.poll_auto_recovery_at(hwnd, disabled_at + Duration::from_secs(3));
            assert_eq!(drafts.drafts().unwrap(), [existing.clone()]);
            assert_eq!(read(&existing), "가");

            toggle_dialog(&window, false, true);
            assert!(state.auto_recovery_enabled.get());
            assert!(store.load_auto_recovery_setting().unwrap().enabled());
            let resumed = disabled_at + Duration::from_secs(4);
            state.poll_auto_recovery_at(hwnd, resumed);
            let publication = resumed + Duration::from_secs(3);
            state.poll_auto_recovery_at(hwnd, publication);
            await_recovery(|| {
                state.poll_auto_recovery_at(hwnd, publication);
                state.recovery.borrow().as_ref().unwrap().has_published(active) && read(&existing) == "가나"
            });
            let ids = drafts.drafts().unwrap();
            assert_eq!(ids.len(), 2);
            let new = ids.iter().find(|id| **id != existing).unwrap();
            assert_eq!(read(new), "다");
            drop(window);
            MACRO_TEST_PROFILE.set(None);
        });
    }

    #[test]
    fn n017_unknown_auto_recovery_setting_keeps_the_manual_store() {
        on_worker_desktop("n017_unknown_auto_recovery_setting_keeps_the_manual_store", || {
            let scratch = tempfile::tempdir().unwrap();
            MACRO_TEST_PROFILE.set(Some(scratch.path().to_owned()));
            let profile = ProfileDirectory::from_local_app_data(scratch.path(), ProfileArea::ViewPreferences).unwrap();
            let location = profile.with_area(ProfileArea::Recovery).scope_recovery().unwrap();
            let previous = DraftRecovery::open(&location.ensure().unwrap()).unwrap();
            let mut author = jueony_editor_native::open();
            let version = author.create_document().unwrap();
            let draft = jueony_editor_native::DraftSnapshot::capture(&author, version, jueony_editor_native::DocumentFormat::Hwpx).unwrap();
            let id = previous.publish(None, &draft).unwrap();
            let setting_path = profile.ensure().unwrap().join("auto-recovery.json");
            let unknown = br#"{"schema":2,"enabled":true}"#;
            std::fs::write(&setting_path, unknown).unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.load_view_profile(profile);
            state.start_recovery_timer(hwnd, location.clone());
            assert!(!state.auto_recovery_enabled.get());
            assert!(state.preview.borrow_mut().insert_character('한'));
            let now = Instant::now();
            state.poll_auto_recovery_at(hwnd, now);
            state.poll_auto_recovery_at(hwnd, now + Duration::from_secs(120));
            let manual = state.recovery.borrow().as_ref().unwrap().location().existing().unwrap();
            assert_eq!(manual, location.existing().unwrap());
            assert_eq!(previous.drafts().unwrap(), [id.clone()]);
            assert!(previous.read(&id).unwrap().is_some());
            assert_eq!(std::fs::read(setting_path).unwrap(), unknown);
            drop(window);
            MACRO_TEST_PROFILE.set(None);
        });
    }
}
