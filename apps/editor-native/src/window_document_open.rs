use super::*;

impl WindowState {
    pub(super) fn open_file(&self, hwnd: HWND) {
        self.open_file_with_picker(hwnd, file_dialog::open_document);
    }

    pub(super) fn open_file_with_picker(
        &self, hwnd: HWND,
        select: impl FnOnce(HWND) -> std::result::Result<Option<PathBuf>, file_dialog::FileDialogError>,
    ) {
        let tab = self.active_document_tab();
        let version = self.preview.borrow().document_version();
        let path = match select(hwnd) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        if self.active_document_tab() != tab || !self.preview.borrow().is_current_version(version) {
            self.set_notice(hwnd, "파일 선택 중 현재 문서가 바뀌었습니다. 파일을 다시 선택하세요.");
            return;
        }
        if path.extension().is_some_and(|extension| {
            ["txt", "htm", "html"].iter().any(|wanted| extension.eq_ignore_ascii_case(wanted))
        }) {
            return self.open_text_document(hwnd, &path);
        }
        // A Word document picked under 모든 오피스 문서 goes through the reviewed DOCX copy.
        if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("docx")) {
            return self.import_docx_copy_from(hwnd, Some(path));
        }
        use jueony_editor_native::PreparedFileOpen;
        let chosen = path.clone();
        let prepared = self.preview.borrow().prepare_file_open(path);
        match prepared {
            Ok(PreparedFileOpen::Protected(selected)) => self.show_protected_file_metadata(hwnd, selected),
            Ok(PreparedFileOpen::Plain(_)) if crate::phrases::open_target(crate::phrases::OPEN_TARGET) != 0 => {
                self.open_document_elsewhere(hwnd, chosen, crate::phrases::open_target(crate::phrases::OPEN_TARGET));
            }
            Ok(PreparedFileOpen::Plain(selected)) => {
                if !self.confirm_document_change(hwnd) {
                    return;
                }
                if self.active_document_tab() != tab || !self.preview.borrow().is_current_version(version) {
                    return self.set_notice(hwnd, "열기 확인 중 현재 문서가 바뀌었습니다. 파일을 다시 선택하세요.");
                }
                let result = self.document_file_session().attach_prepared_file(selected, self.document_viewport(hwnd));
                if result == Err(FileError::ExternalChange) {
                    show_file_error(hwnd, "열기 확인 중 선택한 파일이 변경되었습니다. 파일을 다시 선택하세요.");
                } else {
                    self.finish_open_document(hwnd, result);
                }
            }
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }

    /// Hangul's 문서 암호 변경/해제. Jueony never keeps a protected file open for editing, so
    /// the file is picked here and its password dialog offers the change and the plain copy.
    pub(super) fn change_or_remove_document_password(&self, hwnd: HWND) {
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        match file_dialog::open_document(hwnd) {
            Ok(Some(path)) => {
                let prepared = self.preview.borrow().prepare_file_open(path);
                match prepared {
                    Ok(jueony_editor_native::PreparedFileOpen::Protected(selected)) => self.show_protected_file_metadata(hwnd, selected),
                    Ok(jueony_editor_native::PreparedFileOpen::Plain(_)) =>
                        self.set_notice(hwnd, "고른 문서에는 암호가 없습니다. 암호는 보안 › 문서 암호 설정으로 겁니다."),
                    Err(error) => show_file_error(hwnd, file_error_message(error)),
                }
            }
            Ok(None) => {}
            Err(error) => show_file_error(hwnd, &error.to_string()),
        }
        self.end_file_prompt(hwnd);
    }

    pub(super) fn show_protected_file_metadata(&self, hwnd: HWND, selected: jueony_editor_native::ProtectedFileOpen) {
        use crate::model_dialog::ProtectedOpenAction;
        let input = match crate::model_dialog::collect_open_password(hwnd) {
            Ok(Some(ProtectedOpenAction::Authenticate(input))) => input,
            Ok(Some(ProtectedOpenAction::ChangePassword)) => return self.change_protected_original_password(hwnd, selected),
            Ok(Some(ProtectedOpenAction::UnprotectedCopy)) => return self.save_unprotected_copy(hwnd, selected),
            Ok(None) => return,
            Err(_) => return show_file_error(hwnd, "문서 암호 입력 창을 열 수 없습니다."),
        };
        if input.edit_copy {
            self.edit_protected_file_copy(hwnd, selected, input.password);
            return;
        }
        if let Some(number) = input.preview {
            let page = selected.authenticate_page(input.password.as_slice(), number);
            drop(input);
            match page {
                Ok(page) => {
                    if let Err(error) = crate::model_dialog::show_protected_first_page(hwnd, &page) {
                        show_file_error(hwnd, file_error_message(error));
                    }
                }
                Err(FileError::Document(jueony_editor_native::DocumentError::ProtectedDocument)) =>
                    show_file_error(hwnd, "암호를 확인할 수 없거나 보호 문서가 손상되었습니다."),
                Err(FileError::Document(jueony_editor_native::DocumentError::InvalidPageRange)) =>
                    show_file_error(hwnd, "요청한 쪽이 문서 범위를 벗어났습니다. 1쪽부터 문서의 마지막 쪽까지 선택하세요."),
                Err(error) => show_file_error(hwnd, file_error_message(error)),
            }
            return;
        }
        let session = selected.authenticate(input.password.as_slice());
        drop(input);
        let session = match session {
            Ok(session) => session,
            Err(FileError::Document(jueony_editor_native::DocumentError::ProtectedDocument)) =>
                return show_file_error(hwnd, "암호를 확인할 수 없거나 보호 문서가 손상되었습니다."),
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let pages = match session.page_count() {
            Ok(pages) => pages,
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let format = match session.format() {
            jueony_editor_native::DocumentFormat::Hwp => "HWP",
            jueony_editor_native::DocumentFormat::Hwpx => "HWPX",
        };
        let message: Vec<_> = format!("형식 {format}\n페이지 {pages}쪽\n\n읽기 전용 정보입니다. 본문은 열리지 않았습니다.")
            .encode_utf16().chain([0]).collect();
        unsafe { MessageBoxW(Some(hwnd), PCWSTR(message.as_ptr()), w!("보호 문서 정보"), MB_OK | MB_ICONINFORMATION) };
    }

    /// 파일 › 문서 연결: which document this one goes on into when printed.
    pub(super) fn open_document_link(&self, hwnd: HWND) {
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 문서는 연결을 바꿀 수 없습니다.");
        }
        let current = self.preview.borrow().linked_document();
        let Some(chosen) = crate::document_link_dialog::show(hwnd, current.as_deref()) else { return };
        let result = self.preview.borrow_mut().set_linked_document(chosen.as_deref());
        match (result, chosen) {
            (Ok(()), Some(path)) => {
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, format!("{path} 문서를 연결했습니다. 저장하면 연결도 함께 저장됩니다."));
            }
            (Ok(()), None) => {
                self.refresh_file_view(hwnd);
                self.set_notice(hwnd, "문서 연결을 해제했습니다.");
            }
            (Err(_), _) => self.set_notice(hwnd, "문서 연결을 바꿀 수 없습니다. 경로를 확인하세요."),
        }
        invalidate(hwnd);
    }

    /// 파일 › 호환 문서 (Ctrl+N,D): the program the document keeps compatible with.
    pub(super) fn open_compatible_document(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() { return; }
        if self.preview.borrow().content_read_only() {
            return self.set_notice(hwnd, "읽기 전용 문서는 호환 문서를 바꿀 수 없습니다.");
        }
        let Ok(current) = self.preview.borrow().compatible_program() else {
            return self.set_notice(hwnd, "이 문서의 호환 문서 설정을 읽을 수 없습니다.");
        };
        self.file_prompt.set(true);
        let chosen = crate::compatible_document_dialog::show(hwnd, current);
        self.file_prompt.set(false);
        let Some(crate::compatible_document_dialog::Choice { program: chosen, new_documents }) = chosen else { return };
        let label = crate::compatible_document_dialog::label(chosen);
        let changed = self.preview.borrow_mut().set_compatible_program(chosen);
        if changed == Ok(true) {
            self.refresh_file_view(hwnd);
        }
        // 현재 설정 값을 새 문서에 적용: Hangul keeps the program for new documents (12-16).
        let kept = new_documents.then(|| crate::phrases::save_new_document_program(chosen));
        match (changed, kept) {
            (Err(_), _) => self.set_notice(hwnd, "호환 문서를 바꿀 수 없습니다."),
            (_, Some(false)) => self.set_notice(hwnd, "새 문서에 적용할 호환 문서 설정을 저장할 수 없습니다."),
            (Ok(true), Some(true)) => self.set_notice(hwnd, format!(
                "호환 문서를 {label}로 바꾸고 새 문서에도 적용합니다. 저장하면 함께 저장됩니다.",
            )),
            (Ok(false), Some(true)) => self.set_notice(hwnd, format!("새 문서를 {label}로 만듭니다.")),
            (Ok(true), None) => self.set_notice(hwnd, format!("호환 문서를 {label}로 바꿨습니다. 저장하면 함께 저장됩니다.")),
            (Ok(false), None) => {}
        }
        invalidate(hwnd);
    }

    /// 불러오기 of a text file: its lines as a new, unsaved document in a tab of its own.
    pub(super) fn open_text_document(&self, hwnd: HWND, path: &std::path::Path) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(_) => return show_file_error(hwnd, "텍스트 문서를 읽을 수 없습니다."),
        };
        let html = path.extension().is_some_and(|extension| !extension.eq_ignore_ascii_case("txt"));
        // HTML 읽기: 지정's code, else the page's own charset (자동 판단), else worked out.
        let code = if html {
            crate::phrases::html_read_code().or_else(|| crate::text_import::html_declared_code(&bytes)).unwrap_or(0)
        } else {
            crate::phrases::text_read_code()
        };
        let Some((text, code)) = crate::text_import::decode(&bytes, code) else {
            return show_file_error(hwnd, "문서를 고른 코드로 읽을 수 없습니다. 환경 설정 › 코드 형식을 확인하세요.");
        };
        let body = if html && !crate::phrases::preference(crate::phrases::HTML_WITH_SOURCE) {
            crate::text_import::paragraphs(&crate::text_import::html_text(&text), false)
        } else {
            crate::text_import::paragraphs(&text, !html && crate::phrases::preference(crate::phrases::TEXT_BY_PARAGRAPH))
        };
        let Ok(defaults) = self.new_document_defaults() else {
            return self.set_notice(hwnd, "새 문서 기본값을 읽을 수 없습니다.");
        };
        match Preview::new_body_draft(defaults, &body) {
            Ok(preview) => {
                if self.publish_document_tab(hwnd, preview) {
                    self.set_notice(hwnd, format!("문서를 {}(으)로 읽어 새 문서로 열었습니다.", crate::text_import::TEXT_CODES[code]));
                }
            }
            Err(_) => show_file_error(hwnd, "텍스트 문서를 새 문서로 만들 수 없습니다."),
        }
    }

    /// 환경 설정's 새 창으로 (`target` 1) starts another Jueony window on `path`; 현재 창에 새 탭으로
    /// (2) opens it beside the current document, which stays as it is.
    pub(super) fn open_document_elsewhere(&self, hwnd: HWND, path: PathBuf, target: u8) {
        if target == 1 {
            let started = std::env::current_exe().and_then(|program| std::process::Command::new(program).arg(&path).spawn());
            match started {
                Ok(_) => self.set_notice(hwnd, "문서를 새 창에서 엽니다."),
                Err(_) => show_file_error(hwnd, "새 창을 열 수 없습니다."),
            }
        } else if self.create_document_tab(hwnd, Some(path)) {
            self.record_recent_document(hwnd);
        }
    }

    pub(super) fn open_document_path(&self, hwnd: HWND, path: PathBuf) {
        self.paint_picture_pair_before_view_persist(hwnd);
        let result = self.document_file_session().open(path, self.document_viewport(hwnd));
        self.finish_open_document(hwnd, result);
    }

    pub(super) fn finish_open_document(&self, hwnd: HWND, result: std::result::Result<(), FileError>) {
        match result {
            Ok(()) => {
                self.stamp_open_tab_scopes();
                self.sync_active_tsf(&mut self.preview.borrow_mut());
                self.refresh_file_view(hwnd);
                self.record_recent_document(hwnd);
                if crate::phrases::preference(crate::phrases::FONT_WARNING) {
                    // 주의 글꼴 알림: fonts the text uses that this computer lacks.
                    let missing = crate::font_check::missing_fonts(self.preview.borrow().used_font_names());
                    if !missing.is_empty() {
                        let shown: Vec<&str> = missing.iter().take(5).map(String::as_str).collect();
                        let more = if missing.len() > 5 { format!(" 외 {}개", missing.len() - 5) } else { String::new() };
                        self.set_notice(hwnd, format!("이 컴퓨터에 없는 글꼴이 있어 다른 글꼴로 보입니다: {}{more}", shown.join(", ")));
                    }
                }
            }
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }
}
