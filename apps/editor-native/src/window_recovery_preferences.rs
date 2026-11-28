use super::{HWND, ProfileArea, ProfileDirectory, ViewPreferencesStore, WindowState};

const TITLE: &str = "자동 복구 저장 설정";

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

        let initial = if expected.enabled() { "1" } else { "0" };
        let label = "1: 사용 · 0: 중지 (이 창과 이후 실행)";
        let input = match crate::story_dialog::edit_single_line(hwnd, TITLE, label, initial) {
            Ok(Some(input)) => input,
            Ok(None) => return,
            Err(_) => return self.set_notice(hwnd, "자동 복구 설정 창을 열 수 없습니다."),
        };
        let enabled = match input.trim() {
            "1" => true,
            "0" => false,
            _ => return self.set_notice(hwnd, "자동 저장 사용은 1, 중지는 0을 입력하세요."),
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
    use crate::window::{MenuCommand, Window, window_tabs_test::{drive_single_line_dialog, on_worker_desktop}};
    use jueony_editor_native::{DraftRecovery, Paragraph};
    use std::{sync::mpsc, time::{Duration, Instant}};
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};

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
            let change = |input| drive_single_line_dialog(&window, MenuCommand::AutoRecoverySettings, TITLE, input, None);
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

            change(None);
            assert!(state.auto_recovery_enabled.get());
            assert!(!profile.ensure().unwrap().join("auto-recovery.json").exists());
            change(Some("0"));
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

            change(Some("1"));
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
