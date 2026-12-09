use super::{HWND, ProfileArea, ProfileDirectory, WindowState};
use jueony_editor_native::view_preferences::AutoRecoverySchedule;

#[path = "recovery_preferences_dialog.rs"]
mod dialog;

impl WindowState {
    pub(super) fn load_auto_recovery_settings(&self, hwnd: HWND, recovery: &ProfileDirectory) {
        let profile = recovery.with_area(ProfileArea::ViewPreferences);
        match crate::preference_session::auto_recovery_schedule(&profile) {
            Ok(schedule) => self.auto_recovery_schedule.set(schedule),
            Err(_) => {
                self.auto_recovery_schedule.set(AutoRecoverySchedule::DEFAULT.paused());
                self.set_notice(hwnd, "자동 복구 설정을 읽을 수 없어 새 자동 저장을 중지했습니다.");
            }
        }
    }

    fn auto_recovery_profile(&self) -> Option<ProfileDirectory> {
        self.recovery.borrow().as_ref()
            .map(|recovery| recovery.location().with_area(ProfileArea::ViewPreferences))
            .or_else(|| self.view_profile.borrow().clone())
    }

    /// 환경 설정's 복구용 임시 파일 자동 저장: saves a schedule chosen there.
    pub(super) fn store_auto_recovery_schedule(&self, hwnd: HWND, schedule: AutoRecoverySchedule) {
        let profile = self.auto_recovery_profile();
        let opened = || -> Result<_, Box<dyn std::error::Error>> {
            let directory = profile.as_ref().ok_or(crate::profile_directory::ProfileError::InvalidDirectory)?.ensure()?;
            let store = crate::preference_session::at(&directory)?;
            let expected = store.load_auto_recovery_setting_for_edit()?;
            Ok((store, expected))
        };
        let Ok((store, expected)) = opened() else {
            return self.set_notice(hwnd, "자동 저장 설정을 저장하지 못했습니다.");
        };
        if store.save_auto_recovery_schedule(&expected, schedule).is_err() {
            return self.set_notice(hwnd, "자동 저장 설정을 저장하지 못했습니다. 설정을 다시 확인하세요.");
        }
        self.auto_recovery_schedule.set(schedule);
        self.set_notice(hwnd, if schedule.enabled() { "자동 저장 설정을 적용했습니다." } else { "새 자동 저장을 중지했습니다." });
    }

    pub(super) fn change_auto_recovery_settings(&self, hwnd: HWND) {
        // run_file_command holds the file prompt through this dialog and suspends recovery polling.
        let profile = self.auto_recovery_profile();
        let opened = || -> Result<_, Box<dyn std::error::Error>> {
            let directory = profile.as_ref().ok_or(crate::profile_directory::ProfileError::InvalidDirectory)?.ensure()?;
            let store = crate::preference_session::at(&directory)?;
            let expected = store.load_auto_recovery_setting_for_edit()?;
            Ok((directory, store, expected))
        };
        let Ok((directory, store, expected)) = opened() else {
            self.auto_recovery_schedule.set(AutoRecoverySchedule::DEFAULT.paused());
            return self.set_notice(hwnd, "자동 복구 설정을 읽을 수 없어 새 자동 저장을 중지했습니다.");
        };

        let schedule = match dialog::choose(hwnd, expected.schedule(), expected.needs_repair()) {
            Ok(Some(schedule)) => schedule,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "자동 복구 설정 창을 열 수 없습니다."),
        };
        let current_profile = self.auto_recovery_profile().and_then(|profile| profile.existing().ok().flatten());
        if current_profile.as_ref() != Some(&directory) {
            return self.set_notice(hwnd, "자동 복구 설정을 연 뒤 프로필이 바뀌었습니다.");
        }
        if store.save_auto_recovery_schedule(&expected, schedule).is_err() {
            let current = store.load_auto_recovery_setting().map_or(AutoRecoverySchedule::DEFAULT.paused(), |setting| setting.schedule());
            self.auto_recovery_schedule.set(current);
            return self.set_notice(hwnd, "자동 복구 설정을 저장하지 못했습니다. 설정을 다시 확인하세요.");
        }
        self.auto_recovery_schedule.set(schedule);
        self.set_notice(hwnd, if schedule.enabled() { "자동 복구 저장 설정을 적용했습니다." } else { "새 자동 복구 저장을 중지했습니다." });
    }
}

#[cfg(all(test, feature = "native-isolated-desktop-tests"))]
mod tests {
    use super::*;
    use jueony_editor_native::view_preferences::ViewPreferencesStore;
    use crate::profile_directory::MACRO_TEST_PROFILE;
    use crate::window::{MenuCommand, Window, window_tabs_test::on_worker_desktop};
    use jueony_editor_native::{DraftRecovery, Paragraph};
    use std::{cell::{Cell, RefCell}, sync::mpsc, time::{Duration, Instant}};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, SetActiveWindow, SetFocus, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_TAB},
            WindowsAndMessaging::{
                BM_GETCHECK, BM_SETCHECK, GW_ENABLEDPOPUP, GW_OWNER, GetDlgCtrlID, GetDlgItem, GetNextDlgTabItem, GetWindow, GetWindowTextW,
                IDCANCEL, IDOK, IsDialogMessageW, KillTimer, MSG, SW_SHOWNOACTIVATE, SendMessageW, SetTimer,
                SetDlgItemTextW, ShowWindow, WM_CLOSE, WM_COMMAND, WM_KEYDOWN, WM_KEYUP,
            },
        },
    };

    #[derive(Clone, Copy)]
    struct Toggle {
        checked: bool,
        accept: bool,
        schedule: Option<AutoRecoverySchedule>,
        reset: bool,
        deadline: Instant,
    }

    thread_local! {
        static TOGGLE: Cell<Option<Toggle>> = const { Cell::new(None) };
        static KEYBOARD_RESULT: RefCell<Option<Result<(), String>>> = const { RefCell::new(None) };
    }

    fn toggle_dialog(window: &Window, checked: bool, accept: bool) {
        drive_settings(window, checked, accept, None, false);
    }

    fn drive_settings(window: &Window, checked: bool, accept: bool, schedule: Option<AutoRecoverySchedule>, reset: bool) {
        let (hwnd, state) = (window.hwnd, &window.state);
        let tab = state.active_document_tab();
        let version = state.preview.borrow().document_version();
        unsafe {
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
        }
        TOGGLE.set(Some(Toggle { checked, accept, schedule, reset, deadline: Instant::now() + Duration::from_secs(6) }));
        KEYBOARD_RESULT.set(None);
        let timer = unsafe { SetTimer(Some(hwnd), 0x62c, 25, Some(drive_toggle)) };
        assert_ne!(timer, 0);
        unsafe { SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(MenuCommand::AutoRecoverySettings as usize)), None); }
        let _ = unsafe { KillTimer(Some(hwnd), timer) };
        assert!(TOGGLE.take().is_none(), "recovery settings modal did not open on its owner: notice={:?}",
            state.preview.borrow().notice());
        KEYBOARD_RESULT.take().expect("recovery settings keyboard result").unwrap_or_else(|stage| {
            panic!("recovery settings keyboard failed (initial enabled={checked}, accept={accept}, schedule={schedule:?}): {stage}")
        });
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
        let outcome = if ours { exercise_keyboard(owner, popup, toggle) }
            else { Err(format!("unexpected owned popup {:?}", window_text(popup))) };
        let failed = outcome.is_err();
        KEYBOARD_RESULT.set(Some(outcome));
        if failed {
            unsafe { SendMessageW(popup, WM_CLOSE, None, None); }
        }
    }

    fn exercise_keyboard(owner: HWND, popup: HWND, toggle: Toggle) -> Result<(), String> {
        let control = |id| unsafe { GetDlgItem(Some(popup), id) }.map_err(|error| format!("missing control {id}: {error}"));
        let control_id = |window| unsafe { GetDlgCtrlID(window) };
        let check = control(dialog::ENABLED)?;
        let ok = control(IDOK.0)?;
        let cancel = control(IDCANCEL.0)?;
        let checked = || unsafe { SendMessageW(check, BM_GETCHECK, None, None) }.0;
        if unsafe { IsWindowEnabled(owner) }.as_bool() { return Err("modal owner is still enabled".into()); }
        let focus = unsafe { GetFocus() };
        if focus != check { return Err(format!("initial focus is control {} instead of {}", control_id(focus), dialog::ENABLED)); }
        if window_text(check) != dialog::ENABLED_LABEL || window_text(ok) != "확인" || window_text(cancel) != "취소" {
            return Err("checkbox or action label differs".into());
        }
        if checked() != isize::from(u8::from(toggle.checked)) {
            return Err(format!("initial checkbox value is {}", checked()));
        }
        let wanted = if toggle.reset { toggle.checked } else {
            toggle.schedule.map_or(!toggle.checked, AutoRecoverySchedule::enabled)
        };
        if wanted != toggle.checked {
            for message in [WM_KEYDOWN, WM_KEYUP] {
                if !dialog_key(popup, check, message, VK_SPACE.0) {
                    let flags = key_flags(message);
                    unsafe { SendMessageW(check, message, Some(WPARAM(usize::from(VK_SPACE.0))), Some(flags)); }
                }
            }
        }
        if checked() != isize::from(u8::from(wanted)) {
            return Err(format!("Space left the checkbox at {}", checked()));
        }
        if let Some(schedule) = toggle.schedule {
            for (check_id, field_id, value) in [(dialog::PERIODIC, dialog::MINUTES, schedule.periodic_minutes()),
                (dialog::IDLE, dialog::SECONDS, schedule.idle_seconds())]
            {
                let button = control(check_id)?;
                unsafe { SendMessageW(button, BM_SETCHECK, Some(WPARAM(usize::from(value.is_some()))), None) };
                if let Some(value) = value {
                    let label: Vec<_> = value.to_string().encode_utf16().chain([0]).collect();
                    if unsafe { SetDlgItemTextW(popup, field_id, windows::core::PCWSTR(label.as_ptr())) }.is_err() {
                        return Err(format!("could not enter a value in control {field_id}"));
                    }
                }
            }
        }
        let mut focused = check;
        let through = [dialog::PERIODIC, dialog::MINUTES, dialog::IDLE, dialog::SECONDS, dialog::RESET, IDOK.0];
        for id in through.into_iter().chain((!toggle.accept).then_some(IDCANCEL.0)) {
            let next = control(id)?;
            let predicted = unsafe { GetNextDlgTabItem(popup, Some(focused), false) }
                .map_err(|error| format!("Tab order after {}: {error}", control_id(focused)))?;
            if predicted != next {
                return Err(format!("Tab order after {} is {} instead of {id}", control_id(focused), control_id(predicted)));
            }
            let consumed = dialog_key(popup, focused, WM_KEYDOWN, VK_TAB.0);
            let actual = unsafe { GetFocus() };
            if !consumed || actual != next {
                return Err(format!("Tab from {} to {id} was consumed={consumed}, focus={}", control_id(focused), control_id(actual)));
            }
            focused = next;
            if toggle.reset && id == dialog::RESET {
                if window_text(focused) != "기본값 복원" {
                    return Err("the reset action label differs".into());
                }
                for message in [WM_KEYDOWN, WM_KEYUP] {
                    if !dialog_key(popup, focused, message, VK_SPACE.0) {
                        unsafe { SendMessageW(focused, message, Some(WPARAM(usize::from(VK_SPACE.0))), Some(key_flags(message))); }
                    }
                }
                let button_checked = |id| {
                    let button = control(id)?;
                    Ok::<_, String>(unsafe { SendMessageW(button, BM_GETCHECK, None, None) }.0)
                };
                if checked() != 1 || button_checked(dialog::PERIODIC)? != 0 || button_checked(dialog::IDLE)? != 1
                    || window_text(control(dialog::SECONDS)?) != AutoRecoverySchedule::NATIVE_IDLE_SECONDS.to_string()
                {
                    return Err("reset did not stage the native defaults".into());
                }
            }
        }
        if let Some(schedule) = toggle.schedule.filter(|_| toggle.accept) {
            let status = control(dialog::STATUS)?;
            for (field, overlong, valid) in [
                (dialog::MINUTES, "1209", schedule.periodic_minutes()),
                (dialog::SECONDS, "6009", schedule.idle_seconds()),
            ] {
                let Some(valid) = valid else { continue };
                unsafe { SetDlgItemTextW(popup, dialog::STATUS, windows::core::w!("입력 확인 중")) }
                    .map_err(|error| format!("resetting the schedule notice: {error}"))?;
                let overlong: Vec<_> = overlong.encode_utf16().chain([0]).collect();
                unsafe {
                    SetDlgItemTextW(popup, field, windows::core::PCWSTR(overlong.as_ptr()))
                        .map_err(|error| format!("setting overlong schedule field {field}: {error}"))?;
                    SendMessageW(popup, WM_COMMAND, Some(WPARAM(IDOK.0 as usize)), None);
                }
                if !window_text(status).starts_with("저장 방식") {
                    return Err(format!("schedule field {field} did not show the validation notice"));
                }
                let valid: Vec<_> = valid.to_string().encode_utf16().chain([0]).collect();
                unsafe { SetDlgItemTextW(popup, field, windows::core::PCWSTR(valid.as_ptr())) }
                    .map_err(|error| format!("restoring valid schedule field {field}: {error}"))?;
            }
        }
        let key = if toggle.accept { VK_RETURN } else { VK_ESCAPE };
        if !dialog_key(popup, focused, WM_KEYDOWN, key.0) {
            return Err(format!("action key {} was ignored at {}", key.0, control_id(focused)));
        }
        Ok(())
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
            assert_eq!(state.auto_recovery_schedule.get(), AutoRecoverySchedule::DEFAULT);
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
            assert!(state.auto_recovery_schedule.get().enabled());
            assert!(!profile.ensure().unwrap().join("auto-recovery.json").exists());
            toggle_dialog(&window, true, true);
            assert!(!state.auto_recovery_schedule.get().enabled());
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
            assert!(state.auto_recovery_schedule.get().enabled());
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

            let schedule = AutoRecoverySchedule::new(true, Some(1), Some(10)).unwrap();
            drive_settings(&window, true, true, Some(schedule), false);
            assert_eq!(state.auto_recovery_schedule.get(), schedule);
            assert_eq!(store.load_auto_recovery_setting().unwrap().schedule(), schedule);
            let pending = publication + Duration::from_secs(10);
            assert!(state.preview.borrow_mut().insert_character('라'));
            state.poll_auto_recovery_at(hwnd, pending);
            assert!(state.create_document_tab(hwnd, None));
            state.poll_auto_recovery_at(hwnd, pending);
            assert!(state.preview.borrow().dirty_version().is_none());
            assert_eq!(drafts.drafts().unwrap().len(), 2);
            assert!(state.preview.borrow_mut().insert_character('마'));
            state.poll_auto_recovery_at(hwnd, pending);
            assert!(state.preview.borrow_mut().insert_character('바'));
            state.poll_auto_recovery_at(hwnd, pending + Duration::from_secs(8));
            state.poll_auto_recovery_at(hwnd, pending + Duration::from_millis(9_999));
            assert_eq!(read(new), "다");
            await_recovery(|| {
                state.poll_auto_recovery_at(hwnd, pending + Duration::from_secs(10));
                read(new) == "다라"
            });
            assert_eq!(drafts.drafts().unwrap().len(), 2, "idle save applies to the parked draft");
            for seconds in [16, 24, 32, 40, 48, 56] {
                assert!(state.preview.borrow_mut().insert_character('사'));
                state.poll_auto_recovery_at(hwnd, pending + Duration::from_secs(seconds));
            }
            assert!(state.preview.borrow_mut().insert_character('끝'));
            state.poll_auto_recovery_at(hwnd, pending + Duration::from_millis(59_999));
            assert_eq!(drafts.drafts().unwrap().len(), 2, "the active tab is still within its periodic interval");
            let latest = state.preview.borrow().dirty_version().unwrap();
            await_recovery(|| {
                state.poll_auto_recovery_at(hwnd, pending + Duration::from_secs(60));
                state.recovery.borrow().as_ref().unwrap().has_published(latest)
            });
            let updated = drafts.drafts().unwrap();
            assert_eq!(updated.len(), 3);
            let periodic = updated.iter().find(|id| !ids.contains(id)).unwrap();
            assert_eq!(read(periodic), "마바사사사사사사끝");
            drop(window);
            let restarted = Window::create().unwrap();
            restarted.state.load_view_profile(profile.clone());
            restarted.state.start_recovery_timer(restarted.hwnd, location);
            assert_eq!(restarted.state.auto_recovery_schedule.get(), schedule);
            unsafe { let _ = ShowWindow(restarted.hwnd, SW_SHOWNOACTIVATE); }
            restarted.draw_initial_frame().unwrap();
            let setting_file = profile.ensure().unwrap().join("auto-recovery.json");
            let custom_bytes = std::fs::read(&setting_file).unwrap();
            drive_settings(&restarted, true, false, None, true);
            assert_eq!(restarted.state.auto_recovery_schedule.get(), schedule);
            assert_eq!(std::fs::read(&setting_file).unwrap(), custom_bytes);
            drive_settings(&restarted, true, true, None, true);
            assert_eq!(restarted.state.auto_recovery_schedule.get(), AutoRecoverySchedule::DEFAULT);
            assert_eq!(store.load_auto_recovery_setting().unwrap().schedule(), AutoRecoverySchedule::DEFAULT);
            assert_eq!(drafts.drafts().unwrap(), updated);
            drop(restarted);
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
            let unknown = br#"{"schema":3,"enabled":true}"#;
            std::fs::write(&setting_path, unknown).unwrap();
            let window = Window::create().unwrap();
            let (state, hwnd) = (&window.state, window.hwnd);
            state.load_view_profile(profile);
            state.start_recovery_timer(hwnd, location.clone());
            assert!(!state.auto_recovery_schedule.get().enabled());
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
