use super::*;

impl WindowState {
    pub(super) fn new_document(&self, hwnd: HWND) {
        self.new_document_after_confirmation(hwnd, || self.confirm_document_change(hwnd));
    }

    pub(super) fn new_document_after_confirmation(&self, hwnd: HWND, confirm: impl FnOnce() -> bool) {
        let Ok(defaults) = self.new_document_defaults() else {
            return self.set_notice(hwnd, "새 문서 기본값을 읽을 수 없습니다.");
        };
        if !confirm() {
            return;
        }
        self.persist_document_view_before_transition(hwnd);
        // 바탕 문서: a chosen template file starts the new document; without one, or when it
        // cannot be read, the document starts blank.
        let template = crate::phrases::preference_text(crate::phrases::TEMPLATE_DOCUMENT);
        let template = template.trim();
        let from_template = !template.is_empty() && std::path::Path::new(template).is_file()
            && self.preview.borrow_mut().new_document_from_template(PathBuf::from(template)).is_ok();
        let result = if from_template { Ok(()) } else { self.preview.borrow_mut().new_document_with_defaults(defaults) };
        if !from_template && !template.is_empty() && result.is_ok() {
            self.preview.borrow_mut().show_notice("바탕 문서를 열 수 없어 빈 문서로 시작했습니다.");
        }
        match result {
            Ok(()) => {
                self.document_view.take();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.view.set(self.startup_view.get());
                self.refresh_file_view(hwnd);
            }
            Err(error) => show_file_error(hwnd, &format!("새 문서를 만들 수 없습니다. {error:?}")),
        }
    }

    /// 저장하기 itself: in the background when 환경 설정 says so and nothing else follows the save.
    pub(super) fn save_by_command(&self, hwnd: HWND) {
        use crate::phrases::{BACKGROUND_SAVE, FINAL_COPY, SIM_SAVE, preference};
        self.end_background_save(hwnd, true);
        let hwpx = self.preview.borrow().file_path().and_then(file_dialog::document_format) == Some(jueony_editor_native::DocumentFormat::Hwpx);
        let more = preference(SIM_SAVE) || (self.tracking_changes() && preference(FINAL_COPY));
        self.background_save_wanted.set(hwpx && !more && !cfg!(test) && preference(BACKGROUND_SAVE));
        self.save_file(hwnd, false);
        self.background_save_wanted.set(false);
    }

    /// Takes a finished 백그라운드 저장 in, or waits for it with `wait`.
    pub(super) fn end_background_save(&self, hwnd: HWND, wait: bool) {
        let Ok(mut preview) = self.preview.try_borrow_mut() else { return };
        let ended = preview.finish_background_save(wait);
        let going = preview.background_saving();
        drop(preview);
        if !going {
            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(hwnd), BACKGROUND_SAVE_TIMER) };
        }
        match ended {
            Some(Ok(())) => {
                self.refresh_file_view(hwnd);
                self.record_recent_document(hwnd);
            }
            Some(Err(error)) => show_file_error(hwnd, file_error_message(error)),
            None => {}
        }
    }

    pub(super) fn save_file(&self, hwnd: HWND, new_path: bool) -> bool {
        self.end_background_save(hwnd, true);
        if self.preview.borrow().content_read_only() {
            self.set_notice(hwnd, "읽기 전용 참고 원본 탭은 저장할 수 없습니다.");
            return false;
        }
        if !self.privacy_check_before_save(hwnd) {
            return false;
        }
        let first_save = self.preview.borrow().file_path().is_none();
        // 저장할 때 자동 저장 of 문서 이력 관리.
        self.keep_version_on_save();
        self.reduce_pictures_on_save();
        // Hangul 2024 fills an empty 문서 요약 날짜 with the moment it saves and an empty 제목 with the first body text (12-17).
        // The summary of a protected file can be read without its password, so no body text goes there.
        let protected = self.preview.borrow().protection().open_password;
        if !protected && matches!(self.preview.borrow_mut().fill_empty_summary(&crate::document_info_dialog::now_summary_date()), Ok(true)) {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
        }
        if crate::phrases::preference(crate::phrases::REMOVE_PERSONAL)
            && matches!(self.preview.borrow_mut().remove_personal_information(), Ok(true))
        {
            self.sync_active_tsf(&mut self.preview.borrow_mut());
        }
        self.preview.borrow_mut().prepare_compression(crate::phrases::preference(crate::phrases::COMPRESS));
        // 미리 보기 이미지 저장: page 1's thumbnail goes into the file this save writes.
        if crate::phrases::preference(crate::phrases::PREVIEW_IMAGE) && !self.preview.borrow_mut().store_preview_image() {
            self.set_notice(hwnd, "미리 보기 이미지를 만들지 못해 이전 미리 보기로 저장합니다.");
        }
        let session = self.document_file_session();
        let source_tab = self.active_document_tab();
        let source_tab_epoch = self.manual_model_tab_epoch.get();
        let outcome = match session.save_dialog_target(new_path) {
            Some((format, version)) if !new_path => {
                let profile = || match workspace_session_fixture() {
                    Some(directory) => Ok(Some(directory)),
                    None => ProfileDirectory::for_current_user(ProfileArea::Workspaces)?.existing(),
                };
                let profile = match profile() {
                    Ok(profile) => profile,
                    Err(error) => {
                        show_file_error(hwnd, &error.to_string());
                        return false;
                    }
                };
                let result = file_dialog::save_first_workspace_document(hwnd, format, profile.as_deref(), |path| {
                    session.save_first_if_current(self.active_document_tab(), version, path)
                });
                match result {
                    Ok(Some(Some(saved))) => saved,
                    Ok(None) => return false,
                    Ok(Some(None)) => {
                        show_file_error(hwnd, "저장 중 문서 탭 또는 내용이 변경되었습니다. 다시 저장하세요.");
                        return false;
                    }
                    Err(error) => {
                        show_file_error(hwnd, &error.to_string());
                        return false;
                    }
                }
            }
            Some((format, version)) => match file_dialog::save_new_document(hwnd, format) {
                // Other programs' formats: a copy; the document keeps its own file.
                Ok(Some(path)) if file_dialog::office_formats::chosen_format(&path).is_some() => {
                    let Some(format) = file_dialog::office_formats::chosen_format(&path) else { return false };
                    return self.save_office_copy(hwnd, &path, format);
                }
                // 텍스트 문서 (*.txt): the body text; the document keeps its own file.
                Ok(Some(path)) if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("txt")) => {
                    if !self.plain_copy_allowed(hwnd) {
                        return false;
                    }
                    let written = self.preview.borrow().save_text_copy(&path, crate::phrases::text_save_code());
                    match written {
                        Ok(()) => self.set_notice(hwnd, "텍스트 문서로 저장했습니다. 편집 중인 문서는 원래 파일에 그대로 연결되어 있습니다."),
                        Err(message) => show_file_error(hwnd, message),
                    }
                    return written.is_ok();
                }
                // 인터넷 문서 (*.htm): an HTML copy; the document keeps its own file.
                Ok(Some(path)) if path.extension().is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("htm") || extension.eq_ignore_ascii_case("html")
                }) => {
                    if !self.plain_copy_allowed(hwnd) {
                        return false;
                    }
                    let written = self.preview.borrow().save_html_copy(&path);
                    self.set_notice(hwnd, if written { "인터넷 문서로 저장했습니다. 편집 중인 문서는 원래 파일에 그대로 연결되어 있습니다." } else { "인터넷 문서로 저장하지 못했습니다." });
                    return written;
                }
                Ok(Some(path)) if self.active_document_tab() == source_tab
                    && self.manual_model_tab_epoch.get() == source_tab_epoch
                    && self.preview.borrow().is_current_version(version) => session.save(Some(path)),
                Ok(Some(_)) => {
                    self.set_notice(hwnd, "저장 대화상자를 열었을 때의 문서가 변경되었습니다. 다시 저장하세요.");
                    return false;
                }
                Ok(None) => return false,
                Err(error) => {
                    show_file_error(hwnd, &error.to_string());
                    return false;
                }
            },
            None => {
                // 백업 파일 만듦: the file as it was on disk is kept before it is saved over.
                if crate::phrases::preference(crate::phrases::BACKUP) {
                    let current = self.preview.borrow().file_path().map(std::path::Path::to_path_buf);
                    if let Some(current) = current.filter(|path| path.is_file()) {
                        let copied = crate::phrases::backup_path(&current).map(|backup| std::fs::copy(&current, backup));
                        if !matches!(copied, Some(Ok(_))) {
                            self.set_notice(hwnd, "백업 파일을 만들지 못했습니다. 저장 경로를 확인하세요.");
                        }
                    }
                }
                if self.background_save_wanted.get() && session.begin_background_save() {
                    unsafe { windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(hwnd), BACKGROUND_SAVE_TIMER, 100, None) };
                    self.set_notice(hwnd, "문서를 저장하는 중입니다. 계속 편집할 수 있습니다.");
                    return true;
                }
                session.save(None)
            }
        };
        match outcome {
            Ok(FileSaveOutcome::Unchanged) => true,
            Ok(FileSaveOutcome::Written) => {
                let history_warning = self.preview.borrow().notice() == Some(Preview::HISTORY_SAVE_WARNING);
                self.refresh_file_view(hwnd);
                self.persist_session_user_style_shortcuts(hwnd);
                self.record_recent_document(hwnd);
                if history_warning {
                    self.set_notice(hwnd, Preview::HISTORY_SAVE_WARNING);
                } else if crate::phrases::preference(crate::phrases::TEMP_SAVE_NOTICE)
                    && self.preview.borrow().file_path().is_some_and(|path| !crate::phrases::outside_temporary_folder(path))
                {
                    // 임시 폴더에 저장할 때 안내문 띄우기.
                    self.set_notice(hwnd, "임시 폴더에 저장했습니다. 임시 폴더의 파일은 정리될 때 지워질 수 있으니 다른 폴더에도 저장해 두세요.");
                }
                if self.tracking_changes() && crate::phrases::preference(crate::phrases::FINAL_COPY) {
                    // 변경 내용 저장 시 최종본 함께 저장: the document with every change applied, under
                    // its own name beside the one that keeps the changes.
                    let saved = self.preview.borrow().file_path().map(Path::to_path_buf);
                    let copied = saved.as_deref().and_then(final_copy_path).is_some_and(|target| {
                        self.preview.borrow().final_copy_bytes().is_some_and(|bytes| std::fs::write(&target, bytes).is_ok())
                    });
                    if !copied {
                        self.set_notice(hwnd, "최종본을 함께 저장하지 못했습니다.");
                    }
                }
                if crate::phrases::preference(crate::phrases::SIM_SAVE) {
                    // 동시 저장: the same document again in the chosen format.
                    let (kind, folder) = crate::phrases::companion_copy();
                    if self.preview.borrow().save_companion_copy(kind, folder.as_deref()).is_none() {
                        self.set_notice(hwnd, "동시 저장할 사본을 쓸 수 없습니다. 환경 설정 › 파일의 형식과 저장 경로를 확인하세요.");
                    }
                }
                if first_save && crate::phrases::preference(crate::phrases::NEW_SAVE_PASSWORD) {
                    // 새 문서를 저장할 때 문서 암호 설정: the first save goes on to 문서 암호 설정.
                    // After this save's own prompt ends.
                    let _ = unsafe {
                        windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                            Some(hwnd), windows::Win32::UI::WindowsAndMessaging::WM_COMMAND,
                            WPARAM(MenuCommand::ProtectOriginal as usize), LPARAM(0),
                        )
                    };
                }
                true
            }
            Err(error) => {
                show_file_error(hwnd, file_error_message(error));
                false
            }
        }
    }

    pub(super) fn confirm_document_change(&self, hwnd: HWND) -> bool {
        self.confirm_document_change_with(hwnd, Self::ask_document_change)
    }

    pub(super) fn ask_document_change(hwnd: HWND) -> windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_RESULT {
        unsafe {
            MessageBoxW(
                Some(hwnd),
                w!("저장하지 않은 변경 사항이 있습니다. 현재 문서를 저장하시겠습니까?"),
                w!("Jueony"),
                MB_YESNOCANCEL | MB_ICONWARNING | MB_DEFBUTTON3,
            )
        }
    }

    pub(super) fn refresh_file_view(&self, hwnd: HWND) {
        if self.accessible_version.get().is_some_and(|(version, _)| !self.preview.borrow().is_current_version(version)) {
            self.publish_accessible_page(None);
        }
        let whole = crate::phrases::preference(crate::phrases::TITLE_PATH);
        let title = self.preview.borrow().file_path().and_then(|path| if whole { Some(path.as_os_str()) } else { path.file_name() }).map(|name| {
            name.encode_wide().chain(" — Jueony\0".encode_utf16()).collect::<Vec<_>>()
        });
        let text = title.as_ref().map_or(w!("Jueony"), |title| PCWSTR(title.as_ptr()));
        let _ = unsafe { SetWindowTextW(hwnd, text) };
        self.update_tab_name();
        invalidate(hwnd);
    }
}

/// Where 최종본 함께 저장 puts the final copy of `saved`: "이름_최종본" with the same extension.
fn final_copy_path(saved: &Path) -> Option<PathBuf> {
    let mut name = saved.file_stem()?.to_os_string();
    name.push("_최종본");
    let mut target = saved.with_file_name(name);
    if let Some(extension) = saved.extension() {
        target.set_extension(extension);
    }
    Some(target)
}

#[cfg(test)]
mod final_copy_tests {
    #[test]
    fn the_final_copy_sits_beside_the_document() {
        let saved = std::path::Path::new(r"C:\문서\보고서.hwpx");
        assert_eq!(super::final_copy_path(saved).unwrap(), std::path::Path::new(r"C:\문서\보고서_최종본.hwpx"));
        assert_eq!(super::final_copy_path(std::path::Path::new(r"C:\문서\메모")).unwrap(), std::path::Path::new(r"C:\문서\메모_최종본"));
    }
}
