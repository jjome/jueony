use super::*;

#[path = "window_interrupted_conversions.rs"]
mod interrupted_conversions;

impl WindowState {
    pub(super) fn restore_on_startup(&self, hwnd: HWND) {
        let location = ProfileDirectory::for_current_user(ProfileArea::Recovery)
            .and_then(ProfileDirectory::scope_recovery).map_err(RecoveryPromptError::Profile);
        self.restore_on_startup_with(hwnd, location);
    }

    pub(super) fn restore_on_startup_with(&self, hwnd: HWND, location: std::result::Result<ProfileDirectory, RecoveryPromptError>) {
        let transcript_focus = self.focused_recovery_chat_transcript(hwnd);
        self.file_prompt.set(true);
        // An interrupted protected conversion is settled before any draft is offered.
        let conversion_notice = location.as_ref().ok().and_then(crate::auto_recovery::settle_protected_conversions);
        let selected = location.and_then(|path| {
            let selected = startup_draft(hwnd, &path);
            self.start_recovery_timer(hwnd, path);
            selected
        });
        {
            let mut preview = self.preview.borrow_mut();
            match selected {
                Ok(draft) => {
                    if let Some(snapshot) = draft.snapshot {
                        // The password prompt pumps messages, which paint the preview.
                        drop(preview);
                        let password = self.draft_password(hwnd, &snapshot.snapshot);
                        preview = self.preview.borrow_mut();
                        if let Some(password) = password {
                            preview.give_draft_password(password);
                        }
                        if preview.restore_claimed_untitled(snapshot).is_ok() {
                            self.sync_active_tsf(&mut preview);
                        } else {
                            preview.show_notice("자동 복구 초안을 열지 못했습니다.");
                        }
                    } else {
                        // The first blank was made before the profile was read: 새 문서 기본값 and
                        // 환경 설정's 제본 apply to it as to any later new document.
                        let defaults = self.new_document_defaults().unwrap_or_default();
                        if (defaults.paper.is_some() || defaults.font_ids.is_some() || crate::phrases::new_document_binding().is_some())
                            && preview.restart_blank_with_defaults(defaults).is_ok()
                        {
                            self.sync_active_tsf(&mut preview);
                        }
                        if draft.skipped_unreadable {
                            preview.show_notice("확인할 수 없는 자동 복구본이 있습니다.");
                        }
                    }
                }
                Err(_) => preview.show_notice("자동 복구 폴더나 안내를 열지 못했습니다."),
            }
            if let Some(notice) = conversion_notice
                && preview.notice().is_none()
            {
                preview.show_notice(notice);
            }
        }
        self.file_prompt.set(false);
        self.refresh_file_view(hwnd);
        self.restore_recovery_chat_transcript_focus(hwnd, transcript_focus);
    }

    /// A window opened by 새 문서 (Alt+N): a blank document with the 새 문서 defaults and the
    /// autosave timer, but no startup draft offer; the first window owns that check.
    pub(super) fn start_new_window(&self, hwnd: HWND) {
        if let Ok(profile) = ProfileDirectory::for_current_user(ProfileArea::Recovery).and_then(ProfileDirectory::scope_recovery) {
            self.start_recovery_timer(hwnd, profile);
        }
        {
            let mut preview = self.preview.borrow_mut();
            let defaults = self.new_document_defaults().unwrap_or_default();
            if (defaults.paper.is_some() || defaults.font_ids.is_some() || crate::phrases::new_document_binding().is_some())
                && preview.restart_blank_with_defaults(defaults).is_ok()
            {
                self.sync_active_tsf(&mut preview);
            }
        }
        self.refresh_file_view(hwnd);
    }

    pub(super) fn start_recovery_timer(&self, hwnd: HWND, profile: ProfileDirectory) {
        if unsafe { SetTimer(Some(hwnd), RECOVERY_TIMER, 1000, None) } != 0 {
            self.load_auto_recovery_settings(hwnd, &profile);
            self.recovery_catalog.replace(Some(profile.clone()));
            self.recovery.replace(Some(AutoRecovery::new(profile)));
        }
    }

    pub(super) fn poll_auto_recovery(&self, hwnd: HWND) {
        self.poll_auto_recovery_at(hwnd, Instant::now());
    }

    pub(super) fn poll_auto_recovery_at(&self, hwnd: HWND, now: Instant) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        self.poll_background_tabs(now);
        self.poll_waiting_recovery(now);
        let schedule = self.auto_recovery_schedule.get();
        let Ok(mut recovery) = self.recovery.try_borrow_mut() else { return };
        let Some(recovery) = recovery.as_mut() else { return };
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        // What is typed in a memo or form box goes into the copy too.
        let (boxed, typed) = self.typed_in_box(&preview);
        let dirty = preview.dirty_version().or_else(|| (typed != 0 && !preview.content_read_only()).then(|| preview.document_version()));
        let state = recovery.poll_typed(now, dirty, typed, schedule, |version| preview.recovery_snapshot_with(version, boxed.as_slice()));
        match state {
            RecoveryUpdate::Failed => {
                preview.show_notice(RECOVERY_FAILED);
                invalidate(hwnd);
            }
            RecoveryUpdate::OutOfScope(error) => {
                let notice = RecoveryUpdate::scope_notice(error);
                if preview.notice() != Some(notice) {
                    preview.show_notice(notice);
                    invalidate(hwnd);
                }
            }
            RecoveryUpdate::Published if preview.notice() == Some(RECOVERY_FAILED) => {
                preview.show_notice("자동 복구본을 저장했습니다.");
                invalidate(hwnd);
            }
            _ => {}
        }
    }

    pub(super) fn manage_recovery(&self, hwnd: HWND) {
        let location = self.recovery.borrow().as_ref().map(|recovery| recovery.location().clone())
            .or_else(|| self.recovery_catalog.borrow().clone());
        let Some(location) = location else { return self.set_notice(hwnd, "자동 복구 폴더를 사용할 수 없습니다.") };
        let result = location.existing();
        let directory = match result {
            Ok(Some(directory)) => directory,
            Ok(None) => return self.set_notice(hwnd, "보관한 자동 복구본이 없습니다."),
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        let tab = self.active_document_tab();
        let epoch = self.manual_model_tab_epoch.get();
        let version = self.preview.borrow().document_version();
        let is_current = || self.active_document_tab() == tab
            && self.manual_model_tab_epoch.get() == epoch
            && self.preview.borrow().is_current_version(version);
        let selection = match show_recovery_manager(hwnd, &directory) {
            Ok(Some(selection)) => selection,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        if !is_current() {
            return self.set_notice(hwnd, "복구본을 선택하는 동안 문서가 바뀌었습니다. 다시 선택하세요.");
        }
        let snapshot = match selection {
            RecoverySelection::Replace(snapshot) => snapshot,
            RecoverySelection::NewTab(snapshot) => {
                self.restore_recovery_document_tab(hwnd, snapshot);
                return;
            }
        };
        if !self.confirm_document_change(hwnd) {
            return;
        }
        let confirmed_document = self.preview.borrow().document_version();
        if self.active_document_tab() != tab || self.manual_model_tab_epoch.get() != epoch
            || confirmed_document.document != version.document
            || (confirmed_document != version && self.preview.borrow().has_unsaved_changes())
        {
            return self.set_notice(hwnd, "복구를 확인하는 동안 문서가 바뀌었습니다. 다시 선택하세요.");
        }
        if snapshot.snapshot.needs_password() {
            let Some(password) = self.draft_password(hwnd, &snapshot.snapshot) else { return };
            self.preview.borrow_mut().give_draft_password(password);
        }
        self.persist_document_view();
        let result = self.preview.borrow_mut().restore_claimed_untitled(snapshot);
        match result {
            Ok(()) => {
                if self.recovery.borrow().is_none() {
                    self.recovery.replace(Some(AutoRecovery::new(location)));
                }
                self.document_view.take();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(self.startup_view.get());
                self.refresh_file_view(hwnd);
            }
            Err(_) => self.set_notice(hwnd, "선택한 자동 복구 초안을 열 수 없습니다."),
        }
    }
}
