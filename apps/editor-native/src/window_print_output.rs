use super::*;

impl WindowState {
    pub(super) fn pdf_output_scope(&self) -> (Option<crate::document_tabs::DocumentTabId>, u64, DocumentVersion) {
        (
            self.active_document_tab(),
            self.manual_model_tab_epoch.get(),
            self.preview.borrow().document_version(),
        )
    }

    pub(super) fn export_pdf(&self, hwnd: HWND) {
        // 한글 2024: printing (and its PDF) shows every 상호 참조 as its target is now.
        self.refresh_cross_references(hwnd);
        let scope = self.pdf_output_scope();
        let path = match file_dialog::save_new_pdf(hwnd) {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &error.to_string()),
        };
        if self.pdf_output_scope() != scope {
            return self.set_notice(hwnd, "PDF 저장 중 문서가 바뀌었습니다. 다시 시도하세요.");
        }
        let source_result = self.preview.borrow().hold_pdf_output_source();
        let _source = match source_result {
            Ok(source) => source,
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let result = self.preview.borrow_mut().export_pdf(path);
        match result {
            Ok(()) => invalidate(hwnd),
            Err(error) => show_file_error(hwnd, file_error_message(error)),
        }
    }

    pub(super) fn print_document(&self, hwnd: HWND, mode: NUpMode, choose_order: bool, scale: PrintScale) {
        if self.print_job.borrow().is_some() {
            return;
        }
        self.refresh_cross_references(hwnd);
        let scope = self.pdf_output_scope();
        let pages = self.preview.borrow().page_count();
        let page_count = match pages {
            Ok(count) => count,
            Err(error) => return show_file_error(hwnd, &format!("문서 쪽을 확인할 수 없습니다. {error:?}")),
        };
        let mut mode = mode;
        let mut scale = scale;
        let mut extras = crate::print_extras::PrintExtras::default();
        let mut output = None;
        let settings = if !choose_order && mode == NUpMode::One && matches!(scale, PrintScale::ActualSize) {
            // The plain 인쇄 command opens Hangul's 인쇄 dialog, which also picks N-up and order.
            let current = self.preview.borrow().page().map_or(0, |page| page.index);
            let section = self.preview.borrow().current_section_pages();
            crate::hangul_print_dialog::offer_printed_numbers(self.preview.borrow().printed_page_numbers().ok());
            crate::hangul_print_dialog::offer_selected_pages(self.preview.borrow().selected_pages());
            crate::hangul_print_dialog::offer_linked_documents(self.preview.borrow().linked_chain().len());
            match crate::hangul_print_dialog::hangul_print(hwnd, page_count, current, section) {
                Ok(Some(crate::hangul_print_dialog::PrintChoice::Preview)) => return self.preview_print(hwnd),
                Ok(Some(crate::hangul_print_dialog::PrintChoice::Print { settings, order, mode: chosen, extras: chosen_extras, to_file, scale: chosen_scale })) => {
                    mode = chosen;
                    scale = chosen_scale;
                    extras = chosen_extras;
                    if to_file {
                        // 파일로 인쇄: the printer's own output, written to a file of the user's choosing.
                        output = match file_dialog::save_print_file(hwnd) {
                            Ok(Some(path)) => Some(path),
                            Ok(None) => return,
                            Err(error) => return show_file_error(hwnd, &error.to_string()),
                        };
                    }
                    Ok(Some((settings, order)))
                }
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            }
        } else if choose_order {
            select_printer_with_order(hwnd, page_count)
        } else {
            select_printer(hwnd, page_count).map(|settings| settings.map(|settings| (settings, PageOrder::default())))
        };
        let (settings, order) = match settings {
            Ok(Some(approved)) => approved,
            Ok(None) => return,
            Err(error) => return show_file_error(hwnd, &format!("인쇄 설정을 열 수 없습니다. {error:?}")),
        };
        if self.pdf_output_scope() != scope || self.print_job.borrow().is_some() {
            return self.set_notice(hwnd, "인쇄 설정 중 문서 또는 인쇄 작업이 바뀌었습니다.");
        }
        let source_result = self.preview.borrow().hold_pdf_output_source();
        let source = match source_result {
            Ok(source) => source,
            Err(error) => return show_file_error(hwnd, file_error_message(error)),
        };
        let pdf = self.preview.borrow().print_pdf(settings.pages(), extras.omit);
        drop(source);
        let pdf = match pdf {
            Ok(bytes) => bytes,
            Err(error) => return show_file_error(hwnd, &format!("인쇄할 쪽을 만들 수 없습니다. {error:?}")),
        };
        // The watermark goes into the pages themselves, as 미리 보기 and PDF로 저장하기 show it.
        let mark = crate::print_watermark::setting(&extras);
        let body = if mark.is_some() { self.preview.borrow().page_body_areas() } else { Vec::new() };
        let pdf = match &mark {
            Some(mark) => {
                let span = settings.pages();
                let body = body.get(span.start as usize..span.end as usize).unwrap_or(&[]);
                match crate::print_watermark::bake(pdf, mark, body) {
                    Ok(pdf) => pdf,
                    Err(error) => return show_file_error(hwnd, &error),
                }
            }
            None => pdf,
        };
        extras.watermark = None;
        let title = match mode {
            NUpMode::One => "Jueony 문서".into(),
            NUpMode::Two | NUpMode::Four => format!("Jueony 문서 ({}쪽씩)", mode.pages_per_sheet()),
        };
        extras.page_total = page_count;
        extras.document_name = self.preview.borrow().file_path()
            .and_then(|path| path.file_name()).map_or_else(|| "빈 문서".to_owned(), |name| name.to_string_lossy().into_owned());
        extras.date = super::window_calendar_stamp::today_iso();
        if extras.skip_blank {
            extras.blank_pages = self.preview.borrow().blank_pages(settings.pages());
        }
        if extras.field_guides || extras.memos || extras.proofs {
            extras.marks = self.preview.borrow().print_marks(extras.field_guides, extras.memos, extras.proofs);
        }
        // 연결된 문서 포함: each linked document follows, whole, on the same printer and choices.
        // A document that cannot be opened ends the chain there, as a missing link would.
        if extras.linked && output.is_none() {
            let mut jobs = vec![(pdf, settings.clone(), title.clone(), extras.clone())];
            for path in self.preview.borrow().linked_chain() {
                let Ok(mut linked) = Preview::new() else { break };
                if linked.open_file(path.clone()).is_err() {
                    break;
                }
                let Ok(count) = linked.page_count() else { break };
                let Ok(bytes) = linked.print_pdf(0..count, extras.omit) else { break };
                let bytes = match &mark {
                    Some(mark) => match crate::print_watermark::bake(bytes, mark, &linked.page_body_areas()) {
                        Ok(bytes) => bytes,
                        Err(error) => return show_file_error(hwnd, &error),
                    },
                    None => bytes,
                };
                let own = crate::print_extras::PrintExtras {
                    page_total: count,
                    document_name: path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
                    blank_pages: if extras.skip_blank { linked.blank_pages(0..count) } else { Vec::new() },
                    marks: if extras.field_guides || extras.memos || extras.proofs {
                        linked.print_marks(extras.field_guides, extras.memos, extras.proofs)
                    } else {
                        Vec::new()
                    },
                    page_list: None,
                    linked: false,
                    ..extras.clone()
                };
                jobs.push((bytes, settings.with_pages(0..count), title.clone(), own));
            }
            let documents = jobs.len();
            self.queue_print(hwnd, || crate::print_workflow::start_print_sequence(jobs, mode, order, scale));
            if documents > 1 {
                self.set_notice(hwnd, format!("연결된 문서까지 {documents}개 문서를 인쇄 큐로 보냅니다."));
            }
            return;
        }
        self.queue_print(hwnd, || start_print_with_options(pdf, settings, title, mode, order, scale, extras, output));
    }

    pub(super) fn queue_print(
        &self, hwnd: HWND,
        start: impl FnOnce() -> std::io::Result<JoinHandle<std::result::Result<QueuedPrintJob, PrintWorkflowError>>>,
    ) {
        if unsafe { SetTimer(Some(hwnd), PRINT_POLL_TIMER, 100, None) } == 0 {
            return show_file_error(hwnd, "인쇄 작업 상태 확인을 시작할 수 없습니다.");
        }
        match start() {
            Ok(job) => {
                self.print_job.replace(Some(job));
                self.preview.borrow_mut().show_notice("인쇄 큐로 문서를 전송 중입니다.");
                invalidate(hwnd);
            }
            Err(error) => {
                let _ = unsafe { KillTimer(Some(hwnd), PRINT_POLL_TIMER) };
                show_file_error(hwnd, &format!("인쇄 작업을 시작할 수 없습니다. {error}"));
            }
        }
    }

    pub(super) fn preview_print(&self, hwnd: HWND) {
        let extras = crate::print_watermark::take_preview();
        // 편집 용지 and 워터마크 in the preview come back to it with the pages made anew.
        while self.preview_print_once(hwnd, &extras) {}
    }

    /// Shows 미리 보기; true when it should open again.
    fn preview_print_once(&self, hwnd: HWND, extras: &crate::print_extras::PrintExtras) -> bool {
        self.refresh_cross_references(hwnd);
        let scope = self.pdf_output_scope();
        let Ok(count) = self.preview.borrow().page_count() else {
            self.set_notice(hwnd, "인쇄 미리보기를 위한 문서 쪽을 읽을 수 없습니다.");
            return false;
        };
        if count == 0 {
            self.set_notice(hwnd, "미리 볼 쪽이 없습니다.");
            return false;
        }
        // Hangul's 미리 보기 opens on the whole document at once; ranges are chosen in 인쇄.
        let pages: Vec<u32> = (0..count).collect();
        let pages = match crate::print_workflow::ordered_pages(pages, PageOrder::default()) {
            Ok(pages) => pages,
            Err(error) => {
                self.set_notice(hwnd, error.to_string());
                return false;
            }
        };
        if self.pdf_output_scope() != scope {
            self.set_notice(hwnd, "인쇄 미리보기 설정 중 문서가 바뀌었습니다.");
            return false;
        }
        let source_result = self.preview.borrow().hold_pdf_output_source();
        let source = match source_result {
            Ok(source) => source,
            Err(error) => {
                show_file_error(hwnd, file_error_message(error));
                return false;
            }
        };
        let pdf = self.preview.borrow().print_preview_pdf(&pages);
        drop(source);
        let Ok(mut pdf) = pdf else {
            self.set_notice(hwnd, "인쇄 미리보기를 위한 문서 쪽을 만들 수 없습니다.");
            return false;
        };
        let body = self.preview.borrow().page_body_areas();
        if let Some(mark) = crate::print_watermark::current() {
            pdf = match crate::print_watermark::bake(pdf, &mark, &body) {
                Ok(pdf) => pdf,
                Err(error) => {
                    show_file_error(hwnd, &error);
                    return false;
                }
            };
        }
        let mut extras = extras.clone();
        extras.page_total = count;
        extras.document_name = self.preview.borrow().file_path()
            .and_then(|path| path.file_name()).map_or_else(|| "빈 문서".to_owned(), |name| name.to_string_lossy().into_owned());
        extras.date = super::window_calendar_stamp::today_iso();
        if extras.field_guides || extras.memos || extras.proofs {
            extras.marks = self.preview.borrow().print_marks(extras.field_guides, extras.memos, extras.proofs);
        }
        let options = crate::print_preview::PreviewOptions { body, extras: extras.clone() };
        match show_preview(hwnd, pdf, pages, options) {
            Ok(PreviewOutcome::Print(pdf, settings, layout, colours)) => {
                if self.pdf_output_scope() != scope || self.print_job.borrow().is_some() {
                    self.set_notice(hwnd, "인쇄 미리보기 중 문서 또는 인쇄 작업이 바뀌었습니다.");
                    return false;
                }
                let held = self.preview.borrow().hold_pdf_output_source();
                let source = match held {
                    Ok(source) => source,
                    Err(error) => {
                        show_file_error(hwnd, file_error_message(error));
                        return false;
                    }
                };
                extras.colours = colours;
                self.queue_print(hwnd, || start_print_preview(pdf, settings, layout, "Jueony 인쇄 미리보기".into(), extras));
                drop(source);
            }
            Ok(PreviewOutcome::OpenPrint) => self.print_document(hwnd, NUpMode::One, false, PrintScale::ActualSize),
            Ok(PreviewOutcome::PageSetup) => {
                self.change_page_setup(hwnd);
                return true;
            }
            Ok(PreviewOutcome::Watermark) => {
                crate::hangul_print_dialog::watermark_settings(hwnd);
                return true;
            }
            Ok(PreviewOutcome::Closed) => {}
            Err(error) => self.set_notice(hwnd, error.to_string()),
        }
        false
    }

    pub(super) fn finish_print_if_ready(&self, hwnd: HWND) {
        if self.file_prompt.get() {
            return;
        }
        if !self.print_job.borrow().as_ref().is_some_and(JoinHandle::is_finished) {
            return;
        }
        let Some(job) = self.print_job.borrow_mut().take() else { return };
        let _ = unsafe { KillTimer(Some(hwnd), PRINT_POLL_TIMER) };
        match job.join() {
            Ok(Ok(result)) => {
                debug_assert_ne!(result.id, 0);
                let message = if result.pages > result.sheets {
                    format!("인쇄 큐에 전송했습니다. 문서 {}쪽을 {}면에 배치했습니다.", result.pages, result.sheets)
                } else if result.clipped_pages == 0 {
                    "문서를 인쇄 큐에 전송했습니다.".to_owned()
                } else {
                    "문서를 인쇄 큐에 전송했습니다. 일부 쪽이 인쇄 가능 영역을 벗어납니다.".to_owned()
                };
                self.preview.borrow_mut().show_notice(message);
            }
            Ok(Err(error)) => {
                self.preview.borrow_mut().show_notice("인쇄 큐 전송 중 오류가 발생했습니다.");
                show_file_error(hwnd, &error.to_string());
            }
            Err(_) => {
                self.preview.borrow_mut().show_notice("인쇄 작업이 중단됐습니다.");
                show_file_error(hwnd, "인쇄 작업에서 예상치 못한 오류가 발생했습니다.");
            }
        }
        invalidate(hwnd);
    }
}
