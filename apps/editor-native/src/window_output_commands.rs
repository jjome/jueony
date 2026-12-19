//! 파일's PDF로 저장하기, 그림으로 저장하기, 워터마크, 저장 설정 and 문서 시작 도우미, and 도움말's
//! pages and Jueony 정보.

use super::*;

use crate::own_templates::OWN_TEMPLATES;
use crate::start_dialog::StartChoice;

impl WindowState {
    /// PDF로 저장하기: asks how, then where, and writes a new PDF file.
    pub(super) fn export_pdf(&self, hwnd: HWND) {
        // 한글 2024: printing (and its PDF) shows every 상호 참조 as its target is now.
        self.refresh_cross_references(hwnd);
        let scope = self.pdf_output_scope();
        let pages = self.preview.borrow().page_count();
        let count = match pages {
            Ok(count) if count > 0 => count,
            _ => return self.set_notice(hwnd, "저장할 쪽이 없습니다."),
        };
        let options = if cfg!(test) {
            crate::pdf_save_dialog::PdfSaveOptions::plain(count)
        } else {
            let current = self.preview.borrow().page().map_or(0, |page| page.index);
            let section = self.preview.borrow().current_section_pages();
            let Some(options) = crate::pdf_save_dialog::ask(hwnd, count, current, section) else { return };
            options
        };
        let path = match file_dialog::save_new_pdf(hwnd) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        if self.pdf_output_scope() != scope {
            return self.set_notice(hwnd, "PDF 저장 중 문서가 바뀌었습니다. 다시 시도하세요.");
        }
        let held = self.preview.borrow().hold_pdf_output_source();
        let source = match held {
            Ok(source) => source,
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let Ok(job) = self.preview.borrow().pdf_pages_job(&options.pages) else {
            return show_file_error(hwnd, "PDF로 저장할 쪽을 만들 수 없습니다.");
        };
        let (summary, bookmarks, body) = {
            let preview = self.preview.borrow();
            let summary = match preview.document_summary() {
                // 제목, 주제, 지은이, 키워드.
                Some((mut values, _)) if options.information => {
                    if values[0].trim().is_empty() {
                        values[0] = preview.summary_title_from_body();
                    }
                    let [title, subject, author, keywords, ..] = values;
                    [title, subject, author, keywords]
                }
                _ => Default::default(),
            };
            let bookmarks = if options.bookmarks { preview.pdf_bookmarks(&options.pages) } else { Vec::new() };
            let areas = preview.page_body_areas();
            let body: Vec<[f32; 4]> = options.pages.iter().filter_map(|page| areas.get(*page as usize).copied()).collect();
            (summary, bookmarks, body)
        };
        let made = crate::long_work::run(hwnd, "PDF로 저장하기", format!("{}쪽을 PDF로 만드는 중입니다.", options.pages.len()).as_str(), move |_| {
            let pdf = job().map_err(|_| "PDF로 저장할 쪽을 만들 수 없습니다.".to_owned())?;
            crate::pdf_save_dialog::finish(pdf, &options, summary, &bookmarks, &body)
        });
        drop(source);
        let made = match made {
            Ok(made) => made,
            Err(stopped) => return self.set_notice(hwnd, stopped.notice()),
        };
        let written = made
            .and_then(|bytes| jueony_editor_native::write_new_pdf(path, &bytes).map_err(|error| file_error_message(error).to_owned()));
        match written {
            Ok(_) => self.set_notice(hwnd, "PDF를 내보냈습니다."),
            Err(error) => show_file_error(hwnd, &error),
        }
        invalidate(hwnd);
    }

    /// 그림으로 저장하기: the chosen pages as picture files.
    pub(super) fn save_pages_as_pictures(&self, hwnd: HWND) {
        if !self.plain_copy_allowed(hwnd) || !self.begin_file_prompt(hwnd) {
            return;
        }
        self.save_pages_as_pictures_now(hwnd);
        self.end_file_prompt(hwnd);
    }

    fn save_pages_as_pictures_now(&self, hwnd: HWND) {
        self.refresh_cross_references(hwnd);
        let scope = self.pdf_output_scope();
        let pages = self.preview.borrow().page_count();
        let count = match pages {
            Ok(count) if count > 0 => count,
            _ => return self.set_notice(hwnd, "저장할 쪽이 없습니다."),
        };
        let current = self.preview.borrow().page().map_or(0, |page| page.index);
        let file = self.preview.borrow().file_path().map(Path::to_path_buf);
        let folder = file.as_deref().and_then(Path::parent).map(Path::to_path_buf)
            .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Pictures")).filter(|folder| folder.is_dir()))
            .unwrap_or_default();
        let name = file.as_deref().and_then(Path::file_stem).map_or_else(|| "문서".to_owned(), |name| name.to_string_lossy().into_owned());
        let Some(options) = crate::page_picture_dialog::ask(hwnd, count, current, &folder, &name) else { return };
        if self.pdf_output_scope() != scope {
            return self.set_notice(hwnd, "그림으로 저장하는 중 문서가 바뀌었습니다. 다시 시도하세요.");
        }
        let Ok(job) = self.preview.borrow().pdf_pages_job(&options.pages) else {
            return show_file_error(hwnd, "그림으로 저장할 쪽을 만들 수 없습니다.");
        };
        let mark = crate::print_watermark::current().filter(|_| options.mark).map(|mark| {
            let areas = self.preview.borrow().page_body_areas();
            (mark, options.pages.iter().filter_map(|page| areas.get(*page as usize).copied()).collect::<Vec<[f32; 4]>>())
        });
        let made = crate::long_work::run(hwnd, "그림으로 저장하기", "쪽을 그림으로 만드는 중입니다.", move |progress| {
            let mut pdf = job().map_err(|_| "그림으로 저장할 쪽을 만들 수 없습니다.".to_owned())?;
            if let Some((mark, body)) = &mark {
                pdf = crate::print_watermark::bake(pdf, mark, body)?;
            }
            options.write(&pdf, count, progress)
        });
        let written = match made {
            Ok(written) => written,
            Err(stopped) => return self.set_notice(hwnd, format!("{} 이미 만든 그림 파일은 그대로 있습니다.", stopped.notice())),
        };
        match written {
            Ok(written) => self.set_notice(hwnd, format!("{written}쪽을 그림으로 저장했습니다.")),
            Err(error) => show_file_error(hwnd, &error),
        }
        invalidate(hwnd);
    }

    /// 워터마크: 인쇄 on its 워터마크 tab, as Hangul opens it.
    pub(super) fn open_print_watermark(&self, hwnd: HWND) {
        crate::hangul_print_dialog::open_on_watermark();
        self.run_file_command(hwnd, FileCommand::Print(NUpMode::One));
    }

    /// 저장 설정: 환경 설정's 파일 values on their own.
    pub(super) fn open_save_settings(&self, hwnd: HWND) {
        if !self.begin_file_prompt(hwnd) {
            return;
        }
        let before = self.auto_recovery_schedule.get();
        if let Some(schedule) = crate::save_settings_dialog::show(hwnd, before) {
            if schedule != before {
                self.store_auto_recovery_schedule(hwnd, schedule);
            }
        }
        self.end_file_prompt(hwnd);
    }

    /// The recent documents that can still be opened, as 최근 문서 lists them.
    pub(super) fn recent_documents_shown(&self) -> Vec<PathBuf> {
        let profile = self.recent_profile.borrow();
        let paths = profile.as_ref().and_then(|profile| profile.existing().ok().flatten())
            .and_then(|directory| RecentDocuments::open(&directory).ok())
            .and_then(|store| store.paths().ok()).unwrap_or_default();
        paths.into_iter().filter(|path| crate::phrases::recent_path_shown(path) && path.is_file()).collect()
    }

    /// 문서 시작 도우미.
    pub(super) fn open_start_assistant(&self, hwnd: HWND) {
        if self.file_prompt.get() || self.tsf_is_composing() {
            return;
        }
        let recent = self.recent_documents_shown();
        self.file_prompt.set(true);
        let chosen = crate::start_dialog::show(hwnd, &recent);
        self.file_prompt.set(false);
        match chosen {
            None => {}
            Some(StartChoice::Blank) => self.run_file_command(hwnd, FileCommand::NewTab),
            Some(StartChoice::Template(index)) => self.open_own_template(hwnd, index),
            Some(StartChoice::Recent(index)) => {
                let Some(path) = recent.get(index).cloned() else { return };
                self.recent_paths.replace(vec![path]);
                self.run_file_command(hwnd, FileCommand::OpenRecent(0));
            }
            Some(StartChoice::Open) => self.run_file_command(hwnd, FileCommand::Open),
            Some(StartChoice::Madang) => self.open_document_madang(hwnd),
        }
    }

    /// Opens one of Jueony's own templates as a new untitled document.
    pub(super) fn open_own_template(&self, hwnd: HWND, index: usize) {
        let Some(template) = OWN_TEMPLATES.get(index) else { return };
        match crate::own_templates::document(template) {
            Ok(bytes) => self.open_template_copy(hwnd, &bytes, jueony_editor_native::DocumentFormat::Hwpx, template.name),
            Err(_) => self.set_notice(hwnd, "서식 문서를 만들 수 없습니다."),
        }
    }

    /// At launch: 문서 시작 도우미 when it is set to show and no draft was brought back.
    pub(super) fn offer_start_assistant(&self, hwnd: HWND) {
        let blank = self.preview.borrow().file_path().is_none() && !self.preview.borrow().has_unsaved_changes();
        if blank && crate::own_settings::switch(crate::start_dialog::SHOW_KEY, false) {
            let _ = unsafe {
                windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(MenuCommand::StartAssistant as usize), LPARAM(0))
            };
        }
    }

    pub(super) fn open_help(&self, hwnd: HWND) {
        if self.file_prompt.replace(true) {
            return;
        }
        crate::help_dialog::show(hwnd);
        self.end_file_prompt(hwnd);
    }

    pub(super) fn open_about(&self, hwnd: HWND) {
        if self.file_prompt.replace(true) {
            return;
        }
        let notice = crate::about_dialog::show(hwnd);
        self.end_file_prompt(hwnd);
        if let Some(view) = notice {
            self.show_license_notice(hwnd, view);
        }
    }
}
